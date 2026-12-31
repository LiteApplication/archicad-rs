//! A check that text is one JSON object. Archicad's own parser can take Archicad down when
//! it is given anything else, so nothing reaches it unchecked.

use crate::{Error, Result};

/// Deeper nesting than any schema or reply needs, and shallow enough for the stack.
const MAX_DEPTH: usize = 256;

/// Fails unless `text` is empty, which stands for an empty object, or one JSON object.
pub(super) fn check_object(text: &str, what: &str) -> Result<()> {
    let mut rest = space(text.as_bytes());
    if rest.is_empty() {
        return Ok(());
    }
    if rest[0] == b'{' && value(&mut rest, 0) && space(rest).is_empty() {
        return Ok(());
    }
    Err(Error::Other(format!("{what}: not a JSON object")))
}

fn space(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t' | b'\n' | b'\r', rest @ ..] = s {
        s = rest;
    }
    s
}

fn eat(s: &mut &[u8], wanted: u8) -> bool {
    *s = space(s);
    let found = s.first() == Some(&wanted);
    if found {
        *s = &s[1..];
    }
    found
}

/// Reads one value off the front of `s`.
fn value(s: &mut &[u8], depth: usize) -> bool {
    *s = space(s);
    match s.first() {
        Some(b'{') => list(s, depth, b'}', true),
        Some(b'[') => list(s, depth, b']', false),
        Some(b'"') => string(s),
        Some(b'-' | b'0'..=b'9') => number(s),
        _ => ["true", "false", "null"]
            .iter()
            .any(|word| match s.strip_prefix(word.as_bytes()) {
                Some(rest) => {
                    *s = rest;
                    true
                }
                None => false,
            }),
    }
}

/// An object or an array, from its opening bracket on.
fn list(s: &mut &[u8], depth: usize, close: u8, keyed: bool) -> bool {
    *s = &s[1..];
    if depth == MAX_DEPTH {
        return false;
    }
    if eat(s, close) {
        return true;
    }
    loop {
        if keyed {
            *s = space(s);
            if !(s.first() == Some(&b'"') && string(s) && eat(s, b':')) {
                return false;
            }
        }
        if !value(s, depth + 1) {
            return false;
        }
        if !eat(s, b',') {
            return eat(s, close);
        }
    }
}

fn string(s: &mut &[u8]) -> bool {
    let mut at = 1;
    while let Some(&byte) = s.get(at) {
        match byte {
            b'"' => {
                *s = &s[at + 1..];
                return true;
            }
            b'\\' => match s.get(at + 1) {
                Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => at += 2,
                Some(b'u')
                    if s.get(at + 2..at + 6)
                        .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) =>
                {
                    at += 6;
                }
                _ => return false,
            },
            0..0x20 => return false,
            _ => at += 1,
        }
    }
    false
}

fn digits(s: &mut &[u8]) -> bool {
    let count = s.iter().take_while(|b| b.is_ascii_digit()).count();
    *s = &s[count..];
    count > 0
}

fn number(s: &mut &[u8]) -> bool {
    if s.first() == Some(&b'-') {
        *s = &s[1..];
    }
    if s.first() == Some(&b'0') {
        *s = &s[1..];
    } else if !digits(s) {
        return false;
    }
    if s.first() == Some(&b'.') {
        *s = &s[1..];
        if !digits(s) {
            return false;
        }
    }
    if let [b'e' | b'E', rest @ ..] = *s {
        *s = rest;
        if let [b'+' | b'-', rest @ ..] = *s {
            *s = rest;
        }
        if !digits(s) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_objects_pass() {
        for good in [
            "",
            "  \n",
            "{}",
            r##"{"a":[1,-2.5e+3,0,true,false,null,"\"é"],"b":{"$ref":"#Word"}} "##,
        ] {
            assert!(check_object(good, "it").is_ok(), "{good}");
        }
        let deep = format!("{{\"a\":{}{}}}", "[".repeat(10_000), "]".repeat(10_000));
        for bad in [
            "{ not a schema",
            "not JSON",
            "[]",
            "1",
            "{",
            "{}{}",
            r#"{"a":1,}"#,
            r#"{"a" 1}"#,
            r#"{a:1}"#,
            r#"{"a":01}"#,
            r#"{"a":1.}"#,
            r#"{"a":"\x"}"#,
            r#"{"a":"open}"#,
            deep.as_str(),
        ] {
            assert!(check_object(bad, "it").is_err(), "{bad}");
        }
    }
}

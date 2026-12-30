//! Turns the Doxygen comments of the DevKit headers into rustdoc Markdown.
use std::collections::HashMap;

/// Markdown for a raw C++ comment. Empty if there is nothing worth showing.
pub fn markdown(comment: &str) -> String {
    let comment = comment.trim();
    let comment = ["/**", "/*!", "/*"]
        .iter()
        .find_map(|p| comment.strip_prefix(p))
        .unwrap_or(comment);
    let comment = comment.strip_suffix("*/").unwrap_or(comment);

    let mut out: Vec<String> = Vec::new();
    let mut in_code = false;
    let mut in_parameters = false;
    for raw in comment.lines() {
        let line = raw.trim_start();
        let line = ["///", "//!", "*"]
            .iter()
            .find_map(|p| line.strip_prefix(p))
            .unwrap_or(line);
        let line = line.strip_prefix('<').unwrap_or(line);
        let text = line.trim();
        let (command, rest) = split_command(text);

        if in_code {
            if command == "endcode" {
                in_code = false;
                out.push("```".into());
            } else {
                out.push(line.trim_end().into());
            }
            continue;
        }
        match command {
            "code" => {
                // Marked as text: rustdoc would otherwise try to run C++ as Rust.
                in_code = true;
                out.push("```text".into());
            }
            "brief" | "short" | "details" => out.push(inline(rest)),
            "param" | "tparam" => {
                if !in_parameters {
                    heading(&mut out, "Parameters");
                    in_parameters = true;
                }
                out.push(parameter(rest));
            }
            "return" | "returns" => {
                heading(&mut out, "Returns");
                out.push(inline(rest));
            }
            "retval" => out.push(format!("- {}", inline(rest))),
            "remarks" | "remark" => {
                heading(&mut out, "Remarks");
                out.push(inline(rest));
            }
            "note" | "warning" | "deprecated" => {
                let label = match command {
                    "note" => "Note",
                    "warning" => "Warning",
                    _ => "Deprecated",
                };
                out.push(String::new());
                out.push(format!("**{label}:** {}", inline(rest)));
            }
            "par" => heading(&mut out, rest),
            "since" => {
                out.push(String::new());
                out.push(format!("Since {}.", inline(rest)));
            }
            "see" | "sa" => out.push(format!("See also: {}", inline(rest))),
            // These only organise Graphisoft's own documentation.
            "ingroup" | "addtogroup" | "defgroup" | "struct" | "class" | "union" | "var" | "fn"
            | "enum" | "typedef" | "def" | "file" | "snippet" | "{" | "}" | "name" => {}
            _ => {
                // A table needs a blank line before it.
                let starts_table =
                    text.starts_with('|') && !out.last().is_some_and(|l| l.starts_with('|'));
                if starts_table {
                    out.push(String::new());
                }
                // Indentation would turn the line into a code block, so it is dropped.
                out.push(inline(text));
            }
        }
    }
    if in_code {
        out.push("```".into());
    }
    tidy(out)
}

/// Rust paths of the generated items, by their C++ names.
pub type Links = HashMap<String, String>;

/// Turns mentions of generated items into intra-doc links, and bare URLs into links.
/// Names without a wrapper stay as they are.
pub fn link(markdown: &str, links: &Links) -> String {
    let mut in_code = false;
    markdown
        .split('\n')
        .map(|line| {
            if line.starts_with("```") {
                in_code = !in_code;
                return line.to_owned();
            }
            if in_code {
                line.to_owned()
            } else {
                link_line(line, links)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn link_line(line: &str, links: &Links) -> String {
    let target = |name: &str| {
        links.get(name.trim_end_matches("()")).map(|path| {
            // Show what one would actually type in Rust, not the C++ name.
            let label = path.strip_prefix("crate::").unwrap_or(path);
            format!("[`{label}`]({path})")
        })
    };
    let mut out = String::new();
    // Every other piece is inside backticks.
    for (i, piece) in line.split('`').enumerate() {
        if i % 2 == 1 {
            out.push_str(&target(piece).unwrap_or_else(|| format!("`{piece}`")));
            continue;
        }
        for (j, word) in piece.split(' ').enumerate() {
            if j > 0 {
                out.push(' ');
            }
            if let Some(start) = word.find("http://").or_else(|| word.find("https://")) {
                let (before, url) = word.split_at(start);
                let end = url
                    .find(['"', '\'', ')', '\\', '<', '>'])
                    .unwrap_or(url.len());
                let address = url[..end].trim_end_matches(['.', ',', ';']);
                out.push_str(&format!("{before}<{address}>{}", &url[address.len()..]));
                continue;
            }
            // Identifiers within the word; only API names, so that prose stays prose.
            let mut rest = word;
            while !rest.is_empty() {
                // `::` belongs to the name in `IO::Location::GetStatus`.
                let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':';
                let start = rest.find(is_name).unwrap_or(rest.len());
                out.push_str(&rest[..start]);
                rest = &rest[start..];
                let end = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
                // A colon that ends the word is punctuation.
                let name = rest[..end].trim_end_matches(':');
                let after = &rest[name.len()..end];
                rest = &rest[end..];
                match target(name) {
                    Some(link) if name.starts_with("API") || name.starts_with("ACAPI") => {
                        out.push_str(&link)
                    }
                    // C++ names with nothing to link to in Rust still read as code.
                    _ if name.contains("::")
                        || name.starts_with("API_")
                        || name.starts_with("ACAPI_") =>
                    {
                        out.push_str(&format!("`{name}`"));
                    }
                    _ => out.push_str(name),
                }
                out.push_str(after);
            }
        }
    }
    out
}

/// `@name rest` or `\name rest`.
fn split_command(text: &str) -> (&str, &str) {
    let Some(command) = text.strip_prefix(['@', '\\']) else {
        return ("", text);
    };
    let end = command
        .find(|c: char| !(c.is_ascii_alphabetic() || c == '{' || c == '}'))
        .unwrap_or(command.len());
    (&command[..end], command[end..].trim())
}

fn heading(out: &mut Vec<String>, title: &str) {
    out.push(String::new());
    out.push(format!("# {title}"));
}

/// `name [in] description`, or `[in] name description`.
fn parameter(rest: &str) -> String {
    let mut rest = rest.trim();
    let mut direction = "";
    let take_direction = |rest: &mut &str| {
        let (inside, after) = rest.strip_prefix('[')?.split_once(']')?;
        *rest = after.trim_start();
        Some(inside.to_owned())
    };
    let before = take_direction(&mut rest);
    let (name, mut after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    after = after.trim_start();
    let found = before.or_else(|| take_direction(&mut after));
    if let Some(found) = &found {
        direction = found;
    }
    let direction = if direction.is_empty() {
        String::new()
    } else {
        format!(" ({direction})")
    };
    format!("- `{name}`{direction}: {}", inline(after))
}

/// Handles commands within a line and escapes what Markdown would misread.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut words = text.split(' ').peekable();
    let mut in_backticks = false;
    while let Some(word) = words.next() {
        if !out.is_empty() {
            out.push(' ');
        }
        let (style, argument) = match word {
            "@ref" | "@c" | "@p" => ("`", words.next()),
            "@a" | "@e" => ("*", words.next()),
            "@b" => ("**", words.next()),
            _ => ("", None),
        };
        if let Some(argument) = argument {
            let name = argument.trim_end_matches(['.', ',', ';', ':', ')']);
            out.push_str(&format!("{style}{name}{style}{}", &argument[name.len()..]));
            continue;
        }
        for c in word.chars() {
            if c == '`' {
                in_backticks = !in_backticks;
            }
            // Otherwise read as links and HTML tags.
            if !in_backticks && matches!(c, '[' | ']' | '<' | '>') {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}

/// Drops headings left without content and repeated blank lines.
fn tidy(lines: Vec<String>) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut in_code = false;
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("```") {
            in_code = !in_code;
        }
        if !in_code {
            let empty_section = line.starts_with("# ")
                && lines[i + 1..]
                    .iter()
                    .find(|l| !l.is_empty())
                    .is_none_or(|l| l.starts_with("# "));
            let repeated = line.is_empty()
                && out
                    .last()
                    .is_none_or(|l| l.is_empty() || l.starts_with("# "));
            if empty_section || repeated {
                continue;
            }
        }
        out.push(line);
    }
    out.join("\n").trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doxygen_becomes_markdown() {
        let comment = "/**\n * @brief Gets elements.\n * @ingroup Element\n * @param type [in] Uses @ref API_ElemType.\n * @return\n * \t\t- NoError - Done.\n * @par Example\n * \t\t@snippet Examples.cpp Snippet\n */";
        assert_eq!(
            markdown(comment),
            "Gets elements.\n\n# Parameters\n- `type` (in): Uses `API_ElemType`.\n\n# Returns\n- NoError - Done."
        );
    }

    #[test]
    fn known_names_become_links() {
        let links = Links::from([(
            "API_Elem_Head".to_owned(),
            "crate::api::API_Elem_Head".to_owned(),
        )]);
        assert_eq!(
            link(
                "Uses `API_Elem_Head`, (API_Elem_Head) and `API_Other`.\n```text\nAPI_Elem_Head\n```",
                &links
            ),
            "Uses [`api::API_Elem_Head`](crate::api::API_Elem_Head), ([`api::API_Elem_Head`](crate::api::API_Elem_Head)) and `API_Other`.\n```text\nAPI_Elem_Head\n```"
        );
        assert_eq!(
            link("See https://example.com.", &links),
            "See <https://example.com>."
        );
    }

    #[test]
    fn quoted_urls_are_linked() {
        let links = Links::new();
        assert_eq!(
            link("(\"http://example.com\")", &links),
            "(\"<http://example.com>\")"
        );
    }

    #[test]
    fn function_links_show_the_rust_path() {
        let links = Links::from([(
            "ACAPI_LibraryManagement_GetLibraries".to_owned(),
            "crate::api::library_management::get_libraries".to_owned(),
        )]);
        assert_eq!(
            link(
                "Use the ACAPI_LibraryManagement_GetLibraries function",
                &links
            ),
            "Use the [`api::library_management::get_libraries`](crate::api::library_management::get_libraries) function"
        );
    }

    #[test]
    fn unwrapped_cpp_names_read_as_code() {
        assert_eq!(
            link("Note: use IO::Location::MoveLastLocalName.", &Links::new()),
            "Note: use `IO::Location::MoveLastLocalName`."
        );
    }

    #[test]
    fn nothing_is_read_as_code_links_or_html() {
        assert_eq!(
            markdown("/** \t\t\tindented [x] <y> */"),
            "indented \\[x\\] \\<y\\>"
        );
        assert_eq!(
            markdown("/**\n * @code\n *   int a[2];\n * @endcode\n */"),
            "```text\n   int a[2];\n```"
        );
        assert_eq!(markdown("///< Trailing note"), "Trailing note");
    }
}

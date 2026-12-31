//! Project Info fields and autotexts.
//!
//! An autotext is a named value that Archicad fills into texts and labels. Each has a `key`,
//! such as `PROJECTNAME`, which a text refers to as `<PROJECTNAME>`. The fields of the
//! Project Info dialog are autotexts too.
//!
//! None of the changes made here are part of Archicad's undo history: they need no
//! [`undoable()`](crate::undoable()), and undoing does not revert them.
//!
//! ```no_run
//! use archicad::autotext;
//!
//! # fn main() -> archicad::Result<()> {
//! autotext::set("PROJECTNAME", "Town hall")?;
//! let phase = autotext::create_field("Phase")?;
//! autotext::set(&phase.key, "Tender")?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

// The values of `API_AutotextType`.
const FIXED: i32 = 1;
const CUSTOM: i32 = 2;
const ALL: i32 = 7;

/// An autotext. It is a snapshot: ask again to see later changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoText {
    /// What Archicad's dialogs call it, in the language of Archicad.
    pub name: String,
    /// What identifies it, without the `<` and `>` used inside texts.
    pub key: String,
    /// Empty if not filled in.
    pub value: String,
}

fn list(kind: i32) -> Result<Vec<AutoText>> {
    let list: Result<Vec<AutoText>> = native!(ffi::arc_autotexts(kind).map(|list| {
        list.into_iter()
            .map(|a| AutoText {
                name: a.name,
                key: a.key,
                value: a.value,
            })
            .collect()
    }));
    list
}

/// Every autotext that does not depend on an element: Project Info, system, drawing and
/// layout ones.
pub fn all() -> Result<Vec<AutoText>> {
    list(ALL)
}

/// The fields of the Project Info dialog, custom ones included.
pub fn project_info() -> Result<Vec<AutoText>> {
    list(FIXED | CUSTOM)
}

/// The Project Info fields that were added to the template or project, which are the
/// ones that can be deleted.
pub fn custom_fields() -> Result<Vec<AutoText>> {
    list(CUSTOM)
}

fn find(list: Vec<AutoText>, key: &str) -> Result<AutoText> {
    list.into_iter()
        .find(|a| a.key == key)
        .ok_or_else(|| Error::Other(format!("there is no such autotext: {key:?}")))
}

/// The autotext with this key, among [`all()`].
pub fn get(key: &str) -> Result<AutoText> {
    find(all()?, key)
}

/// Fills in a Project Info field. An empty value clears it.
///
/// Fails for anything that is not in [`project_info()`].
pub fn set(key: &str, value: &str) -> Result<()> {
    check_text(value)?;
    find(project_info()?, key)?;
    native!(ffi::arc_set_autotext(key, value))
}

/// Adds a custom field to the Project Info.
///
/// The name must be new and, because Archicad takes it as plain bytes, printable ASCII.
/// The value can be any text: see [`set()`].
pub fn create_field(name: &str) -> Result<AutoText> {
    check_name(name)?;
    if project_info()?.iter().any(|a| a.name == name) {
        return Err(Error::Other(format!("the field {name:?} already exists")));
    }
    let before = custom_fields()?;
    let created: Result<()> = native!(ffi::arc_create_info_field(name));
    created?;
    custom_fields()?
        .into_iter()
        .find(|a| before.iter().all(|b| b.key != a.key))
        .ok_or_else(|| Error::Other(format!("Archicad did not add the field {name:?}")))
}

/// Removes a custom field, given its key. Fails for anything not in [`custom_fields()`].
pub fn delete_field(key: &str) -> Result<()> {
    find(custom_fields()?, key)?;
    native!(ffi::arc_delete_info_field(key))
}

/// What an autotext stands for. Those that depend on an element, such as the ones of
/// [`element_keys()`], need it given. The key may be written with or without `<` and `>`.
///
/// Fails if Archicad cannot resolve the key.
pub fn interpret(key: &str, element: Option<Guid>) -> Result<String> {
    let key = bare(key);
    check_text(key)?;
    if key.is_empty() {
        return Err(Error::Other("an autotext key cannot be empty".into()));
    }
    let element = element.unwrap_or(Guid::NULL);
    native!(ffi::arc_interpret_autotext(key, &element))
}

/// The autotexts that a label of this element could show, as `(name, key)` pairs sorted
/// by name. Read their values with [`interpret()`].
pub fn element_keys(element: Guid) -> Result<Vec<(String, String)>> {
    if element == Guid::NULL {
        return Err(Error::Other("no element was given".into()));
    }
    let mut keys: Vec<(String, String)> = {
        let keys: Result<Vec<(String, String)>> = native!(
            ffi::arc_element_autotexts(&element)
                .map(|list| list.into_iter().map(|a| (a.name, a.key)).collect())
        );
        keys?
    };
    keys.sort();
    Ok(keys)
}

fn bare(key: &str) -> &str {
    key.strip_prefix('<')
        .and_then(|k| k.strip_suffix('>'))
        .unwrap_or(key)
}

fn check_text(text: &str) -> Result<()> {
    if text.contains('\0') {
        return Err(Error::Other("a text cannot contain a NUL character".into()));
    }
    Ok(())
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || !name.bytes().all(|b| (b' '..=b'~').contains(&b)) {
        return Err(Error::Other(
            "a field name must be printable ASCII and not blank".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_one_pair_of_brackets() {
        assert_eq!(bare("<PROJECTNAME>"), "PROJECTNAME");
        assert_eq!(bare("PROJECTNAME"), "PROJECTNAME");
        assert_eq!(bare("<open"), "<open");
    }

    #[test]
    fn rejects_unusable_field_names() {
        assert!(check_name("Phase 2").is_ok());
        for bad in ["", "  ", "a\0b", "a\nb", "Étude"] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }
}

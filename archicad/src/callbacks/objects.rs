//! Add-on objects: your own data, saved in the project under a name.
//!
//! The content is any bytes you like; the format, and reading older versions of it, is up to
//! the add-on. Names need not be unique. Creating, modifying and deleting objects changes the
//! project, so do it inside [`undoable()`](crate::undoable()).
//!
//! In Teamwork, objects made with [`create`] are shared through the server, those made with
//! [`create_client_only`] stay on this computer.

#[cfg(archicad_native)]
use super::bridge;
use crate::{Error, Guid, Result};

/// The name and content of an add-on object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Object {
    pub name: String,
    pub content: Vec<u8>,
}

/// Stores a new object and returns its identifier.
pub fn create(name: &str, content: &[u8]) -> Result<Guid> {
    native!(bridge::ffi::arc_callbacks_object_create(
        name, content, false
    ))
}

/// Like [`create`], for data that is not sent to the Teamwork server.
pub fn create_client_only(name: &str, content: &[u8]) -> Result<Guid> {
    native!(bridge::ffi::arc_callbacks_object_create(
        name, content, true
    ))
}

/// Reads an object.
pub fn content(guid: Guid) -> Result<Object> {
    #[cfg(archicad_native)]
    {
        let raw = bridge::ffi::arc_callbacks_object_content(&guid)?;
        Ok(Object {
            name: raw.name,
            content: raw.content,
        })
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Changes the name, the content or both; `None` keeps what is there. Passing two `None`s is
/// an error. In Teamwork the object has to be reserved by you.
pub fn modify(guid: Guid, name: Option<&str>, content: Option<&[u8]>) -> Result<()> {
    native!(bridge::ffi::arc_callbacks_object_modify(
        &guid,
        name.is_some(),
        name.unwrap_or_default(),
        content.is_some(),
        content.unwrap_or_default()
    ))
}

/// The object with a name, if there is one; if there are several, any of them. It does not see
/// client-only objects of other users, nor the DevKit's "unique" objects.
pub fn find(name: &str) -> Result<Option<Guid>> {
    let found: Result<Guid> = native!(bridge::ffi::arc_callbacks_object_find(name));
    found.map(|guid| (guid != Guid::NULL).then_some(guid))
}

/// Removes an object from the project.
pub fn delete(guid: Guid) -> Result<()> {
    native!(bridge::ffi::arc_callbacks_object_delete(&guid))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_host() {
        if cfg!(not(archicad_native)) {
            assert_eq!(create("a", b"b"), Err(Error::NoHost));
            assert_eq!(content(Guid::NULL), Err(Error::NoHost));
            assert_eq!(find("a"), Err(Error::NoHost));
        }
    }
}

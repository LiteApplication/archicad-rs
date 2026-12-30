//! Making "your own element" out of native ones.
//!
//! Archicad has no way for an add-on to define a new element type. What it can do is
//! build an assembly of ordinary elements, [`group`] them so that they are picked and moved
//! together, and store data of its own on each with [`set_tag`] to recognise them later.
//! (The other route is a parametric library part written in GDL, placed with
//! [`Object`](crate::Object).) See the `custom_element` example.
//!
//! Archicad does not regenerate anything by itself: to change such an assembly, delete
//! its elements and create them again.
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// Groups elements. Returns the group's identifier. Call it inside
/// [`crate::undoable()`].
///
/// Users can suspend or break up groups, so keep what you need to know in tags.
pub fn group(elements: &[Guid]) -> Result<Guid> {
    native!(native::ffi::arc_group(elements))
}

/// Stores a string on an element, saved with the project and seen only by add-ons with
/// your developer and local ids. Replaces any earlier tag. Call it inside
/// [`crate::undoable()`].
pub fn set_tag(element: Guid, tag: &str) -> Result<()> {
    native!(native::ffi::arc_set_tag(&element, tag))
}

/// What [`set_tag`] stored on an element; `None` if this add-on has stored nothing.
pub fn tag(element: Guid) -> Result<Option<String>> {
    let tag: Result<String> = native!(native::ffi::arc_tag(&element));
    tag.map(|tag| (!tag.is_empty()).then_some(tag))
}

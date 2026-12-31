//! What every element has, read for many at once.
#[cfg(archicad_native)]
use super::bridge::ffi;
#[cfg(not(archicad_native))]
use crate::Error;
use crate::element::Bounds;
use crate::{Guid, Result};

/// What [`headers`] knows about an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub guid: Guid,
    /// An `api::enums::ElemTypeID` value, as taken by [`crate::elements()`].
    pub type_id: i32,
    /// Index of the home story.
    pub story: i16,
    /// Attribute index of the layer.
    pub layer: i32,
    /// Archicad's modification stamp: it grows whenever the element changes.
    pub modi_stamp: u64,
    /// The "Element ID" of the settings dialog; empty for elements without one.
    pub id: String,
    /// The box around the element, as [`bounds`](crate::element::bounds) reads it.
    /// `None` when Archicad cannot tell.
    pub bounds: Option<Bounds>,
}

/// The headers of these elements, in the same order, with one call into Archicad.
/// Fails if any of them does not exist.
pub fn headers(guids: &[Guid]) -> Result<Vec<Header>> {
    if guids.is_empty() {
        return Ok(Vec::new());
    }
    read(guids, false)
}

/// The headers of every element of the current database.
pub fn all_headers() -> Result<Vec<Header>> {
    read(&[], true)
}

fn read(guids: &[Guid], all: bool) -> Result<Vec<Header>> {
    #[cfg(archicad_native)]
    {
        let list = ffi::arc_element_headers(guids, all)?;
        Ok(list
            .into_iter()
            .map(|h| Header {
                guid: h.guid,
                type_id: h.type_id,
                story: h.story,
                layer: h.layer,
                modi_stamp: h.modi_stamp,
                id: h.id,
                bounds: h.has_bounds.then(|| Bounds {
                    min: (h.x_min, h.y_min, h.z_min),
                    max: (h.x_max, h.y_max, h.z_max),
                }),
            })
            .collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

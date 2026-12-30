//! Windows and doors.
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A window in a straight or curved wall. It goes on the wall's story.
///
/// Polygonal walls cannot be used.
#[derive(Debug, Clone, Default)]
pub struct Window<'a> {
    /// The wall that gets the window.
    pub wall: Guid,
    /// The library window's name. Empty places the Window tool's current one.
    pub name: &'a str,
    /// Distance along the wall from its start to the middle of the window.
    pub position: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Height of the sill above the wall's base.
    pub sill: Option<f64>,
}

impl Window<'_> {
    /// Cuts the window into the wall.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_opening(
            false,
            &self.wall,
            self.name,
            self.position,
            super::number(self.width),
            super::number(self.height),
            super::number(self.sill),
        ))
    }
}

/// A door in a straight or curved wall. It goes on the wall's story.
///
/// Polygonal walls cannot be used.
#[derive(Debug, Clone, Default)]
pub struct Door<'a> {
    /// The wall that gets the door.
    pub wall: Guid,
    /// The library door's name. Empty places the Door tool's current one.
    pub name: &'a str,
    /// Distance along the wall from its start to the middle of the door.
    pub position: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Height of the threshold above the wall's base.
    pub sill: Option<f64>,
}

impl Door<'_> {
    /// Cuts the door into the wall.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_opening(
            true,
            &self.wall,
            self.name,
            self.position,
            super::number(self.width),
            super::number(self.height),
            super::number(self.sill),
        ))
    }
}

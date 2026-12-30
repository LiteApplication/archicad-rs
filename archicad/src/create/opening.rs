//! Windows, doors and skylights.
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
    /// Distance along the wall from its start to the center of the window. Not yet tried
    /// on curved walls.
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
    /// Distance along the wall from its start to the center of the door. Not yet tried
    /// on curved walls.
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

/// A skylight in a roof or a shell.
///
/// ```no_run
/// use archicad::{Roof, create, undoable};
///
/// fn lit_roof() -> archicad::Result<()> {
///     undoable!("Roof with a skylight", {
///         let roof = create!(Roof {
///             outline: [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0)],
///             slope: 0.6,
///             level: 3.0
///         })?;
///         create!(Skylight { roof: roof, at: (3.0, 1.5), level: 4.0 })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Skylight<'a> {
    /// The roof or shell that gets the skylight.
    pub roof: Guid,
    /// The library skylight's name. Empty places the Skylight tool's current one.
    pub name: &'a str,
    /// Where its anchor point is on the floor plan.
    pub at: (f64, f64),
    /// Absolute height of the anchor point (not relative to a story): give the height of
    /// the roof at `at`. The tool's setting when `None`.
    pub level: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl Skylight<'_> {
    /// Cuts the skylight into the roof.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_skylight(
            &self.roof,
            self.name,
            self.at.0,
            self.at.1,
            super::number(self.level),
            super::number(self.width),
            super::number(self.height),
        ))
    }
}

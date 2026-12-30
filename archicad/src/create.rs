//! Creating elements. Lengths are in metres and angles in radians.
//!
//! Anything left at `None` keeps the current setting of the element's tool in Archicad.
//! Call [`create`](Wall::create) inside [`crate::undoable()`].
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A straight wall.
#[derive(Debug, Clone, Default)]
pub struct Wall {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub height: Option<f64>,
    /// Only used by walls with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Wall {
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_wall(
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            number(self.height),
            number(self.thickness),
            story(self.story),
        ))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Column {
    pub at: (f64, f64),
    pub height: Option<f64>,
    pub angle: Option<f64>,
    pub story: Option<i16>,
}

impl Column {
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_column(
            self.at.0,
            self.at.1,
            number(self.height),
            number(self.angle),
            story(self.story),
        ))
    }
}

/// An object from the loaded libraries: furniture, equipment and so on.
#[derive(Debug, Clone, Default)]
pub struct Object<'a> {
    /// The name shown in the library. Empty places the Object tool's current one.
    pub name: &'a str,
    pub at: (f64, f64),
    pub angle: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
    /// Height above the story.
    pub level: Option<f64>,
    pub story: Option<i16>,
}

impl Object<'_> {
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_object(
            self.name,
            self.at.0,
            self.at.1,
            number(self.angle),
            number(self.width),
            number(self.depth),
            number(self.level),
            story(self.story),
        ))
    }
}

/// How "keep the tool's setting" crosses into C++.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn number(value: Option<f64>) -> f64 {
    value.unwrap_or(f64::NAN)
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
fn story(value: Option<i16>) -> f64 {
    number(value.map(f64::from))
}

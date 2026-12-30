//! Slabs, beams, roofs and zones.
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A horizontal slab.
#[derive(Debug, Clone, Default)]
pub struct Slab {
    /// At least three corners, not crossing each other. No need to repeat the first.
    pub outline: Vec<(f64, f64)>,
    /// Only used by slabs with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Height of the reference plane above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Slab {
    /// Adds the slab to the model.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_slab(
            &super::flat(&self.outline),
            super::number(self.thickness),
            super::number(self.level),
            super::story(self.story),
        ))
    }
}

/// A straight beam. Its cross section is the Beam tool's.
#[derive(Debug, Clone, Default)]
pub struct Beam {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// Height of the top of the beam above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Beam {
    /// Adds the beam to the model.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_beam(
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            super::number(self.level),
            super::story(self.story),
        ))
    }
}

/// A multi-plane roof over a footprint: it slopes up from every edge.
#[derive(Debug, Clone, Default)]
pub struct Roof {
    /// The pivot polygon, at least three corners.
    pub outline: Vec<(f64, f64)>,
    /// Slope of the roof planes, in radians. Given, the roof has one slope all the way up.
    pub slope: Option<f64>,
    /// How far the eaves reach beyond the outline.
    pub overhang: Option<f64>,
    /// Height of the eaves' pivot lines above the story.
    pub level: Option<f64>,
    /// Only used by roofs with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Roof {
    /// Adds the roof to the model.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_roof(
            &super::flat(&self.outline),
            super::number(self.slope),
            super::number(self.overhang),
            super::number(self.level),
            super::number(self.thickness),
            super::story(self.story),
        ))
    }
}

/// A zone (room).
///
/// Without an `outline`, Archicad finds the room made by the walls around `at`, and
/// creating fails if there is none on that story.
#[derive(Debug, Clone, Default)]
pub struct Zone<'a> {
    /// A point inside the room, where the zone stamp goes.
    pub at: (f64, f64),
    /// Corners of the zone, to draw it by hand instead of finding it from walls.
    pub outline: Vec<(f64, f64)>,
    /// Empty keeps the Zone tool's name.
    pub name: &'a str,
    /// Room number. Empty keeps the Zone tool's.
    pub number: &'a str,
    pub height: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Zone<'_> {
    /// Adds the zone to the model.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_zone(
            self.at.0,
            self.at.1,
            &super::flat(&self.outline),
            self.name,
            self.number,
            super::number(self.height),
            super::story(self.story),
        ))
    }
}

//! Creating elements. Lengths are in metres and angles in radians.
//!
//! Anything left at `None` (or an empty name) keeps the current setting of the element's
//! tool in Archicad: layers, pens, materials and so on come from there too. Call `create`
//! inside [`crate::undoable()`]. The [`create!`](crate::create!) macro saves writing out
//! the other fields.
//!
//! | | Types |
//! |---|---|
//! | Structure | [`Wall`], [`Column`], [`Beam`], [`Slab`], [`Roof`], [`Zone`] |
//! | In a wall | [`Window`], [`Door`] |
//! | Libraries | [`Object`] |
//! | 2D | [`Line`], [`Polyline`], [`Arc`], [`Circle`], [`Fill`], [`Text`] |
//!
//! Archicad add-ons cannot define new element types. For something of your own, build it
//! from these and mark the parts with [`composite`].
//!
//! ```no_run
//! use archicad::{create, undoable};
//!
//! fn floor() -> archicad::Result<()> {
//!     undoable!("Floor", {
//!         let outline = [(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (0.0, 4.0)];
//!         create!(Slab { outline: outline, thickness: 0.25 })?;
//!         let wall = create!(Wall { to: (5.0, 0.0) })?;
//!         create!(Window { wall: wall, position: 2.5, sill: 0.9 })?;
//!     })
//! }
//! ```
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

pub mod composite;
mod drafting;
mod opening;
mod structure;

pub use drafting::{Arc, Circle, Fill, Line, Polyline, Text};
pub use opening::{Door, Window};
pub use structure::{Beam, Roof, Slab, Zone};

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
    /// Adds the wall to the model.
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

/// A vertical column.
#[derive(Debug, Clone, Default)]
pub struct Column {
    pub at: (f64, f64),
    pub height: Option<f64>,
    pub angle: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Column {
    /// Adds the column to the model.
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
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Object<'_> {
    /// Places the object.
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

/// Points as the x, y, x, y... list that crosses into C++.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn flat(points: &[(f64, f64)]) -> Vec<f64> {
    points.iter().flat_map(|&(x, y)| [x, y]).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn points_are_flattened_in_order() {
        assert_eq!(super::flat(&[(1.0, 2.0), (3.0, 4.0)]), [1.0, 2.0, 3.0, 4.0]);
    }
}

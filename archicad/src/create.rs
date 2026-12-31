//! Creating elements. Lengths are in metres and angles in radians.
//!
//! Anything left at `None` (or an empty name) keeps the current setting of the element's
//! tool in Archicad: layers, pens, materials and so on come from there too. Call `create`
//! inside [`crate::undoable()`]. The [`create!`](crate::create!) macro saves writing out
//! the other fields.
//!
//! | | Types |
//! |---|---|
//! | Structure | [`Wall`], [`Column`], [`Beam`], [`Slab`], [`Roof`], [`Mesh`], [`Zone`] |
//! | Shells | [`Shell`] (extruded), [`RevolvedShell`], [`RuledShell`] |
//! | Facades and circulation | [`CurtainWall`], [`Stair`], [`Railing`] |
//! | In a wall or roof | [`Window`], [`Door`], [`Skylight`] |
//! | Libraries | [`Object`] |
//! | 2D | [`Line`], [`Polyline`], [`Arc`], [`Circle`], [`Fill`], [`Text`] |
//! | Annotation | [`Label`], [`LinearDimension`], [`WallThicknessDimension`], [`ElementDimension`] |
//!
//! Outlines of slabs, roofs, zones, meshes and fills can have holes. Their edges, and
//! those of polylines, profiles and reference lines, can be arcs (see [`CurvedEdge`]).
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

mod annotation;
mod assembly;
pub mod composite;
mod drafting;
mod opening;
pub(crate) mod polygon;
mod shells;
mod structure;

pub use annotation::{
    ElementDimension, Label, LinearDimension, ObjectDimension, WallThicknessDimension,
};
pub use assembly::{
    CurtainPanel, CurtainWall, Railing, RailingPattern, Stair, StairTurn, Winder, WinderMethod,
    curtain_wall_panel_types,
};
pub use drafting::{Arc, Circle, Fill, Line, Polyline, Text};
pub use opening::{Door, Skylight, Window};
pub use polygon::CurvedEdge;
pub use shells::{RevolvedShell, RuledShell};
pub use structure::{Beam, Mesh, Roof, Shell, Slab, Zone};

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

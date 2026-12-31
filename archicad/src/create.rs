//! Creating elements. Lengths are in metres and angles in radians.
//!
//! Anything left at `None` (or an empty name) keeps the current setting of the element's
//! tool in Archicad: layers, pens, materials and so on come from there too. Call `create`
//! inside [`crate::undoable()`]. The [`create!`](crate::create!) macro saves writing out
//! the other fields.
//!
//! | | Types |
//! |---|---|
//! | Structure | [`Wall`], [`PolygonWall`], [`Column`], [`Beam`], [`Slab`], [`Roof`], [`PlaneRoof`], [`Mesh`], [`Zone`] |
//! | Markers | [`Section`], [`Elevation`], [`Detail`] |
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
use crate::construction::bridge::ffi;
use crate::element::construction::{Allowed, Parts, finite, positive};
use crate::element::{Anchor, Structure, WallReferenceLine};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

mod annotation;
mod assembly;
pub mod composite;
mod drafting;
mod forms;
mod markers;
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
pub use forms::{PlaneRoof, PolygonWall};
pub use markers::{Detail, Elevation, Section};
pub use opening::{Door, Skylight, Window};
pub use polygon::CurvedEdge;
pub use shells::{RevolvedShell, RuledShell};
pub use structure::{Beam, Mesh, Roof, Shell, Slab, Zone};

/// A wall between two points, straight or curved.
#[derive(Debug, Clone, Default)]
pub struct Wall {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub height: Option<f64>,
    /// Only used by walls with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
    /// Makes the wall curved: the angle of the arc from `from` to `to`, between -2π and 2π,
    /// with the sign as in [`CurvedEdge`].
    pub arc_angle: Option<f64>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// A building material, composite or profile.
    pub structure: Option<Structure>,
    pub reference_line: Option<WallReferenceLine>,
}

impl Wall {
    /// Adds the wall to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        ends(self.from, self.to)?;
        if self
            .arc_angle
            .is_some_and(|a| !(a.abs() < std::f64::consts::TAU))
        {
            return Err(Error::Other("arc_angle must be between -2π and 2π".into()));
        }
        if self.thickness.is_some()
            && matches!(
                self.structure,
                Some(Structure::Composite(_) | Structure::Profile(_))
            )
        {
            return Err(Error::Other(
                "a composite or profile decides the thickness of a wall".into(),
            ));
        }
        let height = positive("height", self.height)?;
        let thickness = positive("thickness", self.thickness)?;
        let parts = Parts::new(
            self.layer,
            self.structure,
            // Group 0 of the reference positions: wall reference lines.
            self.reference_line.map(|r| r as i32),
            Allowed {
                composite: true,
                profile: true,
            },
        )?;
        native!(ffi::arc_construction_wall(
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            height,
            thickness,
            number(self.arc_angle),
            story(self.story),
            &parts.ffi(),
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
    /// Cross section (basic structure only). A round column takes its diameter from either.
    pub width: Option<f64>,
    pub depth: Option<f64>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// A building material or a profile.
    pub structure: Option<Structure>,
    /// The point of the cross section that lies at `at`.
    pub anchor: Option<Anchor>,
}

impl Column {
    /// Adds the column to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        if !(self.at.0.is_finite() && self.at.1.is_finite()) {
            return Err(Error::Other("coordinates must be finite numbers".into()));
        }
        section_size(self.structure, self.width, self.depth)?;
        let height = positive("height", self.height)?;
        let angle = finite("angle", self.angle)?;
        let width = positive("width", self.width)?;
        let depth = positive("depth", self.depth)?;
        let parts = Parts::new(
            self.layer,
            self.structure,
            // Group 2 of the reference positions: anchor points.
            self.anchor.map(|a| 200 + a as i32),
            Allowed {
                composite: false,
                profile: true,
            },
        )?;
        native!(ffi::arc_construction_column(
            self.at.0,
            self.at.1,
            height,
            angle,
            width,
            depth,
            story(self.story),
            &parts.ffi(),
        ))
    }
}

fn ends(from: (f64, f64), to: (f64, f64)) -> Result<()> {
    if ![from.0, from.1, to.0, to.1].iter().all(|v| v.is_finite()) || from == to {
        return Err(Error::Other(
            "the ends must be two different finite points".into(),
        ));
    }
    Ok(())
}

/// A profile brings its own size.
fn section_size(structure: Option<Structure>, a: Option<f64>, b: Option<f64>) -> Result<()> {
    if matches!(structure, Some(Structure::Profile(_))) && (a.is_some() || b.is_some()) {
        return Err(Error::Other(
            "the size of a profiled cross section cannot be set".into(),
        ));
    }
    Ok(())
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

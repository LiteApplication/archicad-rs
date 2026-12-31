//! Slabs, beams, roofs, zones, meshes and shells.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::construction::bridge::ffi;
use crate::element::construction::{Allowed, Parts, finite, positive, slope};
use crate::element::{Anchor, SlabPlane, Structure};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A horizontal slab.
///
/// ```no_run
/// use archicad::{CurvedEdge, create, undoable};
///
/// fn floor() -> archicad::Result<()> {
///     undoable!("Floor with a stair opening", {
///         create!(Slab {
///             outline: [(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)],
///             holes: [vec![(1.0, 1.0), (2.0, 1.0), (2.0, 3.0), (1.0, 3.0)]],
///             curves: [CurvedEdge::new(1, 1.0)]
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Slab {
    /// At least three corners (two with curved edges), not crossing each other. No need
    /// to repeat the first.
    pub outline: Vec<(f64, f64)>,
    /// Openings, each a list of corners inside the outline. They must not touch it or
    /// each other.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges that are arcs instead of straight.
    pub curves: Vec<CurvedEdge>,
    /// Only used by slabs with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Height of the reference plane above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// A building material or a composite.
    pub structure: Option<Structure>,
    /// Which plane of the slab `level` refers to.
    pub reference_plane: Option<SlabPlane>,
}

impl Slab {
    /// Adds the slab to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::closed(&self.outline, &self.holes, &self.curves)?;
        if self.thickness.is_some() && matches!(self.structure, Some(Structure::Composite(_))) {
            return Err(Error::Other(
                "a composite decides the thickness of a slab".into(),
            ));
        }
        let thickness = positive("thickness", self.thickness)?;
        let level = finite("level", self.level)?;
        let parts = Parts::new(
            self.layer,
            self.structure,
            // Group 1 of the reference positions: slab planes.
            self.reference_plane.map(|p| 100 + p as i32),
            Allowed {
                composite: true,
                profile: false,
            },
        )?;
        native!(ffi::arc_construction_slab(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            thickness,
            level,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

/// A straight beam.
#[derive(Debug, Clone, Default)]
pub struct Beam {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// Height of the top of the beam above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
    /// Cross section (basic structure only). A round beam takes its diameter from either.
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// A building material or a profile.
    pub structure: Option<Structure>,
    /// The point of the cross section that lies on the line from `from` to `to`.
    pub anchor: Option<Anchor>,
}

impl Beam {
    /// Adds the beam to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        super::ends(self.from, self.to)?;
        super::section_size(self.structure, self.width, self.height)?;
        let level = finite("level", self.level)?;
        let width = positive("width", self.width)?;
        let height = positive("height", self.height)?;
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
        native!(ffi::arc_construction_beam(
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            level,
            width,
            height,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

/// A multi-plane roof over a footprint: it slopes up from every edge.
#[derive(Debug, Clone, Default)]
pub struct Roof {
    /// The pivot polygon, at least three corners (two with curved edges).
    pub outline: Vec<(f64, f64)>,
    /// Openings, each a list of corners inside the outline. They must not touch it or
    /// each other.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges that are arcs instead of straight.
    pub curves: Vec<CurvedEdge>,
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
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// A building material or a composite.
    pub structure: Option<Structure>,
}

impl Roof {
    /// Adds the roof to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::closed(&self.outline, &self.holes, &self.curves)?;
        if self.overhang.is_some_and(|v| v < 0.0) {
            return Err(Error::Other("an overhang cannot be negative".into()));
        }
        let slope = slope(self.slope)?;
        let overhang = finite("overhang", self.overhang)?;
        let level = finite("level", self.level)?;
        let thickness = positive("thickness", self.thickness)?;
        let parts = Parts::new(
            self.layer,
            self.structure,
            None,
            Allowed {
                composite: true,
                profile: false,
            },
        )?;
        native!(ffi::arc_construction_roof(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            slope,
            overhang,
            level,
            thickness,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

/// A zone (room).
///
/// Without an `outline`, Archicad finds the room made by the walls around `at`, and
/// creating fails with an error if there is none on that story. Archicad opens a warning
/// dialog then, which on Windows is closed automatically; on macOS the user has to close it.
#[derive(Debug, Clone, Default)]
pub struct Zone<'a> {
    /// A point inside the room, where the zone stamp goes.
    pub at: (f64, f64),
    /// Corners of the zone, to draw it by hand instead of finding it from walls.
    pub outline: Vec<(f64, f64)>,
    /// Parts of the `outline` that do not belong to the zone. Needs an `outline`.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges of the `outline` and `holes` that are arcs. Needs an `outline`.
    pub curves: Vec<CurvedEdge>,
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
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = if self.outline.is_empty() {
            if !(self.holes.is_empty() && self.curves.is_empty()) {
                return Err(Error::Other(
                    "a zone needs an outline to have holes or curved edges".into(),
                ));
            }
            polygon::Shape::default()
        } else {
            polygon::closed(&self.outline, &self.holes, &self.curves)?
        };
        native!(native::ffi::arc_create_zone(
            self.at.0,
            self.at.1,
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            self.name,
            self.number,
            super::number(self.height),
            super::story(self.story),
        ))
    }
}

/// A terrain mesh: a surface through corners at different heights.
///
/// ```no_run
/// use archicad::{create, undoable};
///
/// fn hill() -> archicad::Result<()> {
///     undoable!("Terrain", {
///         create!(Mesh {
///             outline: [(0.0, 0.0, 0.0), (10.0, 0.0, 1.0), (10.0, 8.0, 2.5), (0.0, 8.0, 0.5)]
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    /// At least three corners as x, y and height above `level`.
    pub outline: Vec<(f64, f64, f64)>,
    /// Openings, given the same way.
    pub holes: Vec<Vec<(f64, f64, f64)>>,
    /// Edges of the `outline` and `holes` that are arcs. The corners keep their heights.
    pub curves: Vec<CurvedEdge>,
    /// Height of the mesh's base plane above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Mesh {
    /// Adds the mesh to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let (shape, heights) =
            polygon::closed_with_heights(&self.outline, &self.holes, &self.curves)?;
        native!(native::ffi::arc_create_mesh(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            &heights,
            super::number(self.level),
            super::story(self.story),
        ))
    }
}

/// An extruded shell: a profile, seen in vertical section, swept along a horizontal line.
///
/// ```no_run
/// use archicad::{CurvedEdge, create, undoable};
///
/// fn vault() -> archicad::Result<()> {
///     undoable!("Barrel vault", {
///         create!(Shell {
///             profile: [(-2.0, 0.0), (2.0, 0.0)],
///             curves: [CurvedEdge::new(0, -std::f64::consts::PI)],
///             to: (8.0, 0.0),
///             level: 3.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Shell {
    /// At least two points, as (across, up) from the start of the extrusion.
    pub profile: Vec<(f64, f64)>,
    /// Edges of the profile that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Where the extrusion starts.
    pub from: (f64, f64),
    /// Where the extrusion ends.
    pub to: (f64, f64),
    /// Height of the shell's base above the story.
    pub level: Option<f64>,
    /// Only used by shells with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Shell {
    /// Adds the shell to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.profile, &self.curves)?;
        native!(native::ffi::arc_create_shell(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            super::number(self.level),
            super::number(self.thickness),
            super::story(self.story),
        ))
    }
}

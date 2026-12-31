//! Polygonal walls and single-plane roofs.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::construction::bridge::ffi;
use crate::element::construction::{Allowed, Parts, Structure, finite, positive, slope};
use crate::{Error, Guid, Result};

/// A polygonal wall: the outline is its footprint. The reference line is the edge from the
/// first corner to the second, which must be straight.
///
/// Archicad gives polygonal walls a single building material, no composite or profile, and
/// no doors or windows can be created in them.
///
/// ```no_run
/// use archicad::{create, undoable};
///
/// fn pier() -> archicad::Result<()> {
///     undoable!("Pier", {
///         create!(PolygonWall {
///             outline: [(0.0, 0.0), (3.0, 0.0), (2.5, 0.6), (0.5, 0.6)],
///             height: 3.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct PolygonWall {
    /// At least three corners, not crossing each other. No need to repeat the first.
    pub outline: Vec<(f64, f64)>,
    /// Edges that are arcs instead of straight; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    pub height: Option<f64>,
    /// Attribute index of the building material.
    pub building_material: Option<i32>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl PolygonWall {
    /// Adds the wall to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        if self.curves.iter().any(|c| c.contour == 0 && c.edge == 0) {
            return Err(Error::Other(
                "the first edge of a polygonal wall is its reference line and must be straight"
                    .into(),
            ));
        }
        let shape = polygon::closed(&self.outline, &[], &self.curves)?;
        let edge = reference_edge(&self.outline, &shape.coords)?;
        let parts = Parts::new(
            self.layer,
            self.building_material.map(Structure::BuildingMaterial),
            None,
            Allowed {
                composite: false,
                profile: false,
            },
        )?;
        let height = positive("height", self.height)?;
        native!(ffi::arc_construction_polygon_wall(
            &shape.coords,
            &shape.arcs,
            edge,
            height,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

/// Which edge (from 1) of the turned and closed outline joins the first two corners given.
fn reference_edge(outline: &[(f64, f64)], coords: &[f64]) -> Result<i32> {
    let (a, b) = (outline[0], outline[1]);
    let corners: Vec<(f64, f64)> = coords.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    corners
        .windows(2)
        .position(|w| (w[0] == a && w[1] == b) || (w[0] == b && w[1] == a))
        .map(|i| i as i32 + 1)
        .ok_or_else(|| Error::Other("the first two corners must be different".into()))
}

/// A single-plane roof: it rises from the pivot line, to the left of it looking from
/// `pivot_from` to `pivot_to`. Swap the two to make it rise the other way.
///
/// ```no_run
/// use archicad::{create, undoable};
///
/// fn shed() -> archicad::Result<()> {
///     undoable!("Shed roof", {
///         create!(PlaneRoof {
///             outline: [(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)],
///             pivot_from: (0.0, 0.0),
///             pivot_to: (6.0, 0.0),
///             slope: 0.3,
///             level: 3.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct PlaneRoof {
    /// The footprint, at least three corners (two with curved edges).
    pub outline: Vec<(f64, f64)>,
    /// Openings, each a list of corners inside the outline.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges that are arcs instead of straight.
    pub curves: Vec<CurvedEdge>,
    pub pivot_from: (f64, f64),
    pub pivot_to: (f64, f64),
    /// In radians, less than a right angle.
    pub slope: Option<f64>,
    /// Height of the pivot line above the story.
    pub level: Option<f64>,
    /// Only used by roofs with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// A building material or a composite.
    pub structure: Option<Structure>,
    /// Attribute index of the layer.
    pub layer: Option<i32>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl PlaneRoof {
    /// Adds the roof to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let pivot = [
            self.pivot_from.0,
            self.pivot_from.1,
            self.pivot_to.0,
            self.pivot_to.1,
        ];
        if !pivot.iter().all(|v| v.is_finite()) || self.pivot_from == self.pivot_to {
            return Err(Error::Other(
                "the pivot line needs two different finite points".into(),
            ));
        }
        let shape = polygon::closed(&self.outline, &self.holes, &self.curves)?;
        let parts = Parts::new(
            self.layer,
            self.structure,
            None,
            Allowed {
                composite: true,
                profile: false,
            },
        )?;
        let slope = slope(self.slope)?;
        let level = finite("level", self.level)?;
        let thickness = positive("thickness", self.thickness)?;
        native!(ffi::arc_construction_plane_roof(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            &pivot,
            slope,
            level,
            thickness,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

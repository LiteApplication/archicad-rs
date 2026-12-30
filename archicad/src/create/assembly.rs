//! Curtain walls, stairs and railings. Everything but the line they follow comes from
//! their tool's settings.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A curtain wall along a reference line. Its grid, panels and frames are the Curtain
/// Wall tool's.
///
/// ```no_run
/// use archicad::{CurtainWall, create, undoable};
///
/// fn facade() -> archicad::Result<()> {
///     undoable!("Facade", {
///         create!(CurtainWall {
///             points: [(0.0, 0.0), (8.0, 0.0), (8.0, 5.0)],
///             height: 6.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct CurtainWall {
    /// The reference line, at least two points. Each edge becomes a segment.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    pub height: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl CurtainWall {
    /// Adds the curtain wall to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        native!(native::ffi::arc_create_curtain_wall(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::story(self.story),
        ))
    }
}

/// A stair along a baseline. Its height, steps and structure are the Stair tool's, and
/// Archicad refuses a baseline it cannot fit such a stair on.
///
/// ```no_run
/// use archicad::{Stair, create, undoable};
///
/// fn stair() -> archicad::Result<()> {
///     undoable!("Stair", {
///         create!(Stair { baseline: [(0.0, 0.0), (5.0, 0.0)] })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Stair {
    /// At least two points, from the bottom of the stair up.
    pub baseline: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Stair {
    /// Adds the stair to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.baseline, &self.curves)?;
        native!(native::ffi::arc_create_stair(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::story(self.story),
        ))
    }
}

/// A level railing along a reference line, with the Railing tool's rails and posts.
///
/// ```no_run
/// use archicad::{Railing, create, undoable};
///
/// fn balcony() -> archicad::Result<()> {
///     undoable!("Railing", {
///         create!(Railing { points: [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0)] })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Railing {
    /// The reference line, at least two points.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Railing {
    /// Adds the railing to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        native!(native::ffi::arc_create_railing(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::story(self.story),
        ))
    }
}

//! Curtain walls, stairs and railings. Whatever is not given here comes from their tool's
//! settings.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A curtain wall along a reference line. Its panels, frames and the layout of its grid
/// are the Curtain Wall tool's.
///
/// ```no_run
/// use archicad::{CurtainWall, create, undoable};
///
/// fn facade() -> archicad::Result<()> {
///     undoable!("Facade", {
///         create!(CurtainWall {
///             points: [(0.0, 0.0), (8.0, 0.0), (8.0, 5.0)],
///             height: 6.0,
///             column_widths: [1.2],
///             row_heights: [2.2, 0.8]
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
    /// Height of the base above the story.
    pub level: Option<f64>,
    /// Widths of the columns of the grid, repeated along the reference line. The panels and
    /// frames are the tool's, repeated if there are more columns than it has. Empty keeps
    /// the tool's columns.
    pub column_widths: Vec<f64>,
    /// Heights of the rows of the grid, repeated upwards; like `column_widths`.
    pub row_heights: Vec<f64>,
    /// Which side of the reference line the curtain wall faces.
    pub flipped: Option<bool>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl CurtainWall {
    /// Adds the curtain wall to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        positive("height", self.height)?;
        finite("level", self.level)?;
        for &width in &self.column_widths {
            positive("a column width", Some(width))?;
        }
        for &height in &self.row_heights {
            positive("a row height", Some(height))?;
        }
        native!(native::ffi::arc_create_curtain_wall(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::number(self.level),
            &self.column_widths,
            &self.row_heights,
            super::number(self.flipped.map(|f| f64::from(u8::from(f)))),
            super::story(self.story),
        ))
    }
}

/// A stair along a baseline. What is not given, and the structure, are the Stair tool's.
/// Archicad refuses a stair that does not fit its baseline or the rules set in the tool.
///
/// Archicad chooses the steps itself, within those rules. A `tread_depth`, `riser_height`
/// or `step_count` given here replaces the rule for that size, and the rules that combine
/// riser and going. It may still not follow a `riser_height` or `step_count`: then
/// `create` returns an error and adds nothing.
///
/// `height`, `step_count` and `riser_height` depend on each other: give one or two of
/// them. A height given here, directly or as `step_count` times `riser_height`, unlinks
/// the top of the stair from its story.
///
/// ```no_run
/// use archicad::{Stair, create, undoable};
///
/// fn stair() -> archicad::Result<()> {
///     undoable!("Stair", {
///         create!(Stair {
///             baseline: [(0.0, 0.0), (5.0, 0.0)],
///             height: 3.0,
///             width: 1.2,
///             tread_depth: 0.28
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Stair {
    /// At least two points, from the bottom of the stair up.
    pub baseline: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Total height, from the bottom of the stair to its top.
    pub height: Option<f64>,
    /// Width of the flight.
    pub width: Option<f64>,
    /// Number of risers.
    pub step_count: Option<u32>,
    pub riser_height: Option<f64>,
    /// The going of each step.
    pub tread_depth: Option<f64>,
    /// Height of the bottom of the stair above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Stair {
    /// Adds the stair to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.baseline, &self.curves)?;
        positive("height", self.height)?;
        positive("width", self.width)?;
        positive("riser_height", self.riser_height)?;
        positive("tread_depth", self.tread_depth)?;
        finite("level", self.level)?;
        let steps = i32::try_from(self.step_count.unwrap_or(0))
            .ok()
            .filter(|_| self.step_count != Some(0))
            .ok_or_else(|| Error::Other("step_count is out of range".into()))?;
        if let (Some(height), Some(count), Some(riser)) =
            (self.height, self.step_count, self.riser_height)
            && (f64::from(count) * riser - height).abs() > 1e-3
        {
            return Err(Error::Other(
                "height is not step_count times riser_height".into(),
            ));
        }
        native!(native::ffi::arc_create_stair(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::number(self.width),
            steps,
            super::number(self.riser_height),
            super::number(self.tread_depth),
            super::number(self.level),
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
///         create!(Railing {
///             points: [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0)],
///             height: 1.1
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Railing {
    /// The reference line, at least two points.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Height of the railing above its reference line.
    pub height: Option<f64>,
    /// Height of the reference line above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Railing {
    /// Adds the railing to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        positive("height", self.height)?;
        finite("level", self.level)?;
        native!(native::ffi::arc_create_railing(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::number(self.level),
            super::story(self.story),
        ))
    }
}

fn finite(name: &str, value: Option<f64>) -> Result<()> {
    match value {
        Some(v) if !v.is_finite() => Err(Error::Other(format!("{name} must be a finite number"))),
        _ => Ok(()),
    }
}

fn positive(name: &str, value: Option<f64>) -> Result<()> {
    match value {
        Some(v) if !(v > 0.0 && v.is_finite()) => {
            Err(Error::Other(format!("{name} must be greater than 0")))
        }
        _ => Ok(()),
    }
}

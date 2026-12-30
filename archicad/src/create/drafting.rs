//! 2D elements. They go on the floor plan (or the open 2D window).
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A straight 2D line.
#[derive(Debug, Clone, Default)]
pub struct Line {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Line {
    /// Draws the line.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_line(
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            super::story(self.story),
        ))
    }
}

/// Connected straight segments and arcs, as one element.
#[derive(Debug, Clone, Default)]
pub struct Polyline {
    /// At least two. Repeat the first at the end to close it.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs instead of straight; their `contour` is 0. Edge `n` runs from
    /// point `n` to point `n + 1`.
    pub curves: Vec<CurvedEdge>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Polyline {
    /// Draws the polyline.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        native!(native::ffi::arc_create_polyline(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::story(self.story),
        ))
    }
}

/// A circular arc, counterclockwise from `begin` to `end`.
#[derive(Debug, Clone, Default)]
pub struct Arc {
    pub center: (f64, f64),
    pub radius: f64,
    /// Start angle in radians, from the x axis.
    pub begin: f64,
    /// End angle in radians.
    pub end: f64,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Arc {
    /// Draws the arc.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_arc(
            false,
            self.center.0,
            self.center.1,
            self.radius,
            self.begin,
            self.end,
            super::story(self.story),
        ))
    }
}

/// A full circle.
#[derive(Debug, Clone, Default)]
pub struct Circle {
    pub center: (f64, f64),
    pub radius: f64,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Circle {
    /// Draws the circle.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_arc(
            true,
            self.center.0,
            self.center.1,
            self.radius,
            0.0,
            0.0,
            super::story(self.story),
        ))
    }
}

/// A 2D fill (hatch), with the Fill tool's pattern.
#[derive(Debug, Clone, Default)]
pub struct Fill {
    /// At least three corners (two with curved edges), not crossing each other. No need
    /// to repeat the first.
    pub outline: Vec<(f64, f64)>,
    /// Openings, each a list of corners inside the outline.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges that are arcs instead of straight.
    pub curves: Vec<CurvedEdge>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Fill {
    /// Draws the fill.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::closed(&self.outline, &self.holes, &self.curves)?;
        native!(native::ffi::arc_create_fill(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::story(self.story),
        ))
    }
}

/// A text block, anchored as the Text tool is set.
/// Lines break only at `\n`.
#[derive(Debug, Clone, Default)]
pub struct Text<'a> {
    pub at: (f64, f64),
    pub content: &'a str,
    /// Character height in millimetres on paper.
    pub size: Option<f64>,
    pub angle: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Text<'_> {
    /// Places the text.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_text(
            self.at.0,
            self.at.1,
            self.content,
            super::number(self.size),
            super::number(self.angle),
            super::story(self.story),
        ))
    }
}

//! Outlines with holes and curved edges, turned into the form Archicad stores.
use crate::{Error, Result};
use std::f64::consts::TAU;

/// Makes one edge of an outline, a hole or a profile a circular arc.
///
/// Edge `n` runs from corner `n` to corner `n + 1` (the last one of an outline back to
/// corner 0), counting the corners as you listed them.
///
/// ```
/// use archicad::CurvedEdge;
///
/// // A half circle on the first edge of the outline, and one in the first hole.
/// let curves = [
///     CurvedEdge::new(0, std::f64::consts::PI),
///     CurvedEdge::new(2, 0.5).in_hole(0),
/// ];
/// assert_eq!(curves[1].contour, 1);
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CurvedEdge {
    /// 0 for the outline, 1 for the first hole, 2 for the second and so on.
    pub contour: usize,
    /// The corner the edge starts at, from 0.
    pub edge: usize,
    /// The angle of the arc in radians, between -2π and 2π. Positive turns counterclockwise
    /// from the start of the edge to its end, so the arc bulges to the right of that line.
    pub angle: f64,
}

impl CurvedEdge {
    /// A curved edge of the outline.
    pub fn new(edge: usize, angle: f64) -> Self {
        Self {
            contour: 0,
            edge,
            angle,
        }
    }

    /// The same edge, in the hole with this index (from 0).
    pub fn in_hole(self, hole: usize) -> Self {
        Self {
            contour: hole + 1,
            ..self
        }
    }
}

/// What crosses into C++: the contours one after the other.
#[cfg_attr(not(archicad_native), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct Shape {
    /// x, y, x, y...; a closed contour repeats its first corner.
    pub coords: Vec<f64>,
    /// The position (from 1) of the last corner of each contour.
    pub ends: Vec<i32>,
    /// First corner, second corner (positions from 1) and angle of each arc.
    pub arcs: Vec<f64>,
}

type Point = (f64, f64, f64);

fn error<T>(message: &str) -> Result<T> {
    Err(Error::Other(message.into()))
}

/// The angle of every edge of one contour; 0 where it is straight.
fn angles(curves: &[CurvedEdge], contour: usize, edges: usize) -> Result<Vec<f64>> {
    let mut angles = vec![0.0; edges];
    for curve in curves.iter().filter(|c| c.contour == contour) {
        let Some(angle) = angles.get_mut(curve.edge) else {
            return error("a curved edge names an edge that does not exist");
        };
        if !(curve.angle.abs() > 0.0 && curve.angle.abs() < TAU) {
            return error("the angle of a curved edge must be between -2π and 2π, and not 0");
        }
        if *angle != 0.0 {
            return error("an edge is curved twice");
        }
        *angle = curve.angle;
    }
    Ok(angles)
}

/// Twice the area, positive when counterclockwise.
fn twice_area(points: &[Point], angles: &[f64]) -> f64 {
    let mut sum = 0.0;
    for (i, (p, &angle)) in points.iter().zip(angles).enumerate() {
        let q = points[(i + 1) % points.len()];
        sum += p.0 * q.1 - q.0 * p.1;
        if angle != 0.0 {
            // The sliver between the arc and its chord.
            let chord = (q.0 - p.0).hypot(q.1 - p.1);
            let radius = chord / (2.0 * (angle / 2.0).sin());
            sum += radius * radius * (angle - angle.sin());
        }
    }
    sum
}

impl Shape {
    fn push(&mut self, heights: &mut Vec<f64>, points: &[Point], angles: &[f64]) {
        let first = self.coords.len() / 2 + 1;
        for p in points {
            self.coords.extend([p.0, p.1]);
            heights.push(p.2);
        }
        let end = self.coords.len() / 2;
        for (i, &angle) in angles.iter().enumerate() {
            if angle != 0.0 {
                self.arcs
                    .extend([(first + i) as f64, (first + i + 1) as f64, angle]);
            }
        }
        self.ends.push(end as i32);
    }

    /// Adds a closed contour, turned the way Archicad wants it.
    fn push_closed(
        &mut self,
        heights: &mut Vec<f64>,
        mut points: Vec<Point>,
        curves: &[CurvedEdge],
        contour: usize,
    ) -> Result<()> {
        let repeated = match (points.first(), points.last()) {
            (Some(a), Some(b)) => points.len() > 1 && (a.0, a.1) == (b.0, b.1),
            _ => false,
        };
        if repeated {
            points.pop();
        }
        let n = points.len();
        let mut angles = angles(curves, contour, n)?;
        let curved = angles.iter().any(|&a| a != 0.0);
        if n < 2 || (n == 2 && !curved) {
            return error("an outline or hole needs at least three corners");
        }
        if points
            .iter()
            .any(|p| ![p.0, p.1, p.2].iter().all(|v| v.is_finite()))
        {
            return error("coordinates must be finite numbers");
        }
        // Outlines go counterclockwise and holes clockwise.
        if (twice_area(&points, &angles) < 0.0) == (contour == 0) {
            points.reverse();
            angles = (0..n).map(|k| -angles[(2 * n - 2 - k) % n]).collect();
        }
        points.push(points[0]);
        self.push(heights, &points, &angles);
        Ok(())
    }
}

fn check_contours(curves: &[CurvedEdge], contours: usize) -> Result<()> {
    if curves.iter().any(|c| c.contour >= contours) {
        return error("a curved edge names a hole that does not exist");
    }
    Ok(())
}

fn level(points: &[(f64, f64)]) -> Vec<Point> {
    points.iter().map(|&(x, y)| (x, y, 0.0)).collect()
}

/// An outline with its holes.
pub(crate) fn closed(
    outline: &[(f64, f64)],
    holes: &[Vec<(f64, f64)>],
    curves: &[CurvedEdge],
) -> Result<Shape> {
    check_contours(curves, holes.len() + 1)?;
    let mut shape = Shape::default();
    let mut heights = Vec::new();
    shape.push_closed(&mut heights, level(outline), curves, 0)?;
    for (i, hole) in holes.iter().enumerate() {
        shape.push_closed(&mut heights, level(hole), curves, i + 1)?;
    }
    Ok(shape)
}

/// The same for corners with a height each, which come back in the order of the corners.
pub(super) fn closed_with_heights(
    outline: &[(f64, f64, f64)],
    holes: &[Vec<(f64, f64, f64)>],
    curves: &[CurvedEdge],
) -> Result<(Shape, Vec<f64>)> {
    check_contours(curves, holes.len() + 1)?;
    let mut shape = Shape::default();
    let mut heights = Vec::new();
    shape.push_closed(&mut heights, outline.to_vec(), curves, 0)?;
    for (i, hole) in holes.iter().enumerate() {
        shape.push_closed(&mut heights, hole.clone(), curves, i + 1)?;
    }
    Ok((shape, heights))
}

/// An open chain of edges.
pub(crate) fn open(points: &[(f64, f64)], curves: &[CurvedEdge]) -> Result<Shape> {
    if points.len() < 2 {
        return error("a line of edges needs at least two points");
    }
    if points.iter().any(|p| !(p.0.is_finite() && p.1.is_finite())) {
        return error("coordinates must be finite numbers");
    }
    check_contours(curves, 1)?;
    let angles = angles(curves, 0, points.len() - 1)?;
    let mut shape = Shape::default();
    shape.push(&mut Vec::new(), &level(points), &angles);
    Ok(shape)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn outlines_turn_counterclockwise_and_keep_their_arcs() {
        // Clockwise, with its first edge curved.
        let outline = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)];
        let shape = closed(&outline, &[], &[CurvedEdge::new(0, 0.5)]).unwrap();
        assert_eq!(
            shape.coords,
            [1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]
        );
        assert_eq!(shape.ends, [5]);
        // Still between (0, 1) and (0, 0), now walked the other way.
        assert_eq!(shape.arcs, [3.0, 4.0, -0.5]);
    }

    #[test]
    fn holes_turn_clockwise() {
        let outline = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let hole = vec![(1.0, 1.0), (2.0, 1.0), (2.0, 2.0)];
        let shape = closed(&outline, &[hole], &[]).unwrap();
        assert_eq!(shape.ends, [5, 9]);
        assert_eq!(shape.coords[10..], [2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 2.0, 2.0]);
    }

    #[test]
    fn two_arcs_make_a_circle() {
        let curves = [CurvedEdge::new(0, PI), CurvedEdge::new(1, PI)];
        let shape = closed(&[(0.0, 0.0), (2.0, 0.0)], &[], &curves).unwrap();
        assert_eq!(shape.ends, [3]);
        assert_eq!(shape.arcs, [1.0, 2.0, PI, 2.0, 3.0, PI]);
    }

    #[test]
    fn heights_stay_with_their_corners_when_turned() {
        // Clockwise, so it is turned around.
        let outline = [(0.0, 0.0, 1.0), (0.0, 1.0, 2.0), (1.0, 1.0, 3.0)];
        let (shape, heights) =
            closed_with_heights(&outline, &[], &[CurvedEdge::new(0, 0.5)]).unwrap();
        assert_eq!(heights, [3.0, 2.0, 1.0, 3.0]);
        assert_eq!(shape.arcs, [2.0, 3.0, -0.5]);
    }

    #[test]
    fn mistakes_are_refused() {
        let outline = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)];
        assert!(closed(&outline[..2], &[], &[]).is_err());
        assert!(closed(&outline, &[], &[CurvedEdge::new(3, 1.0)]).is_err());
        assert!(closed(&outline, &[], &[CurvedEdge::new(0, 1.0).in_hole(0)]).is_err());
        assert!(closed(&outline, &[], &[CurvedEdge::new(0, 7.0)]).is_err());
        assert!(open(&outline[..1], &[]).is_err());
    }
}

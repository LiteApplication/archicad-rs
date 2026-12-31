//! The 2D geometry Archicad draws: what elements look like on the floor plan, story level
//! lines, layout numbering grids and the areas taken out of zones.
//!
//! Archicad hands these out one callback at a time; here they are collected into lists.
//! Coordinates are `(x, y)` in metres and angles in radians.
//!
//! ```no_run
//! use archicad::drawing::{self, Shape};
//!
//! fn line_count() -> archicad::Result<()> {
//!     for guid in archicad::selection()? {
//!         let lines = drawing::of_element(guid)?
//!             .into_iter()
//!             .filter(|p| matches!(p.shape, Shape::Line { .. }))
//!             .count();
//!         archicad::report!("{guid}: {lines} line(s)")?;
//!     }
//!     Ok(())
//! }
//! ```
#[cfg(archicad_native)]
mod bridge;

#[cfg(not(archicad_native))]
use crate::Error;
use crate::{Guid, Result};

pub type Point = (f64, f64);

/// A curved edge: the stretch from point `from` to point `to` (indices into the points of
/// its shape) is an arc spanning `angle`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvedEdge {
    pub from: usize,
    pub to: usize,
    pub angle: f64,
}

/// An outline, possibly with holes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Polygon {
    /// All points. Each contour repeats its first point at its end.
    pub points: Vec<Point>,
    /// Where each contour ends in `points` (exclusive). The first is the outline, the others
    /// are holes.
    pub contour_ends: Vec<usize>,
    pub curves: Vec<CurvedEdge>,
}

impl Polygon {
    /// The points of each contour.
    pub fn contours(&self) -> impl Iterator<Item = &[Point]> {
        let mut start = 0;
        self.contour_ends.iter().map(move |&end| {
            let end = end.clamp(start, self.points.len());
            let contour = &self.points[start..end];
            start = end;
            contour
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A hotspot or marker.
    Point(Point),
    Line {
        from: Point,
        to: Point,
    },
    /// An arc of a circle or an ellipse.
    Arc {
        center: Point,
        radius: f64,
        begin: f64,
        end: f64,
        /// Rotation of the ellipse's main axis.
        angle: f64,
        /// Ratio of the ellipse's axes; 1 for a circle.
        ratio: f64,
        /// A full circle or ellipse.
        whole: bool,
    },
    Text {
        at: Point,
        text: String,
        angle: f64,
        height_mm: f64,
    },
    Polyline {
        points: Vec<Point>,
        curves: Vec<CurvedEdge>,
    },
    Triangle {
        corners: [Point; 3],
        filled: bool,
    },
    Polygon {
        polygon: Polygon,
        filled: bool,
    },
}

/// One drawing primitive.
#[derive(Debug, Clone, PartialEq)]
pub struct Primitive {
    pub pen: i32,
    /// Attribute index of the layer.
    pub layer: i32,
    pub shape: Shape,
}

/// A line of a layout's numbering grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLine {
    pub from: Point,
    pub to: Point,
    pub pen: i32,
    /// Attribute index of the line type.
    pub line_type: i32,
}

/// Why an area is taken out of a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReductionKind {
    Wall,
    Column,
    Fill,
    LowCeiling,
    Other,
}

/// An area that reduces the area of a zone.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomReduction {
    pub kind: ReductionKind,
    /// How much of the polygon's area is subtracted.
    pub percent: i16,
    /// Area of the polygon in square metres.
    pub area: f64,
    pub polygon: Polygon,
}

/// The drawing primitives of an element, as seen in the current window.
pub fn of_element(guid: Guid) -> Result<Vec<Primitive>> {
    #[cfg(archicad_native)]
    {
        Ok(convert(bridge::ffi::arc_drawing_element(&guid)?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// How [`of_element_with`] draws an element.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShapeOptions {
    /// Passed on as the DevKit's `dontClip`.
    pub dont_clip: bool,
    /// Draw as on every story rather than only the current one (`allStories`).
    pub all_stories: bool,
}

/// Like [`of_element`], with control over clipping and stories.
pub fn of_element_with(guid: Guid, options: ShapeOptions) -> Result<Vec<Primitive>> {
    #[cfg(archicad_native)]
    {
        Ok(convert(bridge::ffi::arc_drawing_element_with(
            &guid,
            options.dont_clip,
            options.all_stories,
        )?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// How a library part looks on the floor plan, given its library index. With the `instance` of
/// a placed element its parameters are used, otherwise the part's default ones.
///
/// Only parts that can be placed on the floor plan can be drawn: objects, lamps, doors,
/// windows, zone stamps and symbol labels.
pub fn of_library_part(index: i32, instance: Option<Guid>) -> Result<Vec<Primitive>> {
    #[cfg(archicad_native)]
    {
        Ok(convert(bridge::ffi::arc_drawing_library_part(
            index,
            &instance.unwrap_or(Guid::NULL),
        )?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// The story level lines of the section or elevation in the current window. Archicad only
/// hands them out when its Story Levels are set to show on screen and on print.
pub fn story_levels() -> Result<Vec<Primitive>> {
    #[cfg(archicad_native)]
    {
        Ok(convert(bridge::ffi::arc_drawing_story_levels()?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// The numbering grid lines of the current layout.
pub fn grid_lines() -> Result<Vec<GridLine>> {
    #[cfg(archicad_native)]
    {
        Ok(bridge::ffi::arc_drawing_grid_lines()?
            .into_iter()
            .map(|l| GridLine {
                from: (l.x1, l.y1),
                to: (l.x2, l.y2),
                pen: l.pen,
                line_type: l.line_type,
            })
            .collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// The areas that reduce the area of a zone.
pub fn room_reductions(zone: Guid) -> Result<Vec<RoomReduction>> {
    #[cfg(archicad_native)]
    {
        Ok(bridge::ffi::arc_drawing_room_reductions(&zone)?
            .into_iter()
            .map(|r| RoomReduction {
                kind: match r.kind {
                    2 => ReductionKind::Wall,
                    3 => ReductionKind::Column,
                    4 => ReductionKind::Fill,
                    5 => ReductionKind::LowCeiling,
                    _ => ReductionKind::Other,
                },
                percent: r.percent,
                area: r.area,
                polygon: polygon(&r.coords, &r.ends, &r.arcs),
            })
            .collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// `[x, y, x, y, ...]` as points.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn points(coords: &[f64]) -> Vec<Point> {
    let (pairs, _) = coords.as_chunks::<2>();
    pairs.iter().map(|&[x, y]| (x, y)).collect()
}

/// `[from, to, angle, ...]`, with Archicad's indices, which count from 1.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn curves(arcs: &[f64]) -> Vec<CurvedEdge> {
    let index = |i: f64| (i as usize).saturating_sub(1);
    let (triples, _) = arcs.as_chunks::<3>();
    triples
        .iter()
        .map(|&[from, to, angle]| CurvedEdge {
            from: index(from),
            to: index(to),
            angle,
        })
        .collect()
}

/// `ends` holds the index, counting from 1, of the last point of each contour.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn polygon(coords: &[f64], ends: &[i32], arcs: &[f64]) -> Polygon {
    Polygon {
        points: points(coords),
        contour_ends: ends
            .iter()
            .map(|&e| usize::try_from(e).unwrap_or(0))
            .collect(),
        curves: curves(arcs),
    }
}

#[cfg(archicad_native)]
fn convert(raw: Vec<bridge::ffi::RawPrimitive>) -> Vec<Primitive> {
    raw.into_iter()
        .filter_map(|p| {
            let n = |i: usize| p.numbers.get(i).copied().unwrap_or(0.0);
            let shape = match p.kind {
                1 => Shape::Point((n(0), n(1))),
                2 => Shape::Line {
                    from: (n(0), n(1)),
                    to: (n(2), n(3)),
                },
                3 => Shape::Arc {
                    center: (n(0), n(1)),
                    radius: n(2),
                    begin: n(3),
                    end: n(4),
                    angle: n(5),
                    ratio: n(6),
                    whole: p.flag,
                },
                4 => Shape::Text {
                    at: (n(0), n(1)),
                    angle: n(2),
                    height_mm: n(3),
                    text: p.text,
                },
                5 => Shape::Polyline {
                    points: points(&p.coords),
                    curves: curves(&p.arcs),
                },
                6 => Shape::Triangle {
                    corners: [(n(0), n(1)), (n(2), n(3)), (n(4), n(5))],
                    filled: p.flag,
                },
                7 => Shape::Polygon {
                    polygon: polygon(&p.coords, &p.ends, &p.arcs),
                    filled: p.flag,
                },
                _ => return None,
            };
            Some(Primitive {
                pen: p.pen,
                layer: p.layer,
                shape,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Error;

    #[test]
    fn contours_are_split() {
        let coords: Vec<f64> = (0..14).map(f64::from).collect();
        let polygon = polygon(&coords, &[4, 7], &[1.0, 2.0, 0.5]);
        let lengths: Vec<usize> = polygon.contours().map(<[_]>::len).collect();
        assert_eq!(lengths, [4, 3]);
        assert_eq!(polygon.points[1], (2.0, 3.0));
        assert_eq!(
            polygon.curves,
            [CurvedEdge {
                from: 0,
                to: 1,
                angle: 0.5
            }]
        );
    }

    #[test]
    fn bad_contour_ends_do_not_panic() {
        let polygon = polygon(&[0.0, 0.0], &[5, -1], &[]);
        assert_eq!(polygon.contours().count(), 2);
    }

    #[test]
    fn needs_a_host() {
        if cfg!(not(archicad_native)) {
            assert_eq!(of_element(Guid::NULL), Err(Error::NoHost));
            assert_eq!(grid_lines(), Err(Error::NoHost));
        }
    }
}

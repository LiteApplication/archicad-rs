//! Reading effects back: properties, the drawing on the floor plan, and shared helpers.
use std::f64::consts::TAU;

use archicad::drawing::{self, Primitive, Shape, ShapeOptions};
use archicad::organize::{self, LibraryPart, PartKind, Place};
use archicad::properties::{self, Value, ValueType};
use archicad::{Error, Guid, Result, project, undoable};

use super::near;
use crate::harness::ensure;

pub type Bounds = ((f64, f64), (f64, f64));

/// Runs a model change in its own undo step.
pub fn edit(body: impl FnOnce() -> Result<()>) -> Result<()> {
    undoable("Self test edit", body)
}

/// Every number among an element's properties. Their names follow the language of Archicad,
/// so checks look for values instead.
pub fn numbers(guid: Guid) -> Result<Vec<(Guid, f64)>> {
    let mut out = Vec::new();
    for d in properties::definitions(guid)? {
        if d.value_type == ValueType::Number
            && !d.list
            && let Ok(Some(Value::Number(v))) = properties::get(guid, d.id)
        {
            out.push((d.id, v));
        }
    }
    Ok(out)
}

pub fn has_number(guid: Guid, value: f64) -> Result<bool> {
    Ok(numbers(guid)?.iter().any(|&(_, v)| near(v, value)))
}

/// Whether some property has this whole number or text.
pub fn has_value(guid: Guid, value: &Value) -> Result<bool> {
    Ok(properties::definitions(guid)?
        .iter()
        .any(|d| matches!(properties::get(guid, d.id), Ok(Some(ref v)) if v == value)))
}

/// Whether some property grew by `delta` from one reading to the other, as an elevation does
/// when the element is raised. The readings may be of two elements of one type.
pub fn shifted(before: &[(Guid, f64)], after: &[(Guid, f64)], delta: f64) -> bool {
    before.iter().any(|&(id, a)| {
        after
            .iter()
            .any(|&(other, b)| id == other && near(b - a, delta))
    })
}

/// What Archicad draws for an element on the floor plan, whatever story it is on.
pub fn drawn(guid: Guid) -> Result<Vec<Primitive>> {
    drawing::of_element_with(
        guid,
        ShapeOptions {
            dont_clip: true,
            all_stories: true,
        },
    )
}

pub fn has_arc(shapes: &[Primitive]) -> bool {
    shapes.iter().any(|p| match &p.shape {
        Shape::Arc { .. } => true,
        Shape::Polyline { curves, .. } => !curves.is_empty(),
        Shape::Polygon { polygon, .. } => !polygon.curves.is_empty(),
        _ => false,
    })
}

/// The points of a drawing, with some along its arcs.
pub fn points(shapes: &[Primitive]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    // The middle of an arc from a to b; a positive angle bulges to the right.
    let middle = |a: (f64, f64), b: (f64, f64), angle: f64| {
        let s = (angle / 4.0).tan() / 2.0;
        (
            (a.0 + b.0) / 2.0 + (b.1 - a.1) * s,
            (a.1 + b.1) / 2.0 - (b.0 - a.0) * s,
        )
    };
    for p in shapes {
        match &p.shape {
            Shape::Point(at) => out.push(*at),
            Shape::Text { at, .. } => out.push(*at),
            Shape::Line { from, to } => out.extend([*from, *to]),
            Shape::Triangle { corners, .. } => out.extend_from_slice(corners),
            Shape::Polyline { points, curves } => {
                out.extend_from_slice(points);
                for c in curves {
                    if let (Some(&a), Some(&b)) = (points.get(c.from), points.get(c.to)) {
                        out.push(middle(a, b, c.angle));
                    }
                }
            }
            Shape::Polygon { polygon, .. } => {
                out.extend_from_slice(&polygon.points);
                for c in &polygon.curves {
                    let ends = (polygon.points.get(c.from), polygon.points.get(c.to));
                    if let (Some(&a), Some(&b)) = ends {
                        out.push(middle(a, b, c.angle));
                    }
                }
            }
            Shape::Arc {
                center,
                radius,
                begin,
                end,
                angle,
                ratio,
                whole,
            } => {
                let sweep = if *whole {
                    TAU
                } else {
                    (end - begin).rem_euclid(TAU)
                };
                let (sin, cos) = angle.sin_cos();
                for k in 0..=16 {
                    let a = begin + sweep * f64::from(k) / 16.0;
                    let (u, v) = (radius * a.cos(), radius * ratio * a.sin());
                    out.push((center.0 + u * cos - v * sin, center.1 + u * sin + v * cos));
                }
            }
        }
    }
    out
}

/// The corners of what is drawn for an element.
pub fn bounds(guid: Guid) -> Result<Bounds> {
    points(&drawn(guid)?)
        .into_iter()
        .map(|p| (p, p))
        .reduce(|(a, b), (c, d)| ((a.0.min(c.0), a.1.min(c.1)), (b.0.max(d.0), b.1.max(d.1))))
        .ok_or_else(|| Error::Other(format!("nothing is drawn for {guid}")))
}

pub fn center(guid: Guid) -> Result<(f64, f64)> {
    let (min, max) = bounds(guid)?;
    Ok(((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0))
}

/// Fails unless the drawing covers this rectangle, give or take `slack` on every side.
pub fn covers(guid: Guid, min: (f64, f64), max: (f64, f64), slack: f64) -> Result<()> {
    let (a, b) = bounds(guid)?;
    ensure!(
        (a.0 - min.0).abs() < slack
            && (a.1 - min.1).abs() < slack
            && (b.0 - max.0).abs() < slack
            && (b.1 - max.1).abs() < slack,
        "drawn from {a:?} to {b:?}, expected {min:?} to {max:?}"
    );
    Ok(())
}

/// The placeable library parts of a kind.
pub fn parts(kind: PartKind) -> Result<Vec<LibraryPart>> {
    Ok(organize::library_parts()?
        .into_iter()
        .filter(|p| p.kind == kind && p.placeable && !p.missing && !p.name.is_empty())
        .collect())
}

/// Runs with the index of a story other than the current one, adding one for the time being
/// when the project has no other.
pub fn with_other_story(body: impl FnOnce(i16) -> Result<()>) -> Result<()> {
    let shown = project::current_story()?.index;
    let existing = project::stories()?
        .iter()
        .map(|s| s.index)
        .find(|&i| i != shown);
    let other = match existing {
        Some(index) => index,
        None => {
            organize::add_story(Place::Above(shown), "Self test", 3.0)?;
            shown + 1
        }
    };
    let result = body(other);
    if existing.is_none() {
        organize::delete_story(other)?;
    }
    organize::go_to_story(shown)?;
    result
}

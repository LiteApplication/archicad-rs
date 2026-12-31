//! What the drawing primitives of different elements and library parts look like.

use std::f64::consts::{FRAC_PI_2, TAU};

use archicad::drawing::{self, Primitive, Shape};
use archicad::{CurvedEdge, Error, Guid, Result, create, element, organize, undoable};

use super::{near, rectangle};
use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("drawing: circles and arcs", || arcs(spot));
    let spot = t.spot();
    t.test("drawing: fills with holes and curves", || fills(spot));
    let spot = t.spot();
    t.test("drawing: library parts", || library_parts(spot));
}

fn arcs((x, y): (f64, f64)) -> Result<()> {
    let (mut circle, mut arc) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest arcs", {
        circle = create!(Circle {
            center: (x + 3.0, y + 3.0),
            radius: 2.0
        })?;
        arc = create!(Arc {
            center: (x + 9.0, y + 3.0),
            radius: 1.5,
            begin: 0.0,
            end: FRAC_PI_2
        })?;
    })?;
    let drawn = drawing::of_element(circle)?;
    ensure!(
        drawn.iter().any(
            |p| matches!(p.shape, Shape::Arc { center, radius, ratio, whole: true, .. }
            if near(center, (x + 3.0, y + 3.0)) && (radius - 2.0).abs() < 1e-6
                && (ratio - 1.0).abs() < 1e-6)
        ),
        "circle: {drawn:?}"
    );
    let layer = element::info(circle)?.layer;
    ensure!(
        drawn.iter().all(|p| p.layer == layer && p.pen > 0),
        "layer {layer}: {drawn:?}"
    );
    let drawn = drawing::of_element(arc)?;
    ensure!(
        drawn.iter().any(
            |p| matches!(p.shape, Shape::Arc { center, radius, begin, end, whole: false, .. }
            if near(center, (x + 9.0, y + 3.0)) && (radius - 1.5).abs() < 1e-6
                && ((end - begin).rem_euclid(TAU) - FRAC_PI_2).abs() < 1e-6)
        ),
        "arc: {drawn:?}"
    );
    Ok(())
}

/// Every point of the shapes that have corners.
fn corners(drawn: &[Primitive]) -> Vec<(f64, f64)> {
    let mut all = Vec::new();
    for primitive in drawn {
        match &primitive.shape {
            Shape::Line { from, to } => all.extend([*from, *to]),
            Shape::Polyline { points, .. } => all.extend(points),
            Shape::Triangle { corners, .. } => all.extend(corners),
            Shape::Polygon { polygon, .. } => all.extend(&polygon.points),
            _ => {}
        }
    }
    all
}

fn fills((x, y): (f64, f64)) -> Result<()> {
    let outline = rectangle(x, y, 6.0, 4.0);
    let hole = rectangle(x + 1.0, y + 1.0, 1.0, 1.0);
    let (mut holed, mut curved) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest fills", {
        holed = create!(Fill {
            outline: outline.clone(),
            holes: vec![hole.clone()]
        })?;
        curved = create!(Fill {
            outline: rectangle(x + 9.0, y, 4.0, 3.0),
            curves: vec![CurvedEdge::new(0, 1.0)]
        })?;
    })?;
    let drawn = drawing::of_element(holed)?;
    let points = corners(&drawn);
    for corner in outline.iter().chain(&hole) {
        ensure!(
            points.iter().any(|&p| near(p, *corner)),
            "{corner:?} is not drawn: {drawn:?}"
        );
    }
    for primitive in &drawn {
        if let Shape::Polygon { polygon, .. } = &primitive.shape {
            let contours: Vec<_> = polygon.contours().collect();
            ensure!(
                contours
                    .iter()
                    .all(|c| c.len() > 3 && near(c[0], c[c.len() - 1])),
                "open contours: {polygon:?}"
            );
            ensure!(polygon.contour_ends.last() == Some(&polygon.points.len()));
        }
    }
    let drawn = drawing::of_element(curved)?;
    ensure!(
        drawn.iter().any(|p| match &p.shape {
            Shape::Arc { .. } => true,
            Shape::Polyline { curves, .. } => !curves.is_empty(),
            Shape::Polygon { polygon, .. } => !polygon.curves.is_empty(),
            _ => false,
        }),
        "no arc for the curved edge: {drawn:?}"
    );
    Ok(())
}

fn library_parts((x, y): (f64, f64)) -> Result<()> {
    ensure!(
        drawing::of_library_part(i32::MAX, None).is_err(),
        "a part that is not there was drawn"
    );
    let parts = organize::library_parts()?
        .into_iter()
        .filter(|p| p.placeable && !p.missing && p.kind == organize::PartKind::Object)
        // Archicad's own "Built-in" parts cannot be placed by hand.
        .filter(|p| !p.name.to_lowercase().starts_with("built-"));
    let mut tried = Vec::new();
    for part in parts.take(40) {
        let what = format!("{} {:?} (file {:?})", part.index, part.name, part.file);
        let mut object = Guid::NULL;
        let placed = undoable!("Selftest object", {
            object = create!(Object {
                name: part.name.as_str(),
                at: (x + 3.0, y + 3.0)
            })?;
        });
        match placed.and_then(|()| drawing::of_library_part(part.index, Some(object))) {
            Ok(shapes) if !shapes.is_empty() => return Ok(()),
            Ok(_) => tried.push(format!("{what}: draws nothing")),
            Err(error) => tried.push(format!("{what}: {error}")),
        }
    }
    Err(Error::Other(format!(
        "no placed library object could be drawn: {}",
        tried.join("; ")
    )))
}

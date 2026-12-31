//! Checks of the model: creating, reading back, editing, Morphs, selection and listing.

mod changes;
mod creation;
mod editing;
mod errors;
mod morphs;
mod options;
mod picking;
mod readback;

use archicad::element::{self, Info};
use archicad::{CurvedEdge, Error, Guid, Result, elements, undoable};

use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    creation::run(t);
    morphs::run(t);
    editing::run(t);
    picking::run(t);
    options::run(t);
    changes::run(t);
    errors::run(t);
}

/// Creates one element in its own undo step.
fn make(create: impl FnOnce() -> Result<Guid>) -> Result<Guid> {
    let mut guid = None;
    undoable("Self test", || {
        guid = Some(create()?);
        Ok(())
    })?;
    guid.ok_or_else(|| Error::Other("nothing was created".into()))
}

/// Reads an element back and checks that its type lists it.
fn exists(guid: Guid) -> Result<Info> {
    ensure!(guid != Guid::NULL, "a null guid came back");
    let info = element::info(guid)?;
    ensure!(info.guid == guid);
    ensure!(
        elements(info.type_id)?.contains(&guid),
        "{guid} is not listed among the elements of its type"
    );
    Ok(info)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

fn near2(a: (f64, f64), b: (f64, f64)) -> bool {
    near(a.0, b.0) && near(a.1, b.1)
}

/// The same corners, whichever one comes first and in either direction.
fn same_points(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    a.len() == b.len() && a.iter().all(|&p| b.iter().any(|&q| near2(p, q)))
}

/// The same arcs, however the edges got numbered.
fn same_curves(a: &[CurvedEdge], b: &[CurvedEdge]) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|c| b.iter().any(|d| near(c.angle.abs(), d.angle.abs())))
}

fn rectangle((x, y): (f64, f64), width: f64, depth: f64) -> Vec<(f64, f64)> {
    vec![
        (x, y),
        (x + width, y),
        (x + width, y + depth),
        (x, y + depth),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_match_in_any_order() {
        let square = rectangle((1.0, 2.0), 1.0, 1.0);
        let mut turned = square.clone();
        turned.reverse();
        assert!(same_points(&square, &turned));
        assert!(!same_points(&square, &square[..3]));
        assert!(!same_points(&square, &rectangle((0.0, 0.0), 1.0, 1.0)));
    }
}

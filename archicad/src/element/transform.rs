//! Moving, turning, mirroring, copying and changing the story of whole elements.
//!
//! Like dragging by hand, all of these take the other members of a group along (unless groups
//! are suspended), and Archicad silently leaves out elements that cannot be edited, such as
//! locked ones.
use std::f64::consts::TAU;

#[cfg(archicad_native)]
use super::bridge::ffi;
use crate::{Error, Guid, Result};

/// Which of Archicad's edit commands to run.
#[cfg_attr(not(archicad_native), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Command {
    Drag,
    Rotate,
    Mirror,
    Elevate,
}

/// The points of an edit command: origin, start and end of the edit vector, as
/// `[ox, oy, bx, by, ex, ey, ez]`.
type Points = [f64; 7];

fn finite(values: &[f64]) -> Result<()> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(Error::Other("coordinates and angles must be finite".into()))
    }
}

fn drag_points(dx: f64, dy: f64, dz: f64) -> Result<Points> {
    finite(&[dx, dy, dz])?;
    Ok([0.0, 0.0, 0.0, 0.0, dx, dy, dz])
}

fn rotate_points((x, y): (f64, f64), angle: f64) -> Result<Points> {
    finite(&[x, y, angle])?;
    let (sin, cos) = (angle % TAU).sin_cos();
    Ok([x, y, x + 1.0, y, x + cos, y + sin, 0.0])
}

fn mirror_points(a: (f64, f64), b: (f64, f64)) -> Result<Points> {
    finite(&[a.0, a.1, b.0, b.1])?;
    if a == b {
        return Err(Error::Other(
            "a mirror axis needs two different points".into(),
        ));
    }
    Ok([0.0, 0.0, a.0, a.1, b.0, b.1, 0.0])
}

/// Returns the GUIDs of the copies when `copy` is set, and nothing otherwise.
#[cfg_attr(not(archicad_native), allow(unused_variables))]
fn run(guids: &[Guid], command: Command, copy: bool, points: Points) -> Result<Vec<Guid>> {
    #[cfg(archicad_native)]
    {
        let command = match command {
            Command::Drag => ffi::EditCommand::Drag,
            Command::Rotate => ffi::EditCommand::Rotate,
            Command::Mirror => ffi::EditCommand::Mirror,
            Command::Elevate => ffi::EditCommand::Elevate,
        };
        Ok(ffi::arc_element_transform(guids, command, copy, &points)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Turns elements around `center`, counterclockwise by `angle` radians. Call it inside
/// [`crate::undoable()`].
pub fn rotate(guids: &[Guid], center: (f64, f64), angle: f64) -> Result<()> {
    run(guids, Command::Rotate, false, rotate_points(center, angle)?).map(drop)
}

/// Mirrors elements in the line through `a` and `b`. Call it inside [`crate::undoable()`].
pub fn mirror(guids: &[Guid], a: (f64, f64), b: (f64, f64)) -> Result<()> {
    run(guids, Command::Mirror, false, mirror_points(a, b)?).map(drop)
}

/// Raises elements by `dz` (lowers them when negative), keeping their story. Call it inside
/// [`crate::undoable()`].
pub fn elevate(guids: &[Guid], dz: f64) -> Result<()> {
    finite(&[dz])?;
    let points = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, dz];
    run(guids, Command::Elevate, false, points).map(drop)
}

/// Copies elements, offset by `(dx, dy, dz)`, and returns the GUIDs of the copies. Call it
/// inside [`crate::undoable()`].
///
/// There can be fewer copies than elements (Archicad leaves out what it cannot edit) or more
/// (the other members of a group are copied too).
pub fn duplicate(guids: &[Guid], dx: f64, dy: f64, dz: f64) -> Result<Vec<Guid>> {
    run(guids, Command::Drag, true, drag_points(dx, dy, dz)?)
}

/// Like [`rotate`], but turns copies and returns their GUIDs, as [`duplicate`] does.
pub fn rotate_copy(guids: &[Guid], center: (f64, f64), angle: f64) -> Result<Vec<Guid>> {
    run(guids, Command::Rotate, true, rotate_points(center, angle)?)
}

/// Like [`mirror`], but mirrors copies and returns their GUIDs, as [`duplicate`] does.
pub fn mirror_copy(guids: &[Guid], a: (f64, f64), b: (f64, f64)) -> Result<Vec<Guid>> {
    run(guids, Command::Mirror, true, mirror_points(a, b)?)
}

/// Gives elements another home story, one of [`crate::project::stories()`]. Call it inside
/// [`crate::undoable()`].
///
/// Windows, doors and skylights follow the element they are in, so they are refused.
pub fn set_story(guids: &[Guid], story: i16) -> Result<()> {
    #[cfg(archicad_native)]
    {
        if !crate::project::stories()?.iter().any(|s| s.index == story) {
            return Err(Error::Other(format!("there is no story {story}")));
        }
    }
    native!(ffi::arc_element_set_story(guids, story))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn a_rotation_is_given_as_two_points_around_the_center() {
        let [ox, oy, bx, by, ex, ey, _] = rotate_points((1.0, 2.0), PI / 2.0).unwrap();
        assert_eq!((ox, oy, bx, by), (1.0, 2.0, 2.0, 2.0));
        assert!((ex - 1.0).abs() < 1e-12 && (ey - 3.0).abs() < 1e-12);
    }

    #[test]
    fn nonsense_is_rejected() {
        assert!(mirror_points((1.0, 1.0), (1.0, 1.0)).is_err());
        assert!(rotate_points((0.0, 0.0), f64::NAN).is_err());
        assert!(drag_points(0.0, f64::INFINITY, 0.0).is_err());
    }
}

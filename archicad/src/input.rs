//! Asking the user for input in the model window: points, lines and elements.
//!
//! Each function shows its prompt in Archicad and waits. Cancelling (Esc) is a normal
//! outcome, `Ok(None)`. Points are `(x, y)` in metres, like the ones
//! [`Wall`](crate::Wall) takes.
//!
//! Ask first and change the model afterwards, so that [`crate::undoable()`] never waits
//! for the user. Do not ask while a dialog or message box is open: Archicad forbids it.
//!
//! ```
//! use archicad::{create, input, undoable};
//!
//! fn wall() -> archicad::Result<()> {
//!     let Some((from, to)) = input::line("Start of the wall", "End of the wall")? else {
//!         return Ok(());
//!     };
//!     undoable!("Draw wall", { create!(Wall { from: from, to: to })? })
//! }
//! ```
#[cfg(archicad_native)]
mod bridge;

use crate::{Error, Guid, Result};

/// The user clicks a point. `None` if they cancel.
pub fn point(prompt: &str) -> Result<Option<(f64, f64)>> {
    #[allow(unused_mut)] // only C++ writes to them
    let (mut x, mut y) = (0.0, 0.0);
    let clicked: Result<bool> = native!(bridge::ffi::arc_input_point(prompt, &mut x, &mut y));
    Ok(clicked?.then_some((x, y)))
}

/// The user clicks the second point of a line, with a rubber band drawn from `from`.
/// `None` if they cancel.
///
/// Call it repeatedly, starting each time where the last one ended, to draw a chain.
pub fn line_from(prompt: &str, from: (f64, f64)) -> Result<Option<(f64, f64)>> {
    if !(from.0.is_finite() && from.1.is_finite()) {
        return Err(Error::Other("a line needs a finite start point".into()));
    }
    #[allow(unused_mut)] // only C++ writes to them
    let (mut x, mut y) = (0.0, 0.0);
    let clicked: Result<bool> = native!(bridge::ffi::arc_input_line_from(
        prompt, from.0, from.1, &mut x, &mut y
    ));
    Ok(clicked?.then_some((x, y)))
}

/// The user clicks both ends of a line, seeing a rubber band after the first.
/// `None` if they cancel either click.
#[allow(clippy::type_complexity)]
pub fn line(start_prompt: &str, end_prompt: &str) -> Result<Option<((f64, f64), (f64, f64))>> {
    let Some(from) = point(start_prompt)? else {
        return Ok(None);
    };
    Ok(line_from(end_prompt, from)?.map(|to| (from, to)))
}

/// The user picks one element by clicking it. `None` if they cancel.
///
/// A click that hits no element asks again. Slabs, roofs, meshes, zones and fills can be
/// clicked anywhere inside them on the floor plan; in other windows click an edge or a node.
/// The current selection is left as it is.
pub fn element(prompt: &str) -> Result<Option<Guid>> {
    let picked: Result<Vec<Guid>> = native!(bridge::ffi::arc_input_element(prompt));
    Ok(picked?.first().copied())
}

#[cfg(all(test, not(archicad_native)))]
mod tests {
    use super::*;

    #[test]
    fn needs_a_host() {
        assert!(matches!(point("p"), Err(Error::NoHost)));
        assert!(matches!(line("a", "b"), Err(Error::NoHost)));
        assert!(matches!(line_from("p", (0.0, 0.0)), Err(Error::NoHost)));
        assert!(matches!(element("p"), Err(Error::NoHost)));
    }

    #[test]
    fn a_line_needs_a_real_start() {
        for from in [(f64::NAN, 0.0), (0.0, f64::INFINITY)] {
            assert!(matches!(line_from("p", from), Err(Error::Other(_))));
        }
    }
}

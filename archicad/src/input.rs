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
//!
//! The `_with` functions call a closure as the mouse moves, to draw a preview:
//!
//! ```no_run
//! use archicad::input;
//!
//! fn radius() -> archicad::Result<()> {
//!     let center = (0.0, 0.0);
//!     let edge = input::point_with("Radius", move |(x, y)| vec![(center, (x, y))])?;
//!     archicad::report!("{edge:?}")
//! }
//! ```
//!
//! Such a closure runs while Archicad is waiting for the user: it must not ask for input
//! itself, and should not change the model or open dialogs. A panic in it ends the preview
//! and is returned as an error.
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(archicad_native)]
mod bridge;

use crate::{Error, Guid, Result};

/// A preview line, from one point to another.
pub type Segment = ((f64, f64), (f64, f64));

/// What the mouse is over in the 3D window. See [`point_hovering`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hover {
    pub element: Guid,
    /// `(x, y, z)` of the spot under the cursor.
    pub point: (f64, f64, f64),
    /// Normal of the face under the cursor.
    pub normal: (f64, f64, f64),
}

/// The end of an arc. See [`arc_from`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArcEnd {
    pub to: (f64, f64),
    /// The arc runs clockwise.
    pub negative: bool,
}

type Draw<'a> = Box<dyn FnMut((f64, f64)) -> Vec<Segment> + 'a>;
type Over<'a> = Box<dyn FnMut(&Hover) + 'a>;

/// The closures of one input, handed to C++.
#[cfg_attr(not(archicad_native), allow(dead_code))]
#[derive(Default)]
pub(crate) struct Feedback<'a> {
    draw: Option<Draw<'a>>,
    over: Option<Over<'a>>,
    failed: bool,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
impl Feedback<'_> {
    /// The lines to draw for a cursor position, as `[x1, y1, x2, y2, ...]`.
    fn draw(&mut self, x: f64, y: f64) -> Vec<f64> {
        let Some(draw) = self.draw.as_mut().filter(|_| !self.failed) else {
            return Vec::new();
        };
        match catch_unwind(AssertUnwindSafe(|| draw((x, y)))) {
            Ok(lines) => lines
                .into_iter()
                .flat_map(|((a, b), (c, d))| [a, b, c, d])
                .collect(),
            Err(_) => {
                self.failed = true;
                Vec::new()
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn over(&mut self, element: &Guid, x: f64, y: f64, z: f64, nx: f64, ny: f64, nz: f64) {
        let Some(over) = self.over.as_mut().filter(|_| !self.failed) else {
            return;
        };
        let hover = Hover {
            element: *element,
            point: (x, y, z),
            normal: (nx, ny, nz),
        };
        if catch_unwind(AssertUnwindSafe(|| over(&hover))).is_err() {
            self.failed = true;
        }
    }
}

thread_local! {
    /// A feedback closure is installed, so Archicad is already waiting for input.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn check_idle() -> Result<()> {
    if BUSY.get() {
        return Err(Error::Other(
            "an input is already in progress: do not ask from its feedback".into(),
        ));
    }
    Ok(())
}

/// Runs an input with feedback closures, turning a panic in them into an error.
fn with_feedback<T>(
    mut feedback: Feedback<'_>,
    input: impl FnOnce(&mut Feedback<'_>) -> Result<T>,
) -> Result<T> {
    check_idle()?;
    BUSY.set(true);
    let outcome = input(&mut feedback);
    BUSY.set(false);
    if feedback.failed {
        return Err(Error::Other("panic in an input feedback closure".into()));
    }
    outcome
}

/// The user clicks a point. `None` if they cancel.
pub fn point(prompt: &str) -> Result<Option<(f64, f64)>> {
    check_idle()?;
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
    check_idle()?;
    finite(from)?;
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
    check_idle()?;
    let picked: Result<Vec<Guid>> = native!(bridge::ffi::arc_input_element(prompt));
    Ok(picked?.first().copied())
}

fn finite(point: (f64, f64)) -> Result<()> {
    if point.0.is_finite() && point.1.is_finite() {
        Ok(())
    } else {
        Err(Error::Other("the given points must be finite".into()))
    }
}

/// Like [`point`], drawing the lines `preview` returns for the cursor position.
///
/// `preview` should return the same lines for the same position: Archicad erases them by
/// drawing them again.
pub fn point_with(
    prompt: &str,
    preview: impl FnMut((f64, f64)) -> Vec<Segment>,
) -> Result<Option<(f64, f64)>> {
    let feedback = Feedback {
        draw: Some(Box::new(preview)),
        ..Default::default()
    };
    with_feedback(feedback, |feedback| point_fed(prompt, feedback))
}

/// Like [`point`], telling `over` which element the mouse is over. Only the 3D window does.
pub fn point_hovering(prompt: &str, over: impl FnMut(&Hover)) -> Result<Option<(f64, f64)>> {
    let feedback = Feedback {
        over: Some(Box::new(over)),
        ..Default::default()
    };
    with_feedback(feedback, |feedback| point_fed(prompt, feedback))
}

fn point_fed(prompt: &str, feedback: &mut Feedback<'_>) -> Result<Option<(f64, f64)>> {
    #[allow(unused_mut)] // only C++ writes to them
    let (mut x, mut y) = (0.0, 0.0);
    let clicked: Result<bool> = native!(bridge::ffi::arc_input_point_fed(
        prompt, feedback, &mut x, &mut y
    ));
    Ok(clicked?.then_some((x, y)))
}

/// Like [`line_from`], drawing the lines `preview` returns besides the rubber band.
pub fn line_from_with(
    prompt: &str,
    from: (f64, f64),
    preview: impl FnMut((f64, f64)) -> Vec<Segment>,
) -> Result<Option<(f64, f64)>> {
    finite(from)?;
    let feedback = Feedback {
        draw: Some(Box::new(preview)),
        ..Default::default()
    };
    with_feedback(feedback, |feedback| {
        #[allow(unused_mut)] // only C++ writes to them
        let (mut x, mut y) = (0.0, 0.0);
        let clicked: Result<bool> = native!(bridge::ffi::arc_input_line_fed(
            prompt, from.0, from.1, feedback, &mut x, &mut y
        ));
        Ok(clicked?.then_some((x, y)))
    })
}

/// The user clicks where an arc around `center`, starting at `from`, ends.
/// `None` if they cancel.
pub fn arc_from(prompt: &str, center: (f64, f64), from: (f64, f64)) -> Result<Option<ArcEnd>> {
    arc_from_with(prompt, center, from, |_| Vec::new())
}

/// Like [`arc_from`], drawing the lines `preview` returns for the cursor position.
pub fn arc_from_with(
    prompt: &str,
    center: (f64, f64),
    from: (f64, f64),
    preview: impl FnMut((f64, f64)) -> Vec<Segment>,
) -> Result<Option<ArcEnd>> {
    finite(center)?;
    finite(from)?;
    let feedback = Feedback {
        draw: Some(Box::new(preview)),
        ..Default::default()
    };
    with_feedback(feedback, |feedback| {
        #[allow(unused_mut)] // only C++ writes to them
        let (mut x, mut y, mut negative) = (0.0, 0.0, false);
        let clicked: Result<bool> = native!(bridge::ffi::arc_input_arc(
            prompt,
            center.0,
            center.1,
            from.0,
            from.1,
            feedback,
            &mut x,
            &mut y,
            &mut negative
        ));
        Ok(clicked?.then_some(ArcEnd {
            to: (x, y),
            negative,
        }))
    })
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
    fn feedback_cannot_ask_for_input() {
        let outcome = with_feedback(Feedback::default(), |_| Ok(point("nested")));
        assert!(matches!(outcome, Ok(Err(Error::Other(_)))));
        assert!(matches!(point("p"), Err(Error::NoHost)));
    }

    #[test]
    fn a_panicking_preview_is_an_error() {
        let feedback = Feedback {
            draw: Some(Box::new(|_| panic!("boom"))),
            ..Default::default()
        };
        let outcome = with_feedback(feedback, |f| Ok(f.draw(0.0, 0.0)));
        assert!(matches!(outcome, Err(Error::Other(_))));
        assert!(matches!(point("p"), Err(Error::NoHost)));
    }

    #[test]
    fn preview_lines_are_flattened() {
        let mut feedback = Feedback {
            draw: Some(Box::new(|to| vec![((0.0, 1.0), to)])),
            ..Default::default()
        };
        assert_eq!(feedback.draw(2.0, 3.0), [0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn a_line_needs_a_real_start() {
        for from in [(f64::NAN, 0.0), (0.0, f64::INFINITY)] {
            assert!(matches!(line_from("p", from), Err(Error::Other(_))));
        }
    }
}

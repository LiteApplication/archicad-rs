//! Asking for points, lines, arcs and elements, with previews.

use std::cell::Cell;

use archicad::input::{self, Segment};
use archicad::{Error, Result, alert};

use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    t.test("input: bad start points are refused without asking", || {
        ensure!(input::line_from("x", (f64::NAN, 0.0)).is_err());
        ensure!(input::arc_from("x", (0.0, 0.0), (f64::INFINITY, 0.0)).is_err());
        ensure!(input::arc_from("x", (f64::NAN, 0.0), (1.0, 0.0)).is_err());
        let drawn = Cell::new(false);
        let preview = |_: (f64, f64)| -> Vec<Segment> {
            drawn.set(true);
            Vec::new()
        };
        ensure!(input::line_from_with("x", (0.0, f64::INFINITY), preview).is_err());
        ensure!(input::arc_from_with("x", (0.0, 0.0), (f64::NAN, 0.0), preview).is_err());
        ensure!(!drawn.get(), "a preview ran without input");
        Ok(())
    });
}

fn clicked<T>(answer: Option<T>) -> Result<T> {
    answer.ok_or_else(|| Error::Other("cancelled".into()))
}

/// A small cross at a point.
fn cross((x, y): (f64, f64)) -> Vec<Segment> {
    vec![((x - 0.5, y), (x + 0.5, y)), ((x, y - 0.5), (x, y + 0.5))]
}

fn far(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) > 1e-6
}

/// The "input" menu item. The floor plan has to be in front.
pub fn interactive() -> Result<()> {
    let mut t = super::tester();
    let start = t.spot();
    let target = t.spot();
    alert!(
        "Input",
        "Stay on the floor plan and follow the prompts. Previews start around \
         ({:.0}, {:.0}); zoom there first if you like.",
        start.0,
        start.1
    )?;
    t.test("input: point", || {
        let (x, y) = clicked(input::point("Click any point")?)?;
        ensure!(x.is_finite() && y.is_finite());
        Ok(())
    });
    t.test(
        "input: point with preview, and no input from a preview",
        || {
            let calls = Cell::new(0);
            let nested = Cell::new(false);
            clicked(input::point_with(
                "Move the mouse (a cross follows), then click",
                |at| {
                    calls.set(calls.get() + 1);
                    nested.set(input::point("nested").is_err());
                    cross(at)
                },
            )?)?;
            ensure!(calls.get() > 0, "the preview never ran");
            ensure!(nested.get(), "input from a preview was accepted");
            Ok(())
        },
    );
    t.test("input: line_from", || {
        let to = clicked(input::line_from("Click the end of the rubber band", start)?)?;
        ensure!(far(start, to));
        Ok(())
    });
    t.test("input: line_from_with preview", || {
        let calls = Cell::new(0);
        clicked(input::line_from_with(
            "A rubber band and a square at its end: click",
            start,
            |(x, y)| {
                calls.set(calls.get() + 1);
                let c = [(x, y), (x + 1.0, y), (x + 1.0, y + 1.0), (x, y + 1.0)];
                (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect()
            },
        )?)?;
        ensure!(calls.get() > 0, "the preview never ran");
        Ok(())
    });
    t.test("input: line", || {
        let (from, to) = clicked(input::line("Click the start", "Click another point")?)?;
        ensure!(far(from, to));
        Ok(())
    });
    t.test("input: arc with preview", || {
        let center = start;
        let from = (center.0 + 3.0, center.1);
        let calls = Cell::new(0);
        let end = clicked(input::arc_from_with(
            "Click above the arc's center to end it, counterclockwise",
            center,
            from,
            |to| {
                calls.set(calls.get() + 1);
                vec![(center, to)]
            },
        )?)?;
        ensure!(calls.get() > 0, "the preview never ran");
        ensure!(end.to.0.is_finite() && end.to.1.is_finite());
        ensure!(!end.negative, "reported clockwise");
        Ok(())
    });
    t.test("input: element gives the clicked wall", || {
        let wall = super::wall(target)?;
        let before = archicad::selection()?;
        let prompt = format!(
            "Click empty space (it must ask again), then the wall at ({:.0}, {:.0})",
            target.0, target.1
        );
        let picked = clicked(input::element(&prompt)?)?;
        ensure!(picked == wall, "got {picked}, made {wall}");
        ensure!(archicad::selection()? == before, "the selection changed");
        Ok(())
    });
    t.test("input: arc_from clockwise", || {
        let from = (start.0 + 3.0, start.1);
        let end = clicked(input::arc_from(
            "Click below the arc's center to end it, clockwise",
            start,
            from,
        )?)?;
        ensure!(end.negative, "reported counterclockwise");
        ensure!(end.to.1 < start.1, "ended at {:?}", end.to);
        Ok(())
    });
    t.test("input: Esc gives None everywhere", || {
        let from = (start.0 + 3.0, start.1);
        ensure!(input::line_from("Press Esc (1 of 5)", start)?.is_none());
        ensure!(input::line("Press Esc (2 of 5)", "unused")?.is_none());
        ensure!(input::line("Click a point (3 of 5)", "Now press Esc")?.is_none());
        ensure!(input::element("Press Esc (4 of 5)")?.is_none());
        ensure!(input::arc_from("Press Esc (5 of 5)", start, from)?.is_none());
        Ok(())
    });
    t.test("input: Esc gives None", || {
        ensure!(input::point("Press Esc")?.is_none());
        Ok(())
    });
    t.test("input: a panic in a preview is an error", || {
        let outcome = input::point_with("Move the mouse, then click (panics on purpose)", |_| {
            panic!("expected panic")
        });
        ensure!(outcome.is_err(), "{outcome:?}");
        Ok(())
    });
    t.finish()
}

/// The "3D hover" menu item. The 3D window has to be in front, showing some element.
pub fn hover() -> Result<()> {
    let mut t = super::tester();
    t.test("input: hovering in 3D reports the element", || {
        let seen = Cell::new(None);
        clicked(input::point_hovering(
            "In 3D: move over an element, then click",
            |hover| seen.set(Some(*hover)),
        )?)?;
        let hover = seen
            .get()
            .ok_or_else(|| Error::Other("never hovered".into()))?;
        archicad::element::info(hover.element)?;
        let (x, y, z) = hover.normal;
        ensure!(
            ((x * x + y * y + z * z).sqrt() - 1.0).abs() < 1e-3,
            "{hover:?}"
        );
        Ok(())
    });
    t.test(
        "input: hovering cannot ask for input, and Esc gives None",
        || {
            let nested = Cell::new(None);
            let outcome =
                input::point_hovering("In 3D: move over an element, then press Esc", |_| {
                    nested.set(Some(input::point("nested").is_err()));
                })?;
            ensure!(outcome.is_none(), "{outcome:?}");
            ensure!(nested.get() == Some(true), "{:?}", nested.get());
            Ok(())
        },
    );
    t.test("input: a panic while hovering is an error", || {
        let outcome = input::point_hovering(
            "In 3D: move over an element, then click (panics on purpose)",
            |_| panic!("expected panic"),
        );
        ensure!(outcome.is_err(), "{outcome:?}");
        Ok(())
    });
    t.finish()
}

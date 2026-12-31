//! Dialogs, input, events, integration, and calls: callbacks, other add-ons and macros.
//!
//! [`run`] holds what needs no user; the other menu items are interactive.

pub mod calls;
pub mod dialogs;
pub mod events;
pub mod input;
pub mod integration;

use archicad::{Guid, Result, alert, create, undoable};

use crate::harness::Tester;

/// Subscribes to events and registers the integration handlers when Archicad starts.
pub fn load() -> Result<()> {
    events::load();
    integration::load();
    Ok(())
}

pub fn run(t: &mut Tester) {
    dialogs::run(t);
    input::run(t);
    calls::run(t);
    events::run(t);
    integration::run(t);
}

/// The "show what events and handlers fired" menu item.
pub fn fired() -> Result<()> {
    let mut t = tester();
    events::verify(&mut t);
    integration::verify(&mut t);
    dialogs::verify(&mut t);
    alert!(
        "What fired",
        "{}\n{}\n{}",
        events::summary(),
        integration::summary(),
        dialogs::summary()
    )?;
    t.finish()
}

/// A tester for an interactive item, placing its elements away from those of "all".
fn tester() -> Tester {
    let mut t = Tester::default();
    for _ in 0..200 {
        t.spot();
    }
    t
}

/// A 5 m wall along X, in its own undo step.
fn wall(at: (f64, f64)) -> Result<Guid> {
    let mut guid = Guid::NULL;
    undoable!("Selftest wall", {
        guid = create!(Wall {
            from: at,
            to: (at.0 + 5.0, at.1),
        })?
    })?;
    Ok(guid)
}

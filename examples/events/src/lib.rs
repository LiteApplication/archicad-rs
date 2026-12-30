//! Notifications, input previews and drawing data.
use std::cell::Cell;
use std::f64::consts::TAU;

use archicad::events::{self, ElementEventKind, ProjectEvent, WindowEvent};
use archicad::{Guid, Result, alert, drawing, input, report};

archicad::menu_addon! {
    load => subscribe,
    "summary" => summary,
    "watch" => watch,
    "circle" => circle,
    "primitives" => primitives,
    "window" => window,
}

thread_local! {
    static SELECTIONS: Cell<usize> = const { Cell::new(0) };
}

/// Runs when Archicad starts.
fn subscribe() -> Result<()> {
    events::on_selection_change(|_| {
        SELECTIONS.set(SELECTIONS.get() + 1);
        Ok(())
    })?;
    events::on_element(|event| match (event.kind, event.guid) {
        (ElementEventKind::BeginEvents | ElementEventKind::EndEvents, _) => Ok(()),
        (kind, Some(guid)) => report!("element {guid}: {kind:?}"),
        _ => Ok(()),
    })?;
    events::on_project_event(|event| match event {
        ProjectEvent::Open | ProjectEvent::Save => report!("project: {event:?}"),
        _ => Ok(()),
    })?;
    events::on_tool_change(|tool| report!("tool: element type {}", tool.type_id))?;
    Ok(())
}

fn summary() -> Result<()> {
    alert!(
        "Events",
        "The selection changed {} time(s). Other events are in the report window.",
        SELECTIONS.get()
    )
}

/// Observes the selected elements, so that changes to them show up in the report window.
fn watch() -> Result<()> {
    let selected = archicad::selection()?;
    for &guid in &selected {
        events::observe(guid)?;
    }
    alert!("Watch", "Watching {} element(s).", selected.len())
}

fn circle() -> Result<()> {
    let Some(center) = input::point("Center of the circle")? else {
        return Ok(());
    };
    let around = move |to: (f64, f64)| {
        let radius = (to.0 - center.0).hypot(to.1 - center.1);
        let at = |i: u32| {
            let angle = TAU * f64::from(i) / 32.0;
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        };
        (0..32).map(|i| (at(i), at(i + 1))).collect()
    };
    if let Some(edge) = input::point_with("A point on the circle", around)? {
        report!("circle around {center:?} through {edge:?}")?;
    }
    Ok(())
}

fn primitives() -> Result<()> {
    let selected = archicad::selection()?;
    for &guid in &selected {
        let found = drawing::of_element(guid)?;
        report!("{guid}: {} primitive(s)", found.len())?;
        for primitive in found {
            report!("  {:?}", primitive.shape)?;
        }
    }
    alert!("Drawing", "See the report window.")
}

/// Any GUID of your own: it identifies the window.
const WINDOW: Guid = Guid {
    bytes: *b"rust-events-demo",
};

fn window() -> Result<()> {
    events::open_window(WINDOW, "Events example", |event| match event {
        WindowEvent::Close => report!("window closed"),
        other => report!("window: {other:?}"),
    })?;
    Ok(())
}

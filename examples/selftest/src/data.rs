//! Checks of everything that is not modelling or user interface: properties, organising,
//! stories, documentation, preferences, add-on data, drawing primitives and commands.

mod autotext;
mod bulk;
mod construction;
mod custom;
mod documents;
mod gdl;
mod generated;
mod geolocation;
mod manager;
mod organizing;
mod records;
mod relations;
mod session;
mod shapes;
mod view;
mod view_settings;

use std::path::PathBuf;

use crate::harness::Tester;

pub use records::setup;

pub fn run(t: &mut Tester) {
    records::properties(t);
    organizing::run(t);
    records::run(t);
    custom::run(t);
    autotext::run(t);
    geolocation::run(t);
    generated::run(t);
    shapes::run(t);
    gdl::run(t);
    bulk::run(t);
    documents::run(t);
    relations::run(t);
    session::run(t);
    construction::run(t);
    view_settings::run(t);
    view::run(t);
    manager::run(t);
}

/// The only folder these checks write to.
fn folder() -> archicad::Result<PathBuf> {
    let folder = std::env::temp_dir().join("archicad-rs-selftest");
    std::fs::create_dir_all(&folder).map_err(|e| archicad::Error::Other(e.to_string()))?;
    Ok(folder)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    close(a.0, b.0) && close(a.1, b.1)
}

/// The corners of a rectangle.
fn rectangle(x: f64, y: f64, width: f64, depth: f64) -> Vec<(f64, f64)> {
    vec![
        (x, y),
        (x + width, y),
        (x + width, y + depth),
        (x, y + depth),
    ]
}

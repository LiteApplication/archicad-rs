//! Native Archicad add-ons in Rust.
//!
//! This is an independent project, not affiliated with or endorsed by Graphisoft.
//!
//! # Cargo features
//!
//! An add-on is built for one Archicad version, chosen with a feature. The crate has its
//! own version number, so upgrading it and changing Archicad version are separate.
//!
//! ```sh
//! cargo add archicad --features v30
//! ```
//!
//! | Feature | Archicad | DevKit |
//! |---|---|---|
//! | `v30` | 30 | 30.3000 |
//! | `v29` | 29 | 29.3100 |
//! | `v28` | 28 | 28.4001 |
//! | `v27` | 27 | 27.6003 |
//! | `v26` | 26 | 26.7000 |
//! | `v25` | 25 | 25.7000 |
//!
//! There is no default feature, and enabling two is a build error. Without a DevKit (a plain
//! `cargo check` or `cargo test`) no feature is needed: calls into Archicad return
//! [`Error::NoHost`] and the `api` module is left out.
//!
//! The contents of `api` are generated from that version's headers, so names and signatures
//! there can differ between versions. Archicad 25 and 26 have far fewer typed functions.
//!
//! `api` is missing from the documentation on docs.rs, which has no DevKit. To read it,
//! Graphisoft's documentation included, run `cargo archicad doc` in your add-on.
//!
//! To build one add-on for several versions, give it features of its own and change its
//! default:
//!
//! ```toml
//! [features]
//! default = ["v30"]
//! v30 = ["archicad/v30"]
//! v29 = ["archicad/v29"]
//! ```
//!
//! # Layers
//!
//! Two layers:
//! - this module: a small, hand-written, stable core;
//! - `api`: safe wrappers generated at build time from the headers of the DevKit you
//!   build against, so it follows that Archicad version.
//!
//! ```
//! #[derive(Default)]
//! struct Hello;
//!
//! impl archicad::Addon for Hello {
//!     fn menu(&mut self, _id: &str) -> archicad::Result<()> {
//!         let count = archicad::selection()?.len();
//!         archicad::alert("Hello", &format!("{count} element(s) selected"))
//!     }
//! }
//!
//! archicad::addon!(Hello);
//! # fn main() {}
//! ```
#![cfg_attr(not(archicad_native), allow(unused_variables))]

// Declared before the modules so that they can use it.
macro_rules! native {
    ($call:expr) => {{
        #[cfg(archicad_native)]
        {
            $call.map_err(Error::from)
        }
        #[cfg(not(archicad_native))]
        {
            Err(Error::NoHost)
        }
    }};
}

mod addon;
pub mod addons;
pub mod attributes;
pub mod autotext;
pub mod body;
pub mod callbacks;
pub mod commands;
mod construction;
mod create;
pub mod databases;
pub mod dialogs;
pub mod documentation;
pub mod drawing;
pub mod element;
pub mod events;
pub mod gdl;
pub mod geolocation;
pub mod input;
pub mod integration;
pub mod main_thread;
pub mod organize;
pub mod picture;
pub mod preferences;
pub mod progress;
pub mod project;
pub mod properties;
pub mod relations;
pub mod view;
pub mod view_settings;

mod error;
mod guid;
mod macros;
#[cfg(archicad_native)]
mod native;

pub use addon::Addon;
#[doc(hidden)]
pub use addon::declares_menu_id as __declares_menu_id;
pub use create::composite;
pub use create::{
    Arc, Beam, Circle, Column, CurtainPanel, CurtainWall, CurvedEdge, Door, ElementDimension, Fill,
    Label, Line, LinearDimension, Mesh, Object, ObjectDimension, Polyline, Railing, RailingPattern,
    RevolvedShell, Roof, RuledShell, Shell, Skylight, Slab, Stair, StairTurn, Text, Wall,
    WallThicknessDimension, Winder, WinderMethod, Window, Zone, curtain_wall_panel_types,
};
pub use create::{Detail, Elevation, PlaneRoof, PolygonWall, Section};
pub use error::{Error, Result};
pub use guid::Guid;
pub use picture::Picture;

/// Wrappers generated from the DevKit headers. Only present in add-on builds.
#[cfg(archicad_native)]
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::all,
    // Links are written out in full, which is redundant only where the name is in scope.
    rustdoc::redundant_explicit_links
)]
pub mod api {
    include!(concat!(env!("OUT_DIR"), "/api.rs"));
}

/// Keeps items that use [`api`] out of builds that have no DevKit, so `cargo check`
/// and unit tests still work on any machine.
#[cfg(archicad_native)]
#[macro_export]
macro_rules! native_only {
    ($($item:item)*) => { $($item)* };
}

/// The counterpart of [`native_only!`]: items for builds without a DevKit.
#[cfg(archicad_native)]
#[macro_export]
macro_rules! without_host {
    ($($item:item)*) => {};
}

#[cfg(not(archicad_native))]
#[macro_export]
macro_rules! native_only {
    ($($item:item)*) => {};
}

#[cfg(not(archicad_native))]
#[macro_export]
macro_rules! without_host {
    ($($item:item)*) => { $($item)* };
}

/// Shows a modal message box.
pub fn alert(title: &str, text: &str) -> Result<()> {
    native!(native::ffi::arc_alert(title, text))
}

/// A yes/no question; `true` for yes.
pub fn confirm(title: &str, text: &str) -> Result<bool> {
    Ok(choose(title, text, &["Yes", "No"])? == 0)
}

/// A message box with one to three buttons. Returns the index of the one clicked.
pub fn choose(title: &str, text: &str, buttons: &[&str]) -> Result<usize> {
    if !(1..=3).contains(&buttons.len()) {
        return Err(Error::Other(
            "a message box has one to three buttons".into(),
        ));
    }
    let button = |i: usize| buttons.get(i).copied().unwrap_or("");
    let clicked: Result<i32> = native!(native::ffi::arc_choose(
        title,
        text,
        button(0),
        button(1),
        button(2)
    ));
    // Archicad counts from 1.
    clicked.map(|n| usize::try_from(n - 1).unwrap_or(0))
}

/// Writes a line to Archicad's report window.
pub fn report(text: &str) -> Result<()> {
    native!(native::ffi::arc_report(text))
}

/// The selected elements. Empty when nothing is selected.
pub fn selection() -> Result<Vec<Guid>> {
    native!(native::ffi::arc_selection())
}

/// Every element of a type, given an `ElemTypeID` value from `api::enums`.
pub fn elements(type_id: i32) -> Result<Vec<Guid>> {
    native!(native::ffi::arc_elements(type_id))
}

/// Deletes elements. Call it inside [`undoable()`].
pub fn delete(guids: &[Guid]) -> Result<()> {
    native!(native::ffi::arc_delete(guids))
}

/// Runs `body` as one undo step. Archicad rejects model changes made outside of one.
/// If `body` fails, the changes are rolled back and its error is returned.
pub fn undoable(name: &str, body: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut action = addon::UndoAction {
        body: Some(Box::new(body)),
        error: None,
    };
    #[cfg(archicad_native)]
    let outcome = native::ffi::arc_undoable(name, &mut action).map_err(Error::from);
    #[cfg(not(archicad_native))]
    let outcome: Result<()> = Err(Error::NoHost);
    match action.error.take() {
        Some(e) => Err(e),
        None => outcome,
    }
}

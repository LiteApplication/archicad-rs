//! DevKit functions that take a callback, and the data add-ons keep inside a project.
//!
//! - [`attributes`] lists the layers, fills, materials and other attributes of one type;
//! - [`call_command`] runs changes that are not to become an undo step;
//! - [`objects`] stores your own data in the project file, as "add-on objects".
//!
//! The callbacks that draw shapes are in [`drawing`](crate::drawing).
//!
//! ```no_run
//! use archicad::callbacks::{self, objects};
//!
//! fn remember() -> archicad::Result<()> {
//!     // 1 is `api::enums::AttrTypeID::LayerID`.
//!     let layers = callbacks::attributes(1)?.len().to_string();
//!     archicad::undoable("Remember the layers", || {
//!         objects::create("com.example.layers", layers.as_bytes())?;
//!         Ok(())
//!     })
//! }
//! ```
#[cfg(archicad_native)]
mod bridge;
pub mod objects;

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{Error, Result};

/// One attribute: a layer, a line type, a fill, a material and so on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    /// The attribute index, which elements use to refer to it.
    pub index: i32,
    pub name: String,
    /// Flags, whose meaning depends on the attribute type (`APILay_Hidden` for a layer).
    pub flags: i16,
}

/// Every attribute of a type, given an `AttrTypeID` value from `api::enums`.
///
/// Archicad 25 and 26 have no function that enumerates attributes, so there the indices are
/// read one after the other; the result is the same.
pub fn attributes(type_id: i32) -> Result<Vec<Attribute>> {
    #[cfg(archicad_native)]
    {
        Ok(bridge::ffi::arc_callbacks_attributes(type_id)?
            .into_iter()
            .map(|a| Attribute {
                index: a.index,
                name: a.name,
                flags: a.flags,
            })
            .collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Runs `body` as a command that does not open an undo step, for functions that change data
/// outside of the undo history, such as those managing favorites. Changes to the model need
/// [`undoable()`](crate::undoable()) instead. `name` is not shown anywhere.
///
/// Archicad refuses it while another command is open. If `body` fails or panics, its error is
/// returned; unlike with an undo step, nothing is rolled back.
pub fn call_command(name: &str, body: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut action = CommandAction {
        body: Some(Box::new(body)),
        error: None,
    };
    #[cfg(archicad_native)]
    let outcome = bridge::ffi::arc_callbacks_command(name, &mut action).map_err(Error::from);
    #[cfg(not(archicad_native))]
    let outcome: Result<()> = Err(Error::NoHost);
    match action.error.take() {
        Some(e) => Err(e),
        None => outcome,
    }
}

/// The body of [`call_command`], handed to C++.
struct CommandAction<'a> {
    body: Option<Box<dyn FnOnce() -> Result<()> + 'a>>,
    error: Option<Error>,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
impl CommandAction<'_> {
    /// Never unwinds into C++.
    fn run(&mut self) -> bool {
        let Some(body) = self.body.take() else {
            return false;
        };
        let outcome = catch_unwind(AssertUnwindSafe(body))
            .unwrap_or_else(|_| Err(Error::Other("panic inside a command".into())));
        match outcome {
            Ok(()) => true,
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_host() {
        if cfg!(not(archicad_native)) {
            assert_eq!(attributes(1), Err(Error::NoHost));
            assert_eq!(call_command("x", || Ok(())), Err(Error::NoHost));
        }
    }

    #[test]
    fn errors_and_panics_stay_in_rust() {
        for body in [(|| Err(Error::NoHost)) as fn() -> Result<()>, || {
            panic!("boom")
        }] {
            let mut action = CommandAction {
                body: Some(Box::new(body)),
                error: None,
            };
            assert!(!action.run());
            assert!(action.error.is_some());
        }
    }
}

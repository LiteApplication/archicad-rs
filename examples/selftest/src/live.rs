//! The part of the self test that can be rebuilt while Archicad runs: the model and data
//! tests, built as the add-on in `../selftest-live`.
//!
//! It is not preloaded and keeps nothing running, so Archicad reads it from disk each time it
//! is used and unloads it afterwards. Nothing here may subscribe to events, register
//! handlers or show palettes, which would keep it in memory.

// Shared with the full add-on, which uses more of it.
#![allow(dead_code, unused_imports)]

mod data;
mod harness;
mod helper;
mod model;
mod requests;
mod snapshot;

use archicad::{Addon, Result, alert};
use harness::Tester;

/// The developer and local id of this add-on.
const LIVE: (u32, u32) = (1, 34);

/// When this was built, in seconds since 1970.
const BUILD: &str = env!("SELFTEST_BUILD");

fn suite(t: &mut Tester) {
    model::run(t);
    data::run(t);
}

#[derive(Default)]
struct Live;

impl Addon for Live {
    fn menu(&mut self, id: &str) -> Result<()> {
        match id {
            "reload" => {
                let mut t = Tester::listing();
                suite(&mut t);
                alert!(
                    "Self test",
                    "Loaded the build of {BUILD} (Unix time) with {} tests.",
                    t.names().len()
                )
            }
            "all" => {
                let mut t = Tester::new_run("");
                suite(&mut t);
                t.finish()
            }
            _ => Ok(()),
        }
    }

    fn on_call(&mut self) -> Result<()> {
        if !helper::serve() {
            requests::take_over(suite, BUILD);
        }
        Ok(())
    }
}

archicad::addon!(Live);

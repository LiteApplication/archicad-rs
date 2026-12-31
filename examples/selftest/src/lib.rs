//! One add-on that exercises the library. Load it in an empty scratch project.

mod data;
mod harness;
mod helper;
mod model;
mod requests;
mod snapshot;
mod ui;
mod watcher;

use archicad::{Addon, Error, Result, addons, documentation, report};
use harness::Tester;

/// The developer and local id of the add-on in `../selftest-live`.
const LIVE: (u32, u32) = (1, 34);

#[derive(Default)]
struct SelfTest;

impl Addon for SelfTest {
    fn load(&mut self) -> Result<()> {
        load()
    }

    fn menu(&mut self, id: &str) -> Result<()> {
        match id {
            "all" => all(),
            "requests" => run_requests(),
            "ui-dialogs" => ui::dialogs::interactive(),
            "ui-palette" => ui::dialogs::palette(),
            "ui-pet" => ui::dialogs::pet_palette(),
            "ui-alerts" => ui::dialogs::alerts(),
            "ui-input" => ui::input::interactive(),
            "ui-hover" => ui::input::hover(),
            "ui-window" => ui::events::window(),
            "ui-integration" => ui::integration::prepare(),
            "ui-visibility" => ui::integration::toggle_visibility(),
            "ui-fired" => ui::fired(),
            _ => Ok(()),
        }
    }

    fn unload(&mut self) {
        watcher::stop();
    }
}

archicad::addon!(SelfTest, preload);

/// Runs when Archicad starts.
fn load() -> Result<()> {
    watcher::start(run_requests)?;
    data::setup()?;
    // "Selftest count" in the format list of a publisher set, to publish by hand.
    documentation::on_publish("count", |request| {
        std::fs::write(&request.path, "published by the self test\n")
            .map_err(|e| Error::Other(e.to_string()))?;
        report!(
            "selftest: PASS publisher format wrote {}",
            request.path.display()
        )
    })?;
    ui::load()
}

fn suite(t: &mut Tester) {
    model::run(t);
    data::run(t);
    ui::run(t);
}

fn all() -> Result<()> {
    let _ = std::fs::remove_file(harness::log_path());
    let mut t = Tester::new_run("");
    suite(&mut t);
    t.finish()
}

/// Handles the request files; no message box opens.
fn run_requests() -> Result<()> {
    requests::dispatch(suite, "full add-on, as loaded at start", || {
        addons::call(LIVE.0, LIVE.1)
    });
    Ok(())
}

//! Closures sent to the main thread, and a zone that Archicad cannot find a room for.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use archicad::{Error, Result, create, main_thread, report, undoable};

use crate::harness::{Tester, ensure};

static QUEUED: AtomicU32 = AtomicU32::new(0);
static RAN: AtomicU32 = AtomicU32::new(0);

pub(super) fn run(t: &mut Tester) {
    // A closure only runs once this run has returned, so the next run checks it.
    // Not in the reloadable add-on: this keeps the add-on in memory, and rebuilding one that
    // is loaded crashes Archicad.
    if env!("CARGO_PKG_NAME") != "example-selftest-live" {
        t.test(
            "main thread: a closure from another thread",
            closure_from_a_thread,
        );
    }
    let spot = t.spot();
    t.test("zone: no room around the point fails", || {
        zone_without_a_room(spot)
    });
}

fn closure_from_a_thread() -> Result<()> {
    let (queued, ran) = (QUEUED.load(Ordering::SeqCst), RAN.load(Ordering::SeqCst));
    ensure!(
        queued == ran,
        "{ran} of the {queued} closures of earlier runs have run"
    );
    main_thread::enable()?;
    ensure!(main_thread::is_main_thread());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let posted = main_thread::run(|| {
            if main_thread::is_main_thread() && archicad::selection().is_ok() {
                RAN.fetch_add(1, Ordering::SeqCst);
                let _ = report!("selftest: the closure ran on the main thread");
            }
        });
        let elsewhere = !main_thread::is_main_thread() && main_thread::enable().is_err();
        let _ = send.send((posted, elsewhere));
    });
    // The main thread waits here, so posting must not need it.
    let (posted, elsewhere) = receive
        .recv_timeout(Duration::from_secs(10))
        .map_err(|_| Error::Other("posting waited for the main thread".into()))?;
    posted?;
    QUEUED.fetch_add(1, Ordering::SeqCst);
    ensure!(elsewhere, "the thread was taken for the main thread");
    ensure!(
        RAN.load(Ordering::SeqCst) == ran,
        "the closure did not wait for the main thread"
    );
    Ok(())
}

fn zone_without_a_room((x, y): (f64, f64)) -> Result<()> {
    let outcome = undoable("Selftest zone without a room", || {
        create!(Zone {
            at: (x + 10.0, y + 10.0)
        })?;
        Ok(())
    });
    ensure!(outcome.is_err(), "a zone was created without a room");
    Ok(())
}

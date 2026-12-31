//! Running code on Archicad's main thread from your own threads.
//!
//! The API may only be used on the main thread. A thread that does the waiting (on a
//! socket, a file, another process) hands the rest to [`run`], which queues a closure that
//! Archicad's main event loop runs when it gets to it.
//!
//! Call [`enable`] first, on the main thread, typically in [`Addon::load`](crate::Addon::load).
//! It keeps the add-on in memory, as your threads run its code. Register with
//! `addon!(MyAddon, preload)` if the threads should start with Archicad.
//!
//! ```no_run
//! use std::sync::mpsc;
//!
//! use archicad::main_thread;
//!
//! fn load() -> archicad::Result<()> {
//!     main_thread::enable()?;
//!     std::thread::spawn(|| {
//!         let (send, receive) = mpsc::channel();
//!         let queued = main_thread::run(move || {
//!             let _ = send.send(archicad::selection());
//!         });
//!         if queued.is_ok() {
//!             // Fails if the add-on unloads before the closure has run.
//!             let _selection = receive.recv();
//!         }
//!     });
//!     Ok(())
//! }
//! ```
//!
//! When the add-on unloads, closures that have not run yet are dropped before
//! [`Addon::unload`](crate::Addon::unload) is called, and new ones are refused. So
//! `unload` can join threads that wait for a reply through a channel: it disconnects.
//! Join your threads there; a thread that outlives the add-on runs code that is gone.
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::{self, ThreadId};

use crate::{Error, Result};

#[cfg(archicad_native)]
mod bridge;

type Job = Box<dyn FnOnce() + Send>;

struct State {
    /// Set while the add-on is loaded.
    main: Option<ThreadId>,
    enabled: bool,
    next: u64,
    jobs: VecDeque<(u64, Job)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    main: None,
    enabled: false,
    next: 0,
    jobs: VecDeque::new(),
});

/// Held while posting to Archicad, so that the add-on cannot unload in between. The handler
/// that runs the closures does not take it.
static POSTING: Mutex<()> = Mutex::new(());

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this is the thread Archicad loaded the add-on on. `false` outside Archicad.
pub fn is_main_thread() -> bool {
    state().main == Some(thread::current().id())
}

/// Makes [`run`] usable, and keeps the add-on in memory. Call it on the main thread.
pub fn enable() -> Result<()> {
    if cfg!(not(archicad_native)) {
        return Err(Error::NoHost);
    }
    if !is_main_thread() {
        return Err(Error::Other(
            "main_thread::enable has to be called on the main thread".into(),
        ));
    }
    native!(bridge::ffi::arc_main_thread_enable())?;
    state().enabled = true;
    Ok(())
}

/// Queues `job` to run on the main thread, and returns without waiting for it. It can be
/// called from any thread; on the main thread the job runs after the current one returns.
///
/// The job may use all of the API, including [`undoable()`](crate::undoable). A panic in it
/// is written to the report window. To get a result back, send it through a channel, and do
/// not wait for it on the main thread.
///
/// Fails if [`enable`] has not been called, or the add-on is unloading.
pub fn run(job: impl FnOnce() + Send + 'static) -> Result<()> {
    if cfg!(not(archicad_native)) {
        return Err(Error::NoHost);
    }
    let _posting = POSTING.lock().unwrap_or_else(PoisonError::into_inner);
    let id = {
        let mut state = state();
        if !state.enabled {
            return Err(Error::Other(
                "main_thread::run needs main_thread::enable, and a loaded add-on".into(),
            ));
        }
        state.next += 1;
        let id = state.next;
        state.jobs.push_back((id, Box::new(job)));
        id
    };
    let posted: Result<()> = native!(bridge::ffi::arc_main_thread_post());
    if let Err(error) = posted {
        // Dropped outside of the lock, as dropping it may run code of the caller.
        let unposted = {
            let mut state = state();
            let index = state.jobs.iter().position(|(other, _)| *other == id);
            index.and_then(|index| state.jobs.remove(index))
        };
        // Gone already means that an earlier post has run it.
        if unposted.is_some() {
            return Err(error);
        }
    }
    Ok(())
}

/// Runs the queued jobs. Called by Archicad on the main thread.
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_main_thread_drain() {
    // Jobs queued by these jobs have events of their own.
    let count = state().jobs.len();
    for _ in 0..count {
        let job = state().jobs.pop_front();
        let Some((_, job)) = job else {
            break;
        };
        if catch_unwind(AssertUnwindSafe(job)).is_err() {
            let _ = crate::report("main_thread: a job panicked");
        }
    }
}

/// Called when Archicad loads the add-on, on the main thread.
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn loaded() {
    state().main = Some(thread::current().id());
}

/// Drops what has not run and refuses more. Called before the add-on unloads.
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn shutdown() {
    let jobs = {
        let _posting = POSTING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = state();
        state.main = None;
        state.enabled = false;
        std::mem::take(&mut state.jobs)
    };
    for job in jobs {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(job)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_archicad() {
        if cfg!(not(archicad_native)) {
            assert_eq!(enable(), Err(Error::NoHost));
            assert_eq!(run(|| {}), Err(Error::NoHost));
        }
    }
}

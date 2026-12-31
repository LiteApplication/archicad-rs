//! Archicad's progress window, for long operations.
//!
//! The window closes when the [`ProgressWindow`] is dropped, so also on an early return
//! with `?`. Only one can be open at a time.
//!
//! ```no_run
//! use archicad::progress::ProgressWindow;
//!
//! # fn main() -> archicad::Result<()> {
//! let elements = archicad::selection()?;
//! let mut window = ProgressWindow::open("Checking", 1)?;
//! window.next_phase("Elements", elements.len() as u32)?;
//! for (done, element) in elements.iter().enumerate() {
//!     if window.is_canceled()? {
//!         break;
//!     }
//!     // Work on `element`.
//!     window.set(done as u32 + 1)?;
//! }
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use std::marker::PhantomData;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Error, Result};

static OPEN: AtomicBool = AtomicBool::new(false);

/// An open progress window. Dropping it closes the window.
#[derive(Debug)]
pub struct ProgressWindow {
    phases_left: u32,
    /// The maximum of the current phase; `None` before the first one.
    max: Option<u32>,
    /// Archicad's window belongs to the main thread.
    main_thread: PhantomData<*const ()>,
}

impl ProgressWindow {
    /// Opens the window for an operation of `phases` phases. Start each with
    /// [`next_phase`](Self::next_phase).
    pub fn open(title: &str, phases: u32) -> Result<Self> {
        check_text(title)?;
        let count = i32::try_from(phases)
            .ok()
            .filter(|&n| (1..=i32::from(i16::MAX)).contains(&n))
            .ok_or_else(|| Error::Other("a progress window has 1 to 32767 phases".into()))?;
        if OPEN.swap(true, Ordering::SeqCst) {
            return Err(Error::Other("a progress window is already open".into()));
        }
        let opened: Result<()> = native!(ffi::arc_pw_open(title, count));
        if let Err(error) = opened {
            OPEN.store(false, Ordering::SeqCst);
            return Err(error);
        }
        Ok(Self {
            phases_left: phases,
            max: None,
            main_thread: PhantomData,
        })
    }

    /// Starts the next phase, with a bar going from 0 to `max`.
    pub fn next_phase(&mut self, subtitle: &str, max: u32) -> Result<()> {
        check_text(subtitle)?;
        if self.phases_left == 0 {
            return Err(Error::Other("all the phases have been started".into()));
        }
        let limit = i32::try_from(max)
            .map_err(|_| Error::Other("the maximum of a phase is too large".into()))?;
        let started: Result<()> = native!(ffi::arc_pw_next_phase(subtitle, limit));
        started?;
        self.phases_left -= 1;
        self.max = Some(max);
        Ok(())
    }

    /// Moves the bar of the current phase. Values past its maximum fill it.
    pub fn set(&mut self, value: u32) -> Result<()> {
        let Some(max) = self.max else {
            return Err(Error::Other("start a phase with next_phase first".into()));
        };
        let value = i32::try_from(value.min(max)).unwrap_or(i32::MAX);
        native!(ffi::arc_pw_set(value))
    }

    /// Whether the user has asked to cancel. It is up to you to stop.
    pub fn is_canceled(&self) -> Result<bool> {
        native!(ffi::arc_pw_canceled())
    }

    /// Closes the window, the same as dropping it.
    pub fn close(self) {}
}

impl Drop for ProgressWindow {
    fn drop(&mut self) {
        #[cfg(archicad_native)]
        let _ = ffi::arc_pw_close();
        OPEN.store(false, Ordering::SeqCst);
    }
}

fn check_text(text: &str) -> Result<()> {
    if text.contains('\0') {
        return Err(Error::Other("the text cannot contain a zero byte".into()));
    }
    Ok(())
}

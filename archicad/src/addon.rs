//! Add-on lifecycle: what Archicad calls, routed to the user's [`Addon`].
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::{Error, Result};

/// An Archicad add-on. Register the implementing type with [`crate::addon!`].
pub trait Addon: 'static {
    /// Called once, when Archicad loads the add-on.
    fn load(&mut self) -> Result<()> {
        Ok(())
    }

    /// Called when a menu item is clicked. `id` is the one declared under
    /// `[package.metadata.archicad]` in Cargo.toml.
    fn menu(&mut self, id: &str) -> Result<()> {
        let _ = id;
        Ok(())
    }

    /// Called when another add-on calls this one with [`crate::addons::call`]. An error is
    /// written to the report window and reaches the caller as a failure; no message box opens.
    fn on_call(&mut self) -> Result<()> {
        Ok(())
    }

    /// Called before Archicad unloads the add-on.
    fn unload(&mut self) {}
}

/// Registers the add-on type. It is created with `Default` when Archicad first needs it.
///
/// Archicad normally loads an add-on when one of its menu items is first clicked. With
/// `addon!(MyAddon, preload)` it is loaded when Archicad starts, which add-ons that
/// subscribe to [`events`](crate::events) in [`Addon::load`] want.
#[macro_export]
macro_rules! addon {
    ($ty:ty) => {
        $crate::addon!(@register $ty, false);
    };
    ($ty:ty, preload) => {
        $crate::addon!(@register $ty, true);
    };
    (@register $ty:ty, $preload:literal) => {
        #[unsafe(no_mangle)]
        fn __archicad_create_addon() -> ::std::boxed::Box<dyn $crate::Addon> {
            ::std::boxed::Box::new(<$ty as ::std::default::Default>::default())
        }

        // Read here, in the add-on's crate, so that `archicad` itself is not rebuilt per add-on.
        #[unsafe(no_mangle)]
        fn __archicad_menu_ids() -> &'static str {
            ::std::option_env!("ARCHICAD_MENU_IDS").unwrap_or("")
        }

        #[unsafe(no_mangle)]
        fn __archicad_preload() -> bool {
            $preload
        }
    };
}

#[cfg(archicad_native)]
unsafe extern "Rust" {
    // Defined by `addon!` in the add-on crate.
    safe fn __archicad_create_addon() -> Box<dyn Addon>;
    safe fn __archicad_menu_ids() -> &'static str;
    safe fn __archicad_preload() -> bool;
}

#[cfg(not(archicad_native))]
fn __archicad_create_addon() -> Box<dyn Addon> {
    struct Nothing;
    impl Addon for Nothing {}
    Box::new(Nothing)
}

#[cfg(not(archicad_native))]
fn __archicad_menu_ids() -> &'static str {
    ""
}

thread_local! {
    // Archicad calls add-ons on its main thread only.
    static ADDON: RefCell<Option<Box<dyn Addon>>> = const { RefCell::new(None) };
}

/// Runs `f` on the add-on, reporting errors and panics instead of crashing Archicad.
fn with_addon(what: &str, f: impl FnOnce(&mut dyn Addon) -> Result<()>) {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        ADDON.with(|cell| {
            // Re-entrant calls (an event raised by the add-on's own dialog) are ignored.
            let Ok(mut slot) = cell.try_borrow_mut() else {
                return Ok(());
            };
            f(slot.get_or_insert_with(__archicad_create_addon).as_mut())
        })
    }));
    let error = match outcome {
        Ok(Ok(())) => return,
        Ok(Err(e)) => e,
        Err(panic) => Error::Other(
            panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into()),
        ),
    };
    let _ = crate::alert("Add-on error", &format!("{what}: {error}"));
}

/// Lets `menu_addon!` reject a misspelled id at compile time. `all` holds the ids, one per line.
/// Builds made without `cargo archicad` don't know them, and accept any.
pub const fn declares_menu_id(id: &str, all: Option<&str>) -> bool {
    let Some(all) = all else {
        return true;
    };
    let (all, id) = (all.as_bytes(), id.as_bytes());
    if all.is_empty() {
        return true;
    }
    let (mut start, mut end) = (0, 0);
    while end <= all.len() {
        if end == all.len() || all[end] == b'\n' {
            let mut i = 0;
            while i < id.len() && start + i < end && all[start + i] == id[i] {
                i += 1;
            }
            if i == id.len() && start + i == end {
                return true;
            }
            start = end + 1;
        }
        end += 1;
    }
    false
}

fn menu_ids() -> impl Iterator<Item = &'static str> {
    __archicad_menu_ids().split('\n').filter(|s| !s.is_empty())
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_menu_len() -> usize {
    menu_ids().count()
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_on_menu(index: i16) {
    // Item 1 of the string resource is the menu title, but Archicad counts items from 1.
    let Some(id) = usize::try_from(index)
        .ok()
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| menu_ids().nth(i))
    else {
        return;
    };
    with_addon(id, |addon| addon.menu(id));
}

#[cfg(archicad_native)]
pub(crate) fn arc_preload() -> bool {
    __archicad_preload()
}

/// False if the add-on failed or is busy.
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_on_call() -> bool {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        ADDON.with(|cell| {
            let Ok(mut slot) = cell.try_borrow_mut() else {
                return Err(Error::Other("the add-on is busy".into()));
            };
            slot.get_or_insert_with(__archicad_create_addon).on_call()
        })
    }));
    match outcome {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            let _ = crate::report(&format!("call: {error}"));
            false
        }
        Err(_) => {
            let _ = crate::report("call: panic");
            false
        }
    }
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_on_load() {
    crate::main_thread::loaded();
    with_addon("load", |addon| addon.load());
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
pub(crate) fn arc_on_unload() {
    // Before `unload`, so that threads waiting for a queued job are let go.
    crate::main_thread::shutdown();
    with_addon("unload", |addon| {
        addon.unload();
        Ok(())
    });
    crate::dialogs::shutdown();
    // After `unload`, so that it can still hear events.
    crate::events::shutdown();
}

/// The body of an undoable command, handed to C++.
pub(crate) struct UndoAction<'a> {
    pub(crate) body: Option<Box<dyn FnOnce() -> Result<()> + 'a>>,
    pub(crate) error: Option<Error>,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
impl UndoAction<'_> {
    pub(crate) fn run(&mut self) -> bool {
        let Some(body) = self.body.take() else {
            return false;
        };
        match catch_unwind(AssertUnwindSafe(body)) {
            Ok(Ok(())) => true,
            Ok(Err(e)) => {
                self.error = Some(e);
                false
            }
            Err(_) => {
                self.error = Some(Error::Other("panic inside an undoable command".into()));
                false
            }
        }
    }
}

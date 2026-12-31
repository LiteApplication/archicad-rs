//! Calling another add-on built with this library.
//!
//! Archicad loads the called add-on if it is not in memory, runs its
//! [`Addon::on_call`](crate::Addon::on_call) and unloads it again, unless something keeps it
//! loaded. An add-on that is not preloaded and keeps nothing running is so read from disk on
//! every call, which is how it can be rebuilt while Archicad runs. The self test under
//! `examples/` uses this.
//!
//! No data is passed: agree on a file or the like.
use crate::{Error, Result};

#[cfg(archicad_native)]
mod bridge;

/// Runs [`Addon::on_call`](crate::Addon::on_call) of the add-on with these identifiers, the
/// `developer-id` and `local-id` under `[package.metadata.archicad]` in its Cargo.toml.
/// Returns once it has run.
///
/// The add-on has to be listed in the Add-On Manager, and to have been there when Archicad
/// started. Fails if it is not, or if its handler failed.
///
/// ```no_run
/// # fn main() -> archicad::Result<()> {
/// archicad::addons::call(1, 34)?;
/// # Ok(())
/// # }
/// ```
pub fn call(developer_id: u32, local_id: u32) -> Result<()> {
    native!(bridge::ffi::arc_addons_call(developer_id, local_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_archicad() {
        if cfg!(not(archicad_native)) {
            assert_eq!(call(1, 2), Err(crate::Error::NoHost));
        }
    }
}

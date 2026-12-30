//! The add-on's own preferences: a block of bytes Archicad keeps for it, in its preferences
//! and in saved project files.
//!
//! What the bytes mean is up to the add-on. The version number stored beside them says which
//! layout they have, so that a newer add-on can convert older data.
//!
//! ```no_run
//! use archicad::preferences;
//!
//! # fn main() -> archicad::Result<()> {
//! let runs = match preferences::load()? {
//!     Some(saved) if saved.version == 1 => saved.data.first().copied().unwrap_or(0),
//!     _ => 0,
//! };
//! preferences::save(1, &[runs.saturating_add(1)])?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Result};

/// What [`load`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    /// The number given to [`save`].
    pub version: i32,
    /// The bytes given to [`save`].
    pub data: Vec<u8>,
    /// The data was written on a platform with another byte order, for instance into a
    /// project file made on an old Mac. Numbers in it need their bytes swapped.
    pub foreign: bool,
}

/// The stored preferences, or `None` if there are none.
#[cfg_attr(not(archicad_native), allow(unused_mut))]
pub fn load() -> Result<Option<Preferences>> {
    let mut data = Vec::new();
    let mut foreign = false;
    let version: Result<i32> = native!(ffi::arc_load_preferences(&mut data, &mut foreign));
    Ok(Some(Preferences {
        version: version?,
        data,
        foreign,
    })
    .filter(|p| p.version != 0))
}

/// Replaces the stored preferences. The version must not be 0, which Archicad uses to say
/// that nothing is stored.
///
/// Archicad's documentation also counts a size of 0 as nothing stored, so do not rely on
/// [`load`] telling an empty `data` apart from no preferences.
pub fn save(version: i32, data: &[u8]) -> Result<()> {
    check(version, data.len())?;
    native!(ffi::arc_save_preferences(version, data))
}

/// Sets what goes into project files saved in the format of an older Archicad, for an add-on
/// whose preferences changed layout since. `archicad` is that version's number, such as 28.
/// It must be at least 23 and older than the one the add-on is built for.
pub fn save_for_old_version(archicad: u32, version: i32, data: &[u8]) -> Result<()> {
    check(version, data.len())?;
    native!(ffi::arc_save_old_preferences(archicad, version, data))
}

fn check(version: i32, len: usize) -> Result<()> {
    if version == 0 {
        return Err(Error::Other("preferences cannot have version 0".into()));
    }
    // `GSSize` is a signed 32-bit number on some platforms.
    if i32::try_from(len).is_err() {
        return Err(Error::Other("preferences are limited to 2 GiB".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_zero_is_rejected() {
        assert_eq!(
            save(0, &[1]),
            Err(Error::Other("preferences cannot have version 0".into()))
        );
    }

    #[cfg(not(archicad_native))]
    #[test]
    fn without_a_host_there_is_nothing_to_call() {
        assert_eq!(load(), Err(Error::NoHost));
        assert_eq!(save(1, &[]), Err(Error::NoHost));
    }
}

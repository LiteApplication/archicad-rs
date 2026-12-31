//! The box around an element.
#[cfg(not(archicad_native))]
use crate::Error;
#[cfg(archicad_native)]
use crate::view::bridge::ffi;
use crate::{Guid, Result};

/// A box with sides along the axes: its minimum and maximum corner as `x, y, z` in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: (f64, f64, f64),
    pub max: (f64, f64, f64),
}

/// The box around an element of the current database. Fails if there is no such element.
pub fn bounds(guid: Guid) -> Result<Bounds> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_bounds(&guid)?;
        Ok(Bounds {
            min: (raw.x_min, raw.y_min, raw.z_min),
            max: (raw.x_max, raw.y_max, raw.z_max),
        })
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

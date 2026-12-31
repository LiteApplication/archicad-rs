//! Elements that run into each other.
#[cfg(archicad_native)]
use super::bridge::ffi;
use crate::{Error, Guid, Result};

/// What counts as a collision for [`collisions`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CollisionSettings {
    /// Bodies collide when they share more than this volume, in cubic metres.
    pub volume_tolerance: f64,
    /// Also check surfaces: they collide when they share more than this area, in square
    /// metres. `None` does not check them.
    pub surface_tolerance: Option<f64>,
}

impl Default for CollisionSettings {
    fn default() -> Self {
        CollisionSettings {
            volume_tolerance: 0.0001,
            surface_tolerance: None,
        }
    }
}

/// Two elements that collide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Collision {
    /// An element of the first group.
    pub first: Guid,
    /// An element of the second group.
    pub second: Guid,
    /// Their bodies collide.
    pub body: bool,
    /// Their clearance zones collide.
    pub clearance: bool,
}

/// The collisions between the elements of two groups. An element in both groups is not
/// reported as colliding with itself. Fails if any element does not exist.
pub fn collisions(
    first: &[Guid],
    second: &[Guid],
    settings: &CollisionSettings,
) -> Result<Vec<Collision>> {
    let surface = settings.surface_tolerance;
    for tolerance in [Some(settings.volume_tolerance), surface]
        .into_iter()
        .flatten()
    {
        if !(tolerance.is_finite() && tolerance >= 0.0) {
            return Err(Error::Other(format!(
                "a tolerance cannot be negative or infinite, not {tolerance}"
            )));
        }
    }
    if first.is_empty() || second.is_empty() {
        return Ok(Vec::new());
    }
    #[cfg(archicad_native)]
    {
        let list = ffi::arc_element_collisions(
            first,
            second,
            settings.volume_tolerance,
            surface.is_some(),
            surface.unwrap_or(0.0),
        )?;
        Ok(list
            .into_iter()
            .map(|c| Collision {
                first: c.first,
                second: c.second,
                body: c.body,
                clearance: c.clearance,
            })
            .collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_tolerances_are_rejected() {
        for bad in [-1.0, f64::NAN, f64::INFINITY] {
            let settings = CollisionSettings {
                surface_tolerance: Some(bad),
                ..Default::default()
            };
            assert!(matches!(
                collisions(&[], &[], &settings),
                Err(Error::Other(_))
            ));
        }
    }
}

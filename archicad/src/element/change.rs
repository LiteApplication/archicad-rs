//! Changing the ends and settings of single elements.
use std::f64::consts::TAU;

#[cfg(archicad_native)]
use super::bridge::ffi;
use crate::{Error, Guid, Result};

/// Moves the two ends of a wall's, beam's or line's reference line. Call it inside
/// [`crate::undoable()`].
///
/// Polygonal walls and beams with more than one segment are refused.
pub fn set_ends(guid: Guid, from: (f64, f64), to: (f64, f64)) -> Result<()> {
    if ![from.0, from.1, to.0, to.1].iter().all(|v| v.is_finite()) || from == to {
        return Err(Error::Other(
            "the ends must be two different finite points".into(),
        ));
    }
    native!(ffi::arc_element_set_ends(&guid, from.0, from.1, to.0, to.1))
}

/// New settings for a wall. What is left at `None` stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WallChange {
    /// Setting it removes the link to a top story.
    pub height: Option<f64>,
    /// Height of the bottom above the home story.
    pub base_offset: Option<f64>,
    /// Only straight and curved walls of a basic structure have one to set.
    pub thickness: Option<f64>,
    /// Angle of the arc between the ends; 0 makes the wall straight. Not for polygonal walls.
    pub arc_angle: Option<f64>,
    /// Whether the body is flipped to the other side of the reference line.
    pub flipped: Option<bool>,
}

/// New settings for a slab. What is left at `None` stays as it is. See
/// [`set_outline`](super::set_outline) for its shape.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SlabChange {
    /// Only slabs of a basic structure have one to set.
    pub thickness: Option<f64>,
    /// Height of the reference plane above the home story.
    pub level: Option<f64>,
}

/// New settings for an object or lamp. What is left at `None` stays as it is. See
/// [`Resize`](super::Resize) for its width and depth.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ObjectChange<'a> {
    pub at: Option<(f64, f64)>,
    pub angle: Option<f64>,
    /// Height above the home story.
    pub level: Option<f64>,
    pub mirrored: Option<bool>,
    /// Name of another library part to use instead. Its parameters start at their defaults,
    /// while the width and depth of the element stay.
    pub name: Option<&'a str>,
}

/// New settings for a window or door. What is left at `None` stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OpeningChange {
    /// Distance of its center from the start of the wall.
    pub position: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// Height of its bottom above the bottom of the wall.
    pub sill: Option<f64>,
    /// Whether it opens to the other side of the wall.
    pub flipped: Option<bool>,
    /// Whether left and right are swapped.
    pub mirrored: Option<bool>,
}

/// "Keep" crosses into C++ as NaN.
fn number(name: &str, value: Option<f64>) -> Result<f64> {
    match value {
        None => Ok(f64::NAN),
        Some(v) if v.is_finite() => Ok(v),
        Some(v) => Err(Error::Other(format!("{name} must be finite, not {v}"))),
    }
}

fn positive(name: &str, value: Option<f64>) -> Result<f64> {
    match value {
        Some(v) if !(v.is_finite() && v > 0.0) => {
            Err(Error::Other(format!("{name} must be positive, not {v}")))
        }
        _ => number(name, value),
    }
}

fn flag(value: Option<bool>) -> f64 {
    value.map_or(f64::NAN, |v| f64::from(u8::from(v)))
}

impl WallChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = self.values()?;
        native!(ffi::arc_element_change_wall(&guid, &values))
    }

    fn values(&self) -> Result<[f64; 5]> {
        if self.arc_angle.is_some_and(|a| a.abs() >= TAU) {
            return Err(Error::Other("arc_angle must be between -2π and 2π".into()));
        }
        Ok([
            positive("height", self.height)?,
            number("base_offset", self.base_offset)?,
            positive("thickness", self.thickness)?,
            number("arc_angle", self.arc_angle)?,
            flag(self.flipped),
        ])
    }
}

impl SlabChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = [
            positive("thickness", self.thickness)?,
            number("level", self.level)?,
        ];
        native!(ffi::arc_element_change_slab(&guid, &values))
    }
}

impl ObjectChange<'_> {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = [
            number("at", self.at.map(|p| p.0))?,
            number("at", self.at.map(|p| p.1))?,
            number("angle", self.angle)?,
            number("level", self.level)?,
            flag(self.mirrored),
        ];
        if self.name == Some("") {
            return Err(Error::Other("the library part name is empty".into()));
        }
        native!(ffi::arc_element_change_object(
            &guid,
            &values,
            self.name.unwrap_or("")
        ))
    }
}

impl OpeningChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = [
            number("position", self.position)?,
            positive("width", self.width)?,
            positive("height", self.height)?,
            number("sill", self.sill)?,
            flag(self.flipped),
            flag(self.mirrored),
        ];
        native!(ffi::arc_element_change_opening(&guid, &values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_settings_are_kept() {
        let change = WallChange {
            flipped: Some(true),
            base_offset: Some(-0.5),
            ..Default::default()
        };
        let [height, base, thickness, arc, flipped] = change.values().unwrap();
        assert!(height.is_nan() && thickness.is_nan() && arc.is_nan());
        assert_eq!((base, flipped), (-0.5, 1.0));
    }

    #[test]
    fn nonsense_is_rejected_before_reaching_archicad() {
        let change = WallChange {
            height: Some(0.0),
            ..Default::default()
        };
        assert!(matches!(change.apply(Guid::NULL), Err(Error::Other(_))));
        let ends = set_ends(Guid::NULL, (1.0, 1.0), (1.0, 1.0));
        assert!(matches!(ends, Err(Error::Other(_))));
    }
}

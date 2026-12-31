//! Image files placed on the plan as picture elements.
//!
//! ```no_run
//! use archicad::{Picture, create};
//!
//! fn place() -> archicad::Result<()> {
//!     archicad::undoable("Place logo", || {
//!         create!(Picture { file: "C:/images/logo.png", at: (1.0, 2.0), width: 4.0 })?;
//!         Ok(())
//!     })
//! }
//! ```

#[cfg(archicad_native)]
mod bridge;
mod header;
#[cfg(archicad_native)]
use bridge::ffi;

use std::path::PathBuf;

use crate::{Error, Guid, Result};

/// Bigger files are refused.
const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// A PNG, JPEG, GIF, BMP or TIFF image to place on the plan. The image is copied into the
/// project.
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub file: PathBuf,
    /// The lower left corner, before rotation.
    pub at: (f64, f64),
    /// Width on the plan in metres.
    pub width: f64,
    /// Height on the plan in metres; keeps the proportions of the image when `None`.
    pub height: Option<f64>,
    /// Rotation in radians.
    pub angle: f64,
    pub mirrored: bool,
    /// Draws white pixels as transparent.
    pub transparent: bool,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

/// What [`info`] knows about a picture element.
#[derive(Debug, Clone, PartialEq)]
pub struct PictureInfo {
    /// Lower left corner of the box Archicad keeps for it.
    pub min: (f64, f64),
    /// Upper right corner of that box.
    pub max: (f64, f64),
    /// Rotation in radians.
    pub angle: f64,
    pub mirrored: bool,
    pub transparent: bool,
    pub story: i16,
    pub name: String,
}

/// A checked picture: the file's content and the size on the plan.
#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Checked {
    content: Vec<u8>,
    image: header::Image,
    height: f64,
    name: String,
}

impl Picture {
    fn check(&self) -> Result<Checked> {
        let fail = |what: String| Err(Error::Other(what));
        if ![self.at.0, self.at.1, self.angle]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1e9)
        {
            return fail("the position and angle must be finite numbers of a sensible size".into());
        }
        let size = |v: f64| v.is_finite() && (1e-3..=1e5).contains(&v);
        if !size(self.width) || !self.height.is_none_or(size) {
            return fail("the width and height must be between 1 mm and 100 km".into());
        }
        let file = self.file.display();
        let unreadable = |e: std::io::Error| Error::Other(format!("cannot read {file}: {e}"));
        let metadata = std::fs::metadata(&self.file).map_err(unreadable)?;
        if !metadata.is_file() || metadata.len() > MAX_BYTES {
            return fail(format!("{file} is not a file of at most 100 MB"));
        }
        let content = std::fs::read(&self.file).map_err(unreadable)?;
        let Some(image) = header::read(&content) else {
            return fail(format!(
                "{file} is not a complete PNG, JPEG, GIF, BMP or TIFF image"
            ));
        };
        let height = self
            .height
            .unwrap_or_else(|| self.width * f64::from(image.height) / f64::from(image.width));
        if !size(height) {
            return fail("the image is too narrow or too flat for this width".into());
        }
        let name = self
            .file
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Ok(Checked {
            content,
            image,
            height,
            name,
        })
    }

    /// Places the picture. Call it inside [`crate::undoable()`].
    pub fn create(&self) -> Result<Guid> {
        let checked = self.check()?;
        #[cfg(archicad_native)]
        {
            let picture = ffi::ArcPicture {
                x_min: self.at.0,
                y_min: self.at.1,
                x_max: self.at.0 + self.width,
                y_max: self.at.1 + checked.height,
                angle: self.angle.rem_euclid(std::f64::consts::TAU),
                mirrored: self.mirrored,
                transparent: self.transparent,
                story: 0,
                name: String::new(),
            };
            // Only Archicad's record of the image; the size on the plan does not use it.
            let pixels = |v: u32| i16::try_from(v).unwrap_or(i16::MAX);
            ffi::arc_picture_create(
                &checked.content,
                checked.image.format as u8,
                &checked.name,
                &picture,
                pixels(checked.image.width),
                pixels(checked.image.height),
                self.story.map_or(f64::NAN, f64::from),
            )
            .map_err(Error::from)
        }
        #[cfg(not(archicad_native))]
        {
            Err(Error::NoHost)
        }
    }
}

/// Where a picture element is. Fails for other elements.
pub fn info(guid: Guid) -> Result<PictureInfo> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_picture_info(&guid)?;
        Ok(PictureInfo {
            min: (raw.x_min, raw.y_min),
            max: (raw.x_max, raw.y_max),
            angle: raw.angle,
            mirrored: raw.mirrored,
            transparent: raw.transparent,
            story: raw.story,
            name: raw.name,
        })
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
    fn bad_values_are_refused_before_archicad() {
        let picture = Picture {
            file: "no-such-file.png".into(),
            width: 1.0,
            ..Picture::default()
        };
        assert!(picture.check().is_err());
        let flat = Picture {
            width: 0.0,
            ..picture
        };
        assert!(flat.check().is_err());
    }
}

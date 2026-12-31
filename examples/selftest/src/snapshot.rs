//! Pictures of what was created.

use std::path::Path;

use archicad::documentation::{self, ImageFormat};
use archicad::{Error, Result};

/// Writes a PNG of the floor plan zoomed to `area` (minimum and maximum corner in metres;
/// `None` fits everything), or of the whole model in the 3D window when `three_d`, where
/// `area` is ignored. `path` is absolute and ends in `.png`. It changes the front window, so
/// it is not for use inside an undo step.
pub fn save(area: Option<((f64, f64), (f64, f64))>, three_d: bool, path: &Path) -> Result<()> {
    if !is_png(path) {
        return Err(Error::Other("a snapshot is a .png file".into()));
    }
    if three_d {
        documentation::show_3d()?;
    } else {
        documentation::show_floor_plan(area)?;
    }
    // The demo version refuses every kind of saving.
    if documentation::is_demo_version()? {
        documentation::capture_window(path)
    } else {
        documentation::export_image(path, ImageFormat::Png)
    }
}

fn is_png(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_png() {
        assert!(is_png(Path::new("a/plan.PNG")));
        assert!(!is_png(Path::new("plan.bmp")));
        assert!(!is_png(Path::new("png")));
    }
}

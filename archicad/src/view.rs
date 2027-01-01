//! What the windows show: zoom, highlighted elements, and the projection, cutting planes and
//! styles of the 3D window. [`preserving`] and [`ViewState`] put all of it back afterwards.
//!
//! Plan coordinates are in metres and angles in radians. None of this changes the model, so
//! no [`crate::undoable()`] is needed. For the box around an element see
//! [`element::bounds`](crate::element::bounds).
//!
//! ```no_run
//! use archicad::view::{self, Color, Highlight};
//!
//! fn point_out() -> archicad::Result<()> {
//!     let selected = archicad::selection()?;
//!     view::zoom_to(&selected)?;
//!     let red: Vec<_> = selected.iter().map(|&g| (g, Color::rgb(1.0, 0.0, 0.0))).collect();
//!     view::highlight(&red, &Highlight::default())
//! }
//! ```
#[cfg(archicad_native)]
pub(crate) mod bridge;
mod state;
mod three_d;

pub use state::{ViewState, preserving};
pub use three_d::{
    CutPlane, CuttingPlanes, ParallelView, PerspectiveView, Projection, Styles, cutting_planes,
    projection, set_current_style, set_cutting_enabled, set_cutting_planes, set_perspective_mode,
    set_projection, show_all_in_3d, show_selection_in_3d, styles,
};

#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// The minimum and maximum corner of a rectangle of the plan.
pub type Area = ((f64, f64), (f64, f64));

/// Zooms the 2D window in front to these elements. Fails if there are none, or if one of
/// them does not exist.
pub fn zoom_to(guids: &[Guid]) -> Result<()> {
    if guids.is_empty() {
        return Err(Error::Other("there is no element to zoom to".into()));
    }
    native!(ffi::arc_view_zoom_to(guids))
}

/// Zooms the window in front to the selected elements. Fails if nothing is selected.
pub fn zoom_to_selection() -> Result<()> {
    if crate::selection()?.is_empty() {
        return Err(Error::Other("nothing is selected".into()));
    }
    native!(ffi::arc_view_zoom_to_selection())
}

/// Zooms the window in front so that everything it shows fits. The 3D window is not rebuilt,
/// so this also frames what [`show_selection_in_3d`] left in it.
pub fn zoom_to_fit() -> Result<()> {
    native!(ffi::arc_view_zoom_to_fit())
}

/// The part of the drawing that the current 2D window shows. Fails in the 3D window.
pub fn zoom() -> Result<Area> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_zoom()?;
        Ok(((raw.x_min, raw.y_min), (raw.x_max, raw.y_max)))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Zooms the 2D window in front to `area`. The window keeps its proportions, so it may show
/// more than asked for.
pub fn set_zoom(area: Area) -> Result<()> {
    let ((x_min, y_min), (x_max, y_max)) = area;
    let finite = [x_min, y_min, x_max, y_max].iter().all(|v| v.is_finite());
    if !finite || x_min >= x_max || y_min >= y_max {
        return Err(Error::Other(
            "an area needs finite corners, the minimum below the maximum".into(),
        ));
    }
    native!(ffi::arc_view_set_zoom(x_min, y_min, x_max, y_max))
}

/// A color with its opacity, each part from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl Color {
    /// An opaque color.
    pub const fn rgb(red: f64, green: f64, blue: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha: 1.0,
        }
    }

    fn parts(self) -> Result<[f64; 4]> {
        let parts = [self.red, self.green, self.blue, self.alpha];
        if parts.iter().all(|v| (0.0..=1.0).contains(v)) {
            Ok(parts)
        } else {
            Err(Error::Other("the parts of a color go from 0 to 1".into()))
        }
    }
}

/// How [`highlight`] draws.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Highlight {
    /// Draw the highlighted elements as wireframes in the 3D window.
    pub wireframe_3d: bool,
    /// A color for all the other elements. Needs Archicad 26 or later.
    pub others: Option<Color>,
}

/// Colors elements on screen, replacing any highlight set before, until
/// [`clear_highlight`] is called. Fails if an element does not exist.
pub fn highlight(elements: &[(Guid, Color)], options: &Highlight) -> Result<()> {
    let guids: Vec<Guid> = elements.iter().map(|&(guid, _)| guid).collect();
    let mut colors = Vec::with_capacity(elements.len() * 4);
    for &(_, color) in elements {
        colors.extend(color.parts()?);
    }
    let others = match options.others {
        Some(color) => color.parts()?.to_vec(),
        None => Vec::new(),
    };
    native!(ffi::arc_view_highlight(
        &guids,
        &colors,
        options.wireframe_3d,
        &others
    ))
}

/// Removes the highlight set by [`highlight`].
pub fn clear_highlight() -> Result<()> {
    native!(ffi::arc_view_clear_highlight())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_bad_arguments() {
        assert!(matches!(zoom_to(&[]), Err(Error::Other(_))));
        assert!(matches!(
            set_zoom(((1.0, 0.0), (0.0, 1.0))),
            Err(Error::Other(_))
        ));
        let bright = [(Guid::NULL, Color::rgb(2.0, 0.0, 0.0))];
        assert!(matches!(
            highlight(&bright, &Highlight::default()),
            Err(Error::Other(_))
        ));
    }
}

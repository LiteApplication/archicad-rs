//! Reading and changing elements that already exist. Lengths are in metres and angles
//! in radians.
//!
//! Everything except [`info`], [`headers`], [`all_headers`], [`collisions`], [`outline()`], [`mesh_shape`], [`shell_shape`] and [`select`]
//! changes the model: call it inside [`crate::undoable()`].
//!
//! | | |
//! |---|---|
//! | Read many at once | [`headers`], [`all_headers`], [`collisions`] |
//! | Move, turn, mirror, raise | [`move_by`], [`rotate`], [`mirror`], [`elevate`], [`set_story`] |
//! | Copy | [`duplicate`], [`rotate_copy`], [`mirror_copy`] |
//! | Reshape | [`Resize`], [`set_ends`], [`set_outline`], [`set_mesh_shape`], [`set_shell_shape`], [`set_shell_contour`], [`add_shell_hole`], [`remove_shell_hole`] |
//! | Settings | [`WallChange`], [`SlabChange`], [`ObjectChange`], [`OpeningChange`] |
//! | Construction | [`ConstructionChange`], [`ColumnChange`], [`BeamChange`], [`RoofChange`], [`ZoneChange`], [`details`] |
//!
//! ```no_run
//! use archicad::element::{self, Geometry};
//!
//! fn raise_walls() -> archicad::Result<()> {
//!     archicad::undoable("Raise walls", || {
//!         for guid in archicad::selection()? {
//!             if let Geometry::Wall { height, .. } = element::info(guid)?.geometry {
//!                 let size = element::Resize {
//!                     height: Some(height + 0.5),
//!                     ..Default::default()
//!                 };
//!                 size.apply(guid)?;
//!             }
//!         }
//!         Ok(())
//!     })
//! }
//! ```
mod bounds;
#[cfg(archicad_native)]
mod bridge;
mod change;
mod collision;
pub(crate) mod construction;
mod header;
mod mesh;
mod outline;
mod shell;
mod transform;

pub use bounds::{Bounds, bounds};
#[cfg(archicad_native)]
use bridge::ffi;
pub use change::{ObjectChange, OpeningChange, SlabChange, WallChange, set_ends};
pub use collision::{Collision, CollisionSettings, collisions};
pub use construction::{
    Anchor, BeamChange, ColumnChange, ConstructionChange, Details, RoofChange, SlabPlane,
    Structure, WallReferenceLine, ZoneChange, details,
};
pub use header::{Header, all_headers, headers};
pub use mesh::{MeshShape, mesh_shape, set_mesh_shape};
pub use outline::{Outline, outline, set_outline};
pub use shell::{
    ShellShape, add_shell_hole, remove_shell_hole, set_shell_contour, set_shell_shape, shell_shape,
};
pub use transform::{duplicate, elevate, mirror, mirror_copy, rotate, rotate_copy, set_story};

use crate::{Error, Guid, Result};

/// What [`info`] knows about an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub guid: Guid,
    /// An `api::enums::ElemTypeID` value, as taken by [`crate::elements()`].
    pub type_id: i32,
    /// Index of the home story.
    pub story: i16,
    /// Attribute index of the layer.
    pub layer: i32,
    pub geometry: Geometry,
}

/// The shape of the element types this module understands.
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    Wall {
        /// Start of the reference line.
        from: (f64, f64),
        /// End of the reference line.
        to: (f64, f64),
        height: f64,
        /// `None` for composite and profiled walls, and for trapezoid and polygonal ones.
        thickness: Option<f64>,
    },
    Column {
        at: (f64, f64),
        angle: f64,
        height: f64,
        /// Cross section of the first segment (its diameter, twice, when round).
        width: f64,
        depth: f64,
    },
    /// An object from the libraries.
    Object {
        /// Name of the library part; empty when it is missing from the loaded libraries.
        name: String,
        at: (f64, f64),
        angle: f64,
        width: f64,
        depth: f64,
        /// Height above the story.
        level: f64,
    },
    /// Any other type of element.
    Other,
}

/// Reads an element.
pub fn info(guid: Guid) -> Result<Info> {
    #[cfg(archicad_native)]
    {
        Ok(Info::from_data(guid, ffi::arc_element_info(&guid)?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Drags elements horizontally. Call it inside [`crate::undoable()`].
///
/// As with dragging by hand, the other members of a group move along (unless groups are
/// suspended), and Archicad silently leaves out elements that cannot be edited, such as
/// locked ones.
pub fn move_by(guids: &[Guid], dx: f64, dy: f64) -> Result<()> {
    if !(dx.is_finite() && dy.is_finite()) {
        return Err(Error::Other("the offset must be finite".into()));
    }
    native!(ffi::arc_element_move(guids, dx, dy))
}

/// Replaces Archicad's selection. An empty slice deselects everything.
pub fn select(guids: &[Guid]) -> Result<()> {
    native!(ffi::arc_element_select(guids))
}

/// New dimensions for a wall, column or object. What is left at `None` stays as it is.
///
/// | element | accepts |
/// |---------|---------|
/// | wall    | `height`, `thickness` (straight or curved walls of a basic structure) |
/// | column  | `height`, `width`, `depth` (all segments; basic structure, not tapered) |
/// | object  | `width`, `depth` |
///
/// Setting the height of a wall or column removes its link to a top story. A round column
/// takes its diameter from `width` or `depth`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Resize {
    pub height: Option<f64>,
    pub thickness: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
}

impl Resize {
    /// Applies the dimensions. Call it inside [`crate::undoable()`].
    ///
    /// Fails, changing nothing, if a dimension does not apply to the element.
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let [height, thickness, width, depth] = self.values()?;
        native!(ffi::arc_element_resize(
            &guid, height, thickness, width, depth
        ))
    }

    /// Validated values, with NaN standing for "keep" on the C++ side.
    fn values(&self) -> Result<[f64; 4]> {
        let mut out = [f64::NAN; 4];
        let fields = [
            ("height", self.height),
            ("thickness", self.thickness),
            ("width", self.width),
            ("depth", self.depth),
        ];
        for (slot, (name, value)) in out.iter_mut().zip(fields) {
            if let Some(v) = value {
                if !(v.is_finite() && v > 0.0) {
                    return Err(Error::Other(format!("{name} must be positive, not {v}")));
                }
                *slot = v;
            }
        }
        Ok(out)
    }
}

#[cfg(archicad_native)]
impl Info {
    fn from_data(guid: Guid, d: ffi::ElementData) -> Info {
        let geometry = match d.shape {
            ffi::Shape::Wall => Geometry::Wall {
                from: (d.x, d.y),
                to: (d.x2, d.y2),
                height: d.height,
                thickness: Some(d.width).filter(|w| !w.is_nan()),
            },
            ffi::Shape::Column => Geometry::Column {
                at: (d.x, d.y),
                angle: d.angle,
                height: d.height,
                width: d.width,
                depth: d.depth,
            },
            ffi::Shape::Object => Geometry::Object {
                name: d.name,
                at: (d.x, d.y),
                angle: d.angle,
                width: d.width,
                depth: d.depth,
                level: d.level,
            },
            _ => Geometry::Other,
        };
        Info {
            guid,
            type_id: d.type_id,
            story: d.story,
            layer: d.layer,
            geometry,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_dimensions_are_kept() {
        let size = Resize {
            width: Some(0.5),
            ..Default::default()
        };
        let [height, thickness, width, depth] = size.values().unwrap();
        assert!(height.is_nan() && thickness.is_nan() && depth.is_nan());
        assert_eq!(width, 0.5);
    }

    #[test]
    fn nonsense_is_rejected_before_reaching_archicad() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let size = Resize {
                height: Some(bad),
                ..Default::default()
            };
            assert!(matches!(size.apply(Guid::NULL), Err(Error::Other(_))));
        }
        assert!(matches!(move_by(&[], f64::NAN, 0.0), Err(Error::Other(_))));
    }
}

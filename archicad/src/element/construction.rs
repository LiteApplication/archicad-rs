//! What elements are made of, their layer and reference position, and the settings of roofs,
//! zones, columns and beams.
use std::f64::consts::FRAC_PI_2;

#[cfg(archicad_native)]
use crate::construction::bridge::ffi;
use crate::{Error, Guid, Result};

/// What an element is made of, by the index of the attribute.
///
/// | element       | building material | composite | profile |
/// |---------------|-------------------|-----------|---------|
/// | wall          | yes               | yes       | yes     |
/// | polygonal wall| yes               |           |         |
/// | slab, roof    | yes               | yes       |         |
/// | column, beam  | yes               |           | yes     |
///
/// A composite or profile must be one that is available for that type of element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Structure {
    BuildingMaterial(i32),
    Composite(i32),
    Profile(i32),
}

/// Where the reference line lies in a wall. The `Core` positions need a composite, and a
/// profiled wall has no such setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallReferenceLine {
    Outside,
    Center,
    Inside,
    CoreOutside,
    CoreCenter,
    CoreInside,
}

/// Which plane of a slab its level refers to. The `Core` planes need a composite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlabPlane {
    Top,
    CoreTop,
    CoreBottom,
    Bottom,
}

/// The point of the cross section of a column or beam that lies on its axis or line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
const WALL_LINES: [WallReferenceLine; 6] = [
    WallReferenceLine::Outside,
    WallReferenceLine::Center,
    WallReferenceLine::Inside,
    WallReferenceLine::CoreOutside,
    WallReferenceLine::CoreCenter,
    WallReferenceLine::CoreInside,
];
#[cfg_attr(not(archicad_native), allow(dead_code))]
const SLAB_PLANES: [SlabPlane; 4] = [
    SlabPlane::Top,
    SlabPlane::CoreTop,
    SlabPlane::CoreBottom,
    SlabPlane::Bottom,
];
#[cfg_attr(not(archicad_native), allow(dead_code))]
const ANCHORS: [Anchor; 9] = [
    Anchor::TopLeft,
    Anchor::Top,
    Anchor::TopRight,
    Anchor::Left,
    Anchor::Center,
    Anchor::Right,
    Anchor::BottomLeft,
    Anchor::Bottom,
    Anchor::BottomRight,
];

/// The checked form of layer, structure and reference position that crosses into C++.
#[cfg_attr(not(archicad_native), allow(dead_code))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Parts {
    layer: i32,
    structure: u8,
    attribute: i32,
    reference: i32,
}

/// Which kinds of structure an element type takes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Allowed {
    pub composite: bool,
    pub profile: bool,
}

impl Parts {
    pub(crate) fn new(
        layer: Option<i32>,
        structure: Option<Structure>,
        reference: Option<i32>,
        allowed: Allowed,
    ) -> Result<Parts> {
        if layer.is_some_and(|l| l <= 0) {
            return Err(Error::Other("a layer index is positive".into()));
        }
        let (structure, attribute) = match structure {
            None => (0, 0),
            Some(Structure::BuildingMaterial(i)) => (1, i),
            Some(Structure::Composite(i)) if allowed.composite => (2, i),
            Some(Structure::Profile(i)) if allowed.profile => (3, i),
            Some(other) => {
                return Err(Error::Other(format!(
                    "this type of element cannot have the structure {other:?}"
                )));
            }
        };
        if structure != 0 && attribute <= 0 {
            return Err(Error::Other("an attribute index is positive".into()));
        }
        Ok(Parts {
            layer: layer.unwrap_or(0),
            structure,
            attribute,
            reference: reference.unwrap_or(-1),
        })
    }

    #[cfg(archicad_native)]
    pub(crate) fn ffi(self) -> ffi::ArcBuild {
        ffi::ArcBuild {
            layer: self.layer,
            structure: self.structure,
            attribute: self.attribute,
            reference: self.reference,
        }
    }
}

/// "Keep" crosses into C++ as NaN.
pub(crate) fn finite(name: &str, value: Option<f64>) -> Result<f64> {
    match value {
        None => Ok(f64::NAN),
        Some(v) if v.is_finite() => Ok(v),
        Some(v) => Err(Error::Other(format!("{name} must be finite, not {v}"))),
    }
}

pub(crate) fn positive(name: &str, value: Option<f64>) -> Result<f64> {
    match value {
        Some(v) if !(v.is_finite() && v > 0.0) => {
            Err(Error::Other(format!("{name} must be positive, not {v}")))
        }
        _ => finite(name, value),
    }
}

/// The slope of a roof plane: from flat to just short of vertical.
pub(crate) fn slope(value: Option<f64>) -> Result<f64> {
    match value {
        Some(v) if !(0.0..FRAC_PI_2).contains(&v) => Err(Error::Other(format!(
            "a roof slope is at least 0 and less than a right angle, not {v} radians"
        ))),
        _ => finite("slope", value),
    }
}

/// A name or ID as Archicad stores it.
pub(crate) fn text<'a>(name: &str, value: &'a str) -> Result<&'a str> {
    if value.encode_utf16().count() > 255 || value.contains('\0') {
        return Err(Error::Other(format!("{name} has at most 255 characters")));
    }
    Ok(value)
}

/// Layer, structure and reference position of an existing element. What is left at `None`
/// stays as it is.
///
/// ```no_run
/// use archicad::element::{ConstructionChange, Structure, WallReferenceLine};
///
/// fn to_composite(wall: archicad::Guid) -> archicad::Result<()> {
///     archicad::undoable("Composite", || {
///         ConstructionChange {
///             structure: Some(Structure::Composite(2)),
///             wall_line: Some(WallReferenceLine::CoreOutside),
///             ..Default::default()
///         }
///         .apply(wall)
///     })
/// }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ConstructionChange {
    /// Attribute index of the layer. Any element that has a layer of its own.
    pub layer: Option<i32>,
    /// Walls, slabs, roofs, columns and beams; see [`Structure`].
    pub structure: Option<Structure>,
    /// Walls only.
    pub wall_line: Option<WallReferenceLine>,
    /// Slabs only.
    pub slab_plane: Option<SlabPlane>,
    /// Columns and beams only.
    pub anchor: Option<Anchor>,
}

impl ConstructionChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    ///
    /// Fails if Archicad does not take over what was asked for.
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let parts = self.parts()?;
        native!(ffi::arc_construction_change(&guid, &parts.ffi()))
    }

    fn parts(&self) -> Result<Parts> {
        let references = [
            self.wall_line.map(|v| v as i32),
            self.slab_plane.map(|v| v as i32),
            self.anchor.map(|v| v as i32),
        ];
        if references.iter().flatten().count() > 1 {
            return Err(Error::Other(
                "an element has only one of wall_line, slab_plane and anchor".into(),
            ));
        }
        // The C++ side checks that the reference fits the element: tell it which was given.
        let reference = references
            .iter()
            .enumerate()
            .find_map(|(kind, value)| value.map(|v| kind as i32 * 100 + v));
        let all = Allowed {
            composite: true,
            profile: true,
        };
        Parts::new(self.layer, self.structure, reference, all)
    }
}

/// New settings for a column. What is left at `None` stays as it is. Its layer, structure
/// and anchor point are in [`ConstructionChange`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ColumnChange {
    /// Setting it removes the link to a top story.
    pub height: Option<f64>,
    /// Height of the bottom above the home story.
    pub base_offset: Option<f64>,
    /// Rotation around the axis.
    pub angle: Option<f64>,
    /// Cross section of every segment (basic structure only). A round column takes its
    /// diameter from `width` or `depth`.
    pub width: Option<f64>,
    pub depth: Option<f64>,
}

impl ColumnChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = [
            positive("height", self.height)?,
            finite("base_offset", self.base_offset)?,
            finite("angle", self.angle)?,
            positive("width", self.width)?,
            positive("depth", self.depth)?,
        ];
        native!(ffi::arc_construction_change_column(&guid, &values))
    }
}

/// New settings for a beam. What is left at `None` stays as it is. Its layer, structure and
/// anchor point are in [`ConstructionChange`], its ends in [`set_ends`](super::set_ends).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BeamChange {
    /// Height of the top of the beam above the story.
    pub level: Option<f64>,
    /// Cross section of every segment (basic structure only). A round beam takes its
    /// diameter from `width` or `height`.
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl BeamChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        let values = [
            finite("level", self.level)?,
            positive("width", self.width)?,
            positive("height", self.height)?,
        ];
        native!(ffi::arc_construction_change_beam(&guid, &values))
    }
}

/// New settings for a roof. What is left at `None` stays as it is. Its layer and structure
/// are in [`ConstructionChange`], its shape in [`set_outline`](super::set_outline).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RoofChange {
    /// Only roofs of a basic structure have one to set.
    pub thickness: Option<f64>,
    /// Height of the pivot line (single-plane) or lines (multi-plane) above the story.
    pub level: Option<f64>,
    /// In radians. A multi-plane roof must have one slope all the way up.
    pub slope: Option<f64>,
    /// How far the eaves reach beyond the pivot polygon; multi-plane roofs only.
    pub overhang: Option<f64>,
}

impl RoofChange {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        if self.overhang.is_some_and(|v| v < 0.0) {
            return Err(Error::Other("an overhang cannot be negative".into()));
        }
        let values = [
            positive("thickness", self.thickness)?,
            finite("level", self.level)?,
            slope(self.slope)?,
            finite("overhang", self.overhang)?,
        ];
        native!(ffi::arc_construction_change_roof(&guid, &values))
    }
}

/// New settings for an existing zone. What is left at `None` stays as it is. Its layer is in
/// [`ConstructionChange`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZoneChange<'a> {
    pub name: Option<&'a str>,
    /// Room number.
    pub number: Option<&'a str>,
    /// Setting it removes the link to a top story.
    pub height: Option<f64>,
    /// Height of the floor of the room above the story.
    pub base_offset: Option<f64>,
    /// Position of the zone stamp.
    pub stamp_at: Option<(f64, f64)>,
    /// Attribute index of the zone category.
    pub category: Option<i32>,
}

impl ZoneChange<'_> {
    /// Applies the settings. Call it inside [`crate::undoable()`].
    pub fn apply(&self, guid: Guid) -> Result<()> {
        if self.name == Some("") || self.number == Some("") {
            return Err(Error::Other(
                "a zone name or number cannot be set to nothing".into(),
            ));
        }
        if self.category.is_some_and(|c| c <= 0) {
            return Err(Error::Other("an attribute index is positive".into()));
        }
        let values = [
            positive("height", self.height)?,
            finite("base_offset", self.base_offset)?,
            finite("stamp_at", self.stamp_at.map(|p| p.0))?,
            finite("stamp_at", self.stamp_at.map(|p| p.1))?,
            self.category.map_or(f64::NAN, f64::from),
        ];
        let name = text("the name", self.name.unwrap_or(""))?;
        let number = text("the number", self.number.unwrap_or(""))?;
        native!(ffi::arc_construction_change_zone(
            &guid, &values, name, number
        ))
    }
}

/// Settings of an element, read by [`details`]. What does not apply to its type is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Details {
    /// Attribute index of the layer.
    pub layer: i32,
    pub structure: Option<Structure>,
    pub wall_line: Option<WallReferenceLine>,
    pub slab_plane: Option<SlabPlane>,
    pub anchor: Option<Anchor>,
    /// Walls, columns and zones.
    pub height: Option<f64>,
    /// Walls, slabs and roofs.
    pub thickness: Option<f64>,
    /// Slabs, roofs and beams.
    pub level: Option<f64>,
    /// Walls, columns and zones.
    pub base_offset: Option<f64>,
    /// Cross section of the first segment of a column or beam.
    pub width: Option<f64>,
    /// Depth of a column's cross section, height of a beam's.
    pub depth: Option<f64>,
    /// Curvature of a wall; 0 when straight.
    pub arc_angle: Option<f64>,
    /// Slope of a roof with a single one.
    pub slope: Option<f64>,
    /// Eaves overhang of a multi-plane roof.
    pub overhang: Option<f64>,
    /// Name of a zone, section, elevation or detail.
    pub name: String,
    /// Room number of a zone, reference ID of a section, elevation or detail.
    pub number: String,
    /// Whether it is a polygonal wall.
    pub polygonal: bool,
    /// Whether it is a single-plane roof.
    pub single_plane: bool,
}

/// Reads the settings of an element.
pub fn details(guid: Guid) -> Result<Details> {
    #[cfg(archicad_native)]
    {
        let d = ffi::arc_construction_details(&guid)?;
        let number = |v: f64| Some(v).filter(|v| !v.is_nan());
        let index = usize::try_from(d.reference % 100).ok();
        let kind = if d.reference < 0 {
            -1
        } else {
            d.reference / 100
        };
        Ok(Details {
            layer: d.layer,
            structure: match d.structure {
                1 => Some(Structure::BuildingMaterial(d.attribute)),
                2 => Some(Structure::Composite(d.attribute)),
                3 => Some(Structure::Profile(d.attribute)),
                _ => None,
            },
            wall_line: index
                .filter(|_| kind == 0)
                .and_then(|i| WALL_LINES.get(i).copied()),
            slab_plane: index
                .filter(|_| kind == 1)
                .and_then(|i| SLAB_PLANES.get(i).copied()),
            anchor: index
                .filter(|_| kind == 2)
                .and_then(|i| ANCHORS.get(i).copied()),
            height: number(d.height),
            thickness: number(d.thickness),
            level: number(d.level),
            base_offset: number(d.base_offset),
            width: number(d.width),
            depth: number(d.depth),
            arc_angle: number(d.arc_angle),
            slope: number(d.slope),
            overhang: number(d.overhang),
            name: d.name,
            number: d.number,
            polygonal: d.polygonal,
            single_plane: d.single_plane,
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
    fn nonsense_is_rejected_before_reaching_archicad() {
        let two = ConstructionChange {
            wall_line: Some(WallReferenceLine::Center),
            anchor: Some(Anchor::Top),
            ..Default::default()
        };
        assert!(matches!(two.apply(Guid::NULL), Err(Error::Other(_))));
        let layer = ConstructionChange {
            layer: Some(0),
            ..Default::default()
        };
        assert!(matches!(layer.apply(Guid::NULL), Err(Error::Other(_))));
        let steep = RoofChange {
            slope: Some(2.0),
            ..Default::default()
        };
        assert!(matches!(steep.apply(Guid::NULL), Err(Error::Other(_))));
    }
}

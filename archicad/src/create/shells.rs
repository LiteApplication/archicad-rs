//! Revolved and ruled shells. The extruded one is [`Shell`](super::Shell).
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A shell made by turning a profile around a vertical axis: domes, towers, bowls.
///
/// ```no_run
/// use archicad::{CurvedEdge, RevolvedShell, create, undoable};
///
/// fn dome() -> archicad::Result<()> {
///     undoable!("Dome", {
///         create!(RevolvedShell {
///             profile: [(4.0, 0.0), (0.0, 4.0)],
///             curves: [CurvedEdge::new(0, std::f64::consts::FRAC_PI_2)],
///             level: 3.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct RevolvedShell {
    /// At least two points, as (distance from the axis, height).
    pub profile: Vec<(f64, f64)>,
    /// Edges of the profile that are arcs; their `contour` is 0. Angles are counterclockwise
    /// as seen with the axis on the left.
    pub curves: Vec<CurvedEdge>,
    /// Where the axis stands.
    pub center: (f64, f64),
    /// Direction of the first profile, in radians from the x axis.
    pub start: f64,
    /// How far the profile is turned, counterclockwise, in radians.
    pub sweep: Option<f64>,
    /// Height of the shell's base above the story.
    pub level: Option<f64>,
    /// Only used by shells with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl RevolvedShell {
    /// Adds the shell to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        if self.profile.iter().any(|p| p.0 < 0.0) {
            return Err(Error::Other(
                "a revolved profile cannot cross its axis".into(),
            ));
        }
        // Archicad's profile has the axis as its x, so both coordinates and the sense of
        // the arcs are swapped.
        let profile: Vec<_> = self.profile.iter().map(|&(r, h)| (h, r)).collect();
        let curves: Vec<_> = self
            .curves
            .iter()
            .map(|&c| CurvedEdge {
                angle: -c.angle,
                ..c
            })
            .collect();
        let shape = polygon::open(&profile, &curves)?;
        native!(native::ffi::arc_create_revolved_shell(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            self.center.0,
            self.center.1,
            self.start,
            super::number(self.sweep),
            super::number(self.level),
            super::number(self.thickness),
            super::story(self.story),
        ))
    }
}

/// A shell stretched between two profiles, seen in vertical sections at `from` and `to`.
///
/// A profile is open: the ends are not joined, unless the last point repeats the first.
///
/// Profile points are (across, up), across being to the right when looking from `from`
/// to `to`.
///
/// ```no_run
/// use archicad::{RuledShell, create, undoable};
///
/// fn canopy() -> archicad::Result<()> {
///     undoable!("Canopy", {
///         create!(RuledShell {
///             profile: [(-2.0, 0.0), (2.0, 0.0)],
///             end_profile: [(-2.0, 0.0), (2.0, 1.5)],
///             to: (6.0, 0.0),
///             level: 3.0
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct RuledShell {
    /// The profile at `from`, at least two points.
    pub profile: Vec<(f64, f64)>,
    /// Arcs of `profile`; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// The profile at `to`. Matching `profile` point for point gives the most predictable
    /// surface.
    pub end_profile: Vec<(f64, f64)>,
    /// Arcs of `end_profile`; their `contour` is 0.
    pub end_curves: Vec<CurvedEdge>,
    /// Where the first profile stands.
    pub from: (f64, f64),
    /// Where the second profile stands.
    pub to: (f64, f64),
    /// Height of the shell's base above the story.
    pub level: Option<f64>,
    /// Only used by shells with a basic (single material) structure.
    pub thickness: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl RuledShell {
    /// Adds the shell to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let first = polygon::open(&self.profile, &self.curves)?;
        let second = polygon::open(&self.end_profile, &self.end_curves)?;
        native!(native::ffi::arc_create_ruled_shell(
            &first.coords,
            &first.ends,
            &first.arcs,
            &second.coords,
            &second.ends,
            &second.arcs,
            self.from.0,
            self.from.1,
            self.to.0,
            self.to.1,
            super::number(self.level),
            super::number(self.thickness),
            super::story(self.story),
        ))
    }
}

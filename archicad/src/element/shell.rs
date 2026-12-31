//! Reading and replacing the profiles and contours of shells.
use super::Outline;
#[cfg(archicad_native)]
use super::bridge::ffi;
#[cfg(any(archicad_native, test))]
use crate::create::polygon;
use crate::{CurvedEdge, Error, Guid, Result};

/// What gives a shell its shape.
///
/// The profiles are as in [`create::Shell`](crate::create::Shell),
/// [`RevolvedShell`](crate::create::RevolvedShell) and
/// [`RuledShell`](crate::create::RuledShell). A profile reads back as it was given: closed
/// only if its last point repeats the first. The contour and the holes are each drawn on a
/// plane of their own and given in its coordinates: read them, move their corners and write
/// them back.
///
/// ```no_run
/// use archicad::element;
///
/// fn stretch(shell: archicad::Guid) -> archicad::Result<()> {
///     let mut shape = element::shell_shape(shell)?;
///     for point in &mut shape.profile {
///         point.0 *= 1.5;
///     }
///     archicad::undoable("Stretch shell", || element::set_shell_shape(shell, &shape))
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShellShape {
    /// The points of the profile: of the first one, for a ruled shell.
    pub profile: Vec<(f64, f64)>,
    /// Edges of the profile that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// The second profile of a ruled shell; empty for the others.
    pub end_profile: Vec<(f64, f64)>,
    /// Arcs of `end_profile`.
    pub end_curves: Vec<CurvedEdge>,
    /// The contour that trims the shell, if it has one. Add one or replace it with
    /// [`set_shell_contour`].
    pub contour: Option<Outline>,
    /// The holes cut into the shell. Add or remove them with [`add_shell_hole`] and
    /// [`remove_shell_hole`].
    pub holes: Vec<Outline>,
}

/// Reads the shape of a shell.
pub fn shell_shape(guid: Guid) -> Result<ShellShape> {
    #[cfg(archicad_native)]
    {
        Ok(ShellShape::from_data(ffi::arc_element_shell(&guid)?))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Replaces the profiles, contour and holes of a shell. Call it inside
/// [`crate::undoable()`].
///
/// Where the number of corners changes, settings of single edges go back to the same for
/// all of them. The contour and the holes stay as many as they were.
pub fn set_shell_shape(guid: Guid, shape: &ShellShape) -> Result<()> {
    #[cfg(archicad_native)]
    {
        let now = ffi::arc_element_shell(&guid)?;
        let (profiles, contours) = shape.flat(
            now.revolved,
            now.profiles.len() == 2,
            now.has_contour,
            now.contours.len() - usize::from(now.has_contour),
        )?;
        let data = |open: bool| {
            move |flat: polygon::Shape| ffi::OutlineData {
                coords: flat.coords,
                ends: flat.ends,
                arcs: flat.arcs,
                open,
            }
        };
        let profiles: Vec<_> = profiles.into_iter().map(data(true)).collect();
        let contours: Vec<_> = contours.into_iter().map(data(false)).collect();
        Ok(ffi::arc_element_set_shell(&guid, &profiles, &contours)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Cuts another hole into a shell, straight down: the corners are `x, y` of the project, as
/// seen from above, whatever way the shell leans. It comes last in [`ShellShape::holes`],
/// where it reads back in these coordinates. The outline has no holes of its own. Call it
/// inside [`crate::undoable()`].
///
/// ```no_run
/// use archicad::element::{self, Outline};
///
/// fn pierce(shell: archicad::Guid) -> archicad::Result<()> {
///     let hole = Outline {
///         outline: vec![(1.0, 1.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0)],
///         ..Default::default()
///     };
///     archicad::undoable("Pierce shell", || element::add_shell_hole(shell, &hole))
/// }
/// ```
pub fn add_shell_hole(guid: Guid, hole: &Outline) -> Result<()> {
    #[cfg(archicad_native)]
    {
        Ok(ffi::arc_element_add_shell_hole(&guid, &lone(hole)?)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Removes the hole at `index` of [`ShellShape::holes`]; the later ones move down by one.
/// Call it inside [`crate::undoable()`].
pub fn remove_shell_hole(guid: Guid, index: usize) -> Result<()> {
    #[cfg(archicad_native)]
    {
        Ok(ffi::arc_element_remove_shell_hole(&guid, index)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Trims a shell to a contour, in place of the one it may have. The
/// corners are `x, y` of the project, as for [`add_shell_hole`], and the outline has no holes. Call it inside [`crate::undoable()`].
///
/// A contour cannot be taken away again: Archicad ignores the request.
///
/// To only move the corners of a contour and keep its plane and the settings of its edges,
/// use [`set_shell_shape`].
pub fn set_shell_contour(guid: Guid, contour: &Outline) -> Result<()> {
    #[cfg(archicad_native)]
    {
        Ok(ffi::arc_element_set_shell_contour(&guid, &lone(contour)?)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

#[cfg(archicad_native)]
fn lone(outline: &Outline) -> Result<ffi::OutlineData> {
    let flat = lone_flat(outline)?;
    Ok(ffi::OutlineData {
        coords: flat.coords,
        ends: flat.ends,
        arcs: flat.arcs,
        open: false,
    })
}

/// A new contour or hole of a shell, which is a single polygon.
#[cfg(any(archicad_native, test))]
fn lone_flat(outline: &Outline) -> Result<polygon::Shape> {
    if !outline.holes.is_empty() {
        return Err(Error::Other(
            "a contour or hole of a shell has no holes of its own".into(),
        ));
    }
    polygon::closed(&outline.outline, &[], &outline.curves)
}

/// Archicad's profile of a revolved shell has the axis as its x, so both coordinates and the
/// sense of the arcs are swapped. Doing it twice changes nothing.
#[cfg(any(archicad_native, test))]
fn turned(points: &[(f64, f64)], curves: &[CurvedEdge]) -> (Vec<(f64, f64)>, Vec<CurvedEdge>) {
    let points = points.iter().map(|&(x, y)| (y, x)).collect();
    let curves = curves
        .iter()
        .map(|&c| CurvedEdge {
            angle: -c.angle,
            ..c
        })
        .collect();
    (points, curves)
}

#[cfg(archicad_native)]
impl ShellShape {
    fn from_data(data: ffi::ShellData) -> ShellShape {
        let read = |d: &ffi::OutlineData| Outline::from_flat(&d.coords, &d.ends, &d.arcs, d.open);
        let mut profiles = data.profiles.iter().map(|d| {
            let flat = read(d);
            if data.revolved {
                turned(&flat.outline, &flat.curves)
            } else {
                (flat.outline, flat.curves)
            }
        });
        let (profile, curves) = profiles.next().unwrap_or_default();
        let (end_profile, end_curves) = profiles.next().unwrap_or_default();
        let mut contours = data.contours.iter().map(read);
        let contour = if data.has_contour {
            contours.next()
        } else {
            None
        };
        ShellShape {
            profile,
            curves,
            end_profile,
            end_curves,
            contour,
            holes: contours.collect(),
        }
    }
}

#[cfg(any(archicad_native, test))]
impl ShellShape {
    /// The profiles, and the contour and holes, as Archicad wants them for a shell of the
    /// given kind.
    fn flat(
        &self,
        revolved: bool,
        ruled: bool,
        has_contour: bool,
        holes: usize,
    ) -> Result<(Vec<polygon::Shape>, Vec<polygon::Shape>)> {
        let error = |message: &str| Err(Error::Other(message.into()));
        if !ruled && !(self.end_profile.is_empty() && self.end_curves.is_empty()) {
            return error("only a ruled shell has an end profile");
        }
        if self.contour.is_some() != has_contour {
            return error("give a shell a contour with set_shell_contour; one cannot be removed");
        }
        if self.holes.len() != holes {
            return error("add or remove holes with add_shell_hole and remove_shell_hole");
        }

        let mut profiles = Vec::new();
        if revolved {
            if self.profile.iter().any(|p| p.0 < 0.0) {
                return error("a revolved profile cannot cross its axis");
            }
            let (points, curves) = turned(&self.profile, &self.curves);
            profiles.push(polygon::open(&points, &curves)?);
        } else {
            profiles.push(polygon::open(&self.profile, &self.curves)?);
        }
        if ruled {
            profiles.push(polygon::open(&self.end_profile, &self.end_curves)?);
        }

        let contours = self
            .contour
            .iter()
            .chain(&self.holes)
            .map(|c| polygon::closed(&c.outline, &c.holes, &c.curves))
            .collect::<Result<_>>()?;
        Ok((profiles, contours))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revolved_profile_is_swapped() {
        let shape = ShellShape {
            profile: vec![(4.0, 0.0), (0.0, 3.0)],
            curves: vec![CurvedEdge::new(0, 0.5)],
            ..Default::default()
        };
        let (profiles, contours) = shape.flat(true, false, false, 0).unwrap();
        assert_eq!(profiles[0].coords, [0.0, 4.0, 3.0, 0.0]);
        assert_eq!(profiles[0].arcs, [1.0, 2.0, -0.5]);
        assert!(contours.is_empty());
    }

    #[test]
    fn a_new_hole_is_a_single_polygon() {
        let mut hole = Outline {
            outline: vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
            ..Default::default()
        };
        assert_eq!(lone_flat(&hole).unwrap().ends, [4]);
        hole.curves = vec![CurvedEdge::new(0, 0.5).in_hole(0)];
        assert!(lone_flat(&hole).is_err());
        hole.curves.clear();
        hole.holes.push(hole.outline.clone());
        assert!(lone_flat(&hole).is_err());
    }

    #[test]
    fn what_a_shell_has_cannot_change() {
        let mut shape = ShellShape {
            profile: vec![(0.0, 0.0), (1.0, 1.0)],
            ..Default::default()
        };
        assert!(shape.flat(false, false, true, 0).is_err());
        assert!(shape.flat(false, false, false, 1).is_err());
        assert!(shape.flat(false, true, false, 0).is_err());
        shape.end_profile = shape.profile.clone();
        assert!(shape.flat(false, false, false, 0).is_err());
        assert_eq!(shape.flat(false, true, false, 0).unwrap().0.len(), 2);
    }
}

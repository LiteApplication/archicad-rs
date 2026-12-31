//! The 3D window.
#[cfg(archicad_native)]
use super::bridge::ffi;
use crate::{Error, Result};

/// A view through a camera. Lengths are in metres and angles in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerspectiveView {
    /// Position of the camera: `x, y, z`.
    pub camera: (f64, f64, f64),
    /// The point looked at: `x, y, z`.
    pub target: (f64, f64, f64),
    /// Rotation of the camera around the target.
    pub azimuth: f64,
    pub view_cone: f64,
    pub roll: f64,
    /// Distance between camera and target.
    pub distance: f64,
    /// Whether vertical lines stay vertical.
    pub two_point: bool,
}

/// A parallel projection (axonometry, elevation and so on).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelView {
    /// Rotation of the camera around the target.
    pub azimuth: f64,
    /// Archicad's number of the projection type (`API_Projection_...`), 1 to 15.
    pub preset: i32,
    /// The rows of the 3x4 matrix that takes model coordinates to projected ones.
    pub matrix: [f64; 12],
}

/// How the 3D window projects the model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection {
    Perspective(PerspectiveView),
    Parallel(ParallelView),
}

/// The current projection of the 3D window.
pub fn projection() -> Result<Projection> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_projection()?;
        let v = &raw.values;
        let incomplete = || Error::Other("Archicad gave an incomplete projection".into());
        if raw.perspective {
            let v: [f64; 10] = v.as_slice().try_into().map_err(|_| incomplete())?;
            Ok(Projection::Perspective(PerspectiveView {
                // Archicad's angles are in degrees.
                azimuth: v[0].to_radians(),
                view_cone: v[1].to_radians(),
                roll: v[2].to_radians(),
                distance: v[3],
                camera: (v[4], v[5], v[6]),
                target: (v[7], v[8], v[9]),
                two_point: raw.two_point,
            }))
        } else {
            let matrix = v.get(1..13).and_then(|m| m.try_into().ok());
            Ok(Projection::Parallel(ParallelView {
                azimuth: v.first().copied().ok_or_else(incomplete)?.to_radians(),
                preset: raw.preset,
                matrix: matrix.ok_or_else(incomplete)?,
            }))
        }
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Changes the projection of the 3D window. The settings of the sun stay.
pub fn set_projection(projection: &Projection) -> Result<()> {
    let (perspective, two_point, preset, values) = match projection {
        Projection::Perspective(p) => {
            let values = vec![
                p.azimuth.to_degrees(),
                p.view_cone.to_degrees(),
                p.roll.to_degrees(),
                p.distance,
                p.camera.0,
                p.camera.1,
                p.camera.2,
                p.target.0,
                p.target.1,
                p.target.2,
            ];
            let cone = p.view_cone > 0.0 && p.view_cone < std::f64::consts::PI;
            if !cone || p.distance <= 0.0 || p.camera == p.target {
                return Err(Error::Other(format!(
                    "a perspective needs a view cone between 0 and pi, a positive distance \
                     and a camera away from its target, not {p:?}"
                )));
            }
            (true, p.two_point, 0, values)
        }
        Projection::Parallel(p) => {
            if !(1..=15).contains(&p.preset) {
                return Err(Error::Other("the projection type goes from 1 to 15".into()));
            }
            let inverse = inverse(&p.matrix)
                .ok_or_else(|| Error::Other("the projection matrix cannot be inverted".into()))?;
            let mut values = vec![p.azimuth.to_degrees()];
            values.extend(p.matrix);
            values.extend(inverse);
            (false, false, p.preset, values)
        }
    };
    if !values.iter().all(|v| v.is_finite()) {
        return Err(Error::Other("a projection needs finite numbers".into()));
    }
    native!(ffi::arc_view_set_projection(&ffi::RawProjection {
        perspective,
        two_point,
        preset,
        values,
    }))
}

/// The inverse of an affine transformation given as the rows of a 3x4 matrix.
fn inverse(m: &[f64; 12]) -> Option<[f64; 12]> {
    let at = |row: usize, column: usize| m[row * 4 + column];
    let cofactor = |row: usize, column: usize| {
        let (r1, r2) = ((row + 1) % 3, (row + 2) % 3);
        let (c1, c2) = ((column + 1) % 3, (column + 2) % 3);
        at(r1, c1) * at(r2, c2) - at(r1, c2) * at(r2, c1)
    };
    let determinant: f64 = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum();
    if !determinant.is_finite() || determinant.abs() < 1e-12 {
        return None;
    }
    let mut out = [0.0; 12];
    for row in 0..3 {
        for column in 0..3 {
            out[row * 4 + column] = cofactor(column, row) / determinant;
        }
        out[row * 4 + 3] = -(0..3).map(|k| out[row * 4 + k] * at(k, 3)).sum::<f64>();
    }
    Some(out)
}

/// Switches between perspective (`true`) and parallel projection, each with the settings it
/// had last.
pub fn set_perspective_mode(perspective: bool) -> Result<()> {
    native!(ffi::arc_view_set_perspective_mode(perspective))
}

/// A vertical cutting plane, given by its section line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutPlane {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// Pen of the cut, 0 to 255.
    pub pen: i16,
    /// Attribute index of the surface of the cut, or 0 for none.
    pub surface: i32,
    /// Used by Archicad itself: keep what was read, 0 for a new plane.
    pub status: i16,
}

/// The 3D cutaway.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CuttingPlanes {
    pub enabled: bool,
    pub planes: Vec<CutPlane>,
}

/// The cutting planes of the 3D window.
pub fn cutting_planes() -> Result<CuttingPlanes> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_cutting()?;
        Ok(CuttingPlanes {
            enabled: raw.enabled,
            planes: raw
                .planes
                .iter()
                .map(|p| CutPlane {
                    from: (p.x1, p.y1),
                    to: (p.x2, p.y2),
                    pen: p.pen,
                    surface: p.surface,
                    status: p.status,
                })
                .collect(),
        })
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Turns the 3D cutaway on or off, keeping its planes.
pub fn set_cutting_enabled(enabled: bool) -> Result<()> {
    native!(ffi::arc_view_set_cutting_enabled(enabled))
}

/// Replaces the cutting planes, at most 100. Whether the cutaway is on stays as it is.
pub fn set_cutting_planes(planes: &[CutPlane]) -> Result<()> {
    if planes.len() > 100 {
        return Err(Error::Other("at most 100 cutting planes".into()));
    }
    for p in planes {
        let finite = [p.from.0, p.from.1, p.to.0, p.to.1]
            .iter()
            .all(|v| v.is_finite());
        if !finite || p.from == p.to || !(0..=255).contains(&p.pen) || p.surface < 0 {
            return Err(Error::Other(
                "a cutting plane needs two different finite points, a pen from 0 to 255 and \
                 a surface that is not negative"
                    .into(),
            ));
        }
    }
    #[cfg(archicad_native)]
    {
        let raw: Vec<_> = planes
            .iter()
            .map(|p| ffi::RawCutPlane {
                x1: p.from.0,
                y1: p.from.1,
                x2: p.to.0,
                y2: p.to.1,
                pen: p.pen,
                surface: p.surface,
                status: p.status,
            })
            .collect();
        Ok(ffi::arc_view_set_cutting_planes(&raw)?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// The 3D styles of the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Styles {
    pub names: Vec<String>,
    /// The one in use.
    pub current: String,
}

/// The 3D styles there are, and which one is in use.
pub fn styles() -> Result<Styles> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_styles()?;
        Ok(Styles {
            names: raw.names,
            current: raw.current,
        })
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Uses the 3D style of this name. Fails if there is none, and if Archicad accepts the change
/// but keeps the previous style, which Archicad 30 has been seen to do.
pub fn set_current_style(name: &str) -> Result<()> {
    #[cfg(archicad_native)]
    {
        ffi::arc_view_set_style(name)?;
        if styles()?.current != name {
            return Err(Error::Other("Archicad did not switch the 3D style".into()));
        }
        Ok(())
    }
    #[cfg(not(archicad_native))]
    {
        let _ = name;
        Err(Error::NoHost)
    }
}

/// Brings the 3D window to the front showing only the selected elements. Fails if nothing is
/// selected.
pub fn show_selection_in_3d() -> Result<()> {
    if crate::selection()?.is_empty() {
        return Err(Error::Other("nothing is selected".into()));
    }
    native!(ffi::arc_view_show_selection_in_3d())
}

/// Brings the 3D window to the front showing every element.
pub fn show_all_in_3d() -> Result<()> {
    native!(ffi::arc_view_show_all_in_3d())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverts_a_transformation() {
        let m = [0.0, -2.0, 0.0, 1.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 4.0, 3.0];
        let back = inverse(&m).unwrap();
        let expected = [
            0.0, 0.5, 0.0, -1.0, -0.5, 0.0, 0.0, 0.5, 0.0, 0.0, 0.25, -0.75,
        ];
        assert!(
            back.iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert_eq!(inverse(&[0.0; 12]), None);
    }
}

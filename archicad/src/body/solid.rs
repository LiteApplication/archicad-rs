//! Common shapes, as lists of corners and faces that a [`Body`] is built from.

use std::f64::consts::{PI, TAU};

use super::Body;
use crate::{Error, Guid, Result};

/// Lengths closer to zero than this are zero.
const TINY: f64 = 1e-9;

type Point = [f64; 3];
/// The outline of a face, followed by its holes, as indices of corners.
type Face = Vec<Vec<usize>>;

/// A closed solid: a box, a sphere, or a profile that was extruded, revolved or swept.
///
/// Profiles are simple polygons given by their corners, in either direction and without
/// repeating the first one. Their lines must not cross, which is not checked.
///
/// ```no_run
/// # fn main() -> archicad::Result<()> {
/// use archicad::body::Solid;
///
/// archicad::undoable("Pipe", || {
///     let profile = [(-0.1, 0.0), (0.1, 0.0), (0.1, 0.2), (-0.1, 0.2)];
///     let path = [(0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (3.0, 2.0, 1.0)];
///     Solid::sweep(&profile, &path)?.into_morph((0.0, 0.0, 0.0), None)?;
///     Ok(())
/// })
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Solid {
    points: Vec<Point>,
    faces: Vec<Face>,
}

impl Solid {
    /// A box with one corner at the origin and the opposite one at `(x, y, z)`.
    pub fn cuboid(x: f64, y: f64, z: f64) -> Result<Solid> {
        positive(x, "width")?;
        positive(y, "depth")?;
        positive(z, "height")?;
        Solid::extrude(&[(0.0, 0.0), (x, 0.0), (x, y), (0.0, y)], &[], z)
    }

    /// A vertical cylinder standing on the origin, which is the centre of its base.
    /// `segments` is the number of flat sides, at least 3.
    pub fn cylinder(radius: f64, height: f64, segments: u32) -> Result<Solid> {
        positive(radius, "radius")?;
        positive(height, "height")?;
        at_least(segments, 3)?;
        let circle: Vec<_> = (0..segments)
            .map(|i| {
                let (sin, cos) = (TAU * f64::from(i) / f64::from(segments)).sin_cos();
                (radius * cos, radius * sin)
            })
            .collect();
        Solid::extrude(&circle, &[], height)
    }

    /// A sphere around the origin, with `segments` faces around it (at least 3) and half
    /// as many from pole to pole.
    pub fn sphere(radius: f64, segments: u32) -> Result<Solid> {
        positive(radius, "radius")?;
        at_least(segments, 3)?;
        let rings = (segments / 2).max(2);
        // Half a circle from the south pole to the north one, closed along the axis.
        let mut profile = vec![(0.0, -radius)];
        profile.extend((1..rings).map(|i| {
            let (sin, cos) = (PI * f64::from(i) / f64::from(rings)).sin_cos();
            (radius * sin, -radius * cos)
        }));
        profile.push((0.0, radius));
        Solid::revolve(&profile, TAU, segments)
    }

    /// A horizontal profile of `(x, y)` corners, with optional holes inside it, raised
    /// from `z = 0` to `height`. A negative height goes downwards.
    pub fn extrude(outline: &[(f64, f64)], holes: &[&[(f64, f64)]], height: f64) -> Result<Solid> {
        if height.is_nan() || height.abs() <= TINY {
            return Err(invalid("the height must not be zero"));
        }
        let contours = contours(outline, holes)?;
        let (bottom, top) = (height.min(0.0), height.max(0.0));
        let ring = |z| {
            let corners = contours.iter().flatten();
            corners.map(|&(x, y)| [x, y, z]).collect()
        };
        let rings = vec![ring(bottom), ring(top)];
        Ok(skin(&contours, rings))
    }

    /// A profile of `(radius, z)` corners turned around the vertical axis through the
    /// origin, counterclockwise from the x axis, by `angle` radians (at most 2π).
    ///
    /// No radius may be negative; corners may lie on the axis. `segments` is the number
    /// of flat steps over the whole angle, each less than half a turn: at least 3 for a
    /// full turn.
    pub fn revolve(profile: &[(f64, f64)], angle: f64, segments: u32) -> Result<Solid> {
        if !(angle > TINY && angle <= TAU + TINY) {
            return Err(invalid("the angle must be more than 0 and at most 2π"));
        }
        let full = angle >= TAU - TINY;
        at_least(segments, if full { 3 } else { 1 })?;
        let step = if full { TAU } else { angle } / f64::from(segments);
        if step >= PI - TINY {
            return Err(invalid("each segment must turn by less than half a turn"));
        }
        let profile = contour(profile, true)?;
        if profile.iter().any(|&(r, _)| r < -TINY) {
            return Err(invalid("a radius must not be negative"));
        }

        let steps = segments as usize;
        let turns = if full { steps } else { steps + 1 };
        let mut points = Vec::new();
        // For each corner of the profile, its point at each turn.
        let rings: Vec<Vec<usize>> = profile
            .iter()
            .map(|&(r, z)| {
                if r <= TINY {
                    points.push([0.0, 0.0, z]);
                    return vec![points.len() - 1; turns];
                }
                (0..turns)
                    .map(|i| {
                        let (sin, cos) = (step * i as f64).sin_cos();
                        points.push([r * cos, r * sin, z]);
                        points.len() - 1
                    })
                    .collect()
            })
            .collect();

        let mut faces = Vec::new();
        for (a, ring) in rings.iter().enumerate() {
            let next = &rings[(a + 1) % rings.len()];
            for i in 0..steps {
                let j = (i + 1) % turns;
                let mut face = vec![ring[i], ring[j], next[j], next[i]];
                // A corner on the axis makes a triangle, an edge along it no face at all.
                face.dedup();
                if face.len() > 2 {
                    faces.push(vec![face]);
                }
            }
        }
        if !full {
            faces.push(vec![rings.iter().map(|r| r[0]).collect()]);
            faces.push(vec![rings.iter().rev().map(|r| r[steps]).collect()]);
        }
        Ok(Solid { points, faces })
    }

    /// A profile carried along an open path of straight segments, with mitred bends.
    ///
    /// The profile is drawn across the path: its `x` points to the left of the direction
    /// of travel and its `y` up (towards the y axis where the path starts vertically).
    /// Its origin follows the path. An error is returned where the path doubles back or a
    /// bend is too tight for the size of the profile.
    pub fn sweep(profile: &[(f64, f64)], path: &[(f64, f64, f64)]) -> Result<Solid> {
        let contours = contours(profile, &[])?;
        if path.len() < 2 {
            return Err(invalid("a path needs at least two points"));
        }
        let path: Vec<Point> = path.iter().map(|&(x, y, z)| [x, y, z]).collect();
        let directions = path
            .windows(2)
            .map(|w| unit(sub(w[1], w[0])))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| invalid("two neighbouring points of the path coincide"))?;

        let first = directions[0];
        let above = if first[0].hypot(first[1]) > 1e-6 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        // `left`, `up` and `first` are at right angles to each other.
        let up = unit(sub(above, scale(first, dot(above, first))))
            .ok_or_else(|| invalid("the path has no direction"))?;
        let left = cross(up, first);
        let start: Vec<Point> = contours[0]
            .iter()
            .map(|&(x, y)| add(path[0], add(scale(left, x), scale(up, y))))
            .collect();

        let mut rings = vec![start];
        for (i, &along) in directions.iter().enumerate() {
            let joint = path[i + 1];
            // The plane that halves the bend; square to the path at its end.
            let after = directions.get(i + 1).copied().unwrap_or(along);
            let normal = unit(add(along, after))
                .filter(|&n| dot(along, n) > 1e-3)
                .ok_or_else(|| invalid("the path doubles back on itself"))?;
            let mut ring = Vec::new();
            for &p in &rings[i] {
                let distance = dot(sub(joint, p), normal) / dot(along, normal);
                if distance.is_nan() || distance <= TINY {
                    return Err(invalid("the profile is too large for a bend of the path"));
                }
                ring.push(add(p, scale(along, distance)));
            }
            rings.push(ring);
        }
        Ok(skin(&contours, rings))
    }

    /// Creates a Morph element of this shape, as [`Body::into_morph`] does.
    pub fn into_morph(&self, at: (f64, f64, f64), story: Option<i16>) -> Result<Guid> {
        let mut body = Body::new()?;
        body.add(self)?;
        body.into_morph(at, story)
    }
}

impl Body {
    /// Adds the corners and faces of a solid, where its coordinates put it.
    pub fn add(&mut self, solid: &Solid) -> Result<()> {
        let corners = solid
            .points
            .iter()
            .map(|&[x, y, z]| self.vertex(x, y, z))
            .collect::<Result<Vec<_>>>()?;
        for face in &solid.faces {
            let mut contours = Vec::with_capacity(face.len());
            for contour in face {
                let mut edges = Vec::with_capacity(contour.len());
                for (i, &from) in contour.iter().enumerate() {
                    let to = contour[(i + 1) % contour.len()];
                    edges.push(self.edge(corners[from], corners[to])?);
                }
                contours.push(edges);
            }
            let contours: Vec<&[_]> = contours.iter().map(Vec::as_slice).collect();
            self.polygon(&contours, None, None)?;
        }
        Ok(())
    }
}

/// The solid between successive copies of the contours, closed at both ends. Each ring
/// holds the corners of all contours, the outline counterclockwise seen from where the
/// rings are heading.
fn skin(contours: &[Vec<(f64, f64)>], rings: Vec<Vec<Point>>) -> Solid {
    let width: usize = contours.iter().map(Vec::len).sum();
    let last = (rings.len() - 1) * width;
    let mut faces = Vec::new();
    let mut start = Vec::new();
    let mut end = Vec::new();
    let mut first = 0;
    for contour in contours {
        let n = contour.len();
        for i in 0..n {
            let (p, q) = (first + i, first + (i + 1) % n);
            for ring in (0..last).step_by(width) {
                faces.push(vec![vec![
                    ring + p,
                    ring + q,
                    ring + width + q,
                    ring + width + p,
                ]]);
            }
        }
        start.push((first..first + n).rev().collect());
        end.push((last + first..last + first + n).collect());
        first += n;
    }
    faces.push(start);
    faces.push(end);
    Solid {
        points: rings.into_iter().flatten().collect(),
        faces,
    }
}

/// The outline turned counterclockwise and the holes clockwise.
fn contours(outline: &[(f64, f64)], holes: &[&[(f64, f64)]]) -> Result<Vec<Vec<(f64, f64)>>> {
    let mut out = vec![contour(outline, true)?];
    for hole in holes {
        out.push(contour(hole, false)?);
    }
    Ok(out)
}

fn contour(corners: &[(f64, f64)], counterclockwise: bool) -> Result<Vec<(f64, f64)>> {
    let mut out = corners.to_vec();
    let n = out.len();
    let next = |i: usize| (i + 1) % n;
    if (0..n).any(|i| {
        let ((x, y), (u, v)) = (out[i], out[next(i)]);
        let length = (u - x).hypot(v - y);
        length.is_nan() || length <= TINY
    }) {
        return Err(invalid("two neighbouring corners of a profile coincide"));
    }
    // Twice the area, positive when counterclockwise.
    let area: f64 = (0..n)
        .map(|i| out[i].0 * out[next(i)].1 - out[next(i)].0 * out[i].1)
        .sum();
    if n < 3 || area.is_nan() || area.abs() <= TINY {
        return Err(invalid(
            "a profile needs at least three corners and an area",
        ));
    }
    if (area > 0.0) != counterclockwise {
        out.reverse();
    }
    Ok(out)
}

fn invalid(message: &str) -> Error {
    Error::Other(message.into())
}

fn positive(value: f64, name: &str) -> Result<()> {
    if value > TINY {
        Ok(())
    } else {
        Err(Error::Other(format!("the {name} must be positive")))
    }
}

fn at_least(segments: u32, minimum: u32) -> Result<()> {
    if segments >= minimum {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "at least {minimum} segments are needed here"
        )))
    }
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: Point, by: f64) -> Point {
    [a[0] * by, a[1] * by, a[2] * by]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Option<Point> {
    let length = dot(a, a).sqrt();
    (length > TINY).then(|| scale(a, 1.0 / length))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// The volume of a solid, after checking that it is closed: every edge is used once
    /// in each direction.
    fn volume(solid: &Solid) -> f64 {
        let mut edges = HashSet::new();
        let mut six = 0.0;
        for contour in solid.faces.iter().flatten() {
            let n = contour.len();
            for i in 0..n {
                assert!(edges.insert((contour[i], contour[(i + 1) % n])));
            }
            for i in 1..n - 1 {
                let [a, b, c] = [0, i, i + 1].map(|k| solid.points[contour[k]]);
                six += dot(a, cross(b, c));
            }
        }
        assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
        six / 6.0
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    const SQUARE: [(f64, f64); 4] = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];

    #[test]
    fn extrusions_face_outwards() {
        assert!(near(volume(&Solid::cuboid(3.0, 2.0, 1.0).unwrap()), 6.0));
        let hole = [(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)];
        let tube = Solid::extrude(&SQUARE, &[&hole], -2.0).unwrap();
        assert!(near(volume(&tube), 1.5));
    }

    #[test]
    fn revolutions_face_outwards() {
        // A square away from the axis gives a ring between two regular polygons.
        let ring = [(1.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0)];
        let area = |r: f64, n: f64| 0.5 * n * r * r * (TAU / n).sin();
        let full = volume(&Solid::revolve(&ring, TAU, 8).unwrap());
        assert!(near(full, area(2.0, 8.0) - area(1.0, 8.0)));
        let quarter = volume(&Solid::revolve(&ring, TAU / 4.0, 2).unwrap());
        assert!(near(quarter, full / 4.0));
        // Corners on the axis.
        let sphere = volume(&Solid::sphere(1.0, 64).unwrap());
        assert!(sphere > 4.1 && sphere < 4.0 * PI / 3.0);
        assert!(volume(&Solid::revolve(&SQUARE, PI, 6).unwrap()) > 0.0);
    }

    #[test]
    fn sweeps_are_mitred() {
        let straight = Solid::sweep(&SQUARE, &[(0.0, 0.0, 0.0), (0.0, 0.0, 2.0)]).unwrap();
        assert!(near(volume(&straight), 2.0));
        // Centred on the path, the volume is the area times the length of the path.
        let centred = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let path = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 3.0, 0.0)];
        assert!(near(volume(&Solid::sweep(&centred, &path).unwrap()), 7.0));
        let back = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (1.0, 0.0, 0.0)];
        assert!(Solid::sweep(&centred, &back).is_err());
        let tight = [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (4.0, 0.2, 0.0)];
        assert!(Solid::sweep(&centred, &tight).is_err());
    }
}

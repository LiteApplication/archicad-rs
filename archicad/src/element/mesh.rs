//! Reading and replacing the shape of meshes.
#[cfg(archicad_native)]
use super::Outline;
#[cfg(archicad_native)]
use super::bridge::ffi;
#[cfg(any(archicad_native, test))]
use crate::create::polygon;
use crate::{CurvedEdge, Error, Guid, Result};

/// The shape of a mesh, with heights above its base plane as in
/// [`create::Mesh`](crate::create::Mesh).
///
/// ```no_run
/// use archicad::element;
///
/// fn add_ridge(mesh: archicad::Guid) -> archicad::Result<()> {
///     let mut shape = element::mesh_shape(mesh)?;
///     shape.ridges.push(vec![(1.0, 1.0, 2.0), (4.0, 1.0, 2.5)]);
///     archicad::undoable("Add ridge", || element::set_mesh_shape(mesh, &shape))
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshShape {
    /// The corners, the last not repeated.
    pub outline: Vec<(f64, f64, f64)>,
    /// Corners of each hole.
    pub holes: Vec<Vec<(f64, f64, f64)>>,
    /// Edges of the outline and the holes that are arcs. Removing or inserting a corner or a
    /// hole renumbers the edges and holes after it.
    pub curves: Vec<CurvedEdge>,
    /// The level lines inside the mesh, each through its points. A line of one point is a
    /// single level point.
    ///
    /// Keep them inside the outline and clear of the holes: where one crosses, Archicad adds
    /// a corner and the heights of the corners after it move to the wrong ones.
    pub ridges: Vec<Vec<(f64, f64, f64)>>,
}

/// Reads the shape of a mesh.
pub fn mesh_shape(guid: Guid) -> Result<MeshShape> {
    #[cfg(archicad_native)]
    {
        let data = ffi::arc_element_mesh(&guid)?;
        let flat = Outline::from_flat(
            &data.outline.coords,
            &data.outline.ends,
            &data.outline.arcs,
            false,
        );
        Ok(MeshShape::from_flat(
            flat.outline,
            flat.holes,
            flat.curves,
            &data.outline.ends,
            &data.heights,
            &data.lines,
            &data.line_ends,
        ))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Replaces the shape of a mesh. Call it inside [`crate::undoable()`].
///
/// Level lines can be added, moved and removed, but Archicad cannot remove the last one, so
/// empty `ridges` are refused for a mesh that has some. Settings of single edges may go back
/// to those of the element.
pub fn set_mesh_shape(guid: Guid, shape: &MeshShape) -> Result<()> {
    #[cfg(archicad_native)]
    {
        let (flat, heights) = shape.polygon()?;
        let (lines, line_ends) = shape.lines()?;
        let outline = ffi::OutlineData {
            coords: flat.coords,
            ends: flat.ends,
            arcs: flat.arcs,
            open: false,
        };
        Ok(ffi::arc_element_set_mesh(
            &guid, &outline, &heights, &lines, &line_ends,
        )?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

#[cfg_attr(not(any(archicad_native, test)), allow(dead_code))]
impl MeshShape {
    /// Puts the heights, one per corner sent (closing ones included), back on the corners.
    fn from_flat(
        outline: Vec<(f64, f64)>,
        holes: Vec<Vec<(f64, f64)>>,
        curves: Vec<CurvedEdge>,
        ends: &[i32],
        heights: &[f64],
        lines: &[f64],
        line_ends: &[i32],
    ) -> MeshShape {
        let mut start = 0;
        let mut contours = std::iter::once(outline)
            .chain(holes)
            .zip(ends)
            .map(|(points, &end)| {
                let raised = points
                    .into_iter()
                    .zip(heights.iter().skip(start))
                    .map(|((x, y), &z)| (x, y, z))
                    .collect::<Vec<_>>();
                start = usize::try_from(end).unwrap_or(0);
                raised
            });
        let outline = contours.next().unwrap_or_default();
        let holes = contours.collect();

        let (points, _) = lines.as_chunks::<3>();
        let mut first = 0;
        let ridges = line_ends
            .iter()
            .map(|&end| {
                let end = usize::try_from(end).unwrap_or(0).clamp(first, points.len());
                let line = points[first..end]
                    .iter()
                    .map(|&[x, y, z]| (x, y, z))
                    .collect();
                first = end;
                line
            })
            .collect();
        MeshShape {
            outline,
            holes,
            curves,
            ridges,
        }
    }

    /// The closed contours as Archicad wants them, and the height of each of their corners.
    #[cfg(any(archicad_native, test))]
    fn polygon(&self) -> Result<(polygon::Shape, Vec<f64>)> {
        let level = |points: &[(f64, f64, f64)]| -> Vec<(f64, f64)> {
            points.iter().map(|&(x, y, _)| (x, y)).collect()
        };
        let holes: Vec<_> = self.holes.iter().map(|h| level(h)).collect();
        let flat = polygon::closed(&level(&self.outline), &holes, &self.curves)?;

        // Contours may have been turned around, so the heights are found by position.
        let (pairs, _) = flat.coords.as_chunks::<2>();
        let sources = std::iter::once(&self.outline).chain(&self.holes);
        let mut heights = Vec::with_capacity(pairs.len());
        let mut start = 0;
        for (source, &end) in sources.zip(&flat.ends) {
            let end = end as usize;
            for &[x, y] in &pairs[start..end] {
                match source.iter().find(|p| p.0 == x && p.1 == y) {
                    Some(&(_, _, z)) if z.is_finite() => heights.push(z),
                    _ => return Err(Error::Other("heights must be finite numbers".into())),
                }
            }
            start = end;
        }
        Ok((flat, heights))
    }

    /// The level lines one after the other, and the number of points up to the end of each.
    fn lines(&self) -> Result<(Vec<f64>, Vec<i32>)> {
        let mut coords = Vec::new();
        let mut ends = Vec::new();
        for line in &self.ridges {
            if line.is_empty() {
                return Err(Error::Other("a level line needs at least one point".into()));
            }
            for &(x, y, z) in line {
                if !(x.is_finite() && y.is_finite() && z.is_finite()) {
                    return Err(Error::Other("coordinates must be finite numbers".into()));
                }
                coords.extend([x, y, z]);
            }
            ends.push((coords.len() / 3) as i32);
        }
        Ok((coords, ends))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::Outline;

    #[test]
    fn heights_and_level_lines_read_back() {
        // The hole is given counterclockwise, so it is turned around.
        let shape = MeshShape {
            outline: vec![(0.0, 0.0, 1.0), (4.0, 0.0, 2.0), (4.0, 4.0, 3.0)],
            holes: vec![vec![(2.0, 1.0, 4.0), (3.0, 1.0, 5.0), (3.0, 2.0, 6.0)]],
            curves: Vec::new(),
            ridges: vec![
                vec![(1.0, 0.5, 2.0)],
                vec![(1.0, 0.2, 1.0), (2.0, 0.5, 1.5)],
            ],
        };
        let (flat, heights) = shape.polygon().unwrap();
        let (lines, line_ends) = shape.lines().unwrap();
        assert_eq!(line_ends, [1, 3]);
        let plan = Outline::from_flat(&flat.coords, &flat.ends, &flat.arcs, false);
        let back = MeshShape::from_flat(
            plan.outline,
            plan.holes,
            plan.curves,
            &flat.ends,
            &heights,
            &lines,
            &line_ends,
        );
        assert_eq!(back.outline, shape.outline);
        assert_eq!(
            back.holes,
            [[(3.0, 2.0, 6.0), (3.0, 1.0, 5.0), (2.0, 1.0, 4.0)]]
        );
        assert_eq!(back.ridges, shape.ridges);
    }

    #[test]
    fn nonsense_is_rejected() {
        let mut shape = MeshShape {
            outline: vec![(0.0, 0.0, 0.0), (1.0, 0.0, f64::NAN), (1.0, 1.0, 0.0)],
            ..Default::default()
        };
        assert!(shape.polygon().is_err());
        shape.ridges.push(Vec::new());
        assert!(shape.lines().is_err());
    }
}

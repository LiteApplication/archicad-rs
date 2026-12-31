//! Reading and replacing the shape of slabs, fills, zones, polylines and roofs.
#[cfg(archicad_native)]
use super::bridge::ffi;
#[cfg(any(archicad_native, test))]
use crate::create::polygon;
use crate::{CurvedEdge, Error, Guid, Result};

/// The shape of an element, seen from above.
///
/// ```no_run
/// use archicad::element;
///
/// fn cut_hole(slab: archicad::Guid) -> archicad::Result<()> {
///     let mut shape = element::outline(slab)?;
///     shape.holes.push(vec![(1.0, 1.0), (2.0, 1.0), (2.0, 2.0), (1.0, 2.0)]);
///     archicad::undoable("Cut hole", || element::set_outline(slab, &shape))
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    /// The corners. For a slab, fill or zone the last is not repeated; a polyline has all
    /// its points, so a closed one ends where it starts.
    pub outline: Vec<(f64, f64)>,
    /// Corners of each hole. A polyline has none.
    pub holes: Vec<Vec<(f64, f64)>>,
    /// Edges that are arcs instead of straight. Removing or inserting a corner or a hole
    /// renumbers the edges and holes after it.
    pub curves: Vec<CurvedEdge>,
}

/// Reads the shape of a slab, fill, zone, polyline or roof.
///
/// For a single-plane roof this is its outline seen from above, for a multi-plane roof its
/// pivot polygon, as taken by [`create::Roof`](crate::create::Roof). Meshes have
/// [`mesh_shape`](super::mesh_shape) and shells [`shell_shape`](super::shell_shape).
pub fn outline(guid: Guid) -> Result<Outline> {
    #[cfg(archicad_native)]
    {
        let data = ffi::arc_element_outline(&guid)?;
        Ok(Outline::from_flat(
            &data.coords,
            &data.ends,
            &data.arcs,
            data.open,
        ))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Replaces the shape of a slab, fill, polyline, roof or zone that was placed by hand. Call
/// it inside [`crate::undoable()`].
///
/// Where the number of corners changes, settings of single edges, such as a slab's custom
/// edge angles, become those of the first edge. A multi-plane roof keeps the settings of the planes over the edges
/// that stay, and its eaves follow the new pivot polygon unless their contour was drawn by
/// hand.
pub fn set_outline(guid: Guid, outline: &Outline) -> Result<()> {
    #[cfg(archicad_native)]
    {
        let shape = if ffi::arc_element_outline(&guid)?.open {
            if !outline.holes.is_empty() {
                return Err(Error::Other("a polyline has no holes".into()));
            }
            polygon::open(&outline.outline, &outline.curves)?
        } else {
            polygon::closed(&outline.outline, &outline.holes, &outline.curves)?
        };
        Ok(ffi::arc_element_set_outline(
            &guid,
            &shape.coords,
            &shape.ends,
            &shape.arcs,
        )?)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

impl Outline {
    /// Reverses what [`polygon`] does: `coords` holds `x, y` pairs, `ends` the position
    /// (from 1) of the last point of each contour, and `arcs` the first point, second point
    /// and angle of each arc.
    #[cfg_attr(not(any(archicad_native, test)), allow(dead_code))]
    pub(super) fn from_flat(coords: &[f64], ends: &[i32], arcs: &[f64], open: bool) -> Outline {
        let (pairs, _) = coords.as_chunks::<2>();
        let (arcs, _) = arcs.as_chunks::<3>();
        let mut out = Outline::default();
        let mut start = 0;
        for (contour, &end) in ends.iter().enumerate() {
            let end = usize::try_from(end).unwrap_or(0).clamp(start, pairs.len());
            let mut points: Vec<(f64, f64)> =
                pairs[start..end].iter().map(|&[x, y]| (x, y)).collect();
            if !open && points.len() > 1 {
                points.pop();
            }
            for &[from, _, angle] in arcs {
                let from = from as usize;
                if from > start && from < end && angle != 0.0 {
                    out.curves.push(CurvedEdge {
                        contour,
                        edge: from - start - 1,
                        angle,
                    });
                }
            }
            if contour == 0 {
                out.outline = points;
            } else {
                out.holes.push(points);
            }
            start = end;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sent_to_archicad_reads_back() {
        let shape = Outline {
            outline: vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
            holes: vec![vec![(1.0, 1.0), (1.0, 2.0), (2.0, 2.0)]],
            curves: vec![CurvedEdge::new(3, 0.5), CurvedEdge::new(2, -0.5).in_hole(0)],
        };
        let flat = polygon::closed(&shape.outline, &shape.holes, &shape.curves).unwrap();
        let back = Outline::from_flat(&flat.coords, &flat.ends, &flat.arcs, false);
        assert_eq!(back, shape);
    }

    #[test]
    fn a_polyline_keeps_all_its_points() {
        let points = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)];
        let flat = polygon::open(&points, &[CurvedEdge::new(1, 1.0)]).unwrap();
        let back = Outline::from_flat(&flat.coords, &flat.ends, &flat.arcs, true);
        assert_eq!(back.outline, points);
        assert_eq!(back.curves, [CurvedEdge::new(1, 1.0)]);
    }
}

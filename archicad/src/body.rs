//! Building 3D bodies and placing them as Morph elements. Lengths are in metres.
//!
//! A [`Body`] is made of vertices, edges between them and polygons bounded by edges.
//! [`Body::face`] takes care of the edges:
//!
//! ```no_run
//! # fn main() -> archicad::Result<()> {
//! archicad::undoable("Tetrahedron", || {
//!     let mut body = archicad::body::Body::new()?;
//!     let a = body.vertex(0.0, 0.0, 0.0)?;
//!     let b = body.vertex(1.0, 0.0, 0.0)?;
//!     let c = body.vertex(0.0, 1.0, 0.0)?;
//!     let d = body.vertex(0.0, 0.0, 1.0)?;
//!     // Each face counterclockwise, seen from outside.
//!     for face in [[a, c, b], [a, b, d], [b, c, d], [c, a, d]] {
//!         body.face(&face)?;
//!     }
//!     body.into_morph((0.0, 0.0, 0.0), None)?;
//!     Ok(())
//! })
//! # }
//! ```
//!
//! A vertex, edge or normal belongs to the body that made it, and using it with another
//! one is an error.
//!
//! [`Solid`] makes the common shapes without any of this: boxes, cylinders, spheres, and
//! profiles that are extruded, revolved or swept along a path.
#[cfg(archicad_native)]
mod bridge;
mod solid;

pub use solid::Solid;

use std::collections::HashMap;
use std::ops::Neg;

use crate::{Error, Guid, Result};

/// A corner of a [`Body`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Vertex {
    body: u64,
    index: u32,
}

/// An edge of a [`Body`], in one of its two directions; `-edge` is the other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge {
    body: u64,
    index: i32,
}

impl Neg for Edge {
    type Output = Edge;

    fn neg(self) -> Edge {
        Edge {
            index: -self.index,
            ..self
        }
    }
}

/// A polygon normal of a [`Body`]; `-normal` points the opposite way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Normal {
    body: u64,
    index: i32,
}

impl Neg for Normal {
    type Output = Normal;

    fn neg(self) -> Normal {
        Normal {
            index: -self.index,
            ..self
        }
    }
}

/// How the edges of a Morph are drawn and shaded. It applies to the whole element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edges {
    /// Hidden, with the faces shaded as one curved surface. Suits spheres.
    Smooth,
    /// Hidden, with flat faces.
    Hidden,
    /// Drawn, with flat faces.
    Visible,
}

/// A body being built. Archicad's data for it is released when this is dropped.
pub struct Body {
    #[cfg(archicad_native)]
    data: cxx::UniquePtr<bridge::ffi::ArcBody>,
    /// Tells this body's vertices, edges and normals from those of other bodies.
    id: u64,
    /// The edges made so far, by the vertices they join.
    edges: HashMap<(Vertex, Vertex), Edge>,
    style: Option<Edges>,
}

impl Body {
    /// An empty body.
    pub fn new() -> Result<Body> {
        #[cfg(archicad_native)]
        {
            use std::sync::atomic::{AtomicU64, Ordering};
            static NEXT: AtomicU64 = AtomicU64::new(0);
            Ok(Body {
                data: bridge::ffi::arc_body_new()?,
                id: NEXT.fetch_add(1, Ordering::Relaxed),
                edges: HashMap::new(),
                style: None,
            })
        }
        #[cfg(not(archicad_native))]
        {
            Err(Error::NoHost)
        }
    }

    /// Sets how the edges of the Morph look, instead of the setting of the Morph tool.
    pub fn set_edges(&mut self, edges: Edges) {
        self.style = Some(edges);
    }

    /// Adds a corner, relative to the body's own origin.
    pub fn vertex(&mut self, x: f64, y: f64, z: f64) -> Result<Vertex> {
        let index: Result<u32> = native!(self.data.pin_mut().add_vertex(x, y, z));
        let body = self.id;
        index.map(|index| Vertex { body, index })
    }

    /// The edge from one vertex to another. Asking again for the same two vertices, in
    /// either order, gives the same edge, so that neighbouring polygons share it.
    pub fn edge(&mut self, from: Vertex, to: Vertex) -> Result<Edge> {
        own(self.id, [from.body, to.body], "an edge uses a vertex")?;
        if let Some(edge) = known(&self.edges, from, to) {
            return Ok(edge);
        }
        let index: Result<i32> = native!(self.data.pin_mut().add_edge(from.index, to.index));
        let edge = Edge {
            body: self.id,
            index: index?,
        };
        self.edges.insert((from, to), edge);
        Ok(edge)
    }

    /// A normal vector, which several polygons may share.
    pub fn normal(&mut self, x: f64, y: f64, z: f64) -> Result<Normal> {
        let index: Result<i32> = native!(self.data.pin_mut().add_normal(x, y, z));
        let body = self.id;
        index.map(|index| Normal { body, index })
    }

    /// Adds a flat polygon. The first contour is its outline, counterclockwise seen
    /// from outside; any further ones are holes, clockwise. Each needs three edges.
    ///
    /// Without a `normal`, Archicad computes it. `surface` is the index of a surface
    /// attribute that overrides the element's one on this polygon.
    pub fn polygon(
        &mut self,
        contours: &[&[Edge]],
        normal: Option<Normal>,
        surface: Option<i32>,
    ) -> Result<()> {
        if contours.is_empty() || contours.iter().any(|c| c.len() < 3) {
            return Err(Error::Other(
                "a polygon and its holes need at least three edges each".into(),
            ));
        }
        let used = contours.iter().flat_map(|c| c.iter().map(|e| e.body));
        own(self.id, used, "the polygon uses an edge")?;
        own(self.id, normal.map(|n| n.body), "the polygon uses a normal")?;
        let edges = flatten(contours);
        let normal = normal.map_or(0, |n| n.index);
        let surface = surface.unwrap_or(0);
        native!(self.data.pin_mut().add_polygon(&edges, normal, surface))
    }

    /// A polygon without holes, given by its corners, counterclockwise seen from outside.
    /// Use [`edge`](Body::edge) and [`polygon`](Body::polygon) for holes or surfaces.
    pub fn face(&mut self, corners: &[Vertex]) -> Result<()> {
        let mut outline = Vec::with_capacity(corners.len());
        for (i, &from) in corners.iter().enumerate() {
            outline.push(self.edge(from, corners[(i + 1) % corners.len()])?);
        }
        self.polygon(&[&outline], None, None)
    }

    /// Creates a Morph element with this shape, its origin at `(x, y, z)`, `z` being the
    /// height above the story (not above the project zero). `story` is the current one when
    /// `None`, and an error is returned for a story the project does not have; other
    /// settings are those of the Morph tool. Call it inside [`crate::undoable()`].
    #[cfg_attr(not(archicad_native), allow(unused_mut))]
    pub fn into_morph(mut self, at: (f64, f64, f64), story: Option<i16>) -> Result<Guid> {
        let story = story.map_or(f64::NAN, f64::from);
        let edges = self.style.map_or(0, |style| match style {
            Edges::Smooth => 1,
            Edges::Hidden => 2,
            Edges::Visible => 3,
        });
        native!(
            self.data
                .pin_mut()
                .create_morph(at.0, at.1, at.2, story, edges)
        )
    }
}

/// Fails unless all of `used` is the body `id`: Archicad only sees indices, which every
/// body counts from the start.
fn own(id: u64, used: impl IntoIterator<Item = u64>, what: &str) -> Result<()> {
    if used.into_iter().all(|body| body == id) {
        Ok(())
    } else {
        Err(Error::Other(format!("{what} of another body")))
    }
}

/// The edge already joining two vertices, pointing from `from` to `to`.
fn known(edges: &HashMap<(Vertex, Vertex), Edge>, from: Vertex, to: Vertex) -> Option<Edge> {
    edges
        .get(&(from, to))
        .copied()
        .or_else(|| edges.get(&(to, from)).map(|&e| -e))
}

/// Archicad takes all contours in one list, with a 0 before each hole.
fn flatten(contours: &[&[Edge]]) -> Vec<i32> {
    contours
        .iter()
        .map(|c| c.iter().map(|e| e.index).collect::<Vec<_>>())
        .collect::<Vec<_>>()
        .join(&0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex(index: u32) -> Vertex {
        Vertex { body: 0, index }
    }

    fn edge(index: i32) -> Edge {
        Edge { body: 0, index }
    }

    #[test]
    fn holes_are_separated_by_zero() {
        let outline = [edge(1), edge(2), edge(3)];
        let hole = [edge(4), -edge(5), edge(6)];
        assert_eq!(flatten(&[&outline, &hole]), [1, 2, 3, 0, 4, -5, 6]);
    }

    #[test]
    fn neighbouring_faces_share_an_edge_in_opposite_directions() {
        let (a, b) = (vertex(1), vertex(2));
        let edges = HashMap::from([((a, b), edge(7))]);
        assert_eq!(known(&edges, a, b), Some(edge(7)));
        assert_eq!(known(&edges, b, a), Some(edge(-7)));
        assert_eq!(known(&edges, a, vertex(3)), None);
    }

    #[test]
    fn handles_of_another_body_are_refused() {
        assert!(own(1, [1, 1], "an edge").is_ok());
        assert!(own(1, [1, 2], "an edge").is_err());
    }
}

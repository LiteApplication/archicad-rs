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
//! A vertex, edge or normal belongs to the body that made it.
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
pub struct Vertex(u32);

/// An edge of a [`Body`], in one of its two directions; `-edge` is the other one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge(i32);

impl Neg for Edge {
    type Output = Edge;

    fn neg(self) -> Edge {
        Edge(-self.0)
    }
}

/// A polygon normal of a [`Body`]; `-normal` points the opposite way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Normal(i32);

impl Neg for Normal {
    type Output = Normal;

    fn neg(self) -> Normal {
        Normal(-self.0)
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
    /// The edges made so far, by the vertices they join.
    edges: HashMap<(Vertex, Vertex), Edge>,
    style: Option<Edges>,
}

impl Body {
    /// An empty body.
    pub fn new() -> Result<Body> {
        #[cfg(archicad_native)]
        {
            Ok(Body {
                data: bridge::ffi::arc_body_new()?,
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
        index.map(Vertex)
    }

    /// The edge from one vertex to another. Asking again for the same two vertices, in
    /// either order, gives the same edge, so that neighbouring polygons share it.
    pub fn edge(&mut self, from: Vertex, to: Vertex) -> Result<Edge> {
        if let Some(edge) = known(&self.edges, from, to) {
            return Ok(edge);
        }
        let index: Result<i32> = native!(self.data.pin_mut().add_edge(from.0, to.0));
        let edge = Edge(index?);
        self.edges.insert((from, to), edge);
        Ok(edge)
    }

    /// A normal vector, which several polygons may share.
    pub fn normal(&mut self, x: f64, y: f64, z: f64) -> Result<Normal> {
        let index: Result<i32> = native!(self.data.pin_mut().add_normal(x, y, z));
        index.map(Normal)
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
        let edges = flatten(contours);
        let normal = normal.map_or(0, |n| n.0);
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
        .map(|c| c.iter().map(|e| e.0).collect::<Vec<_>>())
        .collect::<Vec<_>>()
        .join(&0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_are_separated_by_zero() {
        let outline = [Edge(1), Edge(2), Edge(3)];
        let hole = [Edge(4), -Edge(5), Edge(6)];
        assert_eq!(flatten(&[&outline, &hole]), [1, 2, 3, 0, 4, -5, 6]);
    }

    #[test]
    fn neighbouring_faces_share_an_edge_in_opposite_directions() {
        let (a, b) = (Vertex(1), Vertex(2));
        let edges = HashMap::from([((a, b), Edge(7))]);
        assert_eq!(known(&edges, a, b), Some(Edge(7)));
        assert_eq!(known(&edges, b, a), Some(Edge(-7)));
        assert_eq!(known(&edges, a, Vertex(3)), None);
    }
}

//! Section, elevation and detail markers, each with the drawing it opens.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::construction::bridge::ffi;
use crate::element::construction::{Allowed, Parts, positive, text};
use crate::{Error, Guid, Result};

const NO_STRUCTURE: Allowed = Allowed {
    composite: false,
    profile: false,
};

#[cfg_attr(
    not(archicad_native),
    allow(unused_variables, clippy::too_many_arguments)
)]
fn section(
    elevation: bool,
    from: (f64, f64),
    to: (f64, f64),
    depth: Option<f64>,
    name: &str,
    id: &str,
    layer: Option<i32>,
    story: Option<i16>,
) -> Result<Guid> {
    let line = [from.0, from.1, to.0, to.1];
    if !line.iter().all(|v| v.is_finite()) || from == to {
        return Err(Error::Other(
            "the ends must be two different finite points".into(),
        ));
    }
    let depth = positive("depth", depth)?;
    let (name, id) = (text("the name", name)?, text("the ID", id)?);
    let parts = Parts::new(layer, None, None, NO_STRUCTURE)?;
    native!(ffi::arc_construction_section(
        elevation,
        &line,
        depth,
        name,
        id,
        super::story(story),
        &parts.ffi(),
    ))
}

/// A section line on the floor plan. Its view looks to the left of the line from `from` to
/// `to`. Deleting the element deletes the section with its drawing.
///
/// ```no_run
/// use archicad::{create, undoable};
///
/// fn cut() -> archicad::Result<()> {
///     undoable!("Section", {
///         create!(Section { from: (0.0, 2.0), to: (10.0, 2.0), depth: 6.0, name: "A" })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Section<'a> {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// How far the view reaches from the line; without limit when `None`.
    pub depth: Option<f64>,
    /// Empty keeps the Section tool's.
    pub name: &'a str,
    /// Reference ID. Empty keeps the Section tool's.
    pub id: &'a str,
    /// Attribute index of the layer; the Section tool's when `None`.
    pub layer: Option<i32>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Section<'_> {
    /// Places the marker.
    pub fn create(&self) -> Result<Guid> {
        section(
            false, self.from, self.to, self.depth, self.name, self.id, self.layer, self.story,
        )
    }
}

/// An elevation line on the floor plan. Like [`Section`], it looks to the left of the line.
#[derive(Debug, Clone, Default)]
pub struct Elevation<'a> {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// How far the view reaches from the line; without limit when `None`.
    pub depth: Option<f64>,
    /// Empty keeps the Elevation tool's.
    pub name: &'a str,
    /// Reference ID. Empty keeps the Elevation tool's.
    pub id: &'a str,
    /// Attribute index of the layer; the Elevation tool's when `None`.
    pub layer: Option<i32>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Elevation<'_> {
    /// Places the marker.
    pub fn create(&self) -> Result<Guid> {
        section(
            true, self.from, self.to, self.depth, self.name, self.id, self.layer, self.story,
        )
    }
}

/// A detail marker around a part of the floor plan.
#[derive(Debug, Clone, Default)]
pub struct Detail<'a> {
    /// The area shown in the detail: at least three corners (two with curved edges).
    pub outline: Vec<(f64, f64)>,
    /// Edges that are arcs instead of straight.
    pub curves: Vec<CurvedEdge>,
    /// Empty keeps the Detail tool's.
    pub name: &'a str,
    /// Reference ID. Empty keeps the Detail tool's.
    pub id: &'a str,
    /// Attribute index of the layer; the Detail tool's when `None`.
    pub layer: Option<i32>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Detail<'_> {
    /// Places the marker.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::closed(&self.outline, &[], &self.curves)?;
        let (name, id) = (text("the name", self.name)?, text("the ID", self.id)?);
        let parts = Parts::new(self.layer, None, None, NO_STRUCTURE)?;
        native!(ffi::arc_construction_detail(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            name,
            id,
            super::story(self.story),
            &parts.ffi(),
        ))
    }
}

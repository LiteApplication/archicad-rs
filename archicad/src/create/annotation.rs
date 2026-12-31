//! Labels and dimensions.
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// A label with its leader line.
///
/// Its look, and whether it shows a text or a library symbol, are the Label tool's.
///
/// ```no_run
/// use archicad::{Wall, create, undoable};
///
/// fn labelled_wall() -> archicad::Result<()> {
///     undoable!("Labelled wall", {
///         let wall = create!(Wall { to: (5.0, 0.0) })?;
///         create!(Label { at: (2.5, 0.0), parent: wall })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Label<'a> {
    /// The point the arrow points at.
    pub at: (f64, f64),
    /// The corner of the leader line.
    pub elbow: Option<(f64, f64)>,
    /// Where the leader line ends and the label sits.
    pub end: Option<(f64, f64)>,
    /// Empty keeps the tool's content. Otherwise the Label tool must be set to a text label.
    pub text: &'a str,
    /// The element the label belongs to and moves with; independent when `None`. An
    /// attached label without `elbow` and `end` goes to Archicad's default position.
    pub parent: Option<Guid>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Label<'_> {
    /// Places the label.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let default_position = self.parent.is_some() && self.elbow.is_none() && self.end.is_none();
        let ((mid_x, mid_y), (end_x, end_y)) = leader(self.at, self.elbow, self.end);
        let parent = self.parent.unwrap_or_default();
        native!(native::ffi::arc_create_label(
            self.at.0,
            self.at.1,
            mid_x,
            mid_y,
            end_x,
            end_y,
            default_position,
            self.text,
            self.parent.is_some(),
            &parent,
            super::story(self.story),
        ))
    }
}

/// The elbow and end of a leader line, filling in what was left out.
fn leader(
    at: (f64, f64),
    elbow: Option<(f64, f64)>,
    end: Option<(f64, f64)>,
) -> ((f64, f64), (f64, f64)) {
    let elbow = elbow.unwrap_or_else(|| match end {
        Some(end) => ((at.0 + end.0) / 2.0, end.1),
        None => (at.0 + 0.5, at.1 + 0.5),
    });
    (elbow, end.unwrap_or((elbow.0 + 1.0, elbow.1)))
}

/// A linear dimension between points, in the Dimension tool's style.
///
/// It is a static dimension: it does not follow the elements it was measured on. For
/// ones that do, see [`WallThicknessDimension`] and [`ElementDimension`].
///
/// ```no_run
/// use archicad::{create, undoable};
///
/// fn measure() -> archicad::Result<()> {
///     undoable!("Dimension", {
///         create!(LinearDimension {
///             points: [(0.0, 0.0), (2.0, 0.0), (5.0, 0.0)],
///             through: (0.0, -1.0)
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct LinearDimension {
    /// The measured points, at least two, in any order.
    pub points: Vec<(f64, f64)>,
    /// A point the dimension line goes through.
    pub through: (f64, f64),
    /// Direction of the dimension line in radians from the x axis. From the first point to
    /// the last when `None`.
    pub angle: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl LinearDimension {
    /// Places the dimension.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let (direction, points) = self.layout()?;
        native!(native::ffi::arc_create_dimension(
            &points,
            self.through.0,
            self.through.1,
            direction.0,
            direction.1,
            super::story(self.story),
        ))
    }

    /// The unit direction of the dimension line, and for each point in order along it the
    /// point itself and its foot on the line.
    #[allow(clippy::type_complexity)]
    fn layout(&self) -> Result<((f64, f64), Vec<f64>)> {
        let error = |message: &str| Err(Error::Other(message.into()));
        let (Some(&first), Some(&last)) = (self.points.first(), self.points.last()) else {
            return error("a dimension needs at least two points");
        };
        if self.points.len() < 2 {
            return error("a dimension needs at least two points");
        }
        let (dx, dy) = match self.angle {
            Some(angle) => (angle.cos(), angle.sin()),
            None => {
                let (x, y) = (last.0 - first.0, last.1 - first.1);
                let length = x.hypot(y);
                (x / length, y / length)
            }
        };
        if !(dx.is_finite() && dy.is_finite()) {
            return error("the dimension has no direction; set its angle");
        }
        let along = |p: (f64, f64)| (p.0 - self.through.0) * dx + (p.1 - self.through.1) * dy;
        let mut points = self.points.clone();
        points.sort_by(|&a, &b| along(a).total_cmp(&along(b)));
        if points.windows(2).any(|w| along(w[1]) - along(w[0]) < 1e-6) {
            return error("two dimensioned points fall on the same spot of the dimension line");
        }
        let flat = points
            .iter()
            .flat_map(|&p| {
                let t = along(p);
                [p.0, p.1, self.through.0 + t * dx, self.through.1 + t * dy]
            })
            .collect();
        Ok(((dx, dy), flat))
    }
}

/// A dimension across a straight wall that follows the wall's thickness and position.
///
/// ```no_run
/// use archicad::{Wall, WallThicknessDimension, create, undoable};
///
/// fn measured_wall() -> archicad::Result<()> {
///     undoable!("Measured wall", {
///         let wall = create!(Wall { to: (5.0, 0.0) })?;
///         create!(WallThicknessDimension { wall: wall, through: (2.5, 0.0) })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct WallThicknessDimension {
    /// A straight wall; curved and polygonal ones are refused.
    pub wall: Guid,
    /// A point the dimension line, which is square to the wall, goes through.
    pub through: (f64, f64),
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl WallThicknessDimension {
    /// Places the dimension.
    pub fn create(&self) -> Result<Guid> {
        native!(native::ffi::arc_create_wall_dimension(
            &self.wall,
            self.through.0,
            self.through.1,
            super::story(self.story),
        ))
    }
}

/// A dimension between points of elements, which follows them when they are moved or
/// stretched: ends and corners of walls, columns, beams, slabs, roofs and meshes, and
/// hotspots of library objects and lamps.
///
/// ```no_run
/// use archicad::{ElementDimension, Slab, Wall, create, undoable};
///
/// fn distance() -> archicad::Result<()> {
///     undoable!("Wall to slab", {
///         let wall = create!(Wall { to: (5.0, 0.0) })?;
///         let slab = create!(Slab {
///             outline: [(7.0, 0.0), (9.0, 0.0), (9.0, 2.0)]
///         })?;
///         create!(ElementDimension {
///             points: [(wall, (0.0, 0.0)), (wall, (5.0, 0.0)), (slab, (7.0, 0.0))],
///             through: (0.0, -1.0)
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct ElementDimension {
    /// At least two elements, each with a position: the element's hotspot nearest to it is
    /// measured. An element can be listed more than once.
    pub points: Vec<(Guid, (f64, f64))>,
    /// A point the dimension line goes through.
    pub through: (f64, f64),
    /// Direction of the dimension line in radians from the x axis. From the first position
    /// to the last when `None`.
    pub angle: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl ElementDimension {
    /// Places the dimension.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let error = |message: &str| Err(Error::Other(message.into()));
        let (Some(first), Some(last)) = (self.points.first(), self.points.last()) else {
            return error("a dimension needs at least two points");
        };
        if self.points.len() < 2 {
            return error("a dimension needs at least two points");
        }
        let (dx, dy) = match self.angle {
            Some(angle) => (angle.cos(), angle.sin()),
            None => {
                let (x, y) = (last.1.0 - first.1.0, last.1.1 - first.1.1);
                let length = x.hypot(y);
                (x / length, y / length)
            }
        };
        if !(dx.is_finite() && dy.is_finite()) {
            return error("the dimension has no direction; set its angle");
        }
        let elements: Vec<Guid> = self.points.iter().map(|p| p.0).collect();
        let near: Vec<f64> = self.points.iter().flat_map(|p| [p.1.0, p.1.1]).collect();
        native!(native::ffi::arc_create_element_dimension(
            &elements,
            &near,
            self.through.0,
            self.through.1,
            dx,
            dy,
            super::story(self.story),
        ))
    }
}

/// The earlier name of [`ElementDimension`].
pub type ObjectDimension = ElementDimension;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimension_points_are_sorted_and_projected() {
        let dimension = LinearDimension {
            points: vec![(3.0, 1.0), (0.0, 0.0), (5.0, 0.0)],
            through: (0.0, -1.0),
            angle: Some(0.0),
            story: None,
        };
        let (direction, points) = dimension.layout().unwrap();
        assert_eq!(direction, (1.0, 0.0));
        assert_eq!(
            points,
            [
                0.0, 0.0, 0.0, -1.0, 3.0, 1.0, 3.0, -1.0, 5.0, 0.0, 5.0, -1.0
            ]
        );
    }

    #[test]
    fn missing_leader_points_are_filled_in() {
        assert_eq!(leader((0.0, 0.0), None, None), ((0.5, 0.5), (1.5, 0.5)));
        assert_eq!(
            leader((0.0, 0.0), None, Some((2.0, 1.0))),
            ((1.0, 1.0), (2.0, 1.0))
        );
    }
}

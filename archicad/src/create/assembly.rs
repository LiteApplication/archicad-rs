//! Curtain walls, stairs and railings. Whatever is not given here comes from their tool's
//! settings.
use super::{CurvedEdge, polygon};
#[cfg(archicad_native)]
use crate::native;
use crate::{Error, Guid, Result};

/// What fills a cell of a curtain wall's grid.
///
/// The panel types are those of the Curtain Wall tool; see [`curtain_wall_panel_types`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CurtainPanel {
    /// No panel: the cell stays open.
    #[default]
    Empty,
    /// The panel type with this name.
    Type(String),
    /// A panel made of the library part with this name, such as a door panel. Names depend
    /// on the libraries loaded and their language. A panel type of the tool that already
    /// uses the part is taken; otherwise one is added to the curtain wall, with the
    /// settings of the tool's first panel type.
    LibraryPart(String),
}

impl From<&str> for CurtainPanel {
    fn from(name: &str) -> Self {
        Self::Type(name.into())
    }
}

/// The names of the panel types of the Curtain Wall tool, for [`CurtainPanel::Type`].
pub fn curtain_wall_panel_types() -> Result<Vec<String>> {
    native!(native::ffi::arc_curtain_wall_panel_types())
}

/// A curtain wall along a reference line. What is not given about its panels, frames and
/// the layout of its grid is the Curtain Wall tool's.
///
/// ```no_run
/// use archicad::{CurtainPanel, CurtainWall, create, curtain_wall_panel_types, undoable};
///
/// fn facade() -> archicad::Result<()> {
///     let panel = curtain_wall_panel_types()?.remove(0);
///     undoable!("Facade", {
///         create!(CurtainWall {
///             points: [(0.0, 0.0), (8.0, 0.0), (8.0, 5.0)],
///             height: 6.0,
///             column_widths: [1.2],
///             row_heights: [2.2, 0.8],
///             // Every other cell of each row is left open.
///             // A door panel would be `CurtainPanel::LibraryPart("...".into())`.
///             panels: [vec![panel.as_str().into(), CurtainPanel::Empty]]
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct CurtainWall {
    /// The reference line, at least two points. Each edge becomes a segment.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    pub height: Option<f64>,
    /// Height of the base above the story.
    pub level: Option<f64>,
    /// Widths of the columns of the grid, repeated along the reference line. The panels and
    /// frames are the tool's, repeated if there are more columns than it has. Empty keeps
    /// the tool's columns.
    pub column_widths: Vec<f64>,
    /// Heights of the rows of the grid, repeated upwards; like `column_widths`.
    pub row_heights: Vec<f64>,
    /// The panel of each cell of the grid: rows from the bottom, each listing its cells
    /// along the reference line. Rows and cells repeat to fill the grid. Empty keeps the
    /// tool's panels.
    pub panels: Vec<Vec<CurtainPanel>>,
    /// Which side of the reference line the curtain wall faces.
    pub flipped: Option<bool>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl CurtainWall {
    /// Adds the curtain wall to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        positive("height", self.height)?;
        finite("level", self.level)?;
        for &width in &self.column_widths {
            positive("a column width", Some(width))?;
        }
        for &height in &self.row_heights {
            positive("a row height", Some(height))?;
        }
        let (panels, panel_parts, panel_ends) = panel_rows(&self.panels)?;
        native!(native::ffi::arc_create_curtain_wall(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::number(self.level),
            &self.column_widths,
            &self.row_heights,
            &panels,
            &panel_parts,
            &panel_ends,
            super::number(self.flipped.map(|f| f64::from(u8::from(f)))),
            super::story(self.story),
        ))
    }
}

/// How a stair goes round a corner of its baseline.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StairTurn {
    /// A flat landing.
    #[default]
    Landing,
    /// Winder steps, laid out by Archicad.
    Winder,
    /// Winder steps with their own settings.
    Winders(Winder),
    /// A landing divided into steps.
    DividedLanding,
    /// A landing divided into this number of steps.
    DividedLandingSteps(u32),
}

/// The settings of the winder steps at one corner of a stair.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Winder {
    pub method: WinderMethod,
    /// The number of winding steps before and after the corner, each at least 1. `None`
    /// takes as few as the rules of the tool allow.
    pub steps: Option<(u32, u32)>,
}

/// How the winder steps of a corner are constructed, named as in the Stair tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WinderMethod {
    #[default]
    SinglePoint,
    TwoPoints,
    AuxiliaryWalkingLine,
    PrincipalLines,
}

/// A stair along a baseline. What is not given, and the structure, are the Stair tool's.
/// Archicad refuses a stair that does not fit its baseline or the rules set in the tool.
///
/// Archicad chooses the steps itself, within those rules. A `tread_depth`, `riser_height`
/// or `step_count` given here replaces the rule for that size, and the rules that combine
/// riser and going. It may still not follow a `riser_height` or `step_count`: then
/// `create` returns an error and adds nothing.
///
/// `height`, `step_count` and `riser_height` depend on each other: give one or two of
/// them. A height given here, directly or as `step_count` times `riser_height`, unlinks
/// the top of the stair from its story.
///
/// ```no_run
/// use archicad::{Stair, create, undoable};
///
/// fn stair() -> archicad::Result<()> {
///     undoable!("Stair", {
///         create!(Stair {
///             baseline: [(0.0, 0.0), (5.0, 0.0)],
///             height: 3.0,
///             width: 1.2,
///             tread_depth: 0.28
///         })?;
///     })
/// }
/// ```
///
/// Each point between the ends of the baseline is a corner, where the stair turns:
///
/// ```no_run
/// use archicad::{Stair, StairTurn, Winder, WinderMethod, create, undoable};
///
/// fn u_shaped_stair() -> archicad::Result<()> {
///     undoable!("U-shaped stair", {
///         create!(Stair {
///             baseline: [(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0)],
///             turns: [
///                 StairTurn::DividedLandingSteps(2),
///                 StairTurn::Winders(Winder {
///                     method: WinderMethod::TwoPoints,
///                     steps: Some((2, 2)),
///                 }),
///             ]
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Stair {
    /// At least two points, from the bottom of the stair up.
    pub baseline: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// How the stair turns at the corners of the baseline: one for every corner, or one
    /// for all of them. Empty leaves it to Archicad.
    pub turns: Vec<StairTurn>,
    /// Edges of the baseline (from 0) that are flat landings instead of steps.
    pub landings: Vec<usize>,
    /// Total height, from the bottom of the stair to its top.
    pub height: Option<f64>,
    /// Width of the flight.
    pub width: Option<f64>,
    /// Number of risers.
    pub step_count: Option<u32>,
    pub riser_height: Option<f64>,
    /// The going of each step.
    pub tread_depth: Option<f64>,
    /// Height of the bottom of the stair above the story.
    pub level: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Stair {
    /// Adds the stair to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.baseline, &self.curves)?;
        positive("height", self.height)?;
        positive("width", self.width)?;
        positive("riser_height", self.riser_height)?;
        positive("tread_depth", self.tread_depth)?;
        finite("level", self.level)?;
        let steps = i32::try_from(self.step_count.unwrap_or(0))
            .ok()
            .filter(|_| self.step_count != Some(0))
            .ok_or_else(|| Error::Other("step_count is out of range".into()))?;
        if let (Some(height), Some(count), Some(riser)) =
            (self.height, self.step_count, self.riser_height)
            && (f64::from(count) * riser - height).abs() > 1e-3
        {
            return Err(Error::Other(
                "height is not step_count times riser_height".into(),
            ));
        }
        let (turns, segments) = turn_codes(shape.coords.len() / 2, &self.turns, &self.landings)?;
        native!(native::ffi::arc_create_stair(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            &turns,
            &segments,
            super::number(self.height),
            super::number(self.width),
            steps,
            super::number(self.riser_height),
            super::number(self.tread_depth),
            super::number(self.level),
            super::story(self.story),
        ))
    }
}

/// How the railing's pattern (its inner posts, balusters and panels) repeats along each
/// segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RailingPattern {
    /// This many repetitions.
    Divisions(u32),
    /// Repetitions of exactly this length.
    Length(f64),
    /// Equal repetitions, each at most this long.
    AtMost(f64),
}

/// A level railing along a reference line. Its rails and posts are the Railing tool's;
/// they can be shown, hidden and adjusted here. Their number is the tool's.
///
/// ```no_run
/// use archicad::{Railing, RailingPattern, create, undoable};
///
/// fn balcony() -> archicad::Result<()> {
///     undoable!("Railing", {
///         create!(Railing {
///             points: [(0.0, 0.0), (4.0, 0.0), (4.0, 2.0)],
///             height: 1.1,
///             handrail: true,
///             handrail_height: 0.9,
///             // An inner post at least every 1.5 m.
///             pattern: RailingPattern::AtMost(1.5),
///             inner_posts: 1u8
///         })?;
///     })
/// }
/// ```
#[derive(Debug, Clone, Default)]
pub struct Railing {
    /// The reference line, at least two points.
    pub points: Vec<(f64, f64)>,
    /// Edges that are arcs; their `contour` is 0.
    pub curves: Vec<CurvedEdge>,
    /// Height of the railing above its reference line.
    pub height: Option<f64>,
    /// Height of the reference line above the story.
    pub level: Option<f64>,
    /// Whether there is a top rail.
    pub toprail: Option<bool>,
    /// Whether there are handrails.
    pub handrail: Option<bool>,
    /// Whether there are rails below the top.
    pub rails: Option<bool>,
    /// Whether there are posts at the ends and corners.
    pub posts: Option<bool>,
    /// Height of the handrails, measured as in the Railing tool.
    pub handrail_height: Option<f64>,
    /// Height of the rails below the top, measured as in the Railing tool. All of them get
    /// this height only if the tool has one; several share it.
    pub rail_height: Option<f64>,
    /// Offset of the posts at the ends and corners from those points.
    pub post_offset: Option<f64>,
    /// How the inner posts, balusters and panels repeat.
    pub pattern: Option<RailingPattern>,
    /// Number of inner posts at each repetition of the pattern, 1 or 2.
    pub inner_posts: Option<u8>,
    /// Distance between the two inner posts of a repetition.
    pub inner_post_gap: Option<f64>,
    /// Story index; the current story when `None`.
    pub story: Option<i16>,
}

impl Railing {
    /// Adds the railing to the model.
    #[cfg_attr(not(archicad_native), allow(unused_variables))]
    pub fn create(&self) -> Result<Guid> {
        let shape = polygon::open(&self.points, &self.curves)?;
        positive("height", self.height)?;
        finite("level", self.level)?;
        positive("handrail_height", self.handrail_height)?;
        positive("rail_height", self.rail_height)?;
        finite("post_offset", self.post_offset)?;
        positive("inner_post_gap", self.inner_post_gap)?;
        if self.inner_posts.is_some_and(|n| !(1..=2).contains(&n)) {
            return Err(Error::Other("inner_posts must be 1 or 2".into()));
        }
        let (distribution, size) = pattern_codes(self.pattern)?;
        native!(native::ffi::arc_create_railing(
            &shape.coords,
            &shape.ends,
            &shape.arcs,
            super::number(self.height),
            super::number(self.level),
            shown(self.toprail),
            shown(self.handrail),
            shown(self.rails),
            shown(self.posts),
            super::number(self.handrail_height),
            super::number(self.rail_height),
            super::number(self.post_offset),
            distribution,
            size,
            super::number(self.inner_posts.map(f64::from)),
            super::number(self.inner_post_gap),
            super::story(self.story),
        ))
    }
}

/// How an optional yes or no crosses into C++.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn shown(value: Option<bool>) -> f64 {
    super::number(value.map(|v| f64::from(u8::from(v))))
}

/// The distribution type as Archicad numbers it and its count or length; NaN keeps the
/// tool's.
fn pattern_codes(pattern: Option<RailingPattern>) -> Result<(f64, f64)> {
    Ok(match pattern {
        None => (f64::NAN, f64::NAN),
        Some(RailingPattern::Divisions(0)) => {
            return Err(Error::Other("a pattern needs at least one division".into()));
        }
        Some(RailingPattern::Divisions(count)) => (0.0, f64::from(count)),
        Some(RailingPattern::Length(length)) => {
            positive("the pattern length", Some(length))?;
            (1.0, length)
        }
        Some(RailingPattern::AtMost(length)) => {
            positive("the pattern length", Some(length))?;
            (2.0, length)
        }
    })
}

/// The panel names of all rows one after the other ("" for none), whether each names a
/// library part (1) or not (0), and for each row the number of names up to its end.
fn panel_rows(rows: &[Vec<CurtainPanel>]) -> Result<(Vec<&str>, Vec<u8>, Vec<i32>)> {
    let mut names = Vec::new();
    let mut parts = Vec::new();
    let mut ends = Vec::new();
    for row in rows {
        if row.is_empty() {
            return Err(Error::Other("a row of panels is empty".into()));
        }
        for panel in row {
            names.push(match panel {
                CurtainPanel::Empty => "",
                CurtainPanel::Type(name) | CurtainPanel::LibraryPart(name) if name.is_empty() => {
                    return Err(Error::Other("a panel needs a name".into()));
                }
                CurtainPanel::Type(name) | CurtainPanel::LibraryPart(name) => name.as_str(),
            });
            parts.push(u8::from(matches!(panel, CurtainPanel::LibraryPart(_))));
        }
        ends.push(names.len() as i32);
    }
    Ok((names, parts, ends))
}

/// The turn at every point of a stair's baseline, four numbers each (turn type, winder
/// method, steps before the corner or on the divided landing, steps after; 0 steps leaves
/// them to Archicad), and the kind of every edge, as Archicad numbers them; both empty
/// when neither was asked for.
fn turn_codes(
    points: usize,
    turns: &[StairTurn],
    landings: &[usize],
) -> Result<(Vec<i32>, Vec<i32>)> {
    if turns.is_empty() && landings.is_empty() {
        return Ok(Default::default());
    }
    let corners = points.saturating_sub(2);
    if !turns.is_empty() && (corners == 0 || (turns.len() != 1 && turns.len() != corners)) {
        return Err(Error::Other(format!(
            "the baseline has {corners} corners: give a turn for each of them, or one for all"
        )));
    }
    // The ends are not corners; Archicad itself marks them as landings.
    let mut at_points = [turn_code(StairTurn::Landing)?].repeat(points);
    if !turns.is_empty() {
        for (i, at) in at_points.iter_mut().skip(1).take(corners).enumerate() {
            *at = turn_code(turns[i % turns.len()])?;
        }
    }
    let mut edges = vec![0; points.saturating_sub(1)];
    for &landing in landings {
        let Some(edge) = edges.get_mut(landing) else {
            return Err(Error::Other(
                "a landing names an edge that does not exist".into(),
            ));
        };
        *edge = 1;
    }
    Ok((at_points.concat(), edges))
}

fn turn_code(turn: StairTurn) -> Result<[i32; 4]> {
    let steps = |count: u32| {
        i32::try_from(count)
            .ok()
            .filter(|&n| n > 0)
            .ok_or_else(|| Error::Other("a number of steps at a turn is out of range".into()))
    };
    let method = |method: WinderMethod| match method {
        WinderMethod::AuxiliaryWalkingLine => 0,
        WinderMethod::TwoPoints => 1,
        WinderMethod::SinglePoint => 2,
        WinderMethod::PrincipalLines => 3,
    };
    let single = method(WinderMethod::SinglePoint);
    Ok(match turn {
        StairTurn::Landing => [1, single, 0, 0],
        StairTurn::Winder => [2, single, 0, 0],
        StairTurn::Winders(winder) => match winder.steps {
            Some((before, after)) => [2, method(winder.method), steps(before)?, steps(after)?],
            None => [2, method(winder.method), 0, 0],
        },
        StairTurn::DividedLanding => [3, single, 0, 0],
        StairTurn::DividedLandingSteps(count) => [3, single, steps(count)?, 0],
    })
}

fn finite(name: &str, value: Option<f64>) -> Result<()> {
    match value {
        Some(v) if !v.is_finite() => Err(Error::Other(format!("{name} must be a finite number"))),
        _ => Ok(()),
    }
}

fn positive(name: &str, value: Option<f64>) -> Result<()> {
    match value {
        Some(v) if !(v > 0.0 && v.is_finite()) => {
            Err(Error::Other(format!("{name} must be greater than 0")))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_rows_are_flattened() {
        let rows = vec![
            vec!["Glass".into(), CurtainPanel::Empty],
            vec![CurtainPanel::from("Solid")],
        ];
        let (names, parts, ends) = panel_rows(&rows).unwrap();
        assert_eq!(names, ["Glass", "", "Solid"]);
        assert_eq!(parts, [0, 0, 0]);
        assert_eq!(ends, [2, 3]);
        let door = [vec![CurtainPanel::LibraryPart("Door".into())]];
        assert_eq!(panel_rows(&door).unwrap().1, [1]);
        assert!(panel_rows(&[vec![CurtainPanel::LibraryPart(String::new())]]).is_err());
        assert!(panel_rows(&[Vec::new()]).is_err());
    }

    #[test]
    fn stair_turns_are_numbered_by_point_and_edge() {
        assert_eq!(turn_codes(4, &[], &[]).unwrap(), Default::default());
        let (points, edges) = turn_codes(4, &[StairTurn::Winder], &[1]).unwrap();
        assert_eq!(points, [1, 2, 0, 0, 2, 2, 0, 0, 2, 2, 0, 0, 1, 2, 0, 0]);
        assert_eq!(edges, [0, 1, 0]);
        assert!(turn_codes(2, &[StairTurn::Landing], &[]).is_err());
        assert!(turn_codes(5, &[StairTurn::Landing; 2], &[]).is_err());
        assert!(turn_codes(3, &[], &[2]).is_err());
    }

    #[test]
    fn turn_settings_are_numbered() {
        let winder = StairTurn::Winders(Winder {
            method: WinderMethod::TwoPoints,
            steps: Some((2, 3)),
        });
        assert_eq!(turn_code(winder).unwrap(), [2, 1, 2, 3]);
        let divided = StairTurn::DividedLandingSteps(4);
        assert_eq!(turn_code(divided).unwrap(), [3, 2, 4, 0]);
        assert!(turn_code(StairTurn::DividedLandingSteps(0)).is_err());
    }

    #[test]
    fn railing_patterns_are_numbered() {
        let (kind, size) = pattern_codes(None).unwrap();
        assert!(kind.is_nan() && size.is_nan());
        assert_eq!(
            pattern_codes(Some(RailingPattern::AtMost(1.5))).unwrap(),
            (2.0, 1.5)
        );
        assert!(pattern_codes(Some(RailingPattern::Divisions(0))).is_err());
    }
}

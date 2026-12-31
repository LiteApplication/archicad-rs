//! How elements are related: what a zone contains, how walls and beams are connected, and
//! which zones doors, windows, skylights, curtain wall panels, roofs and shells belong to.
//!
//! Everything here only reads. Archicad finds the relations from the current geometry of
//! the elements in the open database. Each function fails for an element of another type.
//!
//! ```no_run
//! use archicad::relations;
//!
//! # fn main() -> archicad::Result<()> {
//! for door in archicad::selection()? {
//!     let zones = relations::opening(door)?;
//!     archicad::report!("from {:?} to {:?}", zones.from, zones.to)?;
//! }
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// An element of a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Related {
    /// An `ElemTypeID` value from `api::enums`, as in [`element::Info`](crate::element::Info).
    pub type_id: i32,
    pub guid: Guid,
}

/// The stretch of a wall or curtain wall segment that borders a zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallPart {
    pub wall: Guid,
    /// The edge of the zone's polygon next to the wall.
    pub zone_edge: i32,
    /// Where the stretch begins and ends, in metres from the start of the wall.
    pub begin: f64,
    pub end: f64,
}

/// The stretch of a beam that crosses a zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamPart {
    pub beam: Guid,
    /// Where the stretch begins and ends, in metres from the start of the beam.
    pub begin: f64,
    pub end: f64,
}

/// A niche of a zone.
#[derive(Debug, Clone, PartialEq)]
pub struct Niche {
    /// The corners, in metres. Curved edges are given by their ends only.
    pub outline: Vec<(f64, f64)>,
    pub height: f64,
}

/// What belongs to a zone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZoneRelations {
    /// The walls, columns, objects, openings, slabs and other elements of the zone.
    pub elements: Vec<Related>,
    pub walls: Vec<WallPart>,
    pub curtain_wall_segments: Vec<WallPart>,
    pub beams: Vec<BeamPart>,
    pub niches: Vec<Niche>,
}

/// One wall or beam connected to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connection {
    pub element: Guid,
    /// Whether the other element is connected with its start rather than its end.
    pub with_start: bool,
}

/// What a wall or a beam is connected to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Connections {
    /// Connected to the start of this element with their start or end.
    pub at_start: Vec<Connection>,
    /// Connected to the end of this element with their start or end.
    pub at_end: Vec<Connection>,
    /// Those on whose reference line the start or end of this element lies.
    pub on_their_reference_line: Vec<Connection>,
    /// Those which start or end on the reference line of this element, between its ends.
    pub on_this_reference_line: Vec<Connection>,
    /// Those whose reference line crosses that of this element.
    pub crossing: Vec<Connection>,
    /// The corners of the outline as the connections cut it, in metres. Curved edges are
    /// given by their ends only.
    pub outline: Vec<(f64, f64)>,
}

/// The zones on the two sides of an opening; `None` where there is no zone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpeningZones {
    pub from: Option<Guid>,
    pub to: Option<Guid>,
}

/// The elements related to a zone.
pub fn zone(zone: Guid) -> Result<ZoneRelations> {
    check(zone)?;
    let found: Result<ZoneRelations> =
        native!(ffi::arc_relations_zone(&zone).map(ZoneRelations::from));
    found
}

/// The walls connected to a wall.
pub fn wall(wall: Guid) -> Result<Connections> {
    check(wall)?;
    let found: Result<Connections> = native!(ffi::arc_relations_wall(&wall).map(Connections::from));
    found
}

/// The beams connected to a beam.
pub fn beam(beam: Guid) -> Result<Connections> {
    check(beam)?;
    let found: Result<Connections> = native!(ffi::arc_relations_beam(&beam).map(Connections::from));
    found
}

/// The zones next to a door, window, skylight or curtain wall panel.
pub fn opening(element: Guid) -> Result<OpeningZones> {
    check(element)?;
    let found: Result<OpeningZones> = native!(ffi::arc_relations_opening(&element).map(|zones| {
        let some = |guid: Guid| (guid != Guid::NULL).then_some(guid);
        OpeningZones {
            from: some(zones.from),
            to: some(zones.to),
        }
    }));
    found
}

/// The zones under a roof or a shell.
pub fn roof_zones(element: Guid) -> Result<Vec<Guid>> {
    check(element)?;
    native!(ffi::arc_relations_roof(&element))
}

fn check(element: Guid) -> Result<()> {
    if element == Guid::NULL {
        return Err(Error::Other("the element's guid is null".into()));
    }
    Ok(())
}

#[cfg(archicad_native)]
fn points(points: Vec<ffi::ArcRelPoint>) -> Vec<(f64, f64)> {
    points.into_iter().map(|p| (p.x, p.y)).collect()
}

#[cfg(archicad_native)]
impl From<ffi::ArcRelWallPart> for WallPart {
    fn from(part: ffi::ArcRelWallPart) -> Self {
        WallPart {
            wall: part.wall,
            zone_edge: part.zone_edge,
            begin: part.begin,
            end: part.end,
        }
    }
}

#[cfg(archicad_native)]
impl From<ffi::ArcRelZone> for ZoneRelations {
    fn from(zone: ffi::ArcRelZone) -> Self {
        ZoneRelations {
            elements: zone
                .elements
                .into_iter()
                .map(|e| Related {
                    type_id: e.type_id,
                    guid: e.guid,
                })
                .collect(),
            walls: zone.walls.into_iter().map(WallPart::from).collect(),
            curtain_wall_segments: zone
                .curtain_wall_segments
                .into_iter()
                .map(WallPart::from)
                .collect(),
            beams: zone
                .beams
                .into_iter()
                .map(|b| BeamPart {
                    beam: b.beam,
                    begin: b.begin,
                    end: b.end,
                })
                .collect(),
            niches: zone
                .niches
                .into_iter()
                .map(|n| Niche {
                    outline: points(n.outline),
                    height: n.height,
                })
                .collect(),
        }
    }
}

#[cfg(archicad_native)]
impl From<ffi::ArcRelConnections> for Connections {
    fn from(found: ffi::ArcRelConnections) -> Self {
        let list = |list: Vec<ffi::ArcRelConnection>| {
            list.into_iter()
                .map(|c| Connection {
                    element: c.element,
                    with_start: c.with_start,
                })
                .collect()
        };
        Connections {
            at_start: list(found.at_start),
            at_end: list(found.at_end),
            on_their_reference_line: list(found.on_their_reference_line),
            on_this_reference_line: list(found.on_this_reference_line),
            crossing: list(found.crossing),
            outline: points(found.outline),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_null_guid() {
        assert!(matches!(zone(Guid::NULL), Err(Error::Other(_))));
        assert!(matches!(wall(Guid::NULL), Err(Error::Other(_))));
    }
}

//! What zones contain, what walls and beams are connected to, and the zones of openings.

use archicad::relations::{self, Connection};
use archicad::{Error, Guid, Result, create, element, undoable};

use super::rectangle;
use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("relations: a room with a door", || room(spot));
    let spot = t.spot();
    t.test("relations: beams and roofs", || beams_and_roofs(spot));
}

fn connected(list: &[Connection], to: Guid, with_start: bool) -> bool {
    list.iter()
        .any(|c| c.element == to && c.with_start == with_start)
}

fn room((x, y): (f64, f64)) -> Result<()> {
    let corners = rectangle(x, y, 5.0, 4.0);
    let mut walls = Vec::new();
    let (mut zone, mut door) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest room walls", {
        for (i, &from) in corners.iter().enumerate() {
            walls.push(create!(Wall {
                from: from,
                to: corners[(i + 1) % corners.len()],
                height: 3.0
            })?);
        }
    })?;
    undoable!("Selftest room", {
        zone = create!(Zone {
            at: (x + 2.5, y + 2.0),
            name: "Relations",
            number: "9"
        })?;
        door = create!(Door {
            wall: walls[0],
            position: 2.5,
            width: 1.0,
            height: 2.1
        })?;
    })?;

    let found = relations::zone(zone)?;
    for &wall in &walls {
        ensure!(
            found
                .walls
                .iter()
                .any(|p| p.wall == wall && p.end > p.begin),
            "a wall is not along the zone: {found:?}"
        );
    }
    let type_id = element::info(walls[0])?.type_id;
    ensure!(
        found
            .elements
            .iter()
            .any(|e| e.guid == walls[0] && e.type_id == type_id),
        "the wall is not an element of the zone: {found:?}"
    );

    let first = relations::wall(walls[0])?;
    ensure!(
        connected(&first.at_end, walls[1], true),
        "the next wall is not at the end: {first:?}"
    );
    ensure!(
        connected(&first.at_start, walls[3], false),
        "the last wall is not at the start: {first:?}"
    );
    ensure!(first.outline.len() >= 4, "outline: {first:?}");

    let sides = relations::opening(door)?;
    ensure!(
        sides.from == Some(zone) || sides.to == Some(zone),
        "the door does not lead to the zone: {sides:?}"
    );

    ensure!(
        relations::zone(walls[0]).is_err(),
        "a wall taken for a zone"
    );
    ensure!(relations::wall(zone).is_err(), "a zone taken for a wall");
    ensure!(
        relations::beam(walls[0]).is_err(),
        "a wall taken for a beam"
    );
    ensure!(
        relations::opening(walls[0]).is_err(),
        "a wall taken for an opening"
    );
    ensure!(
        relations::roof_zones(walls[0]).is_err(),
        "a wall taken for a roof"
    );
    let nothing = Guid { bytes: [7; 16] };
    ensure!(
        matches!(
            relations::wall(nothing),
            Err(Error::Api(_) | Error::Other(_))
        ),
        "an element that does not exist was accepted"
    );
    Ok(())
}

fn beams_and_roofs((x, y): (f64, f64)) -> Result<()> {
    let (mut first, mut second, mut roof) = (Guid::NULL, Guid::NULL, Guid::NULL);
    undoable!("Selftest beams", {
        first = create!(Beam {
            from: (x, y),
            to: (x + 4.0, y),
            level: 3.0
        })?;
        second = create!(Beam {
            from: (x + 4.0, y),
            to: (x + 4.0, y + 3.0),
            level: 3.0
        })?;
        roof = create!(Roof {
            outline: rectangle(x + 7.0, y, 4.0, 4.0),
            slope: 0.6,
            level: 3.0
        })?;
    })?;
    let found = relations::beam(first)?;
    ensure!(
        connected(&found.at_end, second, true),
        "the second beam is not at the end: {found:?}"
    );
    let zones = relations::roof_zones(roof)?;
    ensure!(zones.is_empty(), "zones under a lone roof: {zones:?}");
    Ok(())
}

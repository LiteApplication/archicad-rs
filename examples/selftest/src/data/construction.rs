//! Layers, structures and reference positions, curved and polygonal walls, roofs, changes to
//! columns, beams and zones, and section, elevation and detail markers.

use archicad::element::{
    self, Anchor, BeamChange, ColumnChange, ConstructionChange, RoofChange, SlabPlane, Structure,
    WallReferenceLine, ZoneChange, details,
};
use archicad::{Error, Guid, Result, callbacks, create, project, undoable};

use super::{close, rectangle};
use crate::harness::{Tester, ensure};

// `AttrTypeID` values from `api::enums`.
const COMPOSITES: i32 = 4;
const ZONE_CATEGORIES: i32 = 7;
const PROFILES: i32 = 8;
const BUILDING_MATERIALS: i32 = 12;

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("construction: walls", || walls(spot));
    let spot = t.spot();
    t.test("construction: polygonal wall", || polygon_wall(spot));
    let spot = t.spot();
    t.test("construction: columns and beams", || {
        columns_and_beams(spot)
    });
    let spot = t.spot();
    t.test("construction: slabs and roofs", || slabs_and_roofs(spot));
    let spot = t.spot();
    t.test("construction: zone changes", || zones(spot));
    let spot = t.spot();
    t.test("construction: section, elevation and detail", || {
        markers(spot)
    });
}

fn building_material() -> Result<Structure> {
    let first = callbacks::attributes(BUILDING_MATERIALS)?
        .first()
        .map(|a| Structure::BuildingMaterial(a.index));
    first.ok_or_else(|| Error::Other("the project has no building material".into()))
}

/// A composite that can be used where `flag` says (`APICWall_For...`).
fn composite(flag: i16) -> Result<Option<Structure>> {
    Ok(callbacks::attributes(COMPOSITES)?
        .iter()
        .find(|a| a.flags & flag != 0)
        .map(|a| Structure::Composite(a.index)))
}

fn layer() -> Result<i32> {
    Ok(project::ensure_layer("archicad-rs selftest")?.index)
}

fn walls((x, y): (f64, f64)) -> Result<()> {
    let layer = layer()?;
    let material = building_material()?;
    let mut wall = Guid::NULL;
    undoable!("Selftest curved wall", {
        wall = create!(Wall {
            from: (x, y),
            to: (x + 4.0, y),
            height: 2.5,
            thickness: 0.2,
            arc_angle: 1.0,
            layer: layer,
            structure: material,
            reference_line: WallReferenceLine::Center
        })?;
    })?;
    let read = details(wall)?;
    ensure!(
        read.layer == layer
            && read.structure == Some(material)
            && read.wall_line == Some(WallReferenceLine::Center)
            && read.arc_angle.is_some_and(|a| close(a, 1.0))
            && read.thickness.is_some_and(|v| close(v, 0.2)),
        "{read:?}"
    );

    if let Some(skins) = composite(1)? {
        undoable!("Selftest composite wall", {
            ConstructionChange {
                structure: Some(skins),
                wall_line: Some(WallReferenceLine::CoreOutside),
                ..Default::default()
            }
            .apply(wall)?;
        })?;
        let read = details(wall)?;
        ensure!(
            read.structure == Some(skins) && read.wall_line == Some(WallReferenceLine::CoreOutside),
            "{read:?}"
        );
    }

    // Not every profile is for walls: one that is must be taken over.
    let profiles = callbacks::attributes(PROFILES)?;
    for profile in &profiles {
        let wanted = Structure::Profile(profile.index);
        let outcome = undoable!("Selftest profiled wall", {
            ConstructionChange {
                structure: Some(wanted),
                ..Default::default()
            }
            .apply(wall)?;
        });
        if outcome.is_ok() {
            let read = details(wall)?;
            ensure!(read.structure == Some(wanted), "{read:?}");
            break;
        }
    }

    let refused = undoable!("Selftest missing layer", {
        ConstructionChange {
            layer: Some(30_000),
            ..Default::default()
        }
        .apply(wall)?;
    });
    ensure!(refused.is_err(), "a layer that does not exist was taken");
    undoable!("Selftest delete", { archicad::delete(&[wall])? })?;
    Ok(())
}

fn polygon_wall((x, y): (f64, f64)) -> Result<()> {
    let material = building_material()?;
    let Structure::BuildingMaterial(index) = material else {
        return Ok(());
    };
    let mut wall = Guid::NULL;
    undoable!("Selftest polygonal wall", {
        wall = create!(PolygonWall {
            outline: [
                (x, y),
                (x + 4.0, y),
                (x + 4.0, y + 1.0),
                (x + 2.0, y + 2.0),
                (x, y + 1.0)
            ],
            height: 2.0,
            building_material: index
        })?;
    })?;
    let read = details(wall)?;
    ensure!(
        read.polygonal && read.structure == Some(material),
        "{read:?}"
    );
    undoable!("Selftest delete", { archicad::delete(&[wall])? })?;
    Ok(())
}

fn columns_and_beams((x, y): (f64, f64)) -> Result<()> {
    let layer = layer()?;
    let material = building_material()?;
    let (mut column, mut beam) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest column and beam", {
        column = create!(Column {
            at: (x, y),
            height: 2.5,
            width: 0.4,
            depth: 0.4,
            layer: layer,
            structure: material,
            anchor: Anchor::BottomLeft
        })?;
        beam = create!(Beam {
            from: (x + 2.0, y),
            to: (x + 6.0, y),
            level: 2.5,
            width: 0.3,
            height: 0.3,
            layer: layer,
            structure: material,
            anchor: Anchor::Top
        })?;
    })?;
    let read = details(column)?;
    ensure!(
        read.layer == layer
            && read.structure == Some(material)
            && read.anchor == Some(Anchor::BottomLeft)
            && read.width.is_some_and(|v| close(v, 0.4)),
        "{read:?}"
    );
    let read = details(beam)?;
    ensure!(
        read.layer == layer
            && read.anchor == Some(Anchor::Top)
            && read.depth.is_some_and(|v| close(v, 0.3)),
        "{read:?}"
    );

    undoable!("Selftest change column and beam", {
        ColumnChange {
            height: Some(3.0),
            base_offset: Some(0.2),
            width: Some(0.5),
            depth: Some(0.5),
            ..Default::default()
        }
        .apply(column)?;
        BeamChange {
            level: Some(3.0),
            width: Some(0.2),
            height: Some(0.2),
        }
        .apply(beam)?;
        ConstructionChange {
            anchor: Some(Anchor::Center),
            ..Default::default()
        }
        .apply(column)?;
    })?;
    let read = details(column)?;
    ensure!(
        read.anchor == Some(Anchor::Center)
            && read.height.is_some_and(|v| close(v, 3.0))
            && read.base_offset.is_some_and(|v| close(v, 0.2))
            && read.width.is_some_and(|v| close(v, 0.5)),
        "{read:?}"
    );
    let read = details(beam)?;
    ensure!(
        read.level.is_some_and(|v| close(v, 3.0))
            && read.width.is_some_and(|v| close(v, 0.2))
            && read.depth.is_some_and(|v| close(v, 0.2)),
        "{read:?}"
    );
    undoable!("Selftest delete", { archicad::delete(&[column, beam])? })?;
    Ok(())
}

fn slabs_and_roofs((x, y): (f64, f64)) -> Result<()> {
    let layer = layer()?;
    let material = building_material()?;
    let (mut slab, mut shed, mut roof) = (Guid::NULL, Guid::NULL, Guid::NULL);
    undoable!("Selftest slab and roofs", {
        slab = create!(Slab {
            outline: rectangle(x, y, 3.0, 3.0),
            level: 0.5,
            layer: layer,
            structure: material,
            reference_plane: SlabPlane::Bottom
        })?;
        shed = create!(PlaneRoof {
            outline: rectangle(x + 4.0, y, 3.0, 3.0),
            pivot_from: (x + 4.0, y),
            pivot_to: (x + 7.0, y),
            slope: 0.3,
            level: 3.0,
            layer: layer,
            structure: material
        })?;
        roof = create!(Roof {
            outline: rectangle(x + 8.0, y, 3.0, 3.0),
            slope: 0.5,
            level: 3.0,
            structure: material
        })?;
    })?;
    let read = details(slab)?;
    ensure!(
        read.layer == layer && read.slab_plane == Some(SlabPlane::Bottom),
        "{read:?}"
    );
    let read = details(shed)?;
    ensure!(
        read.single_plane && read.slope.is_some_and(|v| close(v, 0.3)),
        "{read:?}"
    );

    if let Some(skins) = composite(2)? {
        undoable!("Selftest composite slab", {
            ConstructionChange {
                structure: Some(skins),
                slab_plane: Some(SlabPlane::CoreTop),
                ..Default::default()
            }
            .apply(slab)?;
        })?;
        let read = details(slab)?;
        ensure!(
            read.structure == Some(skins) && read.slab_plane == Some(SlabPlane::CoreTop),
            "{read:?}"
        );
    }

    undoable!("Selftest change roofs", {
        RoofChange {
            slope: Some(0.4),
            level: Some(3.5),
            thickness: Some(0.25),
            ..Default::default()
        }
        .apply(shed)?;
        RoofChange {
            slope: Some(0.6),
            overhang: Some(0.4),
            ..Default::default()
        }
        .apply(roof)?;
    })?;
    let read = details(shed)?;
    ensure!(
        read.slope.is_some_and(|v| close(v, 0.4))
            && read.level.is_some_and(|v| close(v, 3.5))
            && read.thickness.is_some_and(|v| close(v, 0.25)),
        "{read:?}"
    );
    let read = details(roof)?;
    ensure!(
        !read.single_plane
            && read.slope.is_some_and(|v| close(v, 0.6))
            && read.overhang.is_some_and(|v| close(v, 0.4)),
        "{read:?}"
    );
    undoable!("Selftest delete", {
        archicad::delete(&[slab, shed, roof])?
    })?;
    Ok(())
}

fn zones((x, y): (f64, f64)) -> Result<()> {
    let mut zone = Guid::NULL;
    undoable!("Selftest zone", {
        zone = create!(Zone {
            at: (x + 1.0, y + 1.0),
            outline: rectangle(x, y, 3.0, 3.0)
        })?;
    })?;
    let category = callbacks::attributes(ZONE_CATEGORIES)?
        .last()
        .map(|a| a.index);
    undoable!("Selftest change zone", {
        ZoneChange {
            name: Some("Selftest room"),
            number: Some("S-1"),
            height: Some(2.4),
            base_offset: Some(0.1),
            stamp_at: Some((x + 2.0, y + 2.0)),
            category,
        }
        .apply(zone)?;
    })?;
    let read = details(zone)?;
    ensure!(
        read.name == "Selftest room"
            && read.number == "S-1"
            && read.height.is_some_and(|v| close(v, 2.4))
            && read.base_offset.is_some_and(|v| close(v, 0.1)),
        "{read:?}"
    );
    let wrong = undoable!("Selftest wrong change", {
        ColumnChange {
            height: Some(2.0),
            ..Default::default()
        }
        .apply(zone)?;
    });
    ensure!(wrong.is_err(), "a zone was changed as a column");
    undoable!("Selftest delete", { archicad::delete(&[zone])? })?;
    Ok(())
}

fn markers((x, y): (f64, f64)) -> Result<()> {
    let (mut section, mut elevation, mut detail) = (Guid::NULL, Guid::NULL, Guid::NULL);
    undoable!("Selftest markers", {
        section = create!(Section {
            from: (x, y),
            to: (x + 5.0, y),
            depth: 3.0,
            name: "Selftest section",
            id: "S-9"
        })?;
        elevation = create!(Elevation {
            from: (x, y + 5.0),
            to: (x + 5.0, y + 5.0),
            name: "Selftest elevation",
            id: "E-9"
        })?;
        detail = create!(Detail {
            outline: rectangle(x + 6.0, y, 2.0, 2.0),
            name: "Selftest detail",
            id: "D-9"
        })?;
    })?;
    for (guid, name, id) in [
        (section, "Selftest section", "S-9"),
        (elevation, "Selftest elevation", "E-9"),
        (detail, "Selftest detail", "D-9"),
    ] {
        ensure!(element::info(guid).is_ok(), "{name} is not there");
        let read = details(guid)?;
        ensure!(read.name == name && read.number == id, "{read:?}");
    }
    undoable!("Selftest delete", {
        archicad::delete(&[section, elevation, detail])?
    })?;
    Ok(())
}

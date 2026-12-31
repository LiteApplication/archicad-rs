//! Every type of element that can be created.
use std::f64::consts::{FRAC_PI_2, PI};

use archicad::element::{self, Geometry};
use archicad::{
    CurtainPanel, CurvedEdge, RailingPattern, Result, StairTurn, Winder, WinderMethod, composite,
    create, curtain_wall_panel_types, elements, organize, project, undoable,
};

use super::{exists, make, near, near2, rectangle, same_curves, same_points};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    structure(t);
    openings(t);
    zones_and_drawing(t);
    shells(t);
    curtain_walls(t);
    stairs(t);
    railings(t);
    annotations(t);
    composites(t);
}

fn structure(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create wall, column, beam", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 5.0, y),
                height: 2.7
            })
        })?;
        let info = exists(wall)?;
        ensure!(info.story == project::current_story()?.index);
        let Geometry::Wall {
            from, to, height, ..
        } = info.geometry
        else {
            ensure!(false, "a wall does not read back as a wall");
            return Ok(());
        };
        ensure!(near2(from, (x, y)) && near2(to, (x + 5.0, y)));
        ensure!(near(height, 2.7), "wall height is {height}");

        let column = make(|| {
            create!(Column {
                at: (x + 7.0, y),
                height: 3.2,
                angle: 0.5
            })
        })?;
        let Geometry::Column {
            at, angle, height, ..
        } = exists(column)?.geometry
        else {
            ensure!(false, "a column does not read back as a column");
            return Ok(());
        };
        ensure!(near2(at, (x + 7.0, y)) && near(angle, 0.5) && near(height, 3.2));

        let beam = make(|| {
            create!(Beam {
                from: (x, y + 3.0),
                to: (x + 5.0, y + 3.0),
                level: 3.0
            })
        })?;
        exists(beam)?;
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("create slab with a hole and an arc", || {
        let outline = rectangle((x, y), 6.0, 4.0);
        let hole = rectangle((x + 1.0, y + 1.0), 1.0, 2.0);
        let curves = [CurvedEdge::new(1, 1.0)];
        let slab = make(|| {
            create!(Slab {
                outline: outline.clone(),
                holes: [hole.clone()],
                curves: curves,
                thickness: 0.25,
                level: 0.5
            })
        })?;
        exists(slab)?;
        let shape = element::outline(slab)?;
        ensure!(
            same_points(&shape.outline, &outline),
            "slab outline: {shape:?}"
        );
        ensure!(shape.holes.len() == 1 && same_points(&shape.holes[0], &hole));
        ensure!(
            same_curves(&shape.curves, &curves),
            "slab arcs: {:?}",
            shape.curves
        );
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("create roof", || {
        let outline = rectangle((x, y), 6.0, 6.0);
        let roof = make(|| {
            create!(Roof {
                outline: outline.clone(),
                slope: 0.6,
                overhang: 0.4,
                level: 3.0
            })
        })?;
        exists(roof)?;
        let shape = element::outline(roof)?;
        ensure!(
            same_points(&shape.outline, &outline),
            "roof outline: {shape:?}"
        );
        Ok(())
    });
    t.look(&format!(
        "roof at ({x}, {y}): four planes sloping up from every side, eaves reaching out"
    ));

    let (x, y) = t.spot();
    t.test("create mesh with a hole", || {
        let outline = [
            (x, y, 0.0),
            (x + 8.0, y, 1.0),
            (x + 8.0, y + 6.0, 2.0),
            (x, y + 6.0, 0.5),
        ];
        let hole = vec![
            (x + 2.0, y + 2.0, 1.0),
            (x + 3.0, y + 2.0, 1.0),
            (x + 3.0, y + 3.0, 1.0),
        ];
        let mesh = make(|| {
            create!(Mesh {
                outline: outline,
                holes: [hole.clone()]
            })
        })?;
        exists(mesh)?;
        let shape = element::mesh_shape(mesh)?;
        ensure!(same_heights(&shape.outline, &outline), "mesh: {shape:?}");
        ensure!(shape.holes.len() == 1 && same_heights(&shape.holes[0], &hole));
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("create object", || {
        let object = make(|| {
            create!(Object {
                at: (x + 2.0, y + 2.0),
                angle: 0.3,
                width: 1.2,
                depth: 0.8,
                level: 0.4
            })
        })?;
        let Geometry::Object {
            name,
            at,
            angle,
            width,
            depth,
            level,
        } = exists(object)?.geometry
        else {
            ensure!(false, "an object does not read back as an object");
            return Ok(());
        };
        ensure!(near2(at, (x + 2.0, y + 2.0)) && near(angle, 0.3) && near(level, 0.4));
        ensure!(
            near(width, 1.2) && near(depth, 0.8),
            "size {width} x {depth}"
        );
        ensure!(!name.is_empty(), "the object has no library part name");
        let named = make(|| {
            create!(Object {
                name: name.as_str(),
                at: (x + 6.0, y + 2.0)
            })
        })?;
        let same = matches!(
            exists(named)?.geometry,
            Geometry::Object { name: ref other, .. } if *other == name
        );
        ensure!(same, "placing by the name \"{name}\" gave another part");
        Ok(())
    });
}

pub(super) fn same_heights(a: &[(f64, f64, f64)], b: &[(f64, f64, f64)]) -> bool {
    a.len() == b.len()
        && a.iter().all(|p| {
            b.iter()
                .any(|q| near(p.0, q.0) && near(p.1, q.1) && near(p.2, q.2))
        })
}

fn openings(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create window and door", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 8.0, y),
                height: 3.0
            })
        })?;
        let door = make(|| {
            create!(Door {
                wall: wall,
                position: 1.5,
                width: 1.0,
                height: 2.1
            })
        })?;
        let window = make(|| {
            create!(Window {
                wall: wall,
                position: 5.0,
                width: 1.6,
                height: 1.2,
                sill: 0.9
            })
        })?;
        ensure!(exists(door)?.type_id != exists(window)?.type_id);
        Ok(())
    });
    t.look(&format!(
        "wall at ({x}, {y}): a 1.0 m door at 1.5 m and a 1.6 m window with sill 0.9 m at 5 m"
    ));

    let (x, y) = t.spot();
    t.test("create skylight", || {
        let roof = make(|| {
            create!(Roof {
                outline: rectangle((x, y), 6.0, 6.0),
                slope: 0.6,
                level: 3.0
            })
        })?;
        let height = project::current_story()?.level + 3.0 + 1.5 * 0.6f64.tan();
        let skylight = make(|| {
            create!(Skylight {
                roof: roof,
                at: (x + 3.0, y + 1.5),
                level: height
            })
        })?;
        exists(skylight)?;
        Ok(())
    });
    t.look(&format!(
        "roof at ({x}, {y}): a skylight in its lower plane"
    ));
}

fn zones_and_drawing(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create zone from walls", || {
        let corners = rectangle((x, y), 5.0, 4.0);
        undoable!("Self test room", {
            for (i, &from) in corners.iter().enumerate() {
                let to = corners[(i + 1) % corners.len()];
                create!(Wall {
                    from: from,
                    to: to,
                    height: 3.0
                })?;
            }
        })?;
        let zone = make(|| {
            create!(Zone {
                at: (x + 2.5, y + 2.0),
                name: "Self test",
                number: "7"
            })
        })?;
        exists(zone)?;
        let shape = element::outline(zone)?;
        let inside = |p: &(f64, f64)| {
            (x - 1.0..=x + 6.0).contains(&p.0) && (y - 1.0..=y + 5.0).contains(&p.1)
        };
        ensure!(
            shape.outline.len() >= 4 && shape.outline.iter().all(inside),
            "zone outline: {shape:?}"
        );
        Ok(())
    });
    t.look(&format!(
        "room at ({x}, {y}): a zone stamp reading Self test, number 7"
    ));

    let (x, y) = t.spot();
    t.test("create zone by outline", || {
        let outline = rectangle((x, y), 4.0, 3.0);
        let hole = rectangle((x + 1.0, y + 1.0), 1.0, 1.0);
        let zone = make(|| {
            create!(Zone {
                at: (x + 3.0, y + 1.5),
                outline: outline.clone(),
                holes: [hole.clone()],
                height: 2.8
            })
        })?;
        exists(zone)?;
        let shape = element::outline(zone)?;
        ensure!(
            same_points(&shape.outline, &outline),
            "zone outline: {shape:?}"
        );
        ensure!(shape.holes.len() == 1 && same_points(&shape.holes[0], &hole));
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("create 2D elements", || {
        let line = make(|| {
            create!(Line {
                from: (x, y),
                to: (x + 2.0, y)
            })
        })?;
        let points = [(x, y + 1.0), (x + 1.0, y + 2.0), (x + 2.0, y + 1.0)];
        let curves = [CurvedEdge::new(1, -PI / 3.0)];
        let polyline = make(|| {
            create!(Polyline {
                points: points,
                curves: curves
            })
        })?;
        let circle = make(|| {
            create!(Circle {
                center: (x + 4.0, y + 1.0),
                radius: 1.0
            })
        })?;
        let arc = make(|| {
            create!(Arc {
                center: (x + 7.0, y),
                radius: 1.0,
                end: PI
            })
        })?;
        let outline = rectangle((x + 9.0, y), 2.0, 2.0);
        let hole = rectangle((x + 9.5, y + 0.5), 1.0, 1.0);
        let fill = make(|| {
            create!(Fill {
                outline: outline.clone(),
                holes: [hole.clone()]
            })
        })?;
        let text = make(|| {
            create!(Text {
                at: (x, y + 5.0),
                content: "Self test\nsecond line",
                size: 4.0,
                angle: 0.2
            })
        })?;
        for guid in [line, polyline, circle, arc, fill, text] {
            exists(guid)?;
        }
        let shape = element::outline(polyline)?;
        ensure!(same_points(&shape.outline, &points), "polyline: {shape:?}");
        ensure!(same_curves(&shape.curves, &curves));
        let shape = element::outline(fill)?;
        ensure!(same_points(&shape.outline, &outline), "fill: {shape:?}");
        ensure!(shape.holes.len() == 1 && same_points(&shape.holes[0], &hole));
        Ok(())
    });
    t.look(&format!(
        "2D at ({x}, {y}): line, bent polyline, circle, half circle, fill with a hole, and two \
         lines of slightly turned text above"
    ));
}

fn shells(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create extruded shell", || {
        let profile = [(-2.0, 0.0), (2.0, 0.0)];
        let curves = [CurvedEdge::new(0, -PI)];
        let shell = make(|| {
            create!(Shell {
                profile: profile,
                curves: curves,
                from: (x + 2.0, y + 4.0),
                to: (x + 8.0, y + 4.0),
                level: 1.0,
                thickness: 0.2
            })
        })?;
        exists(shell)?;
        let shape = element::shell_shape(shell)?;
        ensure!(same_points(&shape.profile, &profile), "profile: {shape:?}");
        ensure!(same_curves(&shape.curves, &curves));
        Ok(())
    });
    t.look(&format!("near ({x}, {y}): a barrel vault, curving upwards"));

    let (x, y) = t.spot();
    t.test("create revolved shell", || {
        let profile = [(4.0, 0.0), (0.0, 4.0)];
        let curves = [CurvedEdge::new(0, FRAC_PI_2)];
        let shell = make(|| {
            create!(RevolvedShell {
                profile: profile,
                curves: curves,
                center: (x + 5.0, y + 5.0),
                sweep: 1.5 * PI,
                level: 1.0
            })
        })?;
        exists(shell)?;
        let shape = element::shell_shape(shell)?;
        ensure!(same_points(&shape.profile, &profile), "profile: {shape:?}");
        ensure!(same_curves(&shape.curves, &curves));
        Ok(())
    });
    t.look(&format!(
        "near ({x}, {y}): three quarters of a dome, bulging outwards"
    ));

    let (x, y) = t.spot();
    t.test("create ruled shell", || {
        let profile = [(-2.0, 0.0), (2.0, 0.0)];
        let end_profile = [(-2.0, 0.0), (2.0, 1.5)];
        let shell = make(|| {
            create!(RuledShell {
                profile: profile,
                end_profile: end_profile,
                from: (x + 2.0, y + 4.0),
                to: (x + 8.0, y + 4.0),
                level: 2.0
            })
        })?;
        exists(shell)?;
        let shape = element::shell_shape(shell)?;
        ensure!(same_points(&shape.profile, &profile), "profile: {shape:?}");
        ensure!(same_points(&shape.end_profile, &end_profile));
        Ok(())
    });
    t.look(&format!(
        "near ({x}, {y}): a twisted canopy, flat at one end and tilted at the other"
    ));
}

fn curtain_walls(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create curtain wall with panels", || {
        let types = curtain_wall_panel_types()?;
        let Some(panel) = types.first() else {
            ensure!(false, "the Curtain Wall tool has no panel types");
            return Ok(());
        };
        let wall = make(|| {
            create!(CurtainWall {
                points: [(x, y), (x + 6.0, y), (x + 6.0, y + 4.0)],
                height: 4.0,
                column_widths: [1.5],
                row_heights: [2.2, 0.8],
                panels: [
                    vec![panel.as_str().into(), CurtainPanel::Empty],
                    vec![CurtainPanel::Empty, panel.as_str().into()]
                ]
            })
        })?;
        let type_id = exists(wall)?.type_id;
        let curved = make(|| {
            create!(CurtainWall {
                points: [(x, y + 10.0), (x + 6.0, y + 10.0)],
                curves: [CurvedEdge::new(0, 1.0)],
                height: 3.0,
                level: 0.5,
                flipped: true
            })
        })?;
        exists(curved)?;
        let before = elements(type_id)?.len();
        let missing = make(|| {
            create!(CurtainWall {
                points: [(x, y + 14.0), (x + 3.0, y + 14.0)],
                panels: [vec![CurtainPanel::LibraryPart("no such part 4711".into())]]
            })
        });
        ensure!(missing.is_err(), "an unknown library part was accepted");
        ensure!(elements(type_id)?.len() == before);
        Ok(())
    });
    t.look(&format!(
        "curtain walls at ({x}, {y}): the L-shaped one has a checkerboard of panels and holes in \
         1.5 m columns, rows of 2.2 and 0.8 m; the one 10 m up the plan is curved and raised"
    ));
}

/// A stair along `points`, offsets from the spot, with the tool's height.
fn stair(
    (x, y): (f64, f64),
    points: &[(f64, f64)],
    turns: &[StairTurn],
    landings: &[usize],
) -> Result<()> {
    let baseline: Vec<_> = points.iter().map(|p| (x + p.0, y + p.1)).collect();
    let guid = make(|| {
        create!(Stair {
            baseline: baseline,
            turns: turns,
            landings: landings,
            width: 1.0
        })
    })?;
    exists(guid)?;
    Ok(())
}

fn stairs(t: &mut Tester) {
    let spot = t.spot();
    let (x, y) = spot;
    t.test("create straight stair", || {
        let guid = make(|| {
            create!(Stair {
                baseline: [(x, y), (x + 6.0, y)],
                height: 3.0,
                width: 1.2,
                tread_depth: 0.28
            })
        })?;
        let type_id = exists(guid)?.type_id;
        // Archicad may refuse a step count, and then has to add nothing.
        let before = elements(type_id)?.len();
        let counted = make(|| {
            create!(Stair {
                baseline: [(x, y + 4.0), (x + 6.0, y + 4.0)],
                height: 3.0,
                step_count: 18u32,
                level: 0.2
            })
        });
        let added = usize::from(counted.is_ok());
        ensure!(elements(type_id)?.len() == before + added);
        Ok(())
    });
    t.look(&format!(
        "stairs at ({x}, {y}): 3 m high, 1.2 m wide; a second one 4 m up the plan has 18 risers, \
         unless Archicad refused that"
    ));

    let corner = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0)];
    let winders = |method| {
        StairTurn::Winders(Winder {
            method,
            steps: Some((2, 2)),
        })
    };
    let turns = [
        ("landing", StairTurn::Landing),
        ("winder", StairTurn::Winder),
        ("divided landing", StairTurn::DividedLanding),
        (
            "divided landing of 2 steps",
            StairTurn::DividedLandingSteps(2),
        ),
        ("single point winders", winders(WinderMethod::SinglePoint)),
        ("two point winders", winders(WinderMethod::TwoPoints)),
        (
            "walking line winders",
            winders(WinderMethod::AuxiliaryWalkingLine),
        ),
        (
            "principal line winders",
            winders(WinderMethod::PrincipalLines),
        ),
    ];
    for (name, turn) in turns {
        let spot = t.spot();
        t.test(&format!("create stair with {name}"), || {
            stair(spot, &corner, &[turn], &[])
        });
        t.look(&format!(
            "stair at ({}, {}): an L turning with a {name}",
            spot.0, spot.1
        ));
    }

    let spot = t.spot();
    t.test("create U-shaped stair with a turn per corner", || {
        stair(
            spot,
            // The middle edge has to hold both turns of the 1 m wide flight.
            &[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)],
            &[StairTurn::DividedLandingSteps(2), StairTurn::Winder],
            &[],
        )
    });
    t.look(&format!(
        "stair at ({}, {}): U-shaped, a divided landing at the first corner and winders at the second",
        spot.0, spot.1
    ));

    let spot = t.spot();
    t.test("create stair with a flat edge", || {
        stair(
            spot,
            &[(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)],
            &[],
            &[1],
        )
    });
    t.look(&format!(
        "stair at ({}, {}): the short middle edge of the U is a flat landing",
        spot.0, spot.1
    ));
}

fn railings(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create railings", || {
        let full = make(|| {
            create!(Railing {
                points: [(x, y), (x + 6.0, y), (x + 6.0, y + 3.0)],
                height: 1.1,
                toprail: true,
                handrail: true,
                handrail_height: 0.9,
                rails: true,
                rail_height: 0.5,
                posts: true,
                post_offset: 0.1,
                pattern: RailingPattern::AtMost(1.5),
                inner_posts: 1u8
            })
        })?;
        let bare = make(|| {
            create!(Railing {
                points: [(x, y + 6.0), (x + 6.0, y + 6.0)],
                toprail: true,
                handrail: false,
                rails: false,
                posts: false,
                pattern: RailingPattern::Divisions(3),
                inner_posts: 2u8,
                inner_post_gap: 0.2
            })
        })?;
        let curved = make(|| {
            create!(Railing {
                points: [(x, y + 10.0), (x + 6.0, y + 10.0)],
                curves: [CurvedEdge::new(0, 1.0)],
                level: 0.5,
                pattern: RailingPattern::Length(1.0)
            })
        })?;
        for guid in [full, bare, curved] {
            exists(guid)?;
        }
        Ok(())
    });
    t.look(&format!(
        "railings at ({x}, {y}): the L has top rail, handrail at 0.9 m, a rail and posts set in \
         0.1 m; 6 m up, only a top rail and 3 pairs of inner posts; 10 m up, a raised curved one \
         repeating every metre"
    ));
}

fn annotations(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create labels and dimensions", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 5.0, y)
            })
        })?;
        let slab = make(|| {
            create!(Slab {
                outline: rectangle((x + 7.0, y), 2.0, 2.0)
            })
        })?;
        let attached = make(|| {
            create!(Label {
                at: (x + 2.5, y),
                parent: wall
            })
        })?;
        let free = make(|| {
            create!(Label {
                at: (x + 2.0, y + 4.0),
                elbow: (x + 3.0, y + 5.0),
                end: (x + 4.0, y + 5.0)
            })
        })?;
        let linear = make(|| {
            create!(LinearDimension {
                points: [(x, y), (x + 2.0, y), (x + 5.0, y)],
                through: (x, y - 2.0)
            })
        })?;
        let thickness = make(|| {
            create!(WallThicknessDimension {
                wall: wall,
                through: (x + 1.0, y)
            })
        })?;
        let between = make(|| {
            create!(ElementDimension {
                points: [(wall, (x, y)), (wall, (x + 5.0, y)), (slab, (x + 7.0, y))],
                through: (x, y - 3.0)
            })
        })?;
        for guid in [attached, free, linear, thickness, between] {
            exists(guid)?;
        }
        Ok(())
    });
    t.look(&format!(
        "at ({x}, {y}): a label on the wall and a free one above; dimensions 2 + 3 m below it, the \
         wall's thickness across it, and 5 + 2 m from the wall to the slab"
    ));
}

fn composites(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("composite: group and tags", || {
        let first = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 3.0, y)
            })
        })?;
        let second = make(|| create!(Column { at: (x + 4.0, y) }))?;
        ensure!(composite::tag(first)?.is_none(), "a new element has a tag");
        undoable!("Self test composite", {
            composite::group(&[first, second])?;
            composite::set_tag(first, "selftest:a")?;
            composite::set_tag(second, "selftest:b")?;
        })?;
        ensure!(composite::tag(first)?.as_deref() == Some("selftest:a"));
        ensure!(composite::tag(second)?.as_deref() == Some("selftest:b"));
        undoable!("Self test tag", {
            composite::set_tag(first, "replaced, longer than before: é")?;
        })?;
        ensure!(composite::tag(first)?.as_deref() == Some("replaced, longer than before: é"));
        let members = organize::group_members(first)?;
        ensure!(
            members.contains(&first) && members.contains(&second),
            "group members: {members:?}"
        );
        if !organize::groups_suspended()? {
            undoable!("Self test move group", {
                element::move_by(&[first], 0.0, 2.0)?;
            })?;
            let geometry = element::info(second)?.geometry;
            ensure!(
                matches!(geometry, Geometry::Column { at, .. } if near2(at, (x + 4.0, y + 2.0))),
                "the group did not move together: {geometry:?}"
            );
        }
        Ok(())
    });
}

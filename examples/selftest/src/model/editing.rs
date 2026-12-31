//! Changing elements that exist, verified by reading them back.
use std::f64::consts::{FRAC_PI_2, PI};

use archicad::element::{
    self, Geometry, ObjectChange, OpeningChange, Outline, Resize, SlabChange, WallChange,
};
use archicad::{CurvedEdge, Error, Guid, Result, create, undoable};

use super::creation::same_heights;
use super::readback::with_other_story;
use super::{exists, make, near, near2, rectangle, same_curves, same_points};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    transforms(t);
    changes(t);
    stories(t);
    outlines(t);
    shell_shapes(t);
}

/// Runs a model change in its own undo step.
fn edit(body: impl FnOnce() -> Result<()>) -> Result<()> {
    undoable("Self test edit", body)
}

/// Checks the corners of a slab, fill, zone, polyline or roof.
fn at(guid: Guid, corners: &[(f64, f64)]) -> Result<()> {
    let shape = element::outline(guid)?;
    ensure!(
        same_points(&shape.outline, corners),
        "expected {corners:?}, found {:?}",
        shape.outline
    );
    Ok(())
}

fn mapped(points: &[(f64, f64)], f: impl Fn(f64, f64) -> (f64, f64)) -> Vec<(f64, f64)> {
    points.iter().map(|&(x, y)| f(x, y)).collect()
}

fn transforms(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("move, rotate, mirror", || {
        // Not symmetric, so that a wrong turn or mirroring shows.
        let start = vec![(x + 2.0, y + 2.0), (x + 6.0, y + 2.0), (x + 2.0, y + 5.0)];
        let slab = make(|| {
            create!(Slab {
                outline: start.clone()
            })
        })?;

        edit(|| element::move_by(&[slab], 1.0, 0.5))?;
        let moved = mapped(&start, |px, py| (px + 1.0, py + 0.5));
        at(slab, &moved)?;

        let (cx, cy) = (x + 8.0, y + 8.0);
        edit(|| element::rotate(&[slab], (cx, cy), FRAC_PI_2))?;
        let turned = mapped(&moved, |px, py| (cx - (py - cy), cy + (px - cx)));
        at(slab, &turned)?;

        edit(|| element::mirror(&[slab], (cx, cy), (cx, cy + 1.0)))?;
        let mirrored = mapped(&turned, |px, py| (2.0 * cx - px, py));
        at(slab, &mirrored)
    });

    let (x, y) = t.spot();
    t.test("duplicate, rotate_copy, mirror_copy", || {
        let start = vec![(x + 1.0, y + 1.0), (x + 4.0, y + 1.0), (x + 1.0, y + 3.0)];
        let slab = make(|| {
            create!(Slab {
                outline: start.clone()
            })
        })?;
        let (mut dragged, mut turned, mut mirrored) = (Vec::new(), Vec::new(), Vec::new());
        let (cx, cy) = (x + 8.0, y + 8.0);
        edit(|| {
            dragged = element::duplicate(&[slab], 6.0, 0.0, 0.0)?;
            turned = element::rotate_copy(&[slab], (cx, cy), PI)?;
            mirrored = element::mirror_copy(&[slab], (x, cy), (x + 1.0, cy))?;
            Ok(())
        })?;
        at(slab, &start)?;
        let expected = [
            (dragged, mapped(&start, |px, py| (px + 6.0, py))),
            (
                turned,
                mapped(&start, |px, py| (2.0 * cx - px, 2.0 * cy - py)),
            ),
            (mirrored, mapped(&start, |px, py| (px, 2.0 * cy - py))),
        ];
        for (copies, corners) in expected {
            ensure!(copies.len() == 1 && copies[0] != slab, "copies: {copies:?}");
            exists(copies[0])?;
            at(copies[0], &corners)?;
        }
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("elevate and change an object", || {
        let object = make(|| {
            create!(Object {
                at: (x, y),
                level: 0.5
            })
        })?;
        let read = |guid| -> Result<_> {
            match element::info(guid)?.geometry {
                Geometry::Object {
                    name,
                    at,
                    angle,
                    width,
                    depth,
                    level,
                } => Ok((name, at, angle, width, depth, level)),
                other => Err(Error::Other(format!("not an object: {other:?}"))),
            }
        };
        edit(|| element::elevate(&[object], 1.25))?;
        let (name, ..) = read(object)?;
        ensure!(
            near(read(object)?.5, 1.75),
            "level after elevate: {}",
            read(object)?.5
        );
        edit(|| {
            ObjectChange {
                at: Some((x + 3.0, y + 1.0)),
                angle: Some(0.7),
                level: Some(0.2),
                mirrored: Some(true),
                name: Some(&name),
            }
            .apply(object)
        })?;
        edit(|| {
            Resize {
                width: Some(1.4),
                depth: Some(0.6),
                ..Default::default()
            }
            .apply(object)
        })?;
        let (new_name, at, angle, width, depth, level) = read(object)?;
        ensure!(new_name == name && near2(at, (x + 3.0, y + 1.0)));
        ensure!(
            near(angle, 0.7) && near(level, 0.2),
            "angle {angle}, level {level}"
        );
        ensure!(
            near(width, 1.4) && near(depth, 0.6),
            "size {width} x {depth}"
        );
        Ok(())
    });
}

fn changes(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("change a wall", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 4.0, y),
                height: 3.0
            })
        })?;
        let read = || -> Result<_> {
            match element::info(wall)?.geometry {
                Geometry::Wall {
                    from,
                    to,
                    height,
                    thickness,
                } => Ok((from, to, height, thickness)),
                other => Err(Error::Other(format!("not a wall: {other:?}"))),
            }
        };
        edit(|| element::set_ends(wall, (x, y + 1.0), (x + 6.0, y + 2.0)))?;
        let (from, to, ..) = read()?;
        ensure!(near2(from, (x, y + 1.0)) && near2(to, (x + 6.0, y + 2.0)));

        // Composite walls have no thickness to set.
        let basic = read()?.3.is_some();
        edit(|| {
            Resize {
                height: Some(2.5),
                thickness: basic.then_some(0.35),
                ..Default::default()
            }
            .apply(wall)
        })?;
        let (.., height, thickness) = read()?;
        ensure!(near(height, 2.5), "height {height}");
        ensure!(!basic || thickness.is_some_and(|v| near(v, 0.35)));

        edit(|| {
            WallChange {
                height: Some(2.2),
                base_offset: Some(0.3),
                thickness: basic.then_some(0.2),
                arc_angle: Some(0.8),
                flipped: Some(true),
            }
            .apply(wall)
        })?;
        let (.., height, thickness) = read()?;
        ensure!(near(height, 2.2), "height {height}");
        ensure!(!basic || thickness.is_some_and(|v| near(v, 0.2)));
        Ok(())
    });
    t.look(&format!(
        "wall at ({x}, {y}): curved, raised 0.3 m, flipped to the other side of its reference line"
    ));

    let (x, y) = t.spot();
    t.test("change column, beam, line, slab, window", || {
        let column = make(|| create!(Column { at: (x, y) }))?;
        edit(|| {
            Resize {
                height: Some(2.0),
                width: Some(0.5),
                depth: Some(0.5),
                ..Default::default()
            }
            .apply(column)
        })
        .map_err(|e| archicad::Error::Other(format!("column: {e}")))?;
        let geometry = element::info(column)?.geometry;
        ensure!(
            matches!(geometry, Geometry::Column { height, width, depth, .. }
                if near(height, 2.0) && near(width, 0.5) && near(depth, 0.5)),
            "column after resize: {geometry:?}"
        );

        let beam = make(|| {
            create!(Beam {
                from: (x, y + 2.0),
                to: (x + 2.0, y + 2.0)
            })
        })?;
        let line = make(|| {
            create!(Line {
                from: (x, y + 3.0),
                to: (x + 2.0, y + 3.0)
            })
        })?;
        named(
            "ends",
            edit(|| {
                element::set_ends(beam, (x, y + 2.0), (x + 5.0, y + 2.0))?;
                element::set_ends(line, (x, y + 3.0), (x + 5.0, y + 4.0))
            }),
        )?;

        let slab = make(|| {
            create!(Slab {
                outline: rectangle((x, y + 6.0), 3.0, 3.0)
            })
        })?;
        named(
            "slab",
            edit(|| {
                // The project's default slab may be a composite, which has no thickness to set.
                SlabChange {
                    thickness: Some(0.5),
                    level: Some(1.0),
                }
                .apply(slab)
                .or_else(|_| {
                    SlabChange {
                        thickness: None,
                        level: Some(1.0),
                    }
                    .apply(slab)
                })
            }),
        )?;
        let refused = edit(|| {
            Resize {
                width: Some(1.0),
                ..Default::default()
            }
            .apply(slab)
        });
        ensure!(refused.is_err(), "a slab accepted a resize");

        let wall = named(
            "wall",
            make(|| {
                create!(Wall {
                    from: (x, y + 12.0),
                    to: (x + 6.0, y + 12.0),
                    height: 3.0
                })
            }),
        )?;
        let window = named(
            "window",
            make(|| {
                create!(Window {
                    wall: wall,
                    position: 2.0
                })
            }),
        )?;
        named(
            "window change",
            edit(|| {
                OpeningChange {
                    position: Some(4.0),
                    width: Some(1.8),
                    height: Some(1.0),
                    sill: Some(1.5),
                    flipped: Some(true),
                    mirrored: Some(true),
                }
                .apply(window)
            }),
        )?;
        exists(window)?;
        Ok(())
    });
    t.look(&format!(
        "at ({x}, {y}): beam and slanted line 5 m long, a 0.5 m thick slab raised 1 m, and 12 m up \
         the plan a 1.8 x 1.0 m window at 4 m with sill 1.5 m, opening to the other side"
    ));
}

fn stories(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("set_story", || {
        with_other_story(|other| {
            let column = make(|| create!(Column { at: (x, y) }))?;
            edit(|| element::set_story(&[column], other))?;
            ensure!(
                exists(column)?.story == other,
                "the column stayed on its story"
            );
            let wall = make(|| {
                create!(Wall {
                    from: (x, y + 2.0),
                    to: (x + 3.0, y + 2.0),
                    story: other
                })
            })?;
            ensure!(exists(wall)?.story == other);
            let refused = edit(|| element::set_story(&[column], 999));
            ensure!(refused.is_err(), "a story that does not exist was accepted");
            // Removed again, as deleting an added story would take them along anyway.
            edit(|| archicad::delete(&[column, wall]))
        })
    });
}

/// Says which element an error came from.
fn named<T>(what: &str, result: Result<T>) -> Result<T> {
    result.map_err(|e| archicad::Error::Other(format!("{what}: {e}")))
}

fn outlines(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test(
        "set_outline of slab, fill, zone with holes and arcs",
        || {
            let start = rectangle((x, y), 3.0, 3.0);
            let slab = make(|| {
                create!(Slab {
                    outline: start.clone()
                })
            })?;
            let fill = make(|| {
                create!(Fill {
                    outline: rectangle((x + 6.0, y), 3.0, 3.0)
                })
            })?;
            let zone = make(|| {
                create!(Zone {
                    // Outside the holes made below.
                    at: (x + 14.25, y + 2.5),
                    outline: rectangle((x + 12.0, y), 3.0, 3.0)
                })
            })?;
            for (what, guid, dx) in [
                ("slab", slab, 0.0),
                ("fill", fill, 6.0),
                ("zone", zone, 12.0),
            ] {
                let mut shape = Outline {
                    outline: rectangle((x + dx, y), 5.0, 4.0),
                    holes: vec![
                        rectangle((x + dx + 0.5, y + 0.5), 1.0, 1.0),
                        rectangle((x + dx + 2.5, y + 0.5), 1.0, 1.0),
                    ],
                    curves: vec![CurvedEdge::new(2, 0.8)],
                };
                named(what, edit(|| element::set_outline(guid, &shape)))?;
                let read = element::outline(guid)?;
                ensure!(
                    same_points(&read.outline, &shape.outline),
                    "outline: {read:?}"
                );
                ensure!(read.holes.len() == 2, "holes: {read:?}");
                ensure!(
                    shape
                        .holes
                        .iter()
                        .all(|h| read.holes.iter().any(|r| same_points(h, r)))
                );
                ensure!(same_curves(&read.curves, &shape.curves), "arcs: {read:?}");

                shape = read;
                shape.holes.pop();
                shape.curves.clear();
                named(what, edit(|| element::set_outline(guid, &shape)))?;
                let read = element::outline(guid)?;
                ensure!(
                    read.holes.len() == 1 && read.curves.is_empty(),
                    "after removal: {read:?}"
                );
            }
            Ok(())
        },
    );

    let (x, y) = t.spot();
    t.test("set_outline of polyline and roof", || {
        let line = make(|| {
            create!(Polyline {
                points: [(x, y), (x + 2.0, y)]
            })
        })?;
        let shape = Outline {
            outline: vec![(x, y), (x + 2.0, y + 1.0), (x + 4.0, y), (x + 4.0, y + 2.0)],
            curves: vec![CurvedEdge::new(1, 1.0)],
            ..Default::default()
        };
        named("polyline", edit(|| element::set_outline(line, &shape)))?;
        at(line, &shape.outline)?;
        ensure!(same_curves(&element::outline(line)?.curves, &shape.curves));

        let roof = make(|| {
            create!(Roof {
                outline: rectangle((x, y + 4.0), 5.0, 5.0),
                slope: 0.5,
                level: 3.0
            })
        })?;
        // A fifth corner.
        let mut corners = rectangle((x, y + 4.0), 8.0, 6.0);
        corners.push((x - 1.0, y + 7.0));
        let shape = Outline {
            outline: corners,
            ..Default::default()
        };
        named("roof", edit(|| element::set_outline(roof, &shape)))?;
        at(roof, &shape.outline)
    });
    t.look(&format!(
        "roof 4 m above ({x}, {y}) on the plan: five sides, each with its own sloping plane"
    ));

    let (x, y) = t.spot();
    t.test("set_mesh_shape with holes and level lines", || {
        let mesh = make(|| {
            create!(Mesh {
                outline: [(x, y, 0.0), (x + 5.0, y, 0.0), (x + 5.0, y + 5.0, 0.0)]
            })
        })?;
        let mut shape = element::mesh_shape(mesh)?;
        shape.outline = vec![
            (x, y, 0.0),
            (x + 8.0, y, 0.5),
            (x + 8.0, y + 8.0, 1.0),
            (x, y + 8.0, 0.2),
        ];
        shape.holes = vec![vec![
            (x + 1.0, y + 1.0, 0.3),
            (x + 2.0, y + 1.0, 0.3),
            (x + 2.0, y + 2.0, 0.4),
        ]];
        shape.ridges = vec![
            vec![(x + 3.0, y + 4.0, 2.0), (x + 6.0, y + 4.0, 2.5)],
            vec![(x + 4.0, y + 6.0, 1.5)],
        ];
        edit(|| element::set_mesh_shape(mesh, &shape))?;
        let read = element::mesh_shape(mesh)?;
        ensure!(
            same_heights(&read.outline, &shape.outline),
            "outline: {read:?}"
        );
        ensure!(read.holes.len() == 1 && same_heights(&read.holes[0], &shape.holes[0]));
        ensure!(read.ridges.len() == 2, "level lines: {read:?}");
        ensure!(
            shape
                .ridges
                .iter()
                .all(|l| read.ridges.iter().any(|r| same_heights(l, r)))
        );
        ensure!(
            element::outline(mesh).is_err(),
            "a mesh gave a flat outline"
        );
        Ok(())
    });
    t.look(&format!(
        "mesh at ({x}, {y}): in 3D, a hill with a ridge line, a level point and a triangular hole"
    ));
}

fn shell_shapes(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("shell holes and contour", || {
        let shell = make(|| {
            create!(Shell {
                profile: [(-3.0, 0.0), (3.0, 0.0)],
                from: (x + 2.0, y + 5.0),
                to: (x + 10.0, y + 5.0),
                level: 2.0
            })
        })?;
        let lone = |corners| Outline {
            outline: corners,
            ..Default::default()
        };
        let first = lone(rectangle((x + 4.0, y + 4.0), 1.0, 1.0));
        let second = lone(rectangle((x + 7.0, y + 5.0), 1.0, 1.0));
        edit(|| element::add_shell_hole(shell, &first))?;
        edit(|| element::add_shell_hole(shell, &second))?;
        let shape = element::shell_shape(shell)?;
        ensure!(
            shape.holes.len() == 2 && shape.contour.is_none(),
            "{shape:?}"
        );
        ensure!(
            same_points(&shape.holes[0].outline, &first.outline),
            "{shape:?}"
        );
        ensure!(same_points(&shape.holes[1].outline, &second.outline));

        edit(|| element::remove_shell_hole(shell, 0))?;
        let shape = element::shell_shape(shell)?;
        ensure!(shape.holes.len() == 1, "{shape:?}");
        ensure!(same_points(&shape.holes[0].outline, &second.outline));
        let refused = edit(|| element::remove_shell_hole(shell, 5));
        ensure!(refused.is_err(), "a hole that is not there was removed");

        let contour = lone(rectangle((x + 3.0, y + 3.0), 6.0, 4.0));
        edit(|| element::set_shell_contour(shell, &contour))?;
        let mut shape = element::shell_shape(shell)?;
        let read = shape.contour.as_ref().map(|c| c.outline.as_slice());
        ensure!(
            read.is_some_and(|c| same_points(c, &contour.outline)),
            "contour: {shape:?}"
        );
        ensure!(shape.holes.len() == 1);

        if let Some(c) = &mut shape.contour {
            for p in &mut c.outline {
                p.0 += 0.5;
            }
        }
        edit(|| element::set_shell_shape(shell, &shape))?;
        let moved = element::shell_shape(shell)?;
        ensure!(
            moved
                .contour
                .zip(shape.contour)
                .is_some_and(|(a, b)| { same_points(&a.outline, &b.outline) }),
            "the contour did not move"
        );

        Ok(())
    });
    t.look(&format!(
        "flat shell at ({x}, {y}): one square hole left, between 7 and 8 m along x from the spot"
    ));

    let (x, y) = t.spot();
    t.test("set_shell_shape of all three kinds", || {
        let extruded = make(|| {
            create!(Shell {
                profile: [(-2.0, 0.0), (2.0, 0.0)],
                from: (x, y + 3.0),
                to: (x + 4.0, y + 3.0)
            })
        })?;
        let revolved = make(|| {
            create!(RevolvedShell {
                profile: [(3.0, 0.0), (0.0, 3.0)],
                center: (x + 10.0, y + 4.0)
            })
        })?;
        let ruled = make(|| {
            create!(RuledShell {
                profile: [(-2.0, 0.0), (2.0, 0.0)],
                end_profile: [(-2.0, 0.0), (2.0, 1.0)],
                from: (x, y + 12.0),
                to: (x + 4.0, y + 12.0)
            })
        })?;
        let closed = make(|| {
            create!(Shell {
                profile: [(-2.0, 0.0), (2.0, 0.0), (0.0, 2.0), (-2.0, 0.0)],
                from: (x, y + 18.0),
                to: (x + 4.0, y + 18.0)
            })
        })?;
        let shape = element::shell_shape(closed)?;
        ensure!(
            shape.profile.len() == 4 && shape.profile.first() == shape.profile.last(),
            "a closed profile: {shape:?}"
        );
        for (what, shell) in [
            ("extruded", extruded),
            ("revolved", revolved),
            ("ruled", ruled),
        ] {
            let mut shape = element::shell_shape(shell)?;
            // A third corner in the profile.
            let [a, b] = shape.profile[..] else {
                ensure!(false, "expected two profile points: {shape:?}");
                return Ok(());
            };
            let middle = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + 1.0);
            shape.profile = vec![a, middle, b];
            shape.curves = vec![CurvedEdge::new(0, 0.4)];
            for point in &mut shape.end_profile {
                point.1 += 0.5;
            }
            named(what, edit(|| element::set_shell_shape(shell, &shape)))?;
            let read = element::shell_shape(shell)?;
            ensure!(same_points(&read.profile, &shape.profile), "{read:?}");
            ensure!(same_curves(&read.curves, &shape.curves), "{read:?}");
            ensure!(
                same_points(&read.end_profile, &shape.end_profile),
                "{read:?}"
            );
        }
        Ok(())
    });
    t.look(&format!(
        "shells at ({x}, {y}): a gabled vault, a pointed dome and a ruled one, each with a bent \
         first side"
    ));
}

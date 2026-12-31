//! What the change types and edit commands do beyond moving corners, and what they refuse.
use std::f64::consts::{FRAC_PI_2, PI};

use archicad::element::{
    self, Geometry, ObjectChange, OpeningChange, Outline, Resize, SlabChange, WallChange,
};
use archicad::organize;
use archicad::{CurvedEdge, Guid, Result, create, project, selection};

use super::readback::{
    bounds, center, covers, drawn, edit, has_arc, has_number, numbers, shifted, with_other_story,
};
use super::{exists, make, near, rectangle, same_points};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    walls(t);
    heights(t);
    openings(t);
    leaving_alone(t);
    refused(t);
    shapes(t);
}

fn wall_at((x, y): (f64, f64)) -> Result<Guid> {
    make(|| {
        create!(Wall {
            from: (x, y),
            to: (x + 5.0, y),
            height: 3.0
        })
    })
}

fn walls(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("change wall arc, and ends of line and beam", || {
        let wall = wall_at((x, y + 4.0))?;
        let arc = |angle| {
            edit(|| {
                WallChange {
                    arc_angle: Some(angle),
                    ..Default::default()
                }
                .apply(wall)
            })
        };
        ensure!(!has_arc(&drawn(wall)?), "a new wall is curved");
        arc(1.5)?;
        ensure!(has_arc(&drawn(wall)?), "arc_angle did not curve the wall");
        arc(0.0)?;
        ensure!(!has_arc(&drawn(wall)?), "arc_angle 0 did not straighten it");

        let line = make(|| {
            create!(Line {
                from: (x, y + 8.0),
                to: (x + 1.0, y + 8.0)
            })
        })?;
        edit(|| element::set_ends(line, (x + 1.0, y + 9.0), (x + 4.0, y + 11.0)))?;
        covers(line, (x + 1.0, y + 9.0), (x + 4.0, y + 11.0), 0.01)?;

        let beam = make(|| {
            create!(Beam {
                from: (x, y + 14.0),
                to: (x + 2.0, y + 14.0)
            })
        })?;
        edit(|| element::set_ends(beam, (x + 3.0, y + 15.0), (x + 9.0, y + 15.0)))?;
        let (min, max) = bounds(beam)?;
        ensure!(
            (min.0 - x - 3.0).abs() < 0.3 && (max.0 - x - 9.0).abs() < 0.3,
            "beam drawn from {min:?} to {max:?}"
        );
        Ok(())
    });
}

fn heights(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test(
        "elevate, base_offset, slab level and thickness, copy upwards",
        || {
            let wall = wall_at((x, y))?;
            let before = numbers(wall)?;
            edit(|| {
                WallChange {
                    base_offset: Some(0.37),
                    ..Default::default()
                }
                .apply(wall)
            })?;
            ensure!(
                shifted(&before, &numbers(wall)?, 0.37),
                "base_offset had no effect"
            );
            let before = numbers(wall)?;
            edit(|| element::elevate(&[wall], -1.13))?;
            ensure!(
                shifted(&before, &numbers(wall)?, -1.13),
                "elevate had no effect on a wall"
            );

            let slab = make(|| {
                create!(Slab {
                    outline: rectangle((x, y + 3.0), 2.0, 2.0),
                    level: 0.0
                })
            })?;
            let before = numbers(slab)?;
            edit(|| {
                SlabChange {
                    level: Some(1.37),
                    thickness: None,
                }
                .apply(slab)
            })?;
            ensure!(
                shifted(&before, &numbers(slab)?, 1.37),
                "the slab level had no effect"
            );
            // Composite slabs refuse a thickness.
            let thicker = edit(|| {
                SlabChange {
                    level: None,
                    thickness: Some(0.47),
                }
                .apply(slab)
            });
            if thicker.is_ok() {
                ensure!(has_number(slab, 0.47)?, "the slab is not 0.47 thick");
            }

            let object = make(|| {
                create!(Object {
                    at: (x + 8.0, y + 3.0),
                    level: 0.2
                })
            })?;
            let mut copies = Vec::new();
            edit(|| {
                copies = element::duplicate(&[object], 3.0, 0.0, 0.6)?;
                Ok(())
            })?;
            ensure!(copies.len() == 1, "{copies:?}");
            let copy = element::info(copies[0])?.geometry;
            ensure!(
                matches!(copy, Geometry::Object { level, .. } if near(level, 0.8)),
                "copy: {copy:?}"
            );
            edit(|| element::rotate(&[object], (x + 8.0, y + 3.0), FRAC_PI_2))?;
            let turned = element::info(object)?.geometry;
            ensure!(
                matches!(turned, Geometry::Object { angle, .. } if near(angle, FRAC_PI_2)),
                "turned: {turned:?}"
            );
            Ok(())
        },
    );
}

fn openings(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("change window and door: position and sizes", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 14.0, y),
                height: 3.5
            })
        })?;
        let window = make(|| {
            create!(Window {
                wall: wall,
                position: 2.0
            })
        })?;
        let door = make(|| {
            create!(Door {
                wall: wall,
                position: 8.0
            })
        })?;
        for (guid, position, width, height) in [(window, 4.0, 1.37, 1.13), (door, 11.0, 1.07, 2.17)]
        {
            edit(|| {
                OpeningChange {
                    position: Some(position),
                    width: Some(width),
                    height: Some(height),
                    ..Default::default()
                }
                .apply(guid)
            })?;
            ensure!(has_number(guid, width)?, "no width of {width}");
            ensure!(has_number(guid, height)?, "no height of {height}");
            let now = center(guid)?;
            ensure!(
                (now.0 - x - position).abs() < 0.5,
                "drawn at {now:?}, expected {position} m along the wall"
            );
        }
        let story = project::current_story()?.index;
        with_other_story(|other| {
            let refused = edit(|| element::set_story(&[wall, window], other));
            ensure!(refused.is_err(), "a window was given a story");
            ensure!(
                element::info(wall)?.story == story,
                "the wall moved although the call failed"
            );
            Ok(())
        })
    });
}

fn leaving_alone(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("empty lists and locked elements are left alone", || {
        let start = rectangle((x, y), 2.0, 2.0);
        let slab = make(|| {
            create!(Slab {
                outline: start.clone()
            })
        })?;
        let unchanged = |what: &str| -> Result<()> {
            let found = element::outline(slab)?.outline;
            ensure!(same_points(&found, &start), "{what}: {found:?}");
            Ok(())
        };
        // Archicad takes an empty list to mean the selection; the library must not.
        let before = selection()?;
        element::select(&[slab])?;
        let result = (|| -> Result<()> {
            edit(|| {
                element::move_by(&[], 3.0, 3.0)?;
                element::rotate(&[], (x, y), PI)?;
                element::mirror(&[], (x, y), (x, y + 1.0))?;
                element::elevate(&[], 1.0)?;
                ensure!(element::duplicate(&[], 3.0, 3.0, 0.0)?.is_empty());
                ensure!(element::rotate_copy(&[], (x, y), PI)?.is_empty());
                ensure!(element::mirror_copy(&[], (x, y), (x, y + 1.0))?.is_empty());
                // Something has to change, or Archicad complains about an empty undo step.
                create!(Line {
                    from: (x, y + 5.0),
                    to: (x + 1.0, y + 5.0)
                })?;
                Ok(())
            })?;
            unchanged("after edits of nothing")?;
            ensure!(selection()? == [slab], "the selection changed");
            ensure!(element::select(&[Guid::NULL]).is_err());
            ensure!(
                selection()? == [slab],
                "a failed select changed the selection"
            );
            Ok(())
        })();
        element::select(&before)?;
        result?;

        edit(|| organize::lock(&[slab]))?;
        // Archicad leaves a locked element out, silently or not.
        let _ = edit(|| element::move_by(&[slab], 1.0, 1.0));
        let _ = edit(|| element::rotate(&[slab], (x, y), PI));
        let result = unchanged("a locked slab moved");
        edit(|| organize::unlock(&[slab]))?;
        result
    });
}

fn refused(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("changes refuse what does not apply", || {
        let wall = wall_at((x, y))?;
        let column = make(|| create!(Column { at: (x + 8.0, y) }))?;
        let object = make(|| create!(Object { at: (x + 10.0, y) }))?;
        let line = make(|| {
            create!(Line {
                from: (x, y + 3.0),
                to: (x + 2.0, y + 3.0)
            })
        })?;
        let slab = make(|| {
            create!(Slab {
                outline: rectangle((x, y + 5.0), 2.0, 2.0)
            })
        })?;
        let window = make(|| {
            create!(Window {
                wall: wall,
                position: 2.0
            })
        })?;
        let size = |guid, height, thickness, width, depth| {
            edit(|| {
                Resize {
                    height,
                    thickness,
                    width,
                    depth,
                }
                .apply(guid)
            })
        };
        let v = Some(0.5);
        let outline = Outline {
            outline: rectangle((x, y + 8.0), 1.0, 1.0),
            ..Default::default()
        };
        let cases: Vec<(&str, Result<()>)> = vec![
            ("width of a wall", size(wall, None, None, v, None)),
            ("thickness of a column", size(column, None, v, None, None)),
            ("height of an object", size(object, v, None, None, None)),
            ("resizing a line", size(line, v, None, None, None)),
            ("negative height", size(wall, Some(-1.0), None, None, None)),
            (
                "same ends",
                edit(|| element::set_ends(line, (x, y), (x, y))),
            ),
            (
                "ends of a slab",
                edit(|| element::set_ends(slab, (x, y), (x + 1.0, y))),
            ),
            (
                "wall change of a slab",
                edit(|| {
                    WallChange {
                        height: v,
                        ..Default::default()
                    }
                    .apply(slab)
                }),
            ),
            (
                "arc of a full turn",
                edit(|| {
                    WallChange {
                        arc_angle: Some(7.0),
                        ..Default::default()
                    }
                    .apply(wall)
                }),
            ),
            (
                "slab change of a wall",
                edit(|| {
                    SlabChange {
                        level: v,
                        thickness: None,
                    }
                    .apply(wall)
                }),
            ),
            (
                "object change of a wall",
                edit(|| {
                    ObjectChange {
                        angle: v,
                        ..Default::default()
                    }
                    .apply(wall)
                }),
            ),
            (
                "empty part name",
                edit(|| {
                    ObjectChange {
                        name: Some(""),
                        ..Default::default()
                    }
                    .apply(object)
                }),
            ),
            (
                "unknown part name",
                edit(|| {
                    ObjectChange {
                        name: Some("no such part 4711"),
                        ..Default::default()
                    }
                    .apply(object)
                }),
            ),
            (
                "opening change of a wall",
                edit(|| {
                    OpeningChange {
                        width: v,
                        ..Default::default()
                    }
                    .apply(wall)
                }),
            ),
            (
                "negative window width",
                edit(|| {
                    OpeningChange {
                        width: Some(-1.0),
                        ..Default::default()
                    }
                    .apply(window)
                }),
            ),
            (
                "mirroring in a point",
                edit(|| element::mirror(&[line], (x, y), (x, y))),
            ),
            (
                "turning by NaN",
                edit(|| element::rotate(&[line], (x, y), f64::NAN)),
            ),
            (
                "raising by infinity",
                edit(|| element::elevate(&[slab], f64::INFINITY)),
            ),
            ("outline of a wall", element::outline(wall).map(drop)),
            (
                "setting a wall's outline",
                edit(|| element::set_outline(wall, &outline)),
            ),
            ("mesh shape of a slab", element::mesh_shape(slab).map(drop)),
            (
                "shell shape of a slab",
                element::shell_shape(slab).map(drop),
            ),
            (
                "shell hole in a slab",
                edit(|| element::add_shell_hole(slab, &outline)),
            ),
        ];
        let accepted: Vec<_> = cases
            .iter()
            .filter(|(_, r)| r.is_ok())
            .map(|(what, _)| *what)
            .collect();
        ensure!(accepted.is_empty(), "accepted: {accepted:?}");
        edit(|| Resize::default().apply(slab))?;

        let layers = project::layers()?;
        let layer = element::info(wall)?.layer;
        ensure!(
            layers.iter().any(|l| l.index == layer),
            "layer {layer} is not one of the project"
        );
        ensure!(exists(line)?.geometry == Geometry::Other);
        Ok(())
    });
}

fn shapes(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("outline edits that are refused", || {
        let corners = rectangle((x, y), 4.0, 4.0);
        for (i, &from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()];
            make(|| create!(Wall { from: from, to: to }))?;
        }
        let room = make(|| {
            create!(Zone {
                at: (x + 2.0, y + 2.0)
            })
        })?;
        let shape = Outline {
            outline: rectangle((x, y), 2.0, 2.0),
            ..Default::default()
        };
        ensure!(
            edit(|| element::set_outline(room, &shape)).is_err(),
            "the outline of an automatic zone was set"
        );
        let polyline = make(|| {
            create!(Polyline {
                points: [(x + 8.0, y), (x + 9.0, y)]
            })
        })?;
        let holed = Outline {
            holes: vec![rectangle((x, y), 1.0, 1.0)],
            ..shape.clone()
        };
        ensure!(edit(|| element::set_outline(polyline, &holed)).is_err());
        let start = rectangle((x + 8.0, y + 4.0), 2.0, 2.0);
        let fill = make(|| {
            create!(Fill {
                outline: start.clone()
            })
        })?;
        let two = Outline {
            outline: vec![(x, y), (x + 1.0, y)],
            ..Default::default()
        };
        ensure!(edit(|| element::set_outline(fill, &two)).is_err());
        ensure!(same_points(&element::outline(fill)?.outline, &start));
        Ok(())
    });

    let (x, y) = t.spot();
    t.test(
        "mesh edits: removing holes, level lines, curved edges",
        || {
            let mesh = make(|| {
                create!(Mesh {
                    outline: [
                        (x, y, 0.0),
                        (x + 8.0, y, 0.0),
                        (x + 8.0, y + 8.0, 0.0),
                        (x, y + 8.0, 0.0)
                    ],
                    holes: [vec![
                        (x + 1.0, y + 1.0, 0.0),
                        (x + 2.0, y + 1.0, 0.0),
                        (x + 2.0, y + 2.0, 0.0)
                    ]]
                })
            })?;
            let mut shape = element::mesh_shape(mesh)?;
            shape.curves = vec![CurvedEdge::new(0, 0.6)];
            shape.ridges = vec![
                vec![(x + 4.0, y + 4.0, 1.0)],
                vec![(x + 4.0, y + 6.0, 2.0), (x + 6.0, y + 6.0, 2.0)],
            ];
            edit(|| element::set_mesh_shape(mesh, &shape))?;
            let read = element::mesh_shape(mesh)?;
            ensure!(
                read.curves.len() == 1 && near(read.curves[0].angle, 0.6),
                "{read:?}"
            );
            shape = read;
            shape.holes.clear();
            shape.curves.clear();
            shape.ridges.truncate(1);
            edit(|| element::set_mesh_shape(mesh, &shape))?;
            let read = element::mesh_shape(mesh)?;
            ensure!(
                read.holes.is_empty() && read.curves.is_empty() && read.ridges.len() == 1,
                "{read:?}"
            );
            shape = read.clone();
            shape.ridges.clear();
            ensure!(
                edit(|| element::set_mesh_shape(mesh, &shape)).is_err(),
                "the last level line cannot be removed, yet no error came"
            );
            shape = read.clone();
            shape.ridges.push(Vec::new());
            ensure!(edit(|| element::set_mesh_shape(mesh, &shape)).is_err());
            shape = read.clone();
            shape.outline[0].2 = f64::NAN;
            ensure!(edit(|| element::set_mesh_shape(mesh, &shape)).is_err());
            ensure!(
                element::mesh_shape(mesh)? == read,
                "a refused edit changed the mesh"
            );
            Ok(())
        },
    );

    let (x, y) = t.spot();
    t.test(
        "shell edits: curved hole, replaced contour, refusals",
        || {
            let shell = make(|| {
                create!(Shell {
                    profile: [(-4.0, 0.0), (4.0, 0.0)],
                    from: (x + 1.0, y + 5.0),
                    to: (x + 13.0, y + 5.0)
                })
            })?;
            let lone = |corners, curves| Outline {
                outline: corners,
                curves,
                ..Default::default()
            };
            let round = lone(
                rectangle((x + 4.0, y + 4.0), 2.0, 2.0),
                vec![CurvedEdge::new(0, 0.8)],
            );
            edit(|| element::add_shell_hole(shell, &round))?;
            let shape = element::shell_shape(shell)?;
            ensure!(
                shape.holes.len() == 1
                    && shape.holes[0].curves.len() == 1
                    && near(shape.holes[0].curves[0].angle.abs(), 0.8),
                "{shape:?}"
            );
            let first = lone(rectangle((x + 2.0, y + 2.0), 10.0, 6.0), Vec::new());
            let second = lone(rectangle((x + 3.0, y + 3.0), 8.0, 4.0), Vec::new());
            edit(|| element::set_shell_contour(shell, &first))?;
            edit(|| element::set_shell_contour(shell, &second))?;
            let shape = element::shell_shape(shell)?;
            ensure!(
                shape
                    .contour
                    .as_ref()
                    .is_some_and(|c| same_points(&c.outline, &second.outline)),
                "the contour was not replaced: {shape:?}"
            );
            ensure!(shape.holes.len() == 1, "{shape:?}");

            let holed = Outline {
                holes: vec![rectangle((x + 8.0, y + 4.0), 1.0, 1.0)],
                ..second.clone()
            };
            ensure!(edit(|| element::set_shell_contour(shell, &holed)).is_err());
            ensure!(edit(|| element::add_shell_hole(shell, &holed)).is_err());
            let mut wrong = shape.clone();
            wrong.contour = None;
            ensure!(edit(|| element::set_shell_shape(shell, &wrong)).is_err());
            wrong = shape.clone();
            wrong.holes.clear();
            ensure!(edit(|| element::set_shell_shape(shell, &wrong)).is_err());
            wrong = shape.clone();
            wrong.end_profile = vec![(0.0, 0.0), (1.0, 0.0)];
            ensure!(edit(|| element::set_shell_shape(shell, &wrong)).is_err());
            wrong = shape.clone();
            wrong.profile.truncate(1);
            ensure!(edit(|| element::set_shell_shape(shell, &wrong)).is_err());
            ensure!(
                element::shell_shape(shell)? == shape,
                "a refused edit changed it"
            );

            let dome = make(|| {
                create!(RevolvedShell {
                    profile: [(2.0, 0.0), (0.0, 2.0)],
                    center: (x + 3.0, y + 14.0)
                })
            })?;
            let round_shape = element::shell_shape(dome)?;
            let mut wrong = round_shape.clone();
            wrong.profile[0].0 = -1.0;
            ensure!(edit(|| element::set_shell_shape(dome, &wrong)).is_err());
            ensure!(
                element::shell_shape(dome)? == round_shape,
                "a refused edit changed the dome"
            );
            Ok(())
        },
    );
}

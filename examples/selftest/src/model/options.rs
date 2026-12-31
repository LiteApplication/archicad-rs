//! Every setting of the creation types, verified by reading its effect back. What only shows
//! in a property whose name depends on the language is looked up by value.
use std::f64::consts::{FRAC_PI_2, PI};

use archicad::drawing::Shape;
use archicad::element::{self, Geometry, ObjectChange, SlabChange};
use archicad::organize::PartKind;
use archicad::properties::Value;
use archicad::{
    CurtainPanel, CurvedEdge, Guid, Result, create, curtain_wall_panel_types, elements, project,
};

use super::readback::{
    bounds, center, covers, drawn, edit, has_number, has_value, numbers, parts, points, shifted,
    with_other_story,
};
use super::{exists, make, near, near2, rectangle, same_points};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    levels(t);
    roofs(t);
    shells(t);
    flat(t);
    associative(t);
    openings(t);
    library(t);
    circulation(t);
    zones_meshes_curves(t);
    every_story(t);
}

/// Remarks for what could not be read back, to be shown after the test.
fn remark(missing: &mut Vec<String>, found: bool, what: &str) {
    if !found {
        missing.push(format!("no property shows {what}; check it by hand"));
    }
}

fn levels(t: &mut Tester) {
    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("create thickness and level of wall, slab, beam", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 4.0, y),
                thickness: 0.42
            })
        })?;
        match exists(wall)?.geometry {
            Geometry::Wall {
                thickness: Some(v), ..
            } => ensure!(near(v, 0.42), "wall thickness {v}"),
            _ => missing.push("the Wall tool is composite: thickness was not checked".into()),
        }

        let outline = |dx: f64| rectangle((x + dx, y + 3.0), 2.0, 2.0);
        let low = make(|| {
            create!(Slab {
                outline: outline(0.0),
                level: 0.5
            })
        })?;
        let high = make(|| {
            create!(Slab {
                outline: outline(3.0),
                level: 1.87
            })
        })?;
        ensure!(
            shifted(&numbers(low)?, &numbers(high)?, 1.37),
            "the slab level had no effect"
        );
        let basic = edit(|| {
            SlabChange {
                thickness: Some(0.3),
                level: None,
            }
            .apply(low)
        })
        .is_ok();
        if basic {
            let thick = make(|| {
                create!(Slab {
                    outline: outline(6.0),
                    thickness: 0.37
                })
            })?;
            ensure!(has_number(thick, 0.37)?, "the slab is not 0.37 thick");
        } else {
            missing.push("the Slab tool is composite: thickness was not checked".into());
        }

        let beam = |dy: f64, level: f64| {
            make(|| {
                create!(Beam {
                    from: (x, y + dy),
                    to: (x + 5.0, y + dy),
                    level: level
                })
            })
        };
        let (first, second) = (beam(7.0, 2.0)?, beam(9.0, 3.37)?);
        ensure!(
            shifted(&numbers(first)?, &numbers(second)?, 1.37),
            "the beam level had no effect"
        );
        let (min, max) = bounds(first)?;
        ensure!(
            (min.0 - x).abs() < 0.3 && (max.0 - x - 5.0).abs() < 0.3,
            "beam drawn from {min:?} to {max:?}"
        );
        Ok(())
    });
    for line in missing {
        t.look(&line);
    }
}

fn roofs(t: &mut Tester) {
    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("create roof overhang, level, slope, hole and arc", || {
        let outline = rectangle((x, y), 6.0, 6.0);
        let hole = rectangle((x + 2.0, y + 2.0), 1.0, 1.0);
        let roof = make(|| {
            create!(Roof {
                outline: outline.clone(),
                holes: [hole.clone()],
                curves: [CurvedEdge::new(0, 0.5)],
                slope: 0.61,
                overhang: 0.0,
                level: 1.0,
                thickness: 0.23
            })
        })?;
        let shape = element::outline(roof)?;
        ensure!(same_points(&shape.outline, &outline), "{shape:?}");
        ensure!(
            shape.holes.len() == 1 && same_points(&shape.holes[0], &hole),
            "{shape:?}"
        );
        ensure!(
            shape.curves.len() == 1 && near(shape.curves[0].angle, 0.5),
            "{shape:?}"
        );
        remark(&mut missing, has_number(roof, 0.61)?, "the roof slope 0.61");
        remark(
            &mut missing,
            has_number(roof, 0.23)?,
            "the roof thickness 0.23",
        );

        let eaves = |dy: f64, overhang: f64, level: f64| {
            make(|| {
                create!(Roof {
                    outline: rectangle((x + 9.0, y + dy), 3.0, 3.0),
                    overhang: overhang,
                    level: level
                })
            })
        };
        let (short, long) = (eaves(1.0, 0.0, 0.0)?, eaves(8.0, 0.8, 1.37)?);
        let (min, _) = bounds(short)?;
        let (far, _) = bounds(long)?;
        ensure!(
            min.0 > x + 8.7 && far.0 < x + 8.4,
            "eaves start at {} without and {} with an overhang",
            min.0,
            far.0
        );
        ensure!(
            shifted(&numbers(short)?, &numbers(long)?, 1.37),
            "the roof level had no effect"
        );
        Ok(())
    });
    for line in missing {
        t.look(&line);
    }
}

fn shells(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test(
        "create shell placement: from, to, center, start, sweep",
        || {
            let extruded = make(|| {
                create!(Shell {
                    profile: [(-2.0, 0.0), (2.0, 0.0)],
                    from: (x + 1.0, y + 3.0),
                    to: (x + 7.0, y + 3.0)
                })
            })?;
            covers(extruded, (x + 1.0, y + 1.0), (x + 7.0, y + 5.0), 0.3)?;

            let (cx, cy) = (x + 14.0, y + 8.0);
            let revolved = make(|| {
                create!(RevolvedShell {
                    profile: [(4.0, 0.0), (0.0, 4.0)],
                    center: (cx, cy),
                    start: PI,
                    sweep: FRAC_PI_2
                })
            })?;
            // Only the lower left quarter.
            covers(revolved, (cx - 4.0, cy - 4.0), (cx, cy), 0.6)?;

            let ruled = make(|| {
                create!(RuledShell {
                    profile: [(-2.0, 0.0), (2.0, 0.0)],
                    curves: [CurvedEdge::new(0, -0.7)],
                    end_profile: [(-3.0, 0.0), (3.0, 0.0)],
                    end_curves: [CurvedEdge::new(0, -1.1)],
                    from: (x + 1.0, y + 14.0),
                    to: (x + 7.0, y + 14.0)
                })
            })?;
            let shape = element::shell_shape(ruled)?;
            ensure!(
                shape.curves.len() == 1 && near(shape.curves[0].angle, -0.7),
                "{shape:?}"
            );
            ensure!(
                shape.end_curves.len() == 1 && near(shape.end_curves[0].angle, -1.1),
                "{shape:?}"
            );
            covers(ruled, (x + 1.0, y + 11.0), (x + 7.0, y + 17.0), 1.1)
        },
    );

    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("create shell level and thickness", || {
        let mut check = |shells: [Guid; 2], what: &str| -> Result<()> {
            // Not every kind of shell has a property that shows its level.
            remark(
                &mut missing,
                shifted(&numbers(shells[0])?, &numbers(shells[1])?, 1.37),
                &format!("the level of the {what} shell"),
            );
            remark(
                &mut missing,
                has_number(shells[1], 0.23)?,
                &format!("the thickness 0.23 of the {what} shell"),
            );
            Ok(())
        };
        let extruded = |dx: f64, level: f64| {
            make(|| {
                create!(Shell {
                    profile: [(-1.0, 0.0), (1.0, 0.0)],
                    from: (x + dx, y + 2.0),
                    to: (x + dx + 2.0, y + 2.0),
                    level: level,
                    thickness: 0.23
                })
            })
        };
        check([extruded(0.0, 1.0)?, extruded(4.0, 2.37)?], "extruded")?;
        let revolved = |dx: f64, level: f64| {
            make(|| {
                create!(RevolvedShell {
                    profile: [(1.0, 0.0), (1.0, 1.0)],
                    center: (x + dx, y + 7.0),
                    level: level,
                    thickness: 0.23
                })
            })
        };
        check([revolved(1.0, 1.0)?, revolved(5.0, 2.37)?], "revolved")?;
        let ruled = |dx: f64, level: f64| {
            make(|| {
                create!(RuledShell {
                    profile: [(-1.0, 0.0), (1.0, 0.0)],
                    end_profile: [(-1.0, 0.0), (1.0, 1.0)],
                    from: (x + dx, y + 12.0),
                    to: (x + dx + 2.0, y + 12.0),
                    level: level,
                    thickness: 0.23
                })
            })
        };
        check([ruled(0.0, 1.0)?, ruled(4.0, 2.37)?], "ruled")
    });
    for line in missing {
        t.look(&line);
    }
}

fn flat(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("2D elements read back from the drawing", || {
        let line = make(|| {
            create!(Line {
                from: (x, y),
                to: (x + 3.0, y + 1.0)
            })
        })?;
        covers(line, (x, y), (x + 3.0, y + 1.0), 0.01)?;

        let circle = make(|| {
            create!(Circle {
                center: (x + 6.0, y + 2.0),
                radius: 1.5
            })
        })?;
        let shapes = drawn(circle)?;
        ensure!(
            shapes.iter().any(|p| matches!(p.shape,
                Shape::Arc { center, radius, whole: true, .. }
                    if near2(center, (x + 6.0, y + 2.0)) && near(radius, 1.5))),
            "circle: {shapes:?}"
        );

        // A quarter from the top to the left.
        let arc = make(|| {
            create!(Arc {
                center: (x + 12.0, y + 2.0),
                radius: 1.5,
                begin: FRAC_PI_2,
                end: PI
            })
        })?;
        covers(arc, (x + 10.5, y + 2.0), (x + 12.0, y + 3.5), 0.05)?;

        let text = make(|| {
            create!(Text {
                at: (x, y + 8.0),
                content: "selftest one\nselftest two",
                size: 4.5,
                angle: 0.2
            })
        })?;
        let shapes = drawn(text)?;
        let mut all = String::new();
        for p in &shapes {
            if let Shape::Text {
                text,
                angle,
                height_mm,
                ..
            } = &p.shape
            {
                ensure!((height_mm - 4.5).abs() < 0.1, "text height {height_mm}");
                ensure!((angle - 0.2).abs() < 1e-3, "text angle {angle}");
                all.push_str(text);
            }
        }
        ensure!(
            all.contains("selftest one") && all.contains("selftest two"),
            "text: {shapes:?}"
        );

        let closed = [
            (x, y + 14.0),
            (x + 2.0, y + 14.0),
            (x + 2.0, y + 16.0),
            (x, y + 14.0),
        ];
        let polyline = make(|| create!(Polyline { points: closed }))?;
        let read = element::outline(polyline)?.outline;
        ensure!(
            read.len() == 4 && read.first() == read.last(),
            "closed polyline: {read:?}"
        );
        Ok(())
    });
}

fn associative(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("dimensions: angle, and following their elements", || {
        let upright = make(|| {
            create!(LinearDimension {
                points: [(x, y), (x + 1.0, y + 3.0)],
                through: (x + 3.0, y),
                angle: FRAC_PI_2
            })
        })?;
        ensure!(
            points(&drawn(upright)?)
                .iter()
                .any(|p| (p.0 - x - 3.0).abs() < 0.05),
            "the dimension line is not upright at x = {}",
            x + 3.0
        );

        let wall = make(|| {
            create!(Wall {
                from: (x + 6.0, y + 4.0),
                to: (x + 11.0, y + 4.0)
            })
        })?;
        let between = make(|| {
            create!(ElementDimension {
                points: [(wall, (x + 6.0, y + 4.0)), (wall, (x + 11.0, y + 4.0))],
                through: (x + 6.0, y + 2.0),
                angle: 0.0
            })
        })?;
        let across = make(|| {
            create!(WallThicknessDimension {
                wall: wall,
                through: (x + 7.0, y + 4.0)
            })
        })?;
        let (before_between, before_across) = (center(between)?, center(across)?);
        edit(|| element::move_by(&[wall], 1.5, 0.0))?;
        let (now_between, now_across) = (center(between)?, center(across)?);
        ensure!(
            (now_between.0 - before_between.0 - 1.5).abs() < 0.3,
            "the element dimension did not follow: {before_between:?} to {now_between:?}"
        );
        ensure!(
            (now_across.0 - before_across.0 - 1.5).abs() < 0.3,
            "the thickness dimension did not follow: {before_across:?} to {now_across:?}"
        );
        Ok(())
    });

    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("labels: leader, text and parent", || {
        let free = make(|| {
            create!(Label {
                at: (x + 1.0, y + 1.0),
                elbow: (x + 3.0, y + 4.0),
                end: (x + 6.0, y + 4.0)
            })
        })?;
        let (min, max) = bounds(free)?;
        ensure!(
            min.0 < x + 1.3 && min.1 < y + 1.3 && max.0 > x + 5.7 && max.1 > y + 3.7,
            "label drawn from {min:?} to {max:?}"
        );

        let wall = make(|| {
            create!(Wall {
                from: (x, y + 8.0),
                to: (x + 5.0, y + 8.0)
            })
        })?;
        let attached = make(|| {
            create!(Label {
                at: (x + 2.5, y + 8.0),
                elbow: (x + 3.0, y + 10.0),
                parent: wall
            })
        })?;
        let before = center(attached)?;
        edit(|| element::move_by(&[wall], 0.0, 2.0))?;
        let now = center(attached)?;
        ensure!(
            (now.1 - before.1 - 2.0).abs() < 0.3,
            "the label did not move with its wall: {before:?} to {now:?}"
        );

        match make(|| {
            create!(Label {
                at: (x + 10.0, y + 1.0),
                text: "selftest label"
            })
        }) {
            Ok(label) => {
                let shapes = drawn(label)?;
                ensure!(
                    shapes.iter().any(|p| matches!(&p.shape,
                        Shape::Text { text, .. } if text.contains("selftest label"))),
                    "label text: {shapes:?}"
                );
            }
            Err(error) => {
                ensure!(error.to_string().contains("text label"), "{error}");
                missing.push("the Label tool is not a text label: label text not checked".into());
            }
        }
        Ok(())
    });
    for line in missing {
        t.look(&line);
    }
}

/// Places the first library part of a kind that Archicad accepts.
fn place_one(
    kind: PartKind,
    place: impl Fn(&str) -> Result<Guid>,
) -> Result<Option<(String, Guid)>> {
    let mut failure = None;
    for part in parts(kind)?.into_iter().take(10) {
        match make(|| place(&part.name)) {
            Ok(guid) => return Ok(Some((part.name, guid))),
            Err(error) => {
                failure = Some(archicad::Error::Other(format!(
                    "placing \"{}\" (of {kind:?}, id {}): {error}",
                    part.name, part.id
                )));
            }
        }
    }
    failure.map_or(Ok(None), Err)
}

fn openings(t: &mut Tester) {
    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test(
        "create window and door: sizes, sill, position, library part",
        || {
            let wall = make(|| {
                create!(Wall {
                    from: (x, y),
                    to: (x + 16.0, y),
                    height: 3.5
                })
            })?;
            let window = make(|| {
                create!(Window {
                    wall: wall,
                    position: 2.0,
                    width: 1.37,
                    height: 1.13,
                    sill: 0.91
                })
            })?;
            let door = make(|| {
                create!(Door {
                    wall: wall,
                    position: 5.0,
                    width: 1.07,
                    height: 2.17,
                    sill: 0.19
                })
            })?;
            for (guid, width, height, sill, position) in [
                (window, 1.37, 1.13, 0.91, 2.0),
                (door, 1.07, 2.17, 0.19, 5.0),
            ] {
                ensure!(has_number(guid, width)?, "no width of {width}");
                ensure!(has_number(guid, height)?, "no height of {height}");
                remark(
                    &mut missing,
                    has_number(guid, sill)?,
                    &format!("the sill {sill}"),
                );
                let at = center(guid)?;
                ensure!(
                    (at.0 - x - position).abs() < 0.5,
                    "drawn at {at:?}, expected {position} m along the wall"
                );
            }

            let named_window = place_one(PartKind::Window, |name| {
                create!(Window {
                    wall: wall,
                    name: name,
                    position: 8.5
                })
            })?;
            let named_door = place_one(PartKind::Door, |name| {
                create!(Door {
                    wall: wall,
                    name: name,
                    position: 12.5
                })
            })?;
            for named in [named_window, named_door] {
                let Some((name, guid)) = named else {
                    missing
                        .push("no window or door part in the libraries: names not checked".into());
                    continue;
                };
                exists(guid)?;
                let shown = has_value(guid, &Value::Text(name.clone()))?;
                remark(
                    &mut missing,
                    shown,
                    &format!("the library part name \"{name}\""),
                );
            }
            Ok(())
        },
    );
    for line in missing {
        t.look(&line);
    }

    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("create skylight: size, library part, in a shell", || {
        let shell = make(|| {
            create!(Shell {
                profile: [(-3.0, 0.0), (3.0, 0.0)],
                from: (x + 1.0, y + 4.0),
                to: (x + 13.0, y + 4.0),
                level: 2.0
            })
        })?;
        let level = project::current_story()?.level + 2.0;
        let skylight = make(|| {
            create!(Skylight {
                roof: shell,
                at: (x + 3.0, y + 4.0),
                level: level,
                width: 1.37,
                height: 1.13
            })
        })?;
        exists(skylight)?;
        ensure!(has_number(skylight, 1.37)?, "no width of 1.37");
        ensure!(has_number(skylight, 1.13)?, "no height of 1.13");
        let named = place_one(PartKind::Skylight, |name| {
            create!(Skylight {
                roof: shell,
                name: name,
                at: (x + 9.0, y + 4.0),
                level: level
            })
        })?;
        match named {
            Some((_, guid)) => {
                exists(guid)?;
            }
            None => missing.push("no skylight part in the libraries".into()),
        }
        Ok(())
    });
    t.look(&format!(
        "flat shell at ({x}, {y}): two skylights, the first 1.37 x 1.13 m"
    ));
    for line in missing {
        t.look(&line);
    }
}

fn library(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("object: another library part, by name", || {
        let object = make(|| create!(Object { at: (x, y) }))?;
        let name = |guid| -> Result<String> {
            Ok(match element::info(guid)?.geometry {
                Geometry::Object { name, .. } => name,
                _ => String::new(),
            })
        };
        let first = name(object)?;
        let others: Vec<_> = parts(PartKind::Object)?
            .into_iter()
            // Archicad's own "Built-in" parts cannot be placed by hand.
            .filter(|p| p.name != first && !p.name.to_lowercase().starts_with("built-"))
            .take(20)
            .collect();
        ensure!(!others.is_empty(), "the libraries hold no other object");
        let mut failures = Vec::new();
        for part in &others {
            let changed = edit(|| {
                ObjectChange {
                    name: Some(&part.name),
                    ..Default::default()
                }
                .apply(object)
            });
            match changed {
                Ok(()) => {
                    ensure!(name(object)? == part.name, "still \"{}\"", name(object)?);
                    let placed = make(|| {
                        create!(Object {
                            name: part.name.as_str(),
                            at: (x + 6.0, y)
                        })
                    });
                    match placed {
                        Ok(placed) => {
                            ensure!(name(placed)? == part.name, "placed \"{}\"", name(placed)?);
                            return Ok(());
                        }
                        Err(error) => failures.push(format!("\"{}\": place: {error}", part.name)),
                    }
                }
                // Placing the same part tells whether the part or the change is refused.
                Err(error) => {
                    let placed = make(|| {
                        create!(Object {
                            name: part.name.as_str(),
                            at: (x + 6.0, y)
                        })
                    });
                    failures.push(format!(
                        "\"{}\" ({}): change: {error}; place: {:?}",
                        part.name,
                        part.file,
                        placed.map(|_| "ok").map_err(|e| e.to_string())
                    ));
                }
            }
        }
        ensure!(
            failures.is_empty(),
            "from \"{first}\": {}",
            failures.join(" | ")
        );
        Ok(())
    });

    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test(
        "curtain wall: level, height, line, library part panel",
        || {
            let wall = |dy: f64, level: f64, height: f64| {
                make(|| {
                    create!(CurtainWall {
                        points: [(x, y + dy), (x + 6.0, y + dy)],
                        level: level,
                        height: height
                    })
                })
            };
            let (low, high) = (wall(2.0, 0.0, 3.0)?, wall(6.0, 1.37, 4.13)?);
            let (a, b) = (numbers(low)?, numbers(high)?);
            ensure!(shifted(&a, &b, 1.13), "the height had no effect");
            remark(
                &mut missing,
                shifted(&a, &b, 1.37),
                "the curtain wall level",
            );
            let (min, max) = bounds(low)?;
            ensure!(
                (min.0 - x).abs() < 0.4 && (max.0 - x - 6.0).abs() < 0.4,
                "drawn from {min:?} to {max:?}"
            );
            ensure!(
                !curtain_wall_panel_types()?.is_empty(),
                "no panel types in the Curtain Wall tool"
            );

            let mut accepted = false;
            for part in parts(PartKind::Object)?.into_iter().take(5) {
                let made = make(|| {
                    create!(CurtainWall {
                        points: [(x, y + 10.0), (x + 3.0, y + 10.0)],
                        panels: [vec![CurtainPanel::LibraryPart(part.name.clone())]]
                    })
                });
                if let Ok(guid) = made {
                    exists(guid)?;
                    accepted = true;
                    break;
                }
            }
            if !accepted {
                missing.push(
                "no library object was accepted as a curtain wall panel: try a door panel by hand"
                    .into(),
            );
            }
            Ok(())
        },
    );
    for line in missing {
        t.look(&line);
    }
}

fn circulation(t: &mut Tester) {
    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("stair: sizes, level, curved baseline", || {
        let stair = make(|| {
            create!(Stair {
                baseline: [(x, y + 2.0), (x + 6.0, y + 2.0)],
                height: 2.97,
                width: 1.13,
                tread_depth: 0.27
            })
        })?;
        remark(
            &mut missing,
            has_number(stair, 2.97)?,
            "the stair height 2.97",
        );
        remark(
            &mut missing,
            has_number(stair, 1.13)?,
            "the stair width 1.13",
        );
        remark(
            &mut missing,
            has_number(stair, 0.27)?,
            "the tread depth 0.27",
        );
        let (min, max) = bounds(stair)?;
        ensure!(
            (max.1 - min.1 - 1.13).abs() < 0.4,
            "a 1.13 m wide stair drawn from {min:?} to {max:?}"
        );

        // Archicad may refuse a riser height, and then has to add nothing.
        let type_id = exists(stair)?.type_id;
        let before = elements(type_id)?.len();
        let risers = make(|| {
            create!(Stair {
                baseline: [(x, y + 6.0), (x + 6.0, y + 6.0)],
                height: 3.0,
                riser_height: 0.1875
            })
        });
        ensure!(elements(type_id)?.len() == before + usize::from(risers.is_ok()));
        match risers {
            Ok(guid) => {
                remark(&mut missing, has_number(guid, 0.1875)?, "the riser height");
                remark(
                    &mut missing,
                    has_value(guid, &Value::Integer(16))?,
                    "16 risers",
                );
            }
            Err(error) => missing.push(format!("Archicad refused 16 risers: {error}")),
        }

        let raised = make(|| {
            create!(Stair {
                baseline: [(x, y + 10.0), (x + 6.0, y + 10.0)],
                height: 2.97,
                width: 1.13,
                tread_depth: 0.27,
                level: 1.37
            })
        })?;
        let moved = shifted(&numbers(stair)?, &numbers(raised)?, 1.37);
        remark(&mut missing, moved, "the stair level");

        let curved = make(|| {
            create!(Stair {
                baseline: [(x, y + 16.0), (x + 6.0, y + 16.0)],
                curves: [CurvedEdge::new(0, 1.5)],
                height: 3.0,
                width: 1.0
            })
        })?;
        // The arc bulges 1.18 m below its chord.
        let (min, _) = bounds(curved)?;
        ensure!(min.1 < y + 15.0, "the baseline is not curved: {min:?}");
        Ok(())
    });
    for line in missing {
        t.look(&line);
    }

    let (x, y) = t.spot();
    let mut missing: Vec<String> = Vec::new();
    t.test("railing: height, level, curved line", || {
        let rail = |dy: f64, height: f64, level: f64| {
            make(|| {
                create!(Railing {
                    points: [(x, y + dy), (x + 6.0, y + dy)],
                    height: height,
                    level: level
                })
            })
        };
        let (first, second) = (rail(2.0, 1.0, 0.0)?, rail(5.0, 1.13, 1.37)?);
        let (a, b) = (numbers(first)?, numbers(second)?);
        remark(
            &mut missing,
            has_number(second, 1.13)?,
            "the railing height 1.13",
        );
        remark(&mut missing, shifted(&a, &b, 1.37), "the railing level");
        let (min, max) = bounds(first)?;
        ensure!(
            (min.0 - x).abs() < 0.3 && (max.0 - x - 6.0).abs() < 0.3,
            "drawn from {min:?} to {max:?}"
        );
        let curved = make(|| {
            create!(Railing {
                points: [(x, y + 10.0), (x + 6.0, y + 10.0)],
                curves: [CurvedEdge::new(0, 1.5)]
            })
        })?;
        let (min, _) = bounds(curved)?;
        ensure!(min.1 < y + 9.2, "the line is not curved: {min:?}");
        Ok(())
    });
    for line in missing {
        t.look(&line);
    }
}

fn zones_meshes_curves(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("zone: name, number, height, curved edge", || {
        let zone = make(|| {
            create!(Zone {
                at: (x + 2.0, y + 2.0),
                outline: rectangle((x, y), 4.0, 4.0),
                curves: [CurvedEdge::new(1, 0.6)],
                name: "selftest zone",
                number: "S-47",
                height: 2.37
            })
        })?;
        let shape = element::outline(zone)?;
        ensure!(
            shape.curves.len() == 1 && near(shape.curves[0].angle, 0.6),
            "{shape:?}"
        );
        for text in ["selftest zone", "S-47"] {
            ensure!(
                has_value(zone, &Value::Text(text.into()))?,
                "no property reads \"{text}\""
            );
        }
        ensure!(has_number(zone, 2.37)?, "the zone is not 2.37 high");
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("mesh: level and curved edges", || {
        let outline = |dx: f64| {
            [
                (x + dx, y, 0.0),
                (x + dx + 4.0, y, 0.5),
                (x + dx + 4.0, y + 4.0, 1.0),
            ]
        };
        let low = make(|| {
            create!(Mesh {
                outline: outline(0.0),
                curves: [CurvedEdge::new(0, 0.6)],
                level: 0.0
            })
        })?;
        let high = make(|| {
            create!(Mesh {
                outline: outline(8.0),
                level: 1.37
            })
        })?;
        let shape = element::mesh_shape(low)?;
        ensure!(
            shape.curves.len() == 1 && near(shape.curves[0].angle, 0.6),
            "{shape:?}"
        );
        ensure!(
            shifted(&numbers(low)?, &numbers(high)?, 1.37),
            "the mesh level had no effect"
        );
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("curved edges: in holes, direction, repeated corner", || {
        // Clockwise and closed by hand: both are accepted.
        let mut clockwise = rectangle((x, y), 6.0, 6.0);
        clockwise.reverse();
        clockwise.push(clockwise[0]);
        let hole = rectangle((x + 2.0, y + 2.0), 2.0, 2.0);
        let fill = make(|| {
            create!(Fill {
                outline: clockwise,
                holes: [hole.clone()],
                curves: [CurvedEdge::new(0, 0.8).in_hole(0)]
            })
        })?;
        let shape = element::outline(fill)?;
        ensure!(shape.outline.len() == 4, "{shape:?}");
        ensure!(
            shape.curves.len() == 1
                && shape.curves[0].contour == 1
                && near(shape.curves[0].angle.abs(), 0.8),
            "{shape:?}"
        );
        // Counterclockwise, a positive angle bulges outwards.
        let bulging = make(|| {
            create!(Fill {
                outline: rectangle((x + 10.0, y + 4.0), 4.0, 2.0),
                curves: [CurvedEdge::new(0, FRAC_PI_2)]
            })
        })?;
        let (min, _) = bounds(bulging)?;
        ensure!(
            min.1 < y + 3.4,
            "the arc does not bulge below its chord: {min:?}"
        );
        Ok(())
    });
}

fn every_story(t: &mut Tester) {
    let (x, y) = t.spot();
    let (u, v) = t.spot();
    t.test("create every type on a given story", || {
        with_other_story(|story| {
            let mut made: Vec<(&str, Guid)> = Vec::new();
            let mut openings: Vec<(&str, Guid)> = Vec::new();
            let result = (|| -> Result<()> {
                let mut add = |what: &'static str, create: &dyn Fn() -> Result<Guid>| {
                    let guid =
                        make(create).map_err(|e| archicad::Error::Other(format!("{what}: {e}")))?;
                    made.push((what, guid));
                    Ok::<_, archicad::Error>(guid)
                };
                let square = |dx: f64, dy: f64| rectangle((x + dx, y + dy), 2.0, 2.0);
                let wall = add("wall", &|| {
                    create!(Wall {
                        from: (x, y),
                        to: (x + 6.0, y),
                        story: story
                    })
                })?;
                add("column", &|| {
                    create!(Column {
                        at: (x + 8.0, y),
                        story: story
                    })
                })?;
                add("beam", &|| {
                    create!(Beam {
                        from: (x + 9.0, y),
                        to: (x + 12.0, y),
                        story: story
                    })
                })?;
                add("slab", &|| {
                    create!(Slab {
                        outline: square(0.0, 2.0),
                        story: story
                    })
                })?;
                add("roof", &|| {
                    create!(Roof {
                        outline: square(3.0, 2.0),
                        story: story
                    })
                })?;
                add("mesh", &|| {
                    create!(Mesh {
                        outline: [
                            (x + 6.0, y + 2.0, 0.0),
                            (x + 8.0, y + 2.0, 0.0),
                            (x + 8.0, y + 4.0, 0.0)
                        ],
                        story: story
                    })
                })?;
                add("zone", &|| {
                    create!(Zone {
                        at: (x + 10.0, y + 3.0),
                        outline: square(9.0, 2.0),
                        story: story
                    })
                })?;
                add("shell", &|| {
                    create!(Shell {
                        profile: [(-1.0, 0.0), (1.0, 0.0)],
                        from: (x, y + 6.0),
                        to: (x + 2.0, y + 6.0),
                        story: story
                    })
                })?;
                add("revolved shell", &|| {
                    create!(RevolvedShell {
                        profile: [(1.0, 0.0), (0.0, 1.0)],
                        center: (x + 5.0, y + 6.0),
                        story: story
                    })
                })?;
                add("ruled shell", &|| {
                    create!(RuledShell {
                        profile: [(-1.0, 0.0), (1.0, 0.0)],
                        end_profile: [(-1.0, 0.0), (1.0, 1.0)],
                        from: (x + 8.0, y + 6.0),
                        to: (x + 10.0, y + 6.0),
                        story: story
                    })
                })?;
                add("curtain wall", &|| {
                    create!(CurtainWall {
                        points: [(x, y + 9.0), (x + 4.0, y + 9.0)],
                        story: story
                    })
                })?;
                add("stair", &|| {
                    create!(Stair {
                        baseline: [(x + 6.0, y + 9.0), (x + 12.0, y + 9.0)],
                        height: 3.0,
                        story: story
                    })
                })?;
                add("railing", &|| {
                    create!(Railing {
                        points: [(x, y + 12.0), (x + 4.0, y + 12.0)],
                        story: story
                    })
                })?;
                add("object", &|| {
                    create!(Object {
                        at: (x + 6.0, y + 12.0),
                        story: story
                    })
                })?;
                add("line", &|| {
                    create!(Line {
                        from: (x + 8.0, y + 12.0),
                        to: (x + 9.0, y + 12.0),
                        story: story
                    })
                })?;
                add("polyline", &|| {
                    create!(Polyline {
                        points: [(x + 10.0, y + 12.0), (x + 11.0, y + 13.0)],
                        story: story
                    })
                })?;
                add("arc", &|| {
                    create!(Arc {
                        center: (x + 13.0, y + 12.0),
                        radius: 0.5,
                        end: PI,
                        story: story
                    })
                })?;
                add("circle", &|| {
                    create!(Circle {
                        center: (x + 15.0, y + 12.0),
                        radius: 0.5,
                        story: story
                    })
                })?;
                add("fill", &|| {
                    create!(Fill {
                        outline: square(0.0, 14.0),
                        story: story
                    })
                })?;
                add("text", &|| {
                    create!(Text {
                        at: (x + 4.0, y + 15.0),
                        content: "story",
                        story: story
                    })
                })?;
                add("label", &|| {
                    create!(Label {
                        at: (x + 8.0, y + 15.0),
                        story: story
                    })
                })?;
                add("linear dimension", &|| {
                    create!(LinearDimension {
                        points: [(u, v), (u + 3.0, v)],
                        through: (u, v + 1.0),
                        story: story
                    })
                })?;
                add("wall thickness dimension", &|| {
                    create!(WallThicknessDimension {
                        wall: wall,
                        through: (x + 3.0, y),
                        story: story
                    })
                })?;
                add("element dimension", &|| {
                    create!(ElementDimension {
                        points: [(wall, (x, y)), (wall, (x + 6.0, y))],
                        through: (x, y - 1.5),
                        story: story
                    })
                })?;
                // These have no story of their own and take the wall's.
                openings.push((
                    "window",
                    make(|| {
                        create!(Window {
                            wall: wall,
                            position: 1.5
                        })
                    })?,
                ));
                openings.push((
                    "door",
                    make(|| {
                        create!(Door {
                            wall: wall,
                            position: 4.0
                        })
                    })?,
                ));
                let mut wrong = Vec::new();
                for &(what, guid) in made.iter().chain(&openings) {
                    let found = element::info(guid)?.story;
                    if found != story {
                        wrong.push(format!("{what} on {found}"));
                    }
                }
                ensure!(wrong.is_empty(), "expected story {story}: {wrong:?}");
                Ok(())
            })();
            // Best effort: openings and attached dimensions go with their wall.
            for &(_, guid) in made.iter().rev() {
                let _ = edit(|| archicad::delete(&[guid]));
            }
            result
        })
    });
}

//! Errors and GUIDs, and what creating refuses.
use std::collections::HashSet;

use archicad::commands;
use archicad::element;
use archicad::{
    CurtainPanel, CurvedEdge, Error, Guid, RailingPattern, Result, StairTurn, create, elements,
    selection,
};

use super::readback::edit;
use super::{exists, make, rectangle};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    errors(t);
    guids(t);
    creation(t);
}

fn errors(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("errors from Archicad, the C++ side and the library", || {
        let Err(api) = element::info(Guid::NULL) else {
            ensure!(false, "a null guid could be read");
            return Ok(());
        };
        let (Error::Api(code), Some(name)) = (&api, api.name()) else {
            ensure!(false, "not a named DevKit error: {api:?}");
            return Ok(());
        };
        let text = api.to_string();
        ensure!(
            name.starts_with("APIERR_") && text.contains(name) && text.contains(&code.to_string()),
            "{text}"
        );
        ensure!(Error::Api(-2130313112).name() == Some("APIERR_BADPARS"));
        ensure!(Error::Api(-7004).name() == Some("Cancel"));
        ensure!(Error::Api(-1).name().is_none());
        ensure!(Error::Api(-1).to_string() == "Archicad error -1");
        ensure!(Error::Other("x".into()).name().is_none());
        ensure!(Error::NoHost.to_string() == "not running inside Archicad");
        let boxed: Box<dyn std::error::Error> = Box::new(api.clone());
        ensure!(boxed.to_string() == text);

        let column = make(|| create!(Column { at: (x, y) }))?;
        let type_id = exists(column)?.type_id;
        // Raised by the C++ side.
        let window = make(|| {
            create!(Window {
                wall: column,
                position: 1.0
            })
        });
        ensure!(
            matches!(&window, Err(Error::Other(m)) if m.contains("wall")),
            "{window:?}"
        );

        let before = elements(type_id)?.len();
        let outside = create!(Column { at: (x + 2.0, y) });
        ensure!(
            outside.as_ref().err().and_then(Error::name).is_some(),
            "creating outside an undo step: {outside:?}"
        );
        ensure!(elements(type_id)?.len() == before);
        ensure!(edit(|| Err(Error::Api(-1))) == Err(Error::Api(-1)));
        Ok(())
    });
}

fn guids(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("guids: text, equality, as Archicad writes them", || {
        ensure!(Guid::default() == Guid::NULL);
        ensure!(Guid::NULL.to_string() == "00000000-0000-0000-0000-000000000000");
        let first = make(|| create!(Column { at: (x, y) }))?;
        let second = make(|| create!(Column { at: (x + 2.0, y) }))?;
        ensure!(first != second && first != Guid::NULL);
        ensure!(HashSet::from([first, second, first]).len() == 2);
        ensure!(format!("{first:?}") == first.to_string());
        let before = selection()?;
        element::select(&[first])?;
        let reply = commands::execute("API.GetSelectedElements", "");
        element::select(&before)?;
        match reply {
            Ok(reply) => ensure!(
                reply.to_uppercase().contains(&first.to_string()),
                "{first} is not in {reply}"
            ),
            // Archicad 28 and older cannot run commands.
            Err(Error::Other(message)) if message.contains("needs Archicad 29") => {}
            Err(error) => return Err(error),
        }
        Ok(())
    });
}

/// Notes a creation that did not fail with the library's own kind of error.
fn invalid(accepted: &mut Vec<String>, what: &str, create: impl FnOnce() -> Result<Guid>) {
    match make(create) {
        Err(Error::Other(_)) => {}
        other => accepted.push(format!("{what}: {other:?}")),
    }
}

fn creation(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("create refuses bad outlines", || {
        let slab = make(|| {
            create!(Slab {
                outline: rectangle((x + 8.0, y), 2.0, 2.0)
            })
        })?;
        let type_id = exists(slab)?.type_id;
        let before = elements(type_id)?.len();
        let square = || rectangle((x, y), 2.0, 2.0);
        let mut bad = Vec::new();
        invalid(&mut bad, "two corners", || {
            create!(Slab {
                outline: [(x, y), (x + 1.0, y)]
            })
        });
        invalid(&mut bad, "a NaN corner", || {
            create!(Slab {
                outline: [(x, y), (x + 1.0, y), (f64::NAN, y)]
            })
        });
        for (what, curve) in [
            ("an edge that does not exist", CurvedEdge::new(4, 1.0)),
            (
                "a hole that does not exist",
                CurvedEdge::new(0, 1.0).in_hole(0),
            ),
            ("an arc of angle 0", CurvedEdge::new(0, 0.0)),
            ("an arc beyond a turn", CurvedEdge::new(0, 7.0)),
        ] {
            invalid(&mut bad, what, || {
                create!(Slab {
                    outline: square(),
                    curves: [curve]
                })
            });
        }
        invalid(&mut bad, "an edge curved twice", || {
            create!(Slab {
                outline: square(),
                curves: [CurvedEdge::new(0, 1.0), CurvedEdge::new(0, 0.5)]
            })
        });
        invalid(&mut bad, "a polyline of one point", || {
            create!(Polyline { points: [(x, y)] })
        });
        invalid(&mut bad, "zone holes without outline", || {
            create!(Zone {
                at: (x, y),
                holes: [square()]
            })
        });
        ensure!(bad.is_empty(), "{bad:?}");
        ensure!(elements(type_id)?.len() == before);
        // An automatic zone with no room around it is not tried: Archicad shows a warning
        // that only the user can close.
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("create refuses bad sizes and names", || {
        let wall = make(|| {
            create!(Wall {
                from: (x, y),
                to: (x + 5.0, y)
            })
        })?;
        let curtain = [(x, y + 3.0), (x + 3.0, y + 3.0)];
        let line = [(x, y + 6.0), (x + 4.0, y + 6.0)];
        let corner = [(x, y + 9.0), (x + 4.0, y + 9.0), (x + 4.0, y + 13.0)];
        let mut bad = Vec::new();

        invalid(&mut bad, "negative curtain wall height", || {
            create!(CurtainWall {
                points: curtain,
                height: -1.0
            })
        });
        invalid(&mut bad, "NaN curtain wall level", || {
            create!(CurtainWall {
                points: curtain,
                level: f64::NAN
            })
        });
        invalid(&mut bad, "column of width 0", || {
            create!(CurtainWall {
                points: curtain,
                column_widths: [0.0]
            })
        });
        invalid(&mut bad, "row of height 0", || {
            create!(CurtainWall {
                points: curtain,
                row_heights: [0.0]
            })
        });
        invalid(&mut bad, "empty row of panels", || {
            create!(CurtainWall {
                points: curtain,
                panels: [Vec::new()]
            })
        });
        for name in ["", "no such panel 4711"] {
            invalid(&mut bad, &format!("panel type \"{name}\""), || {
                create!(CurtainWall {
                    points: curtain,
                    panels: [vec![CurtainPanel::Type(name.into())]]
                })
            });
        }

        invalid(&mut bad, "stair height 0", || {
            create!(Stair {
                baseline: line,
                height: 0.0
            })
        });
        invalid(&mut bad, "negative stair width", || {
            create!(Stair {
                baseline: line,
                width: -1.0
            })
        });
        invalid(&mut bad, "riser height 0", || {
            create!(Stair {
                baseline: line,
                riser_height: 0.0
            })
        });
        invalid(&mut bad, "tread depth 0", || {
            create!(Stair {
                baseline: line,
                tread_depth: 0.0
            })
        });
        invalid(&mut bad, "infinite stair level", || {
            create!(Stair {
                baseline: line,
                level: f64::INFINITY
            })
        });
        invalid(&mut bad, "0 steps", || {
            create!(Stair {
                baseline: line,
                step_count: 0u32
            })
        });
        invalid(&mut bad, "steps that do not add up", || {
            create!(Stair {
                baseline: line,
                height: 3.0,
                step_count: 10u32,
                riser_height: 0.2
            })
        });
        invalid(&mut bad, "a turn without corner", || {
            create!(Stair {
                baseline: line,
                turns: [StairTurn::Landing]
            })
        });
        invalid(&mut bad, "too many turns", || {
            create!(Stair {
                baseline: corner,
                turns: [StairTurn::Landing, StairTurn::Winder]
            })
        });
        invalid(&mut bad, "a landing on a missing edge", || {
            create!(Stair {
                baseline: line,
                landings: [1usize]
            })
        });
        invalid(&mut bad, "a landing of 0 steps", || {
            create!(Stair {
                baseline: corner,
                turns: [StairTurn::DividedLandingSteps(0)]
            })
        });

        invalid(&mut bad, "negative railing height", || {
            create!(Railing {
                points: line,
                height: -1.0
            })
        });
        invalid(&mut bad, "handrail height 0", || {
            create!(Railing {
                points: line,
                handrail_height: 0.0
            })
        });
        invalid(&mut bad, "negative rail height", || {
            create!(Railing {
                points: line,
                rail_height: -1.0
            })
        });
        invalid(&mut bad, "NaN post offset", || {
            create!(Railing {
                points: line,
                post_offset: f64::NAN
            })
        });
        invalid(&mut bad, "inner post gap 0", || {
            create!(Railing {
                points: line,
                inner_post_gap: 0.0
            })
        });
        invalid(&mut bad, "3 inner posts", || {
            create!(Railing {
                points: line,
                inner_posts: 3u8
            })
        });
        for pattern in [
            RailingPattern::Divisions(0),
            RailingPattern::Length(0.0),
            RailingPattern::AtMost(-1.0),
        ] {
            invalid(&mut bad, &format!("{pattern:?}"), || {
                create!(Railing {
                    points: line,
                    pattern: pattern
                })
            });
        }

        invalid(&mut bad, "a revolved profile across its axis", || {
            create!(RevolvedShell {
                profile: [(-1.0, 0.0), (1.0, 1.0)],
                center: (x, y)
            })
        });
        invalid(&mut bad, "a shell of no length", || {
            create!(Shell {
                profile: [(-1.0, 0.0), (1.0, 0.0)],
                from: (x, y),
                to: (x, y)
            })
        });
        invalid(&mut bad, "an empty text", || create!(Text { at: (x, y) }));
        invalid(&mut bad, "a dimension of one point", || {
            create!(LinearDimension {
                points: [(x, y)],
                through: (x, y)
            })
        });
        invalid(&mut bad, "a dimension of one spot", || {
            create!(LinearDimension {
                points: [(x, y), (x, y + 1.0)],
                through: (x, y),
                angle: 0.0
            })
        });
        invalid(&mut bad, "an element dimension of one point", || {
            create!(ElementDimension {
                points: [(wall, (x, y))],
                through: (x, y)
            })
        });
        invalid(&mut bad, "an unknown object", || {
            create!(Object {
                name: "no such part 4711",
                at: (x, y)
            })
        });
        invalid(&mut bad, "an unknown window", || {
            create!(Window {
                wall: wall,
                name: "no such part 4711",
                position: 2.0
            })
        });
        invalid(&mut bad, "an unknown door", || {
            create!(Door {
                wall: wall,
                name: "no such part 4711",
                position: 2.0
            })
        });
        invalid(&mut bad, "a skylight in a wall", || {
            create!(Skylight {
                roof: wall,
                at: (x + 2.0, y)
            })
        });
        ensure!(bad.is_empty(), "{bad:?}");

        ensure!(
            make(|| create!(Door {
                wall: Guid::NULL,
                position: 1.0
            }))
            .is_err()
        );
        let curved = make(|| {
            create!(Wall {
                from: (x, y + 16.0),
                to: (x + 4.0, y + 16.0)
            })
        })?;
        edit(|| {
            element::WallChange {
                arc_angle: Some(1.0),
                ..Default::default()
            }
            .apply(curved)
        })?;
        ensure!(
            make(|| create!(WallThicknessDimension {
                wall: curved,
                through: (x + 2.0, y + 16.0)
            }))
            .is_err(),
            "the thickness of a curved wall was dimensioned"
        );
        ensure!(
            make(|| create!(Wall {
                from: (x, y + 18.0),
                to: (x + 2.0, y + 18.0),
                story: 999i16
            }))
            .is_err(),
            "a story that does not exist was accepted"
        );
        Ok(())
    });
}

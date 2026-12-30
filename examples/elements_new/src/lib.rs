//! The element types beyond walls, columns and objects. Click where each should go.
use archicad::{CurvedEdge, Result, create, input, undoable};
use std::f64::consts::PI;

archicad::menu_addon! {
    "house" => house,
    "frame" => frame,
    "zone" => zone,
    "drawing" => drawing,
    "terrain" => terrain,
    "vault" => vault,
    "annotate" => annotate,
    "shells" => shells,
    "assemblies" => assemblies,
    "measure" => measure,
}

/// The corners of a rectangle, from its lower left one.
fn rectangle((x, y): (f64, f64), width: f64, depth: f64) -> [(f64, f64); 4] {
    [
        (x, y),
        (x + width, y),
        (x + width, y + depth),
        (x, y + depth),
    ]
}

/// A slab, four walls with a door and a window, and a roof with a skylight.
fn house() -> Result<()> {
    let Some(corner) = input::point("Lower left corner of the house")? else {
        return Ok(()); // Esc
    };
    let corners = rectangle(corner, 6.0, 4.0);
    let mut roof = None;
    undoable!("Create house", {
        create!(Slab { outline: corners })?;
        let mut walls = Vec::new();
        for (i, &from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()];
            walls.push(create!(Wall {
                from: from,
                to: to,
                height: 3.0
            })?);
        }
        create!(Door {
            wall: walls[0],
            position: 1.5
        })?;
        create!(Window {
            wall: walls[0],
            position: 4.0,
            width: 1.2,
            sill: 0.9
        })?;
        roof = Some(create!(Roof {
            outline: corners,
            level: 3.0,
            slope: 30f64.to_radians(),
            overhang: 0.4
        })?);
    })?;
    let Some(roof) = roof else { return Ok(()) };
    // Its own undo step: if it fails, the house stays.
    undoable!("Add skylight", {
        create!(Skylight {
            roof: roof,
            at: (corner.0 + 3.0, corner.1 + 1.0),
            level: 3.6
        })?;
    })
}

/// Two columns carrying a beam.
fn frame() -> Result<()> {
    let Some((from, to)) = input::line("First column", "Second column")? else {
        return Ok(());
    };
    undoable!("Create frame", {
        for at in [from, to] {
            create!(Column {
                at: at,
                height: 3.0
            })?;
        }
        create!(Beam {
            from: from,
            to: to,
            level: 3.3
        })?;
    })
}

/// A zone in the room whose walls surround the clicked point.
fn zone() -> Result<()> {
    let Some(at) = input::point("A point inside a closed room")? else {
        return Ok(());
    };
    undoable!("Create zone", {
        create!(Zone {
            at: at,
            name: "Office",
            number: "1"
        })?;
    })
}

fn drawing() -> Result<()> {
    let Some((x, y)) = input::point("Where to draw")? else {
        return Ok(());
    };
    undoable!("Draw 2D elements", {
        create!(Line {
            from: (x, y),
            to: (x + 2.0, y)
        })?;
        create!(Polyline {
            points: [(x, y + 1.0), (x + 1.0, y + 2.0), (x + 2.0, y + 1.0)],
            curves: [CurvedEdge::new(1, -PI / 3.0)]
        })?;
        create!(Circle {
            center: (x + 4.0, y + 1.0),
            radius: 1.0
        })?;
        create!(Arc {
            center: (x + 7.0, y),
            radius: 1.0,
            end: std::f64::consts::PI
        })?;
        // A fill with a rounded side and a hole.
        create!(Fill {
            outline: rectangle((x + 9.0, y), 2.0, 2.0),
            holes: [rectangle((x + 9.5, y + 0.5), 1.0, 1.0).to_vec()],
            curves: [CurvedEdge::new(1, PI)]
        })?;
        create!(Text {
            at: (x, y - 1.0),
            content: "Drawn from Rust"
        })?;
    })
}

/// A terrain mesh with a slope and one rounded side.
fn terrain() -> Result<()> {
    let Some((x, y)) = input::point("Lower left corner of the terrain")? else {
        return Ok(());
    };
    undoable!("Create terrain", {
        create!(Mesh {
            outline: [
                (x, y, 0.0),
                (x + 10.0, y, 1.0),
                (x + 10.0, y + 8.0, 2.5),
                (x, y + 8.0, 0.5),
            ],
            curves: [CurvedEdge::new(1, PI / 3.0)]
        })?;
    })
}

/// A barrel vault: a half circle extruded as a shell.
fn vault() -> Result<()> {
    let Some((from, to)) = input::line("Start of the vault", "End of the vault")? else {
        return Ok(());
    };
    undoable!("Create vault", {
        create!(Shell {
            profile: [(-2.0, 0.0), (2.0, 0.0)],
            curves: [CurvedEdge::new(0, -PI)],
            from: from,
            to: to,
            level: 3.0
        })?;
    })
}

/// A dimension between two points, and a label at the second.
fn annotate() -> Result<()> {
    let Some((from, to)) = input::line("First point", "Second point")? else {
        return Ok(());
    };
    undoable!("Annotate", {
        create!(LinearDimension {
            points: [from, to],
            through: (from.0, from.1 - 1.0)
        })?;
        create!(Label { at: to })?;
    })
}

/// A dome made by revolving a quarter circle, and a ruled canopy beside it.
fn shells() -> Result<()> {
    let Some((x, y)) = input::point("Center of the dome")? else {
        return Ok(());
    };
    undoable!("Create shells", {
        create!(RevolvedShell {
            profile: [(3.0, 0.0), (0.0, 3.0)],
            curves: [CurvedEdge::new(0, PI / 2.0)],
            center: (x, y)
        })?;
        create!(RuledShell {
            profile: [(-2.0, 0.0), (2.0, 0.0)],
            curves: [CurvedEdge::new(0, -PI / 2.0)],
            end_profile: [(-3.0, 0.0), (3.0, 1.0)],
            from: (x + 6.0, y),
            to: (x + 12.0, y),
            level: 2.5
        })?;
    })
}

/// A curtain wall, a stair and a railing, each along its own line.
fn assemblies() -> Result<()> {
    let Some((x, y)) = input::point("Where to build")? else {
        return Ok(());
    };
    // One undo step each: Archicad can refuse one without losing the others.
    undoable!("Create curtain wall", {
        create!(CurtainWall {
            points: [(x, y), (x + 6.0, y), (x + 9.0, y + 3.0)],
            height: 6.0,
            column_widths: [1.2],
            row_heights: [2.2, 0.8]
        })?;
    })?;
    undoable!("Create stair", {
        create!(Stair {
            baseline: [(x, y + 5.0), (x + 5.0, y + 5.0)],
            height: 3.0,
            width: 1.2,
            tread_depth: 0.28
        })?;
    })?;
    undoable!("Create railing", {
        create!(Railing {
            points: [(x, y + 8.0), (x + 4.0, y + 8.0), (x + 6.0, y + 10.0)],
            height: 1.1
        })?;
    })
}

/// Dimensions that follow what they measure: a wall's thickness and two objects.
fn measure() -> Result<()> {
    let Some((from, to)) = input::line("Start of the wall", "End of the wall")? else {
        return Ok(());
    };
    let middle = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    undoable!("Measured wall", {
        let wall = create!(Wall { from: from, to: to })?;
        create!(WallThicknessDimension {
            wall: wall,
            through: middle
        })?;
    })?;
    let apart = [(from.0, from.1 - 2.0), (from.0 + 3.0, from.1 - 2.0)];
    undoable!("Measured objects", {
        let first = create!(Object { at: apart[0] })?;
        let second = create!(Object { at: apart[1] })?;
        create!(ObjectDimension {
            points: [(first, apart[0]), (second, apart[1])],
            through: (from.0, from.1 - 3.0)
        })?;
    })
}

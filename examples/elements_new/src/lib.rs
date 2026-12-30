//! The element types beyond walls, columns and objects. Click where each should go.
use archicad::{Result, create, input, undoable};

archicad::menu_addon! {
    "house" => house,
    "frame" => frame,
    "zone" => zone,
    "drawing" => drawing,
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

/// A slab, four walls with a door and a window, and a roof.
fn house() -> Result<()> {
    let Some(corner) = input::point("Lower left corner of the house")? else {
        return Ok(()); // Esc
    };
    let corners = rectangle(corner, 6.0, 4.0);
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
        create!(Roof {
            outline: corners,
            level: 3.0,
            slope: 30f64.to_radians(),
            overhang: 0.4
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
            points: [(x, y + 1.0), (x + 1.0, y + 2.0), (x + 2.0, y + 1.0)]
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
        create!(Fill {
            outline: rectangle((x + 9.0, y), 2.0, 2.0)
        })?;
        create!(Text {
            at: (x, y - 1.0),
            content: "Drawn from Rust"
        })?;
    })
}

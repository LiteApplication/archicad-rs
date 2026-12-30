//! New elements. Lengths are in metres; what you leave out comes from the tool's settings.
use archicad::{Result, create, input, project, undoable};

archicad::menu_addon! {
    "wall" => draw_wall,
    "room" => room,
    "object" => object,
    "chairs" => chairs,
}

/// A wall between two clicked points.
fn draw_wall() -> Result<()> {
    let Some((from, to)) = input::line("Start of the wall", "End of the wall")? else {
        return Ok(()); // Esc
    };
    undoable!("Draw wall", { create!(Wall { from: from, to: to })? })
}

/// Four walls and a column in the middle, from a clicked corner, undone in one step.
/// They go on the story shown on the floor plan.
fn room() -> Result<()> {
    let Some((x, y)) = input::point("Lower left corner of the room")? else {
        return Ok(());
    };
    let story = project::current_story()?.index;
    let corners = [(0.0, 0.0), (5.0, 0.0), (5.0, 4.0), (0.0, 4.0)].map(|(dx, dy)| (x + dx, y + dy));
    undoable!("Create room", {
        for (i, &from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % corners.len()];
            create!(Wall {
                from: from,
                to: to,
                height: 3.0,
                story: story
            })?;
        }
        create!(Column {
            at: (x + 2.5, y + 2.0),
            height: 3.0,
            story: story
        })?;
    })
}

/// Whatever the Object tool is currently set to.
fn object() -> Result<()> {
    undoable!("Place object", { create!(Object { at: (1.0, 1.0) })? })
}

/// A library object by name. Names depend on the libraries loaded and their language:
/// use one shown in your Object tool.
fn chairs() -> Result<()> {
    undoable!("Place chairs", {
        for i in 0..4 {
            create!(Object {
                name: "Chair 01",
                at: (f64::from(i), 0.0),
                angle: std::f64::consts::PI,
            })?;
        }
    })
}

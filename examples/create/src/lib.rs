//! New elements. Lengths are in metres; what you leave out comes from the tool's settings.
use archicad::{
    CurtainPanel, RailingPattern, Result, StairTurn, Winder, WinderMethod, create,
    curtain_wall_panel_types, input, project, undoable,
};

archicad::menu_addon! {
    "wall" => draw_wall,
    "room" => room,
    "object" => object,
    "chairs" => chairs,
    "stair" => stair,
    "facade" => facade,
    "measured" => measured,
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

/// A U-shaped stair with a landing and a winder corner, and a railing beside it.
fn stair() -> Result<()> {
    undoable!("Stair with a railing", {
        create!(Stair {
            baseline: [(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0)],
            turns: [
                StairTurn::Landing,
                StairTurn::Winders(Winder {
                    method: WinderMethod::SinglePoint,
                    steps: Some((2, 2)),
                }),
            ],
            height: 3.0,
            width: 1.0
        })?;
        create!(Railing {
            points: [(0.0, -1.0), (4.0, -1.0)],
            height: 1.0,
            handrail: true,
            handrail_height: 0.9,
            posts: true,
            pattern: RailingPattern::AtMost(1.5),
            inner_posts: 1u8
        })?;
    })
}

/// A curtain wall with every other panel left out, in the Curtain Wall tool's first panel
/// type.
fn facade() -> Result<()> {
    let Some(name) = curtain_wall_panel_types()?.into_iter().next() else {
        return archicad::alert!("Facade", "The Curtain Wall tool has no panel types");
    };
    let panel = CurtainPanel::Type(name);
    undoable!("Facade", {
        create!(CurtainWall {
            points: [(0.0, 5.0), (8.0, 5.0)],
            height: 4.0,
            column_widths: [1.0],
            row_heights: [1.0],
            panels: [
                vec![panel.clone(), CurtainPanel::Empty],
                vec![CurtainPanel::Empty, panel.clone()],
            ]
        })?;
    })
}

/// A wall with dimensions that follow its ends and a column beside it.
fn measured() -> Result<()> {
    undoable!("Measured wall", {
        let wall = create!(Wall { to: (5.0, 0.0) })?;
        let column = create!(Column { at: (7.0, 0.0) })?;
        create!(ElementDimension {
            points: [(wall, (0.0, 0.0)), (wall, (5.0, 0.0)), (column, (7.0, 0.0))],
            through: (0.0, -1.5)
        })?;
    })
}

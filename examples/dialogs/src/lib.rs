//! A modal dialog that asks for the values of a wall, and a palette that stays open.
use archicad::dialogs::{self, Dialog, Palette};
use archicad::{Result, alert, create, undoable};

archicad::menu_addon! {
    "dialog" => ask_and_create,
    "palette" => show_palette,
}

const PALETTE: &str = "Wall tools";

fn ask_and_create() -> Result<()> {
    let Some(answer) = Dialog::new("Create a wall")
        .note("The wall starts at the origin and runs along X.")
        .text("Undo name", "Create a wall")
        .number("Length (m)", 5.0)
        .number("Height (m)", 3.0)
        .choice("Thickness", &["Thin (0.1 m)", "Thick (0.3 m)"], 1)
        .checkbox("Show a message afterwards", true)
        .buttons(&["Create", "Cancel"])
        .show()?
    else {
        return Ok(());
    };

    let length = answer.number("Length (m)").unwrap_or(5.0);
    let height = answer.number("Height (m)").unwrap_or(3.0);
    let thickness = if answer.choice("Thickness") == Some(0) {
        0.1
    } else {
        0.3
    };
    let name = answer.text("Undo name").unwrap_or("Create a wall");
    undoable(name, || {
        create!(Wall {
            to: (length, 0.0),
            height: height,
            thickness: thickness,
        })?;
        Ok(())
    })?;

    if answer.checked("Show a message afterwards") == Some(true) {
        alert!("Done", "A wall of {length} m was created.")?;
    }
    Ok(())
}

fn show_palette() -> Result<()> {
    let mut clicks = 0;
    Palette::new(PALETTE)
        .button("Count the selection", move || {
            clicks += 1;
            alert!(
                "Selection",
                "{} element(s) selected (asked {clicks} times)",
                archicad::selection()?.len()
            )
        })
        .button("Create a wall...", ask_and_create)
        .button("Close", || dialogs::hide_palette(PALETTE))
        .show()
}

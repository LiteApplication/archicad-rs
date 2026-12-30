//! Popups: a message, a yes/no question, and a choice between buttons.
use archicad::{Result, alert, confirm, input, project, undoable};

archicad::menu_addon! {
    "message" => || alert!("Message", "Hello from Rust"),
    "delete" => delete_selection,
    "choose" => pick_and_choose,
}

fn delete_selection() -> Result<()> {
    let selected = archicad::selection()?;
    if selected.is_empty() {
        return alert!("Delete", "Select something first");
    }
    if confirm!("Delete", "Delete {} element(s)?", selected.len())? {
        undoable!("Delete selection", { archicad::delete(&selected)? })?;
    }
    Ok(())
}

/// Click an element, then say what should happen to it.
fn pick_and_choose() -> Result<()> {
    let Some(element) = input::element("Pick an element")? else {
        return Ok(()); // Esc
    };
    let buttons = ["Nothing", "Delete it", "Move to layer Rust"];
    match archicad::choose("Element", "What should happen to it?", &buttons)? {
        1 => undoable!("Delete element", { archicad::delete(&[element])? }),
        2 => {
            let layer = project::ensure_layer("Rust")?;
            undoable!("Move to layer", {
                project::move_to_layer(&[element], &layer)?
            })
        }
        _ => Ok(()),
    }
}

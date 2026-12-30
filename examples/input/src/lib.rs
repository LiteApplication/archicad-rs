//! Asking the user to click in the model. Esc cancels at any prompt.
use archicad::{Result, confirm, create, input, undoable};

archicad::menu_addon! {
    "wall" => wall,
    "chain" => chain,
    "column" => column,
    "delete" => delete,
}

/// One wall between two clicked points.
fn wall() -> Result<()> {
    let Some((from, to)) = input::line("Start of the wall", "End of the wall")? else {
        return Ok(());
    };
    undoable!("Draw wall", { create!(Wall { from: from, to: to })? })
}

/// Walls end to end until Esc. Each one is its own undo step.
fn chain() -> Result<()> {
    let Some(mut from) = input::point("Start of the first wall")? else {
        return Ok(());
    };
    while let Some(to) = input::line_from("Next corner (Esc to finish)", from)? {
        undoable!("Draw wall", { create!(Wall { from: from, to: to })? })?;
        from = to;
    }
    Ok(())
}

fn column() -> Result<()> {
    let Some(at) = input::point("Where should the column go?")? else {
        return Ok(());
    };
    undoable!("Place column", { create!(Column { at: at })? })
}

fn delete() -> Result<()> {
    let Some(element) = input::element("Click the element to delete")? else {
        return Ok(());
    };
    if confirm!("Delete", "Delete the element you clicked?")? {
        undoable!("Delete element", { archicad::delete(&[element])? })?;
    }
    Ok(())
}

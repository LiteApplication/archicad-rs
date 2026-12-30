//! Stories and layers.
use archicad::{Result, alert, project, undoable};

archicad::menu_addon! {
    "stories" => stories,
    "layers" => layers,
    "move" => move_selection,
}

/// How many lines still fit in a message box.
const LINES: usize = 25;

fn stories() -> Result<()> {
    let current = project::current_story()?;
    let lines: Vec<String> = project::stories()?
        .iter()
        .map(|s| {
            let mark = if s.index == current.index {
                "  (current)"
            } else {
                ""
            };
            format!("{}  {}  {:+.2} m{mark}", s.index, s.name, s.level)
        })
        .collect();
    alert!("Stories", "{}", lines.join("\n"))
}

fn layers() -> Result<()> {
    let layers = project::layers()?;
    let mut lines: Vec<String> = layers
        .iter()
        .map(|l| {
            let hidden = if l.hidden { "  (hidden)" } else { "" };
            let locked = if l.locked { "  (locked)" } else { "" };
            format!("{}  {}{hidden}{locked}", l.index, l.name)
        })
        .collect();
    // The whole list goes to the report window.
    for line in &lines {
        archicad::report(line)?;
    }
    if lines.len() > LINES {
        lines.truncate(LINES);
        lines.push("... the rest is in the report window".into());
    }
    alert!(
        "Layers",
        "{} layer(s)\n\n{}",
        layers.len(),
        lines.join("\n")
    )
}

fn move_selection() -> Result<()> {
    let selected = archicad::selection()?;
    if selected.is_empty() {
        return alert!("Move to layer", "Select some elements first.");
    }
    let layer = project::ensure_layer("Rust")?;
    undoable!("Move to layer", {
        project::move_to_layer(&selected, &layer)?
    })?;
    alert!(
        "Move to layer",
        "{} element(s) are now on layer \"{}\".",
        selected.len(),
        layer.name
    )
}

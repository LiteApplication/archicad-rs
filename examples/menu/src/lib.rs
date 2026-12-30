//! Menu items: each id in Cargo.toml runs one function.
use archicad::{Result, alert, element, project, properties, report};

archicad::menu_addon! {
    "selection" => count_selection,
    "report" => report_selection,
    "about" => || alert!("About", "An Archicad add-on written in Rust"),
}

fn count_selection() -> Result<()> {
    alert!(
        "Selection",
        "{} element(s) selected",
        archicad::selection()?.len()
    )
}

fn report_selection() -> Result<()> {
    let layers = project::layers()?;
    for guid in archicad::selection()? {
        let info = element::info(guid)?;
        let layer = layers
            .iter()
            .find(|layer| layer.index == info.layer)
            .map_or("?", |layer| &layer.name);
        // Built-in property names follow the language of Archicad: these are the English ones.
        let id = match properties::find(guid, "ID and Categories", "Element ID") {
            Ok(property) => properties::display(guid, property.id)?,
            Err(_) => String::new(),
        };
        report!("selected: {guid}, layer \"{layer}\", ID \"{id}\"")?;
    }
    Ok(())
}

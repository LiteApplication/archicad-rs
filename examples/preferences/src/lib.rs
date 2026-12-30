//! Preferences: bytes Archicad keeps for the add-on, with a version number for their layout.
use archicad::{Result, alert, preferences};

/// Changes when the layout of the stored bytes does.
const VERSION: i32 = 1;

archicad::menu_addon! {
    "count" => count,
    "reset" => || preferences::save(VERSION, &0u32.to_le_bytes()),
}

fn count() -> Result<()> {
    let runs = stored()?.saturating_add(1);
    preferences::save(VERSION, &runs.to_le_bytes())?;
    alert!("Preferences", "Run {runs} of this command")
}

/// The stored count, or 0 if there is none this version of the add-on can read.
fn stored() -> Result<u32> {
    Ok(preferences::load()?
        .filter(|saved| saved.version == VERSION)
        .and_then(|saved| saved.data.try_into().ok())
        .map_or(0, u32::from_le_bytes))
}

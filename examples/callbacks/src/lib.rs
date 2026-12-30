//! Data kept in the project, attribute lists and the shapes Archicad draws.
use archicad::callbacks::{self, objects};
use archicad::drawing::{self, Shape, ShapeOptions};
use archicad::{Error, Result, alert, report, selection, undoable};

archicad::menu_addon! {
    "layers" => layers,
    "visit" => visit,
    "forget" => forget,
    "lines" => lines,
}

/// The name of our add-on object. Prefix it with something of your own.
const VISITS: &str = "example-callbacks.visits";

fn layers() -> Result<()> {
    // `api::enums::AttrTypeID::LayerID`.
    for layer in callbacks::attributes(1)? {
        report!("{}: {}", layer.index, layer.name)?;
    }
    Ok(())
}

/// A counter saved in the project file.
fn visit() -> Result<()> {
    let found = objects::find(VISITS)?;
    let count = match found {
        Some(guid) => {
            let bytes = objects::content(guid)?.content;
            let bytes: [u8; 4] = bytes
                .try_into()
                .map_err(|_| Error::Other("the saved counter is not four bytes".into()))?;
            u32::from_le_bytes(bytes)
        }
        None => 0,
    }
    .saturating_add(1);
    undoable("Count a visit", || {
        match found {
            Some(guid) => objects::modify(guid, None, Some(&count.to_le_bytes()))?,
            None => {
                objects::create(VISITS, &count.to_le_bytes())?;
            }
        }
        Ok(())
    })?;
    alert!("Visits", "Counted {count} time(s) in this project.")
}

fn forget() -> Result<()> {
    let Some(guid) = objects::find(VISITS)? else {
        return Ok(());
    };
    undoable("Forget the visits", || objects::delete(guid))
}

fn lines() -> Result<()> {
    let options = ShapeOptions {
        all_stories: true,
        ..Default::default()
    };
    for guid in selection()? {
        let lines = drawing::of_element_with(guid, options)?
            .iter()
            .filter(|p| matches!(p.shape, Shape::Line { .. }))
            .count();
        report!("{guid}: {lines} line(s)")?;
    }
    Ok(())
}

//! A file format in the Open and Save dialogs, hidden properties, pages of fields, settings dialog
//! notifications and project data conversion.
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use archicad::callbacks::{self, objects};
use archicad::integration::{self, AttributeKind, FileOperation, FileRequest, ProjectObject};
use archicad::{Error, Guid, Result, alert, properties, report};

archicad::menu_addon! {
    load => setup,
    "toggle" => toggle,
    "notes" => notes,
    "suppliers" => suppliers,
}

thread_local! {
    static HIDING: Cell<bool> = const { Cell::new(false) };
    /// The properties that are not built into Archicad.
    static CUSTOM: RefCell<HashSet<Guid>> = RefCell::default();
}

/// Runs when Archicad starts.
fn setup() -> Result<()> {
    integration::on_file("list", file)?;
    integration::on_property_visibility(|property, _classifications| {
        !HIDING.get() || !CUSTOM.with_borrow(|custom| custom.contains(&property))
    })?;
    integration::on_settings_dialog(|dialog| {
        let what = if dialog.opened { "opened" } else { "closed" };
        report!("{} settings {what}", dialog.tool)
    })?;
    // Version 1 of the add-on stored its objects without the leading version byte.
    integration::on_project_data_upgrade(|version, objects| {
        report!(
            "converting {} object(s) of version {version:?}",
            objects.len()
        )?;
        Ok(objects.iter().cloned().map(upgraded).collect())
    })?;
    // Older versions of the add-on cannot read the version byte.
    integration::on_project_data_downgrade(|_version, objects| {
        Ok(objects.iter().cloned().map(downgraded).collect())
    })?;
    integration::on_project_data_merge(merge)?;
    Ok(())
}

const DATA: &str = "example-integration";

fn upgraded(mut object: ProjectObject) -> ProjectObject {
    if object.name == DATA && object.data.first() != Some(&2) {
        object.data.insert(0, 2);
    }
    object
}

fn downgraded(mut object: ProjectObject) -> ProjectObject {
    if object.name == DATA && object.data.first() == Some(&2) {
        object.data.remove(0);
    }
    object
}

/// Keeps the object of the open project, and takes the one of the merged file if there is none.
fn merge(merged: &[ProjectObject]) -> Result<()> {
    for object in merged {
        if object.name == DATA && objects::find(DATA)?.is_none() {
            objects::create(DATA, &object.data)?;
        }
    }
    Ok(())
}

/// Save writes the selected elements to the file; Merge selects nothing but reports them.
fn file(request: &FileRequest) -> Result<()> {
    let failed = |e: std::io::Error| Error::Other(e.to_string());
    match request.operation {
        FileOperation::Save | FileOperation::Save3D => {
            let lines: String = archicad::selection()?
                .iter()
                .map(|guid| format!("{guid}\n"))
                .collect();
            std::fs::write(&request.path, lines).map_err(failed)
        }
        FileOperation::Merge => {
            let text = std::fs::read_to_string(&request.path).map_err(failed)?;
            report!("{} element(s) listed in the file", text.lines().count())?;
            if request.silent {
                Ok(())
            } else {
                alert!("Element list", "The list is in the report window.")
            }
        }
        other => Err(Error::Other(format!("{other:?} is not supported"))),
    }
}

/// Reports what was entered on the Notes page of the wall and slab settings.
fn notes() -> Result<()> {
    for element in archicad::selection()? {
        for (field, value) in integration::settings_page_values(element)? {
            report!("{element} {field}: {value}")?;
        }
    }
    Ok(())
}

/// Reports what was entered on the Supplier page of the surface settings.
fn suppliers() -> Result<()> {
    let kind = AttributeKind::Surface;
    for surface in callbacks::attributes(kind.type_id()?)? {
        for (field, value) in integration::attribute_page_values(kind, surface.index)? {
            report!("{} {field}: {value}", surface.name)?;
        }
    }
    Ok(())
}

/// Hides the custom properties of the selected element's kind, or shows them again.
fn toggle() -> Result<()> {
    if !HIDING.get() {
        let Some(&element) = archicad::selection()?.first() else {
            return alert!("Integration", "Select an element first.");
        };
        let custom = properties::definitions(element)?
            .into_iter()
            .filter(|property| !property.built_in)
            .map(|property| property.id)
            .collect();
        CUSTOM.set(custom);
    }
    HIDING.set(!HIDING.get());
    integration::refresh_property_visibility()
}

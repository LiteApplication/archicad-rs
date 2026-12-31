//! File types, visibility, settings pages, settings dialogs and project data conversion.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use archicad::callbacks::{self, objects};
use archicad::documentation;
use archicad::integration::{
    self, AttributeKind, FileOperation, FileRequest, ProjectObject, SettingsDialog,
};
use archicad::{Error, Guid, Result, alert, composite, create, element, properties, undoable};

use crate::harness::{Tester, ensure, folder};

const OBJECT: &str = "selftest-data";
const MAGIC: &str = "rust-selftest";

thread_local! {
    static FAILED: RefCell<Vec<String>> = RefCell::default();
    /// What the handlers were called with, newest last.
    static FIRED: RefCell<Vec<String>> = RefCell::default();
    static HIDING: Cell<bool> = const { Cell::new(false) };
    static HIDDEN: RefCell<HashSet<Guid>> = RefCell::default();
    static ASKED_PROPERTY: Cell<usize> = const { Cell::new(0) };
    static ASKED_CLASSIFICATION: Cell<usize> = const { Cell::new(0) };
    /// The wall of the "prepare" item.
    static WALL: Cell<Option<Guid>> = const { Cell::new(None) };
    static REQUESTS: RefCell<Vec<FileRequest>> = RefCell::default();
    static SETTINGS: RefCell<Vec<SettingsDialog>> = RefCell::default();
    /// The wall made while merging our file.
    static MERGED: Cell<Option<Guid>> = const { Cell::new(None) };
    static TOGGLED: Cell<bool> = const { Cell::new(false) };
}

fn fired(what: String) {
    FIRED.with_borrow_mut(|fired| {
        if fired.len() < 1000 {
            fired.push(what);
        }
    });
}

fn keep(name: &str, outcome: Result<()>) {
    if let Err(error) = outcome {
        FAILED.with_borrow_mut(|failed| failed.push(format!("{name}: {error}")));
    }
}

pub fn load() {
    keep("file type", integration::on_file("list", file));
    keep(
        "property visibility",
        integration::on_property_visibility(|property, _| {
            ASKED_PROPERTY.set(ASKED_PROPERTY.get() + 1);
            !HIDING.get() || !HIDDEN.with_borrow(|hidden| hidden.contains(&property))
        }),
    );
    keep(
        "classification visibility",
        integration::on_classification_visibility(|_, _| {
            ASKED_CLASSIFICATION.set(ASKED_CLASSIFICATION.get() + 1);
            !HIDING.get()
        }),
    );
    keep(
        "settings dialog",
        integration::on_settings_dialog(|dialog| {
            let what = if dialog.opened { "opened" } else { "closed" };
            fired(format!("{} settings {what}", dialog.tool));
            SETTINGS.with_borrow_mut(|seen| seen.push(dialog.clone()));
            Ok(())
        }),
    );
    keep(
        "data upgrade",
        integration::on_project_data_upgrade(|version, objects| {
            Ok(converted("upgrade", version, objects))
        }),
    );
    keep(
        "data downgrade",
        integration::on_project_data_downgrade(|version, objects| {
            Ok(converted("downgrade", version, objects))
        }),
    );
    keep(
        "data merge",
        integration::on_project_data_merge(|objects| {
            converted("merge", None, objects);
            Ok(())
        }),
    );
}

/// Records the call and keeps the objects as they are.
fn converted(what: &str, version: Option<u32>, objects: &[ProjectObject]) -> Vec<ProjectObject> {
    let names: Vec<&str> = objects.iter().map(|o| o.name.as_str()).collect();
    fired(format!("data {what}, version {version:?}: {names:?}"));
    objects.to_vec()
}

fn failed(error: std::io::Error) -> Error {
    Error::Other(error.to_string())
}

fn file(request: &FileRequest) -> Result<()> {
    fired(format!(
        "file {:?} {} (name {:?}, silent {}, dropped at {:?})",
        request.operation,
        request.path.display(),
        request.name,
        request.silent,
        request.dropped_at
    ));
    match request.operation {
        FileOperation::Save | FileOperation::Save3D | FileOperation::SaveFlyThrough => {
            let text = format!("{MAGIC}\n{}\n", archicad::selection()?.len());
            std::fs::write(&request.path, &text).map_err(failed)?;
        }
        FileOperation::Open
        | FileOperation::Merge
        | FileOperation::OpenLibraryPart
        | FileOperation::ImportDrawing => {
            let text = std::fs::read_to_string(&request.path).map_err(failed)?;
            ensure!(text.starts_with(MAGIC), "not a file of this add-on");
            if request.operation == FileOperation::Merge {
                undoable!("Selftest merge", {
                    MERGED.set(Some(create!(Wall {
                        from: (-20.0, -20.0),
                        to: (-15.0, -20.0),
                    })?));
                })?;
            }
        }
        other => return Err(Error::Other(format!("{other:?} is not supported"))),
    }
    // Only what worked is checked later.
    REQUESTS.with_borrow_mut(|seen| seen.push(request.clone()));
    Ok(())
}

pub fn run(t: &mut Tester) {
    t.test("integration: the load hook registered the handlers", || {
        let failed = FAILED.with_borrow(Clone::clone);
        ensure!(failed.is_empty(), "{failed:?}");
        ensure!(integration::on_file("not declared", |_| Ok(())).is_err());
        // Declared ones can be given another handler.
        integration::on_file("list", file)?;
        ensure!(AttributeKind::Surface.type_id()? != AttributeKind::BuildingMaterial.type_id()?);
        ensure!(integration::settings_page_values(Guid::NULL).is_err());
        integration::refresh_property_visibility()?;
        integration::refresh_classification_visibility()
    });

    let at = t.spot();
    t.test(
        "integration: settings page values are read from the tag",
        || {
            let wall = super::wall(at)?;
            ensure!(integration::settings_page_values(wall)?.is_empty());
            let tag = "note\ta b\nchecked\ttrue\nstage\tFinal\n";
            undoable!("Selftest tag", { composite::set_tag(wall, tag)? })?;
            ensure!(composite::tag(wall)?.as_deref() == Some(tag), "tag changed");
            let values = integration::settings_page_values(wall)?;
            let expected = [("note", "a b"), ("checked", "true"), ("stage", "Final")];
            ensure!(
                values.len() == 3
                    && expected
                        .iter()
                        .all(|&(id, v)| values.iter().any(|(a, b)| a == id && b == v)),
                "{values:?}"
            );
            undoable!("Selftest other tag", {
                composite::set_tag(wall, "no tab here\nchecked\tfalse\n")?
            })?;
            let values = integration::settings_page_values(wall)?;
            ensure!(
                values == [("checked".to_string(), "false".to_string())],
                "{values:?}"
            );
            undoable!("Selftest no tag", { composite::set_tag(wall, "")? })?;
            ensure!(integration::settings_page_values(wall)?.is_empty());
            Ok(())
        },
    );

    t.test("integration: attribute pages can be read", || {
        for kind in [AttributeKind::Surface, AttributeKind::BuildingMaterial] {
            let attributes = callbacks::attributes(kind.type_id()?)?;
            ensure!(!attributes.is_empty(), "no attributes of {kind:?}");
            integration::attribute_page_values(kind, attributes[0].index)?;
        }
        Ok(())
    });
}

/// The "prepare integration checks" menu item.
pub fn prepare() -> Result<()> {
    let mut t = super::tester();
    let at = t.spot();
    // Before the wall, so that undoing takes the wall first.
    if objects::find(OBJECT)?.is_none() {
        undoable!("Selftest object", {
            objects::create(OBJECT, b"v1")?;
        })?;
    }
    let wall = super::wall(at)?;
    WALL.set(Some(wall));
    element::select(&[wall])?;
    super::events::prepare_manual(wall)?;
    let file = folder().join("list.rsself");
    std::fs::create_dir_all(folder()).map_err(failed)?;
    std::fs::write(&file, format!("{MAGIC}\n0\n")).map_err(failed)?;
    alert!(
        "Integration (1 of 2)",
        "The selected wall is at ({:.0}, {:.0}).\n\
         1. Undo (it goes), Redo. Drag it, Undo, Redo. Delete it, Undo, Redo, Undo.\n\
         2. Change its classification. Pick another tool and change a default setting of it.\n\
         3. Wall settings: page \"Selftest\": type hello, tick Checked, Stage Final, OK.\n\
         4. Info Box of the wall: Note shows hello; change it to world.\n\
         5. Open and close the Slab settings.\n\
         6. Surfaces: duplicate one, type a Supplier on the copy, OK. The same for a building \
         material. Duplicate another surface, then delete it and choose a replacement.",
        at.0,
        at.1,
    )?;
    // The demo version cannot save.
    let saving = if documentation::is_demo_version()? {
        String::new()
    } else {
        format!(
            "\nAlso Save as \"Selftest list\" into {} from the floor plan, from 3D and from a \
             fly-through, and save the project there as an older version, then merge it back.",
            folder().display()
        )
    };
    alert!(
        "Integration (2 of 2)",
        "7. With nothing selected, type fresh as Note in the Wall tool's default settings, draw \
         a wall and leave it selected.\n\
         8. With {}: Merge it, open it as a library part, import it as a drawing (also drag it \
         onto the floor plan).{saving}\n\
         Then show what fired. Last, open that file with File > Open and show what fired again.",
        file.display()
    )
}

/// The "hide or show" menu item: custom properties and classification items.
pub fn toggle_visibility() -> Result<()> {
    if !HIDING.get() {
        let Some(&first) = archicad::selection()?.first() else {
            return alert!(
                "Visibility",
                "Select an element with custom properties first."
            );
        };
        let custom = properties::definitions(first)?
            .into_iter()
            .filter(|p| !p.built_in)
            .map(|p| p.id)
            .collect();
        HIDDEN.set(custom);
    }
    HIDING.set(!HIDING.get());
    TOGGLED.set(true);
    integration::refresh_property_visibility()?;
    integration::refresh_classification_visibility()?;
    alert!(
        "Visibility",
        "{}: {} custom properties and all classification items. Look at the element's settings. \
         Run this again to undo.",
        if HIDING.get() { "Hidden" } else { "Shown" },
        HIDDEN.with_borrow(HashSet::len)
    )
}

/// Shows what was entered on the pages since "prepare".
pub fn verify(t: &mut Tester) {
    if TOGGLED.get() {
        t.test(
            "integration: Archicad asked the visibility handlers",
            || {
                ensure!(ASKED_PROPERTY.get() > 0, "never about a property");
                ensure!(
                    ASKED_CLASSIFICATION.get() > 0,
                    "never about a classification"
                );
                Ok(())
            },
        );
    }
    if let Some(wall) = WALL.get() {
        verify_dialogs_and_files(t);
        t.test(
            "integration: the wall settings page stored its fields",
            || {
                let values = integration::settings_page_values(wall)?;
                for (id, value) in [("note", "world"), ("checked", "true"), ("stage", "Final")] {
                    ensure!(
                        values.iter().any(|(a, b)| a == id && b == value),
                        "{id} is not {value}: {values:?}"
                    );
                }
                Ok(())
            },
        );
        t.test("integration: the attribute page stored a supplier", || {
            supplier(AttributeKind::Surface)
        });
        t.test(
            "integration: the building material page stored a supplier",
            || supplier(AttributeKind::BuildingMaterial),
        );
        t.test(
            "integration: a new element takes the tool's page values",
            || {
                for guid in archicad::selection()? {
                    let values = integration::settings_page_values(guid)?;
                    if values.iter().any(|(id, v)| id == "note" && v == "fresh") {
                        return Ok(());
                    }
                }
                Err(Error::Other(
                    "no selected element has the note fresh".into(),
                ))
            },
        );
        t.test("integration: the project object is unchanged", || {
            let id = objects::find(OBJECT)?.ok_or_else(|| Error::Other("object gone".into()))?;
            let object = objects::content(id)?;
            ensure!(
                object.name == OBJECT && object.content == b"v1",
                "{object:?}"
            );
            Ok(())
        });
    }
}

fn supplier(kind: AttributeKind) -> Result<()> {
    for attribute in callbacks::attributes(kind.type_id()?)? {
        let values = integration::attribute_page_values(kind, attribute.index)?;
        if values
            .iter()
            .any(|(id, v)| id == "supplier" && !v.is_empty())
        {
            return Ok(());
        }
    }
    Err(Error::Other(format!("no {kind:?} has a supplier")))
}

fn verify_dialogs_and_files(t: &mut Tester) {
    for tool in ["wall", "slab"] {
        t.test(
            &format!("integration: the {tool} settings dialog opening and closing were heard"),
            || {
                SETTINGS.with_borrow(|seen| {
                    for opened in [true, false] {
                        ensure!(
                            seen.iter().any(|d| d.tool == tool && d.opened == opened),
                            "no opened = {opened}: {seen:?}"
                        );
                    }
                    Ok(())
                })
            },
        );
    }
    use FileOperation as Op;
    let mut operations = vec![Op::Merge, Op::OpenLibraryPart, Op::ImportDrawing, Op::Open];
    let saving = matches!(documentation::is_demo_version(), Ok(false));
    if saving {
        operations.extend([Op::Save, Op::Save3D, Op::SaveFlyThrough]);
    }
    for operation in operations {
        t.test(
            &format!("integration: the file handler ran for {operation:?}"),
            || {
                let request = REQUESTS
                    .with_borrow(|seen| seen.iter().find(|r| r.operation == operation).cloned())
                    .ok_or_else(|| Error::Other("never".into()))?;
                ensure!(request.path.is_absolute(), "{request:?}");
                if matches!(operation, Op::Save | Op::Save3D | Op::SaveFlyThrough) {
                    ensure!(request.name.is_some(), "no name: {request:?}");
                }
                if operation == Op::Merge {
                    let wall = MERGED.get().ok_or_else(|| Error::Other("no wall".into()))?;
                    element::info(wall)?;
                }
                Ok(())
            },
        );
    }
}

pub fn summary() -> String {
    let mut lines = vec![format!(
        "visibility asked: {} properties, {} classifications",
        ASKED_PROPERTY.get(),
        ASKED_CLASSIFICATION.get()
    )];
    FIRED.with_borrow(|fired| {
        // The newest still fit in a message box.
        lines.extend(fired.iter().rev().take(12).rev().cloned());
    });
    lines.join("\n")
}

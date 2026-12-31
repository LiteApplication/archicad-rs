//! Attribute folders, deletion and pens, the databases by kind, and the progress window.

use archicad::attributes::{self, AttributeType, Pen};
use archicad::databases::{self, DatabaseKind};
use archicad::progress::ProgressWindow;
use archicad::{Error, Guid, Result, project};

use crate::harness::{Tester, ensure};

const LAYER: &str = "archicad-rs selftest attribute";
const FOLDER: &str = "archicad-rs selftest";

pub(super) fn run(t: &mut Tester) {
    t.test("attributes: delete", delete);
    t.test("attributes: folders", folders);
    t.test("attributes: pens", pens);
    t.test("databases: lists and current window", lists);
    t.test("progress window", progress);
}

fn layer_exists(index: i32) -> Result<bool> {
    Ok(project::layers()?.iter().any(|l| l.index == index))
}

fn delete() -> Result<()> {
    // An empty layer of our own: deleting a layer deletes what is on it.
    let layer = project::ensure_layer(LAYER)?;
    ensure!(
        attributes::delete(AttributeType::Layer, &[layer.index, 30_000]).is_err(),
        "a missing layer was accepted"
    );
    ensure!(layer_exists(layer.index)?, "deleted despite the error");
    attributes::delete(AttributeType::Layer, &[layer.index])?;
    ensure!(!layer_exists(layer.index)?, "the layer is still there");
    ensure!(
        attributes::delete(AttributeType::Layer, &[0]).is_err(),
        "index 0"
    );
    Ok(())
}

fn folders() -> Result<()> {
    let kind = AttributeType::Layer;
    // Left over by a run that failed; there is usually nothing to delete.
    let _ = attributes::delete_folder(kind, &[FOLDER]);
    let made = match attributes::create_folder(kind, &[FOLDER, "inner"]) {
        // Archicad 25 has no attribute folders.
        Err(Error::Other(message)) if message.contains("Archicad 26") => return Ok(()),
        made => made?,
    };
    let checked = in_folders(made);
    let removed = attributes::delete_folder(kind, &[FOLDER]);
    checked.and(removed)?;
    ensure!(
        attributes::folder_content(kind, &[FOLDER]).is_err(),
        "the folder is still there"
    );
    Ok(())
}

fn in_folders(made: attributes::Folder) -> Result<()> {
    let kind = AttributeType::Layer;
    ensure!(made.path == [FOLDER, "inner"], "path {:?}", made.path);
    let outer = attributes::folder_content(kind, &[FOLDER])?;
    ensure!(outer.folders == [made], "subfolders {:?}", outer.folders);

    let layer = project::ensure_layer(LAYER)?;
    attributes::move_attributes(kind, &[layer.index], &[FOLDER, "inner"])?;
    let inner = attributes::folder_content(kind, &[FOLDER, "inner"])?;
    ensure!(
        inner.attributes.len() == 1
            && inner.attributes[0].index == layer.index
            && inner.attributes[0].name == LAYER,
        "content {:?}",
        inner.attributes
    );

    attributes::rename_folder(kind, &[FOLDER, "inner"], "renamed")?;
    attributes::create_folder(kind, &[FOLDER, "target"])?;
    ensure!(
        attributes::move_folder(kind, &[FOLDER], &[FOLDER, "target"]).is_err(),
        "moved into itself"
    );
    attributes::move_folder(kind, &[FOLDER, "renamed"], &[FOLDER, "target"])?;
    let moved = attributes::folder_content(kind, &[FOLDER, "target", "renamed"])?;
    ensure!(moved.attributes.len() == 1, "moved {:?}", moved.attributes);
    Ok(())
}

fn pens() -> Result<()> {
    let all = attributes::pens()?;
    ensure!(all.len() == 255, "{} pens", all.len());
    let before = attributes::pen(250)?;
    let changed = Pen {
        color: (1.0, 0.0, 0.0),
        width: 0.5,
        ..before.clone()
    };
    attributes::set_pen(&changed)?;
    let read = attributes::pen(250);
    attributes::set_pen(&before)?;
    let read = read?;
    ensure!(
        (read.color.0 - 1.0).abs() < 0.01 && read.color.1 < 0.01 && (read.width - 0.5).abs() < 1e-3,
        "read back {read:?}"
    );
    ensure!(attributes::pen(0).is_err(), "pen 0");
    Ok(())
}

fn lists() -> Result<()> {
    use DatabaseKind::*;
    for kind in [
        Section,
        Elevation,
        InteriorElevation,
        Detail,
        Worksheet,
        DocumentFrom3d,
    ] {
        for database in databases::list(kind)? {
            ensure!(
                database.kind == kind && database.id != Guid::NULL,
                "{kind:?}: {database:?}"
            );
        }
    }
    ensure!(databases::list(FloorPlan).is_err(), "floor plans listed");
    databases::current_window()?;
    Ok(())
}

fn progress() -> Result<()> {
    let mut window = ProgressWindow::open("Selftest", 2)?;
    ensure!(
        ProgressWindow::open("Selftest", 1).is_err(),
        "two windows at once"
    );
    ensure!(window.set(1).is_err(), "a value before any phase");
    window.next_phase("First", 3)?;
    window.set(2)?;
    ensure!(!window.is_canceled()?, "canceled by nobody");
    window.next_phase("Second", 1)?;
    window.set(5)?;
    ensure!(window.next_phase("Third", 1).is_err(), "a phase too many");
    window.close();
    ProgressWindow::open("Selftest", 1)?.close();
    Ok(())
}

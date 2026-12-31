//! Views, layouts and drawings, exports and publishing. Nothing is saved or printed, and
//! what is added to the project is removed again.

use std::path::Path;

use archicad::documentation::{
    self, IfcElements, ImageFormat, Item, ItemKind, Map, Page, PrintOptions, PublisherSet,
};
use archicad::organize::Place;
use archicad::{
    Error, Guid, Result, create, drawing, element, elements, organize, project, undoable,
};

use super::folder;
use crate::harness::{Tester, ensure};

const NAME: &str = "archicad-rs selftest";

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("views and layouts", || views_and_layouts(spot));
    t.test("views: folders and default names", view_folders);
    t.test("navigator maps form trees", navigator_maps);
    t.test("opening a view goes to its story", open_a_view);
    let mut unprinted = None;
    t.test("story level lines of an elevation", || {
        unprinted = elevation_levels()?;
        Ok(())
    });
    if let Some(appearances) = unprinted {
        t.look(&format!(
            "story level lines: the elevations do not print them (settings {appearances:?}), so \
             Archicad hands none out; set Story Levels to show on print to check them"
        ));
    }
    t.test("documentation: what is refused", rejections);
    t.test("publisher sets and their items", publisher_sets);
    t.look(
        "printing: print and print_with would use the printer, and saving the project would \
         change the open file, so only their refusals are tried",
    );
    // Asked outside the test, which a filtered run may leave out.
    let demo = matches!(documentation::is_demo_version(), Ok(true));
    t.test("demo version is known", || {
        documentation::is_demo_version().map(drop)
    });
    // Works in the demo version too. 3D first, so the floor plan is in front afterwards.
    t.test("pictures of the 3D window and the plan", snapshots);
    if demo {
        t.look("demo version: export and publishing are not tried");
        return;
    }
    let spot = t.spot();
    t.test("export PDF, image and IFC", || exports(spot));
    if let Ok(folder) = folder() {
        t.look(&format!(
            "exports: plan.pdf and window.png in {} show the floor plan with the test elements",
            folder.display()
        ));
    }
    t.test("publishing", publishing);
}

fn snapshots() -> Result<()> {
    let folder = folder()?;
    for (name, three_d) in [("snapshot-3d.png", true), ("snapshot-plan.png", false)] {
        let path = folder.join(name);
        // One left by an earlier run would pass the check.
        let _ = std::fs::remove_file(&path);
        crate::snapshot::save(None, three_d, &path)?;
        let data = std::fs::read(&path).map_err(|e| Error::Other(e.to_string()))?;
        ensure!(data.starts_with(b"\x89PNG"), "{name} is not a PNG");
    }
    Ok(())
}

fn publisher_sets() -> Result<()> {
    for set in documentation::publisher_sets()? {
        ensure!(
            !set.name.is_empty() && set.name != "???",
            "unreadable set name \"{}\"",
            set.name
        );
        ensure!(set.id != Guid::NULL);
        check_tree(&set.name, &documentation::publisher_items(&set)?)?;
    }
    Ok(())
}

/// Every item is followed by what is in it.
fn check_tree(what: &str, items: &[Item]) -> Result<()> {
    let mut path: Vec<Guid> = Vec::new();
    let mut root = None;
    for item in items {
        let depth = item.depth as usize;
        ensure!(
            item.id != Guid::NULL && depth <= path.len(),
            "{what}: {item:?}"
        );
        path.truncate(depth);
        let parent = match path.last() {
            Some(&parent) => parent,
            None => *root.get_or_insert(item.parent),
        };
        ensure!(item.parent == parent, "{what}: wrong parent of {item:?}");
        path.push(item.id);
    }
    Ok(())
}

fn navigator_maps() -> Result<()> {
    for map in [Map::Project, Map::Views, Map::Layouts] {
        check_tree(&format!("{map:?}"), &documentation::items(map)?)?;
    }
    let project = documentation::items(Map::Project)?;
    ensure!(project.iter().any(|i| i.kind == ItemKind::Story));
    // Only Teamwork has a view map of one's own.
    if organize::teamwork_connected()? {
        check_tree("MyViews", &documentation::items(Map::MyViews)?)?;
    }
    Ok(())
}

fn story_item() -> Result<Item> {
    documentation::items(Map::Project)?
        .into_iter()
        .find(|item| item.kind == ItemKind::Story)
        .ok_or_else(|| Error::Other("no story in the project map".into()))
}

fn view_folders() -> Result<()> {
    let story = story_item()?;
    let folder = documentation::new_view_folder(None, NAME)?;
    let inner = documentation::new_view_folder(Some(folder), "selftest inner");
    // Neither a folder nor a name: at the top, called like the story.
    let saved = documentation::save_view(story.id, None, None);
    let result = inner.clone().and_then(|inner| {
        let outer = view(folder)?.ok_or_else(|| Error::Other("no folder".into()))?;
        let found = view(inner)?.ok_or_else(|| Error::Other("no inner folder".into()))?;
        ensure!(
            // In the folder the Navigator shows as the view map, the last at depth 0.
            outer.kind == ItemKind::Folder && outer.name == NAME && outer.depth == 1,
            "{outer:?}"
        );
        ensure!(
            found.parent == folder
                && found.depth == outer.depth + 1
                && found.name == "selftest inner",
            "{found:?}"
        );
        let id = saved.clone()?;
        let made = view(id)?.ok_or_else(|| Error::Other("the view is not listed".into()))?;
        ensure!(
            made.kind == ItemKind::Story
                && made.parent == outer.parent
                && !made.name.is_empty()
                && made.source == story.id,
            "from {story:?}: {made:?}, beside the folder {outer:?}"
        );
        Ok(())
    });
    // Whether an item is still listed after deleting it, and where.
    let gone = |what: &str, id: Result<Guid>| -> Result<String> {
        let id = match id {
            Ok(id) => id,
            Err(error) => return Ok(format!("{what}: not made: {error}")),
        };
        let deleted = documentation::delete_view(id).map_err(|e| e.to_string());
        let left = view(id)?.map(|i| (i.depth, i.kind, i.parent));
        Ok(format!("{what}: {deleted:?}, left {left:?}"))
    };
    let report = [
        gone("saved view", saved)?,
        gone("inner folder", inner)?,
        gone("folder", Ok(folder))?,
    ];
    result?;
    ensure!(
        report
            .iter()
            .all(|line| line.ends_with("Ok(()), left None")),
        "{}",
        report.join("; ")
    );
    Ok(())
}

fn open_a_view() -> Result<()> {
    let start = project::current_story()?.index;
    // Of a story that is there before the one added below.
    let saved = documentation::save_view(story_item()?.id, None, Some("selftest open"))?;
    let name = "ST-selftest view";
    let result = (|| -> Result<()> {
        let top = project::stories()?
            .last()
            .map(|s| s.index)
            .ok_or_else(|| Error::Other("the project has no story".into()))?;
        organize::add_story(Place::Above(top), name, 3.0)?;
        let added = project::stories()?
            .into_iter()
            .find(|s| s.name == name)
            .ok_or_else(|| Error::Other("the story was not added".into()))?;
        organize::go_to_story(added.index)?;
        documentation::open_view(saved)?;
        let shown = project::current_story()?;
        ensure!(shown.index != added.index, "still on {shown:?}");
        Ok(())
    })();
    let removed = (|| {
        for story in project::stories()? {
            if story.name == name {
                organize::delete_story(story.index)?;
            }
        }
        Ok::<_, Error>(())
    })();
    let back = organize::go_to_story(start);
    let deleted = documentation::delete_view(saved);
    result?;
    removed?;
    back?;
    deleted
}

/// The settings of the elevations, when they explain that there are no lines to read.
fn elevation_levels() -> Result<Option<Vec<i32>>> {
    let Some(elevation) = documentation::items(Map::Project)?
        .into_iter()
        .find(|item| item.kind == ItemKind::Elevation)
    else {
        return Err(Error::Other("the project has no elevation".into()));
    };
    let start = project::current_story()?.index;
    let saved = documentation::save_view(elevation.id, None, Some("selftest elevation"))?;
    let levels = documentation::open_view(saved).and_then(|()| drawing::story_levels());
    let plan = documentation::show_floor_plan(None);
    let back = organize::go_to_story(start);
    let deleted = documentation::delete_view(saved);
    let levels = levels?;
    plan?;
    back?;
    deleted?;
    if levels.is_empty() {
        // Archicad only hands out the lines of an elevation that also prints them.
        let (printed, appearances) = story_line_settings()?;
        ensure!(
            !printed,
            "no story level lines, though the elevations print them: {appearances:?}"
        );
        return Ok(Some(appearances));
    }
    Ok(None)
}

archicad::native_only! {
    /// Whether every elevation prints its story level lines, and the setting of each, which
    /// the library does not read.
    fn story_line_settings() -> Result<(bool, Vec<i32>)> {
        use archicad::api::{
            Element, element,
            enums::{ElemTypeID::ElevationID, StoryHandleAppearance::APICutPl_SHAAll},
        };

        let mut settings = Vec::new();
        for guid in elements(ElevationID)? {
            let mut elevation = Element::new();
            elevation.pin_mut().header_mut().set_guid(&guid);
            element::get(elevation.pin_mut(), 0)?;
            settings.push(elevation.elevation().segment().shAppearance());
        }
        let printed = !settings.is_empty() && settings.iter().all(|&s| s == APICutPl_SHAAll);
        Ok((printed, settings))
    }
}

archicad::without_host! {
    fn story_line_settings() -> Result<(bool, Vec<i32>)> {
        Err(Error::NoHost)
    }
}

/// Calls that must fail, without changing anything or opening a dialog.
fn rejections() -> Result<()> {
    let relative = Path::new("selftest-relative.tmp");
    let null = Guid::NULL;
    let flat = Page::A4.with_margin(105.0);
    let set = PublisherSet {
        id: null,
        name: String::new(),
    };
    let layouts = documentation::master_layouts()?.len();
    let calls: [(&str, Result<()>); 24] = [
        (
            "folder without a name",
            documentation::new_view_folder(None, " ").map(drop),
        ),
        (
            "view with an empty name",
            documentation::save_view(null, None, Some("")).map(drop),
        ),
        (
            "view of nothing",
            documentation::save_view(null, None, None).map(drop),
        ),
        ("renaming to nothing", documentation::rename_view(null, "")),
        ("opening nothing", documentation::open_view(null)),
        ("deleting nothing", documentation::delete_view(null)),
        (
            "unnamed master",
            documentation::create_master_layout("", &Page::A4).map(drop),
        ),
        (
            "page of margins",
            documentation::create_master_layout(NAME, &flat).map(drop),
        ),
        (
            "empty page",
            documentation::create_master_layout(NAME, &Page::default()).map(drop),
        ),
        (
            "unnamed layout",
            documentation::create_layout("", null).map(drop),
        ),
        (
            "layout that is not there",
            documentation::layout(null).map(drop),
        ),
        (
            "drawing nowhere",
            documentation::place_drawing(null, (f64::NAN, 0.0)).map(drop),
        ),
        ("relative save", documentation::save_as(relative)),
        ("relative archive", documentation::save_archive(relative)),
        (
            "relative PDF",
            documentation::export_pdf(relative, &Page::A4),
        ),
        (
            "relative image",
            documentation::export_image(relative, ImageFormat::Png),
        ),
        (
            "relative IFC",
            documentation::export_ifc(relative, None, IfcElements::default()),
        ),
        ("relative capture", documentation::capture_window(relative)),
        (
            "relative publishing",
            documentation::publish(&set, Some(relative), &[]),
        ),
        ("print at 1:0", print_at(0)),
        ("print at 1:30001", print_at(30001)),
        (
            "area back to front",
            documentation::show_floor_plan(Some(((1.0, 0.0), (0.0, 1.0)))),
        ),
        (
            "area without size",
            documentation::show_floor_plan(Some(((0.0, f64::NAN), (1.0, 1.0)))),
        ),
        (
            "handler of an undeclared format",
            documentation::on_publish("selftest-undeclared", |_| Ok(())),
        ),
    ];
    for (what, result) in calls {
        ensure!(result.is_err(), "{what} was taken");
    }
    ensure!(documentation::master_layouts()?.len() == layouts);
    documentation::update_drawings(&[])
}

/// Only for scales the library refuses: a good one would print.
fn print_at(scale: u16) -> Result<()> {
    documentation::print_with(&PrintOptions {
        scale: Some(scale),
        ..PrintOptions::default()
    })
}

/// Says which step an error came from, as Archicad's codes do not.
fn step<T>(what: &str, result: Result<T>) -> Result<T> {
    result.map_err(|e| Error::Other(format!("{what}: {e}")))
}

fn view(id: Guid) -> Result<Option<Item>> {
    Ok(documentation::items(Map::Views)?
        .into_iter()
        .find(|item| item.id == id))
}

fn views_and_layouts(spot: (f64, f64)) -> Result<()> {
    let story = story_item()?;
    let current = project::current_story()?.index;
    let folder = step(
        "new view folder",
        documentation::new_view_folder(None, NAME),
    )?;
    let saved = step(
        "save view",
        documentation::save_view(story.id, Some(folder), Some("selftest view")),
    );
    let result = saved.clone().and_then(|id| check_view(id, folder, spot));
    // The view first: the folder has to be empty of what we still refer to.
    let deleted_view = saved.and_then(documentation::delete_view);
    let deleted_folder = documentation::delete_view(folder);
    let back = organize::go_to_story(current);
    result?;
    deleted_view?;
    deleted_folder?;
    back?;
    ensure!(view(folder)?.is_none(), "the view folder was not deleted");
    Ok(())
}

fn check_view(id: Guid, folder: Guid, spot: (f64, f64)) -> Result<()> {
    let found = view(id)?.ok_or_else(|| Error::Other("the saved view is not listed".into()))?;
    ensure!(found.parent == folder, "not in the folder");
    ensure!(found.name == "selftest view", "name {}", found.name);
    step(
        "rename view",
        documentation::rename_view(id, "selftest renamed"),
    )?;
    ensure!(view(id)?.is_some_and(|v| v.name == "selftest renamed"));
    step("open view", documentation::open_view(id))?;

    // No two sides alike, so that none can be taken for another.
    let page = Page {
        width: 500.0,
        height: 300.0,
        left: 5.0,
        top: 6.0,
        right: 7.0,
        bottom: 8.0,
    };
    let master = step(
        "create master layout",
        documentation::create_master_layout(NAME, &page),
    )?;
    let layout = step("create layout", documentation::create_layout(NAME, master));
    let result = layout
        .clone()
        .and_then(|layout| check_layout(layout, master, id, spot));
    let deleted_layout = layout.and_then(|id| {
        documentation::delete_layout(&documentation::layout(id)?)?;
        ensure!(!documentation::layouts()?.iter().any(|l| l.id == id));
        Ok(())
    });
    let deleted_master = master_layout(master).and_then(|m| documentation::delete_layout(&m));
    result?;
    deleted_layout?;
    deleted_master?;
    ensure!(
        master_layout(master).is_err(),
        "the master layout was not deleted"
    );
    Ok(())
}

fn master_layout(id: Guid) -> Result<documentation::Layout> {
    documentation::master_layouts()?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::Other("the master layout is not listed".into()))
}

fn check_layout(id: Guid, master: Guid, view: Guid, (x, y): (f64, f64)) -> Result<()> {
    let layout = documentation::layout(id)?;
    ensure!(layout.name == NAME && !layout.master, "read {layout:?}");
    let parent = master_layout(master)?;
    ensure!(parent.master && parent.name == NAME, "read {parent:?}");
    let same = |a: f64, b: f64| (a - b).abs() < 0.5;
    for page in [parent.page, layout.page] {
        ensure!(
            same(page.width, 500.0)
                && same(page.height, 300.0)
                && same(page.left, 5.0)
                && same(page.top, 6.0)
                && same(page.right, 7.0)
                && same(page.bottom, 8.0),
            "page {page:?}"
        );
    }
    let book = documentation::items(Map::Layouts)?;
    for (database, kind) in [(id, ItemKind::Layout), (master, ItemKind::MasterLayout)] {
        ensure!(
            book.iter()
                .any(|i| i.database == database && i.kind == kind && i.name == NAME),
            "{kind:?} is not in the layout book: {book:?}"
        );
    }

    // A line of the floor plan, which a layout does not list.
    let mut line = Guid::NULL;
    undoable!("Selftest line", {
        line = create!(Line {
            from: (x, y),
            to: (x + 5.0, y)
        })?;
    })?;
    let lines = element::info(line)?.type_id;
    let failed = documentation::on_layout(&layout, || -> Result<()> {
        ensure!(!elements(lines)?.contains(&line), "not on the layout");
        Err(Error::Other("expected".into()))
    });
    ensure!(failed == Err(Error::Other("expected".into())), "{failed:?}");
    ensure!(
        elements(lines)?.contains(&line),
        "the floor plan did not come back after a failure"
    );
    ensure!(documentation::on_layout(&layout, || Ok(7))? == 7);

    documentation::on_layout(&layout, || {
        let mut placed = Guid::NULL;
        undoable!("Selftest drawing", {
            placed = step(
                "place drawing",
                documentation::place_drawing(view, (0.02, 0.03)),
            )?;
        })?;
        ensure!(placed != Guid::NULL);
        let drawings = step("read drawing", element::info(placed))?.type_id;
        ensure!(elements(drawings)?.contains(&placed), "not on the layout");
        check_drawing(placed)?;
        step("grid lines", drawing::grid_lines())?;
        // Not in an undoable step: Archicad refuses it there.
        let updated = documentation::update_drawings(&[placed]);
        match updated {
            // Archicad 25 cannot.
            Err(Error::Other(message)) if message.contains("needs Archicad 26") => Ok(()),
            other => other,
        }
    })
}

archicad::native_only! {
    /// The library does not read where a drawing is.
    fn check_drawing(guid: Guid) -> Result<()> {
        use archicad::api::{Element, element, enums::AnchorID::APIAnc_LB};

        let mut drawing = Element::new();
        drawing.pin_mut().header_mut().set_guid(&guid);
        element::get(drawing.pin_mut(), 0)?;
        let drawing = drawing.drawing();
        // `pos` reads back as the origin of the drawing's content, and `offset` as how far
        // that is from the anchor; a clipped drawing has its position in both.
        let (pos, offset) = (drawing.pos(), drawing.offset());
        let bounds = drawing.bounds();
        let anchor = if drawing.isCutWithFrame() {
            (bounds.xMin(), bounds.yMin())
        } else {
            (pos.x() - offset.x(), pos.y() - offset.y())
        };
        ensure!(
            super::near(anchor, (0.02, 0.03)) && drawing.anchorPoint() == APIAnc_LB,
            "anchor {} at {anchor:?}: pos {}, {}, offset {}, {}, bounds {}, {} to {}, {}, \
             clipped {}, own origin {}",
            drawing.anchorPoint(),
            pos.x(),
            pos.y(),
            offset.x(),
            offset.y(),
            bounds.xMin(),
            bounds.yMin(),
            bounds.xMax(),
            bounds.yMax(),
            drawing.isCutWithFrame(),
            drawing.useOwnOrigoAsAnchor()
        );
        ensure!(super::close(drawing.ratio(), 1.0), "ratio {}", drawing.ratio());
        Ok(())
    }
}

archicad::without_host! {
    fn check_drawing(_guid: Guid) -> Result<()> {
        Err(Error::NoHost)
    }
}

/// Fails unless the file starts as its format does.
fn starts_with(path: &Path, magic: &[u8]) -> Result<()> {
    let bytes =
        std::fs::read(path).map_err(|e| Error::Other(format!("{}: {e}", path.display())))?;
    ensure!(
        bytes.starts_with(magic),
        "{} has {} bytes of something else",
        path.display(),
        bytes.len()
    );
    Ok(())
}

fn exports((x, y): (f64, f64)) -> Result<()> {
    let folder = folder()?;
    let pdf = folder.join("plan.pdf");
    let png = folder.join("window.png");
    let ifc = folder.join("model.ifc");
    for old in [&pdf, &png, &ifc] {
        // Not there on the first run.
        let _ = std::fs::remove_file(old);
    }
    documentation::export_pdf(&pdf, &Page::A3)?;
    starts_with(&pdf, b"%PDF")?;
    documentation::export_image(&png, ImageFormat::Png)?;
    starts_with(&png, b"\x89PNG")?;
    let translators = documentation::ifc_translators()?;
    let translator = translators
        .first()
        .ok_or_else(|| Error::Other("no IFC translator".into()))?;
    documentation::export_ifc(&ifc, Some(translator), IfcElements::EntireProject)?;
    starts_with(&ifc, b"ISO-10303-21")?;
    for (name, format, magic) in [
        ("window.jpg", ImageFormat::Jpeg, &b"\xff\xd8"[..]),
        ("window.tif", ImageFormat::Tiff, &b""[..]),
        ("window.bmp", ImageFormat::Bmp, &b"BM"[..]),
        ("window.gif", ImageFormat::Gif, &b"GIF8"[..]),
    ] {
        let path = folder.join(name);
        let _ = std::fs::remove_file(&path);
        documentation::export_image(&path, format)?;
        starts_with(&path, magic)?;
    }
    let mut wall = Guid::NULL;
    undoable!("Selftest wall", {
        wall = create!(Wall {
            from: (x, y),
            to: (x + 5.0, y)
        })?;
    })?;
    let before = archicad::selection()?;
    element::select(&[wall])?;
    let result = (|| {
        for elements in [
            IfcElements::VisibleOnAllStories,
            IfcElements::AllOnCurrentStory,
            IfcElements::VisibleOnCurrentStory,
            IfcElements::Selected,
        ] {
            let _ = std::fs::remove_file(&ifc);
            documentation::export_ifc(&ifc, None, elements)?;
            starts_with(&ifc, b"ISO-10303-21")?;
        }
        Ok::<_, Error>(())
    })();
    element::select(&before)?;
    result?;
    let unknown = documentation::export_ifc(&ifc, Some("no such one"), IfcElements::Selected);
    ensure!(unknown.is_err(), "an unknown translator was taken");
    Ok(())
}

/// Publishes one item of one of the project's sets into an empty temporary folder. Sets
/// named after printing or plotting are left alone.
fn publishing() -> Result<()> {
    let target = folder()?.join("publish");
    // Not there on the first run.
    let _ = std::fs::remove_dir_all(&target);
    std::fs::create_dir_all(&target).map_err(|e| Error::Other(e.to_string()))?;
    for set in documentation::publisher_sets()? {
        let name = set.name.to_lowercase();
        if name.contains("print") || name.contains("plot") {
            continue;
        }
        let item = documentation::publisher_items(&set)?
            .into_iter()
            .find(|item| !matches!(item.kind, ItemKind::Folder | ItemKind::Subset));
        let Some(item) = item else {
            continue;
        };
        documentation::publish(&set, Some(&target), &[item.id])?;
        let written = std::fs::read_dir(&target)
            .map_err(|e| Error::Other(e.to_string()))?
            .next()
            .is_some();
        ensure!(written, "publishing {} wrote nothing", set.name);
        return Ok(());
    }
    // A project without a filled publisher set has nothing to publish.
    Ok(())
}

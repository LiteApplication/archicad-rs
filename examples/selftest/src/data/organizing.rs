//! Layers, groups, locking, renovation, libraries, issues and stories.

use archicad::organize::{self, Arrange, LayerCombination, Place, Renovation};
use archicad::{Error, Guid, Result, composite, create, element, project, undoable};

use super::{close, rectangle};
use crate::harness::{Tester, ensure};

const NAME: &str = "archicad-rs selftest";
/// Names of the stories the story check adds and removes again.
const STORY: &str = "ST-selftest";

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("layers and layer combinations", || layers(spot));
    let spot = t.spot();
    t.test("groups and locking", || groups(spot));
    let spot = t.spot();
    t.test("layers: what is refused or left alone", || {
        layer_rejections(spot)
    });
    let spot = t.spot();
    t.test("empty element lists leave the selection alone", || {
        empty_lists(spot)
    });
    let spot = t.spot();
    t.test("renovation status", || renovation(spot));
    let spot = t.spot();
    t.test("display order", || display_order(spot));
    t.look(&format!(
        "display order: two overlapping fills at x {:.0}, y {:.0}; the smaller, upper right one \
         is drawn underneath the larger one",
        spot.0, spot.1
    ));
    let spot = t.spot();
    t.test("issues", || issues(spot));
    t.test("libraries and hotlinks", libraries);
    let spot = t.spot();
    t.test("hotlink calls on something else", || not_a_hotlink(spot));
    t.look("hotlinks: updating, breaking and deleting need a linked module, placed by hand");
    let spot = t.spot();
    t.test("teamwork outside a server", || teamwork(spot));
    t.test("stories", stories);
}

fn line((x, y): (f64, f64), dy: f64) -> Result<Guid> {
    create!(Line {
        from: (x, y + dy),
        to: (x + 5.0, y + dy)
    })
}

fn layer(name: &str) -> Result<project::Layer> {
    project::layers()?
        .into_iter()
        .find(|l| l.name == name)
        .ok_or_else(|| Error::Other(format!("no layer {name}")))
}

fn layers(spot: (f64, f64)) -> Result<()> {
    let created = project::ensure_layer(NAME)?;
    // An earlier run may have left it hidden or locked.
    organize::set_layer_hidden(&created, false)?;
    organize::set_layer_locked(&created, false)?;

    let mut guid = Guid::NULL;
    undoable!("Selftest line", { guid = line(spot, 0.0)? })?;
    let home = element::info(guid)?.layer;
    let home = project::layers()?
        .into_iter()
        .find(|l| l.index == home)
        .ok_or_else(|| Error::Other("the line's layer is not listed".into()))?;

    undoable!("Selftest move to layer", {
        project::move_to_layer(&[guid], &created)?
    })?;
    ensure!(element::info(guid)?.layer == created.index, "not moved");

    organize::set_layer_locked(&created, true)?;
    let locked = layer(NAME).map(|l| l.locked);
    let refused = undoable!("Selftest move locked", {
        project::move_to_layer(&[guid], &home)?
    });
    organize::set_layer_locked(&created, false)?;
    ensure!(locked?, "the layer is not reported as locked");
    ensure!(refused.is_err(), "moved off a locked layer");
    ensure!(!layer(NAME)?.locked, "the layer stayed locked");

    let saved = organize::save_layer_combination(NAME)?;
    ensure!(
        organize::layer_combinations()?.contains(&saved),
        "the saved combination is not listed"
    );
    organize::set_layer_hidden(&created, true)?;
    let hidden = layer(NAME).map(|l| l.hidden);
    // Only our layer differs from what was just saved, so nothing else changes.
    organize::apply_layer_combination(&saved)?;
    let applied = layer(NAME).map(|l| l.hidden);
    organize::set_layer_hidden(&created, false)?;
    ensure!(hidden?, "the layer was not hidden");
    ensure!(!applied?, "the combination did not show the layer again");

    // Saved again under the same name while hidden and locked: the earlier one is replaced.
    organize::set_layer_hidden(&created, true)?;
    organize::set_layer_locked(&created, true)?;
    let again = organize::save_layer_combination(NAME);
    organize::set_layer_hidden(&created, false)?;
    organize::set_layer_locked(&created, false)?;
    let again = again?;
    let named = organize::layer_combinations()?
        .iter()
        .filter(|c| c.name == NAME)
        .count();
    ensure!(named == 1, "{named} combinations of that name");
    organize::apply_layer_combination(&again)?;
    let restored = layer(NAME);
    organize::set_layer_hidden(&created, false)?;
    organize::set_layer_locked(&created, false)?;
    let restored = restored?;
    ensure!(
        restored.hidden && restored.locked,
        "the combination did not restore {restored:?}"
    );

    undoable!("Selftest move back", {
        project::move_to_layer(&[guid], &home)?
    })
}

fn layer_rejections(spot: (f64, f64)) -> Result<()> {
    for bad in ["", "  ", "a\0b"] {
        ensure!(project::ensure_layer(bad).is_err(), "layer {bad:?}");
    }
    ensure!(organize::save_layer_combination(" ").is_err());
    let missing = LayerCombination {
        index: 1_000_000,
        name: NAME.into(),
    };
    ensure!(organize::apply_layer_combination(&missing).is_err());

    // An existing layer comes back as it is, even if hidden.
    let layer_name = format!("{NAME} hidden");
    let created = project::ensure_layer(&layer_name)?;
    organize::set_layer_hidden(&created, true)?;
    let again = project::ensure_layer(&layer_name);
    organize::set_layer_hidden(&created, false)?;
    let again = again?;
    ensure!(
        again.index == created.index && again.hidden,
        "ensured as {again:?}"
    );

    let mut wall = Guid::NULL;
    let mut door = Guid::NULL;
    let mut line_guid = Guid::NULL;
    undoable!("Selftest wall and door", {
        wall = create!(Wall {
            from: spot,
            to: (spot.0 + 5.0, spot.1)
        })?;
        door = create!(Door {
            wall: wall,
            position: 2.0
        })?;
        line_guid = line(spot, 2.0)?;
    })?;
    let refused = undoable!("Selftest move door", {
        project::move_to_layer(&[door], &created)?
    });
    ensure!(refused.is_err(), "a door was moved to a layer");

    let home = element::info(line_guid)?.layer;
    undoable!("Selftest lock", { organize::lock(&[line_guid])? })?;
    let refused = undoable!("Selftest move locked element", {
        project::move_to_layer(&[line_guid], &created)?
    });
    let locked = organize::is_locked(line_guid);
    undoable!("Selftest unlock", { organize::unlock(&[line_guid])? })?;
    ensure!(refused.is_err(), "a locked element was moved");
    ensure!(locked? && element::info(line_guid)?.layer == home);

    // A locked layer does not make its elements locked ones.
    undoable!("Selftest move to layer", {
        project::move_to_layer(&[line_guid], &created)?
    })?;
    organize::set_layer_locked(&created, true)?;
    let locked = organize::is_locked(line_guid);
    organize::set_layer_locked(&created, false)?;
    ensure!(!locked?, "locked because its layer is");
    Ok(())
}

/// Archicad takes an empty list to mean the selection, which the library must not let happen.
fn empty_lists(spot: (f64, f64)) -> Result<()> {
    let mut guid = Guid::NULL;
    undoable!("Selftest line", { guid = line(spot, 0.0)? })?;
    let layer = project::ensure_layer(NAME)?;
    let home = element::info(guid)?.layer;
    let before = archicad::selection()?;
    element::select(&[guid])?;
    let result = undoable!("Selftest empty lists", {
        organize::lock(&[])?;
        project::move_to_layer(&[], &layer)?;
        organize::arrange(&[], Arrange::SendToBack)?;
        organize::ungroup(&[])?;
    });
    let locked = organize::is_locked(guid);
    let moved = element::info(guid).map(|i| i.layer != home);
    let unlocked = undoable!("Selftest empty unlock", {
        organize::lock(&[guid])?;
        organize::unlock(&[])?;
    })
    .and_then(|()| organize::is_locked(guid));
    let cleanup = undoable!("Selftest unlock", { organize::unlock(&[guid])? });
    element::select(&before)?;
    result?;
    cleanup?;
    ensure!(!locked?, "locking nothing locked the selection");
    ensure!(!moved?, "moving nothing moved the selection");
    ensure!(unlocked?, "unlocking nothing unlocked the selection");
    Ok(())
}

fn groups(spot: (f64, f64)) -> Result<()> {
    let (mut a, mut b) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest lines", {
        a = line(spot, 0.0)?;
        b = line(spot, 1.0)?;
    })?;
    let suspended = organize::groups_suspended()?;
    let result = grouped(a, b);
    let restored = undoable!("Selftest restore groups", {
        organize::unlock(&[a, b])?;
        organize::suspend_groups(suspended)?;
    });
    result?;
    restored?;
    ensure!(organize::groups_suspended()? == suspended);
    Ok(())
}

fn grouped(a: Guid, b: Guid) -> Result<()> {
    ensure!(
        organize::group_members(a)?.is_empty(),
        "grouped from the start"
    );
    undoable!("Selftest group", {
        organize::suspend_groups(false)?;
        composite::group(&[a, b])?;
    })?;
    ensure!(!organize::groups_suspended()?);
    let members = organize::group_members(a)?;
    ensure!(
        members.len() == 2 && members.contains(&a) && members.contains(&b),
        "members: {members:?}"
    );

    undoable!("Selftest lock", { organize::lock(&[a])? })?;
    ensure!(organize::is_locked(a)?, "not locked");
    ensure!(organize::is_locked(b)?, "the group was not locked with it");
    undoable!("Selftest unlock", { organize::unlock(&[a, b])? })?;
    ensure!(!organize::is_locked(a)? && !organize::is_locked(b)?);

    undoable!("Selftest suspend groups", {
        organize::suspend_groups(true)?
    })?;
    ensure!(organize::groups_suspended()?);
    undoable!("Selftest lock one", { organize::lock(&[a])? })?;
    ensure!(organize::is_locked(a)? && !organize::is_locked(b)?);
    undoable!("Selftest ungroup", {
        organize::unlock(&[a])?;
        organize::ungroup(&[a])?;
    })?;
    ensure!(organize::group_members(a)?.is_empty(), "still grouped");
    Ok(())
}

fn renovation(spot: (f64, f64)) -> Result<()> {
    let mut wall = Guid::NULL;
    undoable!("Selftest wall", {
        wall = create!(Wall {
            from: spot,
            to: (spot.0 + 5.0, spot.1)
        })?;
    })?;
    for status in [
        Renovation::Existing,
        Renovation::Demolished,
        Renovation::New,
    ] {
        undoable!("Selftest renovation", {
            organize::set_renovation(&[wall], status)?
        })?;
        let read = organize::renovation(wall)?;
        ensure!(read == Some(status), "set {status:?}, read {read:?}");
    }
    let mut second = Guid::NULL;
    undoable!("Selftest line", { second = line(spot, 2.0)? })?;
    // Twice, as setting the status it has is not a failure.
    for _ in 0..2 {
        undoable!("Selftest renovation of two", {
            organize::set_renovation(&[wall, second], Renovation::Existing)?
        })?;
        for guid in [wall, second] {
            ensure!(organize::renovation(guid)? == Some(Renovation::Existing));
        }
    }
    undoable!("Selftest renovation back", {
        organize::set_renovation(&[wall, second], Renovation::New)?
    })?;
    ensure!(organize::renovation(Guid::NULL).is_err());
    Ok(())
}

fn display_order((x, y): (f64, f64)) -> Result<()> {
    let mut upper = Guid::NULL;
    undoable!("Selftest fills", {
        create!(Fill {
            outline: rectangle(x, y, 4.0, 3.0)
        })?;
        upper = create!(Fill {
            outline: rectangle(x + 2.0, y + 1.5, 3.0, 2.0)
        })?;
    })?;
    let order = |arrange| -> Result<i8> {
        undoable!("Selftest display order", {
            organize::arrange(&[upper], arrange)?
        })?;
        drawing_index(upper)
    };
    let initial = drawing_index(upper)?;
    let front = order(Arrange::BringToFront)?;
    let lower = order(Arrange::SendBackward)?;
    let higher = order(Arrange::BringForward)?;
    let reset = order(Arrange::Reset)?;
    let back = order(Arrange::SendToBack)?;
    let read = format!(
        "initial {initial}, front {front}, backward {lower}, forward {higher}, \
         reset {reset}, back {back}"
    );
    ensure!(front > initial && back < initial, "{read}");
    ensure!(lower < front && higher > lower, "{read}");
    ensure!(reset == initial, "{read}");
    Ok(())
}

archicad::native_only! {
    /// Where an element is in the drawing order, which the library does not read.
    fn drawing_index(guid: Guid) -> Result<i8> {
        let mut header = archicad::api::Elem_Head::new();
        header.pin_mut().set_guid(&guid);
        archicad::api::element::get_header(header.pin_mut(), 0)?;
        Ok(header.drwIndex())
    }
}

archicad::without_host! {
    fn drawing_index(_guid: Guid) -> Result<i8> {
        Err(Error::NoHost)
    }
}

fn issues(spot: (f64, f64)) -> Result<()> {
    let (mut wall, mut issue) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest issue", {
        wall = line(spot, 0.0)?;
        issue = organize::create_issue(NAME)?;
        organize::highlight_in_issue(issue, &[wall])?;
        organize::add_comment(issue, "selftest", "a comment")?;
    })?;
    let result = check_issue(issue, wall);
    let deleted = undoable!("Selftest delete issue", { organize::delete_issue(issue)? });
    result?;
    deleted?;
    ensure!(
        !organize::issues()?.iter().any(|i| i.guid == issue),
        "the issue was not deleted"
    );
    ensure!(
        organize::comments(issue).is_err(),
        "a deleted issue has comments"
    );
    for bad in ["", "  ", "a\0b"] {
        let made = undoable!("Selftest bad issue", {
            organize::create_issue(bad)?;
        });
        ensure!(made.is_err(), "an issue called {bad:?}");
    }
    for (author, text) in [("a\0b", "c"), ("a", "b\0c")] {
        let added = undoable!("Selftest bad comment", {
            organize::add_comment(issue, author, text)?
        });
        ensure!(matches!(added, Err(Error::Other(_))), "comment: {added:?}");
    }
    Ok(())
}

fn check_issue(issue: Guid, element: Guid) -> Result<()> {
    ensure!(
        organize::issues()?
            .iter()
            .any(|i| i.guid == issue && i.name == NAME),
        "the issue is not listed"
    );
    ensure!(organize::issue_elements(issue)?.contains(&element));
    let comments = organize::comments(issue)?;
    ensure!(
        comments
            .iter()
            .any(|c| c.author == "selftest" && c.text == "a comment"),
        "comments: {comments:?}"
    );
    undoable!("Selftest detach", {
        organize::detach_from_issue(issue, &[element])?
    })?;
    ensure!(!organize::issue_elements(issue)?.contains(&element));

    let mut other = Guid::NULL;
    undoable!("Selftest two elements", {
        other = line((0.0, 0.0), 3.0)?;
        organize::highlight_in_issue(issue, &[element, other])?;
        organize::highlight_in_issue(issue, &[])?;
        organize::detach_from_issue(issue, &[])?;
        organize::add_comment(issue, "Zoë", "a second one")?;
    })?;
    let attached = organize::issue_elements(issue)?;
    ensure!(
        attached.contains(&element) && attached.contains(&other),
        "attached: {attached:?}"
    );
    let comments = organize::comments(issue)?;
    ensure!(
        comments.len() == 2
            && comments
                .iter()
                .any(|c| c.author == "Zoë" && c.text == "a second one"),
        "comments: {comments:?}"
    );
    Ok(())
}

fn libraries() -> Result<()> {
    organize::reload_libraries()?;
    let libraries = organize::libraries()?;
    ensure!(!libraries.is_empty(), "no library");
    ensure!(libraries.iter().any(|l| l.available), "none is available");
    ensure!(
        libraries.iter().all(|l| !l.name.is_empty()),
        "{libraries:?}"
    );
    ensure!(
        libraries
            .iter()
            .any(|l| l.kind != organize::LibraryKind::Other && !l.path.is_empty()),
        "{libraries:?}"
    );
    let parts = organize::library_parts()?;
    ensure!(
        parts.iter().any(|p| p.placeable && !p.name.is_empty()),
        "no placeable library part"
    );
    for kind in [
        organize::PartKind::Window,
        organize::PartKind::Door,
        organize::PartKind::Object,
        organize::PartKind::Lamp,
        organize::PartKind::Zone,
        organize::PartKind::Label,
        organize::PartKind::Skylight,
    ] {
        ensure!(
            parts
                .iter()
                .any(|p| p.kind == kind && p.placeable && !p.file.is_empty()),
            "no part of kind {kind:?} among {}: {}",
            parts.len(),
            census(&parts)
        );
    }
    organize::reload_libraries()?;
    ensure!(
        organize::libraries()?.len() == libraries.len()
            && organize::library_parts()?.len() == parts.len(),
        "reloading changed the libraries"
    );
    // A hotlink cannot be made from here, so only the listing is checked.
    for hotlink in organize::hotlinks()? {
        ensure!(!hotlink.source.is_empty(), "{hotlink:?}");
    }
    Ok(())
}

/// How many parts there are of each kind, and what those named like a window, door, lamp and so on
/// are listed as, with the subtypes above them.
fn census(parts: &[organize::LibraryPart]) -> String {
    let mut kinds: Vec<(organize::PartKind, usize)> = Vec::new();
    for part in parts {
        match kinds.iter_mut().find(|(kind, _)| *kind == part.kind) {
            Some((_, count)) => *count += 1,
            None => kinds.push((part.kind, 1)),
        }
    }
    let mut samples = Vec::new();
    for word in ["Window", "Door", "Skylight", "Lamp", "Zone", "Label"] {
        let named = parts
            .iter()
            .filter(|p| p.placeable && (p.name.contains(word) || p.file.contains(word)))
            .take(4);
        for p in named {
            samples.push(format!(
                "{word}: #{} {:?} \"{}\" id {} under {}",
                p.index,
                p.kind,
                p.name,
                p.id,
                ancestors(parts, p)
            ));
        }
    }
    let last = parts.iter().map(|p| p.index).max();
    format!("kinds {kinds:?}; highest index {last:?}; {samples:#?}")
}

/// The names of the subtypes a part belongs to, nearest first. An id that no listed part has ends
/// the chain and is given as it is.
fn ancestors(parts: &[organize::LibraryPart], part: &organize::LibraryPart) -> String {
    // The part of an id before the revision.
    fn main(id: &str) -> &str {
        id.split_once("}-").map_or(id, |(main, _)| main)
    }
    let mut chain = Vec::new();
    let mut current = part;
    while chain.len() < 8 && !current.parent_id.is_empty() {
        let parent = main(&current.parent_id);
        if parent == main(&current.id) {
            break;
        }
        let Some(next) = parts.iter().find(|p| main(&p.id) == parent) else {
            chain.push(current.parent_id.clone());
            break;
        };
        chain.push(format!("\"{}\"", next.name));
        current = next;
    }
    format!("[{}]", chain.join(", "))
}

fn not_a_hotlink(spot: (f64, f64)) -> Result<()> {
    let mut guid = Guid::NULL;
    undoable!("Selftest line", { guid = line(spot, 0.0)? })?;
    ensure!(organize::update_hotlink(guid).is_err(), "updated a line");
    let broken = undoable!("Selftest break", { organize::break_hotlink(guid)? });
    ensure!(broken.is_err(), "broke a line");
    let deleted = undoable!("Selftest delete", { organize::delete_hotlink(guid)? });
    ensure!(deleted.is_err(), "deleted a line as a hotlink");
    element::info(guid)?;
    Ok(())
}

fn teamwork(spot: (f64, f64)) -> Result<()> {
    if organize::teamwork_connected()? {
        return Ok(());
    }
    let mut guid = Guid::NULL;
    undoable!("Selftest line", { guid = line(spot, 0.0)? })?;
    ensure!(
        organize::reserve(&[guid]).is_err(),
        "reserved without a server"
    );
    ensure!(organize::reserve(&[])?.is_empty());
    organize::release(&[])
}

fn stories() -> Result<()> {
    // Left over if an earlier run crashed.
    remove_stories()?;
    let before = project::stories()?;
    let current = project::current_story()?.index;
    let result = story_changes(before.len());
    let removed = remove_stories();
    let back = organize::go_to_story(current);
    result?;
    removed?;
    back?;
    let after = project::stories()?;
    ensure!(after == before, "stories differ: {before:?} -> {after:?}");
    Ok(())
}

fn story(name: &str) -> Result<project::Story> {
    project::stories()?
        .into_iter()
        .find(|s| s.name == name)
        .ok_or_else(|| Error::Other(format!("no story {name}")))
}

/// Adds two stories on top, so that no existing one is moved.
fn story_changes(count: usize) -> Result<()> {
    let lower = format!("{STORY} lower");
    let upper = format!("{STORY} upper");
    let renamed = format!("{STORY} renamed");
    let top = project::stories()?
        .last()
        .map(|s| s.index)
        .ok_or_else(|| Error::Other("the project has no story".into()))?;
    organize::add_story(Place::Above(top), &lower, 2.7)?;
    organize::add_story(Place::Above(story(&lower)?.index), &upper, 2.5)?;
    ensure!(project::stories()?.len() == count + 2);
    let gap = story(&upper)?.level - story(&lower)?.level;
    ensure!(close(gap, 2.7), "height of the new story: {gap}");

    organize::set_story_height(story(&lower)?.index, 3.2)?;
    let gap = story(&upper)?.level - story(&lower)?.level;
    ensure!(close(gap, 3.2), "height after the change: {gap}");

    let level = story(&lower)?.level + 4.0;
    organize::set_story_elevation(story(&upper)?.index, level)?;
    let read = story(&upper)?.level;
    ensure!(close(read, level), "elevation {level} read as {read}");

    let index = story(&upper)?.index;
    organize::rename_story(index, &renamed)?;
    ensure!(story(&renamed)?.index == index);

    organize::go_to_story(index)?;
    ensure!(project::current_story()?.index == index);

    // Below one of our own, so that only that one moves up.
    let middle = format!("{STORY} middle");
    organize::add_story(Place::Below(index), &middle, 1.5)?;
    ensure!(project::stories()?.len() == count + 3);
    let (middle, above) = (story(&middle)?, story(&renamed)?);
    ensure!(
        middle.index + 1 == above.index && close(above.level - middle.level, 1.5),
        "below {above:?}: {middle:?}"
    );
    let all = project::stories()?;
    ensure!(
        all.windows(2)
            .all(|w| w[0].index + 1 == w[1].index && w[0].level <= w[1].level),
        "not from the lowest to the highest: {all:?}"
    );

    let top = story(&renamed)?.index;
    ensure!(matches!(
        organize::add_story(Place::Above(top), "a\0b", 3.0),
        Err(Error::Other(_))
    ));
    for height in [0.0, -1.0, f64::NAN] {
        ensure!(organize::add_story(Place::Above(top), STORY, height).is_err());
        ensure!(organize::set_story_height(top, height).is_err());
    }
    ensure!(organize::set_story_elevation(top, f64::NAN).is_err());
    ensure!(organize::rename_story(top, "a\0b").is_err());
    ensure!(organize::delete_story(999).is_err(), "deleted story 999");
    ensure!(
        project::stories()? == all,
        "a refused call changed the stories"
    );

    // Its elements go with a story.
    organize::go_to_story(top)?;
    let mut on_it = Guid::NULL;
    undoable!("Selftest line on the story", {
        on_it = line((0.0, 0.0), 0.0)?
    })?;
    ensure!(element::info(on_it)?.story == top);
    organize::delete_story(top)?;
    ensure!(
        element::info(on_it).is_err(),
        "the element outlived its story"
    );
    Ok(())
}

/// Deletes the stories of this check, which have no elements, from the top down.
fn remove_stories() -> Result<()> {
    while let Some(found) = project::stories()?
        .into_iter()
        .rev()
        .find(|s| s.name.starts_with(STORY))
    {
        organize::delete_story(found.index)?;
    }
    Ok(())
}

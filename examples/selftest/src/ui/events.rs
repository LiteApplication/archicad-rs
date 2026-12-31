//! Event subscriptions, element observers and our own window.
//!
//! The automatic run changes things and notes what it expects to hear. Archicad need not deliver
//! everything before the run ends, so what is missing then is checked by the next run or by
//! "show what fired". What only the user can do is checked by "show what fired" alone.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use archicad::element;
use archicad::events::{
    self, AttributeReplacement, ElementEvent, ElementEventKind, NavigatorMap, Subscription,
    ViewEvent, ViewEventKind,
};
use archicad::integration::AttributeKind;
use archicad::organize::{self, Place};
use archicad::{Error, Guid, Result, documentation, project, report};

use crate::harness::{Tester, ensure};
use crate::helper;

const NAME: &str = "Selftest events";

#[derive(Default)]
struct Seen {
    elements: Vec<ElementEvent>,
    counts: BTreeMap<String, usize>,
    failed: Vec<String>,
    subscriptions: Vec<Subscription>,
    views: Vec<ViewEvent>,
    replacements: Vec<AttributeReplacement>,
    tools: Vec<i32>,
    defaults: Vec<i32>,
}

/// Handlers added by a run, to see who still hears.
struct Temporary {
    /// Unsubscribed before anything happened.
    gone: Rc<Cell<usize>>,
    /// Added after a handler that panics and fails.
    stays: Rc<Cell<usize>>,
    /// Unsubscribes itself on its first call.
    once: Rc<Cell<usize>>,
    last: Rc<RefCell<Vec<Option<Guid>>>>,
    subscriptions: Vec<Subscription>,
}

/// What the last automatic run expects to have heard.
struct Run {
    /// Created by the other add-on.
    new: Guid,
    /// Observed, moved, copied and deleted.
    watched: Guid,
    /// Observed, no longer observed, then moved.
    dropped: Guid,
    /// Never observed, moved.
    unwatched: Guid,
    /// Observed, its height changed.
    changed: Guid,
    /// Observed, a property set.
    renamed: Guid,
    /// Whether a user-defined property could be set on it.
    custom: bool,
    copies: Vec<Guid>,
    type_id: i32,
    /// What has to be counted more often than it was before.
    counts: Vec<(&'static str, &'static str, usize)>,
    /// The view folder that was made, renamed and deleted.
    folder: Option<Guid>,
    temporary: Temporary,
}

/// What the user was asked to do by hand.
#[derive(Clone, Copy)]
struct Manual {
    wall: Guid,
    tools: usize,
    defaults: usize,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
    static EXPECTED: RefCell<Option<Run>> = const { RefCell::new(None) };
    static MANUAL: Cell<Option<Manual>> = const { Cell::new(None) };
    static WINDOW_OPENED: Cell<bool> = const { Cell::new(false) };
}

fn count(what: String) {
    SEEN.with_borrow_mut(|seen| *seen.counts.entry(what).or_default() += 1);
}

fn counted(what: &str) -> usize {
    SEEN.with_borrow(|seen| seen.counts.get(what).copied().unwrap_or(0))
}

fn keep(name: &str, outcome: Result<Subscription>) {
    SEEN.with_borrow_mut(|seen| match outcome {
        Ok(subscription) => seen.subscriptions.push(subscription),
        Err(error) => seen.failed.push(format!("{name}: {error}")),
    });
}

/// Teamwork, licensing and (on Archicad 25) attribute events may be unavailable.
fn optional(name: &str, outcome: Result<Subscription>) {
    match outcome {
        Ok(subscription) => SEEN.with_borrow_mut(|seen| seen.subscriptions.push(subscription)),
        Err(error) => count(format!("unavailable: {name} ({error})")),
    }
}

pub fn load() {
    keep(
        "element",
        events::on_element(|event| {
            SEEN.with_borrow_mut(|seen| {
                if seen.elements.len() < 100_000 {
                    seen.elements.push(*event);
                }
            });
            Ok(())
        }),
    );
    keep(
        "selection",
        events::on_selection_change(|_| {
            count("selection".into());
            Ok(())
        }),
    );
    keep(
        "tool",
        events::on_tool_change(|change| {
            count("tool".into());
            SEEN.with_borrow_mut(|seen| seen.tools.push(change.type_id));
            Ok(())
        }),
    );
    keep(
        "defaults",
        events::on_defaults_change(|change| {
            count("tool defaults".into());
            SEEN.with_borrow_mut(|seen| seen.defaults.push(change.type_id));
            Ok(())
        }),
    );
    keep(
        "project",
        events::on_project_event(|event| {
            count(format!("project {event:?}"));
            Ok(())
        }),
    );
    for map in [
        NavigatorMap::Project,
        NavigatorMap::PublicViews,
        NavigatorMap::MyViews,
        NavigatorMap::Layouts,
        NavigatorMap::PublisherSets,
    ] {
        let outcome = events::on_view_event(map, move |event| {
            count(format!("view {:?} {:?}", event.map, event.kind));
            if event.map != map {
                count("view of another map".into());
            }
            SEEN.with_borrow_mut(|seen| {
                if seen.views.len() < 10_000 {
                    seen.views.push(*event);
                }
            });
            Ok(())
        });
        match map {
            // Teamwork has the one, and not every project the other.
            NavigatorMap::MyViews | NavigatorMap::PublisherSets => optional("view", outcome),
            _ => keep("view", outcome),
        }
    }
    keep(
        "attribute replacement",
        events::on_attribute_replacement(|replaced| {
            count("attribute replacement".into());
            SEEN.with_borrow_mut(|seen| seen.replacements.extend_from_slice(replaced));
            Ok(())
        }),
    );
    optional(
        "element reservation",
        events::on_element_reservation_change(|_| {
            count("element reservation".into());
            Ok(())
        }),
    );
    optional(
        "lockable reservation",
        events::on_lockable_reservation_change(|_| {
            count("lockable reservation".into());
            Ok(())
        }),
    );
    optional(
        "license",
        events::on_license_change(|_| {
            count("license".into());
            Ok(())
        }),
    );
    optional(
        "attribute change",
        events::on_attribute_change(|change| {
            count(format!("attributes {:?}", change.kind));
            if change.attributes.is_empty() {
                count("attribute change without attributes".into());
            }
            Ok(())
        }),
    );
}

/// The kinds heard for an element.
fn kinds(guid: Guid) -> Vec<ElementEventKind> {
    SEEN.with_borrow(|seen| {
        seen.elements
            .iter()
            .filter(|e| e.guid == Some(guid))
            .map(|e| e.kind)
            .collect()
    })
}

/// Whether one of these kinds was heard for the element.
fn heard(guid: Guid, wanted: &[ElementEventKind]) -> Result<()> {
    let got = kinds(guid);
    ensure!(
        got.iter().any(|k| wanted.contains(k)),
        "none of {wanted:?}: {got:?}"
    );
    Ok(())
}

fn not_heard_changing(guid: Guid) -> Result<()> {
    let got = kinds(guid);
    ensure!(
        !got.iter()
            .any(|k| matches!(k, ElementEventKind::Edit | ElementEventKind::Change)),
        "heard of an element that is not observed: {got:?}"
    );
    Ok(())
}

/// Every check of what a run triggered, evaluated now.
fn outcomes(run: &Run) -> Vec<(String, Result<()>)> {
    use ElementEventKind as Kind;
    let mut all: Vec<(String, Result<()>)> = Vec::new();
    let mut add = |name: &str, outcome: Result<()>| all.push((format!("events: {name}"), outcome));
    add("a new element is reported", heard(run.new, &[Kind::New]));
    add(
        "a moved element is reported",
        heard(run.watched, &[Kind::Edit, Kind::Change]),
    );
    add(
        "a deleted element is reported",
        heard(run.watched, &[Kind::Delete]),
    );
    add(
        "changed settings are reported",
        heard(run.changed, &[Kind::Change, Kind::Edit]),
    );
    add(
        "a set Element ID is reported",
        heard(run.renamed, &[Kind::Change, Kind::PropertyValueChange]),
    );
    if run.custom {
        add(
            "a user-defined property value is reported as one",
            heard(run.renamed, &[Kind::PropertyValueChange]),
        );
    }
    let copied = || -> Result<()> {
        ensure!(!run.copies.is_empty(), "nothing was copied");
        for &copy in &run.copies {
            heard(copy, &[Kind::New, Kind::Copy])?;
        }
        Ok(())
    };
    add("a copy is reported", copied());
    add("stop_observing ends it", not_heard_changing(run.dropped));
    add(
        "only observed elements report changes",
        not_heard_changing(run.unwatched),
    );
    let typed = SEEN.with_borrow(|seen| -> Result<()> {
        for event in &seen.elements {
            let marker = matches!(event.kind, Kind::BeginEvents | Kind::EndEvents);
            ensure!(
                marker == event.guid.is_none() && marker == event.type_id.is_none(),
                "{event:?}"
            );
            ensure!(!matches!(event.kind, Kind::Other(_)), "{event:?}");
            if event.guid == Some(run.watched) {
                ensure!(event.type_id == Some(run.type_id), "wrong type: {event:?}");
            }
        }
        Ok(())
    });
    add("element events carry guid and type, markers neither", typed);
    for &(name, key, before) in &run.counts {
        let now = counted(key);
        add(
            name,
            if now > before {
                Ok(())
            } else {
                Err(Error::Other(format!("no \"{key}\" event")))
            },
        );
    }
    if let Some(folder) = run.folder {
        let views = || -> Result<()> {
            let got: Vec<ViewEventKind> = SEEN.with_borrow(|seen| {
                seen.views
                    .iter()
                    .filter(|e| e.item == folder && e.map == NavigatorMap::PublicViews)
                    .map(|e| e.kind)
                    .collect()
            });
            for kind in [
                ViewEventKind::Inserted,
                ViewEventKind::Modified,
                ViewEventKind::Deleted,
            ] {
                ensure!(got.contains(&kind), "no {kind:?}: {got:?}");
            }
            ensure!(
                counted("view of another map") == 0,
                "a handler heard another map"
            );
            Ok(())
        };
        add("a view folder is inserted, modified and deleted", views());
    }
    let temporary = &run.temporary;
    let subscribers = || -> Result<()> {
        ensure!(temporary.gone.get() == 0, "heard after unsubscribe");
        ensure!(
            temporary.stays.get() > 0,
            "a handler after a panicking one heard nothing"
        );
        ensure!(
            temporary.once.get() == 1,
            "the handler that unsubscribes itself ran {} times",
            temporary.once.get()
        );
        let last = temporary.last.borrow();
        ensure!(last.contains(&Some(run.watched)), "heard: {last:?}");
        Ok(())
    };
    add(
        "several handlers, unsubscribing and failing ones",
        subscribers(),
    );
    all
}

/// Records the checks as tests and removes the handlers of the run.
fn conclude(t: &mut Tester, run: Run, results: Vec<(String, Result<()>)>) {
    for (name, outcome) in results {
        t.test(&name, || outcome);
    }
    release(&run);
}

fn release(run: &Run) {
    for &subscription in &run.temporary.subscriptions {
        let _ = events::unsubscribe(subscription);
    }
}

fn temporary() -> Result<Temporary> {
    let mut subscriptions = Vec::new();
    let counter = || {
        let hits = Rc::new(Cell::new(0_usize));
        (hits.clone(), hits)
    };
    let (gone, hit) = counter();
    let subscription = events::on_element(move |_| {
        hit.set(hit.get() + 1);
        Ok(())
    })?;
    events::unsubscribe(subscription)?;
    events::unsubscribe(subscription)?;

    let mut calls = 0;
    subscriptions.push(events::on_element(move |_| {
        calls += 1;
        if calls == 1 {
            panic!("expected panic in an event handler");
        }
        Err(Error::Other("expected error in an event handler".into()))
    })?);

    let last = Rc::new(RefCell::new(Vec::new()));
    let (stays, hit) = counter();
    let lasts = last.clone();
    subscriptions.push(events::on_element(move |change| {
        hit.set(hit.get() + 1);
        lasts.borrow_mut().push(change.guid);
        Ok(())
    })?);

    let (once, hit) = counter();
    let own = Rc::new(Cell::new(None::<Subscription>));
    let this = own.clone();
    let subscription = events::on_element(move |_| {
        hit.set(hit.get() + 1);
        match this.get() {
            Some(subscription) => events::unsubscribe(subscription),
            None => Ok(()),
        }
    })?;
    own.set(Some(subscription));
    subscriptions.push(subscription);
    Ok(Temporary {
        gone,
        stays,
        once,
        last,
        subscriptions,
    })
}

fn observed(at: (f64, f64)) -> Result<Guid> {
    let wall = super::wall(at)?;
    events::observe(wall)?;
    Ok(wall)
}

/// Creates, changes, copies, selects and deletes walls.
fn change_elements(spots: [(f64, f64); 6]) -> Result<Run> {
    let temporary = temporary()?;
    let watched = observed(spots[0])?;
    events::observe(watched)?;
    let type_id = element::info(watched)?.type_id;

    let dropped = observed(spots[1])?;
    events::stop_observing(dropped)?;
    events::stop_observing(dropped)?;
    let unwatched = super::wall(spots[2])?;
    events::stop_observing(unwatched)?;
    let changed = observed(spots[3])?;
    let renamed = observed(spots[4])?;
    // Archicad does not tell an add-on about its own changes, so the other one makes them.
    let done = helper::ask([watched, dropped, unwatched, changed, renamed], spots[5])?;
    Ok(Run {
        new: done.new,
        watched,
        dropped,
        unwatched,
        changed,
        renamed,
        custom: done.custom,
        copies: done.copies,
        type_id,
        counts: Vec::new(),
        folder: None,
        temporary,
    })
}

/// Goes to another story and back, adding one for the purpose if there is only one.
fn change_story() -> Result<()> {
    let current = project::current_story()?.index;
    let other = project::stories()?
        .iter()
        .map(|s| s.index)
        .find(|&index| index != current);
    let added = other.is_none();
    if added {
        organize::add_story(Place::Above(current), NAME, 3.0)?;
    }
    let went = organize::go_to_story(other.unwrap_or(current + 1));
    let back = organize::go_to_story(current);
    let removed = match added {
        true => organize::delete_story(current + 1),
        false => Ok(()),
    };
    went?;
    back?;
    removed
}

/// Makes, renames, opens and deletes a view folder and a view.
fn change_views() -> Result<Guid> {
    let story = documentation::items(documentation::Map::Project)?
        .into_iter()
        .find(|item| item.kind == documentation::ItemKind::Story)
        .ok_or_else(|| Error::Other("no story in the project map".into()))?;
    let current = project::current_story()?.index;
    let folder = documentation::new_view_folder(None, NAME)?;
    let changed = documentation::rename_view(folder, "Selftest events renamed").and_then(|()| {
        let view = documentation::save_view(story.id, Some(folder), Some(NAME))?;
        let opened = documentation::open_view(view);
        documentation::delete_view(view)?;
        opened
    });
    let deleted = documentation::delete_view(folder);
    let back = organize::go_to_story(current);
    changed?;
    deleted?;
    back?;
    Ok(folder)
}

/// Does what raises project, view and attribute events, and notes what to expect.
fn change_project(run: &mut Run) -> Result<()> {
    let mut expect = |name: &'static str, key: &'static str| {
        run.counts.push((name, key, counted(key)));
    };
    expect("changing the story is reported", "project ChangeFloor");
    expect("changing the window is reported", "project ChangeWindow");
    expect(
        "changing the database is reported",
        "project ChangeProjectDatabase",
    );
    expect(
        "reloading the libraries is reported",
        "project ChangeLibrary",
    );
    expect("an opened view is reported", "view PublicViews Opened");
    let layer_name = "archicad-rs selftest events";
    let attributes = SEEN.with_borrow(|seen| {
        !seen
            .counts
            .keys()
            .any(|k| k.starts_with("unavailable: attribute change"))
    });
    let new_layer = !project::layers()?.iter().any(|l| l.name == layer_name);
    if attributes {
        expect("a modified attribute is reported", "attributes Modified");
        if new_layer {
            expect("a created attribute is reported", "attributes Created");
        }
    }

    let layer = project::ensure_layer(layer_name)?;
    organize::set_layer_hidden(&layer, !layer.hidden)?;
    organize::set_layer_hidden(&layer, layer.hidden)?;
    change_story()?;
    let shown_3d = documentation::show_3d();
    documentation::show_floor_plan(None)?;
    shown_3d?;
    organize::reload_libraries()?;
    run.folder = Some(change_views()?);
    Ok(())
}

pub fn run(t: &mut Tester) {
    let spots = [t.spot(), t.spot(), t.spot(), t.spot(), t.spot(), t.spot()];
    // What the run before could not check itself.
    if let Some(run) = EXPECTED.take() {
        let results = outcomes(&run)
            .into_iter()
            .map(|(name, outcome)| (format!("{name} (the run before)"), outcome))
            .collect();
        conclude(t, run, results);
    }

    t.test("events: the load hook subscribed", || {
        SEEN.with_borrow(|seen| {
            ensure!(seen.failed.is_empty(), "{:?}", seen.failed);
            let all = &seen.subscriptions;
            for (i, one) in all.iter().enumerate() {
                ensure!(!all[..i].contains(one), "two handlers share {one:?}");
            }
            Ok(())
        })
    });
    t.test("events: observing nothing is an error", || {
        ensure!(events::observe(Guid::NULL).is_err());
        Ok(())
    });

    let mut made = None;
    t.test("events: the changes that raise events", || {
        SEEN.with_borrow_mut(|seen| {
            seen.elements.clear();
            seen.views.clear();
        });
        let mut run = change_elements(spots)?;
        let noted = change_project(&mut run);
        made = Some(run);
        noted
    });
    let Some(run) = made else {
        return;
    };
    let results = outcomes(&run);
    let missing: Vec<&str> = results
        .iter()
        .filter(|(_, outcome)| outcome.is_err())
        .map(|(name, _)| name.as_str())
        .collect();
    if missing.is_empty() {
        conclude(t, run, results);
    } else {
        t.look(&format!(
            "events: not (yet) as expected, run again or choose \"Show what events and handlers \
             fired\" to check: {}",
            missing.join("; ")
        ));
        EXPECTED.set(Some(run));
    }
}

/// Observes the wall and notes the counts, before the user does things by hand.
pub fn prepare_manual(wall: Guid) -> Result<()> {
    events::observe(wall)?;
    MANUAL.set(Some(Manual {
        wall,
        tools: counted("tool"),
        defaults: counted("tool defaults"),
    }));
    Ok(())
}

fn verify_manual(t: &mut Tester, manual: Manual) {
    use ElementEventKind as Kind;
    t.test("events: undo and redo by hand were reported", || {
        for kind in [
            Kind::UndoCreated,
            Kind::RedoCreated,
            Kind::UndoModified,
            Kind::RedoModified,
            Kind::UndoDeleted,
            Kind::RedoDeleted,
        ] {
            heard(manual.wall, &[kind])?;
        }
        Ok(())
    });
    t.test(
        "events: a classification change by hand was reported",
        || heard(manual.wall, &[Kind::ClassificationChange]),
    );
    t.test(
        "events: another tool and its default settings were reported",
        || {
            ensure!(counted("tool") > manual.tools, "no tool change");
            ensure!(
                counted("tool defaults") > manual.defaults,
                "no change of defaults"
            );
            SEEN.with_borrow(|seen| {
                ensure!(
                    seen.tools.iter().any(|&id| id > 0),
                    "tools: {:?}",
                    seen.tools
                );
                ensure!(
                    seen.defaults.iter().any(|&id| id > 0),
                    "defaults: {:?}",
                    seen.defaults
                );
                Ok(())
            })
        },
    );
    t.test("events: a replaced attribute was reported", || {
        let surface = AttributeKind::Surface.type_id()?;
        SEEN.with_borrow(|seen| {
            ensure!(
                seen.replacements
                    .iter()
                    .any(|r| r.type_id == surface && r.old != r.new),
                "{:?}",
                seen.replacements
            );
            Ok(())
        })
    });
    let available = SEEN.with_borrow(|seen| {
        !seen
            .counts
            .keys()
            .any(|k| k.starts_with("unavailable: attribute change"))
    });
    if available {
        t.test("events: a deleted attribute was reported", || {
            ensure!(counted("attributes Deleted") > 0);
            ensure!(counted("attribute change without attributes") == 0);
            Ok(())
        });
    }
}

/// Checks what arrived, once Archicad has delivered it.
pub fn verify(t: &mut Tester) {
    match EXPECTED.take() {
        Some(run) => {
            let results = outcomes(&run);
            conclude(t, run, results);
        }
        None => t.look("events: nothing of an automatic run is left to check"),
    }
    if let Some(manual) = MANUAL.get() {
        verify_manual(t, manual);
    }
    if WINDOW_OPENED.get() {
        t.test(
            "events: our window was activated, rebuilt and closed",
            || {
                for kind in ["Activate", "Rebuild", "Close"] {
                    ensure!(counted(&format!("window {kind}")) > 0, "no {kind}");
                }
                ensure!(
                    counted("window stale handler") == 0,
                    "the replaced handler ran"
                );
                Ok(())
            },
        );
    }
}

pub fn summary() -> String {
    SEEN.with_borrow(|seen| {
        let mut lines = vec![format!("element events: {}", seen.elements.len())];
        lines.extend(seen.counts.iter().map(|(what, n)| format!("{what}: {n}")));
        lines.join("\n")
    })
}

/// Any GUID of your own: it identifies the window.
const WINDOW: Guid = Guid {
    bytes: *b"rust-selftest-w1",
};

/// The "own window" menu item.
pub fn window() -> Result<()> {
    // Replaced by the second one before anything can happen to the window but opening it.
    let stale = Rc::new(Cell::new(false));
    let replaced = stale.clone();
    let first = events::open_window(WINDOW, "Selftest window", move |_| {
        if replaced.get() {
            count("window stale handler".into());
        }
        Ok(())
    })?;
    stale.set(true);
    WINDOW_OPENED.set(true);
    let second = events::open_window(WINDOW, "Selftest window", |event| {
        count(format!("window {event:?}"));
        report!("selftest window: {event:?}")
    })?;
    if first == second {
        return Err(Error::Other(
            "the second handler got the first's subscription".into(),
        ));
    }
    report!("Switch away from the window and back, rebuild it, close it, then show what fired.")
}

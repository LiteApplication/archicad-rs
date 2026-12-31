//! Event notifications: closures that Archicad calls when something happens.
//!
//! Subscribe from anywhere, usually once when the add-on loads, so that nothing is missed:
//!
//! ```no_run
//! use archicad::{events, report};
//!
//! fn setup() -> archicad::Result<()> {
//!     events::on_selection_change(|change| report!("last selected: {:?}", change.last))?;
//!     events::on_element(|event| {
//!         if let (events::ElementEventKind::New, Some(guid)) = (event.kind, event.guid) {
//!             events::observe(guid)?; // to hear about later changes to it
//!         }
//!         Ok(())
//!     })?;
//!     Ok(())
//! }
//!
//! fn hello() -> archicad::Result<()> {
//!     Ok(())
//! }
//!
//! archicad::menu_addon! {
//!     load => setup,
//!     "hello" => hello,
//! }
//! # fn main() {}
//! ```
//!
//! The `load` line also makes Archicad load the add-on when it starts instead of at the first
//! menu click. With your own [`Addon`](crate::Addon), call these functions in `load` and
//! register with `addon!(MyAddon, preload)`.
//!
//! # Your own changes
//!
//! Archicad does not tell an add-on about the changes it makes to elements itself: an element
//! handler hears what the user and other add-ons do. On Archicad 30, selecting elements or
//! refreshing visibility from code was not reported at all, not even another add-on doing it,
//! while view and window changes were.
//!
//! # Handlers
//!
//! - A handler is `FnMut(&Event) -> archicad::Result<()>`. Errors and panics are written to
//!   the report window; they never reach Archicad.
//! - Handlers run on Archicad's main thread, also while one of your menu functions runs, if
//!   that function does something that Archicad reports back. Do not hold a `RefCell` borrow or a
//!   lock that the handler also takes across calls into Archicad.
//! - A handler is never re-entered. Events raised while it runs, typically by its own calls,
//!   are queued and delivered when it returns. A handler that keeps raising its own events is
//!   cut off after 10000 of them and the rest are dropped.
//! - Queued events are delivered late, so anything Archicad only offers during the
//!   notification (such as the parent element or the edit transformation) may be gone.
//! - Keep handlers short, and avoid message boxes in them: use [`report!`](crate::report!).
//!
//! Subscriptions end with [`unsubscribe`] or when the add-on is unloaded.
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::{Error, Guid, Result};

#[cfg(archicad_native)]
mod bridge;

/// How many events may wait for one busy handler, and be delivered in one go.
const QUEUE_LIMIT: usize = 10_000;

/// Identifies a handler, for [`unsubscribe`]. Dropping it changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subscription(u64);

/// What happened to an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementEventKind {
    /// Notifications of one operation follow. Archicad may send it twice.
    BeginEvents,
    /// No more notifications for this operation. Archicad may send it twice.
    EndEvents,
    New,
    /// The element is a copy that was just made.
    Copy,
    /// Parameters changed (observed elements only, like the ones below).
    Change,
    /// Moved, rotated, mirrored, stretched and so on.
    Edit,
    Delete,
    UndoCreated,
    UndoModified,
    UndoDeleted,
    RedoCreated,
    RedoModified,
    RedoDeleted,
    PropertyValueChange,
    ClassificationChange,
    /// A value this library does not know.
    Other(i32),
}

impl ElementEventKind {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        match code {
            -1 => Self::BeginEvents,
            -2 => Self::EndEvents,
            1 => Self::New,
            2 => Self::Copy,
            3 => Self::Change,
            4 => Self::Edit,
            5 => Self::Delete,
            11 => Self::UndoCreated,
            12 => Self::UndoModified,
            13 => Self::UndoDeleted,
            14 => Self::RedoCreated,
            15 => Self::RedoModified,
            16 => Self::RedoDeleted,
            17 => Self::PropertyValueChange,
            18 => Self::ClassificationChange,
            other => Self::Other(other),
        }
    }
}

/// An element was created, or an observed one was touched. See [`on_element`].
///
/// Do not change the model in response to the undo and redo kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementEvent {
    pub kind: ElementEventKind,
    /// `None` for `BeginEvents` and `EndEvents`.
    pub guid: Option<Guid>,
    /// An `api::enums::ElemTypeID` value; `None` for `BeginEvents` and `EndEvents`.
    pub type_id: Option<i32>,
}

/// The selection changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionChange {
    /// The element selected last, if any. [`crate::selection()`] gives all of them.
    pub last: Option<Guid>,
}

/// The user switched to another tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolChange {
    /// The element type of the new tool, an `api::enums::ElemTypeID` value
    /// (zero for tools that create no element, such as the arrow).
    pub type_id: i32,
}

/// The default settings of a tool changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultsChange {
    /// An `api::enums::ElemTypeID` value.
    pub type_id: i32,
}

/// Something happened to the project or the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectEvent {
    New,
    NewAndReset,
    Open,
    /// The project is about to be saved.
    PreSave,
    Save,
    Close,
    Quit,
    /// The project is about to be autosaved.
    TempSave,
    SendChanges,
    ReceiveChanges,
    ChangeProjectDatabase,
    ChangeWindow,
    ChangeFloor,
    ChangeLibrary,
    /// An open, merge or drag-and-drop finished.
    AllInputFinished,
    UnitChanged,
    SideviewCreated,
    SideviewRebuilt,
    PropertyVisibilityChanged,
    ClassificationVisibilityChanged,
    ShowIn3DChanged,
    /// A value this library does not know.
    Other(i32),
}

impl ProjectEvent {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        match code {
            0x1 => Self::New,
            0x2 => Self::NewAndReset,
            0x4 => Self::Open,
            0x8 => Self::PreSave,
            0x10 => Self::Save,
            0x20 => Self::Close,
            0x40 => Self::Quit,
            0x80 => Self::TempSave,
            0x8000 => Self::SendChanges,
            0x1_0000 => Self::ReceiveChanges,
            0x4_0000 => Self::ChangeProjectDatabase,
            0x8_0000 => Self::ChangeWindow,
            0x10_0000 => Self::ChangeFloor,
            0x20_0000 => Self::ChangeLibrary,
            0x40_0000 => Self::AllInputFinished,
            0x80_0000 => Self::UnitChanged,
            0x100_0000 => Self::SideviewCreated,
            0x200_0000 => Self::SideviewRebuilt,
            0x400_0000 => Self::PropertyVisibilityChanged,
            0x800_0000 => Self::ClassificationVisibilityChanged,
            0x1000_0000 => Self::ShowIn3DChanged,
            other => Self::Other(other),
        }
    }
}

/// One of the Project Navigator's maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigatorMap {
    Project = 1,
    PublicViews = 2,
    MyViews = 3,
    Layouts = 4,
    PublisherSets = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewEventKind {
    Inserted,
    Modified,
    Deleted,
    Opened,
    Begin,
    End,
    /// A value this library does not know.
    Other(i32),
}

/// A Project Navigator item changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewEvent {
    pub kind: ViewEventKind,
    pub map: NavigatorMap,
    /// The navigator item.
    pub item: Guid,
}

/// An attribute that was deleted and replaced by another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttributeReplacement {
    /// An `API_AttrTypeID` value.
    pub type_id: i32,
    /// Index of the deleted attribute.
    pub old: i32,
    /// Index of the attribute used instead.
    pub new: i32,
}

/// Teamwork: element reservations changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReservationChange {
    /// Elements that were reserved, each with the id of the member who did.
    pub reserved: Vec<(Guid, i32)>,
    pub released: Vec<Guid>,
    pub deleted: Vec<Guid>,
}

/// Teamwork: the reservation of a lockable object (attribute, favorite and so on) changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockChange {
    pub object: Guid,
    /// Id of the member who holds it now; zero when nobody does.
    pub owner: i32,
}

/// A license was borrowed or returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LicenseChange {
    Borrowed,
    Returned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeChangeKind {
    Created,
    Modified,
    Deleted,
}

/// Attributes (layers, fills and so on) were created, modified or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeChange {
    pub kind: AttributeChangeKind,
    pub attributes: Vec<Guid>,
}

/// Something happened to a window made with [`open_window`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowEvent {
    /// The user chose Rebuild: draw the content again.
    Rebuild,
    Activate,
    /// The window was closed. Its handler is removed after this call.
    Close,
}

#[derive(Debug, Clone)]
#[cfg_attr(not(archicad_native), allow(dead_code))]
enum Event {
    Element(ElementEvent),
    Selection(SelectionChange),
    Tool(ToolChange),
    Defaults(DefaultsChange),
    Project(ProjectEvent),
    View(ViewEvent),
    AttributeReplacements(Vec<AttributeReplacement>),
    Reservation(ReservationChange),
    Lock(LockChange),
    License(LicenseChange),
    Attributes(AttributeChange),
    Window(WindowEvent),
}

/// What Archicad has to be asked for. The handlers of one source share one native callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Element,
    Selection,
    Tool,
    Defaults,
    Project,
    View(NavigatorMap),
    AttributeReplacement,
    ElementReservation,
    LockableReservation,
    License,
    Attributes,
    /// Installed by opening the window, not through [`native_listen`].
    Window(Guid),
}

impl Source {
    /// The numbers cpp/events.cpp knows the sources by, and the navigator map.
    #[cfg(archicad_native)]
    fn code(self) -> Option<(i32, i32)> {
        Some(match self {
            Source::Element => (0, 0),
            Source::Selection => (1, 0),
            Source::Tool => (2, 0),
            Source::Defaults => (3, 0),
            Source::Project => (4, 0),
            Source::View(map) => (5, map as i32),
            Source::AttributeReplacement => (6, 0),
            Source::ElementReservation => (7, 0),
            Source::LockableReservation => (8, 0),
            Source::License => (9, 0),
            Source::Attributes => (10, 0),
            Source::Window(_) => return None,
        })
    }
}

type Handler = Box<dyn FnMut(&Event) -> Result<()>>;

struct Listener {
    handler: RefCell<Handler>,
    pending: RefCell<VecDeque<Event>>,
    active: Cell<bool>,
}

impl Listener {
    /// Calls the handler, or queues the event if the handler is already running.
    fn deliver(&self, event: Event, complain: &dyn Fn(String)) {
        let Ok(mut handler) = self.handler.try_borrow_mut() else {
            let mut pending = self.pending.borrow_mut();
            if pending.len() < QUEUE_LIMIT {
                pending.push_back(event);
            }
            return;
        };
        let mut next = Some(event);
        let mut delivered = 0;
        while let Some(event) = next {
            if !self.active.get() {
                break;
            }
            if delivered == QUEUE_LIMIT {
                complain("a handler keeps raising events; the rest were dropped".into());
                break;
            }
            delivered += 1;
            match catch_unwind(AssertUnwindSafe(|| (handler)(&event))) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => complain(e.to_string()),
                Err(_) => complain("panic in an event handler".into()),
            }
            next = self.pending.borrow_mut().pop_front();
        }
        self.pending.borrow_mut().clear();
    }
}

struct Entry {
    id: u64,
    source: Source,
    listener: Rc<Listener>,
}

#[derive(Default)]
struct Registry {
    entries: RefCell<Vec<Entry>>,
    last_id: Cell<u64>,
}

impl Registry {
    /// Adds a handler. `install` is run for the first handler of a source.
    fn add(
        &self,
        source: Source,
        handler: Handler,
        install: impl FnOnce() -> Result<()>,
    ) -> Result<Subscription> {
        let first = !self.has(source);
        let id = self.last_id.get() + 1;
        self.last_id.set(id);
        // Added before installing: Archicad may call back right away.
        self.entries.borrow_mut().push(Entry {
            id,
            source,
            listener: Rc::new(Listener {
                handler: RefCell::new(handler),
                pending: RefCell::default(),
                active: Cell::new(true),
            }),
        });
        if first && let Err(e) = install() {
            drop_quietly(self.take(|entry| entry.id == id));
            return Err(e);
        }
        Ok(Subscription(id))
    }

    fn has(&self, source: Source) -> bool {
        self.entries.borrow().iter().any(|e| e.source == source)
    }

    /// Removes entries, handing them to the caller so that no borrow is held while they drop.
    fn take(&self, which: impl Fn(&Entry) -> bool) -> Vec<Entry> {
        let mut entries = self.entries.borrow_mut();
        let (taken, kept): (Vec<Entry>, Vec<Entry>) = entries.drain(..).partition(&which);
        *entries = kept;
        drop(entries);
        for entry in &taken {
            entry.listener.active.set(false);
        }
        taken
    }

    fn remove(&self, id: u64, uninstall: impl FnOnce(Source) -> Result<()>) -> Result<()> {
        let taken = self.take(|e| e.id == id);
        let Some(source) = taken.first().map(|e| e.source) else {
            return Ok(());
        };
        drop_quietly(taken);
        if self.has(source) {
            Ok(())
        } else {
            uninstall(source)
        }
    }

    fn emit(&self, source: Source, event: Event, complain: &dyn Fn(String)) {
        // Cloned first: handlers may subscribe and unsubscribe.
        let listeners: Vec<Rc<Listener>> = self
            .entries
            .borrow()
            .iter()
            .filter(|e| e.source == source)
            .map(|e| e.listener.clone())
            .collect();
        for listener in listeners {
            listener.deliver(event.clone(), complain);
        }
    }
}

/// A closure's destructor is user code too.
fn drop_quietly(entries: Vec<Entry>) {
    for entry in entries {
        let _ = catch_unwind(AssertUnwindSafe(|| drop(entry)));
    }
}

thread_local! {
    // Archicad calls add-ons on its main thread only.
    static REGISTRY: Registry = Registry::default();
}

fn native_listen(source: Source, on: bool) -> Result<()> {
    #[cfg(archicad_native)]
    {
        match source.code() {
            Some((code, map)) => bridge::ffi::arc_events_listen(code, map, on).map_err(Error::from),
            None => Ok(()),
        }
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

fn subscribe(source: Source, handler: Handler) -> Result<Subscription> {
    REGISTRY.with(|r| r.add(source, handler, || native_listen(source, true)))
}

/// Defines the typed subscribing functions, one per kind of event.
macro_rules! subscribers {
    ($($(#[$doc:meta])* $name:ident($source:ident, $variant:ident, $ty:ty);)+) => {$(
        $(#[$doc])*
        pub fn $name(
            mut handler: impl FnMut(&$ty) -> Result<()> + 'static,
        ) -> Result<Subscription> {
            subscribe(
                Source::$source,
                Box::new(move |event| match event {
                    Event::$variant(e) => handler(e),
                    _ => Ok(()),
                }),
            )
        }
    )+};
}

subscribers! {
    /// Created elements, and everything that happens to observed ones (see [`observe`]).
    on_element(Element, Element, ElementEvent);
    on_selection_change(Selection, Selection, SelectionChange);
    on_tool_change(Tool, Tool, ToolChange);
    /// Changes to the default settings of any tool.
    on_defaults_change(Defaults, Defaults, DefaultsChange);
    on_project_event(Project, Project, ProjectEvent);
    /// Attributes deleted with "Delete and Replace" in the Attribute Manager.
    on_attribute_replacement(AttributeReplacement, AttributeReplacements, Vec<AttributeReplacement>);
    /// Teamwork only.
    on_element_reservation_change(ElementReservation, Reservation, ReservationChange);
    /// Teamwork only.
    on_lockable_reservation_change(LockableReservation, Lock, LockChange);
    on_license_change(License, License, LicenseChange);
    /// Attributes created, modified or deleted. Fails on Archicad 25, which cannot tell.
    on_attribute_change(Attributes, Attributes, AttributeChange);
}

/// Changes to the items of one Project Navigator map.
pub fn on_view_event(
    map: NavigatorMap,
    mut handler: impl FnMut(&ViewEvent) -> Result<()> + 'static,
) -> Result<Subscription> {
    subscribe(
        Source::View(map),
        Box::new(move |event| match event {
            Event::View(e) => handler(e),
            _ => Ok(()),
        }),
    )
}

/// Removes a handler. Removing it twice is harmless.
pub fn unsubscribe(subscription: Subscription) -> Result<()> {
    REGISTRY.with(|r| r.remove(subscription.0, |source| native_listen(source, false)))
}

/// Attaches an observer to an element, so that [`on_element`] hears about its changes.
///
/// Observers last until the project is closed or [`stop_observing`]. Observing an element
/// twice is harmless.
pub fn observe(guid: Guid) -> Result<()> {
    native!(bridge::ffi::arc_events_observe(&guid, true))
}

pub fn stop_observing(guid: Guid) -> Result<()> {
    native!(bridge::ffi::arc_events_observe(&guid, false))
}

/// Opens a drawing window of your own, or brings the one with this `id` to the front.
///
/// `id` is any GUID you pick to identify the window. Calling this again for an open window
/// replaces its handler.
pub fn open_window(
    id: Guid,
    title: &str,
    mut handler: impl FnMut(&WindowEvent) -> Result<()> + 'static,
) -> Result<Subscription> {
    let source = Source::Window(id);
    drop_quietly(REGISTRY.with(|r| r.take(|e| e.source == source)));
    REGISTRY.with(|r| {
        r.add(
            source,
            Box::new(move |event| match event {
                Event::Window(e) => handler(e),
                _ => Ok(()),
            }),
            || native!(bridge::ffi::arc_events_open_window(&id, title)),
        )
    })
}

/// Removes every handler. Run when the add-on is unloaded.
pub(crate) fn shutdown() {
    let taken = REGISTRY.with(|r| r.take(|_| true));
    let mut sources: Vec<Source> = Vec::new();
    for entry in &taken {
        if !sources.contains(&entry.source) {
            sources.push(entry.source);
        }
    }
    for source in sources {
        let _ = native_listen(source, false);
    }
    drop_quietly(taken);
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
fn emit(source: Source, event: Event) {
    // Also covers destructors of handlers removed during the call.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        REGISTRY.with(|r| {
            r.emit(source, event, &|message| {
                let _ = crate::report(&format!("Add-on event handler: {message}"));
            })
        })
    }));
}

// What cpp/events.cpp calls. None of these may panic: it would abort Archicad.
#[cfg(archicad_native)]
mod from_host {
    use super::*;

    fn some(guid: &Guid) -> Option<Guid> {
        Some(*guid).filter(|g| *g != Guid::NULL)
    }

    pub(super) fn arc_emit_element(code: i32, guid: &Guid, type_id: i32) {
        let kind = ElementEventKind::from_code(code);
        let marker = matches!(
            kind,
            ElementEventKind::BeginEvents | ElementEventKind::EndEvents
        );
        emit(
            Source::Element,
            Event::Element(ElementEvent {
                kind,
                guid: some(guid).filter(|_| !marker),
                type_id: Some(type_id).filter(|_| !marker),
            }),
        );
    }

    pub(super) fn arc_emit_selection(last: &Guid) {
        let change = SelectionChange { last: some(last) };
        emit(Source::Selection, Event::Selection(change));
    }

    pub(super) fn arc_emit_tool(type_id: i32) {
        emit(Source::Tool, Event::Tool(ToolChange { type_id }));
    }

    pub(super) fn arc_emit_defaults(type_id: i32) {
        let change = DefaultsChange { type_id };
        emit(Source::Defaults, Event::Defaults(change));
    }

    pub(super) fn arc_emit_project(code: i32) {
        let event = ProjectEvent::from_code(code);
        emit(Source::Project, Event::Project(event));
    }

    pub(super) fn arc_emit_view(code: i32, map: i32, item: &Guid) {
        let map = match map {
            1 => NavigatorMap::Project,
            2 => NavigatorMap::PublicViews,
            3 => NavigatorMap::MyViews,
            4 => NavigatorMap::Layouts,
            5 => NavigatorMap::PublisherSets,
            _ => return,
        };
        let kind = match code {
            0x1 => ViewEventKind::Inserted,
            0x2 => ViewEventKind::Modified,
            0x4 => ViewEventKind::Deleted,
            0x8 => ViewEventKind::Opened,
            0x10 => ViewEventKind::Begin,
            0x20 => ViewEventKind::End,
            other => ViewEventKind::Other(other),
        };
        let event = ViewEvent {
            kind,
            map,
            item: *item,
        };
        emit(Source::View(map), Event::View(event));
    }

    /// `triples` holds (type, old index, new index).
    pub(super) fn arc_emit_replacements(triples: &[i32]) {
        let (triples, _) = triples.as_chunks::<3>();
        let list = triples
            .iter()
            .map(|&[type_id, old, new]| AttributeReplacement { type_id, old, new })
            .collect();
        emit(
            Source::AttributeReplacement,
            Event::AttributeReplacements(list),
        );
    }

    pub(super) fn arc_emit_reservation(
        reserved: &[Guid],
        owners: &[i32],
        released: &[Guid],
        deleted: &[Guid],
    ) {
        let change = ReservationChange {
            reserved: reserved
                .iter()
                .copied()
                .zip(owners.iter().copied())
                .collect(),
            released: released.to_vec(),
            deleted: deleted.to_vec(),
        };
        emit(Source::ElementReservation, Event::Reservation(change));
    }

    pub(super) fn arc_emit_lock(object: &Guid, owner: i32) {
        let change = LockChange {
            object: *object,
            owner,
        };
        emit(Source::LockableReservation, Event::Lock(change));
    }

    pub(super) fn arc_emit_license(borrowed: bool) {
        let change = if borrowed {
            LicenseChange::Borrowed
        } else {
            LicenseChange::Returned
        };
        emit(Source::License, Event::License(change));
    }

    pub(super) fn arc_emit_attributes(kind: i32, attributes: &[Guid]) {
        let kind = match kind {
            0 => AttributeChangeKind::Created,
            1 => AttributeChangeKind::Modified,
            _ => AttributeChangeKind::Deleted,
        };
        let change = AttributeChange {
            kind,
            attributes: attributes.to_vec(),
        };
        emit(Source::Attributes, Event::Attributes(change));
    }

    pub(super) fn arc_emit_window(id: &Guid, code: i32) {
        let event = match code {
            1 => WindowEvent::Rebuild,
            2 => WindowEvent::Activate,
            3 => WindowEvent::Close,
            _ => return,
        };
        let source = Source::Window(*id);
        emit(source, Event::Window(event));
        if event == WindowEvent::Close {
            drop_quietly(REGISTRY.with(|r| r.take(|e| e.source == source)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(type_id: i32) -> Event {
        Event::Tool(ToolChange { type_id })
    }

    fn type_of(event: &Event) -> i32 {
        match event {
            Event::Tool(t) => t.type_id,
            _ => unreachable!(),
        }
    }

    fn quiet(_: String) {}

    /// A handler that records what it gets and then runs `then`.
    fn recording(
        seen: &Rc<RefCell<Vec<i32>>>,
        mut then: impl FnMut(i32) -> Result<()> + 'static,
    ) -> Handler {
        let seen = seen.clone();
        Box::new(move |event| {
            seen.borrow_mut().push(type_of(event));
            then(type_of(event))
        })
    }

    #[test]
    fn events_raised_by_a_handler_wait_for_it() {
        let registry = Rc::new(Registry::default());
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (inner, log) = (registry.clone(), seen.clone());
        let handler = recording(&seen, move |n| {
            if n < 3 {
                inner.emit(Source::Tool, tool(n + 1), &quiet);
                // Not delivered from inside itself.
                assert_eq!(log.borrow().last(), Some(&n));
            }
            Ok(())
        });
        registry.add(Source::Tool, handler, || Ok(())).unwrap();
        registry.emit(Source::Tool, tool(0), &quiet);
        assert_eq!(*seen.borrow(), [0, 1, 2, 3]);
    }

    #[test]
    fn a_handler_feeding_itself_is_cut_off() {
        let registry = Rc::new(Registry::default());
        let seen = Rc::new(RefCell::new(Vec::new()));
        let inner = registry.clone();
        let handler = recording(&seen, move |n| {
            inner.emit(Source::Tool, tool(n), &quiet);
            Ok(())
        });
        registry.add(Source::Tool, handler, || Ok(())).unwrap();
        let complaints = Cell::new(0);
        registry.emit(Source::Tool, tool(0), &|_| {
            complaints.set(complaints.get() + 1)
        });
        assert_eq!(seen.borrow().len(), QUEUE_LIMIT);
        assert_eq!(complaints.get(), 1);
    }

    #[test]
    fn panics_and_errors_stop_at_the_boundary() {
        let registry = Registry::default();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let failing = recording(&seen, |n| match n {
            0 => panic!("boom"),
            _ => Err(Error::Other("no".into())),
        });
        registry.add(Source::Tool, failing, || Ok(())).unwrap();
        let complaints = RefCell::new(Vec::new());
        for n in 0..2 {
            registry.emit(Source::Tool, tool(n), &|m| complaints.borrow_mut().push(m));
        }
        assert_eq!(*seen.borrow(), [0, 1]);
        assert_eq!(*complaints.borrow(), ["panic in an event handler", "no"]);
    }

    #[test]
    fn a_handler_can_unsubscribe_itself_and_others() {
        let registry = Rc::new(Registry::default());
        let seen = Rc::new(RefCell::new(Vec::new()));
        let inner = registry.clone();
        let first = recording(&seen, move |_| {
            inner.remove(1, |_| Ok(()))?;
            inner.remove(2, |_| Ok(()))
        });
        registry.add(Source::Tool, first, || Ok(())).unwrap();
        let second = recording(&seen, |_| Ok(()));
        registry.add(Source::Tool, second, || Ok(())).unwrap();
        registry.emit(Source::Tool, tool(7), &quiet);
        registry.emit(Source::Tool, tool(8), &quiet);
        assert_eq!(*seen.borrow(), [7]);
    }

    #[test]
    fn a_source_is_installed_once_and_removed_with_its_last_handler() {
        let registry = Registry::default();
        let calls = Cell::new(0);
        let add = || {
            registry.add(Source::Tool, Box::new(|_| Ok(())), || {
                calls.set(calls.get() + 1);
                Ok(())
            })
        };
        let (a, b) = (add().unwrap(), add().unwrap());
        assert_eq!(calls.get(), 1);
        let gone = Cell::new(false);
        let uninstall = |_| {
            gone.set(true);
            Ok(())
        };
        registry.remove(a.0, uninstall).unwrap();
        assert!(!gone.get());
        registry.remove(b.0, uninstall).unwrap();
        assert!(gone.get());
    }

    #[test]
    fn a_failed_installation_leaves_nothing_behind() {
        let registry = Registry::default();
        let failed = registry.add(Source::Tool, Box::new(|_| Ok(())), || Err(Error::NoHost));
        assert_eq!(failed, Err(Error::NoHost));
        assert!(!registry.has(Source::Tool));
    }

    #[test]
    fn codes_are_decoded() {
        assert_eq!(
            ElementEventKind::from_code(-1),
            ElementEventKind::BeginEvents
        );
        assert_eq!(ElementEventKind::from_code(5), ElementEventKind::Delete);
        assert_eq!(ProjectEvent::from_code(0x20), ProjectEvent::Close);
        assert_eq!(ProjectEvent::from_code(3), ProjectEvent::Other(3));
    }

    #[test]
    fn needs_a_host() {
        if cfg!(not(archicad_native)) {
            assert_eq!(on_tool_change(|_| Ok(())), Err(Error::NoHost));
            assert_eq!(observe(Guid::NULL), Err(Error::NoHost));
        }
    }
}

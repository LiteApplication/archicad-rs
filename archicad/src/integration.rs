//! Taking part in Archicad's own user interface: your file formats in the Open and Save dialogs,
//! hiding properties and classifications, your own pages in tool settings dialogs, the Info Box and
//! attribute settings, hearing about settings dialogs, and converting your project data between
//! Archicad versions.
//!
//! Archicad asks what an add-on takes part in before loading it, so declare that in Cargo.toml:
//!
//! ```toml
//! [package.metadata.archicad]
//! property-visibility = true
//! classification-visibility = true
//! settings-dialogs = ["wall", "slab"]
//! file-types = [
//!     { id = "list", label = "Element list", extension = "csv", methods = ["save"] },
//! ]
//! ```
//!
//! and register the handlers when the add-on is loaded:
//!
//! ```no_run
//! use archicad::integration::{self, FileOperation};
//!
//! fn setup() -> archicad::Result<()> {
//!     integration::on_file("list", |request| {
//!         if request.operation == FileOperation::Save {
//!             let count = archicad::selection()?.len();
//!             std::fs::write(&request.path, format!("{count} selected\n"))
//!                 .map_err(|e| archicad::Error::Other(e.to_string()))?;
//!         }
//!         Ok(())
//!     })
//! }
//!
//! archicad::menu_addon! {
//!     load => setup,
//! }
//! # fn main() {}
//! ```
//!
//! # File types
//!
//! Each entry of `file-types` needs an `id`, the `label` shown in the file type list, an
//! `extension` without the dot, and `methods`, the dialogs that offer it:
//!
//! | `methods` | Dialog | [`FileOperation`] |
//! |---|---|---|
//! | `open` | Open | `Open` |
//! | `merge` | Merge | `Merge` |
//! | `open-library-part` | Open Library Item | `OpenLibraryPart` |
//! | `save` | Save as, in 2D windows | `Save` |
//! | `save-3d` | Save as, in the 3D window | `Save3D` |
//! | `save-fly-through` | Fly-through and sun study | `SaveFlyThrough` |
//! | `import-drawing` | Import as drawing | `ImportDrawing` |
//!
//! Elements created while opening or merging have to be made inside
//! [`undoable()`](crate::undoable()). A handler's error is shown to the user.
//!
//! # Settings page
//!
//! A page of text fields, checkboxes and pop-ups in the settings dialogs of the listed tools. It
//! needs an icon from `icons`:
//!
//! ```toml
//! [package.metadata.archicad]
//! icons = [{ name = "note", file = "icons/note.svg" }]
//! settings-page = { title = "Notes", icon = "note", tools = ["wall", "slab"], fields = [
//!     { id = "note", label = "Note", kind = "text" },
//!     { id = "checked", label = "Checked", kind = "checkbox" },
//!     { id = "stage", label = "Stage", kind = "choice", options = ["Draft", "Final"] },
//! ] }
//! ```
//!
//! Archicad applies the values with the dialog's other settings, to the selected elements or to the
//! tool's defaults, and [`settings_page_values`] reads them from an element. With several elements
//! selected, changing a field gives all of them the same page. The values are stored as the element's
//! [tag](crate::create::composite::set_tag), so `set_tag` replaces them. Archicad has no such pages
//! for curtain walls, stairs and railings. The add-on must be loaded at start, as below.
//!
//! # Info Box and attribute pages
//!
//! `info-box-page` adds up to four fields to the Info Box of the listed tools. It takes no icon, and
//! shares its values with the settings page: fields with the same `id` show the same value.
//! `attribute-page` adds fields to the settings dialogs of attributes, `"surface"` and
//! `"building-material"`; read them with [`attribute_page_values`].
//!
//! ```toml
//! [package.metadata.archicad]
//! icons = [{ name = "note", file = "icons/note.svg" }]
//! info-box-page = { title = "Notes", tools = ["wall"], fields = [
//!     { id = "note", label = "Note", kind = "text" },
//! ] }
//! attribute-page = { title = "Supplier", icon = "note", attributes = ["surface"], fields = [
//!     { id = "supplier", label = "Supplier", kind = "text" },
//! ] }
//! ```
//!
//! # Project data conversion
//!
//! The objects an add-on keeps in the project ([`callbacks::objects`](crate::callbacks::objects))
//! can be converted when a project of an older version is opened, saved for an older version, or
//! merged into another one. Set `project-data-handlers = true`, and register
//! [`on_project_data_upgrade`], [`on_project_data_downgrade`] and [`on_project_data_merge`] from the
//! `load` function: Archicad only takes them while the add-on is being loaded.
//!
//! # Visibility and settings dialogs
//!
//! Archicad asks about visibility and reports settings dialogs on its own, so the add-on must be
//! loaded when it starts: use `menu_addon!` with a `load` line, or `addon!(MyAddon, preload)`.
//! Call [`refresh_property_visibility`] or [`refresh_classification_visibility`] when the answers
//! change. `settings-dialogs` accepts `wall`, `column`, `beam`, `window`, `door`, `object`, `lamp`,
//! `slab`, `roof`, `mesh`, `zone`, `curtain-wall`, `shell`, `skylight`, `morph`, `stair` and
//! `railing`.
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::rc::Rc;
use std::thread::LocalKey;

use crate::{Error, Guid, Result};

#[cfg(archicad_native)]
mod bridge;

/// What the user is doing with a file of your type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileOperation {
    Open,
    Merge,
    OpenLibraryPart,
    Save,
    Save3D,
    SaveFlyThrough,
    ImportDrawing,
    /// A value this library does not know.
    Other(i32),
}

impl FileOperation {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Open,
            2 => Self::Merge,
            3 => Self::OpenLibraryPart,
            4 => Self::Save,
            5 => Self::Save3D,
            6 => Self::SaveFlyThrough,
            7 => Self::ImportDrawing,
            other => Self::Other(other),
        }
    }
}

/// A file to read or write. See [`on_file`].
#[derive(Debug, Clone, PartialEq)]
pub struct FileRequest {
    pub operation: FileOperation,
    /// The file to read or write. When saving it may be a temporary one, see `name`.
    pub path: PathBuf,
    /// The name the user typed in the Save dialog.
    pub name: Option<String>,
    /// No dialogs should be shown, as for most drag and drop operations.
    pub silent: bool,
    /// Where a file dragged onto a drawing was dropped, from the project origin, in metres.
    pub dropped_at: Option<(f64, f64)>,
}

/// An attribute type whose settings dialog can have a page. See [`attribute_page_values`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeKind {
    Surface,
    BuildingMaterial,
}

impl AttributeKind {
    /// The `AttrTypeID` value of the running Archicad, to list the attributes with
    /// [`callbacks::attributes`](crate::callbacks::attributes).
    pub fn type_id(self) -> Result<i32> {
        native!(bridge::ffi::arc_integration_attribute_type(self as i32))
    }
}

/// One object the add-on keeps in the project, as given to the conversion handlers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectObject {
    /// Null for an object a handler makes up.
    pub id: Guid,
    pub name: String,
    pub data: Vec<u8>,
    /// Only one object of the project may have this name.
    pub unique: bool,
}

/// A tool's settings dialog was opened or closed. See [`on_settings_dialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsDialog {
    /// The name it has in `settings-dialogs`, such as `"wall"`.
    pub tool: String,
    /// `false` when it closes.
    pub opened: bool,
}

type Shared<F> = Rc<RefCell<F>>;
type FileHandler = Box<dyn FnMut(&FileRequest) -> Result<()>>;
type VisibilityHandler = Box<dyn FnMut(Guid, &[Guid]) -> bool>;
type SettingsHandler = Box<dyn FnMut(&SettingsDialog) -> Result<()>>;
type ConvertHandler = Box<dyn FnMut(Option<u32>, &[ProjectObject]) -> Result<Vec<ProjectObject>>>;
type MergeHandler = Box<dyn FnMut(&[ProjectObject]) -> Result<()>>;
type Slot<F> = RefCell<Option<Shared<F>>>;

thread_local! {
    // Archicad calls add-ons on its main thread only.
    static FILES: RefCell<HashMap<String, Shared<FileHandler>>> = RefCell::default();
    static PROPERTIES: Slot<VisibilityHandler> = const { RefCell::new(None) };
    static CLASSIFICATIONS: Slot<VisibilityHandler> = const { RefCell::new(None) };
    static SETTINGS: Slot<SettingsHandler> = const { RefCell::new(None) };
    static UPGRADE: Slot<ConvertHandler> = const { RefCell::new(None) };
    static DOWNGRADE: Slot<ConvertHandler> = const { RefCell::new(None) };
    static MERGE: Slot<MergeHandler> = const { RefCell::new(None) };
}

/// Kinds as cpp/integration.cpp numbers them.
const FILE: i32 = 0;
const PROPERTY: i32 = 1;
const CLASSIFICATION: i32 = 2;
const DIALOG: i32 = 3;
const PROJECT_DATA: i32 = 4;

fn declared(kind: i32, id: &str, missing: &str) -> Result<()> {
    let found: Result<bool> = native!(bridge::ffi::arc_integration_declared(kind, id));
    if found? {
        Ok(())
    } else {
        Err(Error::Other(format!(
            "{missing} under [package.metadata.archicad] in Cargo.toml"
        )))
    }
}

/// Handles the file type declared with this `id`. Replaces an earlier handler.
pub fn on_file(id: &str, handler: impl FnMut(&FileRequest) -> Result<()> + 'static) -> Result<()> {
    declared(FILE, id, &format!("declare a file type with id \"{id}\""))?;
    let handler: Shared<FileHandler> = Rc::new(RefCell::new(Box::new(handler)));
    let old = FILES.with_borrow_mut(|files| files.insert(id.to_owned(), handler));
    drop(old); // outside the borrow: dropping a closure may run code
    Ok(())
}

/// Decides which properties are shown: the handler gets the property definition and the
/// classification items it is shown for, and returns whether it is visible.
///
/// Archicad calls it often, so keep it quick. A panic counts as visible.
pub fn on_property_visibility(handler: impl FnMut(Guid, &[Guid]) -> bool + 'static) -> Result<()> {
    declared(PROPERTY, "", "set `property-visibility = true`")?;
    replace(&PROPERTIES, Box::new(handler));
    refresh_property_visibility()
}

/// The same for classification items: the handler gets the item and the current classification
/// items, and returns whether the item is visible.
pub fn on_classification_visibility(
    handler: impl FnMut(Guid, &[Guid]) -> bool + 'static,
) -> Result<()> {
    declared(CLASSIFICATION, "", "set `classification-visibility = true`")?;
    replace(&CLASSIFICATIONS, Box::new(handler));
    refresh_classification_visibility()
}

/// Tells Archicad that the property visibility handler would now answer differently.
pub fn refresh_property_visibility() -> Result<()> {
    native!(bridge::ffi::arc_integration_refresh(false))
}

/// Tells Archicad that the classification visibility handler would now answer differently.
pub fn refresh_classification_visibility() -> Result<()> {
    native!(bridge::ffi::arc_integration_refresh(true))
}

/// What the user entered on the add-on's settings page for an element: field ids and values.
/// Fields never changed are missing, and a checkbox is `true` or `false`.
pub fn settings_page_values(element: Guid) -> Result<Vec<(String, String)>> {
    let tag = crate::create::composite::tag(element)?;
    Ok(tag.as_deref().map(page_values).unwrap_or_default())
}

/// What the user entered on the add-on's attribute page for the attribute with this index (see
/// [`callbacks::attributes`](crate::callbacks::attributes)): field ids and values, as for
/// [`settings_page_values`].
pub fn attribute_page_values(kind: AttributeKind, index: i32) -> Result<Vec<(String, String)>> {
    let values: Result<String> = native!(bridge::ffi::arc_integration_attribute_values(
        kind as i32,
        index
    ));
    Ok(page_values(&values?))
}

fn page_values(tag: &str) -> Vec<(String, String)> {
    tag.lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(id, value)| (id.to_owned(), value.to_owned()))
        .collect()
}

/// Hears when a settings dialog of one of the `settings-dialogs` tools opens or closes.
/// Errors are written to the report window.
pub fn on_settings_dialog(
    handler: impl FnMut(&SettingsDialog) -> Result<()> + 'static,
) -> Result<()> {
    declared(DIALOG, "", "list tools in `settings-dialogs`")?;
    replace(&SETTINGS, Box::new(handler));
    Ok(())
}

/// Converts the add-on's project objects when a project saved by an older Archicad is opened. The
/// handler gets that version (such as `27`, if known) and the objects, and returns all objects the
/// project is to have: those left out are lost. If it fails or panics, the objects stay as they were.
///
/// Call it from the `load` function.
pub fn on_project_data_upgrade(
    handler: impl FnMut(Option<u32>, &[ProjectObject]) -> Result<Vec<ProjectObject>> + 'static,
) -> Result<()> {
    convert_handler(&UPGRADE, 0, Box::new(handler))
}

/// The same when the project is saved for an older Archicad, whose version the handler gets. Leave
/// out the objects that version of the add-on cannot read.
pub fn on_project_data_downgrade(
    handler: impl FnMut(Option<u32>, &[ProjectObject]) -> Result<Vec<ProjectObject>> + 'static,
) -> Result<()> {
    convert_handler(&DOWNGRADE, 1, Box::new(handler))
}

/// Hears of the add-on's objects in a file being merged into the project. Archicad does not add
/// them itself: create or change objects with [`callbacks::objects`](crate::callbacks::objects).
/// Errors are shown to the user.
///
/// Call it from the `load` function.
pub fn on_project_data_merge(
    handler: impl FnMut(&[ProjectObject]) -> Result<()> + 'static,
) -> Result<()> {
    declared(PROJECT_DATA, "", "set `project-data-handlers = true`")?;
    install_conversion(2)?;
    replace(&MERGE, Box::new(handler));
    Ok(())
}

fn convert_handler(
    slot: &'static LocalKey<Slot<ConvertHandler>>,
    number: i32,
    handler: ConvertHandler,
) -> Result<()> {
    declared(PROJECT_DATA, "", "set `project-data-handlers = true`")?;
    install_conversion(number)?;
    replace(slot, handler);
    Ok(())
}

/// Numbered as in cpp/integration.cpp: upgrade, downgrade, merge.
fn install_conversion(handler: i32) -> Result<()> {
    native!(bridge::ffi::arc_integration_install_conversion(handler))
}

fn replace<F>(slot: &'static LocalKey<Slot<F>>, handler: F) {
    let old = slot.with_borrow_mut(|s| s.replace(Rc::new(RefCell::new(handler))));
    drop(old);
}

/// Runs a handler, turning a panic into an error.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn guarded(f: impl FnOnce() -> Result<()>) -> Result<()> {
    catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|_| Err(Error::Other("panic in a handler".into())))
}

/// What the callbacks of cpp/integration.cpp end up in.
#[cfg_attr(not(archicad_native), allow(dead_code))]
mod from_host {
    use super::*;

    /// Project objects on their way to or from C++.
    #[derive(Default)]
    pub(super) struct ObjectList(pub(super) Vec<ProjectObject>);

    impl ObjectList {
        pub(super) fn push(&mut self, id: &Guid, name: &str, data: &[u8], unique: bool) {
            self.0.push(ProjectObject {
                id: *id,
                name: name.to_owned(),
                data: data.to_vec(),
                unique,
            });
        }

        pub(super) fn len(&self) -> usize {
            self.0.len()
        }

        pub(super) fn id(&self, index: usize) -> Guid {
            self.0[index].id
        }

        pub(super) fn name(&self, index: usize) -> &str {
            &self.0[index].name
        }

        pub(super) fn data(&self, index: usize) -> &[u8] {
            &self.0[index].data
        }

        pub(super) fn unique(&self, index: usize) -> bool {
            self.0[index].unique
        }
    }

    pub(super) fn arc_integration_objects() -> Box<ObjectList> {
        Box::default()
    }

    pub(super) fn arc_integration_convert(
        upgrade: bool,
        version: u32,
        objects: &ObjectList,
    ) -> Box<ObjectList> {
        let slot = if upgrade { &UPGRADE } else { &DOWNGRADE };
        let version = (version != 0).then_some(version);
        let mut converted = None;
        if let Some(handler) = slot.with_borrow(Clone::clone) {
            let outcome = guarded(|| {
                let Ok(mut handler) = handler.try_borrow_mut() else {
                    return Err(Error::Other("the conversion is already running".into()));
                };
                converted = Some((handler)(version, &objects.0)?);
                Ok(())
            });
            if let Err(e) = outcome {
                let _ = crate::alert("Add-on error", &format!("Converting project data: {e}"));
            }
        }
        // Unchanged rather than lost.
        Box::new(ObjectList(converted.unwrap_or_else(|| objects.0.clone())))
    }

    pub(super) fn arc_integration_merge(objects: &ObjectList) -> bool {
        let Some(handler) = MERGE.with_borrow(Clone::clone) else {
            return true;
        };
        let Ok(mut handler) = handler.try_borrow_mut() else {
            return false;
        };
        match guarded(|| (handler)(&objects.0)) {
            Ok(()) => true,
            Err(e) => {
                let _ = crate::alert("Add-on error", &format!("Merging project data: {e}"));
                false
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn arc_integration_file(
        id: &str,
        method: i32,
        path: &str,
        name: &str,
        silent: bool,
        dropped: bool,
        x: f64,
        y: f64,
    ) -> bool {
        let request = FileRequest {
            operation: FileOperation::from_code(method),
            path: PathBuf::from(path),
            name: (!name.is_empty()).then(|| name.to_owned()),
            silent,
            dropped_at: dropped.then_some((x, y)),
        };
        // Cloned, so that the handler may register handlers.
        let handler = FILES.with_borrow(|files| files.get(id).cloned());
        let outcome = guarded(|| {
            let Some(handler) = handler else {
                return Err(Error::Other(format!("no handler for file type \"{id}\"")));
            };
            let Ok(mut handler) = handler.try_borrow_mut() else {
                return Err(Error::Other("the file handler is already running".into()));
            };
            (handler)(&request)
        });
        match outcome {
            Ok(()) => true,
            Err(e) => {
                let _ = crate::alert("Add-on error", &format!("{id}: {e}"));
                false
            }
        }
    }

    fn slot(classification: bool) -> &'static LocalKey<Slot<VisibilityHandler>> {
        if classification {
            &CLASSIFICATIONS
        } else {
            &PROPERTIES
        }
    }

    pub(super) fn arc_integration_visibility_enabled(classification: bool) -> bool {
        slot(classification).with_borrow(Option::is_some)
    }

    pub(super) fn arc_integration_visible(
        classification: bool,
        item: &Guid,
        classifications: &[Guid],
    ) -> bool {
        let Some(handler) = slot(classification).with_borrow(Clone::clone) else {
            return true;
        };
        // Busy when the handler's own calls make Archicad ask again.
        let Ok(mut handler) = handler.try_borrow_mut() else {
            return true;
        };
        catch_unwind(AssertUnwindSafe(|| (handler)(*item, classifications))).unwrap_or(true)
    }

    pub(super) fn arc_integration_settings(tool: &str, opened: bool) {
        let Some(handler) = SETTINGS.with_borrow(Clone::clone) else {
            return;
        };
        let Ok(mut handler) = handler.try_borrow_mut() else {
            return;
        };
        let event = SettingsDialog {
            tool: tool.to_owned(),
            opened,
        };
        if let Err(e) = guarded(|| (handler)(&event)) {
            let _ = crate::report(&format!("Add-on settings dialog handler: {e}"));
        }
    }

    pub(super) fn arc_integration_shutdown() {
        let files = FILES.take();
        let others = (PROPERTIES.take(), CLASSIFICATIONS.take());
        let settings = SETTINGS.take();
        let data = (UPGRADE.take(), DOWNGRADE.take(), MERGE.take());
        let _ = catch_unwind(AssertUnwindSafe(|| drop((files, others, settings, data))));
    }
}

#[cfg(test)]
mod tests {
    use super::from_host::*;
    use super::*;

    #[test]
    fn page_values_are_lines_of_the_tag() {
        assert_eq!(
            page_values("note\ta b\nchecked\ttrue\nplain tag"),
            [
                ("note".to_owned(), "a b".to_owned()),
                ("checked".to_owned(), "true".to_owned()),
            ]
        );
    }

    #[test]
    fn project_data_stays_without_a_handler_or_when_it_fails() {
        let mut list = arc_integration_objects();
        list.push(&Guid { bytes: [2; 16] }, "settings", b"v1", true);
        let same = arc_integration_convert(true, 27, &list);
        assert_eq!(same.0, list.0);

        replace::<ConvertHandler>(
            &UPGRADE,
            Box::new(|version, objects: &[ProjectObject]| {
                assert_eq!(version, Some(27));
                let mut next = objects.to_vec();
                next[0].data = b"v2".to_vec();
                Ok(next)
            }),
        );
        assert_eq!(arc_integration_convert(true, 27, &list).data(0), b"v2");
        // The other direction has its own handler.
        assert_eq!(arc_integration_convert(false, 27, &list).data(0), b"v1");

        replace::<ConvertHandler>(
            &UPGRADE,
            Box::new(|_, _: &[ProjectObject]| -> Result<Vec<ProjectObject>> { panic!("broken") }),
        );
        assert_eq!(arc_integration_convert(true, 0, &list).0, list.0);
    }

    #[test]
    fn operations_follow_the_devkit_numbers() {
        assert_eq!(FileOperation::from_code(1), FileOperation::Open);
        assert_eq!(FileOperation::from_code(7), FileOperation::ImportDrawing);
        assert_eq!(FileOperation::from_code(9), FileOperation::Other(9));
    }

    #[test]
    fn everything_is_visible_without_a_handler() {
        let item = Guid { bytes: [1; 16] };
        assert!(!arc_integration_visibility_enabled(false));
        assert!(arc_integration_visible(true, &item, &[]));
        replace(&PROPERTIES, Box::new(|_, _: &[Guid]| false));
        assert!(arc_integration_visibility_enabled(false));
        assert!(!arc_integration_visible(false, &item, &[]));
    }
}

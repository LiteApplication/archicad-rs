//! Organising a model: stories, layers and layer combinations, groups, locking, display
//! order, renovation status, libraries, hotlinked modules, issues and Teamwork reservation.
//!
//! The functions that say so change the model: call them inside
//! [`crate::undoable()`]. The others must be called outside of it.
//!
//! ```no_run
//! use archicad::{organize, undoable};
//!
//! # fn main() -> archicad::Result<()> {
//! let selected = archicad::selection()?;
//! undoable!("Flag for review", {
//!     let issue = organize::create_issue("Review")?;
//!     organize::highlight_in_issue(issue, &selected)?;
//!     organize::lock(&selected)?;
//! })?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::project::Layer;
use crate::{Error, Guid, Result};

// ---- Stories -----------------------------------------------------------------------------
//
// Read them with `project::stories`. Story indices shift when stories are inserted or
// deleted, so read the list again afterwards. Teamwork projects refuse all of these except
// `go_to_story`. Call them outside `undoable()`.

/// Where [`add_story`] puts the new story, relative to an existing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Above(i16),
    Below(i16),
}

/// Shows a story on the floor plan, making it the current one. Call it outside
/// [`crate::undoable()`].
pub fn go_to_story(index: i16) -> Result<()> {
    native!(ffi::arc_go_to_story(index))
}

/// Inserts a story of this `height`, in metres. The other stories keep their heights, and
/// those above move up to make room. Call it outside [`crate::undoable()`].
pub fn add_story(place: Place, name: &str, height: f64) -> Result<()> {
    check_text(name)?;
    check_height(height)?;
    let (index, above) = match place {
        Place::Above(index) => (index, true),
        Place::Below(index) => (index, false),
    };
    native!(ffi::arc_insert_story(index, above, name, height))
}

/// Call it outside [`crate::undoable()`].
pub fn rename_story(index: i16, name: &str) -> Result<()> {
    check_text(name)?;
    native!(ffi::arc_rename_story(index, name))
}

/// Sets the height of a story, in metres. Call it outside [`crate::undoable()`].
pub fn set_story_height(index: i16, height: f64) -> Result<()> {
    check_height(height)?;
    native!(ffi::arc_set_story_height(index, height))
}

/// Sets the elevation of a story above the project zero, in metres. Call it outside
/// [`crate::undoable()`].
pub fn set_story_elevation(index: i16, level: f64) -> Result<()> {
    if !level.is_finite() {
        return Err(Error::Other("the elevation must be finite".into()));
    }
    native!(ffi::arc_set_story_elevation(index, level))
}

/// Deletes a story **and the elements on it**. Call it outside [`crate::undoable()`].
pub fn delete_story(index: i16) -> Result<()> {
    native!(ffi::arc_delete_story(index))
}

// ---- Layers ------------------------------------------------------------------------------

/// A saved set of layer states. A snapshot: ask again to see later changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerCombination {
    /// Archicad's attribute index.
    pub index: i32,
    pub name: String,
}

/// Shows or hides a layer. Like other attribute changes, it is not part of the undo history.
pub fn set_layer_hidden(layer: &Layer, hidden: bool) -> Result<()> {
    native!(ffi::arc_set_layer_flag(layer.index, false, hidden))
}

/// Locks or unlocks a layer. Like other attribute changes, it is not part of the undo history.
pub fn set_layer_locked(layer: &Layer, locked: bool) -> Result<()> {
    native!(ffi::arc_set_layer_flag(layer.index, true, locked))
}

/// Every layer combination of the project.
pub fn layer_combinations() -> Result<Vec<LayerCombination>> {
    let list: Result<Vec<LayerCombination>> = native!(
        ffi::arc_layer_combinations()
            .map(|list| list.into_iter().map(LayerCombination::from).collect())
    );
    list
}

/// Sets every layer the combination knows about as saved in it: shown or hidden, locked,
/// wireframe and intersection group. Not part of the undo history.
pub fn apply_layer_combination(combination: &LayerCombination) -> Result<()> {
    native!(ffi::arc_apply_layer_combination(combination.index))
}

/// Saves the current state of all layers as a combination, replacing the one of that name.
/// Not part of the undo history.
pub fn save_layer_combination(name: &str) -> Result<LayerCombination> {
    check_name(name)?;
    let saved: Result<LayerCombination> =
        native!(ffi::arc_save_layer_combination(name).map(LayerCombination::from));
    saved
}

// ---- Groups, locking and display order ---------------------------------------------------
//
// Grouping itself is `composite::group`.

/// Breaks up the groups these elements are in. Call it inside [`crate::undoable()`].
pub fn ungroup(elements: &[Guid]) -> Result<()> {
    // An empty list means "the selection" to Archicad, so never hand it one.
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_ungroup(elements))
}

/// Every element of the outermost group this one is in, itself included. Empty for an
/// element that is not grouped.
pub fn group_members(element: Guid) -> Result<Vec<Guid>> {
    native!(ffi::arc_group_members(&element))
}

/// Whether "Suspend Groups" is on, so that grouped elements are handled one by one.
pub fn groups_suspended() -> Result<bool> {
    native!(ffi::arc_groups_suspended())
}

/// Turns "Suspend Groups" on or off. Call it inside [`crate::undoable()`].
pub fn suspend_groups(suspended: bool) -> Result<()> {
    native!(ffi::arc_suspend_groups(suspended))
}

/// Locks elements against editing. Call it inside [`crate::undoable()`].
///
/// Other members of a group are locked too, unless groups are suspended.
pub fn lock(elements: &[Guid]) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_set_locked(elements, true))
}

/// Call it inside [`crate::undoable()`].
pub fn unlock(elements: &[Guid]) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_set_locked(elements, false))
}

/// Whether the element itself is locked. A locked layer is not counted.
pub fn is_locked(element: Guid) -> Result<bool> {
    native!(ffi::arc_is_locked(&element))
}

/// Where [`arrange`] moves elements in the drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrange {
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
    /// The default order of the element type.
    Reset,
}

/// Changes which elements are drawn over which. Call it inside [`crate::undoable()`].
pub fn arrange(elements: &[Guid], order: Arrange) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_arrange(elements, order as i32))
}

// ---- Renovation --------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renovation {
    Existing,
    New,
    Demolished,
}

impl Renovation {
    // `API_RenovationStatusType`
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn code(self) -> i32 {
        match self {
            Self::Existing => 1,
            Self::New => 2,
            Self::Demolished => 3,
        }
    }

    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Option<Self> {
        [Self::Existing, Self::New, Self::Demolished]
            .into_iter()
            .find(|status| status.code() == code)
    }
}

/// The renovation status of an element; `None` if it has none.
pub fn renovation(element: Guid) -> Result<Option<Renovation>> {
    let code: Result<i32> = native!(ffi::arc_renovation_status(&element));
    code.map(Renovation::from_code)
}

/// Call it inside [`crate::undoable()`]. Fails if any element keeps its old status.
pub fn set_renovation(elements: &[Guid], status: Renovation) -> Result<()> {
    native!(ffi::arc_set_renovation_status(elements, status.code()))
}

// ---- Libraries ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Local,
    /// Downloaded from the internet.
    Web,
    BuiltIn,
    Embedded,
    /// Hosted on a BIMcloud server.
    Server,
    Other,
}

/// A library loaded by the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub name: String,
    pub path: String,
    pub kind: LibraryKind,
    /// `false` when it is missing.
    pub available: bool,
    pub read_only: bool,
}

/// What a library part is, going by the subtype it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartKind {
    Window,
    Door,
    Object,
    Lamp,
    Zone,
    Label,
    Macro,
    Picture,
    Skylight,
    OpeningSymbol,
    Other,
}

impl PartKind {
    // `API_LibTypeID`
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        match code {
            2 => Self::Window,
            3 => Self::Door,
            4 => Self::Object,
            5 => Self::Lamp,
            6 => Self::Zone,
            9 => Self::Label,
            10 => Self::Macro,
            11 => Self::Picture,
            13 => Self::Skylight,
            14 => Self::OpeningSymbol,
            _ => Self::Other,
        }
    }
}

/// An item of the loaded libraries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPart {
    /// Archicad's index, which can change when the libraries are reloaded.
    pub index: i32,
    /// The name shown in the library, as [`Object::name`](crate::Object) takes it.
    pub name: String,
    pub file: String,
    pub kind: PartKind,
    /// `false` for macros and other parts that only others use.
    pub placeable: bool,
    /// Used by the project but not found in the libraries.
    pub missing: bool,
    /// Its unique id, as `{main GUID}-{revision GUID}`.
    pub id: String,
    /// The unique id of the subtype it belongs to.
    pub parent_id: String,
}

/// The libraries of the project.
pub fn libraries() -> Result<Vec<Library>> {
    let list: Result<Vec<Library>> = native!(ffi::arc_libraries().map(|list| {
        list.into_iter()
            .map(|l| Library {
                name: l.name,
                path: l.path,
                kind: match l.kind {
                    1 => LibraryKind::Local,
                    2 => LibraryKind::Web,
                    3 => LibraryKind::BuiltIn,
                    4 => LibraryKind::Embedded,
                    5 => LibraryKind::Server,
                    _ => LibraryKind::Other,
                },
                available: l.available,
                read_only: l.read_only,
            })
            .collect()
    }));
    list
}

/// Loads the libraries again, as File > Libraries does. Call it outside
/// [`crate::undoable()`].
pub fn reload_libraries() -> Result<()> {
    native!(ffi::arc_reload_libraries())
}

/// Every library part. There are usually thousands, so keep the list rather than asking
/// again.
pub fn library_parts() -> Result<Vec<LibraryPart>> {
    let list: Result<Vec<LibraryPart>> = native!(ffi::arc_library_parts().map(|list| {
        list.into_iter()
            .map(|p| LibraryPart {
                index: p.index,
                name: p.name,
                file: p.file,
                kind: PartKind::from_code(p.kind),
                placeable: p.placeable,
                missing: p.missing,
                id: p.id,
                parent_id: p.parent_id,
            })
            .collect()
    }));
    list
}

// ---- Hotlinked modules -------------------------------------------------------------------

/// A source file linked into the project: a module, or an XREF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotlink {
    pub guid: Guid,
    pub name: String,
    /// Path of the source file.
    pub source: String,
    pub xref: bool,
    /// How many times it is placed.
    pub instances: usize,
}

/// Every hotlink of the project.
pub fn hotlinks() -> Result<Vec<Hotlink>> {
    let list: Result<Vec<Hotlink>> = native!(ffi::arc_hotlinks().map(|list| {
        list.into_iter()
            .map(|h| Hotlink {
                guid: h.guid,
                name: h.name,
                source: h.source,
                xref: h.xref,
                instances: usize::try_from(h.instances).unwrap_or(0),
            })
            .collect()
    }));
    list
}

/// Reads the source file again. Call it outside [`crate::undoable()`].
pub fn update_hotlink(hotlink: Guid) -> Result<()> {
    native!(ffi::arc_update_hotlink(&hotlink))
}

/// Removes the link and keeps the placed elements, as ordinary grouped ones. Call it inside
/// [`crate::undoable()`].
pub fn break_hotlink(hotlink: Guid) -> Result<()> {
    native!(ffi::arc_break_hotlink(&hotlink))
}

/// Removes the link **and every placed instance**. Call it inside [`crate::undoable()`].
pub fn delete_hotlink(hotlink: Guid) -> Result<()> {
    native!(ffi::arc_delete_hotlink(&hotlink))
}

// ---- Issues ------------------------------------------------------------------------------

/// An entry of the Issue Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub guid: Guid,
    pub name: String,
    /// The text of its tag in the model.
    pub tag: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub author: String,
    pub text: String,
}

/// Every issue of the project.
pub fn issues() -> Result<Vec<Issue>> {
    let list: Result<Vec<Issue>> = native!(ffi::arc_issues().map(|list| {
        list.into_iter()
            .map(|i| Issue {
                guid: i.guid,
                name: i.name,
                tag: i.tag,
            })
            .collect()
    }));
    list
}

/// Returns the new issue's identifier. Call it inside [`crate::undoable()`].
pub fn create_issue(name: &str) -> Result<Guid> {
    check_name(name)?;
    native!(ffi::arc_create_issue(name))
}

/// Call it inside [`crate::undoable()`].
pub fn delete_issue(issue: Guid) -> Result<()> {
    native!(ffi::arc_delete_issue(&issue))
}

/// Attaches elements to an issue as highlighted ones. Call it inside [`crate::undoable()`].
pub fn highlight_in_issue(issue: Guid, elements: &[Guid]) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_issue_attach(&issue, elements))
}

/// Call it inside [`crate::undoable()`].
pub fn detach_from_issue(issue: Guid, elements: &[Guid]) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_issue_detach(&issue, elements))
}

/// Every element attached to an issue, in whatever role.
pub fn issue_elements(issue: Guid) -> Result<Vec<Guid>> {
    native!(ffi::arc_issue_elements(&issue))
}

/// Call it inside [`crate::undoable()`].
pub fn add_comment(issue: Guid, author: &str, text: &str) -> Result<()> {
    check_text(author)?;
    check_text(text)?;
    native!(ffi::arc_issue_comment(&issue, author, text))
}

pub fn comments(issue: Guid) -> Result<Vec<Comment>> {
    let list: Result<Vec<Comment>> = native!(ffi::arc_issue_comments(&issue).map(|list| {
        list.into_iter()
            .map(|c| Comment {
                author: c.author,
                text: c.text,
            })
            .collect()
    }));
    list
}

// ---- Teamwork ----------------------------------------------------------------------------

/// An element that could not be reserved, and the Teamwork member who has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conflict {
    pub element: Guid,
    pub user: i32,
}

/// Whether there is a connection to a Teamwork server.
pub fn teamwork_connected() -> Result<bool> {
    native!(ffi::arc_teamwork_connected())
}

/// Reserves elements in a Teamwork project, without dialogs. Returns those somebody else
/// holds; an empty list means all are yours. Fails outside Teamwork. Call it outside
/// [`crate::undoable()`].
pub fn reserve(elements: &[Guid]) -> Result<Vec<Conflict>> {
    if elements.is_empty() {
        return Ok(Vec::new());
    }
    let conflicts: Result<Vec<Conflict>> = native!(ffi::arc_reserve(elements).map(|list| {
        list.into_iter()
            .map(|c| Conflict {
                element: c.element,
                user: c.user,
            })
            .collect()
    }));
    conflicts
}

/// Gives up reservations, without dialogs. Call it outside [`crate::undoable()`].
pub fn release(elements: &[Guid]) -> Result<()> {
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_release(elements))
}

// ---- Helpers -----------------------------------------------------------------------------

fn check_text(text: &str) -> Result<()> {
    if text.contains('\0') {
        return Err(Error::Other("text cannot contain a NUL character".into()));
    }
    Ok(())
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::Other("a name cannot be blank".into()));
    }
    check_text(name)
}

fn check_height(height: f64) -> Result<()> {
    if !(height.is_finite() && height > 0.0) {
        return Err(Error::Other(format!(
            "a story height must be positive, not {height}"
        )));
    }
    Ok(())
}

#[cfg(archicad_native)]
impl From<ffi::ArcCombination> for LayerCombination {
    fn from(c: ffi::ArcCombination) -> Self {
        LayerCombination {
            index: c.index,
            name: c.name,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renovation_codes_round_trip() {
        for status in [
            Renovation::Existing,
            Renovation::New,
            Renovation::Demolished,
        ] {
            assert_eq!(Renovation::from_code(status.code()), Some(status));
        }
        assert_eq!(Renovation::from_code(0), None);
    }

    #[test]
    fn nonsense_is_rejected_before_reaching_archicad() {
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(set_story_height(0, bad), Err(Error::Other(_))));
        }
        assert!(matches!(create_issue("  "), Err(Error::Other(_))));
        assert!(matches!(rename_story(0, "a\0b"), Err(Error::Other(_))));
    }
}

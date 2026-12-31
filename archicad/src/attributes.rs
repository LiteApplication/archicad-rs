//! Attribute management: deleting attributes, the folders of the Attribute Manager and the
//! pens of the active pen table.
//!
//! [`callbacks::attributes`](crate::callbacks::attributes) lists the attributes of a type.
//! Folders need Archicad 26 or later; on 25 the folder functions return an error.
//!
//! Like other attribute changes, none of this is part of the undo history. The functions
//! can be called inside or outside [`undoable()`](crate::undoable()), and are not rolled
//! back with it.
//!
//! ```no_run
//! use archicad::attributes::{self, AttributeType};
//!
//! # fn main() -> archicad::Result<()> {
//! attributes::create_folder(AttributeType::Layer, &["Imported"])?;
//! let content = attributes::folder_content(AttributeType::Layer, &[])?;
//! let mut pen = attributes::pen(1)?;
//! pen.width = 0.25;
//! attributes::set_pen(&pen)?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// The kinds of attributes. Pens are not among them, see [`pen`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeType {
    Layer,
    LineType,
    Fill,
    Composite,
    Surface,
    LayerCombination,
    ZoneCategory,
    Profile,
    PenTable,
    MepSystem,
    OperationProfile,
    BuildingMaterial,
}

/// A folder of the Attribute Manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub guid: Guid,
    /// The names of the folders leading to it, itself last. Empty for the root folder.
    pub path: Vec<String>,
}

/// An attribute found in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderAttribute {
    /// The attribute index, which elements use to refer to it.
    pub index: i32,
    pub name: String,
}

/// What is directly in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderContent {
    pub folders: Vec<Folder>,
    pub attributes: Vec<FolderAttribute>,
}

/// A pen of the active pen table.
#[derive(Debug, Clone, PartialEq)]
pub struct Pen {
    /// 1 to 255.
    pub index: i16,
    /// Red, green and blue, each from 0 to 1.
    pub color: (f64, f64, f64),
    /// The line width on paper, in millimetres.
    pub width: f64,
    /// At most 127 bytes of UTF-8.
    pub description: String,
}

/// Deletes attributes of one type. Fails without deleting anything if one of them does not
/// exist.
///
/// **Deleting a layer also deletes every element on it.** Other elements keep referring
/// to a deleted attribute, which Archicad shows as missing. Archicad refuses to delete
/// the first attribute of a type and the built-in fills. It cannot be undone.
pub fn delete(kind: AttributeType, indices: &[i32]) -> Result<()> {
    check_indices(indices)?;
    let mut indices = indices.to_vec();
    indices.sort_unstable();
    indices.dedup();
    if indices.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_am_delete(kind as i32, &indices))
}

/// Creates a folder, and the folders leading to it that are missing. A folder that already
/// exists is returned as it is. Names are compared ignoring case.
pub fn create_folder(kind: AttributeType, path: &[&str]) -> Result<Folder> {
    check_below_root(path)?;
    let path = owned(path);
    let folder: Result<Folder> =
        native!(ffi::arc_am_create_folder(kind as i32, &path).map(Folder::from));
    folder
}

/// The subfolders and attributes of a folder; an empty `path` is the root folder.
pub fn folder_content(kind: AttributeType, path: &[&str]) -> Result<FolderContent> {
    check_path(path)?;
    let path = owned(path);
    let content: Result<FolderContent> = native!(
        ffi::arc_am_folder_content(kind as i32, &path).map(|content| FolderContent {
            folders: content.folders.into_iter().map(Folder::from).collect(),
            attributes: content
                .attributes
                .into_iter()
                .map(|a| FolderAttribute {
                    index: a.index,
                    name: a.name,
                })
                .collect(),
        })
    );
    content
}

/// Moves attributes into an existing folder; an empty `target` is the root folder.
pub fn move_attributes(kind: AttributeType, indices: &[i32], target: &[&str]) -> Result<()> {
    check_indices(indices)?;
    check_path(target)?;
    if indices.is_empty() {
        return Ok(());
    }
    let target = owned(target);
    native!(ffi::arc_am_move_attributes(kind as i32, indices, &target))
}

/// Moves a folder, with all it holds, into another one. It is merged with a folder of the
/// same name that is already there.
pub fn move_folder(kind: AttributeType, path: &[&str], target: &[&str]) -> Result<()> {
    check_below_root(path)?;
    check_path(target)?;
    if is_within(target, path) {
        return Err(Error::Other("a folder cannot be moved into itself".into()));
    }
    let (path, target) = (owned(path), owned(target));
    native!(ffi::arc_am_move_folder(kind as i32, &path, &target))
}

/// Renames a folder. Its identifier stays the same.
pub fn rename_folder(kind: AttributeType, path: &[&str], name: &str) -> Result<()> {
    check_below_root(path)?;
    check_path(&[name])?;
    let path = owned(path);
    native!(ffi::arc_am_rename_folder(kind as i32, &path, name))
}

/// Deletes a folder **with every folder and attribute in it**; see [`delete`] for what that
/// means for layers. Attributes that cannot be deleted stay, with their folders.
pub fn delete_folder(kind: AttributeType, path: &[&str]) -> Result<()> {
    check_below_root(path)?;
    let path = owned(path);
    native!(ffi::arc_am_delete_folder(kind as i32, &path))
}

/// One pen of the active pen table, by its number from 1 to 255.
pub fn pen(index: i16) -> Result<Pen> {
    check_pen(index)?;
    let pen: Result<Pen> = native!(ffi::arc_am_pen(index).map(|p| Pen {
        index: p.index,
        color: (p.red, p.green, p.blue),
        width: p.width,
        description: p.description,
    }));
    pen
}

/// All 255 pens of the active pen table.
pub fn pens() -> Result<Vec<Pen>> {
    (1..=255).map(pen).collect()
}

/// Changes a pen of the active pen table. Read it with [`pen`] first to keep what you do
/// not change. It cannot be undone.
pub fn set_pen(pen: &Pen) -> Result<()> {
    check_pen(pen.index)?;
    let (red, green, blue) = pen.color;
    if ![red, green, blue].iter().all(|c| (0.0..=1.0).contains(c)) {
        return Err(Error::Other("pen colors go from 0 to 1".into()));
    }
    if !pen.width.is_finite() || pen.width < 0.0 {
        return Err(Error::Other("a pen width cannot be negative".into()));
    }
    if pen.description.len() > 127 || pen.description.contains('\0') {
        return Err(Error::Other(
            "a pen description has at most 127 bytes".into(),
        ));
    }
    native!(ffi::arc_am_set_pen(
        pen.index,
        red,
        green,
        blue,
        pen.width,
        &pen.description
    ))
}

#[cfg(archicad_native)]
impl From<ffi::ArcAmFolder> for Folder {
    fn from(folder: ffi::ArcAmFolder) -> Self {
        Self {
            guid: folder.guid,
            path: folder.path,
        }
    }
}

fn owned(path: &[&str]) -> Vec<String> {
    path.iter().map(|name| (*name).to_owned()).collect()
}

fn check_indices(indices: &[i32]) -> Result<()> {
    if indices.iter().any(|&i| i < 1) {
        return Err(Error::Other("attribute indices start at 1".into()));
    }
    Ok(())
}

fn check_path(path: &[&str]) -> Result<()> {
    let legal = |name: &&str| !name.is_empty() && name.trim() == *name && !name.contains('\0');
    if !path.iter().all(legal) {
        return Err(Error::Other(
            "folder names cannot be empty or begin or end with a space".into(),
        ));
    }
    Ok(())
}

fn check_below_root(path: &[&str]) -> Result<()> {
    if path.is_empty() {
        return Err(Error::Other("the root folder cannot be used here".into()));
    }
    check_path(path)
}

/// Whether `path` is `folder` or below it.
fn is_within(path: &[&str], folder: &[&str]) -> bool {
    path.len() >= folder.len()
        && path
            .iter()
            .zip(folder)
            .all(|(a, b)| a.to_lowercase() == b.to_lowercase())
}

fn check_pen(index: i16) -> Result<()> {
    if !(1..=255).contains(&index) {
        return Err(Error::Other("pens are numbered from 1 to 255".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_not_moved_into_themselves() {
        assert!(is_within(&["A", "b"], &["a"]));
        assert!(is_within(&["a"], &["a"]));
        assert!(!is_within(&[], &["a"]));
        assert!(!is_within(&["ab"], &["a"]));
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(check_path(&[" a"]).is_err());
        assert!(check_indices(&[0]).is_err());
        assert!(check_pen(256).is_err());
    }
}

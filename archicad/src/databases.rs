//! The section, elevation, detail and other databases of a project, and the window in front.
//!
//! Layouts are listed by [`documentation::layouts`](crate::documentation::layouts).
//!
//! ```no_run
//! use archicad::databases::{self, DatabaseKind};
//!
//! # fn main() -> archicad::Result<()> {
//! let sections = databases::list(DatabaseKind::Section)?;
//! let front = databases::current_window()?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// What a database or window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseKind {
    FloorPlan,
    Section,
    Elevation,
    InteriorElevation,
    Detail,
    Worksheet,
    DocumentFrom3d,
    Layout,
    MasterLayout,
    Model3d,
    /// Any other window, such as a schedule.
    Other,
}

impl DatabaseKind {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    const ALL: [Self; 11] = [
        Self::FloorPlan,
        Self::Section,
        Self::Elevation,
        Self::InteriorElevation,
        Self::Detail,
        Self::Worksheet,
        Self::DocumentFrom3d,
        Self::Layout,
        Self::MasterLayout,
        Self::Model3d,
        Self::Other,
    ];

    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .unwrap_or(Self::Other)
    }
}

/// A database, or the window that shows one. A snapshot: ask again to see later changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Database {
    pub kind: DatabaseKind,
    /// [`Guid::NULL`] for the floor plan and the 3D window.
    pub id: Guid,
    pub name: String,
    /// The reference ID, such as the number of a section or detail.
    pub reference: String,
    /// The name and reference ID as Archicad puts them together.
    pub title: String,
}

/// Every database of a kind: sections, elevations, interior elevations, details,
/// worksheets or 3D documents. Other kinds are an error.
pub fn list(kind: DatabaseKind) -> Result<Vec<Database>> {
    use DatabaseKind::*;
    if !matches!(
        kind,
        Section | Elevation | InteriorElevation | Detail | Worksheet | DocumentFrom3d
    ) {
        return Err(Error::Other(
            "databases of this kind cannot be listed here".into(),
        ));
    }
    let list: Result<Vec<Database>> = native!(
        ffi::arc_db_list(kind as i32).map(|list| list.into_iter().map(Database::from).collect())
    );
    list
}

/// Brings a section, elevation, interior elevation, detail, worksheet or 3D document to the
/// front, given its database [`Database::id`], and returns it. To go back afterwards see
/// [`view::preserving`](crate::view::preserving).
pub fn show(id: Guid) -> Result<Database> {
    use DatabaseKind::*;
    if id == Guid::NULL {
        return Err(Error::Other("there is no database with a null id".into()));
    }
    for kind in [
        Section,
        Elevation,
        InteriorElevation,
        Detail,
        Worksheet,
        DocumentFrom3d,
    ] {
        let Some(database) = list(kind)?.into_iter().find(|d| d.id == id) else {
            continue;
        };
        let shown: Result<()> = native!(ffi::arc_db_show(kind as i32, &id));
        shown?;
        let front = current_window()?;
        if front.id != id || front.kind != kind {
            return Err(Error::Other(
                "Archicad did not switch to the database".into(),
            ));
        }
        return Ok(database);
    }
    Err(Error::Other(
        "there is no section, elevation, detail, worksheet or 3D document with this id".into(),
    ))
}

/// The window in front.
pub fn current_window() -> Result<Database> {
    let window: Result<Database> = native!(ffi::arc_db_current_window().map(Database::from));
    window
}

#[cfg(archicad_native)]
impl From<ffi::ArcDbDatabase> for Database {
    fn from(d: ffi::ArcDbDatabase) -> Self {
        Self {
            kind: DatabaseKind::from_code(d.kind),
            id: d.id,
            name: d.name,
            reference: d.reference,
            title: d.title,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_kinds() {
        for kind in DatabaseKind::ALL {
            assert_eq!(DatabaseKind::from_code(kind as i32), kind);
        }
        assert_eq!(DatabaseKind::from_code(99), DatabaseKind::Other);
    }
}

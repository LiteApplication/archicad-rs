//! The project's stories and layers.
//!
//! ```no_run
//! use archicad::{project, undoable};
//!
//! # fn main() -> archicad::Result<()> {
//! let selected = archicad::selection()?;
//! let layer = project::ensure_layer("Rust")?;
//! undoable!("Move to layer", { project::move_to_layer(&selected, &layer)? })?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// A story of the building.
#[derive(Debug, Clone, PartialEq)]
pub struct Story {
    /// What [`Wall::story`](crate::Wall) and friends take. 0 is usually the ground floor,
    /// and stories below it are negative.
    pub index: i16,
    /// Empty for a story that was never named.
    pub name: String,
    /// Elevation above the project zero, in metres.
    pub level: f64,
}

/// A layer. It is a snapshot: ask again to see later changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// Archicad's attribute index. Not contiguous: deleted layers leave gaps.
    pub index: i32,
    pub name: String,
    pub hidden: bool,
    pub locked: bool,
}

/// Every story, from the lowest to the highest.
pub fn stories() -> Result<Vec<Story>> {
    let stories: Result<Vec<Story>> = native!(ffi::arc_stories().map(|list| {
        list.into_iter()
            .map(|s| Story {
                index: s.index,
                name: s.name,
                level: s.level,
            })
            .collect()
    }));
    stories
}

/// The story shown on the floor plan, where new elements go by default.
pub fn current_story() -> Result<Story> {
    let index: Result<i16> = native!(ffi::arc_current_story());
    find_story(stories()?, index?)
}

fn find_story(stories: Vec<Story>, index: i16) -> Result<Story> {
    stories
        .into_iter()
        .find(|s| s.index == index)
        .ok_or_else(|| Error::Other(format!("the project has no story {index}")))
}

/// Every layer of the project, hidden ones included.
pub fn layers() -> Result<Vec<Layer>> {
    let layers: Result<Vec<Layer>> =
        native!(ffi::arc_layers().map(|list| list.into_iter().map(Layer::from).collect()));
    layers
}

/// The layer with this name, created (shown and unlocked) if there is none.
/// An existing layer is returned as it is, even if hidden or locked.
///
/// Creating a layer is not part of Archicad's undo history: undoing leaves it in place,
/// and this does not need [`undoable()`](crate::undoable()).
pub fn ensure_layer(name: &str) -> Result<Layer> {
    check_name(name)?;
    let layer: Result<Layer> = native!(ffi::arc_ensure_layer(name).map(Layer::from));
    layer
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.contains('\0') {
        return Err(Error::Other("a layer name cannot be blank".into()));
    }
    Ok(())
}

/// Puts elements on a layer. Call it inside [`undoable()`](crate::undoable()).
///
/// Fails if any element stays where it was, which rolls the whole step back. That happens
/// to locked elements, elements on a locked layer or reserved by somebody else in Teamwork,
/// and elements without a layer of their own, such as doors and windows (they follow their
/// wall). Other members of an element's group may move with it.
pub fn move_to_layer(elements: &[Guid], layer: &Layer) -> Result<()> {
    // An empty list means "the selection" to Archicad, so never hand it one.
    if elements.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_move_to_layer(elements, layer.index))
}

#[cfg(archicad_native)]
impl From<ffi::ArcLayer> for Layer {
    fn from(l: ffi::ArcLayer) -> Self {
        Layer {
            index: l.index,
            name: l.name,
            hidden: l.hidden,
            locked: l.locked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story(index: i16) -> Story {
        Story {
            index,
            name: String::new(),
            level: f64::from(index) * 3.0,
        }
    }

    #[test]
    fn finds_a_story_by_index_not_position() {
        let list = vec![story(-1), story(0), story(1)];
        assert_eq!(find_story(list.clone(), -1).unwrap(), story(-1));
        assert_eq!(find_story(list.clone(), 1).unwrap(), story(1));
        assert!(find_story(list, 2).is_err());
    }

    #[test]
    fn rejects_blank_layer_names() {
        assert!(check_name("Rust").is_ok());
        for bad in ["", "  ", "a\0b"] {
            assert!(check_name(bad).is_err(), "{bad:?}");
        }
    }
}

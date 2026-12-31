//! What the current view shows: the renovation filter, the model view options and the
//! layer combination.
//!
//! These are settings of the view, not of the model: changing them is not part of the undo
//! history, so call these functions outside [`crate::undoable()`].
//!
//! Layer states and saved combinations are in [`crate::organize`], the renovation status of
//! elements too, and the saved views of the view map in [`crate::documentation`].
//!
//! ```no_run
//! use archicad::view_settings;
//!
//! # fn main() -> archicad::Result<()> {
//! let before = view_settings::renovation_filter()?;
//! for filter in view_settings::renovation_filters()? {
//!     view_settings::set_renovation_filter(filter.id)?;
//!     archicad::report!("now showing {}", filter.name)?;
//! }
//! view_settings::set_renovation_filter(before)?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::organize::{self, LayerCombination};
use crate::{Error, Guid, Result};

/// A renovation filter of the project, such as "04 New Construction".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenovationFilter {
    pub id: Guid,
    /// In Archicad's language.
    pub name: String,
}

/// A saved set of model view options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelViewOptionCombination {
    /// Archicad's index.
    pub index: i32,
    pub name: String,
}

/// Some of the model view options and on-screen view options in effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOptions {
    /// The saved combination in effect; `None` when the settings match none.
    pub combination: Option<ModelViewOptionCombination>,
    pub zone_stamps_hidden: bool,
    pub column_hidden_lines_under_slabs: bool,
    pub beam_hidden_lines_under_slabs: bool,
    pub bold_cut_lines: bool,
    pub drawing_frames: bool,
    pub master_items: bool,
}

/// The renovation filters of the project.
pub fn renovation_filters() -> Result<Vec<RenovationFilter>> {
    let list: Result<Vec<RenovationFilter>> = native!(ffi::arc_renovation_filters().map(|list| {
        list.into_iter()
            .map(|f| RenovationFilter {
                id: f.id,
                name: f.name,
            })
            .collect()
    }));
    list
}

/// The id of the renovation filter in effect.
pub fn renovation_filter() -> Result<Guid> {
    native!(ffi::arc_renovation_filter())
}

/// Switches to the renovation filter with this id. Fails if the project has none.
pub fn set_renovation_filter(id: Guid) -> Result<()> {
    native!(ffi::arc_set_renovation_filter(&id))
}

/// The saved model view option combinations.
pub fn model_view_option_combinations() -> Result<Vec<ModelViewOptionCombination>> {
    let list: Result<Vec<ModelViewOptionCombination>> =
        native!(ffi::arc_model_view_combinations().map(|list| {
            list.into_iter()
                .map(|c| ModelViewOptionCombination {
                    index: c.index,
                    name: c.name,
                })
                .collect()
        }));
    list
}

/// The view options in effect. Archicad needs an open floor plan window for this.
pub fn view_options() -> Result<ViewOptions> {
    let found: Result<(i32, ViewOptions)> = native!(ffi::arc_view_options().map(|o| {
        let options = ViewOptions {
            combination: None,
            zone_stamps_hidden: o.zone_stamps_hidden,
            column_hidden_lines_under_slabs: o.column_hidden_lines,
            beam_hidden_lines_under_slabs: o.beam_hidden_lines,
            bold_cut_lines: o.bold_cut_lines,
            drawing_frames: o.drawing_frames,
            master_items: o.master_items,
        };
        (o.combination, options)
    }));
    let (index, mut options) = found?;
    if index > 0 {
        options.combination = model_view_option_combinations()?
            .into_iter()
            .find(|c| c.index == index);
    }
    Ok(options)
}

/// The layer combination in effect; `None` when the layers match no saved one.
pub fn layer_combination() -> Result<Option<LayerCombination>> {
    let index: Result<i32> = native!(ffi::arc_current_layer_combination());
    let index = index?;
    if index <= 0 {
        return Ok(None);
    }
    Ok(organize::layer_combinations()?
        .into_iter()
        .find(|c| c.index == index))
}

/// Puts a layer combination into effect and makes it the current one, as choosing it in
/// the Quick Options does. [`organize::apply_layer_combination`] only sets the layers as
/// saved in it, one by one.
pub fn set_layer_combination(combination: &LayerCombination) -> Result<()> {
    if !organize::layer_combinations()?
        .iter()
        .any(|c| c.index == combination.index)
    {
        return Err(Error::Other(format!(
            "there is no layer combination {}",
            combination.name
        )));
    }
    native!(ffi::arc_set_current_layer_combination(combination.index))
}

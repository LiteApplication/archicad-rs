//! Saving and restoring what the user sees.
#[cfg(archicad_native)]
use super::bridge::ffi;
use super::{Area, CuttingPlanes, Projection};
use crate::{Error, Guid, Result, element, project};

/// A window or database, as Archicad identifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Place {
    type_id: i32,
    index: i32,
    id: Guid,
}

/// The settings of "Filter and Cut Elements in 3D".
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Filter {
    first_story: i16,
    last_story: i16,
    all_stories: bool,
    outside_marquee: i32,
    trim_to_marquee: bool,
    marquee_story: i16,
    marquee_type: i32,
    trim_to_stories: bool,
    /// 0 shows everything the rules allow, 1 a selection, 2 what a marquee holds.
    mode: i32,
    types: Vec<i32>,
    visible: Vec<bool>,
}

/// What the user sees, taken by [`ViewState::save`] and brought back by [`ViewState::restore`]:
/// the window in front and the current database, the story, the zoom of a 2D window, the
/// selected elements, and the projection, cutting planes, style and element filter of the
/// 3D window. [`preserving`] does both around a closure.
///
/// Not kept: a selection marquee, highlights, layer and other view settings, and the zoom of
/// windows that were not in front. The element filter needs Archicad 26 or later.
#[derive(Debug, Clone)]
pub struct ViewState {
    window: Place,
    database: Place,
    story: i16,
    zoom: Option<Area>,
    selection: Vec<Guid>,
    projection: Projection,
    cutting: CuttingPlanes,
    style: String,
    filter: Option<Filter>,
}

impl ViewState {
    /// Notes what the user sees now.
    pub fn save() -> Result<Self> {
        let window = current_window()?;
        let database = current_database()?;
        Ok(Self {
            window,
            database,
            story: project::current_story()?.index,
            // Only a 2D window has a zoom box.
            // The window and the database need not carry the same identifier.
            zoom: if window.type_id == database.type_id {
                super::zoom().ok()
            } else {
                None
            },
            selection: crate::selection()?,
            projection: super::projection()?,
            cutting: super::cutting_planes()?,
            style: super::styles()?.current,
            filter: filter()?,
        })
    }

    /// Puts back what differs from the saved state. Every part is tried even when another
    /// fails, and the error names those that could not be restored. Selected elements that
    /// no longer exist are left out.
    ///
    /// Archicad cannot be told to show a selection or a marquee in 3D again, so it is an
    /// error if the 3D window showed one and now shows everything or another kind of filter.
    /// A change of the elements within the same kind goes unnoticed. Call this outside
    /// [`undoable()`](crate::undoable()).
    pub fn restore(&self) -> Result<()> {
        let mut failed = Vec::new();
        let mut note = |what: &str, outcome: Result<()>| {
            if let Err(error) = outcome {
                failed.push(format!("{what}: {error}"));
            }
        };
        // The filter first: restoring it may bring the 3D window to the front.
        note("3D element filter", self.restore_filter());
        note("3D projection", self.restore_projection());
        note("cutting planes", self.restore_cutting());
        note("3D style", self.restore_style());
        note("front window", self.restore_window());
        note("database", self.restore_database());
        note("story", self.restore_story());
        note("zoom", self.restore_zoom());
        note("selection", self.restore_selection());
        if failed.is_empty() {
            Ok(())
        } else {
            Err(Error::Other(format!(
                "the view was not fully restored ({})",
                failed.join("; ")
            )))
        }
    }

    fn restore_filter(&self) -> Result<()> {
        let Some(saved) = &self.filter else {
            return Ok(());
        };
        let Some(mut now) = filter()? else {
            return Ok(());
        };
        let mut mode_lost = false;
        if now.mode != saved.mode {
            if saved.mode == 0 {
                super::show_all_in_3d()?;
                now = filter()?.unwrap_or(now);
            }
            mode_lost = now.mode != saved.mode;
        }
        let same_rules = Filter {
            mode: saved.mode,
            ..now
        } == *saved;
        if !same_rules {
            set_filter(saved)?;
        }
        if mode_lost {
            return Err(Error::Other(
                "what the 3D window showed (a selection or marquee) cannot be shown again".into(),
            ));
        }
        Ok(())
    }

    fn restore_projection(&self) -> Result<()> {
        if super::projection()? != self.projection {
            super::set_projection(&self.projection)?;
        }
        Ok(())
    }

    fn restore_cutting(&self) -> Result<()> {
        let now = super::cutting_planes()?;
        if now.planes != self.cutting.planes {
            super::set_cutting_planes(&self.cutting.planes)?;
        }
        if super::cutting_planes()?.enabled != self.cutting.enabled {
            super::set_cutting_enabled(self.cutting.enabled)?;
        }
        Ok(())
    }

    fn restore_style(&self) -> Result<()> {
        // Untouched unless it changed: Archicad 30 may refuse to switch styles.
        if super::styles()?.current != self.style {
            super::set_current_style(&self.style)?;
        }
        Ok(())
    }

    fn restore_window(&self) -> Result<()> {
        if current_window()? != self.window {
            change_window(self.window)?;
            if current_window()? != self.window {
                return Err(Error::Other("Archicad did not switch back".into()));
            }
        }
        Ok(())
    }

    fn restore_database(&self) -> Result<()> {
        if current_database()? != self.database {
            change_database(self.database)?;
        }
        Ok(())
    }

    fn restore_story(&self) -> Result<()> {
        if project::current_story()?.index != self.story {
            go_to_story(self.story)?;
        }
        Ok(())
    }

    fn restore_zoom(&self) -> Result<()> {
        let Some(saved) = self.zoom else {
            return Ok(());
        };
        // Zooming acts on the window in front, which has to be the saved one.
        if current_window()? != self.window {
            return Err(Error::Other("its window is not in front".into()));
        }
        if super::zoom()? != saved {
            super::set_zoom(saved)?;
        }
        Ok(())
    }

    fn restore_selection(&self) -> Result<()> {
        let saved: Vec<Guid> = self
            .selection
            .iter()
            .copied()
            .filter(|guid| exists(*guid))
            .collect();
        let now = crate::selection()?;
        // Left alone when it is the same, which also keeps a marquee.
        if now.len() == saved.len() && saved.iter().all(|guid| now.contains(guid)) {
            return Ok(());
        }
        element::select(&saved)
    }
}

/// Runs `body`, then restores what the user saw before (see [`ViewState`]), also when `body`
/// fails or panics. The error of `body` comes first; if it succeeds but the view cannot be
/// restored, that is the error.
///
/// ```no_run
/// use archicad::{documentation, view};
///
/// fn peek() -> archicad::Result<documentation::Image> {
///     view::preserving(|| {
///         documentation::show_3d()?;
///         documentation::capture_window_pixels()
///     })
/// }
/// ```
pub fn preserving<T>(body: impl FnOnce() -> Result<T>) -> Result<T> {
    struct Guard(Option<ViewState>);
    impl Drop for Guard {
        fn drop(&mut self) {
            // Only reached with a state left when `body` panicked.
            if let Some(state) = self.0.take() {
                let _ = state.restore();
            }
        }
    }
    let mut guard = Guard(Some(ViewState::save()?));
    let result = body();
    let restored = guard.0.take().map_or(Ok(()), |state| state.restore());
    let value = result?;
    restored?;
    Ok(value)
}

#[cfg(archicad_native)]
impl From<ffi::RawPlace> for Place {
    fn from(p: ffi::RawPlace) -> Self {
        Self {
            type_id: p.type_id,
            index: p.index,
            id: p.id,
        }
    }
}

#[cfg(archicad_native)]
impl From<Place> for ffi::RawPlace {
    fn from(p: Place) -> Self {
        Self {
            type_id: p.type_id,
            index: p.index,
            id: p.id,
        }
    }
}

fn current_window() -> Result<Place> {
    let place: Result<Place> = native!(ffi::arc_view_window().map(Place::from));
    place
}

fn current_database() -> Result<Place> {
    let place: Result<Place> = native!(ffi::arc_view_database().map(Place::from));
    place
}

fn change_window(place: Place) -> Result<()> {
    native!(ffi::arc_view_change_window(&place.into()))
}

fn change_database(place: Place) -> Result<()> {
    native!(ffi::arc_view_change_database(&place.into()))
}

fn go_to_story(story: i16) -> Result<()> {
    native!(ffi::arc_view_go_to_story(story))
}

fn exists(guid: Guid) -> bool {
    #[cfg(archicad_native)]
    {
        ffi::arc_view_exists(&guid)
    }
    #[cfg(not(archicad_native))]
    {
        false
    }
}

/// `None` before Archicad 26, where the filter cannot be read this way.
fn filter() -> Result<Option<Filter>> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_view_filter()?;
        Ok(raw.supported.then(|| Filter {
            first_story: raw.first_story,
            last_story: raw.last_story,
            all_stories: raw.all_stories,
            outside_marquee: raw.outside_marquee,
            trim_to_marquee: raw.trim_to_marquee,
            marquee_story: raw.marquee_story,
            marquee_type: raw.marquee_type,
            trim_to_stories: raw.trim_to_stories,
            mode: raw.mode,
            types: raw.types,
            visible: raw.visible,
        }))
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Changes all but the mode, which Archicad only reports.
fn set_filter(filter: &Filter) -> Result<()> {
    #[cfg(archicad_native)]
    {
        Ok(ffi::arc_view_set_filter(&ffi::RawFilter {
            supported: true,
            first_story: filter.first_story,
            last_story: filter.last_story,
            all_stories: filter.all_stories,
            outside_marquee: filter.outside_marquee,
            trim_to_marquee: filter.trim_to_marquee,
            marquee_story: filter.marquee_story,
            marquee_type: filter.marquee_type,
            trim_to_stories: filter.trim_to_stories,
            mode: filter.mode,
            types: filter.types.clone(),
            visible: filter.visible.clone(),
        })?)
    }
    #[cfg(not(archicad_native))]
    {
        let _ = filter;
        Err(Error::NoHost)
    }
}

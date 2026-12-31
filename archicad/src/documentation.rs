//! Documentation output: views in the Navigator, layouts and drawings, publishing, saving,
//! exporting and printing.
//!
//! ```no_run
//! use archicad::documentation::{self, Map, Page};
//! use archicad::undoable;
//!
//! fn set_up_sheet() -> archicad::Result<()> {
//!     let views = documentation::items(Map::Views)?;
//!     let master = documentation::create_master_layout("A3", &Page::A3)?;
//!     let id = documentation::create_layout("Overview", master)?;
//!     let layout = documentation::layout(id)?;
//!     if let Some(view) = views.iter().find(|v| v.name == "Ground floor") {
//!         documentation::on_layout(&layout, || {
//!             undoable!("Place drawing", {
//!                 documentation::place_drawing(view.id, (0.02, 0.02))?;
//!             })
//!         })?;
//!     }
//!     Ok(())
//! }
//! ```
//!
//! Apart from [`place_drawing`] and [`update_drawings`], which change elements, none of this
//! may be called inside [`undoable()`](crate::undoable()): Archicad refuses it, and most of it
//! cannot be undone.
//!
//! [`export_dwg`] writes the current window as DWG or DXF through Archicad's own DXF/DWG
//! add-on; for many views at once, set that format on a publisher set and [`publish`] it.
//!
//! # Publisher formats of your own
//!
//! An add-on can offer file formats in the Publisher. Declare them in Cargo.toml (at most 8):
//!
//! ```toml
//! [package.metadata.archicad]
//! publish-formats = [{ id = "list", label = "Element list", extension = "txt" }]
//! ```
//!
//! and register a handler when the add-on is loaded, with [`on_publish`].
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::{Error, Guid, Result};

#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;
#[cfg_attr(not(archicad_native), allow(dead_code))]
mod png;

/// A tree of the Navigator. Publisher sets have their own functions, see [`publisher_sets`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Map {
    /// The project map: stories, sections, elevations, schedules and so on.
    Project,
    /// The view map.
    Views,
    /// Your own view map, in Teamwork.
    MyViews,
    /// The layout book.
    Layouts,
}

impl Map {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn code(self) -> i32 {
        match self {
            Map::Project => 1,
            Map::Views => 2,
            Map::MyViews => 3,
            Map::Layouts => 4,
        }
    }
}

/// What a Navigator item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Project,
    Story,
    Section,
    DetailDrawing,
    Perspective,
    Axonometry,
    List,
    Schedule,
    Toc,
    Camera,
    CameraSet,
    Info,
    Help,
    Layout,
    MasterLayout,
    Book,
    MasterFolder,
    Subset,
    TextList,
    Elevation,
    InteriorElevation,
    Worksheet,
    Document3d,
    Folder,
    Drawing,
    Other(i32),
}

impl ItemKind {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        use ItemKind::*;
        const KINDS: [ItemKind; 25] = [
            Project,
            Story,
            Section,
            DetailDrawing,
            Perspective,
            Axonometry,
            List,
            Schedule,
            Toc,
            Camera,
            CameraSet,
            Info,
            Help,
            Layout,
            MasterLayout,
            Book,
            MasterFolder,
            Subset,
            TextList,
            Elevation,
            InteriorElevation,
            Worksheet,
            Document3d,
            Folder,
            Drawing,
        ];
        usize::try_from(code - 1)
            .ok()
            .and_then(|i| KINDS.get(i).copied())
            .unwrap_or(Other(code))
    }
}

/// An entry of a Navigator tree. It is a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: Guid,
    /// The item it is in. For the top level, the root of the tree, which is not listed itself.
    pub parent: Guid,
    /// 0 for the top level.
    pub depth: u32,
    pub name: String,
    /// The ID shown in the Navigator.
    pub number: String,
    pub kind: ItemKind,
    /// The database it shows, or [`Guid::NULL`].
    pub database: Guid,
    /// The item it was made from, or [`Guid::NULL`].
    pub source: Guid,
}

/// A publisher set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublisherSet {
    /// What [`publish`] takes.
    pub id: Guid,
    pub name: String,
}

/// A paper size with margins, in millimetres.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Page {
    pub const A4: Page = Page::new(210.0, 297.0);
    pub const A3: Page = Page::new(420.0, 297.0);
    pub const A2: Page = Page::new(594.0, 420.0);
    pub const A1: Page = Page::new(841.0, 594.0);
    pub const A0: Page = Page::new(1189.0, 841.0);

    /// A page of this size without margins.
    pub const fn new(width: f64, height: f64) -> Page {
        Page {
            width,
            height,
            left: 0.0,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        }
    }

    /// The same page with this margin on every side.
    pub const fn with_margin(mut self, margin: f64) -> Page {
        self.left = margin;
        self.top = margin;
        self.right = margin;
        self.bottom = margin;
        self
    }

    fn check(&self) -> Result<()> {
        let margins = [self.left, self.top, self.right, self.bottom];
        let fits = self.width > self.left + self.right && self.height > self.top + self.bottom;
        if fits
            && self.width.is_finite()
            && self.height.is_finite()
            && margins.iter().all(|m| *m >= 0.0)
        {
            Ok(())
        } else {
            Err(Error::Other("the page has no printable area".into()))
        }
    }
}

/// A layout or a master layout. It is a snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The ID of its database.
    pub id: Guid,
    pub name: String,
    pub number: String,
    pub master: bool,
    pub page: Page,
}

/// An image format for [`export_image`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Tiff,
    Bmp,
    Gif,
}

/// Which elements [`export_ifc`] writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IfcElements {
    #[default]
    EntireProject,
    VisibleOnAllStories,
    AllOnCurrentStory,
    VisibleOnCurrentStory,
    Selected,
}

/// The part of the window to print.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PrintArea {
    CurrentView,
    #[default]
    EntireDrawing,
    Marquee,
}

/// How [`print_with`] prints. The default fits the entire drawing on the page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrintOptions {
    pub area: PrintArea,
    /// Such as `Some(100)` for 1:100. `None` fits the area to the page.
    pub scale: Option<u16>,
    /// Print the construction grid.
    pub grid: bool,
    /// Print every color as black (Windows only).
    pub black: bool,
}

/// Every item of a tree, each one followed by what is in it.
pub fn items(map: Map) -> Result<Vec<Item>> {
    let items: Result<Vec<Item>> = native!(
        ffi::arc_doc_items(map.code()).map(|list| list.into_iter().map(Item::from).collect())
    );
    items
}

/// Every publisher set.
pub fn publisher_sets() -> Result<Vec<PublisherSet>> {
    let sets: Result<Vec<PublisherSet>> = native!(ffi::arc_doc_publisher_sets().map(|list| {
        list.into_iter()
            .map(|s| PublisherSet {
                id: s.id,
                name: s.name,
            })
            .collect()
    }));
    sets
}

/// The items of a publisher set.
pub fn publisher_items(set: &PublisherSet) -> Result<Vec<Item>> {
    let items: Result<Vec<Item>> = native!(
        ffi::arc_doc_publisher_items(&set.id)
            .map(|list| list.into_iter().map(Item::from).collect())
    );
    items
}

/// Opens a view, as double-clicking it in the Navigator does.
pub fn open_view(view: Guid) -> Result<()> {
    native!(ffi::arc_doc_open_view(&view))
}

/// Saves an item of the [project map](Map::Project) as a view, in `folder` or at the top of
/// the view map. Without a `name` it is called like the item. Returns the view.
pub fn save_view(source: Guid, folder: Option<Guid>, name: Option<&str>) -> Result<Guid> {
    if let Some(name) = name {
        check_name(name)?;
    }
    native!(ffi::arc_doc_save_view(
        &source,
        &folder.unwrap_or(Guid::NULL),
        name.unwrap_or("")
    ))
}

/// Creates a folder in the view map, in `parent` or at the top.
pub fn new_view_folder(parent: Option<Guid>, name: &str) -> Result<Guid> {
    check_name(name)?;
    native!(ffi::arc_doc_new_folder(&parent.unwrap_or(Guid::NULL), name))
}

/// Renames a view or folder of the view map.
pub fn rename_view(view: Guid, name: &str) -> Result<()> {
    check_name(name)?;
    native!(ffi::arc_doc_rename_view(&view, name))
}

/// Deletes a view or folder of the view map, without asking. It cannot be undone.
pub fn delete_view(view: Guid) -> Result<()> {
    native!(ffi::arc_doc_delete_view(&view))
}

/// Every layout of the layout book.
pub fn layouts() -> Result<Vec<Layout>> {
    list_layouts(false)
}

/// Every master layout.
pub fn master_layouts() -> Result<Vec<Layout>> {
    list_layouts(true)
}

/// The layout (not master layout) with this ID.
pub fn layout(id: Guid) -> Result<Layout> {
    layouts()?
        .into_iter()
        .find(|l| l.id == id)
        .ok_or_else(|| Error::Other(format!("there is no layout {id}")))
}

fn list_layouts(master: bool) -> Result<Vec<Layout>> {
    let layouts: Result<Vec<Layout>> = native!(ffi::arc_doc_layouts(master).map(|list| {
        list.into_iter()
            .map(|l| Layout {
                id: l.id,
                name: l.name,
                number: l.number,
                master,
                page: Page {
                    width: l.width,
                    height: l.height,
                    left: l.left,
                    top: l.top,
                    right: l.right,
                    bottom: l.bottom,
                },
            })
            .collect()
    }));
    layouts
}

/// Creates a master layout with this paper size and returns its ID.
pub fn create_master_layout(name: &str, page: &Page) -> Result<Guid> {
    check_name(name)?;
    page.check()?;
    native!(ffi::arc_doc_create_master_layout(
        name,
        page.width,
        page.height,
        page.left,
        page.top,
        page.right,
        page.bottom
    ))
}

/// Creates a layout that uses the master layout `master`, and returns its ID.
pub fn create_layout(name: &str, master: Guid) -> Result<Guid> {
    check_name(name)?;
    native!(ffi::arc_doc_create_layout(name, &master))
}

/// Deletes a layout or master layout, with what is on it. It cannot be undone.
pub fn delete_layout(layout: &Layout) -> Result<()> {
    native!(ffi::arc_doc_delete_layout(&layout.id, layout.master))
}

/// Runs `body` with `layout` as the current database, so that elements it creates or lists
/// are those of the layout, then switches back. The window on screen does not change.
pub fn on_layout<T>(layout: &Layout, body: impl FnOnce() -> Result<T>) -> Result<T> {
    #[cfg(archicad_native)]
    {
        struct Restore(Option<ffi::ArcDocDatabase>);
        impl Drop for Restore {
            fn drop(&mut self) {
                // Only reached with a database left when `body` panicked.
                if let Some(previous) = self.0.take() {
                    let _ = ffi::arc_doc_restore_database(&previous);
                }
            }
        }
        let mut restore = Restore(Some(
            ffi::arc_doc_show_layout(&layout.id, layout.master).map_err(Error::from)?,
        ));
        let result = body();
        let restored = match restore.0.take() {
            Some(previous) => ffi::arc_doc_restore_database(&previous).map_err(Error::from),
            None => Ok(()),
        };
        let value = result?;
        restored?;
        Ok(value)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Places a view on the current database, usually a layout (see [`on_layout`]), with its
/// lower left corner at `at`, in metres. Call it inside [`undoable()`](crate::undoable()).
///
/// `view` is the [`Item::id`] of a view in the view map.
pub fn place_drawing(view: Guid, at: (f64, f64)) -> Result<Guid> {
    if !at.0.is_finite() || !at.1.is_finite() {
        return Err(Error::Other("a drawing needs a finite position".into()));
    }
    native!(ffi::arc_doc_place_drawing(&view, at.0, at.1))
}

/// Updates drawings from their sources. Needs Archicad 26 or newer. Call it outside
/// [`undoable()`](crate::undoable()).
pub fn update_drawings(drawings: &[Guid]) -> Result<()> {
    if drawings.is_empty() {
        return Ok(());
    }
    native!(ffi::arc_doc_update_drawings(drawings))
}

/// Publishes a publisher set, to its own destination or into `folder`. With `items` not empty,
/// only those items of the set (see [`publisher_items`]).
pub fn publish(set: &PublisherSet, folder: Option<&Path>, items: &[Guid]) -> Result<()> {
    let folder = match folder {
        Some(folder) => text(folder)?,
        None => "",
    };
    native!(ffi::arc_doc_publish(&set.id, folder, items))
}

/// Saves the project.
pub fn save() -> Result<()> {
    native!(ffi::arc_doc_save())
}

/// Saves the project as a `.pln` file, which becomes the open project.
pub fn save_as(path: &Path) -> Result<()> {
    let path = text(path)?;
    native!(ffi::arc_doc_save_project(path, false))
}

/// Saves a `.pla` archive, with library parts, textures and properties.
pub fn save_archive(path: &Path) -> Result<()> {
    let path = text(path)?;
    native!(ffi::arc_doc_save_project(path, true))
}

/// Writes the current window to a PDF. In 3D and on a master layout Archicad writes the floor
/// plan instead.
pub fn export_pdf(path: &Path, page: &Page) -> Result<()> {
    let path = text(path)?;
    page.check()?;
    native!(ffi::arc_doc_export_pdf(
        path,
        page.width,
        page.height,
        page.left,
        page.top,
        page.right,
        page.bottom
    ))
}

/// Writes the current window to a DWG or DXF file, whichever the extension of `path` says,
/// through Archicad's DXF/DWG add-on (Archicad 27 on). `translator` is a DXF/DWG translator
/// file (`.xml`); `None` takes the add-on's default one.
///
/// Fails in the demo version, without the add-on, and if no file of that format comes out;
/// a file already at `path` is then left as it was.
pub fn export_dwg(path: &Path, translator: Option<&Path>) -> Result<()> {
    text(path)?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| e == "dwg" || e == "dxf")
        .ok_or_else(|| Error::Other("the file has to end in .dwg or .dxf".into()))?;
    let translator = match translator {
        Some(file) => {
            let name = text(file)?;
            if !file.is_file() {
                return Err(Error::Other(format!("there is no translator file {name}")));
            }
            name
        }
        None => "",
    };
    #[cfg(archicad_native)]
    {
        if is_demo_version()? {
            return Err(Error::Other(
                "the demo version of Archicad cannot export DWG or DXF".into(),
            ));
        }
        if !path.parent().is_some_and(Path::is_dir) || path.is_dir() {
            return Err(Error::Other(format!("cannot write to {}", path.display())));
        }
        // Written next to the target first, so that only a good export replaces it.
        let draft = path.with_extension(format!("export-{}.{extension}", std::process::id()));
        // One left by an earlier attempt would pass for this one.
        let _ = std::fs::remove_file(&draft);
        let outcome = ffi::arc_doc_export_dwg(text(&draft)?, translator)
            .map_err(Error::from)
            .and_then(|()| {
                let data = std::fs::read(&draft)
                    .map_err(|e| Error::Other(format!("the DXF/DWG add-on wrote no file: {e}")))?;
                if !is_cad(&data, &extension) {
                    return Err(Error::Other(format!(
                        "the DXF/DWG add-on did not write a .{extension} file"
                    )));
                }
                std::fs::rename(&draft, path).map_err(|e| Error::Other(e.to_string()))
            });
        if outcome.is_err() {
            let _ = std::fs::remove_file(&draft);
        }
        outcome
    }
    #[cfg(not(archicad_native))]
    {
        let _ = (translator, extension);
        Err(Error::NoHost)
    }
}

/// Whether a file starts as one of this format (`dwg` or `dxf`) does.
#[cfg(any(archicad_native, test))]
fn is_cad(data: &[u8], extension: &str) -> bool {
    // Every DWG starts with its version, such as `AC1032`.
    if extension == "dwg" {
        return data.starts_with(b"AC10");
    }
    // A DXF is binary with a signature, or text whose first section comes early.
    let head = &data[..data.len().min(4096)];
    data.starts_with(b"AutoCAD Binary DXF") || head.windows(7).any(|w| w == b"SECTION")
}

/// Writes a picture of the current window.
pub fn export_image(path: &Path, format: ImageFormat) -> Result<()> {
    let path = text(path)?;
    native!(ffi::arc_doc_export_image(path, format as i32))
}

/// Brings the floor plan to the front and zooms it to `area`, the minimum and maximum corner
/// in metres. `None` fits everything in the window.
pub fn show_floor_plan(area: Option<((f64, f64), (f64, f64))>) -> Result<()> {
    if let Some(((x_min, y_min), (x_max, y_max))) = area {
        let finite = [x_min, y_min, x_max, y_max].iter().all(|v| v.is_finite());
        if !finite || x_min >= x_max || y_min >= y_max {
            return Err(Error::Other(
                "an area goes from its minimum corner to its maximum corner".into(),
            ));
        }
    }
    let ((x_min, y_min), (x_max, y_max)) = area.unwrap_or_default();
    native!(ffi::arc_doc_show_floor_plan(
        area.is_none(),
        x_min,
        y_min,
        x_max,
        y_max
    ))
}

/// Shows the whole model in the 3D window and fits it in.
pub fn show_3d() -> Result<()> {
    native!(ffi::arc_doc_show_3d())
}

/// Writes a PNG of what the drawing window shows to the absolute `path`. Unlike
/// [`export_image`] this also works in the [demo version](is_demo_version).
///
/// The 3D window of Archicad 30 and later is asked for its picture. Otherwise the drawing area
/// of Archicad's own window is redrawn and read (Windows only); it is an error when that gives
/// a single color, as an OpenGL window may.
///
/// ```no_run
/// use archicad::documentation;
///
/// fn picture(path: &std::path::Path) -> archicad::Result<()> {
///     documentation::show_floor_plan(Some(((0.0, 0.0), (20.0, 10.0))))?;
///     documentation::capture_window(path)
/// }
/// ```
pub fn capture_window(path: &Path) -> Result<()> {
    let path = text(path)?;
    #[cfg(archicad_native)]
    {
        if ffi::arc_doc_save_3d_image(path).map_err(Error::from)? {
            return Ok(());
        }
        let data = drawing_pixels()?.to_png()?;
        std::fs::write(path, data).map_err(|e| Error::Other(e.to_string()))
    }
    #[cfg(not(archicad_native))]
    {
        let _ = path;
        Err(Error::NoHost)
    }
}

/// A picture in memory: 8 bit RGB, rows from the top, without padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// `width * height * 3` bytes.
    pub rgb: Vec<u8>,
}

impl Image {
    /// The picture as the bytes of a PNG file.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        png::encode(self.width, self.height, &self.rgb)
            .ok_or_else(|| Error::Other("the picture has the wrong size".into()))
    }
}

/// Like [`capture_window`], but returns the pixels instead of writing the file you name. The
/// picture of the 3D window passes through a temporary file, which is removed.
pub fn capture_window_pixels() -> Result<Image> {
    #[cfg(archicad_native)]
    {
        use std::sync::atomic::{AtomicU32, Ordering};
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let file = std::env::temp_dir().join(format!(
            "archicad-rs-capture-{}-{}.png",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let saved = ffi::arc_doc_save_3d_image(text(&file)?).map_err(Error::from);
        let data = match &saved {
            Ok(true) => Some(std::fs::read(&file)),
            _ => None,
        };
        // Also a file left half written by a failure; there may be none.
        let _ = std::fs::remove_file(&file);
        saved?;
        let Some(data) = data else {
            return drawing_pixels();
        };
        let data = data.map_err(|e| Error::Other(e.to_string()))?;
        let (width, height, rgb) = png::decode(&data)
            .ok_or_else(|| Error::Other("the picture of the 3D window cannot be read".into()))?;
        Ok(Image { width, height, rgb })
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// The drawing area read off Archicad's own window.
#[cfg(archicad_native)]
fn drawing_pixels() -> Result<Image> {
    let image = ffi::arc_doc_capture_window().map_err(Error::from)?;
    if png::is_blank(&image.rgb) {
        return Err(Error::Other("the captured window is blank".into()));
    }
    Ok(Image {
        width: image.width,
        height: image.height,
        rgb: image.rgb,
    })
}

/// The names of the IFC export translators.
pub fn ifc_translators() -> Result<Vec<String>> {
    native!(ffi::arc_doc_ifc_translators())
}

/// Writes an IFC file with the translator of this name (see [`ifc_translators`]), or with the
/// first one.
pub fn export_ifc(path: &Path, translator: Option<&str>, elements: IfcElements) -> Result<()> {
    let path = text(path)?;
    if let Some(name) = translator {
        check_name(name)?;
    }
    // The DevKit's numbers start at 1.
    native!(ffi::arc_doc_export_ifc(
        path,
        translator.unwrap_or(""),
        elements as i32 + 1
    ))
}

/// Whether this is the demo version of Archicad, which cannot save, export or publish.
pub fn is_demo_version() -> Result<bool> {
    native!(ffi::arc_doc_is_demo())
}

/// Prints the current window with Archicad's current settings.
pub fn print() -> Result<()> {
    native!(ffi::arc_doc_print())
}

/// Prints the current window.
pub fn print_with(options: &PrintOptions) -> Result<()> {
    if options.scale.is_some_and(|s| !(1..=30000).contains(&s)) {
        return Err(Error::Other("a print scale is from 1 to 30000".into()));
    }
    native!(ffi::arc_doc_print_with(
        options.area as i32,
        i32::from(options.scale.unwrap_or(100)),
        options.scale.is_none(),
        options.grid,
        options.black
    ))
}

/// What the Publisher is saving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublishContent {
    FloorPlan,
    Section,
    Model3d,
    Rendering,
    Text,
    Report,
    Drawing,
    Layout,
    Movie3d,
    MovieRendering,
    Detail,
    Ies,
    Document3d,
    Other(i32),
}

impl PublishContent {
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_code(code: i32) -> Self {
        use PublishContent::*;
        const CONTENT: [PublishContent; 13] = [
            FloorPlan,
            Section,
            Model3d,
            Rendering,
            Text,
            Report,
            Drawing,
            Layout,
            Movie3d,
            MovieRendering,
            Detail,
            Ies,
            Document3d,
        ];
        usize::try_from(code)
            .ok()
            .and_then(|i| CONTENT.get(i).copied())
            .unwrap_or(Other(code))
    }
}

/// A file the Publisher wants written. See [`on_publish`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishRequest {
    /// The file to write.
    pub path: PathBuf,
    pub content: PublishContent,
}

type PublishHandler = Box<dyn FnMut(&PublishRequest) -> Result<()>>;

thread_local! {
    // Archicad calls add-ons on its main thread only.
    static HANDLERS: RefCell<HashMap<String, Rc<RefCell<PublishHandler>>>> = RefCell::default();
}

/// Writes the files of the publisher format declared with this `id`. Replaces an earlier handler.
/// A handler's error appears in the publishing report.
pub fn on_publish(
    id: &str,
    handler: impl FnMut(&PublishRequest) -> Result<()> + 'static,
) -> Result<()> {
    let declared: Result<bool> = native!(ffi::arc_publishing_declared(id));
    if !declared? {
        return Err(Error::Other(format!(
            "declare a publish format with id \"{id}\" under [package.metadata.archicad] in Cargo.toml"
        )));
    }
    let handler: Rc<RefCell<PublishHandler>> = Rc::new(RefCell::new(Box::new(handler)));
    let old = HANDLERS.with_borrow_mut(|all| all.insert(id.to_owned(), handler));
    drop(old); // outside the borrow: dropping a closure may run code
    Ok(())
}

/// What the callbacks of cpp/documentation.cpp end up in.
#[cfg_attr(not(archicad_native), allow(dead_code))]
mod from_host {
    use super::*;

    /// Returns the error message, empty on success.
    pub(super) fn arc_publishing_file(id: &str, content: i32, path: &str) -> String {
        let request = PublishRequest {
            path: PathBuf::from(path),
            content: PublishContent::from_code(content),
        };
        // Cloned, so that the handler may register handlers.
        let handler = HANDLERS.with_borrow(|all| all.get(id).cloned());
        let Some(handler) = handler else {
            return format!("no handler for publish format \"{id}\"");
        };
        let Ok(mut handler) = handler.try_borrow_mut() else {
            return "the publish handler is already running".into();
        };
        match catch_unwind(AssertUnwindSafe(|| (handler)(&request))) {
            Ok(Ok(())) => String::new(),
            Ok(Err(e)) => format!("{id}: {e}"),
            Err(_) => format!("{id}: panic in the publish handler"),
        }
    }

    pub(super) fn arc_publishing_shutdown() {
        let handlers = HANDLERS.take();
        let _ = catch_unwind(AssertUnwindSafe(|| drop(handlers)));
    }
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.contains('\0') {
        return Err(Error::Other("a name cannot be blank".into()));
    }
    Ok(())
}

/// Archicad has no working directory to speak of, so paths must be absolute.
fn text(path: &Path) -> Result<&str> {
    match path.to_str() {
        Some(text) if path.is_absolute() && !text.contains('\0') => Ok(text),
        _ => Err(Error::Other(format!(
            "not an absolute Unicode path: {}",
            path.display()
        ))),
    }
}

#[cfg(archicad_native)]
impl From<ffi::ArcDocItem> for Item {
    fn from(i: ffi::ArcDocItem) -> Self {
        Item {
            id: i.id,
            parent: i.parent,
            depth: i.depth,
            name: i.name,
            number: i.number,
            kind: ItemKind::from_code(i.kind),
            database: i.database,
            source: i.source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::from_host::*;
    use super::*;

    #[test]
    fn cad_files_are_told_apart() {
        assert!(is_cad(b"AC1032\0\0", "dwg"));
        assert!(is_cad(b"  0\r\nSECTION\r\n", "dxf"));
        assert!(!is_cad(b"AC1032\0\0", "dxf"));
        assert!(!is_cad(b"", "dwg"));
    }

    #[test]
    fn codes_follow_the_devkit_numbers() {
        assert_eq!(ItemKind::from_code(1), ItemKind::Project);
        assert_eq!(ItemKind::from_code(24), ItemKind::Folder);
        assert_eq!(ItemKind::from_code(25), ItemKind::Drawing);
        assert_eq!(ItemKind::from_code(0), ItemKind::Other(0));
        assert_eq!(PublishContent::from_code(0), PublishContent::FloorPlan);
        assert_eq!(PublishContent::from_code(12), PublishContent::Document3d);
        assert_eq!(PublishContent::from_code(13), PublishContent::Other(13));
    }

    #[test]
    fn pages_need_a_printable_area() {
        assert!(Page::A4.with_margin(10.0).check().is_ok());
        assert!(Page::A4.with_margin(105.0).check().is_err());
        assert!(Page::default().check().is_err());
    }

    #[test]
    fn relative_paths_are_rejected() {
        assert!(text(Path::new("plan.pdf")).is_err());
    }

    #[test]
    fn a_missing_publish_handler_is_an_error() {
        assert!(arc_publishing_file("none", 0, "x").contains("no handler"));
    }
}

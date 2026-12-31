# archicad-rs

Native Archicad add-ons in Rust, without writing `unsafe`. It builds against Graphisoft's
[API DevKit](https://github.com/GRAPHISOFT/archicad-api-devkit), which is downloaded, not copied into
this project.

This is an independent project, not affiliated with or endorsed by Graphisoft.

**Documentation:** <https://docs.rs/archicad/latest/archicad/>. docs.rs has no DevKit, so it leaves out the
generated `archicad::api`. Run `cargo archicad doc` in your add-on to get that too, for your Archicad
version.

## Versions

The library has its own version; your Archicad version is a feature. Enable exactly one:

```sh
cargo add archicad --features v30
```

| Feature | Archicad | DevKit | Generated functions | Skipped |
|---|---|---|---|---|
| `v30` | 30 | 30.3000 | 737 | 135 |
| `v29` | 29 | 29.3100 | 717 | 132 |
| `v28` | 28 | 28.4001 | 723 | 132 |
| `v27` | 27 | 27.6003 | 731 | 131 |
| `v26` | 26 | 26.7000 | 362 | 102 |
| `v25` | 25 | 25.7000 | 361 | 97 |

Archicad 25 and 26 have an older API with fewer typed functions. Names and signatures in
`archicad::api` differ between Archicad versions, as they do in C++. To build one add-on for several
versions, give it features of its own (`v28 = ["archicad/v28"]`) and change its default.

## Setup

```sh
cargo install cargo-archicad
```

A dependency cannot add cargo commands, so the command is installed separately. To work on this
repository, use `cargo install --path cargo-archicad`.

| Host | Builds | Needs |
|---|---|---|
| Windows | Windows add-ons | Visual Studio C++ tools, LLVM (libclang), Python is not needed |
| macOS | macOS and Windows add-ons | Xcode tools; for Windows: `cargo-xwin`, LLVM, Wine |
| Linux | Windows add-ons | `cargo install cargo-xwin`, clang/LLVM, lld, Wine, `unzip`, `curl` |

For cross builds run `rustup target add x86_64-pc-windows-msvc`; macOS builds need
`aarch64-apple-darwin` and `x86_64-apple-darwin`. `cargo-xwin` downloads Microsoft's CRT and SDK,
which are covered by [Microsoft's license](https://go.microsoft.com/fwlink/?LinkId=2086102).

## Use

```sh
cargo archicad new my-addon            # --archicad 28 for another version than the newest
cd my-addon
cargo archicad check                   # type-check against the DevKit
cargo archicad doc                     # HTML docs of the API for this Archicad version
cargo archicad build                   # target/archicad/<version>/win/<name>.apx
cargo archicad build --platform macos   # target/archicad/<version>/macos/<name>.bundle (macOS only)
```

```rust
use archicad::{Result, alert, create, undoable};

archicad::menu_addon! {
    "count" => count,
    "wall" => wall,
}

fn count() -> Result<()> {
    alert!("Selection", "{} element(s)", archicad::selection()?.len())
}

fn wall() -> Result<()> {
    undoable!("Create wall", {
        create!(Wall { from: (0.0, 0.0), to: (5.0, 0.0), height: 3.0 })?;
    })
}
```

Menu items (the ids above), the add-on name and your Graphisoft developer and local IDs go under
`[package.metadata.archicad]` in Cargo.toml. They appear under **Extensions > your add-on's name**;
set `menu-title` there to use another menu bar entry.

| To | Use |
|---|---|
| Declare menu items | `menu_addon! { "id" => function }` |
| Show a message | `alert!("Title", "{n} walls")` |
| Ask yes or no | `confirm!("Title", "Delete {n}?")?` |
| Offer up to three buttons | `choose("Title", "Text", &["A", "B"])?` |
| Write to the report window | `report!("...")` |
| Change the model in one undo step | `undoable!("Name", { ... })` |
| Create elements | `create!(Wall { .. })`, `create!(Slab { .. })` and so on, see [below](#creating-elements) |
| Ask for several values at once | `dialogs::Dialog` |
| Change existing elements | `archicad::element` |
| Manage views, layouts and output | `archicad::documentation` |
| Zoom, highlight elements, set up the 3D window and restore what the user saw | `archicad::view` |
| Organise the model: stories, layers, locking, renovation, libraries, hotlinks, issues, Teamwork | `archicad::organize` |
| Delete attributes, sort them into folders, change pens | `archicad::attributes` |
| Show a progress window for a long operation | `archicad::progress` |

For anything beyond these, implement `archicad::Addon` yourself (it also has `load` and `unload`)
and register it with `addon!`.

## Creating elements

Walls, columns, beams, slabs, roofs, meshes, zones, extruded, revolved and ruled shells, curtain
walls, stairs, railings, windows, doors, skylights, library objects, 2D lines, polylines, arcs,
circles, fills and texts, labels and dimensions, including ones that follow a wall's thickness or
snap to the hotspots of elements and library objects (`ElementDimension`). Call them inside `undoable`; anything you leave out comes
from the tool's settings.

```rust
create!(Slab { outline: vec![(0.0, 0.0), (5.0, 0.0), (5.0, 4.0)], thickness: 0.25 })?;
```

Outlines of slabs, roofs, zones, meshes and fills can have holes. Their edges, and those of polylines,
can be arcs:

```rust
create!(Slab {
    outline: [(0.0, 0.0), (6.0, 0.0), (6.0, 4.0), (0.0, 4.0)],
    holes: [vec![(1.0, 1.0), (2.0, 1.0), (2.0, 3.0), (1.0, 3.0)]],
    curves: [CurvedEdge::new(1, 1.0)],
})?;
```

`archicad::body::Body` builds a solid from vertices and faces and places it as a Morph
(`examples/body`). `archicad::body::Solid` makes boxes, cylinders and spheres, and extrudes,
revolves or sweeps profiles.

Walls, slabs, roofs, columns and beams take a layer and a building material, composite or profile
when created, and `archicad::element::ConstructionChange`, `ColumnChange`, `BeamChange`,
`RoofChange` and `ZoneChange` change them later. Walls can be curved or polygonal (`PolygonWall`),
roofs single-plane (`PlaneRoof`), and `Section`, `Elevation` and `Detail` place markers.

Add-ons cannot add element types of their own to Archicad. To make something that behaves like one,
build it from native elements and use `composite::group` and `composite::set_tag`
(`examples/custom_element`), or write a GDL library part and place it as an `Object`.

Curtain walls, stairs and railings can be sized from code: grid column and row sizes, stair height,
width and tread depth, railing height and level. Archicad chooses a stair's steps from the Stair
tool's rules. Stairs take turns (landings or winders, with their method and step counts) at the corners of their baseline and flat
landings along its edges, railings can show or hide their rails and posts and set their heights and
post pattern, and curtain walls take panel types set up in the Curtain Wall tool
(`curtain_wall_panel_types`) or panel library parts.

## Editing elements

`archicad::element` reads and edits existing elements: move, rotate, mirror, elevate, copy, change
story, move the ends of walls, beams and lines, change wall, slab, object, window and door settings,
and edit the outlines and holes of slabs, fills, polylines, zones and roofs. `mesh_shape` and
`shell_shape` read and change meshes with their level lines, and shells with their profiles and
contours; `add_shell_hole`, `remove_shell_hole` and `set_shell_contour` add and replace them
(`examples/element`). `headers` and `all_headers` read the type, story, layer, modification stamp,
Element ID and bounds of many elements in one call, and `collisions` lists which elements of two
groups run into each other.

## Documentation output

`archicad::documentation` lists and manages views, creates layouts and places drawings on them,
publishes publisher sets, saves PLN and PLA files, exports PDF, IFC and images, and prints. Your own
`is_demo_version` tells whether saving and publishing are unavailable. Your own
Publisher formats are declared with `publish-formats` in Cargo.toml and handled by
`documentation::on_publish`. `export_dwg` writes the current window as DWG or DXF (Archicad 27 on); publishing a set configured
for them does so for many views (`examples/documentation`).

## Dialogs and palettes

`archicad::dialogs` builds windows in code.

```rust
let answer = Dialog::new("New wall").number("Height", 3.0).checkbox("Flipped", false).show()?;
Palette::new("Tools")
    .button("Count", || archicad::alert!("Selection", "{}", archicad::selection()?.len()))
    .show()?;
```

Dialogs have text and number fields, checkboxes, pop-ups, radio groups and single or multiple
selection lists. `on_change` lets a dialog react to input, for instance to grey out a field.
Dialogs can also hold tables with column headers and trees, and be split into tabs. Palettes can be
docked. Trees can have checkboxes (`check_tree`), tables can be `sortable()`, and lists, tables and
trees can show `icons(..)`. `PetPalette` shows Archicad's small icon palette. Icons are SVG files
declared under `[package.metadata.archicad]` and compiled in by `cargo archicad`:

```toml
icons = [{ name = "wall", file = "icons/wall.svg", size = 22 }]  # size defaults to 16
```

A cancelled dialog returns `None`. A palette stays open while you work; wrap model changes made from
its buttons in `undoable`.

## Files, visibility and settings dialogs

`archicad::integration` adds your file formats to Archicad's Open, Merge and Save dialogs, decides
which properties and classifications are shown, and tells you when a tool's settings dialog opens.
Declare what you use under `[package.metadata.archicad]`: `file-types`, `property-visibility`,
`classification-visibility` and `settings-dialogs`. `settings-page` adds a page of your own fields to
tool settings dialogs, and `settings_page_values` reads what was entered. `info-box-page` adds fields
to the Info Box and `attribute-page` to the surface and building material settings, read with
`attribute_page_values`. With `project-data-handlers = true`, your add-on can upgrade, downgrade and
merge the objects it stores in project files (`examples/integration`).

## JSON commands

`archicad::commands::Command` offers your own commands to scripts through Archicad's JSON interface
(`API.ExecuteAddOnCommand`), and `commands::execute` runs Archicad's commands from Rust (Archicad 29
and later). JSON is passed as text.

## Your own threads

The API is for Archicad's main thread only. After `main_thread::enable()`, any thread can hand a
closure to `main_thread::run`, which Archicad's event loop runs on the main thread.

## Errors, views of the model and other add-ons

Failed DevKit calls show their name, such as `APIERR_BADPOLY`, and `Error::name` returns it.
`documentation::show_floor_plan`, `show_3d` and `capture_window` (which also works in the demo
version) make pictures of the model, and `addons::call` runs another add-on made with this library.

## Keeping data

`archicad::preferences` keeps a block of bytes for your add-on between sessions, with a version
number for its layout. `archicad::callbacks::objects` stores named bytes inside the project file.

## Events

Subscribe with closures, usually in a `load` function, which also makes Archicad load the add-on at
startup:

```rust
use archicad::{Result, events, report};

archicad::menu_addon! {
    load => subscribe,
    "hello" => hello,
}

fn subscribe() -> Result<()> {
    events::on_selection_change(|change| report!("selected: {:?}", change.last))?;
    Ok(())
}
```

(With your own `Addon`, subscribe in `load` and register with `addon!(MyAddon, preload)`.)

| Function | Tells about |
|---|---|
| `on_element`, with `observe(guid)` | new elements; changes, edits, deletion, undo and redo of observed ones |
| `on_selection_change`, `on_tool_change`, `on_defaults_change` | selection, active tool, tool settings |
| `on_project_event`, `on_view_event` | open, save, close and so on; Project Navigator items |
| `on_attribute_replacement`, `on_attribute_change` | attributes (the latter from Archicad 26) |
| `on_element_reservation_change`, `on_lockable_reservation_change` | Teamwork reservations |
| `on_license_change` | license borrowing |
| `open_window` | a drawing window of your own: rebuild, activate, close |

Errors and panics in a handler go to the report window. A handler is not re-entered: events it causes
are queued and delivered after it returns.

## Examples

| Folder | Shows |
|---|---|
| `examples/menu` | Menu items and the functions they run; layers and properties of the selection |
| `examples/popup` | A message, a yes/no question, picking an element and choosing what to do with it |
| `examples/create` | Clicking to place walls and columns; library objects |
| `examples/element` | Describing, editing, copying and selecting elements |
| `examples/input` | Asking for points, lines and elements |
| `examples/project` | Stories and layers |
| `examples/properties` | Reading and writing element properties |
| `examples/events` | Notifications, input previews, drawing primitives, a custom window |
| `examples/elements_new` | Creating slabs, beams, roofs, zones, windows, doors and 2D elements |
| `examples/custom_element` | A "custom element type" made of grouped and tagged elements |
| `examples/body` | Building solids and placing them as Morphs |
| `examples/dialogs` | Modal dialogs and a palette |
| `examples/commands` | Offering and calling JSON commands |
| `examples/preferences` | Keeping settings between sessions |
| `examples/callbacks` | Add-on objects, listing attributes, shape primitives |
| `examples/integration` | A file format, hidden properties, settings pages, project data conversion |
| `examples/documentation` | Views, layouts, publishing and export |
| `examples/organize` | Locking, display order, renovation status, issues, layer combinations, libraries |
| `examples/hello` | The generated `archicad::api` |
| `examples/selftest` | Checks of the whole library to run inside Archicad, see [its steps](examples/selftest/README.md) |
| `examples/selftest-live` | The same model and data checks, reloadable while Archicad runs |

| module | for |
|--------|-----|
| `archicad::attributes` | deleting attributes, attribute folders, pens |
| `archicad::body` | 3D solids, placed as Morphs |
| `archicad::callbacks` | listing attributes, commands without an undo step, add-on objects |
| `archicad::commands` | JSON commands |
| `archicad::composite` | grouping and tagging elements |
| `archicad::databases` | section, elevation, detail and worksheet databases, the window in front, bringing one to it |
| `archicad::dialogs` | modal dialogs and palettes |
| `archicad::drawing` | the 2D primitives of elements and library parts, story level lines, grid lines, zone reductions |
| `archicad::autotext` | Project Info fields and autotexts |
| `archicad::documentation` | views, layouts, drawings, publishing, export and printing |
| `archicad::element` | reading, editing, copying and selecting existing elements |
| `archicad::events` | notifications and custom windows |
| `archicad::gdl` | reading and setting library part parameters of objects, doors and windows |
| `archicad::picture` | placing image files on the plan |
| `archicad::geolocation` | location, sun, survey point and map reference |
| `archicad::input` | letting the user click points and elements, with previews |
| `archicad::integration` | file formats, visibility of properties and classifications, settings pages, data conversion |
| `archicad::organize` | stories, layers, locking, renovation, libraries, hotlinks, issues, Teamwork |
| `archicad::preferences` | settings kept between sessions |
| `archicad::progress` | the progress window |
| `archicad::project` | stories and layers |
| `archicad::properties` | built-in and user-defined properties |
| `archicad::relations` | what zones contain, wall and beam connections, the zones of openings and roofs |
| `archicad::view_settings` | renovation filter, model view options, current layer combination |

```sh
cd examples/create && cargo archicad build                   # examples/target/archicad/<version>/win/
```

## What is covered

- **Core** (`archicad::*`): lifecycle, menu, message boxes, report window, selection, listing,
  creating and deleting elements, undo steps.
- **UI and data**: dialogs, palettes, JSON commands, preferences, add-on objects, Morph bodies.
- **Callbacks**: event notifications (`archicad::events`), input previews (`archicad::input`) and the
  DevKit functions that report drawing data through a callback (`archicad::drawing`).
- **Generated** (`archicad::api`): wrappers made from the DevKit headers at build time. On 30.3000:
  737 functions and 378 structs. `api::element::get`, `api::enums`, and so on.
  The `API_` prefix is dropped from names (`API_Elem_Head` is `api::Elem_Head`), except where
  the rest would not be a name (`API_3D…`, `API_Box`).
  Put code that uses them inside `archicad::native_only! { }`.

How C++ types appear in `archicad::api`:

| C++ | Rust |
|---|---|
| `IO::Location` | a path, `&str` or `&mut String` |
| C strings and UnId buffers | `&str` or `&mut String` |
| `GS::Array` | a vector; nested arrays are flattened, with a `_sizes` vector of lengths |
| `GS::HashTable`, `GS::Pair` | parallel vectors: `_keys` and `_values`, `_first` and `_second` |
| `std::optional` | a `has_` flag next to the value |
| arrays allocated by Archicad | a vector; the DevKit memory is freed for you |

Struct fields that hold strings, file paths, lists, sets, tables, fixed arrays and overridable pens
and materials have ordinary getters and setters.

Only the cases whose encoding, length and ownership are known are wrapped.

**Not covered:** raw handles, arrays of unknown length or ownership and C++ classes, and struct
fields of those kinds; the number of rails of a railing; and conversion of element user data. `coverage.txt` in
the build output lists every function the generator skipped (135 on 30.3000) and why, including ones
that the hand-written modules above wrap. To add one, write it in
C++ under `archicad/cpp` and declare it in the matching bridge.

**About safety:** the wrappers never expose raw pointers, but the generator infers from C++
signatures whether a pointer means one value or an array. It errs towards skipping; it cannot
prove Archicad's preconditions. Treat rarely used calls with care and test them.

The generated functions, types and enums carry the documentation written in the DevKit headers:
every function on Archicad 27 to 30, while on 25 and 26, whose headers have few comments, functions
show only their C++ name. Mentions of other functions, types and constants are links. Read it with
`cargo archicad doc`, or on hover in your editor. For editor support, set `ARCHICAD_DEVKIT` to the DevKit's
`Support` folder and point your editor at the Windows target.

## Releasing

```sh
scripts/release.py check              # new DevKits vs. the ones pinned
scripts/release.py update             # pin the latest ones
scripts/release.py verify             # tests, and every example for every version
scripts/release.py version X.Y.Z
scripts/release.py publish            # dry run
scripts/release.py publish --execute  # upload (cannot be undone)
```

One release covers every Archicad version. `verify` takes version numbers to check only some
(`verify 30`).

## Acknowledgements

Some undocumented DevKit behaviour (meshes, roofs, stairs, polygon editing, layouts) was learned from
[Tapir](https://github.com/ENZYME-APD/tapir-archicad-automation) by Enzyme APD (MIT).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Unless you state otherwise, any contribution you submit for inclusion is dual licensed
the same way, without additional terms.

This covers this project only. The Archicad API DevKit it downloads is Graphisoft's, under
Graphisoft's own terms.

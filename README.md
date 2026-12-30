# archicad-rs

Native Archicad add-ons in Rust, without writing `unsafe`. It builds against Graphisoft's
[API DevKit](https://github.com/GRAPHISOFT/archicad-api-devkit), which is downloaded, not copied into
this project.

## Versions

The library has its own version; your Archicad version is a feature. Enable exactly one:

```toml
[dependencies]
archicad = { version = "0.1", features = ["v30"] }
```

| Feature | Archicad | DevKit | Generated functions | Skipped |
|---|---|---|---|---|
| `v30` | 30 | 30.3000 | 711 | 161 |
| `v29` | 29 | 29.3100 | 695 | 154 |
| `v28` | 28 | 28.4001 | 701 | 154 |
| `v27` | 27 | 27.6003 | 710 | 152 |
| `v26` | 26 | 26.7000 | 359 | 105 |
| `v25` | 25 | 25.7000 | 357 | 101 |

Archicad 25 and 26 have an older API with fewer typed functions. Names and signatures in
`archicad::api` differ between Archicad versions, as they do in C++. To build one add-on for several
versions, give it features of its own (`v28 = ["archicad/v28"]`) and change its default.

## Setup

```sh
cargo install cargo-archicad
```

A dependency cannot add cargo commands, so the commands are installed separately. To work on this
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
cargo archicad new my-addon     # --archicad 28 for another version than the newest
cd my-addon
cargo archicad check            # type-check against the DevKit
cargo archicad doc              # HTML docs of the API for this Archicad version
cargo build-extension-win       # target/archicad/<version>/win/<name>.apx
cargo build-extension-macos     # target/archicad/<version>/macos/<name>.bundle (macOS only)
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
| Create elements | `create!(Wall { .. })`, `create!(Column { .. })`, `create!(Object { .. })` |

For anything beyond these, implement `archicad::Addon` yourself (it also has `load` and `unload`)
and register it with `addon!`.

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
| `examples/element` | Describing, moving, resizing and selecting elements |
| `examples/input` | Asking for points, lines and elements |
| `examples/project` | Stories and layers |
| `examples/properties` | Reading and writing element properties |
| `examples/events` | Notifications, input previews, drawing primitives, a custom window |
| `examples/hello` | The generated `archicad::api` |

| module | for |
|--------|-----|
| `archicad::drawing` | the 2D primitives of elements, story level lines, grid lines, zone reductions |
| `archicad::element` | reading, moving, resizing and selecting existing elements |
| `archicad::events` | notifications and custom windows |
| `archicad::input` | letting the user click points and elements, with previews |
| `archicad::project` | stories and layers |
| `archicad::properties` | built-in and user-defined properties |

```sh
cd examples/create && cargo build-extension-win   # examples/target/archicad/<version>/win/
```

## What is covered

- **Core** (`archicad::*`): lifecycle, menu, message boxes, report window, selection, listing,
  creating (walls, columns, objects) and deleting elements, undo steps.
- **Callbacks**: event notifications (`archicad::events`), input previews (`archicad::input`) and the
  DevKit functions that report drawing data through a callback (`archicad::drawing`).
- **Generated** (`archicad::api`): wrappers made from the DevKit headers at build time. On 30.3000:
  711 functions and 369 structs. `api::element::get`, `api::enums`, and so on.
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

Only the cases whose encoding, length and ownership are known are wrapped.

**Not covered:** raw handles, arrays of unknown length or ownership and C++ classes, and struct fields of those kinds
(including file paths);
custom dialogs with input fields and palettes (`DG`); other element types to create; custom JSON
commands; pet palettes (they need icon resources); and the handlers for file types, settings pages,
property and classification visibility, publishing and data conversion. `coverage.txt` in the build
output lists every function the generator skipped (161 on 30.3000) and why, including the callback
ones that the hand-written modules above wrap. To add one, write it in `archicad/cpp/shim.cpp` and declare it in
`archicad/src/native.rs`.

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
scripts/release.py version 0.2.0
scripts/release.py publish            # dry run
scripts/release.py publish --execute  # upload (cannot be undone)
```

One release covers every Archicad version. `verify` takes version numbers to check only some
(`verify 30`).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Unless you state otherwise, any contribution you submit for inclusion is dual licensed
the same way, without additional terms.

This covers this project only. The Archicad API DevKit it downloads is Graphisoft's, under
Graphisoft's own terms.

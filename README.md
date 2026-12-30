# archicad-rs

Native Archicad add-ons in Rust, without writing `unsafe`. It builds against Graphisoft's
[API DevKit](https://github.com/GRAPHISOFT/archicad-api-devkit), which is downloaded, not copied into
this project.

## Versions

`<Archicad version>.<DevKit build>.<patch>`: `archicad = "30.3000"` is Archicad 30, DevKit 30.3000.
Use `"~30.3000"` to stay on that build; `"30.3000"` also accepts later Archicad 30 builds.

| Archicad | Crate version | Generated functions | Skipped |
|---|---|---|---|
| 30 | 30.3000 | 635 | 237 |
| 29 | 29.3100 | 620 | 229 |
| 28 | 28.4001 | 627 | 228 |
| 27 | 27.6003 | 638 | 224 |
| 26 | 26.7000 | 337 | 127 |
| 25 | 25.7000 | 340 | 118 |

Archicad 25 and 26 have an older API with fewer typed functions. Names and signatures in
`archicad::api` differ between Archicad versions, as they do in C++.

## Setup

```sh
cargo install cargo-archicad
```

A dependency cannot add cargo commands, so the commands are installed separately. This installs the
latest release; `cargo archicad new` then targets that Archicad version. For an older one, add for
example `--version "~28.4001"`. To work on this repository instead, use
`cargo install --path cargo-archicad`.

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
cargo archicad new my-addon     # --library <checkout>/archicad to use a local copy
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
| `examples/hello` | The generated `archicad::api` |

| module | for |
|--------|-----|
| `archicad::element` | reading, moving, resizing and selecting existing elements |
| `archicad::input` | letting the user click points and elements |
| `archicad::project` | stories and layers |
| `archicad::properties` | built-in and user-defined properties |

```sh
cd examples/create && cargo build-extension-win   # examples/target/archicad/<version>/win/
```

## What is covered

- **Core** (`archicad::*`): lifecycle, menu, message boxes, report window, selection, listing,
  creating (walls, columns, objects) and deleting elements, undo steps.
- **Generated** (`archicad::api`): wrappers made from the DevKit headers at build time. On 30.3000:
  635 functions and 365 structs. `api::element::get`, `api::enums`, and so on.
  The `API_` prefix is dropped from names (`API_Elem_Head` is `api::Elem_Head`), except where
  the rest would not be a name (`API_3D…`, `API_Box`).
  Put code that uses them inside `archicad::native_only! { }`.

**Not covered:** 237 functions on 30.3000, mostly those taking callbacks, raw handles, arrays by
pointer or C++ classes; struct fields of those kinds; custom dialogs with input fields and palettes (`DG`); other element types to create; event
notifications; custom JSON commands. `coverage.txt` in the build output lists every skipped
function and why. To add one, write it in `archicad/cpp/shim.cpp` and declare it in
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
scripts/release.py check              # new DevKits vs. crates.io
scripts/release.py prepare 30.3000    # pin it, bump the version, build the examples against it
scripts/release.py publish            # dry run
scripts/release.py publish --execute  # upload (cannot be undone)

scripts/release.py publish-all            # every Archicad version: build each, dry run
scripts/release.py publish-all --execute  # upload them all (cannot be undone)
```

`publish-all` can be run again after an interruption; it uploads only what is missing. To release a
library fix for every version, pass `--patch 1` (then 2, and so on).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT)
at your option. Unless you state otherwise, any contribution you submit for inclusion is dual licensed
the same way, without additional terms.

This covers this project only. The Archicad API DevKit it downloads is Graphisoft's, under
Graphisoft's own terms.

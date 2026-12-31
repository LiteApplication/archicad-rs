# {name}

An Archicad {archicad} add-on written in Rust with [archicad-rs](https://github.com/LiteApplication/archicad-rs).

## Documentation

- The library: <https://docs.rs/archicad/latest/archicad/>. docs.rs has no DevKit, so it leaves out
  the generated `archicad::api`.
- Everything, `archicad::api` included, for your Archicad version: run `cargo archicad doc` in this
  folder. It prints where the HTML was written.
- Examples: <https://github.com/LiteApplication/archicad-rs/tree/master/examples>

## Setup

Install the cargo command once:

```sh
cargo install cargo-archicad
```

| Host | Builds | Needs |
|---|---|---|
| Windows | Windows add-ons | Visual Studio C++ tools, LLVM (libclang) |
| macOS | macOS and Windows add-ons | Xcode tools; for Windows: `cargo-xwin`, LLVM, Wine |
| Linux | Windows add-ons | `cargo install cargo-xwin`, clang/LLVM, lld, Wine, `unzip`, `curl` |

For cross builds, add the target: `rustup target add x86_64-pc-windows-msvc`, and on macOS
`aarch64-apple-darwin x86_64-apple-darwin`. The Archicad DevKit is downloaded at the first build.

## Build

```sh
cargo archicad check                   # type-check against the DevKit
cargo archicad build                   # target/archicad/{archicad}/win/{name}.apx
cargo archicad build --platform macos   # target/archicad/{archicad}/macos/{name}.bundle (macOS only)
```

The first build takes a while. Add `--debug` for a build without optimizations.

## Load it in Archicad

1. **Options > Add-On Manager**, then add the `.apx` (or `.bundle`) from the folder above.
2. Its menu appears under **Extensions > {name}**.

Close Archicad before building again: it may hold the file open, and overwriting a loaded add-on
can crash it.

## Make it yours

- The code starts in `src/lib.rs`.
- The name, description and menu items are under `[package.metadata.archicad]` in `Cargo.toml`.
  Menu changes need an Archicad restart.
- `developer-id = 1` and `local-id = 1` are for trying things out (the demo version loads them).
  Get your own IDs from Graphisoft before you distribute the add-on.
- Change the model inside `undoable!`, so that the user can undo it.

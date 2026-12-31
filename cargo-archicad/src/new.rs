//! `cargo archicad new`
use std::fs;
use std::path::Path;

use crate::Result;

/// `library` points at a local checkout of `archicad`, instead of the published crate.
pub fn create(path: &str, archicad: u32, library: Option<&str>) -> Result<()> {
    let dir = Path::new(path);
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("invalid path")?;
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("use letters, digits, - and _ in the name".into());
    }
    if dir.exists() {
        return Err(format!("{path} already exists"));
    }
    fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
    // This tool is released in step with the library.
    let version = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    );
    let source = match library {
        Some(dir) => {
            let dir = fs::canonicalize(dir).map_err(|e| format!("{dir}: {e}"))?;
            format!("path = {:?}", dir.display().to_string())
        }
        None => format!("version = \"{version}\""),
    };
    let dependency = format!("{{ {source}, features = [\"v{archicad}\"] }}");
    let manifest = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
archicad = {dependency}

[package.metadata.archicad]
name = "{name}"
description = "An Archicad add-on written in Rust"
developer-id = 1
local-id = 1
menu = [{{ id = "hello", label = "Say hello" }}]

[workspace]
"#
    );
    let source = r#"use archicad::{Result, alert};

archicad::menu_addon! {
    "hello" => hello,
}

fn hello() -> Result<()> {
    alert!("Hello", "Hello from Rust")
}
"#;
    let readme = include_str!("new_readme.md")
        .replace("{name}", name)
        .replace("{archicad}", &archicad.to_string());
    fs::write(dir.join("Cargo.toml"), manifest).map_err(|e| e.to_string())?;
    fs::write(dir.join("README.md"), readme).map_err(|e| e.to_string())?;
    fs::write(dir.join("src/lib.rs"), source).map_err(|e| e.to_string())?;
    fs::write(dir.join(".gitignore"), "/target\n").map_err(|e| e.to_string())
}

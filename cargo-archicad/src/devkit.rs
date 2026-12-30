//! Downloads Graphisoft's DevKit once and reuses it.
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Result, run};

fn cache_dir() -> Result<PathBuf> {
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    std::env::var_os("ARCHICAD_CACHE")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("archicad-rs")))
        .or_else(|| {
            std::env::var_os("XDG_CACHE_HOME").map(|d| PathBuf::from(d).join("archicad-rs"))
        })
        .or_else(|| home().map(|h| h.join(".cache/archicad-rs")))
        .ok_or_else(|| "set ARCHICAD_CACHE".into())
}

/// Finds the `Support` folder in an unpacked DevKit.
fn find_support(dir: &Path, depth: u8) -> Option<PathBuf> {
    if dir.join("Inc/ACAPinc.h").is_file() {
        return Some(dir.to_owned());
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .find_map(|e| find_support(&e.path(), depth - 1))
}

pub fn locate(explicit: Option<&Path>, url: &str) -> Result<PathBuf> {
    let explicit = explicit
        .map(Path::to_owned)
        .or_else(|| std::env::var_os("ARCHICAD_DEVKIT").map(PathBuf::from));
    if let Some(dir) = explicit {
        return find_support(&dir, 2).ok_or(format!(
            "{} does not contain an Archicad DevKit",
            dir.display()
        ));
    }
    let file = url.rsplit('/').next().unwrap_or("devkit.zip");
    let dir = cache_dir()?.join(file.trim_end_matches(".zip"));
    if let Some(found) = find_support(&dir, 3) {
        return Ok(found);
    }
    eprintln!("Downloading {url}");
    // Unpack beside the final location so an interrupted download is never taken for a DevKit.
    let partial = dir.with_extension("partial");
    let _ = std::fs::remove_dir_all(&partial);
    std::fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
    let zip = partial.join(file);
    run(Command::new("curl")
        .args(["-sSfL", "-o"])
        .arg(&zip)
        .arg(url))?;
    if cfg!(windows) {
        run(Command::new("tar")
            .arg("-xf")
            .arg(&zip)
            .arg("-C")
            .arg(&partial))?;
    } else {
        run(Command::new("unzip")
            .args(["-q", "-o"])
            .arg(&zip)
            .arg("-d")
            .arg(&partial))?;
    }
    std::fs::remove_file(&zip).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&partial, &dir).map_err(|e| e.to_string())?;
    find_support(&dir, 3).ok_or(format!("{url} did not contain a DevKit"))
}

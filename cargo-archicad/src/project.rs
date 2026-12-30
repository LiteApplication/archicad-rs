//! The add-on being built, as described by `cargo metadata`.
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::{Result, output};

pub struct MenuItem {
    pub id: String,
    pub label: String,
}

pub struct Project {
    pub manifest: PathBuf,
    pub target_dir: PathBuf,
    /// Name of the library artifact, without prefix or extension.
    pub lib: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub developer_id: u32,
    pub local_id: u32,
    pub menu: Vec<MenuItem>,
    /// Menu bar entry that holds the add-on's submenu. Add-ons giving the same title share it.
    pub menu_title: String,
    /// Archicad version, from the `v<N>` feature of the `archicad` dependency.
    pub archicad: u32,
    /// DevKit download `archicad` pins for that version, for Windows and macOS.
    pub devkit_win: String,
    pub devkit_mac: String,
}

impl Project {
    pub fn load(manifest: Option<&Path>) -> Result<Project> {
        let mut command = Command::new("cargo");
        command.args(["metadata", "--format-version", "1"]);
        if let Some(path) = manifest {
            command.arg("--manifest-path").arg(path);
        }
        let metadata: Value =
            serde_json::from_slice(&output(&mut command)?).map_err(|e| e.to_string())?;
        Project::from_metadata(&metadata)
    }

    fn from_metadata(metadata: &Value) -> Result<Project> {
        let packages = metadata["packages"]
            .as_array()
            .ok_or("cargo metadata has no packages")?;
        let root = metadata["resolve"]["root"].as_str().ok_or(
            "run this inside the add-on package, not a virtual workspace (or pass --manifest-path)",
        )?;
        let package = packages
            .iter()
            .find(|p| p["id"] == root)
            .ok_or("root package not found")?;

        // The `archicad` this package really depends on, not just any in the graph.
        let node = metadata["resolve"]["nodes"]
            .as_array()
            .and_then(|nodes| nodes.iter().find(|n| n["id"] == root))
            .ok_or("root package is not resolved")?;
        let archicad = node["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|id| packages.iter().find(|p| p["id"] == *id))
            .find(|p| p["name"] == "archicad")
            .ok_or("this package does not depend on `archicad`")?;
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let features = metadata["resolve"]["nodes"]
            .as_array()
            .and_then(|nodes| nodes.iter().find(|n| n["id"] == archicad["id"]))
            .and_then(|n| n["features"].as_array())
            .ok_or("`archicad` is not resolved")?;
        let major = archicad_version(features.iter().filter_map(Value::as_str))?;
        let devkit = &archicad["metadata"]["devkit"][format!("v{major}")];

        let lib = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| {
                t["crate_types"]
                    .as_array()
                    .is_some_and(|k| k.iter().any(|k| k == "cdylib" || k == "lib" || k == "rlib"))
            })
            .and_then(|t| t["name"].as_str())
            .ok_or("the add-on must be a library (src/lib.rs)")?
            .replace('-', "_");

        let config = &package["metadata"]["archicad"];
        let id = |key: &str| {
            config[key]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or(format!(
                    "set `{key}` under [package.metadata.archicad] (Graphisoft assigns it)"
                ))
        };
        let mut menu = Vec::new();
        for item in config["menu"].as_array().into_iter().flatten() {
            let (Some(item_id), Some(label)) = (text(&item["id"]), text(&item["label"])) else {
                return Err("every menu item needs an `id` and a `label`".into());
            };
            menu.push(MenuItem { id: item_id, label });
        }

        Ok(Project {
            manifest: text(&package["manifest_path"])
                .ok_or("no manifest path")?
                .into(),
            target_dir: text(&metadata["target_directory"])
                .ok_or("no target directory")?
                .into(),
            lib,
            name: text(&config["name"])
                .or_else(|| text(&package["name"]))
                .unwrap_or_default(),
            description: text(&config["description"])
                .or_else(|| text(&package["description"]))
                .unwrap_or_default(),
            version: text(&package["version"]).unwrap_or_default(),
            developer_id: id("developer-id")?,
            local_id: id("local-id")?,
            menu,
            menu_title: text(&config["menu-title"]).unwrap_or_else(|| "Extensions".into()),
            archicad: major,
            devkit_win: text(&devkit["win"])
                .ok_or("this `archicad` release has no Windows DevKit pinned")?,
            devkit_mac: text(&devkit["mac"])
                .ok_or("this `archicad` release has no macOS DevKit pinned")?,
        })
    }
}

/// The one Archicad version among the enabled features of `archicad`.
fn archicad_version<'a>(features: impl Iterator<Item = &'a str>) -> Result<u32> {
    let versions: Vec<u32> = features
        .filter_map(|f| f.strip_prefix('v')?.parse().ok())
        .collect();
    match versions[..] {
        [version] => Ok(version),
        [] => Err(
            "choose your Archicad version: archicad = { version = \"...\", features = [\"v30\"] }"
                .into(),
        ),
        _ => Err(format!(
            "several Archicad versions are enabled ({}); an add-on, and its workspace, targets one",
            versions
                .iter()
                .map(|v| format!("v{v}"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_one_version_feature() {
        assert_eq!(archicad_version(["v28"].into_iter()), Ok(28));
        assert!(archicad_version([].into_iter()).is_err());
        assert!(archicad_version(["v28", "v30"].into_iter()).is_err());
    }
}

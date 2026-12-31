//! The add-on being built, as described by `cargo metadata`.
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::{Result, output};

pub struct MenuItem {
    pub id: String,
    pub label: String,
}

/// A file format the add-on offers in Archicad's file dialogs.
#[derive(Debug, PartialEq)]
pub struct FileType {
    pub id: String,
    pub label: String,
    pub extension: String,
    /// The DevKit's `API_IOMethod` flags.
    pub methods: u16,
}

/// An SVG image compiled into the add-on, for dialogs and pet palettes.
#[derive(Debug, PartialEq)]
pub struct Icon {
    pub name: String,
    /// Relative to the package's folder.
    pub file: PathBuf,
    /// Width and height in pixels.
    pub size: u16,
}

fn icons(config: &Value) -> Result<Vec<Icon>> {
    let mut icons: Vec<Icon> = Vec::new();
    for item in config["icons"].as_array().into_iter().flatten() {
        let (Some(name), Some(file)) = (item["name"].as_str(), item["file"].as_str()) else {
            return Err("every icon needs a `name` and a `file`".into());
        };
        if name.is_empty() || icons.iter().any(|other| other.name == name) {
            return Err(format!(
                "icon names must be unique and not empty: \"{name}\""
            ));
        }
        let file = PathBuf::from(file);
        if !file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
        {
            return Err(format!("icon \"{name}\" must be an .svg file"));
        }
        let size = match &item["size"] {
            Value::Null => 16,
            value => value
                .as_u64()
                .and_then(|v| u16::try_from(v).ok())
                .filter(|v| (8..=128).contains(v))
                .ok_or(format!("the `size` of icon \"{name}\" is 8 to 128 pixels"))?,
        };
        icons.push(Icon {
            name: name.to_owned(),
            file,
            size,
        });
    }
    Ok(icons)
}

/// What the add-on takes part in, which Archicad asks before loading it.
#[derive(Debug, Default, PartialEq)]
pub struct Integration {
    pub property_visibility: bool,
    pub classification_visibility: bool,
    pub settings_dialogs: Vec<String>,
    pub settings_page: Option<SettingsPage>,
    pub info_box_page: Option<SettingsPage>,
    pub attribute_page: Option<SettingsPage>,
    pub project_data_handlers: bool,
    pub file_types: Vec<FileType>,
    pub publish_formats: Vec<PublishFormat>,
}

/// A format the add-on offers in the Publisher.
#[derive(Debug, PartialEq)]
pub struct PublishFormat {
    pub id: String,
    pub label: String,
    pub extension: String,
}

/// cpp/documentation.cpp of `archicad` has this many callbacks.
const MAX_PUBLISH_FORMATS: usize = 8;

fn publish_formats(config: &Value) -> Result<Vec<PublishFormat>> {
    let mut formats: Vec<PublishFormat> = Vec::new();
    for item in config["publish-formats"].as_array().into_iter().flatten() {
        let text = |key: &str| {
            item[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or(format!("every publish format needs an `{key}`"))
        };
        let format = PublishFormat {
            id: text("id")?,
            label: text("label")?,
            extension: text("extension")?,
        };
        if formats.iter().any(|other| other.id == format.id) {
            return Err(format!("two publish formats have the id \"{}\"", format.id));
        }
        formats.push(format);
    }
    if formats.len() > MAX_PUBLISH_FORMATS {
        return Err(format!("at most {MAX_PUBLISH_FORMATS} publish formats"));
    }
    Ok(formats)
}

/// Names of `methods`, in the order of their flag bits.
const FILE_METHODS: [&str; 7] = [
    "open",
    "merge",
    "open-library-part",
    "save",
    "save-3d",
    "save-fly-through",
    "import-drawing",
];

/// The tools cpp/integration.cpp of `archicad` knows.
const SETTINGS_TOOLS: [&str; 17] = [
    "wall",
    "column",
    "beam",
    "window",
    "door",
    "object",
    "lamp",
    "slab",
    "roof",
    "mesh",
    "zone",
    "curtain-wall",
    "shell",
    "skylight",
    "morph",
    "stair",
    "railing",
];

/// A page of fields added to tool settings dialogs, the Info Box or attribute settings dialogs.
#[derive(Debug, PartialEq)]
pub struct SettingsPage {
    pub title: String,
    /// One of the names in `icons`; empty for the Info Box.
    pub icon: String,
    /// The tools, or the attribute types of an attribute page.
    pub targets: Vec<String>,
    pub fields: Vec<PageField>,
}

#[derive(Debug, PartialEq)]
pub struct PageField {
    pub id: String,
    pub label: String,
    /// `text`, `checkbox` or `choice`.
    pub kind: String,
    pub options: Vec<String>,
}

/// The attribute types with custom pages, as cpp/integration.cpp of `archicad` names them.
const PAGE_ATTRIBUTES: [&str; 2] = ["surface", "building-material"];

/// Reads `settings-page`, `info-box-page` or `attribute-page`.
fn field_page(config: &Value, key: &str) -> Result<Option<SettingsPage>> {
    let page = &config[key];
    if page.is_null() {
        return Ok(None);
    }
    let text = |value: &Value, what: &str| {
        value
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or(format!("`{key}` needs {what}"))
    };
    let attributes = key == "attribute-page";
    let target_key = if attributes { "attributes" } else { "tools" };
    let mut targets = Vec::new();
    for target in page[target_key].as_array().into_iter().flatten() {
        let known = |name: &str| {
            if attributes {
                PAGE_ATTRIBUTES.contains(&name)
            } else {
                // Archicad has no custom pages for elements made of other elements.
                SETTINGS_TOOLS.contains(&name)
                    && !["curtain-wall", "stair", "railing"].contains(&name)
            }
        };
        match target.as_str() {
            Some(name) if known(name) => targets.push(name.to_owned()),
            _ => return Err(format!("`{key}` cannot be added to {target}")),
        }
    }
    if targets.is_empty() {
        return Err(format!("`{key}` needs `{target_key}`"));
    }
    let mut fields: Vec<PageField> = Vec::new();
    for item in page["fields"].as_array().into_iter().flatten() {
        let id = text(&item["id"], "an `id` on every field")?;
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if !id.chars().all(plain) || fields.iter().any(|other| other.id == id) {
            return Err(format!(
                "field ids are distinct words of letters, digits, `-` and `_`: \"{id}\""
            ));
        }
        let label = text(&item["label"], "a `label` on every field")?;
        let kind = text(&item["kind"], "a `kind` on every field")?;
        let mut options = Vec::new();
        for option in item["options"].as_array().into_iter().flatten() {
            let option = text(option, "text as `options`")?;
            if option.contains('|') {
                return Err(format!("options cannot contain `|`: \"{option}\""));
            }
            options.push(option);
        }
        match kind.as_str() {
            "text" | "checkbox" if options.is_empty() => {}
            "choice" if !options.is_empty() => {}
            _ => {
                return Err(format!(
                    "field \"{id}\": `kind` is `text`, `checkbox`, or `choice` with `options`"
                ));
            }
        }
        fields.push(PageField {
            id,
            label,
            kind,
            options,
        });
    }
    // The Info Box has room for two columns of two fields.
    let info_box = key == "info-box-page";
    let most = if info_box { 4 } else { 16 };
    if fields.is_empty() || fields.len() > most {
        return Err(format!("`{key}` needs between 1 and {most} `fields`"));
    }
    Ok(Some(SettingsPage {
        title: text(&page["title"], "a `title`")?,
        icon: if info_box {
            String::new()
        } else {
            text(&page["icon"], "an `icon`")?
        },
        targets,
        fields,
    }))
}

fn integration(config: &Value) -> Result<Integration> {
    let flag = |key: &str| match &config[key] {
        Value::Null => Ok(false),
        value => value
            .as_bool()
            .ok_or(format!("`{key}` is `true` or `false`")),
    };
    let mut settings_dialogs = Vec::new();
    for tool in config["settings-dialogs"].as_array().into_iter().flatten() {
        match tool.as_str() {
            Some(name) if SETTINGS_TOOLS.contains(&name) => settings_dialogs.push(name.to_owned()),
            _ => {
                return Err(format!(
                    "unknown tool {tool} in `settings-dialogs`; use one of: {}",
                    SETTINGS_TOOLS.join(", ")
                ));
            }
        }
    }
    let mut file_types: Vec<FileType> = Vec::new();
    for item in config["file-types"].as_array().into_iter().flatten() {
        let text = |key: &str| {
            item[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or(format!("every file type needs an `{key}`"))
        };
        let mut methods = 0;
        for method in item["methods"].as_array().into_iter().flatten() {
            let bit = FILE_METHODS
                .iter()
                .position(|name| method.as_str() == Some(name))
                .ok_or(format!(
                    "unknown file type method {method}; use one of: {}",
                    FILE_METHODS.join(", ")
                ))?;
            methods |= 1 << bit;
        }
        if methods == 0 {
            return Err("every file type needs `methods`, such as [\"save\"]".into());
        }
        let file_type = FileType {
            id: text("id")?,
            label: text("label")?,
            extension: text("extension")?,
            methods,
        };
        if file_types.iter().any(|other| other.id == file_type.id) {
            return Err(format!("two file types have the id \"{}\"", file_type.id));
        }
        file_types.push(file_type);
    }
    Ok(Integration {
        property_visibility: flag("property-visibility")?,
        classification_visibility: flag("classification-visibility")?,
        settings_dialogs,
        settings_page: field_page(config, "settings-page")?,
        info_box_page: field_page(config, "info-box-page")?,
        attribute_page: field_page(config, "attribute-page")?,
        project_data_handlers: flag("project-data-handlers")?,
        file_types,
        publish_formats: publish_formats(config)?,
    })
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
    pub integration: Integration,
    pub icons: Vec<Icon>,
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

        let manifest: PathBuf = text(&package["manifest_path"])
            .ok_or("no manifest path")?
            .into();
        let mut icons = icons(config)?;
        for icon in &mut icons {
            // An absolute path stays as it is.
            icon.file = manifest.with_file_name("").join(&icon.file);
        }

        Ok(Project {
            manifest,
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
            integration: integration(config)?,
            icons,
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
    fn integration_is_read() {
        let config = serde_json::json!({
            "property-visibility": true,
            "settings-dialogs": ["wall"],
            "file-types": [
                { "id": "a", "label": "A", "extension": "a", "methods": ["open", "save"] },
            ],
        });
        let found = integration(&config).unwrap();
        assert!(found.property_visibility && !found.classification_visibility);
        assert_eq!(found.file_types[0].methods, 0x9);
        assert!(integration(&serde_json::json!({ "settings-dialogs": ["sofa"] })).is_err());
    }

    #[test]
    fn settings_page_is_read() {
        let page = |tool: &str, kind: &str| {
            serde_json::json!({ "settings-page": {
                "title": "Notes", "icon": "note", "tools": [tool],
                "fields": [{ "id": "a", "label": "A", "kind": kind }],
            }})
        };
        let read = |config: Value| field_page(&config, "settings-page");
        let found = read(page("wall", "text")).unwrap().unwrap();
        assert_eq!(found.fields[0].kind, "text");
        assert!(read(page("stair", "text")).is_err());
        assert!(read(page("wall", "choice")).is_err());
    }

    #[test]
    fn info_box_and_attribute_pages_are_read() {
        let field = |id: &str| serde_json::json!({ "id": id, "label": "A", "kind": "text" });
        let config = serde_json::json!({
            "info-box-page": { "title": "Notes", "tools": ["wall"], "fields": [field("a")] },
            "attribute-page": {
                "title": "Notes", "icon": "note", "attributes": ["surface"], "fields": [field("a")],
            },
        });
        let found = integration(&config).unwrap();
        assert_eq!(found.info_box_page.unwrap().icon, "");
        assert_eq!(found.attribute_page.unwrap().targets, ["surface"]);
        let many: Vec<Value> = ["a", "b", "c", "d", "e"].map(field).into();
        let config = serde_json::json!({
            "info-box-page": { "title": "Notes", "tools": ["wall"], "fields": many },
        });
        assert!(integration(&config).is_err());
        let config = serde_json::json!({
            "attribute-page": {
                "title": "Notes", "icon": "note", "attributes": ["layer"], "fields": [field("a")],
            },
        });
        assert!(integration(&config).is_err());
    }

    #[test]
    fn icons_are_read() {
        let config = serde_json::json!({ "icons": [{ "name": "a", "file": "i/a.svg" }] });
        assert_eq!(
            icons(&config).unwrap(),
            [Icon {
                name: "a".into(),
                file: "i/a.svg".into(),
                size: 16
            }]
        );
        let png = serde_json::json!({ "icons": [{ "name": "a", "file": "a.png" }] });
        assert!(icons(&png).is_err());
    }

    #[test]
    fn exactly_one_version_feature() {
        assert_eq!(archicad_version(["v28"].into_iter()), Ok(28));
        assert!(archicad_version([].into_iter()).is_err());
        assert!(archicad_version(["v28", "v30"].into_iter()).is_err());
    }
}

//! The add-on's resources: name, identifier and menu, compiled with Graphisoft's ResConv.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::project::{Integration, Project};
use crate::{Result, output, run};

/// Enable flags for a menu item, as in Graphisoft's add-on template.
const MENU_FLAGS: &str = "^ES^EE^EI^ED^ET";

/// Archicad reads a custom menu as: menu bar title, submenu title, then the items. Leaving out
/// either title turns the first item into one and shifts every item by one.
fn menu_strings<'a>(title: &str, name: &str, labels: impl Iterator<Item = &'a str>) -> Vec<String> {
    [title.to_owned(), name.to_owned()]
        .into_iter()
        .chain(labels.map(|label| format!("{label}{MENU_FLAGS}")))
        .collect()
}

fn grc_string(s: &str) -> Result<String> {
    if s.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
        return Err(format!(
            "names and labels cannot contain quotes, backslashes or newlines: {s:?}"
        ));
    }
    Ok(format!("\"{s}\""))
}

fn grc(project: &Project) -> Result<String> {
    let mut out = format!(
        "'MDID' 32500 \"Add-On Identifier\" {{\n  {}\n  {}\n}}\n\n'STR#' 32000 \"Name and description\" {{\n  {}\n  {}\n}}\n",
        project.developer_id,
        project.local_id,
        grc_string(&project.name)?,
        grc_string(&project.description)?,
    );
    if !project.menu.is_empty() {
        out.push_str("\n'STR#' 32500 \"Menu\" {\n");
        let labels = project.menu.iter().map(|item| item.label.as_str());
        for string in menu_strings(&project.menu_title, &project.name, labels) {
            out.push_str(&format!("  {}\n", grc_string(&string)?));
        }
        out.push_str("}\n");
    }
    out.push_str("\n'STR#' 32510 \"Integration\" {\n");
    for string in integration_strings(&project.integration) {
        out.push_str(&format!("  {}\n", grc_string(&string)?));
    }
    out.push_str("}\n");
    Ok(out)
}

/// The layout cpp/integration.cpp of `archicad` reads: visibility flags, settings tools, the number
/// of file types, then the id, label, extension and dialogs of each.
fn integration_strings(integration: &Integration) -> Vec<String> {
    let visibility = u8::from(integration.property_visibility)
        | u8::from(integration.classification_visibility) << 1;
    let tools = integration.settings_dialogs.join(" ");
    let mut strings = vec![
        visibility.to_string(),
        // ResConv need not cope with an empty string.
        if tools.is_empty() { "-".into() } else { tools },
        integration.file_types.len().to_string(),
    ];
    for file_type in &integration.file_types {
        strings.extend([
            file_type.id.clone(),
            file_type.label.clone(),
            file_type.extension.clone(),
            file_type.methods.to_string(),
        ]);
    }
    strings
}

/// ResConv writes numbers as `0L + 1`, which llvm-rc cannot parse.
fn fold_sums(rc: &str) -> String {
    rc.lines()
        .map(|line| {
            let trimmed = line.trim();
            let (body, comma) = match trimmed.strip_suffix(',') {
                Some(body) => (body, ","),
                None => (trimmed, ""),
            };
            let sum = body
                .split_once("L + ")
                .and_then(|(a, b)| a.parse::<u64>().ok()?.checked_add(b.parse().ok()?));
            match sum {
                Some(sum) => format!("\t{sum}L{comma}"),
                None => line.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn version_info(project: &Project) -> Result<String> {
    let mut parts = [0u16; 4];
    for (slot, part) in parts.iter_mut().zip(project.version.split(['.', '-', '+'])) {
        *slot = part.parse().unwrap_or(0);
    }
    let [a, b, c, d] = parts;
    let name = grc_string(&project.name)?;
    let description = grc_string(&project.description)?;
    let version = &project.version;
    Ok(format!(
        r#"1 VERSIONINFO
FILEVERSION {a},{b},{c},{d}
PRODUCTVERSION {a},{b},{c},{d}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "ProductName", {name}
      VALUE "FileDescription", {description}
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    ))
}

fn available(program: &str) -> bool {
    Command::new(program).arg("/?").output().is_ok()
}

/// Preprocesses the GRC like the DevKit does, then lets ResConv convert it.
fn resconv(devkit: &Path, dir: &Path, project: &Project, windows: bool) -> Result<()> {
    fs::write(dir.join("addon.grc"), grc(project)?).map_err(|e| e.to_string())?;
    let mut preprocess;
    if windows {
        preprocess = Command::new(if available("clang-cl") {
            "clang-cl"
        } else {
            "cl"
        });
        preprocess.args(["/nologo", "/EP", "/utf-8", "/DWINDOWS", "/Tpaddon.grc"]);
    } else {
        preprocess = Command::new("clang");
        preprocess.args(["-x", "c++", "-E", "-P", "-Dmacintosh", "addon.grc"]);
    }
    let preprocessed = output(preprocess.current_dir(dir))?;
    fs::write(dir.join("addon.grc.i"), preprocessed).map_err(|e| e.to_string())?;

    let tool = devkit.join(if windows {
        "Tools/Win/ResConv.exe"
    } else {
        "Tools/OSX/ResConv"
    });
    let mut command = if windows && !cfg!(windows) {
        let wine = std::env::var("ARCHICAD_WINE").unwrap_or_else(|_| "wine".into());
        let mut command = Command::new(wine);
        command.arg(&tool).env("WINEDEBUG", "-all");
        command
    } else {
        Command::new(&tool)
    };
    let (platform, encoding, extension) = if windows {
        ("W", "1252", "rc2")
    } else {
        ("M", "utf16", "ro")
    };
    command
        .args([
            "-m", "r", "-T", platform, "-q", "utf8", encoding, "-w", "2", "-p", ".",
        ])
        .args(["-i", "addon.grc.i", "-o", &format!("addon.{extension}")])
        .current_dir(dir);
    run(&mut command).map_err(|e| {
        if windows && !cfg!(windows) {
            format!("{e}\nGraphisoft's resource compiler is a Windows program: install Wine or set ARCHICAD_WINE")
        } else {
            e
        }
    })
}

/// Produces the `.res` file linked into a Windows add-on.
pub fn windows(devkit: &Path, dir: &Path, project: &Project) -> Result<PathBuf> {
    resconv(devkit, dir, project, true)?;
    let rc = fs::read_to_string(dir.join("addon.rc2")).map_err(|e| e.to_string())?;
    let combined = format!("{}\n{}", fold_sums(&rc), version_info(project)?);
    fs::write(dir.join("addon.rc"), combined).map_err(|e| e.to_string())?;
    let compiler = if cfg!(windows) && available("rc") {
        "rc"
    } else {
        "llvm-rc"
    };
    run(Command::new(compiler)
        .args(["/fo", "addon.res", "addon.rc"])
        .current_dir(dir))?;
    Ok(dir.join("addon.res"))
}

/// Fills `Contents/Resources` of a macOS bundle.
pub fn macos(devkit: &Path, dir: &Path, project: &Project, resources: &Path) -> Result<()> {
    resconv(devkit, dir, project, false)?;
    let localized = resources.join("English.lproj");
    fs::create_dir_all(&localized).map_err(|e| e.to_string())?;
    let mut strings = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        let target = match path.extension().and_then(|e| e.to_str()) {
            Some("rsrd") => localized.join(entry.file_name()),
            Some("tif") => resources.join(entry.file_name()),
            Some("strings") => {
                strings.extend(fs::read(&path).map_err(|e| e.to_string())?);
                continue;
            }
            _ => continue,
        };
        fs::copy(&path, target).map_err(|e| e.to_string())?;
    }
    fs::write(localized.join("Localizable.strings"), strings).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_has_both_titles_before_the_items() {
        let strings = menu_strings("Extensions", "My Add-on", ["One", "Two"].into_iter());
        assert_eq!(strings[..2], ["Extensions", "My Add-on"]);
        assert!(strings[2].starts_with("One^"));
        assert_eq!(strings.len(), 4);
    }

    #[test]
    fn sums_are_folded() {
        assert_eq!(
            fold_sums("32500 MDID\n\t0L + 1,\n\t0L + 25"),
            "32500 MDID\n\t1L,\n\t25L"
        );
        assert_eq!(fold_sums("\t\"a + b\","), "\t\"a + b\",");
    }

    #[test]
    fn quotes_are_rejected() {
        assert!(grc_string("a \"b\"").is_err());
        assert_eq!(grc_string("ok").unwrap(), "\"ok\"");
    }
}

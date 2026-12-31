//! The add-on's resources: name, identifier and menu, compiled with Graphisoft's ResConv.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::project::{Icon, Integration, Project, SettingsPage};
use crate::{Result, output, run};

/// The `'GICN'` resource of the first icon, as cpp/dialogs.cpp of `archicad` expects.
const FIRST_ICON: usize = 32600;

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
    out.push_str("\n'STR#' 32511 \"Publish formats\" {\n");
    for string in publish_strings(project) {
        out.push_str(&format!("  {}\n", grc_string(&string)?));
    }
    out.push_str("}\n");
    out.push_str(&icon_resources(&project.icons)?);
    let integration = &project.integration;
    for (page, id) in [
        (&integration.settings_page, SETTINGS_PAGE),
        (&integration.info_box_page, INFO_BOX_PAGE),
        (&integration.attribute_page, ATTRIBUTE_PAGE),
    ] {
        if let Some(page) = page {
            out.push_str(&page_resources(page, id, &project.icons)?);
        }
    }
    Ok(out)
}

/// The layout cpp/documentation.cpp of `archicad` reads: the number of formats, then the id,
/// label, extension and MIME type of each. The MIME type has to differ between add-ons.
fn publish_strings(project: &Project) -> Vec<String> {
    let formats = &project.integration.publish_formats;
    let mut strings = vec![formats.len().to_string()];
    for format in formats {
        strings.extend([
            format.id.clone(),
            format.label.clone(),
            format.extension.clone(),
            format!(
                "application/x-archicad-{}-{}-{}",
                project.developer_id, project.local_id, format.id
            ),
        ]);
    }
    strings
}

/// The icon names, which `archicad` looks up, and the icons in the same order.
fn icon_resources(icons: &[Icon]) -> Result<String> {
    if icons.is_empty() {
        return Ok(String::new());
    }
    let mut out = String::from("\n'STR#' 32520 \"Icons\" {\n");
    for icon in icons {
        out.push_str(&format!("  {}\n", grc_string(&icon.name)?));
    }
    out.push_str("}\n");
    for (index, icon) in icons.iter().enumerate() {
        out.push_str(&format!(
            "\n'GICN' {} {} {{\n  \"icon{index}\"\n}}\n",
            FIRST_ICON + index,
            grc_string(&icon.name)?,
        ));
    }
    Ok(out)
}

/// The resource ids cpp/integration.cpp of `archicad` expects; each page's title strings have the
/// next one.
const SETTINGS_PAGE: u16 = 32530;
const INFO_BOX_PAGE: u16 = 32532;
const ATTRIBUTE_PAGE: u16 = 32534;

/// The tab page and strings of one page of fields.
fn page_resources(page: &SettingsPage, id: u16, icons: &[Icon]) -> Result<String> {
    // The Info Box page has no icon.
    let icon = if id == INFO_BOX_PAGE {
        0
    } else {
        FIRST_ICON
            + icons
                .iter()
                .position(|icon| icon.name == page.icon)
                .ok_or(format!(
                    "the `icon` of a page must be one of `icons`: \"{}\"",
                    page.icon
                ))?
    };
    let mut strings = vec![
        page.targets.join(" "),
        icon.to_string(),
        page.fields.len().to_string(),
    ];
    for field in &page.fields {
        let options = field.options.join("|");
        strings.extend([
            field.id.clone(),
            field.kind.clone(),
            if options.is_empty() {
                "-".into()
            } else {
                options
            },
        ]);
    }
    let mut out = format!("\n'STR#' {id} \"Page fields\" {{\n");
    for string in strings {
        out.push_str(&format!("  {}\n", grc_string(&string)?));
    }
    let title = grc_string(&page.title)?;
    out.push_str(&format!(
        "}}\n\n'STR#' {} \"Page title\" {{\n  {title}\n}}\n",
        id + 1
    ));
    // The Info Box is low: two rows of small controls, in columns.
    let info_box = id == INFO_BOX_PAGE;
    let (width, height) = if info_box {
        (170 * page.fields.len().div_ceil(2), 38)
    } else {
        (444, 16 + 28 * page.fields.len())
    };
    out.push_str(&format!(
        "\n'GDLG' {id} TabPage 0 0 {width} {height} {title} {{\n"
    ));
    for (index, field) in page.fields.iter().enumerate() {
        let (label, control, font) = if info_box {
            let (left, top) = (170 * (index / 2), 19 * (index % 2));
            (
                format!("{left} {top} 60 16"),
                format!("{} {top} 100 16", left + 62),
                "ExtraSmall",
            )
        } else {
            let top = 8 + 28 * index;
            (
                format!("0 {} 140 16", top + 3),
                format!("150 {top} 280 22"),
                "LargePlain",
            )
        };
        out.push_str(&format!(
            "  LeftText {label} {font} vCenter {}\n",
            grc_string(&field.label)?
        ));
        out.push_str(&match field.kind.as_str() {
            "checkbox" => format!("  CheckBox {control} {font} \"\"\n"),
            "choice" => format!("  PopupControl {control} 10 4\n"),
            _ => format!("  TextEdit {control} {font} 255\n"),
        });
    }
    out.push_str("}\n");
    Ok(out)
}

/// ResConv finds the image of `"icon0"` by the size in its file name.
fn copy_icons(dir: &Path, icons: &[Icon]) -> Result<()> {
    for (index, icon) in icons.iter().enumerate() {
        let size = icon.size;
        let target = dir.join(format!("icon{index}_{size}x{size}.svg"));
        fs::copy(&icon.file, target).map_err(|e| format!("{}: {e}", icon.file.display()))?;
    }
    Ok(())
}

/// ResConv names each size of an icon `I<id>&<dpi>`, which llvm-rc cannot parse. Writes them as
/// `I<id>_<dpi>` and returns the real names, for [`restore_icon_names`].
fn hide_icon_names(rc: &str) -> (String, Vec<String>) {
    let mut names = Vec::new();
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let lines: Vec<String> = rc
        .lines()
        .map(|line| {
            let mut words = line.split_whitespace();
            let (Some(name), Some("ICON")) = (words.next(), words.next()) else {
                return line.to_owned();
            };
            match name.strip_prefix('I').and_then(|n| n.split_once('&')) {
                Some((id, dpi)) if number(id) && number(dpi) => {
                    names.push(name.to_owned());
                    line.replacen('&', "_", 1)
                }
                _ => line.to_owned(),
            }
        })
        .collect();
    (lines.join("\n"), names)
}

/// Renames the resources in the compiled `.res` file. The names keep their length.
fn restore_icon_names(res: &mut [u8], names: &[String]) {
    // Resource names are NUL terminated UTF-16.
    let wide = |s: &str| -> Vec<u8> {
        s.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    for name in names {
        let (hidden, real) = (wide(&name.replace('&', "_")), wide(name));
        let mut start = 0;
        while start + hidden.len() <= res.len() {
            let end = start + hidden.len();
            if res[start..end] == hidden[..] {
                res[start..end].copy_from_slice(&real);
                start = end;
            } else {
                start += 1;
            }
        }
    }
}

/// The layout cpp/integration.cpp of `archicad` reads: visibility flags, settings tools, the number
/// of file types, then the id, label, extension and dialogs of each.
fn integration_strings(integration: &Integration) -> Vec<String> {
    // The flags item: the visibility handlers, and the project data handlers.
    let visibility = u8::from(integration.property_visibility)
        | u8::from(integration.classification_visibility) << 1
        | u8::from(integration.project_data_handlers) << 2;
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

/// ResConv leaves the flags of a dialog page as `DG_A | DG_B`, which llvm-rc cannot parse in a
/// raw resource. Replaces them with their value, taken from the `#define`s of `header`.
fn fold_flags(rc: &str, header: &str) -> String {
    let defines: HashMap<&str, &str> = header
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("#define")?;
            let rest = rest.split("//").next()?.trim();
            let (name, value) = rest.split_once(char::is_whitespace)?;
            Some((name, value.trim()))
        })
        .collect();
    rc.lines()
        .map(|line| {
            if !line.contains('|') {
                return line.to_owned();
            }
            line.split(',')
                .map(|token| match flags_value(token, &defines, 0) {
                    Some(value) if token.contains('|') => format!(" {value}"),
                    _ => token.to_owned(),
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The value of numbers and defined names joined with `|`.
fn flags_value(expression: &str, defines: &HashMap<&str, &str>, depth: u32) -> Option<u32> {
    expression.split('|').try_fold(0, |all, part| {
        let part = part.trim().trim_matches(['(', ')']).trim();
        let number = match part.strip_prefix("0x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => part.parse().ok(),
        };
        let value = match number {
            Some(number) => number,
            None if depth < 8 => flags_value(defines.get(part)?, defines, depth + 1)?,
            None => return None,
        };
        Some(all | value)
    })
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
    copy_icons(dir, &project.icons)?;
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
    let mut rc = fold_sums(&rc);
    if rc.contains('|') {
        let header = devkit.join("Modules/DGLib/DGDefs.h");
        // The header holds bytes that are not UTF-8.
        let header = fs::read(&header).map_err(|e| format!("{}: {e}", header.display()))?;
        rc = fold_flags(&rc, &String::from_utf8_lossy(&header));
    }
    let (rc, icon_names) = hide_icon_names(&rc);
    let combined = format!("{rc}\n{}", version_info(project)?);
    fs::write(dir.join("addon.rc"), combined).map_err(|e| e.to_string())?;
    let compiler = if cfg!(windows) && available("rc") {
        "rc"
    } else {
        "llvm-rc"
    };
    // A dialog page from ResConv includes the DevKit's `DGDefs.h`.
    run(Command::new(compiler)
        .arg("/I")
        .arg(devkit.join("Modules/DGLib"))
        .args(["/fo", "addon.res", "addon.rc"])
        .current_dir(dir))?;
    let res = dir.join("addon.res");
    if !icon_names.is_empty() {
        let mut bytes = fs::read(&res).map_err(|e| e.to_string())?;
        restore_icon_names(&mut bytes, &icon_names);
        fs::write(&res, bytes).map_err(|e| e.to_string())?;
    }
    Ok(res)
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
    fn flags_are_folded() {
        let header = "#define\tDG_A\t\t0x0400\t// note\n#define DG_B 1\n#define DG_C (DG_B | 2)\n";
        assert_eq!(
            fold_flags("\t1, DG_A | DG_C,   0, \"a|b\",", header),
            "\t1, 1027,   0, \"a|b\","
        );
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
    fn icon_names_survive_llvm_rc() {
        let (rc, names) = hide_icon_names("I32600&96\tICON \"icon0&96.ico\"");
        assert_eq!(rc, "I32600_96\tICON \"icon0&96.ico\"");
        assert_eq!(names, ["I32600&96"]);
        let wide = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        let mut res = wide("xI32600_96\0y");
        restore_icon_names(&mut res, &names);
        assert_eq!(res, wide("xI32600&96\0y"));
    }

    #[test]
    fn quotes_are_rejected() {
        assert!(grc_string("a \"b\"").is_err());
        assert_eq!(grc_string("ok").unwrap(), "\"ok\"");
    }
}

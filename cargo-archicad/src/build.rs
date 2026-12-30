//! Builds the add-on: resources, then Rust and C++, then the Archicad file layout.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::project::Project;
use crate::{Options, Result, devkit, resources, run};

#[derive(Clone, Copy, PartialEq)]
pub enum Platform {
    Windows,
    MacOs,
}

const WINDOWS_TARGET: &str = "x86_64-pc-windows-msvc";
const MAC_TARGETS: [(&str, &str); 2] = [
    ("aarch64-apple-darwin", "arm64"),
    ("x86_64-apple-darwin", "x86_64"),
];

/// `cargo <subcommand>` for a target, with what the `archicad` build script needs.
fn cargo(subcommand: &str, target: &str, project: &Project, support: &Path) -> Command {
    let mut command = Command::new("cargo");
    // Off Windows, cargo-xwin supplies the Microsoft compiler settings and SDK.
    if target == WINDOWS_TARGET && !cfg!(windows) {
        command.arg("xwin");
    }
    let ids: Vec<&str> = project.menu.iter().map(|m| m.id.as_str()).collect();
    command
        .arg(subcommand)
        .args(["--target", target, "--manifest-path"])
        .arg(&project.manifest)
        .env("ARCHICAD_DEVKIT", support)
        .env("ARCHICAD_MENU_IDS", ids.join("\n"));
    command
}

fn profile(options: &Options) -> (&'static str, &'static [&'static str]) {
    if options.debug {
        ("debug", &[])
    } else {
        ("release", &["--release"])
    }
}

fn work_dir(project: &Project, platform: &str) -> Result<PathBuf> {
    let dir = project
        .target_dir
        .join("archicad")
        .join(project.archicad.to_string())
        .join(platform);
    // Stale resource files would be picked up again. Other add-ons of the same
    // workspace put their output here too, so only this one's files are removed.
    let work = dir.join(format!("{}-build", project.lib));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("resources")).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn check(options: &Options) -> Result<()> {
    let project = Project::load(options.manifest.as_deref())?;
    let support = devkit::locate(options.devkit.as_deref(), &project.devkit_win)?;
    run(&mut cargo("check", WINDOWS_TARGET, &project, &support))
}

/// Writes the documentation of this build's `archicad`, generated API included.
pub fn doc(options: &Options) -> Result<PathBuf> {
    let project = Project::load(options.manifest.as_deref())?;
    let support = devkit::locate(options.devkit.as_deref(), &project.devkit_win)?;
    let mut command = cargo("doc", WINDOWS_TARGET, &project, &support);
    run(command.args(["--no-deps", "-p", "archicad"]))?;
    Ok(project
        .target_dir
        .join(WINDOWS_TARGET)
        .join("doc/archicad/index.html"))
}

pub fn build(platform: Platform, options: &Options) -> Result<PathBuf> {
    if platform == Platform::MacOs && !cfg!(target_os = "macos") {
        return Err(
            "macOS add-ons can only be built on macOS: Apple's SDK and linker are needed".into(),
        );
    }
    let project = Project::load(options.manifest.as_deref())?;
    match platform {
        Platform::Windows => windows(&project, options),
        Platform::MacOs => macos(&project, options),
    }
}

fn windows(project: &Project, options: &Options) -> Result<PathBuf> {
    let support = devkit::locate(options.devkit.as_deref(), &project.devkit_win)?;
    let dir = work_dir(project, "win")?;
    let work = dir.join(format!("{}-build", project.lib));
    let res = resources::windows(&support, &work.join("resources"), project)?;

    let (profile, flags) = profile(options);
    let mut command = cargo("rustc", WINDOWS_TARGET, project, &support);
    command
        .args(flags)
        .args(["--lib", "--crate-type", "cdylib", "--", "-C"])
        .arg(format!("link-arg={}", res.display()))
        // The two functions Archicad looks up by ordinal. Graphisoft's library defines them.
        .args(["-C", "link-arg=/export:GetExportedFuncAddrs,@1"])
        .args(["-C", "link-arg=/export:SetImportedFuncAddrs,@2"]);
    run(&mut command)?;

    let built = project
        .target_dir
        .join(WINDOWS_TARGET)
        .join(profile)
        .join(format!("{}.dll", project.lib));
    let apx = dir.join(format!("{}.apx", project.name));
    fs::copy(&built, &apx).map_err(|e| format!("{}: {e}", built.display()))?;
    Ok(apx)
}

fn macos(project: &Project, options: &Options) -> Result<PathBuf> {
    let support = devkit::locate(options.devkit.as_deref(), &project.devkit_mac)?;
    let dir = work_dir(project, "macos")?;
    let bundle = dir.join(format!("{}.bundle", project.name));
    let _ = fs::remove_dir_all(&bundle);
    let work = dir.join(format!("{}-build", project.lib));
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS")).map_err(|e| e.to_string())?;
    resources::macos(
        &support,
        &work.join("resources"),
        project,
        &contents.join("Resources"),
    )?;

    let frameworks = support.join("Frameworks");
    let (profile, flags) = profile(options);
    let mut link = Command::new("clang++");
    link.args(["-bundle", "-fvisibility=hidden"]);
    let mut slices = Vec::new();
    for (target, arch) in MAC_TARGETS {
        let mut command = cargo("rustc", target, project, &support);
        command
            .args(flags)
            .args(["--lib", "--crate-type", "staticlib"]);
        run(&mut command)?;

        let archive = project
            .target_dir
            .join(target)
            .join(profile)
            .join(format!("lib{}.a", project.lib));
        let slice = work.join(format!("{arch}.bin"));
        let mut link = Command::new("clang++");
        link.args(["-arch", arch, "-bundle", "-o"])
            .arg(&slice)
            // The entry points are only referenced by Archicad, so keep every object.
            .arg("-Wl,-force_load")
            .arg(format!("-Wl,{}", archive.display()))
            .arg(support.join("Lib/libACAP_STAT.a"))
            .arg("-F")
            .arg(&frameworks);
        for entry in fs::read_dir(&frameworks)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let path = entry.path();
            match path.extension().and_then(|e| e.to_str()) {
                Some("framework") => {
                    link.arg("-framework")
                        .arg(path.file_stem().unwrap_or_default());
                }
                Some("dylib") => {
                    link.arg(&path);
                }
                _ => {}
            }
        }
        link.args(["-framework", "Cocoa", "-liconv"]);
        run(&mut link)?;
        slices.push(slice);
    }
    let executable = contents.join("MacOS").join(&project.name);
    run(Command::new("lipo")
        .arg("-create")
        .args(&slices)
        .arg("-output")
        .arg(&executable))?;

    fs::write(contents.join("Info.plist"), info_plist(project)).map_err(|e| e.to_string())?;
    let package_info = support.join("Inc/PkgInfo");
    if package_info.is_file() {
        fs::copy(package_info, contents.join("PkgInfo")).map_err(|e| e.to_string())?;
    }
    // Apple Silicon refuses unsigned code; an ad-hoc signature is enough for development.
    run(Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&bundle))?;
    Ok(bundle)
}

fn info_plist(project: &Project) -> String {
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let name = escape(&project.name);
    let description = escape(&project.description);
    let version = escape(&project.version);
    let identifier: String = project
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundlePackageType</key><string>.APX</string>
  <key>CFBundleIdentifier</key><string>rs.archicad.{identifier}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleExecutable</key><string>{name}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleDevelopmentRegion</key><string>English</string>
  <key>GSAddOnDescription</key><string>{description}</string>
</dict>
</plist>
"#
    )
}

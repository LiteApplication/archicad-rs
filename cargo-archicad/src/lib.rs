//! The `cargo archicad` command.
mod build;
mod devkit;
mod new;
mod project;
mod resources;

use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};

pub use build::Platform;

pub(crate) type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
pub(crate) struct Options {
    pub manifest: Option<PathBuf>,
    pub devkit: Option<PathBuf>,
    pub debug: bool,
}

const OPTIONS: &str = "  --manifest-path <Cargo.toml>  the add-on to build
  --devkit <dir>                use this DevKit instead of downloading the pinned one
  --debug                       build without optimizations";

pub(crate) fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .map_err(|e| format!("cannot run {:?}: {e}", command.get_program()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{:?} failed ({status})", command.get_program()))
    }
}

pub(crate) fn output(command: &mut Command) -> Result<Vec<u8>> {
    let output = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run {:?}: {e}", command.get_program()))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "{:?} failed ({})",
            command.get_program(),
            output.status
        ))
    }
}

fn options(args: &[String]) -> Result<Options> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .map(PathBuf::from)
                .ok_or(format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--manifest-path" => options.manifest = Some(value()?),
            "--devkit" => options.devkit = Some(value()?),
            "--debug" => options.debug = true,
            other => return Err(format!("unknown option {other}\n{OPTIONS}")),
        }
    }
    Ok(options)
}

/// Cargo passes the subcommand name as the first argument.
fn arguments() -> Vec<String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "archicad") {
        args.remove(0);
    }
    args
}

fn report(result: Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `cargo archicad build`: for the host's platform unless told otherwise (Windows on Linux).
fn extension(args: &[String]) -> Result<()> {
    let mut platform = if cfg!(target_os = "macos") {
        Platform::MacOs
    } else {
        Platform::Windows
    };
    let mut rest = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg != "--platform" {
            rest.push(arg.clone());
            continue;
        }
        platform = match args.next().map(String::as_str) {
            Some("windows") => Platform::Windows,
            Some("macos") => Platform::MacOs,
            _ => return Err("--platform is either windows or macos".into()),
        };
    }
    let product = build::build(platform, &options(&rest)?)?;
    println!("Add-on written to {}", product.display());
    Ok(())
}

const NEW_OPTIONS: &str = "[--archicad <version>] [--library <archicad crate folder>]";

/// `cargo archicad new`.
fn create(args: &[String]) -> Result<()> {
    let usage = || format!("usage: cargo archicad new <path> {NEW_OPTIONS}");
    let (path, options) = args.split_first().ok_or_else(usage)?;
    // The newest Archicad unless told otherwise.
    let (mut archicad, mut library) = (30, None);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        let value = options.next().ok_or_else(usage)?;
        match option.as_str() {
            "--archicad" => archicad = value.parse().map_err(|_| usage())?,
            "--library" => library = Some(value.as_str()),
            _ => return Err(usage()),
        }
    }
    new::create(path, archicad, library)
}

pub fn archicad() -> ExitCode {
    let args = arguments();
    report(match args.split_first() {
        Some((command, rest)) if command == "new" => create(rest),
        Some((command, rest)) if command == "build" => extension(rest),
        Some((command, rest)) if command == "check" => options(rest).and_then(|o| build::check(&o)),
        Some((command, rest)) if command == "doc" => options(rest).and_then(|o| {
            let index = build::doc(&o)?;
            println!("Documentation written to {}", index.display());
            Ok(())
        }),
        _ => Err(format!(
            "usage: cargo archicad new <path> {NEW_OPTIONS}\n       cargo archicad build [--platform windows|macos] [options]\n       cargo archicad check|doc [options]\n{OPTIONS}"
        )),
    })
}

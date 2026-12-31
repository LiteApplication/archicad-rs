//! Test requests made by writing files, and their results. See the README.
//!
//! A request is `requests/<name>.req`; its results go to `results/<name>/`, where the file
//! `done` is written last.

use std::fs;
use std::path::{Path, PathBuf};

use crate::harness::{Tester, append, folder, saved_areas};
use crate::snapshot;

/// The tests an add-on has.
pub type Suite = fn(&mut Tester);

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Has the request handled by the rebuilt add-on.
    Reload,
    List,
    /// Runs the tests whose name contains this; empty for all.
    Run(String),
    /// Images of what the tests whose name contains `filter` built; all in one if empty.
    Capture {
        plan: bool,
        three_d: bool,
        filter: String,
    },
}

/// One command per line; empty lines and those starting with `#` are ignored.
pub fn parse(text: &str) -> Result<Vec<Command>, String> {
    let mut commands = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        commands.push(match word {
            "reload" => Command::Reload,
            "list" => Command::List,
            "run" => Command::Run(rest.into()),
            "capture" => {
                let (first, others) = rest.split_once(' ').unwrap_or((rest, ""));
                let (plan, three_d, filter) = match first {
                    "plan" => (true, false, others.trim()),
                    "3d" => (false, true, others.trim()),
                    _ => (true, true, rest),
                };
                Command::Capture {
                    plan,
                    three_d,
                    filter: filter.into(),
                }
            }
            _ => return Err(format!("unknown command: {line}")),
        });
    }
    Ok(commands)
}

pub fn requests() -> PathBuf {
    folder().join("requests")
}

/// The request files with this extension, in name order.
pub fn pending(extension: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(requests())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .collect();
    found.sort();
    found
}

/// Renames a request so that it is not picked up again, also if running it crashes.
fn claim(path: &Path, extension: &str) -> Option<PathBuf> {
    let claimed = path.with_extension(extension);
    fs::rename(path, &claimed).ok().map(|()| claimed)
}

fn results(request: &Path) -> PathBuf {
    let name = request.file_stem().unwrap_or_default();
    folder().join("results").join(name)
}

/// Writes the marker a waiting script looks for, in one step.
fn done(out: &Path, text: &str) {
    let part = out.join("done.part");
    if fs::write(&part, text).is_ok() {
        let _ = fs::rename(&part, out.join("done"));
    }
}

/// Handles the new requests in the add-on that watches for them. Those that start with a
/// reload are passed on by `reload`, which has to run [`take_over`] in the other add-on.
pub fn dispatch(suite: Suite, build: &str, reload: impl FnOnce() -> archicad::Result<()>) {
    for path in pending("req") {
        let wants_reload = fs::read_to_string(&path)
            .ok()
            .and_then(|text| parse(&text).ok())
            .is_some_and(|commands| commands.contains(&Command::Reload));
        if wants_reload {
            claim(&path, "live");
        } else if let Some(claimed) = claim(&path, "running") {
            execute(&claimed, suite, build);
        }
    }
    if pending("live").is_empty() {
        return;
    }
    let outcome = reload();
    // Whatever is still there was not taken.
    for path in pending("live") {
        let out = results(&path);
        let _ = fs::remove_dir_all(&out);
        let _ = fs::create_dir_all(&out);
        let why = match &outcome {
            Ok(()) => "the live add-on left the request".to_string(),
            Err(error) => format!("calling the live add-on: {error}"),
        };
        append(&out.join("log.txt"), &format!("ERROR {why}"));
        done(&out, &format!("failed\n{why}\n"));
        let _ = fs::remove_file(path);
    }
}

/// Handles the requests passed on by [`dispatch`].
#[allow(dead_code)] // used by the live add-on, which compiles this file too
pub fn take_over(suite: Suite, build: &str) {
    for path in pending("live") {
        if let Some(claimed) = claim(&path, "running") {
            execute(&claimed, suite, build);
        }
    }
}

fn execute(request: &Path, suite: Suite, build: &str) {
    let out = results(request);
    let _ = fs::remove_dir_all(&out);
    if fs::create_dir_all(&out).is_err() {
        return;
    }
    let log = out.join("log.txt");
    append(&log, &format!("build {build}"));
    let commands = fs::read_to_string(request)
        .map_err(|e| e.to_string())
        .and_then(|text| parse(&text));
    let mut problems = Vec::new();
    let mut summary = Vec::new();
    match commands {
        Err(error) => problems.push(error),
        Ok(commands) => {
            for command in commands {
                match command {
                    Command::Reload => {}
                    Command::List => {
                        let mut t = Tester::listing();
                        suite(&mut t);
                        let names = t.names().join("\n");
                        append(&log, &names);
                        if let Err(error) = fs::write(out.join("tests.txt"), names + "\n") {
                            problems.push(format!("tests.txt: {error}"));
                        }
                    }
                    Command::Run(filter) => {
                        let mut t = Tester::new_run(&filter).log_to(log.clone());
                        suite(&mut t);
                        summary.push(t.summarise());
                        if t.failed() > 0 {
                            problems.push(format!("{} tests failed", t.failed()));
                        } else if t.passed() == 0 {
                            problems.push(format!("no test matches \"{filter}\""));
                        }
                    }
                    Command::Capture {
                        plan,
                        three_d,
                        filter,
                    } => capture(&out, &log, (plan, three_d), &filter, &mut problems),
                }
            }
        }
    }
    for problem in &problems {
        append(&log, &format!("ERROR {problem}"));
    }
    let status = if problems.is_empty() { "ok" } else { "failed" };
    done(
        &out,
        &format!("{status}\n{}\n", [summary, problems].concat().join("\n")),
    );
    let _ = fs::remove_file(request);
}

fn capture(
    out: &Path,
    log: &Path,
    (plan, three_d): (bool, bool),
    filter: &str,
    problems: &mut Vec<String>,
) {
    let wanted = filter.to_lowercase();
    let targets: Vec<_> = if wanted.is_empty() {
        vec![("everything".to_string(), None)]
    } else {
        saved_areas()
            .into_iter()
            .filter(|(name, _)| name.to_lowercase().contains(&wanted))
            .map(|(name, area)| (name, Some(area)))
            .collect()
    };
    if targets.is_empty() {
        problems.push(format!("no test matching \"{filter}\" has built anything"));
    }
    let mut images = Vec::new();
    if plan {
        for (name, area) in &targets {
            images.push((
                format!("{}-plan.png", slug(name)),
                *area,
                false,
                name.as_str(),
            ));
        }
    }
    // The 3D window always shows the whole model, so one image does for all tests.
    if three_d && !targets.is_empty() {
        images.push(("model-3d.png".to_string(), None, true, "the whole model"));
    }
    for (file, area, three_d, what) in images {
        match snapshot::save(area, three_d, &out.join(&file)) {
            Ok(()) => append(log, &format!("IMAGE {file}: {what}")),
            Err(error) => problems.push(format!("{file}: {error}")),
        }
    }
}

/// A test name as part of a file name.
fn slug(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_parsed() {
        let text = "# comment\nreload\n\nrun curtain wall\ncapture 3d stair\ncapture\nlist\n";
        let capture = |plan, three_d, filter: &str| Command::Capture {
            plan,
            three_d,
            filter: filter.into(),
        };
        assert_eq!(
            parse(text),
            Ok(vec![
                Command::Reload,
                Command::Run("curtain wall".into()),
                capture(false, true, "stair"),
                capture(true, true, ""),
                Command::List,
            ])
        );
        assert!(parse("jump").is_err());
    }

    #[test]
    fn names_become_file_names() {
        assert_eq!(slug("input: Esc gives None"), "input-esc-gives-none");
    }
}

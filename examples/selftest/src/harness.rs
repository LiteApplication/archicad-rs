//! Runs named checks and keeps their outcome. A failing check does not stop the others.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use archicad::{Result, alert, report};

/// Fails the current test unless the condition holds.
macro_rules! ensure {
    ($condition:expr $(,)?) => {
        ensure!($condition, "not true: {}", stringify!($condition))
    };
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(archicad::Error::Other(format!($($message)+).into()));
        }
    };
}
pub(crate) use ensure;

#[derive(Default)]
pub struct Tester {
    lines: Vec<String>,
    passed: usize,
    failed: usize,
    spots: usize,
    /// Where the spots of this run start.
    origin: (f64, f64),
    /// Only tests whose name contains this run; lower case.
    filter: String,
    /// Only the names are collected, nothing runs.
    listing: bool,
    /// Whether the last test was left out, and so are its remarks.
    skipped: bool,
    /// The spots taken since the last test, which are that of the next one.
    taken: Vec<(f64, f64)>,
    names: Vec<String>,
    areas: Vec<(String, Area)>,
    /// Instead of [`log_path`].
    log: Option<PathBuf>,
}

/// A rectangle of the plan: its minimum and maximum corner, in metres.
pub type Area = ((f64, f64), (f64, f64));

/// How far apart the runs are, so that one does not build on top of another: ten along X, then
/// the next row, starting over after a hundred. They stay near the origin of the project, as
/// Archicad no longer finds the room of an automatic zone some kilometres away from it.
const RUN_WIDTH: f64 = 240.0;
const RUN_HEIGHT: f64 = 400.0;

impl Tester {
    /// A tester on a part of the plan no earlier run has used, running the tests whose name
    /// contains `filter`.
    pub fn new_run(filter: &str) -> Self {
        Self {
            origin: run_origin(next_run()),
            filter: filter.to_lowercase(),
            ..Self::default()
        }
    }

    /// A tester that only collects the names of the tests.
    pub fn listing() -> Self {
        Self {
            listing: true,
            ..Self::default()
        }
    }

    /// Writes to this file instead of [`log_path`].
    pub fn log_to(mut self, path: PathBuf) -> Self {
        self.log = Some(path);
        self
    }

    /// Every test seen, whether it ran or not.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn passed(&self) -> usize {
        self.passed
    }

    pub fn failed(&self) -> usize {
        self.failed
    }

    fn append(&self, line: &str) {
        append(&self.log.clone().unwrap_or_else(log_path), line);
    }

    /// Runs one test. It opens its own `undoable!` steps for model changes.
    pub fn test(&mut self, name: &str, body: impl FnOnce() -> Result<()>) {
        self.names.push(name.to_string());
        let area = area_of(&std::mem::take(&mut self.taken));
        self.skipped = self.listing || !name.to_lowercase().contains(&self.filter);
        if self.skipped {
            return;
        }
        if let Some(area) = area {
            self.areas.push((name.to_string(), area));
            // Saved before the test, so that what a crashed one made can be looked at.
            save_areas(&self.areas);
        }
        // Written before the test, so a crash of Archicad shows which one did it.
        let _ = report!("selftest: {name} ...");
        self.append(&format!("RUN  {name}"));
        let outcome = catch_unwind(AssertUnwindSafe(body))
            .unwrap_or_else(|_| Err(archicad::Error::Other("panic".into())));
        let line = match outcome {
            Ok(()) => {
                self.passed += 1;
                format!("PASS {name}")
            }
            Err(error) => {
                self.failed += 1;
                format!("FAIL {name}: {error}")
            }
        };
        let _ = report!("selftest: {line}");
        self.append(&line);
        self.lines.push(line);
    }

    /// Records something only a person can judge, such as how an element looks.
    pub fn look(&mut self, what: &str) {
        if self.skipped || self.listing {
            return;
        }
        let line = format!("LOOK {what}");
        let _ = report!("selftest: {line}");
        self.append(&line);
        self.lines.push(line);
    }

    /// The origin of a fresh 20 m square of the plan, so tests do not overlap.
    pub fn spot(&mut self) -> (f64, f64) {
        let n = self.spots;
        self.spots += 1;
        let spot = (
            self.origin.0 + (n % 10) as f64 * 20.0,
            self.origin.1 + (n / 10) as f64 * 20.0,
        );
        self.taken.push(spot);
        spot
    }

    /// Writes the count of passes and failures to the log.
    pub fn summarise(&self) -> String {
        let summary = format!("{} passed, {} failed", self.passed, self.failed);
        self.append(&summary);
        summary
    }

    /// [`summarise`](Self::summarise)s and shows the result in a message box.
    pub fn finish(self) -> Result<()> {
        let summary = self.summarise();
        let failures: Vec<&str> = self
            .lines
            .iter()
            .filter(|line| line.starts_with("FAIL"))
            .take(15)
            .map(String::as_str)
            .collect();
        alert!(
            "Self test",
            "{summary}\n{}\nFull log: {}",
            failures.join("\n"),
            self.log.clone().unwrap_or_else(log_path).display()
        )
    }
}

pub fn log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("archicad-rs-selftest.log")
}

pub fn append(path: &Path, line: &str) {
    use std::io::Write;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{line}");
    }
}

/// The folder of the requests, the results and what carries over between runs.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("archicad-rs-selftest")
}

fn run_origin(run: u32) -> (f64, f64) {
    (
        f64::from(run % 10) * RUN_WIDTH,
        f64::from(run / 10 % 10) * RUN_HEIGHT,
    )
}

fn next_run() -> u32 {
    let path = folder().join("runs");
    let run = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0);
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(&path, (run + 1).to_string());
    run
}

/// What the 20 m squares at these spots cover, with a margin for what sticks out below and
/// left.
fn area_of(spots: &[(f64, f64)]) -> Option<Area> {
    spots
        .iter()
        .map(|&(x, y)| ((x - 4.0, y - 4.0), (x + 18.0, y + 18.0)))
        .reduce(|(a, b), (c, d)| ((a.0.min(c.0), a.1.min(c.1)), (b.0.max(d.0), b.1.max(d.1))))
}

/// Where each test last built, by name.
pub fn saved_areas() -> Vec<(String, Area)> {
    std::fs::read_to_string(folder().join("areas.txt"))
        .map(|text| parse_areas(&text))
        .unwrap_or_default()
}

fn parse_areas(text: &str) -> Vec<(String, Area)> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let name = parts.next()?.to_string();
            let mut number = || -> Option<f64> { parts.next()?.parse().ok() };
            Some((name, ((number()?, number()?), (number()?, number()?))))
        })
        .collect()
}

fn format_areas(areas: &[(String, Area)]) -> String {
    areas
        .iter()
        .map(|(name, ((a, b), (c, d)))| format!("{name}\t{a}\t{b}\t{c}\t{d}\n"))
        .collect()
}

/// Updates the saved areas of these tests and keeps those of the others.
fn save_areas(new: &[(String, Area)]) {
    let mut all = saved_areas();
    all.retain(|(name, _)| new.iter().all(|(n, _)| n != name));
    all.extend_from_slice(new);
    let _ = std::fs::create_dir_all(folder());
    let _ = std::fs::write(folder().join("areas.txt"), format_areas(&all));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_round_trip() {
        let areas = vec![(
            "create wall, column".to_string(),
            area_of(&[(0.0, 0.0), (20.0, 0.0)]).unwrap(),
        )];
        assert_eq!(areas[0].1, ((-4.0, -4.0), (38.0, 18.0)));
        assert_eq!(parse_areas(&format_areas(&areas)), areas);
    }

    #[test]
    fn filtered_tests_still_take_their_spots() {
        let mut t = Tester::listing();
        t.spot();
        t.test("one", || panic!("must not run"));
        assert_eq!(t.spot(), (20.0, 0.0));
        assert_eq!(t.names(), ["one"]);
    }
}

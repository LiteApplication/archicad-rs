//! Library part parameters and picture elements.

use std::f64::consts::FRAC_PI_2;

use archicad::gdl::{self, Kind, Parameter, Value};
use archicad::element;
use archicad::organize::{self, PartKind};
use archicad::{Error, Guid, Result, create, picture, undoable};

use super::{close, folder, near};
use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("gdl: object parameters", || objects(spot));
    let spot = t.spot();
    t.test("gdl: door parameters", || door(spot));
    let spot = t.spot();
    t.test("gdl: sizes of named parts", || sizes(spot));
    t.look(
        "a 3 x 1.5 m object and, in a wall, a 1.7 x 1.0 m window and door, all drawn at those sizes",
    );
    let spot = t.spot();
    t.test("picture: place an image", || pictures(spot));
}

fn delete(guid: Guid) -> Result<()> {
    undoable!("Selftest delete", { archicad::delete(&[guid])? })
}

/// Another value for a simple parameter a library part is likely to accept.
fn other(parameter: &Parameter) -> Option<Value> {
    if parameter.hidden || ["A", "B"].contains(&parameter.name.as_str()) {
        return None;
    }
    Some(match (&parameter.value, parameter.kind) {
        (Value::Number(v), Kind::Length) => Value::Number(v + 0.1),
        (Value::Number(v), Kind::Angle) => Value::Number(v + 0.2),
        (Value::Boolean(v), _) => Value::Boolean(!v),
        (Value::Text(_), _) => Value::Text("selftest".into()),
        (Value::Integer(v), Kind::Pen) => Value::Integer(if *v == 1 { 2 } else { 1 }),
        _ => return None,
    })
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a - b).abs() < 1e-5,
        _ => a == b,
    }
}

fn value_of(guid: Guid, name: &str) -> Result<Value> {
    gdl::parameters(guid)?
        .into_iter()
        .find(|p| p.name == name)
        .map(|p| p.value)
        .ok_or_else(|| Error::Other(format!("parameter {name} is gone")))
}

/// Sets a value and reads it back.
fn set(guid: Guid, name: &str, value: Value) -> Result<()> {
    undoable!("Selftest parameter", {
        gdl::set_parameters(guid, &[(name, value.clone())])?
    })?;
    let found = value_of(guid, name)?;
    ensure!(
        same(&found, &value),
        "{name}: set {value:?}, read {found:?}"
    );
    Ok(())
}

/// What one kind of parameter did so far.
#[derive(Default)]
struct Outcome {
    done: bool,
    errors: Vec<String>,
}

impl Outcome {
    fn attempt(&mut self, guid: Guid, name: &str, value: Value) {
        if self.done || self.errors.len() >= 20 {
            return;
        }
        match set(guid, name, value) {
            Ok(()) => self.done = true,
            Err(error) => self.errors.push(format!("{name}: {error}")),
        }
    }

    fn check(&self, what: &str) -> Result<()> {
        ensure!(
            self.done || self.errors.is_empty(),
            "no {what} parameter could be set: {}",
            self.errors.join("; ")
        );
        Ok(())
    }
}

/// Names and types that must be refused, leaving the element as it was.
fn refusals(guid: Guid, before: &[Parameter]) -> Result<()> {
    let wrong = before
        .iter()
        .find(|p| p.kind == Kind::Length && matches!(p.value, Value::Number(_)));
    let mut refused: Vec<(&str, Value)> = vec![
        ("no_such_parameter", Value::Number(1.0)),
        ("A", Value::Number(1.0)),
    ];
    if let Some(p) = wrong {
        refused.push((&p.name, Value::Text("wide".into())));
        refused.push((&p.name, Value::Number(f64::NAN)));
        refused.push((&p.name, Value::Array(vec![Value::Number(1.0)])));
    }
    for (name, value) in refused {
        let result = undoable!("Selftest refused parameter", {
            gdl::set_parameters(guid, &[(name, value.clone())])?
        });
        ensure!(result.is_err(), "{name} took {value:?}");
    }
    ensure!(
        gdl::parameters(guid)? == before,
        "a refused call changed something"
    );
    Ok(())
}

fn objects((x, y): (f64, f64)) -> Result<()> {
    let parts = organize::library_parts()?
        .into_iter()
        .filter(|p| p.placeable && !p.missing && p.kind == PartKind::Object)
        .filter(|p| !p.name.to_lowercase().starts_with("built-"));
    let (mut simple, mut angle, mut array) =
        (Outcome::default(), Outcome::default(), Outcome::default());
    let mut refused = false;
    for part in parts.take(60) {
        if simple.done && angle.done && array.done {
            break;
        }
        let mut object = Guid::NULL;
        let placed = undoable!("Selftest object", {
            object = create!(Object {
                name: part.name.as_str(),
                at: (x + 3.0, y + 3.0)
            })?;
        });
        if placed.is_err() {
            continue;
        }
        let checked = (|| -> Result<()> {
            let parameters = gdl::parameters(object)?;
            if !refused && !parameters.is_empty() {
                refusals(object, &parameters)?;
                refused = true;
            }
            for p in &parameters {
                match (other(p), &p.value) {
                    (Some(value), _) if p.kind == Kind::Angle => {
                        angle.attempt(object, &p.name, value);
                    }
                    (Some(value), _) => simple.attempt(object, &p.name, value),
                    (None, Value::Array(items)) if !p.hidden => {
                        let same = p.value.clone();
                        let longer = items.last().map(|last| {
                            let mut items = items.clone();
                            items.push(last.clone());
                            Value::Array(items)
                        });
                        let was_done = array.done;
                        array.attempt(object, &p.name, same);
                        // Many library parts fix the length, so only success is checked.
                        if let Some(longer) = longer.filter(|_| !was_done && array.done) {
                            let _ = set(object, &p.name, longer);
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })();
        delete(object)?;
        checked?;
    }
    ensure!(refused, "no placed object has parameters");
    ensure!(
        simple.done,
        "no parameter could be set: {}",
        simple.errors.join("; ")
    );
    angle.check("angle")?;
    array.check("array")
}

fn door((x, y): (f64, f64)) -> Result<()> {
    let (mut wall, mut door) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest wall and door", {
        wall = create!(Wall {
            from: (x, y),
            to: (x + 5.0, y)
        })?;
        door = create!(Door {
            wall: wall,
            position: 2.0
        })?;
    })?;
    let checked = (|| -> Result<()> {
        let parameters = gdl::parameters(door)?;
        ensure!(!parameters.is_empty(), "the door has no parameters");
        refusals(door, &parameters)?;
        ensure!(gdl::parameters(wall).is_err(), "a wall has parameters");
        let mut outcome = Outcome::default();
        for p in &parameters {
            if let Some(value) = other(p) {
                outcome.attempt(door, &p.name, value);
            }
        }
        ensure!(
            outcome.done,
            "nothing could be set: {}",
            outcome.errors.join("; ")
        );
        Ok(())
    })();
    delete(wall)?;
    checked
}

/// Places the first part of a kind that Archicad accepts.
fn place_named(kind: PartKind, make: impl Fn(&str) -> Result<Guid>) -> Result<Guid> {
    organize::library_parts()?
        .into_iter()
        .filter(|p| p.placeable && !p.missing && p.kind == kind)
        .filter(|p| !p.name.to_lowercase().starts_with("built-"))
        .take(20)
        .find_map(|p| make(&p.name).ok())
        .ok_or_else(|| Error::Other(format!("no {kind:?} part could be placed")))
}

/// The drawing goes by the parameters A and B, so they have to follow the size.
fn sized(guid: Guid, width: f64, height: f64) -> Result<()> {
    for (name, size) in [("A", width), ("B", height)] {
        let found = value_of(guid, name)?;
        ensure!(
            same(&found, &Value::Number(size)),
            "{name}: expected {size}, read {found:?}"
        );
    }
    Ok(())
}

fn sizes((x, y): (f64, f64)) -> Result<()> {
    let mut wall = Guid::NULL;
    undoable!("Selftest wall", {
        wall = create!(Wall {
            from: (x, y),
            to: (x + 8.0, y),
            height: 3.0
        })?;
    })?;
    let object = place_named(PartKind::Object, |name| {
        let mut guid = Guid::NULL;
        undoable!("Selftest object", {
            guid = create!(Object {
                name: name,
                at: (x + 2.0, y + 3.0),
                width: 3.0,
                depth: 1.5
            })?;
        })?;
        Ok(guid)
    })?;
    sized(object, 3.0, 1.5)?;
    undoable!("Selftest resize", {
        element::Resize {
            width: Some(2.2),
            depth: Some(1.1),
            ..Default::default()
        }
        .apply(object)?
    })?;
    sized(object, 2.2, 1.1)?;

    let window = place_named(PartKind::Window, |name| {
        let mut guid = Guid::NULL;
        undoable!("Selftest window", {
            guid = create!(Window {
                wall: wall,
                name: name,
                position: 2.0,
                width: 1.5,
                height: 1.2
            })?;
        })?;
        Ok(guid)
    })?;
    let door = place_named(PartKind::Door, |name| {
        let mut guid = Guid::NULL;
        undoable!("Selftest door", {
            guid = create!(Door {
                wall: wall,
                name: name,
                position: 5.0,
                width: 1.5,
                height: 2.2
            })?;
        })?;
        Ok(guid)
    })?;
    sized(window, 1.5, 1.2)?;
    sized(door, 1.5, 2.2)?;
    for opening in [window, door] {
        undoable!("Selftest opening", {
            element::OpeningChange {
                width: Some(1.7),
                height: Some(1.0),
                ..Default::default()
            }
            .apply(opening)?
        })?;
        sized(opening, 1.7, 1.0)?;
    }
    Ok(())
}

/// A white bitmap of 4 by 2 pixels.
fn bitmap() -> Vec<u8> {
    let mut file = vec![0; 54];
    file[..2].copy_from_slice(b"BM");
    file[2] = 78; // file size
    file[10] = 54; // where the pixels start
    file[14] = 40; // size of the header
    file[18] = 4;
    file[22] = 2;
    file[26] = 1; // planes
    file[28] = 24; // bits per pixel
    file[34] = 24; // size of the pixels
    file.resize(78, 0xff);
    file
}

fn pictures((x, y): (f64, f64)) -> Result<()> {
    let fail = |e: std::io::Error| Error::Other(e.to_string());
    let folder = folder()?;
    let (good, bad) = (folder.join("picture.bmp"), folder.join("broken.bmp"));
    std::fs::write(&good, bitmap()).map_err(fail)?;
    std::fs::write(&bad, &bitmap()[..60]).map_err(fail)?;

    for file in [bad, folder.join("no-such-picture.png")] {
        let result = undoable!("Selftest broken picture", {
            create!(Picture {
                file: file.clone(),
                at: (x, y),
                width: 2.0
            })?;
        });
        ensure!(result.is_err(), "{file:?} was placed");
    }

    let (mut plain, mut turned) = (Guid::NULL, Guid::NULL);
    undoable!("Selftest pictures", {
        plain = create!(Picture {
            file: good.clone(),
            at: (x, y),
            width: 2.0
        })?;
        turned = create!(Picture {
            file: good.clone(),
            at: (x + 6.0, y),
            width: 2.0,
            height: 3.0,
            angle: FRAC_PI_2,
            mirrored: true,
            transparent: true
        })?;
    })?;
    let checked = (|| -> Result<()> {
        let found = picture::info(plain)?;
        ensure!(
            near(found.min, (x, y)) && near(found.max, (x + 2.0, y + 1.0)),
            "placed as {found:?}"
        );
        ensure!(found.name == "picture" && !found.mirrored, "{found:?}");
        let found = picture::info(turned)?;
        ensure!(
            close(found.angle, FRAC_PI_2) && found.mirrored && found.transparent,
            "turned as {found:?}"
        );
        Ok(())
    })();
    delete(plain)?;
    delete(turned)?;
    checked
}

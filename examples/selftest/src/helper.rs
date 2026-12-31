//! What the full add-on asks the reloadable one to do: changes that Archicad only reports to
//! the add-ons that did not make them.

use std::path::PathBuf;

use archicad::element::{self, WallChange};
use archicad::properties::{self, Value, ValueType};
use archicad::{Error, Guid, Result, create, undoable};

use crate::harness::{ensure, folder};

/// What came of it.
pub struct Done {
    /// A wall it created.
    pub new: Guid,
    /// Copies of the first wall.
    pub copies: Vec<Guid>,
    /// Whether a user-defined property could be set on the last one.
    pub custom: bool,
}

fn request() -> PathBuf {
    folder().join("helper.txt")
}

fn reply() -> PathBuf {
    folder().join("helper-reply.txt")
}

fn hex(guid: Guid) -> String {
    guid.bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Result<Guid> {
    let mut guid = Guid::NULL;
    ensure!(text.len() == 32 && text.is_ascii(), "not a guid: {text}");
    for (i, byte) in guid.bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16)
            .map_err(|e| Error::Other(e.to_string()))?;
    }
    Ok(guid)
}

fn io(error: std::io::Error) -> Error {
    Error::Other(error.to_string())
}

/// In the full add-on: has the reloadable one change these walls and create one at `new`. It
/// moves, copies and deletes the first, moves the next two, raises the fourth and sets
/// properties of the last.
pub fn ask(walls: [Guid; 5], new: (f64, f64)) -> Result<Done> {
    let _ = std::fs::remove_file(reply());
    let mut text = walls.map(hex).join("\n");
    text += &format!("\n{} {}", new.0, new.1);
    std::fs::write(request(), text).map_err(io)?;
    let called = archicad::addons::call(crate::LIVE.0, crate::LIVE.1);
    let _ = std::fs::remove_file(request());
    called?;
    let text = std::fs::read_to_string(reply()).map_err(io)?;
    let mut done = Done {
        new: Guid::NULL,
        copies: Vec::new(),
        custom: false,
    };
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("new", guid)) => done.new = unhex(guid)?,
            Some(("copy", guid)) => done.copies.push(unhex(guid)?),
            Some(("error", message)) => return Err(Error::Other(message.to_string())),
            _ => done.custom |= line == "custom",
        }
    }
    Ok(done)
}

/// In the reloadable add-on: does what was asked, if anything was.
#[allow(dead_code)] // unused in the full add-on
pub fn serve() -> bool {
    let Ok(text) = std::fs::read_to_string(request()) else {
        return false;
    };
    let _ = std::fs::remove_file(request());
    let answer = perform(&text).unwrap_or_else(|e| format!("error {e}"));
    let _ = std::fs::write(reply(), answer);
    true
}

fn perform(text: &str) -> Result<String> {
    let mut lines = text.lines().collect::<Vec<_>>();
    let at = lines
        .pop()
        .and_then(|line| line.split_once(' '))
        .and_then(|(x, y)| Some((x.parse::<f64>().ok()?, y.parse::<f64>().ok()?)))
        .ok_or_else(|| Error::Other("no place for the new wall".into()))?;
    let walls = lines.into_iter().map(unhex).collect::<Result<Vec<_>>>()?;
    let [watched, dropped, unwatched, changed, renamed] = walls[..] else {
        return Err(Error::Other("five walls are needed".into()));
    };

    move_up(watched)?;
    let mut copies = Vec::new();
    undoable!("Selftest copy", {
        copies = element::duplicate(&[watched], 0.0, 4.0, 0.0)?
    })?;
    undoable!("Selftest delete", { archicad::delete(&[watched])? })?;
    ensure!(element::info(watched).is_err(), "still there after delete");

    move_up(dropped)?;
    move_up(unwatched)?;
    let higher = WallChange {
        height: Some(4.2),
        ..Default::default()
    };
    undoable!("Selftest height", { higher.apply(changed)? })?;

    let mut new = Guid::NULL;
    undoable!("Selftest new", {
        new = create!(Wall {
            from: at,
            to: (at.0 + 5.0, at.1),
        })?
    })?;

    let mut lines = vec![format!("new {}", hex(new))];
    lines.extend(copies.into_iter().map(|c| format!("copy {}", hex(c))));
    if set_properties(renamed)? {
        lines.push("custom".into());
    }
    Ok(lines.join("\n"))
}

fn move_up(guid: Guid) -> Result<()> {
    undoable!("Selftest move", { element::move_by(&[guid], 0.0, 1.0)? })
}

/// Sets the Element ID, and a user-defined property if there is one; whether there was.
fn set_properties(wall: Guid) -> Result<bool> {
    let all = properties::definitions(wall)?;
    let id = all
        .iter()
        .find(|p| p.built_in && p.name == "Element ID")
        .ok_or_else(|| Error::Other("no \"Element ID\" property (English Archicad)".into()))?;
    undoable!("Selftest set ID", {
        properties::set(wall, id.id, "ST-EVENT")?
    })?;
    for property in &all {
        if property.built_in || !property.editable || property.list || property.choice {
            continue;
        }
        let value: Value = match property.value_type {
            ValueType::Boolean => true.into(),
            ValueType::Integer => 11.into(),
            ValueType::Number => 2.5.into(),
            ValueType::Text => "selftest event".into(),
            ValueType::Other => continue,
        };
        undoable!("Selftest custom property", {
            properties::set(wall, property.id, value.clone())?
        })?;
        return Ok(true);
    }
    Ok(false)
}

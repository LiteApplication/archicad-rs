//! Project Info fields and autotexts. Whatever is changed is put back.

use archicad::{Error, Guid, autotext, create, undoable};

use crate::harness::{Tester, ensure};

const FIELD: &str = "archicad-rs selftest";

pub(super) fn run(t: &mut Tester) {
    t.test("project info fields", fields);
    let (x, y) = t.spot();
    t.test("autotexts of an element", || of_element(x, y));
}

/// Removes the test field, also one left over from an earlier run.
fn remove() -> archicad::Result<()> {
    for field in autotext::custom_fields()? {
        if field.name == FIELD {
            autotext::delete_field(&field.key)?;
        }
    }
    Ok(())
}

fn fields() -> archicad::Result<()> {
    let name = autotext::get("PROJECTNAME")?;
    let changed =
        autotext::set(&name.key, "Selftest Zürich").and_then(|()| autotext::get(&name.key));
    autotext::set(&name.key, &name.value)?;
    ensure!(
        changed?.value == "Selftest Zürich",
        "the project name was not set"
    );
    ensure!(
        autotext::get(&name.key)?.value == name.value,
        "not restored"
    );
    ensure!(autotext::set("no such key", "x").is_err());
    ensure!(
        autotext::delete_field(&name.key).is_err(),
        "deleted a fixed field"
    );

    remove()?;
    let checked = custom_field();
    remove()?;
    checked
}

fn custom_field() -> archicad::Result<()> {
    let field = autotext::create_field(FIELD)?;
    ensure!(field.name == FIELD, "{field:?}");
    ensure!(
        autotext::create_field(FIELD).is_err(),
        "a name was used twice"
    );
    autotext::set(&field.key, "value")?;
    ensure!(autotext::get(&field.key)?.value == "value");
    autotext::set(&field.key, "")?;
    ensure!(autotext::get(&field.key)?.value.is_empty(), "not cleared");
    autotext::delete_field(&field.key)?;
    ensure!(autotext::get(&field.key).is_err(), "still there");
    Ok(())
}

fn of_element(x: f64, y: f64) -> archicad::Result<()> {
    let mut wall = Guid::NULL;
    undoable!("Selftest wall", {
        wall = create!(Wall {
            from: (x, y),
            to: (x + 3.0, y)
        })?;
    })?;
    let read = read_element(wall);
    undoable!("Selftest remove wall", { archicad::delete(&[wall])? })?;
    read?;
    ensure!(
        autotext::element_keys(wall).is_err(),
        "keys of a deleted element"
    );
    Ok(())
}

fn read_element(wall: Guid) -> archicad::Result<()> {
    let keys = autotext::element_keys(wall)?;
    ensure!(!keys.is_empty(), "a wall has no autotexts");
    if keys
        .iter()
        .any(|(_, key)| autotext::interpret(key, Some(wall)).is_ok())
    {
        Ok(())
    } else {
        Err(Error::Other("no autotext of the wall could be read".into()))
    }
}

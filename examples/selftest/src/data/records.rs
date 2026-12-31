//! Properties, preferences, add-on objects, attributes, drawing primitives and commands.

use std::cell::Cell;

use archicad::callbacks::{self, objects};
use archicad::commands::{self, Command};
use archicad::drawing::{self, Shape, ShapeOptions};
use archicad::properties::{self, Value, ValueType};
use archicad::{Error, Guid, Result, create, organize, preferences, project, undoable};

use super::{near, rectangle};
use crate::harness::{Tester, ensure};

const NAME: &str = "archicad-rs.selftest";

thread_local! {
    static REGISTERED: Cell<bool> = const { Cell::new(false) };
    /// Whether registering a command twice, and one with a broken schema, failed.
    static REFUSED: Cell<(bool, bool)> = const { Cell::new((false, false)) };
}

/// Registers the commands that the command check calls. Archicad only takes new commands
/// while the add-on loads.
pub fn setup() -> Result<()> {
    Command::new("RustSelfTest", "Echo")
        .input_schema(
            r#"{
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "additionalProperties": false,
                "required": ["text"]
            }"#,
        )
        .register(|parameters| Ok(parameters.to_string()))?;
    Command::new("RustSelfTest", "Typed")
        .schema_definitions(r#"{ "Word": { "type": "string" } }"#)
        .input_schema(
            r##"{
                "type": "object",
                "properties": { "text": { "$ref": "#Word" } },
                "additionalProperties": false,
                "required": ["text"]
            }"##,
        )
        .response_schema(
            r##"{
                "type": "object",
                "properties": { "answer": { "$ref": "#Word" } },
                "additionalProperties": false,
                "required": ["answer"]
            }"##,
        )
        .register(|_| Ok(r#"{"answer":"typed"}"#.into()))?;
    Command::new("RustSelfTest", "Fail")
        .register(|_| Err(Error::Other("expected failure".into())))?;
    Command::new("RustSelfTest", "Panic").register(|_| panic!("expected panic"))?;
    Command::new("RustSelfTest", "NotJson").register(|_| Ok("not JSON".into()))?;
    let twice = Command::new("RustSelfTest", "Echo").register(|_| Ok(String::new()));
    let broken = Command::new("RustSelfTest", "Broken")
        .input_schema("{ not a schema")
        .register(|_| Ok(String::new()));
    REFUSED.set((twice.is_err(), broken.is_err()));
    REGISTERED.set(true);
    Ok(())
}

fn wall((x, y): (f64, f64)) -> Result<Guid> {
    let mut guid = Guid::NULL;
    undoable!("Selftest wall", {
        guid = create!(Wall {
            from: (x, y),
            to: (x + 5.0, y)
        })?;
    })?;
    Ok(guid)
}

pub(super) fn properties(t: &mut Tester) {
    let spot = t.spot();
    t.test("properties (English Archicad)", || element_id(spot));
    let spot = t.spot();
    t.test("user-defined properties of the project", || {
        user_defined(spot)
    });
}

fn element_id(spot: (f64, f64)) -> Result<()> {
    let wall = wall(spot)?;
    let all = properties::definitions(wall)?;
    let id = all
        .iter()
        .find(|p| p.built_in && p.name == "Element ID")
        .ok_or_else(|| Error::Other("no \"Element ID\" property".into()))?;
    ensure!(id.editable && id.value_type == ValueType::Text);
    ensure!(properties::find(wall, &id.group, &id.name)? == *id);
    ensure!(properties::find(wall, &id.group, "no such property").is_err());
    ensure!(properties::find(wall, "no such group", &id.name).is_err());
    ensure!(properties::definitions(Guid::NULL).is_err());
    ensure!(properties::get(Guid::NULL, id.id).is_err());
    every_value(wall, &all)?;

    undoable!("Selftest set ID", {
        properties::set(wall, id.id, "ST-01")?
    })?;
    let read = properties::get(wall, id.id)?;
    ensure!(read == Some(Value::Text("ST-01".into())), "read {read:?}");
    ensure!(properties::display(wall, id.id)? == "ST-01");

    let wrong = undoable!("Selftest wrong type", {
        properties::set(wall, id.id, true)?
    });
    ensure!(wrong.is_err(), "a text property took a boolean");
    ensure!(properties::get(wall, id.id)? == read);

    if let Some(computed) = all
        .iter()
        .find(|p| !p.editable && p.value_type == ValueType::Number && !p.list)
    {
        let refused = undoable!("Selftest read-only", {
            properties::set(wall, computed.id, 1.0)?
        });
        ensure!(refused.is_err(), "{} could be set", computed.name);
    }
    Ok(())
}

/// Every value the element has, built-in ones included, is of the type its definition says.
fn every_value(wall: Guid, all: &[properties::Definition]) -> Result<()> {
    let fits = |value: &Value, value_type: ValueType| match value {
        Value::Boolean(_) => value_type == ValueType::Boolean,
        Value::Integer(_) => value_type == ValueType::Integer,
        Value::Number(_) => value_type == ValueType::Number,
        Value::Text(_) => matches!(value_type, ValueType::Text | ValueType::Other),
        Value::List(_) => false,
    };
    let mut numbers = 0;
    for property in all {
        let step = |e: Error| Error::Other(format!("{} / {}: {e}", property.group, property.name));
        let value = properties::get(wall, property.id).map_err(step)?;
        properties::display(wall, property.id).map_err(step)?;
        let Some(value) = value else {
            continue;
        };
        if matches!(value, Value::Number(_)) {
            numbers += 1;
        }
        // The options of an option set may be numbers or text.
        if property.choice {
            continue;
        }
        let right = match &value {
            Value::List(values) => {
                property.list && values.iter().all(|v| fits(v, property.value_type))
            }
            single => !property.list && fits(single, property.value_type),
        };
        ensure!(right, "{property:?} holds {value:?}");
    }
    ensure!(numbers > 0, "no property of a wall holds a number");
    Ok(())
}

/// Only as good as what the project defines: a new project may have none for walls.
fn user_defined(spot: (f64, f64)) -> Result<()> {
    let wall = wall(spot)?;
    for property in properties::definitions(wall)? {
        if property.built_in || !property.editable || property.list || property.choice {
            continue;
        }
        let value: Value = match property.value_type {
            ValueType::Boolean => true.into(),
            ValueType::Integer => 7.into(),
            ValueType::Number => 1.5.into(),
            ValueType::Text => "selftest".into(),
            ValueType::Other => continue,
        };
        undoable!("Selftest custom property", {
            properties::set(wall, property.id, value.clone())?
        })?;
        let read = properties::get(wall, property.id)?;
        ensure!(
            read.as_ref() == Some(&value),
            "{}: set {value:?}, read {read:?}",
            property.name
        );
    }
    Ok(())
}

pub(super) fn run(t: &mut Tester) {
    t.test("preferences", stored_preferences);
    t.test("top-level: message boxes and the report window", || {
        // Refused before a box opens.
        ensure!(archicad::choose("x", "y", &["1", "2", "3", "4"]).is_err());
        archicad::report("selftest: first line\nsecond line")
    });
    t.look("report: two lines in the report window, which cannot be read back");
    t.test("add-on objects", add_on_objects);
    t.test("calling an add-on that is not there", || {
        ensure!(archicad::addons::call(1, 9999).is_err());
        Ok(())
    });
    t.test("attributes and commands without undo", attributes);
    let spot = t.spot();
    t.test("drawing primitives", || primitives(spot));
    let spot = t.spot();
    t.test("zone reductions", || reductions(spot));
    t.look(&format!(
        "zone reductions: a zone with a column inside at x {:.0}, y {:.0}",
        spot.0, spot.1
    ));
    t.test("JSON commands", json_commands);
    if !REGISTERED.get() {
        t.look("JSON commands: the add-on's own command was not registered, so it was not called");
    }
    t.test("JSON commands: what is refused", command_rejections);
    let spot = t.spot();
    t.test("generated api", || generated_api(spot));
}

fn command_rejections() -> Result<()> {
    for (namespace, name) in [("", "a"), ("a", ""), ("a.b", "c"), ("a", "b.c")] {
        let refused = Command::new(namespace, name).register(|_| Ok(String::new()));
        ensure!(refused.is_err(), "\"{namespace}\" / \"{name}\" was taken");
    }
    if REGISTERED.get() {
        let (twice, broken) = REFUSED.get();
        ensure!(twice, "a command was registered twice");
        ensure!(broken, "a schema that is no JSON was taken");
    }
    Ok(())
}

/// The reply of one of the add-on's own commands, errors included.
fn own_command(name: &str, parameters: &str) -> Result<String> {
    commands::execute(
        "API.ExecuteAddOnCommand",
        &format!(
            r#"{{"addOnCommandId":{{"commandNamespace":"RustSelfTest","commandName":"{name}"}},"addOnCommandParameters":{parameters}}}"#
        ),
    )
}

fn stored_preferences() -> Result<()> {
    let original = preferences::load()?;
    let data = [0u8, 1, 2, 255, 0];
    let result = preferences::save(7, &data).and_then(|()| {
        let read = preferences::load()?;
        ensure!(
            read.as_ref()
                .is_some_and(|p| p.version == 7 && p.data == data && !p.foreign),
            "read {read:?}"
        );
        // Only goes into files saved for that version, so the current ones stay.
        preferences::save_for_old_version(24, 3, &data)?;
        ensure!(preferences::load()? == read);
        ensure!(preferences::save(0, &data).is_err(), "version 0 was taken");
        ensure!(preferences::save_for_old_version(24, 0, &data).is_err());
        for version in [22, 99] {
            ensure!(
                preferences::save_for_old_version(version, 3, &data).is_err(),
                "Archicad {version} was taken for an older one"
            );
        }
        ensure!(preferences::load()? == read, "a refused call changed them");
        // Longer, then shorter, so that nothing of the longer one stays.
        let every: Vec<u8> = (0..=255).cycle().take(5000).collect();
        for (version, data) in [(8, every.as_slice()), (9, &data[..2])] {
            preferences::save(version, data)?;
            let read = preferences::load()?;
            ensure!(
                read.as_ref()
                    .is_some_and(|p| p.version == version && p.data == data),
                "{} bytes read back as {} bytes",
                data.len(),
                read.map_or(0, |p| p.data.len())
            );
        }
        Ok(())
    });
    // There is no way to remove them, so ours stay if there were none.
    if let Some(original) = original {
        preferences::save(original.version, &original.data)?;
    }
    result
}

fn add_on_objects() -> Result<()> {
    if let Some(left) = objects::find(NAME)? {
        undoable!("Selftest remove object", { objects::delete(left)? })?;
    }
    let mut guid = Guid::NULL;
    undoable!("Selftest object", {
        guid = objects::create(NAME, b"one\0two")?
    })?;
    let result = change_object(guid);
    let deleted = undoable!("Selftest delete object", { objects::delete(guid)? });
    result?;
    deleted?;
    ensure!(objects::find(NAME)?.is_none(), "still there");

    let mut local = Guid::NULL;
    undoable!("Selftest local object", {
        local = objects::create_client_only(NAME, b"local")?;
    })?;
    let read = objects::content(local);
    undoable!("Selftest delete local", { objects::delete(local)? })?;
    ensure!(read?.content == b"local");
    Ok(())
}

fn change_object(guid: Guid) -> Result<()> {
    let read = objects::content(guid)?;
    ensure!(
        read.name == NAME && read.content == b"one\0two",
        "read {read:?}"
    );
    ensure!(objects::find(NAME)? == Some(guid));
    undoable!("Selftest modify object", {
        objects::modify(guid, None, Some(b"three"))?
    })?;
    let read = objects::content(guid)?;
    ensure!(
        read.name == NAME && read.content == b"three",
        "after the change: {read:?}"
    );
    let renamed = format!("{NAME} renamed");
    undoable!("Selftest rename object", {
        objects::modify(guid, Some(&renamed), None)?
    })?;
    let read = objects::content(guid)?;
    ensure!(
        read.name == renamed && read.content == b"three",
        "after renaming: {read:?}"
    );
    ensure!(objects::find(&renamed)? == Some(guid));
    ensure!(objects::find(NAME)?.is_none(), "found by its old name");
    let nothing = undoable!("Selftest modify nothing", {
        objects::modify(guid, None, None)?
    });
    ensure!(nothing.is_err(), "a change of nothing was taken");
    Ok(())
}

fn attributes() -> Result<()> {
    let layer = project::ensure_layer("archicad-rs selftest")?;
    // `api::enums::AttrTypeID::LayerID`.
    let layers = callbacks::attributes(1)?;
    ensure!(
        layers
            .iter()
            .any(|a| a.index == layer.index && a.name == layer.name),
        "the layer is not listed"
    );
    ensure!(layers.len() == project::layers()?.len());

    let mut ran = false;
    callbacks::call_command("Selftest", || {
        ran = true;
        Ok(())
    })?;
    ensure!(ran, "the body did not run");
    let failed = callbacks::call_command("Selftest", || Err(Error::Other("expected".into())));
    ensure!(failed == Err(Error::Other("expected".into())), "{failed:?}");
    Ok(())
}

fn primitives((x, y): (f64, f64)) -> Result<()> {
    let (mut line, mut fill, mut text) = (Guid::NULL, Guid::NULL, Guid::NULL);
    undoable!("Selftest 2D", {
        line = create!(Line {
            from: (x, y),
            to: (x + 5.0, y)
        })?;
        fill = create!(Fill {
            outline: rectangle(x, y + 1.0, 3.0, 2.0)
        })?;
        text = create!(Text {
            at: (x, y + 5.0),
            content: "selftest"
        })?;
    })?;
    let (from, to) = ((x, y), (x + 5.0, y));
    let is_ours = |shape: &Shape| {
        matches!(shape, Shape::Line { from: a, to: b }
            if (near(*a, from) && near(*b, to)) || (near(*a, to) && near(*b, from)))
    };
    let drawn = drawing::of_element(line)?;
    ensure!(drawn.iter().any(|p| is_ours(&p.shape)), "line: {drawn:?}");
    let options = ShapeOptions {
        dont_clip: true,
        all_stories: true,
    };
    let drawn = drawing::of_element_with(line, options)?;
    ensure!(drawn.iter().any(|p| is_ours(&p.shape)), "line: {drawn:?}");
    ensure!(!drawing::of_element(fill)?.is_empty(), "nothing for a fill");
    let drawn = drawing::of_element(text)?;
    ensure!(
        drawn
            .iter()
            .any(|p| matches!(&p.shape, Shape::Text { text, .. } if text.contains("selftest"))),
        "text: {drawn:?}"
    );

    let parts = organize::library_parts()?
        .into_iter()
        .filter(|p| p.placeable && !p.missing && p.kind == organize::PartKind::Object);
    let mut failure = Error::Other("no library object draws anything".into());
    for part in parts.take(20) {
        match drawing::of_library_part(part.index, None) {
            Ok(shapes) if !shapes.is_empty() => return Ok(()),
            Ok(_) => {}
            Err(error) => failure = error,
        }
    }
    Err(failure)
}

fn reductions((x, y): (f64, f64)) -> Result<()> {
    let mut zone = Guid::NULL;
    undoable!("Selftest zone", {
        zone = create!(Zone {
            at: (x + 1.0, y + 1.0),
            outline: rectangle(x, y, 6.0, 4.0),
            name: "selftest"
        })?;
        create!(Column {
            at: (x + 3.0, y + 2.0)
        })?;
    })?;
    // Whether the column counts depends on the zone tool's settings.
    for reduction in drawing::room_reductions(zone)? {
        ensure!(!reduction.polygon.points.is_empty(), "{reduction:?}");
    }
    Ok(())
}

fn json_commands() -> Result<()> {
    let info = match commands::execute("API.GetProductInfo", "") {
        Ok(info) => info,
        // Archicad 28 and older cannot run commands.
        Err(Error::Other(message)) if message.contains("needs Archicad 29") => return Ok(()),
        Err(error) => return Err(error),
    };
    ensure!(info.contains("version"), "product info: {info}");
    ensure!(commands::execute("API.NoSuchCommand", "").is_err());
    if REGISTERED.get() {
        let reply = commands::execute(
            "API.ExecuteAddOnCommand",
            r#"{
                "addOnCommandId": { "commandNamespace": "RustSelfTest", "commandName": "Echo" },
                "addOnCommandParameters": { "text": "echoed" }
            }"#,
        )?;
        ensure!(reply.contains("echoed"), "reply: {reply}");
        let reply = own_command("Typed", r#"{"text":"word"}"#)?;
        ensure!(reply.contains("typed"), "reply: {reply}");
        for (name, message) in [
            ("Fail", "expected failure"),
            ("Panic", "panic in a command handler"),
            ("NotJson", "handler's response"),
        ] {
            let reply = own_command(name, "{}")?;
            ensure!(reply.contains(message), "{name}: {reply}");
        }
        // Archicad checks the parameters against the schema, but not the types declared in
        // the definitions.
        let wrong = own_command("Typed", r#"{"text":"word","more":1}"#);
        ensure!(
            !matches!(&wrong, Ok(reply) if reply.contains("typed")),
            "parameters against the schema were taken: {wrong:?}"
        );
    }
    Ok(())
}

fn generated_api(spot: (f64, f64)) -> Result<()> {
    let wall = wall(spot)?;
    check_header(wall)
}

archicad::native_only! {
    fn check_header(wall: Guid) -> Result<()> {
        use archicad::api::{Elem_Head, element, enums::ElemTypeID::WallID};

        ensure!(archicad::elements(WallID)?.contains(&wall), "the wall is not listed");
        let info = archicad::element::info(wall)?;
        ensure!(info.type_id == WallID, "type {}", info.type_id);

        let mut header = Elem_Head::new();
        header.pin_mut().set_guid(&wall);
        element::get_header(header.pin_mut(), 0)?;
        ensure!(header.floorInd() == info.story, "story {}", header.floorInd());
        Ok(())
    }
}

archicad::without_host! {
    fn check_header(_wall: Guid) -> Result<()> {
        Err(Error::NoHost)
    }
}

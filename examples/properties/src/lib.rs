//! Element properties: listing, reading and writing them.
use archicad::properties::{self, Definition, Value, ValueType};
use archicad::{Guid, Result, alert, report, selection, undoable};

archicad::menu_addon! {
    "list" => list,
    "number" => number,
    "change" => change,
}

/// Every property of the first selected element, in the report window.
fn list() -> Result<()> {
    let Some(&element) = selection()?.first() else {
        return alert!("Properties", "Select an element first.");
    };
    let all = properties::definitions(element)?;
    for property in &all {
        report!(
            "{} / {}: \"{}\" {:?}",
            property.group,
            property.name,
            properties::display(element, property.id)?,
            properties::get(element, property.id)?,
        )?;
    }
    alert!(
        "Properties",
        "{} properties listed in the report window (Window > Palettes > Report).",
        all.len()
    )
}

/// Gives the selected elements the IDs RS-01, RS-02 and so on.
fn number() -> Result<()> {
    let elements = selection()?;
    if elements.is_empty() {
        return alert!("Properties", "Select some elements first.");
    }
    undoable!("Number Element IDs", {
        for (i, &element) in elements.iter().enumerate() {
            // The name is the one of an English Archicad.
            let id = properties::definitions(element)?
                .into_iter()
                .find(|p| p.built_in && p.name == "Element ID")
                .ok_or_else(|| archicad::Error::Other("no \"Element ID\" property".into()))?;
            properties::set(element, id.id, format!("RS-{:02}", i + 1))?;
        }
    })?;
    alert!("Properties", "Numbered {} element(s).", elements.len())
}

/// Changes every user-defined property of the selection in a way that is easy to see.
fn change() -> Result<()> {
    let elements = selection()?;
    if elements.is_empty() {
        return alert!("Properties", "Select an element first.");
    }
    let mut changed = 0;
    undoable!("Change custom properties", {
        for &element in &elements {
            for property in properties::definitions(element)? {
                if property.built_in || !property.editable {
                    continue;
                }
                if change_one(element, &property)? {
                    changed += 1;
                }
            }
        }
    })?;
    if changed == 0 {
        return alert!(
            "Properties",
            "Nothing to change. Define a property in Options > Property Manager and make it \
             available for the element's classification."
        );
    }
    alert!(
        "Properties",
        "Changed {changed} value(s); see the report window."
    )
}

fn change_one(element: Guid, property: &Definition) -> Result<bool> {
    if property.list {
        return Ok(false);
    }
    let old = properties::get(element, property.id)?;
    let new: Value = if property.choice {
        // The option after the current one.
        let current = match &old {
            Some(Value::Text(text)) => property.choices.iter().position(|c| c == text),
            _ => None,
        };
        let next = current.map_or(0, |i| i + 1);
        match property.choices.iter().cycle().nth(next) {
            Some(choice) if property.value_type == ValueType::Text => choice.as_str().into(),
            _ => return Ok(false),
        }
    } else {
        match (property.value_type, old) {
            (ValueType::Boolean, old) => (old != Some(Value::Boolean(true))).into(),
            (ValueType::Integer, Some(Value::Integer(n))) => n.saturating_add(1).into(),
            (ValueType::Integer, _) => 1.into(),
            (ValueType::Number, Some(Value::Number(n))) => (n + 1.0).into(),
            (ValueType::Number, _) => 1.0.into(),
            (ValueType::Text, Some(Value::Text(text))) => format!("{text} (Rust)").into(),
            (ValueType::Text, _) => "Rust".into(),
            (ValueType::Other, _) => return Ok(false),
        }
    };
    properties::set(element, property.id, new)?;
    report!(
        "{} / {} is now {}",
        property.group,
        property.name,
        properties::display(element, property.id)?
    )?;
    Ok(true)
}

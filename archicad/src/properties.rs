//! Element properties: what Archicad shows in an element's settings, the Property Manager
//! and schedules, both built-in ones and those defined by the user.
//!
//! Numbers are in metres, square metres, cubic metres and radians, whatever units the
//! project displays; [`display`] gives the text the user sees instead.
//!
//! ```
//! use archicad::properties;
//!
//! fn rename(element: archicad::Guid) -> archicad::Result<()> {
//!     let id = properties::find(element, "ID and Categories", "Element ID")?.id;
//!     archicad::undoable("Rename", || properties::set(element, id, "W-01"))
//! }
//! ```
//!
//! Group and property names of built-in properties follow the language of Archicad.

#[cfg(archicad_native)]
mod bridge;

use crate::{Error, Guid, Result};

/// A property an element can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    /// What [`get`], [`display`] and [`set`] take. The same for every element of the project.
    pub id: Guid,
    /// Name of the group. Empty if Archicad does not give one.
    pub group: String,
    pub name: String,
    /// The type of the value, or of each value when [`list`](Self::list) is set.
    pub value_type: ValueType,
    /// Holds a [`Value::List`]: a list, or a set of options.
    pub list: bool,
    /// Restricted to [`choices`](Self::choices): an option set.
    pub choice: bool,
    /// The options as displayed; empty unless [`choice`](Self::choice) is set.
    pub choices: Vec<String>,
    /// `false` for values Archicad computes. Some elements may still refuse a change.
    pub editable: bool,
    /// Comes with Archicad rather than defined in the project.
    pub built_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Boolean,
    Integer,
    Number,
    Text,
    /// Something this library cannot set.
    Other,
}

/// A property value. An option of an option set is the [`Text`](Value::Text) displayed
/// for it (or a number, if the options are numbers).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Boolean(bool),
    Integer(i32),
    /// Lengths, areas, volumes, angles and plain numbers.
    Number(f64),
    Text(String),
    List(Vec<Value>),
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Boolean(value)
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Value::Integer(value)
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Value::Number(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::Text(value.into())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::Text(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(values: Vec<Value>) -> Self {
        Value::List(values)
    }
}

/// The properties available for an element. Which user-defined ones are depends on
/// the element's classification.
pub fn definitions(element: Guid) -> Result<Vec<Definition>> {
    #[cfg(archicad_native)]
    {
        let found = bridge::ffi::arc_property_definitions(&element)?;
        Ok(found.into_iter().map(Definition::from).collect())
    }
    #[cfg(not(archicad_native))]
    Err(Error::NoHost)
}

/// The property of an element with this group and name.
pub fn find(element: Guid, group: &str, name: &str) -> Result<Definition> {
    pick(definitions(element)?, group, name)
}

fn pick(definitions: Vec<Definition>, group: &str, name: &str) -> Result<Definition> {
    definitions
        .into_iter()
        .find(|d| d.group == group && d.name == name)
        .ok_or_else(|| Error::Other(format!("the element has no property \"{group} / {name}\"")))
}

/// The value of a property on an element. `None` when it has none: the property is not
/// available for the element, cannot be evaluated, or is set to "undefined".
pub fn get(element: Guid, property: Guid) -> Result<Option<Value>> {
    #[cfg(archicad_native)]
    {
        let reading = bridge::ffi::arc_property_get(&element, &property)?;
        let mut values = reading.values.into_iter().map(Value::from);
        Ok(if reading.list {
            // An empty list and no value look the same here.
            Some(Value::List(values.collect()))
        } else {
            values.next()
        })
    }
    #[cfg(not(archicad_native))]
    Err(Error::NoHost)
}

/// The value as Archicad displays it, in the project's units. Empty when there is none.
pub fn display(element: Guid, property: Guid) -> Result<String> {
    native!(bridge::ffi::arc_property_display(&element, &property))
}

/// Sets a property on an element. Call it inside [`crate::undoable()`].
///
/// The value must have the property's type, except that an integer is accepted for a
/// number. An option is named by its displayed text, a list property takes a
/// [`Value::List`].
pub fn set(element: Guid, property: Guid, value: impl Into<Value>) -> Result<()> {
    #[cfg(archicad_native)]
    {
        let (list, values) = match value.into() {
            Value::List(values) => (true, values),
            single => (false, vec![single]),
        };
        let values = values
            .into_iter()
            .map(bridge::ffi::PropertyValueRaw::try_from)
            .collect::<Result<Vec<_>>>()?;
        native!(bridge::ffi::arc_property_set(
            &element, &property, list, &values
        ))
    }
    #[cfg(not(archicad_native))]
    Err(Error::NoHost)
}

#[cfg(archicad_native)]
impl From<bridge::ffi::PropertyDefinitionRaw> for Definition {
    fn from(raw: bridge::ffi::PropertyDefinitionRaw) -> Self {
        use bridge::ffi::PropertyKind;
        Definition {
            id: raw.id,
            group: raw.group,
            name: raw.name,
            value_type: match raw.kind {
                PropertyKind::Boolean => ValueType::Boolean,
                PropertyKind::Integer => ValueType::Integer,
                PropertyKind::Number => ValueType::Number,
                PropertyKind::Text => ValueType::Text,
                _ => ValueType::Other,
            },
            list: raw.list,
            choice: raw.choice,
            choices: raw.choices,
            editable: raw.editable,
            built_in: raw.built_in,
        }
    }
}

#[cfg(archicad_native)]
impl From<bridge::ffi::PropertyValueRaw> for Value {
    fn from(raw: bridge::ffi::PropertyValueRaw) -> Self {
        use bridge::ffi::PropertyKind;
        match raw.kind {
            PropertyKind::Boolean => Value::Boolean(raw.boolean),
            PropertyKind::Integer => Value::Integer(raw.integer),
            PropertyKind::Number => Value::Number(raw.number),
            _ => Value::Text(raw.text),
        }
    }
}

#[cfg(archicad_native)]
impl TryFrom<Value> for bridge::ffi::PropertyValueRaw {
    type Error = Error;

    fn try_from(value: Value) -> Result<Self> {
        use bridge::ffi::PropertyKind;
        let mut raw = Self {
            kind: PropertyKind::Other,
            boolean: false,
            integer: 0,
            number: 0.0,
            text: String::new(),
        };
        match value {
            Value::Boolean(v) => (raw.kind, raw.boolean) = (PropertyKind::Boolean, v),
            Value::Integer(v) => (raw.kind, raw.integer) = (PropertyKind::Integer, v),
            Value::Number(v) => (raw.kind, raw.number) = (PropertyKind::Number, v),
            Value::Text(v) => (raw.kind, raw.text) = (PropertyKind::Text, v),
            Value::List(_) => return Err(Error::Other("lists cannot be nested".into())),
        }
        Ok(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(group: &str, name: &str) -> Definition {
        Definition {
            id: Guid::NULL,
            group: group.into(),
            name: name.into(),
            value_type: ValueType::Text,
            list: false,
            choice: false,
            choices: Vec::new(),
            editable: true,
            built_in: false,
        }
    }

    #[test]
    fn properties_are_picked_by_group_and_name() {
        let all = vec![definition("A", "x"), definition("B", "x")];
        assert_eq!(pick(all.clone(), "B", "x").unwrap().group, "B");
        assert!(pick(all, "B", "y").is_err());
    }

    #[test]
    fn values_come_from_rust_types() {
        assert_eq!(Value::from(true), Value::Boolean(true));
        assert_eq!(Value::from(2), Value::Integer(2));
        assert_eq!(Value::from(2.0), Value::Number(2.0));
        assert_eq!(Value::from("a"), Value::Text("a".into()));
    }

    #[test]
    fn calls_outside_archicad_fail_cleanly() {
        if cfg!(not(archicad_native)) {
            assert_eq!(definitions(Guid::NULL), Err(Error::NoHost));
            assert_eq!(set(Guid::NULL, Guid::NULL, 1), Err(Error::NoHost));
        }
    }
}

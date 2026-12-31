//! The library part (GDL) parameters of placed objects, lamps, windows, doors and skylights.
//!
//! Parameters are addressed by their GDL name, such as `gs_frame_pen` or `ZZYZX`, in any
//! case. The width and depth (or height), `A` and `B`, are settings of the element: change
//! them with [`Resize`](crate::element::Resize) or [`OpeningChange`](crate::element::OpeningChange).
//!
//! ```no_run
//! use archicad::gdl::{self, Value};
//!
//! fn raise(object: archicad::Guid) -> archicad::Result<()> {
//!     for parameter in gdl::parameters(object)? {
//!         archicad::report!("{} = {:?}", parameter.name, parameter.value);
//!     }
//!     archicad::undoable("Set height", || {
//!         gdl::set_parameters(object, &[("ZZYZX", Value::Number(1.2))])
//!     })
//! }
//! ```

#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Guid, Result};

/// The longest text Archicad keeps in a parameter, in UTF-16 units.
const MAX_TEXT: usize = 255;
/// Far more than any library part has, so that a wrong call cannot exhaust Archicad.
const MAX_ITEMS: usize = 10_000;

/// What a parameter holds, as the library part declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Integer,
    /// In metres.
    Length,
    /// In radians.
    Angle,
    Real,
    LightSwitch,
    ColorComponent,
    Intensity,
    /// An attribute index, like the other attribute kinds below.
    LineType,
    Surface,
    Fill,
    /// A pen number.
    Pen,
    Text,
    Boolean,
    BuildingMaterial,
    Profile,
}

/// The value of a parameter.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// For [`Kind::Length`], [`Kind::Angle`], [`Kind::Real`], [`Kind::ColorComponent`] and
    /// [`Kind::Intensity`].
    Number(f64),
    /// For [`Kind::Integer`], [`Kind::Pen`] and the attribute kinds.
    Integer(i32),
    /// For [`Kind::Boolean`] and [`Kind::LightSwitch`].
    Boolean(bool),
    /// For [`Kind::Text`].
    Text(String),
    /// A one-dimensional array. Setting it may change its length.
    Array(Vec<Value>),
    /// The rows of a two-dimensional array. Setting it may change the number of rows, not of
    /// columns.
    Table(Vec<Vec<Value>>),
}

/// One parameter of a placed element.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    /// The GDL variable name.
    pub name: String,
    /// The description shown in the settings dialog.
    pub label: String,
    pub kind: Kind,
    pub value: Value,
    /// Not shown in the settings dialog.
    pub hidden: bool,
}

impl Kind {
    /// From an `API_AddParID`.
    #[cfg_attr(not(archicad_native), allow(dead_code))]
    fn from_id(id: i32) -> Option<Self> {
        Some(match id {
            1 => Self::Integer,
            2 => Self::Length,
            3 => Self::Angle,
            4 => Self::Real,
            5 => Self::LightSwitch,
            6 => Self::ColorComponent,
            7 => Self::Intensity,
            8 => Self::LineType,
            9 => Self::Surface,
            10 => Self::Fill,
            11 => Self::Pen,
            12 => Self::Text,
            13 => Self::Boolean,
            16 => Self::BuildingMaterial,
            17 => Self::Profile,
            _ => return None,
        })
    }

    /// Checks a single value and turns it into how Archicad stores it: a number, or a text.
    /// `old` is the current number: what an element already has is always accepted.
    fn store(self, name: &str, value: &Value, old: Option<f64>) -> Result<Stored> {
        let wrong = |expected: &str| {
            Error::Other(format!(
                "parameter \"{name}\" is of kind {self:?} and takes {expected}, not {value:?}"
            ))
        };
        match self {
            Self::Length | Self::Angle | Self::Real | Self::ColorComponent | Self::Intensity => {
                match *value {
                    Value::Number(v) if v.is_finite() && v.abs() <= 1e9 => Ok(Stored::Number(v)),
                    Value::Integer(v) => Ok(Stored::Number(f64::from(v))),
                    _ => Err(wrong("a finite number of a sensible size")),
                }
            }
            Self::Integer
            | Self::LineType
            | Self::Surface
            | Self::Fill
            | Self::Pen
            | Self::BuildingMaterial
            | Self::Profile => {
                let Value::Integer(v) = *value else {
                    return Err(wrong("an integer"));
                };
                let number = f64::from(v);
                let fits = match self {
                    Self::Integer => true,
                    Self::Pen => (-1..=255).contains(&v),
                    _ => v >= 0,
                };
                if fits || old == Some(number) {
                    Ok(Stored::Number(number))
                } else {
                    Err(wrong("a pen from -1 to 255 or an attribute index from 0"))
                }
            }
            Self::Boolean | Self::LightSwitch => match *value {
                Value::Boolean(v) => Ok(Stored::Number(f64::from(u8::from(v)))),
                _ => Err(wrong("a boolean")),
            },
            Self::Text => match value {
                Value::Text(text)
                    if !text.contains('\0') && text.encode_utf16().count() <= MAX_TEXT =>
                {
                    Ok(Stored::Text(text.clone()))
                }
                _ => Err(wrong("a text of at most 255 characters without NUL")),
            },
        }
    }
}

#[derive(Debug, PartialEq)]
enum Stored {
    Number(f64),
    Text(String),
}

/// A checked new value in the form the bridge takes.
#[derive(Debug, PartialEq)]
#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Change {
    name: String,
    array: bool,
    rows: i32,
    numbers: Vec<f64>,
    texts: Vec<String>,
}

/// Checks a new value against the parameter it is for.
fn change(parameter: &Parameter, value: &Value) -> Result<Change> {
    let name = &parameter.name;
    let shape = || {
        Error::Other(format!(
            "parameter \"{name}\": the value does not have the shape of {:?}",
            parameter.value
        ))
    };
    let (array, rows, items): (bool, usize, Vec<&Value>) = match (&parameter.value, value) {
        (Value::Array(_), Value::Array(items)) => (true, items.len(), items.iter().collect()),
        (Value::Table(old), Value::Table(rows)) => {
            let columns = old.first().map_or(0, Vec::len);
            if columns == 0 || rows.iter().any(|row| row.len() != columns) {
                return Err(Error::Other(format!(
                    "parameter \"{name}\" takes rows of {columns} values each"
                )));
            }
            (true, rows.len(), rows.iter().flatten().collect())
        }
        (Value::Array(_) | Value::Table(_), _) | (_, Value::Array(_) | Value::Table(_)) => {
            return Err(shape());
        }
        _ => (false, 1, vec![value]),
    };
    if items.is_empty() || items.len() > MAX_ITEMS {
        return Err(Error::Other(format!(
            "parameter \"{name}\" takes 1 to {MAX_ITEMS} values"
        )));
    }
    let old: Vec<&Value> = match &parameter.value {
        Value::Array(items) => items.iter().collect(),
        Value::Table(rows) => rows.iter().flatten().collect(),
        value => vec![value],
    };
    let mut out = Change {
        name: name.clone(),
        array,
        rows: i32::try_from(rows).map_err(|_| shape())?,
        numbers: Vec::new(),
        texts: Vec::new(),
    };
    for (i, item) in items.into_iter().enumerate() {
        let old = match old.get(i) {
            Some(Value::Integer(v)) => Some(f64::from(*v)),
            _ => None,
        };
        match parameter.kind.store(name, item, old)? {
            Stored::Number(v) => out.numbers.push(v),
            Stored::Text(v) => out.texts.push(v),
        }
    }
    Ok(out)
}

/// Matches the new values to the element's parameters and checks all of them.
fn changes(parameters: &[Parameter], values: &[(&str, Value)]) -> Result<Vec<Change>> {
    let mut out: Vec<Change> = Vec::with_capacity(values.len());
    for (name, value) in values {
        if name.eq_ignore_ascii_case("A") || name.eq_ignore_ascii_case("B") {
            return Err(Error::Other(
                "A and B are the size of the element: use element::Resize or OpeningChange".into(),
            ));
        }
        let parameter = parameters
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::Other(format!("there is no parameter \"{name}\"")))?;
        if out.iter().any(|c| c.name == parameter.name) {
            return Err(Error::Other(format!("parameter \"{name}\" is given twice")));
        }
        out.push(change(parameter, value)?);
    }
    Ok(out)
}

#[cfg(archicad_native)]
fn parameter(raw: ffi::ArcGdlParameter) -> Option<Parameter> {
    let kind = Kind::from_id(raw.kind)?;
    let items: Vec<Value> = if kind == Kind::Text {
        raw.texts.into_iter().map(Value::Text).collect()
    } else {
        raw.numbers
            .into_iter()
            .map(|v| match kind {
                Kind::Length
                | Kind::Angle
                | Kind::Real
                | Kind::ColorComponent
                | Kind::Intensity => Value::Number(v),
                Kind::Boolean | Kind::LightSwitch => Value::Boolean(v != 0.0),
                // Archicad keeps every number as a double.
                _ => Value::Integer(v.round() as i32),
            })
            .collect()
    };
    let value = if !raw.array {
        items.into_iter().next()?
    } else if raw.columns == 1 {
        Value::Array(items)
    } else {
        let columns = usize::try_from(raw.columns).ok()?.max(1);
        Value::Table(items.chunks(columns).map(<[Value]>::to_vec).collect())
    };
    Some(Parameter {
        name: raw.name,
        label: raw.label,
        kind,
        value,
        hidden: raw.hidden,
    })
}

/// The parameters of an object, lamp, window, door or skylight, in the library part's order.
/// Titles, separators and dictionaries are left out.
pub fn parameters(guid: Guid) -> Result<Vec<Parameter>> {
    #[cfg(archicad_native)]
    {
        let raw = ffi::arc_gdl_parameters(&guid)?;
        Ok(raw.into_iter().filter_map(parameter).collect())
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

/// Sets parameters of an object, lamp, window, door or skylight, all or none. Call it inside
/// [`crate::undoable()`] and return its error from there, so that the step is rolled back.
///
/// Unknown names, values of the wrong type and values the library part does not keep are
/// errors. The parameter script runs after each simple value, in the order given. Needs
/// Archicad 27 or later.
pub fn set_parameters(guid: Guid, values: &[(&str, Value)]) -> Result<()> {
    let checked = changes(&parameters(guid)?, values)?;
    if checked.is_empty() {
        return Ok(());
    }
    #[cfg(archicad_native)]
    {
        let raw: Vec<ffi::ArcGdlChange> = checked
            .into_iter()
            .map(|c| ffi::ArcGdlChange {
                name: c.name,
                array: c.array,
                rows: c.rows,
                numbers: c.numbers,
                texts: c.texts,
            })
            .collect();
        ffi::arc_gdl_set(&guid, &raw).map_err(Error::from)
    }
    #[cfg(not(archicad_native))]
    {
        Err(Error::NoHost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parameter(name: &str, kind: Kind, value: Value) -> Parameter {
        Parameter {
            name: name.into(),
            label: String::new(),
            kind,
            value,
            hidden: false,
        }
    }

    #[test]
    fn names_and_types_are_checked() {
        let all = [
            parameter("width", Kind::Length, Value::Number(1.0)),
            parameter("pen", Kind::Pen, Value::Integer(3)),
        ];
        assert!(changes(&all, &[("WIDTH", Value::Number(2.0))]).is_ok());
        assert!(changes(&all, &[("height", Value::Number(2.0))]).is_err());
        assert!(changes(&all, &[("width", Value::Text("2".into()))]).is_err());
        assert!(changes(&all, &[("width", Value::Number(f64::NAN))]).is_err());
        assert!(changes(&all, &[("pen", Value::Integer(300))]).is_err());
        assert!(changes(&all, &[("A", Value::Number(2.0))]).is_err());
        let twice = [("pen", Value::Integer(1)), ("Pen", Value::Integer(2))];
        assert!(changes(&all, &twice).is_err());
    }

    #[test]
    fn arrays_keep_their_columns() {
        let row = vec![Value::Integer(1), Value::Integer(2)];
        let all = [parameter(
            "t",
            Kind::Integer,
            Value::Table(vec![row.clone()]),
        )];
        let two = changes(&all, &[("t", Value::Table(vec![row.clone(), row]))]).unwrap();
        assert_eq!((two[0].rows, two[0].numbers.len()), (2, 4));
        let short = Value::Table(vec![vec![Value::Integer(1)]]);
        assert!(changes(&all, &[("t", short)]).is_err());
        assert!(changes(&all, &[("t", Value::Integer(1))]).is_err());
    }
}

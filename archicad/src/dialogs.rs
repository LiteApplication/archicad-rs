//! Dialogs and palettes of your own, built in code: no resource files needed.
//!
//! A [`Dialog`] is modal: [`show`](Dialog::show) returns when the user clicks a button,
//! with what was typed.
//!
//! ```no_run
//! # fn main() -> archicad::Result<()> {
//! use archicad::dialogs::Dialog;
//!
//! let answer = Dialog::new("New wall")
//!     .text("Name", "Wall")
//!     .number("Height", 3.0)
//!     .checkbox("Flipped", false)
//!     .choice("Side", &["Left", "Right"], 0)
//!     .show()?;
//! if let Some(answer) = answer {
//!     let height = answer.number("Height").unwrap_or(3.0);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! A [`Palette`] is a small window that stays open while the user works, with buttons that
//! run Rust functions. Errors and panics in them are shown to the user.
//!
//! ```no_run
//! # fn main() -> archicad::Result<()> {
//! use archicad::dialogs::Palette;
//!
//! Palette::new("Tools")
//!     .button("Count selection", || {
//!         archicad::alert!("Selection", "{}", archicad::selection()?.len())
//!     })
//!     .show()?;
//! # Ok(())
//! # }
//! ```
//!
//! Changes to the model made by a palette button need [`crate::undoable`], as in a menu
//! command. Palettes are identified by their title. They are not reopened automatically
//! when Archicad restarts.

use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use crate::{Error, Result};

#[cfg(archicad_native)]
mod bridge;

/// What the user left in one input field of a [`Dialog`].
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A [`Dialog::text`] field.
    Text(String),
    /// A [`Dialog::number`] field.
    Number(f64),
    /// A [`Dialog::checkbox`].
    Checked(bool),
    /// A [`Dialog::choice`]: the index of the selected option, counting from 0.
    Choice(usize),
}

/// How a [`Dialog`] was closed, and the values of its fields, found by their labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    button: String,
    values: Vec<(String, Value)>,
}

impl Answer {
    /// The label of the button that was clicked.
    pub fn button(&self) -> &str {
        &self.button
    }

    /// The value of the field with this label.
    pub fn get(&self, label: &str) -> Option<&Value> {
        self.values
            .iter()
            .find(|(name, _)| name == label)
            .map(|(_, value)| value)
    }

    /// The content of a text field.
    pub fn text(&self, label: &str) -> Option<&str> {
        match self.get(label) {
            Some(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// The content of a number field.
    pub fn number(&self, label: &str) -> Option<f64> {
        match self.get(label) {
            Some(Value::Number(number)) => Some(*number),
            _ => None,
        }
    }

    /// Whether a checkbox is checked.
    pub fn checked(&self, label: &str) -> Option<bool> {
        match self.get(label) {
            Some(Value::Checked(checked)) => Some(*checked),
            _ => None,
        }
    }

    /// The index of the selected option of a choice.
    pub fn choice(&self, label: &str) -> Option<usize> {
        match self.get(label) {
            Some(Value::Choice(index)) => Some(*index),
            _ => None,
        }
    }
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
enum Field {
    Note(String),
    Input {
        label: String,
        value: Value,
        options: Vec<String>,
    },
}

/// A modal dialog with labelled input fields, from top to bottom in the order they are added.
///
/// It has the buttons "OK" and "Cancel" unless [`buttons`](Dialog::buttons) says otherwise.
#[must_use = "nothing happens until `show` is called"]
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub struct Dialog {
    title: String,
    fields: Vec<Field>,
    buttons: Vec<String>,
}

impl Dialog {
    /// An empty dialog.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            fields: Vec::new(),
            buttons: vec!["OK".to_owned(), "Cancel".to_owned()],
        }
    }

    /// A line of text without input.
    pub fn note(mut self, text: &str) -> Self {
        self.fields.push(Field::Note(text.to_owned()));
        self
    }

    /// A text field.
    pub fn text(self, label: &str, initial: &str) -> Self {
        self.input(label, Value::Text(initial.to_owned()), &[])
    }

    /// A number field. The number is shown and returned as is, without unit conversion.
    pub fn number(self, label: &str, initial: f64) -> Self {
        self.input(label, Value::Number(initial), &[])
    }

    /// A checkbox.
    pub fn checkbox(self, label: &str, initial: bool) -> Self {
        self.input(label, Value::Checked(initial), &[])
    }

    /// A pop-up list of options, with the one at index `selected` chosen.
    pub fn choice(self, label: &str, options: &[&str], selected: usize) -> Self {
        self.input(label, Value::Choice(selected), options)
    }

    /// Replaces "OK" and "Cancel". The first button is the one the Enter key clicks. When
    /// there are several, the last one cancels: it is also clicked by Escape, and makes
    /// [`show`](Dialog::show) return `None`.
    pub fn buttons(mut self, labels: &[&str]) -> Self {
        self.buttons = labels.iter().map(|&label| label.to_owned()).collect();
        self
    }

    fn input(mut self, label: &str, value: Value, options: &[&str]) -> Self {
        self.fields.push(Field::Input {
            label: label.to_owned(),
            value,
            options: options.iter().map(|&option| option.to_owned()).collect(),
        });
        self
    }

    fn check(&self) -> Result<()> {
        if self.buttons.is_empty() {
            return Err(Error::Other("a dialog needs a button".into()));
        }
        let mut seen = Vec::new();
        for field in &self.fields {
            let Field::Input {
                label,
                value,
                options,
            } = field
            else {
                continue;
            };
            if seen.contains(&label) {
                return Err(Error::Other(format!("two fields are labelled {label:?}")));
            }
            seen.push(label);
            if let Value::Choice(selected) = value
                && *selected >= options.len()
            {
                return Err(Error::Other(format!(
                    "choice {label:?} has no option {selected}"
                )));
            }
        }
        Ok(())
    }

    /// Shows the dialog and waits. Returns `None` if the user cancelled.
    pub fn show(self) -> Result<Option<Answer>> {
        self.check()?;
        #[cfg(archicad_native)]
        {
            self.run()
        }
        #[cfg(not(archicad_native))]
        {
            Err(Error::NoHost)
        }
    }

    #[cfg(archicad_native)]
    fn run(self) -> Result<Option<Answer>> {
        use bridge::ffi::ArcField;

        let mut fields: Vec<ArcField> = self
            .fields
            .iter()
            .map(|field| {
                let mut out = ArcField::default();
                match field {
                    Field::Note(text) => out.label.clone_from(text),
                    Field::Input {
                        label,
                        value,
                        options,
                    } => {
                        out.label.clone_from(label);
                        out.options.clone_from(options);
                        match value {
                            Value::Text(text) => {
                                out.kind = 1;
                                out.text.clone_from(text);
                            }
                            Value::Number(number) => {
                                out.kind = 2;
                                out.number = *number;
                            }
                            Value::Checked(checked) => {
                                out.kind = 3;
                                out.checked = *checked;
                            }
                            Value::Choice(selected) => {
                                out.kind = 4;
                                out.selected = *selected as u32;
                            }
                        }
                    }
                }
                out
            })
            .collect();

        let clicked = bridge::ffi::arc_dialogs_modal(&self.title, &mut fields, &self.buttons)?;
        let Ok(clicked) = usize::try_from(clicked) else {
            return Ok(None);
        };
        if self.buttons.len() > 1 && clicked + 1 == self.buttons.len() {
            return Ok(None);
        }
        let values = fields
            .into_iter()
            .filter_map(|field| {
                let value = match field.kind {
                    1 => Value::Text(field.text),
                    2 => Value::Number(field.number),
                    3 => Value::Checked(field.checked),
                    4 => Value::Choice(field.selected as usize),
                    _ => return None,
                };
                Some((field.label, value))
            })
            .collect();
        Ok(Some(Answer {
            button: self.buttons.get(clicked).cloned().unwrap_or_default(),
            values,
        }))
    }
}

type Callback = Rc<RefCell<Box<dyn FnMut() -> Result<()>>>>;

thread_local! {
    // The functions behind the buttons of each palette. Archicad's main thread only.
    static PALETTES: RefCell<HashMap<i32, Vec<Callback>>> = RefCell::new(HashMap::new());
}

/// A modeless window with a column of buttons.
#[must_use = "nothing happens until `show` is called"]
#[cfg_attr(not(archicad_native), allow(dead_code))]
pub struct Palette {
    title: String,
    labels: Vec<String>,
    callbacks: Vec<Callback>,
}

impl Palette {
    /// A palette without buttons yet.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            labels: Vec::new(),
            callbacks: Vec::new(),
        }
    }

    /// A button, and what it runs.
    pub fn button(mut self, label: &str, on_click: impl FnMut() -> Result<()> + 'static) -> Self {
        self.labels.push(label.to_owned());
        self.callbacks
            .push(Rc::new(RefCell::new(Box::new(on_click))));
        self
    }

    /// Opens the palette, or shows it again if it was closed. A palette with the same title
    /// must have the same button labels; its functions are replaced by these.
    pub fn show(self) -> Result<()> {
        if self.labels.is_empty() {
            return Err(Error::Other("a palette needs a button".into()));
        }
        #[cfg(archicad_native)]
        {
            let id = bridge::ffi::arc_dialogs_palette(&self.title, &self.labels)?;
            // The old functions are dropped outside the borrow.
            let old = PALETTES.with(|p| p.borrow_mut().insert(id, self.callbacks));
            drop(old);
            Ok(())
        }
        #[cfg(not(archicad_native))]
        {
            Err(Error::NoHost)
        }
    }
}

/// Hides the palette with this title, if it is open.
pub fn hide_palette(title: &str) -> Result<()> {
    native!(bridge::ffi::arc_dialogs_hide(title))
}

/// A palette button was clicked.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn arc_dialogs_click(id: i32, button: usize) {
    let callback = PALETTES.with(|p| p.borrow().get(&id).and_then(|b| b.get(button).cloned()));
    let Some(callback) = callback else {
        return;
    };
    // Clicked again while it is still running, from a dialog it opened for instance.
    let Ok(mut callback) = callback.try_borrow_mut() else {
        return;
    };
    let error = match catch_unwind(AssertUnwindSafe(|| (*callback)())) {
        Ok(Ok(())) => return,
        Ok(Err(e)) => e,
        Err(panic) => Error::Other(
            panic
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".into()),
        ),
    };
    let _ = crate::alert("Add-on error", &error.to_string());
}

/// Closes all palettes, before the add-on is unloaded.
pub(crate) fn shutdown() {
    #[cfg(archicad_native)]
    let _ = bridge::ffi::arc_dialogs_close_all();
    let old = PALETTES.with(|p| p.take());
    drop(old);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_found_by_label() {
        let answer = Answer {
            button: "OK".into(),
            values: vec![("Height".into(), Value::Number(3.0))],
        };
        assert_eq!(answer.number("Height"), Some(3.0));
        assert_eq!(answer.text("Height"), None);
        assert_eq!(answer.get("Width"), None);
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(Dialog::new("x").buttons(&[]).check().is_err());
        assert!(Dialog::new("x").choice("a", &["b"], 1).check().is_err());
        assert!(
            Dialog::new("x")
                .text("a", "")
                .number("a", 1.0)
                .check()
                .is_err()
        );
        assert!(Dialog::new("x").note("a").text("a", "").check().is_ok());
    }
}

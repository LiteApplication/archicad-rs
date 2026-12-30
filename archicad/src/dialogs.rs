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
//! Fields can be text, numbers, checkboxes, pop-ups, radio buttons and lists with one or
//! several selected rows. [`on_change`](Dialog::on_change) lets the dialog react while the
//! user types and clicks:
//!
//! ```no_run
//! # fn main() -> archicad::Result<()> {
//! use archicad::dialogs::Dialog;
//!
//! let answer = Dialog::new("Walls")
//!     .radio("Shape", &["Straight", "Square"], 0)
//!     .number("Width", 4.0)
//!     .multi_list("Stories", &["Ground", "First", "Second"], &[0])
//!     .on_change(|form| {
//!         let square = form.choice("Shape") == Some(1);
//!         form.set_enabled("Width", square)
//!     })
//!     .show()?;
//! if let Some(answer) = answer {
//!     let stories = answer.selected("Stories").unwrap_or_default();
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

use std::any::Any;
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
    /// A [`Dialog::choice`], [`Dialog::radio`] or [`Dialog::list`]: the index of the
    /// selected option, counting from 0.
    Choice(usize),
}

/// How a [`Dialog`] was closed, and the values of its fields, found by their labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    button: String,
    values: Vec<(String, Value)>,
    // The selected rows of the lists. Not a `Value`, to keep that enum unchanged.
    selections: Vec<(String, Vec<usize>)>,
}

impl Answer {
    /// The label of the button that was clicked.
    pub fn button(&self) -> &str {
        &self.button
    }

    /// The value of the field with this label. A [`Dialog::multi_list`] has no [`Value`]
    /// (use [`selected`](Answer::selected)), nor has a list with nothing selected.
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

    /// The index of the selected option of a choice, radio group or single selection list.
    pub fn choice(&self, label: &str) -> Option<usize> {
        match self.get(label) {
            Some(Value::Choice(index)) => Some(*index),
            _ => None,
        }
    }

    /// The indices of the selected rows of a [`Dialog::list`] or [`Dialog::multi_list`],
    /// in increasing order.
    pub fn selected(&self, label: &str) -> Option<&[usize]> {
        self.selections
            .iter()
            .find(|(name, _)| name == label)
            .map(|(_, rows)| rows.as_slice())
    }
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
enum Control {
    Text(String),
    Number(f64),
    Checkbox(bool),
    PopUp(usize),
    Radio(usize),
    // At most one row.
    List(Vec<usize>),
    MultiList(Vec<usize>),
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Input {
    label: String,
    control: Control,
    options: Vec<String>,
    enabled: bool,
    // Set by a change callback, not yet shown.
    dirty: bool,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
enum Field {
    Note(String),
    Input(Input),
}

fn inputs(fields: &[Field]) -> impl Iterator<Item = &Input> {
    fields.iter().filter_map(|field| match field {
        Field::Input(input) => Some(input),
        Field::Note(_) => None,
    })
}

impl Input {
    fn value(&self) -> Option<Value> {
        Some(match &self.control {
            Control::Text(text) => Value::Text(text.clone()),
            Control::Number(number) => Value::Number(*number),
            Control::Checkbox(checked) => Value::Checked(*checked),
            Control::PopUp(index) | Control::Radio(index) => Value::Choice(*index),
            Control::List(rows) => Value::Choice(*rows.first()?),
            Control::MultiList(_) => return None,
        })
    }

    fn rows(&self) -> Option<&[usize]> {
        match &self.control {
            Control::List(rows) | Control::MultiList(rows) => Some(rows),
            _ => None,
        }
    }
}

/// The fields of an open [`Dialog`], as seen by [`Dialog::on_change`].
///
/// Fields are found by their labels. The setters fail if there is no such field, if it is of
/// another kind, or if an index is out of range.
pub struct Form<'a> {
    changed: Option<usize>,
    fields: &'a mut [Field],
}

impl Form<'_> {
    /// The label of the field the user just changed; `None` when the dialog is opening.
    pub fn changed(&self) -> Option<&str> {
        match self.fields.get(self.changed?)? {
            Field::Input(input) => Some(&input.label),
            Field::Note(_) => None,
        }
    }

    fn input(&self, label: &str) -> Option<&Input> {
        inputs(self.fields).find(|input| input.label == label)
    }

    /// Like [`Answer::get`].
    pub fn get(&self, label: &str) -> Option<Value> {
        self.input(label)?.value()
    }

    /// The content of a text field.
    pub fn text(&self, label: &str) -> Option<&str> {
        match &self.input(label)?.control {
            Control::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The content of a number field.
    pub fn number(&self, label: &str) -> Option<f64> {
        match self.get(label)? {
            Value::Number(number) => Some(number),
            _ => None,
        }
    }

    /// Whether a checkbox is checked.
    pub fn checked(&self, label: &str) -> Option<bool> {
        match self.get(label)? {
            Value::Checked(checked) => Some(checked),
            _ => None,
        }
    }

    /// The index of the selected option of a choice, radio group or single selection list.
    pub fn choice(&self, label: &str) -> Option<usize> {
        match self.get(label)? {
            Value::Choice(index) => Some(index),
            _ => None,
        }
    }

    /// The selected rows of a list.
    pub fn selected(&self, label: &str) -> Option<&[usize]> {
        self.input(label)?.rows()
    }

    fn update(&mut self, label: &str, change: impl FnOnce(&mut Input) -> bool) -> Result<()> {
        let input = self.fields.iter_mut().find_map(|field| match field {
            Field::Input(input) if input.label == label => Some(input),
            _ => None,
        });
        let Some(input) = input else {
            return Err(Error::Other(format!("no field is labelled {label:?}")));
        };
        if !change(input) {
            return Err(Error::Other(format!(
                "field {label:?} cannot take this value"
            )));
        }
        input.dirty = true;
        Ok(())
    }

    /// Replaces the content of a text field.
    pub fn set_text(&mut self, label: &str, text: &str) -> Result<()> {
        self.update(label, |input| match &mut input.control {
            Control::Text(old) => {
                text.clone_into(old);
                true
            }
            _ => false,
        })
    }

    /// Replaces the content of a number field.
    pub fn set_number(&mut self, label: &str, number: f64) -> Result<()> {
        self.update(label, |input| match &mut input.control {
            Control::Number(old) => {
                *old = number;
                true
            }
            _ => false,
        })
    }

    /// Checks or unchecks a checkbox.
    pub fn set_checked(&mut self, label: &str, checked: bool) -> Result<()> {
        self.update(label, |input| match &mut input.control {
            Control::Checkbox(old) => {
                *old = checked;
                true
            }
            _ => false,
        })
    }

    /// Selects an option of a choice, radio group or single selection list.
    pub fn set_choice(&mut self, label: &str, index: usize) -> Result<()> {
        self.update(label, |input| {
            if index >= input.options.len() {
                return false;
            }
            match &mut input.control {
                Control::PopUp(old) | Control::Radio(old) => *old = index,
                Control::List(rows) => *rows = vec![index],
                _ => return false,
            }
            true
        })
    }

    /// Selects exactly these rows of a list; none of them if `rows` is empty. A single
    /// selection list takes one row at most.
    pub fn set_selected(&mut self, label: &str, rows: &[usize]) -> Result<()> {
        let mut rows = rows.to_vec();
        rows.sort_unstable();
        rows.dedup();
        self.update(label, |input| {
            if rows.iter().any(|&row| row >= input.options.len()) {
                return false;
            }
            match &mut input.control {
                Control::List(old) if rows.len() <= 1 => *old = rows,
                Control::MultiList(old) => *old = rows,
                _ => return false,
            }
            true
        })
    }

    /// Enables a field, or greys it out. Its value is still part of the [`Answer`].
    pub fn set_enabled(&mut self, label: &str, enabled: bool) -> Result<()> {
        self.update(label, |input| {
            input.enabled = enabled;
            true
        })
    }
}

type Change = Box<dyn FnMut(&mut Form<'_>) -> Result<()>>;

// What an open dialog keeps on the Rust side.
#[cfg_attr(not(archicad_native), allow(dead_code))]
struct ArcHandler {
    fields: Vec<Field>,
    on_change: Option<Change>,
    error: Option<Error>,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
impl ArcHandler {
    // Runs the change callback. False if it failed: the dialog then closes.
    fn notify(&mut self, changed: Option<usize>) -> bool {
        let Some(on_change) = &mut self.on_change else {
            return true;
        };
        let mut form = Form {
            changed,
            fields: &mut self.fields,
        };
        match catch_unwind(AssertUnwindSafe(|| on_change(&mut form))) {
            Ok(Ok(())) => true,
            Ok(Err(e)) => {
                self.error = Some(e);
                false
            }
            Err(panic) => {
                self.error = Some(panic_error(panic.as_ref()));
                false
            }
        }
    }

    fn answer(&self, button: String) -> Answer {
        Answer {
            button,
            values: inputs(&self.fields)
                .filter_map(|input| Some((input.label.clone(), input.value()?)))
                .collect(),
            selections: inputs(&self.fields)
                .filter_map(|input| Some((input.label.clone(), input.rows()?.to_vec())))
                .collect(),
        }
    }
}

fn panic_error(panic: &(dyn Any + Send)) -> Error {
    Error::Other(
        panic
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into()),
    )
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
    on_change: Option<Change>,
}

impl Dialog {
    /// An empty dialog.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            fields: Vec::new(),
            buttons: vec!["OK".to_owned(), "Cancel".to_owned()],
            on_change: None,
        }
    }

    /// A line of text without input. Long text wraps.
    pub fn note(mut self, text: &str) -> Self {
        self.fields.push(Field::Note(text.to_owned()));
        self
    }

    /// A text field.
    pub fn text(self, label: &str, initial: &str) -> Self {
        self.input(label, Control::Text(initial.to_owned()), &[])
    }

    /// A number field. The number is shown and returned as is, without unit conversion.
    pub fn number(self, label: &str, initial: f64) -> Self {
        self.input(label, Control::Number(initial), &[])
    }

    /// A checkbox.
    pub fn checkbox(self, label: &str, initial: bool) -> Self {
        self.input(label, Control::Checkbox(initial), &[])
    }

    /// A pop-up list of options, with the one at index `selected` chosen.
    pub fn choice(self, label: &str, options: &[&str], selected: usize) -> Self {
        self.input(label, Control::PopUp(selected), options)
    }

    /// A group of radio buttons, one below the other, with the one at index `selected` chosen.
    pub fn radio(self, label: &str, options: &[&str], selected: usize) -> Self {
        self.input(label, Control::Radio(selected), options)
    }

    /// A scrolling list of rows of which one can be selected, initially the one at index
    /// `selected`.
    pub fn list(self, label: &str, rows: &[&str], selected: usize) -> Self {
        self.input(label, Control::List(vec![selected]), rows)
    }

    /// A scrolling list of rows of which any number can be selected, initially those at the
    /// indices `selected`. Read them with [`Answer::selected`].
    pub fn multi_list(self, label: &str, rows: &[&str], selected: &[usize]) -> Self {
        let mut selected = selected.to_vec();
        selected.sort_unstable();
        selected.dedup();
        self.input(label, Control::MultiList(selected), rows)
    }

    /// Runs `on_change` once as the dialog opens, then each time the user changes a field, so
    /// that the dialog can react: see [`Form`]. A text field reports every edit, a number
    /// field reports when its value is entered. Changes made through the [`Form`] do not run it
    /// again. If it fails or panics, the dialog closes and [`show`](Dialog::show) returns the
    /// error. A second call replaces the first function.
    pub fn on_change(
        mut self,
        on_change: impl FnMut(&mut Form<'_>) -> Result<()> + 'static,
    ) -> Self {
        self.on_change = Some(Box::new(on_change));
        self
    }

    /// Replaces "OK" and "Cancel". The first button is the one the Enter key clicks. When
    /// there are several, the last one cancels: it is also clicked by Escape, and makes
    /// [`show`](Dialog::show) return `None`.
    pub fn buttons(mut self, labels: &[&str]) -> Self {
        self.buttons = labels.iter().map(|&label| label.to_owned()).collect();
        self
    }

    fn input(mut self, label: &str, control: Control, options: &[&str]) -> Self {
        self.fields.push(Field::Input(Input {
            label: label.to_owned(),
            control,
            options: options.iter().map(|&option| option.to_owned()).collect(),
            enabled: true,
            dirty: false,
        }));
        self
    }

    fn check(&self) -> Result<()> {
        if self.buttons.is_empty() {
            return Err(Error::Other("a dialog needs a button".into()));
        }
        let mut seen = Vec::new();
        for input in inputs(&self.fields) {
            let label = &input.label;
            if seen.contains(&label) {
                return Err(Error::Other(format!("two fields are labelled {label:?}")));
            }
            seen.push(label);
            let missing = match &input.control {
                Control::PopUp(index) | Control::Radio(index) => {
                    Some(*index).filter(|&i| i >= input.options.len())
                }
                Control::List(rows) | Control::MultiList(rows) => {
                    rows.iter().copied().find(|&i| i >= input.options.len())
                }
                _ => None,
            };
            if let Some(index) = missing {
                return Err(Error::Other(format!(
                    "field {label:?} has no option {index}"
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
        let watch = self.on_change.is_some();
        let mut handler = ArcHandler {
            fields: self.fields,
            on_change: self.on_change,
            error: None,
        };
        let mut fields: Vec<_> = handler.fields.iter().map(bridge::encode).collect();

        let clicked = bridge::ffi::arc_dialogs_modal(
            &self.title,
            &mut fields,
            &self.buttons,
            &mut handler,
            watch,
        );
        if let Some(error) = handler.error.take() {
            return Err(error);
        }
        let Ok(clicked) = usize::try_from(clicked?) else {
            return Ok(None);
        };
        if self.buttons.len() > 1 && clicked + 1 == self.buttons.len() {
            return Ok(None);
        }
        bridge::decode(&mut handler.fields, &fields);
        let button = self.buttons.get(clicked).cloned().unwrap_or_default();
        Ok(Some(handler.answer(button)))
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
        Err(panic) => panic_error(panic.as_ref()),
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
            selections: Vec::new(),
        };
        assert_eq!(answer.number("Height"), Some(3.0));
        assert_eq!(answer.text("Height"), None);
        assert_eq!(answer.get("Width"), None);
    }

    #[test]
    fn change_callbacks_edit_the_form() {
        let dialog = Dialog::new("x")
            .radio("shape", &["a", "b"], 1)
            .multi_list("rows", &["a", "b", "c"], &[2, 0, 2])
            .list("one", &["a", "b"], 0)
            .on_change(|form| {
                assert_eq!(form.changed(), Some("shape"));
                assert!(form.set_choice("shape", 2).is_err());
                assert!(form.set_selected("one", &[0, 1]).is_err());
                assert!(form.set_text("shape", "").is_err());
                form.set_selected("one", &[])
            });
        assert!(dialog.check().is_ok());
        let mut handler = ArcHandler {
            fields: dialog.fields,
            on_change: dialog.on_change,
            error: None,
        };
        assert!(handler.notify(Some(0)));
        let answer = handler.answer("OK".into());
        assert_eq!(answer.choice("shape"), Some(1));
        assert_eq!(answer.selected("rows"), Some(&[0, 2][..]));
        assert_eq!(answer.get("rows"), None);
        assert_eq!(answer.selected("one"), Some(&[][..]));
        assert_eq!(answer.choice("one"), None);
    }

    #[test]
    fn mistakes_are_reported() {
        assert!(Dialog::new("x").buttons(&[]).check().is_err());
        assert!(Dialog::new("x").choice("a", &["b"], 1).check().is_err());
        assert!(Dialog::new("x").radio("a", &[], 0).check().is_err());
        assert!(Dialog::new("x").list("a", &["b"], 1).check().is_err());
        assert!(
            Dialog::new("x")
                .multi_list("a", &["b"], &[1])
                .check()
                .is_err()
        );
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

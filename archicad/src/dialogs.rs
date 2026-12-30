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
//! Fields can be text, numbers, checkboxes, pop-ups, radio buttons, lists with one or
//! several selected rows, [tables](Dialog::table) with column headers and
//! [trees](Dialog::tree), also with [checkboxes](Dialog::check_tree). The columns of a table can
//! be [sortable](Dialog::sortable), and rows and items can have [icons](Dialog::icons).
//! Long dialogs can be split into [tabs](Dialog::tab):
//!
//! ```no_run
//! # fn main() -> archicad::Result<()> {
//! use archicad::dialogs::Dialog;
//!
//! let answer = Dialog::new("Report")
//!     .text("Title", "Walls")
//!     .tab("Rows")
//!     .table(
//!         "Wall",
//!         &["Name", "Height"],
//!         &[&["W-1", "3.0"], &["W-2", "2.7"]],
//!         0,
//!     )
//!     .tab("Layers")
//!     .tree(
//!         "Layer",
//!         &[(0, "Structure"), (1, "Walls"), (1, "Slabs"), (0, "Annotations")],
//!         Some(1),
//!     )
//!     .show()?;
//! if let Some(answer) = answer {
//!     let row = answer.choice("Wall");
//!     let layer = answer.choice("Layer");
//! }
//! # Ok(())
//! # }
//! ```
//!
//! [`on_change`](Dialog::on_change) lets the dialog react while the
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
//! Changes to the model made by a palette button need [`undoable()`](crate::undoable()), as in a menu
//! command. Palettes are identified by their title. They are not reopened automatically
//! when Archicad restarts.
//!
//! The user can dock a palette by dragging it to the edge of the Archicad window, unless
//! [`dockable(false)`](Palette::dockable) says otherwise. Make it
//! [`resizable`](Palette::resizable) so that its buttons fill the width of the dock.
//! [`set_palette_docked`] and [`palette_is_docked`] do the same from code.
//!
//! A [`PetPalette`] is Archicad's small palette of icons to pick a method from.
//!
//! # Icons
//!
//! Declare SVG files in Cargo.toml, with a path from the package's folder, and refer to them by
//! name. `cargo archicad` compiles them into the add-on. `size` is in pixels and defaults to 16,
//! which fits lists and trees; a pet palette needs 22.
//!
//! ```toml
//! [package.metadata.archicad]
//! icons = [
//!     { name = "room", file = "icons/room.svg" },
//!     { name = "line", file = "icons/line.svg", size = 22 },
//! ]
//! ```

use std::any::Any;
use std::cell::RefCell;
use std::cmp::Ordering;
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
    /// A [`Dialog::choice`], [`Dialog::radio`], [`Dialog::list`], [`Dialog::table`] or
    /// [`Dialog::tree`]: the index of the selected option, row or item, counting from 0.
    Choice(usize),
}

/// How a [`Dialog`] was closed, and the values of its fields, found by their labels.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    button: String,
    values: Vec<(String, Value)>,
    // The selected rows of the lists, tables and trees. Not a `Value`, to keep that enum unchanged.
    selections: Vec<(String, Vec<usize>)>,
}

impl Answer {
    /// The label of the button that was clicked.
    pub fn button(&self) -> &str {
        &self.button
    }

    /// The value of the field with this label. A [`Dialog::multi_list`],
    /// [`Dialog::multi_table`] or [`Dialog::check_tree`] has no [`Value`] (use
    /// [`selected`](Answer::selected)), nor has a list, table or tree with nothing selected.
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

    /// The index of the selected option of a choice or radio group, row of a single
    /// selection list or table, or item of a tree.
    pub fn choice(&self, label: &str) -> Option<usize> {
        match self.get(label) {
            Some(Value::Choice(index)) => Some(*index),
            _ => None,
        }
    }

    /// The indices of the selected rows of a list, a table or a tree, or of the checked items
    /// of a [`Dialog::check_tree`], in increasing order. Sorting a table does not change them.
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
    // At most one item.
    Tree(Vec<usize>),
    // The checked items.
    CheckTree(Vec<usize>),
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
struct Input {
    label: String,
    control: Control,
    // For a table, its cells row by row.
    options: Vec<String>,
    // Column titles of a table.
    columns: Vec<String>,
    // The depth of each item of a tree.
    depths: Vec<usize>,
    // A table's row does not have one cell per column.
    uneven: bool,
    enabled: bool,
    // Set by a change callback, not yet shown.
    dirty: bool,
    // The user can sort by clicking a column header.
    sortable: bool,
    // An icon name, or "", for each row or item; empty for none at all.
    icons: Vec<String>,
    // The resource ids of `icons`, 0 for none. Looked up when the dialog is shown.
    icon_ids: Vec<i16>,
}

#[cfg_attr(not(archicad_native), allow(dead_code))]
enum Field {
    Note(String),
    // The fields that follow are on a new tab.
    Tab(String),
    Input(Input),
}

fn inputs(fields: &[Field]) -> impl Iterator<Item = &Input> {
    fields.iter().filter_map(|field| match field {
        Field::Input(input) => Some(input),
        Field::Note(_) | Field::Tab(_) => None,
    })
}

impl Input {
    fn value(&self) -> Option<Value> {
        Some(match &self.control {
            Control::Text(text) => Value::Text(text.clone()),
            Control::Number(number) => Value::Number(*number),
            Control::Checkbox(checked) => Value::Checked(*checked),
            Control::PopUp(index) | Control::Radio(index) => Value::Choice(*index),
            Control::List(rows) | Control::Tree(rows) => Value::Choice(*rows.first()?),
            Control::MultiList(_) | Control::CheckTree(_) => return None,
        })
    }

    fn rows(&self) -> Option<&[usize]> {
        match &self.control {
            Control::List(rows)
            | Control::MultiList(rows)
            | Control::Tree(rows)
            | Control::CheckTree(rows) => Some(rows),
            _ => None,
        }
    }

    // How many options, rows or items can be selected from.
    fn count(&self) -> usize {
        self.options.len() / self.columns.len().max(1)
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
            Field::Note(_) | Field::Tab(_) => None,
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

    /// Like [`Answer::choice`].
    pub fn choice(&self, label: &str) -> Option<usize> {
        match self.get(label)? {
            Value::Choice(index) => Some(index),
            _ => None,
        }
    }

    /// Like [`Answer::selected`].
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

    /// Selects an option of a choice or radio group, a row of a single selection list or
    /// table, or an item of a tree.
    pub fn set_choice(&mut self, label: &str, index: usize) -> Result<()> {
        self.update(label, |input| {
            if index >= input.count() {
                return false;
            }
            match &mut input.control {
                Control::PopUp(old) | Control::Radio(old) => *old = index,
                Control::List(rows) | Control::Tree(rows) => *rows = vec![index],
                _ => return false,
            }
            true
        })
    }

    /// Selects exactly these rows of a list or table, or checks exactly these items of a
    /// [`Dialog::check_tree`]; none of them if `rows` is empty. A single selection list, table
    /// or tree takes one row at most.
    pub fn set_selected(&mut self, label: &str, rows: &[usize]) -> Result<()> {
        let mut rows = rows.to_vec();
        rows.sort_unstable();
        rows.dedup();
        self.update(label, |input| {
            if rows.iter().any(|&row| row >= input.count()) {
                return false;
            }
            match &mut input.control {
                Control::List(old) | Control::Tree(old) if rows.len() <= 1 => *old = rows,
                Control::MultiList(old) | Control::CheckTree(old) => *old = rows,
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
    // A modifier such as `sortable` was used on the wrong field.
    misused: Option<&'static str>,
}

impl Dialog {
    /// An empty dialog.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            fields: Vec::new(),
            buttons: vec!["OK".to_owned(), "Cancel".to_owned()],
            on_change: None,
            misused: None,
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

    /// Puts the fields added after this on a new tab called `name`, up to the next call.
    /// Fields added before the first tab stay above the tabs. Labels must still be unique
    /// in the whole dialog.
    pub fn tab(mut self, name: &str) -> Self {
        self.fields.push(Field::Tab(name.to_owned()));
        self
    }

    /// A [`list`](Dialog::list) with columns under the headers `columns`. Each row has one
    /// cell per column; the row at index `selected` is selected initially.
    pub fn table(self, label: &str, columns: &[&str], rows: &[&[&str]], selected: usize) -> Self {
        self.columns(label, Control::List(vec![selected]), columns, rows)
    }

    /// A [`table`](Dialog::table) in which any number of rows can be selected, initially
    /// those at the indices `selected`. Read them with [`Answer::selected`].
    pub fn multi_table(
        self,
        label: &str,
        columns: &[&str],
        rows: &[&[&str]],
        selected: &[usize],
    ) -> Self {
        let mut selected = selected.to_vec();
        selected.sort_unstable();
        selected.dedup();
        self.columns(label, Control::MultiList(selected), columns, rows)
    }

    /// A tree of which one item can be selected, initially the one at index `selected`.
    ///
    /// Each item is given as its depth and its text, parents before their children: an item
    /// of depth 0 is at the root, one of depth 1 is a child of the last item of depth 0, and
    /// so on. The index of an item is its position in `items`. All items start expanded.
    pub fn tree(self, label: &str, items: &[(usize, &str)], selected: Option<usize>) -> Self {
        self.items(label, Control::Tree(selected.into_iter().collect()), items)
    }

    /// A [`tree`](Dialog::tree) with a checkbox on each item, initially checked for those at
    /// the indices `checked`. Read them with [`Answer::selected`].
    ///
    /// The checkboxes are independent of each other. To check the children with their parent,
    /// say, use [`on_change`](Dialog::on_change) and [`Form::set_selected`].
    pub fn check_tree(self, label: &str, items: &[(usize, &str)], checked: &[usize]) -> Self {
        let mut checked = checked.to_vec();
        checked.sort_unstable();
        checked.dedup();
        self.items(label, Control::CheckTree(checked), items)
    }

    /// Lets the user sort the [`table`](Dialog::table) or [`multi_table`](Dialog::multi_table)
    /// added just before, by clicking a column header; clicking it again reverses the order.
    /// Columns of numbers are sorted by value. Row indices, as in [`Answer::selected`], keep
    /// referring to the rows in the order they were given.
    pub fn sortable(mut self) -> Self {
        match self.fields.last_mut() {
            Some(Field::Input(input)) if !input.columns.is_empty() => input.sortable = true,
            _ => self.misused = Some("sortable() must follow a table"),
        }
        self
    }

    /// Gives the list, table or tree added just before an icon on each row or item. `names` has
    /// one entry for each: a name from `icons` in Cargo.toml, or `""` for no icon. See the
    /// [module documentation](self#icons).
    pub fn icons(mut self, names: &[&str]) -> Self {
        match self.fields.last_mut() {
            Some(Field::Input(input)) if input.rows().is_some() && input.count() == names.len() => {
                input.icons = names.iter().map(|&name| name.to_owned()).collect();
            }
            _ => {
                self.misused =
                    Some("icons() needs one name per row or item of the list or tree before it");
            }
        }
        self
    }

    fn items(mut self, label: &str, control: Control, items: &[(usize, &str)]) -> Self {
        let texts: Vec<&str> = items.iter().map(|&(_, text)| text).collect();
        self = self.input(label, control, &texts);
        if let Some(Field::Input(input)) = self.fields.last_mut() {
            input.depths = items.iter().map(|&(depth, _)| depth).collect();
        }
        self
    }

    fn columns(
        mut self,
        label: &str,
        control: Control,
        columns: &[&str],
        rows: &[&[&str]],
    ) -> Self {
        self = self.input(label, control, &rows.concat());
        if let Some(Field::Input(input)) = self.fields.last_mut() {
            input.columns = columns.iter().map(|&column| column.to_owned()).collect();
            input.uneven = columns.is_empty() || rows.iter().any(|row| row.len() != columns.len());
        }
        self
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
            columns: Vec::new(),
            depths: Vec::new(),
            uneven: false,
            enabled: true,
            dirty: false,
            sortable: false,
            icons: Vec::new(),
            icon_ids: Vec::new(),
        }));
        self
    }

    fn check(&self) -> Result<()> {
        if self.buttons.is_empty() {
            return Err(Error::Other("a dialog needs a button".into()));
        }
        if let Some(mistake) = self.misused {
            return Err(Error::Other(mistake.into()));
        }
        let mut seen = Vec::new();
        for input in inputs(&self.fields) {
            let label = &input.label;
            if seen.contains(&label) {
                return Err(Error::Other(format!("two fields are labelled {label:?}")));
            }
            seen.push(label);
            if input.uneven {
                return Err(Error::Other(format!(
                    "table {label:?} needs columns, and one cell per column in each row"
                )));
            }
            // Each item of a tree is at most one level below the one before it.
            let mut deepest = 0;
            for &depth in &input.depths {
                if depth > deepest {
                    return Err(Error::Other(format!(
                        "tree {label:?} has an item without a parent"
                    )));
                }
                deepest = depth + 1;
            }
            let missing = match &input.control {
                Control::PopUp(index) | Control::Radio(index) => {
                    Some(*index).filter(|&i| i >= input.count())
                }
                Control::List(rows)
                | Control::MultiList(rows)
                | Control::Tree(rows)
                | Control::CheckTree(rows) => rows.iter().copied().find(|&i| i >= input.count()),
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
    fn run(mut self) -> Result<Option<Answer>> {
        for field in &mut self.fields {
            if let Field::Input(input) = field {
                input.icon_ids = icon_ids(&input.icons)?;
            }
        }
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
    resizable: bool,
    dockable: bool,
}

impl Palette {
    /// A palette without buttons yet.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            labels: Vec::new(),
            callbacks: Vec::new(),
            resizable: false,
            dockable: true,
        }
    }

    /// A button, and what it runs.
    pub fn button(mut self, label: &str, on_click: impl FnMut() -> Result<()> + 'static) -> Self {
        self.labels.push(label.to_owned());
        self.callbacks
            .push(Rc::new(RefCell::new(Box::new(on_click))));
        self
    }

    /// Lets the user, and docking, change its width; the buttons follow. A palette cannot
    /// change this once it has been shown.
    pub fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// Whether the user can dock the palette at the edges of the Archicad window. They can
    /// unless this says `false`.
    pub fn dockable(mut self, dockable: bool) -> Self {
        self.dockable = dockable;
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
            let id = bridge::ffi::arc_dialogs_palette(
                &self.title,
                &self.labels,
                self.resizable,
                self.dockable,
            )?;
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

/// The resource ids of icons declared in Cargo.toml, 0 for `""`.
#[cfg(archicad_native)]
fn icon_ids(names: &[String]) -> Result<Vec<i16>> {
    names
        .iter()
        .map(|name| {
            if name.is_empty() {
                Ok(0)
            } else {
                Ok(bridge::ffi::arc_dialogs_icon(name)?)
            }
        })
        .collect()
}

/// Archicad's small floating palette of icons, such as the one that offers the ways to draw a
/// wall. It can only be shown over a drawing window, and not while input is already running.
///
/// The icons are declared in Cargo.toml with `size = 22`, see the
/// [module documentation](self#icons). Palettes of one add-on must start with different icons.
///
/// ```no_run
/// use archicad::dialogs::PetPalette;
///
/// fn pick() -> archicad::Result<()> {
///     PetPalette::new()
///         .item("line")
///         .item("arc")
///         .show(|index| archicad::report!("item {index}"))
/// }
/// ```
#[derive(Debug, Default)]
#[must_use = "nothing happens until `show` is called"]
pub struct PetPalette {
    icons: Vec<String>,
    columns: Option<usize>,
}

impl PetPalette {
    /// A palette without items yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// An item, shown as the icon of this name.
    pub fn item(mut self, icon: &str) -> Self {
        self.icons.push(icon.to_owned());
        self
    }

    /// How many items a line has. They are all on one line unless this is set; the number of
    /// items must be a multiple of it.
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = Some(columns);
        self
    }

    fn check(&self) -> Result<usize> {
        let count = self.icons.len();
        let columns = self.columns.unwrap_or(count);
        if count == 0 || count > 32 || self.icons.iter().any(String::is_empty) {
            return Err(Error::Other(
                "a pet palette needs 1 to 32 items, each with an icon".into(),
            ));
        }
        if columns == 0 || !count.is_multiple_of(columns) {
            return Err(Error::Other(
                "the items of a pet palette must fill its columns".into(),
            ));
        }
        Ok(columns)
    }

    /// Shows the palette. `on_choose` gets the index of the item the user picks, counting from
    /// 0; errors and panics in it are shown to the user. It is kept until the next pet palette
    /// is shown, and may be run after this has returned.
    pub fn show(self, on_choose: impl FnMut(usize) -> Result<()> + 'static) -> Result<()> {
        let columns = self.check()?;
        #[cfg(archicad_native)]
        {
            let icons = icon_ids(&self.icons)?;
            let callback: PetCallback = Rc::new(RefCell::new(Box::new(on_choose)));
            // Stored first: Archicad may call it before the function returns.
            let old = PET.with(|p| p.replace(Some(callback)));
            if let Err(error) = bridge::ffi::arc_dialogs_pet_palette(&icons, columns) {
                let new = PET.with(|p| p.replace(old));
                drop(new);
                return Err(error.into());
            }
            drop(old);
            Ok(())
        }
        #[cfg(not(archicad_native))]
        {
            let _ = (columns, on_choose);
            Err(Error::NoHost)
        }
    }
}

type PetCallback = Rc<RefCell<Box<dyn FnMut(usize) -> Result<()>>>>;

thread_local! {
    static PET: RefCell<Option<PetCallback>> = const { RefCell::new(None) };
}

/// An item of a pet palette was picked.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn arc_dialogs_pet(item: usize) {
    let Some(callback) = PET.with(|p| p.borrow().clone()) else {
        return;
    };
    let Ok(mut callback) = callback.try_borrow_mut() else {
        return;
    };
    let error = match catch_unwind(AssertUnwindSafe(|| (*callback)(item))) {
        Ok(Ok(())) => return,
        Ok(Err(e)) => e,
        Err(panic) => panic_error(panic.as_ref()),
    };
    let _ = crate::alert("Add-on error", &error.to_string());
}

/// The order of a table's rows when sorted by `column`: numbers by value and before text,
/// text ignoring case. Equal rows keep their order.
#[cfg_attr(not(archicad_native), allow(dead_code))]
fn arc_dialogs_sort(cells: &[String], columns: usize, column: usize, descending: bool) -> Vec<u32> {
    let rows: Vec<&[String]> = cells.chunks_exact(columns.max(1)).collect();
    let key = |row: u32| {
        let text = rows[row as usize].get(column).map_or("", String::as_str);
        let number = text.trim().parse::<f64>().ok();
        (number, text.to_lowercase())
    };
    let mut order: Vec<u32> = (0..rows.len() as u32).collect();
    order.sort_by(|&a, &b| {
        let ((a_number, a_text), (b_number, b_text)) = (key(a), key(b));
        let found = match (a_number, b_number) {
            (Some(a), Some(b)) => a.total_cmp(&b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => a_text.cmp(&b_text),
        };
        if descending { found.reverse() } else { found }
    });
    order
}

/// Hides the palette with this title, if it is open.
pub fn hide_palette(title: &str) -> Result<()> {
    native!(bridge::ffi::arc_dialogs_hide(title))
}

/// Docks or undocks a palette that has been shown. Where it goes is up to Archicad.
pub fn set_palette_docked(title: &str, docked: bool) -> Result<()> {
    native!(bridge::ffi::arc_dialogs_dock(title, docked))
}

/// Whether the palette with this title is docked. `false` if it has never been shown.
pub fn palette_is_docked(title: &str) -> Result<bool> {
    native!(bridge::ffi::arc_dialogs_is_docked(title))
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
    let old = PET.with(|p| p.take());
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
    fn tables_and_trees_count_rows() {
        let dialog = Dialog::new("x")
            .tab("one")
            .table("t", &["a", "b"], &[&["1", "2"], &["3", "4"]], 1)
            .tab("two")
            .tree("n", &[(0, "a"), (1, "b"), (0, "c")], None);
        assert!(dialog.check().is_ok());
        let mut fields = dialog.fields;
        let mut form = Form {
            changed: None,
            fields: &mut fields,
        };
        assert!(form.set_choice("t", 2).is_err());
        assert!(form.set_choice("n", 2).is_ok());
        assert_eq!(form.choice("t"), Some(1));
        assert_eq!(form.choice("n"), Some(2));

        let table = |rows: &[&[&str]]| Dialog::new("x").table("t", &["a"], rows, 0).check();
        assert!(table(&[&["1", "2"]]).is_err());
        assert!(table(&[&["1"], &["2"]]).is_ok());
        assert!(
            Dialog::new("x")
                .tree("n", &[(1, "a")], None)
                .check()
                .is_err()
        );
        assert!(
            Dialog::new("x")
                .tree("n", &[(0, "a")], Some(1))
                .check()
                .is_err()
        );
    }

    #[test]
    fn check_trees_and_modifiers() {
        let dialog = Dialog::new("x")
            .check_tree("n", &[(0, "a"), (1, "b")], &[1, 1])
            .icons(&["i", ""])
            .table("t", &["a"], &[&["1"]], 0)
            .sortable();
        assert!(dialog.check().is_ok());
        let mut fields = dialog.fields;
        let mut form = Form {
            changed: None,
            fields: &mut fields,
        };
        assert_eq!(form.selected("n"), Some(&[1][..]));
        assert_eq!(form.get("n"), None);
        assert!(form.set_selected("n", &[0, 1]).is_ok());
        assert!(form.set_choice("n", 0).is_err());

        assert!(
            Dialog::new("x")
                .list("a", &["b"], 0)
                .sortable()
                .check()
                .is_err()
        );
        assert!(
            Dialog::new("x")
                .list("a", &["b"], 0)
                .icons(&[])
                .check()
                .is_err()
        );
        assert!(Dialog::new("x").text("a", "").icons(&[""]).check().is_err());
    }

    #[test]
    fn tables_sort_numbers_by_value() {
        let cells: Vec<String> = ["b", "10", "A", "9", "c", "x"].map(String::from).to_vec();
        assert_eq!(arc_dialogs_sort(&cells, 2, 0, false), [1, 0, 2]);
        assert_eq!(arc_dialogs_sort(&cells, 2, 1, false), [1, 0, 2]);
        assert_eq!(arc_dialogs_sort(&cells, 2, 1, true), [2, 0, 1]);
    }

    #[test]
    fn pet_palettes_fill_their_columns() {
        let palette = PetPalette::new().item("a").item("b");
        assert_eq!(palette.check().ok(), Some(2));
        assert!(PetPalette::new().check().is_err());
        assert!(
            PetPalette::new()
                .item("a")
                .item("b")
                .columns(3)
                .check()
                .is_err()
        );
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

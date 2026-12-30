use super::{ArcHandler, Control, Field, arc_dialogs_click, arc_dialogs_pet, arc_dialogs_sort};

#[cxx::bridge]
pub(super) mod ffi {
    /// One line of a dialog. `kind`: 0 note, 1 text, 2 number, 3 checkbox, 4 pop-up,
    /// 5 radio group, 6 list, 7 multiple selection list, 8 start of a tab, 9 tree,
    /// 10 tree with checkboxes.
    #[derive(Default)]
    struct ArcField {
        kind: u8,
        label: String,
        text: String,
        number: f64,
        checked: bool,
        /// Pop-up and radio group.
        selected: u32,
        /// Lists and trees; the checked items of a tree with checkboxes.
        selection: Vec<u32>,
        /// Tables that can be sorted by clicking a header.
        sortable: bool,
        /// Icon resource id of each row or item, 0 for none; empty if there are none.
        icons: Vec<i16>,
        /// For a table, its cells row by row.
        options: Vec<String>,
        /// Column titles of a table; empty for a plain list.
        columns: Vec<String>,
        /// The depth of each item of a tree.
        depths: Vec<u32>,
        enabled: bool,
        /// To be written into the controls.
        dirty: bool,
    }

    extern "Rust" {
        fn arc_dialogs_click(id: i32, button: usize);
        fn arc_dialogs_pet(item: usize);
        /// Row indices in the order to show them.
        fn arc_dialogs_sort(
            cells: &[String],
            columns: usize,
            column: usize,
            descending: bool,
        ) -> Vec<u32>;

        type ArcHandler;
        /// Field `index` was changed, or the dialog opens if it is negative. False to close.
        fn changed(self: &mut ArcHandler, index: i32, fields: &mut [ArcField]) -> bool;
    }

    unsafe extern "C++" {
        include!("cpp/dialogs.h");

        /// The index of the clicked button, or -1; the values are written into `fields`.
        fn arc_dialogs_modal(
            title: &str,
            fields: &mut [ArcField],
            buttons: &[String],
            handler: &mut ArcHandler,
            watch: bool,
        ) -> Result<i32>;
        /// Creates or shows a palette and returns its id.
        fn arc_dialogs_palette(
            title: &str,
            buttons: &[String],
            resizable: bool,
            dockable: bool,
        ) -> Result<i32>;
        fn arc_dialogs_hide(title: &str) -> Result<()>;
        fn arc_dialogs_dock(title: &str, docked: bool) -> Result<()>;
        fn arc_dialogs_is_docked(title: &str) -> Result<bool>;
        fn arc_dialogs_close_all() -> Result<()>;
        /// The resource id of an icon declared in Cargo.toml.
        fn arc_dialogs_icon(name: &str) -> Result<i16>;
        fn arc_dialogs_pet_palette(icons: &[i16], columns: usize) -> Result<()>;
    }
}

pub(super) fn encode(field: &Field) -> ffi::ArcField {
    let mut out = ffi::ArcField::default();
    match field {
        Field::Note(text) => out.label.clone_from(text),
        Field::Tab(name) => {
            out.kind = 8;
            out.label.clone_from(name);
        }
        Field::Input(input) => {
            out.label.clone_from(&input.label);
            out.options.clone_from(&input.options);
            out.columns.clone_from(&input.columns);
            out.depths = input.depths.iter().map(|&depth| depth as u32).collect();
            out.enabled = input.enabled;
            out.sortable = input.sortable;
            out.icons.clone_from(&input.icon_ids);
            match &input.control {
                Control::Text(text) => {
                    out.kind = 1;
                    out.text.clone_from(text);
                }
                Control::Number(number) => {
                    out.kind = 2;
                    out.number = *number;
                }
                Control::Checkbox(checked) => {
                    out.kind = 3;
                    out.checked = *checked;
                }
                Control::PopUp(index) => {
                    out.kind = 4;
                    out.selected = *index as u32;
                }
                Control::Radio(index) => {
                    out.kind = 5;
                    out.selected = *index as u32;
                }
                Control::List(rows) => {
                    out.kind = 6;
                    out.selection = rows.iter().map(|&row| row as u32).collect();
                }
                Control::MultiList(rows) => {
                    out.kind = 7;
                    out.selection = rows.iter().map(|&row| row as u32).collect();
                }
                Control::Tree(rows) => {
                    out.kind = 9;
                    out.selection = rows.iter().map(|&row| row as u32).collect();
                }
                Control::CheckTree(rows) => {
                    out.kind = 10;
                    out.selection = rows.iter().map(|&row| row as u32).collect();
                }
            }
        }
    }
    out
}

/// Takes over what the user left in the controls. True if anything differs.
pub(super) fn decode(fields: &mut [Field], from: &[ffi::ArcField]) -> bool {
    let mut any = false;
    for (field, from) in fields.iter_mut().zip(from) {
        let Field::Input(input) = field else {
            continue;
        };
        let rows = || from.selection.iter().map(|&row| row as usize);
        match &mut input.control {
            Control::Text(text) if *text != from.text => text.clone_from(&from.text),
            Control::Number(number) if *number != from.number => *number = from.number,
            Control::Checkbox(checked) if *checked != from.checked => *checked = from.checked,
            Control::PopUp(index) | Control::Radio(index) if *index != from.selected as usize => {
                *index = from.selected as usize;
            }
            Control::List(old)
            | Control::MultiList(old)
            | Control::Tree(old)
            | Control::CheckTree(old)
                if !old.iter().copied().eq(rows()) =>
            {
                *old = rows().collect();
            }
            _ => continue,
        }
        any = true;
    }
    any
}

impl ArcHandler {
    fn changed(&mut self, index: i32, fields: &mut [ffi::ArcField]) -> bool {
        let index = usize::try_from(index).ok();
        // DG also reports events that leave the value as it was.
        if !decode(&mut self.fields, fields) && index.is_some() {
            return true;
        }
        if !self.notify(index) {
            return false;
        }
        for (field, to) in self.fields.iter_mut().zip(fields) {
            if let Field::Input(input) = field
                && input.dirty
            {
                input.dirty = false;
                *to = encode(field);
                to.dirty = true;
            }
        }
        true
    }
}

use super::arc_dialogs_click;

#[cxx::bridge]
pub(super) mod ffi {
    /// One line of a dialog. `kind`: 0 note, 1 text, 2 number, 3 checkbox, 4 choice.
    #[derive(Default)]
    struct ArcField {
        kind: u8,
        label: String,
        text: String,
        number: f64,
        checked: bool,
        selected: u32,
        options: Vec<String>,
    }

    extern "Rust" {
        fn arc_dialogs_click(id: i32, button: usize);
    }

    unsafe extern "C++" {
        include!("cpp/dialogs.h");

        /// The index of the clicked button, or -1; the values are written into `fields`.
        fn arc_dialogs_modal(
            title: &str,
            fields: &mut [ArcField],
            buttons: &[String],
        ) -> Result<i32>;
        /// Creates or shows a palette and returns its id.
        fn arc_dialogs_palette(title: &str, buttons: &[String]) -> Result<i32>;
        fn arc_dialogs_hide(title: &str) -> Result<()>;
        fn arc_dialogs_close_all() -> Result<()>;
    }
}

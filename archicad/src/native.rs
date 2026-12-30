//! The hand-written part of the C++ boundary.
use crate::addon::{
    UndoAction, arc_menu_len, arc_on_load, arc_on_menu, arc_on_unload, arc_preload,
};

#[cxx::bridge]
pub(crate) mod ffi {
    extern "Rust" {
        fn arc_menu_len() -> usize;
        fn arc_on_menu(index: i16);
        fn arc_on_load();
        fn arc_on_unload();
        fn arc_preload() -> bool;

        type UndoAction<'a>;
        fn run(self: &mut UndoAction) -> bool;
    }

    unsafe extern "C++" {
        include!("cpp/shim.h");

        type ArcGuid = crate::Guid;

        fn arc_alert(title: &str, text: &str) -> Result<()>;
        fn arc_report(text: &str) -> Result<()>;
        fn arc_choose(
            title: &str,
            text: &str,
            first: &str,
            second: &str,
            third: &str,
        ) -> Result<i32>;
        fn arc_create_wall(
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            height: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_column(
            x: f64,
            y: f64,
            height: f64,
            angle: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_object(
            name: &str,
            x: f64,
            y: f64,
            angle: f64,
            width: f64,
            depth: f64,
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_undoable(name: &str, action: &mut UndoAction) -> Result<()>;
        fn arc_selection() -> Result<Vec<ArcGuid>>;
        fn arc_elements(type_id: i32) -> Result<Vec<ArcGuid>>;
        fn arc_delete(guids: &[ArcGuid]) -> Result<()>;
    }

    impl Vec<ArcGuid> {}
}

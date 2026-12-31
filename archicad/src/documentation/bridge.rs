use super::from_host::*;

#[cxx::bridge]
pub(super) mod ffi {
    struct ArcDocItem {
        id: ArcGuid,
        parent: ArcGuid,
        database: ArcGuid,
        source: ArcGuid,
        name: String,
        number: String,
        kind: i32,
        depth: u32,
    }

    struct ArcDocSet {
        id: ArcGuid,
        name: String,
    }

    struct ArcDocLayout {
        id: ArcGuid,
        name: String,
        number: String,
        width: f64,
        height: f64,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    }

    struct ArcDocDatabase {
        kind: i32,
        id: ArcGuid,
    }

    struct ArcDocImage {
        width: u32,
        height: u32,
        rgb: Vec<u8>,
    }

    extern "Rust" {
        fn arc_publishing_file(id: &str, content: i32, path: &str) -> String;
        fn arc_publishing_shutdown();
    }

    unsafe extern "C++" {
        include!("cpp/documentation.h");

        type ArcGuid = crate::Guid;

        fn arc_doc_items(map: i32) -> Result<Vec<ArcDocItem>>;
        fn arc_doc_publisher_sets() -> Result<Vec<ArcDocSet>>;
        fn arc_doc_publisher_items(set: &ArcGuid) -> Result<Vec<ArcDocItem>>;
        fn arc_doc_open_view(id: &ArcGuid) -> Result<()>;
        fn arc_doc_save_view(source: &ArcGuid, folder: &ArcGuid, name: &str) -> Result<ArcGuid>;
        fn arc_doc_new_folder(parent: &ArcGuid, name: &str) -> Result<ArcGuid>;
        fn arc_doc_rename_view(id: &ArcGuid, name: &str) -> Result<()>;
        fn arc_doc_delete_view(id: &ArcGuid) -> Result<()>;
        fn arc_doc_layouts(master: bool) -> Result<Vec<ArcDocLayout>>;
        fn arc_doc_create_master_layout(
            name: &str,
            width: f64,
            height: f64,
            left: f64,
            top: f64,
            right: f64,
            bottom: f64,
        ) -> Result<ArcGuid>;
        fn arc_doc_create_layout(name: &str, master: &ArcGuid) -> Result<ArcGuid>;
        fn arc_doc_delete_layout(id: &ArcGuid, master: bool) -> Result<()>;
        fn arc_doc_show_layout(id: &ArcGuid, master: bool) -> Result<ArcDocDatabase>;
        fn arc_doc_restore_database(database: &ArcDocDatabase) -> Result<()>;
        fn arc_doc_place_drawing(view: &ArcGuid, x: f64, y: f64) -> Result<ArcGuid>;
        fn arc_doc_update_drawings(drawings: &[ArcGuid]) -> Result<()>;
        fn arc_doc_publish(set: &ArcGuid, folder: &str, items: &[ArcGuid]) -> Result<()>;
        fn arc_doc_save() -> Result<()>;
        fn arc_doc_save_project(path: &str, archive: bool) -> Result<()>;
        fn arc_doc_export_pdf(
            path: &str,
            width: f64,
            height: f64,
            left: f64,
            top: f64,
            right: f64,
            bottom: f64,
        ) -> Result<()>;
        fn arc_doc_export_image(path: &str, format: i32) -> Result<()>;
        fn arc_doc_show_floor_plan(
            whole: bool,
            x_min: f64,
            y_min: f64,
            x_max: f64,
            y_max: f64,
        ) -> Result<()>;
        fn arc_doc_show_3d() -> Result<()>;
        fn arc_doc_save_3d_image(path: &str) -> Result<bool>;
        fn arc_doc_capture_window() -> Result<ArcDocImage>;
        fn arc_doc_ifc_translators() -> Result<Vec<String>>;
        fn arc_doc_export_ifc(path: &str, translator: &str, elements: i32) -> Result<()>;
        fn arc_doc_print() -> Result<()>;
        fn arc_doc_is_demo() -> Result<bool>;
        fn arc_doc_export_dwg(path: &str, translator: &str) -> Result<()>;
        fn arc_doc_print_with(
            area: i32,
            scale: i32,
            fit: bool,
            grid: bool,
            black: bool,
        ) -> Result<()>;
        fn arc_publishing_declared(id: &str) -> Result<bool>;
    }
}

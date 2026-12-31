#[cxx::bridge]
pub(super) mod ffi {
    struct ArcAmFolder {
        guid: ArcGuid,
        path: Vec<String>,
    }

    struct ArcAmAttribute {
        index: i32,
        name: String,
    }

    struct ArcAmContent {
        folders: Vec<ArcAmFolder>,
        attributes: Vec<ArcAmAttribute>,
    }

    struct ArcAmPen {
        index: i16,
        red: f64,
        green: f64,
        blue: f64,
        width: f64,
        description: String,
    }

    unsafe extern "C++" {
        include!("cpp/attributes.h");

        type ArcGuid = crate::Guid;

        fn arc_am_delete(kind: i32, indices: &[i32]) -> Result<()>;
        fn arc_am_create_folder(kind: i32, path: &Vec<String>) -> Result<ArcAmFolder>;
        fn arc_am_folder_content(kind: i32, path: &Vec<String>) -> Result<ArcAmContent>;
        fn arc_am_move_attributes(kind: i32, indices: &[i32], target: &Vec<String>) -> Result<()>;
        fn arc_am_move_folder(kind: i32, path: &Vec<String>, target: &Vec<String>) -> Result<()>;
        fn arc_am_rename_folder(kind: i32, path: &Vec<String>, name: &str) -> Result<()>;
        fn arc_am_delete_folder(kind: i32, path: &Vec<String>) -> Result<()>;
        fn arc_am_pen(index: i16) -> Result<ArcAmPen>;
        fn arc_am_set_pen(
            index: i16,
            red: f64,
            green: f64,
            blue: f64,
            width: f64,
            description: &str,
        ) -> Result<()>;
    }
}

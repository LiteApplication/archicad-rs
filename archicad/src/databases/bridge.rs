#[cxx::bridge]
pub(super) mod ffi {
    struct ArcDbDatabase {
        kind: i32,
        id: ArcGuid,
        name: String,
        reference: String,
        title: String,
    }

    unsafe extern "C++" {
        include!("cpp/databases.h");

        type ArcGuid = crate::Guid;

        fn arc_db_list(kind: i32) -> Result<Vec<ArcDbDatabase>>;
        fn arc_db_current_window() -> Result<ArcDbDatabase>;
        fn arc_db_show(kind: i32, id: &ArcGuid) -> Result<()>;
    }
}

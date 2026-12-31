#[cxx::bridge]
pub(super) mod ffi {
    struct ArcAutoText {
        name: String,
        key: String,
        value: String,
    }

    unsafe extern "C++" {
        include!("cpp/autotext.h");

        type ArcGuid = crate::Guid;

        fn arc_autotexts(kind: i32) -> Result<Vec<ArcAutoText>>;
        fn arc_set_autotext(key: &str, value: &str) -> Result<()>;
        fn arc_create_info_field(name: &str) -> Result<()>;
        fn arc_delete_info_field(key: &str) -> Result<()>;
        fn arc_interpret_autotext(key: &str, element: &ArcGuid) -> Result<String>;
        fn arc_element_autotexts(element: &ArcGuid) -> Result<Vec<ArcAutoText>>;
    }
}

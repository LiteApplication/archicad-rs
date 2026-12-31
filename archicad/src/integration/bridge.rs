use super::from_host::*;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        type ObjectList;
        fn arc_integration_objects() -> Box<ObjectList>;
        fn push(self: &mut ObjectList, id: &ArcGuid, name: &str, data: &[u8], unique: bool);
        fn len(self: &ObjectList) -> usize;
        fn id(self: &ObjectList, index: usize) -> ArcGuid;
        fn name(self: &ObjectList, index: usize) -> &str;
        fn data(self: &ObjectList, index: usize) -> &[u8];
        fn unique(self: &ObjectList, index: usize) -> bool;
        fn arc_integration_convert(
            upgrade: bool,
            version: u32,
            objects: &ObjectList,
        ) -> Box<ObjectList>;
        fn arc_integration_merge(objects: &ObjectList) -> bool;
        fn arc_integration_file(
            id: &str,
            method: i32,
            path: &str,
            name: &str,
            silent: bool,
            dropped: bool,
            x: f64,
            y: f64,
        ) -> bool;
        fn arc_integration_visibility_enabled(classification: bool) -> bool;
        fn arc_integration_visible(
            classification: bool,
            item: &ArcGuid,
            classifications: &[ArcGuid],
        ) -> bool;
        fn arc_integration_settings(tool: &str, opened: bool);
        fn arc_integration_shutdown();
    }

    unsafe extern "C++" {
        include!("cpp/integration.h");

        type ArcGuid = crate::Guid;

        fn arc_integration_declared(kind: i32, id: &str) -> Result<bool>;
        fn arc_integration_refresh(classification: bool) -> Result<()>;
        fn arc_integration_install_conversion(handler: i32) -> Result<()>;
        fn arc_integration_attribute_type(kind: i32) -> Result<i32>;
        fn arc_integration_attribute_values(kind: i32, index: i32) -> Result<String>;
    }
}

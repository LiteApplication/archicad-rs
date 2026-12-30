use super::from_host::*;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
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
    }
}

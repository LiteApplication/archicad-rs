#[cxx::bridge]
pub(super) mod ffi {
    unsafe extern "C++" {
        include!("cpp/preferences.h");

        fn arc_load_preferences(data: &mut Vec<u8>, foreign: &mut bool) -> Result<i32>;
        fn arc_save_preferences(version: i32, data: &[u8]) -> Result<()>;
        fn arc_save_old_preferences(archicad: u32, version: i32, data: &[u8]) -> Result<()>;
    }
}

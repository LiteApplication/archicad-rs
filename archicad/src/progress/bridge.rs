#[cxx::bridge]
pub(super) mod ffi {
    unsafe extern "C++" {
        include!("cpp/progress.h");

        fn arc_pw_open(title: &str, phases: i32) -> Result<()>;
        fn arc_pw_next_phase(subtitle: &str, max: i32) -> Result<()>;
        fn arc_pw_set(value: i32) -> Result<()>;
        fn arc_pw_canceled() -> Result<bool>;
        fn arc_pw_close() -> Result<()>;
    }
}

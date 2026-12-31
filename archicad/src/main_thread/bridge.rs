use super::arc_main_thread_drain;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        fn arc_main_thread_drain();
    }

    unsafe extern "C++" {
        include!("cpp/main_thread.h");

        fn arc_main_thread_enable() -> Result<()>;
        fn arc_main_thread_post() -> Result<()>;
    }
}

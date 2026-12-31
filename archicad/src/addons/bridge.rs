use crate::addon::arc_on_call;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        fn arc_on_call() -> bool;
    }

    unsafe extern "C++" {
        include!("cpp/addons.h");

        fn arc_addons_call(developer_id: u32, local_id: u32) -> Result<()>;
    }
}

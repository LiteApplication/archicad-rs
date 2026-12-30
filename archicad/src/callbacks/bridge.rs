#[cxx::bridge]
pub(super) mod ffi {
    struct RawAttribute {
        index: i32,
        name: String,
        flags: i16,
    }

    struct RawObject {
        name: String,
        content: Vec<u8>,
    }

    extern "Rust" {
        type CommandAction<'a>;
        fn run(self: &mut CommandAction) -> bool;
    }

    unsafe extern "C++" {
        include!("cpp/callbacks.h");

        type ArcGuid = crate::Guid;

        fn arc_callbacks_attributes(type_id: i32) -> Result<Vec<RawAttribute>>;
        fn arc_callbacks_command(name: &str, action: &mut CommandAction) -> Result<()>;
        fn arc_callbacks_object_create(
            name: &str,
            content: &[u8],
            client_only: bool,
        ) -> Result<ArcGuid>;
        fn arc_callbacks_object_content(guid: &ArcGuid) -> Result<RawObject>;
        fn arc_callbacks_object_modify(
            guid: &ArcGuid,
            has_name: bool,
            name: &str,
            has_content: bool,
            content: &[u8],
        ) -> Result<()>;
        fn arc_callbacks_object_find(name: &str) -> Result<ArcGuid>;
        fn arc_callbacks_object_delete(guid: &ArcGuid) -> Result<()>;
    }
}

use super::CommandAction;

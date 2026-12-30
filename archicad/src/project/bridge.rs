#[cxx::bridge]
pub(super) mod ffi {
    struct ArcStory {
        index: i16,
        name: String,
        level: f64,
    }

    struct ArcLayer {
        index: i32,
        name: String,
        hidden: bool,
        locked: bool,
    }

    unsafe extern "C++" {
        include!("cpp/project.h");

        type ArcGuid = crate::Guid;

        fn arc_stories() -> Result<Vec<ArcStory>>;
        fn arc_current_story() -> Result<i16>;
        fn arc_layers() -> Result<Vec<ArcLayer>>;
        fn arc_ensure_layer(name: &str) -> Result<ArcLayer>;
        fn arc_move_to_layer(guids: &[ArcGuid], layer: i32) -> Result<()>;
    }
}

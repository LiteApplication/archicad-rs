#[cxx::bridge]
pub(super) mod ffi {
    struct ArcViewFilter {
        id: ArcGuid,
        name: String,
    }

    struct ArcViewCombination {
        index: i32,
        name: String,
    }

    struct ArcViewOptions {
        combination: i32,
        zone_stamps_hidden: bool,
        column_hidden_lines: bool,
        beam_hidden_lines: bool,
        bold_cut_lines: bool,
        drawing_frames: bool,
        master_items: bool,
    }

    unsafe extern "C++" {
        include!("cpp/view_settings.h");

        type ArcGuid = crate::Guid;

        fn arc_renovation_filters() -> Result<Vec<ArcViewFilter>>;
        fn arc_renovation_filter() -> Result<ArcGuid>;
        fn arc_set_renovation_filter(id: &ArcGuid) -> Result<()>;
        fn arc_model_view_combinations() -> Result<Vec<ArcViewCombination>>;
        fn arc_view_options() -> Result<ArcViewOptions>;
        fn arc_current_layer_combination() -> Result<i32>;
        fn arc_set_current_layer_combination(index: i32) -> Result<()>;
    }
}

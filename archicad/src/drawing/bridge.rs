#[cxx::bridge]
pub(super) mod ffi {
    /// One primitive, flattened. `kind` picks which fields mean something.
    struct RawPrimitive {
        kind: i32,
        pen: i32,
        layer: i32,
        flag: bool,
        numbers: Vec<f64>,
        coords: Vec<f64>,
        ends: Vec<i32>,
        arcs: Vec<f64>,
        text: String,
    }

    struct RawGridLine {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        pen: i32,
        line_type: i32,
    }

    struct RawReduction {
        kind: i32,
        percent: i16,
        area: f64,
        coords: Vec<f64>,
        ends: Vec<i32>,
        arcs: Vec<f64>,
    }

    unsafe extern "C++" {
        include!("cpp/drawing.h");

        type ArcGuid = crate::Guid;

        fn arc_drawing_element(guid: &ArcGuid) -> Result<Vec<RawPrimitive>>;
        fn arc_drawing_element_with(
            guid: &ArcGuid,
            dont_clip: bool,
            all_stories: bool,
        ) -> Result<Vec<RawPrimitive>>;
        fn arc_drawing_library_part(index: i32, instance: &ArcGuid) -> Result<Vec<RawPrimitive>>;
        fn arc_drawing_story_levels() -> Result<Vec<RawPrimitive>>;
        fn arc_drawing_grid_lines() -> Result<Vec<RawGridLine>>;
        fn arc_drawing_room_reductions(zone: &ArcGuid) -> Result<Vec<RawReduction>>;
    }
}

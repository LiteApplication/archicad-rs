#[cxx::bridge]
pub(crate) mod ffi {
    struct RawArea {
        x_min: f64,
        y_min: f64,
        x_max: f64,
        y_max: f64,
    }

    struct RawBox {
        x_min: f64,
        y_min: f64,
        z_min: f64,
        x_max: f64,
        y_max: f64,
        z_max: f64,
    }

    /// `values`: ten numbers for a perspective, else the azimuth and two 3x4 matrices.
    struct RawProjection {
        perspective: bool,
        two_point: bool,
        preset: i32,
        values: Vec<f64>,
    }

    struct RawCutPlane {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        pen: i16,
        surface: i32,
        status: i16,
    }

    struct RawCutting {
        enabled: bool,
        planes: Vec<RawCutPlane>,
    }

    struct RawStyles {
        names: Vec<String>,
        current: String,
    }

    /// A window or database.
    struct RawPlace {
        type_id: i32,
        index: i32,
        id: ArcGuid,
    }

    struct RawFilter {
        supported: bool,
        first_story: i16,
        last_story: i16,
        all_stories: bool,
        outside_marquee: i32,
        trim_to_marquee: bool,
        marquee_story: i16,
        marquee_type: i32,
        trim_to_stories: bool,
        mode: i32,
        types: Vec<i32>,
        visible: Vec<bool>,
    }

    unsafe extern "C++" {
        include!("cpp/view.h");

        type ArcGuid = crate::Guid;

        fn arc_view_zoom_to(guids: &[ArcGuid]) -> Result<()>;
        fn arc_view_zoom_to_selection() -> Result<()>;
        fn arc_view_zoom_to_fit() -> Result<()>;
        fn arc_view_zoom() -> Result<RawArea>;
        fn arc_view_set_zoom(x_min: f64, y_min: f64, x_max: f64, y_max: f64) -> Result<()>;
        fn arc_view_bounds(guid: &ArcGuid) -> Result<RawBox>;
        fn arc_view_highlight(
            guids: &[ArcGuid],
            colors: &[f64],
            wireframe: bool,
            others: &[f64],
        ) -> Result<()>;
        fn arc_view_clear_highlight() -> Result<()>;
        fn arc_view_show_selection_in_3d() -> Result<()>;
        fn arc_view_show_all_in_3d() -> Result<()>;
        fn arc_view_projection() -> Result<RawProjection>;
        fn arc_view_set_projection(projection: &RawProjection) -> Result<()>;
        fn arc_view_set_perspective_mode(perspective: bool) -> Result<()>;
        fn arc_view_cutting() -> Result<RawCutting>;
        fn arc_view_set_cutting_enabled(enabled: bool) -> Result<()>;
        fn arc_view_set_cutting_planes(planes: &[RawCutPlane]) -> Result<()>;
        fn arc_view_styles() -> Result<RawStyles>;
        fn arc_view_set_style(name: &str) -> Result<()>;
        fn arc_view_window() -> Result<RawPlace>;
        fn arc_view_database() -> Result<RawPlace>;
        fn arc_view_change_window(place: &RawPlace) -> Result<()>;
        fn arc_view_change_database(place: &RawPlace) -> Result<()>;
        fn arc_view_go_to_story(story: i16) -> Result<()>;
        fn arc_view_exists(guid: &ArcGuid) -> bool;
        fn arc_view_filter() -> Result<RawFilter>;
        fn arc_view_set_filter(filter: &RawFilter) -> Result<()>;
    }
}

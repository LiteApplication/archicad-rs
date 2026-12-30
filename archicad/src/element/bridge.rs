#[cxx::bridge]
pub(super) mod ffi {
    #[repr(u8)]
    enum Shape {
        Other,
        Wall,
        Column,
        Object,
    }

    #[repr(u8)]
    enum EditCommand {
        Drag,
        Rotate,
        Mirror,
        Elevate,
    }

    /// The polygon of an element: `x, y` pairs, the position (from 1) of the last point of
    /// each contour, and first point, second point and angle of each arc.
    struct OutlineData {
        coords: Vec<f64>,
        ends: Vec<i32>,
        arcs: Vec<f64>,
        /// A polyline, whose contour need not be closed.
        open: bool,
    }

    /// Flat form of `element::Info`; which fields mean something depends on `shape`.
    struct ElementData {
        shape: Shape,
        type_id: i32,
        story: i16,
        layer: i32,
        x: f64,
        y: f64,
        x2: f64,
        y2: f64,
        angle: f64,
        height: f64,
        /// NaN when a wall has no single thickness.
        width: f64,
        depth: f64,
        level: f64,
        name: String,
    }

    unsafe extern "C++" {
        include!("cpp/element.h");

        type ArcGuid = crate::Guid;

        fn arc_element_info(guid: &ArcGuid) -> Result<ElementData>;
        fn arc_element_move(guids: &[ArcGuid], dx: f64, dy: f64) -> Result<()>;
        fn arc_element_select(guids: &[ArcGuid]) -> Result<()>;
        fn arc_element_resize(
            guid: &ArcGuid,
            height: f64,
            thickness: f64,
            width: f64,
            depth: f64,
        ) -> Result<()>;

        fn arc_element_transform(
            guids: &[ArcGuid],
            command: EditCommand,
            copy: bool,
            points: &[f64],
        ) -> Result<Vec<ArcGuid>>;
        fn arc_element_set_story(guids: &[ArcGuid], story: i16) -> Result<()>;
        fn arc_element_set_ends(guid: &ArcGuid, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<()>;
        fn arc_element_change_wall(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_element_change_slab(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_element_change_object(guid: &ArcGuid, values: &[f64], name: &str) -> Result<()>;
        fn arc_element_change_opening(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_element_outline(guid: &ArcGuid) -> Result<OutlineData>;
        fn arc_element_set_outline(
            guid: &ArcGuid,
            coords: &[f64],
            ends: &[i32],
            arcs: &[f64],
        ) -> Result<()>;
    }
}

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

    struct MeshData {
        outline: OutlineData,
        /// One height per corner of `outline`.
        heights: Vec<f64>,
        /// `x, y, z` of the points of the level lines.
        lines: Vec<f64>,
        /// The number of points up to the end of each level line.
        line_ends: Vec<i32>,
    }

    struct ShellData {
        /// Two for a ruled shell, else one.
        profiles: Vec<OutlineData>,
        revolved: bool,
        /// Whether the first of `contours` clips the shell; the others are holes.
        has_contour: bool,
        contours: Vec<OutlineData>,
    }

    /// Flat form of `element::Header`; the box means something only with `has_bounds`.
    struct HeaderData {
        guid: ArcGuid,
        type_id: i32,
        story: i16,
        layer: i32,
        modi_stamp: u64,
        id: String,
        has_bounds: bool,
        x_min: f64,
        y_min: f64,
        z_min: f64,
        x_max: f64,
        y_max: f64,
        z_max: f64,
    }

    struct CollisionData {
        first: ArcGuid,
        second: ArcGuid,
        body: bool,
        clearance: bool,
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
        fn arc_element_headers(guids: &[ArcGuid], all: bool) -> Result<Vec<HeaderData>>;
        fn arc_element_collisions(
            first: &[ArcGuid],
            second: &[ArcGuid],
            volume_tolerance: f64,
            check_surfaces: bool,
            surface_tolerance: f64,
        ) -> Result<Vec<CollisionData>>;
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
        fn arc_element_mesh(guid: &ArcGuid) -> Result<MeshData>;
        fn arc_element_set_mesh(
            guid: &ArcGuid,
            outline: &OutlineData,
            heights: &[f64],
            lines: &[f64],
            line_ends: &[i32],
        ) -> Result<()>;
        fn arc_element_shell(guid: &ArcGuid) -> Result<ShellData>;
        fn arc_element_set_shell(
            guid: &ArcGuid,
            profiles: &[OutlineData],
            contours: &[OutlineData],
        ) -> Result<()>;
        fn arc_element_add_shell_hole(guid: &ArcGuid, hole: &OutlineData) -> Result<()>;
        fn arc_element_remove_shell_hole(guid: &ArcGuid, index: usize) -> Result<()>;
        fn arc_element_set_shell_contour(guid: &ArcGuid, contour: &OutlineData) -> Result<()>;
    }
}

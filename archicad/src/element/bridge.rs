#[cxx::bridge]
pub(super) mod ffi {
    #[repr(u8)]
    enum Shape {
        Other,
        Wall,
        Column,
        Object,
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
    }
}

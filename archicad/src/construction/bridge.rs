#[cxx::bridge]
pub(crate) mod ffi {
    /// Layer, structure and reference position to apply; see `element::construction::Parts`.
    struct ArcBuild {
        /// 0 keeps it.
        layer: i32,
        /// 0 keeps it, 1 building material, 2 composite, 3 profile.
        structure: u8,
        attribute: i32,
        /// Reference line, reference plane or anchor point; -1 keeps it.
        reference: i32,
    }

    /// Flat form of `element::Details`; NaN, 0 and -1 stand for "does not apply".
    struct ArcDetails {
        layer: i32,
        structure: u8,
        attribute: i32,
        reference: i32,
        height: f64,
        thickness: f64,
        level: f64,
        base_offset: f64,
        width: f64,
        depth: f64,
        arc_angle: f64,
        slope: f64,
        overhang: f64,
        name: String,
        number: String,
        polygonal: bool,
        single_plane: bool,
    }

    unsafe extern "C++" {
        include!("cpp/construction.h");

        type ArcGuid = crate::Guid;

        fn arc_construction_wall(
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            height: f64,
            thickness: f64,
            arc_angle: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_polygon_wall(
            points: &[f64],
            arcs: &[f64],
            edge: i32,
            height: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_column(
            x: f64,
            y: f64,
            height: f64,
            angle: f64,
            width: f64,
            depth: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_beam(
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            level: f64,
            width: f64,
            height: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_slab(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            thickness: f64,
            level: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_roof(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            slope: f64,
            overhang: f64,
            level: f64,
            thickness: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_plane_roof(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            pivot: &[f64],
            slope: f64,
            level: f64,
            thickness: f64,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_section(
            elevation: bool,
            line: &[f64],
            depth: f64,
            name: &str,
            id: &str,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;
        fn arc_construction_detail(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            name: &str,
            id: &str,
            story: f64,
            build: &ArcBuild,
        ) -> Result<ArcGuid>;

        fn arc_construction_details(guid: &ArcGuid) -> Result<ArcDetails>;
        fn arc_construction_change(guid: &ArcGuid, build: &ArcBuild) -> Result<()>;
        fn arc_construction_change_column(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_construction_change_beam(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_construction_change_roof(guid: &ArcGuid, values: &[f64]) -> Result<()>;
        fn arc_construction_change_zone(
            guid: &ArcGuid,
            values: &[f64],
            name: &str,
            number: &str,
        ) -> Result<()>;
    }
}

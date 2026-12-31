#[cxx::bridge]
pub(super) mod ffi {
    struct ArcRelPoint {
        x: f64,
        y: f64,
    }

    struct ArcRelElement {
        type_id: i32,
        guid: ArcGuid,
    }

    struct ArcRelWallPart {
        wall: ArcGuid,
        zone_edge: i32,
        begin: f64,
        end: f64,
    }

    struct ArcRelBeamPart {
        beam: ArcGuid,
        begin: f64,
        end: f64,
    }

    struct ArcRelNiche {
        outline: Vec<ArcRelPoint>,
        height: f64,
    }

    struct ArcRelZone {
        elements: Vec<ArcRelElement>,
        walls: Vec<ArcRelWallPart>,
        curtain_wall_segments: Vec<ArcRelWallPart>,
        beams: Vec<ArcRelBeamPart>,
        niches: Vec<ArcRelNiche>,
    }

    struct ArcRelConnection {
        element: ArcGuid,
        with_start: bool,
    }

    struct ArcRelConnections {
        at_start: Vec<ArcRelConnection>,
        at_end: Vec<ArcRelConnection>,
        on_their_reference_line: Vec<ArcRelConnection>,
        on_this_reference_line: Vec<ArcRelConnection>,
        crossing: Vec<ArcRelConnection>,
        outline: Vec<ArcRelPoint>,
    }

    struct ArcRelOpening {
        from: ArcGuid,
        to: ArcGuid,
    }

    unsafe extern "C++" {
        include!("cpp/relations.h");

        type ArcGuid = crate::Guid;

        fn arc_relations_zone(guid: &ArcGuid) -> Result<ArcRelZone>;
        fn arc_relations_wall(guid: &ArcGuid) -> Result<ArcRelConnections>;
        fn arc_relations_beam(guid: &ArcGuid) -> Result<ArcRelConnections>;
        fn arc_relations_opening(guid: &ArcGuid) -> Result<ArcRelOpening>;
        fn arc_relations_roof(guid: &ArcGuid) -> Result<Vec<ArcGuid>>;
    }
}

//! The hand-written part of the C++ boundary.
use crate::addon::{
    UndoAction, arc_menu_len, arc_on_load, arc_on_menu, arc_on_unload, arc_preload,
};

#[cxx::bridge]
pub(crate) mod ffi {
    extern "Rust" {
        fn arc_menu_len() -> usize;
        fn arc_on_menu(index: i16);
        fn arc_on_load();
        fn arc_on_unload();
        fn arc_preload() -> bool;

        type UndoAction<'a>;
        fn run(self: &mut UndoAction) -> bool;
    }

    unsafe extern "C++" {
        include!("cpp/shim.h");

        type ArcGuid = crate::Guid;

        fn arc_alert(title: &str, text: &str) -> Result<()>;
        fn arc_report(text: &str) -> Result<()>;
        fn arc_choose(
            title: &str,
            text: &str,
            first: &str,
            second: &str,
            third: &str,
        ) -> Result<i32>;
        fn arc_create_wall(
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            height: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_column(
            x: f64,
            y: f64,
            height: f64,
            angle: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_object(
            name: &str,
            x: f64,
            y: f64,
            angle: f64,
            width: f64,
            depth: f64,
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_slab(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            thickness: f64,
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_beam(
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_roof(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            slope: f64,
            overhang: f64,
            level: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_zone(
            x: f64,
            y: f64,
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            name: &str,
            number: &str,
            height: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_line(x1: f64, y1: f64, x2: f64, y2: f64, story: f64) -> Result<ArcGuid>;
        fn arc_create_polyline(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_arc(
            circle: bool,
            x: f64,
            y: f64,
            radius: f64,
            begin: f64,
            end: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_fill(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_text(
            x: f64,
            y: f64,
            content: &str,
            size: f64,
            angle: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_opening(
            door: bool,
            wall: &ArcGuid,
            name: &str,
            position: f64,
            width: f64,
            height: f64,
            sill: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_mesh(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            heights: &[f64],
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_shell(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            level: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_skylight(
            roof: &ArcGuid,
            name: &str,
            x: f64,
            y: f64,
            level: f64,
            width: f64,
            height: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_label(
            x: f64,
            y: f64,
            mid_x: f64,
            mid_y: f64,
            end_x: f64,
            end_y: f64,
            default_position: bool,
            content: &str,
            attached: bool,
            parent: &ArcGuid,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_dimension(
            points: &[f64],
            x: f64,
            y: f64,
            dx: f64,
            dy: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_revolved_shell(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            x: f64,
            y: f64,
            start: f64,
            sweep: f64,
            level: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_ruled_shell(
            points1: &[f64],
            ends1: &[i32],
            arcs1: &[f64],
            points2: &[f64],
            ends2: &[i32],
            arcs2: &[f64],
            x1: f64,
            y1: f64,
            x2: f64,
            y2: f64,
            level: f64,
            thickness: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_curtain_wall(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            height: f64,
            level: f64,
            columns: &[f64],
            rows: &[f64],
            panels: &[&str],
            panel_parts: &[u8],
            panel_ends: &[i32],
            flipped: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_curtain_wall_panel_types() -> Result<Vec<String>>;
        fn arc_create_stair(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            turns: &[i32],
            segments: &[i32],
            height: f64,
            width: f64,
            steps: i32,
            riser_height: f64,
            tread_depth: f64,
            level: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_railing(
            points: &[f64],
            ends: &[i32],
            arcs: &[f64],
            height: f64,
            level: f64,
            toprail: f64,
            handrail: f64,
            rails: f64,
            posts: f64,
            handrail_height: f64,
            rail_height: f64,
            post_offset: f64,
            distribution: f64,
            pattern_size: f64,
            inner_posts: f64,
            inner_post_gap: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_create_wall_dimension(wall: &ArcGuid, x: f64, y: f64, story: f64)
        -> Result<ArcGuid>;
        fn arc_create_element_dimension(
            elements: &[ArcGuid],
            nearby: &[f64],
            x: f64,
            y: f64,
            dx: f64,
            dy: f64,
            story: f64,
        ) -> Result<ArcGuid>;
        fn arc_group(guids: &[ArcGuid]) -> Result<ArcGuid>;
        fn arc_set_tag(guid: &ArcGuid, tag: &str) -> Result<()>;
        fn arc_tag(guid: &ArcGuid) -> Result<String>;
        fn arc_undoable(name: &str, action: &mut UndoAction) -> Result<()>;
        fn arc_selection() -> Result<Vec<ArcGuid>>;
        fn arc_elements(type_id: i32) -> Result<Vec<ArcGuid>>;
        fn arc_delete(guids: &[ArcGuid]) -> Result<()>;
    }

    impl Vec<ArcGuid> {}
}

use super::from_host::*;

#[cxx::bridge]
pub(super) mod ffi {
    extern "Rust" {
        fn arc_emit_element(code: i32, guid: &ArcGuid, type_id: i32);
        fn arc_emit_selection(last: &ArcGuid);
        fn arc_emit_tool(type_id: i32);
        fn arc_emit_defaults(type_id: i32);
        fn arc_emit_project(code: i32);
        fn arc_emit_view(code: i32, map: i32, item: &ArcGuid);
        fn arc_emit_replacements(triples: &[i32]);
        fn arc_emit_reservation(
            reserved: &[ArcGuid],
            owners: &[i32],
            released: &[ArcGuid],
            deleted: &[ArcGuid],
        );
        fn arc_emit_lock(object: &ArcGuid, owner: i32);
        fn arc_emit_license(borrowed: bool);
        fn arc_emit_attributes(kind: i32, attributes: &[ArcGuid]);
        fn arc_emit_window(id: &ArcGuid, code: i32);
    }

    unsafe extern "C++" {
        include!("cpp/events.h");

        type ArcGuid = crate::Guid;

        fn arc_events_listen(source: i32, map: i32, on: bool) -> Result<()>;
        fn arc_events_observe(guid: &ArcGuid, on: bool) -> Result<()>;
        fn arc_events_open_window(id: &ArcGuid, title: &str) -> Result<()>;
    }
}

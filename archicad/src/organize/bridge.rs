#[cxx::bridge]
pub(super) mod ffi {
    struct ArcCombination {
        index: i32,
        name: String,
    }

    struct ArcLibrary {
        name: String,
        path: String,
        kind: i32,
        available: bool,
        read_only: bool,
    }

    struct ArcLibraryPart {
        index: i32,
        name: String,
        file: String,
        kind: i32,
        placeable: bool,
        missing: bool,
        id: String,
        parent_id: String,
    }

    struct ArcHotlink {
        guid: ArcGuid,
        name: String,
        source: String,
        xref: bool,
        instances: i32,
    }

    struct ArcIssue {
        guid: ArcGuid,
        name: String,
        tag: String,
    }

    struct ArcIssueComment {
        author: String,
        text: String,
    }

    struct ArcConflict {
        element: ArcGuid,
        user: i32,
    }

    unsafe extern "C++" {
        include!("cpp/organize.h");

        type ArcGuid = crate::Guid;

        fn arc_go_to_story(index: i16) -> Result<()>;
        fn arc_insert_story(index: i16, above: bool, name: &str, height: f64) -> Result<()>;
        fn arc_rename_story(index: i16, name: &str) -> Result<()>;
        fn arc_set_story_height(index: i16, height: f64) -> Result<()>;
        fn arc_set_story_elevation(index: i16, level: f64) -> Result<()>;
        fn arc_delete_story(index: i16) -> Result<()>;

        fn arc_set_layer_flag(layer: i32, locked: bool, on: bool) -> Result<()>;
        fn arc_layer_combinations() -> Result<Vec<ArcCombination>>;
        fn arc_apply_layer_combination(index: i32) -> Result<()>;
        fn arc_save_layer_combination(name: &str) -> Result<ArcCombination>;

        fn arc_ungroup(guids: &[ArcGuid]) -> Result<()>;
        fn arc_group_members(guid: &ArcGuid) -> Result<Vec<ArcGuid>>;
        fn arc_groups_suspended() -> Result<bool>;
        fn arc_suspend_groups(on: bool) -> Result<()>;

        fn arc_set_locked(guids: &[ArcGuid], locked: bool) -> Result<()>;
        fn arc_is_locked(guid: &ArcGuid) -> Result<bool>;
        fn arc_arrange(guids: &[ArcGuid], order: i32) -> Result<()>;

        fn arc_renovation_status(guid: &ArcGuid) -> Result<i32>;
        fn arc_set_renovation_status(guids: &[ArcGuid], status: i32) -> Result<()>;

        fn arc_libraries() -> Result<Vec<ArcLibrary>>;
        fn arc_reload_libraries() -> Result<()>;
        fn arc_library_parts() -> Result<Vec<ArcLibraryPart>>;

        fn arc_hotlinks() -> Result<Vec<ArcHotlink>>;
        fn arc_update_hotlink(guid: &ArcGuid) -> Result<()>;
        fn arc_break_hotlink(guid: &ArcGuid) -> Result<()>;
        fn arc_delete_hotlink(guid: &ArcGuid) -> Result<()>;

        fn arc_issues() -> Result<Vec<ArcIssue>>;
        fn arc_create_issue(name: &str) -> Result<ArcGuid>;
        fn arc_delete_issue(issue: &ArcGuid) -> Result<()>;
        fn arc_issue_attach(issue: &ArcGuid, elements: &[ArcGuid]) -> Result<()>;
        fn arc_issue_detach(issue: &ArcGuid, elements: &[ArcGuid]) -> Result<()>;
        fn arc_issue_elements(issue: &ArcGuid) -> Result<Vec<ArcGuid>>;
        fn arc_issue_comment(issue: &ArcGuid, author: &str, text: &str) -> Result<()>;
        fn arc_issue_comments(issue: &ArcGuid) -> Result<Vec<ArcIssueComment>>;

        fn arc_teamwork_connected() -> Result<bool>;
        fn arc_reserve(guids: &[ArcGuid]) -> Result<Vec<ArcConflict>>;
        fn arc_release(guids: &[ArcGuid]) -> Result<()>;
    }
}

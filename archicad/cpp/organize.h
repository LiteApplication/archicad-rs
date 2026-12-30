#pragma once
#include "cpp/common.h"

struct ArcCombination;
struct ArcLibrary;
struct ArcLibraryPart;
struct ArcHotlink;
struct ArcIssue;
struct ArcIssueComment;
struct ArcConflict;

void arc_go_to_story(std::int16_t index);
void arc_insert_story(std::int16_t index, bool above, rust::Str name, double height);
void arc_rename_story(std::int16_t index, rust::Str name);
void arc_set_story_height(std::int16_t index, double height);
void arc_set_story_elevation(std::int16_t index, double level);
void arc_delete_story(std::int16_t index);

void arc_set_layer_flag(std::int32_t layer, bool locked, bool on);
rust::Vec<ArcCombination> arc_layer_combinations();
void arc_apply_layer_combination(std::int32_t index);
ArcCombination arc_save_layer_combination(rust::Str name);

void arc_ungroup(rust::Slice<const ArcGuid> guids);
rust::Vec<ArcGuid> arc_group_members(const ArcGuid &guid);
bool arc_groups_suspended();
void arc_suspend_groups(bool on);

void arc_set_locked(rust::Slice<const ArcGuid> guids, bool locked);
bool arc_is_locked(const ArcGuid &guid);
void arc_arrange(rust::Slice<const ArcGuid> guids, std::int32_t order);

std::int32_t arc_renovation_status(const ArcGuid &guid);
void arc_set_renovation_status(rust::Slice<const ArcGuid> guids, std::int32_t status);

rust::Vec<ArcLibrary> arc_libraries();
void arc_reload_libraries();
rust::Vec<ArcLibraryPart> arc_library_parts();

rust::Vec<ArcHotlink> arc_hotlinks();
void arc_update_hotlink(const ArcGuid &guid);
void arc_break_hotlink(const ArcGuid &guid);
void arc_delete_hotlink(const ArcGuid &guid);

rust::Vec<ArcIssue> arc_issues();
ArcGuid arc_create_issue(rust::Str name);
void arc_delete_issue(const ArcGuid &issue);
void arc_issue_attach(const ArcGuid &issue, rust::Slice<const ArcGuid> elements);
void arc_issue_detach(const ArcGuid &issue, rust::Slice<const ArcGuid> elements);
rust::Vec<ArcGuid> arc_issue_elements(const ArcGuid &issue);
void arc_issue_comment(const ArcGuid &issue, rust::Str author, rust::Str text);
rust::Vec<ArcIssueComment> arc_issue_comments(const ArcGuid &issue);

bool arc_teamwork_connected();
rust::Vec<ArcConflict> arc_reserve(rust::Slice<const ArcGuid> guids);
void arc_release(rust::Slice<const ArcGuid> guids);

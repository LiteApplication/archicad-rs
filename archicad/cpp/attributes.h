#pragma once
#include "cpp/common.h"

struct ArcAmFolder;
struct ArcAmContent;
struct ArcAmPen;

void arc_am_delete(std::int32_t kind, rust::Slice<const std::int32_t> indices);
ArcAmFolder arc_am_create_folder(std::int32_t kind, const rust::Vec<rust::String> &path);
ArcAmContent arc_am_folder_content(std::int32_t kind, const rust::Vec<rust::String> &path);
void arc_am_move_attributes(std::int32_t kind, rust::Slice<const std::int32_t> indices,
                            const rust::Vec<rust::String> &target);
void arc_am_move_folder(std::int32_t kind, const rust::Vec<rust::String> &path,
                        const rust::Vec<rust::String> &target);
void arc_am_rename_folder(std::int32_t kind, const rust::Vec<rust::String> &path, rust::Str name);
void arc_am_delete_folder(std::int32_t kind, const rust::Vec<rust::String> &path);
ArcAmPen arc_am_pen(std::int16_t index);
void arc_am_set_pen(std::int16_t index, double red, double green, double blue, double width, rust::Str description);

#pragma once
#include "cpp/common.h"

struct RawPrimitive;
struct RawGridLine;
struct RawReduction;

rust::Vec<RawPrimitive> arc_drawing_element(const ArcGuid &guid);
rust::Vec<RawPrimitive> arc_drawing_element_with(const ArcGuid &guid, bool dontClip, bool allStories);
rust::Vec<RawPrimitive> arc_drawing_library_part(std::int32_t index, const ArcGuid &instance);
rust::Vec<RawPrimitive> arc_drawing_story_levels();
rust::Vec<RawGridLine> arc_drawing_grid_lines();
rust::Vec<RawReduction> arc_drawing_room_reductions(const ArcGuid &zone);

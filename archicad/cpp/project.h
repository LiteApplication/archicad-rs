#pragma once
#include "cpp/common.h"

struct ArcStory;
struct ArcLayer;

rust::Vec<ArcStory> arc_stories();
std::int16_t arc_current_story();
rust::Vec<ArcLayer> arc_layers();
ArcLayer arc_ensure_layer(rust::Str name);
void arc_move_to_layer(rust::Slice<const ArcGuid> guids, std::int32_t layer);

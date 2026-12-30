#pragma once
#include "cpp/common.h"

void arc_events_listen(std::int32_t source, std::int32_t map, bool on);
void arc_events_observe(const ArcGuid &guid, bool on);
void arc_events_open_window(const ArcGuid &id, rust::Str title);

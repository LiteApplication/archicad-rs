#pragma once
#include "cpp/common.h"

struct ArcDbDatabase;

rust::Vec<ArcDbDatabase> arc_db_list(std::int32_t kind);
ArcDbDatabase arc_db_current_window();
void arc_db_show(std::int32_t kind, const ArcGuid &id);

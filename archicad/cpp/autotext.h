#pragma once
#include "cpp/common.h"

struct ArcAutoText;

rust::Vec<ArcAutoText> arc_autotexts(std::int32_t type);
void arc_set_autotext(rust::Str key, rust::Str value);
void arc_create_info_field(rust::Str name);
void arc_delete_info_field(rust::Str key);
rust::String arc_interpret_autotext(rust::Str key, const ArcGuid &element);
rust::Vec<ArcAutoText> arc_element_autotexts(const ArcGuid &element);

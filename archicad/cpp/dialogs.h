#pragma once
#include "cpp/common.h"

struct ArcField;
struct ArcHandler;

std::int32_t arc_dialogs_modal(rust::Str title, rust::Slice<ArcField> fields,
                               rust::Slice<const rust::String> buttons, ArcHandler &handler, bool watch);
std::int32_t arc_dialogs_palette(rust::Str title, rust::Slice<const rust::String> buttons);
void arc_dialogs_hide(rust::Str title);
void arc_dialogs_close_all();

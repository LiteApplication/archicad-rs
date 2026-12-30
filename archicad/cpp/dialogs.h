#pragma once
#include "cpp/common.h"

struct ArcField;
struct ArcHandler;

std::int32_t arc_dialogs_modal(rust::Str title, rust::Slice<ArcField> fields,
                               rust::Slice<const rust::String> buttons, ArcHandler &handler, bool watch);
std::int32_t arc_dialogs_palette(rust::Str title, rust::Slice<const rust::String> buttons, bool resizable,
                                 bool dockable);
void arc_dialogs_hide(rust::Str title);
void arc_dialogs_dock(rust::Str title, bool docked);
bool arc_dialogs_is_docked(rust::Str title);
void arc_dialogs_close_all();
std::int16_t arc_dialogs_icon(rust::Str name);
void arc_dialogs_pet_palette(rust::Slice<const std::int16_t> icons, std::size_t columns);

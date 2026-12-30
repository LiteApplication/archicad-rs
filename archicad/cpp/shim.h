#pragma once
#include "cpp/common.h"

struct UndoAction;

void arc_alert(rust::Str title, rust::Str text);
std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third);
ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story);
ArcGuid arc_create_column(double x, double y, double height, double angle, double story);
ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story);
void arc_report(rust::Str text);
void arc_undoable(rust::Str name, UndoAction &action);
rust::Vec<ArcGuid> arc_selection();
rust::Vec<ArcGuid> arc_elements(std::int32_t typeId);
void arc_delete(rust::Slice<const ArcGuid> guids);

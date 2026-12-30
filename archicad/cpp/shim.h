#pragma once
#include "cpp/common.h"

struct UndoAction;

void arc_alert(rust::Str title, rust::Str text);
std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third);
ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story);
ArcGuid arc_create_column(double x, double y, double height, double angle, double story);
ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story);
ArcGuid arc_create_slab(rust::Slice<const double> points, double thickness, double level, double story);
ArcGuid arc_create_beam(double x1, double y1, double x2, double y2, double level, double story);
ArcGuid arc_create_roof(rust::Slice<const double> points, double slope, double overhang, double level,
                        double thickness, double story);
ArcGuid arc_create_zone(double x, double y, rust::Slice<const double> points, rust::Str name, rust::Str number,
                        double height, double story);
ArcGuid arc_create_line(double x1, double y1, double x2, double y2, double story);
ArcGuid arc_create_polyline(rust::Slice<const double> points, double story);
ArcGuid arc_create_arc(bool circle, double x, double y, double radius, double begin, double end, double story);
ArcGuid arc_create_fill(rust::Slice<const double> points, double story);
ArcGuid arc_create_text(double x, double y, rust::Str content, double size, double angle, double story);
ArcGuid arc_create_opening(bool door, const ArcGuid &wall, rust::Str name, double position, double width,
                           double height, double sill);
ArcGuid arc_group(rust::Slice<const ArcGuid> guids);
void arc_set_tag(const ArcGuid &guid, rust::Str tag);
rust::String arc_tag(const ArcGuid &guid);
void arc_report(rust::Str text);
void arc_undoable(rust::Str name, UndoAction &action);
rust::Vec<ArcGuid> arc_selection();
rust::Vec<ArcGuid> arc_elements(std::int32_t typeId);
void arc_delete(rust::Slice<const ArcGuid> guids);

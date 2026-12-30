#pragma once
#include "cpp/common.h"

struct ElementData;
struct OutlineData;
enum class EditCommand : ::std::uint8_t;

ElementData arc_element_info(const ArcGuid &guid);
void arc_element_move(rust::Slice<const ArcGuid> guids, double dx, double dy);
void arc_element_select(rust::Slice<const ArcGuid> guids);
void arc_element_resize(const ArcGuid &guid, double height, double thickness, double width, double depth);
rust::Vec<ArcGuid> arc_element_transform(rust::Slice<const ArcGuid> guids, EditCommand command, bool copy,
                                         rust::Slice<const double> points);
void arc_element_set_story(rust::Slice<const ArcGuid> guids, std::int16_t story);
void arc_element_set_ends(const ArcGuid &guid, double x1, double y1, double x2, double y2);
void arc_element_change_wall(const ArcGuid &guid, rust::Slice<const double> values);
void arc_element_change_slab(const ArcGuid &guid, rust::Slice<const double> values);
void arc_element_change_object(const ArcGuid &guid, rust::Slice<const double> values, rust::Str name);
void arc_element_change_opening(const ArcGuid &guid, rust::Slice<const double> values);
OutlineData arc_element_outline(const ArcGuid &guid);
void arc_element_set_outline(const ArcGuid &guid, rust::Slice<const double> coords,
                             rust::Slice<const std::int32_t> ends, rust::Slice<const double> arcs);

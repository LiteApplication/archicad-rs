#pragma once
#include "cpp/common.h"

struct ElementData;

ElementData arc_element_info(const ArcGuid &guid);
void arc_element_move(rust::Slice<const ArcGuid> guids, double dx, double dy);
void arc_element_select(rust::Slice<const ArcGuid> guids);
void arc_element_resize(const ArcGuid &guid, double height, double thickness, double width, double depth);

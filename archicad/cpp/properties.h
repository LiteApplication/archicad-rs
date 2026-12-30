#pragma once
#include "cpp/common.h"

struct PropertyValueRaw;
struct PropertyReadingRaw;
struct PropertyDefinitionRaw;

rust::Vec<PropertyDefinitionRaw> arc_property_definitions(const ArcGuid &element);
PropertyReadingRaw arc_property_get(const ArcGuid &element, const ArcGuid &property);
rust::String arc_property_display(const ArcGuid &element, const ArcGuid &property);
void arc_property_set(const ArcGuid &element, const ArcGuid &property, bool list,
                      rust::Slice<const PropertyValueRaw> values);

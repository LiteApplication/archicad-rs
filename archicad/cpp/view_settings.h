#pragma once
#include "cpp/common.h"

struct ArcViewFilter;
struct ArcViewCombination;
struct ArcViewOptions;

rust::Vec<ArcViewFilter> arc_renovation_filters();
ArcGuid arc_renovation_filter();
void arc_set_renovation_filter(const ArcGuid &id);
rust::Vec<ArcViewCombination> arc_model_view_combinations();
ArcViewOptions arc_view_options();
std::int32_t arc_current_layer_combination();
void arc_set_current_layer_combination(std::int32_t index);

#pragma once
#include "cpp/common.h"

struct ArcGdlParameter;
struct ArcGdlChange;

rust::Vec<ArcGdlParameter> arc_gdl_parameters(const ArcGuid &guid);
void arc_gdl_set(const ArcGuid &guid, rust::Slice<const ArcGdlChange> changes);

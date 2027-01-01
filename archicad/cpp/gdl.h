#pragma once
#include "cpp/common.h"

struct ArcGdlParameter;
struct ArcGdlChange;

namespace arc {
// Archicad draws a library part from its parameters A and B, not from the size in the element.
// Gives `params` the size (metres, NaN: leave as it is) and what the parameter script of `owner`
// derives from it. `owner` is a placed element, or has a null guid and `libInd` is the part of a
// new one.
void fitParams(API_AddParType **&params, const API_Elem_Head &owner, Int32 libInd, double a, double b);
} // namespace arc

rust::Vec<ArcGdlParameter> arc_gdl_parameters(const ArcGuid &guid);
void arc_gdl_set(const ArcGuid &guid, rust::Slice<const ArcGdlChange> changes);

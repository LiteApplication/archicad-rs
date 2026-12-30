#pragma once
#include "cpp/common.h"

// Called by the entry points in shim.cpp.
GSErrCode arc_integration_register();
GSErrCode arc_integration_install();
void arc_integration_free();

bool arc_integration_declared(std::int32_t kind, rust::Str id);
void arc_integration_refresh(bool classification);

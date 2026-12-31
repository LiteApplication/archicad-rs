#pragma once
#include "cpp/common.h"

// Called from RegisterInterface and Initialize in shim.cpp.
void arc_addons_register();
void arc_addons_install();

void arc_addons_call(std::uint32_t developer_id, std::uint32_t local_id);

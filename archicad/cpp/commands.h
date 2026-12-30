#pragma once
#include "cpp/common.h"

rust::String arc_commands_execute(rust::Str command, rust::Str parameters);
void arc_commands_register(std::size_t id, rust::Str space, rust::Str name, rust::Str definitions,
                           rust::Str input, rust::Str response);

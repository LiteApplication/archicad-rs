#pragma once
#include "cpp/common.h"

void arc_pw_open(rust::Str title, std::int32_t phases);
void arc_pw_next_phase(rust::Str subtitle, std::int32_t max);
void arc_pw_set(std::int32_t value);
bool arc_pw_canceled();
void arc_pw_close();

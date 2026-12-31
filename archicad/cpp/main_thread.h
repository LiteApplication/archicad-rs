#pragma once
#include "cpp/common.h"

// Called from RegisterInterface and Initialize in shim.cpp.
void arc_main_thread_register();
void arc_main_thread_install();

void arc_main_thread_enable();
// May be called from any thread, once arc_main_thread_enable has returned.
void arc_main_thread_post();

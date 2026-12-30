#pragma once
#include "cpp/common.h"

std::int32_t arc_load_preferences(rust::Vec<std::uint8_t> &data, bool &foreign);
void arc_save_preferences(std::int32_t version, rust::Slice<const std::uint8_t> data);
void arc_save_old_preferences(std::uint32_t archicad, std::int32_t version,
                              rust::Slice<const std::uint8_t> data);

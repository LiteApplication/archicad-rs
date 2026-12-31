#pragma once
#include "cpp/common.h"

struct ArcPicture;

ArcGuid arc_picture_create(rust::Slice<const std::uint8_t> content, std::uint8_t format, rust::Str name,
                           const ArcPicture &picture, std::int16_t pixels_x, std::int16_t pixels_y, double story);
ArcPicture arc_picture_info(const ArcGuid &guid);

#pragma once
#include "cpp/common.h"

struct Feedback;

// Each returns false when the user cancels; every other failure throws.
bool arc_input_point(rust::Str prompt, double &x, double &y);
bool arc_input_line_from(rust::Str prompt, double fromX, double fromY, double &x, double &y);
bool arc_input_point_fed(rust::Str prompt, Feedback &feedback, double &x, double &y);
bool arc_input_line_fed(rust::Str prompt, double fromX, double fromY, Feedback &feedback, double &x, double &y);
bool arc_input_arc(rust::Str prompt, double centerX, double centerY, double fromX, double fromY,
                   Feedback &feedback, double &x, double &y, bool &negative);
// One guid, or none when the user cancels.
rust::Vec<ArcGuid> arc_input_element(rust::Str prompt);

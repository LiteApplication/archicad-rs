#pragma once
#include "cpp/common.h"

struct ArcPlace;
struct ArcLocation;

ArcPlace arc_place();
void arc_set_place(const ArcPlace &place);
ArcPlace arc_calc_sun(const ArcPlace &place);
ArcLocation arc_location();
void arc_set_location(const ArcLocation &location);
rust::Vec<double> arc_survey_transformation();
bool arc_survey_point_visible();
void arc_set_survey_point_visible(bool visible);
bool arc_survey_point_locked();
void arc_set_survey_point_locked(bool locked);

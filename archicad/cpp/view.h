#pragma once
#include "cpp/common.h"

struct RawBox;
struct RawArea;
struct RawProjection;
struct RawCutPlane;
struct RawCutting;
struct RawStyles;
struct RawPlace;
struct RawFilter;

void arc_view_zoom_to(rust::Slice<const ArcGuid> guids);
void arc_view_zoom_to_selection();
void arc_view_zoom_to_fit();
RawArea arc_view_zoom();
void arc_view_set_zoom(double x_min, double y_min, double x_max, double y_max);
RawBox arc_view_bounds(const ArcGuid &guid);
void arc_view_highlight(rust::Slice<const ArcGuid> guids, rust::Slice<const double> colors, bool wireframe,
                        rust::Slice<const double> others);
void arc_view_clear_highlight();
void arc_view_show_selection_in_3d();
void arc_view_show_all_in_3d();
RawProjection arc_view_projection();
void arc_view_set_projection(const RawProjection &projection);
void arc_view_set_perspective_mode(bool perspective);
RawCutting arc_view_cutting();
void arc_view_set_cutting_enabled(bool enabled);
void arc_view_set_cutting_planes(rust::Slice<const RawCutPlane> planes);
RawStyles arc_view_styles();
void arc_view_set_style(rust::Str name);
RawPlace arc_view_window();
RawPlace arc_view_database();
void arc_view_change_window(const RawPlace &place);
void arc_view_change_database(const RawPlace &place);
void arc_view_go_to_story(std::int16_t story);
bool arc_view_exists(const ArcGuid &guid);
RawFilter arc_view_filter();
void arc_view_set_filter(const RawFilter &filter);

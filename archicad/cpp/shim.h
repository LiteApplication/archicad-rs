#pragma once
#include "cpp/common.h"

struct UndoAction;

void arc_alert(rust::Str title, rust::Str text);
std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third);
ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story);
ArcGuid arc_create_column(double x, double y, double height, double angle, double story);
ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story);
ArcGuid arc_create_slab(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double thickness, double level, double story);
ArcGuid arc_create_beam(double x1, double y1, double x2, double y2, double level, double story);
ArcGuid arc_create_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double slope, double overhang, double level, double thickness, double story);
ArcGuid arc_create_zone(double x, double y, rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        rust::Str name, rust::Str number, double height, double story);
ArcGuid arc_create_line(double x1, double y1, double x2, double y2, double story);
ArcGuid arc_create_polyline(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                            double story);
ArcGuid arc_create_arc(bool circle, double x, double y, double radius, double begin, double end, double story);
ArcGuid arc_create_fill(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double story);
ArcGuid arc_create_text(double x, double y, rust::Str content, double size, double angle, double story);
ArcGuid arc_create_opening(bool door, const ArcGuid &wall, rust::Str name, double position, double width,
                           double height, double sill);
ArcGuid arc_create_mesh(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs, rust::Slice<const double> heights, double level,
                        double story);
ArcGuid arc_create_shell(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                         double x1, double y1, double x2, double y2, double level, double thickness, double story);
ArcGuid arc_create_skylight(const ArcGuid &roof, rust::Str name, double x, double y, double level, double width,
                            double height);
ArcGuid arc_create_label(double x, double y, double midX, double midY, double endX, double endY,
                         bool defaultPosition, rust::Str content, bool attached, const ArcGuid &parent, double story);
ArcGuid arc_create_dimension(rust::Slice<const double> points, double x, double y, double dx, double dy,
                             double story);
ArcGuid arc_create_revolved_shell(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                  rust::Slice<const double> arcs, double x, double y, double start, double sweep,
                                  double level, double thickness, double story);
ArcGuid arc_create_ruled_shell(rust::Slice<const double> points1, rust::Slice<const std::int32_t> ends1,
                               rust::Slice<const double> arcs1, rust::Slice<const double> points2,
                               rust::Slice<const std::int32_t> ends2, rust::Slice<const double> arcs2, double x1,
                               double y1, double x2, double y2, double level, double thickness, double story);
ArcGuid arc_create_curtain_wall(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                rust::Slice<const double> arcs, double height, double level,
                                rust::Slice<const double> columns, rust::Slice<const double> rows,
                                rust::Slice<const rust::Str> panels, rust::Slice<const std::uint8_t> panelParts,
                                rust::Slice<const std::int32_t> panelEnds,
                                double flipped, double story);
rust::Vec<rust::String> arc_curtain_wall_panel_types();
ArcGuid arc_create_stair(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                         rust::Slice<const double> arcs, rust::Slice<const std::int32_t> turns,
                         rust::Slice<const std::int32_t> segments, double height, double width, std::int32_t steps,
                         double riserHeight, double treadDepth, double level, double story);
ArcGuid arc_create_railing(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                           rust::Slice<const double> arcs, double height, double level, double toprail,
                           double handrail, double rails, double posts, double handrailHeight, double railHeight,
                           double postOffset, double distribution, double patternSize, double innerPosts,
                           double innerPostGap, double story);
ArcGuid arc_create_wall_dimension(const ArcGuid &wall, double x, double y, double story);
ArcGuid arc_create_element_dimension(rust::Slice<const ArcGuid> elements, rust::Slice<const double> nearby, double x,
                                    double y, double dx, double dy, double story);
ArcGuid arc_group(rust::Slice<const ArcGuid> guids);
void arc_set_tag(const ArcGuid &guid, rust::Str tag);
rust::String arc_tag(const ArcGuid &guid);
void arc_report(rust::Str text);
void arc_undoable(rust::Str name, UndoAction &action);
rust::Vec<ArcGuid> arc_selection();
rust::Vec<ArcGuid> arc_elements(std::int32_t typeId);
void arc_delete(rust::Slice<const ArcGuid> guids);

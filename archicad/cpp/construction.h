#pragma once
#include "cpp/common.h"

struct ArcBuild;
struct ArcDetails;

ArcGuid arc_construction_wall(double x1, double y1, double x2, double y2, double height, double thickness,
                              double arcAngle, double story, const ArcBuild &build);
ArcGuid arc_construction_polygon_wall(rust::Slice<const double> points, rust::Slice<const double> arcs,
                                      std::int32_t edge, double height, double story, const ArcBuild &build);
ArcGuid arc_construction_column(double x, double y, double height, double angle, double width, double depth,
                                double story, const ArcBuild &build);
ArcGuid arc_construction_beam(double x1, double y1, double x2, double y2, double level, double width, double height,
                              double story, const ArcBuild &build);
ArcGuid arc_construction_slab(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                              rust::Slice<const double> arcs, double thickness, double level, double story,
                              const ArcBuild &build);
ArcGuid arc_construction_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                              rust::Slice<const double> arcs, double slope, double overhang, double level,
                              double thickness, double story, const ArcBuild &build);
ArcGuid arc_construction_plane_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                    rust::Slice<const double> arcs, rust::Slice<const double> pivot, double slope,
                                    double level, double thickness, double story, const ArcBuild &build);
ArcGuid arc_construction_section(bool elevation, rust::Slice<const double> line, double depth, rust::Str name,
                                 rust::Str id, double story, const ArcBuild &build);
ArcGuid arc_construction_detail(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                rust::Slice<const double> arcs, rust::Str name, rust::Str id, double story,
                                const ArcBuild &build);

ArcDetails arc_construction_details(const ArcGuid &guid);
void arc_construction_change(const ArcGuid &guid, const ArcBuild &build);
void arc_construction_change_column(const ArcGuid &guid, rust::Slice<const double> values);
void arc_construction_change_beam(const ArcGuid &guid, rust::Slice<const double> values);
void arc_construction_change_roof(const ArcGuid &guid, rust::Slice<const double> values);
void arc_construction_change_zone(const ArcGuid &guid, rust::Slice<const double> values, rust::Str name,
                                  rust::Str number);

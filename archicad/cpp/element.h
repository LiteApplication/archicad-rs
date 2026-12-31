#pragma once
#include "cpp/common.h"

struct ElementData;
struct HeaderData;
struct CollisionData;
struct OutlineData;
struct MeshData;
struct ShellData;
enum class EditCommand : ::std::uint8_t;

ElementData arc_element_info(const ArcGuid &guid);
rust::Vec<HeaderData> arc_element_headers(rust::Slice<const ArcGuid> guids, bool all);
rust::Vec<CollisionData> arc_element_collisions(rust::Slice<const ArcGuid> first, rust::Slice<const ArcGuid> second,
                                                double volumeTolerance, bool checkSurfaces, double surfaceTolerance);
void arc_element_move(rust::Slice<const ArcGuid> guids, double dx, double dy);
void arc_element_select(rust::Slice<const ArcGuid> guids);
void arc_element_resize(const ArcGuid &guid, double height, double thickness, double width, double depth);
rust::Vec<ArcGuid> arc_element_transform(rust::Slice<const ArcGuid> guids, EditCommand command, bool copy,
                                         rust::Slice<const double> points);
void arc_element_set_story(rust::Slice<const ArcGuid> guids, std::int16_t story);
void arc_element_set_ends(const ArcGuid &guid, double x1, double y1, double x2, double y2);
void arc_element_change_wall(const ArcGuid &guid, rust::Slice<const double> values);
void arc_element_change_slab(const ArcGuid &guid, rust::Slice<const double> values);
void arc_element_change_object(const ArcGuid &guid, rust::Slice<const double> values, rust::Str name);
void arc_element_change_opening(const ArcGuid &guid, rust::Slice<const double> values);
OutlineData arc_element_outline(const ArcGuid &guid);
void arc_element_set_outline(const ArcGuid &guid, rust::Slice<const double> coords,
                             rust::Slice<const std::int32_t> ends, rust::Slice<const double> arcs);
MeshData arc_element_mesh(const ArcGuid &guid);
void arc_element_set_mesh(const ArcGuid &guid, const OutlineData &outline, rust::Slice<const double> heights,
                          rust::Slice<const double> lines, rust::Slice<const std::int32_t> line_ends);
ShellData arc_element_shell(const ArcGuid &guid);
void arc_element_add_shell_hole(const ArcGuid &guid, const OutlineData &hole);
void arc_element_remove_shell_hole(const ArcGuid &guid, std::size_t index);
void arc_element_set_shell_contour(const ArcGuid &guid, const OutlineData &contour);
void arc_element_set_shell(const ArcGuid &guid, rust::Slice<const OutlineData> profiles,
                           rust::Slice<const OutlineData> contours);

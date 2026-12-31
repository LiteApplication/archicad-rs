#pragma once
#include "cpp/common.h"

struct ArcDocItem;
struct ArcDocSet;
struct ArcDocLayout;
struct ArcDocDatabase;
struct ArcDocImage;

rust::Vec<ArcDocItem> arc_doc_items(std::int32_t map);
rust::Vec<ArcDocSet> arc_doc_publisher_sets();
rust::Vec<ArcDocItem> arc_doc_publisher_items(const ArcGuid &set);
void arc_doc_open_view(const ArcGuid &id);
ArcGuid arc_doc_save_view(const ArcGuid &source, const ArcGuid &folder, rust::Str name);
ArcGuid arc_doc_new_folder(const ArcGuid &parent, rust::Str name);
void arc_doc_rename_view(const ArcGuid &id, rust::Str name);
void arc_doc_delete_view(const ArcGuid &id);
rust::Vec<ArcDocLayout> arc_doc_layouts(bool master);
ArcGuid arc_doc_create_master_layout(rust::Str name, double width, double height, double left, double top,
                                     double right, double bottom);
ArcGuid arc_doc_create_layout(rust::Str name, const ArcGuid &master);
void arc_doc_delete_layout(const ArcGuid &id, bool master);
ArcDocDatabase arc_doc_show_layout(const ArcGuid &id, bool master);
void arc_doc_restore_database(const ArcDocDatabase &database);
ArcGuid arc_doc_place_drawing(const ArcGuid &view, double x, double y);
void arc_doc_update_drawings(rust::Slice<const ArcGuid> drawings);
void arc_doc_publish(const ArcGuid &set, rust::Str folder, rust::Slice<const ArcGuid> items);
void arc_doc_save();
void arc_doc_save_project(rust::Str path, bool archive);
void arc_doc_export_pdf(rust::Str path, double width, double height, double left, double top, double right,
                        double bottom);
void arc_doc_export_image(rust::Str path, std::int32_t format);
// Brings the floor plan to the front, zoomed to the box (metres), or to everything when `whole`.
void arc_doc_show_floor_plan(bool whole, double xMin, double yMin, double xMax, double yMax);
void arc_doc_show_3d();
// Writes a PNG of the 3D window through the API (Archicad 30 on). False when it cannot.
bool arc_doc_save_3d_image(rust::Str path);
// The pixels of the drawing area of Archicad's own window, read with GDI (Windows only).
ArcDocImage arc_doc_capture_window();
rust::Vec<rust::String> arc_doc_ifc_translators();
void arc_doc_export_ifc(rust::Str path, rust::Str translator, std::int32_t elements);
void arc_doc_print();
bool arc_doc_is_demo();
void arc_doc_export_dwg(rust::Str path, rust::Str translator);
void arc_doc_print_with(std::int32_t area, std::int32_t scale, bool fit, bool grid, bool black);
bool arc_publishing_declared(rust::Str id);

// The publisher formats of the add-on, called by cpp/shim.cpp.
GSErrCode arc_publishing_register();
GSErrCode arc_publishing_install();
void arc_publishing_free();

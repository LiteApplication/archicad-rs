// Entry points Archicad calls, plus the few helpers that are not worth generating.
#include "cpp/shim.h"
#include "archicad/src/native.rs.h"

#include "CH.hpp"
#include "DGModule.hpp"
#include "RS.hpp"

#include <algorithm>
#include <cmath>

namespace {
constexpr short kInfoStrings = 32000;
constexpr short kMenuStrings = 32500;

GSErrCode onMenu(const API_MenuParams *params) {
    if (params->menuItemRef.menuResID == kMenuStrings)
        arc_on_menu(params->menuItemRef.itemIndex);
    return NoError;
}
// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

// A new element starts from the current settings of its tool.
void toolDefaults(API_Element &element, API_ElemTypeID type, API_ElementMemo *memo) {
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(type);
#else
    element.header.typeID = type;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, memo));
}

// NaN means: keep what the tool is set to.
void set(double &field, double value) {
    if (!std::isnan(value))
        field = value;
}

ArcGuid create(API_Element &element, API_ElementMemo *memo, double story) {
    if (!std::isnan(story))
        element.header.floorInd = static_cast<short>(story);
    arc::check(ACAPI_Element_Create(&element, memo));
    return arc::fromApi(element.header.guid);
}

// Finds a library part by name and puts its parameters in `memo`.
std::int32_t useLibraryPart(API_LibTypeID type, rust::Str name, API_ElementMemo &memo, double &width,
                            double &depth) {
    API_LibPart part = {};
    part.typeID = type;
    GS::ucsncpy(part.docu_UName, arc::uni(name).ToUStr().Get(), API_UniLongNameLen - 1);
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_LibraryPart_Search(&part, false, true);
#else
    const GSErrCode err = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    if (err != NoError)
        throw std::runtime_error("no library part named \"" + std::string(name.data(), name.size()) + "\"");

    Int32 count = 0;
    API_AddParType **params = nullptr;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_LibraryPart_GetParams(part.index, &width, &depth, &count, &params));
#else
    arc::check(ACAPI_LibPart_GetParams(part.index, &width, &depth, &count, &params));
#endif
    ACAPI_DisposeAddParHdl(&memo.params);
    memo.params = params;
    return part.index;
}

template <typename Handle> void drop(Handle &handle) {
    BMKillHandle(reinterpret_cast<GSHandle *>(&handle));
}

// An empty handle of `count` items.
template <typename T> T **allocate(std::size_t count) {
    T **handle = reinterpret_cast<T **>(BMAllocateHandle(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (handle == nullptr)
        throw std::runtime_error("out of memory");
    return handle;
}

// Fills the memo's handles with contours as Archicad stores them: coordinates from index 1, the
// last index of each contour in `pends`. Rust has closed and oriented them already.
API_Polygon path(rust::Slice<const double> xy, rust::Slice<const std::int32_t> ends,
                 rust::Slice<const double> arcs, API_Coord **&coords, Int32 **&pends, API_PolyArc **&parcs) {
    API_Polygon polygon = {};
    polygon.nCoords = static_cast<Int32>(xy.size() / 2);
    polygon.nSubPolys = static_cast<Int32>(ends.size());
    polygon.nArcs = static_cast<Int32>(arcs.size() / 3);
    drop(coords);
    drop(pends);
    drop(parcs);
    coords = allocate<API_Coord>(polygon.nCoords + 1);
    pends = allocate<Int32>(polygon.nSubPolys + 1);
    for (Int32 i = 0; i < polygon.nCoords; ++i)
        (*coords)[i + 1] = {xy[2 * i], xy[2 * i + 1]};
    for (Int32 i = 0; i < polygon.nSubPolys; ++i)
        (*pends)[i + 1] = ends[i];
    if (polygon.nArcs > 0) {
        parcs = allocate<API_PolyArc>(polygon.nArcs);
        for (Int32 i = 0; i < polygon.nArcs; ++i) {
            (*parcs)[i].begIndex = static_cast<Int32>(arcs[3 * i]);
            (*parcs)[i].endIndex = static_cast<Int32>(arcs[3 * i + 1]);
            (*parcs)[i].arcAngle = arcs[3 * i + 2];
        }
    }
    return polygon;
}

// Replaces the content of a text or text label.
void setText(API_TextType &text, API_ElementMemo &memo, rust::Str content) {
    text.nonBreaking = true; // no wrapping width to choose
    text.multiStyle = false;
    text.useEolPos = false;
    const GS::UniString string = arc::uni(content);
#if defined(ServerMainVers_2800)
    delete memo.textContent;
    memo.textContent = new GS::UniString(string);
#else
    text.charCode = CC_UniCode;
    drop(memo.textContent);
    memo.textContent = BMhAllClear((string.GetLength() + 1) * sizeof(GS::uchar_t));
    if (memo.textContent == nullptr)
        throw std::runtime_error("out of memory");
    GS::ucscpy(reinterpret_cast<GS::uchar_t *>(*memo.textContent), string.ToUStr().Get());
#endif
}

// A window or door comes with its marker, which has a memo of its own.
struct MarkerElement {
    API_SubElement data = {};
    ~MarkerElement() { ACAPI_DisposeElemMemoHdls(&data.memo); }
};

// Best effort: without it the marker keeps what GetDefaultsExt gave.
void markerParameters(API_Element &element, API_ElementMemo &memo) {
    API_LibPart part = {};
#if defined(ServerMainVers_2700)
    GSErrCode err = ACAPI_LibraryPart_GetMarkerParent(element.header.type, part);
    if (err == NoError)
        err = ACAPI_LibraryPart_Search(&part, false, true);
#elif defined(ServerMainVers_2600)
    GSErrCode err = ACAPI_Goodies_GetMarkerParent(element.header.type, part);
    if (err == NoError)
        err = ACAPI_LibPart_Search(&part, false, true);
#else
    GSErrCode err = ACAPI_Goodies(APIAny_GetMarkerParentID, &element.header.typeID, &part);
    if (err == NoError)
        err = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    if (err != NoError)
        return;
    double width = 0, depth = 0;
    Int32 count = 0;
    API_AddParType **params = nullptr;
#if defined(ServerMainVers_2700)
    err = ACAPI_LibraryPart_GetParams(part.index, &width, &depth, &count, &params);
#else
    err = ACAPI_LibPart_GetParams(part.index, &width, &depth, &count, &params);
#endif
    if (err == NoError) {
        ACAPI_DisposeAddParHdl(&memo.params);
        memo.params = params;
    }
}

API_Elem_Head headerOf(const ArcGuid &guid) {
    API_Elem_Head header = {};
    header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&header));
    return header;
}
} // namespace

API_AddonType CheckEnvironment(API_EnvirParams *envir) {
    RSGetIndString(&envir->addOnInfo.name, kInfoStrings, 1, ACAPI_GetOwnResModule());
    RSGetIndString(&envir->addOnInfo.description, kInfoStrings, 2, ACAPI_GetOwnResModule());
    return arc_preload() ? APIAddon_Preload : APIAddon_Normal;
}

GSErrCode RegisterInterface(void) {
    if (arc_menu_len() == 0)
        return NoError;
#if defined(ServerMainVers_2700)
    return ACAPI_MenuItem_RegisterMenu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#else
    return ACAPI_Register_Menu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#endif
}

GSErrCode Initialize(void) {
    GSErrCode err = NoError;
    if (arc_menu_len() != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_MenuItem_InstallMenuHandler(kMenuStrings, onMenu);
#else
        err = ACAPI_Install_MenuHandler(kMenuStrings, onMenu);
#endif
    if (err == NoError)
        arc_on_load();
    return err;
}

GSErrCode FreeData(void) {
    arc_on_unload();
    return NoError;
}

void arc_alert(rust::Str title, rust::Str text) {
    DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), "OK");
}

std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third) {
    return DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), arc::uni(first),
                   arc::uni(second), arc::uni(third));
}

ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story) {
    API_Element element = {};
    toolDefaults(element, API_WallID, nullptr);
    element.wall.begC = {x1, y1};
    element.wall.endC = {x2, y2};
    if (!std::isnan(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
    }
    set(element.wall.thickness, thickness);
    return create(element, nullptr, story);
}

ArcGuid arc_create_column(double x, double y, double height, double angle, double story) {
    API_Element element = {};
    toolDefaults(element, API_ColumnID, nullptr);
    element.column.origoPos = {x, y};
    if (!std::isnan(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
    }
    set(element.column.axisRotationAngle, angle);
    return create(element, nullptr, story);
}

ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_ObjectID, &memo.data);
    if (!name.empty()) {
        double partWidth = 0, partDepth = 0;
        element.object.libInd = useLibraryPart(APILib_ObjectID, name, memo.data, partWidth, partDepth);
        element.object.xRatio = partWidth;
        element.object.yRatio = partDepth;
    }
    element.object.pos = {x, y};
    set(element.object.angle, angle);
    set(element.object.xRatio, width);
    set(element.object.yRatio, depth);
    set(element.object.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_slab(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double thickness, double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_SlabID, nullptr);
    element.slab.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    set(element.slab.thickness, thickness);
    set(element.slab.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_beam(double x1, double y1, double x2, double y2, double level, double story) {
    API_Element element = {};
    Memo memo; // the tool's cross section is in here
    toolDefaults(element, API_BeamID, &memo.data);
    element.beam.begC = {x1, y1};
    element.beam.endC = {x2, y2};
    set(element.beam.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double slope, double overhang, double level, double thickness, double story) {
    API_Element element = {};
    Memo memo;
    element.roof.roofClass = API_PolyRoofID;
    toolDefaults(element, API_RoofID, nullptr);
    API_PolyRoofData &roof = element.roof.u.polyRoof;
    roof.pivotPolygon = path(points, ends, arcs, memo.data.additionalPolyCoords, memo.data.additionalPolyPends,
                             memo.data.additionalPolyParcs);
    if (!std::isnan(slope)) {
        roof.levelNum = 1;
        roof.levelData[0].levelAngle = slope;
    }
    if (!std::isnan(overhang)) {
        roof.overHangType = API_OffsetOverhang; // the contour follows from the pivot polygon
        roof.eavesOverHang = overhang;
    }
    set(element.roof.shellBase.level, level);
    set(element.roof.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_zone(double x, double y, rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        rust::Str name, rust::Str number, double height, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_ZoneID, &memo.data);
    element.zone.manual = !points.empty();
    element.zone.pos = {x, y};
    if (points.empty())
        element.zone.refPos = {x, y};
    else
        element.zone.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    if (!name.empty()) {
        GS::ucsncpy(element.zone.roomName, arc::uni(name).ToUStr().Get(), API_UniLongNameLen - 1);
        element.zone.roomName[API_UniLongNameLen - 1] = 0;
    }
    if (!number.empty()) {
        GS::ucsncpy(element.zone.roomNoStr, arc::uni(number).ToUStr().Get(), 31);
        element.zone.roomNoStr[31] = 0;
    }
    if (!std::isnan(height)) {
        element.zone.roomHeight = height;
        element.zone.relativeTopStory = 0;
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_line(double x1, double y1, double x2, double y2, double story) {
    API_Element element = {};
    toolDefaults(element, API_LineID, nullptr);
    element.line.begC = {x1, y1};
    element.line.endC = {x2, y2};
    return create(element, nullptr, story);
}

ArcGuid arc_create_polyline(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                            double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_PolyLineID, nullptr);
    element.polyLine.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_arc(bool circle, double x, double y, double radius, double begin, double end, double story) {
    API_Element element = {};
    toolDefaults(element, circle ? API_CircleID : API_ArcID, nullptr);
    element.arc.origC = {x, y};
    element.arc.r = radius;
    element.arc.angle = 0;
    element.arc.ratio = 1;
    if (!circle) {
        element.arc.begAng = begin;
        element.arc.endAng = end;
    }
    return create(element, nullptr, story);
}

ArcGuid arc_create_fill(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                        double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_HatchID, nullptr);
    element.hatch.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_text(double x, double y, rust::Str content, double size, double angle, double story) {
    if (content.empty())
        throw std::runtime_error("a text cannot be empty");
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_TextID, nullptr);
    element.text.loc = {x, y};
    set(element.text.size, size);
    set(element.text.angle, angle);
    setText(element.text, memo.data, content);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_opening(bool door, const ArcGuid &wall, rust::Str name, double position, double width,
                           double height, double sill) {
    API_Element owner = {};
    owner.header.guid = arc::toApi(wall);
    arc::check(ACAPI_Element_Get(&owner));
#if defined(ServerMainVers_2600)
    const bool isWall = owner.header.type.typeID == API_WallID;
#else
    const bool isWall = owner.header.typeID == API_WallID;
#endif
    if (!isWall)
        throw std::runtime_error("windows and doors can only be created in a wall");
    if (owner.wall.type == APIWtyp_Poly)
        throw std::runtime_error("Archicad cannot put openings into polygonal walls");

    API_Element element = {};
    Memo memo;
    MarkerElement marker;
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(door ? API_DoorID : API_WindowID);
#else
    element.header.typeID = door ? API_DoorID : API_WindowID;
#endif
    marker.data.subType = APISubElement_MainMarker;
    arc::check(ACAPI_Element_GetDefaultsExt(&element, &memo.data, 1UL, &marker.data));
    markerParameters(element, marker.data.memo);

    // Doors share the layout of windows.
    API_OpeningBaseType &opening = element.window.openingBase;
    if (!name.empty()) {
        double partWidth = 0, partHeight = 0;
        opening.libInd = useLibraryPart(door ? APILib_DoorID : APILib_WindowID, name, memo.data, partWidth, partHeight);
        opening.width = partWidth;
        opening.height = partHeight;
    }
    set(opening.width, width);
    set(opening.height, height);
    set(element.window.lower, sill);
    element.window.objLoc = position;
    element.window.owner = owner.header.guid;
    arc::check(ACAPI_Element_CreateExt(&element, &memo.data, 1UL, &marker.data));
    return arc::fromApi(element.header.guid);
}

ArcGuid arc_create_mesh(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> heights, double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_MeshID, nullptr);
    element.mesh.poly = path(points, ends, {}, memo.data.coords, memo.data.pends, memo.data.parcs);
    drop(memo.data.meshPolyZ);
    memo.data.meshPolyZ = allocate<double>(heights.size() + 1);
    for (std::size_t i = 0; i < heights.size(); ++i)
        (*memo.data.meshPolyZ)[i + 1] = heights[i];
    set(element.mesh.level, level);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_shell(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                        rust::Slice<const double> arcs,
                         double x1, double y1, double x2, double y2, double level, double thickness, double story) {
    if (x1 == x2 && y1 == y2)
        throw std::runtime_error("a shell needs two different points to be extruded between");
    API_Element element = {};
    Memo memo;
    element.shell.shellClass = API_ExtrudedShellID;
    toolDefaults(element, API_ShellID, nullptr);
    API_ExtrudedShellData &shell = element.shell.u.extrudedShell;
    API_ShellShapeData &profile = memo.data.shellShapes[0];
    shell.shellShape = path(points, ends, arcs, profile.coords, profile.pends, profile.parcs);
    // Every edge of the profile makes a surface.
    profile.bodyFlags = allocate<bool>(shell.shellShape.nCoords + 1);
    for (Int32 i = 1; i <= shell.shellShape.nCoords; ++i)
        (*profile.bodyFlags)[i] = true;
    shell.begC.x = x1;
    shell.begC.y = y1;
    shell.extrusionVector.x = x2 - x1;
    shell.extrusionVector.y = y2 - y1;
    shell.extrusionVector.z = 0.0;
    set(element.shell.shellBase.level, level);
    set(element.shell.shellBase.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_create_skylight(const ArcGuid &roof, rust::Str name, double x, double y, double level, double width,
                            double height) {
    const API_Elem_Head owner = headerOf(roof);
#if defined(ServerMainVers_2600)
    const API_ElemTypeID ownerType = owner.type.typeID;
#else
    const API_ElemTypeID ownerType = owner.typeID;
#endif
    if (ownerType != API_RoofID && ownerType != API_ShellID)
        throw std::runtime_error("skylights can only be created in a roof or a shell");

    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_SkylightID, &memo.data);
    API_OpeningBaseType &opening = element.skylight.openingBase;
    if (!name.empty()) {
        double partWidth = 0, partHeight = 0;
        opening.libInd = useLibraryPart(APILib_SkylightID, name, memo.data, partWidth, partHeight);
        opening.width = partWidth;
        opening.height = partHeight;
    }
    set(opening.width, width);
    set(opening.height, height);
    element.skylight.owner = owner.guid;
    element.skylight.anchorPosition = {x, y};
    set(element.skylight.anchorLevel, level);
    return create(element, &memo.data, std::nan(""));
}

ArcGuid arc_create_label(double x, double y, double midX, double midY, double endX, double endY,
                         bool defaultPosition, rust::Str content, bool attached, const ArcGuid &parent, double story) {
    API_Element element = {};
    Memo memo;
    API_Guid owner = APINULLGuid;
    if (attached) {
        const API_Elem_Head header = headerOf(parent);
        owner = header.guid;
        // The tool keeps separate settings for each type of labelled element.
#if defined(ServerMainVers_2600)
        element.label.parentType = header.type;
#else
        element.label.parentType = header.typeID;
#endif
    }
    toolDefaults(element, API_LabelID, &memo.data);
    element.label.parent = owner;
    element.label.begC = {x, y};
    element.label.midC = {midX, midY};
    element.label.endC = {endX, endY};
    element.label.createAtDefaultPosition = defaultPosition;
    if (element.label.labelClass == APILblClass_Text) {
        if (!content.empty())
            setText(element.label.u.text, memo.data, content);
        element.label.u.text.nonBreaking = true;
    } else if (!content.empty()) {
        throw std::runtime_error("set the Label tool to a text label to give a label its text");
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_create_dimension(rust::Slice<const double> points, double x, double y, double dx, double dy,
                             double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_DimensionID, &memo.data);
    API_DimensionType &dimension = element.dimension;
    const std::size_t count = points.size() / 4;
    dimension.defStaticDim = true;
    dimension.nDimElem = static_cast<Int32>(count);
    dimension.refC = {x, y};
    dimension.direction.x = dx;
    dimension.direction.y = dy;
    drop(memo.data.dimElems);
    memo.data.dimElems = allocate<API_DimElem>(count);
    for (std::size_t i = 0; i < count; ++i) {
        API_DimElem &item = (*memo.data.dimElems)[i];
        item.base.loc = {points[4 * i], points[4 * i + 1]};
        item.note = dimension.defNote;
        item.note.contentUStr = nullptr; // each would be freed with the memo
        item.witnessVal = dimension.defWitnessVal;
        item.witnessForm = dimension.defWitnessForm;
#if defined(ServerMainVers_3000)
        item.witnessExtensionLinePen = dimension.defWitnessExtensionLinePen;
        item.witnessExtensionLineType = dimension.defWitnessExtensionLineType;
        item.witnessExtensionGap = dimension.defWitnessExtensionGap;
        item.witnessExtensionGapSize = dimension.defWitnessExtensionGapSize;
        item.witnessOverrideExtension = dimension.defWitnessOverrideExtension;
#endif
        item.fixedPos = true;
        item.pos = {points[4 * i + 2], points[4 * i + 3]};
    }
    return create(element, &memo.data, story);
}

ArcGuid arc_group(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : guids)
        list.Push(arc::toApi(guid));
    API_Guid group = APINULLGuid;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Grouping_CreateGroup(list, &group));
#else
    arc::check(ACAPI_ElementGroup_Create(list, &group));
#endif
    return arc::fromApi(group);
}

void arc_set_tag(const ArcGuid &guid, rust::Str tag) {
    API_Elem_Head header = headerOf(guid);
    API_ElementUserData data = {};
    data.dataVersion = 1;
    data.platformSign = GS::Act_Platform_Sign;
    data.dataHdl = BMAllocateHandle(static_cast<GSSize>(tag.size()), ALLOCATE_CLEAR, 0);
    if (data.dataHdl == nullptr)
        throw std::runtime_error("out of memory");
    if (!tag.empty())
        std::memcpy(*data.dataHdl, tag.data(), tag.size());
    const GSErrCode err = ACAPI_Element_SetUserData(&header, &data);
    BMKillHandle(&data.dataHdl);
    arc::check(err);
}

rust::String arc_tag(const ArcGuid &guid) {
    API_Elem_Head header = headerOf(guid);
    API_ElementUserData data = {};
    rust::String out;
    // Fails when this add-on has stored nothing on the element.
    if (ACAPI_Element_GetUserData(&header, &data) == NoError && data.dataHdl != nullptr)
        out = rust::String::lossy(*data.dataHdl, static_cast<std::size_t>(BMGetHandleSize(data.dataHdl)));
    BMKillHandle(&data.dataHdl);
    return out;
}

void arc_report(rust::Str text) {
    ACAPI_WriteReport("%T", false, arc::uni(text).ToPrintf());
}

void arc_undoable(rust::Str name, UndoAction &action) {
    arc::check(ACAPI_CallUndoableCommand(arc::uni(name), [&]() -> GSErrCode {
        return action.run() ? NoError : APIERR_CANCEL;
    }));
}

rust::Vec<ArcGuid> arc_selection() {
    API_SelectionInfo info = {};
    GS::Array<API_Neig> neigs;
    const GSErrCode err = ACAPI_Selection_Get(&info, &neigs, false);
    BMKillHandle(reinterpret_cast<GSHandle *>(&info.marquee.coords));
    rust::Vec<ArcGuid> out;
    if (err == APIERR_NOSEL)
        return out;
    arc::check(err);
    for (const API_Neig &neig : neigs)
        out.push_back(arc::fromApi(neig.guid));
    return out;
}

rust::Vec<ArcGuid> arc_elements(std::int32_t typeId) {
    GS::Array<API_Guid> list;
#if defined(ServerMainVers_2600)
    const API_ElemType type(static_cast<API_ElemTypeID>(typeId));
#else
    const API_ElemTypeID type = static_cast<API_ElemTypeID>(typeId);
#endif
    arc::check(ACAPI_Element_GetElemList(type, &list));
    rust::Vec<ArcGuid> out;
    for (const API_Guid &guid : list)
        out.push_back(arc::fromApi(guid));
    return out;
}

void arc_delete(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : guids)
        list.Push(arc::toApi(guid));
    arc::check(ACAPI_Element_Delete(list));
}

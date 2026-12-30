#include "cpp/element.h"
#include "archicad/src/element/bridge.rs.h"

#include <cmath>
#include <limits>

namespace {
// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

API_ElemTypeID typeOf(const API_Elem_Head &head) {
#if defined(ServerMainVers_2600)
    return head.type.typeID;
#else
    return head.typeID;
#endif
}

API_Element get(const ArcGuid &guid) {
    API_Element element = {};
    element.header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_Get(&element));
    return element;
}

// Editing and selecting work on "neigs": an element plus which part of it was hit.
API_Neig neigOf(const ArcGuid &guid) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&head));

    API_Neig neig(head.guid);
    neig.inIndex = 1;
    switch (typeOf(head)) {
    case API_WallID: neig.neigID = APINeig_Wall; break;
    case API_ColumnID: neig.neigID = APINeig_Colu; neig.inIndex = 0; break;
    case API_BeamID: neig.neigID = APINeig_Beam; break;
    case API_WindowID: neig.neigID = APINeig_WindHole; neig.inIndex = 0; break;
    case API_DoorID: neig.neigID = APINeig_DoorHole; neig.inIndex = 0; break;
    case API_SkylightID: neig.neigID = APINeig_SkylightHole; neig.inIndex = 0; break;
    case API_ObjectID: neig.neigID = APINeig_Symb; break;
    case API_LampID: neig.neigID = APINeig_Light; break;
    case API_SlabID: neig.neigID = APINeig_Ceil; break;
    case API_RoofID: neig.neigID = APINeig_Roof; break;
    case API_ShellID: neig.neigID = APINeig_Shell; break;
    case API_MeshID: neig.neigID = APINeig_Mesh; break;
    case API_MorphID: neig.neigID = APINeig_Morph; break;
    case API_ZoneID: neig.neigID = APINeig_Room; break;
    case API_CurtainWallID: neig.neigID = APINeig_CurtainWall; break;
    case API_StairID: neig.neigID = APINeig_Stair; break;
    case API_RailingID: neig.neigID = APINeig_Railing; break;
    case API_DimensionID: neig.neigID = APINeig_DimOn; break;
    case API_RadialDimensionID: neig.neigID = APINeig_RadDim; break;
    case API_LevelDimensionID: neig.neigID = APINeig_LevDim; break;
    case API_AngleDimensionID: neig.neigID = APINeig_AngDimOn; break;
    case API_TextID: neig.neigID = APINeig_Word; break;
    case API_LabelID: neig.neigID = APINeig_Label; break;
    case API_HatchID: neig.neigID = APINeig_Hatch; break;
    case API_LineID: neig.neigID = APINeig_Line; break;
    case API_PolyLineID: neig.neigID = APINeig_PolyLine; break;
    case API_ArcID: neig.neigID = APINeig_Arc; break;
    case API_CircleID: neig.neigID = APINeig_Circ; break;
    case API_SplineID: neig.neigID = APINeig_Spline; break;
    case API_HotspotID: neig.neigID = APINeig_Hot; break;
#if defined(ServerMainVers_2900)
    case API_OpeningID: neig.neigID = APINeig_Opening; break;
#endif
    default:
        throw std::runtime_error("this type of element cannot be moved or selected");
    }
    return neig;
}

GS::Array<API_Neig> neigsOf(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Neig> neigs;
    for (const ArcGuid &guid : guids)
        neigs.Push(neigOf(guid));
    return neigs;
}

rust::String libraryPartName(Int32 index) {
    API_LibPart part = {};
    part.index = index;
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_LibraryPart_Get(&part);
#else
    const GSErrCode err = ACAPI_LibPart_Get(&part);
#endif
    delete part.location;
    if (err != NoError)
        return rust::String();
    return arc::str(GS::UniString(part.docu_UName));
}

// The cross section of a column lives in its segments.
void columnSegments(const API_Element &element, Memo &memo) {
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_ColumnSegment));
    if (memo.data.columnSegments == nullptr || element.column.nSegments == 0)
        throw std::runtime_error("the column has no segments");
}

void require(bool ok, const char *message) {
    if (!ok)
        throw std::runtime_error(message);
}

void resizeWall(API_Element &element, double height, double thickness, double width, double depth) {
    require(std::isnan(width) && std::isnan(depth), "a wall has a height and a thickness, no width or depth");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (!std::isnan(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, height);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, relativeTopStory);
    }
    if (!std::isnan(thickness)) {
        require(element.wall.modelElemStructureType == API_BasicStructure && element.wall.type == APIWtyp_Normal,
                "only straight or curved walls of a basic structure have a thickness to set");
        element.wall.thickness = thickness;
        element.wall.thickness1 = thickness;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, thickness);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, thickness1);
    }
    arc::check(ACAPI_Element_Change(&element, &mask, nullptr, 0, true));
}

void resizeColumn(API_Element &element, double height, double thickness, double width, double depth) {
    require(std::isnan(thickness), "a column has a height, width and depth, no thickness");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (!std::isnan(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, height);
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, relativeTopStory);
    }
    if (std::isnan(width) && std::isnan(depth)) {
        arc::check(ACAPI_Element_Change(&element, &mask, nullptr, 0, true));
        return;
    }

    Memo memo;
    columnSegments(element, memo);
    for (UInt32 i = 0; i < element.column.nSegments; ++i) {
        API_AssemblySegmentData &segment = memo.data.columnSegments[i].assemblySegmentData;
        require(segment.modelElemStructureType == API_BasicStructure && segment.isHomogeneous,
                "only columns of a basic structure without tapering can change their cross section");
        double w = width, d = depth;
        if (segment.circleBased) {
            require(std::isnan(w) || std::isnan(d) || w == d, "a round column has one diameter");
            if (std::isnan(w))
                w = d;
            d = w;
        }
        if (!std::isnan(w))
            segment.nominalWidth = w;
        if (!std::isnan(d))
            segment.nominalHeight = d; // Archicad's name for the depth of the cross section
        segment.isWidthAndHeightLinked = segment.circleBased;
    }
    arc::check(ACAPI_Element_Change(&element, &mask, &memo.data, APIMemoMask_ColumnSegment, true));
}

void resizeObject(API_Element &element, double height, double thickness, double width, double depth) {
    require(std::isnan(height) && std::isnan(thickness), "only the width and depth of an object can be set");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (!std::isnan(width)) {
        element.object.xRatio = width;
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, xRatio);
    }
    if (!std::isnan(depth)) {
        element.object.yRatio = depth;
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, yRatio);
    }
    arc::check(ACAPI_Element_Change(&element, &mask, nullptr, 0, true));
}
bool given(double value) {
    return !std::isnan(value);
}

bool anyGiven(rust::Slice<const double> values) {
    for (const double value : values)
        if (given(value))
            return true;
    return false;
}

// Reads an element and insists on its type.
API_Element getAs(const ArcGuid &guid, API_ElemTypeID type, const char *message) {
    const API_Element element = get(guid);
    require(typeOf(element.header) == type, message);
    return element;
}

void change(API_Element &element, const API_Element &mask, API_ElementMemo *memo = nullptr, UInt64 memoMask = 0) {
    arc::check(ACAPI_Element_Change(&element, &mask, memo, memoMask, true));
}

// Replaces the parameters in `memo` with those of the named library part.
std::int32_t libraryPart(API_LibTypeID type, rust::Str name, API_ElementMemo &memo) {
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

    double width = 0, depth = 0;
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

// The polygon of the types whose shape can be edited.
API_Polygon &polygonOf(API_Element &element) {
    switch (typeOf(element.header)) {
    case API_SlabID: return element.slab.poly;
    case API_HatchID: return element.hatch.poly;
    case API_PolyLineID: return element.polyLine.poly;
    case API_ZoneID: return element.zone.poly;
    default:
        throw std::runtime_error("only slabs, fills, zones and polylines have an outline to edit");
    }
}

void maskPolygon(const API_Element &element, API_Element &mask) {
    switch (typeOf(element.header)) {
    case API_SlabID: ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, poly); break;
    case API_HatchID: ACAPI_ELEMENT_MASK_SET(mask, API_HatchType, poly); break;
    case API_PolyLineID: ACAPI_ELEMENT_MASK_SET(mask, API_PolyLineType, poly); break;
    case API_ZoneID: ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, poly); break;
    default: break;
    }
}

// An empty handle of `count` items, owned by the memo it is put in.
template <typename T> T **allocate(std::size_t count) {
    T **handle = reinterpret_cast<T **>(BMAllocateHandle(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (handle == nullptr)
        throw std::runtime_error("out of memory");
    return handle;
}
} // namespace

ElementData arc_element_info(const ArcGuid &guid) {
    const API_Element element = get(guid);
    ElementData out = {};
    out.shape = Shape::Other;
    out.type_id = static_cast<std::int32_t>(typeOf(element.header));
    out.story = element.header.floorInd;
#if defined(ServerMainVers_2700)
    out.layer = element.header.layer.ToInt32_Deprecated();
#else
    out.layer = element.header.layer;
#endif

    switch (typeOf(element.header)) {
    case API_WallID: {
        const API_WallType &wall = element.wall;
        out.shape = Shape::Wall;
        out.x = wall.begC.x;
        out.y = wall.begC.y;
        out.x2 = wall.endC.x;
        out.y2 = wall.endC.y;
        out.height = wall.height;
        const bool single = wall.modelElemStructureType == API_BasicStructure && wall.type == APIWtyp_Normal;
        out.width = single ? wall.thickness : std::numeric_limits<double>::quiet_NaN();
        break;
    }
    case API_ColumnID: {
        Memo memo;
        columnSegments(element, memo);
        const API_AssemblySegmentData &segment = memo.data.columnSegments[0].assemblySegmentData;
        out.shape = Shape::Column;
        out.x = element.column.origoPos.x;
        out.y = element.column.origoPos.y;
        out.angle = element.column.axisRotationAngle;
        out.height = element.column.height;
        out.width = segment.nominalWidth;
        out.depth = segment.circleBased ? segment.nominalWidth : segment.nominalHeight;
        break;
    }
    case API_ObjectID:
        out.shape = Shape::Object;
        out.name = libraryPartName(element.object.libInd);
        out.x = element.object.pos.x;
        out.y = element.object.pos.y;
        out.angle = element.object.angle;
        out.width = element.object.xRatio;
        out.depth = element.object.yRatio;
        out.level = element.object.level;
        break;
    default:
        break;
    }
    return out;
}

void arc_element_move(rust::Slice<const ArcGuid> guids, double dx, double dy) {
    // Archicad would take an empty list to mean "the selection".
    if (guids.empty())
        return;
    GS::Array<API_Neig> neigs = neigsOf(guids);
    API_EditPars pars = {};
    pars.typeID = APIEdit_Drag;
    pars.withDelete = true; // move, not copy
    pars.endC.x = dx;
    pars.endC.y = dy;
    arc::check(ACAPI_Element_Edit(&neigs, pars));
}

void arc_element_select(rust::Slice<const ArcGuid> guids) {
    // Resolved first, so that a bad guid leaves the selection alone.
    const GS::Array<API_Neig> neigs = neigsOf(guids);
#if defined(ServerMainVers_2700)
    const GSErrCode cleared = ACAPI_Selection_DeselectAll();
#else
    const GSErrCode cleared = ACAPI_Element_DeselectAll();
#endif
    if (cleared != APIERR_NOSEL)
        arc::check(cleared);
    if (neigs.IsEmpty())
        return;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Selection_Select(neigs, true));
#else
    arc::check(ACAPI_Element_Select(neigs, true));
#endif
}

void arc_element_resize(const ArcGuid &guid, double height, double thickness, double width, double depth) {
    if (std::isnan(height) && std::isnan(thickness) && std::isnan(width) && std::isnan(depth))
        return;
    API_Element element = get(guid);
    switch (typeOf(element.header)) {
    case API_WallID:
        resizeWall(element, height, thickness, width, depth);
        break;
    case API_ColumnID:
        resizeColumn(element, height, thickness, width, depth);
        break;
    case API_ObjectID:
        resizeObject(element, height, thickness, width, depth);
        break;
    default:
        throw std::runtime_error("only walls, columns and objects can be resized");
    }
}

rust::Vec<ArcGuid> arc_element_transform(rust::Slice<const ArcGuid> guids, EditCommand command, bool copy,
                                         rust::Slice<const double> points) {
    rust::Vec<ArcGuid> copies;
    // Archicad would take an empty list to mean "the selection".
    if (guids.empty())
        return copies;
    require(points.size() == 7, "an edit command takes 7 numbers");

    API_EditPars pars = {};
    switch (command) {
    case EditCommand::Drag: pars.typeID = APIEdit_Drag; break;
    case EditCommand::Rotate: pars.typeID = APIEdit_Rotate; break;
    case EditCommand::Mirror: pars.typeID = APIEdit_Mirror; break;
    case EditCommand::Elevate: pars.typeID = APIEdit_Elevate; break;
    default: throw std::runtime_error("unknown edit command");
    }
    pars.withDelete = !copy;
    pars.origC.x = points[0];
    pars.origC.y = points[1];
    pars.begC.x = points[2];
    pars.begC.y = points[3];
    pars.endC.x = points[4];
    pars.endC.y = points[5];
    pars.endC.z = points[6];

    GS::Array<API_Neig> neigs = neigsOf(guids);
    arc::check(ACAPI_Element_Edit(&neigs, pars));
    if (copy) {
        // Each neig now names the copy; what Archicad refused has a null guid.
        for (const API_Neig &neig : neigs) {
            bool original = false;
            for (const ArcGuid &guid : guids)
                original = original || arc::toApi(guid) == neig.guid;
            if (!original && !(neig.guid == APINULLGuid))
                copies.push_back(arc::fromApi(neig.guid));
        }
    }
    return copies;
}

void arc_element_set_story(rust::Slice<const ArcGuid> guids, std::int16_t story) {
    // All checked first, so that a refused element leaves the others alone.
    for (const ArcGuid &guid : guids) {
        const API_ElemTypeID type = typeOf(get(guid).header);
        require(type != API_WindowID && type != API_DoorID && type != API_SkylightID,
                "windows, doors and skylights follow the story of the element they are in");
    }
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    ACAPI_ELEMENT_MASK_SET(mask, API_Elem_Head, floorInd);
    for (const ArcGuid &guid : guids) {
        API_Element element = get(guid);
        if (element.header.floorInd == story)
            continue; // already there, possibly moved along with its group
        element.header.floorInd = story;
        change(element, mask);
    }
    // Archicad may skip what it cannot change without saying so.
    std::size_t left = 0;
    for (const ArcGuid &guid : guids)
        if (get(guid).header.floorInd != story)
            ++left;
    if (left != 0)
        throw std::runtime_error(std::to_string(left) + " element(s) cannot be moved to another story");
}

void arc_element_set_ends(const ArcGuid &guid, double x1, double y1, double x2, double y2) {
    API_Element element = get(guid);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    const API_Coord from = {x1, y1}, to = {x2, y2};
    switch (typeOf(element.header)) {
    case API_WallID:
        require(element.wall.type != APIWtyp_Poly, "a polygonal wall has no two ends to move");
        element.wall.begC = from;
        element.wall.endC = to;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, begC);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, endC);
        break;
    case API_BeamID:
        require(element.beam.nSegments <= 1, "the ends of a beam with several segments cannot be set");
        element.beam.begC = from;
        element.beam.endC = to;
        ACAPI_ELEMENT_MASK_SET(mask, API_BeamType, begC);
        ACAPI_ELEMENT_MASK_SET(mask, API_BeamType, endC);
        break;
    case API_LineID:
        element.line.begC = from;
        element.line.endC = to;
        ACAPI_ELEMENT_MASK_SET(mask, API_LineType, begC);
        ACAPI_ELEMENT_MASK_SET(mask, API_LineType, endC);
        break;
    default:
        throw std::runtime_error("only walls, beams and lines have ends to set");
    }
    change(element, mask);
}

void arc_element_change_wall(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 5, "a wall change takes 5 values");
    if (!anyGiven(values))
        return;
    const double height = values[0], base = values[1], thickness = values[2], angle = values[3],
                 flipped = values[4];
    API_Element element = getAs(guid, API_WallID, "the element is not a wall");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, height);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, relativeTopStory);
    }
    if (given(base)) {
        element.wall.bottomOffset = base;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, bottomOffset);
    }
    if (given(thickness)) {
        require(element.wall.modelElemStructureType == API_BasicStructure && element.wall.type == APIWtyp_Normal,
                "only straight or curved walls of a basic structure have a thickness to set");
        element.wall.thickness = thickness;
        element.wall.thickness1 = thickness;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, thickness);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, thickness1);
    }
    if (given(angle)) {
        require(element.wall.type != APIWtyp_Poly, "a polygonal wall has no single arc angle");
        element.wall.angle = angle;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, angle);
    }
    if (given(flipped)) {
        element.wall.flipped = flipped != 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, flipped);
    }
    change(element, mask);
}

void arc_element_change_slab(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 2, "a slab change takes 2 values");
    if (!anyGiven(values))
        return;
    const double thickness = values[0], level = values[1];
    API_Element element = getAs(guid, API_SlabID, "the element is not a slab");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(thickness)) {
        require(element.slab.modelElemStructureType == API_BasicStructure,
                "only slabs of a basic structure have a thickness to set");
        element.slab.thickness = thickness;
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, thickness);
    }
    if (given(level)) {
        element.slab.level = level;
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, level);
    }
    change(element, mask);
}

void arc_element_change_object(const ArcGuid &guid, rust::Slice<const double> values, rust::Str name) {
    require(values.size() == 5, "an object change takes 5 values");
    if (!anyGiven(values) && name.empty())
        return;
    const double x = values[0], y = values[1], angle = values[2], level = values[3], mirrored = values[4];
    API_Element element = get(guid);
    const API_ElemTypeID type = typeOf(element.header);
    require(type == API_ObjectID || type == API_LampID, "the element is not an object or lamp");
    // Lamps share the layout of objects.
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(x)) {
        element.object.pos = {x, y};
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, pos);
    }
    if (given(angle)) {
        element.object.angle = angle;
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, angle);
    }
    if (given(level)) {
        element.object.level = level;
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, level);
    }
    if (given(mirrored)) {
        element.object.reflected = mirrored != 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, reflected);
    }
    if (name.empty()) {
        change(element, mask);
        return;
    }
    Memo memo;
    element.object.libInd =
        libraryPart(type == API_LampID ? APILib_LampID : APILib_ObjectID, name, memo.data);
    ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, libInd);
    change(element, mask, &memo.data, APIMemoMask_AddPars);
}

void arc_element_change_opening(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 6, "a window or door change takes 6 values");
    if (!anyGiven(values))
        return;
    const double position = values[0], width = values[1], height = values[2], sill = values[3],
                 flipped = values[4], mirrored = values[5];
    API_Element element = get(guid);
    const API_ElemTypeID type = typeOf(element.header);
    require(type == API_WindowID || type == API_DoorID, "the element is not a window or door");
    // Doors share the layout of windows.
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(position)) {
        element.window.objLoc = position;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, objLoc);
    }
    if (given(width)) {
        element.window.openingBase.width = width;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.width);
    }
    if (given(height)) {
        element.window.openingBase.height = height;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.height);
    }
    if (given(sill)) {
        element.window.lower = sill;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, lower);
    }
    if (given(flipped)) {
        element.window.openingBase.oSide = flipped != 0;
        element.window.openingBase.refSide = flipped != 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.oSide);
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.refSide);
    }
    if (given(mirrored)) {
        element.window.openingBase.reflected = mirrored != 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_WindowType, openingBase.reflected);
    }
    change(element, mask);
}

OutlineData arc_element_outline(const ArcGuid &guid) {
    API_Element element = get(guid);
    const API_Polygon polygon = polygonOf(element);
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));
    require(memo.data.coords != nullptr && polygon.nCoords > 0, "the element has no outline");

    OutlineData out = {};
    out.open = typeOf(element.header) == API_PolyLineID;
    // Archicad's arrays start at 1.
    for (Int32 i = 1; i <= polygon.nCoords; ++i) {
        out.coords.push_back((*memo.data.coords)[i].x);
        out.coords.push_back((*memo.data.coords)[i].y);
    }
    if (memo.data.pends != nullptr)
        for (Int32 i = 1; i <= polygon.nSubPolys; ++i)
            out.ends.push_back((*memo.data.pends)[i]);
    if (out.ends.empty())
        out.ends.push_back(polygon.nCoords);
    if (memo.data.parcs != nullptr) {
        for (Int32 i = 0; i < polygon.nArcs; ++i) {
            const API_PolyArc &curve = (*memo.data.parcs)[i];
            out.arcs.push_back(curve.begIndex);
            out.arcs.push_back(curve.endIndex);
            out.arcs.push_back(curve.arcAngle);
        }
    }
    return out;
}

void arc_element_set_outline(const ArcGuid &guid, rust::Slice<const double> coords,
                             rust::Slice<const std::int32_t> ends, rust::Slice<const double> arcs) {
    API_Element element = get(guid);
    API_Polygon &polygon = polygonOf(element);
    require(typeOf(element.header) != API_ZoneID || element.zone.manual,
            "the outline of an automatic zone follows the walls around it");

    polygon.nCoords = static_cast<Int32>(coords.size() / 2);
    polygon.nSubPolys = static_cast<Int32>(ends.size());
    polygon.nArcs = static_cast<Int32>(arcs.size() / 3);
    // Only the outline is passed: vertex ids and per-edge data are Archicad's to rebuild.
    Memo memo;
    memo.data.coords = allocate<API_Coord>(polygon.nCoords + 1);
    for (Int32 i = 0; i < polygon.nCoords; ++i)
        (*memo.data.coords)[i + 1] = {coords[2 * i], coords[2 * i + 1]};
    memo.data.pends = allocate<Int32>(polygon.nSubPolys + 1);
    for (Int32 i = 0; i < polygon.nSubPolys; ++i)
        (*memo.data.pends)[i + 1] = ends[i];
    if (polygon.nArcs > 0) {
        memo.data.parcs = allocate<API_PolyArc>(polygon.nArcs);
        for (Int32 i = 0; i < polygon.nArcs; ++i) {
            (*memo.data.parcs)[i].begIndex = static_cast<Int32>(arcs[3 * i]);
            (*memo.data.parcs)[i].endIndex = static_cast<Int32>(arcs[3 * i + 1]);
            (*memo.data.parcs)[i].arcAngle = arcs[3 * i + 2];
        }
    }
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    maskPolygon(element, mask);
    change(element, mask, &memo.data, APIMemoMask_Polygon);
}

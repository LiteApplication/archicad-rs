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

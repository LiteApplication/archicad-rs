#include "cpp/construction.h"
#include "archicad/src/construction/bridge.rs.h"

#include <algorithm>
#include <cmath>
#include <limits>

namespace {
constexpr double kNone = std::numeric_limits<double>::quiet_NaN();

// The groups of `ArcBuild::reference`, which is group * 100 + value.
constexpr int kWallLine = 0;
constexpr int kSlabPlane = 1;
constexpr int kAnchor = 2;

// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

// A marker comes with a memo of its own.
struct Marker {
    API_SubElement data = {};
    ~Marker() { ACAPI_DisposeElemMemoHdls(&data.memo); }
};

void require(bool ok, const char *message) {
    if (!ok)
        throw std::runtime_error(message);
}

bool given(double value) {
    return !std::isnan(value);
}

void set(double &field, double value) {
    if (given(value))
        field = value;
}

API_ElemTypeID typeOf(const API_Elem_Head &head) {
#if defined(ServerMainVers_2600)
    return head.type.typeID;
#else
    return head.typeID;
#endif
}

void setType(API_Elem_Head &head, API_ElemTypeID type) {
#if defined(ServerMainVers_2600)
    head.type = API_ElemType(type);
#else
    head.typeID = type;
#endif
}

API_AttributeIndex toIndex(std::int32_t index) {
#if defined(ServerMainVers_2700)
    return ACAPI_CreateAttributeIndex(index);
#else
    return static_cast<API_AttributeIndex>(index);
#endif
}

std::int32_t fromIndex(const API_AttributeIndex &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return static_cast<std::int32_t>(index);
#endif
}

// Archicad takes indices of attributes that do not exist, so they are all looked up first.
API_Attribute attribute(API_AttrTypeID type, std::int32_t index, const char *message) {
    API_Attribute found = {};
    found.header.typeID = type;
    found.header.index = toIndex(index);
    require(ACAPI_Attribute_Get(&found) == NoError, message);
    return found;
}

void buildingMaterial(std::int32_t index) {
    attribute(API_BuildingMaterialID, index, "there is no building material with that index");
}

void composite(std::int32_t index, short use) {
    const API_Attribute found = attribute(API_CompWallID, index, "there is no composite with that index");
    require((found.header.flags & use) != 0, "that composite is not available for this type of element");
}

API_ProfileAttrType profile(std::int32_t index) {
    return attribute(API_ProfileID, index, "there is no profile with that index").profile;
}

void setLayer(API_Elem_Head &head, const ArcBuild &build) {
    if (build.layer == 0)
        return;
    attribute(API_LayerID, build.layer, "there is no layer with that index");
    head.layer = toIndex(build.layer);
}

// The value of the reference position, or -1 when none was given.
int reference(const ArcBuild &build, int group, const char *message) {
    if (build.reference < 0)
        return -1;
    require(build.reference / 100 == group, message);
    return build.reference % 100;
}

const char *const kWrongReference = "this reference position does not apply to this type of element";

void applyWall(API_Element &element, const ArcBuild &build, API_Element &mask) {
    API_WallType &wall = element.wall;
    if (build.structure != 0) {
        require(build.structure == 1 || wall.type == APIWtyp_Normal,
                "only straight and curved walls can be composite or profiled");
        switch (build.structure) {
        case 1:
            buildingMaterial(build.attribute);
            wall.modelElemStructureType = API_BasicStructure;
            wall.buildingMaterial = toIndex(build.attribute);
            ACAPI_ELEMENT_MASK_SET(mask, API_WallType, buildingMaterial);
            break;
        case 2:
            composite(build.attribute, APICWall_ForWall);
            wall.modelElemStructureType = API_CompositeStructure;
            wall.composite = toIndex(build.attribute);
            ACAPI_ELEMENT_MASK_SET(mask, API_WallType, composite);
            break;
        default:
            require(profile(build.attribute).wallType, "that profile is not available for walls");
            wall.modelElemStructureType = API_ProfileStructure;
            wall.profileAttr = toIndex(build.attribute);
            ACAPI_ELEMENT_MASK_SET(mask, API_WallType, profileAttr);
            break;
        }
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, modelElemStructureType);
        if (build.structure == 3 || wall.profileType == APISect_Poly) {
            wall.profileType = build.structure == 3 ? APISect_Poly : APISect_Normal;
            ACAPI_ELEMENT_MASK_SET(mask, API_WallType, profileType);
        }
    }
    const int line = reference(build, kWallLine, kWrongReference);
    if (line < 0)
        return;
    require(wall.modelElemStructureType != API_ProfileStructure, "a profiled wall has no reference line setting");
    require(wall.type != APIWtyp_Poly || line == APIWallRefLine_Outside,
            "the reference line of a polygonal wall is always on its outside");
    require(line < APIWallRefLine_CoreOutside || wall.modelElemStructureType == API_CompositeStructure,
            "only composite walls have a core for the reference line");
    wall.referenceLineLocation = static_cast<API_WallReferenceLineLocationID>(line);
    ACAPI_ELEMENT_MASK_SET(mask, API_WallType, referenceLineLocation);
    if (line == APIWallRefLine_Center || line == APIWallRefLine_CoreCenter) {
        wall.offset = 0.0;
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, offset);
    }
}

void applySlab(API_Element &element, const ArcBuild &build, API_Element &mask) {
    API_SlabType &slab = element.slab;
    switch (build.structure) {
    case 0:
        break;
    case 1:
        buildingMaterial(build.attribute);
        slab.modelElemStructureType = API_BasicStructure;
        slab.buildingMaterial = toIndex(build.attribute);
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, buildingMaterial);
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, modelElemStructureType);
        break;
    case 2:
        composite(build.attribute, APICWall_ForSlab);
        slab.modelElemStructureType = API_CompositeStructure;
        slab.composite = toIndex(build.attribute);
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, composite);
        ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, modelElemStructureType);
        break;
    default:
        throw std::runtime_error("a slab cannot be profiled");
    }
    const int plane = reference(build, kSlabPlane, kWrongReference);
    if (plane < 0)
        return;
    require(plane == APISlabRefPlane_Top || plane == APISlabRefPlane_Bottom ||
                slab.modelElemStructureType == API_CompositeStructure,
            "only composite slabs have core reference planes");
    slab.referencePlaneLocation = static_cast<API_SlabReferencePlaneLocationID>(plane);
    ACAPI_ELEMENT_MASK_SET(mask, API_SlabType, referencePlaneLocation);
}

void applyRoof(API_Element &element, const ArcBuild &build, API_Element &mask) {
    API_ShellBaseType &base = element.roof.shellBase;
    require(build.reference < 0, kWrongReference);
    switch (build.structure) {
    case 0:
        return;
    case 1:
        buildingMaterial(build.attribute);
        base.modelElemStructureType = API_BasicStructure;
        base.buildingMaterial = toIndex(build.attribute);
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, shellBase.buildingMaterial);
        break;
    case 2:
        composite(build.attribute, APICWall_ForRoof);
        base.modelElemStructureType = API_CompositeStructure;
        base.composite = toIndex(build.attribute);
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, shellBase.composite);
        break;
    default:
        throw std::runtime_error("a roof cannot be profiled");
    }
    ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, shellBase.modelElemStructureType);
}

// The cross sections of columns and beams live in their segments.
void applySegment(API_AssemblySegmentData &segment, const ArcBuild &build, bool column, double width,
                  double depth) {
    switch (build.structure) {
    case 0:
        break;
    case 1:
        buildingMaterial(build.attribute);
        segment.modelElemStructureType = API_BasicStructure;
        segment.buildingMaterial = toIndex(build.attribute);
        segment.profileType = APISect_Normal;
        break;
    case 3: {
        const API_ProfileAttrType found = profile(build.attribute);
        require(column ? found.coluType : found.beamType, "that profile is not available for this type of element");
        segment.modelElemStructureType = API_ProfileStructure;
        segment.profileAttr = toIndex(build.attribute);
        segment.profileType = APISect_Poly;
        segment.circleBased = false;
        break;
    }
    default:
        throw std::runtime_error("columns and beams cannot be composite");
    }
    if (!given(width) && !given(depth))
        return;
    require(segment.modelElemStructureType == API_BasicStructure && segment.isHomogeneous,
            "only a cross section of a basic structure without tapering has a size to set");
    if (segment.circleBased) {
        require(!given(width) || !given(depth) || width == depth, "a round cross section has one diameter");
        if (!given(width))
            width = depth;
        depth = width;
    }
    set(segment.nominalWidth, width);
    set(segment.nominalHeight, depth);
    segment.isWidthAndHeightLinked = segment.circleBased;
}

void applyColumn(API_Element &element, API_ElementMemo &memo, const ArcBuild &build, double width, double depth,
                 API_Element &mask) {
    if (build.structure != 0 || given(width) || given(depth)) {
        require(memo.columnSegments != nullptr && element.column.nSegments > 0, "the column has no segments");
        for (UInt32 i = 0; i < element.column.nSegments; ++i)
            applySegment(memo.columnSegments[i].assemblySegmentData, build, true, width, depth);
    }
    const int anchor = reference(build, kAnchor, kWrongReference);
    if (anchor >= 0) {
        element.column.coreAnchor = static_cast<short>(anchor);
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, coreAnchor);
    }
}

void applyBeam(API_Element &element, API_ElementMemo &memo, const ArcBuild &build, double width, double height,
               API_Element &mask) {
    if (build.structure != 0 || given(width) || given(height)) {
        require(memo.beamSegments != nullptr && element.beam.nSegments > 0, "the beam has no segments");
        for (UInt32 i = 0; i < element.beam.nSegments; ++i)
            applySegment(memo.beamSegments[i].assemblySegmentData, build, false, width, height);
    }
    const int anchor = reference(build, kAnchor, kWrongReference);
    if (anchor >= 0) {
        element.beam.anchorPoint = static_cast<short>(anchor);
        ACAPI_ELEMENT_MASK_SET(mask, API_BeamType, anchorPoint);
    }
}

API_Element toolDefaults(API_ElemTypeID type, API_ElementMemo *memo) {
    API_Element element = {};
    setType(element.header, type);
    arc::check(ACAPI_Element_GetDefaults(&element, memo));
    return element;
}

// Archicad creates elements on stories that do not exist.
void placeOnStory(API_Element &element, double story) {
    if (!given(story))
        return;
    const short index = static_cast<short>(story);
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    if (info.data != nullptr)
        BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    require(index >= info.firstStory && index <= info.lastStory, "there is no story with that index");
    element.header.floorInd = index;
}

ArcGuid create(API_Element &element, API_ElementMemo *memo, double story) {
    placeOnStory(element, story);
    arc::check(ACAPI_Element_Create(&element, memo));
    return arc::fromApi(element.header.guid);
}

template <typename T> T **allocate(std::size_t count) {
    T **handle = reinterpret_cast<T **>(BMAllocateHandle(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (handle == nullptr)
        throw std::runtime_error("out of memory");
    return handle;
}

template <typename T> void drop(T **&handle) {
    if (handle != nullptr)
        BMKillHandle(reinterpret_cast<GSHandle *>(&handle));
}

// Fills the memo's handles with contours as Archicad stores them: coordinates from index 1, the
// last index of each contour in `pends`. Rust has closed and oriented them already.
API_Polygon path(rust::Slice<const double> xy, rust::Slice<const std::int32_t> ends, rust::Slice<const double> arcs,
                 API_Coord **&coords, Int32 **&pends, API_PolyArc **&parcs) {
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

// Archicad drops the outline of a new polygonal wall, or crashes, when the Wall tool is set to a
// composite or profile. The tool is switched to a basic structure while the wall is created.
class BasicWallTool {
public:
    BasicWallTool() {
        setType(saved.header, API_WallID);
        if (ACAPI_Element_GetDefaults(&saved, nullptr) != NoError ||
            (saved.wall.modelElemStructureType == API_BasicStructure && saved.wall.profileType == APISect_Normal))
            return;
        API_Element basic = saved;
        basic.wall.modelElemStructureType = API_BasicStructure;
        basic.wall.profileType = APISect_Normal;
        switched = change(basic) == NoError;
    }
    ~BasicWallTool() {
        if (switched)
            change(saved);
    }
    BasicWallTool(const BasicWallTool &) = delete;
    BasicWallTool &operator=(const BasicWallTool &) = delete;

private:
    static GSErrCode change(API_Element &element) {
        API_Element mask;
        ACAPI_ELEMENT_MASK_CLEAR(mask);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, modelElemStructureType);
        ACAPI_ELEMENT_MASK_SET(mask, API_WallType, profileType);
        return ACAPI_Element_ChangeDefaults(&element, nullptr, &mask);
    }

    API_Element saved = {};
    bool switched = false;
};

template <std::size_t N> void copyText(GS::uchar_t (&field)[N], rust::Str value) {
    if (value.empty())
        return;
    GS::ucsncpy(field, arc::uni(value).ToUStr().Get(), N - 1);
    field[N - 1] = 0;
}

// The parameters of the library part a detail marker is made of.
void detailMarkerParameters(API_Element &element, API_ElementMemo &memo) {
    API_LibPart part = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_LibraryPart_GetMarkerParent(element.header.type, part));
    const GSErrCode found = ACAPI_LibraryPart_Search(&part, false, true);
#elif defined(ServerMainVers_2600)
    arc::check(ACAPI_Goodies_GetMarkerParent(element.header.type, part));
    const GSErrCode found = ACAPI_LibPart_Search(&part, false, true);
#else
    arc::check(ACAPI_Goodies(APIAny_GetMarkerParentID, &element.header.typeID, &part));
    const GSErrCode found = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    arc::check(found);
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
}

void sectionCoords(API_Coord *&coords, const API_Coord &from, const API_Coord &to) {
    if (coords != nullptr)
        BMKillPtr(reinterpret_cast<GSPtr *>(&coords));
    coords = reinterpret_cast<API_Coord *>(BMAllocatePtr(2 * sizeof(API_Coord), ALLOCATE_CLEAR, 0));
    if (coords == nullptr)
        throw std::runtime_error("out of memory");
    coords[0] = from;
    coords[1] = to;
}

API_Element get(const ArcGuid &guid) {
    API_Element element = {};
    element.header.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_Get(&element));
    return element;
}

API_Element getAs(const ArcGuid &guid, API_ElemTypeID type, const char *message) {
    const API_Element element = get(guid);
    require(typeOf(element.header) == type, message);
    return element;
}

void change(API_Element &element, const API_Element &mask, API_ElementMemo *memo = nullptr, UInt64 memoMask = 0) {
    arc::check(ACAPI_Element_Change(&element, &mask, memo, memoMask, true));
}

void structureOf(ArcDetails &out, API_ModelElemStructureType type, const API_AttributeIndex &material,
                 const API_AttributeIndex &compositeIndex, const API_AttributeIndex &profileIndex) {
    switch (type) {
    case API_BasicStructure:
        out.structure = 1;
        out.attribute = fromIndex(material);
        break;
    case API_CompositeStructure:
        out.structure = 2;
        out.attribute = fromIndex(compositeIndex);
        break;
    case API_ProfileStructure:
        out.structure = 3;
        out.attribute = fromIndex(profileIndex);
        break;
    default:
        break;
    }
}

void segmentOf(ArcDetails &out, const API_AssemblySegmentData &segment) {
    structureOf(out, segment.modelElemStructureType, segment.buildingMaterial, segment.buildingMaterial,
                segment.profileAttr);
    out.width = segment.nominalWidth;
    out.depth = segment.circleBased ? segment.nominalWidth : segment.nominalHeight;
}

void markerText(ArcDetails &out, const GS::uchar_t *name, const GS::uchar_t *number) {
    out.name = arc::str(GS::UniString(name));
    out.number = arc::str(GS::UniString(number));
}

ArcDetails read(const API_Element &element) {
    ArcDetails out = {};
    out.layer = fromIndex(element.header.layer);
    out.reference = -1;
    out.height = out.thickness = out.level = out.base_offset = out.width = out.depth = out.arc_angle = out.slope =
        out.overhang = kNone;
    switch (typeOf(element.header)) {
    case API_WallID: {
        const API_WallType &wall = element.wall;
        structureOf(out, wall.modelElemStructureType, wall.buildingMaterial, wall.composite, wall.profileAttr);
        if (wall.modelElemStructureType != API_ProfileStructure)
            out.reference = kWallLine * 100 + static_cast<int>(wall.referenceLineLocation);
        out.height = wall.height;
        out.base_offset = wall.bottomOffset;
        out.polygonal = wall.type == APIWtyp_Poly;
        if (!out.polygonal) {
            out.thickness = wall.thickness;
            out.arc_angle = wall.angle;
        }
        break;
    }
    case API_SlabID: {
        const API_SlabType &slab = element.slab;
        structureOf(out, slab.modelElemStructureType, slab.buildingMaterial, slab.composite, slab.buildingMaterial);
        out.reference = kSlabPlane * 100 + static_cast<int>(slab.referencePlaneLocation);
        out.thickness = slab.thickness;
        out.level = slab.level;
        break;
    }
    case API_RoofID: {
        const API_ShellBaseType &base = element.roof.shellBase;
        structureOf(out, base.modelElemStructureType, base.buildingMaterial, base.composite, base.buildingMaterial);
        out.thickness = base.thickness;
        out.level = base.level;
        out.single_plane = element.roof.roofClass == API_PlaneRoofID;
        if (out.single_plane) {
            out.slope = element.roof.u.planeRoof.angle;
        } else {
            if (element.roof.u.polyRoof.levelNum == 1)
                out.slope = element.roof.u.polyRoof.levelData[0].levelAngle;
            out.overhang = element.roof.u.polyRoof.eavesOverHang;
        }
        break;
    }
    case API_ColumnID: {
        Memo memo;
        arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_ColumnSegment));
        require(memo.data.columnSegments != nullptr && element.column.nSegments > 0, "the column has no segments");
        segmentOf(out, memo.data.columnSegments[0].assemblySegmentData);
        out.reference = kAnchor * 100 + element.column.coreAnchor;
        out.height = element.column.height;
        out.base_offset = element.column.bottomOffset;
        break;
    }
    case API_BeamID: {
        Memo memo;
        arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_BeamSegment));
        require(memo.data.beamSegments != nullptr && element.beam.nSegments > 0, "the beam has no segments");
        segmentOf(out, memo.data.beamSegments[0].assemblySegmentData);
        out.reference = kAnchor * 100 + element.beam.anchorPoint;
        out.level = element.beam.level;
        break;
    }
    case API_ZoneID:
        out.height = element.zone.roomHeight;
        out.base_offset = element.zone.roomBaseLev;
        markerText(out, element.zone.roomName, element.zone.roomNoStr);
        break;
    case API_CutPlaneID:
        markerText(out, element.cutPlane.segment.cutPlName, element.cutPlane.segment.cutPlIdStr);
        break;
    case API_ElevationID:
        markerText(out, element.elevation.segment.cutPlName, element.elevation.segment.cutPlIdStr);
        break;
    case API_DetailID:
        markerText(out, element.detail.detailName, element.detail.detailIdStr);
        break;
    default:
        break;
    }
    return out;
}
} // namespace

ArcGuid arc_construction_wall(double x1, double y1, double x2, double y2, double height, double thickness,
                              double arcAngle, double story, const ArcBuild &build) {
    API_Element element = toolDefaults(API_WallID, nullptr);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    element.wall.begC = {x1, y1};
    element.wall.endC = {x2, y2};
    // Two ends make no polygonal wall, and a trapezoid one takes no composite or profile.
    if (element.wall.type == APIWtyp_Poly || build.structure > 1)
        element.wall.type = APIWtyp_Normal;
    set(element.wall.angle, arcAngle);
    if (given(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
    }
    setLayer(element.header, build);
    applyWall(element, build, mask);
    set(element.wall.thickness, thickness);
    return create(element, nullptr, story);
}

ArcGuid arc_construction_polygon_wall(rust::Slice<const double> points, rust::Slice<const double> arcs,
                                      std::int32_t edge, double height, double story, const ArcBuild &build) {
    // Without the repeated first corner.
    const Int32 n = static_cast<Int32>(points.size() / 2) - 1;
    require(n >= 3 && edge >= 1 && edge <= n, "a polygonal wall needs at least three corners");
    const BasicWallTool tool;
    API_Element element = toolDefaults(API_WallID, nullptr);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    API_WallType &wall = element.wall;
    wall.type = APIWtyp_Poly;
    wall.modelElemStructureType = API_BasicStructure;
    wall.profileType = APISect_Normal;
    wall.referenceLineLocation = APIWallRefLine_Outside;
    setLayer(element.header, build);
    applyWall(element, build, mask);

    Memo memo;
    const Int32 count = n + 1;
    const Int32 nArcs = static_cast<Int32>(arcs.size() / 3);
    memo.data.coords = allocate<API_Coord>(count + 1);
    memo.data.pends = allocate<Int32>(2);
    memo.data.parcs = allocate<API_PolyArc>(std::max<Int32>(nArcs, 1));
    memo.data.vertexIDs = allocate<UInt32>(count + 1);
    memo.data.edgeIDs = allocate<UInt32>(count + 1);
    for (Int32 i = 1; i <= count; ++i) {
        (*memo.data.coords)[i] = {points[2 * (i - 1)], points[2 * (i - 1) + 1]};
        (*memo.data.vertexIDs)[i] = static_cast<UInt32>(i <= n ? i : 1);
        (*memo.data.edgeIDs)[i] = static_cast<UInt32>(i <= n ? i : 1);
    }
    (*memo.data.vertexIDs)[0] = static_cast<UInt32>(n);
    (*memo.data.pends)[1] = count;
    for (Int32 i = 0; i < nArcs; ++i) {
        (*memo.data.parcs)[i].begIndex = static_cast<Int32>(arcs[3 * i]);
        (*memo.data.parcs)[i].endIndex = static_cast<Int32>(arcs[3 * i + 1]);
        (*memo.data.parcs)[i].arcAngle = arcs[3 * i + 2];
    }

    // The reference line runs along one edge; Archicad crashes if its ends are not that edge's.
    wall.poly.nCoords = count;
    wall.poly.nSubPolys = 1;
    wall.poly.nArcs = nArcs;
    wall.begC = (*memo.data.coords)[edge];
    wall.endC = (*memo.data.coords)[edge + 1];
    wall.rLinInd = wall.rLinEndInd = edge;
    wall.refInd = wall.refEndInd = edge;
    wall.oppInd = wall.oppEndInd = (edge + n / 2 - 1) % n + 1;
    wall.angle = 0.0;
    wall.offset = 0.0;
    wall.logHeight = 0.0;
    wall.beamFlags = 0;
    wall.flipped = false;
    wall.polyCanChange = false;
    wall.thickness1 = wall.thickness;
    if (wall.sequence < 0 || wall.sequence > 999)
        wall.sequence = 0;
    if (given(height)) {
        wall.height = height;
        wall.relativeTopStory = 0;
    }
    const ArcGuid created = create(element, &memo.data, story);
    API_Element check = {};
    check.header.guid = arc::toApi(created);
    if (ACAPI_Element_Get(&check) != NoError || check.wall.type != APIWtyp_Poly) {
        GS::Array<API_Guid> wrong;
        wrong.Push(check.header.guid);
        ACAPI_Element_Delete(wrong);
        throw std::runtime_error("Archicad did not create a polygonal wall from this outline");
    }
    return created;
}

ArcGuid arc_construction_column(double x, double y, double height, double angle, double width, double depth,
                                double story, const ArcBuild &build) {
    Memo memo;
    API_Element element = toolDefaults(API_ColumnID, &memo.data);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    element.column.origoPos = {x, y};
    if (given(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
    }
    set(element.column.axisRotationAngle, angle);
    setLayer(element.header, build);
    applyColumn(element, memo.data, build, width, depth, mask);
    return create(element, &memo.data, story);
}

ArcGuid arc_construction_beam(double x1, double y1, double x2, double y2, double level, double width, double height,
                              double story, const ArcBuild &build) {
    Memo memo;
    API_Element element = toolDefaults(API_BeamID, &memo.data);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    element.beam.begC = {x1, y1};
    element.beam.endC = {x2, y2};
    set(element.beam.level, level);
    setLayer(element.header, build);
    applyBeam(element, memo.data, build, width, height, mask);
    return create(element, &memo.data, story);
}

ArcGuid arc_construction_slab(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                              rust::Slice<const double> arcs, double thickness, double level, double story,
                              const ArcBuild &build) {
    Memo memo;
    API_Element element = toolDefaults(API_SlabID, nullptr);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    element.slab.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    set(element.slab.level, level);
    setLayer(element.header, build);
    applySlab(element, build, mask);
    set(element.slab.thickness, thickness);
    return create(element, &memo.data, story);
}

ArcGuid arc_construction_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                              rust::Slice<const double> arcs, double slope, double overhang, double level,
                              double thickness, double story, const ArcBuild &build) {
    Memo memo;
    API_Element element = {};
    element.roof.roofClass = API_PolyRoofID;
    setType(element.header, API_RoofID);
    arc::check(ACAPI_Element_GetDefaults(&element, nullptr));
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    API_PolyRoofData &roof = element.roof.u.polyRoof;
    roof.pivotPolygon = path(points, ends, arcs, memo.data.additionalPolyCoords, memo.data.additionalPolyPends,
                             memo.data.additionalPolyParcs);
    if (given(slope)) {
        roof.levelNum = 1;
        roof.levelData[0].levelAngle = slope;
    }
    if (given(overhang)) {
        roof.overHangType = API_OffsetOverhang; // the contour follows from the pivot polygon
        roof.eavesOverHang = overhang;
    }
    set(element.roof.shellBase.level, level);
    set(element.roof.shellBase.thickness, thickness);
    setLayer(element.header, build);
    applyRoof(element, build, mask);
    return create(element, &memo.data, story);
}

ArcGuid arc_construction_plane_roof(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                    rust::Slice<const double> arcs, rust::Slice<const double> pivot, double slope,
                                    double level, double thickness, double story, const ArcBuild &build) {
    require(pivot.size() == 4, "a pivot line takes 4 values");
    Memo memo;
    API_Element element = {};
    element.roof.roofClass = API_PlaneRoofID;
    setType(element.header, API_RoofID);
    arc::check(ACAPI_Element_GetDefaults(&element, nullptr));
    element.roof.roofClass = API_PlaneRoofID;
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    API_PlaneRoofData &roof = element.roof.u.planeRoof;
    roof.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    roof.baseLine.c1 = {pivot[0], pivot[1]};
    roof.baseLine.c2 = {pivot[2], pivot[3]};
    roof.posSign = true; // rises to the left of the pivot line
    set(roof.angle, slope);
    set(element.roof.shellBase.level, level);
    set(element.roof.shellBase.thickness, thickness);
    setLayer(element.header, build);
    applyRoof(element, build, mask);
    return create(element, &memo.data, story);
}

ArcGuid arc_construction_section(bool elevation, rust::Slice<const double> line, double depth, rust::Str name,
                                 rust::Str id, double story, const ArcBuild &build) {
    require(line.size() == 4, "a section line takes 4 values");
    API_Element element = {};
    Memo memo;
    Marker marker;
    setType(element.header, elevation ? API_ElevationID : API_CutPlaneID);
    marker.data.subType = APISubElement_MainMarker;
    arc::check(ACAPI_Element_GetDefaultsExt(&element, &memo.data, 1UL, &marker.data));

    API_CutPlaneType &plane = element.cutPlane; // elevations share the layout
    copyText(plane.segment.cutPlName, name);
    copyText(plane.segment.cutPlIdStr, id);
    const API_Coord from = {line[0], line[1]}, to = {line[2], line[3]};
    const double length = std::hypot(to.x - from.x, to.y - from.y);
    // The depth line runs parallel to the section line, on the side that is looked at.
    const double reach = given(depth) ? depth : 1.0;
    const double dx = -(to.y - from.y) / length * reach, dy = (to.x - from.x) / length * reach;
    sectionCoords(memo.data.sectionSegmentMainCoords, from, to);
    sectionCoords(memo.data.sectionSegmentDepthCoords, {from.x + dx, from.y + dy}, {to.x + dx, to.y + dy});
    plane.segment.nMainCoord = 2;
    plane.segment.nDepthCoord = 2;
    plane.segment.nDistCoord = 0;
    plane.segment.horizRange = given(depth) ? APIHorRange_Limited : APIHorRange_Infinite;
    plane.linkData.sourceMarker = true;
    marker.data.subElem.object.useObjPens = true;
    marker.data.subType = APISubElement_MainMarker;
    setLayer(element.header, build);
    placeOnStory(element, story);
    arc::check(ACAPI_Element_CreateExt(&element, &memo.data, 1UL, &marker.data));
    return arc::fromApi(element.header.guid);
}

ArcGuid arc_construction_detail(rust::Slice<const double> points, rust::Slice<const std::int32_t> ends,
                                rust::Slice<const double> arcs, rust::Str name, rust::Str id, double story,
                                const ArcBuild &build) {
    require(points.size() >= 6, "a detail needs an outline");
    API_Element element = {};
    Memo memo;
    Marker marker;
    setType(element.header, API_DetailID);
    marker.data.subType = static_cast<API_SubElementType>(APISubElement_MainMarker | APISubElement_NoParams);
    arc::check(ACAPI_Element_GetDefaultsExt(&element, &memo.data, 1UL, &marker.data));
    detailMarkerParameters(element, marker.data.memo);

    copyText(element.detail.detailName, name);
    copyText(element.detail.detailIdStr, id);
    double left = points[0], right = points[0], bottom = points[1], top = points[1];
    for (std::size_t i = 0; i + 1 < points.size(); i += 2) {
        left = std::min(left, points[i]);
        right = std::max(right, points[i]);
        bottom = std::min(bottom, points[i + 1]);
        top = std::max(top, points[i + 1]);
    }
    element.detail.pos = {(left + right) / 2, (bottom + top) / 2};
    element.detail.poly = path(points, ends, arcs, memo.data.coords, memo.data.pends, memo.data.parcs);
    element.detail.linkData.sourceMarker = true;
    marker.data.subElem.object.useObjPens = true;
    marker.data.subElem.object.pos = {right + 0.5, top + 0.5};
    marker.data.subType = APISubElement_MainMarker;
    setLayer(element.header, build);
    placeOnStory(element, story);
    arc::check(ACAPI_Element_CreateExt(&element, &memo.data, 1UL, &marker.data));
    return arc::fromApi(element.header.guid);
}

ArcDetails arc_construction_details(const ArcGuid &guid) {
    return read(get(guid));
}

void arc_construction_change(const ArcGuid &guid, const ArcBuild &build) {
    if (build.layer == 0 && build.structure == 0 && build.reference < 0)
        return;
    API_Element element = get(guid);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (build.layer != 0) {
        setLayer(element.header, build);
        ACAPI_ELEMENT_MASK_SET(mask, API_Elem_Head, layer);
    }
    const bool other = build.structure != 0 || build.reference >= 0;
    Memo memo;
    UInt64 parts = 0;
    switch (typeOf(element.header)) {
    case API_WallID: applyWall(element, build, mask); break;
    case API_SlabID: applySlab(element, build, mask); break;
    case API_RoofID: applyRoof(element, build, mask); break;
    case API_ColumnID:
        if (build.structure != 0) {
            parts = APIMemoMask_ColumnSegment;
            arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, parts));
        }
        applyColumn(element, memo.data, build, kNone, kNone, mask);
        break;
    case API_BeamID:
        if (build.structure != 0) {
            parts = APIMemoMask_BeamSegment;
            arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, parts));
        }
        applyBeam(element, memo.data, build, kNone, kNone, mask);
        break;
    default:
        require(!other, "only walls, slabs, roofs, columns and beams have a structure or reference position");
        break;
    }
    change(element, mask, parts != 0 ? &memo.data : nullptr, parts);

    // Archicad may ignore what it cannot change without saying so.
    const ArcDetails now = read(get(guid));
    require(build.layer == 0 || now.layer == build.layer, "Archicad did not change the layer of this element");
    require(build.structure == 0 || (now.structure == build.structure && now.attribute == build.attribute),
            "Archicad did not change the structure of this element");
    require(build.reference < 0 || now.reference == build.reference,
            "Archicad did not change the reference position of this element");
}

void arc_construction_change_column(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 5, "a column change takes 5 values");
    const double height = values[0], base = values[1], angle = values[2], width = values[3], depth = values[4];
    API_Element element = getAs(guid, API_ColumnID, "the element is not a column");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, height);
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, relativeTopStory);
    }
    if (given(base)) {
        element.column.bottomOffset = base;
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, bottomOffset);
    }
    if (given(angle)) {
        element.column.axisRotationAngle = angle;
        ACAPI_ELEMENT_MASK_SET(mask, API_ColumnType, axisRotationAngle);
    }
    if (!given(width) && !given(depth)) {
        if (given(height) || given(base) || given(angle))
            change(element, mask);
        return;
    }
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_ColumnSegment));
    const ArcBuild keep = {0, 0, 0, -1};
    applyColumn(element, memo.data, keep, width, depth, mask);
    change(element, mask, &memo.data, APIMemoMask_ColumnSegment);
}

void arc_construction_change_beam(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 3, "a beam change takes 3 values");
    const double level = values[0], width = values[1], height = values[2];
    API_Element element = getAs(guid, API_BeamID, "the element is not a beam");
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(level)) {
        element.beam.level = level;
        ACAPI_ELEMENT_MASK_SET(mask, API_BeamType, level);
    }
    if (!given(width) && !given(height)) {
        if (given(level))
            change(element, mask);
        return;
    }
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_BeamSegment));
    const ArcBuild keep = {0, 0, 0, -1};
    applyBeam(element, memo.data, keep, width, height, mask);
    change(element, mask, &memo.data, APIMemoMask_BeamSegment);
}

void arc_construction_change_roof(const ArcGuid &guid, rust::Slice<const double> values) {
    require(values.size() == 4, "a roof change takes 4 values");
    const double thickness = values[0], level = values[1], slope = values[2], overhang = values[3];
    API_Element element = getAs(guid, API_RoofID, "the element is not a roof");
    if (!given(thickness) && !given(level) && !given(slope) && !given(overhang))
        return;
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(thickness)) {
        require(element.roof.shellBase.modelElemStructureType == API_BasicStructure,
                "only roofs of a basic structure have a thickness to set");
        element.roof.shellBase.thickness = thickness;
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, shellBase.thickness);
    }
    if (given(level)) {
        element.roof.shellBase.level = level;
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, shellBase.level);
    }
    const bool plane = element.roof.roofClass == API_PlaneRoofID;
    if (given(slope)) {
        if (plane) {
            element.roof.u.planeRoof.angle = slope;
            ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, u.planeRoof.angle);
        } else {
            require(element.roof.u.polyRoof.levelNum == 1, "this roof has several slopes, one above the other");
            element.roof.u.polyRoof.levelData[0].levelAngle = slope;
            ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, u.polyRoof.levelData);
        }
    }
    if (given(overhang)) {
        require(!plane, "a single-plane roof has no overhang: its outline is its edge");
        element.roof.u.polyRoof.overHangType = API_OffsetOverhang;
        element.roof.u.polyRoof.eavesOverHang = overhang;
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, u.polyRoof.overHangType);
        ACAPI_ELEMENT_MASK_SET(mask, API_RoofType, u.polyRoof.eavesOverHang);
    }
    change(element, mask);
}

void arc_construction_change_zone(const ArcGuid &guid, rust::Slice<const double> values, rust::Str name,
                                  rust::Str number) {
    require(values.size() == 5, "a zone change takes 5 values");
    const double height = values[0], base = values[1], x = values[2], y = values[3], category = values[4];
    API_Element element = getAs(guid, API_ZoneID, "the element is not a zone");
    if (!given(height) && !given(base) && !given(x) && !given(category) && name.empty() && number.empty())
        return;
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (given(height)) {
        element.zone.roomHeight = height;
        element.zone.relativeTopStory = 0;
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, roomHeight);
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, relativeTopStory);
    }
    if (given(base)) {
        element.zone.roomBaseLev = base;
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, roomBaseLev);
    }
    if (given(x)) {
        element.zone.pos = {x, y};
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, pos);
    }
    if (given(category)) {
        const std::int32_t index = static_cast<std::int32_t>(category);
        attribute(API_ZoneCatID, index, "there is no zone category with that index");
        element.zone.catInd = toIndex(index);
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, catInd);
    }
    if (!name.empty()) {
        copyText(element.zone.roomName, name);
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, roomName);
    }
    if (!number.empty()) {
        copyText(element.zone.roomNoStr, number);
        ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, roomNoStr);
    }
    change(element, mask);
}

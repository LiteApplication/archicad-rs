#include "cpp/element.h"
#include "cpp/gdl.h"
#include "archicad/src/element/bridge.rs.h"

#include <cmath>
#include <limits>
#include <utility>
#include <vector>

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
    if (std::isnan(width) && std::isnan(depth)) {
        arc::check(ACAPI_Element_Change(&element, &mask, nullptr, 0, true));
        return;
    }
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_AddPars));
    // Both sizes, which repairs an element whose parameters disagree with it.
    arc::fitParams(memo.data.params, element.header, element.object.libInd, element.object.xRatio,
                   element.object.yRatio);
    arc::check(ACAPI_Element_Change(&element, &mask, &memo.data, APIMemoMask_AddPars, true));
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
std::int32_t libraryPart(API_LibTypeID type, rust::Str name, API_ElementMemo &memo, double *size = nullptr) {
    API_LibPart part = {};
    if (!arc::findLibPart(part, type, name))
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
    if (size != nullptr) {
        size[0] = width;
        size[1] = depth;
    }
    return part.index;
}

bool isPolyRoof(const API_Element &element) {
    return typeOf(element.header) == API_RoofID && element.roof.roofClass == API_PolyRoofID;
}

// The polygon of the types whose shape can be edited. A multi-plane roof has its pivot polygon
// here, whose arrays are the "additional" ones of the memo.
API_Polygon &polygonOf(API_Element &element) {
    switch (typeOf(element.header)) {
    case API_RoofID:
        return element.roof.roofClass == API_PolyRoofID ? element.roof.u.polyRoof.pivotPolygon
                                                        : element.roof.u.planeRoof.poly;
    case API_SlabID: return element.slab.poly;
    case API_HatchID: return element.hatch.poly;
    case API_PolyLineID: return element.polyLine.poly;
    case API_ZoneID: return element.zone.poly;
    default:
        throw std::runtime_error("only slabs, fills, zones, polylines and roofs have an outline to edit; "
                                 "meshes and shells have shapes of their own");
    }
}

// An empty handle of `count` items, owned by the memo it is put in.
template <typename T> T **allocate(std::size_t count) {
    T **handle = reinterpret_cast<T **>(BMAllocateHandle(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (handle == nullptr)
        throw std::runtime_error("out of memory");
    return handle;
}

template <typename T> T *allocatePtr(std::size_t count) {
    T *pointer = reinterpret_cast<T *>(BMAllocatePtr(static_cast<GSSize>(count * sizeof(T)), ALLOCATE_CLEAR, 0));
    if (pointer == nullptr)
        throw std::runtime_error("out of memory");
    return pointer;
}

// Frees what a memo member held and puts something else (or nothing) there.
template <typename T> void replace(T **&handle, T **with) {
    if (handle != nullptr)
        BMKillHandle(reinterpret_cast<GSHandle *>(&handle));
    handle = with;
}

OutlineData readPolygon(const API_Polygon &polygon, API_Coord **coords, Int32 **pends, API_PolyArc **parcs) {
    require(coords != nullptr && polygon.nCoords > 0, "the element has no outline");
    OutlineData out = {};
    // Archicad's arrays start at 1.
    for (Int32 i = 1; i <= polygon.nCoords; ++i) {
        out.coords.push_back((*coords)[i].x);
        out.coords.push_back((*coords)[i].y);
    }
    if (pends != nullptr)
        for (Int32 i = 1; i <= polygon.nSubPolys; ++i)
            out.ends.push_back((*pends)[i]);
    if (out.ends.empty())
        out.ends.push_back(polygon.nCoords);
    if (parcs != nullptr) {
        for (Int32 i = 0; i < polygon.nArcs; ++i) {
            const API_PolyArc &curve = (*parcs)[i];
            out.arcs.push_back(curve.begIndex);
            out.arcs.push_back(curve.endIndex);
            out.arcs.push_back(curve.arcAngle);
        }
    }
    return out;
}

// Fills the counts of `polygon` and the memo handles that go with it.
template <typename Doubles, typename Ints>
void writePolygon(const Doubles &coords, const Ints &ends, const Doubles &arcs, API_Polygon &polygon,
                  API_Coord **&outCoords, Int32 **&outPends, API_PolyArc **&outParcs) {
    polygon.nCoords = static_cast<Int32>(coords.size() / 2);
    polygon.nSubPolys = static_cast<Int32>(ends.size());
    polygon.nArcs = static_cast<Int32>(arcs.size() / 3);
    replace(outCoords, allocate<API_Coord>(polygon.nCoords + 1));
    for (Int32 i = 0; i < polygon.nCoords; ++i)
        (*outCoords)[i + 1] = {coords[2 * i], coords[2 * i + 1]};
    replace(outPends, allocate<Int32>(polygon.nSubPolys + 1));
    for (Int32 i = 0; i < polygon.nSubPolys; ++i)
        (*outPends)[i + 1] = ends[i];
    replace(outParcs, polygon.nArcs > 0 ? allocate<API_PolyArc>(polygon.nArcs) : nullptr);
    for (Int32 i = 0; i < polygon.nArcs; ++i) {
        (*outParcs)[i].begIndex = static_cast<Int32>(arcs[3 * i]);
        (*outParcs)[i].endIndex = static_cast<Int32>(arcs[3 * i + 1]);
        (*outParcs)[i].arcAngle = arcs[3 * i + 2];
    }
}

// Whether the contours have other numbers of corners than the stored ones.
template <typename Ints> bool layoutChanged(Int32 nSubPolys, Int32 **pends, const Ints &ends) {
    if (pends == nullptr || static_cast<std::size_t>(nSubPolys) != ends.size())
        return true;
    for (Int32 i = 0; i < nSubPolys; ++i)
        if ((*pends)[i + 1] != ends[i])
            return true;
    return false;
}

bool samePoint(const API_Coord &a, const API_Coord &b) {
    return std::fabs(a.x - b.x) < 1e-6 && std::fabs(a.y - b.y) < 1e-6;
}

// Archicad's polygon primitives, which keep the vertex, edge and contour ids in step.
GSErrCode insertNode(API_ElementMemo &memo, Int32 index, API_Coord at) {
#if defined(ServerMainVers_2700)
    return ACAPI_Polygon_InsertPolyNode(&memo, &index, &at);
#else
    return ACAPI_Goodies(APIAny_InsertPolyNodeID, &memo, &index, &at);
#endif
}

GSErrCode deleteNode(API_ElementMemo &memo, Int32 index) {
#if defined(ServerMainVers_2700)
    return ACAPI_Polygon_DeletePolyNode(&memo, &index);
#else
    return ACAPI_Goodies(APIAny_DeletePolyNodeID, &memo, &index);
#endif
}

GSErrCode insertContourInto(API_ElementMemo &memo, API_ElementMemo &added) {
#if defined(ServerMainVers_2700)
    return ACAPI_Polygon_InsertSubPoly(&memo, &added);
#else
    return ACAPI_Goodies(APIAny_InsertSubPolyID, &memo, &added);
#endif
}

GSErrCode deleteContour(API_ElementMemo &memo, Int32 index) {
#if defined(ServerMainVers_2700)
    return ACAPI_Polygon_DeleteSubPoly(&memo, &index);
#else
    return ACAPI_Goodies(APIAny_DeleteSubPolyID, &memo, &index);
#endif
}

// Gives the polygon that GetMemo put in `memo` the contours ending at `ends`. Archicad refuses
// a changed polygon that is built anew, so corners and holes are added and removed one by one.
// Only their numbers matter here: the caller writes the coordinates and arcs afterwards.
template <typename Doubles, typename Ints>
void reshape(API_ElementMemo &memo, const Doubles &coords, const Ints &ends, const Doubles &arcs) {
    require(memo.coords != nullptr, "the element has no outline");
    const Int32 count = static_cast<Int32>(
        BMGetHandleSize(reinterpret_cast<GSHandle>(memo.coords)) / sizeof(API_Coord)) - 1;
    if (memo.pends == nullptr) {
        memo.pends = allocate<Int32>(2);
        (*memo.pends)[1] = count;
    }
    if (!layoutChanged(static_cast<Int32>(BMGetHandleSize(reinterpret_cast<GSHandle>(memo.pends)) / sizeof(Int32)) - 1,
                       memo.pends, ends))
        return;
    // The primitives want these, also when empty. New corners get the id 0.
    if (memo.vertexIDs == nullptr)
        memo.vertexIDs = allocate<UInt32>(count + 1);
    if (memo.parcs == nullptr)
        memo.parcs = allocate<API_PolyArc>(0);

    for (Int32 i = static_cast<Int32>(BMGetHandleSize(reinterpret_cast<GSHandle>(memo.pends)) / sizeof(Int32)) - 1;
         i >= 2; --i)
        arc::check(deleteContour(memo, i));

    const Int32 wanted = ends[0];
    if ((*memo.pends)[1] != wanted) {
        // Spread on a circle, no corner taken away or added can make the outline cross itself.
        replace(memo.parcs, allocate<API_PolyArc>(0));
        const Int32 n = (*memo.pends)[1];
        const bool closed = samePoint((*memo.coords)[1], (*memo.coords)[n]);
        const Int32 corners = closed ? n - 1 : n;
        const API_Coord center = (*memo.coords)[1];
        for (Int32 i = 0; i < corners; ++i) {
            const double angle = 6.283185307179586 * i / corners;
            (*memo.coords)[i + 1] = {center.x + 10 * std::cos(angle), center.y + 10 * std::sin(angle)};
        }
        if (closed)
            (*memo.coords)[n] = (*memo.coords)[1];

        while ((*memo.pends)[1] != wanted) {
            const Int32 last = (*memo.pends)[1];
            if (last > wanted) {
                arc::check(deleteNode(memo, closed ? last - 1 : last));
            } else {
                // In the middle of the longest edge.
                Int32 edge = 1;
                double longest = 0;
                for (Int32 i = 1; i < last; ++i) {
                    const API_Coord &a = (*memo.coords)[i], &b = (*memo.coords)[i + 1];
                    const double length = std::hypot(b.x - a.x, b.y - a.y);
                    if (length > longest) {
                        longest = length;
                        edge = i;
                    }
                }
                const API_Coord a = (*memo.coords)[edge], b = (*memo.coords)[edge + 1];
                arc::check(insertNode(memo, edge + 1, {(a.x + b.x) / 2, (a.y + b.y) / 2}));
            }
            require((*memo.pends)[1] != last, "Archicad cannot give the outline this number of corners");
        }
    }

    // The holes have to lie inside the outline when they are inserted.
    for (Int32 i = 0; i < wanted; ++i)
        (*memo.coords)[i + 1] = {coords[2 * i], coords[2 * i + 1]};
    std::vector<API_PolyArc> outer;
    for (std::size_t k = 0; k + 2 < arcs.size(); k += 3) {
        if (static_cast<Int32>(arcs[k]) >= wanted)
            continue;
        API_PolyArc curve = {};
        curve.begIndex = static_cast<Int32>(arcs[k]);
        curve.endIndex = static_cast<Int32>(arcs[k + 1]);
        curve.arcAngle = arcs[k + 2];
        outer.push_back(curve);
    }
    replace(memo.parcs, allocate<API_PolyArc>(outer.size()));
    for (std::size_t k = 0; k < outer.size(); ++k)
        (*memo.parcs)[k] = outer[k];

    for (std::size_t i = 1; i < ends.size(); ++i) {
        const Int32 start = ends[i - 1], length = ends[i] - start;
        Memo added;
        added.data.coords = allocate<API_Coord>(length + 1);
        added.data.pends = allocate<Int32>(2);
        (*added.data.pends)[1] = length;
        for (Int32 j = 1; j <= length; ++j)
            (*added.data.coords)[j] = {coords[2 * (start + j - 1)], coords[2 * (start + j - 1) + 1]};
        std::vector<API_PolyArc> curves;
        for (std::size_t k = 0; k + 2 < arcs.size(); k += 3) {
            const Int32 from = static_cast<Int32>(arcs[k]);
            if (from <= start || from >= ends[i])
                continue;
            API_PolyArc curve = {};
            curve.begIndex = from - start;
            curve.endIndex = static_cast<Int32>(arcs[k + 1]) - start;
            curve.arcAngle = arcs[k + 2];
            curves.push_back(curve);
        }
        added.data.parcs = allocate<API_PolyArc>(curves.size());
        for (std::size_t k = 0; k < curves.size(); ++k)
            (*added.data.parcs)[k] = curves[k];
        arc::check(insertContourInto(memo, added.data));
    }
}

// Edge settings are not touched by the primitives: with other corners, every edge gets those of
// the first one.
template <typename T> void refill(T **&handle, Int32 nCoords) {
    if (handle == nullptr)
        return;
    T **fresh = allocate<T>(nCoords + 1);
    for (Int32 i = 1; i <= nCoords; ++i)
        (*fresh)[i] = (*handle)[1];
    replace(handle, fresh);
}

template <typename T> void refillPtr(T *&array, Int32 nCoords) {
    if (array == nullptr)
        return;
    T *fresh = allocatePtr<T>(nCoords + 1);
    for (Int32 i = 1; i <= nCoords; ++i)
        fresh[i] = array[1];
    BMKillPtr(reinterpret_cast<GSPtr *>(&array));
    array = fresh;
}

// Lends the pivot polygon of a memo to the polygon primitives, which work on the main one.
struct PivotPolygon {
    API_ElementMemo &memo;
    API_ElementMemo view = {};
    explicit PivotPolygon(API_ElementMemo &memo) : memo(memo) { swap(); }
    ~PivotPolygon() { swap(); }
    void swap() {
        std::swap(view.coords, memo.additionalPolyCoords);
        std::swap(view.pends, memo.additionalPolyPends);
        std::swap(view.parcs, memo.additionalPolyParcs);
        std::swap(view.vertexIDs, memo.additionalPolyVertexIDs);
        std::swap(view.edgeIDs, memo.additionalPolyEdgeIDs);
        std::swap(view.contourIDs, memo.additionalPolyContourIDs);
    }
};

// A multi-plane roof keeps one record of plane settings per corner of its pivot polygon. When
// corners come or go, an edge that is still there keeps its record and a new one gets a copy of
// the first edge's.
void remapPivotEdges(API_ElementMemo &memo, const std::vector<API_Coord> &oldCoords, const API_Polygon &polygon) {
    if (memo.pivotPolyEdges == nullptr)
        return;
    const std::size_t oldCount = BMGetPtrSize(reinterpret_cast<GSPtr>(memo.pivotPolyEdges)) / sizeof(API_PivotPolyEdgeData);
    require(oldCount >= 2 && oldCount <= oldCoords.size(), "unexpected edge data of the roof");

    Memo stale; // frees the old records
    API_PivotPolyEdgeData *fresh = allocatePtr<API_PivotPolyEdgeData>(polygon.nCoords + 1);
    stale.data.pivotPolyEdges = memo.pivotPolyEdges;
    memo.pivotPolyEdges = fresh;

    Int32 contour = 1;
    for (Int32 i = 1; i <= polygon.nCoords; ++i) {
        if (i == (*memo.additionalPolyPends)[contour]) {
            ++contour; // the repeated corner that closes a contour starts no edge
            continue;
        }
        std::size_t source = 1;
        bool found = false;
        for (std::size_t j = 1; j + 1 < oldCount && !found; ++j) {
            found = samePoint(oldCoords[j], (*memo.additionalPolyCoords)[i]) &&
                    samePoint(oldCoords[j + 1], (*memo.additionalPolyCoords)[i + 1]);
            if (found)
                source = j;
        }
        const API_PivotPolyEdgeData &old = stale.data.pivotPolyEdges[source];
        API_PivotPolyEdgeData &edge = fresh[i];
        edge = old;
        if (!found)
            edge.pivotEdgeUnId = 0;
        edge.levelEdgeData = nullptr;
        edge.nLevelEdgeData = 0;
        if (old.levelEdgeData == nullptr || old.nLevelEdgeData <= 0)
            continue;
        edge.levelEdgeData = allocatePtr<API_RoofSegmentData>(old.nLevelEdgeData);
        edge.nLevelEdgeData = old.nLevelEdgeData;
        for (Int32 level = 0; level < old.nLevelEdgeData; ++level) {
            edge.levelEdgeData[level] = old.levelEdgeData[level];
            edge.levelEdgeData[level].lcoo = {}; // the texture coordinates stay with the old record
        }
    }
}

void setPivotPolygon(API_Element &element, rust::Slice<const double> coords, rust::Slice<const std::int32_t> ends,
                     rust::Slice<const double> arcs) {
    API_Polygon &polygon = element.roof.u.polyRoof.pivotPolygon;
    // The roof's own memo is edited, so that the settings of its planes survive.
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_AdditionalPolygon));
    require(memo.data.additionalPolyCoords != nullptr, "the roof has no pivot polygon");
    const bool changed = layoutChanged(polygon.nSubPolys, memo.data.additionalPolyPends, ends);
    std::vector<API_Coord> oldCoords;
    for (Int32 i = 0; i <= polygon.nCoords; ++i)
        oldCoords.push_back((*memo.data.additionalPolyCoords)[i]);

    {
        PivotPolygon pivot(memo.data);
        reshape(pivot.view, coords, ends, arcs);
    }
    writePolygon(coords, ends, arcs, polygon, memo.data.additionalPolyCoords, memo.data.additionalPolyPends,
                 memo.data.additionalPolyParcs);
    if (changed)
        remapPivotEdges(memo.data, oldCoords, polygon);
    arc::check(ACAPI_Element_ChangeMemo(element.header.guid, APIMemoMask_AdditionalPolygon, &memo.data));
}

// The profile polylines of a shell: two for a ruled one, else one.
std::vector<API_Polygon *> profilesOf(API_ShellType &shell) {
    switch (shell.shellClass) {
    case API_ExtrudedShellID: return {&shell.u.extrudedShell.shellShape};
    case API_RevolvedShellID: return {&shell.u.revolvedShell.shellShape};
    case API_RuledShellID: return {&shell.u.ruledShell.shellShape1, &shell.u.ruledShell.shellShape2};
    default: throw std::runtime_error("unknown kind of shell");
    }
}

// The clipping contour (if any) and the holes of a shell, as many records as this.
std::size_t contoursOf(const API_ShellType &shell, const API_ElementMemo &memo) {
    const std::size_t count = shell.numHoles + (shell.hasContour ? 1 : 0);
    if (count != 0)
        require(memo.shellContours != nullptr &&
                    BMGetPtrSize(reinterpret_cast<GSPtr>(memo.shellContours)) / sizeof(API_ShellContourData) >= count,
                "the contours of the shell cannot be read");
    return count;
}

// Archicad stores every shell profile closed. The last edge of one that was given open only
// closes it and makes no surface.
bool closedByArchicad(const API_Polygon &polygon, const API_ShellShapeData &profile) {
    const Int32 n = polygon.nCoords;
    return n >= 3 && profile.coords != nullptr && profile.bodyFlags != nullptr && !(*profile.bodyFlags)[n - 1] &&
           samePoint((*profile.coords)[1], (*profile.coords)[n]);
}

// Ids of corners, edges or contours that are all new.
void resetIds(UInt32 **&ids, Int32 count) {
    if (ids != nullptr)
        replace(ids, static_cast<UInt32 **>(nullptr));
}

void setProfile(const OutlineData &data, API_Polygon &polygon, API_ShellShapeData &profile) {
    std::vector<double> coords(data.coords.begin(), data.coords.end());
    const std::vector<double> arcs(data.arcs.begin(), data.arcs.end());
    const std::size_t size = coords.size();
    require(size >= 4, "a shell profile needs at least two points");
    const bool open = !samePoint({coords[0], coords[1]}, {coords[size - 2], coords[size - 1]});
    if (open)
        coords.insert(coords.end(), {data.coords[0], data.coords[1]});
    const std::vector<std::int32_t> ends = {static_cast<std::int32_t>(coords.size() / 2)};

    const bool wasOpen = closedByArchicad(polygon, profile);
    const Int32 before = polygon.nCoords;
    writePolygon(coords, ends, arcs, polygon, profile.coords, profile.pends, profile.parcs);
    const Int32 n = polygon.nCoords;
    // With other corners, every edge makes a surface again.
    if (n != before || open != wasOpen || profile.bodyFlags == nullptr) {
        replace(profile.bodyFlags, allocate<bool>(n + 1));
        for (Int32 i = 1; i <= n; ++i)
            (*profile.bodyFlags)[i] = true;
    }
    if (open) {
        (*profile.bodyFlags)[n - 1] = false;
        (*profile.bodyFlags)[n] = (*profile.bodyFlags)[1];
    }
    if (n != before) {
        resetIds(profile.vertexIDs, n);
        resetIds(profile.edgeIDs, n);
    }
}

void setContour(const OutlineData &data, API_ShellContourData &contour) {
    const bool changed = layoutChanged(contour.poly.nSubPolys, contour.pends, data.ends);
    writePolygon(data.coords, data.ends, data.arcs, contour.poly, contour.coords, contour.pends, contour.parcs);
    if (!changed)
        return;
    // With other corners, every edge gets the settings of the first one.
    if (contour.edgeData != nullptr) {
        API_ContourEdgeData *edges = allocatePtr<API_ContourEdgeData>(contour.poly.nCoords + 1);
        for (Int32 i = 1; i <= contour.poly.nCoords; ++i)
            edges[i] = contour.edgeData[1];
        BMKillPtr(reinterpret_cast<GSPtr *>(&contour.edgeData));
        contour.edgeData = edges;
    }
    resetIds(contour.vertexIDs, contour.poly.nCoords);
    resetIds(contour.edgeIDs, contour.poly.nCoords);
    resetIds(contour.contourIDs, contour.poly.nSubPolys);
}

// Makes room for a zeroed record at `at` among the `count` contours of a shell.
API_ShellContourData &insertContour(API_ElementMemo &memo, std::size_t count, std::size_t at) {
    API_ShellContourData *records = allocatePtr<API_ShellContourData>(count + 1);
    for (std::size_t i = 0; i < count; ++i)
        records[i < at ? i : i + 1] = memo.shellContours[i];
    if (memo.shellContours != nullptr)
        BMKillPtr(reinterpret_cast<GSPtr *>(&memo.shellContours));
    memo.shellContours = records;
    return records[at];
}

// Frees the record at `at` and closes the gap. The array has to shrink, as disposing the memo
// frees as many records as it has room for.
void eraseContour(API_ElementMemo &memo, std::size_t count, std::size_t at) {
    API_ShellContourData *records = count > 1 ? allocatePtr<API_ShellContourData>(count - 1) : nullptr;
    for (std::size_t i = 0; i < count; ++i)
        if (i != at)
            records[i < at ? i : i - 1] = memo.shellContours[i];

    API_ShellContourData &gone = memo.shellContours[at];
    replace(gone.coords, static_cast<API_Coord **>(nullptr));
    replace(gone.pends, static_cast<Int32 **>(nullptr));
    replace(gone.parcs, static_cast<API_PolyArc **>(nullptr));
    replace(gone.vertexIDs, static_cast<UInt32 **>(nullptr));
    replace(gone.edgeIDs, static_cast<UInt32 **>(nullptr));
    replace(gone.contourIDs, static_cast<UInt32 **>(nullptr));
    if (gone.edgeData != nullptr)
        BMKillPtr(reinterpret_cast<GSPtr *>(&gone.edgeData));
    BMKillPtr(reinterpret_cast<GSPtr *>(&memo.shellContours));
    memo.shellContours = records;
}

// A level plane `rise` above the origin of the shell, with the x and y of the project. The
// planes of contours are relative to the base plane of the shell, so this is the inverse of
// that (a rotation and a shift), after the lift.
API_Tranmat levelPlane(const API_Tranmat &base, double rise) {
    const double shift[3] = {-base.tmx[3], -base.tmx[7], rise};
    API_Tranmat plane = {};
    for (int row = 0; row < 3; ++row)
        for (int column = 0; column < 3; ++column) {
            plane.tmx[4 * row + column] = base.tmx[4 * column + row];
            plane.tmx[4 * row + 3] += base.tmx[4 * column + row] * shift[column];
        }
    return plane;
}

// Fills a zeroed record.
void newContour(const OutlineData &data, API_ShellContourData &contour) {
    writePolygon(data.coords, data.ends, data.arcs, contour.poly, contour.coords, contour.pends, contour.parcs);
    contour.edgeData = allocatePtr<API_ContourEdgeData>(contour.poly.nCoords + 1);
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
    double size[2] = {};
    element.object.libInd =
        libraryPart(type == API_LampID ? APILib_LampID : APILib_ObjectID, name, memo.data, size);
    ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, libInd);
    // Archicad refuses the new part with the size of the old one.
    element.object.xRatio = size[0];
    element.object.yRatio = size[1];
    ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, xRatio);
    ACAPI_ELEMENT_MASK_SET(mask, API_ObjectType, yRatio);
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
    if (!given(width) && !given(height)) {
        change(element, mask);
        return;
    }
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_AddPars));
    // Both sizes, which repairs an opening whose parameters disagree with it.
    arc::fitParams(memo.data.params, element.header, element.window.openingBase.libInd,
                   element.window.openingBase.width, element.window.openingBase.height);
    change(element, mask, &memo.data, APIMemoMask_AddPars);
}

OutlineData arc_element_outline(const ArcGuid &guid) {
    API_Element element = get(guid);
    const API_Polygon polygon = polygonOf(element);
    const bool pivot = isPolyRoof(element);
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data,
                                     pivot ? APIMemoMask_AdditionalPolygon : APIMemoMask_Polygon));
    OutlineData out = pivot ? readPolygon(polygon, memo.data.additionalPolyCoords, memo.data.additionalPolyPends,
                                          memo.data.additionalPolyParcs)
                            : readPolygon(polygon, memo.data.coords, memo.data.pends, memo.data.parcs);
    out.open = typeOf(element.header) == API_PolyLineID;
    return out;
}

void arc_element_set_outline(const ArcGuid &guid, rust::Slice<const double> coords,
                             rust::Slice<const std::int32_t> ends, rust::Slice<const double> arcs) {
    API_Element element = get(guid);
    API_Polygon &polygon = polygonOf(element);
    require(typeOf(element.header) != API_ZoneID || element.zone.manual,
            "the outline of an automatic zone follows the walls around it");
    if (isPolyRoof(element)) {
        setPivotPolygon(element, coords, ends, arcs);
        return;
    }
    if (typeOf(element.header) == API_PolyLineID || typeOf(element.header) == API_ZoneID) {
        // The primitives below do not serve open lines, and Archicad refuses their zones:
        // both are replaced whole, as when they were created.
        Memo line;
        writePolygon(coords, ends, arcs, polygon, line.data.coords, line.data.pends, line.data.parcs);
        API_Element mask;
        ACAPI_ELEMENT_MASK_CLEAR(mask);
        if (typeOf(element.header) == API_ZoneID) {
            ACAPI_ELEMENT_MASK_SET(mask, API_ZoneType, poly);
            change(element, mask, &line.data, APIMemoMask_Polygon);
        } else {
            // Without an id for each corner, Archicad cannot interpret the new line.
            const Int32 n = polygon.nCoords;
            line.data.vertexIDs = allocate<UInt32>(n + 1);
            for (Int32 i = 1; i <= n; ++i)
                (*line.data.vertexIDs)[i] = i;
            (*line.data.vertexIDs)[0] = n;
            arc::check(ACAPI_Element_ChangeMemo(element.header.guid, APIMemoMask_Polygon, &line.data));
        }
        return;
    }
    // The arrays that go with a polygon, as the DevKit's polygon editing example sends them.
    UInt64 parts = APIMemoMask_Polygon;
    if (typeOf(element.header) == API_SlabID || typeOf(element.header) == API_RoofID)
        parts |= APIMemoMask_EdgeTrims | APIMemoMask_SideMaterials;
    if (typeOf(element.header) == API_RoofID)
        parts |= APIMemoMask_RoofEdgeTypes;
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, parts));
    const bool changed = layoutChanged(polygon.nSubPolys, memo.data.pends, ends);
    reshape(memo.data, coords, ends, arcs);
    writePolygon(coords, ends, arcs, polygon, memo.data.coords, memo.data.pends, memo.data.parcs);
    if (changed) {
        refill(memo.data.edgeTrims, polygon.nCoords);
        refillPtr(memo.data.sideMaterials, polygon.nCoords);
        refillPtr(memo.data.roofEdgeTypes, polygon.nCoords);
    }
    arc::check(ACAPI_Element_ChangeMemo(element.header.guid, parts, &memo.data));
}

MeshData arc_element_mesh(const ArcGuid &guid) {
    const API_Element element = getAs(guid, API_MeshID, "the element is not a mesh");
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data,
                                     APIMemoMask_Polygon | APIMemoMask_MeshPolyZ | APIMemoMask_MeshLevel));
    MeshData out = {};
    out.outline = readPolygon(element.mesh.poly, memo.data.coords, memo.data.pends, memo.data.parcs);
    require(memo.data.meshPolyZ != nullptr, "the mesh has no heights");
    for (Int32 i = 1; i <= element.mesh.poly.nCoords; ++i)
        out.heights.push_back((*memo.data.meshPolyZ)[i]);

    // Unlike the polygon, the level lines are counted from 0: each end is one past the last
    // point of its line.
    if (element.mesh.levelLines.nSubLines > 0 && memo.data.meshLevelCoords != nullptr &&
        memo.data.meshLevelEnds != nullptr) {
        const Int32 points = static_cast<Int32>(
            BMGetHandleSize(reinterpret_cast<GSHandle>(memo.data.meshLevelCoords)) / sizeof(API_MeshLevelCoord));
        const Int32 lines = static_cast<Int32>(
            BMGetHandleSize(reinterpret_cast<GSHandle>(memo.data.meshLevelEnds)) / sizeof(Int32));
        Int32 next = 0;
        for (Int32 i = 0; i < lines && i < element.mesh.levelLines.nSubLines; ++i) {
            const Int32 end = (*memo.data.meshLevelEnds)[i];
            require(end >= next && end <= points, "unexpected level lines of the mesh");
            for (; next < end; ++next) {
                const API_Coord3D &point = (*memo.data.meshLevelCoords)[next].c;
                out.lines.push_back(point.x);
                out.lines.push_back(point.y);
                out.lines.push_back(point.z);
            }
            out.line_ends.push_back(end);
        }
    }
    return out;
}

void arc_element_set_mesh(const ArcGuid &guid, const OutlineData &outline, rust::Slice<const double> heights,
                          rust::Slice<const double> lines, rust::Slice<const std::int32_t> line_ends) {
    API_Element element = getAs(guid, API_MeshID, "the element is not a mesh");
    require(heights.size() == outline.coords.size() / 2, "a mesh needs a height for every corner");
    // Archicad ignores an empty list of level lines instead of removing them.
    require(!line_ends.empty() || element.mesh.levelLines.nSubLines == 0,
            "the level lines of a mesh cannot all be removed");

    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon | APIMemoMask_MeshPolyZ));
    reshape(memo.data, outline.coords, outline.ends, outline.arcs);
    writePolygon(outline.coords, outline.ends, outline.arcs, element.mesh.poly, memo.data.coords, memo.data.pends,
                 memo.data.parcs);
    replace(memo.data.meshPolyZ, allocate<double>(heights.size() + 1));
    for (std::size_t i = 0; i < heights.size(); ++i)
        (*memo.data.meshPolyZ)[i + 1] = heights[i];
    arc::check(ACAPI_Element_ChangeMemo(element.header.guid, APIMemoMask_Polygon | APIMemoMask_MeshPolyZ,
                                        &memo.data));
    if (line_ends.empty())
        return;

    element = get(guid);
    Memo levels;
    const std::size_t points = lines.size() / 3;
    levels.data.meshLevelCoords = allocate<API_MeshLevelCoord>(points);
    for (std::size_t i = 0; i < points; ++i)
        (*levels.data.meshLevelCoords)[i].c = {lines[3 * i], lines[3 * i + 1], lines[3 * i + 2]};
    levels.data.meshLevelEnds = allocate<Int32>(line_ends.size());
    for (std::size_t i = 0; i < line_ends.size(); ++i)
        (*levels.data.meshLevelEnds)[i] = line_ends[i];
    element.mesh.levelLines.nCoords = static_cast<Int32>(points);
    element.mesh.levelLines.nSubLines = static_cast<Int32>(line_ends.size());
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    ACAPI_ELEMENT_MASK_SET(mask, API_MeshType, levelLines);
    change(element, mask, &levels.data, APIMemoMask_MeshLevel);
}

ShellData arc_element_shell(const ArcGuid &guid) {
    API_Element element = getAs(guid, API_ShellID, "the element is not a shell");
    const std::vector<API_Polygon *> profiles = profilesOf(element.shell);
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));

    ShellData out = {};
    out.revolved = element.shell.shellClass == API_RevolvedShellID;
    out.has_contour = element.shell.hasContour;
    for (std::size_t i = 0; i < profiles.size(); ++i) {
        const API_ShellShapeData &shape = memo.data.shellShapes[i];
        OutlineData profile = readPolygon(*profiles[i], shape.coords, shape.pends, shape.parcs);
        profile.open = true;
        // The point that only closes the profile is not one of the caller's.
        if (closedByArchicad(*profiles[i], shape)) {
            profile.coords.truncate(profile.coords.size() - 2);
            profile.ends[0] -= 1;
        }
        out.profiles.push_back(std::move(profile));
    }
    const std::size_t contours = contoursOf(element.shell, memo.data);
    for (std::size_t i = 0; i < contours; ++i) {
        const API_ShellContourData &contour = memo.data.shellContours[i];
        out.contours.push_back(readPolygon(contour.poly, contour.coords, contour.pends, contour.parcs));
    }
    return out;
}

void arc_element_set_shell(const ArcGuid &guid, rust::Slice<const OutlineData> profiles,
                           rust::Slice<const OutlineData> contours) {
    API_Element element = getAs(guid, API_ShellID, "the element is not a shell");
    const std::vector<API_Polygon *> polygons = profilesOf(element.shell);
    // The shell's own memo is edited, so that planes and heights of the contours survive.
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));
    require(profiles.size() == polygons.size() && contours.size() == contoursOf(element.shell, memo.data),
            "a shell keeps its number of profiles and contours");

    for (std::size_t i = 0; i < polygons.size(); ++i)
        setProfile(profiles[i], *polygons[i], memo.data.shellShapes[i]);
    for (std::size_t i = 0; i < contours.size(); ++i)
        setContour(contours[i], memo.data.shellContours[i]);

    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    if (!contours.empty()) {
        ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, hasContour);
        ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, numHoles);
    }
    switch (element.shell.shellClass) {
    case API_ExtrudedShellID: ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, u.extrudedShell.shellShape); break;
    case API_RevolvedShellID: ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, u.revolvedShell.shellShape); break;
    default:
        ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, u.ruledShell.shellShape1);
        ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, u.ruledShell.shellShape2);
        break;
    }
    change(element, mask, &memo.data, APIMemoMask_Polygon | APIMemoMask_EdgeTrims);
}

namespace {
// Writes the contours of a shell back with their new number.
void changeContours(API_Element &element, API_ElementMemo &memo) {
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, hasContour);
    ACAPI_ELEMENT_MASK_SET(mask, API_ShellType, numHoles);
    change(element, mask, &memo, APIMemoMask_Polygon | APIMemoMask_EdgeTrims);
}
} // namespace

void arc_element_add_shell_hole(const ArcGuid &guid, const OutlineData &hole) {
    API_Element element = getAs(guid, API_ShellID, "the element is not a shell");
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));
    const std::size_t count = contoursOf(element.shell, memo.data);

    API_ShellContourData &added = insertContour(memo.data, count, count);
    newContour(hole, added);
    // The body cut out reaches 1 km below and above the origin of the shell.
    added.plane = levelPlane(element.shell.basePlane, -1000.0);
    added.height = 2000.0;
    element.shell.numHoles++;
    changeContours(element, memo.data);
}

void arc_element_remove_shell_hole(const ArcGuid &guid, std::size_t index) {
    API_Element element = getAs(guid, API_ShellID, "the element is not a shell");
    require(index < static_cast<std::size_t>(element.shell.numHoles), "the shell has no hole with this index");
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));
    const std::size_t count = contoursOf(element.shell, memo.data);

    eraseContour(memo.data, count, index + (element.shell.hasContour ? 1 : 0));
    element.shell.numHoles--;
    changeContours(element, memo.data);
}

void arc_element_set_shell_contour(const ArcGuid &guid, const OutlineData &contour) {
    API_Element element = getAs(guid, API_ShellID, "the element is not a shell");
    Memo memo;
    arc::check(ACAPI_Element_GetMemo(element.header.guid, &memo.data, APIMemoMask_Polygon));
    std::size_t count = contoursOf(element.shell, memo.data);

    // The clipping contour is the first record.
    if (element.shell.hasContour)
        eraseContour(memo.data, count--, 0);
    element.shell.hasContour = true;
    API_ShellContourData &added = insertContour(memo.data, count, 0);
    newContour(contour, added);
    added.plane = levelPlane(element.shell.basePlane, 0.0);
    changeContours(element, memo.data);
}

rust::Vec<HeaderData> arc_element_headers(rust::Slice<const ArcGuid> guids, bool all) {
    GS::Array<API_Guid> list;
    if (all) {
#if defined(ServerMainVers_2600)
        const API_ElemType any(API_ZombieElemID);
#else
        const API_ElemTypeID any = API_ZombieElemID;
#endif
        arc::check(ACAPI_Element_GetElemList(any, &list));
    } else {
        for (const ArcGuid &guid : guids)
            list.Push(arc::toApi(guid));
    }

    rust::Vec<HeaderData> out;
    out.reserve(list.GetSize());
    for (const API_Guid &guid : list) {
        API_Elem_Head head = {};
        head.guid = guid;
        arc::check(ACAPI_Element_GetHeader(&head));

        HeaderData data = {};
        data.guid = arc::fromApi(guid);
        data.type_id = static_cast<std::int32_t>(typeOf(head));
        data.story = head.floorInd;
#if defined(ServerMainVers_2700)
        data.layer = head.layer.ToInt32_Deprecated();
#else
        data.layer = head.layer;
#endif
        data.modi_stamp = head.modiStamp;

        // Not every type has an Element ID or a box; those are left empty.
        GS::UniString id;
        API_Box3D box = {};
#if defined(ServerMainVers_2700)
        if (ACAPI_Element_GetElementInfoString(&head.guid, &id) == NoError)
            data.id = arc::str(id);
        data.has_bounds = ACAPI_Element_CalcBounds(&head, &box) == NoError;
#else
        if (ACAPI_Database(APIDb_GetElementInfoStringID, &head.guid, &id) == NoError)
            data.id = arc::str(id);
        data.has_bounds = ACAPI_Database(APIDb_CalcBoundsID, &head, &box) == NoError;
#endif
        data.x_min = box.xMin;
        data.y_min = box.yMin;
        data.z_min = box.zMin;
        data.x_max = box.xMax;
        data.y_max = box.yMax;
        data.z_max = box.zMax;
        out.push_back(std::move(data));
    }
    return out;
}

rust::Vec<CollisionData> arc_element_collisions(rust::Slice<const ArcGuid> first, rust::Slice<const ArcGuid> second,
                                                double volumeTolerance, bool checkSurfaces, double surfaceTolerance) {
    // Every element has to exist: Archicad is not asked about ones that do not.
    const auto existing = [](rust::Slice<const ArcGuid> guids) {
        GS::Array<API_Guid> list;
        for (const ArcGuid &guid : guids) {
            API_Elem_Head head = {};
            head.guid = arc::toApi(guid);
            arc::check(ACAPI_Element_GetHeader(&head));
            list.Push(head.guid);
        }
        return list;
    };
    const GS::Array<API_Guid> group1 = existing(first);
    const GS::Array<API_Guid> group2 = existing(second);

    API_CollisionDetectionSettings settings = {};
    settings.volumeTolerance = volumeTolerance;
    settings.performSurfaceCheck = checkSurfaces;
    settings.surfaceTolerance = surfaceTolerance;
    GS::Array<GS::Pair<API_CollisionElem, API_CollisionElem>> found;
    arc::check(ACAPI_Element_GetCollisions(group1, group2, found, settings));

    rust::Vec<CollisionData> out;
    for (const auto &pair : found) {
        if (pair.first.collidedElemGuid == pair.second.collidedElemGuid)
            continue;
        CollisionData data = {};
        data.first = arc::fromApi(pair.first.collidedElemGuid);
        data.second = arc::fromApi(pair.second.collidedElemGuid);
        data.body = pair.first.hasBodyCollision || pair.second.hasBodyCollision;
#if defined(ServerMainVers_3000)
        data.clearance = pair.first.hasClearanceCollision || pair.second.hasClearanceCollision;
#else
        // Misspelled by the DevKits up to Archicad 29.
        data.clearance = pair.first.hasClearenceCollision || pair.second.hasClearenceCollision;
#endif
        out.push_back(data);
    }
    return out;
}

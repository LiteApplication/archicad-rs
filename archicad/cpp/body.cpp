#include "cpp/body.h"
#include "archicad/src/body/bridge.rs.h"

#include <cmath>
#include <cstdlib>

namespace {
// Frees the body and material table that end up in the memo.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

// The story a new Morph goes on and its height above the project zero.
struct Story {
    short index = 0;
    double elevation = 0.0;
};

// The story with the given index, or the current one when it is NaN.
Story findStory(double requested) {
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    Story out;
    out.index = std::isnan(requested) ? info.actStory : static_cast<short>(requested);
    bool found = false;
    if (info.data != nullptr) {
        for (short i = 0; i <= info.lastStory - info.firstStory; ++i) {
            const API_StoryType &story = (*info.data)[i];
            if (story.index == out.index) {
                out.elevation = story.level;
                found = true;
                break;
            }
        }
        BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    }
    if (!found)
        throw std::runtime_error("there is no story with that index");
    return out;
}

// 0 keeps the surface of the element.
API_OverriddenAttribute surface(std::int32_t index) {
    API_OverriddenAttribute out = {};
    if (index != 0) {
#if defined(ServerMainVers_2700)
        out = ACAPI_CreateAttributeIndex(index);
#else
        out.overridden = true;
        out.attributeIndex = static_cast<API_AttributeIndex>(index);
#endif
    }
    return out;
}
} // namespace

ArcBody::ArcBody() {
    arc::check(ACAPI_Body_Create(nullptr, nullptr, &data));
}

ArcBody::~ArcBody() {
    if (data != nullptr)
        ACAPI_Body_Dispose(&data);
}

std::uint32_t ArcBody::add_vertex(double x, double y, double z) {
    API_Coord3D coord = {};
    coord.x = x;
    coord.y = y;
    coord.z = z;
    UInt32 index = 0;
    arc::check(ACAPI_Body_AddVertex(data, coord, index));
    return index;
}

std::int32_t ArcBody::add_edge(std::uint32_t from, std::uint32_t to) {
    Int32 index = 0;
    arc::check(ACAPI_Body_AddEdge(data, from, to, index));
    edgeIds.insert(std::abs(index));
    return index;
}

std::int32_t ArcBody::add_normal(double x, double y, double z) {
    API_Vector3D normal = {};
    normal.x = x;
    normal.y = y;
    normal.z = z;
    Int32 index = 0;
    arc::check(ACAPI_Body_AddPolyNormal(data, normal, index));
    normalIds.insert(std::abs(index));
    return index;
}

void ArcBody::add_polygon(rust::Slice<const std::int32_t> edges, std::int32_t normal, std::int32_t material) {
    GS::Array<Int32> list;
    for (const std::int32_t edge : edges) {
        // 0 starts a hole.
        if (edge != 0 && edgeIds.count(std::abs(edge)) == 0)
            throw std::runtime_error("the polygon uses an edge of another body");
        list.Push(edge);
    }
    if (normal != 0 && normalIds.count(std::abs(normal)) == 0)
        throw std::runtime_error("the polygon uses a normal of another body");
    UInt32 index = 0;
    arc::check(ACAPI_Body_AddPolygon(data, list, normal, surface(material), index));
}

ArcGuid ArcBody::create_morph(double x, double y, double z, double story, std::int32_t edges) {
    API_Element element = {};
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(API_MorphID);
#else
    element.header.typeID = API_MorphID;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, nullptr));
    const Story home = findStory(story);

    // A 3x4 matrix, row by row: no rotation, moved to the given point.
    double *tmx = element.morph.tranmat.tmx;
    for (int i = 0; i < 12; ++i)
        tmx[i] = 0.0;
    tmx[0] = tmx[5] = tmx[10] = 1.0;
    tmx[3] = x;
    tmx[7] = y;
    // The matrix places the body in the project, measured from its zero, and Archicad
    // derives the level above the story from it: the two do not add up.
    tmx[11] = home.elevation + z;
    element.morph.level = z;
    // 0 keeps the setting of the Morph tool.
    if (edges == 1)
        element.morph.edgeType = APIMorphEdgeType_SoftHiddenEdge;
    else if (edges == 2)
        element.morph.edgeType = APIMorphEdgeType_HardHiddenEdge;
    else if (edges == 3)
        element.morph.edgeType = APIMorphEdgeType_HardVisibleEdge;
    element.header.floorInd = home.index;

    Memo memo;
    arc::check(ACAPI_Body_Finish(data, &memo.data.morphBody, &memo.data.morphMaterialMapTable));
    arc::check(ACAPI_Element_Create(&element, &memo.data));
    return arc::fromApi(element.header.guid);
}

std::unique_ptr<ArcBody> arc_body_new() {
    return std::make_unique<ArcBody>();
}

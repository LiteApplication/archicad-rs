#include "cpp/project.h"
#include "archicad/src/project/bridge.rs.h"

#include <algorithm>

namespace {
// Owns the story array Archicad allocates.
struct Stories {
    API_StoryInfo info = {};
    Stories() {
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
        arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    }
    ~Stories() { BMKillHandle(reinterpret_cast<GSHandle *>(&info.data)); }
    Stories(const Stories &) = delete;
    Stories &operator=(const Stories &) = delete;
};

API_AttributeIndex toIndex(std::int32_t index) {
#if defined(ServerMainVers_2700)
    return ACAPI_CreateAttributeIndex(index);
#else
    return index;
#endif
}

std::int32_t fromIndex(const API_AttributeIndex &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return index;
#endif
}

// Reads one layer; the name is fetched as a UniString so that nothing is lost.
GSErrCode readLayer(const API_AttributeIndex &index, ArcLayer &out) {
    GS::UniString name;
    API_Attribute attribute = {};
    attribute.header.typeID = API_LayerID;
    attribute.header.index = index;
    attribute.header.uniStringNamePtr = &name;
    const GSErrCode err = ACAPI_Attribute_Get(&attribute);
    if (err != NoError)
        return err;
    out.index = fromIndex(attribute.header.index);
    out.name = arc::str(name);
    out.hidden = (attribute.header.flags & APILay_Hidden) != 0;
    out.locked = (attribute.header.flags & APILay_Locked) != 0;
    return NoError;
}

API_Elem_Head header(const API_Guid &guid) {
    API_Elem_Head head = {};
    head.guid = guid;
    arc::check(ACAPI_Element_GetHeader(&head));
    return head;
}
} // namespace

rust::Vec<ArcStory> arc_stories() {
    const Stories stories;
    rust::Vec<ArcStory> out;
    if (stories.info.data == nullptr)
        return out;
    // The array may end with a virtual story above the top one, which is left out.
    const std::int32_t size = static_cast<std::int32_t>(
        BMGetHandleSize(reinterpret_cast<GSHandle>(stories.info.data)) / sizeof(API_StoryType));
    const std::int32_t count = std::min<std::int32_t>(size, stories.info.lastStory - stories.info.firstStory + 1);
    for (std::int32_t i = 0; i < count; ++i) {
        const API_StoryType &story = (*stories.info.data)[i];
        if (story.index > stories.info.lastStory)
            break;
        ArcStory item;
        item.index = story.index;
        item.name = arc::str(GS::UniString(story.uName));
        item.level = story.level;
        out.push_back(std::move(item));
    }
    return out;
}

std::int16_t arc_current_story() {
    return Stories().info.actStory;
}

rust::Vec<ArcLayer> arc_layers() {
    rust::Vec<ArcLayer> out;
#if defined(ServerMainVers_2700)
    GS::Array<API_Attribute> attributes;
    arc::check(ACAPI_Attribute_GetAttributesByType(API_LayerID, attributes));
    for (const API_Attribute &attribute : attributes) {
        ArcLayer layer;
        arc::check(readLayer(attribute.header.index, layer));
        out.push_back(std::move(layer));
    }
#else
    // Before Archicad 27 this is the highest index, and deleted ones leave holes.
    API_AttributeIndex last = 0;
    arc::check(ACAPI_Attribute_GetNum(API_LayerID, &last));
    for (API_AttributeIndex i = 1; i <= last; ++i) {
        ArcLayer layer;
        const GSErrCode err = readLayer(i, layer);
        if (err == APIERR_DELETED)
            continue;
        arc::check(err);
        out.push_back(std::move(layer));
    }
#endif
    return out;
}

ArcLayer arc_ensure_layer(rust::Str name) {
    GS::UniString uniName = arc::uni(name);
    API_Attribute attribute = {};
    attribute.header.typeID = API_LayerID;
    attribute.header.uniStringNamePtr = &uniName;
    if (ACAPI_Attribute_Search(&attribute.header) != NoError) {
        attribute = {};
        attribute.header.typeID = API_LayerID;
        attribute.header.uniStringNamePtr = &uniName;
        attribute.layer.conClassId = 1; // the intersection group of ordinary layers
        arc::check(ACAPI_Attribute_Create(&attribute, nullptr));
    }
    ArcLayer layer;
    arc::check(readLayer(attribute.header.index, layer));
    return layer;
}

void arc_move_to_layer(rust::Slice<const ArcGuid> guids, std::int32_t layer) {
    const API_AttributeIndex target = toIndex(layer);
    API_Element mask;
    ACAPI_ELEMENT_MASK_CLEAR(mask);
    ACAPI_ELEMENT_MASK_SET(mask, API_Elem_Head, layer);

    // One call each: Archicad only changes elements of the same type as the parameters.
    for (const ArcGuid &guid : guids) {
        API_Element parameters = {};
        parameters.header = header(arc::toApi(guid));
        if (parameters.header.layer == target)
            continue; // already there, possibly moved along with its group
        parameters.header.layer = target;
        GS::Array<API_Guid> one;
        one.Push(arc::toApi(guid));
        arc::check(ACAPI_Element_ChangeParameters(one, &parameters, nullptr, &mask));
    }

    // Archicad skips what it may not edit without saying so.
    std::size_t left = 0;
    for (const ArcGuid &guid : guids)
        if (header(arc::toApi(guid)).layer != target)
            ++left;
    if (left != 0)
        throw std::runtime_error(std::to_string(left) +
                                 " element(s) cannot be moved: locked, or without a layer of their own");
}

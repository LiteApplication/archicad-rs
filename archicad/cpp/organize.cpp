#include "cpp/organize.h"
#include "archicad/src/organize/bridge.rs.h"

#include "Location.hpp"

#include <algorithm>
#include <cmath>

// Archicad 27 renamed most functions; 25 and 26 go through the older dispatchers.
#if defined(ServerMainVers_2700)
#define ARC_MARKUP(name) ACAPI_Markup_##name
#define ARC_TEAMWORK(name) ACAPI_Teamwork_##name
#else
#define ARC_MARKUP(name) ACAPI_MarkUp_##name
#define ARC_TEAMWORK(name) ACAPI_TeamworkControl_##name
#endif

namespace {
GS::Array<API_Guid> guidList(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> out;
    for (const ArcGuid &guid : guids)
        out.Push(arc::toApi(guid));
    return out;
}

rust::Vec<ArcGuid> guidVec(const GS::Array<API_Guid> &guids) {
    rust::Vec<ArcGuid> out;
    for (const API_Guid &guid : guids)
        out.push_back(arc::fromApi(guid));
    return out;
}

API_Elem_Head headOf(const API_Guid &guid) {
    API_Elem_Head head = {};
    head.guid = guid;
    arc::check(ACAPI_Element_GetHeader(&head));
    return head;
}

// Stories

void changeStory(API_StoryCmdType &command) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_ChangeStorySettings(&command));
#else
    arc::check(ACAPI_Environment(APIEnv_ChangeStorySettingsID, &command));
#endif
}

API_StoryCmdType storyCommand(API_StoryCmdID action, std::int16_t index) {
    API_StoryCmdType command = {};
    command.action = action;
    command.index = index;
    return command;
}

void setStoryName(API_StoryCmdType &command, rust::Str name) {
    GS::ucsncpy(command.uName, arc::uni(name).ToUStr().Get(), API_UniLongNameLen - 1);
}

// The stories from the lowest up, possibly followed by a virtual one at the level where the
// top story ends.
struct StoryList {
    std::vector<API_StoryType> records;
    std::size_t count = 0; // without the virtual one

    // The position of the story with this floor id, which unlike its index never changes; or
    // `count`.
    std::size_t find(short floorId) const {
        std::size_t i = 0;
        while (i < count && records[i].floorId != floorId)
            ++i;
        return i;
    }

    // NaN where nothing above the story tells.
    double height(std::size_t i) const {
        return i + 1 < records.size() ? records[i + 1].level - records[i].level : std::nan("");
    }
};

StoryList storyList() {
    API_StoryInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_GetStorySettings(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetStorySettingsID, &info));
#endif
    StoryList list;
    if (info.data != nullptr) {
        const std::size_t size = BMGetHandleSize(reinterpret_cast<GSHandle>(info.data)) / sizeof(API_StoryType);
        list.records.assign(*info.data, *info.data + size);
        list.count = (std::min)(size, static_cast<std::size_t>(info.lastStory - info.firstStory + 1));
    }
    BMKillHandle(reinterpret_cast<GSHandle *>(&info.data));
    return list;
}

// Sets the height of the story with this floor id, unless it has it already.
void keepHeight(short floorId, double height) {
    const StoryList list = storyList();
    const std::size_t at = list.find(floorId);
    if (at == list.count || std::abs(list.height(at) - height) < 1e-6)
        return;
    API_StoryCmdType command = storyCommand(APIStory_SetHeight, list.records[at].index);
    command.height = height;
    changeStory(command);
}

// Attributes

std::int32_t indexNumber(const API_AttributeIndex &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return index;
#endif
}

API_AttributeIndex attributeIndex(std::int32_t index) {
#if defined(ServerMainVers_2700)
    return ACAPI_CreateAttributeIndex(index);
#else
    return index;
#endif
}

// The name goes through a UniString so that nothing of it is lost.
API_Attribute readAttribute(API_AttrTypeID type, const API_AttributeIndex &index, GS::UniString &name) {
    API_Attribute attribute = {};
    attribute.header.typeID = type;
    attribute.header.index = index;
    attribute.header.uniStringNamePtr = &name;
    arc::check(ACAPI_Attribute_Get(&attribute));
    return attribute;
}

std::vector<API_AttributeIndex> attributesOf(API_AttrTypeID type) {
    std::vector<API_AttributeIndex> out;
#if defined(ServerMainVers_2700)
    GS::Array<API_Attribute> attributes;
    arc::check(ACAPI_Attribute_GetAttributesByType(type, attributes));
    for (const API_Attribute &attribute : attributes)
        out.push_back(attribute.header.index);
#else
    // The highest index; deleted attributes leave holes.
    API_AttributeIndex last = 0;
    arc::check(ACAPI_Attribute_GetNum(type, &last));
    for (API_AttributeIndex i = 1; i <= last; ++i) {
        API_Attribute attribute = {};
        attribute.header.typeID = type;
        attribute.header.index = i;
        const GSErrCode err = ACAPI_Attribute_Get(&attribute);
        if (err == APIERR_DELETED)
            continue;
        arc::check(err);
        out.push_back(i);
    }
#endif
    return out;
}

constexpr short LayerStateMask = APILay_Hidden | APILay_Locked | APILay_ForceToWire;

// Grouping and display order

void tool(const GS::Array<API_Guid> &guids, API_ToolCmdID command) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Grouping_Tool(guids, command, nullptr));
#else
    arc::check(ACAPI_Element_Tool(guids, command, nullptr));
#endif
}

// Hotlinks

#if !defined(ServerMainVers_2700)
void hotlinkCall(API_DatabaseID code, const ArcGuid &guid) {
    API_Guid node = arc::toApi(guid);
    arc::check(ACAPI_Database(code, &node));
}
#endif
} // namespace

void arc_go_to_story(std::int16_t index) {
    API_StoryCmdType command = storyCommand(APIStory_GoTo, index);
    changeStory(command);
}

void arc_insert_story(std::int16_t index, bool above, rust::Str name, double height) {
    API_StoryCmdType command = storyCommand(above ? APIStory_InsAbove : APIStory_InsBelow, index);
    command.height = height;
    setStoryName(command, name);

    // Archicad can give the height asked for to the story inserted above, not to the new one.
    // So both are set afterwards.
    const StoryList before = storyList();
    short reference = 0;
    double referenceHeight = std::nan("");
    for (std::size_t i = 0; above && i < before.count; ++i) {
        if (before.records[i].index == index) {
            reference = before.records[i].floorId;
            referenceHeight = before.height(i);
        }
    }
    changeStory(command);

    const StoryList after = storyList();
    for (std::size_t i = 0; i < after.count; ++i) {
        const short floorId = after.records[i].floorId;
        if (before.find(floorId) == before.count) {
            keepHeight(floorId, height);
            break;
        }
    }
    if (!std::isnan(referenceHeight))
        keepHeight(reference, referenceHeight);
}

void arc_rename_story(std::int16_t index, rust::Str name) {
    API_StoryCmdType command = storyCommand(APIStory_Rename, index);
    setStoryName(command, name);
    changeStory(command);
}

void arc_set_story_height(std::int16_t index, double height) {
    API_StoryCmdType command = storyCommand(APIStory_SetHeight, index);
    command.height = height;
    changeStory(command);
}

void arc_set_story_elevation(std::int16_t index, double level) {
    API_StoryCmdType command = storyCommand(APIStory_SetElevation, index);
    command.elevation = level;
    changeStory(command);
}

void arc_delete_story(std::int16_t index) {
    API_StoryCmdType command = storyCommand(APIStory_Delete, index);
    changeStory(command);
}

void arc_set_layer_flag(std::int32_t layer, bool locked, bool on) {
    GS::UniString name;
    API_Attribute attribute = readAttribute(API_LayerID, attributeIndex(layer), name);
    const short flag = locked ? APILay_Locked : APILay_Hidden;
    if (on)
        attribute.header.flags |= flag;
    else
        attribute.header.flags &= ~flag;
    arc::check(ACAPI_Attribute_Modify(&attribute, nullptr));
}

rust::Vec<ArcCombination> arc_layer_combinations() {
    rust::Vec<ArcCombination> out;
    for (const API_AttributeIndex &index : attributesOf(API_LayerCombID)) {
        GS::UniString name;
        readAttribute(API_LayerCombID, index, name);
        ArcCombination item;
        item.index = indexNumber(index);
        item.name = arc::str(name);
        out.push_back(std::move(item));
    }
    return out;
}

void arc_apply_layer_combination(std::int32_t index) {
    API_AttributeDef defs = {};
    arc::check(ACAPI_Attribute_GetDef(API_LayerCombID, attributeIndex(index), &defs));
    std::vector<std::pair<API_AttributeIndex, API_LayerStat>> states;
    if (defs.layer_statItems != nullptr) {
#if defined(ServerMainVers_2700)
        for (const API_AttributeIndex &layer : attributesOf(API_LayerID))
            if (defs.layer_statItems->ContainsKey(layer))
                states.emplace_back(layer, defs.layer_statItems->Get(layer));
#else
        const std::size_t count =
            BMGetHandleSize(reinterpret_cast<GSHandle>(defs.layer_statItems)) / sizeof(API_LayerStat);
        for (std::size_t i = 0; i < count; ++i) {
            const API_LayerStat &state = (*defs.layer_statItems)[i];
            states.emplace_back(state.lInd, state);
        }
#endif
    }
    ACAPI_DisposeAttrDefsHdls(&defs);

    for (const auto &entry : states) {
        GS::UniString name;
        API_Attribute layer = {};
        layer.header.typeID = API_LayerID;
        layer.header.index = entry.first;
        layer.header.uniStringNamePtr = &name;
        if (ACAPI_Attribute_Get(&layer) != NoError)
            continue; // the combination can name layers that were deleted since
        const short flags =
            static_cast<short>((layer.header.flags & ~LayerStateMask) | (entry.second.lFlags & LayerStateMask));
        if (flags == layer.header.flags && layer.layer.conClassId == entry.second.conClassId)
            continue;
        layer.header.flags = flags;
        layer.layer.conClassId = entry.second.conClassId;
        arc::check(ACAPI_Attribute_Modify(&layer, nullptr));
    }
}

ArcCombination arc_save_layer_combination(rust::Str name) {
    const std::vector<API_AttributeIndex> layers = attributesOf(API_LayerID);
    API_AttributeDef defs = {};
#if defined(ServerMainVers_2700)
    defs.layer_statItems = new GS::HashTable<API_AttributeIndex, API_LayerStat>();
#else
    defs.layer_statItems = reinterpret_cast<API_LayerStat **>(
        BMAllocateHandle(static_cast<GSSize>(layers.size() * sizeof(API_LayerStat)), ALLOCATE_CLEAR, 0));
    if (defs.layer_statItems == nullptr)
        throw std::runtime_error("out of memory");
#endif
    for (std::size_t i = 0; i < layers.size(); ++i) {
        GS::UniString layerName;
        const API_Attribute layer = readAttribute(API_LayerID, layers[i], layerName);
        API_LayerStat state = {};
        state.lFlags = static_cast<short>(layer.header.flags & LayerStateMask);
        state.conClassId = layer.layer.conClassId;
#if defined(ServerMainVers_2700)
        defs.layer_statItems->Add(layers[i], state);
#else
        state.lInd = layers[i];
        (*defs.layer_statItems)[i] = state;
#endif
    }

    GS::UniString uniName = arc::uni(name);
    API_Attribute attribute = {};
    attribute.header.typeID = API_LayerCombID;
    attribute.header.uniStringNamePtr = &uniName;
    const bool exists = ACAPI_Attribute_Search(&attribute.header) == NoError;
    attribute.header.uniStringNamePtr = &uniName;
    attribute.layerComb.lNumb = static_cast<Int32>(layers.size());
    const GSErrCode err =
        exists ? ACAPI_Attribute_Modify(&attribute, &defs) : ACAPI_Attribute_Create(&attribute, &defs);
    ACAPI_DisposeAttrDefsHdls(&defs);
    arc::check(err);

    ArcCombination out;
    out.index = indexNumber(attribute.header.index);
    out.name = arc::str(uniName);
    return out;
}

void arc_ungroup(rust::Slice<const ArcGuid> guids) {
    tool(guidList(guids), APITool_Ungroup);
}

rust::Vec<ArcGuid> arc_group_members(const ArcGuid &guid) {
    const API_Guid element = arc::toApi(guid);
    if (headOf(element).groupGuid == APINULLGuid)
        return {};
    API_Guid root = APINULLGuid;
    GS::Array<API_Guid> members;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Grouping_GetRootGroup(element, &root));
    arc::check(ACAPI_Grouping_GetAllGroupedElems(root, &members));
#else
    arc::check(ACAPI_ElementGroup_GetRootGroup(element, &root));
    arc::check(ACAPI_ElementGroup_GetAllGroupedElems(root, &members));
#endif
    return guidVec(members);
}

bool arc_groups_suspended() {
    bool on = false;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_IsSuspendGroupOn(&on));
#else
    arc::check(ACAPI_Environment(APIEnv_IsSuspendGroupOnID, &on));
#endif
    return on;
}

void arc_suspend_groups(bool on) {
    // Archicad only offers a toggle.
    if (arc_groups_suspended() != on)
        tool(GS::Array<API_Guid>(), APITool_SuspendGroups);
}

void arc_set_locked(rust::Slice<const ArcGuid> guids, bool locked) {
    tool(guidList(guids), locked ? APITool_Lock : APITool_Unlock);
}

bool arc_is_locked(const ArcGuid &guid) {
    return headOf(arc::toApi(guid)).lockId != 0;
}

void arc_arrange(rust::Slice<const ArcGuid> guids, std::int32_t order) {
    static const API_ToolCmdID commands[] = {APITool_BringToFront, APITool_BringForward, APITool_SendBackward,
                                             APITool_SendToBack, APITool_ResetOrder};
    if (order < 0 || order > 4)
        throw std::runtime_error("unknown display order");
    tool(guidList(guids), commands[order]);
}

std::int32_t arc_renovation_status(const ArcGuid &guid) {
    return static_cast<std::int32_t>(headOf(arc::toApi(guid)).renovationStatus);
}

void arc_set_renovation_status(rust::Slice<const ArcGuid> guids, std::int32_t status) {
    const API_RenovationStatusType target = static_cast<API_RenovationStatusType>(status);
    std::size_t left = 0;
    for (const ArcGuid &guid : guids) {
        API_Element element = {};
        element.header.guid = arc::toApi(guid);
        arc::check(ACAPI_Element_Get(&element));
        if (element.header.renovationStatus == target)
            continue;
        API_Element mask;
        ACAPI_ELEMENT_MASK_CLEAR(mask);
        ACAPI_ELEMENT_MASK_SET(mask, API_Elem_Head, renovationStatus);
        element.header.renovationStatus = target;
        arc::check(ACAPI_Element_Change(&element, &mask, nullptr, 0, true));
        if (headOf(arc::toApi(guid)).renovationStatus != target)
            ++left;
    }
    if (left != 0)
        throw std::runtime_error(std::to_string(left) + " element(s) kept their renovation status");
}

rust::Vec<ArcLibrary> arc_libraries() {
    GS::Array<API_LibraryInfo> libraries;
    Int32 embedded = 0;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_LibraryManagement_GetLibraries(&libraries, &embedded));
#else
    arc::check(ACAPI_Environment(APIEnv_GetLibrariesID, &libraries, &embedded));
#endif
    rust::Vec<ArcLibrary> out;
    for (const API_LibraryInfo &library : libraries) {
        ArcLibrary item;
        item.name = arc::str(library.name);
        item.path = arc::str(library.location.ToDisplayText());
        switch (library.libraryType) {
        case API_LocalLibrary: item.kind = 1; break;
        case API_UrlLibrary: item.kind = 2; break;
        case API_BuiltInLibrary: item.kind = 3; break;
        case API_EmbeddedLibrary: item.kind = 4; break;
        case API_ServerLibrary: item.kind = 5; break;
        default: item.kind = 0; break;
        }
        item.available = library.available;
        item.read_only = library.readOnly;
        out.push_back(std::move(item));
    }
    return out;
}

void arc_reload_libraries() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_ReloadLibraries());
#else
    arc::check(ACAPI_Automate(APIDo_ReloadLibrariesID));
#endif
}

rust::Vec<ArcLibraryPart> arc_library_parts() {
    Int32 count = 0;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_LibraryPart_GetNum(&count));
#else
    arc::check(ACAPI_LibPart_GetNum(&count));
#endif
    rust::Vec<ArcLibraryPart> out;
    arc::LibKinds known;
    for (Int32 i = 1; i <= count; ++i) {
        API_LibPart part = {};
        part.index = i;
#if defined(ServerMainVers_2700)
        const GSErrCode err = ACAPI_LibraryPart_Get(&part);
#else
        const GSErrCode err = ACAPI_LibPart_Get(&part);
#endif
        delete part.location;
        if (err != NoError && err != APIERR_MISSINGDEF)
            continue;
        ArcLibraryPart item;
        item.index = part.index;
        item.name = arc::str(GS::UniString(part.docu_UName));
        item.file = arc::str(GS::UniString(part.file_UName));
        item.kind = static_cast<std::int32_t>(arc::kindOf(part, known));
        item.id = arc::str(GS::UniString(part.ownUnID));
        item.parent_id = arc::str(GS::UniString(part.parentUnID));
        item.placeable = part.isPlaceable;
        item.missing = part.missingDef;
        out.push_back(std::move(item));
    }
    return out;
}

rust::Vec<ArcHotlink> arc_hotlinks() {
    GS::Array<API_Guid> nodes;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Hotlink_GetHotlinkNodes(nullptr, &nodes));
#else
    arc::check(ACAPI_Database(APIDb_GetHotlinkNodesID, nullptr, &nodes));
#endif
    rust::Vec<ArcHotlink> out;
    for (const API_Guid &guid : nodes) {
        // Its destructor frees what Archicad allocates in it.
        API_HotlinkNode node = {};
        node.guid = guid;
        GS::Array<API_Guid> instances;
        API_Guid key = guid;
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_Hotlink_GetHotlinkNode(&node));
        arc::check(ACAPI_Hotlink_GetHotlinkInstances(&key, &instances));
#else
        arc::check(ACAPI_Database(APIDb_GetHotlinkNodeID, &node));
        arc::check(ACAPI_Database(APIDb_GetHotlinkInstancesID, &key, &instances));
#endif
#if defined(ServerMainVers_2800)
        // The one member its destructor leaves alone.
        BMKillHandle(reinterpret_cast<GSHandle *>(&node.storyInfo));
#endif
        ArcHotlink item;
        item.guid = arc::fromApi(guid);
        item.name = arc::str(GS::UniString(node.name));
        if (node.sourceLocation != nullptr)
            item.source = arc::str(node.sourceLocation->ToDisplayText());
        item.xref = node.type == APIHotlink_XRef;
        item.instances = static_cast<std::int32_t>(instances.GetSize());
        out.push_back(std::move(item));
    }
    return out;
}

// Archicad crashes on an id that is no hotlink's.
static void requireHotlink(const ArcGuid &guid) {
    for (const ArcHotlink &hotlink : arc_hotlinks())
        if (arc::toApi(hotlink.guid) == arc::toApi(guid))
            return;
    throw std::runtime_error("there is no hotlink with this id");
}

void arc_update_hotlink(const ArcGuid &guid) {
    requireHotlink(guid);
#if defined(ServerMainVers_2700)
    const API_Guid node = arc::toApi(guid);
    arc::check(ACAPI_Hotlink_UpdateHotlinkCache(&node));
#else
    hotlinkCall(APIDb_UpdateHotlinkCacheID, guid);
#endif
}

void arc_break_hotlink(const ArcGuid &guid) {
    requireHotlink(guid);
#if defined(ServerMainVers_2700)
    const API_Guid node = arc::toApi(guid);
    arc::check(ACAPI_Hotlink_BreakHotlinkNode(&node));
#else
    hotlinkCall(APIDb_BreakHotlinkNodeID, guid);
#endif
}

void arc_delete_hotlink(const ArcGuid &guid) {
    requireHotlink(guid);
#if defined(ServerMainVers_2700)
    const API_Guid node = arc::toApi(guid);
    arc::check(ACAPI_Hotlink_DeleteHotlinkNode(&node));
#else
    hotlinkCall(APIDb_DeleteHotlinkNodeID, guid);
#endif
}

rust::Vec<ArcIssue> arc_issues() {
    GS::Array<API_MarkUpType> issues;
    arc::check(ARC_MARKUP(GetList)(APINULLGuid, &issues));
    rust::Vec<ArcIssue> out;
    for (const API_MarkUpType &issue : issues) {
        ArcIssue item;
        item.guid = arc::fromApi(issue.guid);
        item.name = arc::str(issue.name);
        item.tag = arc::str(issue.tagText);
        out.push_back(std::move(item));
    }
    return out;
}

ArcGuid arc_create_issue(rust::Str name) {
    API_MarkUpType issue(arc::uni(name));
    arc::check(ARC_MARKUP(Create)(issue));
    return arc::fromApi(issue.guid);
}

void arc_delete_issue(const ArcGuid &issue) {
    arc::check(ARC_MARKUP(Delete)(arc::toApi(issue)));
}

void arc_issue_attach(const ArcGuid &issue, rust::Slice<const ArcGuid> elements) {
#if defined(ServerMainVers_2600)
    arc::check(ARC_MARKUP(AttachElements)(arc::toApi(issue), guidList(elements), APIMarkUpComponent_Highlight));
#else
    arc::check(ARC_MARKUP(AttachElements)(arc::toApi(issue), guidList(elements), false));
#endif
}

void arc_issue_detach(const ArcGuid &issue, rust::Slice<const ArcGuid> elements) {
    arc::check(ARC_MARKUP(DetachElements)(arc::toApi(issue), guidList(elements)));
}

rust::Vec<ArcGuid> arc_issue_elements(const ArcGuid &issue) {
    const API_Guid guid = arc::toApi(issue);
    GS::Array<API_Guid> all;
#if defined(ServerMainVers_2600)
    for (const API_MarkUpComponentTypeID type :
         {APIMarkUpComponent_Creation, APIMarkUpComponent_Highlight, APIMarkUpComponent_Deletion,
          APIMarkUpComponent_Modification}) {
        GS::Array<API_Guid> some;
        arc::check(ARC_MARKUP(GetAttachedElements)(guid, type, some));
        for (const API_Guid &element : some)
            all.Push(element);
    }
#else
    GS::Array<API_Guid> corrected, highlighted;
    arc::check(ARC_MARKUP(GetAttachedElements)(guid, &corrected, &highlighted));
    for (const API_Guid &element : corrected)
        all.Push(element);
    for (const API_Guid &element : highlighted)
        all.Push(element);
#endif
    return guidVec(all);
}

void arc_issue_comment(const ArcGuid &issue, rust::Str author, rust::Str text) {
    API_MarkUpCommentType comment(arc::uni(author), arc::uni(text), APIComment_Info);
    arc::check(ARC_MARKUP(AddComment)(arc::toApi(issue), comment));
}

rust::Vec<ArcIssueComment> arc_issue_comments(const ArcGuid &issue) {
    GS::Array<API_MarkUpCommentType> comments;
    arc::check(ARC_MARKUP(GetComments)(arc::toApi(issue), &comments));
    rust::Vec<ArcIssueComment> out;
    for (const API_MarkUpCommentType &comment : comments) {
        ArcIssueComment item;
        item.author = arc::str(comment.author);
        item.text = arc::str(comment.text);
        out.push_back(std::move(item));
    }
    return out;
}

bool arc_teamwork_connected() {
    return ARC_TEAMWORK(HasConnection)();
}

rust::Vec<ArcConflict> arc_reserve(rust::Slice<const ArcGuid> guids) {
    const GS::Array<API_Guid> elements = guidList(guids);
    GS::HashTable<API_Guid, short> conflicts;
    arc::check(ARC_TEAMWORK(ReserveElements)(elements, &conflicts, false));
    rust::Vec<ArcConflict> out;
    for (const API_Guid &element : elements) {
        if (!conflicts.ContainsKey(element))
            continue;
        ArcConflict item;
        item.element = arc::fromApi(element);
        item.user = conflicts.Get(element);
        out.push_back(std::move(item));
    }
    return out;
}

void arc_release(rust::Slice<const ArcGuid> guids) {
    arc::check(ARC_TEAMWORK(ReleaseElements)(guidList(guids), false));
}

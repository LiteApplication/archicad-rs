#include "cpp/attributes.h"
#include "archicad/src/attributes/bridge.rs.h"

#include <algorithm>

namespace {
// The order of `AttributeType`; the DevKit's own numbering differs between versions.
API_AttrTypeID attributeType(std::int32_t kind) {
    static const API_AttrTypeID types[] = {
        API_LayerID,       API_LinetypeID,  API_FilltypeID, API_CompWallID,  API_MaterialID,
        API_LayerCombID,   API_ZoneCatID,   API_ProfileID,  API_PenTableID,  API_MEPSystemID,
        API_OperationProfileID,             API_BuildingMaterialID,
    };
    if (kind < 0 || static_cast<std::size_t>(kind) >= sizeof types / sizeof *types)
        throw std::runtime_error("unknown attribute type");
    return types[kind];
}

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

// Reads an attribute, which fails if there is none of this index. The name goes through a
// UniString so that nothing of it is lost.
API_Attr_Head readHead(API_AttrTypeID type, const API_AttributeIndex &index, GS::UniString &name) {
    API_Attribute attribute = {};
    attribute.header.typeID = type;
    attribute.header.index = index;
    attribute.header.uniStringNamePtr = &name;
    arc::check(ACAPI_Attribute_Get(&attribute));
    // Archicad allocates this one along with a surface.
    if (type == API_MaterialID)
        delete attribute.material.texture.fileLoc;
    API_Attr_Head head = attribute.header;
    head.uniStringNamePtr = nullptr;
    return head;
}

API_Attr_Head readHead(API_AttrTypeID type, std::int32_t index) {
    GS::UniString name;
    return readHead(type, attributeIndex(index), name);
}

#if defined(ServerMainVers_2600)
// Only the type and the path, which is how a folder is looked up.
API_AttributeFolder folderRef(std::int32_t kind, const rust::Vec<rust::String> &path) {
    API_AttributeFolder folder = {};
    folder.typeID = attributeType(kind);
    for (const rust::String &name : path)
        folder.path.Push(arc::uni(name));
    return folder;
}

API_AttributeFolder existingFolder(std::int32_t kind, const rust::Vec<rust::String> &path) {
    API_AttributeFolder folder = folderRef(kind, path);
    arc::check(ACAPI_Attribute_GetFolder(folder));
    return folder;
}

ArcAmFolder toFolder(const API_AttributeFolder &folder) {
    ArcAmFolder out;
    out.guid = arc::fromApi(GSGuid2APIGuid(folder.guid));
    // Archicad starts the path with the name of the attribute type, as in "Layers", which
    // it does not expect in the paths it is given.
    for (USize i = 1; i < folder.path.GetSize(); ++i)
        out.path.push_back(arc::str(folder.path[i]));
    return out;
}
#else
[[noreturn]] void noFolders() { throw std::runtime_error("attribute folders need Archicad 26 or later"); }
#endif
} // namespace

void arc_am_delete(std::int32_t kind, rust::Slice<const std::int32_t> indices) {
    const API_AttrTypeID type = attributeType(kind);
    std::vector<API_Attr_Head> heads;
    for (const std::int32_t index : indices)
        heads.push_back(readHead(type, index));
#if defined(ServerMainVers_2600)
    GS::Array<API_AttributeIndex> list;
    for (const API_Attr_Head &head : heads)
        list.Push(head.index);
    arc::check(ACAPI_Attribute_DeleteMore(type, list));
#else
    for (const API_Attr_Head &head : heads)
        arc::check(ACAPI_Attribute_Delete(&head));
#endif
}

ArcAmFolder arc_am_create_folder(std::int32_t kind, const rust::Vec<rust::String> &path) {
#if defined(ServerMainVers_2600)
    API_AttributeFolder folder = folderRef(kind, path);
    arc::check(ACAPI_Attribute_CreateFolder(folder));
    // The identifier is only filled in for a folder that was new.
    return toFolder(existingFolder(kind, path));
#else
    noFolders();
#endif
}

ArcAmContent arc_am_folder_content(std::int32_t kind, const rust::Vec<rust::String> &path) {
#if defined(ServerMainVers_2600)
    const API_AttributeFolder folder = existingFolder(kind, path);
    API_AttributeFolderContent content = {};
    arc::check(ACAPI_Attribute_GetFolderContent(folder, content));
    ArcAmContent out;
    for (const API_AttributeFolder &sub : content.subFolders)
        out.folders.push_back(toFolder(sub));
    for (const GS::Guid &guid : content.attributeIds) {
        API_Attr_Head head = {};
        head.typeID = folder.typeID;
        head.guid = GSGuid2APIGuid(guid);
        arc::check(ACAPI_Attribute_Search(&head));
        GS::UniString name;
        readHead(folder.typeID, head.index, name);
        ArcAmAttribute item;
        item.index = indexNumber(head.index);
        item.name = arc::str(name);
        out.attributes.push_back(std::move(item));
    }
    return out;
#else
    noFolders();
#endif
}

void arc_am_move_attributes(std::int32_t kind, rust::Slice<const std::int32_t> indices,
                            const rust::Vec<rust::String> &target) {
#if defined(ServerMainVers_2600)
    const API_AttributeFolder folder = existingFolder(kind, target);
    GS::Array<GS::Guid> guids;
    for (const std::int32_t index : indices)
        guids.Push(APIGuid2GSGuid(readHead(folder.typeID, index).guid));
    arc::check(ACAPI_Attribute_Move(GS::Array<API_AttributeFolder>(), guids, folder));
#else
    noFolders();
#endif
}

void arc_am_move_folder(std::int32_t kind, const rust::Vec<rust::String> &path,
                        const rust::Vec<rust::String> &target) {
#if defined(ServerMainVers_2600)
    GS::Array<API_AttributeFolder> folders;
    folders.Push(existingFolder(kind, path));
    arc::check(ACAPI_Attribute_Move(folders, GS::Array<GS::Guid>(), existingFolder(kind, target)));
#else
    noFolders();
#endif
}

void arc_am_rename_folder(std::int32_t kind, const rust::Vec<rust::String> &path, rust::Str name) {
#if defined(ServerMainVers_2600)
    arc::check(ACAPI_Attribute_RenameFolder(existingFolder(kind, path), arc::uni(name)));
#else
    noFolders();
#endif
}

void arc_am_delete_folder(std::int32_t kind, const rust::Vec<rust::String> &path) {
#if defined(ServerMainVers_2600)
    arc::check(ACAPI_Attribute_DeleteFolder(existingFolder(kind, path)));
#else
    noFolders();
#endif
}

ArcAmPen arc_am_pen(std::int16_t index) {
    ArcAmPen out;
    out.index = index;
#if defined(ServerMainVers_2700)
    API_Pen pen = {};
    pen.index = index;
    arc::check(ACAPI_Attribute_GetPen(pen));
#else
    API_Attribute attribute = {};
    attribute.header.typeID = API_PenID;
    attribute.header.index = index;
    arc::check(ACAPI_Attribute_Get(&attribute));
    const API_PenType &pen = attribute.pen;
#endif
    out.red = pen.rgb.f_red;
    out.green = pen.rgb.f_green;
    out.blue = pen.rgb.f_blue;
    out.width = pen.width;
    std::size_t length = 0;
    while (length < sizeof pen.description && pen.description[length] != 0)
        ++length;
    out.description = rust::String::lossy(pen.description, length);
    return out;
}

void arc_am_set_pen(std::int16_t index, double red, double green, double blue, double width, rust::Str description) {
#if defined(ServerMainVers_2700)
    API_Pen pen = {};
    pen.index = index;
    arc::check(ACAPI_Attribute_GetPen(pen));
#else
    API_Attribute attribute = {};
    attribute.header.typeID = API_PenID;
    attribute.header.index = index;
    arc::check(ACAPI_Attribute_Get(&attribute));
    API_PenType &pen = attribute.pen;
#endif
    pen.rgb.f_red = red;
    pen.rgb.f_green = green;
    pen.rgb.f_blue = blue;
    pen.width = width;
    // Rust has checked that it fits with its terminating zero.
    std::memset(pen.description, 0, sizeof pen.description);
    std::memcpy(pen.description, description.data(), (std::min)(description.size(), sizeof pen.description - 1));
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Attribute_ModifyPen(pen));
#else
    arc::check(ACAPI_Attribute_Modify(&attribute, nullptr));
#endif
}

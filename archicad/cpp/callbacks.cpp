#include "cpp/callbacks.h"
#include "archicad/src/callbacks/bridge.rs.h"

#include "Location.hpp"

#include <vector>

namespace {
std::int32_t indexNumber(const API_AttributeIndex &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return index;
#endif
}

// Frees what Archicad allocates inside some kinds of attributes.
void dispose(API_Attribute &attribute) {
    if (attribute.header.typeID == API_MaterialID)
        delete attribute.material.texture.fileLoc;
#if !defined(ServerMainVers_2700)
    else if (attribute.header.typeID == API_ModelViewOptionsID)
        ACAPI_FreeGDLModelViewOptionsPtr(&attribute.modelViewOpt.modelViewOpt.gdlOptions);
#endif
}

// Reads one attribute; the name is fetched as a UniString so that nothing is lost.
GSErrCode readAttribute(API_AttrTypeID type, const API_AttributeIndex &index, rust::Vec<RawAttribute> &out) {
    GS::UniString name;
    API_Attribute attribute = {};
    attribute.header.typeID = type;
    attribute.header.index = index;
    attribute.header.uniStringNamePtr = &name;
    const GSErrCode err = ACAPI_Attribute_Get(&attribute);
    if (err != NoError)
        return err;
    RawAttribute item;
    item.index = indexNumber(attribute.header.index);
    item.name = arc::str(name);
    item.flags = attribute.header.flags;
    dispose(attribute);
    out.push_back(std::move(item));
    return NoError;
}

// A block of memory in the form the DevKit takes add-on object contents in.
struct Handle {
    GSHandle handle = nullptr;
    Handle() = default;
    explicit Handle(rust::Slice<const std::uint8_t> bytes)
        : handle(BMAllocateHandle(static_cast<GSSize>(bytes.size()), 0, 0)) {
        if (handle == nullptr)
            throw std::runtime_error("out of memory");
        if (!bytes.empty())
            std::memcpy(*handle, bytes.data(), bytes.size());
    }
    ~Handle() {
        if (handle != nullptr)
            BMKillHandle(&handle);
    }
    Handle(const Handle &) = delete;
    Handle &operator=(const Handle &) = delete;
};
} // namespace

rust::Vec<RawAttribute> arc_callbacks_attributes(std::int32_t typeId) {
    const API_AttrTypeID type = static_cast<API_AttrTypeID>(typeId);
    rust::Vec<RawAttribute> out;
#if defined(ServerMainVers_2700)
    // Only the indices are taken here: nothing may be thrown through Archicad.
    std::vector<API_AttributeIndex> indices;
    bool failed = false;
    arc::check(ACAPI_Attribute_EnumerateAttributesByType(type, [&](API_Attribute &attribute) {
        try {
            indices.push_back(attribute.header.index);
        } catch (...) {
            failed = true;
        }
        dispose(attribute);
    }));
    if (failed)
        throw std::runtime_error("listing the attributes failed");
    for (const API_AttributeIndex &index : indices)
        arc::check(readAttribute(type, index, out));
#else
    // The highest index; deleted attributes leave holes.
    API_AttributeIndex last = 0;
    arc::check(ACAPI_Attribute_GetNum(type, &last));
    for (API_AttributeIndex i = 1; i <= last; ++i) {
        const GSErrCode err = readAttribute(type, i, out);
        if (err != APIERR_DELETED && err != APIERR_BADINDEX)
            arc::check(err);
    }
#endif
    return out;
}

void arc_callbacks_command(rust::Str name, CommandAction &action) {
    arc::check(ACAPI_CallCommand(arc::uni(name), [&]() -> GSErrCode {
        return action.run() ? NoError : APIERR_CANCEL;
    }));
}

ArcGuid arc_callbacks_object_create(rust::Str name, rust::Slice<const std::uint8_t> content, bool clientOnly) {
    const Handle data(content);
    const GS::UniString objectName = arc::uni(name);
    API_Guid guid = APINULLGuid;
    if (clientOnly)
        arc::check(ACAPI_AddOnObject_CreateClientOnlyObject(objectName, data.handle, &guid));
    else
        arc::check(ACAPI_AddOnObject_CreateObject(objectName, data.handle, &guid));
    return arc::fromApi(guid);
}

RawObject arc_callbacks_object_content(const ArcGuid &guid) {
    GS::UniString name;
    Handle data; // Archicad allocates it, we free it
    arc::check(ACAPI_AddOnObject_GetObjectContent(arc::toApi(guid), &name, &data.handle));
    RawObject out;
    out.name = arc::str(name);
    if (data.handle != nullptr) {
        const auto *bytes = reinterpret_cast<const std::uint8_t *>(*data.handle);
        const GSSize size = BMGetHandleSize(data.handle);
        out.content.reserve(static_cast<std::size_t>(size));
        for (GSSize i = 0; i < size; ++i)
            out.content.push_back(bytes[i]);
    }
    return out;
}

void arc_callbacks_object_modify(const ArcGuid &guid, bool hasName, rust::Str name, bool hasContent,
                                 rust::Slice<const std::uint8_t> content) {
    const GS::UniString objectName = arc::uni(name);
    std::unique_ptr<Handle> data;
    if (hasContent)
        data.reset(new Handle(content));
    arc::check(ACAPI_AddOnObject_ModifyObject(arc::toApi(guid), hasName ? &objectName : nullptr,
                                              data ? &data->handle : nullptr));
}

ArcGuid arc_callbacks_object_find(rust::Str name) {
    API_Guid guid = APINULLGuid;
    arc::check(ACAPI_AddOnObject_GetObjectGuidFromName(arc::uni(name), &guid));
    return arc::fromApi(guid);
}

void arc_callbacks_object_delete(const ArcGuid &guid) {
    arc::check(ACAPI_AddOnObject_DeleteObject(arc::toApi(guid)));
}

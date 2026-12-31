#include "cpp/autotext.h"
#include "archicad/src/autotext/bridge.rs.h"

namespace {
// The context of an autotext: a null GUID, or an element that exists.
API_Guid context(const ArcGuid &element) {
    const API_Guid guid = arc::toApi(element);
    if (guid != APINULLGuid) {
        API_Elem_Head head = {};
        head.guid = guid;
        arc::check(ACAPI_Element_GetHeader(&head));
    }
    return guid;
}
} // namespace

rust::Vec<ArcAutoText> arc_autotexts(std::int32_t type) {
    GS::Array<GS::ArrayFB<GS::UniString, 3>> list;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_GetAutoTexts(&list, static_cast<API_AutotextType>(type)));
#else
    arc::check(ACAPI_Goodies(APIAny_GetAutoTextsID, &list, reinterpret_cast<void *>(static_cast<GS::IntPtr>(type))));
#endif
    rust::Vec<ArcAutoText> out;
    for (const auto &each : list) {
        // Description, database key, value.
        ArcAutoText item;
        item.name = arc::str(each[0]);
        item.key = arc::str(each[1]);
        item.value = arc::str(each[2]);
        out.push_back(std::move(item));
    }
    return out;
}

void arc_set_autotext(rust::Str key, rust::Str value) {
    GS::UniString uniKey = arc::uni(key);
    GS::UniString uniValue = arc::uni(value);
    // A null value empties the field.
    GS::UniString *given = value.empty() ? nullptr : &uniValue;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_SetAnAutoText(&uniKey, given));
#else
    arc::check(ACAPI_Goodies(APIAny_SetAnAutoTextID, &uniKey, given));
#endif
}

void arc_create_info_field(rust::Str name) {
    const std::string text(name.data(), name.size());
    GS::Guid generated;
    generated.Generate();
    API_Guid guid = GSGuid2APIGuid(generated);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_CreateAnAutoText(&guid, text.c_str()));
#else
    arc::check(ACAPI_Goodies(APIAny_CreateAnAutoTextID, &guid, const_cast<char *>(text.c_str())));
#endif
}

void arc_delete_info_field(rust::Str key) {
    const std::string text(key.data(), key.size());
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_DeleteAnAutoText(text.c_str()));
#else
    arc::check(ACAPI_Goodies(APIAny_DeleteAnAutoTextID, const_cast<char *>(text.c_str())));
#endif
}

rust::String arc_interpret_autotext(rust::Str key, const ArcGuid &element) {
    GS::UniString uniKey = arc::uni(key);
    API_Guid guid = context(element);
    GS::UniString value;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_InterpretAutoText(&uniKey, &guid, &value));
#else
    arc::check(ACAPI_Goodies(APIAny_InterpretAutoTextID, &uniKey, &guid, &value));
#endif
    return arc::str(value);
}

rust::Vec<ArcAutoText> arc_element_autotexts(const ArcGuid &element) {
    API_Guid guid = context(element);
    GS::HashTable<GS::UniString, GS::UniString> table;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_AutoText_GetPropertyAutoTextKeyTable(&guid, &table));
#else
    arc::check(ACAPI_Goodies(APIAny_GetPropertyAutoTextKeyTableID, &guid, &table));
#endif
    rust::Vec<ArcAutoText> out;
    table.Enumerate([&](const GS::UniString &name, const GS::UniString &key) {
        ArcAutoText item;
        item.name = arc::str(name);
        item.key = arc::str(key);
        out.push_back(std::move(item));
    });
    return out;
}

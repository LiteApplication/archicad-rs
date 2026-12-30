// File types, visibility handlers and settings dialog notifications. What an add-on takes part in
// is read from a resource that cargo-archicad writes, because Archicad asks in RegisterInterface.
#include "cpp/integration.h"
#include "archicad/src/integration/bridge.rs.h"

#include "Location.hpp"
#include "Name.hpp"
#include "RS.hpp"

#include <array>
#include <cstdlib>
#include <utility>

namespace {
// Items: visibility flags, settings tools, number of file types, then four per file type
// (id, description, extension, dialogs).
constexpr short kStrings = 32510;
constexpr std::int32_t kPropertyVisibility = 1;
constexpr std::int32_t kClassificationVisibility = 2;

GS::UniString item(Int32 index) {
    GS::UniString out;
    // Stays empty in an add-on built without the resource.
    RSGetIndString(&out, kStrings, index, ACAPI_GetOwnResModule());
    return out;
}

std::string text(Int32 index) {
    const rust::String s = arc::str(item(index));
    return std::string(s.data(), s.size());
}

std::int32_t number(Int32 index) { return std::atoi(text(index).c_str()); }

std::int32_t fileTypes() { return number(3); }

struct SettingsTool {
    const char *name;
    API_ElemTypeID type;
};

// The names cargo-archicad accepts.
constexpr SettingsTool kTools[] = {
    {"wall", API_WallID},       {"column", API_ColumnID},     {"beam", API_BeamID},
    {"window", API_WindowID},   {"door", API_DoorID},         {"object", API_ObjectID},
    {"lamp", API_LampID},       {"slab", API_SlabID},         {"roof", API_RoofID},
    {"mesh", API_MeshID},       {"zone", API_ZoneID},         {"curtain-wall", API_CurtainWallID},
    {"shell", API_ShellID},     {"skylight", API_SkylightID}, {"morph", API_MorphID},
    {"stair", API_StairID},     {"railing", API_RailingID},
};
constexpr std::size_t kToolCount = sizeof(kTools) / sizeof(kTools[0]);

bool toolDeclared(std::size_t index) {
    const std::string list = " " + text(2) + " ";
    return list.find(" " + std::string(kTools[index].name) + " ") != std::string::npos;
}

// The callbacks say nothing about which dialog they are for, so each tool gets its own pair.
GSErrCode settings(std::size_t index, bool opened) {
    try {
        arc_integration_settings(kTools[index].name, opened);
    } catch (...) {
    }
    return NoError;
}
template <std::size_t I> GSErrCode onSettingsOpened(void *) { return settings(I, true); }
template <std::size_t I> GSErrCode onSettingsClosed(void *) { return settings(I, false); }

struct SettingsProcs {
    APISettingsCreateProc *opened;
    APISettingsDestroyProc *closed;
};
template <std::size_t... I> std::array<SettingsProcs, sizeof...(I)> settingsProcs(std::index_sequence<I...>) {
    return {{{&onSettingsOpened<I>, &onSettingsClosed<I>}...}};
}

GSErrCode registerSettings(API_ElemTypeID type) {
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_RegisterSettingsObserver(API_ElemType(type));
#elif defined(ServerMainVers_2600)
    return ACAPI_Register_SettingsObserver(API_ElemType(type));
#else
    return ACAPI_Register_SettingsObserver(type, APIVarId_Generic);
#endif
}

GSErrCode installSettings(API_ElemTypeID type, const SettingsProcs &procs) {
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_InstallSettingsHandler(API_ElemType(type), procs.opened, procs.closed);
#elif defined(ServerMainVers_2600)
    return ACAPI_Install_SettingsHandler(API_ElemType(type), procs.opened, procs.closed);
#else
    return ACAPI_Install_SettingsHandler(type, APIVarId_Generic, procs.opened, procs.closed);
#endif
}

GSErrCode onFile(const API_IOParams *params) {
    try {
        const std::int32_t index = params->refCon - 1;
        if (index < 0 || index >= fileTypes())
            return APIERR_BADPARS;
        const rust::String id = arc::str(item(4 + 4 * index));
        GS::UniString path;
        if (params->fileLoc != nullptr)
            params->fileLoc->ToPath(&path);
        const rust::String file = arc::str(path);
        rust::String name;
        if (params->saveFileIOName != nullptr)
            name = arc::str(params->saveFileIOName->ToString());
        const bool done = arc_integration_file(id, params->method, file, name, params->noDialog,
                                               params->fromDragDrop, params->dropOffset.x, params->dropOffset.y);
        return done ? NoError : APIERR_CANCEL;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

bool visible(bool classification, bool query, const GS::Array<API_Guid> &classifications, const API_Guid &item) {
    try {
        if (!query)
            return arc_integration_visibility_enabled(classification);
        std::vector<ArcGuid> list;
        for (const API_Guid &guid : classifications)
            list.push_back(arc::fromApi(guid));
        return arc_integration_visible(classification, arc::fromApi(item), {list.data(), list.size()});
    } catch (...) {
        return query; // visible, and no handling
    }
}

bool onPropertyVisibility(API_PropertyVisibilityMode mode, const GS::Array<API_Guid> &classifications,
                          const API_Guid &property) {
    return visible(false, mode == APIPropVis_IsPropertyVisible, classifications, property);
}

bool onClassificationVisibility(API_ClassificationVisibilityMode mode, const GS::Array<API_Guid> &classifications,
                                const API_Guid &item) {
    return visible(true, mode == APIClassVis_IsClassificationVisible, classifications, item);
}
} // namespace

GSErrCode arc_integration_register() {
    GSErrCode err = NoError;
    const std::int32_t count = fileTypes();
    for (std::int32_t i = 0; i < count && err == NoError; ++i) {
        const std::string extension = text(6 + 4 * i);
        const API_IOMethod methods = static_cast<API_IOMethod>(number(7 + 4 * i));
        const short label = static_cast<short>(5 + 4 * i);
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_RegisterFileType(i + 1, 'TEXT', '    ', extension.c_str(), 0, kStrings, label,
                                                      methods);
#else
        err = ACAPI_Register_FileType(i + 1, 'TEXT', '    ', extension.c_str(), 0, kStrings, label, methods);
#endif
    }
    const std::int32_t visibility = number(1);
    if (err == NoError && (visibility & kPropertyVisibility) != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_Property_RegisterPropertyVisibilityHandler();
#else
        err = ACAPI_Register_PropertyVisibilityHandler();
#endif
    if (err == NoError && (visibility & kClassificationVisibility) != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_RegisterClassificationVisibilityHandler();
#else
        err = ACAPI_Register_ClassificationVisibilityHandler();
#endif
    for (std::size_t i = 0; i < kToolCount && err == NoError; ++i)
        if (toolDeclared(i))
            err = registerSettings(kTools[i].type);
    return err;
}

GSErrCode arc_integration_install() {
    GSErrCode err = NoError;
    const std::int32_t count = fileTypes();
    for (std::int32_t i = 0; i < count && err == NoError; ++i)
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_InstallFileTypeHandler(static_cast<GSType>(i + 1), onFile);
#else
        err = ACAPI_Install_FileTypeHandler(static_cast<GSType>(i + 1), onFile);
#endif
    const std::int32_t visibility = number(1);
    if (err == NoError && (visibility & kPropertyVisibility) != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_Property_InstallPropertyVisibilityHandler(onPropertyVisibility);
#else
        err = ACAPI_Install_PropertyVisibilityHandler(onPropertyVisibility);
#endif
    if (err == NoError && (visibility & kClassificationVisibility) != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_InstallClassificationVisibilityHandler(onClassificationVisibility);
#else
        err = ACAPI_Install_ClassificationVisibilityHandler(onClassificationVisibility);
#endif
    const auto procs = settingsProcs(std::make_index_sequence<kToolCount>());
    bool observing = false;
    for (std::size_t i = 0; i < kToolCount && err == NoError; ++i)
        if (toolDeclared(i)) {
            err = installSettings(kTools[i].type, procs[i]);
            observing = true;
        }
    // Unloading would lose the handlers Archicad asks without being prompted by the user.
    if (visibility != 0 || observing)
        ACAPI_KeepInMemory(true);
    return err;
}

void arc_integration_free() {
    try {
        arc_integration_shutdown();
    } catch (...) {
    }
}

bool arc_integration_declared(std::int32_t kind, rust::Str id) {
    switch (kind) {
    case 0: {
        const std::string wanted(id.data(), id.size());
        for (std::int32_t i = 0; i < fileTypes(); ++i)
            if (text(4 + 4 * i) == wanted)
                return true;
        return false;
    }
    case 1:
        return (number(1) & kPropertyVisibility) != 0;
    case 2:
        return (number(1) & kClassificationVisibility) != 0;
    default:
        for (std::size_t i = 0; i < kToolCount; ++i)
            if (toolDeclared(i))
                return true;
        return false;
    }
}

void arc_integration_refresh(bool classification) {
#if defined(ServerMainVers_2700)
    arc::check(classification ? ACAPI_Notification_ClassificationVisibilityChanged()
                              : ACAPI_Notification_PropertyVisibilityChanged());
#else
    arc::check(classification ? ACAPI_Notify_ClassificationVisibilityChanged()
                              : ACAPI_Notify_PropertyVisibilityChanged());
#endif
}

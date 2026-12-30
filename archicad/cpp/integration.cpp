// File types, visibility handlers and settings dialog notifications. What an add-on takes part in
// is read from a resource that cargo-archicad writes, because Archicad asks in RegisterInterface.
#include "cpp/integration.h"
#include "archicad/src/integration/bridge.rs.h"

#include "BM.hpp"
#include "DGModule.hpp"
#include "IAPIToolUIData.hpp"
#include "Location.hpp"
#include "Name.hpp"
#include "RS.hpp"

#include <array>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <utility>
#include <vector>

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

// The settings page. `kPage` is both the tab page resource and the strings: the tools, the icon,
// the number of fields, then the id, kind and choices of each. Item 2i + 2 of the page is the
// control of field i.
constexpr short kPage = 32530;
constexpr short kPageTitle = 32531;
constexpr Int32 kPagePanel = 1;

GS::UniString pageItem(Int32 index) {
    GS::UniString out;
    RSGetIndString(&out, kPage, index, ACAPI_GetOwnResModule());
    return out;
}

std::string pageText(Int32 index) {
    const rust::String s = arc::str(pageItem(index));
    return std::string(s.data(), s.size());
}

// Zero without a settings page.
std::int32_t pageFields() { return std::atoi(pageText(3).c_str()); }

bool onPage(std::size_t tool) {
    const std::string list = " " + pageText(1) + " ";
    return pageFields() > 0 && list.find(" " + std::string(kTools[tool].name) + " ") != std::string::npos;
}

// The values are the element's tag, one "id<tab>value" line per field. Archicad applies what is
// stored here when the dialog is closed with OK.
std::string storedValues(TBUI::IAPIToolUIData &ui) {
    API_ElementUserData data = {};
    ui.GetUserData(&data);
    std::string out;
    if (data.dataHdl != nullptr)
        out.assign(*data.dataHdl, static_cast<std::size_t>(BMGetHandleSize(data.dataHdl)));
    BMKillHandle(&data.dataHdl);
    return out;
}

std::string storedValue(const std::string &values, const std::string &id) {
    const std::string start = "\n" + id + "\t";
    const std::string all = "\n" + values;
    const std::size_t found = all.find(start);
    if (found == std::string::npos)
        return {};
    const std::size_t from = found + start.size();
    return all.substr(from, all.find('\n', from) - from);
}

// Keeps the lines of other fields.
void storeValue(TBUI::IAPIToolUIData &ui, const std::string &id, const std::string &value) {
    const std::string old = storedValues(ui);
    const std::string start = id + "\t";
    std::string next;
    for (std::size_t from = 0; from < old.size();) {
        std::size_t end = old.find('\n', from);
        if (end == std::string::npos)
            end = old.size();
        const std::string line = old.substr(from, end - from);
        if (line.compare(0, start.size(), start) != 0)
            next += line + "\n";
        from = end + 1;
    }
    next += start + value + "\n";

    API_ElementUserData data = {};
    data.dataVersion = 1;
    data.platformSign = GS::Act_Platform_Sign;
    // New elements get the tool's values, and picking up an element's settings takes them.
    data.flags = APIUserDataFlag_FillWith | APIUserDataFlag_Pickup;
    data.dataHdl = BMAllocateHandle(static_cast<GSSize>(next.size()), ALLOCATE_CLEAR, 0);
    if (data.dataHdl == nullptr)
        return;
    std::memcpy(*data.dataHdl, next.data(), next.size());
    ui.SetUserData(&data);
    BMKillHandle(&data.dataHdl);
}

class SettingsPage final : public DG::TabPage,
                           public DG::TextEditBaseObserver,
                           public DG::CheckItemObserver,
                           public DG::PopUpObserver {
public:
    SettingsPage(const DG::TabControl &tabs, TBUI::IAPIToolUIData &data)
        : DG::TabPage(tabs, 1, ACAPI_GetOwnResModule(), kPage, InvalidResModule), ui(data) {
        const std::string values = storedValues(ui);
        const std::int32_t count = pageFields();
        for (std::int32_t i = 0; i < count; ++i) {
            Field field;
            field.id = pageText(4 + 3 * i);
            const std::string kind = pageText(5 + 3 * i);
            const std::string value = storedValue(values, field.id);
            const short item = static_cast<short>(2 * i + 2);
            if (kind == "checkbox") {
                field.check = std::make_unique<DG::CheckBox>(GetReference(), item);
                if (value == "true")
                    field.check->Check();
            } else if (kind == "choice") {
                field.choice = std::make_unique<DG::PopUp>(GetReference(), item);
                const std::string options = pageText(6 + 3 * i);
                for (std::size_t from = 0; from <= options.size();) {
                    std::size_t end = options.find('|', from);
                    if (end == std::string::npos)
                        end = options.size();
                    const std::string option = options.substr(from, end - from);
                    field.choice->AppendItem();
                    field.choice->SetItemText(DG::PopUp::BottomItem, GS::UniString(option.c_str(), CC_UTF8));
                    if (option == value)
                        field.choice->SelectItem(field.choice->GetItemCount());
                    from = end + 1;
                }
            } else {
                field.text = std::make_unique<DG::TextEdit>(GetReference(), item);
                field.text->SetText(GS::UniString(value.c_str(), CC_UTF8));
            }
            fields.push_back(std::move(field));
        }
        // Attached last, so filling the page stores nothing.
        for (Field &field : fields) {
            if (field.text)
                field.text->Attach(static_cast<DG::TextEditBaseObserver &>(*this));
            if (field.check)
                field.check->Attach(static_cast<DG::CheckItemObserver &>(*this));
            if (field.choice)
                field.choice->Attach(static_cast<DG::PopUpObserver &>(*this));
        }
    }

    ~SettingsPage() {
        for (Field &field : fields) {
            if (field.text)
                field.text->Detach(static_cast<DG::TextEditBaseObserver &>(*this));
            if (field.check)
                field.check->Detach(static_cast<DG::CheckItemObserver &>(*this));
            if (field.choice)
                field.choice->Detach(static_cast<DG::PopUpObserver &>(*this));
        }
    }

private:
    struct Field {
        std::string id;
        std::unique_ptr<DG::TextEdit> text;
        std::unique_ptr<DG::CheckBox> check;
        std::unique_ptr<DG::PopUp> choice;
    };

    void changed(const DG::Item *source) {
        try {
            for (const Field &field : fields) {
                GS::UniString value;
                if (field.text.get() == source)
                    value = field.text->GetText();
                else if (field.check.get() == source)
                    value = field.check->IsChecked() ? "true" : "false";
                else if (field.choice.get() == source)
                    value = field.choice->GetItemText(field.choice->GetSelectedItem());
                else
                    continue;
                const rust::String utf8 = arc::str(value);
                std::string line(utf8.data(), utf8.size());
                for (char &c : line)
                    if (c == '\t' || c == '\n' || c == '\r')
                        c = ' ';
                storeValue(ui, field.id, line);
                return;
            }
        } catch (...) {
        }
    }

    void TextEditChanged(const DG::TextEditChangeEvent &ev) override { changed(ev.GetSource()); }
    void CheckItemChanged(const DG::CheckItemChangeEvent &ev) override { changed(ev.GetSource()); }
    void PopUpChanged(const DG::PopUpChangeEvent &ev) override { changed(ev.GetSource()); }

    TBUI::IAPIToolUIData &ui;
    std::vector<Field> fields;
};

// One settings dialog is open at a time.
std::unique_ptr<SettingsPage> openPage;

GSErrCode createPage(Int32, const void *tabControl, void *data, void **tabPage) {
    try {
        if (tabControl == nullptr || data == nullptr || tabPage == nullptr)
            return APIERR_GENERAL;
        openPage = std::make_unique<SettingsPage>(*static_cast<const DG::TabControl *>(tabControl),
                                                  *static_cast<TBUI::IAPIToolUIData *>(data));
        *reinterpret_cast<DG::TabPage **>(tabPage) = openPage.get();
        return NoError;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

GSErrCode destroyPage(Int32, void *) {
    openPage.reset();
    return NoError;
}

GSErrCode registerPage(API_ElemTypeID type) {
    const short icon = static_cast<short>(std::atoi(pageText(2).c_str()));
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_RegisterSettingsPanel(kPagePanel, API_ElemType(type), icon, kPageTitle, kPage, 0, true);
#elif defined(ServerMainVers_2600)
    return ACAPI_Register_SettingsPanel(kPagePanel, API_ElemType(type), icon, kPageTitle, kPage, 0, true);
#else
    return ACAPI_Register_SettingsPanel(kPagePanel, type, APIVarId_Generic, icon, kPageTitle, kPage, 0, true);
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
    for (std::size_t i = 0; i < kToolCount && err == NoError; ++i)
        if (onPage(i))
            err = registerPage(kTools[i].type);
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
    bool paged = false;
    for (std::size_t i = 0; i < kToolCount; ++i)
        paged = paged || onPage(i);
    if (err == NoError && paged)
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_InstallPanelHandler(kPagePanel, createPage, destroyPage);
#else
        err = ACAPI_Install_PanelHandler(kPagePanel, createPage, destroyPage);
#endif
    // Unloading would lose the handlers Archicad asks without being prompted by the user.
    if (visibility != 0 || observing || paged)
        ACAPI_KeepInMemory(true);
    return err;
}

void arc_integration_free() {
    openPage.reset();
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

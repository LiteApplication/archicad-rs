// File types, visibility handlers, settings dialog notifications, pages of fields and project data
// conversion. What an add-on takes part in is read from a resource that cargo-archicad writes,
// because Archicad asks in RegisterInterface.
#include "cpp/integration.h"
#include "archicad/src/integration/bridge.rs.h"

#include "BM.hpp"
#include "DGModule.hpp"
#include "IAPIAttrUIData.hpp"
#include "IAPIToolUIData.hpp"
#include "Location.hpp"
#include "Name.hpp"
#include "RS.hpp"

#include <algorithm>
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
constexpr std::int32_t kProjectData = 4;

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
    const arc::Stay stay;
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

// The pages of fields. Each is a tab page resource with strings of the same number (what it is added
// to, the icon, the number of fields, then the id, kind and choices of each) and a title in the
// strings after it. Item 2i + 2 of a page is the control of field i.
constexpr short kSettingsPage = 32530;
constexpr short kInfoBoxPage = 32532;
constexpr short kAttributePage = 32534;
// The panel reference numbers, also given to the callbacks.
constexpr Int32 kSettingsPanel = 1;
constexpr Int32 kInfoBoxPanel = 2;
constexpr Int32 kAttributePanel = 3;

struct AttributeKind {
    const char *name;
    API_AttrTypeID type;
};

// The names cargo-archicad accepts, numbered as `AttributeKind` in Rust.
constexpr AttributeKind kAttributes[] = {
    {"surface", API_MaterialID},
    {"building-material", API_BuildingMaterialID},
};

std::string pageText(short page, Int32 index) {
    GS::UniString out;
    // Stays empty in an add-on built without the page.
    RSGetIndString(&out, page, index, ACAPI_GetOwnResModule());
    const rust::String s = arc::str(out);
    return std::string(s.data(), s.size());
}

// Zero without the page.
std::int32_t pageFields(short page) { return std::atoi(pageText(page, 3).c_str()); }

short pageIcon(short page) { return static_cast<short>(std::atoi(pageText(page, 2).c_str())); }

bool onPage(short page, const char *name) {
    const std::string list = " " + pageText(page, 1) + " ";
    return pageFields(page) > 0 && list.find(" " + std::string(name) + " ") != std::string::npos;
}

bool anyOnPage(short page) {
    if (page == kAttributePage) {
        for (const AttributeKind &kind : kAttributes)
            if (onPage(page, kind.name))
                return true;
        return false;
    }
    for (const SettingsTool &tool : kTools)
        if (onPage(page, tool.name))
            return true;
    return false;
}

// The values are kept in the user data of an element or attribute, one "id<tab>value" line per field.
std::string userDataText(const API_UserData &data) {
    if (data.dataHdl == nullptr)
        return {};
    return std::string(*data.dataHdl, static_cast<std::size_t>(BMGetHandleSize(data.dataHdl)));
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
std::string withValue(const std::string &old, const std::string &id, const std::string &value) {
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
    return next;
}

// The caller frees `dataHdl`.
API_UserData newUserData(const std::string &text) {
    API_UserData data = {};
    data.dataVersion = 1;
    data.platformSign = GS::Act_Platform_Sign;
    data.dataHdl = BMAllocateHandle(static_cast<GSSize>(text.size()), ALLOCATE_CLEAR, 0);
    if (data.dataHdl != nullptr)
        std::memcpy(*data.dataHdl, text.data(), text.size());
    return data;
}

class FieldsPage : public DG::TabPage,
             public DG::TextEditBaseObserver,
             public DG::CheckItemObserver,
             public DG::PopUpObserver {
public:
    FieldsPage(const DG::TabControl &tabs, short resource, Int32 panel)
        : DG::TabPage(tabs, 1, ACAPI_GetOwnResModule(), resource, InvalidResModule), panel(panel) {
        const std::int32_t count = pageFields(resource);
        for (std::int32_t i = 0; i < count; ++i) {
            Field field;
            field.id = pageText(resource, 4 + 3 * i);
            const std::string kind = pageText(resource, 5 + 3 * i);
            const short item = static_cast<short>(2 * i + 2);
            if (kind == "checkbox") {
                field.check = std::make_unique<DG::CheckBox>(GetReference(), item);
            } else if (kind == "choice") {
                field.choice = std::make_unique<DG::PopUp>(GetReference(), item);
                const std::string options = pageText(resource, 6 + 3 * i);
                for (std::size_t from = 0; from <= options.size();) {
                    std::size_t end = options.find('|', from);
                    if (end == std::string::npos)
                        end = options.size();
                    const std::string option = options.substr(from, end - from);
                    field.choice->AppendItem();
                    field.choice->SetItemText(DG::PopUp::BottomItem, GS::UniString(option.c_str(), CC_UTF8));
                    from = end + 1;
                }
            } else {
                field.text = std::make_unique<DG::TextEdit>(GetReference(), item);
            }
            fields.push_back(std::move(field));
        }
        for (Field &field : fields) {
            if (field.text)
                field.text->Attach(static_cast<DG::TextEditBaseObserver &>(*this));
            if (field.check)
                field.check->Attach(static_cast<DG::CheckItemObserver &>(*this));
            if (field.choice)
                field.choice->Attach(static_cast<DG::PopUpObserver &>(*this));
        }
    }

    ~FieldsPage() {
        for (Field &field : fields) {
            if (field.text)
                field.text->Detach(static_cast<DG::TextEditBaseObserver &>(*this));
            if (field.check)
                field.check->Detach(static_cast<DG::CheckItemObserver &>(*this));
            if (field.choice)
                field.choice->Detach(static_cast<DG::PopUpObserver &>(*this));
        }
    }

    const Int32 panel;

    // Forgets Archicad's data, which may be gone when the add-on is unloaded.
    virtual void abandon() = 0;

protected:
    virtual std::string load() = 0;
    virtual void store(const std::string &id, const std::string &value) = 0;

    // Shows the stored values. Setting a control from here notifies no observer.
    void show() {
        const std::string values = load();
        for (Field &field : fields) {
            const std::string value = storedValue(values, field.id);
            const GS::UniString shown(value.c_str(), CC_UTF8);
            if (field.text) {
                // Left alone when equal, so that the cursor stays while typing.
                if (field.text->GetText() != shown)
                    field.text->SetText(shown);
            } else if (field.check) {
                if (value == "true")
                    field.check->Check();
                else
                    field.check->Uncheck();
            } else if (field.choice) {
                short selected = 1;
                for (short i = 1; i <= field.choice->GetItemCount(); ++i)
                    if (field.choice->GetItemText(i) == shown)
                        selected = i;
                field.choice->SelectItem(selected);
            }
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
                store(field.id, line);
                return;
            }
        } catch (...) {
        }
    }

    void TextEditChanged(const DG::TextEditChangeEvent &ev) override { changed(ev.GetSource()); }
    void CheckItemChanged(const DG::CheckItemChangeEvent &ev) override { changed(ev.GetSource()); }
    void PopUpChanged(const DG::PopUpChangeEvent &ev) override { changed(ev.GetSource()); }

    std::vector<Field> fields;
};

// A page of a tool's settings dialog or of the Info Box. Archicad applies what is stored here with
// the other settings.
class ToolPage final : public FieldsPage, public TBUI::IAPIToolUIDataObserver {
public:
    ToolPage(const DG::TabControl &tabs, short resource, Int32 panel, TBUI::IAPIToolUIData &data)
        : FieldsPage(tabs, resource, panel), ui(&data) {
        show();
        ui->AttachObserver(this);
    }

    ~ToolPage() {
        if (ui != nullptr)
            ui->DetachObserver(this);
    }

    void abandon() override { ui = nullptr; }

private:
    std::string load() override {
        if (ui == nullptr)
            return {};
        API_ElementUserData data = {};
        ui->GetUserData(&data);
        const std::string out = userDataText(data);
        BMKillHandle(&data.dataHdl);
        return out;
    }

    void store(const std::string &id, const std::string &value) override {
        if (ui == nullptr)
            return;
        API_ElementUserData data = newUserData(withValue(load(), id, value));
        if (data.dataHdl == nullptr)
            return;
        // New elements get the tool's values, and picking up an element's settings takes them.
        data.flags = APIUserDataFlag_FillWith | APIUserDataFlag_Pickup;
        ui->SetUserData(&data);
        BMKillHandle(&data.dataHdl);
    }

    // The Info Box stays open while the selection changes.
    void APIElementChanged(const TBUI::APIElemDefaultFieldMask &mask) override {
        try {
            if (mask.GetRegDataChanged())
                show();
        } catch (...) {
        }
    }

    TBUI::IAPIToolUIData *ui;
};

// A page of an attribute settings dialog, which follows the attribute picked in its list.
class AttributePage final : public FieldsPage, public VBAD::IAPIAttrUIDataObserver {
public:
    AttributePage(const DG::TabControl &tabs, VBAD::IAPIAttrUIData &data)
        : FieldsPage(tabs, kAttributePage, kAttributePanel), ui(&data) {
        show();
        ui->AttachObserver(this);
    }

    ~AttributePage() {
        if (ui != nullptr)
            ui->DetachObserver(this);
    }

    void abandon() override { ui = nullptr; }

private:
    std::string load() override {
        if (ui == nullptr)
            return {};
        API_AttributeUserData data = {};
        ui->GetUserData(&data);
        const std::string out = userDataText(data);
        BMKillHandle(&data.dataHdl);
        return out;
    }

    void store(const std::string &id, const std::string &value) override {
        if (ui == nullptr)
            return;
        API_AttributeUserData data = newUserData(withValue(load(), id, value));
        if (data.dataHdl == nullptr)
            return;
        ui->SetUserData(&data);
        BMKillHandle(&data.dataHdl);
    }

    void APIAttributeChanged(const VBAD::APIAttributeFieldMask &) override {
        try {
            show();
        } catch (...) {
        }
    }

    VBAD::IAPIAttrUIData *ui;
};

// The open pages. The Info Box keeps its page while a settings dialog is open.
std::vector<std::unique_ptr<FieldsPage>> openPages;

GSErrCode createPage(Int32 refCon, const void *tabControl, void *data, void **tabPage) {
    const arc::Stay stay;
    try {
        if (tabControl == nullptr || data == nullptr || tabPage == nullptr)
            return APIERR_GENERAL;
        const DG::TabControl &tabs = *static_cast<const DG::TabControl *>(tabControl);
        std::unique_ptr<FieldsPage> page;
        if (refCon == kAttributePanel)
            page = std::make_unique<AttributePage>(tabs, *static_cast<VBAD::IAPIAttrUIData *>(data));
        else
            page = std::make_unique<ToolPage>(tabs, refCon == kInfoBoxPanel ? kInfoBoxPage : kSettingsPage, refCon,
                                              *static_cast<TBUI::IAPIToolUIData *>(data));
        DG::TabPage *created = page.get();
        openPages.push_back(std::move(page));
        *reinterpret_cast<DG::TabPage **>(tabPage) = created;
        return NoError;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

GSErrCode destroyPage(Int32 refCon, void *tabPage) {
    const arc::Stay stay;
    auto found = std::find_if(openPages.begin(), openPages.end(), [&](const std::unique_ptr<FieldsPage> &page) {
        return static_cast<DG::TabPage *>(page.get()) == tabPage;
    });
    if (found == openPages.end())
        found = std::find_if(openPages.begin(), openPages.end(),
                             [&](const std::unique_ptr<FieldsPage> &page) { return page->panel == refCon; });
    if (found != openPages.end())
        openPages.erase(found);
    return NoError;
}

GSErrCode registerSettingsPage(API_ElemTypeID type) {
    const short icon = pageIcon(kSettingsPage);
    constexpr short title = kSettingsPage + 1;
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_RegisterSettingsPanel(kSettingsPanel, API_ElemType(type), icon, title, kSettingsPage,
                                                        0, true);
#elif defined(ServerMainVers_2600)
    return ACAPI_Register_SettingsPanel(kSettingsPanel, API_ElemType(type), icon, title, kSettingsPage, 0, true);
#else
    return ACAPI_Register_SettingsPanel(kSettingsPanel, type, APIVarId_Generic, icon, title, kSettingsPage, 0, true);
#endif
}

GSErrCode registerInfoBoxPage(API_ElemTypeID type) {
    constexpr short title = kInfoBoxPage + 1;
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_RegisterInfoBoxPanel(kInfoBoxPanel, API_ElemType(type), title, kInfoBoxPage, true);
#elif defined(ServerMainVers_2600)
    return ACAPI_Register_InfoBoxPanel(kInfoBoxPanel, API_ElemType(type), title, kInfoBoxPage, true);
#else
    return ACAPI_Register_InfoBoxPanel(kInfoBoxPanel, type, APIVarId_Generic, title, kInfoBoxPage, true);
#endif
}

GSErrCode registerAttributePage(API_AttrTypeID type) {
    const short icon = pageIcon(kAttributePage);
    constexpr short title = kAttributePage + 1;
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_RegisterAttributePanel(kAttributePanel, type, icon, title, kAttributePage, 0);
#else
    return ACAPI_Register_AttributePanel(kAttributePanel, type, icon, title, kAttributePage, 0);
#endif
}

GSErrCode installPanel(Int32 panel) {
#if defined(ServerMainVers_2700)
    return ACAPI_AddOnIntegration_InstallPanelHandler(panel, createPage, destroyPage);
#else
    return ACAPI_Install_PanelHandler(panel, createPage, destroyPage);
#endif
}

// Project data: the add-on's objects, converted when other versions' projects are opened or saved.
void fillObjects(ObjectList &list, const GS::Array<API_AddonObject> &objects) {
    for (const API_AddonObject &object : objects) {
        rust::String name;
        if (object.name != nullptr)
            name = arc::str(*object.name);
        rust::Slice<const std::uint8_t> content;
        if (object.data != nullptr)
            content = {reinterpret_cast<const std::uint8_t *>(*object.data),
                       static_cast<std::size_t>(BMGetHandleSize(object.data))};
        list.push(arc::fromApi(object.id), name, content, object.type == UniqueAddOnObject);
    }
}

// Archicad releases the names and data of what is pushed.
GSErrCode convertObjects(bool upgrade, API_FTypeID fileType, const GS::Array<API_AddonObject> &from,
                  GS::Array<API_AddonObject> &to) {
    try {
        rust::Box<ObjectList> objects = arc_integration_objects();
        fillObjects(*objects, from);
        // Plan and archive file types alternate, from Archicad 19 on.
        const int offset = static_cast<int>(fileType) - static_cast<int>(APIFType_PlanFile1900);
        const std::uint32_t version = offset >= 0 ? static_cast<std::uint32_t>(19 + offset / 2) : 0;
        const rust::Box<ObjectList> converted = arc_integration_convert(upgrade, version, *objects);
        for (std::size_t i = 0; i < converted->len(); ++i) {
            const rust::Slice<const std::uint8_t> content = converted->data(i);
            API_AddonObject object = {};
            object.id = arc::toApi(converted->id(i));
            object.data = BMAllocateHandle(static_cast<GSSize>(content.size()), ALLOCATE_CLEAR, 0);
            if (object.data == nullptr)
                return APIERR_MEMFULL;
            if (!content.empty())
                std::memcpy(*object.data, content.data(), content.size());
            object.name = new GS::UniString(arc::uni(converted->name(i)));
            object.type = converted->unique(i) ? UniqueAddOnObject : GeneralAddOnObject;
            to.Push(object);
        }
        return NoError;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

GSErrCode onUpgrade(API_FTypeID fileType, const GS::Array<API_AddonObject> &from, GS::Array<API_AddonObject> &to) {
    const arc::Stay stay;
    return convertObjects(true, fileType, from, to);
}

GSErrCode onDowngrade(API_FTypeID fileType, const GS::Array<API_AddonObject> &from, GS::Array<API_AddonObject> &to) {
    const arc::Stay stay;
    return convertObjects(false, fileType, from, to);
}

GSErrCode onMerge(const GS::Array<API_AddonObject> &source) {
    const arc::Stay stay;
    try {
        rust::Box<ObjectList> objects = arc_integration_objects();
        fillObjects(*objects, source);
        return arc_integration_merge(*objects) ? NoError : APIERR_GENERAL;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

GSErrCode onFile(const API_IOParams *params) {
    const arc::Stay stay;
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
    const arc::Stay stay;
    return visible(false, mode == APIPropVis_IsPropertyVisible, classifications, property);
}

bool onClassificationVisibility(API_ClassificationVisibilityMode mode, const GS::Array<API_Guid> &classifications,
                                const API_Guid &item) {
    const arc::Stay stay;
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
    for (std::size_t i = 0; i < kToolCount && err == NoError; ++i) {
        if (onPage(kSettingsPage, kTools[i].name))
            err = registerSettingsPage(kTools[i].type);
        if (err == NoError && onPage(kInfoBoxPage, kTools[i].name))
            err = registerInfoBoxPage(kTools[i].type);
    }
    for (const AttributeKind &kind : kAttributes)
        if (err == NoError && onPage(kAttributePage, kind.name))
            err = registerAttributePage(kind.type);
    if (err == NoError && (visibility & kProjectData) != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnObject_RegisterAddOnObjectHandler();
#else
        err = ACAPI_Register_AddOnObjectHandler();
#endif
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
    constexpr std::pair<short, Int32> panels[] = {
        {kSettingsPage, kSettingsPanel}, {kInfoBoxPage, kInfoBoxPanel}, {kAttributePage, kAttributePanel}};
    for (const auto &[page, panel] : panels)
        if (err == NoError && anyOnPage(page)) {
            err = installPanel(panel);
            paged = true;
        }
    // Unloading would lose the handlers Archicad asks without being prompted by the user.
    if ((visibility & (kPropertyVisibility | kClassificationVisibility)) != 0 || observing || paged)
        arc::keepLoaded();
    return err;
}

void arc_integration_free() {
    for (std::unique_ptr<FieldsPage> &page : openPages)
        page->abandon();
    openPages.clear();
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
    case 4:
        return (number(1) & kProjectData) != 0;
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

void arc_integration_install_conversion(std::int32_t handler) {
    switch (handler) {
    case 0:
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_AddOnObject_InstallAddOnObjectConvertNewFormatHandler(onUpgrade));
#else
        arc::check(ACAPI_Install_AddOnObjectConvertNewFormatHandler(onUpgrade));
#endif
        break;
    case 1:
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_AddOnObject_InstallAddOnObjectSaveOldFormatHandler(onDowngrade));
#else
        arc::check(ACAPI_Install_AddOnObjectSaveOldFormatHandler(onDowngrade));
#endif
        break;
    default:
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_AddOnObject_InstallAddOnObjectMergeHandler(onMerge));
#else
        arc::check(ACAPI_Install_AddOnObjectMergeHandler(onMerge));
#endif
        break;
    }
    arc::keepLoaded();
}

std::int32_t arc_integration_attribute_type(std::int32_t kind) {
    constexpr std::int32_t count = sizeof(kAttributes) / sizeof(kAttributes[0]);
    if (kind < 0 || kind >= count)
        arc::check(APIERR_BADPARS);
    return static_cast<std::int32_t>(kAttributes[kind].type);
}

rust::String arc_integration_attribute_values(std::int32_t kind, std::int32_t index) {
    API_Attr_Head head = {};
    head.typeID = static_cast<API_AttrTypeID>(arc_integration_attribute_type(kind));
#if defined(ServerMainVers_2700)
    head.index = ACAPI_CreateAttributeIndex(index);
#else
    head.index = static_cast<API_AttributeIndex>(index);
#endif
    API_AttributeUserData data = {};
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_UserData_GetUserData(&head, &data);
#else
    const GSErrCode err = ACAPI_Attribute_GetUserData(&head, &data);
#endif
    if (err == APIERR_NOUSERDATA)
        return {};
    arc::check(err);
    const std::string text = userDataText(data);
    BMKillHandle(&data.dataHdl);
    return rust::String::lossy(text.data(), text.size());
}

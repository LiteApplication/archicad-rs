// Entry points Archicad calls, plus the few helpers that are not worth generating.
#include "cpp/shim.h"
#include "archicad/src/native.rs.h"

#include "DGModule.hpp"
#include "RS.hpp"

#include <cmath>

namespace {
constexpr short kInfoStrings = 32000;
constexpr short kMenuStrings = 32500;

GSErrCode onMenu(const API_MenuParams *params) {
    if (params->menuItemRef.menuResID == kMenuStrings)
        arc_on_menu(params->menuItemRef.itemIndex);
    return NoError;
}
// Frees the handles Archicad allocates into a memo, also when something fails.
struct Memo {
    API_ElementMemo data = {};
    ~Memo() { ACAPI_DisposeElemMemoHdls(&data); }
};

// A new element starts from the current settings of its tool.
void toolDefaults(API_Element &element, API_ElemTypeID type, API_ElementMemo *memo) {
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(type);
#else
    element.header.typeID = type;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, memo));
}

// NaN means: keep what the tool is set to.
void set(double &field, double value) {
    if (!std::isnan(value))
        field = value;
}

ArcGuid create(API_Element &element, API_ElementMemo *memo, double story) {
    if (!std::isnan(story))
        element.header.floorInd = static_cast<short>(story);
    arc::check(ACAPI_Element_Create(&element, memo));
    return arc::fromApi(element.header.guid);
}

void useLibraryPart(API_Element &element, API_ElementMemo &memo, rust::Str name) {
    API_LibPart part = {};
    part.typeID = APILib_ObjectID;
    GS::ucsncpy(part.docu_UName, arc::uni(name).ToUStr().Get(), API_UniLongNameLen - 1);
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_LibraryPart_Search(&part, false, true);
#else
    const GSErrCode err = ACAPI_LibPart_Search(&part, false, true);
#endif
    delete part.location;
    if (err != NoError)
        throw std::runtime_error("no library object named \"" + std::string(name.data(), name.size()) + "\"");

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
    element.object.libInd = part.index;
    element.object.xRatio = width;
    element.object.yRatio = depth;
}
} // namespace

API_AddonType CheckEnvironment(API_EnvirParams *envir) {
    RSGetIndString(&envir->addOnInfo.name, kInfoStrings, 1, ACAPI_GetOwnResModule());
    RSGetIndString(&envir->addOnInfo.description, kInfoStrings, 2, ACAPI_GetOwnResModule());
    return arc_preload() ? APIAddon_Preload : APIAddon_Normal;
}

GSErrCode RegisterInterface(void) {
    if (arc_menu_len() == 0)
        return NoError;
#if defined(ServerMainVers_2700)
    return ACAPI_MenuItem_RegisterMenu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#else
    return ACAPI_Register_Menu(kMenuStrings, 0, MenuCode_UserDef, MenuFlag_Default);
#endif
}

GSErrCode Initialize(void) {
    GSErrCode err = NoError;
    if (arc_menu_len() != 0)
#if defined(ServerMainVers_2700)
        err = ACAPI_MenuItem_InstallMenuHandler(kMenuStrings, onMenu);
#else
        err = ACAPI_Install_MenuHandler(kMenuStrings, onMenu);
#endif
    if (err == NoError)
        arc_on_load();
    return err;
}

GSErrCode FreeData(void) {
    arc_on_unload();
    return NoError;
}

void arc_alert(rust::Str title, rust::Str text) {
    DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), "OK");
}

std::int32_t arc_choose(rust::Str title, rust::Str text, rust::Str first, rust::Str second, rust::Str third) {
    return DGAlert(DG_INFORMATION, arc::uni(title), arc::uni(text), GS::UniString(), arc::uni(first),
                   arc::uni(second), arc::uni(third));
}

ArcGuid arc_create_wall(double x1, double y1, double x2, double y2, double height, double thickness, double story) {
    API_Element element = {};
    toolDefaults(element, API_WallID, nullptr);
    element.wall.begC = {x1, y1};
    element.wall.endC = {x2, y2};
    if (!std::isnan(height)) {
        element.wall.height = height;
        element.wall.relativeTopStory = 0; // otherwise the linked top story decides
    }
    set(element.wall.thickness, thickness);
    return create(element, nullptr, story);
}

ArcGuid arc_create_column(double x, double y, double height, double angle, double story) {
    API_Element element = {};
    toolDefaults(element, API_ColumnID, nullptr);
    element.column.origoPos = {x, y};
    if (!std::isnan(height)) {
        element.column.height = height;
        element.column.relativeTopStory = 0;
    }
    set(element.column.axisRotationAngle, angle);
    return create(element, nullptr, story);
}

ArcGuid arc_create_object(rust::Str name, double x, double y, double angle, double width, double depth,
                          double level, double story) {
    API_Element element = {};
    Memo memo;
    toolDefaults(element, API_ObjectID, &memo.data);
    if (!name.empty())
        useLibraryPart(element, memo.data, name);
    element.object.pos = {x, y};
    set(element.object.angle, angle);
    set(element.object.xRatio, width);
    set(element.object.yRatio, depth);
    set(element.object.level, level);
    return create(element, &memo.data, story);
}

void arc_report(rust::Str text) {
    ACAPI_WriteReport("%T", false, arc::uni(text).ToPrintf());
}

void arc_undoable(rust::Str name, UndoAction &action) {
    arc::check(ACAPI_CallUndoableCommand(arc::uni(name), [&]() -> GSErrCode {
        return action.run() ? NoError : APIERR_CANCEL;
    }));
}

rust::Vec<ArcGuid> arc_selection() {
    API_SelectionInfo info = {};
    GS::Array<API_Neig> neigs;
    const GSErrCode err = ACAPI_Selection_Get(&info, &neigs, false);
    BMKillHandle(reinterpret_cast<GSHandle *>(&info.marquee.coords));
    rust::Vec<ArcGuid> out;
    if (err == APIERR_NOSEL)
        return out;
    arc::check(err);
    for (const API_Neig &neig : neigs)
        out.push_back(arc::fromApi(neig.guid));
    return out;
}

rust::Vec<ArcGuid> arc_elements(std::int32_t typeId) {
    GS::Array<API_Guid> list;
#if defined(ServerMainVers_2600)
    const API_ElemType type(static_cast<API_ElemTypeID>(typeId));
#else
    const API_ElemTypeID type = static_cast<API_ElemTypeID>(typeId);
#endif
    arc::check(ACAPI_Element_GetElemList(type, &list));
    rust::Vec<ArcGuid> out;
    for (const API_Guid &guid : list)
        out.push_back(arc::fromApi(guid));
    return out;
}

void arc_delete(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : guids)
        list.Push(arc::toApi(guid));
    arc::check(ACAPI_Element_Delete(list));
}

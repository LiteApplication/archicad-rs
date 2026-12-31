// Documentation output: the Navigator, layouts and drawings, publishing, saving and printing,
// and the add-on's own publisher formats.
#include "cpp/documentation.h"
#include "archicad/src/documentation/bridge.rs.h"

#include "File.hpp"
#include "Location.hpp"
#include "RS.hpp"
#if defined(ServerMainVers_3000)
#include "NativeImage.hpp"
#endif

#include <algorithm>
#include <array>
#include <cstdlib>
#include <type_traits>
#include <utility>

namespace {
GS::UniString guidString(const API_Guid &guid) { return APIGuidToString(guid); }

void copyName(GS::uchar_t *out, rust::Str name) {
    const GS::UniString s = arc::uni(name);
    GS::ucsncpy(out, s.ToUStr().Get(), API_UniLongNameLen - 1);
    out[API_UniLongNameLen - 1] = 0;
}

IO::Location location(rust::Str path) { return IO::Location(arc::uni(path)); }

// ---- Navigator ----

API_NavigatorSet navigatorSet(API_NavigatorMapID map, Int32 *index) {
    API_NavigatorSet set = {};
    set.mapId = map;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_GetNavigatorSet(&set, index));
#else
    arc::check(ACAPI_Navigator(APINavigator_GetNavigatorSetID, &set, index));
#endif
    return set;
}

API_NavigatorItem navigatorItem(API_Guid guid, API_NavigatorMapID map) {
    API_NavigatorItem item = {};
    item.guid = guid;
    item.mapId = map;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_GetNavigatorItem(&guid, &item));
#else
    arc::check(ACAPI_Navigator(APINavigator_GetNavigatorItemID, &guid, &item));
#endif
    return item;
}

void renameItem(API_NavigatorItem &item, rust::Str name) {
    copyName(item.uName, name);
    item.customName = true;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_ChangeNavigatorItem(&item));
#else
    arc::check(ACAPI_Navigator(APINavigator_ChangeNavigatorItemID, &item));
#endif
}

void addChildren(API_NavigatorItem &parent, std::uint32_t depth, rust::Vec<ArcDocItem> &out) {
    if (depth > 32)
        return;
    GS::Array<API_NavigatorItem> children;
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_Navigator_GetNavigatorChildrenItems(&parent, &children);
#else
    const GSErrCode err = ACAPI_Navigator(APINavigator_GetNavigatorChildrenItemsID, &parent, nullptr, &children);
#endif
    // The root has to be listable; a leaf that refuses simply has no children.
    if (depth == 0)
        arc::check(err);
    if (err != NoError)
        return;
    for (API_NavigatorItem child : children) {
        child.mapId = parent.mapId;
        ArcDocItem item;
        item.id = arc::fromApi(child.guid);
        item.parent = arc::fromApi(parent.guid);
        item.database = arc::fromApi(child.db.databaseUnId.elemSetId);
        item.source = arc::fromApi(child.sourceGuid);
        item.name = arc::str(GS::UniString(child.uName));
        item.number = arc::str(GS::UniString(child.uiId));
        item.kind = static_cast<std::int32_t>(child.itemType);
        item.depth = depth;
        out.push_back(std::move(item));
        addChildren(child, depth + 1, out);
    }
}

rust::Vec<ArcDocItem> tree(const API_Guid &root, API_NavigatorMapID map) {
    API_NavigatorItem item = navigatorItem(root, map);
    item.mapId = map;
    rust::Vec<ArcDocItem> out;
    addChildren(item, 0, out);
    return out;
}

// ---- Layouts ----

API_DatabaseInfo database(const API_Guid &id, API_WindowTypeID type) {
    API_DatabaseInfo info = {};
    info.typeID = type;
    info.databaseUnId.elemSetId = id;
    return info;
}

API_DatabaseInfo databaseInfo(const API_Guid &id, API_WindowTypeID type) {
    API_DatabaseInfo info = database(id, type);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_GetDatabaseInfo(&info));
#else
    arc::check(ACAPI_Database(APIDb_GetDatabaseInfoID, &info));
#endif
    return info;
}

GS::Array<API_DatabaseUnId> layoutIds(bool master) {
    GS::Array<API_DatabaseUnId> ids;
#if defined(ServerMainVers_2700)
    arc::check(master ? ACAPI_Database_GetMasterLayoutDatabases(nullptr, &ids)
                      : ACAPI_Database_GetLayoutDatabases(nullptr, &ids));
#else
    arc::check(ACAPI_Database(master ? APIDb_GetMasterLayoutDatabasesID : APIDb_GetLayoutDatabasesID, nullptr, &ids));
#endif
    return ids;
}

// The layout settings, without the custom data Archicad allocates along with them.
API_LayoutInfo layoutSettings(API_DatabaseUnId id) {
    API_LayoutInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_GetLayoutSets(&info, &id));
#else
    arc::check(ACAPI_Environment(APIEnv_GetLayoutSetsID, &info, &id));
#endif
    return info;
}

API_WindowTypeID layoutType(bool master) { return master ? APIWind_MasterLayoutID : APIWind_LayoutID; }

void changeDatabase(API_DatabaseInfo info) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_ChangeCurrentDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_ChangeCurrentDatabaseID, &info));
#endif
}

API_DatabaseInfo currentDatabase() {
    API_DatabaseInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_GetCurrentDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_GetCurrentDatabaseID, &info));
#endif
    return info;
}

// ---- Saving ----

API_FileSavePars fileSave(API_FTypeID type, IO::Location &file) {
    API_FileSavePars pars = {};
    pars.fileTypeID = type;
    pars.file = &file;
    return pars;
}

template <typename Pars> void saveAs(API_FTypeID type, rust::Str path, const Pars &format) {
    IO::Location file = location(path);
    API_FileSavePars pars = fileSave(type, file);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_Save(&pars, &format));
#else
    Pars copy = format;
    arc::check(ACAPI_Automate(APIDo_SaveID, &pars, &copy));
#endif
}

GS::Array<API_IFCTranslatorIdentifier> ifcTranslators() {
    GS::Array<API_IFCTranslatorIdentifier> list;
#if defined(ServerMainVers_2600)
    arc::check(ACAPI_IFC_GetIFCExportTranslatorsList(list));
#else
    arc::check(ACAPI_Goodies(APIAny_GetIFCExportTranslatorsListID, &list));
#endif
    return list;
}

void print(const API_PrintPars *pars) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_Print(pars));
#else
    arc::check(ACAPI_Automate(APIDo_PrintID, const_cast<API_PrintPars *>(pars)));
#endif
}

// ---- Windows and pictures ----

void changeWindow(API_WindowTypeID type) {
    API_WindowInfo info = {};
    info.typeID = type;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_ChangeWindow(&info));
#else
    arc::check(ACAPI_Automate(APIDo_ChangeWindowID, &info));
#endif
}

// Zooms the front window; without a box it fits everything in the window.
void zoom(API_Box *box) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Zoom(box));
#else
    arc::check(ACAPI_Automate(APIDo_ZoomID, box));
#endif
}

#if defined(WINDOWS)
std::int64_t clientArea(HWND window) {
    RECT r = {};
    if (!GetClientRect(window, &r))
        return 0;
    return static_cast<std::int64_t>(r.right) * r.bottom;
}

struct Canvas {
    HWND window;
    std::int64_t area;
};

// The drawing area is the window inside Archicad's main window that shows the most of itself:
// its size less what its own child windows cover.
BOOL CALLBACK findCanvas(HWND window, LPARAM data) {
    if (!IsWindowVisible(window))
        return TRUE;
    std::int64_t area = clientArea(window);
    for (HWND child = GetWindow(window, GW_CHILD); child != nullptr; child = GetWindow(child, GW_HWNDNEXT))
        if (IsWindowVisible(child))
            area -= clientArea(child);
    Canvas &best = *reinterpret_cast<Canvas *>(data);
    if (area > best.area)
        best = {window, area};
    return TRUE;
}

struct WindowDC {
    HWND window;
    HDC dc;
    explicit WindowDC(HWND w) : window(w), dc(GetDC(w)) {}
    ~WindowDC() {
        if (dc != nullptr)
            ReleaseDC(window, dc);
    }
    WindowDC(const WindowDC &) = delete;
};
#endif

// ---- Publisher formats ----

// Items: the number of formats, then four per format (id, label, extension, MIME type).
constexpr short kFormats = 32511;
constexpr std::size_t kMaxFormats = 8; // cargo-archicad enforces the same limit

GS::UniString formatText(Int32 index) {
    GS::UniString out;
    // Stays empty in an add-on built without the resource.
    RSGetIndString(&out, kFormats, index, ACAPI_GetOwnResModule());
    return out;
}

std::size_t formatCount() {
    const rust::String s = arc::str(formatText(1));
    const int count = std::atoi(std::string(s.data(), s.size()).c_str());
    return count < 0 ? 0 : std::min(static_cast<std::size_t>(count), kMaxFormats);
}

GS::UniString formatField(std::size_t format, Int32 field) {
    return formatText(2 + 4 * static_cast<Int32>(format) + field);
}

// Archicad does not say which format it is saving, so each one gets its own callback.
GSErrCode publishFile(std::size_t format, API_SaveMethod method, const char *path, GS::UniString *report) {
    try {
        GS::UniString full;
        IO::Location(path).ToPath(&full);
        const rust::String id = arc::str(formatField(format, 0));
        const rust::String file = arc::str(full);
        const rust::String error = arc_publishing_file(id, static_cast<std::int32_t>(method), file);
        if (error.empty())
            return NoError;
        if (report != nullptr)
            *report = arc::uni(error);
        return APIERR_GENERAL;
    } catch (...) {
        return APIERR_GENERAL;
    }
}

template <std::size_t I>
GSErrCode onPublish(API_SaveMethod method, const char *path, API_UserData *, GS::UniString *report) {
    const arc::Stay stay;
    return publishFile(I, method, path, report);
}

using PublishProc = GSErrCode (*)(API_SaveMethod, const char *, API_UserData *, GS::UniString *);
template <std::size_t... I> std::array<PublishProc, sizeof...(I)> publishProcs(std::index_sequence<I...>) {
    return {{&onPublish<I>...}};
}

// These formats have no options of their own.
GSErrCode noOptions(API_SaveMethod, API_UserData *) { return NoError; }
} // namespace

rust::Vec<ArcDocItem> arc_doc_items(std::int32_t map) {
    const API_NavigatorMapID id = static_cast<API_NavigatorMapID>(map);
    return tree(navigatorSet(id, nullptr).rootGuid, id);
}

rust::Vec<ArcDocSet> arc_doc_publisher_sets() {
    Int32 count = 0;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_GetNavigatorSetNum(&count));
#else
    arc::check(ACAPI_Navigator(APINavigator_GetNavigatorSetNumID, &count));
#endif
    rust::Vec<ArcDocSet> out;
    for (Int32 i = 0; i < count; ++i) {
        const API_NavigatorSet set = navigatorSet(API_PublisherSets, &i);
        const API_NavigatorItem root = navigatorItem(set.rootGuid, API_PublisherSets);
        ArcDocSet item;
        item.id = arc::fromApi(set.rootGuid);
        // The set's own name: the one of its root item can read as "???".
        item.name = arc::str(GS::UniString(set.name));
        if (item.name.empty())
            item.name = arc::str(GS::UniString(root.uName));
        out.push_back(std::move(item));
    }
    return out;
}

rust::Vec<ArcDocItem> arc_doc_publisher_items(const ArcGuid &set) { return tree(arc::toApi(set), API_PublisherSets); }

void arc_doc_open_view(const ArcGuid &id) {
    const GS::UniString guid = guidString(arc::toApi(id));
    const auto text = guid.ToCStr();
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_GoToView(text.Get()));
#else
    arc::check(ACAPI_Automate(APIDo_GoToViewID, const_cast<char *>(static_cast<const char *>(text.Get()))));
#endif
}

namespace {

// The folder the Navigator shows as the view map. The set's root is above it, and what is put
// straight into the root can be neither deleted nor moved.
API_Guid viewMapTop() {
    const API_Guid root = navigatorSet(API_PublicViewMap, nullptr).rootGuid;
    API_Guid top = root;
    for (const ArcDocItem &item : tree(root, API_PublicViewMap))
        if (item.depth == 0)
            top = arc::toApi(item.id);
    return top;
}

} // namespace

ArcGuid arc_doc_save_view(const ArcGuid &source, const ArcGuid &folder, rust::Str name) {
    API_Guid from = arc::toApi(source);
    API_Guid parent = arc::toApi(folder);
    if (parent == APINULLGuid)
        parent = viewMapTop();
    API_Guid created = APINULLGuid;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_CloneProjectMapItemToViewMap(&from, &parent, &created));
#else
    arc::check(ACAPI_Navigator(APINavigator_CloneProjectMapItemToViewMapID, &from, &parent, &created));
#endif
    if (name.size() != 0) {
        API_NavigatorItem item = navigatorItem(created, API_PublicViewMap);
        item.mapId = API_PublicViewMap;
        renameItem(item, name);
    }
    return arc::fromApi(created);
}

ArcGuid arc_doc_new_folder(const ArcGuid &parent, rust::Str name) {
    API_Guid under = arc::toApi(parent);
    if (under == APINULLGuid)
        under = viewMapTop();
    API_NavigatorItem item = {};
    item.mapId = API_PublicViewMap;
    item.itemType = API_FolderNavItem;
    item.customName = true;
    copyName(item.uName, name);
    GS::Guid into = APIGuid2GSGuid(under);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_NewNavigatorView(&item, nullptr, &into));
#else
    arc::check(ACAPI_Navigator(APINavigator_NewNavigatorViewID, &item, nullptr, &into));
#endif
    return arc::fromApi(item.guid);
}

void arc_doc_rename_view(const ArcGuid &id, rust::Str name) {
    API_NavigatorItem item = navigatorItem(arc::toApi(id), API_PublicViewMap);
    item.mapId = API_PublicViewMap;
    renameItem(item, name);
}

void arc_doc_delete_view(const ArcGuid &id) {
    API_Guid guid = arc::toApi(id);
    bool silent = true;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_DeleteNavigatorView(&guid, &silent));
#else
    arc::check(ACAPI_Navigator(APINavigator_DeleteNavigatorViewID, &guid, &silent));
#endif
}

rust::Vec<ArcDocLayout> arc_doc_layouts(bool master) {
    rust::Vec<ArcDocLayout> out;
    for (const API_DatabaseUnId &id : layoutIds(master)) {
        const API_DatabaseInfo info = databaseInfo(id.elemSetId, layoutType(master));
        API_LayoutInfo settings = layoutSettings(id);
        ArcDocLayout layout;
        layout.id = arc::fromApi(id.elemSetId);
        layout.name = arc::str(GS::UniString(info.name));
        layout.number = arc::str(GS::UniString(info.ref));
        layout.width = settings.sizeX;
        layout.height = settings.sizeY;
        layout.left = settings.leftMargin;
        layout.top = settings.topMargin;
        layout.right = settings.rightMargin;
        layout.bottom = settings.bottomMargin;
        delete settings.customData;
        out.push_back(std::move(layout));
    }
    return out;
}

ArcGuid arc_doc_create_master_layout(rust::Str name, double width, double height, double left, double top,
                                     double right, double bottom) {
    API_DatabaseInfo info = {};
    info.typeID = APIWind_MasterLayoutID;
    copyName(info.name, name);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_NewDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_NewDatabaseID, &info));
#endif
    API_LayoutInfo settings = layoutSettings(info.databaseUnId);
    settings.sizeX = width;
    settings.sizeY = height;
    settings.leftMargin = left;
    settings.topMargin = top;
    settings.rightMargin = right;
    settings.bottomMargin = bottom;
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_Navigator_ChangeLayoutSets(&settings, &info.databaseUnId);
#else
    const GSErrCode err = ACAPI_Environment(APIEnv_ChangeLayoutSetsID, &settings, &info.databaseUnId);
#endif
    delete settings.customData;
    arc::check(err);
    return arc::fromApi(info.databaseUnId.elemSetId);
}

ArcGuid arc_doc_create_layout(rust::Str name, const ArcGuid &master) {
    API_DatabaseUnId masterId = {};
    masterId.elemSetId = arc::toApi(master);
    // Archicad refuses a layout without a paper size, so it starts from the master's settings.
    API_LayoutInfo settings = layoutSettings(masterId);
    delete settings.customData;
    settings.customData = nullptr;
    std::memset(settings.layoutName, 0, sizeof(settings.layoutName));
#if defined(ServerMainVers_2600)
    copyName(settings.layoutName, name);
#else
    const GS::UniString text = arc::uni(name);
    std::strncpy(settings.layoutName, text.ToCStr().Get(), sizeof(settings.layoutName) - 1);
#endif
    settings.showMasterBelow = true;
    // Archicad does not say which database it made, so compare the lists.
    const GS::Array<API_DatabaseUnId> before = layoutIds(false);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Navigator_CreateLayout(&settings, &masterId));
#else
    arc::check(ACAPI_Environment(APIEnv_CreateLayoutID, &settings, &masterId));
#endif
    for (const API_DatabaseUnId &id : layoutIds(false))
        if (!before.Contains(id))
            return arc::fromApi(id.elemSetId);
    throw std::runtime_error("the new layout is not in the layout book");
}

void arc_doc_delete_layout(const ArcGuid &id, bool master) {
    API_DatabaseInfo info = databaseInfo(arc::toApi(id), layoutType(master));
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_DeleteDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_DeleteDatabaseID, &info));
#endif
}

ArcDocDatabase arc_doc_show_layout(const ArcGuid &id, bool master) {
    const API_DatabaseInfo old = currentDatabase();
    changeDatabase(database(arc::toApi(id), layoutType(master)));
    ArcDocDatabase previous;
    previous.kind = static_cast<std::int32_t>(old.typeID);
    previous.id = arc::fromApi(old.databaseUnId.elemSetId);
    return previous;
}

void arc_doc_restore_database(const ArcDocDatabase &previous) {
    changeDatabase(database(arc::toApi(previous.id), static_cast<API_WindowTypeID>(previous.kind)));
}

ArcGuid arc_doc_place_drawing(const ArcGuid &view, double x, double y) {
    API_Element element = {};
#if defined(ServerMainVers_2600)
    element.header.type = API_ElemType(API_DrawingID);
#else
    element.header.typeID = API_DrawingID;
#endif
    arc::check(ACAPI_Element_GetDefaults(&element, nullptr));
    element.drawing.drawingGuid = arc::toApi(view);
    element.drawing.pos.x = x;
    element.drawing.pos.y = y;
    element.drawing.anchorPoint = APIAnc_LB;
    // Otherwise `pos` is where the source's own origin goes, not the corner.
    element.drawing.useOwnOrigoAsAnchor = false;
    element.drawing.ratio = 1.0;
    API_ElementMemo memo = {};
    arc::check(ACAPI_Element_Create(&element, &memo));
    return arc::fromApi(element.header.guid);
}

void arc_doc_update_drawings(rust::Slice<const ArcGuid> drawings) {
#if defined(ServerMainVers_2600)
    GS::Array<API_Guid> list;
    for (const ArcGuid &guid : drawings)
        list.Push(arc::toApi(guid));
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Drawing_Update_Drawings(list));
#else
    arc::check(ACAPI_Element_Update_Drawings(list));
#endif
#else
    (void)drawings;
    throw std::runtime_error("updating drawings needs Archicad 26 or newer");
#endif
}

void arc_doc_publish(const ArcGuid &set, rust::Str folder, rust::Slice<const ArcGuid> items) {
    API_PublishPars pars = {};
    pars.guid = arc::toApi(set);
    IO::Location target;
    if (folder.size() != 0) {
        target = location(folder);
        pars.path = &target;
    }
    GS::Array<API_Guid> selected;
    for (const ArcGuid &guid : items)
        selected.Push(arc::toApi(guid));
    GS::Array<API_Guid> *only = items.empty() ? nullptr : &selected;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_Publish(&pars, only));
#else
    arc::check(ACAPI_Automate(APIDo_PublishID, &pars, only));
#endif
}

void arc_doc_save() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_Save());
#else
    arc::check(ACAPI_Automate(APIDo_SaveID));
#endif
}

void arc_doc_save_project(rust::Str path, bool archive) {
    if (archive) {
        API_SavePars_Archive format = {};
        format.texturesOn = true;
        format.backgroundPictOn = true;
        format.propertiesOn = true;
        format.libraryPartsOn = true;
        saveAs(APIFType_A_PlanFile, path, format);
        return;
    }
    IO::Location file = location(path);
    API_FileSavePars pars = fileSave(APIFType_PlanFile, file);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectOperation_Save(&pars));
#else
    arc::check(ACAPI_Automate(APIDo_SaveID, &pars));
#endif
}

void arc_doc_export_pdf(rust::Str path, double width, double height, double left, double top, double right,
                        double bottom) {
    API_SavePars_Pdf format = {};
    format.sizeX = static_cast<float>(width);
    format.sizeY = static_cast<float>(height);
    format.leftMargin = static_cast<float>(left);
    format.topMargin = static_cast<float>(top);
    format.rightMargin = static_cast<float>(right);
    format.bottomMargin = static_cast<float>(bottom);
    saveAs(APIFType_PdfFile, path, format);
}

void arc_doc_export_image(rust::Str path, std::int32_t kind) {
    constexpr API_FTypeID types[] = {APIFType_PNGFile, APIFType_JPEGFile, APIFType_TIFFFile, APIFType_BMPFile,
                                     APIFType_GIFFile};
    if (kind < 0 || kind >= 5)
        throw std::runtime_error("unknown image format");
    API_SavePars_Picture format = {};
#if defined(WINDOWS)
    format.colorDepth = APIColorDepth_TC24;
#else
    format.colorDepth = APIColorDepth_MiC;
#endif
    format.view2D = currentDatabase().typeID != APIWind_3DModelID;
    saveAs(types[kind], path, format);
}

void arc_doc_show_floor_plan(bool whole, double xMin, double yMin, double xMax, double yMax) {
    changeWindow(APIWind_FloorPlanID);
    API_Box box = {};
    box.xMin = xMin;
    box.yMin = yMin;
    box.xMax = xMax;
    box.yMax = yMax;
    zoom(whole ? nullptr : &box);
}

void arc_doc_show_3d() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_ShowAllIn3D());
#else
    arc::check(ACAPI_Automate(APIDo_ShowAllIn3DID));
#endif
    changeWindow(APIWind_3DModelID);
    zoom(nullptr);
}

bool arc_doc_save_3d_image(rust::Str path) {
#if defined(ServerMainVers_3000)
    if (currentDatabase().typeID != APIWind_3DModelID)
        return false;
    NewDisplay::NativeImage image;
    if (ACAPI_View_GetCurrentImage(image, API_ImageSource::From3DWindow) != NoError)
        return false;
    IO::File file(location(path), IO::File::Create);
    arc::check(file.Open(IO::File::WriteEmptyMode));
    const bool written = image.Encode(file, NewDisplay::NativeImage::PNG);
    arc::check(file.Close());
    if (!written)
        throw std::runtime_error("the picture of the 3D window could not be encoded");
    return true;
#else
    static_cast<void>(path);
    return false;
#endif
}

ArcDocImage arc_doc_capture_window() {
#if defined(WINDOWS)
    const HWND main = ACAPI_GetMainWindow();
    if (main == nullptr)
        throw std::runtime_error("Archicad has no main window");
    Canvas canvas = {main, 0};
    EnumChildWindows(main, findCanvas, reinterpret_cast<LPARAM>(&canvas));

    // Paint now, so the window holds the current picture.
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Redraw());
#else
    arc::check(ACAPI_Automate(APIDo_RedrawID));
#endif
    RedrawWindow(canvas.window, nullptr, nullptr, RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
    GdiFlush();

    RECT client = {};
    if (!GetClientRect(canvas.window, &client) || client.right <= 0 || client.bottom <= 0)
        throw std::runtime_error("the drawing window has no size (is Archicad minimized?)");
    const int width = client.right;
    const int height = client.bottom;

    // The window's own device context, never the screen's.
    const WindowDC source(canvas.window);
    if (source.dc == nullptr)
        throw std::runtime_error("the drawing window cannot be read");
    const std::unique_ptr<std::remove_pointer_t<HDC>, decltype(&DeleteDC)> memory(CreateCompatibleDC(source.dc),
                                                                                  &DeleteDC);
    const std::unique_ptr<std::remove_pointer_t<HBITMAP>, decltype(&DeleteObject)> bitmap(
        CreateCompatibleBitmap(source.dc, width, height), &DeleteObject);
    if (memory == nullptr || bitmap == nullptr)
        throw std::runtime_error("no memory for a picture of the window");
    const HGDIOBJ previous = SelectObject(memory.get(), bitmap.get());
    const BOOL copied = BitBlt(memory.get(), 0, 0, width, height, source.dc, 0, 0, SRCCOPY);
    // GetDIBits wants the bitmap out of every device context.
    SelectObject(memory.get(), previous);
    if (!copied)
        throw std::runtime_error("copying the drawing window failed");

    BITMAPINFO info = {};
    info.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height; // top row first
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    std::vector<std::uint8_t> bgrx(static_cast<std::size_t>(width) * static_cast<std::size_t>(height) * 4);
    if (GetDIBits(memory.get(), bitmap.get(), 0, static_cast<UINT>(height), bgrx.data(), &info, DIB_RGB_COLORS) !=
        height)
        throw std::runtime_error("reading the picture of the window failed");

    ArcDocImage out;
    out.width = static_cast<std::uint32_t>(width);
    out.height = static_cast<std::uint32_t>(height);
    out.rgb.reserve(bgrx.size() / 4 * 3);
    for (std::size_t i = 0; i < bgrx.size(); i += 4) {
        out.rgb.push_back(bgrx[i + 2]);
        out.rgb.push_back(bgrx[i + 1]);
        out.rgb.push_back(bgrx[i]);
    }
    return out;
#else
    throw std::runtime_error("capturing a window is only available on Windows");
#endif
}

rust::Vec<rust::String> arc_doc_ifc_translators() {
    rust::Vec<rust::String> out;
    for (const API_IFCTranslatorIdentifier &translator : ifcTranslators())
        out.push_back(arc::str(translator.name));
    return out;
}

void arc_doc_export_ifc(rust::Str path, rust::Str translator, std::int32_t elements) {
    const GS::UniString wanted = arc::uni(translator);
    const GS::Array<API_IFCTranslatorIdentifier> translators = ifcTranslators();
    for (const API_IFCTranslatorIdentifier &candidate : translators) {
        if (!wanted.IsEmpty() && candidate.name != wanted)
            continue;
        API_SavePars_Ifc format = {};
        format.subType = API_IFC;
        format.translatorIdentifier = candidate;
        format.elementsToIfcExport = static_cast<API_ElementsToIfcExportID>(elements);
        saveAs(APIFType_IfcFile, path, format);
        return;
    }
    throw std::runtime_error("there is no such IFC export translator");
}

void arc_doc_print() { print(nullptr); }

bool arc_doc_is_demo() {
#if defined(ServerMainVers_2700)
    return (ACAPI_Licensing_GetProtectionMode() & APIPROT_DEMO_MASK) != 0;
#elif defined(ServerMainVers_2600)
    return (ACAPI_Protection_GetProtectionMode() & APIPROT_DEMO_MASK) != 0;
#else
    API_ProtectionInfo info;
    arc::check(ACAPI_Environment(APIEnv_ProtectionDataID, &info));
    return (info.protMode & APIPROT_DEMO_MASK) != 0;
#endif
}

#if defined(ServerMainVers_2700)
namespace {
// The parameter list of a call to another add-on, with string parameters only.
struct AddOnParameters {
    GSHandle handle = nullptr;
    AddOnParameters() { arc::check(ACAPI_AddOnAddOnCommunication_InitMDCLParameterList(&handle)); }
    ~AddOnParameters() { ACAPI_AddOnAddOnCommunication_FreeMDCLParameterList(&handle); }
    AddOnParameters(const AddOnParameters &) = delete;
    AddOnParameters &operator=(const AddOnParameters &) = delete;

    void add(const char *name, const char *value) {
        API_MDCLParameter parameter = {};
        parameter.name = name;
        parameter.type = MDCLPar_string;
        parameter.string_par = value;
        arc::check(ACAPI_AddOnAddOnCommunication_AddMDCLParameter(handle, &parameter));
    }

    // A file, as the URL the DXF/DWG add-on takes, no longer than the DevKit's example allows.
    void addFile(const char *name, const IO::Location &file) {
        GS::UniString url;
        arc::check(file.ToURL(&url));
        const std::string text(url.ToCStr(0, MaxUSize, CC_UTF8).Get());
        if (text.size() >= 512)
            throw std::runtime_error("the path is too long for the DXF/DWG add-on");
        add(name, text.c_str());
    }
};
} // namespace
#endif

void arc_doc_export_dwg(rust::Str path, rust::Str translator) {
#if defined(ServerMainVers_2700)
    // The DXF/DWG add-on and its commands, as in the DevKit's Communication_Manager example.
    const API_ModulID addOn = {1198731108, 1322668197};
    arc::check(ACAPI_AddOnAddOnCommunication_Test(&addOn, 'SAV2', 1));

    IO::Location config;
    if (translator.empty()) {
        AddOnParameters query;
        query.add("Mode", "Default");
        arc::check(ACAPI_AddOnAddOnCommunication_Call(&addOn, 'GDCO', 1, query.handle,
                                                      reinterpret_cast<GSPtr>(&config), true));
    } else {
        config = location(translator);
    }

    AddOnParameters parameters;
    parameters.addFile("FileName", location(path));
    parameters.addFile("ConfigFile", config);
    arc::check(ACAPI_AddOnAddOnCommunication_Call(&addOn, 'SAV2', 1, parameters.handle, nullptr, true));
#else
    throw std::runtime_error("exporting DWG or DXF needs Archicad 27 or later");
#endif
}

void arc_doc_print_with(std::int32_t area, std::int32_t scale, bool fit, bool grid, bool black) {
    API_PrintPars pars = {};
    pars.printArea = static_cast<char>(area);
    pars.scale = static_cast<short>(scale);
    pars.scaleFitToPage = fit;
    pars.grid = grid;
    pars.fixText = true;
    pars.allColorsToBlack = black;
    pars.printAlignment = APIAnc_MM;
    print(&pars);
}

bool arc_publishing_declared(rust::Str id) {
    const GS::UniString wanted = arc::uni(id);
    for (std::size_t i = 0; i < formatCount(); ++i)
        if (formatField(i, 0) == wanted)
            return true;
    return false;
}

GSErrCode arc_publishing_register() {
    GSErrCode err = NoError;
    for (std::size_t i = 0; i < formatCount() && err == NoError; ++i) {
        API_PublishFormatData data = {};
        data.popUpText = formatField(i, 1);
        data.fileExtText2D = formatField(i, 2);
        data.fileExtText3D = formatField(i, 2);
        data.mimeType = formatField(i, 3);
        data.windowTypes.Push(APIWind_AllID);
        data.singleFile = false;
        data.iconID = 0; // none
#if defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_RegisterPublishFormat(data);
#else
        err = ACAPI_Register_PublishFormat(data);
#endif
    }
    return err;
}

GSErrCode arc_publishing_install() {
    GSErrCode err = NoError;
    const auto procs = publishProcs(std::make_index_sequence<kMaxFormats>());
    for (std::size_t i = 0; i < formatCount() && err == NoError; ++i) {
        const GS::UniString mime = formatField(i, 3);
        const auto type = mime.ToCStr();
#if defined(ServerMainVers_3000)
        err = ACAPI_AddOnIntegration_InstallPublisherSaveWithOptionMethod(type.Get(), procs[i]);
        if (err == NoError)
            err = ACAPI_AddOnIntegration_InstallPublisherSaveOption(type.Get(), noOptions);
        if (err == NoError)
            err = ACAPI_AddOnIntegration_InstallPublisherSaveInitialOption(type.Get(), noOptions);
#elif defined(ServerMainVers_2700)
        err = ACAPI_AddOnIntegration_InstallPublisherSaveMethod(type.Get(), procs[i]);
        if (err == NoError)
            err = ACAPI_AddOnIntegration_InstallPublisherSaveOption(type.Get(), noOptions);
#else
        err = ACAPI_Install_PublisherSaveMethod(type.Get(), procs[i]);
        if (err == NoError)
            err = ACAPI_Install_PublisherSaveOption(type.Get(), noOptions);
#endif
    }
    return err;
}

void arc_publishing_free() {
    try {
        arc_publishing_shutdown();
    } catch (...) {
    }
}

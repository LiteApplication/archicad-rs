// Zooming, element bounds, highlighting and the settings of the 3D window.
#include "cpp/view.h"
#include "archicad/src/view/bridge.rs.h"

namespace {
// Fails for a GUID that names no element, so that Archicad is never handed one.
API_Elem_Head headOf(const ArcGuid &guid) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&head));
    return head;
}

void redraw() {
    // Only refreshes the picture; there is nothing to do about a failure.
#if defined(ServerMainVers_2700)
    ACAPI_View_Redraw();
#else
    ACAPI_Automate(APIDo_RedrawID);
#endif
}

API_RGBAColor colorAt(rust::Slice<const double> values, std::size_t at) {
    API_RGBAColor color = {};
    color.f_red = values[at];
    color.f_green = values[at + 1];
    color.f_blue = values[at + 2];
    color.f_alpha = values[at + 3];
    return color;
}

API_3DProjectionInfo projectionInfo() {
    API_3DProjectionInfo info;
    BNZeroMemory(&info, sizeof info);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Get3DProjectionSets(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_Get3DProjectionSetsID, &info));
#endif
    return info;
}

void changeProjection(API_3DProjectionInfo &info, bool *switchOnly) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Change3DProjectionSets(&info, switchOnly));
#else
    arc::check(ACAPI_Environment(APIEnv_Change3DProjectionSetsID, &info, switchOnly));
#endif
}

// The cutting planes, with the handle of their shapes freed also when something fails.
struct Cutting {
    API_3DCutPlanesInfo info;

    Cutting() {
        BNZeroMemory(&info, sizeof info);
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_View_Get3DCuttingPlanes(&info));
#else
        arc::check(ACAPI_Environment(APIEnv_Get3DCuttingPlanesID, &info, nullptr));
#endif
    }
    ~Cutting() { dispose(); }
    Cutting(const Cutting &) = delete;

    void dispose() {
        if (info.shapes != nullptr)
            BMKillHandle(reinterpret_cast<GSHandle *>(&info.shapes));
    }

    void change() {
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_View_Change3DCuttingPlanes(&info));
#else
        arc::check(ACAPI_Environment(APIEnv_Change3DCuttingPlanesID, &info, nullptr));
#endif
    }
};

std::int32_t surfaceNumber(const API_AttributeIndex &index) {
#if defined(ServerMainVers_2700)
    return index.ToInt32_Deprecated();
#else
    return index;
#endif
}

// Zero stands for no surface; any other must exist.
API_AttributeIndex surfaceIndex(std::int32_t index) {
#if defined(ServerMainVers_2700)
    const API_AttributeIndex out = ACAPI_CreateAttributeIndex(index);
#else
    const API_AttributeIndex out = static_cast<API_AttributeIndex>(index);
#endif
    if (index != 0) {
        API_Attribute attribute = {};
        attribute.header.typeID = API_MaterialID;
        attribute.header.index = out;
        arc::check(ACAPI_Attribute_Get(&attribute));
        // Surfaces own memory that has to be given back.
        delete attribute.material.texture.fileLoc;
    }
    return out;
}

GS::Array<GS::UniString> styleList(GS::UniString &current) {
    GS::Array<GS::UniString> names;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Get3DStyleList(&names, &current));
#else
    arc::check(ACAPI_Environment(APIEnv_Get3DStyleListID, &names, &current));
#endif
    return names;
}
} // namespace

void arc_view_zoom_to(rust::Slice<const ArcGuid> guids) {
    GS::Array<API_Guid> elements;
    for (const ArcGuid &guid : guids)
        elements.Push(headOf(guid).guid);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_ZoomToElements(&elements));
#else
    arc::check(ACAPI_Automate(APIDo_ZoomToElementsID, &elements));
#endif
}

void arc_view_zoom_to_fit() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Zoom(nullptr));
#else
    arc::check(ACAPI_Automate(APIDo_ZoomID, nullptr));
#endif
}

void arc_view_zoom_to_selection() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_ZoomToSelected());
#else
    arc::check(ACAPI_Automate(APIDo_ZoomToSelectedID));
#endif
}

RawArea arc_view_zoom() {
    API_Box box = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_GetZoom(&box));
#else
    arc::check(ACAPI_Database(APIDb_GetZoomID, &box));
#endif
    return RawArea{box.xMin, box.yMin, box.xMax, box.yMax};
}

// ACAPI_View_SetZoom leaves the window as it is; this zooms what is in front.
void arc_view_set_zoom(double x_min, double y_min, double x_max, double y_max) {
    API_Box box = {};
    box.xMin = x_min;
    box.yMin = y_min;
    box.xMax = x_max;
    box.yMax = y_max;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Zoom(&box));
#else
    arc::check(ACAPI_Automate(APIDo_ZoomID, &box));
#endif
}

RawBox arc_view_bounds(const ArcGuid &guid) {
    API_Elem_Head head = headOf(guid);
    API_Box3D box = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Element_CalcBounds(&head, &box));
#else
    arc::check(ACAPI_Database(APIDb_CalcBoundsID, &head, &box));
#endif
    return RawBox{box.xMin, box.yMin, box.zMin, box.xMax, box.yMax, box.zMax};
}

void arc_view_highlight(rust::Slice<const ArcGuid> guids, rust::Slice<const double> colors, bool wireframe,
                        rust::Slice<const double> others) {
    if (colors.size() != guids.size() * 4)
        throw std::runtime_error("one color per element");
    GS::HashTable<API_Guid, API_RGBAColor> table;
    for (std::size_t i = 0; i < guids.size(); ++i)
        table.Add(headOf(guids[i]).guid, colorAt(colors, i * 4));
#if defined(ServerMainVers_2600)
    GS::Optional<API_RGBAColor> rest;
    if (others.size() == 4)
        rest = colorAt(others, 0);
#if defined(ServerMainVers_2700)
    ACAPI_UserInput_SetElementHighlight(table, wireframe, rest);
#else
    ACAPI_Interface_SetElementHighlight(table, wireframe, rest);
#endif
#else
    if (!others.empty())
        throw std::runtime_error("coloring the other elements needs Archicad 26 or later");
    arc::check(ACAPI_Interface(APIIo_HighlightElementsID, &table, &wireframe));
#endif
    redraw();
}

void arc_view_clear_highlight() {
#if defined(ServerMainVers_2700)
    ACAPI_UserInput_ClearElementHighlight();
#elif defined(ServerMainVers_2600)
    ACAPI_Interface_ClearElementHighlight();
#else
    GS::HashTable<API_Guid, API_RGBAColor> none;
    bool wireframe = false;
    arc::check(ACAPI_Interface(APIIo_HighlightElementsID, &none, &wireframe));
#endif
    redraw();
}

void arc_view_show_selection_in_3d() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_ShowSelectionIn3D());
#else
    arc::check(ACAPI_Automate(APIDo_ShowSelectionIn3DID));
#endif
}

void arc_view_show_all_in_3d() {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_ShowAllIn3D());
#else
    arc::check(ACAPI_Automate(APIDo_ShowAllIn3DID));
#endif
}

RawProjection arc_view_projection() {
    const API_3DProjectionInfo info = projectionInfo();
    RawProjection out;
    out.perspective = info.isPersp;
    out.two_point = false;
    out.preset = 0;
    if (info.isPersp) {
        const API_PerspPars &p = info.u.persp;
        out.two_point = p.isTwoPointPersp;
        for (const double value : {p.azimuth, p.viewCone, p.rollAngle, p.distance, p.pos.x, p.pos.y, p.cameraZ,
                                   p.target.x, p.target.y, p.targetZ})
            out.values.push_back(value);
    } else {
        const API_AxonoPars &a = info.u.axono;
        out.preset = a.projMod;
        out.values.push_back(a.azimuth);
        for (const double value : a.tranmat.tmx)
            out.values.push_back(value);
        for (const double value : a.invtranmat.tmx)
            out.values.push_back(value);
    }
    return out;
}

void arc_view_set_projection(const RawProjection &projection) {
    if (projection.values.size() != (projection.perspective ? 10u : 25u))
        throw std::runtime_error("incomplete projection");
    // Starting from the current settings keeps those of the sun.
    API_3DProjectionInfo info = projectionInfo();
    const auto &v = projection.values;
    info.isPersp = projection.perspective;
    if (projection.perspective) {
        API_PerspPars &p = info.u.persp;
        p.azimuth = v[0];
        p.viewCone = v[1];
        p.rollAngle = v[2];
        p.distance = v[3];
        p.pos.x = v[4];
        p.pos.y = v[5];
        p.cameraZ = v[6];
        p.target.x = v[7];
        p.target.y = v[8];
        p.targetZ = v[9];
        p.isTwoPointPersp = projection.two_point;
    } else {
        API_AxonoPars &a = info.u.axono;
        a.azimuth = v[0];
        a.projMod = static_cast<short>(projection.preset);
        for (std::size_t i = 0; i < 12; ++i) {
            a.tranmat.tmx[i] = v[1 + i];
            a.invtranmat.tmx[i] = v[13 + i];
        }
    }
    changeProjection(info, nullptr);
}

void arc_view_set_perspective_mode(bool perspective) {
    API_3DProjectionInfo info = projectionInfo();
    if (info.isPersp == perspective)
        return;
    info.isPersp = perspective;
    bool switchOnly = true;
    changeProjection(info, &switchOnly);
}

RawCutting arc_view_cutting() {
    const Cutting cutting;
    RawCutting out;
    out.enabled = cutting.info.isCutPlanes;
    if (cutting.info.shapes != nullptr) {
        for (short i = 0; i < cutting.info.nShapes; ++i) {
            const API_3DCutShapeType &shape = (*cutting.info.shapes)[i];
            out.planes.push_back(RawCutPlane{shape.pa, shape.pb, shape.pc, shape.pd, shape.cutPen,
                                             surfaceNumber(shape.cutMater), shape.cutStatus});
        }
    }
    return out;
}

void arc_view_set_cutting_enabled(bool enabled) {
    Cutting cutting;
    cutting.info.isCutPlanes = enabled;
    cutting.change();
}

void arc_view_set_cutting_planes(rust::Slice<const RawCutPlane> planes) {
    std::vector<API_3DCutShapeType> shapes;
    for (const RawCutPlane &plane : planes) {
        API_3DCutShapeType shape;
        BNZeroMemory(&shape, sizeof shape);
        shape.pa = plane.x1;
        shape.pb = plane.y1;
        shape.pc = plane.x2;
        shape.pd = plane.y2;
        shape.cutPen = plane.pen;
        shape.cutMater = surfaceIndex(plane.surface);
        shape.cutStatus = plane.status;
        shapes.push_back(shape);
    }
    Cutting cutting;
    cutting.dispose();
    cutting.info.nShapes = static_cast<short>(shapes.size());
    if (!shapes.empty()) {
        cutting.info.shapes = reinterpret_cast<API_3DCutShapeType **>(BMAllocateHandle(
            static_cast<GSSize>(shapes.size() * sizeof(API_3DCutShapeType)), ALLOCATE_CLEAR, 0));
        if (cutting.info.shapes == nullptr)
            throw std::runtime_error("out of memory");
        for (std::size_t i = 0; i < shapes.size(); ++i)
            (*cutting.info.shapes)[i] = shapes[i];
    }
    cutting.change();
}

RawStyles arc_view_styles() {
    RawStyles out;
    GS::UniString current;
    for (const GS::UniString &name : styleList(current))
        out.names.push_back(arc::str(name));
    out.current = arc::str(current);
    return out;
}

void arc_view_set_style(rust::Str name) {
    const GS::UniString wanted = arc::uni(name);
    GS::UniString current;
    if (!styleList(current).Contains(wanted))
        throw std::runtime_error("there is no 3D style with this name");
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_SetCurrent3DStyle(&wanted));
#else
    arc::check(ACAPI_Environment(APIEnv_SetCurrent3DStyleID, const_cast<GS::UniString *>(&wanted)));
#endif
}

namespace {
template <typename Info> RawPlace toPlace(const Info &info) {
    return RawPlace{static_cast<std::int32_t>(info.typeID), info.index, arc::fromApi(info.databaseUnId.elemSetId)};
}

template <typename Info> Info fromPlace(const RawPlace &place) {
    Info info = {};
    info.typeID = static_cast<API_WindowTypeID>(place.type_id);
    info.index = place.index;
    info.databaseUnId.elemSetId = arc::toApi(place.id);
    return info;
}
} // namespace

RawPlace arc_view_window() {
    API_WindowInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_GetCurrentWindow(&info));
#else
    arc::check(ACAPI_Database(APIDb_GetCurrentWindowID, &info));
#endif
    return toPlace(info);
}

RawPlace arc_view_database() {
    API_DatabaseInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_GetCurrentDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_GetCurrentDatabaseID, &info));
#endif
    return toPlace(info);
}

void arc_view_change_window(const RawPlace &place) {
    API_WindowInfo info = fromPlace<API_WindowInfo>(place);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_ChangeWindow(&info));
#else
    arc::check(ACAPI_Automate(APIDo_ChangeWindowID, &info));
#endif
}

void arc_view_change_database(const RawPlace &place) {
    API_DatabaseInfo info = fromPlace<API_DatabaseInfo>(place);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Database_ChangeCurrentDatabase(&info));
#else
    arc::check(ACAPI_Database(APIDb_ChangeCurrentDatabaseID, &info));
#endif
}

void arc_view_go_to_story(std::int16_t story) {
    API_StoryCmdType command = {};
    command.action = APIStory_GoTo;
    command.index = story;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_ProjectSetting_ChangeStorySettings(&command));
#else
    arc::check(ACAPI_Environment(APIEnv_ChangeStorySettingsID, &command));
#endif
}

bool arc_view_exists(const ArcGuid &guid) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    return ACAPI_Element_GetHeader(&head) == NoError;
}

RawFilter arc_view_filter() {
    RawFilter out = {};
#if defined(ServerMainVers_2600)
    API_3DFilterAndCutSettings settings{};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Get3DImageSets(&settings));
#else
    arc::check(ACAPI_Environment(APIEnv_Get3DImageSetsID, &settings));
#endif
    out.supported = true;
    out.first_story = settings.firstStory3D;
    out.last_story = settings.lastStory3D;
    out.all_stories = settings.allStories;
    out.outside_marquee = static_cast<std::int32_t>(settings.marqueeFilter.elemsInMarquee);
    out.trim_to_marquee = settings.marqueeFilter.trimToMarquee;
    out.marquee_story = settings.marqueeFilter.marqueeStory;
    out.marquee_type = static_cast<std::int32_t>(settings.marqueeFilter.marqueeType);
    out.trim_to_stories = settings.trimToStoryRange;
    out.mode = static_cast<std::int32_t>(settings.filterMode);
    for (const auto &entry : settings.elemTypeFilter) {
        out.types.push_back(static_cast<std::int32_t>(entry.first));
        out.visible.push_back(entry.second);
    }
#endif
    return out;
}

void arc_view_set_filter(const RawFilter &filter) {
#if defined(ServerMainVers_2600)
    if (filter.types.size() != filter.visible.size())
        throw std::runtime_error("incomplete element filter");
    API_3DFilterAndCutSettings settings{};
    settings.firstStory3D = filter.first_story;
    settings.lastStory3D = filter.last_story;
    settings.allStories = filter.all_stories;
    settings.marqueeFilter.elemsInMarquee = static_cast<API_MarqueeConversionFilter>(filter.outside_marquee);
    settings.marqueeFilter.trimToMarquee = filter.trim_to_marquee;
    settings.marqueeFilter.marqueeStory = filter.marquee_story;
    settings.marqueeFilter.marqueeType = static_cast<API_MarqueeType>(filter.marquee_type);
    settings.trimToStoryRange = filter.trim_to_stories;
    settings.filterMode = static_cast<API_3DFilterModeID>(filter.mode);
    for (std::size_t i = 0; i < filter.types.size(); ++i) {
        // This one would override every other type.
        const API_ElemTypeID type = static_cast<API_ElemTypeID>(filter.types[i]);
        if (type != API_ZombieElemID)
            settings.elemTypeFilter[type] = filter.visible[i];
    }
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_View_Change3DImageSets(&settings));
#else
    arc::check(ACAPI_Environment(APIEnv_Change3DImageSetsID, &settings));
#endif
#else
    static_cast<void>(filter);
    throw std::runtime_error("the 3D element filter needs Archicad 26 or later");
#endif
}

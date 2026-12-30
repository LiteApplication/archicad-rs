// Input in the model window. ACAPI_Interface up to Archicad 26, ACAPI_UserInput_* from 27 on.
#include "cpp/input.h"
#include "archicad/src/input/bridge.rs.h"

namespace {
// The info box takes a fixed-size string in the system's code page.
template <std::size_t N> void setPrompt(char (&target)[N], rust::Str prompt) {
    CHTruncate(arc::uni(prompt).ToCStr(0, MaxUSize, CC_Default).Get(), target, N);
}

// False when the user cancelled.
bool finished(GSErrCode err) {
    if (err == APIERR_CANCEL)
        return false;
    if (err == APIERR_BADWINDOW)
        throw std::runtime_error("this window does not take input: switch to the floor plan or the 3D window");
    arc::check(err);
    return true;
}

bool getPoint(API_GetPointType &info, RubberLineInfoProc *rubber = nullptr, Get3DComponentProc *over = nullptr) {
#if defined(ServerMainVers_2700)
    return finished(ACAPI_UserInput_GetPoint(&info, rubber, over));
#else
    return finished(ACAPI_Interface(APIIo_GetPointID, &info, reinterpret_cast<void *>(rubber),
                                    reinterpret_cast<void *>(over)));
#endif
}

bool getLine(API_GetLineType &info, RubberLineInfoProc *rubber = nullptr) {
#if defined(ServerMainVers_2700)
    return finished(ACAPI_UserInput_GetLine(&info, rubber));
#else
    return finished(ACAPI_Interface(APIIo_GetLineID, &info, reinterpret_cast<void *>(rubber)));
#endif
}

// The input callbacks take no user data, so the closures of the running input are kept here.
// Rust refuses to start a second input while one of them is set.
struct Preview {
    static Preview *current;
    Feedback &feedback;
    // What is on screen for the last position. Drawing is XOR, so drawing it again erases it.
    bool drawn = false;
    double x = 0, y = 0, z = 0;
    std::vector<double> lines;

    explicit Preview(Feedback &f) : feedback(f) { current = this; }
    ~Preview() { current = nullptr; }
};
Preview *Preview::current = nullptr;

void drawLine(const API_Coord3D &from, const API_Coord3D &to) {
    API_RubberLineType line = {};
    line.c1 = from;
    line.c2 = to;
    line.lineThick = APIRubberLine_Simple;
#if defined(ServerMainVers_2700)
    ACAPI_UserInput_DrawRubberLine(&line);
#else
    ACAPI_Interface(APIIo_DrawRubberLineID, &line, nullptr);
#endif
}

void onMouseMove(const API_RubberLineInfo *info) {
    Preview *preview = Preview::current;
    if (preview == nullptr)
        return;
    try {
        const API_Coord3D &at = info->actCoord;
        // The closure is asked once per position, so erasing always matches drawing.
        if (!preview->drawn || preview->x != at.x || preview->y != at.y || preview->z != at.z) {
            const rust::Vec<double> lines = preview->feedback.draw(at.x, at.y);
            preview->lines.assign(lines.begin(), lines.end());
            preview->drawn = true;
            preview->x = at.x;
            preview->y = at.y;
            preview->z = at.z;
        }
        for (std::size_t i = 0; i + 4 <= preview->lines.size(); i += 4) {
            const double *p = preview->lines.data() + i;
            drawLine({p[0], p[1], at.z}, {p[2], p[3], at.z});
        }
    } catch (...) {
    }
}

void onHover(const API_Get3DComponentType *info) {
    Preview *preview = Preview::current;
    if (preview == nullptr || info->guid == APINULLGuid)
        return;
    try {
        preview->feedback.over(arc::fromApi(info->guid), info->c3.x, info->c3.y, info->c3.z, info->normal.x,
                               info->normal.y, info->normal.z);
    } catch (...) {
    }
}

bool onFloorPlan() {
    API_DatabaseInfo database = {};
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_Database_GetCurrentDatabase(&database);
#else
    const GSErrCode err = ACAPI_Database(APIDb_GetCurrentDatabaseID, &database);
#endif
    return err == NoError && database.typeID == APIWind_FloorPlanID;
}

// A click inside a slab, zone and so on hits no edge or node, so Archicad reports nothing there.
API_Guid areaElementAt(const API_Coord3D &at) {
    for (const API_ElemTypeID type : {API_ZoneID, API_HatchID, API_RoofID, API_SlabID, API_MeshID}) {
        API_ElemSearchPars pars = {};
#if defined(ServerMainVers_2600)
        pars.type = API_ElemType(type);
#else
        pars.typeID = type;
#endif
        pars.loc.x = at.x;
        pars.loc.y = at.y;
        pars.z = 1.0e6; // search downwards from far above
        pars.filterBits = APIFilt_OnVisLayer | APIFilt_OnActFloor;
        API_Guid found = APINULLGuid;
#if defined(ServerMainVers_2700)
        const GSErrCode err = ACAPI_Element_SearchElementByCoord(&pars, &found);
#else
        const GSErrCode err = ACAPI_Goodies(APIAny_SearchElementByCoordID, &pars, &found);
#endif
        // An error only means that there is none of this type here.
        if (err == NoError && found != APINULLGuid)
            return found;
    }
    return APINULLGuid;
}
} // namespace

bool arc_input_point(rust::Str prompt, double &x, double &y) {
    API_GetPointType info = {};
    setPrompt(info.prompt, prompt);
    if (!getPoint(info))
        return false;
    x = info.pos.x;
    y = info.pos.y;
    return true;
}

bool arc_input_point_fed(rust::Str prompt, Feedback &feedback, double &x, double &y) {
    API_GetPointType info = {};
    setPrompt(info.prompt, prompt);
    Preview preview(feedback);
    if (!getPoint(info, onMouseMove, onHover))
        return false;
    x = info.pos.x;
    y = info.pos.y;
    return true;
}

static bool lineFrom(rust::Str prompt, double fromX, double fromY, RubberLineInfoProc *rubber, double &x,
                     double &y) {
    API_GetLineType info = {};
    setPrompt(info.prompt, prompt);
    info.startCoord.x = fromX;
    info.startCoord.y = fromY;
    info.disableDefaultFeedback = false; // Archicad draws the rubber line
    if (!getLine(info, rubber))
        return false;
    x = info.pos.x;
    y = info.pos.y;
    return true;
}

bool arc_input_line_from(rust::Str prompt, double fromX, double fromY, double &x, double &y) {
    return lineFrom(prompt, fromX, fromY, nullptr, x, y);
}

bool arc_input_line_fed(rust::Str prompt, double fromX, double fromY, Feedback &feedback, double &x, double &y) {
    Preview preview(feedback);
    return lineFrom(prompt, fromX, fromY, onMouseMove, x, y);
}

bool arc_input_arc(rust::Str prompt, double centerX, double centerY, double fromX, double fromY,
                   Feedback &feedback, double &x, double &y, bool &negative) {
    API_GetArcType info = {};
    setPrompt(info.prompt, prompt);
    info.origo.x = centerX;
    info.origo.y = centerY;
    info.startCoord.x = fromX;
    info.startCoord.y = fromY;
    info.startCoordGiven = true;
    Preview preview(feedback);
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_UserInput_GetArc(&info, onMouseMove);
#else
    const GSErrCode err = ACAPI_Interface(APIIo_GetArcID, &info, reinterpret_cast<void *>(onMouseMove));
#endif
    if (!finished(err))
        return false;
    x = info.pos.x;
    y = info.pos.y;
    negative = info.negArc;
    return true;
}

rust::Vec<ArcGuid> arc_input_element(rust::Str prompt) {
    rust::Vec<ArcGuid> out;
    // Asks again after a click on nothing; Esc ends it.
    for (;;) {
        API_GetPointType info = {};
        setPrompt(info.prompt, prompt);
        info.enableQuickSelection = true; // highlights what a click would hit
        if (!getPoint(info))
            return out;
        API_Guid guid = APINULLGuid;
        if (info.neig.neigID != APINeig_None)
            guid = info.neig.guid;
        else if (onFloorPlan())
            guid = areaElementAt(info.pos);
        if (guid != APINULLGuid) {
            out.push_back(arc::fromApi(guid));
            return out;
        }
    }
}

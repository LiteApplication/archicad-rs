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

bool getPoint(API_GetPointType &info) {
#if defined(ServerMainVers_2700)
    return finished(ACAPI_UserInput_GetPoint(&info));
#else
    return finished(ACAPI_Interface(APIIo_GetPointID, &info, nullptr));
#endif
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

bool arc_input_line_from(rust::Str prompt, double fromX, double fromY, double &x, double &y) {
    API_GetLineType info = {};
    setPrompt(info.prompt, prompt);
    info.startCoord.x = fromX;
    info.startCoord.y = fromY;
    info.disableDefaultFeedback = false; // Archicad draws the rubber line
#if defined(ServerMainVers_2700)
    const GSErrCode err = ACAPI_UserInput_GetLine(&info);
#else
    const GSErrCode err = ACAPI_Interface(APIIo_GetLineID, &info, nullptr);
#endif
    if (!finished(err))
        return false;
    x = info.pos.x;
    y = info.pos.y;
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

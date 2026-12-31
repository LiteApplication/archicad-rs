#include "cpp/databases.h"
#include "archicad/src/databases/bridge.rs.h"

namespace {
// The order of `DatabaseKind`.
const API_WindowTypeID Kinds[] = {
    APIWind_FloorPlanID,         APIWind_SectionID,   APIWind_ElevationID,
    APIWind_InteriorElevationID, APIWind_DetailID,    APIWind_WorksheetID,
    APIWind_DocumentFrom3DID,    APIWind_LayoutID,    APIWind_MasterLayoutID,
    APIWind_3DModelID,
};
constexpr std::int32_t KindCount = sizeof Kinds / sizeof *Kinds;

std::int32_t kindCode(API_WindowTypeID type) {
    for (std::int32_t i = 0; i < KindCount; ++i)
        if (Kinds[i] == type)
            return i;
    return KindCount;
}

GS::Array<API_DatabaseUnId> databaseIds(API_WindowTypeID type) {
    GS::Array<API_DatabaseUnId> ids;
#if defined(ServerMainVers_2700)
    switch (type) {
    case APIWind_SectionID: arc::check(ACAPI_Database_GetSectionDatabases(nullptr, &ids)); break;
    case APIWind_ElevationID: arc::check(ACAPI_Database_GetElevationDatabases(nullptr, &ids)); break;
    case APIWind_InteriorElevationID: arc::check(ACAPI_Database_GetInteriorElevationDatabases(nullptr, &ids)); break;
    case APIWind_DetailID: arc::check(ACAPI_Database_GetDetailDatabases(nullptr, &ids)); break;
    case APIWind_WorksheetID: arc::check(ACAPI_Database_GetWorksheetDatabases(nullptr, &ids)); break;
    case APIWind_DocumentFrom3DID: arc::check(ACAPI_Database_GetDocumentFrom3DDatabases(nullptr, &ids)); break;
    default: throw std::runtime_error("databases of this kind cannot be listed");
    }
#else
    API_DatabaseID code;
    switch (type) {
    case APIWind_SectionID: code = APIDb_GetSectionDatabasesID; break;
    case APIWind_ElevationID: code = APIDb_GetElevationDatabasesID; break;
    case APIWind_InteriorElevationID: code = APIDb_GetInteriorElevationDatabasesID; break;
    case APIWind_DetailID: code = APIDb_GetDetailDatabasesID; break;
    case APIWind_WorksheetID: code = APIDb_GetWorksheetDatabasesID; break;
    case APIWind_DocumentFrom3DID: code = APIDb_GetDocumentFrom3DDatabasesID; break;
    default: throw std::runtime_error("databases of this kind cannot be listed");
    }
    arc::check(ACAPI_Database(code, nullptr, &ids));
#endif
    return ids;
}

// Fills the fields that databases and windows have in common.
template <typename Info> ArcDbDatabase toDatabase(const Info &info) {
    ArcDbDatabase out;
    out.kind = kindCode(info.typeID);
    out.id = arc::fromApi(info.databaseUnId.elemSetId);
    out.name = arc::str(GS::UniString(info.name));
    out.reference = arc::str(GS::UniString(info.ref));
    out.title = arc::str(GS::UniString(info.title));
    return out;
}
} // namespace

rust::Vec<ArcDbDatabase> arc_db_list(std::int32_t kind) {
    if (kind < 0 || kind >= KindCount)
        throw std::runtime_error("unknown database kind");
    rust::Vec<ArcDbDatabase> out;
    for (const API_DatabaseUnId &id : databaseIds(Kinds[kind])) {
        API_DatabaseInfo info = {};
        info.typeID = Kinds[kind];
        info.databaseUnId = id;
#if defined(ServerMainVers_2700)
        arc::check(ACAPI_Window_GetDatabaseInfo(&info));
#else
        arc::check(ACAPI_Database(APIDb_GetDatabaseInfoID, &info));
#endif
        out.push_back(toDatabase(info));
    }
    return out;
}

ArcDbDatabase arc_db_current_window() {
    API_WindowInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_GetCurrentWindow(&info));
#else
    arc::check(ACAPI_Database(APIDb_GetCurrentWindowID, &info));
#endif
    return toDatabase(info);
}

void arc_db_show(std::int32_t kind, const ArcGuid &id) {
    if (kind < 0 || kind >= KindCount)
        throw std::runtime_error("unknown database kind");
    API_WindowInfo info = {};
    info.typeID = Kinds[kind];
    info.databaseUnId.elemSetId = arc::toApi(id);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_Window_ChangeWindow(&info));
#else
    arc::check(ACAPI_Automate(APIDo_ChangeWindowID, &info));
#endif
}

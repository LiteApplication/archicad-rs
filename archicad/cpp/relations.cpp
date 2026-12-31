// Element relations. Each relation struct fits one kind of element only, so the type of the
// element is checked first: the wrong struct would have Archicad write past it.
#include "cpp/relations.h"
#include "archicad/src/relations/bridge.rs.h"

#include <initializer_list>

namespace {
// The guid of an element that is of one of these types.
API_Guid require(const ArcGuid &guid, std::initializer_list<API_ElemTypeID> types, const char *refusal) {
    API_Elem_Head head = {};
    head.guid = arc::toApi(guid);
    arc::check(ACAPI_Element_GetHeader(&head));
#if defined(ServerMainVers_2600)
    const API_ElemTypeID found = head.type.typeID;
#else
    const API_ElemTypeID found = head.typeID;
#endif
    for (const API_ElemTypeID type : types)
        if (found == type)
            return head.guid;
    throw std::runtime_error(refusal);
}

#if defined(ServerMainVers_2600)
std::int32_t typeNumber(const API_ElemType &type) { return static_cast<std::int32_t>(type.typeID); }
#else
std::int32_t typeNumber(API_ElemTypeID type) { return static_cast<std::int32_t>(type); }
#endif

// What Archicad allocates inside the relations is freed also when something fails.
struct ZoneData {
    API_RoomRelation data{};
    ~ZoneData() { ACAPI_DisposeRoomRelationHdls(&data); }
};
struct WallData {
    API_WallRelation data{};
    ~WallData() { ACAPI_DisposeWallRelationHdls(&data); }
};
struct BeamData {
    API_BeamRelation data{};
    ~BeamData() { ACAPI_DisposeBeamRelationHdls(&data); }
};

template <typename T>
std::size_t lengthOf(T **handle) {
    return handle == nullptr ? 0 : BMGetHandleSize(reinterpret_cast<GSHandle>(handle)) / sizeof(T);
}

// The corners of the first contour of a polygon. Index 0 of `coords` is unused, and the
// contour repeats its first corner at its end, at `pends[1]`.
rust::Vec<ArcRelPoint> outline(API_Coord **coords, Int32 **pends) {
    rust::Vec<ArcRelPoint> out;
    if (lengthOf(pends) < 2)
        return out;
    const Int32 end = (*pends)[1];
    for (Int32 i = 1; i < end && static_cast<std::size_t>(i) < lengthOf(coords); ++i)
        out.push_back(ArcRelPoint{(*coords)[i].x, (*coords)[i].y});
    return out;
}

ArcRelWallPart wallPart(const API_WallPart &part) {
    ArcRelWallPart out;
    out.wall = arc::fromApi(part.guid);
    out.zone_edge = part.roomEdge;
    out.begin = part.tBeg;
    out.end = part.tEnd;
    return out;
}

ArcRelConnection connection(const API_ConnectionGuidItem &item) {
    ArcRelConnection out;
    out.element = arc::fromApi(item.guid);
    out.with_start = item.conWithBeg;
    return out;
}

// Walls list their connections in handles with a count, beams in arrays.
rust::Vec<ArcRelConnection> connections(API_ConnectionGuidItem **items, Int32 count) {
    rust::Vec<ArcRelConnection> out;
    for (Int32 i = 0; i < count && static_cast<std::size_t>(i) < lengthOf(items); ++i)
        out.push_back(connection((*items)[i]));
    return out;
}

rust::Vec<ArcRelConnection> connections(const GS::Array<API_ConnectionGuidItem> *items) {
    rust::Vec<ArcRelConnection> out;
    if (items != nullptr)
        for (const API_ConnectionGuidItem &item : *items)
            out.push_back(connection(item));
    return out;
}
} // namespace

ArcRelZone arc_relations_zone(const ArcGuid &guid) {
    const API_Guid element = require(guid, {API_ZoneID}, "the element is not a zone");
    ZoneData zone;
    arc::check(ACAPI_Element_GetRelations(element, API_ZombieElemID, &zone.data));

    ArcRelZone out;
    for (const auto &type : zone.data.elementsGroupedByType.Keys()) {
        for (const API_Guid &related : zone.data.elementsGroupedByType.Get(type)) {
            ArcRelElement item;
            item.type_id = typeNumber(type);
            item.guid = arc::fromApi(related);
            out.elements.push_back(item);
        }
    }
    for (const API_WallPart &part : zone.data.wallPart)
        out.walls.push_back(wallPart(part));
    for (const API_CWSegmentPart &part : zone.data.cwSegmentPart)
        out.curtain_wall_segments.push_back(wallPart(part));
    for (const API_BeamPart &part : zone.data.beamPart) {
        ArcRelBeamPart item;
        item.beam = arc::fromApi(part.guid);
        item.begin = part.tBeg;
        item.end = part.tEnd;
        out.beams.push_back(item);
    }
    for (const API_Niche &niche : zone.data.niches) {
        ArcRelNiche item;
        item.outline = outline(niche.coords, niche.pends);
        item.height = niche.height;
        out.niches.push_back(std::move(item));
    }
    return out;
}

ArcRelConnections arc_relations_wall(const ArcGuid &guid) {
    const API_Guid element = require(guid, {API_WallID}, "the element is not a wall");
    WallData wall;
    arc::check(ACAPI_Element_GetRelations(element, API_ZombieElemID, &wall.data));

    const API_WallRelation &data = wall.data;
    ArcRelConnections out;
    out.at_start = connections(data.conBeg, data.nConBeg);
    out.at_end = connections(data.conEnd, data.nConEnd);
    out.on_their_reference_line = connections(data.conRef, data.nConRef);
    out.on_this_reference_line = connections(data.con, data.nCon);
    out.crossing = connections(data.conX, data.nConX);
    out.outline = outline(data.coords, data.pends);
    return out;
}

ArcRelConnections arc_relations_beam(const ArcGuid &guid) {
    const API_Guid element = require(guid, {API_BeamID}, "the element is not a beam");
    BeamData beam;
    arc::check(ACAPI_Element_GetRelations(element, API_ZombieElemID, &beam.data));

    const API_BeamRelation &data = beam.data;
    ArcRelConnections out;
    out.at_start = connections(data.conBeg);
    out.at_end = connections(data.conEnd);
    out.on_their_reference_line = connections(data.conRef);
    out.on_this_reference_line = connections(data.con);
    out.crossing = connections(data.conX);
    out.outline = outline(data.coords, data.pends);
    return out;
}

ArcRelOpening arc_relations_opening(const ArcGuid &guid) {
    const API_Guid element =
        require(guid, {API_WindowID, API_DoorID, API_SkylightID, API_CurtainWallPanelID},
                "the element is not a door, window, skylight or curtain wall panel");
    // The four share one struct.
    API_WindowRelation data = {};
    arc::check(ACAPI_Element_GetRelations(element, API_ZombieElemID, &data));

    ArcRelOpening out;
    out.from = arc::fromApi(data.fromRoom);
    out.to = arc::fromApi(data.toRoom);
    return out;
}

rust::Vec<ArcGuid> arc_relations_roof(const ArcGuid &guid) {
    const API_Guid element = require(guid, {API_RoofID, API_ShellID}, "the element is not a roof or a shell");
    // The caller owns the array.
    GS::Array<API_Guid> zones;
    API_RoofRelation data = {};
    data.rooms = &zones;
    arc::check(ACAPI_Element_GetRelations(element, API_ZombieElemID, &data));

    rust::Vec<ArcGuid> out;
    for (const API_Guid &zone : zones)
        out.push_back(arc::fromApi(zone));
    return out;
}

#include "cpp/geolocation.h"
#include "archicad/src/geolocation/bridge.rs.h"

namespace {
API_PlaceInfo currentPlace() {
    API_PlaceInfo info = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_GeoLocation_GetPlaceSets(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_GetPlaceSetsID, &info));
#endif
    return info;
}

// The current settings with everything Rust knows about replaced, keeping the display units.
API_PlaceInfo merged(const ArcPlace &place) {
    API_PlaceInfo info = currentPlace();
    info.longitude = place.longitude;
    info.latitude = place.latitude;
    info.altitude = place.altitude;
    info.north = place.north;
    // The offset tells apart zones that share their minutes, so it goes with them.
    if (info.timeZoneInMinutes != place.time_zone_minutes)
        info.timeZoneOffset = 0;
    info.timeZoneInMinutes = place.time_zone_minutes;
    info.sumTime = place.summer_time;
    info.year = place.year;
    info.month = place.month;
    info.day = place.day;
    info.hour = place.hour;
    info.minute = place.minute;
    info.second = place.second;
    return info;
}

ArcPlace fromInfo(const API_PlaceInfo &info) {
    ArcPlace place;
    place.longitude = info.longitude;
    place.latitude = info.latitude;
    place.altitude = info.altitude;
    place.north = info.north;
    place.time_zone_minutes = info.timeZoneInMinutes;
    place.summer_time = info.sumTime;
    place.year = info.year;
    place.month = info.month;
    place.day = info.day;
    place.hour = info.hour;
    place.minute = info.minute;
    place.second = info.second;
    place.sun_azimuth = info.sunAngXY;
    place.sun_altitude = info.sunAngZ;
    return place;
}

void readLocation(API_GeoLocation &location) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_GeoLocation_GetGeoLocation(&location));
#else
    arc::check(ACAPI_Environment(APIEnv_GetGeoLocationID, &location));
#endif
}
} // namespace

ArcPlace arc_place() {
    return fromInfo(currentPlace());
}

void arc_set_place(const ArcPlace &place) {
    API_PlaceInfo info = merged(place);
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_GeoLocation_ChangePlaceSets(&info));
#else
    arc::check(ACAPI_Environment(APIEnv_ChangePlaceSetsID, &info));
#endif
}

ArcPlace arc_calc_sun(const ArcPlace &place) {
    API_PlaceInfo info = merged(place);
#if defined(ServerMainVers_3000)
    arc::check(ACAPI_GeoLocation_CalcSunOnPlace(info));
#elif defined(ServerMainVers_2700)
    arc::check(ACAPI_GeoLocation_CalcSunOnPlace(&info));
#else
    arc::check(ACAPI_Goodies(APIAny_CalcSunOnPlaceID, &info));
#endif
    return fromInfo(info);
}

ArcLocation arc_location() {
    API_GeoLocation location = {};
    readLocation(location);
    const API_GeoReferenceData &data = location.geoReferenceData;
    ArcLocation out;
    out.survey_x = location.surveyPointPosition.x;
    out.survey_y = location.surveyPointPosition.y;
    out.survey_z = location.surveyPointPosition.z;
    out.name = arc::str(data.name);
    out.description = arc::str(data.description);
    out.geodetic_datum = arc::str(data.geodeticDatum);
    out.vertical_datum = arc::str(data.verticalDatum);
    out.map_projection = arc::str(data.mapProjection);
    out.map_zone = arc::str(data.mapZone);
    out.eastings = data.eastings;
    out.northings = data.northings;
    out.orthogonal_height = data.orthogonalHeight;
    out.x_axis_abscissa = data.xAxisAbscissa;
    out.x_axis_ordinate = data.xAxisOrdinate;
    out.scale = data.scale;
    return out;
}

void arc_set_location(const ArcLocation &in) {
    API_GeoLocation location = {};
    readLocation(location);
    location.surveyPointPosition.x = in.survey_x;
    location.surveyPointPosition.y = in.survey_y;
    location.surveyPointPosition.z = in.survey_z;
    API_GeoReferenceData &data = location.geoReferenceData;
    data.name = arc::uni(in.name);
    data.description = arc::uni(in.description);
    data.geodeticDatum = arc::uni(in.geodetic_datum);
    data.verticalDatum = arc::uni(in.vertical_datum);
    data.mapProjection = arc::uni(in.map_projection);
    data.mapZone = arc::uni(in.map_zone);
    data.eastings = in.eastings;
    data.northings = in.northings;
    data.orthogonalHeight = in.orthogonal_height;
    data.xAxisAbscissa = in.x_axis_abscissa;
    data.xAxisOrdinate = in.x_axis_ordinate;
    data.scale = in.scale;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_GeoLocation_SetGeoLocation(&location));
#else
    arc::check(ACAPI_Environment(APIEnv_SetGeoLocationID, &location));
#endif
}

rust::Vec<double> arc_survey_transformation() {
    API_Tranmat matrix = {};
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_SurveyPoint_GetSurveyPointTransformation(&matrix));
#else
    arc::check(ACAPI_Environment(APIEnv_GetSurveyPointTransformationID, &matrix));
#endif
    rust::Vec<double> out;
    for (const double value : matrix.tmx)
        out.push_back(value);
    return out;
}

bool arc_survey_point_visible() {
    bool visible = false;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_SurveyPoint_IsSurveyPointVisible(&visible));
#else
    arc::check(ACAPI_Environment(APIEnv_IsSurveyPointVisibleID, &visible));
#endif
    return visible;
}

void arc_set_survey_point_visible(bool visible) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_SurveyPoint_SetSurveyPointVisibility(&visible));
#else
    arc::check(ACAPI_Environment(APIEnv_SetSurveyPointVisibilityID, &visible));
#endif
}

bool arc_survey_point_locked() {
    bool locked = false;
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_SurveyPoint_IsSurveyPointLocked(&locked));
#else
    arc::check(ACAPI_Environment(APIEnv_IsSurveyPointLockedID, &locked));
#endif
    return locked;
}

void arc_set_survey_point_locked(bool locked) {
#if defined(ServerMainVers_2700)
    arc::check(ACAPI_SurveyPoint_SetSurveyPointLocked(&locked));
#else
    arc::check(ACAPI_Environment(APIEnv_SetSurveyPointLockedID, &locked));
#endif
}

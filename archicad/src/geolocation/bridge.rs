#[cxx::bridge]
pub(super) mod ffi {
    struct ArcPlace {
        longitude: f64,
        latitude: f64,
        altitude: f64,
        north: f64,
        time_zone_minutes: i16,
        summer_time: bool,
        year: u16,
        month: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        sun_azimuth: f64,
        sun_altitude: f64,
    }

    struct ArcLocation {
        survey_x: f64,
        survey_y: f64,
        survey_z: f64,
        name: String,
        description: String,
        geodetic_datum: String,
        vertical_datum: String,
        map_projection: String,
        map_zone: String,
        eastings: f64,
        northings: f64,
        orthogonal_height: f64,
        x_axis_abscissa: f64,
        x_axis_ordinate: f64,
        scale: f64,
    }

    unsafe extern "C++" {
        include!("cpp/geolocation.h");

        fn arc_place() -> Result<ArcPlace>;
        fn arc_set_place(place: &ArcPlace) -> Result<()>;
        fn arc_calc_sun(place: &ArcPlace) -> Result<ArcPlace>;
        fn arc_location() -> Result<ArcLocation>;
        fn arc_set_location(location: &ArcLocation) -> Result<()>;
        fn arc_survey_transformation() -> Result<Vec<f64>>;
        fn arc_survey_point_visible() -> Result<bool>;
        fn arc_set_survey_point_visible(visible: bool) -> Result<()>;
        fn arc_survey_point_locked() -> Result<bool>;
        fn arc_set_survey_point_locked(locked: bool) -> Result<()>;
    }
}

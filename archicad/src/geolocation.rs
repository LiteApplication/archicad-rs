//! Where the project is on Earth: the place and date of the sun, the survey point and the
//! map reference.
//!
//! ```no_run
//! use archicad::geolocation;
//!
//! # fn main() -> archicad::Result<()> {
//! let mut place = geolocation::place()?;
//! (place.latitude, place.longitude) = (47.5, 19.05);
//! place.time_zone_minutes = 60;
//! geolocation::set_place(&place)?;
//! let sun = geolocation::sun(&place)?;
//! # Ok(())
//! # }
//! ```
#[cfg(archicad_native)]
mod bridge;
#[cfg(archicad_native)]
use bridge::ffi;

use crate::{Error, Result};

/// The location, north direction, and date and time of the project (Sun Settings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Degrees, positive to the east.
    pub longitude: f64,
    /// Degrees, positive to the north.
    pub latitude: f64,
    /// Metres.
    pub altitude: f64,
    /// Direction of north in the plan, in radians counterclockwise from the X axis.
    pub north: f64,
    /// Minutes ahead of Greenwich.
    pub time_zone_minutes: i16,
    /// Daylight saving time, one hour ahead.
    pub summer_time: bool,
    pub year: u16,
    /// 1 to 12.
    pub month: u16,
    /// 1 to 31.
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// Where the sun stands, in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    /// The direction of the sun in the plan, measured like [`Place::north`].
    pub azimuth: f64,
    /// Height above the horizon, negative when the sun has set.
    pub altitude: f64,
}

/// The position of the survey point and how the project maps onto a coordinate reference
/// system (as in IFC). Texts may be empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// Where the survey point is in the project, in metres.
    pub survey_point: (f64, f64, f64),
    /// Name of the coordinate reference system.
    pub name: String,
    pub description: String,
    pub geodetic_datum: String,
    pub vertical_datum: String,
    pub map_projection: String,
    pub map_zone: String,
    pub eastings: f64,
    pub northings: f64,
    pub orthogonal_height: f64,
    /// With `x_axis_ordinate`, the direction of the project's X axis on the map.
    pub x_axis_abscissa: f64,
    pub x_axis_ordinate: f64,
    pub scale: f64,
}

/// The place and date set in the project.
pub fn place() -> Result<Place> {
    let place: Result<Place> = native!(ffi::arc_place().map(|p| Place {
        longitude: p.longitude,
        latitude: p.latitude,
        altitude: p.altitude,
        north: p.north,
        time_zone_minutes: p.time_zone_minutes,
        summer_time: p.summer_time,
        year: p.year,
        month: p.month,
        day: p.day,
        hour: p.hour,
        minute: p.minute,
        second: p.second,
    }));
    place
}

/// Changes the place and date of the project. Changing the time zone also forgets which of
/// the named zones with that offset was picked in Archicad's dialog.
///
/// This is not part of Archicad's undo history: it needs no
/// [`undoable()`](crate::undoable()), and undoing does not revert it.
pub fn set_place(place: &Place) -> Result<()> {
    check_place(place)?;
    native!(ffi::arc_set_place(&ffi::ArcPlace::from(place)))
}

/// Where the sun stands at a place and time, which need not be the project's. Nothing is
/// changed; pass [`place()`] for the current sun.
pub fn sun(place: &Place) -> Result<Sun> {
    check_place(place)?;
    let sun: Result<Sun> = native!(ffi::arc_calc_sun(&ffi::ArcPlace::from(place)).map(|p| Sun {
        azimuth: p.sun_azimuth,
        altitude: p.sun_altitude,
    }));
    sun
}

/// The survey point position and map reference of the project.
pub fn location() -> Result<Location> {
    let location: Result<Location> = native!(ffi::arc_location().map(|l| Location {
        survey_point: (l.survey_x, l.survey_y, l.survey_z),
        name: l.name,
        description: l.description,
        geodetic_datum: l.geodetic_datum,
        vertical_datum: l.vertical_datum,
        map_projection: l.map_projection,
        map_zone: l.map_zone,
        eastings: l.eastings,
        northings: l.northings,
        orthogonal_height: l.orthogonal_height,
        x_axis_abscissa: l.x_axis_abscissa,
        x_axis_ordinate: l.x_axis_ordinate,
        scale: l.scale,
    }));
    location
}

/// Moves the survey point and changes the map reference. Call it inside
/// [`undoable()`](crate::undoable()), though Archicad does not record it for undoing.
///
/// Archicad refuses while the survey point is locked (see [`set_survey_point_locked()`]),
/// and in Teamwork unless the location settings are reserved.
pub fn set_location(location: &Location) -> Result<()> {
    check_location(location)?;
    native!(ffi::arc_set_location(&ffi::ArcLocation::from(location)))
}

/// The matrix, three rows of four, that takes project coordinates to survey point
/// coordinates.
pub fn survey_transformation() -> Result<[f64; 12]> {
    let values: Result<Vec<f64>> = native!(ffi::arc_survey_transformation());
    values?
        .try_into()
        .map_err(|_| Error::Other("Archicad returned a malformed matrix".into()))
}

/// A point of the project, in metres, in the coordinates of the survey point.
pub fn to_survey(point: (f64, f64, f64)) -> Result<(f64, f64, f64)> {
    Ok(transform(&survey_transformation()?, point))
}

fn transform(m: &[f64; 12], (x, y, z): (f64, f64, f64)) -> (f64, f64, f64) {
    let row = |i: usize| m[i] * x + m[i + 1] * y + m[i + 2] * z + m[i + 3];
    (row(0), row(4), row(8))
}

/// Whether the survey point is shown.
pub fn survey_point_visible() -> Result<bool> {
    native!(ffi::arc_survey_point_visible())
}

/// Shows or hides the survey point.
pub fn set_survey_point_visible(visible: bool) -> Result<()> {
    native!(ffi::arc_set_survey_point_visible(visible))
}

/// Whether the survey point is locked against moving.
pub fn survey_point_locked() -> Result<bool> {
    native!(ffi::arc_survey_point_locked())
}

/// Locks or unlocks the survey point.
pub fn set_survey_point_locked(locked: bool) -> Result<()> {
    native!(ffi::arc_set_survey_point_locked(locked))
}

fn check_place(p: &Place) -> Result<()> {
    let leap = p.year % 4 == 0 && (p.year % 100 != 0 || p.year % 400 == 0);
    let days = match p.month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    let fail = |what: &str| Err(Error::Other(format!("invalid {what}")));
    if !(-180.0..=180.0).contains(&p.longitude) {
        return fail("longitude");
    }
    if !(-90.0..=90.0).contains(&p.latitude) {
        return fail("latitude");
    }
    if !p.altitude.is_finite() || !p.north.is_finite() {
        return fail("altitude or north direction");
    }
    if !(-720..=840).contains(&p.time_zone_minutes) {
        return fail("time zone");
    }
    if !(1800..=2200).contains(&p.year) || !(1..=days).contains(&p.day) {
        return fail("date");
    }
    if p.hour > 23 || p.minute > 59 || p.second > 59 {
        return fail("time");
    }
    Ok(())
}

fn check_location(l: &Location) -> Result<()> {
    let (x, y, z) = l.survey_point;
    let numbers = [
        x,
        y,
        z,
        l.eastings,
        l.northings,
        l.orthogonal_height,
        l.x_axis_abscissa,
        l.x_axis_ordinate,
        l.scale,
    ];
    if !numbers.iter().all(|n| n.is_finite()) || l.scale < 0.0 {
        return Err(Error::Other(
            "coordinates must be finite and the scale not negative".into(),
        ));
    }
    let texts = [
        &l.name,
        &l.description,
        &l.geodetic_datum,
        &l.vertical_datum,
        &l.map_projection,
        &l.map_zone,
    ];
    if texts.iter().any(|t| t.contains('\0')) {
        return Err(Error::Other("a text cannot contain a NUL character".into()));
    }
    Ok(())
}

#[cfg(archicad_native)]
impl From<&Place> for ffi::ArcPlace {
    fn from(p: &Place) -> Self {
        ffi::ArcPlace {
            longitude: p.longitude,
            latitude: p.latitude,
            altitude: p.altitude,
            north: p.north,
            time_zone_minutes: p.time_zone_minutes,
            summer_time: p.summer_time,
            year: p.year,
            month: p.month,
            day: p.day,
            hour: p.hour,
            minute: p.minute,
            second: p.second,
            sun_azimuth: 0.0,
            sun_altitude: 0.0,
        }
    }
}

#[cfg(archicad_native)]
impl From<&Location> for ffi::ArcLocation {
    fn from(l: &Location) -> Self {
        ffi::ArcLocation {
            survey_x: l.survey_point.0,
            survey_y: l.survey_point.1,
            survey_z: l.survey_point.2,
            name: l.name.clone(),
            description: l.description.clone(),
            geodetic_datum: l.geodetic_datum.clone(),
            vertical_datum: l.vertical_datum.clone(),
            map_projection: l.map_projection.clone(),
            map_zone: l.map_zone.clone(),
            eastings: l.eastings,
            northings: l.northings,
            orthogonal_height: l.orthogonal_height,
            x_axis_abscissa: l.x_axis_abscissa,
            x_axis_ordinate: l.x_axis_ordinate,
            scale: l.scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        Place {
            longitude: 19.0,
            latitude: 47.5,
            altitude: 100.0,
            north: 1.5,
            time_zone_minutes: 60,
            summer_time: false,
            year: 2024,
            month: 2,
            day: 29,
            hour: 12,
            minute: 0,
            second: 0,
        }
    }

    #[test]
    fn checks_dates_and_coordinates() {
        assert!(check_place(&place()).is_ok());
        for bad in [
            Place {
                year: 2023,
                ..place()
            },
            Place {
                month: 13,
                ..place()
            },
            Place {
                hour: 24,
                ..place()
            },
            Place {
                latitude: 91.0,
                ..place()
            },
            Place {
                longitude: f64::NAN,
                ..place()
            },
        ] {
            assert!(check_place(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn applies_the_matrix_by_rows() {
        let quarter_turn = [
            0.0, -1.0, 0.0, 10.0, 1.0, 0.0, 0.0, 20.0, 0.0, 0.0, 1.0, 30.0,
        ];
        assert_eq!(transform(&quarter_turn, (1.0, 2.0, 3.0)), (8.0, 21.0, 33.0));
    }
}

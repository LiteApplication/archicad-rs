//! The project's place, sun and survey point. Whatever is changed is put back.

use archicad::geolocation::{self, Location, Place};
use archicad::{Result, undoable};

use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    t.test("place and sun", place);
    t.test("survey point and map reference", survey);
}

fn place() -> Result<()> {
    let before = geolocation::place()?;
    // An equinox noon on the equator at Greenwich: the sun is nearly overhead.
    let noon = Place {
        longitude: 0.0,
        latitude: 0.0,
        time_zone_minutes: 0,
        summer_time: false,
        year: 2024,
        month: 3,
        day: 20,
        hour: 12,
        minute: 0,
        second: 0,
        ..before
    };
    let high = geolocation::sun(&noon)?;
    ensure!(high.altitude > 1.4, "{high:?}");
    let night = geolocation::sun(&Place { hour: 0, ..noon })?;
    ensure!(night.altitude < 0.0, "{night:?}");
    ensure!(
        geolocation::place()? == before,
        "calculating changed the project"
    );

    // The time zone stays, so that restoring also keeps the zone picked in the dialog.
    let moved = Place {
        time_zone_minutes: before.time_zone_minutes,
        ..noon
    };
    let changed = geolocation::set_place(&moved).and_then(|()| geolocation::place());
    geolocation::set_place(&before)?;
    let changed = changed?;
    ensure!(
        changed.latitude.abs() < 1e-6 && changed.year == 2024 && changed.hour == 12,
        "{changed:?}"
    );
    ensure!(
        geolocation::set_place(&Place {
            month: 13,
            ..before
        })
        .is_err(),
        "took a 13th month"
    );
    Ok(())
}

fn set(location: &Location) -> Result<()> {
    undoable!("Selftest location", {
        geolocation::set_location(location)?
    })
}

fn survey() -> Result<()> {
    let visible = geolocation::survey_point_visible()?;
    let shown = geolocation::set_survey_point_visible(!visible)
        .and_then(|()| geolocation::survey_point_visible());
    geolocation::set_survey_point_visible(visible)?;
    ensure!(shown? != visible, "the visibility did not change");

    let locked = geolocation::survey_point_locked()?;
    geolocation::set_survey_point_locked(false)?;
    let moved = move_survey_point();
    geolocation::set_survey_point_locked(locked)?;
    moved
}

fn move_survey_point() -> Result<()> {
    let before = geolocation::location()?;
    let matrix = geolocation::survey_transformation()?;
    let mut after = before.clone();
    after.survey_point.0 += 1.0;
    after.name = "Selftest CRS".into();
    let read = set(&after).and_then(|()| {
        Ok((
            geolocation::location()?,
            geolocation::survey_transformation()?,
        ))
    });
    set(&before)?;
    let (read, moved) = read?;
    ensure!(
        (read.survey_point.0 - after.survey_point.0).abs() < 1e-6 && read.name == after.name,
        "{read:?}"
    );
    let shift = [3, 7, 11]
        .map(|i| (moved[i] - matrix[i]).powi(2))
        .iter()
        .sum::<f64>()
        .sqrt();
    ensure!((shift - 1.0).abs() < 1e-6, "the matrix moved by {shift}");
    Ok(())
}

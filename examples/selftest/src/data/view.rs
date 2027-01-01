//! Zoom, element bounds, highlighting and the 3D window. What is changed is put back, and
//! the elements made are deleted. It ends in the floor plan.

use archicad::databases::{self, DatabaseKind};
use archicad::element::{self, Bounds};
use archicad::view::{self, Area, Color, CutPlane, Highlight, Projection};
use archicad::{Guid, Result, create, delete, documentation, undoable};

use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("view: zoom, bounds and highlight", || {
        with_wall(spot, |wall| plan(spot, wall))
    });
    let spot = t.spot();
    t.test("view: 3D window", || with_wall(spot, three_d));
    let spot = t.spot();
    t.test("view: state is restored", || with_wall(spot, restored));
    let spot = t.spot();
    t.test("view: capture to memory", || with_wall(spot, capture));
    match some_database() {
        Ok(Some(id)) => t.test("view: show a database", || show_database(id)),
        _ => t.look("no section, elevation, detail or worksheet to bring to the front"),
    }
}

fn some_database() -> Result<Option<Guid>> {
    use DatabaseKind::*;
    for kind in [Section, Elevation, InteriorElevation, Detail, Worksheet] {
        if let Some(database) = databases::list(kind)?.first() {
            return Ok(Some(database.id));
        }
    }
    Ok(None)
}

fn show_database(id: Guid) -> Result<()> {
    let before = databases::current_window()?;
    view::preserving(|| {
        let shown = databases::show(id)?;
        ensure!(shown.id == id, "shown: {shown:?}");
        ensure!(databases::current_window()?.id == id, "not in front");
        Ok(())
    })?;
    let after = databases::current_window()?;
    ensure!(
        after.kind == before.kind && after.id == before.id,
        "window not restored: {after:?}, was {before:?}"
    );
    ensure!(databases::show(Guid::NULL).is_err());
    Ok(())
}

fn restored(wall: Guid) -> Result<()> {
    // So that the 3D window shows everything, which can be restored.
    view::show_all_in_3d()?;
    documentation::show_floor_plan(None)?;
    element::select(&[])?;
    let window = databases::current_window()?;
    let zoomed = view::zoom()?;
    let cutting = view::cutting_planes()?;
    let perspective = matches!(view::projection()?, Projection::Perspective(_));

    let saved = view::ViewState::save()?;
    let outcome: Result<()> = view::preserving(|| {
        view::zoom_to(&[wall])?;
        element::select(&[wall])?;
        view::show_selection_in_3d()?;
        view::set_cutting_enabled(!cutting.enabled)?;
        view::set_perspective_mode(!perspective)?;
        Err(archicad::Error::Other("on purpose".into()))
    });
    let message = match outcome {
        Ok(()) => String::new(),
        Err(error) => error.to_string(),
    };
    ensure!(
        message.contains("on purpose"),
        "error of the body: {message}"
    );

    let after = databases::current_window()?;
    ensure!(after.kind == window.kind, "window: {after:?}");
    let ((x0, y0), (x1, y1)) = view::zoom()?;
    let ((a0, b0), (a1, b1)) = zoomed;
    ensure!(
        (x0 - a0).abs() < 0.1
            && (y0 - b0).abs() < 0.1
            && (x1 - a1).abs() < 0.1
            && (y1 - b1).abs() < 0.1,
        "zoom: {:?}, was {zoomed:?}; saved {saved:?}; restoring now: {:?}",
        ((x0, y0), (x1, y1)),
        saved.restore()
    );
    ensure!(archicad::selection()?.is_empty(), "selection");
    ensure!(view::cutting_planes()? == cutting, "cutting planes");
    ensure!(
        matches!(view::projection()?, Projection::Perspective(_)) == perspective,
        "projection"
    );
    // Nothing changed, so nothing to put back.
    view::ViewState::save()?.restore()
}

fn capture(wall: Guid) -> Result<()> {
    view::preserving(|| {
        view::zoom_to(&[wall])?;
        check_picture(&documentation::capture_window_pixels()?)?;
        documentation::show_3d()?;
        check_picture(&documentation::capture_window_pixels()?)
    })
}

fn check_picture(image: &documentation::Image) -> Result<()> {
    let size = image.width as usize * image.height as usize * 3;
    ensure!(
        size > 0 && image.rgb.len() == size,
        "{} by {}, {} bytes",
        image.width,
        image.height,
        image.rgb.len()
    );
    ensure!(image.to_png()?.starts_with(b"\x89PNG"), "not a PNG");
    Ok(())
}

/// Runs `body` with a new wall in the floor plan, then puts back the selection and the zoom
/// and deletes the wall, also when `body` fails.
fn with_wall((x, y): (f64, f64), body: impl FnOnce(Guid) -> Result<()>) -> Result<()> {
    // Fails when the 3D window is in front.
    if view::zoom().is_err() {
        documentation::show_floor_plan(None)?;
    }
    let zoomed = view::zoom()?;
    let selected = archicad::selection()?;
    let mut wall = Guid::NULL;
    undoable!("Selftest view", {
        wall = create!(Wall {
            from: (x + 1.0, y + 1.0),
            to: (x + 5.0, y + 1.0),
            height: 3.0,
            thickness: 0.3
        })?;
    })?;
    let outcome = body(wall);
    let back = documentation::show_floor_plan(None)
        .and_then(|()| view::set_zoom(zoomed))
        .and_then(|()| element::select(&selected));
    let removed = undoable("Selftest view cleanup", || delete(&[wall]));
    outcome.and(back).and(removed)
}

fn contains(((x0, y0), (x1, y1)): Area, (x, y): (f64, f64)) -> bool {
    x0 <= x && x <= x1 && y0 <= y && y <= y1
}

fn plan((x, y): (f64, f64), wall: Guid) -> Result<()> {
    let Bounds { min, max } = element::bounds(wall)?;
    ensure!(
        (max.0 - min.0 - 4.0).abs() < 0.5 && (max.2 - min.2 - 3.0).abs() < 0.05,
        "bounds of a 4 m by 3 m wall: {min:?} {max:?}"
    );
    ensure!(element::bounds(Guid::NULL).is_err());

    let middle = (x + 3.0, y + 1.0);
    view::zoom_to(&[wall])?;
    ensure!(contains(view::zoom()?, middle), "zoom to the wall");
    ensure!(view::zoom_to(&[Guid::NULL]).is_err());

    let asked = ((x - 10.0, y - 10.0), (x + 10.0, y + 10.0));
    view::set_zoom(asked)?;
    let got = view::zoom()?;
    ensure!(
        contains(got, (x - 9.9, y - 9.9)) && contains(got, (x + 9.9, y + 9.9)),
        "asked {asked:?}, got {got:?}"
    );

    element::select(&[wall])?;
    view::zoom_to_selection()?;
    ensure!(contains(view::zoom()?, middle), "zoom to the selection");
    view::zoom_to_fit()?;
    ensure!(contains(view::zoom()?, middle), "zoom to fit");
    element::select(&[])?;
    ensure!(view::zoom_to_selection().is_err());
    ensure!(view::show_selection_in_3d().is_err());

    let red = [(wall, Color::rgb(1.0, 0.0, 0.0))];
    view::highlight(&red, &Highlight::default())?;
    view::clear_highlight()?;
    let missing = [(Guid::NULL, Color::rgb(1.0, 0.0, 0.0))];
    ensure!(view::highlight(&missing, &Highlight::default()).is_err());
    Ok(())
}

fn three_d(wall: Guid) -> Result<()> {
    element::select(&[wall])?;
    view::show_selection_in_3d()?;
    view::zoom_to_fit()?;
    view::show_all_in_3d()?;

    let before = view::projection()?;
    let azimuth = match before {
        Projection::Perspective(view) => view.azimuth,
        Projection::Parallel(view) => view.azimuth,
    };
    ensure!(azimuth.abs() <= 7.0, "azimuth not in radians: {before:?}");
    let perspective = matches!(before, Projection::Perspective(_));
    view::set_perspective_mode(!perspective)?;
    let switched = view::projection();
    view::set_projection(&before)?;
    ensure!(
        matches!(switched?, Projection::Perspective(_)) != perspective,
        "the projection did not switch"
    );
    let after = view::projection()?;
    ensure!(
        matches!(after, Projection::Perspective(_)) == perspective,
        "not put back: {after:?}"
    );

    let cutting = view::cutting_planes()?;
    let plane = CutPlane {
        from: (0.0, 0.0),
        to: (1.0, 0.0),
        pen: 1,
        surface: 0,
        status: 0,
    };
    let changed = view::set_cutting_planes(&[plane])
        .and_then(|()| view::set_cutting_enabled(!cutting.enabled))
        .and_then(|()| view::cutting_planes());
    view::set_cutting_planes(&cutting.planes)?;
    view::set_cutting_enabled(cutting.enabled)?;
    let changed = changed?;
    ensure!(
        changed.enabled != cutting.enabled && changed.planes.len() == 1,
        "cutting planes: {changed:?}"
    );

    let styles = view::styles()?;
    ensure!(styles.names.contains(&styles.current), "{styles:?}");
    // Archicad may keep the previous style, which the library reports as an error.
    if let Some(other) = styles.names.iter().find(|&n| *n != styles.current) {
        let switched = view::set_current_style(other);
        let used = view::styles()?.current;
        ensure!(
            switched.is_ok() == (used == *other),
            "style {other}: {switched:?}, in use {used}"
        );
        if switched.is_ok() {
            view::set_current_style(&styles.current)?;
        }
    }
    ensure!(view::set_current_style("no such style").is_err());
    Ok(())
}

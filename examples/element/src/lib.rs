//! Existing elements: select some, then pick a menu item.
use archicad::element::{self, Geometry, Outline, Resize};
use archicad::{Guid, Result, alert, input, selection, undoable};

archicad::menu_addon! {
    "describe" => describe,
    "move" => move_selection,
    "taller" => taller,
    "wider" => wider,
    "walls" => keep_walls,
    "copy" => copy_selection,
    "quarter" => turned_copy,
    "upstairs" => upstairs,
    "reverse" => reverse_walls,
    "hole" => cut_holes,
    "ridge" => add_ridges,
    "widen-shells" => widen_shells,
    "pierce-shells" => pierce_shells,
    "trim-shells" => trim_shells,
    "clear-shells" => clear_shells,
}

fn describe() -> Result<()> {
    let guids = selection()?;
    if guids.is_empty() {
        return alert!("Elements", "Nothing is selected.");
    }
    // A message box only holds so much.
    const SHOWN: usize = 8;
    let mut lines = Vec::new();
    for &guid in guids.iter().take(SHOWN) {
        let info = element::info(guid)?;
        let shape = match info.geometry {
            Geometry::Wall {
                from,
                to,
                height,
                thickness,
            } => {
                let length = (to.0 - from.0).hypot(to.1 - from.1);
                let thickness =
                    thickness.map_or("not a single value".into(), |t| format!("{t:.2}"));
                format!("Wall: ends {length:.2} apart, height {height:.2}, thickness {thickness}")
            }
            Geometry::Column {
                at,
                height,
                width,
                depth,
                ..
            } => format!(
                "Column at ({:.2}, {:.2}): {width:.2} x {depth:.2}, height {height:.2}",
                at.0, at.1
            ),
            Geometry::Object {
                name,
                at,
                width,
                depth,
                ..
            } => format!(
                "Object \"{name}\" at ({:.2}, {:.2}): {width:.2} x {depth:.2}",
                at.0, at.1
            ),
            Geometry::Other => format!("Element of type {}", info.type_id),
        };
        lines.push(format!(
            "{shape} (story {}, layer {})",
            info.story, info.layer
        ));
    }
    if guids.len() > SHOWN {
        lines.push(format!("... and {} more", guids.len() - SHOWN));
    }
    alert!("Elements", "{}", lines.join("\n"))
}

fn move_selection() -> Result<()> {
    let guids = selection()?;
    undoable!("Move selection", { element::move_by(&guids, 1.0, 0.0)? })
}

fn taller() -> Result<()> {
    resize_selection("Make taller", |geometry| match *geometry {
        Geometry::Wall { height, .. } | Geometry::Column { height, .. } => Some(Resize {
            height: Some(height + 0.5),
            ..Default::default()
        }),
        _ => None,
    })
}

fn wider() -> Result<()> {
    resize_selection("Make wider", |geometry| match *geometry {
        Geometry::Wall {
            thickness: Some(thickness),
            ..
        } => Some(Resize {
            thickness: Some(thickness + 0.1),
            ..Default::default()
        }),
        Geometry::Column { width, .. } | Geometry::Object { width, .. } => Some(Resize {
            width: Some(width + 0.1),
            ..Default::default()
        }),
        _ => None,
    })
}

/// Resizes what `new_size` has an answer for, as one undo step.
fn resize_selection(name: &str, new_size: impl Fn(&Geometry) -> Option<Resize>) -> Result<()> {
    let guids = selection()?;
    let mut changed = 0;
    archicad::undoable(name, || {
        for &guid in &guids {
            if let Some(size) = new_size(&element::info(guid)?.geometry) {
                size.apply(guid)?;
                changed += 1;
            }
        }
        Ok(())
    })?;
    if changed == 0 {
        alert!(name, "Nothing in the selection can be changed this way.")?;
    }
    Ok(())
}

fn keep_walls() -> Result<()> {
    let mut walls: Vec<Guid> = Vec::new();
    for guid in selection()? {
        if matches!(element::info(guid)?.geometry, Geometry::Wall { .. }) {
            walls.push(guid);
        }
    }
    element::select(&walls)
}

fn copy_selection() -> Result<()> {
    let guids = selection()?;
    let mut copies = Vec::new();
    undoable!("Copy selection", {
        copies = element::duplicate(&guids, 2.0, 0.0, 0.0)?;
    })?;
    element::select(&copies)
}

fn turned_copy() -> Result<()> {
    let guids = selection()?;
    undoable!("Copy and turn", {
        element::rotate_copy(&guids, (0.0, 0.0), std::f64::consts::FRAC_PI_2)?;
    })
}

/// Moves the selection one story up.
fn upstairs() -> Result<()> {
    let guids = selection()?;
    let Some(&first) = guids.first() else {
        return Ok(());
    };
    let story = element::info(first)?.story + 1;
    undoable!("Move upstairs", { element::set_story(&guids, story)? })
}

/// Swaps the two ends of the selected walls.
fn reverse_walls() -> Result<()> {
    let guids = selection()?;
    undoable!("Reverse walls", {
        for &guid in &guids {
            if let Geometry::Wall { from, to, .. } = element::info(guid)?.geometry {
                element::set_ends(guid, to, from)?;
            }
        }
    })
}

/// Cuts a square metre out of the middle of the selected slabs.
fn cut_holes() -> Result<()> {
    let guids = selection()?;
    undoable!("Cut holes", {
        for &guid in &guids {
            // Anything without an outline is left alone.
            let Ok(mut shape) = element::outline(guid) else {
                continue;
            };
            let count = shape.outline.len() as f64;
            let (x, y) = shape.outline.iter().fold((0.0, 0.0), |sum, p| {
                (sum.0 + p.0 / count, sum.1 + p.1 / count)
            });
            shape.holes.push(vec![
                (x - 0.5, y - 0.5),
                (x + 0.5, y - 0.5),
                (x + 0.5, y + 0.5),
                (x - 0.5, y + 0.5),
            ]);
            element::set_outline(guid, &shape)?;
        }
    })
}

/// Draws a level line, a metre above the highest corner, across the middle of the selected
/// meshes.
fn add_ridges() -> Result<()> {
    let guids = selection()?;
    undoable!("Add ridges", {
        for &guid in &guids {
            // Anything but a mesh is left alone.
            let Ok(mut shape) = element::mesh_shape(guid) else {
                continue;
            };
            let count = shape.outline.len() as f64;
            let (x, y) = shape.outline.iter().fold((0.0, 0.0), |sum, p| {
                (sum.0 + p.0 / count, sum.1 + p.1 / count)
            });
            let top = shape.outline.iter().map(|p| p.2).fold(0.0, f64::max) + 1.0;
            shape
                .ridges
                .push(vec![(x - 0.5, y, top), (x + 0.5, y, top)]);
            element::set_mesh_shape(guid, &shape)?;
        }
    })
}

/// Makes the profiles of the selected shells half as wide again.
fn widen_shells() -> Result<()> {
    let guids = selection()?;
    undoable!("Widen shells", {
        for &guid in &guids {
            // Anything but a shell is left alone.
            let Ok(mut shape) = element::shell_shape(guid) else {
                continue;
            };
            for point in shape.profile.iter_mut().chain(&mut shape.end_profile) {
                point.0 *= 1.5;
            }
            element::set_shell_shape(guid, &shape)?;
        }
    })
}

/// A square with the given side around a point the user clicks. `None` if they cancel.
fn clicked_square(prompt: &str, side: f64) -> Result<Option<Outline>> {
    let half = side / 2.0;
    Ok(input::point(prompt)?.map(|(x, y)| Outline {
        outline: vec![
            (x - half, y - half),
            (x + half, y - half),
            (x + half, y + half),
            (x - half, y + half),
        ],
        ..Default::default()
    }))
}

/// Cuts a square metre hole straight down through the selected shells.
fn pierce_shells() -> Result<()> {
    let guids = selection()?;
    let Some(hole) = clicked_square("Centre of the hole", 1.0)? else {
        return Ok(());
    };
    undoable!("Pierce shells", {
        for &guid in &guids {
            // Anything but a shell is left alone.
            if element::shell_shape(guid).is_ok() {
                element::add_shell_hole(guid, &hole)?;
            }
        }
    })
}

/// Trims the selected shells to a square of 5 m.
fn trim_shells() -> Result<()> {
    let guids = selection()?;
    let Some(contour) = clicked_square("Centre of what stays", 5.0)? else {
        return Ok(());
    };
    undoable!("Trim shells", {
        for &guid in &guids {
            if element::shell_shape(guid).is_ok() {
                element::set_shell_contour(guid, &contour)?;
            }
        }
    })
}

/// Removes all holes of the selected shells. A contour cannot be removed.
fn clear_shells() -> Result<()> {
    let guids = selection()?;
    undoable!("Clear shells", {
        for &guid in &guids {
            let Ok(shape) = element::shell_shape(guid) else {
                continue;
            };
            for index in (0..shape.holes.len()).rev() {
                element::remove_shell_hole(guid, index)?;
            }
        }
    })
}

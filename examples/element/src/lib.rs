//! Existing elements: select some, then pick a menu item.
use archicad::element::{self, Geometry, Resize};
use archicad::{Guid, Result, alert, selection, undoable};

archicad::menu_addon! {
    "describe" => describe,
    "move" => move_selection,
    "taller" => taller,
    "wider" => wider,
    "walls" => keep_walls,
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

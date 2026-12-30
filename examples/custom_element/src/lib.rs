//! A "pergola" element type of our own.
//!
//! Add-ons cannot add element types to Archicad. Instead a pergola is columns and beams,
//! grouped so that they are picked and moved together, each tagged with what it belongs
//! to. It stays editable with the ordinary tools, but nothing follows by itself: to change
//! its size, delete it and create it again.
use archicad::{Result, alert, composite, create, input, undoable};

archicad::menu_addon! {
    "pergola" => pergola,
    "identify" => identify,
}

/// Starts the tag of every part, so that other data is not mistaken for ours.
const TAG: &str = "pergola:";

struct Pergola {
    corner: (f64, f64),
    width: f64,
    depth: f64,
    height: f64,
}

impl Pergola {
    /// Creates the parts, tags them and groups them. Needs an undo step around it.
    fn create(&self) -> Result<()> {
        let (x, y) = self.corner;
        let corners = [
            (x, y),
            (x + self.width, y),
            (x + self.width, y + self.depth),
            (x, y + self.depth),
        ];
        let mut parts = Vec::new();
        for at in corners {
            parts.push(create!(Column {
                at: at,
                height: self.height
            })?);
        }
        for (i, &from) in corners.iter().enumerate() {
            parts.push(create!(Beam {
                from: from,
                to: corners[(i + 1) % corners.len()],
                level: self.height
            })?);
        }
        let tag = format!("{TAG}{} x {} x {}", self.width, self.depth, self.height);
        for &part in &parts {
            composite::set_tag(part, &tag)?;
        }
        composite::group(&parts)?;
        Ok(())
    }
}

fn pergola() -> Result<()> {
    let Some(corner) = input::point("Lower left corner of the pergola")? else {
        return Ok(());
    };
    let pergola = Pergola {
        corner,
        width: 4.0,
        depth: 3.0,
        height: 2.5,
    };
    undoable("Create pergola", || pergola.create())
}

/// Reads the tag back from a clicked element.
fn identify() -> Result<()> {
    let Some(element) = input::element("Click an element")? else {
        return Ok(());
    };
    match composite::tag(element)?
        .as_deref()
        .and_then(|t| t.strip_prefix(TAG))
    {
        Some(size) => alert!("Pergola", "Part of a pergola of {size} m"),
        None => alert!("Pergola", "Not part of a pergola"),
    }
}

//! Solids built vertex by vertex and placed as morphs. Lengths are in metres.
use archicad::body::Body;
use archicad::{Result, undoable};

archicad::menu_addon! {
    "box" => cuboid,
    "pyramid" => pyramid,
}

/// A 3 x 2 x 1 box at the project origin, on the current story.
fn cuboid() -> Result<()> {
    undoable("Place box", || {
        let mut body = Body::new()?;
        let (w, d, h) = (3.0, 2.0, 1.0);
        let base = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
        let mut corners = Vec::new();
        for z in [0.0, h] {
            for (x, y) in base {
                corners.push(body.vertex(x, y, z)?);
            }
        }
        // Each face counterclockwise, seen from outside.
        for face in [
            [0, 3, 2, 1], // bottom
            [4, 5, 6, 7], // top
            [0, 1, 5, 4],
            [1, 2, 6, 5],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
        ] {
            body.face(&face.map(|i| corners[i]))?;
        }
        body.into_morph((0.0, 0.0, 0.0), None)?;
        Ok(())
    })
}

/// A square pyramid next to the box.
fn pyramid() -> Result<()> {
    undoable("Place pyramid", || {
        let mut body = Body::new()?;
        let a = body.vertex(0.0, 0.0, 0.0)?;
        let b = body.vertex(2.0, 0.0, 0.0)?;
        let c = body.vertex(2.0, 2.0, 0.0)?;
        let d = body.vertex(0.0, 2.0, 0.0)?;
        let top = body.vertex(1.0, 1.0, 1.5)?;
        body.face(&[a, d, c, b])?;
        for (from, to) in [(a, b), (b, c), (c, d), (d, a)] {
            body.face(&[from, to, top])?;
        }
        body.into_morph((5.0, 0.0, 0.0), None)?;
        Ok(())
    })
}

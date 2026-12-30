//! Solids built vertex by vertex, or from profiles, and placed as morphs. Lengths are
//! in metres and angles in radians.
use std::f64::consts::TAU;

use archicad::body::{Body, Edges, Solid};
use archicad::{Result, undoable};

archicad::menu_addon! {
    "box" => cuboid,
    "pyramid" => pyramid,
    "shapes" => shapes,
    "pipe" => pipe,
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

/// A cylinder, a sphere, a slab with a hole and a turned vase, in a row.
fn shapes() -> Result<()> {
    undoable("Place shapes", || {
        Solid::cylinder(0.5, 2.0, 24)?.into_morph((0.0, 5.0, 0.0), None)?;

        let mut ball = Body::new()?;
        ball.add(&Solid::sphere(0.75, 24)?)?;
        ball.set_edges(Edges::Smooth);
        ball.into_morph((2.5, 5.0, 0.75), None)?;

        let outline = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.5), (0.0, 1.5)];
        let hole = [(0.5, 0.5), (1.5, 0.5), (1.5, 1.0), (0.5, 1.0)];
        Solid::extrude(&outline, &[&hole], 0.25)?.into_morph((4.0, 4.25, 0.0), None)?;

        // (radius, height) corners, up the outside and back down the inside.
        let profile = [
            (0.0, 0.0),
            (0.4, 0.0),
            (0.7, 0.5),
            (0.3, 1.2),
            (0.45, 1.5),
            (0.35, 1.5),
            (0.2, 1.2),
            (0.55, 0.5),
            (0.3, 0.1),
            (0.0, 0.1),
        ];
        Solid::revolve(&profile, TAU, 24)?.into_morph((8.0, 5.0, 0.0), None)?;
        Ok(())
    })
}

/// A square duct that runs, turns and climbs.
fn pipe() -> Result<()> {
    undoable("Sweep a pipe", || {
        let profile = [(-0.15, -0.15), (0.15, -0.15), (0.15, 0.15), (-0.15, 0.15)];
        let path = [
            (0.0, 0.0, 0.0),
            (4.0, 0.0, 0.0),
            (4.0, 3.0, 0.0),
            (4.0, 3.0, 2.5),
        ];
        Solid::sweep(&profile, &path)?.into_morph((0.0, 8.0, 0.5), None)?;
        Ok(())
    })
}

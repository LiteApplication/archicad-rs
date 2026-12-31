//! Bodies and Morphs.
use std::f64::consts::PI;

use archicad::body::{Body, Edges, Solid};
use archicad::{Error, Guid, Result, composite, elements, project, undoable};

use super::readback::{covers, numbers, shifted, with_other_story};
use super::{exists, make};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    read_back(t);
    let (x, y) = t.spot();
    t.test("morph from a body", || {
        let morph = make(|| {
            let mut body = Body::new()?;
            let a = body.vertex(0.0, 0.0, 0.0)?;
            let b = body.vertex(2.0, 0.0, 0.0)?;
            let c = body.vertex(0.0, 2.0, 0.0)?;
            let d = body.vertex(0.0, 0.0, 2.0)?;
            for face in [[a, c, b], [a, b, d], [b, c, d], [c, a, d]] {
                body.face(&face)?;
            }
            body.set_edges(Edges::Visible);
            body.into_morph((x, y, 0.0), None)
        })?;
        ensure!(exists(morph)?.story == project::current_story()?.index);
        Ok(())
    });
    t.look(&format!("at ({x}, {y}): a tetrahedron with drawn edges"));

    let (x, y) = t.spot();
    t.test("morph polygon with a hole and a normal", || {
        let morph = make(|| {
            let mut body = Body::new()?;
            let mut ring = |corners: [(f64, f64); 4]| -> Result<_> {
                let mut vertices = Vec::new();
                for (x, y) in corners {
                    vertices.push(body.vertex(x, y, 0.0)?);
                }
                let mut edges = Vec::new();
                for i in 0..vertices.len() {
                    edges.push(body.edge(vertices[i], vertices[(i + 1) % vertices.len()])?);
                }
                Ok(edges)
            };
            let outline = ring([(0.0, 0.0), (3.0, 0.0), (3.0, 3.0), (0.0, 3.0)])?;
            let hole = ring([(1.0, 1.0), (1.0, 2.0), (2.0, 2.0), (2.0, 1.0)])?;
            let up = body.normal(0.0, 0.0, 1.0)?;
            body.polygon(&[&outline, &hole], Some(up), None)?;
            body.into_morph((x, y, 1.0), None)
        })?;
        exists(morph)?;
        Ok(())
    });
    t.look(&format!(
        "at ({x}, {y}): a flat 3 m square with a square hole, 1 m up"
    ));

    let (x, y) = t.spot();
    t.test("morphs from solids", || {
        let square = [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)];
        let hole = [(0.5, 0.5), (1.5, 0.5), (1.5, 1.5), (0.5, 1.5)];
        let plate = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)];
        let ring = [(1.0, 0.0), (1.5, 0.0), (1.5, 0.5), (1.0, 0.5)];
        let path = [(0.0, 0.0, 0.0), (3.0, 0.0, 0.0), (3.0, 2.0, 1.0)];
        let solids = [
            (Solid::cuboid(2.0, 1.0, 1.5)?, (0.0, 0.0)),
            (Solid::cylinder(1.0, 2.0, 24)?, (5.0, 1.0)),
            (Solid::sphere(1.0, 24)?, (9.0, 1.0)),
            (Solid::extrude(&plate, &[&hole], 0.5)?, (12.0, 0.0)),
            (Solid::revolve(&ring, 1.5 * PI, 18)?, (2.0, 7.0)),
            (Solid::sweep(&square, &path)?, (7.0, 7.0)),
        ];
        let mut morphs: Vec<Guid> = Vec::new();
        for (solid, (dx, dy)) in &solids {
            morphs.push(make(|| solid.into_morph((x + dx, y + dy, 0.0), None))?);
        }
        let type_id = exists(morphs[0])?.type_id;
        let listed = elements(type_id)?;
        ensure!(morphs.iter().all(|m| listed.contains(m)));

        let before = listed.len();
        let refused = undoable("Self test", || {
            solids[0].0.into_morph((x, y, 0.0), Some(999))?;
            Ok(())
        });
        ensure!(refused.is_err(), "a story that does not exist was accepted");
        ensure!(elements(type_id)?.len() == before);
        Ok(())
    });
    t.look(&format!(
        "morphs at ({x}, {y}) in 3D: box, cylinder, sphere, plate with a hole, three quarters of a \
         ring, and a square bar with a mitred bend that climbs"
    ));
}

fn read_back(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("morph size, place, height and story", || {
        let cuboid = Solid::cuboid(2.0, 1.0, 1.5)?;
        let low = make(|| cuboid.into_morph((x, y, 0.0), None))?;
        covers(low, (x, y), (x + 2.0, y + 1.0), 0.05)?;
        let high = make(|| cuboid.into_morph((x + 4.0, y, 1.37), None))?;
        covers(high, (x + 4.0, y), (x + 6.0, y + 1.0), 0.05)?;
        ensure!(
            shifted(&numbers(low)?, &numbers(high)?, 1.37),
            "the height above the story had no effect"
        );
        let cylinder =
            make(|| Solid::cylinder(1.5, 1.0, 24)?.into_morph((x + 9.0, y + 2.0, 0.0), None))?;
        covers(cylinder, (x + 7.5, y + 0.5), (x + 10.5, y + 3.5), 0.05)?;
        let sphere = make(|| Solid::sphere(1.0, 24)?.into_morph((x + 2.0, y + 6.0, 0.0), None))?;
        covers(sphere, (x + 1.0, y + 5.0), (x + 3.0, y + 7.0), 0.05)?;
        let plate = [(0.0, 0.0), (3.0, 0.0), (3.0, 2.0), (0.0, 2.0)];
        let downwards =
            make(|| Solid::extrude(&plate, &[], -0.5)?.into_morph((x + 6.0, y + 6.0, 0.0), None))?;
        covers(downwards, (x + 6.0, y + 6.0), (x + 9.0, y + 8.0), 0.05)?;

        // Two solids in one Morph.
        let both = make(|| {
            let mut body = Body::new()?;
            body.add(&Solid::cuboid(1.0, 1.0, 1.0)?)?;
            body.add(&Solid::sweep(
                &[(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)],
                &[(3.0, 0.5, 0.0), (5.0, 0.5, 0.0)],
            )?)?;
            body.into_morph((x, y + 10.0, 0.0), None)
        })?;
        covers(both, (x, y + 10.0), (x + 5.0, y + 11.0), 0.05)?;

        with_other_story(|story| {
            let above = make(|| cuboid.into_morph((x, y + 14.0, 0.0), Some(story)))?;
            let found = exists(above)?.story;
            undoable("Self test", || archicad::delete(&[above]))?;
            ensure!(found == story, "on story {found}, not {story}");
            Ok(())
        })?;
        undoable("Self test tag", || composite::set_tag(low, ""))?;
        ensure!(composite::tag(low)?.is_none(), "an empty tag is a tag");
        ensure!(
            composite::set_tag(low, "outside an undo step").is_err(),
            "a tag was set outside an undo step"
        );
        Ok(())
    });

    let (x, y) = t.spot();
    t.test("morph edge styles, surface override, shared edges", || {
        for (edges, dx) in [(Edges::Smooth, 0.0), (Edges::Hidden, 3.0)] {
            exists(make(|| {
                let mut body = Body::new()?;
                body.add(&Solid::sphere(1.0, 12)?)?;
                body.set_edges(edges);
                body.into_morph((x + 1.0 + dx, y + 1.0, 0.0), None)
            })?)?;
        }
        exists(make(|| {
            let mut body = Body::new()?;
            let a = body.vertex(0.0, 0.0, 0.0)?;
            let b = body.vertex(2.0, 0.0, 0.0)?;
            let c = body.vertex(0.0, 2.0, 0.0)?;
            let ab = body.edge(a, b)?;
            ensure!(body.edge(a, b)? == ab && body.edge(b, a)? == -ab && -(-ab) == ab);
            let outline = [ab, body.edge(b, c)?, body.edge(c, a)?];
            let up = body.normal(0.0, 0.0, 1.0)?;
            ensure!(-up != up && -(-up) == up);
            body.polygon(&[&outline], Some(up), Some(1))?;
            body.into_morph((x + 7.0, y, 0.0), None)
        })?)?;
        Ok(())
    });
    t.look(&format!(
        "morphs at ({x}, {y}) in 3D: a smooth sphere, a faceted one without edge lines, and a \
         triangle with the first surface of the project"
    ));

    t.test("bodies and solids refuse nonsense", || {
        let mut body = Body::new()?;
        let a = body.vertex(0.0, 0.0, 0.0)?;
        let b = body.vertex(1.0, 0.0, 0.0)?;
        let c = body.vertex(0.0, 1.0, 0.0)?;
        ensure!(matches!(body.face(&[a, b]), Err(Error::Other(_))));
        ensure!(body.polygon(&[], None, None).is_err());
        let outline = [body.edge(a, b)?, body.edge(b, c)?, body.edge(c, a)?];
        let up = body.normal(0.0, 0.0, 1.0)?;
        let mut other = Body::new()?;
        ensure!(
            other.polygon(&[&outline], None, None).is_err(),
            "edges of another body were accepted"
        );
        let d = other.vertex(0.0, 0.0, 0.0)?;
        let e = other.vertex(1.0, 0.0, 0.0)?;
        let f = other.vertex(0.0, 1.0, 0.0)?;
        let own = [other.edge(d, e)?, other.edge(e, f)?, other.edge(f, d)?];
        ensure!(
            other.polygon(&[&own], Some(up), None).is_err(),
            "a normal of another body was accepted"
        );
        // The same again where the other body has indices equal to these.
        let up_there = other.normal(0.0, 0.0, 1.0)?;
        other.polygon(&[&own], Some(up_there), None)?;
        ensure!(
            other.polygon(&[&outline], None, None).is_err(),
            "edges of another body with indices in use were accepted"
        );
        ensure!(
            other.polygon(&[&own], Some(up), None).is_err(),
            "a normal of another body with an index in use was accepted"
        );
        ensure!(
            other.edge(a, b).is_err() && other.face(&[a, b, c]).is_err(),
            "vertices of another body were accepted"
        );

        let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let ring = [(1.0, 0.0), (2.0, 0.0), (2.0, 1.0)];
        let straight = [(0.0, 0.0, 0.0), (1.0, 0.0, 0.0)];
        let cases = [
            ("flat box", Solid::cuboid(1.0, 0.0, 1.0)),
            ("two sided cylinder", Solid::cylinder(1.0, 1.0, 2)),
            ("negative radius", Solid::cylinder(-1.0, 1.0, 8)),
            ("two sided sphere", Solid::sphere(1.0, 2)),
            ("height 0", Solid::extrude(&square, &[], 0.0)),
            ("NaN height", Solid::extrude(&square, &[], f64::NAN)),
            ("two corners", Solid::extrude(&square[..2], &[], 1.0)),
            (
                "repeated corner",
                Solid::extrude(&[(0.0, 0.0), (0.0, 0.0), (1.0, 1.0)], &[], 1.0),
            ),
            ("angle 0", Solid::revolve(&ring, 0.0, 8)),
            ("angle beyond a turn", Solid::revolve(&ring, 7.0, 8)),
            ("half turn in one step", Solid::revolve(&ring, PI, 1)),
            (
                "radius below 0",
                Solid::revolve(&[(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0)], PI, 4),
            ),
            ("path of one point", Solid::sweep(&square, &straight[..1])),
            (
                "path standing still",
                Solid::sweep(&square, &[straight[0], straight[0]]),
            ),
            (
                "path doubling back",
                Solid::sweep(&square, &[straight[0], straight[1], straight[0]]),
            ),
        ];
        let accepted: Vec<_> = cases
            .iter()
            .filter(|(_, r)| r.is_ok())
            .map(|(what, _)| *what)
            .collect();
        ensure!(accepted.is_empty(), "accepted: {accepted:?}");
        Ok(())
    });
}

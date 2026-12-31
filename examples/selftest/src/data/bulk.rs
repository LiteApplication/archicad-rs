//! Many elements read at once, collisions and the DWG/DXF export. What is made is deleted.

use archicad::documentation;
use archicad::element::{self, CollisionSettings};
use archicad::{Error, Guid, Result, create, undoable};

use super::{folder, rectangle};
use crate::harness::{Tester, ensure};

pub(super) fn run(t: &mut Tester) {
    let spot = t.spot();
    t.test("bulk headers and collisions", || {
        headers_and_collisions(spot)
    });
    t.test("DWG and DXF export", cad_export);
}

fn headers_and_collisions((x, y): (f64, f64)) -> Result<()> {
    let mut slabs = [Guid::NULL; 3];
    undoable!("Selftest slabs", {
        // The first two overlap, the third stands apart.
        for (slot, offset) in slabs.iter_mut().zip([0.0, 2.0, 10.0]) {
            *slot = create!(Slab {
                outline: rectangle(x + offset, y, 4.0, 4.0)
            })?;
        }
    })?;
    let checked = check_slabs(slabs);
    undoable!("Selftest cleanup", {
        archicad::delete(&slabs)?;
    })?;
    checked?;
    ensure!(
        element::headers(&slabs).is_err(),
        "headers of deleted elements"
    );
    Ok(())
}

fn check_slabs(slabs: [Guid; 3]) -> Result<()> {
    let headers = element::headers(&slabs)?;
    ensure!(headers.len() == slabs.len(), "{} headers", headers.len());
    for (header, guid) in headers.iter().zip(slabs) {
        let info = element::info(guid)?;
        ensure!(header.guid == guid, "headers out of order");
        ensure!(
            (header.type_id, header.story, header.layer) == (info.type_id, info.story, info.layer),
            "{header:?} against {info:?}"
        );
        ensure!(header.modi_stamp != 0, "no modification stamp");
        ensure!(
            header.bounds == Some(element::bounds(guid)?),
            "bounds {:?}",
            header.bounds
        );
    }
    let all = element::all_headers()?;
    ensure!(
        headers.iter().all(|header| all.contains(header)),
        "not all of them are among all elements"
    );
    ensure!(element::headers(&[])?.is_empty());

    let [first, second, apart] = slabs;
    let settings = CollisionSettings::default();
    let found = element::collisions(&[first], &[second, apart], &settings)?;
    ensure!(
        found.len() == 1 && found[0].first == first && found[0].second == second && found[0].body,
        "{found:?}"
    );
    ensure!(element::collisions(&[first], &[first], &settings)?.is_empty());
    let nothing = Guid { bytes: [7; 16] };
    ensure!(
        element::collisions(&[first], &[nothing], &settings).is_err(),
        "an element that does not exist was accepted"
    );
    Ok(())
}

fn cad_export() -> Result<()> {
    let folder = folder()?;
    ensure!(
        documentation::export_dwg(&folder.join("plan.txt"), None).is_err(),
        "a .txt was taken"
    );
    let demo = documentation::is_demo_version()?;
    for (name, magic) in [("plan.dwg", &b"AC10"[..]), ("plan.dxf", &b""[..])] {
        let path = folder.join(name);
        // Not there on the first run.
        let _ = std::fs::remove_file(&path);
        let exported = documentation::export_dwg(&path, None);
        if demo {
            ensure!(exported.is_err(), "the demo version exported {name}");
            ensure!(!path.exists(), "a refused export left {name}");
            continue;
        }
        exported?;
        let data = std::fs::read(&path).map_err(|e| Error::Other(e.to_string()))?;
        ensure!(data.starts_with(magic), "{name} is something else");
    }
    Ok(())
}

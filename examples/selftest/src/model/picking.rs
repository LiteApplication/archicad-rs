//! Selection, listing, deletion and rollback.
use archicad::element;
use archicad::{Error, Result, create, elements, selection, undoable};

use super::{exists, make};
use crate::harness::{Tester, ensure};

pub fn run(t: &mut Tester) {
    let (x, y) = t.spot();
    t.test("select and selection", || {
        let first = make(|| create!(Column { at: (x, y) }))?;
        let second = make(|| create!(Column { at: (x + 2.0, y) }))?;
        let before = selection()?;
        let result = (|| -> Result<()> {
            element::select(&[first, second])?;
            let selected = selection()?;
            ensure!(
                selected.len() == 2 && selected.contains(&first) && selected.contains(&second),
                "selected: {selected:?}"
            );
            element::select(&[second])?;
            ensure!(selection()? == [second]);
            element::select(&[])?;
            ensure!(selection()?.is_empty(), "the selection was not cleared");
            Ok(())
        })();
        element::select(&before)?;
        result
    });

    let (x, y) = t.spot();
    t.test("list, delete and roll back", || {
        let first = make(|| create!(Column { at: (x, y) }))?;
        let type_id = exists(first)?.type_id;
        let count = elements(type_id)?.len();
        let second = make(|| create!(Column { at: (x + 2.0, y) }))?;
        ensure!(elements(type_id)?.len() == count + 1);
        ensure!(exists(second)?.type_id == type_id);

        undoable!("Self test delete", { archicad::delete(&[second])? })?;
        ensure!(elements(type_id)?.len() == count && !elements(type_id)?.contains(&second));
        let gone = element::info(second).err();
        ensure!(gone.is_some(), "a deleted element can still be read");
        ensure!(
            gone.as_ref().and_then(Error::name).is_some(),
            "the error has no DevKit name: {gone:?}"
        );

        let failed = undoable("Self test rollback", || {
            create!(Column { at: (x + 4.0, y) })?;
            Err(Error::Other("roll back".into()))
        });
        ensure!(failed == Err(Error::Other("roll back".into())));
        ensure!(
            elements(type_id)?.len() == count,
            "the failed step was not rolled back"
        );
        Ok(())
    });
}

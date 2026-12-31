//! Callbacks and add-on objects beyond what the data tests try, calling another add-on, and the
//! macros. Here rather than with the data tests as the call needs the full add-on to be the
//! caller.

use archicad::callbacks::{self, objects};
use archicad::{Error, Guid, Result, addons, create, element, organize, project, undoable};

use crate::harness::{Tester, ensure, folder};
use crate::requests;

const OBJECT: &str = "archicad-rs.selftest.calls";

archicad::native_only! {
    fn in_archicad() -> bool { true }
}

archicad::without_host! {
    fn in_archicad() -> bool { false }
}

pub fn run(t: &mut Tester) {
    let at = t.spot();
    t.test("macros: undoable! rolls back after an error", || {
        let mut made = Guid::NULL;
        let failed = undoable!("Selftest rollback", {
            made = create!(Wall {
                from: at,
                to: (at.0 + 5.0, at.1),
            })?;
            Err::<(), Error>(Error::Other("expected".into()))?;
        });
        ensure!(failed == Err(Error::Other("expected".into())), "{failed:?}");
        ensure!(made != Guid::NULL, "the wall was not made");
        ensure!(element::info(made).is_err(), "the wall is still there");
        Ok(())
    });
    let at = t.spot();
    t.test(
        "macros: a panic in an undo step is an error and rolls back",
        || {
            let mut made = Guid::NULL;
            let failed = archicad::undoable("Selftest panic", || -> Result<()> {
                made = create!(Wall {
                    from: at,
                    to: (at.0 + 5.0, at.1),
                })?;
                panic!("expected panic")
            });
            ensure!(failed.is_err(), "no error");
            ensure!(made != Guid::NULL, "the wall was not made");
            ensure!(element::info(made).is_err(), "the wall is still there");
            Ok(())
        },
    );
    let at = t.spot();
    t.test("macros: model changes need an undo step", || {
        let outside = create!(Wall {
            from: at,
            to: (at.0 + 5.0, at.1),
        });
        ensure!(outside.is_err(), "made outside of one: {outside:?}");
        Ok(())
    });
    t.test(
        "macros: report!, native_only! and message box mistakes",
        || {
            ensure!(
                in_archicad(),
                "without_host! code was built into the add-on"
            );
            archicad::report!("selftest: report with {} and {name}", 1, name = "a name")?;
            ensure!(archicad::choose("x", "y", &["1", "2", "3", "4"]).is_err());
            Ok(())
        },
    );
    t.look("macros: the report window has the line \"report with 1 and a name\"; it cannot be read back");
    t.look(
        "macros: menu_addon! cannot be tried beside addon!, as an add-on declares itself only once",
    );

    t.test(
        "callbacks: attribute flags follow the layer",
        attribute_flags,
    );
    t.test(
        "callbacks: a command inside a command, or one that panics, fails",
        || {
            let mut nested = Ok(());
            undoable!("Selftest nested command", {
                nested = callbacks::call_command("Selftest nested", || Ok(()));
            })?;
            ensure!(nested.is_err(), "a command ran inside an undo step");
            let panicked = callbacks::call_command("Selftest panic", || panic!("expected panic"));
            ensure!(panicked.is_err(), "no error after a panic");
            callbacks::call_command("Selftest again", || Ok(()))
        },
    );
    t.test(
        "callbacks: renaming, emptying and missing add-on objects",
        object_edges,
    );

    if requests::pending("live").is_empty() {
        t.test("addons: a call runs the other add-on's on_call", call_live);
    } else {
        t.look("addons: not called, as requests are waiting for the live add-on");
    }
}

fn flags(index: i32) -> Result<i16> {
    // `api::enums::AttrTypeID::LayerID`.
    callbacks::attributes(1)?
        .into_iter()
        .find(|a| a.index == index)
        .map(|a| a.flags)
        .ok_or_else(|| Error::Other("the layer is not listed".into()))
}

fn attribute_flags() -> Result<()> {
    let layer = project::ensure_layer("archicad-rs selftest flags")?;
    organize::set_layer_hidden(&layer, false)?;
    let shown = flags(layer.index);
    organize::set_layer_hidden(&layer, true)?;
    let hidden = flags(layer.index);
    organize::set_layer_hidden(&layer, layer.hidden)?;
    let (shown, hidden) = (shown?, hidden?);
    ensure!(shown != hidden, "hiding left the flags at {shown}");
    ensure!(
        callbacks::attributes(-1).is_err(),
        "there is no attribute type -1"
    );
    Ok(())
}

fn object_edges() -> Result<()> {
    let renamed = format!("{OBJECT} renamed");
    for name in [OBJECT, renamed.as_str()] {
        if let Some(left) = objects::find(name)? {
            undoable!("Selftest remove object", { objects::delete(left)? })?;
        }
    }
    ensure!(objects::find(OBJECT)?.is_none(), "found before it was made");
    let mut guid = Guid::NULL;
    undoable!("Selftest object", {
        guid = objects::create(OBJECT, b"kept")?
    })?;
    let result = change_object(guid, &renamed);
    let deleted = undoable!("Selftest delete object", { objects::delete(guid)? });
    result?;
    deleted?;
    ensure!(objects::content(guid).is_err(), "a deleted object was read");
    let again = undoable!("Selftest delete twice", { objects::delete(guid)? });
    ensure!(again.is_err(), "deleted twice");
    Ok(())
}

fn change_object(guid: Guid, renamed: &str) -> Result<()> {
    undoable!("Selftest rename object", {
        objects::modify(guid, Some(renamed), None)?
    })?;
    let read = objects::content(guid)?;
    ensure!(
        read.name == renamed && read.content == b"kept",
        "read {read:?}"
    );
    ensure!(
        objects::find(renamed)? == Some(guid),
        "not found by its new name"
    );
    ensure!(
        objects::find(OBJECT)?.is_none(),
        "still found by its old name"
    );
    let nothing = undoable!("Selftest change nothing", {
        objects::modify(guid, None, None)?
    });
    ensure!(nothing.is_err(), "changing nothing was accepted");
    undoable!("Selftest empty object", {
        objects::modify(guid, None, Some(b""))?
    })?;
    let read = objects::content(guid)?;
    ensure!(
        read.name == renamed && read.content.is_empty(),
        "read {read:?}"
    );
    Ok(())
}

/// Passes a request to the live add-on: only its `on_call` handles it.
fn call_live() -> Result<()> {
    let io = |e: std::io::Error| Error::Other(e.to_string());
    let out = folder().join("results").join("selftest-call");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(requests::requests()).map_err(io)?;
    let request = requests::requests().join("selftest-call.live");
    std::fs::write(&request, "list\n").map_err(io)?;
    let called = addons::call(crate::LIVE.0, crate::LIVE.1);
    let left = std::fs::remove_file(&request).is_ok();
    if let Err(error) = called {
        return Err(Error::Other(format!(
            "{error} (is Rust Self Test Live in the Add-On Manager since Archicad started?)"
        )));
    }
    ensure!(!left, "the request was left: on_call did not run");
    let done = std::fs::read_to_string(out.join("done")).map_err(io)?;
    ensure!(done.starts_with("ok"), "{done}");
    let names = std::fs::read_to_string(out.join("tests.txt")).map_err(io)?;
    ensure!(!names.trim().is_empty(), "no test names");
    Ok(())
}

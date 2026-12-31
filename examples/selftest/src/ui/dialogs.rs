//! Dialogs, palettes, the pet palette and message boxes.

use std::cell::Cell;
use std::rc::Rc;

use archicad::dialogs::Palette;
use archicad::dialogs::{self, Dialog, Form, PetPalette, Value};
use archicad::{Error, Result, alert, confirm, report};

use crate::harness::{Tester, ensure};

const CLOSE: &str = "selftest: close";
const PALETTE: &str = "Selftest palette";
const FLOATING: &str = "Selftest floating palette";
const AUTO_PALETTE: &str = "Selftest automatic palette";
const PLACES: [(usize, &str); 5] = [
    (0, "Building"),
    (1, "Ground floor"),
    (2, "Kitchen"),
    (2, "Office"),
    (0, "Site"),
];
const LAYERS: [(usize, &str); 3] = [(0, "Structure"), (1, "Walls"), (1, "Slabs")];

thread_local! {
    static CLICKS: Cell<usize> = const { Cell::new(0) };
    static PET_ITEM: Cell<Option<usize>> = const { Cell::new(None) };
    static PALETTE_SHOWN: Cell<bool> = const { Cell::new(false) };
    /// Clicks that ran a function the palette should have replaced.
    static STALE: Cell<usize> = const { Cell::new(0) };
}

/// What can only be checked after the palette was clicked.
pub fn verify(t: &mut Tester) {
    if PALETTE_SHOWN.get() {
        t.test("palette: clicks ran the functions of the last show", || {
            ensure!(CLICKS.get() > 0, "\"Count a click\" was not pressed");
            ensure!(STALE.get() == 0, "a replaced function ran");
            Ok(())
        });
    }
}

pub fn summary() -> String {
    format!(
        "palette clicks: {}, pet palette item: {:?}",
        CLICKS.get(),
        PET_ITEM.get()
    )
}

/// Opens the dialog without showing it to the user: `check` runs as it opens, and its
/// sentinel error closes it again.
fn probe(
    dialog: Dialog,
    mut check: impl FnMut(&mut Form<'_>) -> Result<()> + 'static,
) -> Result<()> {
    let ran = Rc::new(Cell::new(false));
    let seen = ran.clone();
    let shown = dialog
        .on_change(move |form| {
            check(form)?;
            seen.set(true);
            Err(Error::Other(CLOSE.into()))
        })
        .show();
    match shown {
        Err(Error::Other(message)) if message == CLOSE && ran.get() => Ok(()),
        Err(error) => Err(error),
        Ok(_) => Err(Error::Other("the callback did not close the dialog".into())),
    }
}

/// A dialog with every kind of field.
fn full(title: &str, note: &str) -> Dialog {
    Dialog::new(title)
        .note(note)
        .text("Name", "Wall")
        .number("Height", 3.0)
        .checkbox("Unlock", false)
        .text("Extra", "")
        .choice("Side", &["Left", "Right"], 0)
        .radio("Shape", &["A", "B"], 0)
        .tab("Lists")
        .list("List", &["one", "two"], 1)
        .multi_list("Many", &["one", "two", "three"], &[2, 0])
        .tab("Tables")
        .table(
            "Room",
            &["Name", "Size"],
            &[&["Gamma", "5"], &["Alpha", "12"], &["Beta", "9"]],
            0,
        )
        .sortable()
        .icons(&["room", "room", ""])
        .multi_table(
            "Export",
            &["Format", "Extension"],
            &[&["Text", "txt"], &["Table", "csv"]],
            &[1],
        )
        .tab("Trees")
        .tree("Place", &PLACES, Some(2))
        .icons(&["", "floor", "room", "room", ""])
        .check_tree("Layers", &LAYERS, &[1])
}

pub fn run(t: &mut Tester) {
    t.test("dialog: every field reads back its initial value", || {
        probe(full("Selftest", "automatic"), |form| {
            ensure!(form.changed().is_none());
            ensure!(form.text("Name") == Some("Wall"));
            ensure!(form.number("Height") == Some(3.0));
            ensure!(form.checked("Unlock") == Some(false));
            ensure!(form.choice("Side") == Some(0));
            ensure!(form.choice("Shape") == Some(0));
            ensure!(form.choice("List") == Some(1));
            ensure!(form.selected("Many") == Some(&[0, 2][..]));
            ensure!(form.choice("Room") == Some(0));
            ensure!(form.selected("Export") == Some(&[1][..]));
            ensure!(form.choice("Place") == Some(2));
            ensure!(form.selected("Layers") == Some(&[1][..]));
            Ok(())
        })
    });
    t.test("dialog: values set from the callback round-trip", || {
        probe(full("Selftest", "automatic"), |form| {
            form.set_text("Name", "changed")?;
            form.set_number("Height", 2.5)?;
            form.set_checked("Unlock", true)?;
            form.set_choice("Side", 1)?;
            form.set_choice("Room", 2)?;
            form.set_choice("Place", 3)?;
            form.set_selected("Many", &[1])?;
            form.set_selected("Layers", &[2, 0])?;
            form.set_enabled("Extra", false)?;
            ensure!(form.get("Name") == Some(Value::Text("changed".into())));
            ensure!(form.number("Height") == Some(2.5));
            ensure!(form.checked("Unlock") == Some(true));
            ensure!(form.choice("Side") == Some(1));
            ensure!(form.choice("Room") == Some(2));
            ensure!(form.choice("Place") == Some(3));
            ensure!(form.selected("Many") == Some(&[1][..]));
            ensure!(form.selected("Layers") == Some(&[0, 2][..]));
            ensure!(form.set_choice("Side", 2).is_err());
            ensure!(form.set_text("Height", "x").is_err());
            ensure!(form.set_number("No such field", 1.0).is_err());
            Ok(())
        })
    });
    t.test("dialog: mistakes are errors", || {
        ensure!(Dialog::new("x").text("a", "").text("a", "").show().is_err());
        ensure!(Dialog::new("x").choice("a", &["b"], 1).show().is_err());
        ensure!(
            Dialog::new("x")
                .list("a", &["b"], 0)
                .icons(&["no such icon"])
                .show()
                .is_err()
        );
        ensure!(
            PetPalette::new()
                .item("wall")
                .columns(2)
                .show(|_| Ok(()))
                .is_err()
        );
        ensure!(
            PetPalette::new()
                .item("no such icon")
                .show(|_| Ok(()))
                .is_err()
        );
        ensure!(Palette::new("x").show().is_err());
        ensure!(archicad::choose("x", "y", &[]).is_err());
        Ok(())
    });
    t.test("palette: show, dock, undock and hide", || {
        let show = || {
            Palette::new(AUTO_PALETTE)
                .button("Nothing", || Ok(()))
                .resizable()
                .show()
        };
        show()?;
        let before = dialogs::palette_is_docked(AUTO_PALETTE)?;
        dialogs::set_palette_docked(AUTO_PALETTE, !before)?;
        let toggled = dialogs::palette_is_docked(AUTO_PALETTE);
        dialogs::set_palette_docked(AUTO_PALETTE, before)?;
        let other = Palette::new(AUTO_PALETTE).button("Other", || Ok(())).show();
        let again = show();
        dialogs::hide_palette(AUTO_PALETTE)?;
        ensure!(toggled? != before, "docking did not change");
        ensure!(dialogs::palette_is_docked(AUTO_PALETTE)? == before);
        ensure!(
            other.is_err(),
            "other buttons under the same title were accepted"
        );
        again?;
        ensure!(!dialogs::palette_is_docked("selftest: never shown")?);
        Ok(())
    });
    form_checks(t);
    palette_checks(t);
}

/// What a dialog can be told to do without the user.
fn form_checks(t: &mut Tester) {
    t.test("dialog: get gives each kind of value", || {
        probe(full("Selftest", "automatic"), |form| {
            ensure!(form.get("Name") == Some(Value::Text("Wall".into())));
            ensure!(form.get("Height") == Some(Value::Number(3.0)));
            ensure!(form.get("Unlock") == Some(Value::Checked(false)));
            for (label, index) in [
                ("Side", 0),
                ("Shape", 0),
                ("List", 1),
                ("Room", 0),
                ("Place", 2),
            ] {
                ensure!(form.get(label) == Some(Value::Choice(index)), "{label}");
            }
            for label in ["Many", "Export", "Layers", "No such field"] {
                ensure!(form.get(label).is_none(), "{label}");
            }
            ensure!(form.text("Height").is_none());
            ensure!(form.number("Name").is_none());
            ensure!(form.checked("Name").is_none());
            ensure!(form.choice("Name").is_none());
            ensure!(form.selected("Name").is_none());
            Ok(())
        })
    });
    t.test("dialog: selections of every list, table and tree", || {
        probe(full("Selftest", "automatic"), |form| {
            form.set_choice("Shape", 1)?;
            form.set_choice("List", 0)?;
            form.set_choice("Room", 1)?;
            ensure!(form.choice("Shape") == Some(1));
            ensure!(form.choice("List") == Some(0));
            ensure!(form.selected("Room") == Some(&[1][..]));
            form.set_selected("Export", &[1, 0, 1])?;
            ensure!(form.selected("Export") == Some(&[0, 1][..]));
            for label in ["List", "Room", "Place"] {
                form.set_selected(label, &[])?;
                ensure!(form.choice(label).is_none(), "{label} still has a choice");
                ensure!(form.selected(label) == Some(&[][..]), "{label}");
                ensure!(
                    form.set_selected(label, &[0, 1]).is_err(),
                    "{label} took two rows"
                );
            }
            form.set_selected("Many", &[])?;
            ensure!(form.selected("Many") == Some(&[][..]));
            ensure!(form.set_selected("Many", &[3]).is_err());
            ensure!(form.set_selected("Name", &[]).is_err());
            ensure!(form.set_choice("Many", 0).is_err());
            ensure!(form.set_choice("Layers", 0).is_err());
            ensure!(form.set_choice("Room", 3).is_err());
            ensure!(form.set_checked("Name", true).is_err());
            ensure!(form.set_enabled("No such field", true).is_err());
            Ok(())
        })
    });
    t.test(
        "dialog: a failing or panicking callback is the error of show",
        || {
            let failed = Dialog::new("x")
                .on_change(|_| Err(Error::Other("expected".into())))
                .show();
            ensure!(failed == Err(Error::Other("expected".into())), "{failed:?}");
            let panicked = Dialog::new("x")
                .on_change(|_| panic!("expected panic"))
                .show();
            ensure!(
                matches!(&panicked, Err(Error::Other(m)) if m.contains("expected panic")),
                "{panicked:?}"
            );
            Ok(())
        },
    );
    t.test("dialog: a second on_change replaces the first", || {
        let first = Rc::new(Cell::new(false));
        let ran = first.clone();
        let dialog = Dialog::new("x").on_change(move |_| {
            ran.set(true);
            Ok(())
        });
        probe(dialog, |_| Ok(()))?;
        ensure!(!first.get(), "the first callback ran");
        Ok(())
    });
    t.test("dialog: every wrong field is refused", || {
        let new = || Dialog::new("x");
        let wrong = [
            ("no buttons", new().buttons(&[])),
            ("radio out of range", new().radio("a", &["b"], 1)),
            ("list out of range", new().list("a", &["b"], 1)),
            (
                "multi list out of range",
                new().multi_list("a", &["b"], &[1]),
            ),
            ("table out of range", new().table("a", &["c"], &[&["1"]], 1)),
            (
                "multi table out of range",
                new().multi_table("a", &["c"], &[&["1"]], &[1]),
            ),
            ("uneven table", new().table("a", &["c"], &[&["1", "2"]], 0)),
            ("table without columns", new().table("a", &[], &[&[]], 0)),
            ("tree without a parent", new().tree("a", &[(1, "b")], None)),
            ("tree out of range", new().tree("a", &[(0, "b")], Some(1))),
            (
                "check tree out of range",
                new().check_tree("a", &[(0, "b")], &[1]),
            ),
            ("sortable on a list", new().list("a", &["b"], 0).sortable()),
            ("icons on a text", new().text("a", "").icons(&[""])),
            ("too few icons", new().list("a", &["b"], 0).icons(&[])),
            (
                "unknown tree icon",
                new().tree("a", &[(0, "b")], None).icons(&["no such icon"]),
            ),
            (
                "label twice on two tabs",
                new().tab("1").text("a", "").tab("2").number("a", 1.0),
            ),
        ];
        for (what, dialog) in wrong {
            // Should one be accepted, its callback closes it before it is shown.
            let shown = dialog.on_change(|_| Err(Error::Other(CLOSE.into()))).show();
            ensure!(
                !matches!(&shown, Err(Error::Other(m)) if m == CLOSE) && shown.is_err(),
                "{what}: {shown:?}"
            );
        }
        ensure!(PetPalette::new().show(|_| Ok(())).is_err());
        ensure!(PetPalette::new().item("").show(|_| Ok(())).is_err());
        ensure!(
            PetPalette::new()
                .item("wall")
                .columns(0)
                .show(|_| Ok(()))
                .is_err()
        );
        let mut many = PetPalette::new();
        for _ in 0..33 {
            many = many.item("wall");
        }
        ensure!(many.show(|_| Ok(())).is_err(), "33 items");
        Ok(())
    });
}

fn palette_checks(t: &mut Tester) {
    t.test(
        "palette: what cannot change, and palettes never shown",
        || {
            const FIXED: &str = "Selftest fixed palette";
            let fixed = || {
                Palette::new(FIXED)
                    .button("Nothing", || Ok(()))
                    .dockable(false)
            };
            fixed().show()?;
            let docked = dialogs::palette_is_docked(FIXED);
            let resized = fixed().resizable().show();
            dialogs::hide_palette(FIXED)?;
            dialogs::hide_palette(FIXED)?;
            let again = fixed().show();
            dialogs::hide_palette(FIXED)?;
            ensure!(!docked?, "docked although not dockable");
            ensure!(resized.is_err(), "became resizable after it was shown");
            again?;
            dialogs::hide_palette("selftest: never shown")?;
            ensure!(dialogs::set_palette_docked("selftest: never shown", true).is_err());
            Ok(())
        },
    );
    t.look("palettes: whether one is visible cannot be read back; none of the automatic ones may stay open");
}

fn answered(dialog: Dialog) -> Result<archicad::dialogs::Answer> {
    dialog
        .show()?
        .ok_or_else(|| Error::Other("the dialog was cancelled".into()))
}

/// The "dialogs" menu item: follow the note at the top of each dialog.
pub fn interactive() -> Result<()> {
    let mut t = super::tester();
    t.test("dialog: OK keeps the initial values", || {
        let answer = answered(full(
            "1 of 8",
            "Look at all tabs (icons on rows and items), change nothing, press OK.",
        ))?;
        ensure!(answer.button() == "OK");
        ensure!(answer.text("Name") == Some("Wall"));
        ensure!(answer.number("Height") == Some(3.0));
        ensure!(answer.checked("Unlock") == Some(false));
        ensure!(answer.choice("Side") == Some(0));
        ensure!(answer.choice("Shape") == Some(0));
        ensure!(answer.choice("List") == Some(1));
        ensure!(answer.selected("Many") == Some(&[0, 2][..]));
        ensure!(answer.choice("Room") == Some(0));
        ensure!(answer.selected("Export") == Some(&[1][..]));
        ensure!(answer.choice("Place") == Some(2));
        ensure!(answer.selected("Layers") == Some(&[1][..]));
        ensure!(answer.get("Name") == Some(&Value::Text("Wall".into())));
        ensure!(answer.get("Many").is_none());
        ensure!(answer.get("No such field").is_none());
        Ok(())
    });
    t.test("dialog: typed and clicked values come back", || {
        let dialog = full(
            "2 of 8",
            "Name: abc. Height: 2.5. Tick Unlock (Extra becomes editable), type x in Extra. \
             Side: Right. Shape: B. Tables tab: click the Size header to sort, pick Alpha. \
             Trees tab: pick Office, also tick Slabs. Then OK.",
        )
        .on_change(|form| {
            let unlocked = form.checked("Unlock") == Some(true);
            form.set_enabled("Extra", unlocked)
        });
        let answer = answered(dialog)?;
        ensure!(answer.text("Name") == Some("abc"), "{answer:?}");
        ensure!(
            answer
                .number("Height")
                .is_some_and(|h| (h - 2.5).abs() < 1e-9),
            "{answer:?}"
        );
        ensure!(answer.checked("Unlock") == Some(true));
        ensure!(answer.text("Extra") == Some("x"), "{answer:?}");
        ensure!(answer.choice("Side") == Some(1));
        ensure!(answer.choice("Shape") == Some(1));
        ensure!(answer.choice("Room") == Some(1), "{answer:?}");
        ensure!(answer.choice("Place") == Some(3), "{answer:?}");
        ensure!(answer.selected("Layers") == Some(&[1, 2][..]), "{answer:?}");
        Ok(())
    });
    t.test("dialog: a custom button is reported", || {
        let answer = answered(
            Dialog::new("3 of 8")
                .note("Press Other.")
                .buttons(&["Apply", "Other", "Close"]),
        )?;
        ensure!(answer.button() == "Other", "got {}", answer.button());
        Ok(())
    });
    t.test("dialog: cancelling gives None", || {
        let answer = Dialog::new("4 of 8").note("Press Escape.").show()?;
        ensure!(answer.is_none());
        Ok(())
    });
    t.test(
        "dialog: Enter clicks the first button, the last one cancels",
        || {
            let buttons = ["First", "Second", "Last"];
            let answer = answered(Dialog::new("5 of 8").note("Press Enter.").buttons(&buttons))?;
            ensure!(answer.button() == "First", "got {}", answer.button());
            let answer = Dialog::new("6 of 8")
                .note("Press Last.")
                .buttons(&buttons)
                .show()?;
            ensure!(answer.is_none(), "{answer:?}");
            let answer = answered(
                Dialog::new("6 of 8, again")
                    .note("Press Only.")
                    .buttons(&["Only"]),
            )?;
            ensure!(answer.button() == "Only");
            Ok(())
        },
    );
    t.test(
        "dialog: values set while open reach the controls",
        set_while_open,
    );
    t.test("dialog: an error after a change closes the dialog", || {
        let shown = Dialog::new("8 of 8")
            .note("Tick the box: the dialog must close by itself.")
            .checkbox("Close", false)
            .on_change(|form| match form.changed() {
                Some(_) => Err(Error::Other("expected".into())),
                None => Ok(()),
            })
            .show();
        ensure!(shown == Err(Error::Other("expected".into())), "{shown:?}");
        Ok(())
    });
    t.finish()
}

/// The answer is read from the controls, so it shows what the callback's values did to them.
fn set_while_open() -> Result<()> {
    let changed = Rc::new(Cell::new(false));
    let seen = changed.clone();
    let dialog = full(
        "7 of 8",
        "Tick Unlock only. All tabs must then show new values and Extra be greyed out. On the \
         Tables tab click the Format header twice. Then OK.",
    )
    .multi_table("Sorted", &["Letter"], &[&["a"], &["c"], &["b"]], &[1])
    .sortable()
    .on_change(move |form| {
        if form.changed() != Some("Unlock") || seen.replace(true) {
            return Ok(());
        }
        form.set_text("Name", "set")?;
        form.set_number("Height", 7.5)?;
        form.set_choice("Side", 1)?;
        form.set_choice("Shape", 1)?;
        form.set_choice("List", 0)?;
        form.set_selected("Many", &[1])?;
        form.set_choice("Room", 2)?;
        form.set_selected("Export", &[0])?;
        form.set_choice("Place", 3)?;
        form.set_selected("Layers", &[0, 2])?;
        form.set_enabled("Extra", false)
    });
    let answer = answered(dialog)?;
    ensure!(changed.get(), "changed() never named Unlock");
    ensure!(answer.text("Name") == Some("set"), "{answer:?}");
    ensure!(answer.number("Height") == Some(7.5), "{answer:?}");
    ensure!(answer.checked("Unlock") == Some(true));
    for (label, index) in [
        ("Side", 1),
        ("Shape", 1),
        ("List", 0),
        ("Room", 2),
        ("Place", 3),
    ] {
        ensure!(answer.choice(label) == Some(index), "{label}: {answer:?}");
    }
    ensure!(answer.selected("Many") == Some(&[1][..]), "{answer:?}");
    ensure!(answer.selected("Export") == Some(&[0][..]), "{answer:?}");
    ensure!(answer.selected("Layers") == Some(&[0, 2][..]), "{answer:?}");
    ensure!(
        answer.selected("Sorted") == Some(&[1][..]),
        "sorting moved it: {answer:?}"
    );
    Ok(())
}

/// The "palettes" menu item.
pub fn palette() -> Result<()> {
    // Shown first with other functions, which the second show has to replace.
    let stale = || {
        STALE.set(STALE.get() + 1);
        Ok(())
    };
    Palette::new(PALETTE)
        .button("Count a click", stale)
        .button("Dock or undock", stale)
        .button("Return an error", stale)
        .button("Panic", stale)
        .button("Close", stale)
        .resizable()
        .show()?;
    PALETTE_SHOWN.set(true);
    Palette::new(PALETTE)
        .button("Count a click", || {
            CLICKS.set(CLICKS.get() + 1);
            report!("palette click {}", CLICKS.get())
        })
        .button("Dock or undock", || {
            let docked = dialogs::palette_is_docked(PALETTE)?;
            dialogs::set_palette_docked(PALETTE, !docked)
        })
        .button("Return an error", || {
            Err(Error::Other(
                "expected: an error from a palette button".into(),
            ))
        })
        .button("Panic", || {
            panic!("expected: a panic from a palette button")
        })
        .button("Close", || dialogs::hide_palette(PALETTE))
        .resizable()
        .show()?;
    Palette::new(FLOATING)
        .button("Close", || dialogs::hide_palette(FLOATING))
        .dockable(false)
        .show()?;
    alert!(
        "Palettes",
        "Two palettes are open. \"{PALETTE}\" can be docked and resized (buttons follow the \
         width); its error and panic buttons must show \"Add-on error\". \"{FLOATING}\" must \
         not dock."
    )
}

/// The "pet palette" menu item. The floor plan has to be in front.
pub fn pet_palette() -> Result<()> {
    PET_ITEM.set(None);
    PetPalette::new()
        .item("wall")
        .item("square")
        .item("note")
        .item("floor")
        .columns(2)
        .show(|index| {
            PET_ITEM.set(Some(index));
            alert!(
                "Pet palette",
                "Item {index} picked. In two columns: wall 0, square 1, note 2, floor 3."
            )
        })
}

/// The "message boxes" menu item.
pub fn alerts() -> Result<()> {
    let mut t = super::tester();
    t.test("alert: shows and returns", || {
        alert!("Selftest", "An alert with a number: {}. Press OK.", 42)
    });
    t.test("confirm: Yes is true", || {
        ensure!(confirm!("Selftest", "Press Yes.")?);
        Ok(())
    });
    t.test("confirm: No is false", || {
        ensure!(!confirm!("Selftest", "Press No.")?);
        Ok(())
    });
    t.test("choose: the index of the button", || {
        for wanted in 0..3 {
            let buttons = ["First", "Second", "Third"];
            let text = format!("Press {}.", buttons[wanted]);
            let got = archicad::choose("Selftest", &text, &buttons)?;
            ensure!(got == wanted, "got {got}, wanted {wanted}");
        }
        ensure!(archicad::choose("Selftest", "Press the only button.", &["Only"])? == 0);
        Ok(())
    });
    t.finish()
}

//! A modal dialog that asks for the values of a wall, one with tabs, a table and a tree,
//! and a palette that stays open and can be docked.
use archicad::dialogs::{self, Dialog, Palette, PetPalette};
use archicad::{Result, alert, create, report, undoable};

archicad::menu_addon! {
    "dialog" => ask_and_create,
    "tabs" => tabbed,
    "palette" => show_palette,
    "pet" => pet_palette,
}

const PALETTE: &str = "Wall tools";

fn ask_and_create() -> Result<()> {
    let Some(answer) = Dialog::new("Create walls")
        .note("The first wall starts at the origin and runs along X.")
        .text("Undo name", "Create walls")
        .radio("Shape", &["One wall", "Square room"], 0)
        .number("Length (m)", 5.0)
        .number("Height (m)", 3.0)
        .list(
            "Thickness",
            &["Thin (0.1 m)", "Medium (0.2 m)", "Thick (0.3 m)"],
            1,
        )
        .multi_list(
            "Afterwards",
            &["Show a message", "Count the selection"],
            &[0],
        )
        .checkbox("Custom name", false)
        .buttons(&["Create", "Cancel"])
        .on_change(|form| {
            // The undo name can be typed only if "Custom name" is checked.
            let custom = form.checked("Custom name") == Some(true);
            form.set_enabled("Undo name", custom)?;
            if form.changed() == Some("Shape") {
                let square = form.choice("Shape") == Some(1);
                form.set_text(
                    "Undo name",
                    if square {
                        "Create a room"
                    } else {
                        "Create walls"
                    },
                )?;
            }
            Ok(())
        })
        .show()?
    else {
        return Ok(());
    };

    let length = answer.number("Length (m)").unwrap_or(5.0);
    let height = answer.number("Height (m)").unwrap_or(3.0);
    let thickness = match answer.choice("Thickness") {
        Some(0) => 0.1,
        Some(2) => 0.3,
        _ => 0.2,
    };
    let corners = [(0.0, 0.0), (length, 0.0), (length, length), (0.0, length)];
    let walls = if answer.choice("Shape") == Some(1) {
        4
    } else {
        1
    };
    let name = answer.text("Undo name").unwrap_or("Create walls");
    undoable(name, || {
        for i in 0..walls {
            create!(Wall {
                from: corners[i],
                to: corners[(i + 1) % 4],
                height: height,
                thickness: thickness,
            })?;
        }
        Ok(())
    })?;

    let afterwards = answer.selected("Afterwards").unwrap_or_default();
    if afterwards.contains(&0) {
        alert!("Done", "{walls} wall(s) of {length} m created.")?;
    }
    if afterwards.contains(&1) {
        let selected = archicad::selection()?.len();
        alert!("Selection", "{selected} element(s) selected.")?;
    }
    Ok(())
}

fn tabbed() -> Result<()> {
    let items = [
        (0, "Building"),
        (1, "Ground floor"),
        (2, "Kitchen"),
        (2, "Office"),
        (1, "First floor"),
        (0, "Site"),
    ];
    let Some(answer) = Dialog::new("Rooms")
        .note("The field above the tabs is always visible.")
        .text("Project", "House")
        .tab("Table")
        .table(
            "Room",
            &["Name", "Area", "Floor"],
            &[
                &["Kitchen", "14", "Ground"],
                &["Office", "9", "Ground"],
                &["Bedroom", "12", "First"],
            ],
            0,
        )
        .sortable()
        .icons(&["room", "room", "room"])
        .multi_table(
            "Export",
            &["Format", "Extension"],
            &[&["Text", "txt"], &["Table", "csv"]],
            &[1],
        )
        .tab("Tree")
        .tree("Place", &items, Some(2))
        .icons(&["", "floor", "room", "room", "floor", ""])
        .tab("Checkboxes")
        .check_tree(
            "Layers",
            &[
                (0, "Structure"),
                (1, "Walls"),
                (1, "Slabs"),
                (0, "Annotations"),
            ],
            &[1, 2],
        )
        .on_change(|form| {
            // Exporting is offered only once a room, not a floor, is picked.
            let room = matches!(form.choice("Place"), Some(2 | 3));
            form.set_enabled("Export", room)
        })
        .show()?
    else {
        return Ok(());
    };
    let place = answer.choice("Place").map_or("nothing", |i| items[i].1);
    alert!(
        "Rooms",
        "Table row {:?}, tree item {place}, formats {:?}, checked layers {:?}",
        answer.choice("Room"),
        answer.selected("Export").unwrap_or_default(),
        answer.selected("Layers").unwrap_or_default()
    )
}

fn pet_palette() -> Result<()> {
    PetPalette::new()
        .item("wall")
        .item("square")
        .show(|index| report!("pet palette item {index}"))
}

fn show_palette() -> Result<()> {
    let mut clicks = 0;
    Palette::new(PALETTE)
        .button("Count the selection", move || {
            clicks += 1;
            alert!(
                "Selection",
                "{} element(s) selected (asked {clicks} times)",
                archicad::selection()?.len()
            )
        })
        .button("Create a wall...", ask_and_create)
        .button("Dock or undock", || {
            let docked = dialogs::palette_is_docked(PALETTE)?;
            dialogs::set_palette_docked(PALETTE, !docked)
        })
        .button("Close", || dialogs::hide_palette(PALETTE))
        .resizable()
        .show()
}

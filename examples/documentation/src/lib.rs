//! Views, layouts and drawings, publishing, exporting and printing.
use archicad::documentation::{self, IfcElements, ImageFormat, ItemKind, Map, Page, PrintOptions};
use archicad::{Error, Result, alert, report, undoable};

archicad::menu_addon! {
    load => setup,
    "list" => list,
    "sheet" => sheet,
    "export" => export,
    "publish" => publish,
    "print" => print,
}

/// Runs when the add-on is loaded.
fn setup() -> Result<()> {
    // "Element count" in the format list of a publisher set.
    documentation::on_publish("count", |request| {
        let count = archicad::selection()?.len();
        std::fs::write(&request.path, format!("{count} selected\n"))
            .map_err(|e| Error::Other(e.to_string()))
    })
}

fn list() -> Result<()> {
    for item in documentation::items(Map::Views)? {
        let indent = "  ".repeat(item.depth as usize);
        report!("{indent}{} {} ({:?})", item.number, item.name, item.kind)?;
    }
    for layout in documentation::layouts()? {
        let page = layout.page;
        report!(
            "layout {} {}: {} x {} mm",
            layout.number,
            layout.name,
            page.width,
            page.height
        )?;
    }
    for set in documentation::publisher_sets()? {
        report!("publisher set {}", set.name)?;
    }
    alert!("Documentation", "The lists are in the report window.")
}

fn sheet() -> Result<()> {
    let view = documentation::items(Map::Views)?
        .into_iter()
        .find(|item| item.kind == ItemKind::Story)
        .ok_or_else(|| Error::Other("save a floor plan view first".into()))?;
    let page = Page::A3.with_margin(10.0);
    let master = documentation::create_master_layout("Rust A3", &page)?;
    let id = documentation::create_layout(&view.name, master)?;
    let layout = documentation::layout(id)?;
    documentation::on_layout(&layout, || {
        undoable!("Place drawing", {
            documentation::place_drawing(view.id, (0.01, 0.01))?;
        })
    })?;
    alert!("Documentation", "Created layout {}", layout.name)
}

fn export() -> Result<()> {
    let folder = std::env::temp_dir();
    documentation::export_pdf(&folder.join("plan.pdf"), &Page::A3)?;
    documentation::export_image(&folder.join("window.png"), ImageFormat::Png)?;
    documentation::export_ifc(&folder.join("model.ifc"), None, IfcElements::EntireProject)?;
    alert!("Documentation", "Written to {}", folder.display())
}

fn publish() -> Result<()> {
    let sets = documentation::publisher_sets()?;
    let set = sets
        .first()
        .ok_or_else(|| Error::Other("the project has no publisher set".into()))?;
    documentation::publish(set, Some(&std::env::temp_dir()), &[])?;
    alert!("Documentation", "Published {}", set.name)
}

fn print() -> Result<()> {
    documentation::print_with(&PrintOptions::default())
}

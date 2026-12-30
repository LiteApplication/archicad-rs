//! Keeping a model tidy: locking, display order, renovation, issues and layer combinations.
use archicad::organize::{self, Arrange, Renovation};
use archicad::{Guid, Result, alert, report, undoable};

archicad::menu_addon! {
    "overview" => overview,
    "lock" => lock,
    "unlock" => unlock,
    "demolish" => demolish,
    "issue" => open_issue,
    "layers" => save_layers,
}

fn overview() -> Result<()> {
    for library in organize::libraries()? {
        let state = if library.available { "" } else { " (missing)" };
        report!("Library {}{state}: {}", library.name, library.path)?;
    }
    for hotlink in organize::hotlinks()? {
        report!(
            "Hotlink {}: {} instance(s) of {}",
            hotlink.name,
            hotlink.instances,
            hotlink.source
        )?;
    }
    for issue in organize::issues()? {
        let elements = organize::issue_elements(issue.guid)?.len();
        report!("Issue {}: {elements} element(s)", issue.name)?;
    }
    alert!("Overview", "Written to the report window.")
}

fn lock() -> Result<()> {
    let selected = selection()?;
    undoable!("Lock and send to back", {
        organize::arrange(&selected, Arrange::SendToBack)?;
        organize::lock(&selected)?;
    })
}

fn unlock() -> Result<()> {
    let selected = selection()?;
    undoable!("Unlock", { organize::unlock(&selected)? })
}

fn demolish() -> Result<()> {
    let selected = selection()?;
    undoable!("Mark as demolished", {
        organize::set_renovation(&selected, Renovation::Demolished)?
    })
}

fn open_issue() -> Result<()> {
    let selected = selection()?;
    undoable!("Open an issue", {
        let issue = organize::create_issue("To review")?;
        organize::highlight_in_issue(issue, &selected)?;
        organize::add_comment(issue, "Organize Example", "Please check these.")?;
    })
}

fn save_layers() -> Result<()> {
    let saved = organize::save_layer_combination("Rust")?;
    alert!("Layers", "Saved as layer combination \"{}\".", saved.name)
}

fn selection() -> Result<Vec<Guid>> {
    let selected = archicad::selection()?;
    if selected.is_empty() {
        return Err(archicad::Error::Other("Select some elements first.".into()));
    }
    Ok(selected)
}

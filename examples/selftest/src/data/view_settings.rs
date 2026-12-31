//! Renovation filters, model view options and the current layer combination. Everything is
//! put back as it was.

use archicad::{Guid, Result, organize, project, view_settings};

use crate::harness::{Tester, ensure};

/// Saved from the layers as they are, so that putting it into effect changes none.
const COMBINATION: &str = "archicad-rs selftest view";

pub(super) fn run(t: &mut Tester) {
    t.test("view settings: renovation filters", renovation_filters);
    t.test("view settings: model view options", model_view_options);
    t.test("view settings: layer combination", layer_combination);
}

fn renovation_filters() -> Result<()> {
    let filters = view_settings::renovation_filters()?;
    ensure!(
        !filters.is_empty() && filters.iter().all(|f| !f.name.is_empty()),
        "filters: {filters:?}"
    );
    let before = view_settings::renovation_filter()?;
    ensure!(
        view_settings::set_renovation_filter(Guid { bytes: [7; 16] }).is_err(),
        "a filter that does not exist was accepted"
    );
    ensure!(view_settings::renovation_filter()? == before);
    if let Some(other) = filters.iter().find(|f| f.id != before) {
        let switched = view_settings::set_renovation_filter(other.id)
            .and_then(|()| view_settings::renovation_filter());
        view_settings::set_renovation_filter(before)?;
        let switched = switched?;
        ensure!(switched == other.id, "the filter did not change");
        ensure!(view_settings::renovation_filter()? == before);
    }
    Ok(())
}

fn model_view_options() -> Result<()> {
    let combinations = view_settings::model_view_option_combinations()?;
    ensure!(
        !combinations.is_empty() && combinations.iter().all(|c| !c.name.is_empty()),
        "combinations: {combinations:?}"
    );
    let options = view_settings::view_options()?;
    if let Some(current) = &options.combination {
        ensure!(combinations.contains(current), "{current:?} is not listed");
    }
    Ok(())
}

fn states() -> Result<Vec<(i32, bool, bool)>> {
    Ok(project::layers()?
        .iter()
        .map(|l| (l.index, l.hidden, l.locked))
        .collect())
}

fn layer_combination() -> Result<()> {
    let before = view_settings::layer_combination()?;
    let layers = states()?;
    let saved = organize::save_layer_combination(COMBINATION)?;
    view_settings::set_layer_combination(&saved)?;
    let current = view_settings::layer_combination();
    if let Some(before) = &before {
        view_settings::set_layer_combination(before)?;
    }
    ensure!(current?.is_some(), "no combination is in effect");
    ensure!(states()? == layers, "the layers changed");

    let missing = organize::LayerCombination {
        index: -1,
        name: "missing".into(),
    };
    ensure!(
        view_settings::set_layer_combination(&missing).is_err(),
        "a combination that does not exist was accepted"
    );
    Ok(())
}

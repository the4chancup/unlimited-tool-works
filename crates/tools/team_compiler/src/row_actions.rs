//! What the buttons on a grid's row do to its export: Full and Midcup, on the row of an
//! export whose name says neither, rename it with that word after the team's.

use std::path::Path;

use aesthetics_export::{ExportCoverage, with_coverage};
use export_grid::{GridButton, Open, Row};

use crate::paths::rename_entry;

/// The tags a button gives, left to right.
const TAGS: [ExportCoverage; 2] = [ExportCoverage::Full, ExportCoverage::Midcup];

/// The tooltip of a button that changes the exports folder, while it is greyed.
const WAITS: &str = "Available once the check or compile ends";

/// The buttons of an untagged export's row; `file_name` is its folder's or archive's name.
pub(crate) fn tag_buttons(file_name: &str) -> Vec<GridButton> {
    TAGS.iter()
        .map(|&tag| GridButton {
            label: tag.as_str(),
            tooltip: Some(format!(
                "Renames the export: {}",
                with_coverage(file_name, tag)
            )),
            waits: Some(WAITS),
        })
        .collect()
}

/// The tag the button labelled `label` gives; `None` for a button that gives none (the
/// reassign question's Yes and No).
pub(crate) fn tag_of(label: &str) -> Option<ExportCoverage> {
    TAGS.into_iter().find(|tag| tag.as_str() == label)
}

/// The folder or archive the row keyed `row` was read from; `None` when no row has that key.
pub(crate) fn export_path<'a>(rows: &'a [Row], row: &str) -> Option<&'a Path> {
    let row = rows.iter().find(|candidate| candidate.key == row)?;
    match row.label.open.as_ref()? {
        Open::Folder(path) | Open::Select(path) => Some(path),
    }
}

/// Renames the export at `path`, whose folder's or archive's name is `file_name`, to the
/// name with `tag` that its button's tooltip shows. A name already taken is refused.
pub(crate) fn add_tag(path: &Path, file_name: &str, tag: ExportCoverage) -> anyhow::Result<()> {
    rename_entry(path, &with_coverage(file_name, tag))
}

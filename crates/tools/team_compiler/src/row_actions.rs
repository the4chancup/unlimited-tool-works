//! What the buttons on a grid's row do to its export in the exports folder. Full and Midcup,
//! on the row of an export whose name says neither, rename it with that word after the team's.
//! Enable and Disable remove and write a folder's `NO_USE` marker, and Move to unused sets an
//! archive aside, since no marker can be written inside one. Upgrade hands an export in an old
//! layout to the Export upgrader.

use std::fs;
use std::path::Path;

use aesthetics_export::{ExportCoverage, tagged_name};
use anyhow::Context;
use export_grid::{GridButton, Open, Row};
use studio_core::Message;

use crate::paths::rename_entry;
use crate::reader::{NO_USE, UNUSED_FOLDER, is_marker};

/// The tooltip of a button that changes the exports folder, while it is greyed.
pub(crate) const WAITS: &str = "Available once the check or compile ends";

/// The folder beside the app whose exports the Export upgrader's window lists.
const OLD_EXPORTS_FOLDER: &str = "old_exports";

/// What a row's button that changes the exports folder does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowAction {
    /// Renames an untagged export with this tag in its name.
    Tag(ExportCoverage),
    /// Removes a disabled folder's `NO_USE` markers.
    Enable,
    /// Writes a folder's `NO_USE` marker.
    Disable,
    /// Moves an archive into the exports folder's `unused` folder.
    MoveToUnused,
    /// Moves an export into the `old_exports` folder beside the app, which the Export upgrader
    /// reads.
    Upgrade,
}

impl RowAction {
    const ALL: [RowAction; 6] = [
        RowAction::Tag(ExportCoverage::Full),
        RowAction::Tag(ExportCoverage::Midcup),
        RowAction::Enable,
        RowAction::Disable,
        RowAction::MoveToUnused,
        RowAction::Upgrade,
    ];

    /// The action of the button labelled `label`; `None` for a button that is none of them
    /// (the reassign question's Yes and No).
    pub(crate) fn of_label(label: &str) -> Option<RowAction> {
        RowAction::ALL
            .into_iter()
            .find(|action| action.label() == label)
    }

    /// Its button's label.
    fn label(self) -> &'static str {
        match self {
            RowAction::Tag(tag) => tag.as_str(),
            RowAction::Enable => "Enable",
            RowAction::Disable => "Disable",
            RowAction::MoveToUnused => "Move to unused",
            RowAction::Upgrade => "Upgrade",
        }
    }

    /// Its button on the row of the export whose folder's or archive's name is `file_name`.
    pub(crate) fn button(self, file_name: &str) -> GridButton {
        let tooltip = match self {
            RowAction::Tag(tag) => {
                format!("Renames the export: {}", tagged_name(file_name, tag))
            }
            RowAction::Enable => "Removes the export's NO_USE marker".to_owned(),
            RowAction::Disable => {
                "Writes the export's NO_USE marker, so the other one compiles".to_owned()
            }
            RowAction::MoveToUnused => "Moves the archive into the exports folder's unused \
                                        folder: no NO_USE marker can be written inside an archive"
                .to_owned(),
            RowAction::Upgrade => {
                "Moves the export to the old_exports folder and opens the Export upgrader"
                    .to_owned()
            }
        };
        GridButton {
            label: self.label(),
            tooltip: Some(tooltip),
            waits: Some(WAITS),
        }
    }

    /// Does it to the export at `path`, whose folder's or archive's name is `file_name`;
    /// `exe_dir` is the app's folder. A tag gives the name its button's tooltip shows. A name
    /// already taken is refused, for a move as for a tag.
    pub(crate) fn run(self, path: &Path, file_name: &str, exe_dir: &Path) -> anyhow::Result<()> {
        match self {
            RowAction::Tag(tag) => {
                rename_entry(path, &path.with_file_name(tagged_name(file_name, tag)))
            }
            RowAction::Enable => enable(path),
            RowAction::Disable => disable(path),
            RowAction::MoveToUnused => {
                move_into(&path.with_file_name(UNUSED_FOLDER), path, file_name)
            }
            RowAction::Upgrade => move_into(&exe_dir.join(OLD_EXPORTS_FOLDER), path, file_name),
        }
    }
}

/// The buttons of an untagged export's row, left to right; `file_name` is its folder's or
/// archive's name.
pub(crate) fn tag_buttons(file_name: &str) -> Vec<GridButton> {
    [ExportCoverage::Full, ExportCoverage::Midcup]
        .map(|tag| RowAction::Tag(tag).button(file_name))
        .to_vec()
}

/// The buttons in the last column of the row of the export with the findings `messages`,
/// whose folder's or archive's name is `file_name`. A disabled folder has Enable, and a
/// disabled archive nothing. An export refused beside another one, of its team or of the
/// referees, has Disable when it is a folder and Move to unused when it is an `archive`. A
/// referee export whose player folders are in an old layout has Upgrade.
pub(crate) fn action_buttons(
    messages: &[Message],
    archive: bool,
    file_name: &str,
) -> Vec<GridButton> {
    let action = messages
        .iter()
        .find_map(|message| match (message.code.code.as_ref(), archive) {
            ("export_disabled", false) => Some(RowAction::Enable),
            ("duplicate_aesthetics_export" | "multiple_ref_exports", false) => {
                Some(RowAction::Disable)
            }
            ("duplicate_aesthetics_export" | "multiple_ref_exports", true) => {
                Some(RowAction::MoveToUnused)
            }
            ("player_layout_proto", _) => Some(RowAction::Upgrade),
            _ => None,
        });
    action
        .into_iter()
        .map(|action| action.button(file_name))
        .collect()
}

/// The folder or archive the row keyed `row` was read from; `None` when no row has that key.
pub(crate) fn export_path<'a>(rows: &'a [Row], row: &str) -> Option<&'a Path> {
    let row = rows.iter().find(|candidate| candidate.key == row)?;
    match row.label.open.as_ref()? {
        Open::Folder(path) | Open::Select(path) => Some(path),
    }
}

/// Removes every marker file at the root of the export `folder`: `NO_USE` and `NO_USE.txt`
/// may both be there, and either one alone keeps the export disabled.
fn enable(folder: &Path) -> anyhow::Result<()> {
    let cannot_read = || format!("cannot read {}", folder.display());
    for entry in fs::read_dir(folder).with_context(cannot_read)? {
        let entry = entry.with_context(cannot_read)?;
        let path = entry.path();
        if is_marker(&entry.file_name().to_string_lossy()) && !path.is_dir() {
            fs::remove_file(&path).with_context(|| format!("cannot remove {}", path.display()))?;
        }
    }
    Ok(())
}

/// Writes an empty `NO_USE` at the root of the export `folder`. Opened to append, not
/// written over: one the member added since the check keeps what it holds.
fn disable(folder: &Path) -> anyhow::Result<()> {
    let marker = folder.join(NO_USE);
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&marker)
        .with_context(|| format!("cannot write {}", marker.display()))?;
    Ok(())
}

/// Moves the export at `path`, named `file_name`, into `folder`, created when missing.
fn move_into(folder: &Path, path: &Path, file_name: &str) -> anyhow::Result<()> {
    if !folder.is_dir() {
        fs::create_dir(folder).with_context(|| format!("cannot create {}", folder.display()))?;
    }
    rename_entry(path, &folder.join(file_name))
}

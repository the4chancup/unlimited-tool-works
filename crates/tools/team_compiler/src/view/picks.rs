//! The compile column, the checkboxes that pick which exports the next compiles take (the
//! draft's `S.column` and `S.unticked`): kept for the session alone, and written nowhere.

use std::collections::BTreeSet;
use std::path::PathBuf;

use export_grid::Row;

use crate::row_actions::export_path;
use crate::view::toolbar::skipped;

/// Whether the column shows, and which rows are unticked in it.
#[derive(Default)]
pub(crate) struct Picks {
    shown: bool,
    /// The unticked rows' keys. One stays while its row is gone or has no box, and counts for
    /// nothing meanwhile.
    unticked: BTreeSet<String>,
    /// Bumped on each change of the two above: for the shown rows' rebuild.
    version: u64,
}

impl Picks {
    /// Whether the column shows.
    pub(crate) fn shown(&self) -> bool {
        self.shown
    }

    /// How many times the column or a tick has changed.
    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    /// The keys of the unticked rows, those of rows that are gone or have no box now included.
    pub(super) fn unticked(&self) -> &BTreeSet<String> {
        &self.unticked
    }

    /// Shows the column, or hides it, which ticks every row again.
    pub(crate) fn toggle_column(&mut self) {
        self.shown = !self.shown;
        self.unticked.clear();
        self.version += 1;
    }

    /// A click on the box of the row keyed `row`: unticks it, or ticks it again.
    pub(crate) fn toggle(&mut self, row: String) {
        if !self.unticked.remove(&row) {
            self.unticked.insert(row);
        }
        self.version += 1;
    }

    /// Shows the picks on `rows` while the column shows: a box on each row but those a compile
    /// skips whole ([`skipped`]), and an unticked row off.
    pub(crate) fn show_on(&self, rows: &mut [Row]) {
        if !self.shown {
            return;
        }
        for row in rows {
            // Read before the row is made off, which `skipped` answers true for.
            if !skipped(row) {
                let ticked = !self.unticked.contains(&row.key);
                row.tick = Some(ticked);
                row.off = !ticked;
            }
        }
    }
}

/// The exports a compile is given while the grid shows `rows`: none while no box is unticked,
/// which compiles the whole exports folder, else those of every row but the unticked ones. The
/// rows with no box are among them, so the run still reports why it skips their exports.
pub(crate) fn picked_exports(rows: &[Row]) -> Vec<PathBuf> {
    let unticked = |row: &Row| row.tick == Some(false);
    if !rows.iter().any(unticked) {
        return Vec::new();
    }
    rows.iter()
        .filter(|row| !unticked(row))
        .map(|row| {
            export_path(rows, &row.key)
                .expect("the check gives every row's label its export to open")
                .to_owned()
        })
        .collect()
}

//! The grid's row order: the Sort control's pick, applied when the rows are
//! rebuilt. Each order is a stable sort on one key a row, so rows equal under it
//! keep the folder's order.

use std::cmp::Reverse;

use export_grid::{Row, SizeKind, Unit, cell_places};
use studio_core::Severity;

use crate::view::toolbar::worst;

/// The rows' order the legend's Sort control picks, kept for the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Sort {
    /// The folder's order, as the check listed the exports.
    #[default]
    FolderOrder,
    /// A row whose worst finding is an Error or a Fatal first, then a Warning,
    /// then the rest.
    ErrorsFirst,
    /// The export with the largest size first, in the unit the Sizes colouring
    /// measures.
    LargestExport,
    /// The export with the heaviest player first, in the same unit.
    LargestPlayer,
}

impl Sort {
    /// Every order, in the order the combo lists them.
    pub(crate) const ALL: [Sort; 4] = [
        Sort::FolderOrder,
        Sort::ErrorsFirst,
        Sort::LargestExport,
        Sort::LargestPlayer,
    ];

    /// The name the combo shows for it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Sort::FolderOrder => "Folder order",
            Sort::ErrorsFirst => "Errors first",
            Sort::LargestExport => "Largest export",
            Sort::LargestPlayer => "Largest player",
        }
    }
}

/// Sorts `rows` into `sort`'s order, a stable sort on one key a row: rows equal
/// under it keep the order they came in, the folder's. `FolderOrder` leaves them.
/// `LargestExport` compares each row's export size in `unit`, `LargestPlayer` its
/// largest player's.
pub(crate) fn order(rows: &mut [Row], sort: Sort, unit: Unit) {
    match sort {
        Sort::FolderOrder => {}
        Sort::ErrorsFirst => rows.sort_by_key(|row| error_tier(worst(row))),
        Sort::LargestExport => rows.sort_by_key(|row| Reverse(export_size(row, unit))),
        Sort::LargestPlayer => rows.sort_by_key(|row| Reverse(player_size(row, unit))),
    }
}

/// `row`'s tier under Errors first: an Error or a Fatal, then a Warning, then
/// the rest, a row with no finding or only an Info among the rest.
fn error_tier(severity: Option<Severity>) -> u8 {
    match severity {
        Some(Severity::Error | Severity::Fatal) => 0,
        Some(Severity::Warning) => 1,
        Some(Severity::Info) | None => 2,
    }
}

/// `row`'s export size in `unit`, `None` for a row never measured in it.
pub(super) fn export_size(row: &Row, unit: Unit) -> Option<u64> {
    row.label.size.and_then(|size| size.bytes(unit))
}

/// `row`'s largest player size in `unit`, `None` for a row with no measured player.
fn player_size(row: &Row, unit: Unit) -> Option<u64> {
    cell_places(row)
        .filter_map(|(_, cell)| cell.size)
        .filter(|size| size.kind == SizeKind::Player)
        .filter_map(|size| size.bytes(unit))
        .max()
}

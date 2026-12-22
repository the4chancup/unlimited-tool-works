//! What Ctrl+C and Ctrl+V do on the Squad screen (the draft's `squadCopy`
//! and `squadPaste`): Ctrl+C copies the active cell's value as plain text,
//! which a spreadsheet takes too, and Ctrl+V writes the clipboard's text
//! into every selected cell that takes it, as the same text typed and
//! entered.

use pes_savefile::model::names::display_name;
use studio_core::{Notice, NoticeKind};

use crate::view::{SaveView, multi_aatf};

use super::block::{cells_for, selected_cells};
use super::columns::{self, Cell, Column, RowRead};
use super::grid::rows_and_columns;
use super::{Cells, Typing, write_typed};

/// Both entries' tooltip while no cell is selected.
const NO_CELL_TIP: &str = "No cell is selected";

/// Copy's tooltip where the active cell has no text to copy.
const EMPTY_CELL_TIP: &str = "The active cell is empty";

/// What the two keys act on.
struct Target {
    /// The selected cells: a paste's.
    cells: Cells,
    /// The active cell's copy, `None` where it copies nothing
    /// ([`cell_copy`]).
    copy: Option<CellCopy>,
}

/// A cell's copy.
struct CellCopy {
    /// The words naming it: `X's Finishing`.
    named: String,
    /// The cell's text, all that the clipboard gets.
    text: String,
}

/// The target now, `None` while the selection is cleared. The keys are read
/// before the table's draw, which brings the active cell back inside the
/// table: a row or a column the table has lost since the last draw is no
/// target either.
fn target(view: &SaveView) -> Option<Target> {
    let cell = &view.squad_cell;
    if cell.none {
        return None;
    }
    let file = view.session.as_ref()?.file();
    let team = file.team(cell.team?)?;
    let shown = columns::Shown {
        rules: view.rules.as_ref(),
        groups: view.squad_groups.as_slice(),
        cards: view.squad_cards,
    };
    let (rows, columns) = rows_and_columns(file, team, &shown, view.squad_sort.as_ref());
    let active_row = rows.iter().position(|row| row.slot == cell.slot)?;
    let column = columns::at(&columns, cell.column)?;
    let selected = selected_cells(&rows, cell, active_row, &columns);
    Some(Target {
        cells: cells_for(team.id, &rows, &columns, &selected),
        copy: cell_copy(&column, &rows[active_row]),
    })
}

/// The copy of `row`'s cell under `column`: the text the cell shows, `1` or
/// `0` for a card's box and the captain's radio. `None` on an empty Cards
/// held place, and on a row whose player the save lacks.
fn cell_copy(column: &Column, row: &RowRead) -> Option<CellCopy> {
    let player = row.player?;
    let text = match column.cell(row) {
        Cell::Text(text) => text,
        Cell::Rating(stored) => columns::rating_letter(stored),
        Cell::Radio(on) | Cell::Check(on) => if on { "1" } else { "0" }.to_owned(),
        Cell::Held { card, .. } => card?,
    };
    Some(CellCopy {
        named: format!("{}'s {}", display_name(&player.name), column.name),
        text,
    })
}

/// Ctrl+C: the active cell's text on the system clipboard, with the
/// success notice naming the cell.
pub(in crate::view) fn copy(ctx: &egui::Context, view: &mut SaveView) {
    let Some(CellCopy { named, text }) = target(view).and_then(|target| target.copy) else {
        return;
    };
    ctx.copy_text(text);
    view.notice = Some(Notice {
        text: format!("{named} copied."),
        kind: NoticeKind::Success,
        action: None,
    });
}

/// Whether Ctrl+C copies something now.
pub(in crate::view) fn can_copy(view: &SaveView) -> bool {
    target(view).is_some_and(|target| target.copy.is_some())
}

/// Whether Ctrl+V has cells to write into.
pub(in crate::view) fn has_target(view: &SaveView) -> bool {
    target(view).is_some()
}

/// The Edit menu's Copy and Paste tooltips; `None` with no save open.
pub(in crate::view) fn tooltips(view: &SaveView) -> Option<(String, String)> {
    view.session.as_ref()?;
    let Some(target) = target(view) else {
        return Some((NO_CELL_TIP.to_owned(), NO_CELL_TIP.to_owned()));
    };
    let copy = match target.copy {
        Some(copy) => format!("Copies {}", copy.named),
        None => EMPTY_CELL_TIP.to_owned(),
    };
    let cells = match target.cells.cells.len() {
        1 => "cell",
        _ => "cells",
    };
    Some((copy, format!("Pastes into the selected {cells}")))
}

/// Ctrl+V with `text` the system clipboard's: written into every selected
/// cell that takes it, as one undo step, with the success notice counting
/// those cells. The count includes the cells that held the value already:
/// a paste that changed nothing would otherwise look like a key that did
/// not work. A text no selected cell takes changes nothing and says
/// nothing.
pub(in crate::view) fn paste(view: &mut SaveView, text: &str) {
    let Some(Target { cells, .. }) = target(view) else {
        return;
    };
    let Some(session) = view.session.as_mut() else {
        return;
    };
    // The write trims the text for itself: trimmed here for the notice.
    let typing = Typing {
        text: text.trim().to_owned(),
        cells,
    };
    let taken = write_typed(session, &typing);
    if taken == 0 {
        return;
    }
    view.notice = Some(Notice {
        text: format!(
            "{} pasted into {}.",
            typing.text,
            multi_aatf::counted(taken, "cell")
        ),
        kind: NoticeKind::Success,
        action: None,
    });
}

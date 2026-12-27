//! The Squad table's selection before a draw: the active cell and its block
//! put where the rows now stand, then this frame's keys.

use std::collections::HashSet;

use pes_version::PesVersion;

use crate::view::Selection;

use super::block::{
    cells_for, covered_slots, group_rows, move_active, move_step, selected_cells, take_keyboard,
};
use super::columns::{self, RowRead};
use super::grid::{PICK_LIST, SelectionState, TYPING_FIELD, TableDraw, TableModel, flip, has_list};
use super::{Edit, Typing};

/// What `settle_cell` found.
pub(super) struct Settled {
    /// The active cell's row in the table's order.
    active_row: usize,
    /// The cell went to the selected player's row, for a selection made
    /// outside the table.
    pub(super) followed: bool,
    /// The table must scroll to show the cell.
    reveal: bool,
}

/// Puts the active cell and its block where this draw's `rows` and `cols`
/// have them, before anything reads them: back inside a smaller table, on
/// the player selected outside it, and the block ended when it would cover
/// other players.
pub(super) fn settle_cell(
    team_id: u32,
    rows: &[RowRead],
    cols: &[columns::Column],
    selection: &mut SelectionState,
) -> Settled {
    // A cell left past a smaller table (another team, a ruleset with
    // fewer columns) comes back inside it before anything reads it, and
    // the block with it: the active cell alone stays selected.
    let mut alone = selection.cell.column > cols.len() || selection.cell.anchor.column > cols.len();
    selection.cell.column = selection.cell.column.min(cols.len());
    selection.cell.anchor.column = selection.cell.anchor.column.min(cols.len());
    // The active cell's row is the selected player's, and one selected
    // outside the table (a Live AATF row's click, an undo or a redo that
    // moves him) takes the cell to his row.
    let held = match *selection.selected {
        Some(Selection::Player(team, slot)) if team == team_id => {
            rows.iter().any(|row| row.slot == slot).then_some(slot)
        }
        _ => None,
    };
    let on_row = held == Some(selection.cell.slot);
    // An undo's or redo's roster trade already moved the cell's slots
    // through `following_selection`: the cells stay as the trade left
    // them, each in its column — `follow`'s rebuild is for a selection
    // made outside the table.
    let traded = std::mem::take(&mut selection.cell.traded);
    // `follow` is set when the next draw must put the cell on the
    // selected player — Squad entered, a selection made outside the
    // table, or the selected player moved — so an undo that moves only
    // a cell selected apart scrolls nothing. It is taken even when the
    // trade keeps the cells: left set, the next draw would rebuild the
    // cells apart as a fresh follow.
    let follow = std::mem::take(&mut selection.cell.follow);
    let followed = !traded && (follow || !on_row);
    if followed {
        alone = true;
        selection.cell.none = false;
        selection.cell.slot = held.unwrap_or(selection.cell.slot);
        // The players selected together come to the table as their cells
        // in the active cell's column, every other one selected apart;
        // without a group on, the cells apart end.
        selection.cell.apart = if crate::view::group_on(*selection.selected, selection.group) {
            selection
                .group
                .iter()
                .filter(|&&(team, _)| team == team_id)
                .skip(1)
                .map(|&(_, slot)| super::Apart {
                    slot,
                    key: columns::key_at(cols, selection.cell.column)
                        .expect("the active cell's column was clamped or drawn")
                        .to_owned(),
                })
                .collect()
        } else {
            Vec::new()
        };
    }
    // The active cell's row in the table's order, its slot found again
    // each draw: a sort moves the rows under it, not it. A slot the
    // shown team does not hold reads as the table's first row's.
    let active_row = rows.iter().position(|row| row.slot == selection.cell.slot);
    let active_row = match active_row {
        Some(row) => {
            selection.cell.slot = rows[row].slot;
            row
        }
        None => {
            alone = true;
            if let Some(row) = rows.first() {
                selection.cell.slot = row.slot;
            }
            0
        }
    };
    // An edit or an undo can move the rows of a sorted table, or take one out
    // of it. A block that would now cover other players ends with the active
    // cell alone, or the next edit would reach players nobody selected.
    let covers_others = covered_slots(rows, selection.cell, active_row) != selection.cell.covered;
    if alone || covers_others {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
    }
    Settled {
        active_row,
        followed,
        reveal: (followed || follow) && !rows.is_empty(),
    }
}

/// The frame's selection, taken once before the cells and the frozen band
/// draw: a press during the draw shows from the next frame. While the
/// selection is cleared it holds nothing but `active_row`.
pub(super) struct Picked {
    /// The selected `(row, column)` cells, Pos being column 0.
    pub(super) cells: HashSet<(usize, usize)>,
    /// The rows of the players selected together, when a group is on.
    pub(super) rows: Option<Vec<usize>>,
    /// The active cell.
    pub(super) active: Option<(usize, usize)>,
    /// The row the active cell is on, or comes back to.
    pub(super) active_row: usize,
}

/// What `take_keys` read.
pub(super) struct Keys {
    /// The edits the keys make.
    pub(super) edits: Vec<Edit>,
    /// The table must scroll to show the active cell.
    pub(super) reveal: bool,
    /// The selection as the keys left it.
    pub(super) picked: Picked,
}

/// This frame's keys: the ones that open the active cell's list, end the
/// typing, move the cell and flip its box, then the letter or digit that
/// begins a typing.
pub(super) fn take_keys(
    ui: &egui::Ui,
    draw: &TableDraw,
    version: PesVersion,
    table: &TableModel,
    settled: &Settled,
    selection: &mut SelectionState,
) -> Keys {
    let (rows, cols) = (table.rows, table.columns);
    let table_id = take_keyboard(ui, draw.table, draw.keys_free && !rows.is_empty());
    let field = egui::Id::unique(TYPING_FIELD);
    // Enter with cells apart writes the typing and keeps them: the
    // active cell does not move while any is selected.
    let enter_kept =
        !selection.cell.apart.is_empty() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let listed = !selection.cell.none
        && ui.input(|input| input.key_pressed(egui::Key::Enter))
        && ui.memory(|memory| memory.focused()) == Some(table_id)
        && has_list(version, cols, selection.cell.column)
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    if listed {
        egui::Popup::open_id(ui.ctx(), egui::Id::unique(PICK_LIST));
    }
    let mut reveal = listed || settled.reveal;
    // Escape first: egui has already taken the keyboard from the field.
    if selection.typing.is_some()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        *selection.typing = None;
    }
    let holder = if selection.typing.is_some() {
        field
    } else {
        table_id
    };
    // While the selection is cleared, Enter does nothing, with Shift or
    // without, and `move_step` would read it as a move: take it first.
    // `NONE` matches both, since egui ignores a Shift not asked for.
    if selection.cell.none
        && ui.memory(|memory| memory.focused()) == Some(table_id)
        && !ui.input(|input| input.modifiers.alt)
    {
        ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }
    let step = move_step(ui, holder);
    // A move key, a press anywhere and the field losing the keyboard end
    // the typing.
    let ended = if step.is_some()
        || enter_kept
        || ui.input(|input| input.pointer.any_pressed())
        || ui.memory(|memory| memory.focused()) != Some(field)
    {
        selection.typing.take()
    } else {
        None
    };
    let mut edits: Vec<Edit> = ended.map(Edit::Typed).into_iter().collect();
    let step = if enter_kept { None } else { step };
    let mut moved = false;
    if let Some(step) = step {
        if selection.cell.none {
            // A move key brings the active cell back where it was;
            // the cell itself does not move and nothing scrolls.
            selection.cell.none = false;
        } else {
            moved = move_active(table, settled.active_row, step, selection);
        }
    }
    // The wheel can take the text being typed out of view: the next letter
    // brings it back.
    let typed =
        selection.typing.is_some() && ui.input(|input| input.events.iter().any(changes_typed_text));
    reveal |= moved || typed;
    // A key may have moved the active cell: its row is found again.
    let active_row = if moved {
        rows.iter()
            .position(|row| row.slot == selection.cell.slot)
            .unwrap_or(settled.active_row)
    } else {
        settled.active_row
    };
    let none = selection.cell.none;
    let picked_cells = if none {
        Vec::new()
    } else {
        selected_cells(rows, selection.cell, active_row, cols)
    };
    let picked = Picked {
        cells: picked_cells.iter().copied().collect(),
        rows: if none {
            None
        } else {
            group_rows(&picked_cells, active_row, !selection.cell.apart.is_empty())
        },
        active: (!none).then_some((active_row, selection.cell.column)),
        active_row,
    };
    if !none
        && ui.memory(|memory| memory.focused()) == Some(table_id)
        && let Some(at) = selection.cell.column.checked_sub(1)
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space))
    {
        let cells = cells_for(table.team.id, rows, cols, &picked_cells);
        edits.extend(flip(&cols[at], &rows[active_row], cells));
    }
    if !none && let Some(text) = first_typed(ui, table_id) {
        *selection.typing = Some(Typing {
            text,
            cells: cells_for(table.team.id, rows, cols, &picked_cells),
        });
        // The state the last typing left would put the caret where it was.
        egui::text_edit::TextEditState::default().store(ui.ctx(), field);
        ui.memory_mut(|memory| memory.request_focus(field));
        reveal = true;
    }
    Keys {
        edits,
        reveal,
        picked,
    }
}

/// Whether `event` changes the text in the field that holds the keyboard.
fn changes_typed_text(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Text(_)
            | egui::Event::Cut
            | egui::Event::Paste(_)
            | egui::Event::Key {
                key: egui::Key::Backspace | egui::Key::Delete,
                pressed: true,
                ..
            }
    )
}

/// The letter or digit typed this frame while the table, `table_id`, holds
/// the keyboard, which starts a typing; taken from the input, since the
/// field that opens would read it again.
fn first_typed(ui: &egui::Ui, table_id: egui::Id) -> Option<String> {
    if ui.memory(|memory| memory.focused()) != Some(table_id) {
        return None;
    }
    ui.input_mut(|input| {
        let at = input.events.iter().position(|event| {
            matches!(event, egui::Event::Text(text)
                if text.chars().all(|typed| typed.is_ascii_alphanumeric()))
        })?;
        match input.events.remove(at) {
            egui::Event::Text(text) => Some(text),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use pes_savefile::{EditFile, fixture_save};

    use super::super::columns::{CardsShown, Shown, columns, team_rows};
    use super::super::{Anchor, Cell};
    use super::*;

    /// What `settle_cell` makes, in the first `shown` of /gd/'s columns, of a
    /// cell at `active` and a block whose other corner is at `anchor`, each
    /// a roster slot and a column, while the view's row is `selected`: the
    /// cell, and whether it followed that row.
    fn settled(
        shown: usize,
        active: (u8, usize),
        anchor: (u8, usize),
        selected: Selection,
    ) -> (Cell, bool) {
        let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
        let rows = team_rows(&file, file.team(722).unwrap());
        for (slot, held) in [(2, true), (5, true), (30, false)] {
            assert_eq!(
                rows.iter().any(|row| row.slot == slot),
                held,
                "premise: whether /gd/ has a player on slot {slot}"
            );
        }
        let groups = crate::settings::default_squad_groups();
        let every = Shown {
            rules: None,
            groups: &groups,
            cards: CardsShown::All,
        };
        let cols = columns(file.version(), &every, &rows);
        assert!(shown + 4 < cols.len(), "premise: the table lost columns");
        let mut cell = Cell {
            slot: active.0,
            column: active.1,
            anchor: Anchor {
                slot: anchor.0,
                column: anchor.1,
            },
            ..Default::default()
        };
        let active_row = rows.iter().position(|row| row.slot == active.0);
        // As the last draw left it, so that no other player seems to have
        // moved into the block.
        cell.covered = covered_slots(&rows, &cell, active_row.expect("a player's slot"));
        let followed = settle_cell(
            722,
            &rows,
            &cols[..shown],
            &mut SelectionState {
                cell: &mut cell,
                selected: &mut Some(selected),
                group: &mut Vec::new(),
                sort: &mut None,
                typing: &mut None,
            },
        )
        .followed;
        (cell, followed)
    }

    // The columns are counted from Pos as 0, so the last of 6 scrollable ones
    // is 6.
    #[test]
    fn a_block_past_the_last_column_ends_and_one_that_ends_on_it_stays() {
        for (active, anchor, kept) in [
            (6, 6, true),
            (6, 3, true),
            (3, 6, true),
            (7, 6, false),
            (6, 7, false),
            (7, 7, false),
            (10, 3, false),
            (3, 10, false),
        ] {
            let (cell, followed) = settled(6, (5, active), (2, anchor), Selection::Player(722, 5));
            assert!(!followed, "premise: the cell's player is the selected one");
            assert_eq!((cell.slot, cell.column), (5, active.min(6)));
            let corner = (cell.anchor.slot, cell.anchor.column);
            let expected = if kept {
                (2, anchor)
            } else {
                (5, active.min(6))
            };
            assert_eq!(
                corner, expected,
                "the other corner of a block from column {anchor} to {active}"
            );
        }
    }

    // The cell goes to the row of a player selected elsewhere only when that
    // player is on the table: not for another team's on the same slot, nor for
    // a slot nobody is on.
    #[test]
    fn the_cell_follows_a_selected_player_of_the_table_alone() {
        for (selected, slot) in [
            (Selection::Player(722, 2), 2),
            (Selection::Player(717, 2), 5),
            (Selection::Player(722, 30), 5),
            (Selection::Team(722), 5),
        ] {
            let (cell, followed) = settled(6, (5, 3), (5, 3), selected);
            assert!(followed, "premise: the selected row is not the cell's");
            assert_eq!(cell.slot, slot, "for {selected:?}");
        }
    }
}

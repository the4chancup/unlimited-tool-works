//! The Squad table's selected cells (the draft's `squadCells`): the
//! presses, the drag and the keys that move the active cell and its
//! block's other corner.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use crate::view::{Selection, player_list};

use super::columns::{Column, RowRead};
use super::grid::{BOX_SIDE, FROZEN, FROZEN_WIDTHS, ROW_HEIGHT, SelectionState, TableModel};
use super::{Apart, Cell as ActiveCell, Cells};

/// The rows of the active cell's block, `active_row` the active cell's in
/// the table's order.
fn block_rows(rows: &[RowRead], cell: &ActiveCell, active_row: usize) -> RangeInclusive<usize> {
    let anchor_row = rows
        .iter()
        .position(|row| row.slot == cell.anchor.slot)
        .unwrap_or(active_row);
    anchor_row.min(active_row)..=anchor_row.max(active_row)
}

/// The roster slots of the block's rows, in slot order whatever the sort,
/// for [`ActiveCell::covered`].
pub(super) fn covered_slots(rows: &[RowRead], cell: &ActiveCell, active_row: usize) -> Vec<u8> {
    let mut slots: Vec<u8> = rows
        .get(block_rows(rows, cell, active_row))
        .unwrap_or_default()
        .iter()
        .map(|row| row.slot)
        .collect();
    slots.sort_unstable();
    slots
}

/// The selected cells as `(row, column)` pairs, each once, in the
/// draft's `squadCells` order: the block between the anchor and the
/// active cell in the table's row order — the anchor's slot found the
/// active cell's way so a sort moves the rows under both — then the
/// cells apart. A cell apart whose player the table does not show, or
/// whose column's key no drawn column carries, is left out.
/// `active_row` is the active cell's row in the table's order and
/// `columns` the scrollable columns drawn, Pos being column 0.
pub(super) fn selected_cells(
    rows: &[RowRead],
    cell: &ActiveCell,
    active_row: usize,
    columns: &[Column],
) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    for row in block_rows(rows, cell, active_row) {
        for column in cell.anchor.column.min(cell.column)..=cell.anchor.column.max(cell.column) {
            cells.push((row, column));
        }
    }
    for apart in &cell.apart {
        let Some(column) = super::columns::key_index(columns, &apart.key) else {
            continue;
        };
        if let Some(row) = rows.iter().position(|row| row.slot == apart.slot) {
            let cell = (row, column);
            if !cells.contains(&cell) {
                cells.push(cell);
            }
        }
    }
    cells
}

/// The rows of the players selected together (the draft's
/// `squadGroupRows`): with cells apart, the active cell's row then every
/// row holding a selected cell, each once; `None` without cells apart,
/// when no group is on. `cells` is `selected_cells`' answer for the
/// same draw.
pub(super) fn group_rows(
    cells: &[(usize, usize)],
    active_row: usize,
    apart: bool,
) -> Option<Vec<usize>> {
    if !apart {
        return None;
    }
    let mut rows = vec![active_row];
    for &(row, _) in cells {
        if !rows.contains(&row) {
            rows.push(row);
        }
    }
    Some(rows)
}

/// The `selected` cells as an edit's `Cells`: each cell's row's roster
/// slot paired with its column, a column the table lacks dropped, in
/// slot order for `write_cells`.
pub(super) fn cells_for(
    team_id: u32,
    rows: &[RowRead],
    columns: &[Column],
    selected: &[(usize, usize)],
) -> Cells {
    let mut cells: Vec<(u8, Column)> = selected
        .iter()
        .filter_map(|&(row, column)| {
            super::columns::at(columns, column).map(|column| (rows[row].slot, column))
        })
        .collect();
    cells.sort_by_key(|&(slot, _)| slot);
    Cells { team_id, cells }
}

/// The players selected together follow the selected cells (the draft's
/// `squadSyncSel`): with cells apart, the rows holding a selected cell —
/// the active cell's first — are the selected player and the group;
/// without, the active cell's row is the selected player and no group
/// is on.
pub(super) fn sync_selection(table: &TableModel, selection: &mut SelectionState) {
    let rows = table.rows;
    let team_id = table.team.id;
    let Some(active_row) = rows.iter().position(|row| row.slot == selection.cell.slot) else {
        return;
    };
    let cells = selected_cells(rows, selection.cell, active_row, table.columns);
    match group_rows(&cells, active_row, !selection.cell.apart.is_empty()) {
        Some(group) => {
            *selection.selected = Some(Selection::Player(team_id, rows[group[0]].slot));
            *selection.group = if group.len() > 1 {
                group.iter().map(|&row| (team_id, rows[row].slot)).collect()
            } else {
                Vec::new()
            };
        }
        None => {
            *selection.selected = Some(Selection::Player(team_id, rows[active_row].slot));
            selection.group.clear();
        }
    }
}

/// The apart entry for the cell at (`slot`, `column`): its column's
/// key, Pos's `registered` for column 0.
fn apart(table: &TableModel, slot: u8, column: usize) -> Apart {
    Apart {
        slot,
        key: super::columns::key_at(table.columns, column)
            .expect("a selected cell's column was clamped or drawn")
            .to_owned(),
    }
}

/// Whether the primary button was pressed this frame on the table's empty
/// space: inside the scroll area's `inner` rect (its scroll bars are
/// outside it), right of the last column or below the last row, on the
/// table's own layer so a press on an open popup does not count. Any
/// modifiers.
pub(super) fn empty_press(
    ui: &egui::Ui,
    inner: egui::Rect,
    columns_right: f32,
    rows_bottom: f32,
) -> bool {
    let Some(pos) = ui.input(|input| {
        input
            .pointer
            .primary_pressed()
            .then(|| input.pointer.interact_pos())
            .flatten()
    }) else {
        return false;
    };
    inner.contains(pos)
        && (pos.x > columns_right || pos.y > rows_bottom)
        && ui.ctx().layer_id_at(pos) == Some(ui.layer_id())
}

/// A press on `row`'s cell in `column` (the draft's `pressRow`): with
/// Ctrl the selection's cells join the cells apart and the pressed cell
/// becomes the active one, its own block — or, pressed already selected,
/// it leaves them and the last of `selected_cells`' order — the active
/// block's cells, then the cells apart — becomes the active one, the
/// only selected cell never leaving; without Ctrl a
/// Shift press widens the active cell's block alone and a plain press
/// ends the cells apart. After a click on empty space cleared the
/// selection, Ctrl and Shift have nothing to add to or widen, so the
/// press is a plain one. Every press syncs the players selected together
/// to the cells. Returns whether a drag from the press widens the active
/// cell's block. A Ctrl+press that added a cell arms one, as every other
/// press does; a Ctrl+press that took a cell out arms none, and one on
/// the only selected cell changes nothing.
fn press_row(
    table: &TableModel,
    row: usize,
    column: usize,
    modifiers: egui::Modifiers,
    selection: &mut SelectionState,
) -> bool {
    let cleared = std::mem::take(&mut selection.cell.none);
    let ctrl = modifiers.command && !cleared;
    let shift = modifiers.shift && !cleared;
    let Some(pressed) = table.rows.get(row) else {
        return false;
    };
    let rows = table.rows;
    // Whether the press was a Ctrl+press that added a cell: only its drag
    // widens the new active cell's block.
    let mut added = false;
    if ctrl {
        let active_row = rows.iter().position(|row| row.slot == selection.cell.slot);
        let held: Vec<(u8, usize)> = active_row
            .map(|active_row| selected_cells(rows, selection.cell, active_row, table.columns))
            .unwrap_or_default()
            .into_iter()
            .map(|(row, column)| (rows[row].slot, column))
            .collect();
        let held_len = held.len();
        let clicked = (pressed.slot, column);
        let mut rest = held;
        rest.retain(|&cell| cell != clicked);
        if rest.len() < held_len {
            // Taken out: the last cell selected becomes the active one;
            // the only selected cell stays, unchanged.
            let Some(last) = rest.pop() else {
                return false;
            };
            selection.cell.slot = last.0;
            selection.cell.column = last.1;
        } else {
            selection.cell.slot = pressed.slot;
            selection.cell.column = column;
            added = true;
        }
        selection.cell.apart = rest
            .into_iter()
            .map(|(slot, column)| apart(table, slot, column))
            .collect();
    } else {
        if !shift {
            selection.cell.apart.clear();
        }
        selection.cell.slot = pressed.slot;
        selection.cell.column = column;
    }
    if ctrl || !shift {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
    }
    sync_selection(table, selection);
    !ctrl || added
}

/// The egui memory id a drag's `Drag` is kept under: armed by the press
/// unless it was a Ctrl+press that took a cell out or pressed the only
/// selected cell, a plain or Shift press on # or Name, or a plain press
/// on a selected card's box while more than one cell is selected, so
/// only the presses the draft arms a drag on extend the block.
const DRAG_ARMED: &str = "save_editor squad cell drag";

/// What the last table press armed for its drag, kept under `DRAG_ARMED`:
/// whether it armed one, and whether the pointer has since gone farther
/// than a click may — a re-sort that moves rows under a still pointer is
/// no drag.
#[derive(Clone, Copy, Default)]
struct Drag {
    /// The press armed a drag.
    armed: bool,
    /// The pointer has moved far enough from the press to count as one.
    moved: bool,
}

/// The drawn table's facts a row hit region's press or drag reads: the
/// content, the scroll offset and the heading band's height.
pub(super) struct GestureCtx<'a> {
    /// The table's rows, columns and marks.
    pub(super) table: &'a TableModel<'a>,
    /// The scroll offset: the content-x under the frozen columns' left
    /// edge.
    pub(super) offset: egui::Vec2,
    /// The two heading rows' height.
    pub(super) heading_height: f32,
    /// The frame's selected `(row, column)` cells, for a press on a
    /// selected card's box.
    pub(super) selected: &'a HashSet<(usize, usize)>,
    /// The pick list's popup id: a press that goes to `press_row` closes
    /// it — egui closes it on a click, and a drag's release is none.
    pub(super) list: egui::Id,
}

/// The `(row, column)` under content point `pos` in `ctx`'s coordinates,
/// or `None` over the #/Name span, the headings, past the rows or the
/// last column: under the frozen columns' screen span the pointer names
/// Pos or nothing, right of it the column its x lands in.
fn cell_under(ctx: &GestureCtx, pos: egui::Pos2) -> Option<(usize, usize)> {
    if pos.y < ctx.offset.y + ctx.heading_height
        || pos.y >= ctx.heading_height + ctx.table.rows.len() as f32 * ROW_HEIGHT
    {
        return None;
    }
    let row = ((pos.y - ctx.heading_height) / ROW_HEIGHT) as usize;
    let column = if pos.x < ctx.offset.x + FROZEN {
        if pos.x >= ctx.offset.x + FROZEN - FROZEN_WIDTHS[2] {
            0
        } else {
            return None;
        }
    } else {
        ctx.table
            .placed
            .iter()
            .position(|placed| pos.x >= placed.x && pos.x < placed.x + placed.w)
            .map(|at| at + 1)?
    };
    Some((row, column))
}

/// A row hit region's press or drag (the draft's cell `onmousedown` and
/// `onmouseenter`): the press acts on the button's way down — `press_row`
/// on the cell under the pointer, `fallback_row`'s for # and Name, but
/// none for a plain press on a selected card's box while more than one
/// cell is selected — and a held drag moves the active cell to each cell
/// the pointer enters, the anchor and the cells apart kept. `pos` is the
/// pointer's content position. Returns the row and column of a cell
/// pressed in its middle, where a box stands, unless Shift or Ctrl made
/// the press a selection.
pub(super) fn gesture(
    ui: &egui::Ui,
    response: &egui::Response,
    pos: Option<egui::Pos2>,
    fallback_row: Option<usize>,
    ctx: &GestureCtx,
    selection: &mut SelectionState,
) -> Option<(usize, usize)> {
    let pos = pos?;
    let (pressed, held) = ui.input(|input| {
        (
            input.pointer.primary_pressed(),
            input.pointer.primary_down(),
        )
    });
    // A touchpad's tap can press and release in one frame.
    let tapped = pressed && response.clicked();
    if !tapped && !(held && response.is_pointer_button_down_on()) {
        return None;
    }
    let at = cell_under(ctx, pos);
    if pressed {
        let cell = at.or_else(|| fallback_row.map(|row| (row, selection.cell.column)));
        let (row, column) = cell?;
        let modifiers = ui.input(|input| input.modifiers);
        // The box under the press, found once: its cell's kind and the
        // pointer inside the column's box rect.
        let boxed = at.and_then(|(box_row, box_column)| {
            let (placed, row) = box_column
                .checked_sub(1)
                .and_then(|at| ctx.table.placed.get(at))
                .zip(ctx.table.rows.get(box_row))?;
            let middle = egui::pos2(
                placed.x + placed.w / 2.0,
                ctx.heading_height + (box_row as f32 + 0.5) * ROW_HEIGHT,
            );
            egui::Rect::from_center_size(middle, egui::Vec2::splat(BOX_SIDE))
                .contains(pos)
                .then(|| (box_row, box_column, placed.column.cell(row)))
        });
        // A plain press on a selected card's box flips every selected
        // card and keeps the selection; on any other cell it is a press.
        let selected_box = boxed.as_ref().is_some_and(|entry| {
            matches!(entry.2, super::columns::Cell::Check(_))
                && !modifiers.shift
                && !modifiers.command
                && ctx.selected.len() > 1
                && ctx.selected.contains(&(entry.0, entry.1))
        });
        let armed = if selected_box {
            false
        } else {
            // A press that starts a new selection closes the pick list:
            // egui closes it on a click, and a drag's release is none.
            egui::Popup::close_id(ui.ctx(), ctx.list);
            let arms = press_row(ctx.table, row, column, modifiers, selection);
            // A press on # or Name arms a drag only when it is a
            // Ctrl+press that added a cell; a plain or Shift one arms none.
            arms && (at.is_some() || modifiers.command)
        };
        ui.ctx().data_mut(|data| {
            data.insert_temp(
                egui::Id::unique(DRAG_ARMED),
                Drag {
                    armed,
                    moved: false,
                },
            );
        });
        return boxed
            .is_some_and(|_| !modifiers.shift && !modifiers.command)
            .then_some((row, column));
    }
    let (row, column) = at?;
    let id = egui::Id::unique(DRAG_ARMED);
    let mut drag = ui
        .ctx()
        .data(|data| data.get_temp::<Drag>(id))
        .unwrap_or_default();
    if !drag.armed {
        return None;
    }
    // The drag counts once the pointer has left the press's click slack:
    // a re-sort that moves rows under a still pointer moves nothing.
    let max_click_dist = ui.ctx().options(|o| o.input_options.max_click_dist);
    drag.moved |= ui.input(|input| {
        input
            .pointer
            .total_drag_delta()
            .is_some_and(|delta| delta.length() > max_click_dist)
    });
    ui.ctx().data_mut(|data| {
        data.insert_temp(id, drag);
    });
    if !drag.moved {
        return None;
    }
    if let Some(player) = ctx.table.rows.get(row) {
        selection.cell.slot = player.slot;
        selection.cell.column = column;
        sync_selection(ctx.table, selection);
    }
    None
}

/// Makes the table, at `rect`, the screen's one keyboard widget: it takes
/// the keyboard whenever no widget holds it, no popup, menu or dialog is
/// open (`free` answers for the view's own) and no floating window has the
/// keys, and keeps Tab and the arrows from moving it on. egui takes the
/// keyboard back after a frame from an ID no widget has, so the table is
/// one. Returns that ID.
pub(super) fn take_keyboard(ui: &egui::Ui, rect: egui::Rect, free: bool) -> egui::Id {
    let id = ui.scope_id().with("squad table");
    ui.interact(rect, id, egui::Sense::focusable_noninteractive());
    let free = free
        && !studio_core::widgets::window_has_keys(ui.ctx())
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.memory(|memory| memory.top_modal_layer()).is_none();
    ui.memory_mut(|memory| {
        if !free {
            memory.surrender_focus(id);
        } else if memory.focused().is_none() {
            memory.request_focus(id);
        }
        memory.set_focus_lock_filter(
            id,
            egui::EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
    id
}

/// The move a key asks for this frame while `holder` holds the keyboard
/// (the draft's `squadKey`, the moving half): `(row step, column step,
/// keep the block's anchor)`. The Shift forms win over their plain twins,
/// which `consume_key`'s `NONE` would also match.
pub(super) fn move_step(ui: &egui::Ui, holder: egui::Id) -> Option<(isize, isize, bool)> {
    if ui.memory(|memory| memory.focused()) != Some(holder) || ui.input(|input| input.modifiers.alt)
    {
        return None;
    }
    let page = player_list::PAGE_ROWS as isize;
    for (key, dr, dc) in [
        (egui::Key::PageUp, -page, 0),
        (egui::Key::PageDown, page, 0),
        (egui::Key::ArrowUp, -1, 0),
        (egui::Key::ArrowDown, 1, 0),
        (egui::Key::ArrowLeft, 0, -1),
        (egui::Key::ArrowRight, 0, 1),
    ] {
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, key)) {
            return Some((dr, dc, true));
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key)) {
            return Some((dr, dc, false));
        }
    }
    // Shift+Tab left and Shift+Enter up; both collapse the block.
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)) {
        return Some((0, -1, false));
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
        return Some((0, 1, false));
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter)) {
        return Some((-1, 0, false));
    }
    if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        return Some((1, 0, false));
    }
    None
}

/// Moves the active cell by the step (the draft's `squadMove`), to the
/// next row or column whatever is selected: `extend` (Shift) keeps the
/// anchor and the cells apart, a plain step ends them — at the table's
/// edge too, where the move stops. The players selected together follow
/// the cells. Returns whether the cell moved.
pub(super) fn move_active(
    table: &TableModel,
    active_row: usize,
    (dr, dc, extend): (isize, isize, bool),
    selection: &mut SelectionState,
) -> bool {
    let rows = table.rows;
    if rows.is_empty() {
        return false;
    }
    let row = (active_row as isize + dr).clamp(0, rows.len() as isize - 1) as usize;
    let column =
        (selection.cell.column as isize + dc).clamp(0, table.placed.len() as isize) as usize;
    let moved = row != active_row || column != selection.cell.column;
    if moved {
        selection.cell.slot = rows[row].slot;
        selection.cell.column = column;
    }
    if extend && !moved {
        return false;
    }
    if !extend {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
        selection.cell.apart.clear();
    }
    sync_selection(table, selection);
    moved
}

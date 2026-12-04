//! The Squad table's selected cells (the draft's `squadCells`): the
//! presses, the drag and the keys that move the active cell and its
//! block's other corner.

use crate::view::{Selection, group_on, player_list};

use super::columns::{Column, RowRead};
use super::grid::{BOX_SIDE, FROZEN, FROZEN_WIDTHS, ROW_HEIGHT, SelectionState, TableModel};
use super::{Cell as ActiveCell, Cells};

/// The rows of the players selected together, as indices in the table's
/// order; `None` when no group is on or none of its rows is shown (the
/// draft's `squadGroupRows`).
pub(super) fn group_rows(
    rows: &[RowRead],
    team_id: u32,
    selected: Option<Selection>,
    group: &[(u32, u8)],
) -> Option<Vec<usize>> {
    if !group_on(selected, group) {
        return None;
    }
    let picked: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| group.contains(&(team_id, row.slot)).then_some(index))
        .collect();
    (!picked.is_empty()).then_some(picked)
}

/// A press on `row`'s cell in `column` (the draft's `pressRow`, without
/// its editing and drag parts): with Ctrl the row's player toggles in the
/// group and the active cell stays on one of the group's rows; without
/// Ctrl a press inside the group keeps it, one outside ends it, and with
/// no group on the row's player becomes the selected one. The press sets
/// both corners of the selected block unless Shift holds the anchor.
fn press_row(
    table: &TableModel,
    row: usize,
    column: usize,
    modifiers: egui::Modifiers,
    selection: &mut SelectionState,
) {
    let ctrl = modifiers.command;
    let Some(pressed) = table.rows.get(row) else {
        return;
    };
    let rows = table.rows;
    let team_id = table.team.id;
    if ctrl {
        player_list::toggle_in_group(
            &mut *selection.selected,
            &mut *selection.group,
            team_id,
            pressed.slot,
        );
        let grouped = group_rows(rows, team_id, *selection.selected, selection.group);
        let selected_row = match *selection.selected {
            Some(Selection::Player(team, slot)) if team == team_id => rows
                .iter()
                .position(|row| row.slot == slot)
                .map(|row| vec![row]),
            _ => None,
        };
        if let Some(now) = grouped.or(selected_row) {
            let at = if now.contains(&row) { row } else { now[0] };
            selection.cell.slot = rows[at].slot;
        }
    } else {
        let picked = group_rows(rows, team_id, *selection.selected, selection.group);
        if picked.as_ref().is_some_and(|rows| !rows.contains(&row)) {
            selection.group.clear();
        }
        selection.cell.slot = pressed.slot;
        if group_rows(rows, team_id, *selection.selected, selection.group).is_none() {
            *selection.selected = Some(Selection::Player(team_id, pressed.slot));
        }
    }
    selection.cell.column = column;
    if ctrl || !modifiers.shift {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = column;
    }
}

/// The selection's block: its rows and columns.
pub(super) type Block = (Vec<usize>, std::ops::RangeInclusive<usize>);

/// The selection's block (the draft's `squadCells`): the rows and
/// columns its cells fill — the rectangle between the active cell and
/// its anchor in the table's row order, the anchor's slot found the
/// active cell's way so a sort moves the rows under both; or, the
/// players selected together, the block's columns in their rows and no
/// other row. The wash and the next slice's writes both read it.
/// `active_row` is the active cell's row in the table's order.
pub(super) fn selected_block(
    rows: &[RowRead],
    picked: Option<&[usize]>,
    cell: &ActiveCell,
    active_row: usize,
) -> Block {
    let anchor_row = rows
        .iter()
        .position(|row| row.slot == cell.anchor.slot)
        .unwrap_or(active_row);
    let rows: Vec<usize> = match picked {
        Some(picked) => picked.to_vec(),
        None => (anchor_row.min(active_row)..=anchor_row.max(active_row)).collect(),
    };
    let columns = cell.anchor.column.min(cell.column)..=cell.anchor.column.max(cell.column);
    (rows, columns)
}

/// The cells of `block`, for an edit to go to.
pub(super) fn block_cells(
    team_id: u32,
    rows: &[RowRead],
    columns: &[Column],
    block: &Block,
) -> Cells {
    let mut cells = Vec::new();
    if block.1.contains(&0) {
        cells.push(super::columns::position_column());
    }
    cells.extend(
        block
            .1
            .clone()
            .filter_map(|column| columns.get(column.checked_sub(1)?).cloned()),
    );
    Cells {
        team_id,
        slots: block.0.iter().map(|&row| rows[row].slot).collect(),
        columns: cells,
    }
}

/// The egui memory id a drag's armed flag is kept under: armed on a
/// press that was not Ctrl's, so the drag a Ctrl press starts does not
/// extend the block.
const DRAG_ARMED: &str = "save_editor squad cell drag";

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
/// on the cell under the pointer, `fallback_row`'s for # and Name — and
/// a held drag moves the active cell to each cell the pointer enters,
/// the anchor kept, its row alone while players are selected together.
/// `pos` is the pointer's content position. Returns the row and column
/// of a cell pressed in its middle, where a box stands, unless Shift or
/// Ctrl made the press a selection.
pub(super) fn gesture(
    ui: &egui::Ui,
    response: &egui::Response,
    pos: Option<egui::Pos2>,
    fallback_row: Option<usize>,
    ctx: &GestureCtx,
    picked: Option<&[usize]>,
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
    if !pressed
        && !held
        && response.clicked()
        && ui.input(|input| {
            input
                .pointer
                .button_double_clicked(egui::PointerButton::Primary)
        })
    {
        if !ui.input(|input| input.modifiers.any())
            && let Some((_, column)) = cell_under(ctx, pos)
        {
            super::lists::open(selection, ctx.table, picked, column);
        }
        return None;
    }
    if !tapped && !(held && response.is_pointer_button_down_on()) {
        return None;
    }
    let at = cell_under(ctx, pos);
    if pressed {
        let cell = at.or_else(|| fallback_row.map(|row| (row, selection.cell.column)));
        let (row, column) = cell?;
        let modifiers = ui.input(|input| input.modifiers);
        press_row(ctx.table, row, column, modifiers, selection);
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::unique(DRAG_ARMED), !modifiers.command);
        });
        let placed = ctx.table.placed.get(at?.1.checked_sub(1)?)?;
        let middle = egui::pos2(
            placed.x + placed.w / 2.0,
            ctx.heading_height + (row as f32 + 0.5) * ROW_HEIGHT,
        );
        let on_box =
            egui::Rect::from_center_size(middle, egui::Vec2::splat(BOX_SIDE)).contains(pos);
        return (on_box && !modifiers.shift && !modifiers.command).then_some((row, column));
    }
    let (row, column) = at?;
    let armed = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(egui::Id::unique(DRAG_ARMED)))
        .unwrap_or(false);
    if !armed {
        return None;
    }
    if picked.is_some() {
        selection.cell.column = column;
    } else if let Some(player) = ctx.table.rows.get(row) {
        selection.cell.slot = player.slot;
        selection.cell.column = column;
        *selection.selected = Some(Selection::Player(ctx.table.team.id, player.slot));
    }
    None
}

/// Makes the table, at `rect`, the screen's one keyboard widget: it takes
/// the keyboard whenever no widget holds it and no popup, menu or dialog
/// is open (`free` answers for the view's own), and keeps Tab and the
/// arrows from moving it on. egui takes the keyboard back after a frame
/// from an ID no widget has, so the table is one. Returns that ID.
pub(super) fn take_keyboard(ui: &egui::Ui, rect: egui::Rect, free: bool) -> egui::Id {
    let id = ui.scope_id().with("squad table");
    ui.interact(rect, id, egui::Sense::focusable_noninteractive());
    let free = free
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
    for (key, dr, dc) in [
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

/// Moves the active cell by the step (the draft's `squadMove`): with
/// players selected together a row step goes from one of their rows to
/// the next and only a column step moves the cell's column alone;
/// without, the active cell's row becomes the selected player. Each
/// edge stops the move. Returns whether the cell moved.
pub(super) fn move_active(
    table: &TableModel,
    picked: Option<&[usize]>,
    active_row: usize,
    (dr, dc, extend): (isize, isize, bool),
    selection: &mut SelectionState,
) -> bool {
    let rows = table.rows;
    if rows.is_empty() {
        return false;
    }
    let mut row = active_row as isize + dr;
    if dr != 0
        && let Some(picked) = picked
    {
        let at = picked
            .iter()
            .position(|&row| row == active_row)
            .unwrap_or(0) as isize;
        row = picked[(at + dr).clamp(0, picked.len() as isize - 1) as usize] as isize;
    }
    let row = row.clamp(0, rows.len() as isize - 1) as usize;
    let column =
        (selection.cell.column as isize + dc).clamp(0, table.placed.len() as isize) as usize;
    if row == active_row && column == selection.cell.column {
        return false;
    }
    selection.cell.slot = rows[row].slot;
    selection.cell.column = column;
    if !extend {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = column;
    }
    if picked.is_none() {
        *selection.selected = Some(Selection::Player(table.team.id, selection.cell.slot));
    }
    true
}

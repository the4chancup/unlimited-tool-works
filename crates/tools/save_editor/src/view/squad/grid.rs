//! The Squad screen's table (the draft's `squadTable`): one `ScrollArea`
//! scrolling both ways over the table's whole size, drawing only the
//! rows and columns in view from the column model (`columns`), the
//! frozen columns and the two heading rows painted over it at its
//! offset so they stay where they are.

use std::collections::HashSet;

use pes_savefile::EditFile;
use pes_savefile::model::TeamEntry;
use studio_core::theme::palette;
use studio_core::widgets::{checkbox_without_text, radio};
use team_widgets::names::{append_name, plain_format};
use team_widgets::tactics::Medal;

use crate::session::Session;
use crate::view::{Selection, abilities, info_strip, live_marks, player_list};

use super::block::{
    GestureCtx, cells_for, covered_slots, empty_press, gesture, group_rows, move_active, move_step,
    selected_cells, sync_selection, take_keyboard,
};
use super::columns::{self, Cell, CellRead, Group, RowRead};
use super::headings::{HEADING_ACROSS_PAD, HEADING_UP_PAD, HeadingDir, heading, sortable_heading};
use super::lists;
use super::sort::{Sort, SortBy, sort_rows};
use super::{Cell as ActiveCell, Cells, Edit, Typing};

/// The parts of the view's selection the Squad table reads and writes,
/// and its sort, borrowed together for one draw: `show` takes no more
/// parameters.
pub(super) struct SelectionState<'a> {
    /// The table's active cell, kept across frames.
    pub(super) cell: &'a mut ActiveCell,
    /// The view's row selection, shared with the other screens.
    pub(super) selected: &'a mut Option<Selection>,
    /// The players selected together, shared with the player list.
    pub(super) group: &'a mut Vec<(u32, u8)>,
    /// The table's sort, kept across frames and teams.
    pub(super) sort: &'a mut Option<Sort>,
    /// The text being typed over the selected cells.
    pub(super) typing: &'a mut Option<Typing>,
}

/// What one draw of the table is of: the Show choices, the frame's
/// generation and team, the rect it fills, Live AATF's held marks and
/// the roster slots' medal tiers, bundled so `show` takes few
/// parameters.
pub(super) struct TableDraw<'a> {
    /// The Show row's choices.
    pub(super) shown: &'a columns::Shown<'a>,
    /// The view's generation, the scroll area's salt.
    pub(super) generation: u64,
    /// The team the table shows.
    pub(super) team_id: u32,
    /// The rect the table fills.
    pub(super) table: egui::Rect,
    /// Live AATF's held check for `team_id`, when it is the table's.
    pub(super) marks: Option<live_marks::MarksSource<'a>>,
    /// Each roster slot's medal tier, indexed by roster slot — a sort
    /// reorders the rows, not the slots; `None` before the worker's
    /// answer or without an active ruleset.
    pub(super) medals: Option<&'a [Option<Medal>]>,
    /// The keyboard is the table's to take: no popup, menu or dialog of
    /// the view's own is open.
    pub(super) keys_free: bool,
}

/// A body row's height (the draft's `#squad-table td` 20px).
pub(super) const ROW_HEIGHT: f32 = 20.0;
/// A card's box, 12 points across (the draft's `.sqbox`).
pub(super) const BOX_SIDE: f32 = 12.0;
/// The group headings' row height (the draft's `.sqgroups th` 18px).
const GROUP_HEIGHT: f32 = 18.0;
/// The frozen columns' widths (the draft's `.fz0`-`.fz2`): the place,
/// the name and the registered position.
pub(super) const FROZEN_WIDTHS: [f32; 3] = [30.0, 158.0, 44.0];
/// The frozen columns' span: `FROZEN_WIDTHS` summed.
pub(super) const FROZEN: f32 = FROZEN_WIDTHS[0] + FROZEN_WIDTHS[1] + FROZEN_WIDTHS[2];
/// A cell's padding each side (the draft's `padding: 0 4px`).
pub(super) const CELL_PAD: f32 = 4.0;
/// The egui memory id the measured column widths are kept under: one
/// entry, the last team shown, the save's revision, the ruleset and the
/// Show row's choices it measured — a ruleset change moves cards
/// between Skills and the aside group, and two Show choices can give
/// the same number of held columns with other cards in them, so the
/// same widths would land on other columns.
const WIDTHS_ID: &str = "save_editor squad column widths";

/// What `widths` keeps under `WIDTHS_ID`: the team, the save's revision,
/// the ruleset's key (its built-in stem or imported file name), the Show
/// row's groups and Cards mode the measure is of, then the measure
/// itself.
type KeptWidths = (
    u32,
    u64,
    Option<String>,
    Vec<String>,
    columns::CardsShown,
    (Vec<f32>, f32),
);
/// The egui id of the field text is typed in.
const TYPING_FIELD: &str = "save_editor squad typing";

/// The pick list open at the active cell.
const PICK_LIST: &str = "save_editor squad list";
/// A held cell's padding each side (the draft's `td.sq-held` 2px).
const HELD_PAD: f32 = 2.0;
/// A held card chip's text inset from the chip's edge each side (the
/// draft's `.chip` 5px padding).
const CHIP_TEXT_PAD: f32 = 5.0;
/// A cell mark's glyph size (the draft's `.sqmark` 19px).
const CELL_MARK_SIZE: f32 = 19.0;
/// A cell mark's opacity (the draft's `.sqmark` .4).
const CELL_MARK_OPACITY: f32 = 0.4;
/// The name cell mark's inset from the cell's right edge (the draft's
/// `.sqname .sqmark` 4px padding).
const NAME_MARK_INSET: f32 = 4.0;

/// The columns' widths and the column headings' row's height: each
/// column as wide as its widest text — an upward heading counting its
/// line height, the headings that read across (the positions' codes)
/// their width, a row's value its width — plus `CELL_PAD` each side,
/// and the row as tall as the longest upward heading's text plus
/// `HEADING_UP_PAD` (the draft's `.sqheads th`; the headings read
/// upwards so a column is only as wide as its values). The row's height
/// comes from every heading the save's version has, the columns the
/// Show row hides among them, so no Show choice moves the table; the
/// widths still come from the shown columns. Measured once per shown
/// team, ruleset and Show choices at a save's revision and kept under
/// `WIDTHS_ID`: a frame runs per input event, and the font pass over
/// every column's every row is too much for one.
fn widths(
    ui: &egui::Ui,
    session: &Session,
    shown: &columns::Shown,
    team_id: u32,
    cols: &[columns::Column],
    rows: &[RowRead],
) -> (Vec<f32>, f32) {
    let id = egui::Id::unique(WIDTHS_ID);
    let revision = session.revision();
    let ruleset = shown.rules.map(|active| active.key.as_str());
    let kept = ui.ctx().data(|data| data.get_temp::<KeptWidths>(id));
    if let Some((at_team, at_revision, at_ruleset, at_groups, at_cards, measured)) = kept
        && at_team == team_id
        && at_revision == revision
        && at_ruleset.as_deref() == ruleset
        && at_groups == shown.groups
        && at_cards == shown.cards
    {
        return measured;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
    };
    // The row's height comes from every column the save's version has,
    // the Show row's hidden ones among them, not only those in view or
    // shown: it is the same however far the table is scrolled and under
    // every Show choice. It is at least what a heading that reads
    // across needs: its line and `HEADING_ACROSS_PAD`.
    let across = ui.text_style_height(&egui::TextStyle::Body) + HEADING_ACROSS_PAD;
    let all_groups = crate::settings::default_squad_groups();
    let every = columns::columns(
        session.file().version(),
        &columns::Shown {
            rules: shown.rules,
            groups: &all_groups,
            cards: columns::CardsShown::All,
        },
        rows,
    );
    let head_height = every
        .iter()
        .filter(|column| column.reads_up())
        .map(|column| galley(&column.heading).mesh_bounds.width())
        .fold(0.0_f32, f32::max);
    let mut widths: Vec<f32> = cols
        .iter()
        .map(|column| {
            let heading = galley(&column.heading);
            let held = matches!(column.cell, CellRead::Held { .. });
            let mut widest = if held {
                // The run's one heading spans its columns; a held
                // column is as wide as its widest chip.
                0.0
            } else if column.reads_up() {
                heading.size().y
            } else {
                heading.size().x
            };
            widest = match column.cell {
                CellRead::Captain | CellRead::Skill(_) | CellRead::ComStyle(_) => {
                    widest.max(BOX_SIDE)
                }
                _ => widest,
            };
            for row in rows {
                match column.cell(row) {
                    Cell::Text(text) => widest = widest.max(galley(&text).size().x),
                    Cell::Rating(stored) => {
                        widest = widest.max(galley(&columns::rating_letter(stored)).size().x);
                    }
                    Cell::Held {
                        card: Some(card), ..
                    } => {
                        widest = widest.max(galley(&card).size().x);
                    }
                    Cell::Held { card: None, .. } | Cell::Radio(_) | Cell::Check(_) => {}
                }
            }
            if held {
                widest + 2.0 * (CHIP_TEXT_PAD + HELD_PAD)
            } else {
                widest + 2.0 * CELL_PAD
            }
        })
        .collect();
    // The cards-held run's one heading spans its columns: the run is at
    // least as wide as `Cards held` with the cells' padding, any room
    // it needs beyond its chips going to its last column.
    let held_at: Vec<usize> = cols
        .iter()
        .enumerate()
        .filter_map(|(at, column)| matches!(column.cell, CellRead::Held { .. }).then_some(at))
        .collect();
    if let Some(&last) = held_at.last() {
        let need = galley(columns::HELD_HEADING).size().x + 2.0 * CELL_PAD;
        let have: f32 = held_at.iter().map(|&at| widths[at]).sum();
        if have < need {
            widths[last] += need - have;
        }
    }
    let measured = (widths, (head_height + HEADING_UP_PAD).max(across));
    let kept: KeptWidths = (
        team_id,
        revision,
        ruleset.map(str::to_owned),
        shown.groups.to_vec(),
        shown.cards,
        measured.clone(),
    );
    ui.ctx().data_mut(|data| {
        data.insert_temp(id, kept);
    });
    measured
}

/// Drops the column widths `widths` measured and kept under `WIDTHS_ID`:
/// an imported rules file replacing a copy under the same file name
/// keeps the ruleset's key, so a measure taken of the old file's columns
/// would land on the new file's.
pub(in crate::view) fn forget_widths(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.remove::<KeptWidths>(egui::Id::unique(WIDTHS_ID));
    });
}

/// The first row index still in view: `top` is the viewport's top in
/// content coordinates; a row part under the heading band's bottom is
/// still in view.
fn first_row(top: f32) -> usize {
    (top / ROW_HEIGHT).floor().max(0.0) as usize
}

/// The bound past the last row in view: `bottom` is the viewport's
/// bottom in content coordinates, `heading_height` the two heading
/// rows' height above the first row.
fn last_row(bottom: f32, count: usize, heading_height: f32) -> usize {
    (((bottom - heading_height) / ROW_HEIGHT).ceil() as usize).min(count)
}

/// A column measured for this draw: its content-x and its width.
pub(super) struct Placed<'a> {
    /// The column it places.
    pub(super) column: &'a columns::Column,
    /// Its left edge in content coordinates.
    pub(super) x: f32,
    /// Its width.
    pub(super) w: f32,
}

impl Placed<'_> {
    /// The column is in view right of the frozen columns: `offset_x` is
    /// the scroll offset, `view_w` the viewport's width — the visible
    /// content-x range is offset by the frozen span.
    fn in_view(&self, offset_x: f32, view_w: f32) -> bool {
        self.x + self.w > offset_x + FROZEN && self.x < offset_x + view_w
    }
}

/// The immutable table content the body's draw and presses read: the
/// team, its rows in the table's order and the columns' placements.
pub(super) struct TableModel<'a> {
    /// The shown team's record.
    pub(super) team: &'a TeamEntry,
    /// The scrollable columns laid out for this draw.
    pub(super) placed: &'a [Placed<'a>],
    /// The scrollable columns drawn, Pos's `registered` being column 0 —
    /// a cell apart keeps its column by its key (`columns::key_index`).
    pub(super) columns: &'a [columns::Column],
    /// The rostered players in the table's row order.
    pub(super) rows: &'a [RowRead<'a>],
    /// Live AATF's held check for this team, when it is the table's.
    marks: Option<live_marks::MarksSource<'a>>,
}

/// A selected cell's wash and the active cell's edge (the draft's
/// `td.insel` and `td.active`), painted over the cell's own fill and
/// under its text.
fn paint_selection(ui: &egui::Ui, rect: egui::Rect, selected: bool, active: bool) {
    let visuals = ui.visuals();
    if selected {
        ui.painter().rect_filled(
            rect,
            0.0,
            visuals.selection.bg_fill.gamma_multiply(112.0 / 255.0),
        );
    }
    if active {
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, visuals.selection.stroke.color),
            egui::StrokeKind::Inside,
        );
    }
}

/// `mark`'s glyph centred in `rect` at the draft's faint cell-mark size,
/// or at the name cell's right end `NAME_MARK_INSET` in. Painted after
/// the cell's fills and selection wash, before its text.
fn paint_cell_mark(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    mark: Option<live_marks::FieldMark>,
    name: bool,
) {
    let Some(mark) = mark else {
        return;
    };
    let (glyph, color) = mark.glyph(ui.visuals());
    let mut font = egui::TextStyle::Body.resolve(ui.style());
    font.size = CELL_MARK_SIZE;
    let color = color.gamma_multiply(CELL_MARK_OPACITY);
    let galley = ui.painter().layout_no_wrap(glyph.to_string(), font, color);
    let centre = if name {
        egui::pos2(
            rect.max.x - NAME_MARK_INSET - galley.size().x / 2.0,
            rect.center().y,
        )
    } else {
        rect.center()
    };
    ui.painter()
        .galley(centre - galley.size() / 2.0, galley, color);
}

/// `team`'s rows and scrollable columns as the table draws them under
/// `shown`, the rows in `sort`'s order or, without one, the roster's.
pub(super) fn rows_and_columns<'a>(
    file: &'a EditFile,
    team: &'a TeamEntry,
    shown: &columns::Shown,
    sort: Option<&Sort>,
) -> (Vec<RowRead<'a>>, Vec<columns::Column>) {
    let mut rows = columns::team_rows(file, team);
    let cols = columns::columns(file.version(), shown, &rows);
    if let Some(sort) = sort {
        sort_rows(&cols, &mut rows, sort);
    }
    (rows, cols)
}

/// The table's draw (the draft's `squadTable`): one `ScrollArea`
/// scrolling both ways over the whole table's size — the frozen
/// columns' span and the heading rows' included — drawing only the rows
/// and columns in view; the frozen columns and the two heading rows are
/// then painted over it at the offset it drew at, so they stay where
/// they are while the rest scrolls. The corner over the frozen columns
/// covers both. Returns the edits this frame's keys and presses make,
/// for the caller to write into `session`.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &Session,
    draw: TableDraw<'_>,
    selection: &mut SelectionState,
) -> Vec<Edit> {
    let TableDraw {
        shown,
        generation,
        team_id,
        table,
        marks,
        medals,
        keys_free,
    } = draw;
    let file = session.file();
    let Some(team) = file.team(team_id) else {
        return Vec::new();
    };
    // The cells' slots are this team's roster slots, so a roster trade
    // can remap them (`following_selection`).
    selection.cell.team = Some(team_id);
    let (rows, cols) = rows_and_columns(file, team, shown, selection.sort.as_ref());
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
                    key: columns::key_at(&cols, selection.cell.column)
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
    let anchor_held = rows
        .iter()
        .any(|row| row.slot == selection.cell.anchor.slot);
    // An edit or an undo can move the rows of a sorted table. A block that
    // would now cover other players ends with the active cell alone, or the
    // next edit would reach players nobody selected.
    let covers_others = covered_slots(&rows, selection.cell, active_row) != selection.cell.covered;
    if alone || !anchor_held || covers_others {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
    }
    let (widths, head_height) = widths(ui, session, shown, team_id, &cols, &rows);
    // The heading band: the group row over the column headings' row.
    let heading_height = GROUP_HEIGHT + head_height;
    // The scrollable columns laid out: each one's left edge in content
    // coordinates.
    let mut placed = Vec::with_capacity(cols.len());
    let mut content_w = FROZEN;
    for (column, width) in cols.iter().zip(&widths) {
        placed.push(Placed {
            column,
            x: content_w,
            w: *width,
        });
        content_w += width;
    }
    let content = egui::vec2(content_w, heading_height + rows.len() as f32 * ROW_HEIGHT);
    // The sorted column's body tint: one rect under its cells, from the
    // headings' bottom to the last row — a scrollable column's inside
    // the scroll area so it scrolls with them, Pos's in the frozen band
    // painted below. Halfway from `extreme` to `faint`, the draft's
    // `#161616`.
    let tint = {
        let visuals = ui.visuals();
        visuals
            .extreme_bg_color
            .lerp_to_gamma(palette(visuals).faint_fill, 0.5)
    };
    let sorted_by = selection.sort.as_ref().map(|sort| &sort.by);
    let sorted_pos = sorted_by == Some(&SortBy::Position);
    // The sorted columns' span in content coordinates: every cards-held
    // column shares the one sort, so the tint spans the whole run.
    let mut sorted_span: Option<(f32, f32)> = None;
    for placed in &placed {
        if Some(&placed.column.sort_by()) == sorted_by {
            sorted_span = Some(match sorted_span {
                Some((x0, x1)) => (x0.min(placed.x), x1.max(placed.x + placed.w)),
                None => (placed.x, placed.x + placed.w),
            });
        }
    }
    // The frame's fill under everything (the draft's `.squad-scroll`:
    // extreme fill, the stroke edge last, the panels' radius).
    let radius = ui.visuals().widgets.noninteractive.corner_radius;
    ui.painter()
        .rect_filled(table, radius, ui.visuals().extreme_bg_color);
    // Where the scroll area puts its content's top left, and the rows it
    // shows, for the bands' own draw. Not the area's offset: egui moves the
    // content by whole pixels, so bands drawn at an offset with a fraction
    // would shift against the cells while the table scrolls.
    let mut content_min = egui::Pos2::ZERO;
    let mut shown_rows = 0..0usize;
    let table_model = TableModel {
        team,
        placed: &placed,
        columns: &cols,
        rows: &rows,
        marks,
    };
    // An outside selection became the cells apart above, or cells are
    // selected apart already: the players selected together and the
    // selected player follow the cells each draw, so a Show change that
    // hides a cell selected apart takes its player out of the group.
    // A team's own row, which the Team selector selects, gives way to
    // the active cell's player the same way.
    if followed || !selection.cell.apart.is_empty() {
        sync_selection(&table_model, selection);
    }
    let table_id = take_keyboard(ui, table, keys_free && !rows.is_empty());
    let field = egui::Id::unique(TYPING_FIELD);
    let list = egui::Id::unique(PICK_LIST);
    let has_list = |column: usize| {
        let column = columns::at(&cols, column);
        column.is_some_and(|column| !column.choices(file.version()).is_empty())
    };
    // Enter with cells apart writes the typing and keeps them: the
    // active cell does not move while any is selected.
    let enter_kept =
        !selection.cell.apart.is_empty() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    let listed = !selection.cell.none
        && ui.input(|input| input.key_pressed(egui::Key::Enter))
        && ui.memory(|memory| memory.focused()) == Some(table_id)
        && has_list(selection.cell.column)
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    if listed {
        egui::Popup::open_id(ui.ctx(), list);
    }
    let mut reveal = listed || ((followed || follow) && !rows.is_empty());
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
            moved = move_active(&table_model, active_row, step, selection);
        }
    }
    reveal |= moved;
    // A key may have moved the active cell: its row is found again.
    let active_row = if moved {
        rows.iter()
            .position(|row| row.slot == selection.cell.slot)
            .unwrap_or(active_row)
    } else {
        active_row
    };
    // The frame's selection, taken once before the cells and the frozen
    // band draw: a press during the draw shows from the next frame.
    let none = selection.cell.none;
    let picked_cells = if none {
        Vec::new()
    } else {
        selected_cells(&rows, selection.cell, active_row, &cols)
    };
    let selected: HashSet<(usize, usize)> = picked_cells.iter().copied().collect();
    let picked_rows = if none {
        None
    } else {
        group_rows(&picked_cells, active_row, !selection.cell.apart.is_empty())
    };
    let active_column = selection.cell.column;
    if !none
        && ui.memory(|memory| memory.focused()) == Some(table_id)
        && let Some(at) = selection.cell.column.checked_sub(1)
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space))
    {
        let cells = cells_for(team_id, &rows, &cols, &picked_cells);
        edits.extend(flip(&cols[at], &rows[active_row], cells));
    }
    if !none && let Some(text) = first_typed(ui, table_id) {
        *selection.typing = Some(Typing {
            text,
            cells: cells_for(team_id, &rows, &cols, &picked_cells),
        });
        // The state the last typing left would put the caret where it was.
        egui::text_edit::TextEditState::default().store(ui.ctx(), field);
        ui.memory_mut(|memory| memory.request_focus(field));
        reveal = true;
    }
    // The sort a heading's click changes this draw takes effect on the
    // next: the block ends with the active cell alone, the cells apart
    // kept each in its column.
    let sort_before = selection.sort.clone();
    let mut box_pressed = None;
    let output = {
        let mut table_ui = ui.new_child(egui::UiBuilder::new().max_rect(table));
        // A solid bar's track paints the extreme fill in at full
        // opacity: the draft's bar has no track (as the list's bars).
        table_ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
        table_ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::both()
            .id_salt(("save_editor_squad", generation))
            .auto_shrink([false, false])
            .show_viewport(&mut table_ui, |ui, viewport| {
                ui.set_min_size(content);
                content_min = ui.max_rect().min;
                if let Some((x0, x1)) = sorted_span {
                    let origin = ui.max_rect().min;
                    let rect = egui::Rect::from_min_max(
                        origin + egui::vec2(x0, heading_height),
                        origin + egui::vec2(x1, content.y),
                    );
                    ui.painter().rect_filled(rect, 0.0, tint);
                }
                (shown_rows, box_pressed) = cells(
                    ui,
                    viewport,
                    &table_model,
                    heading_height,
                    (&selected, active_row, active_column, !none),
                    list,
                    selection,
                );
                if reveal {
                    // The cell's rect grown left and up past the frozen
                    // span and the headings, so showing it whole lands
                    // it right of them; Pos, frozen, asks only after its
                    // row — a sliver inside the safe zone scrolls no x.
                    let origin = ui.max_rect().min;
                    let (x0, x1) = if selection.cell.column == 0 {
                        let safe = viewport.min.x + FROZEN;
                        (safe, safe)
                    } else {
                        let placed = &table_model.placed[selection.cell.column - 1];
                        (placed.x - FROZEN, placed.x + placed.w)
                    };
                    let y0 = active_row as f32 * ROW_HEIGHT;
                    let y1 = heading_height + (active_row as f32 + 1.0) * ROW_HEIGHT;
                    ui.scroll_to_rect_animation(
                        egui::Rect::from_min_max(
                            origin + egui::vec2(x0, y0),
                            origin + egui::vec2(x1, y1),
                        ),
                        None,
                        egui::style::ScrollAnimation::none(),
                    );
                }
            })
    };
    // The press either moved the selection to the box's cell or, on a
    // selected card's box, kept it; the cells a box click flips are read
    // as the press left them.
    if let Some((row, column)) = box_pressed {
        let active_row = rows
            .iter()
            .position(|row| row.slot == selection.cell.slot)
            .unwrap_or(row);
        let cells = selected_cells(&rows, selection.cell, active_row, &cols);
        let cells = cells_for(team_id, &rows, &cols, &cells);
        edits.extend(flip(&cols[column - 1], &rows[row], cells));
    }
    let inner = output.inner_rect;
    let shown_offset = inner.min - content_min;
    let visuals = ui.visuals().clone();
    // The bands over the scrolled cells (the draft's sticky cells' own
    // backgrounds): the heading rows' panel fill, the frozen columns'
    // cell fill — the corner is part of the heading band's.
    let head_band = egui::Rect::from_min_max(
        inner.min,
        egui::pos2(inner.max.x, inner.min.y + heading_height),
    );
    // The table ends at its last column, when the frame is wider.
    let columns_right = (inner.min.x + content.x - shown_offset.x).min(inner.max.x);
    ui.painter()
        .rect_filled(head_band.with_max_x(columns_right), 0.0, visuals.panel_fill);
    let frozen_band = egui::Rect::from_min_max(
        egui::pos2(inner.min.x, inner.min.y + heading_height),
        egui::pos2(inner.min.x + FROZEN, inner.max.y),
    );
    ui.painter()
        .rect_filled(frozen_band, 0.0, visuals.extreme_bg_color);
    // The edges are cell borders in the draft: they end at the last
    // row's bottom, not the frame's, when the rows end above it.
    let rows_bottom = (inner.min.y + content.y - shown_offset.y).min(inner.max.y);
    if empty_press(ui, inner, columns_right, rows_bottom) {
        egui::Popup::close_id(ui.ctx(), list);
        selection.cell.apart.clear();
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
        selection.cell.none = true;
        sync_selection(&table_model, selection);
    }
    // Pos's body tint when it is the sorted column, under its cells'
    // own fills and the selection's wash as the scrollable tint is.
    if sorted_pos {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(
                    inner.min.x + FROZEN - FROZEN_WIDTHS[2],
                    inner.min.y + heading_height,
                ),
                egui::pos2(inner.min.x + FROZEN, rows_bottom),
            ),
            0.0,
            tint,
        );
    }
    // The frozen cells' selection paint: a group row's # and Name filled,
    // the Pos cell washed or edged when column 0 is its selected or active
    // one. Painted here, under the grid lines and the frozen text.
    for index in shown_rows.clone() {
        let y = inner.min.y + heading_height + index as f32 * ROW_HEIGHT - shown_offset.y;
        let row_rect =
            egui::Rect::from_min_size(egui::pos2(inner.min.x, y), egui::vec2(FROZEN, ROW_HEIGHT))
                .intersect(frozen_band);
        if !row_rect.is_positive() {
            continue;
        }
        let row_picked = picked_rows
            .as_ref()
            .is_some_and(|rows| rows.contains(&index));
        if row_picked {
            let number = egui::Rect::from_min_size(
                row_rect.min,
                egui::vec2(FROZEN_WIDTHS[0], row_rect.height()),
            );
            let name = egui::Rect::from_min_max(
                egui::pos2(inner.min.x + FROZEN_WIDTHS[0], row_rect.min.y),
                egui::pos2(
                    inner.min.x + FROZEN_WIDTHS[0] + FROZEN_WIDTHS[1],
                    row_rect.max.y,
                ),
            );
            ui.painter()
                .rect_filled(number, 0.0, visuals.selection.bg_fill);
            ui.painter()
                .rect_filled(name, 0.0, visuals.selection.bg_fill);
        }
        let position = egui::Rect::from_min_max(
            egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], row_rect.min.y),
            egui::pos2(inner.min.x + FROZEN, row_rect.max.y),
        );
        paint_selection(
            ui,
            position,
            selected.contains(&(index, 0)),
            !none && index == active_row && active_column == 0,
        );
    }
    // The groups' column runs, for the `gstart` edges and the row's
    // headings.
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (c, column) in placed.iter().enumerate() {
        match runs.last_mut() {
            Some((_, last)) if placed[*last].column.group == column.column.group => *last = c,
            _ => runs.push((c, c)),
        }
    }
    // The lines: every cell's bottom edge in the rows' `faint` (the
    // draft's `border-bottom`), a group's first column's left edge and
    // the frozen columns' right edge in the frame's `stroke`.
    let faint = egui::Stroke::new(1.0, palette(&visuals).faint_fill);
    let edge = visuals.widgets.noninteractive.bg_stroke;
    ui.painter().hline(
        inner.min.x..=columns_right,
        inner.min.y + GROUP_HEIGHT,
        faint,
    );
    ui.painter().hline(
        inner.min.x..=columns_right,
        inner.min.y + heading_height,
        faint,
    );
    for index in shown_rows.clone() {
        let y = inner.min.y + heading_height + (index + 1) as f32 * ROW_HEIGHT - shown_offset.y;
        if y > inner.min.y + heading_height && y <= inner.max.y {
            ui.painter().hline(inner.min.x..=columns_right, y, faint);
        }
    }
    for &(first, _) in &runs {
        let x = inner.min.x + placed[first].x - shown_offset.x;
        if x >= inner.min.x + FROZEN {
            ui.painter().vline(x, inner.min.y..=rows_bottom, edge);
        }
    }
    // The frozen columns' right edge, from the column headings' row
    // down: the group row's corner cell carries none.
    ui.painter().vline(
        inner.min.x + FROZEN,
        inner.min.y + GROUP_HEIGHT..=rows_bottom,
        edge,
    );
    // The corner headings (the draft's `.sqheads` `fz` ths): `#` and
    // `Pos` centred in their cells, `Name` at its padding.
    let head_top = inner.min.y + GROUP_HEIGHT;
    heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 0)),
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x, head_top),
            egui::vec2(FROZEN_WIDTHS[0], head_height),
        ),
        "#",
        false,
        true,
        None,
    );
    heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 1)),
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN_WIDTHS[0], head_top),
            egui::vec2(FROZEN_WIDTHS[1], head_height),
        ),
        info_strip::NAME_LABEL,
        false,
        false,
        None,
    );
    sortable_heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 2)),
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], head_top),
            egui::vec2(FROZEN_WIDTHS[2], head_height),
        ),
        ("Pos", "Registered position"),
        HeadingDir::Centred,
        SortBy::Position,
        selection.sort,
    );
    // The scrollable columns' headings and the group row's labels, in a
    // child clipped to right of the frozen columns.
    let mut head_ui = ui.new_child(egui::UiBuilder::new().max_rect(head_band));
    head_ui.shrink_clip_rect(egui::Rect::from_min_max(
        egui::pos2(inner.min.x + FROZEN, head_band.min.y),
        head_band.max,
    ));
    let body = egui::TextStyle::Body.resolve(ui.style());
    for (first, last) in runs {
        let left = inner.min.x + placed[first].x - shown_offset.x;
        let right = inner.min.x + placed[last].x + placed[last].w - shown_offset.x;
        let title = placed[first].column.group.title();
        let title_w = ui
            .painter()
            .layout_no_wrap(title.to_owned(), body.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x;
        // The name sticks beside the frozen columns while its group is
        // partly in view (the draft's `.gname`), and cannot leave its
        // columns' span.
        let x = (left + CELL_PAD)
            .max(inner.min.x + FROZEN + CELL_PAD)
            .min(right - CELL_PAD - title_w);
        if x + title_w > inner.min.x + FROZEN && x < inner.max.x {
            head_ui.put(
                egui::Rect::from_min_size(
                    egui::pos2(x, inner.min.y),
                    egui::vec2(title_w, GROUP_HEIGHT),
                ),
                egui::Label::new(egui::RichText::new(title).color(visuals.strong_text_color()))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        if matches!(placed[first].column.group, Group::Held) {
            // The cards-held run's one heading, `Cards held`, across the
            // run's part in view — its text at the left, beside the
            // frozen columns while the run is partly scrolled, its
            // triangle centred over that part.
            let vis_left = left.max(inner.min.x + FROZEN);
            let vis_right = right.min(inner.max.x);
            if vis_right > vis_left {
                sortable_heading(
                    &head_ui,
                    head_ui.scope_id().with(("squad held heading", first)),
                    egui::Rect::from_min_max(
                        egui::pos2(vis_left, head_top),
                        egui::pos2(vis_right, head_top + head_height),
                    ),
                    (columns::HELD_HEADING, columns::HELD_HEADING),
                    HeadingDir::Left,
                    SortBy::Held,
                    selection.sort,
                );
            }
            continue;
        }
        for (at, placed) in placed[first..=last].iter().enumerate() {
            if !placed.in_view(shown_offset.x, inner.width()) {
                continue;
            }
            let x = inner.min.x + placed.x - shown_offset.x;
            // A position's heading is its code, read across; every other
            // column's reads upwards (the draft's `.rot`).
            sortable_heading(
                &head_ui,
                head_ui
                    .scope_id()
                    .with(("squad column heading", first + at)),
                egui::Rect::from_min_size(
                    egui::pos2(x, head_top),
                    egui::vec2(placed.w, head_height),
                ),
                (&placed.column.heading, &placed.column.name),
                if placed.column.reads_up() {
                    HeadingDir::Up
                } else {
                    HeadingDir::Centred
                },
                placed.column.sort_by(),
                selection.sort,
            );
        }
    }
    // A sort a heading's click changed takes effect on the next draw:
    // the block ends with the active cell alone, the cells apart kept
    // each in its column, and the players selected together follow the
    // cells that remain.
    if *selection.sort != sort_before {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
        sync_selection(&table_model, selection);
    }
    // The frozen columns' cells, in a child clipped to their band: the
    // place in the weak colour, the name's colour codes drawn and
    // truncated (the draft's `.fz1`), the registered position's code.
    let gesture_ctx = GestureCtx {
        table: &table_model,
        offset: shown_offset,
        heading_height,
        selected: &selected,
        list,
    };
    let mut frozen_ui = ui.new_child(egui::UiBuilder::new().max_rect(frozen_band));
    frozen_ui.shrink_clip_rect(frozen_band);
    for (index, row) in rows
        .iter()
        .enumerate()
        .take(shown_rows.end)
        .skip(shown_rows.start)
    {
        let y = inner.min.y + heading_height + index as f32 * ROW_HEIGHT - shown_offset.y;
        let row_marks = table_model.marks.map(|source| source.row(row.slot));
        let name_mark = row_marks.and_then(|marks| {
            live_marks::field_mark(&marks, |kind| columns::name_carries(kind, row, &cols))
        });
        let pos_mark =
            row_marks.and_then(|marks| live_marks::field_mark(&marks, columns::pos_carries));
        frozen_ui.put(
            egui::Rect::from_min_size(
                egui::pos2(inner.min.x, y),
                egui::vec2(FROZEN_WIDTHS[0], ROW_HEIGHT),
            ),
            egui::Label::new(egui::RichText::new(player_list::roster_place(row.slot)).weak())
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        let name_cell = egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN_WIDTHS[0], y),
            egui::vec2(FROZEN_WIDTHS[1], ROW_HEIGHT),
        );
        paint_cell_mark(&mut frozen_ui, name_cell, name_mark, true);
        let mut name = egui::text::LayoutJob::default();
        match row.player {
            Some(player) => append_name(&mut name, &player.name, &body),
            None => name.append("?", 0.0, plain_format(body.clone())),
        }
        put_left(
            &mut frozen_ui,
            egui::Rect::from_min_size(
                egui::pos2(inner.min.x + FROZEN_WIDTHS[0] + CELL_PAD, y),
                egui::vec2(FROZEN_WIDTHS[1] - 2.0 * CELL_PAD, ROW_HEIGHT),
            ),
            egui::Label::new(name).truncate(),
        );
        let pos_cell = egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], y),
            egui::vec2(FROZEN_WIDTHS[2], ROW_HEIGHT),
        );
        paint_cell_mark(&mut frozen_ui, pos_cell, pos_mark, false);
        // A medal player's registered position: his tier's outline inside
        // the cell's edge, clear of the line under the row (the draft's
        // `td.medal::after`), indexed by roster slot — a sort reorders
        // the rows, not the slots.
        if let Some(medal) = medals
            .and_then(|marks| marks.get(usize::from(row.slot)))
            .copied()
            .flatten()
        {
            frozen_ui.painter().rect_stroke(
                egui::Rect::from_min_max(
                    pos_cell.min + egui::vec2(1.0, 1.0),
                    pos_cell.max - egui::vec2(1.0, 2.0),
                ),
                ui.visuals().widgets.noninteractive.corner_radius,
                egui::Stroke::new(1.5, medal.colour(palette(ui.visuals()))),
                egui::StrokeKind::Inside,
            );
        }
        let typed_over =
            index == active_row && selection.cell.column == 0 && selection.typing.is_some();
        if !typed_over {
            frozen_ui.put(
                pos_cell,
                egui::Label::new(columns::position(row)).wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        // The frozen span's one hit region per row, made after its Labels
        // so they do not take the click. # and Name press the row in the
        // active column; the Pos cell's own span presses column 0.
        let hit =
            egui::Rect::from_min_size(egui::pos2(inner.min.x, y), egui::vec2(FROZEN, ROW_HEIGHT))
                .intersect(frozen_band);
        if hit.is_positive() {
            let response = frozen_ui.interact(
                hit,
                frozen_ui
                    .scope_id()
                    .with(("squad frozen row", team.id, row.slot)),
                egui::Sense::click_and_drag(),
            );
            let tip = response.hover_pos().and_then(|pos| {
                let marks = table_model.marks?.row(row.slot);
                if pos.x >= inner.min.x + FROZEN - FROZEN_WIDTHS[2] {
                    live_marks::field_mark(&marks, columns::pos_carries)
                } else if pos.x >= inner.min.x + FROZEN_WIDTHS[0]
                    && pos.x < inner.min.x + FROZEN_WIDTHS[0] + FROZEN_WIDTHS[1]
                {
                    live_marks::field_mark(&marks, |kind| columns::name_carries(kind, row, &cols))
                } else {
                    None
                }
                .map(|mark| mark.tooltip)
            });
            let response = match tip {
                Some(tip) => response.on_hover_text(tip),
                None => response,
            };
            let pos = response.interact_pointer_pos().map(|pos| {
                egui::pos2(
                    pos.x - inner.min.x + shown_offset.x,
                    pos.y - inner.min.y + shown_offset.y,
                )
            });
            gesture(ui, &response, pos, Some(index), &gesture_ctx, selection);
        }
    }
    ui.painter().rect_stroke(
        table,
        radius,
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    // The active cell, where text is typed and the list opens.
    let Some(active) = rows.iter().position(|row| row.slot == selection.cell.slot) else {
        return edits;
    };
    selection.cell.covered = covered_slots(&rows, selection.cell, active);
    let (x, width, band) = match selection.cell.column.checked_sub(1) {
        Some(at) => (
            placed[at].x - shown_offset.x,
            placed[at].w,
            frozen_band
                .with_min_x(frozen_band.max.x)
                .with_max_x(inner.max.x),
        ),
        None => (FROZEN - FROZEN_WIDTHS[2], FROZEN_WIDTHS[2], frozen_band),
    };
    let y = heading_height + active as f32 * ROW_HEIGHT - shown_offset.y;
    let rect =
        egui::Rect::from_min_size(inner.min + egui::vec2(x, y), egui::vec2(width, ROW_HEIGHT));
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    cell_ui.shrink_clip_rect(band);
    let double_clicked = cell_ui.rect_contains_pointer(rect)
        && ui.input(|input| {
            let pointer = &input.pointer;
            input.modifiers.is_none() && pointer.button_double_clicked(egui::PointerButton::Primary)
        });
    if double_clicked && has_list(selection.cell.column) {
        egui::Popup::open_id(ui.ctx(), list);
    }
    if egui::Popup::is_id_open(ui.ctx(), list)
        && let Some(column) = columns::at(&cols, selection.cell.column)
        && let Cell::Text(own) = column.cell(&rows[active])
    {
        let texts: Vec<String> = column
            .choices(file.version())
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let marked = texts.iter().position(|text| *text == own);
        if let Some(text) = lists::show(ui, list, rect, &texts, marked) {
            let cells = selected_cells(&rows, selection.cell, active, &cols);
            let cells = cells_for(team_id, &rows, &cols, &cells);
            edits.push(Edit::Typed(Typing { text, cells }));
        }
    }
    // The active cell as the field text is typed in (the draft's
    // `td.typing`). It is drawn even where the scroll hides the cell: the
    // keyboard leaves a field that is not.
    if let Some(typing) = selection.typing.as_mut() {
        cell_ui.put(
            rect,
            egui::TextEdit::singleline(&mut typing.text)
                .id(field)
                .text_color(visuals.strong_text_color())
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 0)))
                .align(egui::Align2::LEFT_CENTER)
                .min_size(rect.size()),
        );
    }
    edits
}

/// Draws `add_box`, a card's checkbox or the captain's radio, in the middle
/// of its cell, `rect`. Its room is the box's alone: egui gives an unlabelled
/// one more width than its box, and centres that in a whole cell.
fn box_ui(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    add_box: impl FnOnce(&mut egui::Ui) -> egui::Response,
) {
    let side = egui::Vec2::splat(BOX_SIDE);
    let rect = egui::Rect::from_center_size(rect.center(), side);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().icon_width = BOX_SIDE;
        ui.spacing_mut().interact_size = side;
        add_box(ui);
    });
}

/// The edit a press on the box of `row`'s cell in `column`, or Space there,
/// makes: the cards of `cells` set to the opposite of the cell's, or the
/// row's player made the captain. `None` on a cell with no box.
fn flip(column: &columns::Column, row: &RowRead, cells: Cells) -> Option<Edit> {
    match column.cell(row) {
        Cell::Check(on) => Some(Edit::Cards { cells, on: !on }),
        Cell::Radio(_) => Some(Edit::Captain {
            team_id: row.team.id,
            slot: row.slot,
        }),
        _ => None,
    }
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

/// `label` at `rect`'s left edge, centred in its height (the draft's
/// `.fz1` `text-align: left`). Not `ui.put`: it centres the widget in
/// the rect whatever the label's `halign`.
fn put_left(ui: &mut egui::Ui, rect: egui::Rect, label: egui::Label) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| ui.add(label),
    );
}

/// The body cells in view (the draft's `tbody`): the rows the viewport
/// covers and, of the scrollable columns, those it shows right of the
/// frozen columns; every cell a widget AccessKit reads. `selected` is the
/// frame's set of selected `(row, column)` cells, `active_row` and
/// `active_column` its active cell's — all taken before the draw, so a
/// press during it shows from the next frame. Returns the rows drawn,
/// for the frozen band's own, and what `gesture` returned.
fn cells(
    ui: &mut egui::Ui,
    viewport: egui::Rect,
    table: &TableModel,
    heading_height: f32,
    (selected, active_row, active_column, active_drawn): (
        &HashSet<(usize, usize)>,
        usize,
        usize,
        bool,
    ),
    list: egui::Id,
    selection: &mut SelectionState,
) -> (std::ops::Range<usize>, Option<(usize, usize)>) {
    let first = first_row(viewport.min.y);
    let last = last_row(viewport.max.y, table.rows.len(), heading_height);
    let origin = ui.max_rect().min;
    // `origin` moves with the scroll; adding the offset back gives the
    // body top in screen coordinates, under the heading band.
    let body_top = origin.y + viewport.min.y + heading_height;
    let mut box_pressed = None;
    let gesture_ctx = GestureCtx {
        table,
        offset: viewport.min.to_vec2(),
        heading_height,
        selected,
        list,
    };
    let content_w = table
        .placed
        .last()
        .map_or(FROZEN, |placed| placed.x + placed.w);
    for (index, row) in table.rows.iter().enumerate().take(last).skip(first) {
        let top = origin.y + heading_height + index as f32 * ROW_HEIGHT;
        let row_marks = table.marks.map(|source| source.row(row.slot));
        for (at, placed) in table.placed.iter().enumerate() {
            if !placed.in_view(viewport.min.x, viewport.width()) {
                continue;
            }
            let rect = egui::Rect::from_min_size(
                egui::pos2(origin.x + placed.x, top),
                egui::vec2(placed.w, ROW_HEIGHT),
            );
            let column = at + 1;
            let washed = selected.contains(&(index, column));
            let active = active_drawn && index == active_row && column == active_column;
            let mark = row_marks.and_then(|marks| {
                live_marks::field_mark(&marks, |kind| placed.column.carries(kind, row))
            });
            if active && selection.typing.is_some() {
                paint_selection(ui, rect, washed, active);
                paint_cell_mark(ui, rect, mark, false);
                continue;
            }
            // An id of the cell's own. Ids counted from the first column drawn
            // change on every cell once a scroll takes a column out of view, and
            // Windows' accessibility then reads the whole table as new, which
            // took about two frames' time as each scroll began. `push_id`
            // counts too. The scope has the cell's rect: without one it would
            // take room of its own and the table would scroll past its end.
            let cell_id = ui.scope_id().with(("squad cell", row.slot, at));
            let cell_scope = egui::UiBuilder::new().scope_id(cell_id).max_rect(rect);
            ui.scope_builder(cell_scope, |ui| match placed.column.cell(row) {
                Cell::Text(text) => {
                    paint_selection(ui, rect, washed, active);
                    paint_cell_mark(ui, rect, mark, false);
                    ui.put(
                        rect,
                        egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                Cell::Radio(on) => {
                    paint_selection(ui, rect, washed, active);
                    box_ui(ui, rect, |ui| radio(ui, on, ""));
                }
                // A and B filled as the positions grid fills its chosen
                // letter; C, which that grid fills grey, unfilled and weak
                // here (the draft's `td.rc`), so the playable positions
                // stand out in a column of letters.
                Cell::Rating(stored) => {
                    let (fill, color) = match stored {
                        1 | 2 => {
                            let (fill, text) = abilities::rating_colors(ui, stored);
                            (Some(fill), text)
                        }
                        _ => (None, ui.visuals().weak_text_color()),
                    };
                    if let Some(fill) = fill {
                        ui.painter().rect_filled(rect, 0.0, fill);
                    }
                    paint_selection(ui, rect, washed, active);
                    paint_cell_mark(ui, rect, mark, false);
                    ui.put(
                        rect,
                        egui::Label::new(
                            egui::RichText::new(columns::rating_letter(stored)).color(color),
                        )
                        .wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                Cell::Check(on) => {
                    paint_selection(ui, rect, washed, active);
                    paint_cell_mark(ui, rect, mark, false);
                    let mut on = on;
                    box_ui(ui, rect, |ui| checkbox_without_text(ui, &mut on));
                }
                Cell::Held { card, .. } => {
                    paint_selection(ui, rect, washed, active);
                    if let Some(card) = card {
                        // The draft's `.chip`: the cell's 2-point pad, the
                        // faint fill and frame stroke at the theme's
                        // radius, the text 5 in from the chip's edge. An
                        // empty place draws nothing.
                        let chip = rect.shrink(HELD_PAD);
                        let radius = ui.visuals().widgets.noninteractive.corner_radius;
                        ui.painter()
                            .rect_filled(chip, radius, palette(ui.visuals()).faint_fill);
                        ui.painter().rect_stroke(
                            chip,
                            radius,
                            egui::Stroke::new(
                                1.0,
                                ui.visuals().widgets.noninteractive.bg_stroke.color,
                            ),
                            egui::StrokeKind::Inside,
                        );
                        // Over the chip's fill, which would hide it.
                        paint_cell_mark(ui, rect, mark, false);
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(egui::Rect::from_min_max(
                                    egui::pos2(chip.min.x + CHIP_TEXT_PAD, chip.min.y),
                                    egui::pos2(chip.max.x - 1.0, chip.max.y),
                                ))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                ui.add(
                                    egui::Label::new(card).wrap_mode(egui::TextWrapMode::Extend),
                                );
                            },
                        );
                    }
                }
            });
        }
        // One hit region per row over the scrollable columns, not one
        // widget per cell; the pointer's x names the column. It is made
        // after the cells so their selectable Labels do not take the click.
        // The part under the frozen headings is no hit: the band covers it.
        let hit = egui::Rect::from_min_max(
            egui::pos2(origin.x + FROZEN, top.max(body_top)),
            egui::pos2(origin.x + content_w, top + ROW_HEIGHT),
        );
        if hit.is_positive() {
            let response = ui.interact(
                hit,
                ui.scope_id()
                    .with(("squad scroll row", table.team.id, row.slot)),
                egui::Sense::click_and_drag(),
            );
            let tip = response.hover_pos().and_then(|pos| {
                let x = pos.x - origin.x;
                let column = table
                    .placed
                    .iter()
                    .find(|placed| x >= placed.x && x < placed.x + placed.w)?;
                // A Cards Short chip names its card's full name on
                // hover, the cell's mark lines under it as ever.
                let full = match column.column.cell {
                    CellRead::Held { .. } => match column.column.cell(row) {
                        Cell::Held {
                            full: Some(full), ..
                        } => Some(full),
                        _ => None,
                    },
                    _ => None,
                };
                let mark = table.marks.and_then(|source| {
                    live_marks::field_mark(&source.row(row.slot), |kind| {
                        column.column.carries(kind, row)
                    })
                    .map(|mark| mark.tooltip)
                });
                match (full, mark) {
                    (Some(full), Some(mark)) => Some(format!("{full}\n{mark}")),
                    (Some(full), None) => Some(full),
                    (None, mark) => mark,
                }
            });
            let response = match tip {
                Some(tip) => response.on_hover_text(tip),
                None => response,
            };
            let pos = response
                .interact_pointer_pos()
                .map(|pos| egui::pos2(pos.x - origin.x, pos.y - origin.y));
            let pressed = gesture(ui, &response, pos, None, &gesture_ctx, selection);
            box_pressed = box_pressed.or(pressed);
        }
    }
    (first..last, box_pressed)
}

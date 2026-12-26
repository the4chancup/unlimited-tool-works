//! The Squad screen's table (the draft's `squadTable`): one `ScrollArea`
//! scrolling both ways over the table's whole size, drawing only the
//! rows and columns in view from the column model (`columns`), the
//! frozen columns and the two heading rows painted over it at its
//! offset so they stay where they are.

use std::collections::HashSet;

use pes_savefile::EditFile;
use pes_savefile::model::TeamEntry;
use pes_version::PesVersion;
use studio_core::theme::palette;
use studio_core::widgets::{checkbox_without_text, radio};
use team_widgets::names::{append_name, plain_format};
use team_widgets::tactics::Medal;

use crate::session::Session;
use crate::view::{Selection, abilities, live_marks, player_list};

use super::bands::{
    Bands, Frozen, paint_bands, paint_frozen_selection, paint_lines, paint_pos_tint, sort_tint,
};
use super::block::{
    GestureCtx, cells_for, covered_slots, empty_press, gesture, group_rows, move_active, move_step,
    selected_cells, sync_selection, take_keyboard,
};
use super::columns::{self, Cell, CellRead, RowRead};
use super::headings::{HEADING_ACROSS_PAD, HEADING_UP_PAD, column_headings, corner_headings};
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
pub(super) const GROUP_HEIGHT: f32 = 18.0;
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
    pub(super) fn in_view(&self, offset_x: f32, view_w: f32) -> bool {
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

impl TableModel<'_> {
    /// The whole table's width, the frozen columns' span included.
    fn width(&self) -> f32 {
        self.placed
            .last()
            .map_or(FROZEN, |placed| placed.x + placed.w)
    }
}

/// A selected cell's wash and the active cell's edge (the draft's
/// `td.insel` and `td.active`), painted over the cell's own fill and
/// under its text.
pub(super) fn paint_selection(ui: &egui::Ui, rect: egui::Rect, selected: bool, active: bool) {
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
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &Session,
    draw: TableDraw<'_>,
    selection: &mut SelectionState,
) -> Vec<Edit> {
    let file = session.file();
    let Some(team) = file.team(draw.team_id) else {
        return Vec::new();
    };
    // The cells' slots are this team's roster slots, so a roster trade
    // can remap them (`following_selection`).
    selection.cell.team = Some(draw.team_id);
    let (rows, cols) = rows_and_columns(file, team, draw.shown, selection.sort.as_ref());
    let settled = settle_cell(draw.team_id, &rows, &cols, selection);
    let (widths, head_height) = widths(ui, session, draw.shown, draw.team_id, &cols, &rows);
    // The heading band: the group row over the column headings' row.
    let heading_height = GROUP_HEIGHT + head_height;
    let placed = place_columns(&cols, &widths);
    // The frame's fill under everything (the draft's `.squad-scroll`:
    // extreme fill, the stroke edge last, the panels' radius).
    let radius = ui.visuals().widgets.noninteractive.corner_radius;
    ui.painter()
        .rect_filled(draw.table, radius, ui.visuals().extreme_bg_color);
    let table = TableModel {
        team,
        placed: &placed,
        columns: &cols,
        rows: &rows,
        marks: draw.marks,
    };
    // An outside selection became the cells apart above, or cells are
    // selected apart already: the players selected together and the
    // selected player follow the cells each draw, so a Show change that
    // hides a cell selected apart takes its player out of the group.
    // A team's own row, which the Team selector selects, gives way to
    // the active cell's player the same way.
    if settled.followed || !selection.cell.apart.is_empty() {
        sync_selection(&table, selection);
    }
    let Keys {
        mut edits,
        reveal,
        picked,
    } = take_keys(ui, &draw, file.version(), &table, &settled, selection);
    // The sort a heading's click changes this draw takes effect on the
    // next: the block ends with the active cell alone, the cells apart
    // kept each in its column.
    let sort_before = selection.sort.clone();
    let Scrolled {
        bands,
        shown_rows,
        box_pressed,
    } = scroll_cells(
        ui,
        &draw,
        &table,
        heading_height,
        &picked,
        reveal,
        selection,
    );
    if let Some(pressed) = box_pressed {
        edits.extend(press_box(&table, pressed, selection.cell));
    }
    paint_bands(ui, &bands);
    clear_on_empty_press(ui, &bands, &table, selection);
    let sorted_by = selection.sort.as_ref().map(|sort| &sort.by);
    if sorted_by == Some(&SortBy::Position) {
        paint_pos_tint(ui, &bands);
    }
    paint_frozen_selection(ui, &bands, shown_rows.clone(), &picked);
    let runs = group_runs(&placed);
    paint_lines(ui, &bands, shown_rows.clone(), &placed, &runs);
    corner_headings(ui, &bands, selection.sort);
    column_headings(ui, &bands, &placed, &runs, selection.sort);
    // A sort a heading's click changed takes effect on the next draw:
    // the block ends with the active cell alone, the cells apart kept
    // each in its column, and the players selected together follow the
    // cells that remain.
    if *selection.sort != sort_before {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
        sync_selection(&table, selection);
    }
    frozen_cells(
        ui,
        &bands,
        &table,
        draw.medals,
        shown_rows,
        &picked,
        selection,
    );
    ui.painter().rect_stroke(
        draw.table,
        radius,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    edits.extend(active_cell(ui, file.version(), &bands, &table, selection));
    edits
}

/// What `settle_cell` found.
struct Settled {
    /// The active cell's row in the table's order.
    active_row: usize,
    /// The cell went to the selected player's row, for a selection made
    /// outside the table.
    followed: bool,
    /// The table must scroll to show the cell.
    reveal: bool,
}

/// Puts the active cell and its block where this draw's `rows` and `cols`
/// have them, before anything reads them: back inside a smaller table, on
/// the player selected outside it, and the block ended when it would cover
/// other players.
fn settle_cell(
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
    let anchor_held = rows
        .iter()
        .any(|row| row.slot == selection.cell.anchor.slot);
    // An edit or an undo can move the rows of a sorted table. A block that
    // would now cover other players ends with the active cell alone, or the
    // next edit would reach players nobody selected.
    let covers_others = covered_slots(rows, selection.cell, active_row) != selection.cell.covered;
    if alone || !anchor_held || covers_others {
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
    }
    Settled {
        active_row,
        followed,
        reveal: (followed || follow) && !rows.is_empty(),
    }
}

/// The scrollable columns laid out: each one's left edge in content
/// coordinates, the first where the frozen ones end.
fn place_columns<'a>(cols: &'a [columns::Column], widths: &[f32]) -> Vec<Placed<'a>> {
    let mut placed = Vec::with_capacity(cols.len());
    let mut x = FROZEN;
    for (column, &w) in cols.iter().zip(widths) {
        placed.push(Placed { column, x, w });
        x += w;
    }
    placed
}

/// The sorted columns' span in content coordinates: every cards-held
/// column shares the one sort, so the tint spans the whole run. `None`
/// when no scrollable column is sorted.
fn sorted_span(placed: &[Placed], sort: Option<&Sort>) -> Option<(f32, f32)> {
    let by = &sort?.by;
    let mut span: Option<(f32, f32)> = None;
    for placed in placed {
        if placed.column.sort_by() == *by {
            span = Some(match span {
                Some((x0, x1)) => (x0.min(placed.x), x1.max(placed.x + placed.w)),
                None => (placed.x, placed.x + placed.w),
            });
        }
    }
    span
}

/// The groups' column runs, each its first and last index in `placed`, for
/// the `gstart` edges and the row's headings.
pub(super) fn group_runs(placed: &[Placed]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (c, column) in placed.iter().enumerate() {
        match runs.last_mut() {
            Some((_, last)) if placed[*last].column.group == column.column.group => *last = c,
            _ => runs.push((c, c)),
        }
    }
    runs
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
    active_row: usize,
}

/// What `take_keys` read.
struct Keys {
    /// The edits the keys make.
    edits: Vec<Edit>,
    /// The table must scroll to show the active cell.
    reveal: bool,
    /// The selection as the keys left it.
    picked: Picked,
}

/// Whether the cells of `column`, counted from Pos as 0, open a pick list.
fn has_list(version: PesVersion, cols: &[columns::Column], column: usize) -> bool {
    columns::at(cols, column).is_some_and(|column| !column.choices(version).is_empty())
}

/// This frame's keys: the ones that open the active cell's list, end the
/// typing, move the cell and flip its box, then the letter or digit that
/// begins a typing.
fn take_keys(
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
    reveal |= moved;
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

/// What `scroll_cells` drew.
struct Scrolled {
    /// Where the table's parts stand, for what is painted over the cells.
    bands: Bands,
    /// The rows drawn.
    shown_rows: std::ops::Range<usize>,
    /// The row and column of the cell whose box was pressed.
    box_pressed: Option<(usize, usize)>,
}

/// The scroll area over the whole table: the sorted columns' tint, the
/// cells in view over it and, with `reveal`, the scroll that shows the
/// active cell.
fn scroll_cells(
    ui: &mut egui::Ui,
    draw: &TableDraw,
    table: &TableModel,
    heading_height: f32,
    picked: &Picked,
    reveal: bool,
    selection: &mut SelectionState,
) -> Scrolled {
    let content = egui::vec2(
        table.width(),
        heading_height + table.rows.len() as f32 * ROW_HEIGHT,
    );
    let sorted = sorted_span(table.placed, selection.sort.as_ref());
    // Read before the area's own extreme fill is taken out.
    let tint = sort_tint(ui.visuals());
    let mut table_ui = ui.new_child(egui::UiBuilder::new().max_rect(draw.table));
    // A solid bar's track paints the extreme fill in at full
    // opacity: the draft's bar has no track (as the list's bars).
    table_ui.visuals_mut().extreme_bg_color = egui::Color32::TRANSPARENT;
    table_ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    let output = egui::ScrollArea::both()
        .id_salt(("save_editor_squad", draw.generation))
        .auto_shrink([false, false])
        .show_viewport(&mut table_ui, |ui, viewport| {
            ui.set_min_size(content);
            // Everything in here is placed from the content's top left, which
            // moves with the scroll.
            let origin = ui.max_rect().min;
            if let Some((x0, x1)) = sorted {
                let rect = egui::Rect::from_min_max(
                    origin + egui::vec2(x0, heading_height),
                    origin + egui::vec2(x1, content.y),
                );
                ui.painter().rect_filled(rect, 0.0, tint);
            }
            let (shown_rows, box_pressed) = cells(
                ui,
                viewport,
                table,
                heading_height,
                picked,
                egui::Id::unique(PICK_LIST),
                selection,
            );
            if reveal {
                let column = selection.cell.column.checked_sub(1);
                let column = column.map(|at| &table.placed[at]);
                let rect = reveal_rect(column, picked.active_row, viewport.min.x, heading_height);
                ui.scroll_to_rect_animation(
                    rect.translate(origin.to_vec2()),
                    None,
                    egui::style::ScrollAnimation::none(),
                );
            }
            (origin, shown_rows, box_pressed)
        });
    let (content_min, shown_rows, box_pressed) = output.inner;
    Scrolled {
        bands: Bands::new(output.inner_rect, content_min, heading_height, content),
        shown_rows,
        box_pressed,
    }
}

/// The rect, in content coordinates, to scroll to so that the row
/// `active_row`'s cell in `column`, Pos's for `None`, shows whole. It is not
/// the cell's own: it grows left and up past the frozen span and the
/// headings, so showing it whole lands the cell right of them and under
/// them. Pos, frozen, asks only after its row: a sliver inside the safe zone
/// at the scroll's `offset_x` scrolls no x.
fn reveal_rect(
    column: Option<&Placed>,
    active_row: usize,
    offset_x: f32,
    heading_height: f32,
) -> egui::Rect {
    let (x0, x1) = match column {
        None => (offset_x + FROZEN, offset_x + FROZEN),
        Some(placed) => (placed.x - FROZEN, placed.x + placed.w),
    };
    let y0 = active_row as f32 * ROW_HEIGHT;
    let y1 = heading_height + (active_row as f32 + 1.0) * ROW_HEIGHT;
    egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
}

/// The edit a press on the box of the cell at `(row, column)` makes. The
/// press either moved the selection to the box's cell or, on a selected
/// card's box, kept it; the cells a box click flips are read as the press
/// left them.
fn press_box(table: &TableModel, (row, column): (usize, usize), cell: &ActiveCell) -> Option<Edit> {
    let (rows, cols) = (table.rows, table.columns);
    let active_row = rows
        .iter()
        .position(|row| row.slot == cell.slot)
        .unwrap_or(row);
    let cells = selected_cells(rows, cell, active_row, cols);
    let cells = cells_for(table.team.id, rows, cols, &cells);
    flip(&cols[column - 1], &rows[row], cells)
}

/// Clears the selection, and closes the open list, on a press on the
/// table's empty space: no cell stays drawn selected.
fn clear_on_empty_press(
    ui: &egui::Ui,
    bands: &Bands,
    table: &TableModel,
    selection: &mut SelectionState,
) {
    if empty_press(ui, bands.inner, bands.columns_right(), bands.rows_bottom()) {
        egui::Popup::close_id(ui.ctx(), egui::Id::unique(PICK_LIST));
        selection.cell.apart.clear();
        selection.cell.anchor.slot = selection.cell.slot;
        selection.cell.anchor.column = selection.cell.column;
        selection.cell.none = true;
        sync_selection(table, selection);
    }
}

/// The frozen columns' cells, in a child clipped to their band: the place
/// in the weak colour, the name's colour codes drawn and truncated (the
/// draft's `.fz1`), the registered position's code, with the marks, the
/// `medals`, the tips and the presses.
fn frozen_cells(
    ui: &mut egui::Ui,
    bands: &Bands,
    table: &TableModel,
    medals: Option<&[Option<Medal>]>,
    shown_rows: std::ops::Range<usize>,
    picked: &Picked,
    selection: &mut SelectionState,
) {
    let body = egui::TextStyle::Body.resolve(ui.style());
    let gesture_ctx = GestureCtx {
        table,
        offset: bands.offset,
        heading_height: bands.heading_height,
        selected: &picked.cells,
        list: egui::Id::unique(PICK_LIST),
    };
    let mut frozen_ui = ui.new_child(egui::UiBuilder::new().max_rect(bands.frozen_band()));
    frozen_ui.shrink_clip_rect(bands.frozen_band());
    for (index, row) in table
        .rows
        .iter()
        .enumerate()
        .take(shown_rows.end)
        .skip(shown_rows.start)
    {
        let y = bands.row(index);
        let row_marks = table.marks.map(|source| source.row(row.slot));
        let name_mark = row_marks.and_then(|marks| {
            live_marks::field_mark(&marks, |kind| {
                columns::name_carries(kind, row, table.columns)
            })
        });
        let pos_mark =
            row_marks.and_then(|marks| live_marks::field_mark(&marks, columns::pos_carries));
        frozen_ui.put(
            bands.frozen(Frozen::Number, y),
            egui::Label::new(egui::RichText::new(player_list::roster_place(row.slot)).weak())
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        let name_cell = bands.frozen(Frozen::Name, y);
        paint_cell_mark(&mut frozen_ui, name_cell, name_mark, true);
        let mut name = egui::text::LayoutJob::default();
        match row.player {
            Some(player) => append_name(&mut name, &player.name, &body),
            None => name.append("?", 0.0, plain_format(body.clone())),
        }
        put_left(
            &mut frozen_ui,
            name_cell.shrink2(egui::vec2(CELL_PAD, 0.0)),
            egui::Label::new(name).truncate(),
        );
        let pos_cell = bands.frozen(Frozen::Pos, y);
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
            index == picked.active_row && selection.cell.column == 0 && selection.typing.is_some();
        if !typed_over {
            frozen_ui.put(
                pos_cell,
                egui::Label::new(columns::position(row)).wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        // The frozen span's one hit region per row, made after its Labels
        // so they do not take the click. # and Name press the row in the
        // active column; the Pos cell's own span presses column 0.
        let hit = bands.frozen_row(index);
        if hit.is_positive() {
            let response = frozen_ui.interact(
                hit,
                frozen_ui
                    .scope_id()
                    .with(("squad frozen row", table.team.id, row.slot)),
                egui::Sense::click_and_drag(),
            );
            let tip = response.hover_pos().and_then(|pos| {
                let marks = table.marks?.row(row.slot);
                if pos.x >= pos_cell.min.x {
                    live_marks::field_mark(&marks, columns::pos_carries)
                } else if pos.x >= name_cell.min.x {
                    live_marks::field_mark(&marks, |kind| {
                        columns::name_carries(kind, row, table.columns)
                    })
                } else {
                    None
                }
                .map(|mark| mark.tooltip)
            });
            let response = match tip {
                Some(tip) => response.on_hover_text(tip),
                None => response,
            };
            let pos = response
                .interact_pointer_pos()
                .map(|pos| bands.content_point(pos));
            gesture(ui, &response, pos, Some(index), &gesture_ctx, selection);
        }
    }
}

/// The active cell, where its list opens and text is typed. Returns the
/// edit a pick from the list makes.
fn active_cell(
    ui: &mut egui::Ui,
    version: PesVersion,
    bands: &Bands,
    table: &TableModel,
    selection: &mut SelectionState,
) -> Option<Edit> {
    let (rows, cols) = (table.rows, table.columns);
    let active = rows
        .iter()
        .position(|row| row.slot == selection.cell.slot)?;
    selection.cell.covered = covered_slots(rows, selection.cell, active);
    let y = bands.row(active);
    let frozen_band = bands.frozen_band();
    let (rect, band) = match selection.cell.column.checked_sub(1) {
        Some(at) => {
            let left = bands.x(table.placed[at].x);
            (
                egui::Rect::from_x_y_ranges(left..=left + table.placed[at].w, y),
                frozen_band
                    .with_min_x(frozen_band.max.x)
                    .with_max_x(bands.inner.max.x),
            )
        }
        None => (bands.frozen(Frozen::Pos, y), frozen_band),
    };
    let mut cell_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    cell_ui.shrink_clip_rect(band);
    let list = egui::Id::unique(PICK_LIST);
    let double_clicked = cell_ui.rect_contains_pointer(rect)
        && ui.input(|input| {
            let pointer = &input.pointer;
            input.modifiers.is_none() && pointer.button_double_clicked(egui::PointerButton::Primary)
        });
    if double_clicked && has_list(version, cols, selection.cell.column) {
        egui::Popup::open_id(ui.ctx(), list);
    }
    let mut edit = None;
    if egui::Popup::is_id_open(ui.ctx(), list)
        && let Some(column) = columns::at(cols, selection.cell.column)
        && let Cell::Text(own) = column.cell(&rows[active])
    {
        let texts: Vec<String> = column
            .choices(version)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        let marked = texts.iter().position(|text| *text == own);
        if let Some(text) = lists::show(ui, list, rect, &texts, marked) {
            let cells = selected_cells(rows, selection.cell, active, cols);
            let cells = cells_for(table.team.id, rows, cols, &cells);
            edit = Some(Edit::Typed(Typing { text, cells }));
        }
    }
    // The active cell as the field text is typed in (the draft's
    // `td.typing`). It is drawn even where the scroll hides the cell: the
    // keyboard leaves a field that is not.
    if let Some(typing) = selection.typing.as_mut() {
        cell_ui.put(
            rect,
            egui::TextEdit::singleline(&mut typing.text)
                .id(egui::Id::unique(TYPING_FIELD))
                .text_color(ui.visuals().strong_text_color())
                .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(4, 0)))
                .align(egui::Align2::LEFT_CENTER)
                .min_size(rect.size()),
        );
    }
    edit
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
/// frozen columns; every cell a widget AccessKit reads. Returns the rows
/// drawn, for the frozen band's own, and what `gesture` returned.
fn cells(
    ui: &mut egui::Ui,
    viewport: egui::Rect,
    table: &TableModel,
    heading_height: f32,
    picked: &Picked,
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
        selected: &picked.cells,
        list,
    };
    let content_w = table.width();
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
            let washed = picked.cells.contains(&(index, column));
            let active = picked.active == Some((index, column));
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

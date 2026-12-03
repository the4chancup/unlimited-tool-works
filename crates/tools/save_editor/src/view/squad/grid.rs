//! The Squad screen's table (the draft's `squadTable`): one `ScrollArea`
//! scrolling both ways over the table's whole size, drawing only the
//! rows and columns in view from the column model (`columns`), the
//! frozen columns and the two heading rows painted over it at its
//! offset so they stay where they are.

use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::labels::POSITIONS;
use pes_savefile::model::TeamEntry;
use studio_core::widgets::{RADIO_ICON_WIDTH, add_enabled_ui, checkbox_without_text, radio};
use team_widgets::names::{append_name, plain_format};

use crate::session::Session;
use crate::session::selection::{self, TeamCategory, TeamChoice};
use crate::view::{ActiveRules, Selection, abilities, group_on, info_strip, player_list};

use super::Cell as ActiveCell;
use super::columns::{self, Cell, CellRead, RowRead};

/// The parts of the view's selection the Squad table reads and writes,
/// borrowed together for one draw.
pub(super) struct SelectionState<'a> {
    /// The table's active cell, kept across frames.
    pub(super) cell: &'a mut ActiveCell,
    /// The view's row selection, shared with the other screens.
    pub(super) selected: &'a mut Option<Selection>,
    /// The players selected together, shared with the player list.
    pub(super) group: &'a mut Vec<(u32, u8)>,
}

/// A body row's height (the draft's `#squad-table td` 20px).
const ROW_HEIGHT: f32 = 20.0;
/// The group headings' row height (the draft's `.sqgroups th` 18px).
const GROUP_HEIGHT: f32 = 18.0;
/// An upward heading's text's bottom over the row's bottom (the draft's
/// `.sqheads th` 4px bottom padding plus the line box's 4px under it).
const HEADING_UP_PAD: f32 = 8.0;
/// An across heading's text's bottom over the row's bottom.
const HEADING_ACROSS_PAD: f32 = 5.0;
/// The frozen columns' widths (the draft's `.fz0`-`.fz2`): the place,
/// the name and the registered position.
const FROZEN_WIDTHS: [f32; 3] = [30.0, 158.0, 44.0];
/// The frozen columns' span: `FROZEN_WIDTHS` summed.
const FROZEN: f32 = FROZEN_WIDTHS[0] + FROZEN_WIDTHS[1] + FROZEN_WIDTHS[2];
/// A cell's padding each side (the draft's `padding: 0 4px`).
const CELL_PAD: f32 = 4.0;
/// The egui memory id the measured column widths are kept under: one
/// entry, the last team shown, the save's revision and the ruleset it
/// measured — a ruleset change moves cards between Skills and the
/// aside group, so the same widths would land on other columns.
const WIDTHS_ID: &str = "save_editor squad column widths";

/// The columns' widths and the column headings' row's height: each
/// column as wide as its widest text — an upward heading counting its
/// line height, the headings that read across (the positions' codes)
/// their width, a row's value its width — plus `CELL_PAD` each side,
/// and the row as tall as the longest upward heading's text plus
/// `HEADING_UP_PAD` (the draft's `.sqheads th`; the headings read
/// upwards so a column is only as wide as its values). Measured once
/// per shown team and ruleset at a save's revision and kept under
/// `WIDTHS_ID`: a frame runs per input event, and the font pass over
/// every column's every row is too much for one.
fn widths(
    ui: &egui::Ui,
    session: &Session,
    rules: Option<&ActiveRules>,
    team_id: u32,
    cols: &[columns::Column],
    rows: &[selection::Row],
    team: &TeamEntry,
) -> (Vec<f32>, f32) {
    let id = egui::Id::unique(WIDTHS_ID);
    let revision = session.revision();
    let ruleset = rules.map(|active| active.key.as_str());
    let kept = ui
        .ctx()
        .data(|data| data.get_temp::<(u32, u64, Option<String>, (Vec<f32>, f32))>(id));
    if let Some((at_team, at_revision, at_ruleset, measured)) = kept
        && at_team == team_id
        && at_revision == revision
        && at_ruleset.as_deref() == ruleset
    {
        return measured;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let file = session.file();
    let galley = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
    };
    // The row's height comes from every column, not only those in
    // view: it is the same however far the table is scrolled.
    let mut head_height = 0.0_f32;
    let widths: Vec<f32> = cols
        .iter()
        .map(|column| {
            let heading = galley(&column.heading);
            let mut widest = if column.reads_up() {
                head_height = head_height.max(heading.mesh_bounds.width());
                heading.size().y
            } else {
                heading.size().x
            };
            widest = match column.cell {
                CellRead::Captain => widest.max(RADIO_ICON_WIDTH),
                CellRead::Skill(_) | CellRead::ComStyle(_) => widest.max(ui.spacing().icon_width),
                _ => widest,
            };
            for row in rows {
                let read = RowRead {
                    version: file.version(),
                    team,
                    player: file.player(row.player_id),
                    slot: row.slot,
                };
                match column.cell(&read) {
                    Cell::Text(text) => widest = widest.max(galley(&text).size().x),
                    Cell::Rating(stored) => {
                        widest = widest.max(galley(&columns::rating_letter(stored)).size().x);
                    }
                    Cell::Radio(_) | Cell::Check(_) => {}
                }
            }
            widest + 2.0 * CELL_PAD
        })
        .collect();
    let measured = (widths, head_height + HEADING_UP_PAD);
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            id,
            (
                team_id,
                revision,
                ruleset.map(str::to_owned),
                measured.clone(),
            ),
        )
    });
    measured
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
struct Placed<'a> {
    /// The column it places.
    column: &'a columns::Column,
    /// Its left edge in content coordinates.
    x: f32,
    /// Its width.
    w: f32,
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
/// save and team their values come from, the rows in the table's order
/// and the columns' placements.
struct TableModel<'a> {
    /// The open save the cells' player values come from.
    file: &'a EditFile,
    /// The shown team's record, which carries the shirt numbers and captaincy.
    team: &'a TeamEntry,
    /// The scrollable columns laid out for this draw.
    placed: &'a [Placed<'a>],
    /// The rostered players in the table's row order.
    rows: &'a [selection::Row],
}

/// The rows of the players selected together, as indices in the table's
/// order; `None` when no group is on or none of its rows is shown (the
/// draft's `squadGroupRows`).
fn group_rows(
    rows: &[selection::Row],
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
/// no group on the row's player becomes the selected one.
fn press_row(
    table: &TableModel,
    row: usize,
    column: usize,
    ctrl: bool,
    selection: &mut SelectionState,
) {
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
            selection.cell.row = if now.contains(&row) { row } else { now[0] };
        }
    } else {
        let picked = group_rows(rows, team_id, *selection.selected, selection.group);
        if picked.as_ref().is_some_and(|rows| !rows.contains(&row)) {
            selection.group.clear();
        }
        selection.cell.row = row;
        if group_rows(rows, team_id, *selection.selected, selection.group).is_none() {
            *selection.selected = Some(Selection::Player(team_id, pressed.slot));
        }
    }
    selection.cell.column = column;
}

/// Whether `(row, column)` is a selected cell: the active cell alone
/// without a group, or the active column in each of the group's rows
/// while one is on.
fn selected_cell(row: usize, column: usize, picked: Option<&[usize]>, cell: &ActiveCell) -> bool {
    column == cell.column
        && match picked {
            Some(rows) => rows.contains(&row),
            None => row == cell.row,
        }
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

/// The table's draw (the draft's `squadTable`): one `ScrollArea`
/// scrolling both ways over the whole table's size — the frozen
/// columns' span and the heading rows' included — drawing only the rows
/// and columns in view; the frozen columns and the two heading rows are
/// then painted over it at the offset it drew at, so they stay where
/// they are while the rest scrolls. The corner over the frozen columns
/// covers both.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &Session,
    rules: Option<&ActiveRules>,
    generation: u64,
    team_id: u32,
    table: egui::Rect,
    selection: &mut SelectionState,
) {
    let file = session.file();
    let Some(team) = file.team(team_id) else {
        return;
    };
    let cols = columns::columns(file.version(), rules);
    let rows = selection::rows(file, &TeamChoice::Team(team_id), "", TeamCategory::All);
    // A cell left past a smaller table (another team, a ruleset with
    // fewer columns) comes back inside it before anything reads it.
    selection.cell.row = selection.cell.row.min(rows.len().saturating_sub(1));
    selection.cell.column = selection.cell.column.min(cols.len());
    if selection.cell.follow {
        selection.cell.follow = false;
        if let Some(Selection::Player(team, slot)) = *selection.selected
            && team == team_id
            && let Some(row) = rows.iter().position(|row| row.slot == slot)
        {
            selection.cell.row = row;
        }
    }
    let picked = group_rows(&rows, team_id, *selection.selected, selection.group);
    let (widths, head_height) = widths(ui, session, rules, team_id, &cols, &rows, team);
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
    // The frame's fill under everything (the draft's `.squad-scroll`:
    // extreme fill, the stroke edge last, the panels' radius).
    let radius = ui.visuals().widgets.noninteractive.corner_radius;
    ui.painter()
        .rect_filled(table, radius, ui.visuals().extreme_bg_color);
    // The offset the scroll area draws at — a wheel landing this frame
    // lands in the area's state after its content — and the rows it
    // shows, for the bands' own draw.
    let mut shown_offset = egui::Vec2::ZERO;
    let mut shown_rows = 0..0usize;
    let table_model = TableModel {
        file,
        team,
        placed: &placed,
        rows: &rows,
    };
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
                shown_offset = viewport.min.to_vec2();
                shown_rows = cells(
                    ui,
                    viewport,
                    &table_model,
                    heading_height,
                    picked.as_deref(),
                    selection,
                );
            })
    };
    let inner = output.inner_rect;
    let visuals = ui.visuals().clone();
    // The bands over the scrolled cells (the draft's sticky cells' own
    // backgrounds): the heading rows' panel fill, the frozen columns'
    // cell fill — the corner is part of the heading band's.
    let head_band = egui::Rect::from_min_max(
        inner.min,
        egui::pos2(inner.max.x, inner.min.y + heading_height),
    );
    ui.painter().rect_filled(head_band, 0.0, visuals.panel_fill);
    let frozen_band = egui::Rect::from_min_max(
        egui::pos2(inner.min.x, inner.min.y + heading_height),
        egui::pos2(inner.min.x + FROZEN, inner.max.y),
    );
    ui.painter()
        .rect_filled(frozen_band, 0.0, visuals.extreme_bg_color);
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
        let row_picked = picked.as_ref().is_some_and(|rows| rows.contains(&index));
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
            selected_cell(index, 0, picked.as_deref(), selection.cell),
            index == selection.cell.row && selection.cell.column == 0,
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
    let faint = egui::Stroke::new(1.0, visuals.faint_bg_color);
    let edge = visuals.widgets.noninteractive.bg_stroke;
    ui.painter()
        .hline(inner.min.x..=inner.max.x, inner.min.y + GROUP_HEIGHT, faint);
    ui.painter().hline(
        inner.min.x..=inner.max.x,
        inner.min.y + heading_height,
        faint,
    );
    for index in shown_rows.clone() {
        let y = inner.min.y + heading_height + (index + 1) as f32 * ROW_HEIGHT - shown_offset.y;
        if y > inner.min.y + heading_height && y <= inner.max.y {
            ui.painter().hline(inner.min.x..=inner.max.x, y, faint);
        }
    }
    // The edges are cell borders in the draft: they end at the last
    // row's bottom, not the frame's, when the rows end above it.
    let rows_bottom = (inner.min.y + content.y - shown_offset.y).min(inner.max.y);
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
    heading(
        ui,
        ui.scope_id().with(("squad frozen heading", 2)),
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], head_top),
            egui::vec2(FROZEN_WIDTHS[2], head_height),
        ),
        "Pos",
        false,
        true,
        Some("Registered position"),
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
        for (at, placed) in placed[first..=last].iter().enumerate() {
            if !placed.in_view(shown_offset.x, inner.width()) {
                continue;
            }
            let x = inner.min.x + placed.x - shown_offset.x;
            // A position's heading is its code, read across; every other
            // column's reads upwards (the draft's `.rot`).
            heading(
                &head_ui,
                head_ui
                    .scope_id()
                    .with(("squad column heading", first + at)),
                egui::Rect::from_min_size(
                    egui::pos2(x, head_top),
                    egui::vec2(placed.w, head_height),
                ),
                &placed.column.heading,
                placed.column.reads_up(),
                true,
                Some(&placed.column.name),
            );
        }
    }
    // The frozen columns' cells, in a child clipped to their band: the
    // place in the weak colour, the name's colour codes drawn and
    // truncated (the draft's `.fz1`), the registered position's code.
    let mut frozen_ui = ui.new_child(egui::UiBuilder::new().max_rect(frozen_band));
    frozen_ui.shrink_clip_rect(frozen_band);
    for (index, row) in rows
        .iter()
        .enumerate()
        .take(shown_rows.end)
        .skip(shown_rows.start)
    {
        let y = inner.min.y + heading_height + index as f32 * ROW_HEIGHT - shown_offset.y;
        frozen_ui.put(
            egui::Rect::from_min_size(
                egui::pos2(inner.min.x, y),
                egui::vec2(FROZEN_WIDTHS[0], ROW_HEIGHT),
            ),
            egui::Label::new(egui::RichText::new(player_list::roster_place(row.slot)).weak())
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        let mut name = egui::text::LayoutJob::default();
        match file.player(row.player_id) {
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
        let position = file
            .player(row.player_id)
            .and_then(|player| POSITIONS.get(usize::from(player.positions.registered)))
            .map_or("?", |code| *code);
        frozen_ui.put(
            egui::Rect::from_min_size(
                egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], y),
                egui::vec2(FROZEN_WIDTHS[2], ROW_HEIGHT),
            ),
            egui::Label::new(position).wrap_mode(egui::TextWrapMode::Extend),
        );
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
                egui::Sense::click(),
            );
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let column = if pos.x >= inner.min.x + FROZEN - FROZEN_WIDTHS[2] {
                    0
                } else {
                    selection.cell.column
                };
                press_row(
                    &table_model,
                    index,
                    column,
                    frozen_ui.input(|input| input.modifiers.command),
                    selection,
                );
            }
        }
    }
    ui.painter().rect_stroke(
        table,
        radius,
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
}

/// A column heading's cell (the draft's `.sqheads th`): one hover
/// response over the whole cell carrying the heading's Label node —
/// its value `text`, its bounds the cell — with `tooltip` shown while
/// it is hovered. `up` paints the text reading upwards, the draft's
/// `.rot`, so the column is only as wide as its values: the turn is
/// -90° about the galley's top-left `pos`, mapping the galley's x onto
/// -y, so the text starts `HEADING_UP_PAD` over the cell's bottom and
/// its line height is centred across the cell. Across, `centred`
/// centres the text on the cell or leaves it `CELL_PAD` from the
/// cell's left edge (`Name`), its bottom `HEADING_ACROSS_PAD` over the
/// cell's bottom.
fn heading(
    ui: &egui::Ui,
    id: egui::Id,
    cell: egui::Rect,
    text: &str,
    up: bool,
    centred: bool,
    tooltip: Option<&str>,
) {
    let response = ui.interact(cell, id, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    // Shown while hovered, not through `on_hover_text`: a member scanning
    // for a column cannot wait for egui's tooltip delay (the draft's
    // `quickTip`), and egui reads that delay from the context's style,
    // which no ui can change for its own widgets alone. `for_widget` is
    // `on_hover_text`'s own tooltip without that check;
    // `show_tooltip_text` would open a bare popup, not a tooltip.
    if let Some(tooltip) = tooltip
        && response.hovered()
    {
        egui::containers::Tooltip::for_widget(&response).show(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(tooltip);
        });
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let mesh = galley.mesh_bounds;
    let pos = if up {
        // The visual rect spans `pos.x + mesh.y` across and
        // `pos.y - mesh.x` up: centre the first and start the second
        // `HEADING_UP_PAD` over the bottom.
        egui::pos2(
            cell.center().x - (mesh.min.y + mesh.max.y) / 2.0,
            cell.max.y - HEADING_UP_PAD + mesh.min.x,
        )
    } else {
        egui::pos2(
            if centred {
                cell.center().x - (mesh.min.x + mesh.max.x) / 2.0
            } else {
                // The galley's box, not its glyphs, starts at the
                // padding so the heading lines up with the names
                // below it.
                cell.min.x + CELL_PAD - galley.rect.min.x
            },
            cell.max.y - HEADING_ACROSS_PAD - mesh.max.y,
        )
    };
    let angle = if up {
        -std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    ui.painter()
        .add(egui::epaint::TextShape::new(pos, galley, color).with_angle(angle));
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
/// frozen columns; every cell a widget AccessKit reads. Returns the
/// rows drawn, for the frozen band's own.
fn cells(
    ui: &mut egui::Ui,
    viewport: egui::Rect,
    table: &TableModel,
    heading_height: f32,
    picked: Option<&[usize]>,
    selection: &mut SelectionState,
) -> std::ops::Range<usize> {
    let first = first_row(viewport.min.y);
    let last = last_row(viewport.max.y, table.rows.len(), heading_height);
    let origin = ui.max_rect().min;
    // `origin` moves with the scroll; adding the offset back gives the
    // body top in screen coordinates, under the heading band.
    let body_top = origin.y + viewport.min.y + heading_height;
    let content_w = table
        .placed
        .last()
        .map_or(FROZEN, |placed| placed.x + placed.w);
    for (index, row) in table.rows.iter().enumerate().take(last).skip(first) {
        let read = RowRead {
            version: table.file.version(),
            team: table.team,
            player: table.file.player(row.player_id),
            slot: row.slot,
        };
        let top = origin.y + heading_height + index as f32 * ROW_HEIGHT;
        for (at, placed) in table.placed.iter().enumerate() {
            if !placed.in_view(viewport.min.x, viewport.width()) {
                continue;
            }
            let rect = egui::Rect::from_min_size(
                egui::pos2(origin.x + placed.x, top),
                egui::vec2(placed.w, ROW_HEIGHT),
            );
            let column = at + 1;
            let washed = selected_cell(index, column, picked, selection.cell);
            let active = index == selection.cell.row && column == selection.cell.column;
            match placed.column.cell(&read) {
                Cell::Text(text) => {
                    paint_selection(ui, rect, washed, active);
                    ui.put(
                        rect,
                        egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                Cell::Radio(on) => {
                    paint_selection(ui, rect, washed, active);
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(rect).layout(
                            egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        ),
                        |ui| {
                            add_enabled_ui(ui, false, |ui| radio(ui, on, ""));
                        },
                    );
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
                    let mut on = on;
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(rect).layout(
                            egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        ),
                        |ui| {
                            add_enabled_ui(ui, false, |ui| checkbox_without_text(ui, &mut on));
                        },
                    );
                }
            }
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
                egui::Sense::click(),
            );
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let x = pos.x - origin.x;
                let column = table
                    .placed
                    .iter()
                    .position(|placed| x >= placed.x && x < placed.x + placed.w)
                    .map(|column| column + 1);
                if let Some(column) = column {
                    press_row(
                        table,
                        index,
                        column,
                        ui.input(|input| input.modifiers.command),
                        selection,
                    );
                }
            }
        }
    }
    first..last
}

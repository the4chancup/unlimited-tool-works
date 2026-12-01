//! The Squad screen's table (the draft's `squadTable`): the column
//! model the grid draws from, then the grid itself: one `ScrollArea`
//! scrolling both ways over the table's whole size, drawing only the
//! rows and columns in view, the frozen columns and the two heading
//! rows painted over it at its offset so they stay where they are.

use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::labels::POSITIONS;
use pes_savefile::model::{PlayerEntry, TeamEntry};
use pes_savefile::schema::fields::PlayerField;
use pes_savefile::schema::schema_for;
use pes_version::PesVersion;
use studio_core::widgets::{RADIO_ICON_WIDTH, add_enabled_ui, radio};
use team_widgets::cards::playing_style_text;
use team_widgets::names::{append_name, plain_format};

use crate::session::Session;
use crate::session::selection::{self, TeamCategory, TeamChoice};
use crate::view::{abilities, info_strip, player_list};

/// A body row's height (the draft's `#squad-table td` 20px).
const ROW_HEIGHT: f32 = 20.0;
/// The group headings' row height (the draft's `.sqgroups th` 18px).
const GROUP_HEIGHT: f32 = 18.0;
/// The column headings' row height (the draft's `.sqheads th` 20px).
const HEAD_HEIGHT: f32 = 20.0;
/// The frozen heading rows' combined height: the group row over the
/// column headings' row.
const HEADING_HEIGHT: f32 = GROUP_HEIGHT + HEAD_HEIGHT;
/// The frozen columns' widths (the draft's `.fz0`-`.fz2`): the place,
/// the name and the registered position.
const FROZEN_WIDTHS: [f32; 3] = [30.0, 158.0, 44.0];
/// The frozen columns' span: `FROZEN_WIDTHS` summed.
const FROZEN: f32 = FROZEN_WIDTHS[0] + FROZEN_WIDTHS[1] + FROZEN_WIDTHS[2];
/// A cell's padding each side (the draft's `padding: 0 4px`).
const CELL_PAD: f32 = 4.0;
/// The egui memory id the measured column widths are kept under: one
/// entry, the last team shown and the save's revision it measured.
const WIDTHS_ID: &str = "save_editor squad column widths";

/// A column group, the group row's headings in the Stats screen's
/// panels' order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// The `info_strip::general` panel's fields.
    General,
    /// The `info_strip::main_stats` panel's, Captain first (the panel
    /// draws it in its title's row).
    Main,
}

impl Group {
    /// The group heading's text: the panel's title.
    fn title(self) -> &'static str {
        match self {
            Group::General => "General info",
            Group::Main => "Main stats",
        }
    }
}

/// One column of the table's scrollable part (the draft's
/// `squadColumns` entries): its group, its heading, the schema field
/// gating it and how a player's cell reads.
struct Column {
    /// The group row's heading the column stands under.
    group: Group,
    /// The column heading's text.
    heading: &'static str,
    /// The player field whose schema entry keeps the column: a version
    /// that does not store it gets no column (`None` for values every
    /// save holds — the roster's shirt number, the team's captain).
    field: Option<PlayerField>,
    /// The cell's read (the draft's `kind` and `get`).
    cell: CellRead,
}

/// How a row's cell reads its player (the draft's `squadCellContent`
/// kinds this slice draws).
enum CellRead {
    /// `get`'s text: a number, a code, a side's `L`/`R` or a pick's name.
    Text(fn(&RowRead) -> String),
    /// One of `abilities::SMALL_STATS`' shown number — stored + shift,
    /// the game's numbers the Main stats panel shows — its index there.
    Small(usize),
    /// The captain's radio: on in the team's captain's row alone.
    Captain,
}

/// A cell's content as the grid draws it.
enum Cell {
    /// A text cell (the draft's `num`, `side` and `pick` contents).
    Text(String),
    /// The captain's radio, `on` in his row, drawn read-only.
    Radio(bool),
}

/// What a cell's read looks at (the draft's `get(p)` widened: the shirt
/// number and the captain sit on the team's record, a pick's name on
/// the save's version).
struct RowRead<'a> {
    /// The open save's version.
    version: PesVersion,
    /// The shown team's record.
    team: &'a TeamEntry,
    /// The row's player entry; `None` for a slot's dangling id.
    player: Option<&'a PlayerEntry>,
    /// The row's roster slot.
    slot: u8,
}

/// `read`'s text for the row's player, `?` for a slot's dangling id.
fn read(row: &RowRead, read: impl Fn(&PlayerEntry) -> String) -> String {
    row.player.map_or_else(|| "?".to_owned(), read)
}

/// A stronger side's letter as the cell draws it (the draft's `side`
/// kind): `L` for stored 1, `R` for 0.
fn side(stored: u8) -> String {
    if stored == 1 { "L" } else { "R" }.to_owned()
}

/// The scrollable columns the table draws for `version` (the draft's
/// `squadColumns`): General info's fields in the panel's order, then
/// Main stats' — Captain first, then Height and Weight, the four
/// `SMALL_STATS` in the panel's pair order (Injury Resistance with
/// Form, the two weak foot's), the foot and hand, the playing style —
/// a field the schema says the version does not store left out
/// entirely, as the Stats screen's gating reads it.
fn columns(version: PesVersion) -> Vec<Column> {
    let stored = schema_for(version).player_field_set();
    let text = |group, heading, field, cell: fn(&RowRead) -> String| Column {
        group,
        heading,
        field,
        cell: CellRead::Text(cell),
    };
    let mut columns = vec![
        text(Group::General, info_strip::NUMBER_LABEL, None, |row| {
            row.team
                .roster
                .get(usize::from(row.slot))
                .map_or(0, |slot| slot.number)
                .to_string()
        }),
        text(
            Group::General,
            info_strip::AGE_LABEL,
            Some(PlayerField::Age),
            |row| read(row, |p| p.basic.age.to_string()),
        ),
        text(
            Group::General,
            info_strip::NATION_LABEL,
            Some(PlayerField::Nationality),
            |row| read(row, |p| p.basic.nationality.to_string()),
        ),
        Column {
            group: Group::Main,
            heading: info_strip::CAPTAIN_LABEL,
            field: None,
            cell: CellRead::Captain,
        },
        text(
            Group::Main,
            info_strip::HEIGHT_LABEL,
            Some(PlayerField::Height),
            |row| read(row, |p| p.basic.height.to_string()),
        ),
        text(
            Group::Main,
            info_strip::WEIGHT_LABEL,
            Some(PlayerField::Weight),
            |row| read(row, |p| p.basic.weight.to_string()),
        ),
    ];
    // The panel's pair rows read Injury Resistance | Form, then Weak
    // Foot Usage | Accuracy: `SMALL_STATS` lists Form first.
    for index in [1, 0, 2, 3] {
        let small = &abilities::SMALL_STATS[index];
        columns.push(Column {
            group: Group::Main,
            heading: small.label,
            field: Some(small.field),
            cell: CellRead::Small(index),
        });
    }
    columns.push(text(
        Group::Main,
        abilities::STRONGER_FOOT_LABEL,
        Some(PlayerField::StrongerFoot),
        |row| read(row, |p| side(p.positions.stronger_foot)),
    ));
    columns.push(text(
        Group::Main,
        abilities::STRONGER_HAND_LABEL,
        Some(PlayerField::StrongerHand),
        |row| read(row, |p| side(p.positions.stronger_hand.unwrap_or(0))),
    ));
    columns.push(text(
        Group::Main,
        abilities::PLAYING_STYLE_LABEL,
        Some(PlayerField::PlayingStyle),
        |row| {
            read(row, |p| {
                playing_style_text(row.version, p.positions.playing_style)
            })
        },
    ));
    columns.retain(|column| column.field.is_none_or(|field| stored.contains(&field)));
    columns
}

impl Column {
    /// The row's cell under this column.
    fn cell(&self, row: &RowRead) -> Cell {
        match self.cell {
            CellRead::Text(get) => Cell::Text(get(row)),
            CellRead::Small(index) => {
                let small = &abilities::SMALL_STATS[index];
                Cell::Text(read(row, |p| {
                    // `get` answers `None` only on a version the field's
                    // gate already dropped the column for.
                    (small.get)(&p.stats)
                        .map_or_else(|| "?".to_owned(), |v| (v + small.shift).to_string())
                }))
            }
            CellRead::Captain => Cell::Radio(row.team.tactics.set_pieces.captain == row.slot),
        }
    }
}

/// The columns' widths: each as wide as its widest text — the heading
/// or a row's value — plus `CELL_PAD` each side (the draft's columns
/// sized by content). Measured once per shown team at a save's revision
/// and kept under `WIDTHS_ID`: a frame runs per input event, and the
/// font pass over every column's every row is too much for one.
fn widths(
    ui: &egui::Ui,
    session: &Session,
    team_id: u32,
    cols: &[Column],
    rows: &[selection::Row],
    team: &TeamEntry,
) -> Vec<f32> {
    let id = egui::Id::unique(WIDTHS_ID);
    let revision = session.revision();
    let kept = ui
        .ctx()
        .data(|data| data.get_temp::<(u32, u64, Vec<f32>)>(id));
    if let Some((at_team, at_revision, widths)) = kept
        && at_team == team_id
        && at_revision == revision
    {
        return widths;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let file = session.file();
    let galley = |text: String| {
        ui.painter()
            .layout_no_wrap(text, font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    let widths: Vec<f32> = cols
        .iter()
        .map(|column| {
            let mut widest = galley(column.heading.to_owned());
            if let CellRead::Captain = column.cell {
                widest = widest.max(RADIO_ICON_WIDTH);
            }
            for row in rows {
                let read = RowRead {
                    version: file.version(),
                    team,
                    player: file.player(row.player_id),
                    slot: row.slot,
                };
                if let Cell::Text(text) = column.cell(&read) {
                    widest = widest.max(galley(text));
                }
            }
            widest + 2.0 * CELL_PAD
        })
        .collect();
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, (team_id, revision, widths.clone())));
    widths
}

/// The first row index still in view: `top` is the viewport's top in
/// content coordinates; a row part under the heading band's bottom is
/// still in view.
fn first_row(top: f32) -> usize {
    (top / ROW_HEIGHT).floor().max(0.0) as usize
}

/// The bound past the last row in view: `bottom` is the viewport's
/// bottom in content coordinates.
fn last_row(bottom: f32, count: usize) -> usize {
    (((bottom - HEADING_HEIGHT) / ROW_HEIGHT).ceil() as usize).min(count)
}

/// A column measured for this draw: its content-x and its width.
struct Placed<'a> {
    /// The column it places.
    column: &'a Column,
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
    generation: u64,
    team_id: u32,
    table: egui::Rect,
) {
    let file = session.file();
    let Some(team) = file.team(team_id) else {
        return;
    };
    let cols = columns(file.version());
    let rows = selection::rows(file, &TeamChoice::Team(team_id), "", TeamCategory::All);
    let widths = widths(ui, session, team_id, &cols, &rows, team);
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
    let content = egui::vec2(content_w, HEADING_HEIGHT + rows.len() as f32 * ROW_HEIGHT);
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
                shown_rows = cells(ui, viewport, file, team, &placed, &rows);
            })
    };
    let inner = output.inner_rect;
    let visuals = ui.visuals().clone();
    // The bands over the scrolled cells (the draft's sticky cells' own
    // backgrounds): the heading rows' panel fill, the frozen columns'
    // cell fill — the corner is part of the heading band's.
    let head_band = egui::Rect::from_min_max(
        inner.min,
        egui::pos2(inner.max.x, inner.min.y + HEADING_HEIGHT),
    );
    ui.painter().rect_filled(head_band, 0.0, visuals.panel_fill);
    let frozen_band = egui::Rect::from_min_max(
        egui::pos2(inner.min.x, inner.min.y + HEADING_HEIGHT),
        egui::pos2(inner.min.x + FROZEN, inner.max.y),
    );
    ui.painter()
        .rect_filled(frozen_band, 0.0, visuals.extreme_bg_color);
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
        inner.min.y + HEADING_HEIGHT,
        faint,
    );
    for index in shown_rows.clone() {
        let y = inner.min.y + HEADING_HEIGHT + (index + 1) as f32 * ROW_HEIGHT - shown_offset.y;
        if y > inner.min.y + HEADING_HEIGHT && y <= inner.max.y {
            ui.painter().hline(inner.min.x..=inner.max.x, y, faint);
        }
    }
    for &(first, _) in &runs {
        let x = inner.min.x + placed[first].x - shown_offset.x;
        if x >= inner.min.x + FROZEN {
            ui.painter().vline(x, inner.min.y..=inner.max.y, edge);
        }
    }
    // The frozen columns' right edge, from the column headings' row
    // down: the group row's corner cell carries none.
    ui.painter().vline(
        inner.min.x + FROZEN,
        inner.min.y + GROUP_HEIGHT..=inner.max.y,
        edge,
    );
    // The corner headings (the draft's `.sqheads` `fz` ths): `#` and
    // `Pos` centred in their cells, `Name` at its padding.
    let head_top = inner.min.y + GROUP_HEIGHT;
    ui.put(
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x, head_top),
            egui::vec2(FROZEN_WIDTHS[0], HEAD_HEIGHT),
        ),
        egui::Label::new("#").wrap_mode(egui::TextWrapMode::Extend),
    );
    ui.put(
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN_WIDTHS[0] + CELL_PAD, head_top),
            egui::vec2(FROZEN_WIDTHS[1] - 2.0 * CELL_PAD, HEAD_HEIGHT),
        ),
        egui::Label::new(info_strip::NAME_LABEL)
            .wrap_mode(egui::TextWrapMode::Extend)
            .halign(egui::Align::Min),
    );
    ui.put(
        egui::Rect::from_min_size(
            egui::pos2(inner.min.x + FROZEN - FROZEN_WIDTHS[2], head_top),
            egui::vec2(FROZEN_WIDTHS[2], HEAD_HEIGHT),
        ),
        egui::Label::new("Pos").wrap_mode(egui::TextWrapMode::Extend),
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
        for placed in &placed[first..=last] {
            if !placed.in_view(shown_offset.x, inner.width()) {
                continue;
            }
            let x = inner.min.x + placed.x - shown_offset.x;
            head_ui.put(
                egui::Rect::from_min_size(
                    egui::pos2(x, head_top),
                    egui::vec2(placed.w, HEAD_HEIGHT),
                ),
                egui::Label::new(placed.column.heading).wrap_mode(egui::TextWrapMode::Extend),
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
        let y = inner.min.y + HEADING_HEIGHT + index as f32 * ROW_HEIGHT - shown_offset.y;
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
        frozen_ui.put(
            egui::Rect::from_min_size(
                egui::pos2(inner.min.x + FROZEN_WIDTHS[0] + CELL_PAD, y),
                egui::vec2(FROZEN_WIDTHS[1] - 2.0 * CELL_PAD, ROW_HEIGHT),
            ),
            egui::Label::new(name).truncate().halign(egui::Align::Min),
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
    }
    ui.painter().rect_stroke(
        table,
        radius,
        visuals.widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
}

/// The body cells in view (the draft's `tbody`): the rows the viewport
/// covers and, of the scrollable columns, those it shows right of the
/// frozen columns; every cell a widget AccessKit reads. Returns the
/// rows drawn, for the frozen band's own.
fn cells(
    ui: &mut egui::Ui,
    viewport: egui::Rect,
    file: &EditFile,
    team: &TeamEntry,
    placed: &[Placed],
    rows: &[selection::Row],
) -> std::ops::Range<usize> {
    let first = first_row(viewport.min.y);
    let last = last_row(viewport.max.y, rows.len());
    let origin = ui.max_rect().min;
    for (index, row) in rows.iter().enumerate().take(last).skip(first) {
        let read = RowRead {
            version: file.version(),
            team,
            player: file.player(row.player_id),
            slot: row.slot,
        };
        let top = origin.y + HEADING_HEIGHT + index as f32 * ROW_HEIGHT;
        for placed in placed {
            if !placed.in_view(viewport.min.x, viewport.width()) {
                continue;
            }
            let rect = egui::Rect::from_min_size(
                egui::pos2(origin.x + placed.x, top),
                egui::vec2(placed.w, ROW_HEIGHT),
            );
            match placed.column.cell(&read) {
                Cell::Text(text) => {
                    ui.put(
                        rect,
                        egui::Label::new(text).wrap_mode(egui::TextWrapMode::Extend),
                    );
                }
                Cell::Radio(on) => {
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(rect).layout(
                            egui::Layout::centered_and_justified(egui::Direction::TopDown),
                        ),
                        |ui| {
                            add_enabled_ui(ui, false, |ui| radio(ui, on, ""));
                        },
                    );
                }
            }
        }
    }
    first..last
}

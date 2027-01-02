//! The grid's painting (the draft's `.tc-grid`): the title row, the rows, and two vertical
//! lines down the whole area, in a scroll area both ways whose title row stays in view. Every
//! cell is a rectangle the painter fills, with a node of its own for screen readers and
//! tests, which senses the pointer for the detail window.

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align, Align2, Color32, FontId, Galley, Key, Pos2, Rangef, Rect, Sense, TextEdit, TextStyle,
    UiBuilder, pos2, vec2,
};
use studio_core::theme::palette;
use studio_core::widgets::{
    add_enabled, add_enabled_ui, checkbox_without_text, combo_item, combo_width, step_choice,
    wheel_steps,
};

use crate::cells::{
    Cell, CellState, Colouring, KIT_LABEL_TOP, Outline, Painting, PictureFile, Position, RADIUS,
    TextSize, Unit, Width, look, off_look, paint, paint_fill, paint_ring, paint_swatch,
    paint_sweep, shows_icon, size_look, text_colour,
};
use crate::detail::{
    CellKey, Contents, Detail, EnteredId, Found, GridResponse, OUTLINE_WIDTH, Place, RowButton,
    RowPick, Sources, open_of,
};
use crate::rows::{Columns, GridButton, IdCell, Line, Row, RowBody, RowChoice, RowMessage, Tone};

pub(crate) mod map;

/// A square position's side, and a line's height.
const SQUARE: f32 = 26.0;
/// The room between two cells, across and down (the draft table's `border-spacing`).
const SPACING: f32 = 2.0;
/// A wide cell's width.
const WIDE: f32 = 50.0;
/// The space between the grid's left edge and the rows' checkboxes, and between a checkbox
/// and its label.
const TICK_GAP: f32 = 4.0;
/// The side of a row's checkbox.
const TICK: f32 = 14.0;
/// The team label's width, the same for every team.
const LABEL_WIDTH: f32 = 52.0;
/// The room the label's text has: its width less 4 at each side.
const LABEL_TEXT_WIDTH: f32 = 44.0;
/// The space between the label's edge and its text.
const LABEL_PADDING: f32 = 4.0;
const ID_WIDTH: f32 = 36.0;
/// The room between an ID cell's edge and the field typed into it (the draft's 30-wide
/// input in the 36-wide cell).
const ID_FIELD_INSET: f32 = 3.0;
/// The room between a row's message texts, their buttons and the next text, and between
/// two of the last column's buttons (the draft's `.row` gap).
const MESSAGE_GAP: f32 = 8.0;
/// The line-name column's width (the draft's `.eu-line`: 44 and 4 at each side).
const LINE_NAME_WIDTH: f32 = 52.0;
/// A vertical line's column, the line 6 in from its left.
const RULE_WIDTH: f32 = 13.0;
const RULE_AT: f32 = 6.0;
/// The gap between two column groups.
const GAP: f32 = 4.0;
/// The scroll area's own margin at the left: with the spacing, 8 to the first cell.
const MARGIN: f32 = 6.0;
/// The room right of the last column.
const RIGHT_MARGIN: f32 = 8.0;
const CELL_FONT: f32 = 11.0;
const WORD_FONT: f32 = 10.0;
const ID4_FONT: f32 = 9.0;
const ID_FONT: f32 = 12.0;
/// The room above and below the titles' text.
const TITLE_ABOVE: f32 = 6.0;
const TITLE_BELOW: f32 = 2.0;
/// The label's font sizes: the usual 12, stepped down by half points while the name does not
/// fit; one line down to 9, and below that the name in two halves.
const NAME_LARGEST: f32 = 12.0;
const NAME_ONE_LINE: f32 = 9.0;
const NAME_SMALLEST: f32 = 5.0;

/// Draws `rows` under a title row from `columns`, in the room `ui` has left, and the detail window
/// of the cell `detail` has open. `sources` gives what that window draws from and the menu of
/// each row's label. The cells are painted as `painting` says: coloured by their state in Status
/// or by their size in `unit` in Sizes. In a row being checked, the ID cell takes the Checking
/// colours in both, and the label and the other cells in Status alone, but those holding a run's
/// outcome (`cells::shown`). A row that is off ([`Row::off`]) keeps its grey through both. In a
/// row being checked, and in every row with `running`, a button that waits
/// ([`crate::GridButton::waits`]) is greyed and reports no click, and a choice ([`Row::choice`])
/// is greyed and reports no pick. `id_salt` keeps the scroll position and the window apart from
/// another grid's. Returns what the member asked for: a folder opened, the help at a finding's
/// code, a finding's fix, an ID typed into a row's cell, a row's button or its checkbox, or
/// another option of a row's choice.
pub fn show(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    columns: &Columns,
    rows: &[Row],
    painting: Painting<'_>,
    detail: &mut Detail,
    sources: &mut Sources<'_>,
) -> GridResponse {
    let id = ui.make_persistent_id(id_salt);
    let layout = Layout::new(columns);
    let body_font = TextStyle::Body.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    let rows_top = title_row_height(ui);
    let last_title =
        ui.painter()
            .layout_no_wrap(columns.last_title.to_owned(), body_font.clone(), weak);
    // Every row's buttons or choice, not those of the rows in view: the width would change as
    // the rows scroll.
    let last_width = rows
        .iter()
        .map(|row| match &row.choice {
            Some(choice) => combo_width(ui, choice.options),
            None => buttons_width(ui, &row.actions),
        })
        .fold(last_title.size().x, f32::max);
    let width = layout.last + last_width + RIGHT_MARGIN;
    let height = rows_top
        + rows
            .iter()
            .map(|row| row_height(row) + columns.row_gap)
            .sum::<f32>();
    let mut entered_id = None;
    let mut row_button = None;
    let mut ticked = None;
    let mut picked = None;
    let mut sweeping = false;
    let scroll = egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            let left = area.left();
            let view = ui.clip_rect();
            // Sensed before the cells, so a click lands here only where nothing else takes it: on
            // the grid's empty space, which unpins.
            let empty = ui.interact(view, id.with("empty"), Sense::click());
            let mut found = Found::default();
            let mut top = area.top() + rows_top;
            let strip = title_strip(view, area, rows_top);
            let in_sight = egui::Rangef::new(strip.bottom(), view.bottom());
            for row in rows {
                let height = row_height(row);
                let span = egui::Rangef::new(top, top + height);
                // A row out of view, or behind the title row, is skipped: a cup's hundred rows
                // would otherwise give every frame thousands of nodes nobody sees.
                if in_sight.intersects(span) {
                    let mut grid = Grid {
                        off: row.off,
                        ..Grid::of_row(ui, &layout, left, id, painting, &row.key)
                    };
                    let answer = grid.row(row, top, &mut |place, response| {
                        let menu_open =
                            place == Place::Label && (sources.label_menu)(row, response);
                        found.record(&row.key, place, response, menu_open);
                        found.mark(detail, &row.key, place, response.rect);
                    });
                    sweeping |= grid.saw_sweep;
                    match answer {
                        Some(Answer::Id(text)) => {
                            entered_id = Some(EnteredId {
                                row: row.key.clone(),
                                text,
                            })
                        }
                        Some(Answer::Button(label)) => {
                            row_button = Some(RowButton {
                                row: row.key.clone(),
                                label,
                            })
                        }
                        Some(Answer::Tick) => ticked = Some(row.key.clone()),
                        Some(Answer::Pick(option)) => {
                            picked = Some(RowPick {
                                row: row.key.clone(),
                                option,
                            })
                        }
                        None => {}
                    }
                }
                top += height + columns.row_gap;
            }
            let double_clicked = detail.update(ui, &found, empty.clicked());
            if let Some(key) = detail.take_scroll_target()
                && let Some(cell) = cell_rect(&layout, rows, key, pos2(left, area.top() + rows_top))
            {
                scroll_to(ui, cell, rows_top);
            }
            cover_rows(ui, id, strip);
            let titles = Grid::of_titles(ui, &layout, left, id, painting);
            titles.titles(columns, strip.top() + SPACING, &body_font);
            let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            let bottom = area.bottom().max(view.bottom());
            for rule in layout.rules {
                let x = left + rule + RULE_AT + 0.5;
                ui.painter().vline(x, strip.top()..=bottom, stroke);
            }
            detail.paint_outline(ui, &found, strip.bottom());
            detail.paint_pin(ui, &found, strip.bottom());
            double_clicked
        });
    // A cell in flight asks for the next frame at once, so its sweep bar keeps moving;
    // with none drawn this frame, nothing asks.
    if sweeping {
        ui.ctx().request_repaint();
    }
    let contents = Contents {
        columns,
        rows,
        painting,
        catalog: sources.catalog,
        fixes: sources.fixes,
    };
    GridResponse {
        entered_id,
        row_button,
        ticked,
        picked,
        ..draw_window(ui, id, &scroll, &contents, detail, sources.pictures)
    }
}

/// The title row's height, the room above the first row.
fn title_row_height(ui: &egui::Ui) -> f32 {
    let title = TITLE_ABOVE + ui.text_style_height(&TextStyle::Body) + TITLE_BELOW;
    SPACING + title + SPACING
}

/// Scrolls the cell drawn at `cell` into view, under the title row, `title` high.
fn scroll_to(ui: &egui::Ui, cell: Rect, title: f32) {
    // Taller by the title row, so the cell lands under it rather than behind it.
    let target = cell.expand(OUTLINE_WIDTH);
    ui.scroll_to_rect(target.with_min_y(target.top() - title), None);
}

/// The strip the title row stands on, `height` high at the top of `view`, the part of the rows'
/// `area` in sight.
fn title_strip(view: Rect, area: Rect, height: f32) -> Rect {
    let top = view.top().max(area.top());
    Rect::from_x_y_ranges(view.x_range(), top..=top + height)
}

/// Fills `strip`, the title row's, once the rows are drawn, so that it covers those scrolled
/// under it and takes the pointer over them: a later widget wins the hit test.
fn cover_rows(ui: &egui::Ui, id: egui::Id, strip: Rect) {
    ui.painter()
        .rect_filled(strip, 0.0, ui.visuals().panel_fill);
    ui.interact(strip, id.with("cover"), Sense::click());
}

/// Draws the detail window over the rows that `scroll` holds, which returned the cell a
/// double-click landed on. Gives what the window or that double-click asked for, and whether the
/// rows overflow their room.
fn draw_window(
    ui: &egui::Ui,
    id: egui::Id,
    scroll: &egui::scroll_area::ScrollAreaOutput<Option<CellKey>>,
    contents: &Contents,
    detail: &mut Detail,
    pictures: &mut dyn FnMut(&PictureFile) -> Option<egui::TextureHandle>,
) -> GridResponse {
    let room = scroll.inner_rect;
    // At the pane's right, not the grid's: a view centred in a wider pane leaves room beside it.
    let place = room.with_max_x(ui.ctx().content_rect().right() - RIGHT_MARGIN);
    let window = detail.window(ui, id, place, title_row_height(ui), contents, pictures);
    let double_clicked = scroll.inner.as_ref();
    GridResponse {
        open: double_clicked
            .and_then(|cell| open_of(contents.rows, cell))
            .or(window.open),
        overflows: scroll.content_size.y > room.height(),
        ..window
    }
}

/// What a row asked of the grid this frame.
enum Answer {
    /// Enter confirmed the text typed into its ID cell.
    Id(String),
    /// A button of its message or of its last column was clicked: the button's label.
    Button(&'static str),
    /// Its checkbox was clicked.
    Tick,
    /// Another option of its choice was picked: the option's place among them.
    Pick(usize),
}

/// Where egui's memory keeps the text typed into the ID cell of the row `row`: keyed by the
/// row's key alone, so the text stays with the row when a new check moves it, and the tool
/// can empty it ([`clear_typed_id`]) without the grid.
fn typed_id_memory(row: &str) -> egui::Id {
    egui::Id::unique(("export_grid typed ID", row))
}

/// Empties the ID cell of the row keyed `row`: what the member typed there is dropped.
pub fn clear_typed_id(ctx: &egui::Context, row: &str) {
    ctx.data_mut(|data| data.remove::<String>(typed_id_memory(row)));
}

/// The text the member typed into the ID cell of the row `row`, if the cell holds any:
/// what [`clear_typed_id`] drops.
pub fn typed_id(ctx: &egui::Context, row: &str) -> Option<String> {
    ctx.data(|data| data.get_temp::<String>(typed_id_memory(row)))
}

/// A row's height: a line's for each of its lines, one at least.
fn row_height(row: &Row) -> f32 {
    let lines = match &row.body {
        RowBody::Lines(lines) => lines.len().max(1),
        RowBody::Messages(_) => 1,
    };
    (SQUARE + SPACING) * lines as f32
}

/// A label's height. In a grid whose lines are named, it spans its row's lines, without the
/// spacing after the last one. It is one square for a message row, for a row of no lines and
/// in a grid without line names, where a second line (the referees' positions past 23) only
/// continues the first.
fn label_height(layout: &Layout, row: &Row) -> f32 {
    match &row.body {
        RowBody::Lines(lines) if layout.line_name.is_some() && !lines.is_empty() => {
            let lines = lines.len() as f32;
            lines * SQUARE + (lines - 1.0) * SPACING
        }
        _ => SQUARE,
    }
}

/// Where the cell `key` stands on screen, whether its row is drawn or not, in a grid whose
/// left edge and first row's top are `origin`; `None` when no row has the cell.
fn cell_rect(layout: &Layout, rows: &[Row], key: &CellKey, origin: Pos2) -> Option<Rect> {
    let at = rows.iter().position(|row| row.key == key.row)?;
    let top = origin.y
        + rows[..at]
            .iter()
            .map(|row| row_height(row) + layout.row_gap)
            .sum::<f32>();
    let (x, width, line, height) = match key.place {
        Place::Label => (
            layout.label,
            LABEL_WIDTH,
            0,
            label_height(layout, &rows[at]),
        ),
        Place::Position { line, group, index } => {
            let RowBody::Lines(lines) = &rows[at].body else {
                return None;
            };
            let positions = lines.get(line)?.groups.get(group)?;
            let Position::Cell(cell) = positions.get(index)? else {
                return None;
            };
            let (start, column) = *layout.groups.get(group)?;
            let x = positions[..index].iter().fold(start, |x, position| {
                x + span(position, column) * (column + SPACING)
            });
            (x, column_width(cell.width), line, SQUARE)
        }
    };
    let line_top = top + (SQUARE + SPACING) * line as f32;
    Some(Rect::from_min_size(
        pos2(origin.x + x, line_top),
        vec2(width, height),
    ))
}

/// How many of its group's columns `position` takes, the group's columns `column` wide: a
/// wide cell in a group of square columns takes two.
fn span(position: &Position, column: f32) -> f32 {
    match position {
        Position::Cell(cell) if cell.width == Width::Wide && column == SQUARE => 2.0,
        Position::EmptyWide if column == SQUARE => 2.0,
        Position::Cell(_) | Position::Empty | Position::EmptyWide => 1.0,
    }
}

/// Where each column starts, from the grid's left edge.
struct Layout {
    /// The checkboxes' column and their tooltip, in a grid that has them
    /// ([`Columns::tick_tooltip`]).
    tick: Option<(f32, &'static str)>,
    label: f32,
    id: Option<f32>,
    line_name: Option<f32>,
    /// The two vertical lines' columns.
    rules: [f32; 2],
    /// Each column group's start and its columns' width.
    groups: Vec<(f32, f32)>,
    /// The last column, right of the second vertical line.
    last: f32,
    /// The empty space under every row.
    row_gap: f32,
}

impl Layout {
    fn new(columns: &Columns) -> Layout {
        let tick = columns.tick_tooltip.map(|tooltip| (TICK_GAP, tooltip));
        let mut x = match tick {
            Some((tick, _)) => tick + TICK + TICK_GAP,
            None => MARGIN + SPACING,
        };
        let label = take(&mut x, LABEL_WIDTH);
        let id = columns.id_title.map(|_| take(&mut x, ID_WIDTH));
        let line_name = columns.line_names.then(|| take(&mut x, LINE_NAME_WIDTH));
        let first = take(&mut x, RULE_WIDTH);
        let mut groups = Vec::new();
        for (index, group) in columns.groups.iter().enumerate() {
            if index > 0 {
                take(&mut x, GAP);
            }
            let column = column_width(group.width);
            groups.push((x, column));
            for _ in 0..group.columns {
                take(&mut x, column);
            }
        }
        let second = take(&mut x, RULE_WIDTH);
        Layout {
            tick,
            label,
            id,
            line_name,
            rules: [first, second],
            groups,
            last: x,
            row_gap: columns.row_gap,
        }
    }
}

/// A column `width` wide at `x`, which then moves past it and the spacing after it; returns
/// where the column starts.
fn take(x: &mut f32, width: f32) -> f32 {
    let at = *x;
    *x += width + SPACING;
    at
}

/// The width `Grid::buttons` draws `buttons` in, the gaps between them included.
fn buttons_width(ui: &egui::Ui, buttons: &[GridButton]) -> f32 {
    let font = TextStyle::Button.resolve(ui.style());
    let padding = 2.0 * ui.spacing().button_padding.x;
    let widths: f32 = buttons
        .iter()
        .map(|button| {
            let text = ui.painter().layout_no_wrap(
                button.label.to_owned(),
                font.clone(),
                Color32::PLACEHOLDER,
            );
            text.size().x + padding
        })
        .sum();
    widths + MESSAGE_GAP * buttons.len().saturating_sub(1) as f32
}

/// What `message`'s buttons leave of `room`, the width it has for them and its text.
fn message_room(ui: &egui::Ui, message: &RowMessage, room: f32) -> f32 {
    let buttons = if message.buttons.is_empty() {
        0.0
    } else {
        MESSAGE_GAP + buttons_width(ui, &message.buttons)
    };
    (room - buttons).max(0.0)
}

/// `text` on one line, cut with an ellipsis when it is wider than `room`.
fn cut(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    colour: Color32,
    room: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
    painter.layout_job(job)
}

/// The colour a row's message in `tone` is written in.
pub(crate) fn tone_colour(tone: Tone, visuals: &egui::Visuals) -> Color32 {
    match tone {
        Tone::Warning => visuals.warn_fg_color,
        Tone::Error => visuals.error_fg_color,
    }
}

/// Whether the buttons that wait and the choice are greyed for the row keyed `row`: it is being
/// checked, or a run is in flight.
pub(crate) fn in_flight(painting: Painting<'_>, row: &str) -> bool {
    painting.checking.reads(row) || painting.running
}

/// Adds `button`, which says `tooltip` on hover. With `greyed` it takes no click, and says that
/// instead.
pub(crate) fn button_or_why(
    ui: &mut egui::Ui,
    button: egui::Button<'_>,
    tooltip: Option<&str>,
    greyed: Option<&str>,
) -> egui::Response {
    let response = add_enabled(ui, greyed.is_none(), button);
    match (greyed, tooltip) {
        (Some(why), _) => response.on_disabled_hover_text(why),
        (None, Some(tooltip)) => response.on_hover_text(tooltip),
        (None, None) => response,
    }
}

/// Takes the click on `greyed`, a greyed widget of a row. egui gives a disabled widget no click,
/// so it would land on the grid's empty space under it, which unpins.
fn keep_click(ui: &egui::Ui, greyed: &egui::Response) {
    ui.interact(greyed.rect, greyed.id.with("greyed"), Sense::CLICK);
}

/// The width of a cell, or of a column, of `width`.
fn column_width(width: Width) -> f32 {
    match width {
        Width::Square => SQUARE,
        Width::Wide => WIDE,
    }
}

/// What painting one row, or the title row, needs.
struct Grid<'a> {
    ui: &'a mut egui::Ui,
    layout: &'a Layout,
    /// The grid's left edge on screen.
    left: f32,
    id: egui::Id,
    /// The row is off ([`Row::off`]).
    off: bool,
    /// The row is being checked ([`Painting::checking`]).
    checking: bool,
    /// The row's buttons that wait and its choice are greyed ([`in_flight`]).
    in_flight: bool,
    colouring: Colouring,
    unit: Unit,
    /// A cell drawn this row has a sweep bar: the grid asks for the next frame.
    saw_sweep: bool,
}

impl<'a> Grid<'a> {
    /// What painting the title row of the view `id` needs.
    fn of_titles(
        ui: &'a mut egui::Ui,
        layout: &'a Layout,
        left: f32,
        id: egui::Id,
        painting: Painting<'_>,
    ) -> Grid<'a> {
        Grid {
            ui,
            layout,
            left,
            id: id.with("titles"),
            off: false,
            checking: false,
            in_flight: false,
            colouring: painting.colouring,
            unit: painting.unit,
            saw_sweep: false,
        }
    }

    /// What painting the row keyed `row` in the view `id` needs, the row not being off.
    fn of_row(
        ui: &'a mut egui::Ui,
        layout: &'a Layout,
        left: f32,
        id: egui::Id,
        painting: Painting<'_>,
        row: &str,
    ) -> Grid<'a> {
        Grid {
            // Not from the row's place: a label's open menu would pass to the row a new check
            // puts in that place, and act on that row's export.
            id: id.with(row),
            checking: painting.checking.reads(row),
            in_flight: in_flight(painting, row),
            ..Grid::of_titles(ui, layout, left, id, painting)
        }
    }

    /// The title row, its text's top at `top`.
    fn titles(&self, columns: &Columns, top: f32, font: &FontId) {
        let layout = self.layout;
        let title_top = top + TITLE_ABOVE;
        self.title("Team", layout.label, None, title_top, font);
        if let (Some(title), Some(x)) = (columns.id_title, layout.id) {
            self.title(title, x, Some(ID_WIDTH), title_top, font);
        }
        for (group, (x, column)) in columns.groups.iter().zip(&layout.groups) {
            let centred = (group.width == Width::Wide).then_some(*column);
            self.title(group.title, *x, centred, title_top, font);
        }
        self.title(columns.last_title, layout.last, None, title_top, font);
    }

    /// A title in the weak text at `x`, or centred over the `centred` points from `x`.
    fn title(&self, text: &str, x: f32, centred: Option<f32>, top: f32, font: &FontId) {
        let colour = self.ui.visuals().weak_text_color();
        let (at, align) = match centred {
            Some(width) => (pos2(self.left + x + width / 2.0, top), Align2::CENTER_TOP),
            None => (pos2(self.left + x, top), Align2::LEFT_TOP),
        };
        let rect = self
            .ui
            .painter()
            .text(at, align, text, font.clone(), colour);
        self.node(rect, self.id.with(text), text, Sense::hover());
    }

    /// One row, its first line's top at `top`; `on_cell` takes each cell's place and its
    /// response to the pointer, the label's included. Returns what the row asked this frame:
    /// an ID its cell confirmed, a button clicked, its message's or its last column's, another
    /// option picked in its choice, or a click on its checkbox.
    fn row(
        &mut self,
        row: &Row,
        top: f32,
        on_cell: &mut impl FnMut(Place, &egui::Response),
    ) -> Option<Answer> {
        let layout = self.layout;
        let label_rect = Rect::from_min_size(
            pos2(self.left + layout.label, top),
            vec2(LABEL_WIDTH, label_height(layout, row)),
        );
        let label = self.label(&row.label, label_rect);
        on_cell(Place::Label, &label);
        let ticked = match (row.tick, layout.tick) {
            (Some(ticked), Some((x, tooltip))) => {
                self.tick(ticked, tooltip, label.id, pos2(self.left + x, top))
            }
            _ => false,
        };
        let entered = match (&row.id, layout.id) {
            (Some(id), Some(x)) => self.id_cell(id, &row.key, self.rect(x, top, ID_WIDTH)),
            _ => None,
        };
        let body = match &row.body {
            RowBody::Lines(lines) => {
                for (line_index, line) in lines.iter().enumerate() {
                    let line_top = top + (SQUARE + SPACING) * line_index as f32;
                    let id = self.id.with(line_index);
                    self.line(line, line_top, id, &mut |group, index, response| {
                        let place = Place::Position {
                            line: line_index,
                            group,
                            index,
                        };
                        on_cell(place, response);
                    });
                }
                None
            }
            RowBody::Messages(messages) => {
                let mut x = self.left + layout.groups.first().map_or(layout.last, |(x, _)| *x);
                let mut clicked = None;
                for (index, message) in messages.iter().enumerate() {
                    let (right, answer) = self.message(message, x, top, index);
                    x = right + MESSAGE_GAP;
                    clicked = clicked.or(answer);
                }
                clicked.map(Answer::Button)
            }
        };
        let last = self.left + layout.last;
        let asked = match &row.choice {
            Some(choice) => {
                let height = row_height(row) - SPACING;
                self.choice(choice, label.id, pos2(last, top), height)
                    .map(Answer::Pick)
            }
            None => {
                let id = self.id.with("actions");
                let (action, _) = self.buttons(id, &row.actions, last, top);
                action.map(Answer::Button)
            }
        };
        // The row is drawn whole on Enter's frame too, so its cells never blink out.
        entered
            .map(Answer::Id)
            .or(body)
            .or(asked)
            .or(ticked.then_some(Answer::Tick))
    }

    /// The row's checkbox, in the column whose top left corner on the row's first line is
    /// `at`: `ticked` or not, with `tooltip`. A screen reader names it by the label whose id
    /// is `label`. Returns whether it was clicked.
    fn tick(&mut self, mut ticked: bool, tooltip: &str, label: egui::Id, at: Pos2) -> bool {
        // The whole id, not a salt: egui adds to a salt how many children the grid has drawn,
        // so a scroll would take the keyboard's focus off the box.
        let mut cell = self.ui.new_child(
            UiBuilder::new()
                .scope_id(self.id.with("tick"))
                .max_rect(Rect::from_min_size(at, vec2(TICK, SQUARE)))
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        // egui makes a checkbox at least this wide and tall.
        cell.spacing_mut().interact_size.y = TICK;
        checkbox_without_text(&mut cell, &mut ticked)
            .labelled_by(label)
            .on_hover_text(tooltip)
            .clicked()
    }

    /// The row's choice: a combo from `at`, centred on the `height` points under it. A screen
    /// reader names it by the label whose id is `label`. Returns the option picked this frame,
    /// in the list or with the wheel, when it is not the one shown.
    fn choice(
        &mut self,
        choice: &RowChoice,
        label: egui::Id,
        at: Pos2,
        height: f32,
    ) -> Option<usize> {
        let width = combo_width(self.ui, choice.options);
        // The whole id, as the checkbox's: a scroll must neither close the open list nor hand
        // it to another row.
        let mut cell = self.ui.new_child(
            UiBuilder::new()
                .scope_id(self.id.with("choice"))
                .max_rect(Rect::from_min_size(at, vec2(width, height)))
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        let greyed = choice.held || self.in_flight;
        let mut picked = choice.picked;
        let combo = add_enabled_ui(&mut cell, !greyed, |ui| {
            egui::ComboBox::from_id_salt("options")
                .selected_text(choice.options[picked])
                .width(width)
                .show_ui(ui, |ui| {
                    for (option, text) in choice.options.iter().enumerate() {
                        combo_item(ui, &mut picked, option, *text);
                    }
                })
                .response
        })
        .inner
        .labelled_by(label);
        let steps = wheel_steps(&cell, &combo);
        if let Some(next) = step_choice(0..choice.options.len(), &picked, steps) {
            picked = next;
        }
        if greyed && egui::ComboBox::is_open(cell.ctx(), combo.id) {
            // A check can start by itself while the list is open, and the list of a greyed combo
            // still takes clicks.
            egui::Popup::close_all(cell.ctx());
            cell.ctx().request_repaint();
        }
        if greyed {
            keep_click(&cell, &combo);
        }
        let tooltip = if self.in_flight && !choice.held {
            choice.waits
        } else {
            &choice.tooltip
        };
        combo.on_hover_text(tooltip).on_disabled_hover_text(tooltip);
        (!greyed && picked != choice.picked).then_some(picked)
    }

    /// One message of a `Messages` row, its text from `x` (in the window, as the painter's
    /// are) then its buttons, on the line whose top is `top`; returns its right edge, its
    /// last button's or its text's, and the label of a button clicked this frame. The two end
    /// before the second vertical line: a text too long for that is cut, and whole on hover.
    fn message(
        &mut self,
        message: &RowMessage,
        x: f32,
        top: f32,
        index: usize,
    ) -> (f32, Option<&'static str>) {
        let colour = tone_colour(message.tone, self.ui.visuals());
        let font = TextStyle::Body.resolve(self.ui.style());
        let end = self.left + self.layout.rules[1];
        let room = Rangef::new(x, x + message_room(self.ui, message, end - x));
        let id = self.id.with(("message", index));
        let (text, is_cut) = self.line_of_text(id, &message.text, font, colour, room, top);
        let rect = text.rect;
        if is_cut {
            text.on_hover_text(&message.text);
        }
        if message.buttons.is_empty() {
            return (rect.right(), None);
        }
        let (clicked, right) = self.buttons(
            self.id.with(("buttons", index)),
            &message.buttons,
            rect.right() + MESSAGE_GAP,
            top,
        );
        (right, clicked)
    }

    /// A message's or the last column's buttons, left to right from `x` on the line whose top is
    /// `top`; returns the label of the one clicked and the last one's right edge. While the row is
    /// being checked or a run is in flight, one that waits is greyed, its tooltip saying why, and
    /// takes no click. They are drawn in a child of the grid's `Ui`, which allocates nothing in it:
    /// the rows' area keeps the size the rows give it. `id` is the child's, one for each message's
    /// buttons and one for the last column's.
    fn buttons(
        &mut self,
        id: egui::Id,
        row_buttons: &[GridButton],
        x: f32,
        top: f32,
    ) -> (Option<&'static str>, f32) {
        let room = Rect::from_min_max(pos2(x, top), pos2(f32::INFINITY, top + SQUARE));
        // The whole id, as the checkbox's: a row that comes above must not take the keyboard's
        // focus off a button, nor lose a press on it.
        let mut buttons = self.ui.new_child(
            UiBuilder::new()
                .scope_id(id)
                .max_rect(room)
                .layout(egui::Layout::left_to_right(Align::Center)),
        );
        buttons.spacing_mut().item_spacing.x = MESSAGE_GAP;
        let mut clicked = None;
        let mut right = x;
        for button in row_buttons {
            let greyed = button.waits.filter(|_| self.in_flight);
            let widget = egui::Button::new(button.label);
            let tooltip = button.tooltip.as_deref();
            // An id per label: a press on Disable, released once a check has put Enable in its
            // place, would otherwise click Enable.
            let response = buttons
                .push_id(button.label, |ui| {
                    button_or_why(ui, widget, tooltip, greyed)
                })
                .inner;
            if greyed.is_some() {
                keep_click(&buttons, &response);
            }
            right = right.max(response.rect.right());
            if response.clicked() {
                clicked = Some(button.label);
            }
        }
        (clicked, right)
    }

    /// One line of cells, its top at `top`; `on_cell` takes each cell's column group, its
    /// index in the group and its response to the pointer.
    fn line(
        &mut self,
        line: &Line,
        top: f32,
        id: egui::Id,
        on_cell: &mut impl FnMut(usize, usize, &egui::Response),
    ) {
        if let (Some(name), Some(x)) = (line.name, self.layout.line_name) {
            let at = pos2(self.left + x + LABEL_PADDING, top + SQUARE / 2.0);
            let font = TextStyle::Body.resolve(self.ui.style());
            let colour = self.ui.visuals().weak_text_color();
            let rect = self
                .ui
                .painter()
                .text(at, Align2::LEFT_CENTER, name, font, colour);
            self.node(rect, id.with("name"), name, Sense::hover());
        }
        for (group_index, (positions, (start, column))) in
            line.groups.iter().zip(&self.layout.groups).enumerate()
        {
            let mut x = *start;
            for (index, position) in positions.iter().enumerate() {
                match position {
                    Position::Empty => {
                        let colour = palette(self.ui.visuals()).faint_fill;
                        let rect = self.rect(x, top, *column);
                        self.ui.painter().rect_filled(rect, RADIUS, colour);
                    }
                    Position::EmptyWide => {
                        let colour = palette(self.ui.visuals()).faint_fill;
                        let rect = self.rect(x, top, column_width(Width::Wide));
                        self.ui.painter().rect_filled(rect, RADIUS, colour);
                    }
                    Position::Cell(cell) => {
                        let rect = self.rect(x, top, column_width(cell.width));
                        let response = self.cell(cell, rect, id.with((group_index, index)));
                        on_cell(group_index, index, &response);
                    }
                }
                x += span(position, *column) * (column + SPACING);
            }
        }
    }

    /// A rectangle one line high and `width` wide, at `x` from the grid's left.
    fn rect(&self, x: f32, top: f32, width: f32) -> Rect {
        Rect::from_min_size(pos2(self.left + x, top), vec2(width, SQUARE))
    }

    /// The state and ring `cell` is drawn in (`cells::shown`).
    fn shown(&self, cell: &Cell) -> (CellState, Option<Outline>) {
        crate::cells::shown(cell, self.checking)
    }

    /// The look `cell` is painted in: its state and ring in Status, its size in Sizes, the
    /// grey of a row that is off in both.
    fn look_of(
        &self,
        cell: &Cell,
        state: CellState,
        outline: Option<Outline>,
    ) -> crate::cells::Look {
        if self.off {
            return off_look(self.ui.visuals());
        }
        match self.colouring {
            Colouring::Status => look(state, outline, self.ui.visuals()),
            Colouring::Sizes => size_look(cell, self.unit, self.ui.visuals()),
        }
    }

    /// A cell's background (`cells::paint`); returns its text's colour.
    fn background(&self, cell: &Cell, rect: Rect) -> Color32 {
        let (state, outline) = self.shown(cell);
        let look = self.look_of(cell, state, outline);
        paint(self.ui.painter(), &look, rect);
        look.text
    }

    /// A cell: its fill, a kit's menu icon along its foot when the state shows one, or in the
    /// Sizes colouring when the cell has a size in the unit,
    /// its ring, its sweep bar while it is in flight, then its text, at the cell's top
    /// when an icon shows and centred without one; returns its response to the pointer.
    fn cell(&mut self, cell: &Cell, rect: Rect, id: egui::Id) -> egui::Response {
        let (state, outline) = self.shown(cell);
        let look = self.look_of(cell, state, outline);
        let painter = self.ui.painter();
        paint_fill(painter, &look, rect);
        let icon_shows = match self.colouring {
            Colouring::Status => shows_icon(state),
            Colouring::Sizes => cell.size.and_then(|size| size.bytes(self.unit)).is_some(),
        };
        let icon = cell.kit_icon.filter(|_| !self.off && icon_shows);
        if let Some(icon) = icon {
            paint_swatch(painter, icon, rect);
        }
        // The ring goes over the swatch: the draft's `.ol` stands over both.
        paint_ring(painter, &look, rect);
        if let Some(since) = cell.processing_since {
            paint_sweep(
                painter,
                rect,
                since,
                self.ui.ctx().input(|input| input.time),
                self.ui.visuals(),
            );
            self.saw_sweep = true;
        }
        let (at, align) = if icon.is_some() {
            (
                pos2(rect.center().x, rect.top() + KIT_LABEL_TOP),
                Align2::CENTER_TOP,
            )
        } else {
            (rect.center(), Align2::CENTER_CENTER)
        };
        let size = match cell.text_size {
            TextSize::Usual => CELL_FONT,
            TextSize::Word => WORD_FONT,
            TextSize::Id => ID4_FONT,
        };
        painter.text(at, align, &cell.text, FontId::monospace(size), look.text);
        self.node(rect, id, &cell.text, Sense::click())
    }

    /// The team label: its background, then its name at the left, smaller or in two lines
    /// when it does not fit at the usual size; returns its response to the pointer. What does
    /// not fit at the smallest size either ends at the label's edge.
    fn label(&self, label: &Cell, rect: Rect) -> egui::Response {
        let colour = self.background(label, rect);
        let painter = self.ui.painter_at(rect);
        let (lines, size) = name_lines(&painter, &label.text);
        let line_height = size + 1.0;
        let first = rect.center().y - line_height * (lines.len() - 1) as f32 / 2.0;
        for (index, line) in lines.iter().enumerate() {
            let at = pos2(
                rect.left() + LABEL_PADDING,
                first + line_height * index as f32,
            );
            painter.text(
                at,
                Align2::LEFT_CENTER,
                line,
                FontId::monospace(size),
                colour,
            );
        }
        self.node(rect, self.id.with("label"), &label.text, Sense::click())
    }

    /// The ID cell of the row keyed `row`: the ID in the strong text on the widgets' grey,
    /// nothing, or `???` on the error red, there as a field to type into when the cell has a
    /// tooltip; each with its tooltip on hover. While the row is being checked, the cell takes the
    /// Checking colours and offers no field: it holds no run's outcome to keep. In a row that
    /// is off, being checked or not, it keeps its own fill and its text is the row's grey.
    /// Returns the field's text when Enter confirmed it this frame.
    fn id_cell(&mut self, id: &IdCell, row: &str, rect: Rect) -> Option<String> {
        let visuals = self.ui.visuals();
        let (fill, colour, text, tooltip) = match id {
            IdCell::Known(text) => (
                visuals.widgets.inactive.bg_fill,
                visuals.strong_text_color(),
                text.as_str(),
                Some("From the teams list"),
            ),
            IdCell::Blank { tooltip } => (
                visuals.widgets.inactive.bg_fill,
                Color32::TRANSPARENT,
                "",
                *tooltip,
            ),
            IdCell::Missing { tooltip } => (
                visuals.error_fg_color,
                text_colour(visuals.error_fg_color, visuals),
                "???",
                tooltip.as_deref(),
            ),
        };
        let field = match (self.checking, id) {
            (false, IdCell::Missing { tooltip: Some(_) }) => tooltip,
            _ => None,
        };
        let (fill, colour) = if self.off {
            (fill, off_look(visuals).text)
        } else if self.checking {
            let checking_look = look(CellState::Checking, None, visuals);
            (checking_look.fill, checking_look.text)
        } else {
            (fill, colour)
        };
        let painter = self.ui.painter();
        painter.rect_filled(rect, RADIUS, fill);
        if field.is_none() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                FontId::monospace(ID_FONT),
                colour,
            );
        }
        // It senses clicks, though nothing reacts to them, so a click on it is not one on the
        // grid's empty space, which unpins.
        let cell = self.node(rect, self.id.with("id"), text, Sense::click());
        if let Some(tooltip) = tooltip {
            cell.on_hover_text(tooltip);
        }
        field.and_then(|tooltip| self.id_field(row, tooltip, rect))
    }

    /// The field inside a missing ID's cell `rect`, `???` its hint, with `tooltip`. What the
    /// member types stays in egui's memory ([`typed_id_memory`]). Returns the text when
    /// Enter confirmed it this frame; Esc leaves the field and keeps the text.
    fn id_field(&mut self, row: &str, tooltip: &str, rect: Rect) -> Option<String> {
        let stored = typed_id_memory(row);
        let field_id = stored.with("field");
        let mut text = self
            .ui
            .data(|data| data.get_temp::<String>(stored))
            .unwrap_or_default();
        // Read before the field takes this frame's Enter: egui's `lost_focus` stays true for
        // two frames after the field lost its focus (to Esc, to a click elsewhere), and an
        // Enter pressed then is not the field's.
        let focused = self.ui.memory(|memory| memory.has_focus(field_id));
        let field = TextEdit::singleline(&mut text)
            .id(field_id)
            .hint_text("???")
            .font(FontId::monospace(ID_FONT))
            .align(Align2::CENTER_CENTER)
            .margin(egui::Margin::symmetric(2, 2));
        // A child `Ui` allocates nothing in the grid's: the rows' area keeps the size the
        // rows give it.
        let mut cell = self.ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(ID_FIELD_INSET))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        let response = cell.add(field).on_hover_text(tooltip);
        if response.changed() {
            cell.data_mut(|data| data.insert_temp(stored, text.clone()));
        }
        let entered =
            focused && response.lost_focus() && cell.input(|input| input.key_pressed(Key::Enter));
        entered.then_some(text)
    }

    /// `text` from the start of `room` on the line whose top is `top`, cut to `room` ([`cut`]).
    /// Its node, `id`, reads it whole. Returns the node's response, and whether the text is cut.
    fn line_of_text(
        &self,
        id: egui::Id,
        text: &str,
        font: FontId,
        colour: Color32,
        room: Rangef,
        top: f32,
    ) -> (egui::Response, bool) {
        let painter = self.ui.painter();
        let galley = cut(painter, text, font, colour, room.span());
        let is_cut = galley.elided;
        let middle = pos2(room.min, top + SQUARE / 2.0);
        let rect = Align2::LEFT_CENTER.anchor_size(middle, galley.size());
        painter.galley(rect.min, galley, colour);
        (self.node(rect, id, text, Sense::hover()), is_cut)
    }

    /// A node for `rect`, read as `text`: what a screen reader, and a test, finds of a
    /// painted cell or title. It senses the pointer as `sense` says.
    fn node(&self, rect: Rect, id: egui::Id, text: &str, sense: Sense) -> egui::Response {
        let response = self.ui.interact(rect, id, sense);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        response
    }
}

/// The label's lines and their font size (the draft's `nameSize` and `nameLines`, the text
/// measured rather than estimated): the largest half-point size from 12 down to 9 at which
/// `name` fits one line; else its two halves, one over the other, at 9 or at what the first
/// half needs.
fn name_lines(painter: &egui::Painter, name: &str) -> (Vec<String>, f32) {
    let fits = |text: &str, size: f32| {
        let galley = painter.layout_no_wrap(
            text.to_owned(),
            FontId::monospace(size),
            Color32::PLACEHOLDER,
        );
        galley.size().x <= LABEL_TEXT_WIDTH
    };
    let largest = |text: &str, smallest: f32| {
        let mut size = NAME_LARGEST;
        while size > smallest && !fits(text, size) {
            size -= 0.5;
        }
        size
    };
    let size = largest(name, NAME_ONE_LINE);
    if fits(name, size) {
        return (vec![name.to_owned()], size);
    }
    let half = name.chars().count().div_ceil(2);
    let cut = name
        .char_indices()
        .nth(half)
        .map_or(name.len(), |(at, _)| at);
    let (first, second) = name.split_at(cut);
    let size = largest(first, NAME_SMALLEST).min(NAME_ONE_LINE);
    (vec![first.to_owned(), second.to_owned()], size)
}

#[cfg(test)]
mod tests;

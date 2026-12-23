//! An export's map: a box per folder or file of the old export on the left, a box per
//! folder or file of the upgraded one on the right, and a line from each old box to every
//! place it goes. Each box stands for cells of the export's [`Row`](crate::Row), so its
//! state, its window and its pin are theirs. [`show_maps`] draws the exports' maps one under
//! the other, and [`map_legend`] says what the lines' colours mean.

use std::sync::Arc;

use egui::epaint::CubicBezierShape;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, FontId, Galley, Id, Rangef, Rect, RichText, Sense, Stroke, StrokeKind,
    TextStyle, Vec2, pos2, vec2,
};
use studio_core::theme::palette;
use studio_core::widgets::{combo_width, dashed_rect};

use super::{
    Grid, LABEL_WIDTH, Layout, MESSAGE_GAP, SPACING, SQUARE, TITLE_ABOVE, buttons_width,
    draw_window, scroll_to, title_cover, title_row_height, tone_colour,
};
use crate::cells::{CellState, Colouring, Outline, Painting, RADIUS, look, paint, shown};
use crate::detail::{
    Contents, Detail, Found, GridResponse, Place, RowButton, RowPick, Sources, cell_at,
};
use crate::legend::bar;
use crate::rows::{Columns, Row, RowBody, RowChoice, RowMessage};

/// The room at the left and the right of the exports.
const SIDE_MARGIN: f32 = 8.0;
/// How much of the width between the margins a column of boxes takes.
const COLUMN: f32 = 0.38;
/// A box's height, the room between two boxes, and what a section's end adds to it.
const BOX_HEIGHT: f32 = 22.0;
const BOX_GAP: f32 = 3.0;
const SECTION_GAP: f32 = 12.0;
/// The room between an export's head and its boxes, and under each export, below the room its
/// last box or its head leaves.
const HEAD_GAP: f32 = 6.0;
const EXPORT_GAP: f32 = 20.0;
/// The width of the stripe inside a box's left edge.
const STRIPE: f32 = 4.0;
/// The side of a box's state square, and its distance from the box's left edge.
const STATE: f32 = 14.0;
const STATE_AT: f32 = 10.0;
/// The room between a box's square, its text and its note, and right of the note.
const PADDING: f32 = 6.0;
/// A line's width, and its width while the pointer is on the box at one of its ends.
const LINE: f32 = 1.5;
const FOCUSED_LINE: f32 = 2.5;
/// The opacity of a line whose upgraded box is not written yet.
const RESTING: f32 = 0.4;
/// The opacity of the boxes and lines the pointer's box has no part in.
const DIMMED: f32 = 0.15;
/// How long the dimming outlasts the pointer's leaving, so going from box to box does not
/// flicker.
const FOCUS_KEPT: f64 = 0.12;
/// The dash and the gap of a line to what is left out, and of one that carries information.
const LEFT_OUT_DASHES: [f32; 2] = [5.0, 4.0];
const INFORMATION_DASHES: [f32; 2] = [6.0, 5.0];
/// The legend's line samples' length and width.
const SAMPLE: f32 = 22.0;
const SAMPLE_LINE: f32 = 2.0;
/// The room between a sample and its name, and between two of the legend's entries.
const SAMPLE_GAP: f32 = 4.0;
const ENTRY_GAP: f32 = 16.0;
/// The two sides, by their place in [`Block::boxes`].
const OLD: usize = 0;
const UPGRADED: usize = 1;

/// What a box holds and a line carries, which gives its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapKind {
    /// A player's or a referee's folder.
    Players,
    /// A boots or gloves folder.
    Items,
    /// The kits' files.
    Kits,
    /// The team's own files: the Note, the portraits, the logo.
    TeamFiles,
    /// What the upgrade leaves out.
    LeftOut,
}

/// A folder or file of an export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapBox {
    /// Its path in the export.
    pub text: String,
    /// The weak text at the box's right end: what the folder is made of, or who uses it.
    pub note: Option<String>,
    /// What it holds.
    pub kind: MapKind,
    /// The cells it stands for, one at least.
    pub cells: Vec<Place>,
    /// It is the last of its section: more room follows it than any other box.
    pub ends_section: bool,
}

/// A line from an old box to an upgraded one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapLine {
    /// Its old box, by its place in [`ExportMap::old`].
    pub from: usize,
    /// Its upgraded box, by its place in [`ExportMap::upgraded`].
    pub to: usize,
    /// What it carries.
    pub kind: MapKind,
    /// The old box is only read for what the upgraded one says, and none of its files goes
    /// there: the line is dashed.
    pub information: bool,
}

/// One export's boxes, each side's from the top down, and the lines between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportMap {
    /// The old export's path, as the head of its block shows it. The upgraded one's is the
    /// `To` of the row's label ([`Cell::to`](crate::Cell::to)).
    pub old_name: String,
    /// The old export's boxes; none until the export has been read.
    pub old: Vec<MapBox>,
    /// The upgraded export's boxes.
    pub upgraded: Vec<MapBox>,
    /// The lines.
    pub lines: Vec<MapLine>,
}

/// What [`show_maps`] draws: the exports, each by its row and its map.
pub struct Maps<'a> {
    /// What the detail windows look like and say ([`Columns::window`]).
    pub columns: &'a Columns,
    /// The exports' rows, as [`show`](crate::show) takes them.
    pub rows: &'a [Row],
    /// Each row's map, in the same order.
    pub maps: &'a [ExportMap],
    /// The titles over the old and the upgraded column.
    pub titles: [&'static str; 2],
    /// The texts of a choice's options, in place of the row's own ([`RowChoice::options`]).
    pub options: &'static [&'static str],
}

/// Draws each export of `maps` as a block, in the room `ui` has left: its head, then its boxes
/// and the lines between them. A row of [`RowBody::Messages`] has its messages in the head and
/// no box.
///
/// It takes what [`show`](crate::show) takes and answers as it does, with the same cell states,
/// detail window and pin. Of a row it leaves out [`Row::tick`], [`Row::id`], [`Row::actions`]
/// and [`Row::off`], and it always paints in [`Colouring::Status`].
///
/// A box shows the worst state among its cells, or a run's outcome once every one has it, and
/// acts for the first cell in that state. While the pointer is on a box, the export's boxes and
/// lines that have no part in it are dimmed.
pub fn show_maps(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    maps: &Maps<'_>,
    painting: Painting<'_>,
    detail: &mut Detail,
    sources: &mut Sources<'_>,
) -> GridResponse {
    let painting = Painting {
        colouring: Colouring::Status,
        ..painting
    };
    let id = ui.make_persistent_id(id_salt);
    let layout = Layout::new(maps.columns);
    let rows_top = title_row_height(ui);
    let choice_width = combo_width(ui, maps.options);
    let go_to = detail.take_scroll_target().cloned();
    let mut row_button = None;
    let mut picked = None;
    let scroll = egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let sides = sides(ui.available_rect_before_wrap().x_range());
            let blocks: Vec<Block> = maps
                .rows
                .iter()
                .zip(maps.maps)
                .map(|(row, map)| Block::new(ui, row, map, sides, choice_width))
                .collect();
            let blocks_height: f32 = blocks.iter().map(|block| block.height + EXPORT_GAP).sum();
            let size = vec2(ui.available_width(), rows_top + blocks_height);
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let view = ui.clip_rect();
            // Sensed before the boxes, so a click lands here only where nothing else takes it: on
            // the empty space, which unpins.
            let empty = ui.interact(view, id.with("empty"), Sense::click());
            let mut found = Found::default();
            let mut target = None;
            let mut top = area.top() + rows_top;
            for block in &blocks {
                let row = block.row;
                let checking = painting.checking.reads(&row.key);
                if let Some(cell) = go_to.as_ref().filter(|cell| cell.row == row.key) {
                    target = match cell.place {
                        Place::Label => Some(block.label_rect(top)),
                        Place::Position { .. } => {
                            let placed = block.placed(top, checking);
                            stands_on(&placed, cell.place).first().copied()
                        }
                    };
                }
                // An export out of view is skipped, as the grid skips a row.
                if view
                    .y_range()
                    .intersects(Rangef::new(top, top + block.height))
                {
                    let mut grid = Grid::of_row(ui, &layout, area.left(), id, painting, &row.key);
                    let label = grid.label(&row.label, block.label_rect(top));
                    let menu_open = (sources.label_menu)(row, &label);
                    found.record(&row.key, Place::Label, &label, menu_open);
                    found.mark(detail, &row.key, Place::Label, label.rect);
                    let (clicked, option) = block.head(&mut grid, top, maps.options, label.id);
                    if let Some(label) = clicked {
                        row_button = Some(RowButton {
                            row: row.key.clone(),
                            label,
                        });
                    }
                    if let Some(option) = option {
                        picked = Some(RowPick {
                            row: row.key.clone(),
                            option,
                        });
                    }
                    block.map(&grid, &block.placed(top, checking), detail, &mut found);
                }
                top += block.height + EXPORT_GAP;
            }
            let double_clicked = detail.update(ui, &found, empty.clicked());
            if let Some(cell) = target {
                scroll_to(ui, cell, rows_top);
            }
            let cover = title_cover(ui, id, area, rows_top);
            let font = TextStyle::Body.resolve(ui.style());
            let titles = Grid::of_titles(ui, &layout, 0.0, id, painting);
            for (title, side) in maps.titles.iter().zip(sides) {
                let title_top = cover.top() + SPACING + TITLE_ABOVE;
                titles.title(title, side.min, None, title_top, &font);
            }
            detail.paint_outline(ui, &found, cover.bottom());
            detail.paint_pin(ui, &found, cover.bottom());
            double_clicked
        });
    let contents = Contents {
        columns: maps.columns,
        rows: maps.rows,
        painting,
        catalog: sources.catalog,
        fixes: sources.fixes,
    };
    GridResponse {
        row_button,
        picked,
        ..draw_window(ui, id, &scroll, &contents, detail, sources.pictures)
    }
}

/// Where the boxes of the old and of the upgraded side stand in a view spanning `view`.
fn sides(view: Rangef) -> [Rangef; 2] {
    let room = view.shrink(SIDE_MARGIN);
    let width = COLUMN * room.span();
    [
        Rangef::new(room.min, room.min + width),
        Rangef::new(room.max - width, room.max),
    ]
}

/// One export as it is drawn this frame.
struct Block<'a> {
    row: &'a Row,
    old_name: &'a str,
    /// Its messages in place of a map, each with its text laid out.
    messages: Vec<(&'a RowMessage, Arc<Galley>)>,
    /// The old and the upgraded boxes.
    boxes: [&'a [MapBox]; 2],
    lines: &'a [MapLine],
    sides: [Rangef; 2],
    /// Where the head's right half stands, short of the choice.
    right: Rangef,
    /// The head's height, and the whole block's.
    head_height: f32,
    height: f32,
}

impl<'a> Block<'a> {
    fn new(
        ui: &egui::Ui,
        row: &'a Row,
        map: &'a ExportMap,
        sides: [Rangef; 2],
        choice_width: f32,
    ) -> Block<'a> {
        let taken = match row.choice {
            Some(_) => choice_width + MESSAGE_GAP,
            None => 0.0,
        };
        let right = Rangef::new(sides[UPGRADED].min, sides[UPGRADED].max - taken);
        let (messages, boxes, lines): (Vec<_>, [&[MapBox]; 2], &[MapLine]) = match &row.body {
            RowBody::Lines(_) => (Vec::new(), [&map.old, &map.upgraded], &map.lines),
            RowBody::Messages(messages) => {
                let laid_out = messages
                    .iter()
                    .map(|message| (message, message_text(ui, message, right.span())));
                (laid_out.collect(), [&[], &[]], &[])
            }
        };
        let head_height = messages
            .iter()
            .map(|(_, text)| message_height(text))
            .sum::<f32>()
            .max(SQUARE);
        let side_heights = boxes.map(|side| side.iter().map(to_next).sum::<f32>());
        let height = head_height + HEAD_GAP + side_heights[OLD].max(side_heights[UPGRADED]);
        Block {
            row,
            old_name: &map.old_name,
            messages,
            boxes,
            lines,
            sides,
            right,
            head_height,
            height,
        }
    }

    /// The row's label, in a block whose top is `top`.
    fn label_rect(&self, top: f32) -> Rect {
        Rect::from_min_size(pos2(self.sides[OLD].min, top), vec2(LABEL_WIDTH, SQUARE))
    }

    /// The block's boxes, in a block whose top is `top` and whose row is being checked or not
    /// (`checking`).
    fn placed(&self, top: f32, checking: bool) -> [Vec<Placed<'a>>; 2] {
        let first = top + self.head_height + HEAD_GAP;
        [OLD, UPGRADED].map(|side| {
            let boxes = self.boxes[side];
            boxes
                .iter()
                .zip(tops(boxes))
                .map(|(item, top)| Placed {
                    item,
                    rect: Rect::from_min_size(
                        pos2(self.sides[side].min, first + top),
                        vec2(self.sides[side].span(), BOX_HEIGHT),
                    ),
                    acts_for: acts_for(self.row, item, checking),
                })
                .collect()
        })
    }

    /// The head but for its label, whose id is `label`, in a block whose top is `top`: the old
    /// name, then on the right the upgraded name or the messages, and the choice between
    /// `options`. Returns the label of a button clicked this frame, and an option picked.
    fn head(
        &self,
        grid: &mut Grid,
        top: f32,
        options: &'static [&'static str],
        label: Id,
    ) -> (Option<&'static str>, Option<usize>) {
        let old = Rangef::new(
            self.sides[OLD].min + LABEL_WIDTH + MESSAGE_GAP,
            self.sides[OLD].max,
        );
        path(grid, "old name", self.old_name, old, top);
        if let (RowBody::Lines(_), Some(to)) = (&self.row.body, &self.row.label.to) {
            path(grid, "upgraded name", to, self.right, top);
        }
        let mut clicked = None;
        let mut message_top = top;
        for (index, (message, text)) in self.messages.iter().enumerate() {
            let first_line = grid.ui.text_style_height(&TextStyle::Body);
            let at = pos2(self.right.min, message_top + (SQUARE - first_line) / 2.0);
            let rect = Rect::from_min_size(at, text.size());
            let colour = tone_colour(message.tone, grid.ui.visuals());
            grid.ui.painter().galley(at, text.clone(), colour);
            let id = grid.id.with(("message", index));
            grid.node(rect, id, &message.text, Sense::hover());
            let salt = grid.id.with(("buttons", index));
            let x = rect.right() + MESSAGE_GAP;
            let (button, _) = grid.buttons(salt, &message.buttons, x, message_top);
            clicked = clicked.or(button);
            message_top += message_height(text);
        }
        let picked = self.row.choice.as_ref().and_then(|choice| {
            let choice = RowChoice {
                options,
                ..choice.clone()
            };
            let at = pos2(self.right.max + MESSAGE_GAP, top);
            grid.choice(&choice, label, at, SQUARE)
        });
        (clicked, picked)
    }

    /// The boxes in view, `placed` by the block, and the lines under them: what the pointer does
    /// on a box is told to `found` as the cell's it acts for.
    fn map(&self, grid: &Grid, placed: &[Vec<Placed>; 2], detail: &Detail, found: &mut Found) {
        let key = &self.row.key;
        let view = grid.ui.clip_rect().y_range();
        let mut under_pointer = None;
        for (side, boxes) in placed.iter().enumerate() {
            for (index, item) in boxes.iter().enumerate() {
                if !view.intersects(item.rect.y_range()) {
                    continue;
                }
                let text = &item.item.text;
                let id = grid.id.with((side, text));
                let Some(acts_for) = item.acts_for else {
                    grid.node(item.rect, id, text, Sense::hover());
                    continue;
                };
                let response = grid.node(item.rect, id, text, Sense::click());
                found.record(key, acts_for.place, &response, false);
                if response.hovered() {
                    under_pointer = Some((side, index));
                }
            }
        }
        for place in detail.marked(key) {
            for rect in stands_on(placed, place) {
                found.mark(detail, key, place, rect);
            }
        }
        let focus = Focus::update(grid.ui, grid.id, under_pointer);
        // The focused box and those at the other ends of its lines.
        let lit: Option<Vec<BoxAt>> = focus.map(|focus| {
            let own_lines = self
                .lines
                .iter()
                .map(ends)
                .filter(|ends| ends.contains(&focus));
            own_lines.flatten().chain([focus]).collect()
        });
        for line in self.lines {
            let ends = ends(line);
            let [from, to] = ends.map(|(side, index)| &placed[side][index]);
            let points = [from.rect.right_center(), to.rect.left_center()];
            if !view.intersects(Rect::from_two_pos(points[0], points[1]).y_range()) {
                continue;
            }
            let (width, opacity) = match focus {
                Some(focus) if ends.contains(&focus) => (FOCUSED_LINE, 1.0),
                Some(_) => (LINE, DIMMED),
                None if to.is_written() => (LINE, 1.0),
                None => (LINE, RESTING),
            };
            let colour = kind_colour(line.kind, grid.ui.visuals()).gamma_multiply(opacity);
            let stroke = Stroke::new(width, colour);
            paint_line(
                grid.ui.painter(),
                points,
                stroke,
                line.kind,
                line.information,
            );
        }
        for (side, boxes) in placed.iter().enumerate() {
            for (index, item) in boxes.iter().enumerate() {
                if !view.intersects(item.rect.y_range()) {
                    continue;
                }
                let at = (side, index);
                let mut painter = grid.ui.painter().clone();
                if lit.as_ref().is_some_and(|lit| !lit.contains(&at)) {
                    painter.multiply_opacity(DIMMED);
                }
                item.paint(grid.ui, &painter, side, under_pointer == Some(at));
            }
        }
    }
}

/// A box of a block: its side ([`OLD`] or [`UPGRADED`]) and its place among that side's.
type BoxAt = (usize, usize);

/// The boxes `line` joins.
fn ends(line: &MapLine) -> [BoxAt; 2] {
    [(OLD, line.from), (UPGRADED, line.to)]
}

/// The cell a box acts for, and what it shows ([`shown`]), which is the box's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActsFor {
    place: Place,
    state: CellState,
    outline: Option<Outline>,
}

/// The cell `item` acts for: the first in the worst state among its cells in `row`, whose row
/// is being checked or not (`checking`). `None` when the row has none of them.
fn acts_for(row: &Row, item: &MapBox, checking: bool) -> Option<ActsFor> {
    let cells = item.cells.iter().filter_map(|&place| {
        let (state, outline) = shown(cell_at(row, place)?, checking);
        Some(ActsFor {
            place,
            state,
            outline,
        })
    });
    cells.min_by_key(|cell| precedence(cell.state, cell.outline))
}

/// Where a cell's state stands among those a box could show, the lowest first: what is wrong or
/// still to be read, then what is ready, then a run's outcomes.
fn precedence(state: CellState, outline: Option<Outline>) -> u8 {
    match (state, outline) {
        // Before the rings: a blocked cell is drawn without its own.
        (CellState::Blocked, _) => 1,
        (_, Some(Outline::Error)) | (CellState::DoneWithErrors, _) => 0,
        (CellState::Unchecked, _) => 2,
        (CellState::Checking, _) => 3,
        (_, Some(Outline::Warning)) => 4,
        (CellState::FullOk | CellState::PartialOk, None) => 5,
        (CellState::DoneWithWarnings, None) => 6,
        (CellState::Done, None) => 7,
    }
}

/// Where the cell at `place` stands among the boxes `placed`, the old ones first: on every box
/// that acts for it, or, when none does, on every one that holds it.
fn stands_on(placed: &[Vec<Placed>; 2], place: Place) -> Vec<Rect> {
    let boxes = || placed.iter().flatten();
    let acting: Vec<Rect> = boxes()
        .filter(|item| item.acts_for.is_some_and(|cell| cell.place == place))
        .map(|item| item.rect)
        .collect();
    if !acting.is_empty() {
        return acting;
    }
    boxes()
        .filter(|item| item.item.cells.contains(&place))
        .map(|item| item.rect)
        .collect()
}

/// The top of each of `boxes`, from the first one's.
fn tops(boxes: &[MapBox]) -> impl Iterator<Item = f32> {
    boxes.iter().scan(0.0, |next, item| {
        let top = *next;
        *next += to_next(item);
        Some(top)
    })
}

/// From the top of `item` to the top of the box under it.
fn to_next(item: &MapBox) -> f32 {
    let section = if item.ends_section { SECTION_GAP } else { 0.0 };
    BOX_HEIGHT + BOX_GAP + section
}

/// A box where it stands on screen, and the cell it acts for.
struct Placed<'a> {
    item: &'a MapBox,
    rect: Rect,
    acts_for: Option<ActsFor>,
}

impl Placed<'_> {
    /// Whether the run has written it.
    fn is_written(&self) -> bool {
        matches!(
            self.acts_for.map(|cell| cell.state),
            Some(CellState::Done | CellState::DoneWithWarnings)
        )
    }

    /// Paints the box of the side `side`: its stripe, its state's square, its text and its note.
    fn paint(&self, ui: &egui::Ui, painter: &egui::Painter, side: usize, under_pointer: bool) {
        let rect = self.rect;
        let visuals = ui.visuals();
        painter.rect_filled(rect, RADIUS, palette(visuals).faint_fill);
        let inside = rect.shrink(1.0);
        let stripe = inside.with_max_x(inside.left() + STRIPE);
        painter.rect_filled(stripe, 0.0, kind_colour(self.item.kind, visuals));
        let mut edge = visuals.widgets.noninteractive.bg_stroke;
        if under_pointer {
            edge.color = visuals.selection.stroke.color;
        }
        if self.item.kind == MapKind::LeftOut {
            dashed_rect(painter, rect, edge);
        } else {
            painter.rect_stroke(rect, RADIUS, edge, StrokeKind::Inside);
        }
        let (state, outline) = match self.acts_for {
            Some(cell) => (cell.state, cell.outline),
            None => (CellState::Unchecked, None),
        };
        let middle = rect.center().y;
        let square = Rect::from_min_size(
            pos2(rect.left() + STATE_AT, middle - STATE / 2.0),
            Vec2::splat(STATE),
        );
        paint(painter, &look(state, outline, visuals), square);
        let weak = visuals.weak_text_color();
        let colour = if side == UPGRADED && !self.is_written() {
            weak
        } else {
            visuals.text_color()
        };
        let room = Rangef::new(square.right() + PADDING, rect.right() - PADDING);
        let font = TextStyle::Monospace.resolve(ui.style());
        let text = cut(painter, &self.item.text, font, colour, room.span());
        let text_size = text.size();
        painter.galley(pos2(room.min, middle - text_size.y / 2.0), text, colour);
        if let Some(note) = &self.item.note {
            let left = room.span() - text_size.x - PADDING;
            let note = cut(
                painter,
                note,
                TextStyle::Body.resolve(ui.style()),
                weak,
                left,
            );
            // Its ellipsis alone can be wider than what the text leaves.
            if note.size().x <= left {
                let at = pos2(room.max - note.size().x, middle - note.size().y / 2.0);
                painter.galley(at, note, weak);
            }
        }
    }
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

/// An export's name in the head whose top is `top`, cut to `room`; `salt` keeps the ids of the
/// two names apart. A screen reader reads it whole.
fn path(grid: &Grid, salt: &str, text: &str, room: Rangef, top: f32) {
    let colour = grid.ui.visuals().text_color();
    let font = TextStyle::Monospace.resolve(grid.ui.style());
    let painter = grid.ui.painter();
    let galley = cut(painter, text, font, colour, room.span());
    let middle = pos2(room.min, top + SQUARE / 2.0);
    let rect = Align2::LEFT_CENTER.anchor_size(middle, galley.size());
    painter.galley(rect.min, galley, colour);
    grid.node(rect, grid.id.with(salt), text, Sense::hover());
}

/// `message`'s text, wrapped to what its buttons leave of `room`.
fn message_text(ui: &egui::Ui, message: &RowMessage, room: f32) -> Arc<Galley> {
    let buttons = if message.buttons.is_empty() {
        0.0
    } else {
        MESSAGE_GAP + buttons_width(ui, &message.buttons)
    };
    let font = TextStyle::Body.resolve(ui.style());
    let colour = tone_colour(message.tone, ui.visuals());
    let width = (room - buttons).max(0.0);
    ui.painter()
        .layout(message.text.clone(), font, colour, width)
}

/// The height a message laid out as `text` takes in the head: the label's, and each of its
/// lines after the first.
fn message_height(text: &Galley) -> f32 {
    SQUARE + text.rows.last().map_or(0.0, |line| line.pos.y)
}

/// The colour of `kind`'s lines and of its boxes' stripes.
fn kind_colour(kind: MapKind, visuals: &egui::Visuals) -> Color32 {
    let colours = palette(visuals);
    match kind {
        MapKind::Players => colours.map_players,
        MapKind::Items => colours.map_items,
        MapKind::Kits => colours.map_kits,
        MapKind::TeamFiles => colours.map_team_files,
        MapKind::LeftOut => colours.map_left_out,
    }
}

/// Paints the line of `kind` from the first of `ends` to the second in `stroke`: it leaves and
/// arrives level, and is dashed when it carries what is left out or `information`.
fn paint_line(
    painter: &egui::Painter,
    ends: [egui::Pos2; 2],
    stroke: Stroke,
    kind: MapKind,
    information: bool,
) {
    let [from, to] = ends;
    let half_way = (from.x + to.x) / 2.0;
    let points = [from, pos2(half_way, from.y), pos2(half_way, to.y), to];
    let curve = CubicBezierShape::from_points_stroke(points, false, Color32::TRANSPARENT, stroke);
    let dashes = match (information, kind) {
        (true, _) => INFORMATION_DASHES,
        (false, MapKind::LeftOut) => LEFT_OUT_DASHES,
        (false, MapKind::Players | MapKind::Items | MapKind::Kits | MapKind::TeamFiles) => {
            painter.add(curve);
            return;
        }
    };
    let [dash, gap] = dashes;
    painter.extend(egui::Shape::dashed_line(
        &curve.flatten(None),
        stroke,
        dash,
        gap,
    ));
}

/// The box of an export the pointer is on, or was on a moment ago: the rest of the export is
/// dimmed.
#[derive(Debug, Clone, Copy)]
struct Focus {
    at: BoxAt,
    /// When the dimming ends; `None` while the pointer is on the box.
    ends_at: Option<f64>,
}

impl Focus {
    /// The focused box of the export whose id is `export`, the pointer being on its box
    /// `under_pointer`. It asks for the frame that ends the dimming.
    fn update(ui: &egui::Ui, export: Id, under_pointer: Option<BoxAt>) -> Option<BoxAt> {
        let memory = export.with("focus");
        let now = ui.input(|input| input.time);
        let focus = match under_pointer {
            Some(at) => Focus { at, ends_at: None },
            None => {
                let last: Focus = ui.data(|data| data.get_temp(memory))?;
                let ends_at = last.ends_at.unwrap_or(now + FOCUS_KEPT);
                if ends_at <= now {
                    ui.data_mut(|data| data.remove::<Focus>(memory));
                    return None;
                }
                ui.ctx().request_repaint_after_secs((ends_at - now) as f32);
                Focus {
                    ends_at: Some(ends_at),
                    ..last
                }
            }
        };
        ui.data_mut(|data| data.insert_temp(memory, focus));
        Some(focus.at)
    }
}

/// What the lines' colours mean, in one row: each kind's name after a sample of its line, and
/// the line of what is only read for information.
const LEGEND: [(MapKind, bool, &str); 6] = [
    (MapKind::Players, false, "players"),
    (MapKind::Items, false, "boots and gloves"),
    (MapKind::Kits, false, "kits"),
    (MapKind::TeamFiles, false, "team files"),
    (MapKind::LeftOut, false, "not carried"),
    (MapKind::TeamFiles, true, "information read"),
];

/// The legend bar of [`show_maps`]: what each line's colour and dashes mean, on one row, with
/// a line under the bar. `id_salt` keeps its ids apart from another legend's.
pub fn map_legend(ui: &mut egui::Ui, id_salt: impl egui::AsIdSalt) {
    ui.push_id(id_salt, |ui| bar(ui, legend_entries));
}

/// The legend's samples and names, left to right.
fn legend_entries(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.x = SAMPLE_GAP;
    for (index, (kind, information, name)) in LEGEND.into_iter().enumerate() {
        if index > 0 {
            ui.add_space(ENTRY_GAP - SAMPLE_GAP);
        }
        let height = ui.text_style_height(&TextStyle::Body);
        let (sample, _) = ui.allocate_exact_size(vec2(SAMPLE, height), Sense::hover());
        let ends = [sample.left_center(), sample.right_center()];
        let stroke = Stroke::new(SAMPLE_LINE, kind_colour(kind, ui.visuals()));
        paint_line(ui.painter(), ends, stroke, kind, information);
        ui.add(egui::Label::new(RichText::new(name).weak()).selectable(false));
    }
}

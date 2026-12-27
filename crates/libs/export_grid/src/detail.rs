//! The detail window (the draft's `.tc-detail`): what one cell stands for, opened by resting
//! the pointer on the cell, kept open by a click that pins it. It shows the cell's state, where
//! its files are, in the Sizes colouring its sizes, and its findings with the catalog's texts,
//! each with the button that fixes it when the tool gives one ([`FixButton`]). It offers the
//! grid's open button ([`OpenButton`]) and, on the label of a row with log lines, Copy messages.

mod sizes;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Align2, Color32, FontId, Key, Layout, Modifiers, Pos2, Rect, RichText, Sense};
use egui::{Stroke, StrokeKind, TextStyle, TextureHandle, Vec2, pos2, vec2};
use studio_core::theme::NO_TINT;
use studio_core::widgets::{add_enabled, frameless};
use studio_core::{CatalogRow, Disposition, LogLine, Message, MessageCode, Scope, Severity};

use crate::cells::{
    Cell, CellState, Colouring, Open, Outline, Painting, PictureFile, Position, RADIUS, TopBox,
    state_name,
};
use crate::grid::{button_or_why, in_flight, tone_colour};
use crate::rows::{Columns, FixButton, OpenButton, Row, RowBody, Tone, WindowLook};

/// How long the pointer rests on a cell before its window opens. It is longer than the
/// sidebar's 0.1 s, so a pointer crossing the grid does not flash a window this big over
/// every cell it passes.
const HOVER_DELAY: f64 = 0.15;
/// How soon after a hover window closes the next cell's opens at once: crossing the gap
/// between two cells closes the window for a moment, and it should not wait its delay again.
const TOOLTIP_GRACE: f64 = 0.2;
/// How long Copy messages reads "Copied" after a click.
const COPIED_FOR: f64 = 1.5;
/// The window's width.
const WIDTH: f32 = 300.0;
/// The top box's height: the 3D preview's, on every cell, so the text under it stays in
/// place as the window moves from cell to cell.
const BOX_HEIGHT: f32 = 180.0;
/// The title bar's height.
const BAR_HEIGHT: f32 = 22.0;
/// The room around the window's body.
const BODY_MARGIN: i8 = 8;
/// The room under the top box.
const BOX_GAP: f32 = 8.0;
/// The room above each path of a cell's `From` and `To`, under the last of `From` when `To`
/// follows, and above each paragraph of a finding's text.
const LINE_GAP: f32 = 2.0;
/// The room above, between and under a cell's notes, each a paragraph.
const NOTE_GAP: f32 = 12.5;
/// The room above each finding.
const FINDING_GAP: f32 = 6.0;
/// The height the paths, the notes and the findings keep, some lines of text, when they need it
/// and the screen has it: a window left too low for it moves up.
const LEAST_FINDINGS: f32 = 96.0;
/// The room above the button that fixes a finding (the draft's `.fix`).
const FIX_GAP: f32 = 4.0;
/// The pin, on a pinned cell and in the window's title bar.
const PIN: &str = "📌";
/// The pin badge's radius, and its glyph's size on the badge and in the title bar.
const BADGE_RADIUS: f32 = 7.0;
/// How far in from a cell's top right corner the badge's centre stands, across and down.
const BADGE_INSET: f32 = 2.0;
const BADGE_GLYPH: f32 = 11.0;
const BAR_GLYPH: f32 = 15.0;
/// The largest a picture fitted in the top box is drawn (the draft's `.preview img`).
const PICTURE_MAX: Vec2 = vec2(180.0, 160.0);
/// The portraits cell's grid: its tiles across and down, and the room around and between
/// them.
const TILES_ACROSS: usize = 6;
const TILES_DOWN: usize = 4;
const TILE_GAP: f32 = 2.0;
/// A player's corner tiles: a portraits tile's size, `TILE_GAP` in from the box's edges.
const CORNER: Vec2 = vec2(44.0, 43.0);
/// The font size of "No logo".
const NO_LOGO_SIZE: f32 = 9.0;
/// The width of the outline a log line's click draws around its cell.
pub(crate) const OUTLINE_WIDTH: f32 = 2.0;

/// A cell of the grid, named from outside it: a tool's log line stands for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellKey {
    /// The key of the cell's row: the export it belongs to ([`Row::key`]).
    pub row: String,
    /// Where the cell stands in its row.
    pub place: Place,
}

/// Where a cell stands in its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The team label, which holds the export's own findings.
    Label,
    /// A position in the row's lines (a player, the portraits, a kit).
    Position {
        /// The row's line, counted from 0: a referee row's second line is 1.
        line: usize,
        /// The column group ([`Columns::groups`]), counted from 0.
        group: usize,
        /// The position in its group, counted from 0.
        index: usize,
    },
}

/// `row`'s cells with their places: its label, then the cells of each line, left to right.
/// Empty positions are left out. It allocates nothing, since a tool's summary walks every
/// cell each frame.
pub fn cell_places(row: &Row) -> impl Iterator<Item = (Place, &Cell)> {
    let lines = match &row.body {
        RowBody::Lines(lines) => lines.as_slice(),
        RowBody::Messages(_) => &[],
    };
    let positions = lines.iter().enumerate().flat_map(|(line, positions)| {
        positions
            .groups
            .iter()
            .enumerate()
            .flat_map(move |(group, group_positions)| {
                group_positions
                    .iter()
                    .enumerate()
                    .filter_map(move |(index, position)| match position {
                        Position::Cell(cell) => {
                            Some((Place::Position { line, group, index }, cell.as_ref()))
                        }
                        Position::Empty | Position::EmptyWide => None,
                    })
            })
    });
    std::iter::once((Place::Label, &row.label)).chain(positions)
}

/// `row`'s findings as the log shows them, headed by the row's label, each with the grid
/// cell its line acts for: the row's cells in `cell_places` order, Infos included. A
/// finding two cells hold (a referee folder backing two slots) is one line, acting for the
/// first.
pub fn row_log_lines(row: &Row) -> (Vec<LogLine>, Vec<CellKey>) {
    let mut lines = Vec::new();
    let mut cells = Vec::new();
    let mut earlier_findings: Vec<&Message> = Vec::new();
    for (place, cell) in cell_places(row) {
        for message in &cell.messages {
            if earlier_findings.contains(&message) {
                continue;
            }
            lines.push(LogLine::finding(Some(&row.label.text), message));
            cells.push(CellKey {
                row: row.key.clone(),
                place,
            });
        }
        earlier_findings.extend(&cell.messages);
    }
    (lines, cells)
}

/// What the label's Copy messages copies of an export whose log lines are `lines`
/// ([`Row::log_lines`]): each one's text when one of them is a Warning or worse, else none,
/// since a clean export's lines hold nothing for its member to fix.
pub fn lines_to_send(lines: &[LogLine]) -> Vec<String> {
    if lines.iter().any(|line| line.severity >= Severity::Warning) {
        lines.iter().map(LogLine::text).collect()
    } else {
        Vec::new()
    }
}

/// What the detail window keeps from one frame to the next: which cell is pinned, which one
/// the pointer is on, which one a log line outlined, where the window stands. A tool keeps
/// one per grid, for the session.
#[derive(Debug, Default)]
pub struct Detail {
    /// The pinned cell: the window stays open on it.
    pinned: Option<CellKey>,
    /// The pin as it was before the last click on a cell. A double-click starts with a click
    /// that pins or unpins, and puts this back.
    pinned_before_click: Option<CellKey>,
    /// Where and when the click that pinned the window landed. While egui could still
    /// report the next click at that spot as a double-click, the window lets the pointer
    /// through rather than taking it.
    pinned_click: Option<(Pos2, f64)>,
    /// The cell under the pointer.
    under: Option<Under>,
    /// When the last window a hover opened closed.
    hover_closed_at: Option<f64>,
    /// Where the window's top left corner stands once the member has moved it.
    position: Option<Pos2>,
    /// The row whose label's Copy messages was clicked, and until when it reads "Copied".
    copied: Option<(String, f64)>,
    /// The cell the tool's log line under the pointer stands for this frame (`point_at`).
    pointed: Option<CellKey>,
    /// The cell a log line's click outlined (`go_to`). It stays until another line's click
    /// moves it.
    outlined: Option<CellKey>,
    /// The next `show` scrolls the outlined cell into view.
    scroll_to_outlined: bool,
    /// The pointer's place when Esc or the window's pin closes a window it rests on.
    /// While the pointer stays there, the first cell that appears under it, the grid's or
    /// a log line's, is muted, so the cell the window uncovered opens nothing until the
    /// pointer leaves it: `None` once a cell is muted or the pointer moves on. A cell can
    /// take a frame to appear, the hit test still seeing the closed window's widgets.
    mute_next: Option<Pos2>,
    /// Whether a popup was open when the grid last drew. A popup drawn before the grid
    /// closes on the same Esc and is gone from egui's open-popup state by the time the
    /// grid reads it, so Esc's guard needs the last frame's answer.
    popup_was_open: bool,
    /// Whether a text box had focus when the grid last drew. A focused box (the help
    /// window's search box, drawn after the grid) loses its focus at the Esc frame's
    /// start, before the grid reads the key, so the guard needs the last frame's
    /// answer for it as well.
    text_edit_was_focused: bool,
}

/// The cell under the pointer, and when its window opens on hover.
#[derive(Debug)]
struct Under {
    cell: CellKey,
    /// `None`: it opens nothing until the pointer leaves the cell. The pointer came onto it
    /// while another cell was pinned, or a click on it unpinned, or Esc closed its window.
    opens_at: Option<f64>,
}

/// What the member asked of the grid this frame, for the tool to carry out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridResponse {
    /// What to open in the file manager, a folder or a file shown in its folder: a cell was
    /// double-clicked, or its window's open button clicked.
    pub open: Option<Open>,
    /// A finding's code clicked in the window: the help opens at its catalog row.
    pub help: Option<MessageCode>,
    /// The rows were taller than the room the grid had this frame, so some can be
    /// reached only by scrolling.
    pub overflows: bool,
    /// An ID typed into a row's ID cell and confirmed with Enter.
    pub entered_id: Option<EnteredId>,
    /// A click on a row's button: one of its message's, or of its last column's.
    pub row_button: Option<RowButton>,
    /// The key of the row whose checkbox was clicked. The box changes once the tool gives the
    /// row its new [`Row::tick`].
    pub ticked: Option<String>,
    /// An option picked in a row's choice ([`Row::choice`]), other than the one shown.
    pub picked: Option<RowPick>,
    /// A click on the button under a finding ([`Sources::fixes`]).
    pub fix: Option<FixClick>,
}

/// A click on the button that fixes a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixClick {
    /// The key of the row whose window holds the finding.
    pub row: String,
    /// The finding.
    pub finding: Message,
}

/// What the member typed into a row's ID cell and confirmed with Enter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnteredId {
    /// The row's key.
    pub row: String,
    /// The cell's text, as typed.
    pub text: String,
}

/// A click on a row's button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowButton {
    /// The row's key.
    pub row: String,
    /// The clicked button's label.
    pub label: &'static str,
}

/// An option picked in a row's choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPick {
    /// The row's key.
    pub row: String,
    /// The option, by its place in [`crate::RowChoice::options`].
    pub option: usize,
}

/// What the tool gives the grid beside the rows: what the detail window draws from, and the
/// menu of a row's label.
pub struct Sources<'a> {
    /// The tool's message catalog.
    pub catalog: &'a [CatalogRow],
    /// The texture of a picture the window shows, `None` while it loads or when it cannot be
    /// read. It is asked only for the pictures of the cell whose window is drawn, each frame the
    /// window is open under a look with a top box.
    pub pictures: &'a mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    /// Shows the menu a right-click on a row's label opens, and answers whether it is open. It
    /// is called each frame for every label drawn, with the row and the label's response. While
    /// it answers true the label does not count as hovered: no window opens on it, and one a
    /// hover opened closes. A pinned window stays, and a click on the label still counts.
    pub label_menu: &'a mut dyn FnMut(&Row, &egui::Response) -> bool,
    /// The button that fixes a finding of the row; `None` for a finding with no fix. It is asked
    /// each frame for every finding of the cell whose window is drawn.
    pub fixes: &'a dyn Fn(&Row, &Message) -> Option<FixButton>,
}

/// What the window shows a cell from: the grid's columns, rows and painting as `show` was handed
/// them, the catalog that explains a finding, and the buttons that fix one ([`Sources::fixes`]).
pub(crate) struct Contents<'a> {
    pub(crate) columns: &'a Columns,
    pub(crate) rows: &'a [Row],
    pub(crate) painting: Painting<'a>,
    pub(crate) catalog: &'a [CatalogRow],
    pub(crate) fixes: &'a dyn Fn(&Row, &Message) -> Option<FixButton>,
}

/// What the pointer did on the grid's cells this frame.
#[derive(Debug, Default)]
pub(crate) struct Found {
    hovered: Option<CellKey>,
    clicked: Option<CellKey>,
    double_clicked: bool,
    /// The cell pinned when the frame began, and where it stands: one rectangle in the grid,
    /// one for each box the maps mark for it. A cell a click pins gets its pin badge from the
    /// next frame on.
    pinned: Option<(CellKey, Vec<Rect>)>,
    /// Where the outlined cell stands, as for `pinned`.
    outlined: Vec<Rect>,
}

impl Found {
    /// Takes in what `response`, the cell at `place` in the row keyed `row`, reports. While the
    /// cell's menu is open (`menu_open`) the cell is not hovered, whatever egui says: its window
    /// would open under the menu.
    pub(crate) fn record(
        &mut self,
        row: &str,
        place: Place,
        response: &egui::Response,
        menu_open: bool,
    ) {
        let key = || CellKey {
            row: row.to_owned(),
            place,
        };
        if response.hovered() && !menu_open {
            self.hovered = Some(key());
        }
        if response.clicked() {
            self.clicked = Some(key());
            self.double_clicked = response.double_clicked();
        }
    }

    /// Takes in that the cell at `place` in the row keyed `row` stands at `rect`, for its pin
    /// badge and its outline if it has them.
    pub(crate) fn mark(&mut self, detail: &Detail, row: &str, place: Place, rect: Rect) {
        let is = |cell: &&CellKey| cell.row == row && cell.place == place;
        if let Some(pinned) = detail.pinned.as_ref().filter(is) {
            let (_, rects) = self
                .pinned
                .get_or_insert_with(|| (pinned.clone(), Vec::new()));
            rects.push(rect);
        }
        if detail.outlined.as_ref().is_some_and(|cell| is(&cell)) {
            self.outlined.push(rect);
        }
    }
}

impl Detail {
    /// The tool's log line under the pointer stands for `cell` this frame (`None`: no line, or
    /// one that stands for no cell). While the pointer is over none of the grid's cells, the
    /// window treats `cell` as the cell under the pointer, with the same delay and rules. Called
    /// every frame, before `show`.
    pub fn point_at(&mut self, cell: Option<CellKey>) {
        self.pointed = cell;
    }

    /// A click on the tool's log line standing for `cell`: it pins the cell's window as a
    /// click on the cell does (or unpins it, when it is the pinned cell), outlines the cell
    /// until another line's click, and the next `show` scrolls the cell into view.
    pub fn go_to(&mut self, cell: CellKey) {
        self.toggle_pin(&cell);
        self.outlined = Some(cell);
        self.scroll_to_outlined = true;
    }

    /// The cell `show` scrolls into view this frame: the outlined one, only on the frame
    /// after a `go_to`.
    pub(crate) fn take_scroll_target(&mut self) -> Option<&CellKey> {
        if std::mem::take(&mut self.scroll_to_outlined) {
            self.outlined.as_ref()
        } else {
            None
        }
    }

    /// The places of the pinned and the outlined cell, once when they are the same, if the row
    /// keyed `row` holds them.
    pub(crate) fn marked(&self, row: &str) -> impl Iterator<Item = Place> {
        let outlined = self
            .outlined
            .iter()
            .filter(|cell| self.pinned.as_ref() != Some(*cell));
        self.pinned
            .iter()
            .chain(outlined)
            .filter(move |cell| cell.row == row)
            .map(|cell| cell.place)
    }

    /// Takes in the frame's pointer and keys: the hover that opens a window, the clicks that
    /// pin and unpin, Esc. `empty_clicked` is a click on the grid's empty space. Returns the
    /// cell a double-click landed on.
    pub(crate) fn update(
        &mut self,
        ui: &egui::Ui,
        found: &Found,
        empty_clicked: bool,
    ) -> Option<CellKey> {
        let now = ui.input(|input| input.time);
        let pointed = self.pointed.take();
        // The cell under the pointer, in the grid or by the log's line.
        let hovered = found.hovered.as_ref().or(pointed.as_ref());
        if let Some(at) = self.mute_next {
            if ui.input(|input| input.pointer.latest_pos()) != Some(at) {
                self.mute_next = None;
            } else if let Some(cell) = hovered {
                self.mute(cell);
                self.mute_next = None;
            }
        }
        self.follow(hovered, now);
        let mut double_clicked = None;
        if let Some(cell) = &found.clicked {
            // egui reports the double-click with the click of its second press, so that
            // click must not pin or unpin again.
            if found.double_clicked {
                self.pinned = self.pinned_before_click.clone();
                self.pinned_click = None;
                self.mute(cell);
                double_clicked = Some(cell.clone());
            } else {
                self.pinned_before_click = self.pinned.clone();
                self.toggle_pin(cell);
                self.pinned_click = if self.pinned.is_some() {
                    ui.input(|input| input.pointer.latest_pos())
                        .map(|at| (at, now))
                } else {
                    None
                };
            }
        } else if empty_clicked {
            self.pinned = None;
            self.pinned_click = None;
        }
        let open = self.pinned.is_some() || self.hover_shown(now);
        // A modal or a popup over the grid takes Esc first: it closes that layer, not the
        // window under it. A popup drawn before the grid has closed on this same Esc and
        // left egui's popup state by the time the grid reads it, so the last frame's is
        // read too. A focused text box (the help window's search box) takes Esc the same
        // way, egui dropping its focus as the frame begins, so its last frame's answer
        // is read as well.
        let covered = ui.ctx().memory(|memory| memory.top_modal_layer()).is_some()
            || egui::Popup::is_any_open(ui.ctx())
            || self.popup_was_open
            || self.text_edit_was_focused;
        self.popup_was_open = egui::Popup::is_any_open(ui.ctx());
        self.text_edit_was_focused = ui.ctx().text_edit_focused();
        if open && !covered && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.pinned = None;
            self.pinned_click = None;
            self.mute_next = ui.input(|input| input.pointer.latest_pos());
            if let Some(under) = &mut self.under {
                under.opens_at = None;
            }
        }
        if self.pinned.is_none()
            && let Some(opens_at) = self.under.as_ref().and_then(|under| under.opens_at)
            && opens_at > now
        {
            ui.ctx().request_repaint_after_secs((opens_at - now) as f32);
        }
        double_clicked
    }

    /// The pointer is on `hovered`, or on no cell. A cell it comes onto opens its window
    /// after the hover delay, or at once while a window is open or has just closed; on no
    /// cell, the hover window closes.
    fn follow(&mut self, hovered: Option<&CellKey>, now: f64) {
        match hovered {
            Some(cell) if self.under.as_ref().is_some_and(|under| under.cell == *cell) => {}
            Some(cell) => {
                let at_once = self.hover_shown(now)
                    || self
                        .hover_closed_at
                        .is_some_and(|closed| now - closed < TOOLTIP_GRACE);
                let opens_at = match (self.pinned.is_some(), at_once) {
                    (true, _) => None,
                    (false, true) => Some(now),
                    (false, false) => Some(now + HOVER_DELAY),
                };
                self.under = Some(Under {
                    cell: cell.clone(),
                    opens_at,
                });
            }
            None => {
                if self.hover_shown(now) {
                    self.hover_closed_at = Some(now);
                }
                self.under = None;
            }
        }
    }

    /// Whether a hover, not a pin, has the window open.
    fn hover_shown(&self, now: f64) -> bool {
        self.pinned.is_none()
            && self
                .under
                .as_ref()
                .and_then(|under| under.opens_at)
                .is_some_and(|opens_at| opens_at <= now)
    }

    /// `cell` opens nothing on hover until the pointer leaves it.
    fn mute(&mut self, cell: &CellKey) {
        self.under = Some(Under {
            cell: cell.clone(),
            opens_at: None,
        });
    }

    /// A single click on `cell`: it pins it, or unpins it when it is the pinned cell, which
    /// then opens nothing on hover until the pointer leaves it.
    fn toggle_pin(&mut self, cell: &CellKey) {
        if self.pinned.as_ref() == Some(cell) {
            self.pinned = None;
            self.mute(cell);
        } else {
            self.pinned = Some(cell.clone());
        }
    }

    /// Paints the outline just outside the edge of each place `found` holds of the outlined
    /// cell, over its own ring. The rows start at `rows_top` on screen, under the title row,
    /// which covers the outline of a cell scrolled under it as it covers the cell.
    pub(crate) fn paint_outline(&self, ui: &egui::Ui, found: &Found, rows_top: f32) {
        // The rows' area starts as high as the first row's outline reaches.
        let view = ui.clip_rect();
        let rows = Rect::from_min_max(pos2(view.left(), rows_top - OUTLINE_WIDTH), view.max);
        let stroke = Stroke::new(OUTLINE_WIDTH, ui.visuals().selection.stroke.color);
        let painter = ui.painter_at(rows);
        for rect in &found.outlined {
            painter.rect_stroke(*rect, RADIUS, stroke, StrokeKind::Outside);
        }
    }

    /// Paints the pin badge on each place `found` holds of the pinned cell, when it was already
    /// pinned as the frame began. The rows start at `rows_top` on screen, under the title row,
    /// which covers the badge of a cell scrolled under it as it covers the cell.
    pub(crate) fn paint_pin(&self, ui: &egui::Ui, found: &Found, rows_top: f32) {
        let Some((pinned, rects)) = &found.pinned else {
            return;
        };
        if self.pinned.as_ref() != Some(pinned) {
            return;
        }
        // The rows' area starts as high as a badge on the first row reaches, so that badge
        // is drawn whole while nothing is scrolled.
        let view = ui.clip_rect();
        let rows = Rect::from_min_max(
            pos2(view.left(), rows_top - (BADGE_RADIUS - BADGE_INSET)),
            view.max,
        );
        let visuals = ui.visuals();
        let painter = ui.painter_at(rows);
        for rect in rects {
            // Over a cell's top right corner, half outside it; inside a label's, whose corner
            // touches the ID cell.
            let centre = match pinned.place {
                Place::Label => pos2(rect.right() - 8.0, rect.top() + 8.0),
                Place::Position { .. } => {
                    pos2(rect.right() - BADGE_INSET, rect.top() + BADGE_INSET)
                }
            };
            let disc = Rect::from_center_size(centre, Vec2::splat(2.0 * BADGE_RADIUS));
            if !rows.intersects(disc) {
                continue;
            }
            painter.circle_filled(centre, BADGE_RADIUS, visuals.panel_fill);
            painter.text(
                centre,
                Align2::CENTER_CENTER,
                PIN,
                FontId::proportional(BADGE_GLYPH),
                visuals.strong_text_color(),
            );
        }
    }

    /// The window over the grid, on the pinned cell or the one a hover opened, if any, from
    /// the grid's `contents`, its top box from `pictures`. Until the member moves it, the window
    /// stands at the right end of `grid`, under the grid's title row, `title` points high.
    pub(crate) fn window(
        &mut self,
        ui: &egui::Ui,
        id: egui::Id,
        grid: Rect,
        title: f32,
        contents: &Contents,
        pictures: &mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    ) -> GridResponse {
        let Contents {
            columns,
            rows,
            painting,
            catalog,
            fixes,
        } = *contents;
        let now = ui.input(|input| input.time);
        let mut response = GridResponse::default();
        let shown = match (&self.pinned, &self.under) {
            (Some(pinned), _) => Some(pinned.clone()),
            (None, Some(under)) if self.hover_shown(now) => Some(under.cell.clone()),
            (None, _) => None,
        };
        let Some(key) = shown else {
            return response;
        };
        let Some((row, cell)) = find(rows, &key) else {
            // The rows were made again without this cell.
            self.pinned = None;
            self.pinned_click = None;
            return response;
        };
        let pinned = self.pinned.is_some();
        let default = pos2(grid.right() - WIDTH, grid.top() + title);
        let at = self.position.unwrap_or(default);
        let copied = self
            .copied
            .as_ref()
            .is_some_and(|(copied, until)| *copied == row.key && now < *until);
        // The click that pinned the window can still be the first of a double-click on a
        // cell the window covers: while egui could still report a click at that spot as a
        // double-click (its delay, and the pointer within its click distance), the window
        // lets the pointer through as it does while unpinned. The repaint ends the wait
        // without another event.
        let hold_until = self.pinned_click.and_then(|(spot, when)| {
            let (delay, dist) = ui.ctx().options(|options| {
                (
                    options.input_options.max_double_click_delay,
                    options.input_options.max_click_dist,
                )
            });
            let pos = ui.input(|input| input.pointer.latest_pos());
            let holding = now - when < delay && pos.is_some_and(|pos| pos.distance(spot) < dist);
            holding.then_some(when + delay)
        });
        if let Some(until) = hold_until {
            ui.ctx().request_repaint_after_secs((until - now) as f32);
        }
        let mut unpin = false;
        let mut dragged = None;
        let mut copy = false;
        let area = egui::Area::new(id.with("detail"))
            .order(egui::Order::Middle)
            .fixed_pos(at)
            .interactable(pinned && hold_until.is_none())
            .show(ui.ctx(), |ui| {
                let visuals = ui.visuals().clone();
                let top = ui.max_rect().top();
                egui::Frame::window(ui.style())
                    .fill(visuals.panel_fill)
                    .inner_margin(0)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH - 2.0 * visuals.window_stroke().width);
                        let title = cell_title(columns, row, cell, key.place);
                        let bar = title_bar(ui, &title, pinned);
                        unpin = bar.unpin;
                        // The frame a drag starts on carries the pointer's way onto the bar.
                        if bar.drag.dragged() && !bar.drag.drag_started() {
                            dragged = Some(bar.drag.drag_delta());
                        }
                        egui::Frame::NONE.inner_margin(BODY_MARGIN).show(ui, |ui| {
                            let checking = painting.checking.reads(&row.key);
                            let shown_state = crate::cells::shown(cell, checking);
                            body(
                                ui,
                                &key,
                                row,
                                cell,
                                Shown {
                                    top,
                                    state: shown_state.0,
                                    outline: shown_state.1,
                                    window: columns.window,
                                    colouring: painting.colouring,
                                    catalog,
                                    fixes,
                                    in_flight: in_flight(painting, &row.key),
                                },
                                pictures,
                                &mut response,
                            );
                            let copies = key.place == Place::Label && !row.log_lines.is_empty();
                            let copy_button = copies.then_some(copied);
                            copy =
                                buttons(ui, row, cell, columns.window, copy_button, &mut response);
                        });
                    });
            });
        if unpin {
            self.pinned = None;
            self.pinned_click = None;
            self.mute_next = ui.input(|input| input.pointer.latest_pos());
        }
        // From where the window stands, kept on the screen, not from where it was asked to.
        if let Some(delta) = dragged {
            self.position = Some(area.response.rect.min + delta);
        }
        if copy {
            ui.ctx().copy_text(row.log_lines.join("\n"));
            self.copied = Some((row.key.clone(), now + COPIED_FOR));
        }
        if let Some((_, until)) = &self.copied
            && *until > now
        {
            ui.ctx().request_repaint_after_secs((until - now) as f32);
        }
        response
    }
}

/// What the file manager opens for the cell `key` names in `rows`; `None` when the cell has
/// no one folder to open, or no row holds it.
pub fn open_of(rows: &[Row], key: &CellKey) -> Option<Open> {
    find(rows, key).and_then(|(_, cell)| cell.open.clone())
}

/// The cell `key` names in `rows`, with its row; `None` when no row has it.
fn find<'a>(rows: &'a [Row], key: &CellKey) -> Option<(&'a Row, &'a Cell)> {
    let row = rows.iter().find(|row| row.key == key.row)?;
    Some((row, cell_at(row, key.place)?))
}

/// The cell at `place` in `row`; `None` when it has none there.
pub(crate) fn cell_at(row: &Row, place: Place) -> Option<&Cell> {
    match place {
        Place::Label => Some(&row.label),
        Place::Position { line, group, index } => {
            let RowBody::Lines(lines) = &row.body else {
                return None;
            };
            match lines.get(line)?.groups.get(group)?.get(index)? {
                Position::Cell(cell) => Some(cell),
                Position::Empty | Position::EmptyWide => None,
            }
        }
    }
}

/// The window's title: the cell's own when it has one; else the team for its label, and for
/// another cell the team and the cell's text, or, alone in its column group, the group's
/// title (`/a/ portraits`).
fn cell_title(columns: &Columns, row: &Row, cell: &Cell, place: Place) -> String {
    if let Some(title) = &cell.title {
        return title.clone();
    }
    let team = &row.label.text;
    match place {
        Place::Label => team.clone(),
        Place::Position { group, .. } => match columns.groups.get(group) {
            Some(alone) if alone.columns == 1 => {
                format!("{team} {}", alone.title.to_lowercase())
            }
            Some(_) | None => format!("{team} {}", cell.text),
        },
    }
}

/// What the title bar reports.
struct Bar {
    /// Its area: it drags the window while pinned.
    drag: egui::Response,
    /// The pin was clicked.
    unpin: bool,
}

/// The title bar: the title, then the pin at the right while pinned, a line under them.
fn title_bar(ui: &mut egui::Ui, title: &str, pinned: bool) -> Bar {
    // The bar is allocated before its title and pin, so the pin, added after it, takes the
    // pin's clicks while the rest of the bar takes the drags.
    let sense = if pinned {
        Sense::drag()
    } else {
        Sense::hover()
    };
    let (bar, drag) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_HEIGHT), sense);
    let pin_width = if pinned { BAR_HEIGHT } else { 0.0 };
    let title_rect = Rect::from_min_max(
        bar.min + vec2(f32::from(BODY_MARGIN), 0.0),
        bar.max - vec2(pin_width + 4.0, 0.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(RichText::new(title).strong())
                    .selectable(false)
                    .truncate(),
            )
        },
    );
    let mut unpin = false;
    if pinned {
        let pin = Rect::from_min_size(
            pos2(bar.right() - pin_width - 4.0, bar.top()),
            vec2(pin_width, BAR_HEIGHT),
        );
        let button = frameless(egui::Button::new(RichText::new(PIN).size(BAR_GLYPH)));
        unpin = ui.put(pin, button).on_hover_text("Unpin").clicked();
    }
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().hline(bar.x_range(), bar.bottom(), stroke);
    Bar { drag, unpin }
}

/// What the body draws for the cell: the top of its window on screen, its state and ring as shown
/// (`cells::shown`), the grid's window look, what its cells are coloured by, the catalog that
/// explains a finding, the buttons that fix one ([`Sources::fixes`]), and whether those are greyed
/// ([`in_flight`]).
struct Shown<'a> {
    top: f32,
    state: CellState,
    outline: Option<Outline>,
    window: WindowLook,
    colouring: Colouring,
    catalog: &'a [CatalogRow],
    fixes: &'a dyn Fn(&Row, &Message) -> Option<FixButton>,
    in_flight: bool,
}

/// The window's body above its buttons: the top box with the cell's pictures when the look has one,
/// the place when the cell has one, the state's name, with the codes that skip the export under it
/// when the state shown is Blocked and the row holds any, so never in a row being checked (the
/// draft's `cellNotes`). A row that is off has its own word there, and no codes. A row that is a
/// message in the error colour has it there too, unless its label has a finding, which then says
/// why. Then come, in the Sizes colouring, its sizes (`sizes::block`), the cell's `From` and `To`
/// paths and notes, and the findings worst first, or "No findings.". What stands under the sizes
/// scrolls when it would push the buttons off the screen, each cell's window keeping its own
/// scroll offset. In a window left low on the screen it keeps [`LEAST_FINDINGS`] all the same. A
/// finding's code clicked lands in `response`, and so does the button under it.
fn body(
    ui: &mut egui::Ui,
    key: &CellKey,
    row: &Row,
    cell: &Cell,
    shown: Shown,
    pictures: &mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    response: &mut GridResponse,
) {
    let visuals = ui.visuals().clone();
    // The lines stand right under each other; every gap between them is added where it is wanted.
    ui.spacing_mut().item_spacing.y = 0.0;
    if shown.window.top_box {
        let (top_box, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), BOX_HEIGHT), Sense::hover());
        ui.painter()
            .rect_filled(top_box, RADIUS, visuals.extreme_bg_color);
        let painter = ui.painter_at(top_box);
        paint_top_box(&painter, &cell.top, pictures, visuals.weak_text_color());
        ui.add_space(BOX_GAP);
    }
    if !cell.place.is_empty() {
        ui.label(RichText::new(&cell.place).monospace());
    }
    let words = shown.window.words;
    let state = if row.off {
        words.off
    } else {
        state_name(shown.state, shown.outline, words)
    };
    ui.label(RichText::new(state).color(visuals.weak_text_color()));
    if shown.state == CellState::Blocked
        && !row.off
        && let Some(blocked_by) = words.blocked_by
    {
        let causes = drop_export_codes(row);
        if !causes.is_empty() {
            ui.label(
                RichText::new(format!("{blocked_by} ({})", causes.join(", ")))
                    .color(visuals.weak_text_color()),
            );
        }
    }
    if cell.messages.is_empty()
        && let RowBody::Messages(messages) = &row.body
    {
        for message in messages.iter().filter(|m| m.tone == Tone::Error) {
            ui.label(RichText::new(&message.text).color(tone_colour(message.tone, &visuals)));
        }
    }
    if shown.colouring == Colouring::Sizes {
        sizes::block(ui, cell);
    }
    let mut messages: Vec<&Message> = cell.messages.iter().collect();
    messages.sort_by(|a, b| {
        b.severity
            .cmp(&a.severity)
            .then_with(|| a.code.code.cmp(&b.code.code))
    });
    // The room the paths, the notes and the findings may take: what is left below down to the
    // screen's bottom, less the gap, the buttons and the body's lower margin and the frame's
    // stroke.
    let screen = ui.ctx().content_rect();
    let start = ui.cursor().min;
    let below = FINDING_GAP
        + buttons_height(ui)
        + f32::from(BODY_MARGIN)
        + ui.visuals().window_stroke().width;
    // A window taller than what its place leaves is moved up by egui on the next frame, so the
    // least height is given whatever is left, but for what a window at the screen's top has not.
    let least = LEAST_FINDINGS.min(screen.height() - (start.y - shown.top) - below);
    let height = (screen.bottom() - start.y - below).max(least).max(0.0);
    // The scroll area is given this whole room. By itself it takes what the last frame's window
    // leaves it, and that window stood on another cell and may have been shorter.
    let room = Rect::from_min_size(start, vec2(ui.available_width(), height));
    let mut scrolled = ui.new_child(egui::UiBuilder::new().max_rect(room));
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        // egui's own least height, which knows nothing of the screen.
        .min_scrolled_height(0.0)
        .id_salt(format!("{} {:?}", key.row, key.place))
        .show(&mut scrolled, |ui| {
            paths_and_notes(ui, cell);
            if messages.is_empty() {
                ui.add_space(FINDING_GAP);
                ui.label(RichText::new("No findings.").color(visuals.weak_text_color()));
            }
            for message in messages {
                ui.add_space(FINDING_GAP);
                let colour = match message.severity {
                    Severity::Fatal | Severity::Error => visuals.error_fg_color,
                    Severity::Warning => visuals.warn_fg_color,
                    Severity::Info => visuals.text_color(),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(message.severity.name()).color(colour));
                    let code = ui
                        .link(RichText::new(message.code.code.as_ref()).monospace())
                        .on_hover_text("Open the help at this message");
                    if code.clicked() {
                        response.help = Some(message.code.clone());
                    }
                });
                if let Some(about) = about(&message.scope) {
                    ui.label(RichText::new(about).monospace().color(colour));
                }
                if !message.context.is_empty() {
                    let fields: Vec<String> = message
                        .context
                        .iter()
                        .map(|(key, value)| format!("{key}={value}"))
                        .collect();
                    ui.label(RichText::new(fields.join(", ")).monospace().color(colour));
                }
                if let Some(row) = shown
                    .catalog
                    .iter()
                    .find(|row| row.code == message.code.code)
                {
                    let effect = if message.disposition == Disposition::PassedThrough {
                        "Kept anyway."
                    } else {
                        row.effect
                    };
                    for text in [row.when, effect] {
                        ui.add_space(LINE_GAP);
                        ui.label(code_spans(ui, text, visuals.text_color()));
                    }
                }
                if let Some(fix) = (shown.fixes)(row, message) {
                    ui.add_space(FIX_GAP);
                    let greyed = shown.in_flight.then_some(fix.waits);
                    let button = egui::Button::new(fix.label).wrap();
                    // The id is the finding's, not its place's alone: a check that ends between a
                    // press and its release can put another finding there.
                    let clicked = ui
                        .push_id(format!("{message:?}"), |ui| {
                            button_or_why(ui, button, Some(fix.tooltip), greyed).clicked()
                        })
                        .inner;
                    if clicked {
                        response.fix = Some(FixClick {
                            row: row.key.clone(),
                            finding: message.clone(),
                        });
                    }
                }
            }
        });
    ui.advance_cursor_after_rect(scrolled.min_rect());
    ui.add_space(FINDING_GAP);
}

/// `cell`'s `From` and `To` paths, each under its word, then its notes. The findings under them
/// start with a gap of their own.
fn paths_and_notes(ui: &mut egui::Ui, cell: &Cell) {
    if !cell.from.is_empty() {
        ui.label(RichText::new("From").weak());
        for path in &cell.from {
            ui.add_space(LINE_GAP);
            ui.label(RichText::new(path).monospace());
        }
    }
    if let Some(to) = &cell.to {
        if !cell.from.is_empty() {
            ui.add_space(LINE_GAP);
        }
        ui.label(RichText::new("To").weak());
        ui.add_space(LINE_GAP);
        ui.label(RichText::new(to).monospace());
    }
    for note in &cell.notes {
        ui.add_space(NOTE_GAP);
        ui.label(RichText::new(note));
    }
    if !cell.notes.is_empty() {
        ui.add_space(NOTE_GAP - FINDING_GAP);
    }
}

/// The codes of `row`'s findings that drop the whole export: the label's and every
/// cell's, each once, in the order `cell_places` walks them. They are what a blocked
/// cell's window names, since the dropping finding sits on another cell.
fn drop_export_codes(row: &Row) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for (_, cell) in cell_places(row) {
        for message in &cell.messages {
            let code = message.code.code.as_ref();
            if message.disposition == Disposition::DropExport
                && !codes.iter().any(|seen| seen == code)
            {
                codes.push(code.to_owned());
            }
        }
    }
    codes
}

/// How a picture in the top box is fitted in its area: `Shrink` draws it at most at its
/// own size, shrunk to fit; `Fill` as large as fits.
enum Fit {
    /// At most at its own size: a small picture is not enlarged, which would blur it.
    Shrink,
    /// As large as the area fits, its shape kept.
    Fill,
}

/// Draws what `top` holds in the top box `painter` is clipped to: each picture, asked of
/// `pictures`, straight on the box's background (a cut-out portrait or a crest shows its own
/// shape), and "No logo" in `weak` where a missing logo would be.
fn paint_top_box(
    painter: &egui::Painter,
    top: &TopBox,
    pictures: &mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    weak: Color32,
) {
    let area = painter.clip_rect();
    let middle = Rect::from_center_size(area.center(), PICTURE_MAX.min(area.size()));
    match top {
        TopBox::Empty => {}
        TopBox::Picture(file) => paint_picture(painter, pictures, file, middle, Fit::Shrink),
        TopBox::Logo(logo) => {
            paint_logo(painter, pictures, logo.as_ref(), middle, weak, Fit::Shrink)
        }
        TopBox::Player { portrait, logo } => {
            let top = area.bottom() - TILE_GAP - CORNER.y;
            let left = Rect::from_min_size(pos2(area.left() + TILE_GAP, top), CORNER);
            let right_x = area.right() - TILE_GAP - CORNER.x;
            let right = Rect::from_min_size(pos2(right_x, top), CORNER);
            if let Some(portrait) = portrait {
                paint_picture(painter, pictures, portrait, left, Fit::Fill);
            }
            paint_logo(painter, pictures, logo.as_ref(), right, weak, Fit::Fill);
        }
        TopBox::Portraits { portraits, logo } => {
            let last = TILES_ACROSS * TILES_DOWN - 1;
            for (index, portrait) in portraits.iter().enumerate().take(last) {
                if let Some(portrait) = portrait {
                    paint_picture(painter, pictures, portrait, tile(area, index), Fit::Fill);
                }
            }
            paint_logo(
                painter,
                pictures,
                logo.as_ref(),
                tile(area, last),
                weak,
                Fit::Fill,
            );
        }
    }
}

/// The portraits grid's tile `index` in `area`, counted across then down.
fn tile(area: Rect, index: usize) -> Rect {
    let gaps = vec2((TILES_ACROSS - 1) as f32, (TILES_DOWN - 1) as f32) * TILE_GAP;
    let tiles = vec2(TILES_ACROSS as f32, TILES_DOWN as f32);
    let size = (area.size() - Vec2::splat(2.0 * TILE_GAP) - gaps) / tiles;
    let at = vec2((index % TILES_ACROSS) as f32, (index / TILES_ACROSS) as f32);
    let min = area.min + Vec2::splat(TILE_GAP) + at * (size + Vec2::splat(TILE_GAP));
    Rect::from_min_size(min, size)
}

/// The logo fitted in `area` as `fit` asks, or "No logo" in `weak` at its centre when
/// there is none.
fn paint_logo(
    painter: &egui::Painter,
    pictures: &mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    logo: Option<&PictureFile>,
    area: Rect,
    weak: Color32,
    fit: Fit,
) {
    match logo {
        Some(logo) => paint_picture(painter, pictures, logo, area, fit),
        None => {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "No logo",
                FontId::proportional(NO_LOGO_SIZE),
                weak,
            );
        }
    }
}

/// `file`'s picture fitted in `area` as `fit` asks, its shape kept, centred; nothing
/// while it loads or when it cannot be read.
fn paint_picture(
    painter: &egui::Painter,
    pictures: &mut dyn FnMut(&PictureFile) -> Option<TextureHandle>,
    file: &PictureFile,
    area: Rect,
    fit: Fit,
) {
    let Some(texture) = pictures(file) else {
        return;
    };
    let size = texture.size_vec2();
    let scale = (area.width() / size.x).min(area.height() / size.y);
    let scale = match fit {
        Fit::Shrink => scale.min(1.0),
        Fit::Fill => scale,
    };
    let rect = Rect::from_center_size(area.center(), size * scale);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), rect, whole, NO_TINT);
}

/// The height a button on the window takes: its text with its padding, at least the
/// interact size.
fn buttons_height(ui: &egui::Ui) -> f32 {
    let spacing = ui.spacing();
    (ui.text_style_height(&TextStyle::Button) + 2.0 * spacing.button_padding.y)
        .max(spacing.interact_size.y)
}

/// The window's buttons: the look's open button, as [`OpenButton`] draws it, its click
/// landing in `response`, then Copy messages when `copy` is given, reading "Copied" when it is
/// `true`. Returns whether Copy messages was clicked.
fn buttons(
    ui: &mut egui::Ui,
    row: &Row,
    cell: &Cell,
    window: WindowLook,
    copy: Option<bool>,
    response: &mut GridResponse,
) -> bool {
    ui.horizontal(|ui| {
        // The cell's own button is drawn only when the cell has an open; the
        // export's is always drawn, greyed out when the label has none.
        match window.open_button {
            OpenButton::CellFolder => {
                if let Some(open) = &cell.open
                    && open_button(ui, "Open folder", Some(open)).clicked()
                {
                    response.open = Some(open.clone());
                }
            }
            OpenButton::ExportFolder => {
                if open_button(ui, "Open the old folder", row.label.open.as_ref()).clicked() {
                    response.open = row.label.open.clone();
                }
            }
        }
        let Some(copied) = copy else {
            return false;
        };
        let text = if copied { "Copied" } else { "Copy messages" };
        ui.button(text)
            .on_hover_text("Puts this export's log lines on the clipboard, to send to its member")
            .clicked()
    })
    .inner
}

/// The window's open button for `open`: `text` names it, greyed out when `open` is `None`.
/// An archive's open ([`Open::Select`]) gives it the tooltip "Opens the folder holding this
/// archive". The caller opens `open` when the button is clicked.
fn open_button(ui: &mut egui::Ui, text: &'static str, open: Option<&Open>) -> egui::Response {
    let button = add_enabled(ui, open.is_some(), egui::Button::new(text));
    match open {
        Some(Open::Select(_)) => button.on_hover_text("Opens the folder holding this archive"),
        Some(Open::Folder(_)) | None => button,
    }
}

/// The Open folder button for a tool's own menus (the Compiler's log line menu), for a cell
/// whose [`open_of`] is `open`: greyed out when that is `None`. A cell's window draws its
/// button itself, from its look's [`OpenButton`]. An archive's cell
/// ([`Open::Select`]) gives it the tooltip "Opens the folder holding this archive". The
/// caller opens `open` when the button is clicked.
pub fn open_folder_button(ui: &mut egui::Ui, open: Option<&Open>) -> egui::Response {
    open_button(ui, "Open folder", open)
}

/// The file or folder a finding is about, as the log names it; `None` for the export or the
/// run as a whole.
fn about(scope: &Scope) -> Option<String> {
    match scope {
        Scope::Run | Scope::Export { .. } => None,
        Scope::Folder { path, .. } | Scope::File { path, .. } => Some(path.as_str().to_owned()),
        Scope::RosterEntry { file, line, .. } => Some(format!("{} line {line}", file.as_str())),
    }
}

/// A catalog text in `colour`, its `code` spans in the monospace font and their backticks
/// dropped: the only Markdown the catalog's texts use.
fn code_spans(ui: &egui::Ui, text: &str, colour: Color32) -> LayoutJob {
    let body = TextStyle::Body.resolve(ui.style());
    let code = TextStyle::Monospace.resolve(ui.style());
    let mut job = LayoutJob::default();
    for (index, part) in text.split('`').enumerate() {
        let font = if index % 2 == 1 { &code } else { &body };
        job.append(part, 0.0, TextFormat::simple(font.clone(), colour));
    }
    job
}

#[cfg(test)]
mod tests;

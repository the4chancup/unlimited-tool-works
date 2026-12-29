//! The players changed in PES in the window (the draft's `bringEdits`): what the last search found,
//! and the table that lists it, which the toolbar's button and the notice's Show open.

use egui::RichText;
use studio_core::widgets::{modal, modal_buttons, modal_sentence_gap};

use super::upgrade_dpfl::list_box;
use crate::pes_edits::PlayerEdits;

/// The table's content width (the draft's `width:460px`).
const WIDTH: f32 = 460.0;
/// The list's most height before it scrolls, its column titles included (the draft's
/// `max-height:280px`).
const LIST_HEIGHT: f32 = 280.0;
/// How far a setting stands in from its player's line.
const INDENT: f32 = 8.0;
/// Where the Export and the PES columns start, and where the last one ends, short of the scroll
/// bar. The longest name of a setting fits its column.
const EXPORT_X: f32 = 206.0;
const PES_X: f32 = 321.0;
const END_X: f32 = 436.0;
/// The room between two columns.
const COLUMN_GAP: f32 = 8.0;

/// What the last search for players changed in PES found, and whether the table over it is open.
#[derive(Default)]
pub(crate) struct PesEdits {
    players: Vec<PlayerEdits>,
    /// The table's lines: a player, then each of his edits, by their places in `players`. Another
    /// save put in the place of the compiled one makes thousands of them, so a frame draws only
    /// those in view.
    lines: Vec<(usize, Option<usize>)>,
    open: bool,
}

impl PesEdits {
    /// Takes what a search found. A list that changed closes the table.
    pub(crate) fn replace(&mut self, players: Vec<PlayerEdits>) {
        if players == self.players {
            return;
        }
        self.lines = players
            .iter()
            .enumerate()
            .flat_map(|(at, player)| {
                std::iter::once((at, None))
                    .chain((0..player.edits.len()).map(move |edit| (at, Some(edit))))
            })
            .collect();
        self.players = players;
        self.open = false;
    }

    /// Opens the table, when there is anything to list.
    pub(crate) fn open(&mut self) {
        self.open = !self.players.is_empty();
    }

    /// `3 players changed in PES since the last compile`: the notice, and the button's tooltip.
    /// `None` when there are none.
    pub(crate) fn summary(&self) -> Option<String> {
        let count = self.players.len();
        let noun = if count == 1 { "player" } else { "players" };
        (count > 0).then(|| format!("{count} {noun} changed in PES since the last compile"))
    }

    /// Draws the table while it is open.
    pub(super) fn show(&mut self, ui: &egui::Ui) {
        if !self.open {
            return;
        }
        let id = egui::Id::unique("compiler_pes_edits");
        let response = modal(ui.ctx(), id, "Players changed in PES", |ui| {
            ui.set_width(WIDTH);
            ui.label("The next compile writes the exports' values over these changes:");
            modal_sentence_gap(ui);
            list_box(ui, |ui| self.list(ui));
            modal_buttons(ui, |ui| ui.button("Close").clicked())
        });
        self.open = !(response.inner || response.should_close());
    }

    /// The table's column titles, and its lines scrolling under them.
    fn list(&self, ui: &mut egui::Ui) {
        let height = ui.spacing().interact_size.y;
        let top = ui.cursor().top();
        let titles = ["Setting", "Export", "PES"].map(|title| RichText::new(title).strong());
        row(ui, height, 0.0, titles);
        let titles_height = ui.cursor().top() - top;
        egui::ScrollArea::vertical()
            .id_salt("pes_edits")
            .max_height(LIST_HEIGHT - titles_height)
            .auto_shrink([false, true])
            .show_rows(ui, height, self.lines.len(), |ui, range| {
                for (player, edit) in &self.lines[range] {
                    let player = &self.players[*player];
                    match edit.map(|edit| &player.edits[edit]) {
                        None => player_line(ui, height, &player.label),
                        Some(edit) => row(
                            ui,
                            height,
                            INDENT,
                            [
                                RichText::new(&edit.setting),
                                RichText::new(&edit.export).monospace(),
                                RichText::new(&edit.save).monospace(),
                            ],
                        ),
                    }
                }
            });
    }
}

/// A row of the table, its first cell `indent` points in. A text too long for its column is cut,
/// and shows whole in a tooltip.
fn row(ui: &mut egui::Ui, height: f32, indent: f32, [setting, export, pes]: [RichText; 3]) {
    let line = line(ui, height);
    cell(ui, line, indent..=EXPORT_X - COLUMN_GAP, setting);
    cell(ui, line, EXPORT_X..=PES_X - COLUMN_GAP, export);
    cell(ui, line, PES_X..=END_X, pes);
}

/// The line that names a player, over the whole width.
fn player_line(ui: &mut egui::Ui, height: f32, label: &str) {
    let line = line(ui, height);
    cell(ui, line, 0.0..=END_X, RichText::new(label).strong());
}

/// Takes the room of a line `height` tall.
fn line(ui: &mut egui::Ui, height: f32) -> egui::Rect {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(END_X, height), egui::Sense::hover());
    rect
}

/// `text` in `line`, between the points `x` from its left.
fn cell(ui: &mut egui::Ui, line: egui::Rect, x: std::ops::RangeInclusive<f32>, text: RichText) {
    let across = line.left() + x.start()..=line.left() + x.end();
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_x_y_ranges(across, line.y_range()))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
    .add(egui::Label::new(text).truncate());
}

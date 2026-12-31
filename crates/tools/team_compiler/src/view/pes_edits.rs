//! The players changed in PES in the window (the draft's `bringEdits`): what the last search found,
//! and the table that lists it, which the toolbar's button and the notice's Show open. The member
//! ticks there the changes to bring into the exports. The question that a compile asks first
//! ([`super::compile_question`]) draws a table of its own over the changes that it is about.

use std::collections::BTreeSet;

use egui::{Rangef, RichText};
use studio_core::widgets::{add_enabled, checkbox, modal, modal_buttons, modal_sentence_gap};

use super::upgrade_dpfl::{list_box, text_width};
use crate::pes_edits::{Edit, NoBox, PlayerEdits};

/// The table's content width (the draft's `width:460px`).
const WIDTH: f32 = 460.0;
/// The list's most height before it scrolls, its column titles included (the draft's
/// `max-height:280px`).
const LIST_HEIGHT: f32 = 280.0;
/// Where the last column ends, short of the scroll bar.
pub(super) const END_X: f32 = 436.0;
/// The room between two columns.
pub(super) const COLUMN_GAP: f32 = 8.0;
/// The room over a player's line that the other lines don't have (the draft's `.who`).
const PLAYER_GAP: f32 = 5.0;
/// The width that a value keeps beside a long note, about eight characters: the note is cut
/// before it.
const VALUE_WIDTH: f32 = 64.0;

/// The places in the list of a player and of one of his edits.
type Place = (usize, usize);

/// What the last search for players changed in PES found, and whether the table over it is open.
#[derive(Default)]
pub(crate) struct PesEdits {
    /// Every player the search found.
    found: Vec<PlayerEdits>,
    /// The grid rows of the exports unticked in the compile column.
    unticked: BTreeSet<String>,
    /// The table of the players found but for the unticked exports', whose edits the next compile
    /// leaves in the save.
    pub(crate) table: EditsTable,
    open: bool,
}

/// A table of players changed in PES, with the ticks of its boxes.
#[derive(Default)]
pub(crate) struct EditsTable {
    players: Vec<PlayerEdits>,
    /// The table's lines: a player, then each of his edits, by their places in `players`. Another
    /// save put in the place of the compiled one makes thousands of them, so a frame draws only
    /// those in view.
    lines: Vec<(usize, Option<usize>)>,
    /// The edits whose box is ticked.
    ticked: BTreeSet<Place>,
    /// The columns as the list's texts need them, measured in the table's first frame.
    columns: Option<Columns>,
    /// Whether the table opened since it was last drawn: its list then starts at the top, not where
    /// it was scrolled to before.
    from_top: bool,
    /// How it took the place of another list under the member's eyes, which the dialog says, since the
    /// new list can look the same at its top. `None` for one that they opened.
    pub(crate) list_changed: Option<ListChanged>,
}

/// When the list of an open table changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListChanged {
    /// By itself, while the member read it.
    Meanwhile,
    /// As they clicked: the click was about the other list, and did nothing.
    AtClick,
}

impl ListChanged {
    /// The line over the dialog's sentence.
    fn words(self) -> &'static str {
        match self {
            ListChanged::Meanwhile => "The list has just changed. Check it again.",
            ListChanged::AtClick => {
                "The list has just changed, so nothing was done. Check it again."
            }
        }
    }
}

/// Where each column starts and ends, from the left of the list.
#[derive(Debug, Clone, Copy)]
struct Columns {
    setting: Rangef,
    export: Rangef,
    pes: Rangef,
    note: Rangef,
}

impl PesEdits {
    /// Takes what a search found. Returns whether the table lists other edits now, which closes it.
    pub(crate) fn replace(&mut self, found: Vec<PlayerEdits>) -> bool {
        if found == self.found {
            return false;
        }
        self.found = found;
        self.list_players()
    }

    /// Every player that the last search found, those of the unticked exports included.
    pub(crate) fn found(&self) -> &[PlayerEdits] {
        &self.found
    }

    /// Leaves out the players of the exports whose grid rows are `unticked` in the compile column.
    pub(super) fn leave_out(&mut self, unticked: &BTreeSet<String>) {
        if *unticked != self.unticked {
            self.unticked = unticked.clone();
            self.list_players();
        }
    }

    /// Lists the players found but for those left out. A list that changed closes the table, and
    /// its ticks go. Returns whether it did.
    fn list_players(&mut self) -> bool {
        let found = self.found.iter();
        let listed = found.filter(|player| !self.unticked.contains(&player.row));
        let players: Vec<PlayerEdits> = listed.cloned().collect();
        if players == self.table.players {
            return false;
        }
        self.table = EditsTable::new(players);
        self.open = false;
        true
    }

    /// Whether the table is open.
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the table, when there is anything to list.
    pub(crate) fn open(&mut self) {
        self.open = !self.table.players.is_empty();
        self.table.from_top = true;
        self.table.list_changed = None;
    }

    /// Closes the table. Its ticks stay for when it opens again on the same list.
    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// `3 players changed in PES since the last compile`: the notice's text. `None` when there are
    /// none.
    pub(crate) fn summary(&self) -> Option<String> {
        let count = self.table.players.len();
        (count > 0).then(|| {
            format!(
                "{} changed in PES since the last compile",
                players_text(count)
            )
        })
    }

    /// The tooltip of Bring in PES edits, the [`PesEdits::summary`]; `None` while the button does
    /// not stand beside Compile, since it never promises what cannot be done
    /// ([`EditsTable::can_keep_any`]).
    pub(super) fn button_tip(&self) -> Option<String> {
        if self.table.can_keep_any() {
            self.summary()
        } else {
            None
        }
    }

    /// Draws the table while it is open. Returns whether Bring into the exports was clicked, which it
    /// can't be while a click `waits` for its search. `compile_queued` is whether a compile starts
    /// once the table has closed.
    pub(super) fn show(&mut self, ui: &egui::Ui, waits: bool, compile_queued: bool) -> bool {
        if !self.open {
            return false;
        }
        let any_box = self.table.any_box();
        let fate = if compile_queued {
            "A compile is waiting. It will start once you close this, and write over these changes."
        } else {
            "The next compile will write over these changes."
        };
        let offer = if any_box {
            "Tick the ones to bring into the exports:"
        } else {
            "None can be brought into the exports:"
        };
        let sentence = format!("{fate} {offer}");
        let id = egui::Id::unique("compiler_pes_edits");
        let response = self.table.show(ui, id, &sentence, |ui, any_ticked| {
            if !any_box {
                return (false, ui.button("Close").clicked());
            }
            let bring = egui::Button::new("Bring into the exports");
            let bring = add_enabled(ui, any_ticked && !waits, bring);
            (bring.clicked(), ui.button("Cancel").clicked())
        });
        let (bring, close) = response.inner;
        if close || response.should_close() {
            self.close();
        }
        bring
    }
}

impl EditsTable {
    /// The table of `players`, its boxes ticked as [`PlayerEdits::starts_ticked`] says.
    pub(crate) fn new(players: Vec<PlayerEdits>) -> EditsTable {
        let lines = players.iter().enumerate().flat_map(|(at, player)| {
            std::iter::once((at, None))
                .chain((0..player.edits.len()).map(move |edit| (at, Some(edit))))
        });
        let places = players.iter().enumerate().flat_map(|(at, player)| {
            let edits = player.edits.iter().enumerate();
            let ticked = edits.filter(|(_, edit)| player.starts_ticked(edit));
            ticked.map(move |(edit, _)| (at, edit))
        });
        EditsTable {
            lines: lines.collect(),
            ticked: places.collect(),
            columns: None,
            from_top: true,
            list_changed: None,
            players,
        }
    }

    /// The players listed.
    pub(crate) fn players(&self) -> &[PlayerEdits] {
        &self.players
    }

    /// Whether the member can still keep one of the edits: it has a box, or its export is an archive
    /// that can be unpacked.
    pub(crate) fn can_keep_any(&self) -> bool {
        let mut edits = self.players.iter().flat_map(|player| &player.edits);
        edits.any(|edit| matches!(edit.value, Ok(_) | Err(NoBox::Archive)))
    }

    /// Whether one of the edits has a box.
    pub(super) fn any_box(&self) -> bool {
        let mut edits = self.players.iter().flat_map(|player| &player.edits);
        edits.any(|edit| edit.value.is_ok())
    }

    /// The ticked edits, each with its player.
    pub(crate) fn ticked(&self) -> impl Iterator<Item = (&PlayerEdits, &Edit)> {
        self.ticked.iter().map(|(player, edit)| {
            let player = &self.players[*player];
            (player, &player.edits[*edit])
        })
    }

    /// `PES edits of 2 players brought into the exports`: the notice once the ticked edits are.
    pub(crate) fn brought_text(&self) -> String {
        let players: BTreeSet<usize> = self.ticked.iter().map(|(player, _)| *player).collect();
        format!(
            "PES edits of {} brought into the exports",
            players_text(players.len())
        )
    }

    /// Draws the table in the dialog `id`, between `sentence` and what `buttons` adds, laid out from
    /// the right. `buttons` is told whether a box is ticked. Which buttons it adds may depend on
    /// [`EditsTable::any_box`] alone.
    pub(super) fn show<R>(
        &mut self,
        ui: &egui::Ui,
        id: egui::Id,
        sentence: &str,
        buttons: impl FnOnce(&mut egui::Ui, bool) -> R,
    ) -> egui::ModalResponse<R> {
        modal(ui.ctx(), id, "Players changed in PES", |ui| {
            ui.set_width(WIDTH);
            if let Some(changed) = self.list_changed {
                ui.colored_label(ui.visuals().warn_fg_color, changed.words());
                modal_sentence_gap(ui);
            }
            ui.label(sentence);
            modal_sentence_gap(ui);
            list_box(ui, |ui| self.list(ui));
            let any_ticked = !self.ticked.is_empty();
            // egui pairs a release with the id pressed. The list can change under a pressed button,
            // whose place and turn another one then takes.
            modal_buttons(ui, |ui| {
                ui.push_id(self.any_box(), |ui| buttons(ui, any_ticked))
                    .inner
            })
        })
    }

    /// The table's column titles, and its lines scrolling under them.
    fn list(&mut self, ui: &mut egui::Ui) {
        let list_id = ui.scope_id();
        let columns = *self
            .columns
            .get_or_insert_with(|| Columns::measured(ui, &self.players));
        let height = ui.spacing().interact_size.y;
        let top = ui.cursor().top();
        titles(ui, height, columns);
        let titles_height = ui.cursor().top() - top;
        let mut area = egui::ScrollArea::vertical();
        if std::mem::take(&mut self.from_top) {
            area = area.vertical_scroll_offset(0.0);
        }

        let pitch = height + ui.spacing().item_spacing.y;
        let (players, lines) = (&self.players, &self.lines);
        let line_top = |line: usize| line as f32 * pitch + (lines[line].0 + 1) as f32 * PLAYER_GAP;
        let total = lines.len() as f32 * pitch - ui.spacing().item_spacing.y
            + players.len() as f32 * PLAYER_GAP;
        let mut clicked = None;
        area.id_salt("pes_edits")
            .max_height(LIST_HEIGHT - titles_height)
            .auto_shrink([false, true])
            .show_viewport(ui, |ui, view| {
                ui.set_height(total);
                let origin = ui.max_rect().left_top();
                let in_view = (0..lines.len())
                    .skip_while(|line| line_top(*line) + height <= view.top())
                    .take_while(|line| line_top(*line) < view.bottom());
                for line in in_view {
                    let (at, edit) = lines[line];
                    let rect = egui::Rect::from_min_size(
                        origin + egui::vec2(0.0, line_top(line)),
                        egui::vec2(END_X, height),
                    );
                    // An id that stays the line's while the list scrolls, so that a pressed box
                    // does not hand its state to the next one.
                    let id = list_id.with(line);
                    let ui = &mut ui.new_child(egui::UiBuilder::new().scope_id(id).max_rect(rect));
                    let player = &players[at];
                    let Some(edit) = edit else {
                        player_line(ui, player);
                        continue;
                    };
                    let place = (at, edit);
                    let edit = &player.edits[edit];
                    let mut ticked = self.ticked.contains(&place);
                    if edit_line(ui, columns, edit, &mut ticked) {
                        clicked = Some((place, ticked));
                    }
                }
            });
        if let Some((place, ticked)) = clicked {
            self.tick(place, ticked);
        }
    }

    /// Ticks the box of the edit at `place`, or unticks it. A folder's file holds one value of a
    /// setting, so a tick takes away those of the folder's other players on another value of it.
    fn tick(&mut self, place: Place, ticked: bool) {
        if !ticked {
            self.ticked.remove(&place);
            return;
        }
        let players = &self.players;
        let edit_at = |(player, edit): Place| (&players[player], &players[player].edits[edit]);
        let (player, edit) = edit_at(place);
        self.ticked.retain(|other| {
            let (other_player, other) = edit_at(*other);
            other.key != edit.key || other.value == edit.value || other_player.files != player.files
        });
        self.ticked.insert(place);
    }
}

impl Columns {
    /// The columns that the edits of `players` need. Each text is measured once: a long list
    /// repeats the same few.
    fn measured(ui: &egui::Ui, players: &[PlayerEdits]) -> Columns {
        let widest = |title: &str, monospace: bool, text: fn(&Edit) -> &str| {
            let edits = players.iter().flat_map(|player| &player.edits);
            let texts: BTreeSet<&str> = edits.map(text).collect();
            let cells = texts.into_iter().map(|text| {
                let text = RichText::new(text);
                if monospace { text.monospace() } else { text }
            });
            cells
                .chain([RichText::new(title).strong()])
                .map(|text| text_width(ui, text))
                .fold(0.0, f32::max)
        };
        let widths = column_widths(
            names_x(ui) + widest("Setting", false, |edit| &edit.setting),
            widest("Export", true, |edit| &edit.export),
            widest("PES", true, |edit| &edit.save),
            widest("", false, |edit| note(edit).unwrap_or_default()),
        );
        let mut left = 0.0;
        let [setting, export, pes, note] = widths.map(|width| {
            let column = Rangef::new(left, left + width);
            left = column.max + COLUMN_GAP;
            column
        });
        Columns {
            setting,
            export,
            pes,
            note,
        }
    }
}

/// The widths of the four columns, from those that their texts need. Room left over is shared out
/// in proportion. Short of room, the setting keeps its width, then each value a part of its own,
/// then the note; what the note leaves goes to the two values, evenly but for one that needs less.
pub(super) fn column_widths(setting: f32, export: f32, pes: f32, note: f32) -> [f32; 4] {
    let room = END_X - 3.0 * COLUMN_GAP;
    let needed = [setting, export, pes, note];
    let sum: f32 = needed.iter().sum();
    if sum <= room {
        return needed.map(|width| width * room / sum);
    }
    let kept = export.min(VALUE_WIDTH) + pes.min(VALUE_WIDTH);
    let note = note.min((room - setting - kept).max(0.0));
    let left = room - setting - note;
    let export = export.min((left - pes).max(left / 2.0));
    [setting, export, pes.min(left - export), note]
}

/// `1 player`, `3 players`.
fn players_text(count: usize) -> String {
    let noun = if count == 1 { "player" } else { "players" };
    format!("{count} {noun}")
}

/// The words at the end of `edit`'s row, if any.
fn note(edit: &Edit) -> Option<&'static str> {
    match edit.value {
        Err(no_box) => no_box.words(),
        Ok(_) => edit.changed_in_both.then_some("changed in both"),
    }
}

/// How far the name of a setting stands from the left: a box and the room after it.
fn names_x(ui: &egui::Ui) -> f32 {
    ui.spacing().icon_width + ui.spacing().icon_spacing
}

/// The line of the columns' titles.
fn titles(ui: &mut egui::Ui, height: f32, columns: Columns) {
    let (line, _) = ui.allocate_exact_size(egui::vec2(END_X, height), egui::Sense::hover());
    let mut title = |column, title: &str| {
        let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(line));
        cell(ui, column, RichText::new(title).strong());
    };
    title(columns.setting, "Setting");
    title(columns.export, "Export");
    title(columns.pes, "PES");
}

/// The line that names a player, and says what holds for all of his edits.
fn player_line(ui: &mut egui::Ui, player: &PlayerEdits) {
    let mut text = egui::text::LayoutJob::default();
    let mut append = |part: RichText| {
        let font = egui::FontSelection::Default;
        part.append_to(&mut text, ui.style(), font, egui::Align::Center);
    };
    append(RichText::new(&player.label).strong());
    if let Some(note) = player_note(player) {
        append(RichText::new(format!("  {note}")).weak());
    }
    cell(ui, Rangef::new(0.0, END_X), text);
}

/// What a player's line says after his name.
fn player_note(player: &PlayerEdits) -> Option<String> {
    let mut values = player.edits.iter().map(|edit| &edit.value);
    if values.any(|value| *value == Err(NoBox::Archive)) {
        return Some("In an archive: unpack it first".to_owned());
    }
    // The words are about bringing his edits, so they need one that can be brought.
    if player.edits.iter().all(|edit| edit.value.is_err()) {
        return None;
    }
    let slots: Vec<String> = player
        .shared_with
        .iter()
        .map(|slot| format!("{slot:02}"))
        .collect();
    let (last, others) = slots.split_last()?;
    Some(if others.is_empty() {
        format!("Shares his folder with {last}, who gets this too")
    } else {
        let others = others.join(", ");
        format!("Shares his folder with {others} and {last}, who get this too")
    })
}

/// The line of `edit`, with a box when it can be brought. Returns whether the box was clicked,
/// `ticked` then being its new state.
fn edit_line(ui: &mut egui::Ui, columns: Columns, edit: &Edit, ticked: &mut bool) -> bool {
    let has_box = edit.value.is_ok();
    let clicked = if has_box {
        let ui = &mut cell_ui(ui, columns.setting);
        checkbox(ui, ticked, edit.setting.as_str()).changed()
    } else {
        let name = Rangef::new(names_x(ui), columns.setting.max);
        cell(ui, name, RichText::new(&edit.setting));
        false
    };
    cell(ui, columns.export, RichText::new(&edit.export).monospace());
    cell(ui, columns.pes, RichText::new(&edit.save).monospace());
    if let Some(note) = note(edit) {
        let note = RichText::new(note);
        let note = if has_box {
            note.color(ui.visuals().warn_fg_color)
        } else {
            note.weak()
        };
        cell(ui, columns.note, note);
    }
    clicked
}

/// `text` in the line of `ui`, in `column`. A text too long for it is cut, and shows whole in a
/// tooltip.
fn cell(ui: &mut egui::Ui, column: Rangef, text: impl Into<egui::WidgetText>) {
    cell_ui(ui, column).add(egui::Label::new(text).truncate());
}

/// The part of the line of `ui` in `column`.
fn cell_ui(ui: &mut egui::Ui, column: Rangef) -> egui::Ui {
    let line = ui.max_rect();
    let across = line.left() + column.min..=line.left() + column.max;
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_x_y_ranges(across, line.y_range()))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    )
}

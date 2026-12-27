//! The Squad screen (the draft's `squadView`): the whole team in one
//! table, one player per row, so a member reads the team at a glance.
//! Its head holds the Team selector at the player list's place and the
//! title's row as the other screens draw it; under it, the table
//! (`grid`): the place, the name and the registered position frozen at
//! its left, the group and column headings frozen at its top, the rest
//! of the cells scrolling both ways.

use pes_savefile::model::{PlayerEntry, RosterSlot};
use team_widgets::violations::Wording;

use crate::session::Session;
use crate::session::cup::cup_teams;
use crate::session::selection::TeamChoice;
use crate::view::{
    LIST_RIGHT_MARGIN, LIST_TOP_MARGIN, LIST_WIDTH, PANE_BAR_MARGIN, SaveView, TITLE_MARGIN,
    info_strip, live_marks, player_list, selected_team_id, tactics,
};

mod bands;
mod block;
pub(super) mod clipboard;
mod columns;
mod filters;
mod grid;
mod headings;
mod keys;
mod lists;
mod sort;
mod widths;

pub(crate) use columns::CardsShown;
#[cfg(test)]
pub(super) use columns::{COM_STYLE_SHORT, SKILL_SHORT};
pub(super) use sort::Sort;
pub(super) use widths::forget_widths;

/// The active cell's block's other corner (the draft's `SQ.anchor`): a
/// plain press sets it on the pressed cell and Shift or a drag keeps
/// it, so the block is the rectangle between the two; the cells apart
/// lie outside it.
#[derive(Default)]
pub(super) struct Anchor {
    /// The corner's roster slot, as the active cell's: a sort moves the
    /// rows, not it.
    pub(super) slot: u8,
    /// The corner's column, counted as the active cell's.
    pub(super) column: usize,
}

/// A cell selected apart (the draft's `SQ.apart` entry): its player's
/// roster slot and its column's key, so a sort moves the cell with its
/// row and a Show change that redraws the columns keeps it on its
/// column.
#[derive(Clone)]
pub(super) struct Apart {
    /// The player's roster slot; a slot the shown team does not hold
    /// selects nothing.
    pub(super) slot: u8,
    /// The column's key (`columns::key_at`), resolved among the columns
    /// each draw; a key no drawn column carries selects nothing.
    pub(super) key: String,
}

/// The Squad table's active cell (the draft's `SQ.active` and
/// `SQ.follow`): its player's roster slot, so a sort that moves the rows
/// keeps the cell on its player; its column as the selection counts them,
/// the frozen Pos column 0 and the scrollable columns after it; the
/// block's other corner; the cells selected apart; and whether the next
/// draw first moves it to the selected player.
#[derive(Default)]
pub(super) struct Cell {
    /// The active player's roster slot; a slot the shown team does not
    /// hold reads as the table's first row's.
    pub(super) slot: u8,
    /// The column index: 0 is Pos, 1 onward the scrollable columns.
    pub(super) column: usize,
    /// The block's other corner.
    pub(super) anchor: Anchor,
    /// The roster slots, in order, of the rows the block covered when the
    /// table was last drawn. A draw that finds others between the two corners ends the
    /// block with the active cell alone.
    pub(super) covered: Vec<u8>,
    /// The cells selected apart, as the draft's `SQ.apart`: a Ctrl+press
    /// that adds a cell makes it the active one, its own block, and the
    /// cells selected before it the cells apart; a plain press or move
    /// ends them — but a plain press on a selected card's box while more
    /// than one cell is selected keeps them, flipping the cards instead.
    pub(super) apart: Vec<Apart>,
    /// Set when Squad is entered, the selection changed outside the
    /// table, or the selected player moved; the next draw puts `slot` on
    /// the selected player's, scrolls it into view and clears this.
    pub(super) follow: bool,
    /// The draft's `SQ.none`: a click on the table's empty space cleared
    /// the selection. No cell is drawn selected or active until a cell's
    /// press, a key that moves (which brings the active cell back where
    /// it was) or `follow` ends it.
    pub(super) none: bool,
    /// The team the cells' slots are roster slots of: the table sets it
    /// each draw, so a roster trade can remap them; `None` before the
    /// first draw.
    pub(super) team: Option<u32>,
    /// Set when an undo or redo made while the table shows cells selected
    /// already moved their slots through the roster trade: the next draw
    /// keeps the cells as they are —
    /// `follow`'s rebuild is for a selection made outside the table —
    /// and clears this.
    pub(super) traded: bool,
}

/// The cells an edit of the Squad table goes to: each selected cell's
/// row and column paired, so a sparse selection writes each cell its own
/// column's value.
pub(super) struct Cells {
    /// The team the table shows.
    team_id: u32,
    /// The selected cells: each row's roster slot and its column, in
    /// slot order so `write_cells` groups a row's columns.
    cells: Vec<(u8, columns::Column)>,
}

/// Text being typed over the Squad table's selected cells (the draft's
/// `SQ.typed`), with the cells it goes to: the press that ends the typing
/// has already selected others when the text is written. A pick from a
/// cell's list and a pasted text are written as one too.
pub(super) struct Typing {
    /// The text so far.
    text: String,
    /// The cells the text goes to.
    cells: Cells,
}

/// An edit made in the Squad table.
pub(super) enum Edit {
    /// Text typed over cells.
    Typed(Typing),
    /// The cells that are cards all set to `on`.
    Cards {
        /// The cells, other columns among them.
        cells: Cells,
        /// Whether the players hold the cards.
        on: bool,
    },
    /// The player of the team's roster `slot`, counted from 0, made the
    /// captain.
    Captain {
        /// The team the table shows.
        team_id: u32,
        /// The player's roster slot.
        slot: u8,
    },
}

/// The room under the head's separator (the draft's `.squad-scroll`
/// `margin-top`).
const TABLE_MARGIN: f32 = 4.0;

/// The Squad screen's draw: the head's Team selector (`team_picker`
/// without `All teams`, since the table shows one team) at the player
/// list's place and width, then the title's row where it stands on the
/// other screens — the toggle, `<id> <name>` of the team and the
/// separator under — then the table over `span`, the panes' rect: a
/// larger window's extra width, the same amount on each side of the
/// head, and its extra height. The table's right edge stands
/// where the other screens' frames end, 14 points before the window's.
pub(super) fn show(ui: &mut egui::Ui, view: &mut SaveView, span: egui::Rect) {
    // The pitch that owns the slot popover is not drawn here, so neither is
    // the popover, and its own outside-press handling no longer runs: left
    // open, it would hold the keys. A pick armed on that pitch ends too.
    view.tactics.leave_pitch();
    let top = ui.cursor().min;
    // The selector stands where the list's own combo stands: at the
    // pane's left edge `LIST_TOP_MARGIN` down, inside the list pane's
    // span (`LIST_WIDTH` and its right margin), which the title follows.
    let strip = egui::style::ScrollStyle::solid().allocated_width();
    let selector_rect = egui::Rect::from_min_max(
        top + egui::vec2(0.0, f32::from(LIST_TOP_MARGIN)),
        egui::pos2(
            top.x + LIST_WIDTH + f32::from(LIST_RIGHT_MARGIN),
            ui.max_rect().max.y,
        ),
    );
    let mut selector_ui = ui.new_child(egui::UiBuilder::new().max_rect(selector_rect));
    player_list::team_picker(&mut selector_ui, view, LIST_WIDTH - strip, false);
    let selector_bottom = selector_ui.min_rect().max.y;
    // The team the table shows (the draft's `selTeam`): the picked team,
    // or — `All` left standing, as the empty-category fallback leaves it
    // — the selected row's, else the save's first cup team.
    let team_id = match view.team {
        TeamChoice::Team(id) => Some(id),
        TeamChoice::All => selected_team_id(view).or_else(|| {
            view.session
                .as_ref()
                .and_then(|session| cup_teams(session.file()).next().map(|team| team.id))
        }),
    };
    // No team to name (a save with no cup team): the selector alone.
    let Some(team_id) = team_id else {
        return;
    };
    let Some(name) = view
        .session
        .as_ref()
        .and_then(|session| session.file().team(team_id))
        .map(|team| team.name.clone())
    else {
        return;
    };
    // The title's row where the detail pane's own stands: `TITLE_MARGIN`
    // under the panes' top, from the selector column's right edge to the
    // pane's content edge (its scroll bar's strip off).
    // Where the other screens' frames end, from the central panel's content
    // edge: the panel's right margin given back, less `PANE_BAR_MARGIN` and
    // the scroll bar's strip.
    let inset = f32::from(egui::Frame::central_panel(ui.style()).inner_margin.right)
        - PANE_BAR_MARGIN
        - strip;
    let right = ui.max_rect().max.x + inset;
    let mut title_ui = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(
        egui::pos2(selector_rect.max.x, top.y + f32::from(TITLE_MARGIN)),
        egui::pos2(right, ui.max_rect().max.y),
    )));
    info_strip::view_title(&mut title_ui, view, team_id, &name);
    // A segment pressed in the title left Squad: the table drawn on would
    // select its active cell's player over the team Gameplan selected. The
    // text being typed is written, as a press elsewhere writes it.
    if !view.squad {
        view.write_typing();
        return;
    }
    // The head is as tall as its taller column: the table starts under it.
    ui.advance_cursor_after_rect(egui::Rect::from_min_max(
        top,
        egui::pos2(
            ui.max_rect().max.x,
            selector_bottom.max(title_ui.min_rect().max.y),
        ),
    ));
    // The Show row (the draft's `squadFilters`): under the title's
    // separator, `TABLE_MARGIN` over the table, its right end at the
    // title's right edge and its room from the table's left edge.
    let row_area = egui::Rect::from_min_max(
        egui::pos2(span.min.x, ui.cursor().min.y + TABLE_MARGIN),
        egui::pos2(right, ui.max_rect().max.y),
    );
    let mut row_ui = ui.new_child(egui::UiBuilder::new().max_rect(row_area));
    let row_rect = filters::show(&mut row_ui, view);
    ui.advance_cursor_after_rect(egui::Rect::from_min_max(
        egui::pos2(span.min.x, row_rect.min.y),
        egui::pos2(right, row_rect.max.y),
    ));
    let Some(session) = view.session.as_ref() else {
        return;
    };
    let shown = columns::Shown {
        rules: view.rules.as_ref(),
        groups: view.squad_groups.as_slice(),
        cards: view.squad_cards,
    };
    // Live AATF's held check, read once: the table's marks stand only
    // while the held result is this team's, worded under the active
    // ruleset and the open save's stat names.
    let held = view.rules.as_ref().and_then(|active| {
        live_marks::held_violations(
            view.live_aatf,
            view.live_suggestions,
            &view.live.check,
            &active.key,
        )
        .filter(|(held_team, _)| *held_team == team_id)
        .map(|(_, violations)| (violations, active))
    });
    let marks = held
        .as_ref()
        .map(|(violations, active)| live_marks::MarksSource {
            violations: violations.as_ref(),
            team_id,
            wording: Wording {
                ruleset: active.rules.ruleset(),
                version: session.version(),
            },
        });
    let table = egui::Rect::from_min_max(
        egui::pos2(span.min.x, ui.cursor().min.y + TABLE_MARGIN),
        egui::pos2(span.max.x + inset, ui.max_rect().max.y),
    );
    // The table takes the keyboard only while nothing of the view's own
    // holds it: no prompt, question or changes list.
    let keys_free =
        view.prompt.is_none() && view.edit_mode_question.is_none() && view.changes_list.is_none();
    // A selection made outside the table asks the player list to show its
    // row, and the list is not drawn while Squad shows: the table follows
    // it instead, even when the active cell is already on that row. A row
    // clicked in a floating window takes the member to the table to edit,
    // so the window gives the keys back.
    if view.reveal_selected.take().is_some() {
        view.squad_cell.follow = true;
        studio_core::widgets::release_window_keys(ui.ctx());
    }
    // The Pos cells' medal outlines read the same answer the pitch's
    // badges do, once per save revision, team and ruleset.
    let medals = tactics::held_medals(
        ui,
        session,
        &mut view.medals,
        &view.rules,
        team_id,
        session
            .file()
            .team(team_id)
            .map_or(0, |team| team.roster.len()),
        view.focused,
    );
    let mut selection = grid::SelectionState {
        cell: &mut view.squad_cell,
        selected: &mut view.selected,
        group: &mut view.group,
        sort: &mut view.squad_sort,
        typing: &mut view.squad_typing,
    };
    let edits = grid::show(
        ui,
        session,
        grid::TableDraw {
            shown: &shown,
            generation: view.generation,
            team_id,
            table,
            marks,
            medals,
            keys_free,
        },
        &mut selection,
    );
    for edit in &edits {
        write(view, edit);
    }
}

/// Has `apply` write each of `cells` into its row's roster place and player
/// (`None` where the save lacks the player), as one undo step. `apply`
/// answers `None` where a cell does not take the value; the return counts
/// the cells that took it, those that held it already among them.
fn write_cells(
    session: &mut Session,
    cells: &Cells,
    apply: impl Fn(&columns::Column, &mut RosterSlot, Option<&mut PlayerEntry>) -> Option<()>,
) -> usize {
    let file = session.file();
    let Some(mut team) = file.team(cells.team_id).cloned() else {
        return 0;
    };
    let mut taken = 0;
    let mut players = Vec::new();
    for run in cells.cells.chunk_by(|a, b| a.0 == b.0) {
        let slot = run[0].0;
        let place = &mut team.roster[usize::from(slot)];
        let mut player = file.player(place.player_id).cloned();
        for (_, column) in run {
            if apply(column, place, player.as_mut()).is_some() {
                taken += 1;
            }
        }
        players.extend(player);
    }
    session.edit_entries(players, vec![team]);
    taken
}

/// Writes the text typed over cells, or pasted into them, into each cell
/// that takes it, as one undo step. Returns how many cells took it.
fn write_typed(session: &mut Session, typing: &Typing) -> usize {
    let version = session.file().version();
    write_cells(session, &typing.cells, |column, place, player| {
        column.write_typed(version, &typing.text, place, player)
    })
}

/// Writes `edit` into the save, as one undo step.
pub(super) fn write(view: &mut SaveView, edit: &Edit) {
    let Some(session) = view.session.as_mut() else {
        return;
    };
    match edit {
        Edit::Typed(typing) => {
            write_typed(session, typing);
        }
        Edit::Cards { cells, on } => {
            write_cells(session, cells, |column, _, player| {
                column.write_card(*on, player)
            });
        }
        Edit::Captain { team_id, slot } => {
            let file = session.file();
            let Some(mut team) = file.team(*team_id).cloned() else {
                return;
            };
            team.tactics.set_pieces.captain = *slot;
            session.edit_entries(Vec::new(), vec![team]);
        }
    }
}

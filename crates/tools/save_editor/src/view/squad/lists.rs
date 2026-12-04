//! The Squad table's pick lists (the draft's `squadPick`): Pos's codes
//! and the version's playing styles, opened on Enter or a double-click
//! and written as a typing of the picked row's text.

use pes_savefile::interchange::team_toml::labels::POSITIONS;
use pes_savefile::model::PlayerEntry;
use pes_version::PesVersion;
use studio_core::widgets::combo_item;
use team_widgets::cards::playing_styles;

use super::block::selected_block;
use super::grid::{SelectionState, TableModel};

/// The list a pick column opens.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PickKind {
    /// The frozen Pos column's codes.
    Position,
    /// A playing-style column's version styles.
    PlayingStyle,
}

/// A pick list open at the active cell.
pub(super) struct Pick {
    /// The list it shows.
    pub(super) kind: PickKind,
    /// The active cell's column, as the selection counts it.
    pub(super) column: usize,
    /// The active cell's roster slot, for the row it hangs from.
    pub(super) slot: u8,
    /// The roster slots the pick writes, the selected cells' of the column.
    pub(super) slots: Vec<u8>,
    /// The row the keyboard sits on; `None` until the first draw places it.
    pub(super) highlight: Option<usize>,
    /// Whether `Popup::open_id` ran for it.
    pub(super) opened: bool,
    /// Whether the highlighted row is to take the keyboard this draw.
    pub(super) focus_pending: bool,
}

/// What `column`'s list is, when it has one.
pub(super) fn kind(table: &TableModel, column: usize) -> Option<PickKind> {
    if column == 0 {
        return Some(PickKind::Position);
    }
    table
        .placed
        .get(column - 1)
        .is_some_and(|placed| placed.is_playing_style())
        .then_some(PickKind::PlayingStyle)
}

/// The list's `(stored value, label)` rows.
pub(super) fn choices(kind: PickKind, version: PesVersion) -> Vec<(u8, String)> {
    match kind {
        PickKind::Position => POSITIONS
            .iter()
            .enumerate()
            .map(|(at, code)| (at as u8, (*code).to_owned()))
            .collect(),
        PickKind::PlayingStyle => playing_styles(version),
    }
}

/// The row `player`'s own value marks, when the list holds it.
pub(super) fn marked(
    kind: PickKind,
    player: &PlayerEntry,
    choices: &[(u8, String)],
) -> Option<usize> {
    let stored = match kind {
        PickKind::Position => player.positions.registered,
        PickKind::PlayingStyle => player.positions.playing_style,
    };
    choices.iter().position(|(value, _)| *value == stored)
}

/// Opens the list at the active cell when `column` has one and its
/// player is in the save; the pick goes to the selected cells of that
/// column alone. Returns whether a list opened.
pub(super) fn open(
    selection: &mut SelectionState,
    table: &TableModel,
    picked: Option<&[usize]>,
    column: usize,
) -> bool {
    let Some(kind) = kind(table, column) else {
        return false;
    };
    let Some(row) = table
        .rows
        .iter()
        .position(|row| row.slot == selection.cell.slot)
    else {
        return false;
    };
    if table.rows[row].player.is_none() {
        return false;
    }
    let block = selected_block(table.rows, picked, selection.cell, row);
    selection.cell.pick = Some(Pick {
        kind,
        column,
        slot: selection.cell.slot,
        slots: block.0.iter().map(|&row| table.rows[row].slot).collect(),
        highlight: None,
        opened: false,
        focus_pending: true,
    });
    true
}

/// What one draw of the list did.
pub(super) enum Show {
    /// The list is up, nothing picked.
    Open,
    /// `choices`' row was picked.
    Picked(usize),
    /// The list closed, by Escape, a click elsewhere or its cell gone.
    Closed,
}

/// Draws `pick`'s list at `anchor`, at least the cell's width and no
/// taller than a combo's, scrolled; its marked row, or the first when
/// none is, holds the keyboard. A pick or a close ends it.
pub(super) fn show(
    ui: &mut egui::Ui,
    pick: &mut Pick,
    choices: &[(u8, String)],
    marked: Option<usize>,
    anchor: egui::Rect,
) -> Show {
    let popup_id = ui.scope_id().with("squad pick");
    if choices.is_empty() {
        egui::Popup::close_id(ui.ctx(), popup_id);
        return Show::Closed;
    }
    if !pick.opened {
        egui::Popup::open_id(ui.ctx(), popup_id);
        pick.opened = true;
        pick.focus_pending = true;
    }
    if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        return Show::Closed;
    }
    let highlight = pick
        .highlight
        .unwrap_or(marked.unwrap_or(0))
        .min(choices.len() - 1);
    pick.highlight = Some(highlight);
    if !ui.input(|input| input.modifiers.alt) {
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
            pick.highlight = Some((highlight + 1) % choices.len());
            pick.focus_pending = true;
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        } else if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
        {
            pick.highlight = Some((highlight + choices.len() - 1) % choices.len());
            pick.focus_pending = true;
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        } else if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            egui::Popup::close_id(ui.ctx(), popup_id);
            return Show::Picked(highlight);
        } else if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            egui::Popup::close_id(ui.ctx(), popup_id);
            return Show::Closed;
        }
    }
    let mut current = marked.map(|at| choices[at].0);
    let mut ids = Vec::with_capacity(choices.len());
    let mut clicked = None;
    let shown = egui::Popup::new(popup_id, ui.ctx().clone(), anchor, ui.layer_id())
        .open_memory(None)
        .width(anchor.width())
        .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            ui.set_min_width(ui.available_width());
            egui::ScrollArea::vertical()
                .max_height(ui.spacing().combo_height)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    for (at, (stored, label)) in choices.iter().enumerate() {
                        let response = combo_item(ui, &mut current, Some(*stored), label.clone());
                        ids.push(response.id);
                        if response.clicked() {
                            clicked = Some(at);
                        }
                    }
                });
        });
    if let Some(at) = clicked {
        egui::Popup::close_id(ui.ctx(), popup_id);
        return Show::Picked(at);
    }
    if shown.is_none() || !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        return Show::Closed;
    }
    if let Some(id) = ids.get(highlight)
        && (pick.focus_pending || ui.memory(|memory| memory.focused()).is_none())
    {
        ui.memory_mut(|memory| memory.request_focus(*id));
        pick.focus_pending = false;
    }
    Show::Open
}

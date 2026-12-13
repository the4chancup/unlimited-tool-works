//! The prompt a tool's view draws while it holds the window's close for a run in
//! flight (`StudioTool::hold_close`): cancel the run and close once it has ended,
//! or keep both as they were. Each tool names its run in the title and the second
//! button ("A compile is running", Keep compiling).

use crate::widgets::{modal, modal_buttons};

/// The prompt's two answers.
pub enum CloseChoice {
    /// "Cancel and close": the run is cancelled, the window closes once it has
    /// ended.
    CancelAndClose,
    /// The second button: the prompt closes; the run and the window stay as they
    /// were.
    Keep,
}

/// Draws the prompt titled `title`, its buttons Cancel and close and `keep`, for
/// this frame: the answer a click made, `None` while it stays open. A dismissal
/// (Escape, a click outside) answers `Keep`, as the second button does: the window
/// stays.
pub fn close_prompt(ui: &mut egui::Ui, title: &str, keep: &str) -> Option<CloseChoice> {
    let mut choice = None;
    let response = modal(ui.ctx(), egui::Id::unique("close_prompt"), title, |ui| {
        // `modal_buttons` lays its buttons out from the right, so the first is
        // the rightmost: `keep` ends the row, as the drafts' do.
        let (keep, cancel) = modal_buttons(ui, |ui| {
            (
                ui.button(keep).clicked(),
                ui.button("Cancel and close").clicked(),
            )
        });
        if cancel {
            choice = Some(CloseChoice::CancelAndClose);
        } else if keep {
            choice = Some(CloseChoice::Keep);
        }
    });
    if response.should_close() {
        choice = Some(CloseChoice::Keep);
    }
    choice
}

//! The prompt the window's close raises while a compile runs: cancel the compile and
//! close once the run has ended, or keep both as they were. It is drawn while the
//! grid's detail holds `close_prompt`; the DpFileList upgrade, which has no Cancel,
//! raises none — its close waits for the run's end and asks nothing.

use studio_core::widgets::{modal, modal_buttons};

/// The prompt's two answers.
pub(crate) enum CloseChoice {
    /// "Cancel and close": the compile is cancelled, the window closes once the run
    /// has ended.
    CancelAndClose,
    /// "Keep compiling": the prompt closes; the run and the window stay as they were.
    KeepCompiling,
}

/// Draws the prompt for this frame: the answer a click made, `None` while it stays
/// open. A dismissal (Escape, a click outside) answers Keep compiling, as the
/// prompt's own second button does: the window stays.
pub(crate) fn show(ui: &mut egui::Ui) -> Option<CloseChoice> {
    let mut choice = None;
    let response = modal(
        ui.ctx(),
        egui::Id::unique("close_prompt"),
        "A compile is running",
        |ui| {
            ui.label("Cancelling writes nothing and replaces no CPK.");
            // `modal_buttons` lays its buttons out from the right, so the first is
            // the rightmost: Keep compiling ends the row, as the draft's does.
            let (keep, cancel) = modal_buttons(ui, |ui| {
                (
                    ui.button("Keep compiling").clicked(),
                    ui.button("Cancel and close").clicked(),
                )
            });
            if cancel {
                choice = Some(CloseChoice::CancelAndClose);
            } else if keep {
                choice = Some(CloseChoice::KeepCompiling);
            }
        },
    );
    if response.should_close() {
        choice = Some(CloseChoice::KeepCompiling);
    }
    choice
}

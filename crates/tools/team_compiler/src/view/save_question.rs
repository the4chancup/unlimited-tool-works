//! The dialog that asks whether a compile updates the save while its own game runs (the draft's
//! `askEditMode`).

use pes_version::PesVersion;
use studio_core::widgets::{modal, modal_buttons, modal_sentence_gap};

/// Shows the question about `version`'s save. The answer once one is given: `true` for Update
/// save, `false` for Skip, Esc or a click outside.
pub(super) fn show(ui: &egui::Ui, version: PesVersion) -> Option<bool> {
    let id = egui::Id::unique("compiler_save_question");
    let response = modal(ui.ctx(), id, format!("Update {version}'s save?"), |ui| {
        ui.label("This puts the compiled teams' aesthetics settings into the save.");
        modal_sentence_gap(ui);
        ui.label(
            "If the game's Edit mode is open, leave it first: the game reads the save when \
             Edit mode opens.",
        );
        modal_sentence_gap(ui);
        ui.label(
            "If you changed players there and left it after this compile started, click Skip, \
             then compile again in this window: this update may write over those changes.",
        );
        // Laid out from the right, so Update save ends the row.
        modal_buttons(ui, |ui| {
            (
                ui.button("Update save").clicked(),
                ui.button("Skip").clicked(),
            )
        })
    });
    let (update, skip) = response.inner;
    (update || skip || response.should_close()).then_some(update)
}

//! The dialog Upgrade opens while Upgrade without the save is ticked (the draft's `askRun`):
//! what the players lose, how to keep it, and the box to tick before the upgrade can start.

use studio_core::widgets::{
    add_enabled, checkbox, modal, modal_buttons, modal_frame, modal_sentence_gap,
};

use super::LOOSE;

/// The dialog's greatest width, its frame included.
const MAX_WIDTH: f32 = 640.0;

/// The dialog while it is open.
#[derive(Default)]
pub(crate) struct LooseQuestion {
    /// Whether its box is ticked.
    understood: bool,
}

impl LooseQuestion {
    /// Shows the dialog. The answer once one is given: `true` for Upgrade, `false` for Cancel,
    /// Esc or a click outside.
    ///
    /// Its Upgrade is greyed until the box is ticked. It is greyed too while the toolbar's would
    /// be, with the same reason, `off`, as its tooltip: the exports can change behind the dialog.
    pub(super) fn show(&mut self, ui: &egui::Ui, off: Option<&'static str>) -> Option<bool> {
        let id = egui::Id::unique("export_upgrader_loose_question");
        let response = modal(ui.ctx(), id, LOOSE, |ui| {
            ui.set_max_width(MAX_WIDTH - modal_frame(ui.style()).total_margin().sum().x);
            ui.label(
                "The save is where the players' looks live: skin color, build, strip style, the \
                 in-game faces. The old exports hold none of it.",
            );
            modal_sentence_gap(ui);
            ui.label(
                "Without the save none is carried, and a compile of the result gives those \
                 players the default look. To keep them, cancel, untick Upgrade without the \
                 save, and pick the save the teams were made in.",
            );
            modal_sentence_gap(ui);
            let box_text = "I understand the players' looks will be lost";
            checkbox(ui, &mut self.understood, box_text);
            // Laid out from the right, so Cancel ends the row.
            modal_buttons(ui, |ui| {
                let cancel = ui.button("Cancel").clicked();
                let on = self.understood && off.is_none();
                let upgrade = add_enabled(ui, on, egui::Button::new("Upgrade"));
                let upgrade = match off {
                    Some(tip) => upgrade.on_disabled_hover_text(tip),
                    None => upgrade,
                };
                (upgrade.clicked(), cancel)
            })
        });
        let (upgrade, cancel) = response.inner;
        (upgrade || cancel || response.should_close()).then_some(upgrade)
    }
}

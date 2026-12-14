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

#[cfg(test)]
mod tests {
    use egui::accesskit;

    use super::*;

    /// The test context: AccessKit on, the app's fonts and style.
    fn window() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        ctx
    }

    /// One frame of the prompt with `events` as its input: the choice it
    /// returned and the frame's AccessKit nodes.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> (Option<CloseChoice>, Vec<accesskit::Node>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut choice = None;
        let mut output = ctx.run_ui(input, |ui| {
            choice = close_prompt(ui, "An upgrade is running", "Keep upgrading");
        });
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        // Nothing renders here, so the frame's texture deltas are dropped on purpose.
        output.drop_without_applying_deltas();
        let nodes = update.nodes.into_iter().map(|(_, node)| node).collect();
        (choice, nodes)
    }

    /// The bounds of the widget labeled `label`.
    fn button_bounds(nodes: &[accesskit::Node], label: &str) -> accesskit::Rect {
        nodes
            .iter()
            .find(|node| node.label() == Some(label))
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("no widget labeled {label:?}"))
    }

    /// The centre of `bounds`, where a click lands.
    fn centre(bounds: accesskit::Rect) -> egui::Pos2 {
        egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }

    /// The pointer moved to `pos` and the primary button went down (or came
    /// up) there.
    fn pointer_at(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    /// `label`'s button clicked: two settling frames to place the modal, the
    /// press and release frames; the choice the release frame returned.
    fn click(ctx: &egui::Context, label: &str) -> Option<CloseChoice> {
        let _ = frame(ctx, Vec::new());
        let (_, nodes) = frame(ctx, Vec::new());
        let at = centre(button_bounds(&nodes, label));
        let _ = frame(ctx, pointer_at(at, true));
        let (choice, _) = frame(ctx, pointer_at(at, false));
        choice
    }

    #[test]
    fn the_second_button_answers_keep() {
        let ctx = window();
        assert!(
            matches!(click(&ctx, "Keep upgrading"), Some(CloseChoice::Keep)),
            "the second button answers Keep"
        );
    }

    #[test]
    fn the_cancel_button_answers_cancel_and_close() {
        let ctx = window();
        assert!(
            matches!(
                click(&ctx, "Cancel and close"),
                Some(CloseChoice::CancelAndClose)
            ),
            "Cancel and close answers CancelAndClose"
        );
    }

    #[test]
    fn escape_answers_keep() {
        let ctx = window();
        let _ = frame(&ctx, Vec::new());
        let escape = |pressed| egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (pressed_choice, _) = frame(&ctx, vec![escape(true)]);
        let (released_choice, _) = frame(&ctx, vec![escape(false)]);
        let choice = pressed_choice.or(released_choice);
        assert!(
            matches!(choice, Some(CloseChoice::Keep)),
            "Escape answers Keep"
        );
    }
}

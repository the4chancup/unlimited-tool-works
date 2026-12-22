//! The window's close while a tool's run is in flight (`StudioTool::hold_close`).
//! A prompt asks whether to cancel the run and close once it has ended, or to keep
//! the run and the window as they were. A run that cannot be kept gets no prompt:
//! the window closes once that run has ended. Each tool names its run in the
//! prompt's title and second button ("A compile is running", Keep compiling).

use crate::ToolContext;
use crate::widgets::{modal, modal_buttons};

/// A close of the window asked while a tool's run is in flight, from the ask to
/// the run's end.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum RunClose {
    /// No close is waiting.
    #[default]
    Unasked,
    /// The prompt is open.
    Asking,
    /// The window closes once the run has ended.
    WhenRunEnds,
}

impl RunClose {
    /// A close asked during a run (`StudioTool::hold_close`). The prompt opens when
    /// the member can still keep the run (`can_keep`). Otherwise (the run was
    /// cancelled, or has no Cancel) the window closes once the run has ended.
    pub fn hold(&mut self, can_keep: bool) {
        *self = if can_keep {
            RunClose::Asking
        } else {
            RunClose::WhenRunEnds
        };
    }

    /// Draws the prompt while it is open, titled `title`, its buttons Cancel and
    /// close and `keep`. Returns whether Cancel and close was clicked, for the caller
    /// to cancel the run. The `keep` button, Escape and a click outside close the
    /// prompt: the run and the window stay.
    pub fn show(&mut self, ui: &mut egui::Ui, title: &str, keep: &str) -> bool {
        if *self != RunClose::Asking {
            return false;
        }
        let response = modal(ui.ctx(), egui::Id::unique("close_prompt"), title, |ui| {
            // `modal_buttons` lays its buttons out from the right, so the first is
            // the rightmost: `keep` ends the row, as the drafts' do.
            modal_buttons(ui, |ui| {
                (
                    ui.button(keep).clicked(),
                    ui.button("Cancel and close").clicked(),
                )
            })
        });
        let (keep, cancel) = response.inner;
        if response.should_close() || keep {
            *self = RunClose::Unasked;
        } else if cancel {
            *self = RunClose::WhenRunEnds;
        }
        *self == RunClose::WhenRunEnds
    }

    /// The run ended: a close waiting for that is asked of the shell. An unanswered
    /// prompt closes, and the window stays.
    pub fn run_ended(&mut self, ctx: &ToolContext) {
        if std::mem::take(self) == RunClose::WhenRunEnds {
            ctx.request_close();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use crossbeam_channel::{Receiver, unbounded};
    use egui::accesskit;

    use super::*;
    use crate::widgets::modal_frame;
    use crate::widgets::test_support::{accessible_context, centre_of, click_at};
    use crate::{AppPaths, Settings, ShellRequest};

    /// One frame with `events` as its input: what `show` returned and the frame's
    /// AccessKit nodes.
    fn frame(
        ctx: &egui::Context,
        close: &mut RunClose,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<accesskit::Node>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut cancelled = false;
        let mut output = ctx.run_ui(input, |ui| {
            cancelled = close.show(ui, "An upgrade is running", "Keep upgrading");
        });
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        // Nothing renders here, so the frame's texture deltas are dropped on purpose.
        output.drop_without_applying_deltas();
        let nodes = update.nodes.into_iter().map(|(_, node)| node).collect();
        (cancelled, nodes)
    }

    /// The nodes of the second empty frame: a fresh modal's first is a sizing pass.
    fn settled(ctx: &egui::Context, close: &mut RunClose) -> Vec<accesskit::Node> {
        let _ = frame(ctx, close, Vec::new());
        frame(ctx, close, Vec::new()).1
    }

    /// The bounds of the widget labeled `label`.
    fn button_bounds(nodes: &[accesskit::Node], label: &str) -> accesskit::Rect {
        nodes
            .iter()
            .find(|node| node.label() == Some(label))
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("no widget labeled {label:?}"))
    }

    /// A press and a release at `at`, a frame each: what `show` returned on the
    /// release.
    fn click(ctx: &egui::Context, close: &mut RunClose, at: egui::Pos2) -> bool {
        let [press, release] = click_at(at);
        let _ = frame(ctx, close, press);
        frame(ctx, close, release).0
    }

    /// `label`'s button clicked on the open prompt: what `show` returned, and the
    /// state it left.
    fn answer(label: &str) -> (bool, RunClose) {
        let ctx = accessible_context();
        let mut close = RunClose::Asking;
        let nodes = settled(&ctx, &mut close);
        let at = centre_of(button_bounds(&nodes, label));
        (click(&ctx, &mut close, at), close)
    }

    /// A context and the shell requests it sends.
    fn tool_context() -> (ToolContext, Receiver<ShellRequest>) {
        let (events_tx, _events_rx) = unbounded();
        let (requests_tx, requests_rx) = unbounded();
        let paths = AppPaths {
            exe_dir: PathBuf::from("exe"),
            data_dir: None,
        };
        let settings = Arc::new(Mutex::new(Settings::default()));
        let ctx = ToolContext::new(settings, paths, events_tx, requests_tx);
        (ctx, requests_rx)
    }

    #[test]
    fn the_keep_button_is_the_rightmost() {
        let ctx = accessible_context();
        let nodes = settled(&ctx, &mut RunClose::Asking);
        let cancel = button_bounds(&nodes, "Cancel and close");
        let keep = button_bounds(&nodes, "Keep upgrading");
        assert!(cancel.x1 < keep.x0, "{cancel:?}, {keep:?}");
    }

    #[test]
    fn the_second_button_keeps_the_run() {
        assert_eq!(answer("Keep upgrading"), (false, RunClose::Unasked));
    }

    #[test]
    fn the_cancel_button_cancels_and_closes_at_the_run_s_end() {
        assert_eq!(answer("Cancel and close"), (true, RunClose::WhenRunEnds));
    }

    #[test]
    fn escape_keeps_the_run() {
        let ctx = accessible_context();
        let mut close = RunClose::Asking;
        let _ = settled(&ctx, &mut close);
        for pressed in [true, false] {
            let escape = egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            };
            let (cancelled, _) = frame(&ctx, &mut close, vec![escape]);
            assert!(!cancelled, "Escape cancels nothing");
        }
        assert_eq!(close, RunClose::Unasked);
    }

    #[test]
    fn a_click_outside_the_dialog_keeps_the_run() {
        let ctx = accessible_context();
        let mut close = RunClose::Asking;
        let nodes = settled(&ctx, &mut close);
        // The dialog's node has no bounds: its right edge is the rightmost button's
        // and the frame's margin.
        let keep = button_bounds(&nodes, "Keep upgrading");
        let margin = modal_frame(&ctx.global_style()).total_margin().right;
        let beside = |x| egui::pos2(keep.x1 as f32 + margin + x, centre_of(keep).y);

        let cancelled = click(&ctx, &mut close, beside(-2.0));
        assert_eq!(
            (cancelled, close),
            (false, RunClose::Asking),
            "premise: a click inside the edge answers nothing"
        );
        let cancelled = click(&ctx, &mut close, beside(2.0));
        assert_eq!((cancelled, close), (false, RunClose::Unasked));
    }

    #[test]
    fn a_close_asks_at_most_one_prompt_and_one_close_of_the_shell() {
        // (the case, whether the run can be kept, whether Cancel and close is
        // clicked, whether the window closes at the run's end)
        let prompted = |nodes: &[accesskit::Node]| {
            nodes
                .iter()
                .any(|node| node.label() == Some("Cancel and close"))
        };
        for (case, can_keep, cancel, closes) in [
            ("a run kept until its end", true, false, false),
            ("a run cancelled from the prompt", true, true, true),
            ("a run that cannot be kept", false, false, true),
        ] {
            let ctx = accessible_context();
            let (tool_ctx, requests) = tool_context();
            let mut close = RunClose::default();
            close.hold(can_keep);
            let nodes = settled(&ctx, &mut close);
            assert_eq!(prompted(&nodes), can_keep, "{case}: the prompt");
            if cancel {
                let at = centre_of(button_bounds(&nodes, "Cancel and close"));
                assert!(click(&ctx, &mut close, at), "{case}: the click");
            }
            assert_eq!(requests.try_iter().count(), 0, "{case}: before the end");

            close.run_ended(&tool_ctx);
            let asked: Vec<ShellRequest> = requests.try_iter().collect();
            let expected: &[ShellRequest] = if closes { &[ShellRequest::Close] } else { &[] };
            assert_eq!(asked, expected, "{case}: the run's end");
            assert_eq!(close, RunClose::Unasked, "{case}: nothing is left");

            let nodes = settled(&ctx, &mut close);
            assert!(!prompted(&nodes), "{case}: no prompt under the next run");
            close.run_ended(&tool_ctx);
            let asked = requests.try_iter().count();
            assert_eq!(asked, 0, "{case}: no close at the next run's end");
        }
    }
}

//! The suite's floating window: egui's `Window`, its title bar drawn in the
//! player list's colour while the window is in front.

/// Shows `window` as `egui::Window::show` does, with the title bar of the
/// window in front filled with the player list's colour (`extreme_bg_color`)
/// in place of egui's grey. A window behind another keeps its bar in the
/// window's own fill, as egui draws it.
///
/// egui has no setting for the bar's colour. It fills the bar with the colour
/// it gives an open dropdown's button and a menu's button whose submenu is
/// open, and those two must keep the grey. So the colour is set in the global
/// style as the call starts, and the grey is put back twice:
/// - at the start of `add_contents`, in the global style and in the
///   contents' own `Ui` (the window copied its style while the colour was
///   set), so a popup or menu the contents open takes the grey;
/// - after `show` returns, because egui skips `add_contents` for a closed
///   window and the colour would stay set.
pub fn show_window<R>(
    ctx: &egui::Context,
    window: egui::Window<'_>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<egui::InnerResponse<Option<R>>> {
    let (grey, bar) = {
        let style = ctx.global_style();
        (
            style.visuals.widgets.open.weak_bg_fill,
            style.visuals.extreme_bg_color,
        )
    };
    set_open_fill(ctx, bar);
    #[expect(
        clippy::disallowed_methods,
        reason = "the suite's window is egui's with the title bar's colour set"
    )]
    let shown = window.show(ctx, |ui| {
        set_open_fill(ui.ctx(), grey);
        ui.visuals_mut().widgets.open.weak_bg_fill = grey;
        add_contents(ui)
    });
    set_open_fill(ctx, grey);
    shown
}

/// Sets the global style's `widgets.open.weak_bg_fill`, the colour egui
/// fills the title bar of the window in front with.
fn set_open_fill(ctx: &egui::Context, color: egui::Color32) {
    ctx.global_style_mut(|style| style.visuals.widgets.open.weak_bg_fill = color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::context;

    /// The result of one frame of the test window: the frame's shapes and
    /// the window's rect, `None` when egui showed no window.
    struct Frame {
        shapes: Vec<egui::epaint::Shape>,
        window: Option<egui::Rect>,
    }

    /// One 600 by 400 frame of a window titled "Test" drawing `contents`,
    /// with `events` as its input. A window with `open` is shown as `open`
    /// says, one without is always shown.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut open: Option<&mut bool>,
        contents: &mut impl FnMut(&mut egui::Ui),
    ) -> Frame {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 400.0),
            )),
            events,
            // A fifth of a second a frame: the window's fade-in is over by the
            // next frame, and a press and its release still make a click.
            time: Some(ctx.cumulative_frame_nr() as f64 * 0.2),
            ..Default::default()
        };
        let mut window = None;
        let mut output = ctx.run_ui(input, |ui| {
            let mut test_window = egui::Window::new("Test").collapsible(false);
            if let Some(open) = open.as_deref_mut() {
                test_window = test_window.open(open);
            }
            window = show_window(ui.ctx(), test_window, |ui| contents(ui))
                .map(|shown| shown.response.rect);
        });
        let shapes = std::mem::take(&mut output.shapes)
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        Frame { shapes, window }
    }

    /// A press and a release at `pos`, one frame each, drawing `contents`.
    fn click(
        ctx: &egui::Context,
        pos: egui::Pos2,
        contents: &mut impl FnMut(&mut egui::Ui),
    ) -> Frame {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            ctx,
            vec![egui::Event::PointerMoved(pos), button(true)],
            None,
            contents,
        );
        frame(ctx, vec![button(false)], None, contents)
    }

    /// The dark theme's colours the tests tell apart: the grey egui fills an
    /// open widget with, and the player list's colour.
    fn colours(ctx: &egui::Context) -> (egui::Color32, egui::Color32) {
        let visuals = ctx.global_style().visuals.clone();
        (visuals.widgets.open.weak_bg_fill, visuals.extreme_bg_color)
    }

    #[test]
    fn the_window_in_front_has_its_title_bar_in_the_player_lists_colour() {
        let ctx = context(egui::Theme::Dark);
        let (grey, bar) = colours(&ctx);
        assert_ne!(grey, bar, "premise: the two colours differ");
        // Tall enough that the bar is the window's top part alone.
        let mut contents = |ui: &mut egui::Ui| {
            ui.label("Contents");
            ui.add_space(100.0);
        };
        frame(&ctx, Vec::new(), None, &mut contents);
        let shown = frame(&ctx, Vec::new(), None, &mut contents);
        let window = shown.window.expect("the window is shown");
        let bars: Vec<_> = shown
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect)
                    if rect.rect.top() == window.top()
                        && rect.rect.width() == window.width()
                        && rect.rect.height() < window.height() / 2.0 =>
                {
                    Some(rect.fill)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            bars,
            [bar],
            "the title bar's fill, over the window {window:?}"
        );
    }

    #[test]
    fn a_dropdown_open_in_the_window_keeps_its_grey() {
        let ctx = context(egui::Theme::Dark);
        let (grey, _) = colours(&ctx);
        let button = std::cell::Cell::new((egui::Rect::NOTHING, egui::Id::NULL));
        let mut contents = |ui: &mut egui::Ui| {
            let combo = egui::ComboBox::from_id_salt("items")
                .selected_text("First")
                .show_ui(ui, |ui| {
                    ui.label("First");
                });
            button.set((combo.response.rect, combo.response.id));
        };
        // egui hit-tests a click against the widgets of the frame before,
        // and a window's first frame is only for sizing it.
        frame(&ctx, Vec::new(), None, &mut contents);
        frame(&ctx, Vec::new(), None, &mut contents);
        click(&ctx, button.get().0.center(), &mut contents);
        let shown = frame(&ctx, Vec::new(), None, &mut contents);
        let (button, id) = button.get();
        assert!(
            egui::ComboBox::is_open(&ctx, id),
            "premise: the click opened the dropdown"
        );
        let open_look = ctx.global_style().visuals.widgets.open;
        let reach = button.expand(open_look.expansion);
        let fills: Vec<_> = shown
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect)
                    if rect.rect.contains(button.center()) && reach.contains_rect(rect.rect) =>
                {
                    Some(rect.fill)
                }
                _ => None,
            })
            .collect();
        assert_eq!(fills, [grey], "the open dropdown's button, at {button:?}");
    }

    #[test]
    fn a_popup_the_window_opens_keeps_its_grey() {
        let ctx = context(egui::Theme::Dark);
        let (grey, _) = colours(&ctx);
        let mut seen = None;
        let mut contents = |ui: &mut egui::Ui| {
            egui::Area::new(egui::Id::unique("popup")).show(ui.ctx(), |ui| {
                seen = Some(ui.visuals().widgets.open.weak_bg_fill);
            });
        };
        frame(&ctx, Vec::new(), None, &mut contents);
        assert_eq!(seen, Some(grey), "the open fill the popup's `Ui` has");
    }

    #[test]
    fn the_global_style_is_put_back_after_every_frame() {
        // A window that was open fades out over frames, so each case has a
        // context of its own: the closed window is never shown.
        for open in [true, false] {
            let ctx = context(egui::Theme::Dark);
            let (grey, _) = colours(&ctx);
            let mut contents = |ui: &mut egui::Ui| {
                ui.label("Contents");
            };
            let mut open_flag = open;
            let shown = frame(&ctx, Vec::new(), Some(&mut open_flag), &mut contents);
            assert_eq!(
                shown.window.is_some(),
                open,
                "premise: the window is shown if open"
            );
            assert_eq!(colours(&ctx).0, grey, "after a frame with open = {open}");
        }
    }
}

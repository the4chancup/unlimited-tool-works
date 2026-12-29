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
/// - after `show` returns, because egui skips `add_contents` for a fully
///   closed window and the colour would stay set.
///
/// egui keeps a closed window's layer in front, so with Help closed over
/// another window, no window on screen would be in front until one is
/// clicked. So the windows each pass draws are recorded, and
/// `front_the_drawn` brings them to the front once the window in front is no
/// longer drawn. This is done as the pass ends, not in this call, because
/// only then is it known that it was not drawn, and egui asks for no pass
/// after a closing window's last one.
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
    if let Some(shown) = &shown {
        record_drawn(ctx, shown.response.layer_id);
    }
    shown
}

/// Whether a floating window has the keys, so that a view under it takes none
/// that no widget holds. A window takes them when it opens and when it is
/// pressed. A press outside the windows gives them back, and so does closing
/// the last one. A press on a menu, a list or a tooltip changes nothing,
/// since a window may have opened it. A press counts from the next pass on.
pub fn window_has_keys(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Drawn>(drawn_id()))
        .is_some_and(|drawn| drawn.has_keys)
}

/// Gives the keys a floating window has back to the view under it, for a
/// click in the window that sends the user there.
pub fn release_window_keys(ctx: &egui::Context) {
    set_window_keys(ctx, false);
}

/// Gives the floating windows the keys, for an action that opens a window
/// again while it is open: a link that shows another page of the help.
pub fn take_window_keys(ctx: &egui::Context) {
    set_window_keys(ctx, true);
}

fn set_window_keys(ctx: &egui::Context, has_keys: bool) {
    ctx.data_mut(|data| {
        // Before the first window there is nothing to set, and a record
        // made here would keep `record_drawn` from adding `front_the_drawn`.
        if let Some(mut drawn) = data.get_temp::<Drawn>(drawn_id()) {
            drawn.has_keys = has_keys;
            drawn.set = Some(has_keys);
            data.insert_temp(drawn_id(), drawn);
        }
    });
}

/// The windows `show_window` drew, and whether one has the keys. Kept in
/// egui's memory under `drawn_id()`.
#[derive(Clone, Default)]
struct Drawn {
    /// The layers drawn the pass before.
    last: Vec<egui::LayerId>,
    /// The layers drawn in the pass so far.
    this: Vec<egui::LayerId>,
    /// A window has the keys (`window_has_keys`).
    has_keys: bool,
    /// What `set_window_keys` was called with in this pass. A touchpad's tap
    /// can press and release in one pass, and the press alone would settle
    /// the keys the other way as that pass ends.
    set: Option<bool>,
}

fn drawn_id() -> egui::Id {
    egui::Id::unique("studio_core::widgets::window::Drawn")
}

/// Adds `layer` to this pass's windows. On the first window `ctx` ever
/// draws, `front_the_drawn` is also added to run at the end of this pass
/// and of every pass after it.
fn record_drawn(ctx: &egui::Context, layer: egui::LayerId) {
    let first = ctx.data_mut(|data| {
        let record = data.get_temp::<Drawn>(drawn_id());
        let first = record.is_none();
        let mut drawn = record.unwrap_or_default();
        drawn.this.push(layer);
        data.insert_temp(drawn_id(), drawn);
        first
    });
    if first {
        ctx.on_end_pass(
            "show_window",
            std::sync::Arc::new(|ui| front_the_drawn(ui.ctx())),
        );
    }
}

/// Brings this pass's windows to the front, in their order among themselves,
/// when the window in front was drawn the pass before but not in this one.
/// The highest of them is in front from the next pass, which egui is asked
/// for at once. A pass that drew a window the pass before did not raises
/// nothing, because egui brings a window that appears to the front itself.
/// Whether a window has the keys (`window_has_keys`) is settled here too.
/// This pass's windows then become the next pass's `last`, so a pass that
/// drew no window leaves `last` empty with nothing to special-case.
fn front_the_drawn(ctx: &egui::Context) {
    let mut drawn = ctx
        .data(|data| data.get_temp::<Drawn>(drawn_id()))
        .unwrap_or_default();
    let appeared = drawn.this.iter().any(|layer| !drawn.last.contains(layer));
    let set = drawn.set.take();
    drawn.has_keys =
        !drawn.this.is_empty() && set.unwrap_or_else(|| appeared || keys_after_press(ctx, &drawn));
    if let Some(top) = ctx.top_layer_id()
        && !drawn.this.is_empty()
        && drawn.last.contains(&top)
        && !drawn.this.contains(&top)
        && !appeared
    {
        for layer in &drawn.this {
            ctx.move_to_top(*layer);
        }
        ctx.request_repaint();
    }
    drawn.last = std::mem::take(&mut drawn.this);
    ctx.data_mut(|data| data.insert_temp(drawn_id(), drawn));
}

/// Whether one of `drawn`'s windows has the keys after this pass's press:
/// as before when there was none, or one on a layer that is neither a window
/// nor the view under them.
fn keys_after_press(ctx: &egui::Context, drawn: &Drawn) -> bool {
    let pressed = ctx.input(|input| {
        let pointer = &input.pointer;
        pointer.any_pressed().then(|| pointer.interact_pos())
    });
    let Some(at) = pressed.flatten() else {
        return drawn.has_keys;
    };
    match ctx.layer_id_at(at) {
        Some(layer) if drawn.this.contains(&layer) => true,
        Some(layer) if layer.order != egui::Order::Background => drawn.has_keys,
        _ => false,
    }
}

/// Sets the global style's `widgets.open.weak_bg_fill`, the colour egui
/// fills the title bar of the window in front with.
fn set_open_fill(ctx: &egui::Context, color: egui::Color32) {
    ctx.global_style_mut(|style| style.visuals.widgets.open.weak_bg_fill = color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{click_at, context};

    /// The result of one frame: the frame's shapes, the rect of the window
    /// the frame reports (`None` when egui showed it not), and whether egui
    /// asked for the next frame at once.
    struct Frame {
        shapes: Vec<egui::epaint::Shape>,
        window: Option<egui::Rect>,
        repaint_now: bool,
    }

    /// One 600 by 400 frame with `events` as its input, `draw` showing the
    /// windows and returning the rect of the one the frame reports.
    fn run(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut draw: impl FnMut(&egui::Context) -> Option<egui::Rect>,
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
        let mut output = ctx.run_ui(input, |ui| window = draw(ui.ctx()));
        let shapes = std::mem::take(&mut output.shapes)
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        let repaint_now = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|viewport| viewport.repaint_delay.is_zero());
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        Frame {
            shapes,
            window,
            repaint_now,
        }
    }

    /// One frame of a window titled "Test" drawing `contents`, with `events`
    /// as its input. A window with `open` is shown as `open` says, one
    /// without is always shown.
    fn frame(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        mut open: Option<&mut bool>,
        contents: &mut impl FnMut(&mut egui::Ui),
    ) -> Frame {
        run(ctx, events, |ctx| {
            let mut test_window = egui::Window::new("Test").collapsible(false);
            if let Some(open) = open.as_deref_mut() {
                test_window = test_window.open(open);
            }
            show_window(ctx, test_window, |ui| contents(ui)).map(|shown| shown.response.rect)
        })
    }

    /// The fills of the rects drawn across `window`'s top edge and less than
    /// half its height: its title bar.
    fn bar_fills(shapes: &[egui::epaint::Shape], window: egui::Rect) -> Vec<egui::Color32> {
        shapes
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
            .collect()
    }

    /// The dark theme's colours the tests tell apart: the grey egui fills an
    /// open widget with, and the player list's colour.
    fn colours(ctx: &egui::Context) -> (egui::Color32, egui::Color32) {
        let visuals = ctx.global_style().visuals.clone();
        (visuals.widgets.open.weak_bg_fill, visuals.extreme_bg_color)
    }

    /// Tall enough that the bar is the window's top part alone.
    fn tall_contents(ui: &mut egui::Ui) {
        ui.label("Contents");
        ui.add_space(100.0);
    }

    /// One frame drawing each `(title, y)` of `windows` in the order given.
    /// Returns the frame, and each window's rect and layer in the same order.
    fn windows_frame(
        ctx: &egui::Context,
        windows: &[(&str, f32)],
    ) -> (Frame, Vec<(egui::Rect, egui::LayerId)>) {
        let mut shown = Vec::new();
        let frame = run(ctx, Vec::new(), |ctx| {
            shown.clear();
            let mut last = None;
            for &(title, y) in windows {
                let window = egui::Window::new(title)
                    .collapsible(false)
                    .fixed_pos([20.0, y]);
                if let Some(response) = show_window(ctx, window, tall_contents) {
                    shown.push((response.response.rect, response.response.layer_id));
                    last = Some(response.response.rect);
                }
            }
            last
        });
        (frame, shown)
    }

    /// `draw`'s frames until egui stops asking for one, as when no input
    /// comes to bring another: the last of them.
    fn settled(mut draw: impl FnMut() -> Frame) -> Frame {
        let mut frame = draw();
        for _ in 0..10 {
            if !frame.repaint_now {
                break;
            }
            frame = draw();
        }
        assert!(!frame.repaint_now, "egui stops asking for frames");
        frame
    }

    /// `windows_frame`, `settled`.
    fn settled_windows(
        ctx: &egui::Context,
        windows: &[(&str, f32)],
    ) -> (Frame, Vec<(egui::Rect, egui::LayerId)>) {
        let mut shown = Vec::new();
        let frame = settled(|| {
            let (frame, windows) = windows_frame(ctx, windows);
            shown = windows;
            frame
        });
        (frame, shown)
    }

    #[test]
    fn the_window_in_front_has_its_title_bar_in_the_player_lists_colour() {
        let ctx = context(egui::Theme::Dark);
        let (grey, bar) = colours(&ctx);
        assert_ne!(grey, bar, "premise: the two colours differ");
        frame(&ctx, Vec::new(), None, &mut tall_contents);
        let shown = frame(&ctx, Vec::new(), None, &mut tall_contents);
        let window = shown.window.expect("the window is shown");
        assert_eq!(
            bar_fills(&shown.shapes, window),
            [bar],
            "the title bar's fill, over the window {window:?}"
        );
    }

    #[test]
    fn the_window_left_when_the_one_in_front_closes_comes_to_the_front() {
        let ctx = context(egui::Theme::Dark);
        let (_, bar) = colours(&ctx);
        let behind = ctx.global_style().visuals.window_fill;
        assert_ne!(behind, bar, "premise: the two colours differ");
        // "Back" and, while `front_open`, "Front" below it, shown after it
        // so in front of it; the frame reports Back. A caller stops calling
        // `show_window` the frame after the close, as every one does, so
        // Front's call stops.
        let two_windows = |front_open: bool| {
            run(&ctx, Vec::new(), |ctx| {
                let back = egui::Window::new("Back")
                    .collapsible(false)
                    .fixed_pos([20.0, 20.0]);
                let back = show_window(ctx, back, tall_contents).map(|shown| shown.response.rect);
                if front_open {
                    let mut open = true;
                    let front = egui::Window::new("Front")
                        .collapsible(false)
                        .fixed_pos([20.0, 200.0])
                        .open(&mut open);
                    show_window(ctx, front, tall_contents);
                }
                back
            })
        };
        two_windows(true);
        let shown = two_windows(true);
        let window = shown.window.expect("Back is shown");
        assert_eq!(
            bar_fills(&shown.shapes, window),
            [behind],
            "premise: Front is in front, over Back at {window:?}"
        );
        // Front closes, and only the frames egui asks for follow.
        let shown = settled(|| two_windows(false));
        let window = shown.window.expect("Back is shown");
        assert_eq!(
            bar_fills(&shown.shapes, window),
            [bar],
            "Back's title bar once Front is closed, at {window:?}"
        );
    }

    #[test]
    fn two_windows_left_when_the_one_in_front_closes_keep_their_order() {
        // "A" and "B", one brought in front of the other, then "C" opened in
        // front and closed.
        let ab = &[("A", 20.0), ("B", 140.0)];
        let abc = &[("A", 20.0), ("B", 140.0), ("C", 260.0)];
        for (front, back) in [(0, 1), (1, 0)] {
            let ctx = context(egui::Theme::Dark);
            let (_, bar) = colours(&ctx);
            let behind = ctx.global_style().visuals.window_fill;
            // Two frames so both windows stand in egui's order.
            windows_frame(&ctx, ab);
            windows_frame(&ctx, ab);
            let (_, shown) = windows_frame(&ctx, ab);
            ctx.move_to_top(shown[front].1);
            // Two more so the raise shows in the drawn bars.
            windows_frame(&ctx, ab);
            let (frame, shown) = windows_frame(&ctx, ab);
            assert_eq!(
                bar_fills(&frame.shapes, shown[front].0),
                [bar],
                "premise: {} is in front of {}",
                ab[front].0,
                ab[back].0
            );
            windows_frame(&ctx, abc);
            let (frame, shown) = windows_frame(&ctx, abc);
            assert_eq!(
                bar_fills(&frame.shapes, shown[2].0),
                [bar],
                "premise: C is in front"
            );
            // C closes, and only the frames egui asks for follow.
            let (frame, shown) = settled_windows(&ctx, ab);
            for (window, fill) in [(front, bar), (back, behind)] {
                assert_eq!(
                    bar_fills(&frame.shapes, shown[window].0),
                    [fill],
                    "{}'s title bar once C is closed, {} in front before, at {:?}",
                    ab[window].0,
                    ab[front].0,
                    shown[window].0
                );
            }
        }
    }

    #[test]
    fn a_window_appearing_as_the_one_in_front_closes_stays_in_front() {
        let ctx = context(egui::Theme::Dark);
        let (_, bar) = colours(&ctx);
        let behind = ctx.global_style().visuals.window_fill;
        assert_ne!(behind, bar, "premise: the two colours differ");
        // "A" and "B" drawn, B after A so in front; then "C" drawn after B
        // with "A" not drawn, as the patch panel replaces the Comparator;
        // then "C" not drawn and "A" drawn again with "B".
        let ab = &[("A", 20.0), ("B", 140.0)];
        let bc = &[("B", 140.0), ("C", 260.0)];
        windows_frame(&ctx, ab);
        windows_frame(&ctx, ab);
        windows_frame(&ctx, bc);
        let shot = windows_frame(&ctx, bc);
        assert_eq!(
            bar_fills(&shot.0.shapes, shot.1[1].0),
            [bar],
            "premise: C is in front"
        );
        // Only the frames egui asks for follow.
        let shot = settled_windows(&ctx, ab);
        assert_eq!(
            bar_fills(&shot.0.shapes, shot.1[0].0),
            [bar],
            "A's title bar once drawn again, at {:?}",
            shot.1[0].0
        );
        assert_eq!(
            bar_fills(&shot.0.shapes, shot.1[1].0),
            [behind],
            "B's title bar once A is drawn again, at {:?}",
            shot.1[1].0
        );
    }

    #[test]
    fn a_layer_in_front_that_is_no_window_stays_in_front() {
        let ctx = context(egui::Theme::Dark);
        // A window, and an area of the windows' `Order` opened after it, as
        // the export grid's pinned detail is.
        let area = egui::Id::unique("detail");
        for _ in 0..3 {
            frame(&ctx, Vec::new(), None, &mut |ui: &mut egui::Ui| {
                egui::Area::new(area)
                    .order(egui::Order::Middle)
                    .show(ui.ctx(), |ui| {
                        ui.label("Detail");
                    });
            });
        }
        assert_eq!(
            ctx.top_layer_id(),
            Some(egui::LayerId::new(egui::Order::Middle, area))
        );
    }

    #[test]
    fn a_window_opened_again_after_none_was_drawn_comes_to_the_front() {
        let ctx = context(egui::Theme::Dark);
        let (_, bar) = colours(&ctx);
        // "Back" shown, then "Help" alone in front of it, then neither, as
        // when Help is closed with no other window open, then Back again,
        // as when the Comparator is opened again. The frame reports Back.
        let show = |ctx: &egui::Context, title: &str, y: f32| {
            let window = egui::Window::new(title)
                .collapsible(false)
                .fixed_pos([20.0, y]);
            show_window(ctx, window, tall_contents).map(|shown| shown.response.rect)
        };
        for _ in 0..2 {
            run(&ctx, Vec::new(), |ctx| show(ctx, "Back", 20.0));
        }
        for _ in 0..2 {
            run(&ctx, Vec::new(), |ctx| {
                show(ctx, "Help", 200.0);
                None
            });
        }
        let help = ctx.top_layer_id().expect("premise: a layer in front");
        for _ in 0..2 {
            let empty = run(&ctx, Vec::new(), |_| None);
            assert!(!empty.repaint_now, "no window is left to raise");
        }
        assert_eq!(
            ctx.top_layer_id(),
            Some(help),
            "premise: closed Help's layer stays in front"
        );
        let shown = settled(|| run(&ctx, Vec::new(), |ctx| show(ctx, "Back", 20.0)));
        let window = shown.window.expect("Back is shown");
        assert_eq!(
            bar_fills(&shown.shapes, window),
            [bar],
            "Back's title bar once opened again, at {window:?}"
        );
    }

    /// The windows `keys_after` draws: a title, and the top of a window 20
    /// points from the left.
    type Titled = (&'static str, f32);
    const A: Titled = ("A", 20.0);
    const B: Titled = ("B", 200.0);
    /// A point in A, one in B, one in `keys_after`'s list, and one beside all
    /// three.
    const IN_A: egui::Pos2 = egui::pos2(40.0, 90.0);
    const IN_B: egui::Pos2 = egui::pos2(40.0, 270.0);
    const IN_LIST: egui::Pos2 = egui::pos2(320.0, 40.0);
    const BESIDE: egui::Pos2 = egui::pos2(500.0, 350.0);

    /// One frame of `windows` and, over them, a list as a menu opens one,
    /// `inside` run after the windows: whether a window has the keys once it
    /// ends.
    fn keys_after(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        windows: &[Titled],
        inside: impl Fn(&egui::Context),
    ) -> bool {
        run(ctx, events, |ctx| {
            for &(title, y) in windows {
                let window = egui::Window::new(title)
                    .collapsible(false)
                    .fixed_pos([20.0, y]);
                show_window(ctx, window, tall_contents);
            }
            egui::Area::new(egui::Id::unique("list"))
                .order(egui::Order::Foreground)
                .fixed_pos([300.0, 20.0])
                .show(ctx, |ui| ui.allocate_space(egui::vec2(60.0, 60.0)));
            inside(ctx);
            None
        });
        window_has_keys(ctx)
    }

    #[test]
    fn a_press_decides_whether_a_window_has_the_keys() {
        let ctx = context(egui::Theme::Dark);
        let press = |at| click_at(at)[0].clone();
        for (step, (what, events, windows, has_keys)) in [
            ("no window yet", Vec::new(), &[][..], false),
            ("A opens", Vec::new(), &[A], true),
            ("nothing is pressed", Vec::new(), &[A], true),
            ("a press beside A", press(BESIDE), &[A], false),
            ("nothing is pressed again", Vec::new(), &[A], false),
            (
                "a press on the list, A without",
                press(IN_LIST),
                &[A],
                false,
            ),
            ("a press on A", press(IN_A), &[A], true),
            ("a press on the list, A with", press(IN_LIST), &[A], true),
            ("a second press beside A", press(BESIDE), &[A], false),
            ("B opens over A", Vec::new(), &[A, B], true),
            ("a press beside both", press(BESIDE), &[A, B], false),
            ("a press on B", press(IN_B), &[A, B], true),
            ("B closes, A left", Vec::new(), &[A], true),
            ("the last one closes", Vec::new(), &[], false),
            ("A opens again", Vec::new(), &[A], true),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                keys_after(&ctx, events, windows, |_| {}),
                has_keys,
                "step {step}: {what}"
            );
        }
    }

    #[test]
    fn the_keys_given_back_stay_back_until_the_next_press() {
        let ctx = context(egui::Theme::Dark);
        // Before the first window there is nothing to give back, and the
        // window opened next still takes the keys.
        release_window_keys(&ctx);
        assert!(!window_has_keys(&ctx));
        assert!(keys_after(&ctx, Vec::new(), &[A], |_| {}), "A opens");

        // A click whose press and release come in one frame, as a touchpad's
        // tap can, and whose handler gives the keys back.
        let [press, release] = click_at(IN_A);
        let tap = press.iter().cloned().chain(release).collect();
        let given_back = keys_after(&ctx, tap, &[A], |ctx| {
            release_window_keys(ctx);
            assert!(!window_has_keys(ctx), "given back at once");
        });
        assert!(!given_back, "the tap's press does not take them again");
        assert!(!keys_after(&ctx, Vec::new(), &[A], |_| {}), "nor does rest");
        assert!(keys_after(&ctx, press, &[A], |_| {}), "the next press does");
    }

    #[test]
    fn a_window_opened_again_while_open_takes_the_keys() {
        let ctx = context(egui::Theme::Dark);
        take_window_keys(&ctx);
        assert!(!window_has_keys(&ctx), "no window to have them");
        assert!(keys_after(&ctx, Vec::new(), &[A], |_| {}), "A opens");

        // A link beside the window, pressed and released in one frame.
        let [press, release] = click_at(BESIDE);
        let tap: Vec<_> = press.iter().cloned().chain(release).collect();
        assert!(!keys_after(&ctx, tap.clone(), &[A], |_| {}), "premise");
        assert!(keys_after(&ctx, tap, &[A], take_window_keys), "taken");
        assert!(keys_after(&ctx, Vec::new(), &[A], |_| {}), "and kept");
        assert!(
            !keys_after(&ctx, press, &[A], |_| {}),
            "the next press beside it gives them back"
        );
        assert!(
            !keys_after(&ctx, Vec::new(), &[], take_window_keys),
            "with no window left there is none to take them"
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
        let [press, release] = click_at(button.get().0.center());
        frame(&ctx, press, None, &mut contents);
        frame(&ctx, release, None, &mut contents);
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

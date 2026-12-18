//! Test helpers the widgets' test modules share: the suite's context and one
//! frame drawn headless.

/// A context with the suite's look installed, as the window has it, in
/// `theme`.
pub(super) fn context(theme: egui::Theme) -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.set_theme(theme);
    ctx
}

/// One 400 by 200 frame of `contents` with `events` as its input; the
/// frame's shapes and what `contents` returned.
pub(super) fn frame<R>(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    contents: &mut impl FnMut(&mut egui::Ui) -> R,
) -> (Vec<egui::epaint::Shape>, R) {
    frame_at(ctx, None, events, contents)
}

/// `frame` with `time` on egui's clock: the wheel's pane rest
/// (`now - pane_at >= REST`) and egui's smoothing of a notch read the
/// input time, so a test stepping either needs frames at known times.
pub(super) fn frame_at<R>(
    ctx: &egui::Context,
    time: Option<f64>,
    events: Vec<egui::Event>,
    contents: &mut impl FnMut(&mut egui::Ui) -> R,
) -> (Vec<egui::epaint::Shape>, R) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(400.0, 200.0),
        )),
        time,
        events,
        ..Default::default()
    };
    let mut result = None;
    let mut output = ctx.run_ui(input, |ui| result = Some(contents(ui)));
    let shapes = std::mem::take(&mut output.shapes)
        .into_iter()
        .map(|clipped| clipped.shape)
        .collect();
    // Nothing renders here, so the frame's texture deltas are dropped on
    // purpose.
    output.drop_without_applying_deltas();
    (shapes, result.expect("run_ui calls the closure"))
}

/// The primary button's press and release at `at`, one event list each:
/// the pointer moved to `at` with the button pressed, then the release on
/// a frame of its own.
pub(crate) fn click_at(at: egui::Pos2) -> [Vec<egui::Event>; 2] {
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    [
        vec![egui::Event::PointerMoved(at), button(true)],
        vec![button(false)],
    ]
}

/// The pointer moved to `at` and one line-unit notch of the wheel, up
/// when `up`.
pub(crate) fn wheel_notch_at(at: egui::Pos2, up: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, if up { 1.0 } else { -1.0 }),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::default(),
        },
    ]
}

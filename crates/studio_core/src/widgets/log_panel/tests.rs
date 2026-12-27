use std::borrow::Cow;

use egui::accesskit::{self, Role, Toggled};

use super::*;
use crate::events::{Disposition, ExportId, Message, Scope};
use crate::widgets::test_support::{accessible_context, button_at, centre, centre_of, click_at};
use vtree::ScopePath;

/// A headless window: one egui context with AccessKit on, run a frame at a time
/// over an 800 by 600 screen (the shell harness's `frame`, for a bare `Ui`).
struct Headless {
    ctx: egui::Context,
    /// The last frame's painted shapes.
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Headless {
    fn new() -> Headless {
        // The window draws with these fonts and style; the test measures
        // what a member sees, whichever crates the build unifies.
        let ctx = accessible_context();
        Headless {
            ctx,
            shapes: Vec::new(),
        }
    }

    /// Runs one frame with `events` as its input; returns the frame's AccessKit
    /// nodes and keeps its shapes in `shapes`.
    fn frame(
        &mut self,
        events: Vec<egui::Event>,
        contents: impl FnMut(&mut egui::Ui),
    ) -> Vec<accesskit::Node> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, contents);
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        self.shapes = std::mem::take(&mut output.shapes);
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        update.nodes.into_iter().map(|(_, node)| node).collect()
    }

    /// One frame of `panel` over `lines`.
    fn show(
        &mut self,
        panel: &mut LogPanel,
        lines: &[LogLine],
        events: Vec<egui::Event>,
    ) -> Vec<accesskit::Node> {
        self.frame(events, |ui| {
            panel.show(ui, lines);
        })
    }

    /// `show` with no input.
    fn idle(&mut self, panel: &mut LogPanel, lines: &[LogLine]) -> Vec<accesskit::Node> {
        self.show(panel, lines, Vec::new())
    }
}

/// The widget labeled `label` (a button's text sits in `label`).
fn entry<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| node.label() == Some(label))
        .unwrap_or_else(|| panic!("no widget labeled {label:?}"))
}

/// Whether some node carries exactly `text` (a label node's text is its `value`).
fn shows(nodes: &[accesskit::Node], text: &str) -> bool {
    nodes.iter().any(|node| node.value() == Some(text))
}

/// The bounds of the node carrying exactly `text`.
fn bounds(nodes: &[accesskit::Node], text: &str) -> accesskit::Rect {
    nodes
        .iter()
        .find(|node| node.value() == Some(text))
        .unwrap_or_else(|| panic!("no label with text {text:?}"))
        .bounds()
        .expect("a drawn node has bounds")
}

/// A wheel of `delta` points at `pos` (positive scrolls up, negative down), the
/// pointer moved there first: egui's wheel lands on the scroll area under it.
fn wheel_at(pos: egui::Pos2, delta: f32) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, delta),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::default(),
            source: egui::MouseWheelSource::Wheel,
        },
    ]
}

/// Whether a `↓ N new` jump button is drawn, at any count.
fn has_jump(nodes: &[accesskit::Node]) -> bool {
    nodes.iter().any(|node| {
        node.label()
            .is_some_and(|label| label.starts_with("↓ ") && label.ends_with(" new"))
    })
}

/// A click on `node`: press frame, release frame, returning the release's nodes —
/// the frame `clicked()` lands in.
fn click(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
    node: &accesskit::Node,
) -> Vec<accesskit::Node> {
    let pos = centre(node);
    let [press, release] = click_at(pos);
    window.show(panel, lines, press);
    window.show(panel, lines, release)
}

/// The panel's resolved id: since egui 0.37 a `Panel` persists its `PanelState` under
/// `parent_scope.with_salt(IdSalt::new(id_salt))` and gives its child ui the same for a
/// scope — the salt chain resolves the stored `panel_ids()` against the root ui's top id.
fn panel_id(salt: egui::Id) -> egui::Id {
    egui::ViewportId::ROOT.root_ui_id().with(salt)
}

/// The log body's scroll offset: its `scroll_area::State` under the id the
/// `id_salt` chain builds — the root ui's top id, the open panel's resolved id as the
/// child scope's salt, the panel frame's `child` content salt, the body frame's, then
/// the panel's `salt`.
fn scroll_offset(ctx: &egui::Context, panel: &LogPanel) -> f32 {
    let (open, _) = panel.dock.panel_ids();
    let id = egui::ViewportId::ROOT
        .root_ui_id()
        .with(egui::IdSalt::new(panel_id(open)))
        .with(egui::IdSalt::new("child"))
        .with(egui::IdSalt::new("child"))
        .with(egui::IdSalt::new(panel.salt));
    egui::scroll_area::State::load(ctx, id)
        .map(|state| state.clamped_offset().y)
        .expect("the log body's scroll area")
}

/// A dock panel's drawn height (its `PanelState` under the resolved panel id).
fn panel_height(ctx: &egui::Context, salt: egui::Id) -> f32 {
    egui::PanelState::load(ctx, panel_id(salt))
        .expect("the dock's panel state")
        .outer_rect
        .height()
}

/// A `LogPanel` under the id "test-log" and a `Headless` window to draw it.
fn test_log() -> (LogPanel, Headless) {
    (LogPanel::new("test-log"), Headless::new())
}

fn plain_lines(count: usize) -> Vec<LogLine> {
    (1..=count)
        .map(|n| LogLine::plain(Severity::Info, format!("log line {n}")))
        .collect()
}

// ST-LOG-01
#[test]
fn only_the_capped_tail_of_the_log_is_drawn() {
    let lines = plain_lines(350);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        !shows(&nodes, "log line 1"),
        "the first line is over the cap"
    );
    assert!(
        !shows(&nodes, "log line 50"),
        "the 301st from the end is too"
    );
    assert!(shows(&nodes, "log line 350"), "the newest is drawn");
    assert!(shows(&nodes, "last 300 of 350 lines"), "the count line");

    // Stuck to the bottom: the two last drawn lines stack a row apart at the
    // body's bottom edge — a line scrolled under the viewport would be
    // window-clipped into a degenerate rect at the screen's edge instead.
    let last = bounds(&nodes, "log line 350");
    let before = bounds(&nodes, "log line 349");
    assert!(
        last.y0 - before.y0 > 5.0,
        "the newest lines stack one row apart: {} vs {}",
        last.y0,
        before.y0
    );
    let (open, _) = panel.dock.panel_ids();
    let bottom = egui::PanelState::load(&window.ctx, panel_id(open))
        .expect("the open panel's state")
        .outer_rect
        .max
        .y;
    assert!(
        last.y1 > f64::from(bottom) - 30.0,
        "the newest line is at the bottom: {} vs {}",
        last.y1,
        bottom
    );
}

// ST-LOG-02
#[test]
fn scrolling_up_pauses_the_follow_and_the_jump_button_returns_to_the_bottom() {
    // 200 lines: over the body's ~11-row view but under the cap, so the drawn
    // window cannot slide underneath the assertion.
    let mut lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);

    // Wheel up over the body; egui drains the delta over a few frames.
    let body = egui::pos2(400.0, 500.0);
    window.show(
        &mut panel,
        &lines,
        vec![
            egui::Event::PointerMoved(body),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, 200.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::default(),
                source: egui::MouseWheelSource::Wheel,
            },
        ],
    );
    // egui drains the wheel delta over a few frames; let it settle before
    // recording where the view stopped.
    let mut nodes = window.idle(&mut panel, &lines);
    for _ in 0..15 {
        nodes = window.idle(&mut panel, &lines);
    }
    let offset = scroll_offset(&window.ctx, &panel);
    // The topmost visible line (real bounds, not a clipped-offscreen one): the
    // marker the "view does not move" assertion reads.
    let marker = (1..=200)
        .map(|n| format!("log line {n}"))
        .find(|text| {
            nodes
                .iter()
                .find(|node| node.value() == Some(text.as_str()))
                .and_then(|node| node.bounds())
                .is_some_and(|rect| rect.y0 > 405.0 && rect.y0 < 560.0)
        })
        .expect("a line in view")
        .clone();
    let marker_y = bounds(&nodes, &marker).y0;

    // Three lines arrive: the view does not move and `↓ 3 new` counts them.
    lines.extend((201..=203).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        (scroll_offset(&window.ctx, &panel) - offset).abs() < 1.0,
        "arriving lines do not move the view: {} vs {offset}",
        scroll_offset(&window.ctx, &panel)
    );
    assert!(
        (bounds(&nodes, &marker).y0 - marker_y).abs() < 1.0,
        "the first visible line has not moved: {} vs {marker_y}",
        bounds(&nodes, &marker).y0
    );
    let jump = entry(&nodes, "↓ 3 new");
    // The button overlays the body's bottom-right: the body's bottom edge is
    // the button's own bottom edge plus its margin.
    let body_bottom = jump.bounds().expect("the jump button's bounds").y1 + JUMP_MARGIN as f64;

    click(&mut window, &mut panel, &lines, jump);
    // The click sets the snap: the next frame issues `scroll_to_cursor`,
    // which updates the offset after that frame's draw, so the snapped
    // layout shows on the frame after.
    window.idle(&mut panel, &lines);
    let nodes = window.idle(&mut panel, &lines);
    let last = bounds(&nodes, "log line 203");
    // The scroll reached its maximum: the newest line's bounds are wholly
    // inside the body — an offscreen line would still pass a floor check.
    assert!(
        last.y1 >= body_bottom - 2.0 && last.y1 <= body_bottom + 1.0,
        "the last line's bottom edge is at the body's: {} vs {}",
        last.y1,
        body_bottom
    );
    assert!(
        !nodes.iter().any(|node| node.label() == Some("↓ 3 new")),
        "the button is gone"
    );

    // One more arrives: the view follows it to the bottom again — the
    // stick lands after that frame's draw, so it shows one frame later.
    lines.push(LogLine::plain(Severity::Info, "log line 204"));
    window.idle(&mut panel, &lines);
    let nodes = window.idle(&mut panel, &lines);
    let last = bounds(&nodes, "log line 204");
    assert!(
        last.y1 >= body_bottom - 2.0 && last.y1 <= body_bottom + 1.0,
        "the view follows the newest line to the body's bottom: {} vs {}",
        last.y1,
        body_bottom
    );
}

// ST-LOG-02
#[test]
fn a_paused_log_past_the_cap_holds_the_lines_it_had() {
    let mut lines = plain_lines(310);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    // Over the cap, the drawn window is the last 300: line 11 is its first.
    assert!(shows(&nodes, "log line 11"), "the capped tail is drawn");
    assert!(!shows(&nodes, "log line 10"), "lines over the cap are not");

    // Scroll up to pause the follow, letting the wheel delta drain.
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 400.0),
    );
    for _ in 0..15 {
        window.idle(&mut panel, &lines);
    }

    // Five lines arrive: the drawn window cannot slide — its topmost line
    // is the same, and the arrivals are counted by the button, not drawn.
    lines.extend((311..=315).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        shows(&nodes, "log line 11"),
        "paused, the window keeps the first line it had"
    );
    assert!(
        !shows(&nodes, "log line 315"),
        "arrivals past the pause are counted, not drawn"
    );
    let jump = entry(&nodes, "↓ 5 new");
    let body_bottom = jump.bounds().expect("the jump button's bounds").y1 + JUMP_MARGIN as f64;

    // The jump lands at the tail: the newest line is drawn, and once the
    // snap's offset lands (a frame after the issuing one) its bottom edge
    // is at the body's — a presence check alone would pass on a lost scroll.
    click(&mut window, &mut panel, &lines, jump);
    window.idle(&mut panel, &lines);
    let nodes = window.idle(&mut panel, &lines);
    let last = bounds(&nodes, "log line 315");
    assert!(
        last.y1 >= body_bottom - 2.0 && last.y1 <= body_bottom + 1.0,
        "the last line's bottom edge is at the body's: {} vs {}",
        last.y1,
        body_bottom
    );
}

#[test]
fn a_wheel_stopping_a_point_short_of_the_end_leaves_the_bottom_too() {
    let mut lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);
    // Stuck at the end, the offset is the clamped maximum.
    let max = scroll_offset(&window.ctx, &panel);
    // A wheel up by half a point: egui clears its end flag on any wheel scroll,
    // and the offset lands inside a point of the end but not on it.
    window.show(&mut panel, &lines, wheel_at(egui::pos2(400.0, 500.0), 0.5));
    for _ in 0..5 {
        window.idle(&mut panel, &lines);
    }
    assert!(
        scroll_offset(&window.ctx, &panel) < max,
        "the view left the bottom: {} vs {max}",
        scroll_offset(&window.ctx, &panel)
    );
    // Two lines arrive: the jump button counts them — a "still at the bottom"
    // reading would hide it.
    lines.extend((201..=202).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    entry(&nodes, "↓ 2 new");
}

/// One frame with two panels drawn: `lower` claims the lowest slot, `upper` the
/// one above it (`Panel::bottom` claims the bottom of what is left).
fn draw_two(
    window: &mut Headless,
    lower: &mut LogPanel,
    upper: &mut LogPanel,
    lines: &[LogLine],
    events: Vec<egui::Event>,
) -> Vec<accesskit::Node> {
    window.frame(events, |ui| {
        lower.show(ui, lines);
        upper.show(ui, lines);
    })
}

#[test]
fn two_panels_have_separate_scroll_state() {
    let lines = plain_lines(200);
    let mut lower = LogPanel::new("lower-log");
    let mut upper = LogPanel::new("upper-log");
    let mut window = Headless::new();
    draw_two(&mut window, &mut lower, &mut upper, &lines, Vec::new());
    let bottom = scroll_offset(&window.ctx, &lower);
    // Wheel up over the lower panel's body: it scrolls, the one above does not.
    draw_two(
        &mut window,
        &mut lower,
        &mut upper,
        &lines,
        wheel_at(egui::pos2(400.0, 550.0), 400.0),
    );
    for _ in 0..15 {
        draw_two(&mut window, &mut lower, &mut upper, &lines, Vec::new());
    }
    assert!(
        scroll_offset(&window.ctx, &lower) < bottom,
        "the lower panel scrolled up: {} vs {bottom}",
        scroll_offset(&window.ctx, &lower)
    );
    assert_eq!(
        scroll_offset(&window.ctx, &upper),
        bottom,
        "the upper panel did not move"
    );
}

#[test]
fn a_new_runs_shorter_log_resets_the_jump_count() {
    // 300 lines scrolled well up, three lines arriving.
    let mut lines = plain_lines(300);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 3000.0),
    );
    for _ in 0..20 {
        window.idle(&mut panel, &lines);
    }
    lines.extend((301..=303).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    entry(&nodes, "↓ 3 new");

    // A rerun replaces the lines with a shorter list, still overflowing the
    // body far enough to leave the view off the bottom.
    lines = (1..=250)
        .map(|n| LogLine::plain(Severity::Info, format!("rerun line {n}")))
        .collect();
    window.idle(&mut panel, &lines);
    lines.extend((251..=252).map(|n| LogLine::plain(Severity::Info, format!("rerun line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    // The counter starts over from the rerun's lines, not the old count plus 2.
    entry(&nodes, "↓ 2 new");
    let nodes = window.idle(&mut panel, &lines);
    entry(&nodes, "↓ 2 new");
}

#[test]
fn the_filter_chips_show_their_selected_state() {
    let lines = vec![LogLine::plain(Severity::Info, "an info line")];
    let (mut panel, mut window) = test_log();
    // A selectable_label reports its selected state as a toggle (as the help
    // tree's topics do).
    let toggled = |nodes: &[accesskit::Node], label: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some(label))
            .map(|node| node.toggled())
    };
    let nodes = window.idle(&mut panel, &lines);
    assert_eq!(toggled(&nodes, "All"), Some(Some(Toggled::True)));
    assert_eq!(toggled(&nodes, "Warnings"), Some(Some(Toggled::False)));
    assert_eq!(toggled(&nodes, "Errors"), Some(Some(Toggled::False)));

    click(&mut window, &mut panel, &lines, entry(&nodes, "Warnings"));
    // Each chip's `selected` is read when it draws, so the new state shows on
    // the frame after the click.
    let nodes = window.idle(&mut panel, &lines);
    assert_eq!(toggled(&nodes, "All"), Some(Some(Toggled::False)));
    assert_eq!(toggled(&nodes, "Warnings"), Some(Some(Toggled::True)));
    assert_eq!(toggled(&nodes, "Errors"), Some(Some(Toggled::False)));
}

#[test]
fn a_collapsed_log_shows_no_filter_chips_and_keeps_its_count() {
    let lines = plain_lines(2);
    let (mut panel, mut window) = test_log();
    let chip = |nodes: &[accesskit::Node], label: &str| {
        nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some(label))
    };
    let nodes = window.idle(&mut panel, &lines);
    assert!(chip(&nodes, "Errors"), "open, the header has its chips");

    panel.collapse();
    let nodes = window.idle(&mut panel, &lines);
    for label in ["All", "Warnings", "Errors"] {
        assert!(
            !chip(&nodes, label),
            "collapsed, the header has no {label} chip"
        );
    }
    assert!(
        shows(&nodes, "2 lines"),
        "collapsed, the header keeps its count"
    );
}

// A chip is a row, not a control, but the selection blue never fills
// without its edge: the picked chip's blue is stroked in the fill's
// `edge_color` at rest.
#[test]
fn the_picked_chip_draws_its_blue_with_its_edge() {
    let lines = vec![LogLine::plain(Severity::Info, "an info line")];
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    let chip = entry(&nodes, "All").bounds().expect("the All chip");
    let visuals = &window.ctx.global_style().visuals;
    let blue = visuals.selection.bg_fill;
    let edge = crate::theme::edge_color(visuals, blue);
    let over: Vec<_> = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (f64::from(shape.rect.min.x) - chip.x0).abs() <= 2.0
                    && (f64::from(shape.rect.min.y) - chip.y0).abs() <= 2.0
                    && (f64::from(shape.rect.max.x) - chip.x1).abs() <= 2.0
                    && (f64::from(shape.rect.max.y) - chip.y1).abs() <= 2.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect();
    assert!(
        over.iter().any(|shape| shape.fill == blue),
        "the picked chip's blue frame: {over:?}"
    );
    let strokes: Vec<egui::Stroke> = over
        .iter()
        .map(|shape| shape.stroke)
        .filter(|stroke| !stroke.is_empty())
        .collect();
    assert_eq!(
        strokes,
        [egui::Stroke::new(1.0, edge)],
        "the blue's edge painted over the chip"
    );
}

#[test]
fn at_the_bottom_arriving_lines_show_no_jump_button() {
    let mut lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    assert!(!has_jump(&nodes), "stuck at the bottom, no jump button");

    lines.extend((201..=205).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        !has_jump(&nodes),
        "the view follows the new lines, still no button"
    );
}

#[test]
fn a_log_shorter_than_the_view_shows_no_jump_button() {
    // A run's first lines fit the view: egui's offset stays 0 above a negative
    // end, and that is the bottom too.
    let mut lines = plain_lines(3);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);

    lines.extend((4..=5).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = window.idle(&mut panel, &lines);
    assert!(shows(&nodes, "log line 5"));
    assert!(!has_jump(&nodes), "five lines fit: nothing to jump to");
}

#[test]
fn scrolled_up_without_arrivals_shows_no_jump_button() {
    let lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 200.0),
    );
    for _ in 0..15 {
        window.idle(&mut panel, &lines);
    }
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        !has_jump(&nodes),
        "nothing arrived: no button, not even `↓ 0 new`"
    );
}

#[test]
fn scrolling_back_to_the_bottom_by_wheel_resumes_the_follow() {
    let mut lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);
    // Up by the wheel, then back down to the bottom the same way.
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 400.0),
    );
    for _ in 0..15 {
        window.idle(&mut panel, &lines);
    }
    let risen = scroll_offset(&window.ctx, &panel);
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), -800.0),
    );
    for _ in 0..15 {
        window.idle(&mut panel, &lines);
    }
    let back = scroll_offset(&window.ctx, &panel);
    assert!(back > risen, "the wheel reached the bottom again");
    let nodes = window.idle(&mut panel, &lines);
    assert!(!has_jump(&nodes), "back at the bottom, no button");

    lines.push(LogLine::plain(Severity::Info, "log line 201"));
    let nodes = window.idle(&mut panel, &lines);
    let (open, _) = panel.dock.panel_ids();
    let bottom = egui::PanelState::load(&window.ctx, panel_id(open))
        .expect("the open panel's state")
        .outer_rect
        .max
        .y;
    assert!(
        bounds(&nodes, "log line 201").y1 > f64::from(bottom) - 30.0,
        "the view follows the newest line: {} vs {}",
        bounds(&nodes, "log line 201").y1,
        bottom
    );
    assert!(!has_jump(&nodes));
}

/// The panel's frames for as long as it asks for one more, as the window draws
/// them while the member touches nothing; the last one's nodes.
fn settle(window: &mut Headless, panel: &mut LogPanel, lines: &[LogLine]) -> Vec<accesskit::Node> {
    for _ in 0..200 {
        let nodes = window.idle(panel, lines);
        if !window.ctx.has_requested_repaint() {
            return nodes;
        }
    }
    panic!("the panel never stops asking for frames");
}

// ST-LOG-02
#[test]
fn a_wheel_back_to_the_bottom_shows_the_lines_that_waited() {
    let mut lines = plain_lines(200);
    let (mut panel, mut window) = test_log();
    let at = egui::pos2(400.0, 500.0);
    settle(&mut window, &mut panel, &lines);
    window.show(&mut panel, &lines, wheel_at(at, 200.0));
    settle(&mut window, &mut panel, &lines);
    lines.extend((201..=203).map(|n| LogLine::plain(Severity::Info, format!("log line {n}"))));
    let nodes = settle(&mut window, &mut panel, &lines);
    let button = entry(&nodes, "↓ 3 new").bounds().expect("it is drawn");

    window.show(&mut panel, &lines, wheel_at(at, -800.0));
    let nodes = settle(&mut window, &mut panel, &lines);
    assert!(!has_jump(&nodes), "nothing waits any more");
    let last = bounds(&nodes, "log line 203");
    let bottom = button.y1 + JUMP_MARGIN as f64;
    assert!(
        last.y1 >= bottom - 2.0 && last.y1 <= bottom + 1.0,
        "the newest line stands at the body's bottom: {} vs {bottom}",
        last.y1
    );
}

// ST-LOG-02, ST-LOG-03
#[test]
fn the_jump_button_counts_the_lines_the_filter_shows() {
    let error = |n: usize| LogLine::plain(Severity::Error, format!("error {n}"));
    let info = |n: usize| LogLine::plain(Severity::Info, format!("info {n}"));
    let mut lines: Vec<LogLine> = (1..=200).map(error).collect();
    let (mut panel, mut window) = test_log();
    panel.show_only(LogFilter::Errors);
    settle(&mut window, &mut panel, &lines);
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 200.0),
    );
    settle(&mut window, &mut panel, &lines);

    lines.extend((1..=5).map(info));
    let nodes = settle(&mut window, &mut panel, &lines);
    assert!(!has_jump(&nodes), "no error arrived");

    lines.extend([error(201), info(6), error(202)]);
    let nodes = settle(&mut window, &mut panel, &lines);
    entry(&nodes, "↓ 2 new");

    panel.show_only(LogFilter::All);
    let nodes = settle(&mut window, &mut panel, &lines);
    entry(&nodes, "↓ 8 new");
}

// ST-LOG-03
#[test]
fn the_filter_chips_hide_lines_without_dropping_them() {
    let lines = vec![
        LogLine::plain(Severity::Info, "an info line"),
        LogLine::plain(Severity::Warning, "a warning line"),
        LogLine::plain(Severity::Error, "an error line"),
        LogLine::plain(Severity::Fatal, "a fatal line"),
    ];
    let all = [
        "an info line",
        "a warning line",
        "an error line",
        "a fatal line",
    ];
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    for text in all {
        assert!(shows(&nodes, text), "All draws {text}");
    }

    let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "Warnings"));
    assert!(
        !shows(&nodes, "an info line"),
        "Warnings hides the info line"
    );
    for text in &all[1..] {
        assert!(shows(&nodes, text), "Warnings keeps {text}");
    }
    assert!(
        shows(&nodes, "3 of 4 lines"),
        "the count tells the hidden ones"
    );

    let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "Errors"));
    for text in &all[..2] {
        assert!(!shows(&nodes, text), "Errors hides {text}");
    }
    for text in &all[2..] {
        assert!(shows(&nodes, text), "Errors keeps {text}");
    }
    assert!(shows(&nodes, "2 of 4 lines"));

    let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "All"));
    for text in all {
        assert!(shows(&nodes, text), "All draws {text} again");
    }
    assert!(shows(&nodes, "4 lines"));
}

/// An info, a warning, an error and a fatal line.
fn one_line_of_each() -> Vec<LogLine> {
    vec![
        LogLine::plain(Severity::Info, "an info line"),
        LogLine::plain(Severity::Warning, "a warning line"),
        LogLine::plain(Severity::Error, "an error line"),
        LogLine::plain(Severity::Fatal, "a fatal line"),
    ]
}

#[test]
fn show_only_opens_a_collapsed_log_on_the_lines_its_filter_keeps() {
    let lines = one_line_of_each();
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    click(&mut window, &mut panel, &lines, entry(&nodes, "▾"));
    let nodes = window.idle(&mut panel, &lines);
    assert!(!panel.is_expanded());
    assert!(!shows(&nodes, "an error line"), "collapsed: no line drawn");

    panel.show_only(LogFilter::Errors);
    let nodes = window.idle(&mut panel, &lines);
    assert!(panel.is_expanded());
    for text in ["an info line", "a warning line"] {
        assert!(!shows(&nodes, text), "Errors hides {text}");
    }
    for text in ["an error line", "a fatal line"] {
        assert!(shows(&nodes, text), "Errors draws {text}");
    }
    assert!(shows(&nodes, "2 of 4 lines"));
}

#[test]
fn collapse_leaves_the_header_alone() {
    let lines = one_line_of_each();
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    assert!(shows(&nodes, "an info line"), "open: the lines are drawn");

    panel.collapse();
    let nodes = window.idle(&mut panel, &lines);
    assert!(!panel.is_expanded());
    for line in &lines {
        assert!(
            !shows(&nodes, &line.body),
            "collapsed: {} is not drawn",
            line.body
        );
    }
    assert!(shows(&nodes, "4 lines"), "the header's count still shows");
    entry(&nodes, "▸");
}

/// One frame drawing `panel` with a central panel over the space left
/// above it; returns the frame's nodes and the central panel's height —
/// the "view above" whose growth the collapsed dock hands back.
fn with_central(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
) -> (Vec<accesskit::Node>, f32) {
    let mut height = 0.0;
    let nodes = window.frame(Vec::new(), |ui| {
        panel.show(ui, lines);
        height = egui::CentralPanel::default()
            .show(ui, |ui| {
                ui.label("tool view");
            })
            .response
            .rect
            .height();
    });
    (nodes, height)
}

/// The body's wells: the rects painted with `well_frame`'s fill and stroke.
fn wells(shapes: &[egui::epaint::ClippedShape], visuals: &egui::Visuals) -> Vec<egui::Rect> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == visuals.extreme_bg_color
                    && shape.stroke == visuals.window_stroke() =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect()
}

/// The log's well is 180 points high when the dock first opens, the drafts'
/// `logHeight` (the `.log-body`'s height with its border).
#[test]
fn the_log_opens_with_a_180_point_well() {
    let lines = plain_lines(5);
    let (mut panel, mut window) = test_log();
    window.idle(&mut panel, &lines);
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let wells = wells(&window.shapes, &visuals);
    let [well] = wells[..] else {
        panic!("one well in the log: {wells:?}");
    };
    assert!(
        (well.height() - 180.0).abs() <= 1.0,
        "the well's height on the first frame: {well:?}"
    );
}

// ST-LOG-04
#[test]
fn the_chevron_collapses_to_the_header_and_the_open_height_survives() {
    let lines = plain_lines(20);
    let (mut panel, mut window) = test_log();
    let (open, collapsed) = panel.dock.panel_ids();
    let (nodes, central) = with_central(&mut window, &mut panel, &lines);
    let open_height = panel_height(&window.ctx, open);
    // The 180-point body under the frame's margins, the top line, the header
    // row and the spacing below it.
    assert!(
        (open_height - 206.0).abs() < 1.0,
        "the dock opens at its first height: {open_height}"
    );

    // The chevron collapses to the header row alone; the body is gone on the
    // frame after the click (the panel branch is chosen before the header draws)
    // and the view above takes the freed space.
    click(&mut window, &mut panel, &lines, entry(&nodes, "▾"));
    let (nodes, collapsed_central) = with_central(&mut window, &mut panel, &lines);
    assert!(!shows(&nodes, "log line 20"), "the body is not drawn");
    let header = panel_height(&window.ctx, collapsed);
    assert!(
        header < 60.0 && header > 10.0,
        "collapsed, the panel is its header row: {header}"
    );
    assert!(
        collapsed_central > central + 100.0,
        "the view above takes the freed space: {collapsed_central} vs {central}"
    );

    // Expanding restores the stored open height and the earlier view.
    click(&mut window, &mut panel, &lines, entry(&nodes, "▸"));
    let (nodes, restored_central) = with_central(&mut window, &mut panel, &lines);
    assert!(shows(&nodes, "log line 20"), "the body is drawn again");
    let back = panel_height(&window.ctx, open);
    assert!(
        (back - open_height).abs() < 1.0,
        "the open height survived the collapse: {back} vs {open_height}"
    );
    assert!(
        (restored_central - central).abs() < 1.0,
        "the view above returns to its earlier height: {restored_central} vs {central}"
    );

    // Dragging the divider up 80 points grows the panel by about 80, kept across
    // frames. The handle is the open panel's top edge.
    let top = egui::PanelState::load(&window.ctx, panel_id(open))
        .expect("the open panel's state")
        .outer_rect
        .min
        .y;
    let start = egui::pos2(400.0, top);
    let end = start - egui::vec2(0.0, 80.0);
    window.show(
        &mut panel,
        &lines,
        button_at(start, egui::PointerButton::Primary, true),
    );
    window.show(&mut panel, &lines, vec![egui::Event::PointerMoved(end)]);
    window.show(
        &mut panel,
        &lines,
        button_at(end, egui::PointerButton::Primary, false),
    );
    window.idle(&mut panel, &lines);
    let grown = panel_height(&window.ctx, open);
    assert!(
        (grown - (open_height + 80.0)).abs() < 2.0,
        "the divider drag resized the panel: {grown} vs {}",
        open_height + 80.0
    );
    window.idle(&mut panel, &lines);
    window.idle(&mut panel, &lines);
    let kept = panel_height(&window.ctx, open);
    assert_eq!(kept, grown, "the dragged height holds across frames");

    // Collapsing and expanding again comes back at the dragged height, not
    // the default: the open panel's stored height outlives the collapse.
    let (nodes, _) = with_central(&mut window, &mut panel, &lines);
    click(&mut window, &mut panel, &lines, entry(&nodes, "▾"));
    let (nodes, second_collapsed) = with_central(&mut window, &mut panel, &lines);
    assert!(
        (second_collapsed - collapsed_central).abs() < 2.0,
        "the header collapse frees the same space: {second_collapsed} vs {collapsed_central}"
    );
    click(&mut window, &mut panel, &lines, entry(&nodes, "▸"));
    let (_, second_central) = with_central(&mut window, &mut panel, &lines);
    let again = panel_height(&window.ctx, open);
    assert!(
        (again - grown).abs() < 1.0,
        "the dragged height survives the collapse: {again} vs {grown}"
    );
    assert!(
        (second_central - (central - (grown - open_height))).abs() < 2.0,
        "the view above sits under the dragged dock: {second_central}"
    );
}

/// The painted rects 24 points wide and 2 high: the divider's grip. Each one found is
/// asserted to have the drafts' corner radius of 1.
fn grips(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Rect, egui::Color32)> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - 24.0).abs() < 0.01
                    && (shape.rect.height() - 2.0).abs() < 0.01 =>
            {
                // The shape keeps the radius asked for; egui clamps it to half the
                // height only when it draws, so a larger one draws the same.
                assert_eq!(
                    shape.corner_radius,
                    egui::CornerRadius::same(1),
                    "the drafts' border-radius: 1px: {shape:?}"
                );
                Some((shape.rect, shape.fill))
            }
            _ => None,
        })
        .collect()
}

/// An open dock paints the grip, a 24 × 2 line in the plain text grey,
/// at its divider's middle with its top on the panel's top edge (egui's
/// resize edge); collapsed, none.
// ST-LOG-04
#[test]
fn an_open_docks_divider_carries_the_grip() {
    let lines = plain_lines(5);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    let (open, _) = panel.dock.panel_ids();
    let outer = egui::PanelState::load(&window.ctx, panel_id(open))
        .expect("the open panel's state")
        .outer_rect;
    let found = grips(&window.shapes);
    let [(grip, fill)] = found[..] else {
        panic!("one grip on the open dock: {found:?}");
    };
    assert!(
        (grip.center().x - outer.center().x).abs() < 0.5
            && (grip.min.y - outer.min.y).abs() < 0.5
            && (grip.max.y - outer.min.y - 2.0).abs() < 0.5,
        "the grip centred across the divider, its top on the panel's top edge: \
         {grip:?}, panel {outer:?}"
    );
    assert_eq!(
        fill,
        egui::Color32::from_gray(140),
        "the drafts' --text grey"
    );

    click(&mut window, &mut panel, &lines, entry(&nodes, "▾"));
    window.idle(&mut panel, &lines);
    assert!(
        grips(&window.shapes).is_empty(),
        "a collapsed dock draws no grip"
    );
}

/// The grip is painted by the parent `Ui`, whose painter sits below the
/// panels shown after the dock: the view above it fills its own rect and
/// would cover a grip reaching above the dock's top edge. One frame of the
/// dock under a central panel asserts no later fill overlaps it.
// ST-LOG-04
#[test]
fn a_panel_shown_after_the_dock_never_covers_the_grip() {
    let lines = plain_lines(5);
    let (mut panel, mut window) = test_log();
    with_central(&mut window, &mut panel, &lines);
    // The grip's shape with its index in the frame's paint list: a cover-up
    // is a filled rect painted after it (this frame draws the one layer —
    // no window or overlay — so later in `shapes` is later on the grip's
    // layer too).
    let found: Vec<(usize, egui::Rect)> = window
        .shapes
        .iter()
        .enumerate()
        .filter_map(|(index, clipped)| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.width() - 24.0).abs() < 0.01
                    && (shape.rect.height() - 2.0).abs() < 0.01 =>
            {
                Some((index, shape.rect))
            }
            _ => None,
        })
        .collect();
    let [(index, grip)] = found[..] else {
        panic!("one grip on the open dock: {found:?}");
    };
    for clipped in &window.shapes[index + 1..] {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            continue;
        };
        if shape.fill == egui::Color32::TRANSPARENT {
            continue;
        }
        let covered = shape.rect.intersect(grip);
        assert!(
            !covered.is_positive(),
            "a fill painted after the grip covers it: {shape:?} over {grip:?}"
        );
    }
}

/// The Compiler's `player_unlisted` at `severity` about `scope`, with `context`.
fn unlisted(severity: Severity, scope: Scope, context: &[(&str, &str)]) -> Message {
    Message {
        code: MessageCode {
            tool_id: "compiler",
            code: Cow::Borrowed("player_unlisted"),
        },
        severity,
        disposition: Disposition::Keep,
        scope,
        context: context
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

/// The folder `path` of export 1.
fn folder_of_export_1(path: &str) -> Scope {
    Scope::Folder {
        export_id: ExportId(1),
        path: ScopePath::new(path).unwrap(),
    }
}

/// A `source` for `from_event` that names an export by its name in brackets: a head
/// built from the name itself fails the assertions.
fn bracketed(name: &str) -> String {
    format!("[{name}]")
}

#[test]
fn from_event_maps_a_message_to_its_severity_code_and_head() {
    let mut formatter = EventLines::new();
    let run_scoped = unlisted(Severity::Warning, Scope::Run, &[]);
    assert_eq!(
        LogLine::from_event(
            &mut formatter,
            &PipelineEvent::Message(run_scoped.clone()),
            &bracketed
        ),
        Some(LogLine {
            severity: Severity::Warning,
            code: Some(run_scoped.code.clone()),
            head: "Warning - ".to_owned(),
            body: "player_unlisted".to_owned(),
            link: None,
        }),
        "a message about no export has no source"
    );

    // An export no event has named yet is named by its id, as the console does.
    let in_export = PipelineEvent::Message(unlisted(
        Severity::Error,
        folder_of_export_1("Players/01 - T"),
        &[],
    ));
    let unnamed = LogLine::from_event(&mut formatter, &in_export, &bracketed);
    assert_eq!(
        unnamed.map(|line| line.text()),
        Some("Error - export 1 - player_unlisted at Players/01 - T".to_owned())
    );

    // `ExportStarted` names it: the head is `source` applied to that name.
    let started = PipelineEvent::ExportStarted {
        export_id: ExportId(1),
        display_name: "co Midcup Map".to_owned(),
    };
    assert_eq!(
        LogLine::from_event(&mut formatter, &started, &bracketed),
        None
    );
    let named = LogLine::from_event(&mut formatter, &in_export, &bracketed);
    assert_eq!(
        named.map(|line| line.text()),
        Some("Error - [co Midcup Map] - player_unlisted at Players/01 - T".to_owned())
    );

    // An `Output` event is a codeless Info line of its text.
    let output = PipelineEvent::Output("the report".to_owned());
    assert_eq!(
        LogLine::from_event(&mut formatter, &output, &bracketed),
        Some(LogLine {
            severity: Severity::Info,
            code: None,
            head: "Info - ".to_owned(),
            body: "the report".to_owned(),
            link: None,
        })
    );

    // An event the console does not show gives no line.
    assert_eq!(
        LogLine::from_event(
            &mut formatter,
            &PipelineEvent::Progress {
                processed: 1,
                total: 2,
            },
            &bracketed
        ),
        None
    );
}

#[test]
fn an_empty_output_shows_no_line_and_a_refusal_is_an_error_line() {
    let mut formatter = EventLines::new();
    assert_eq!(
        LogLine::from_event(
            &mut formatter,
            &PipelineEvent::Output(String::new()),
            &bracketed
        ),
        None,
        "a run's separator is no log line"
    );
    assert_eq!(
        LogLine::from_event(
            &mut formatter,
            &PipelineEvent::Output("Upgrading co Spring".to_owned()),
            &bracketed
        ),
        Some(LogLine::plain(Severity::Info, "Upgrading co Spring")),
        "a naming line is an Info line of its text"
    );
    assert_eq!(
        LogLine::from_event(
            &mut formatter,
            &PipelineEvent::ExportRefused {
                name: "trg Spring".to_owned(),
                reason: "R".to_owned(),
            },
            &bracketed
        ),
        Some(LogLine {
            severity: Severity::Error,
            code: None,
            head: "Error - [trg Spring] - ".to_owned(),
            body: "R".to_owned(),
            link: None,
        })
    );
}

#[test]
fn a_line_s_text_is_its_head_then_its_body() {
    let message = unlisted(
        Severity::Warning,
        folder_of_export_1("Players/01 - T"),
        &[("file", "boots.fmdl")],
    );
    assert_eq!(
        LogLine::finding(Some("/co/"), &message).text(),
        "Warning - /co/ - player_unlisted at Players/01 - T (file=boots.fmdl)"
    );
    assert_eq!(
        LogLine::finding(None, &message).head,
        "Warning - ",
        "no source, no source part"
    );
    assert_eq!(
        LogLine::plain(Severity::Error, "the folder could not be read").text(),
        "Error - the folder could not be read"
    );
}

#[test]
fn the_count_line_changes_at_the_cap() {
    let lines = plain_lines(LOG_CAP);
    assert_eq!(count_text(LogFilter::All, &lines), "300 lines");
    let lines = plain_lines(LOG_CAP + 1);
    assert_eq!(count_text(LogFilter::All, &lines), "last 300 of 301 lines");
}

#[test]
fn a_log_of_one_line_counts_a_line() {
    let lines = plain_lines(1);
    assert_eq!(count_text(LogFilter::All, &lines), "1 line");
    assert_eq!(count_text(LogFilter::Errors, &lines), "0 of 1 line");
    let lines = plain_lines(2);
    assert_eq!(count_text(LogFilter::Errors, &lines), "0 of 2 lines");
    assert_eq!(count_text(LogFilter::All, &[]), "0 lines");
}

#[test]
fn the_line_color_matches_the_severity() {
    let visuals = egui::Visuals::dark();
    assert_eq!(line_color(Severity::Info, &visuals), None);
    assert_eq!(
        line_color(Severity::Warning, &visuals),
        Some(visuals.warn_fg_color)
    );
    assert_eq!(
        line_color(Severity::Error, &visuals),
        Some(visuals.error_fg_color)
    );
    assert_eq!(
        line_color(Severity::Fatal, &visuals),
        Some(visuals.error_fg_color)
    );
}

#[test]
fn the_head_and_the_text_after_the_code_are_drawn() {
    let message = unlisted(
        Severity::Warning,
        folder_of_export_1("Players/01 - T"),
        &[("file", "boots.fmdl")],
    );
    let line = LogLine::finding(Some("/co/"), &message);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &[line]);
    assert!(shows(&nodes, "Warning - /co/ - "), "the head is drawn");
    assert!(
        shows(&nodes, " at Players/01 - T (file=boots.fmdl)"),
        "the line's text after the code is drawn"
    );
}

/// Three lines, the second a finding whose code links to the help.
fn three_lines() -> Vec<LogLine> {
    let finding = LogLine::finding(
        Some("/co/"),
        &unlisted(Severity::Warning, folder_of_export_1("Players/01 - T"), &[]),
    );
    vec![
        LogLine::plain(Severity::Info, "the first line"),
        finding,
        LogLine::plain(Severity::Info, "the third line"),
    ]
}

/// A link that ends a line and opens a file in another tool.
fn end_link() -> LogLink {
    LogLink {
        label: "Open it there",
        tip: "Opens the file in the other tool",
        tool: "other",
        file: PathBuf::from("out/patch.toml"),
    }
}

/// One frame of `panel` over `lines` with `events`: what the panel returned.
fn respond(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
    events: Vec<egui::Event>,
) -> LogResponse {
    let mut response = LogResponse::default();
    window.frame(events, |ui| response = panel.show(ui, lines));
    response
}

/// A click at `at`, returning `respond`'s answer on the press frame and
/// on the release.
fn click_respond(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
    at: egui::Pos2,
) -> [LogResponse; 2] {
    let [press, release] = click_at(at);
    [
        respond(window, panel, lines, press),
        respond(window, panel, lines, release),
    ]
}

/// A spot on the second line, right of its text, where no widget of the line's text is:
/// the line senses the pointer over its whole row.
fn right_of_second_line(nodes: &[accesskit::Node]) -> egui::Pos2 {
    let rest = bounds(nodes, " at Players/01 - T");
    egui::pos2(700.0, ((rest.y0 + rest.y1) / 2.0) as f32)
}

#[test]
fn the_line_under_the_pointer_is_reported_over_its_whole_row() {
    let lines = three_lines();
    let (mut panel, mut window) = test_log();
    let at = right_of_second_line(&window.idle(&mut panel, &lines));
    let response = respond(
        &mut window,
        &mut panel,
        &lines,
        vec![egui::Event::PointerMoved(at)],
    );
    assert_eq!(response.hovered, Some(1));
    assert_eq!(response.clicked, None, "no click");
}

#[test]
fn a_click_on_a_line_is_reported() {
    let lines = three_lines();
    // Right of the text, on the head's label, and on the text after the code:
    // the line's labels take the clicks that land on them.
    for spot in ["row", "head", "text"] {
        let (mut panel, mut window) = test_log();
        let nodes = window.idle(&mut panel, &lines);
        let at = match spot {
            "row" => right_of_second_line(&nodes),
            "head" => centre_of(bounds(&nodes, &lines[1].head)),
            _ => on_line_text(&nodes, " at Players/01 - T"),
        };
        let [pressed, released] = click_respond(&mut window, &mut panel, &lines, at);
        assert_eq!(pressed.clicked, None, "not before the release, {spot}");
        assert_eq!(released.clicked, Some(1), "the released click, {spot}");
        assert_eq!(released.hovered, Some(1), "the spot is on the line, {spot}");
        assert_eq!(released.help, None);
    }
}

/// The centre of the line whose text is exactly `text`, where a click lands.
fn on_line_text(nodes: &[accesskit::Node], text: &str) -> egui::Pos2 {
    centre(
        nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .unwrap_or_else(|| panic!("no line reads {text:?}")),
    )
}

#[test]
fn a_filtered_line_s_click_reports_its_index_in_the_log() {
    // Info, Warning, Info, Error: the Errors chip draws the Error alone, the
    // drawn index 0, whose place in the log is 3.
    let lines = vec![
        LogLine::plain(Severity::Info, "an info line"),
        LogLine::plain(Severity::Warning, "a warning line"),
        LogLine::plain(Severity::Info, "another info line"),
        LogLine::plain(Severity::Error, "an error line"),
    ];
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "Errors"));
    assert!(shows(&nodes, "an error line"), "premise: it alone is drawn");
    assert!(!shows(&nodes, "a warning line"));

    let at = on_line_text(&nodes, "an error line");
    let [_, released] = click_respond(&mut window, &mut panel, &lines, at);
    assert_eq!(released.clicked, Some(3), "the index in the log");
}

#[test]
fn a_filtered_line_s_click_reports_its_index_while_the_log_is_paused() {
    // The same under a paused (scrolled-up) log, which draws the lines the
    // pause began with. The Errors chip draws 20, so the view has a bottom
    // to leave: the first, index 3 in the log, is clicked at the top.
    let mut lines = vec![
        LogLine::plain(Severity::Info, "an info line"),
        LogLine::plain(Severity::Warning, "a warning line"),
        LogLine::plain(Severity::Info, "another info line"),
    ];
    lines.extend((1..=20).map(|n| LogLine::plain(Severity::Error, format!("error line {n}"))));
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    click(&mut window, &mut panel, &lines, entry(&nodes, "Errors"));
    // Wheel up over the body; egui drains the delta over a few frames.
    window.show(
        &mut panel,
        &lines,
        wheel_at(egui::pos2(400.0, 500.0), 1000.0),
    );
    for _ in 0..15 {
        window.idle(&mut panel, &lines);
    }
    let nodes = window.idle(&mut panel, &lines);
    assert!(
        shows(&nodes, "error line 20"),
        "the pause froze every line, the last included"
    );
    assert!(
        !has_jump(&nodes),
        "paused with nothing arriving, no jump button"
    );
    let at = on_line_text(&nodes, "error line 1");
    let [_, released] = click_respond(&mut window, &mut panel, &lines, at);
    assert_eq!(released.clicked, Some(3), "the index in the log");
}

#[test]
fn a_click_on_a_line_s_code_link_opens_the_help_and_is_not_the_line_s_click() {
    let lines = three_lines();
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    let at = centre(entry(&nodes, "player_unlisted"));
    let [_, released] = click_respond(&mut window, &mut panel, &lines, at);
    let help = released.help.expect("the help asked for");
    assert_eq!(help.code, "player_unlisted");
    assert_eq!(released.clicked, None);
    assert_eq!(released.hovered, Some(1), "the link is on the line");
}

#[test]
fn a_line_s_own_link_ends_it_and_a_click_on_it_is_not_the_line_s_click() {
    let link = end_link();
    let mut lines = three_lines();
    lines[1].link = Some(link.clone());
    assert!(
        !lines[1].text().contains(link.label),
        "a copy of the log leaves the link out"
    );
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    let links = nodes
        .iter()
        .filter(|node| node.label() == Some(link.label))
        .count();
    assert_eq!(links, 1, "the other lines have none");
    let drawn = entry(&nodes, link.label);
    let (drawn_at, text) = (
        drawn.bounds().expect("a drawn node has bounds"),
        bounds(&nodes, " at Players/01 - T"),
    );
    assert!(drawn_at.x0 > text.x1, "a space after the line's text");
    assert_eq!(drawn_at.y0, text.y0, "on the same row");

    let at = centre(drawn);
    let [pressed, released] = click_respond(&mut window, &mut panel, &lines, at);
    assert_eq!(pressed.link, None, "a press is no click yet");
    assert_eq!(released.link, Some(link));
    assert_eq!(released.help, None);
    assert_eq!(released.clicked, None);
    assert_eq!(released.hovered, Some(1), "the link is on the line");

    let code = centre(entry(&nodes, "player_unlisted"));
    let [_, released] = click_respond(&mut window, &mut panel, &lines, code);
    assert!(
        released.help.is_some(),
        "the code's link still opens the help"
    );
    assert_eq!(released.link, None);
}

#[test]
fn a_line_s_own_link_stays_on_one_row() {
    let link = end_link();
    let (mut moved, mut wrapped) = (0, 0);
    for length in 80..130 {
        let text = "x".repeat(length);
        let mut line = LogLine::plain(Severity::Info, text.clone());
        line.link = Some(link.clone());
        let lines = [line, LogLine::plain(Severity::Info, "next")];
        let (mut panel, mut window) = test_log();
        let nodes = window.idle(&mut panel, &lines);
        let row = bounds(&nodes, "next");
        let height = row.y1 - row.y0;
        let drawn = entry(&nodes, link.label);
        let at = drawn.bounds().expect("a drawn node has bounds");
        assert!(
            (at.y1 - at.y0 - height).abs() < 0.5,
            "after {length} characters the link takes one row: {at:?}, a row {height}"
        );
        assert!(at.x1 <= 800.0, "after {length} characters it ends inside");
        assert!(at.y1 <= row.y0 + 0.5, "the next line stands below it");
        let body = bounds(&nodes, &text);
        if body.y1 - body.y0 < 1.5 * height && at.y0 > body.y0 + 0.5 {
            moved += 1;
            assert!(
                (at.x0 - body.x0).abs() < 0.5,
                "under the text, not the head"
            );
        } else if body.y1 - body.y0 > 1.5 * height {
            wrapped += 1;
            assert!(
                (at.y1 - body.y1).abs() < 0.5,
                "after {length} characters it ends the text's last row, which has room"
            );
        }
    }
    assert!(
        moved > 0 && wrapped > 0,
        "premise: some length leaves too little room for it ({moved}), and some wraps ({wrapped})"
    );
}

/// One frame of `panel` over `lines` through `show_with_menu`, the line at index 1 alone
/// given a menu, holding the label "Item": what the panel returned and the frame's nodes.
fn with_item_menu(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
    events: Vec<egui::Event>,
) -> (LogResponse, Vec<accesskit::Node>) {
    let mut response = LogResponse::default();
    let nodes = window.frame(events, |ui| {
        response = panel.show_with_menu(ui, lines, &mut |index, line| {
            if index == 1 {
                crate::widgets::context_menu(line, |ui| ui.label("Item"));
            }
        });
    });
    (response, nodes)
}

/// A right-click at `at` through `with_item_menu`: press, then release, whose response it
/// returns, and the frame after, whose nodes it returns.
fn right_click(
    window: &mut Headless,
    panel: &mut LogPanel,
    lines: &[LogLine],
    at: egui::Pos2,
) -> (LogResponse, Vec<accesskit::Node>) {
    let secondary = egui::PointerButton::Secondary;
    with_item_menu(window, panel, lines, button_at(at, secondary, true));
    let (released, _) = with_item_menu(window, panel, lines, button_at(at, secondary, false));
    let (_, nodes) = with_item_menu(window, panel, lines, Vec::new());
    (released, nodes)
}

#[test]
fn a_right_click_opens_the_menu_given_for_the_line_s_index_in_the_log() {
    // A Warning, then two Errors: the Errors chip hides the Warning, so the first line
    // drawn is the log's line 1, the one given a menu.
    let lines = vec![
        LogLine::plain(Severity::Warning, "a warning line"),
        LogLine::plain(Severity::Error, "the first error line"),
        LogLine::plain(Severity::Error, "the second error line"),
    ];
    for (text, menu) in [
        ("the first error line", true),
        ("the second error line", false),
    ] {
        let (mut panel, mut window) = test_log();
        let nodes = window.idle(&mut panel, &lines);
        let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "Errors"));
        assert!(
            !shows(&nodes, "a warning line"),
            "premise: the Warning is hidden"
        );
        let at = on_line_text(&nodes, text);
        let (_, nodes) = right_click(&mut window, &mut panel, &lines, at);
        assert_eq!(shows(&nodes, "Item"), menu, "the menu on {text:?}");
    }
}

#[test]
fn a_right_click_on_a_line_s_links_opens_the_line_s_menu() {
    let mut lines = three_lines();
    lines[1].link = Some(end_link());
    for link in ["player_unlisted", end_link().label] {
        let (mut panel, mut window) = test_log();
        let at = centre(entry(&window.idle(&mut panel, &lines), link));
        let (released, nodes) = right_click(&mut window, &mut panel, &lines, at);
        assert!(shows(&nodes, "Item"), "a right-click on {link}");
        assert_eq!(released.link, None, "and no click on it");
    }
}

#[test]
fn a_right_click_on_a_line_is_not_its_click() {
    let lines = three_lines();
    let (mut panel, mut window) = test_log();
    let at = right_of_second_line(&window.idle(&mut panel, &lines));
    let (released, nodes) = right_click(&mut window, &mut panel, &lines, at);
    assert!(
        shows(&nodes, "Item"),
        "premise: the right-click opened the line's menu"
    );
    assert_eq!(released.clicked, None);
}

/// The text painted last frame whose whole text is `text`.
fn painted(window: &Headless, text: &str) -> egui::epaint::TextShape {
    window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no painted text {text:?}"))
}

// ST-LOG-05
#[test]
fn a_long_line_wraps_under_the_text_after_its_head() {
    // Eight folders deep, the path alone is far wider than the 800-point window.
    let path = (1..=8)
        .map(|n| format!("Folder {n} of a deep export"))
        .collect::<Vec<_>>()
        .join("/");
    let finding = LogLine::finding(
        Some("/aco/"),
        &unlisted(Severity::Error, folder_of_export_1(&path), &[]),
    );
    let no_export = LogLine::finding(
        None,
        &unlisted(Severity::Warning, folder_of_export_1(&path), &[]),
    );
    let after_code = format!(" at {path}");
    let plain = LogLine::plain(Severity::Info, path.replace('/', " and "));
    for (line, wrapped) in [
        (&finding, &after_code),
        (&no_export, &after_code),
        (&plain, &plain.body),
    ] {
        let (mut panel, mut window) = test_log();
        // A short line after the long one, which must stand below the long
        // one's last wrapped row.
        let lines = [line.clone(), LogLine::plain(Severity::Info, "next")];
        let nodes = window.idle(&mut panel, &lines);
        let head = bounds(&nodes, &line.head);
        // The body's left: the code's link on a finding, the text right after the
        // head on a codeless line.
        let body_left = match &line.code {
            Some(code) => {
                let link = entry(&nodes, &code.code)
                    .bounds()
                    .expect("the link's bounds");
                assert_eq!(
                    (link.y0, link.y1),
                    (head.y0, head.y1),
                    "the code stands on the head's text row"
                );
                assert!(
                    (link.x0 - head.x1).abs() < 0.5,
                    "{:?}: the code's link starts at the head's right {}, not at {}",
                    line.head,
                    head.x1,
                    link.x0
                );
                link.x0
            }
            None => head.x1,
        };
        assert!(
            body_left > head.x0 + 40.0,
            "premise: the body starts well right of the head's left"
        );
        let text = painted(&window, wrapped);
        let row_lefts: Vec<f32> = text
            .galley
            .rows
            .iter()
            .map(|row| text.pos.x + row.rect_without_leading_space().min.x)
            .collect();
        assert!(
            row_lefts.len() >= 3,
            "the line wraps to at least three rows: {:?}",
            line.head
        );
        if let Some(code) = &line.code {
            // The text after the code starts at the link's right: the wrapped
            // galley spans from the body's left, so its first row's left is the
            // first glyph's (the leading space's), not the row rect's left.
            let link_x1 = entry(&nodes, &code.code)
                .bounds()
                .expect("the link's bounds")
                .x1;
            let first_row_left = text.pos.x + text.galley.rows[0].glyphs[0].pos.x;
            assert!(
                (f64::from(first_row_left) - link_x1).abs() < 0.5,
                "{:?}: the text after the code starts at the link's right {link_x1}, not at {}",
                line.head,
                first_row_left
            );
            // A click on the wrapped line's code link asks for the help, and is
            // not the line's click.
            let at = centre(entry(&nodes, &code.code));
            let [_, released] = click_respond(&mut window, &mut panel, &lines, at);
            assert_eq!(
                released.help.as_ref().map(|help| help.code.as_ref()),
                Some(code.code.as_ref()),
                "the click on the code's link asks the help"
            );
            assert_eq!(released.clicked, None, "the link's click is not the line's");
        }
        for (row, left) in row_lefts[1..].iter().enumerate() {
            assert!(
                (*left - body_left as f32).abs() < 0.5,
                "{:?}: row {} starts at the body's left {body_left}, not at {}",
                line.head,
                row + 2,
                left
            );
        }
        // The body's right edge is the well's painted rectangle less its stroke
        // and its 6-point margin: a vertical ScrollArea clips only the scroll
        // direction, so the painted clip reaches the dock's edge and cannot be
        // the bound.
        let visuals = window.ctx.global_style().visuals.clone();
        let well = wells(&window.shapes, &visuals)
            .into_iter()
            .find(|well| well.contains(text.pos))
            .expect("the well under the long line");
        let body_right = well.max.x - visuals.window_stroke().width - 6.0;
        let right = text.pos.x + text.galley.rect.max.x;
        assert!(
            right <= body_right,
            "{:?}: nothing lies past the log body's right margin: {right} > {body_right}",
            line.head
        );
        // The next line's head top stands at or below the long line's last
        // row's bottom; a long line allocated one row of height would overlap it.
        let bottom = text.pos.y + text.galley.rect.max.y;
        let next_top = nodes
            .iter()
            .filter(|node| node.value() == Some("Info - "))
            .filter_map(|node| node.bounds())
            .map(|rect| rect.y0)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            next_top >= f64::from(bottom) - 0.5,
            "{:?}: the next line stands below the wrapped rows: top {next_top}, bottom {bottom}",
            line.head
        );
    }
}

#[test]
fn the_lines_stand_one_monospace_row_apart() {
    let lines = [
        LogLine::plain(Severity::Info, "the first line"),
        LogLine::plain(Severity::Info, "the second line"),
    ];
    let (mut panel, mut window) = test_log();
    let mut row = 0.0;
    let nodes = window.frame(Vec::new(), |ui| {
        row = ui.text_style_height(&egui::TextStyle::Monospace);
        panel.show(ui, &lines);
    });
    let pitch = bounds(&nodes, "the second line").y0 - bounds(&nodes, "the first line").y0;
    assert!(
        (pitch - f64::from(row)).abs() < 0.5,
        "the second line's top stands {pitch} below the first's, not one row ({row})"
    );
}

/// The chevron's tooltips name the dock's noun (`BottomDock::new`'s third
/// argument): `the log` on the log panel, and a title whose own lowercase
/// would garble ("the live aatf") carries its own noun phrase instead. The
/// tooltip's text lands on the widget's accesskit description.
#[test]
fn the_chevrons_tooltip_names_the_docks_noun() {
    let lines = plain_lines(5);
    let (mut panel, mut window) = test_log();
    let nodes = window.idle(&mut panel, &lines);
    assert_eq!(entry(&nodes, "▾").description(), Some("Collapse the log"));
    let nodes = click(&mut window, &mut panel, &lines, entry(&nodes, "▾"));
    let nodes = if nodes.iter().any(|node| node.label() == Some("▸")) {
        nodes
    } else {
        // The collapsed chevron draws on the frame after the click's.
        window.idle(&mut panel, &lines)
    };
    assert_eq!(entry(&nodes, "▸").description(), Some("Expand the log"));

    // A dock whose title is not its noun.
    let mut dock = BottomDock::new(egui::Id::unique("live"), "Live AATF", "Live AATF", 150.0);
    let mut draw = |events: Vec<egui::Event>| {
        window.frame(events, |ui| {
            dock.show(ui, |_| {}, |_| {});
        })
    };
    let nodes = draw(Vec::new());
    assert_eq!(entry(&nodes, "▾").description(), Some("Collapse Live AATF"));
    let at = centre(entry(&nodes, "▾"));
    let [press, release] = click_at(at);
    draw(press);
    let nodes = draw(release);
    let nodes = if nodes.iter().any(|node| node.label() == Some("▸")) {
        nodes
    } else {
        draw(Vec::new())
    };
    assert_eq!(entry(&nodes, "▸").description(), Some("Expand Live AATF"));
}

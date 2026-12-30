use std::fs;
use std::time::Duration;

use egui::accesskit::Role;
use pes_version::PesVersion;

use crate::shell::StudioApp;
use crate::shell::test_harness::*;
use crate::status::{ActionEffect, Notice, NoticeAction, NoticeKind, ShellCondition};

mod left_slot;

/// The `Label` nodes' texts drawn inside the bottom 24 px of the 800x600 screen (a
/// `RichText` label also leaves a `TextRun` child, so `Label` alone is counted).
fn bottom_texts(nodes: &[egui::accesskit::Node]) -> Vec<&str> {
    texts_below(nodes, 576.0)
}

/// The `Label` nodes' texts drawn at or below `y` on the frame's screen.
fn texts_below(nodes: &[egui::accesskit::Node], y: f64) -> Vec<&str> {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter(|node| node.bounds().is_some_and(|bounds| bounds.y0 >= y))
        .filter_map(|node| node.value())
        .collect()
}

/// The `Button` nodes' labels drawn at or below `y` on the frame's screen.
fn buttons_below(nodes: &[egui::accesskit::Node], y: f64) -> Vec<&str> {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button)
        .filter(|node| node.bounds().is_some_and(|bounds| bounds.y0 >= y))
        .filter_map(|node| node.label())
        .collect()
}

/// The left slot's right edge: the version label's right side (no condition is
/// raised in these tests, so the version is the slot's last entry).
fn left_slot_right(nodes: &[egui::accesskit::Node]) -> f64 {
    let version = crate::shell::version_label();
    nodes
        .iter()
        .find(|node| node.value() == Some(version.as_str()))
        .expect("the version label is drawn")
        .bounds()
        .unwrap()
        .x1
}

/// One frame's input reporting a window `size` zoom-1 points big on a
/// `monitor`-point monitor, `maximized` or not: the screen and inner rects
/// are `size`, the outer `size` plus (16, 39) of decorations, and the
/// inner is inset by the 8-wide border and 31-tall title bar.
fn placed_input(
    outer_min: egui::Pos2,
    size: egui::Vec2,
    monitor: egui::Vec2,
    maximized: bool,
) -> egui::RawInput {
    placed_input_zoomed(outer_min, size, monitor, maximized, 1.0)
}

/// `placed_input` for a pass running at `zoom`: egui-winit reports the
/// monitor, the rects and the positions in the zoomed points, so every
/// zoom-1 value is divided by `zoom`.
fn placed_input_zoomed(
    outer_min: egui::Pos2,
    size: egui::Vec2,
    monitor: egui::Vec2,
    maximized: bool,
    zoom: f32,
) -> egui::RawInput {
    let mut input = raw_input(Vec::new(), true, None, None);
    input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size / zoom));
    let info = input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("`RawInput::default` carries the root viewport");
    info.monitor_size = Some(monitor / zoom);
    info.outer_rect =
        Some(egui::Rect::from_min_size(outer_min, size + egui::vec2(16.0, 39.0)) / zoom);
    info.inner_rect =
        Some(egui::Rect::from_min_size(outer_min + egui::vec2(8.0, 31.0), size) / zoom);
    info.maximized = Some(maximized);
    input
}

/// Frames of a window `size` zoom-1 points big on `monitor` until the
/// shell's width zoom lands, bounded: the first frame reports at zoom 1
/// and queues it, the next runs at `zoom`'s points.
fn land_zoom(
    ctx: &egui::Context,
    app: &mut StudioApp,
    size: egui::Vec2,
    monitor: egui::Vec2,
    maximized: bool,
) {
    let zoom = size.x / crate::shell::window_size::DEFAULT_SIZE.x;
    run_frame(
        ctx,
        app,
        placed_input_zoomed(egui::Pos2::ZERO, size, monitor, maximized, 1.0),
    );
    for _ in 0..10 {
        run_frame(
            ctx,
            app,
            placed_input_zoomed(egui::Pos2::ZERO, size, monitor, maximized, zoom),
        );
        if ctx.zoom_factor() == zoom {
            return;
        }
    }
    panic!("the width zoom did not land at {zoom}");
}

/// Whether `input`'s frame draws the Reset window button, on a fresh
/// context so each case stands at zoom 1.
fn draws_reset(app: &mut StudioApp, input: egui::RawInput) -> bool {
    has_label(
        &run_frame(&test_context(), app, input).nodes,
        "Reset window",
    )
}

/// The frame's commands to the window's place: size, position and
/// maximize, the list the Reset window click produces.
fn place_commands(output: &FrameOutput) -> Vec<egui::ViewportCommand> {
    output
        .commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                egui::ViewportCommand::InnerSize(_)
                    | egui::ViewportCommand::OuterPosition(_)
                    | egui::ViewportCommand::Maximized(_)
            )
        })
        .cloned()
        .collect()
}

/// The "ready" notice whose "Go" action switches to tool `b`, built once
/// for the three tests that draw the middle slot's group.
fn ready_notice() -> Notice {
    Notice {
        text: "ready".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Go".to_owned(),
            effect: ActionEffect::SwitchTool("b".to_owned()),
        }),
    }
}

// ST-BAR-01
#[test]
fn an_empty_bar_on_a_maximized_window_shows_the_version_and_reset_window() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    let nodes = run_frame(
        &egui_ctx,
        &mut app,
        placed_input(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1041.0),
            egui::vec2(1920.0, 1080.0),
            true,
        ),
    )
    .nodes;
    let version = crate::shell::version_label();
    // The bar's strip is the bottom 24 points of the 1041-point screen.
    assert_eq!(
        texts_below(&nodes, 1017.0),
        [version.as_str()],
        "the bar's only text is the version"
    );
    // `texts_below` keeps only nodes carrying a value, so an empty label the
    // right slot might add would slip past it: count the `Label` nodes
    // themselves, valueless ones included.
    let labels = nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter(|node| node.bounds().is_some_and(|bounds| bounds.y0 >= 1017.0))
        .count();
    assert_eq!(labels, 1, "the bar's only label is the version's");
    assert_eq!(
        buttons_below(&nodes, 1017.0),
        ["Reset window"],
        "its only button is Reset window"
    );
}

// A monitor too small for the minimum window: the fit asks for less than
// the minimum, which the window cannot go under, so at the minimum the
// click would change nothing and the button is not drawn.
// ST-BAR-06
#[test]
fn the_reset_button_is_not_drawn_at_the_minimum_a_small_monitor_holds_the_window_at() {
    let Shell { mut app, _dir, .. } = shell();
    let small = egui::vec2(800.0, 600.0);
    let minimum = crate::shell::window_size::MIN_SIZE;
    assert!(
        !draws_reset(
            &mut app,
            placed_input(egui::Pos2::ZERO, minimum, small, false)
        ),
        "960 x 600, the minimum, on an 800 x 600 monitor"
    );
    assert!(
        draws_reset(
            &mut app,
            placed_input(egui::Pos2::ZERO, egui::vec2(1100.0, 700.0), small, false)
        ),
        "resized over the minimum on the same monitor: a click brings it back"
    );
}

// ST-BAR-06
#[test]
fn the_reset_button_is_drawn_only_while_the_window_is_off_its_fitted_size() {
    let Shell { mut app, _dir, .. } = shell();
    let fhd = egui::vec2(1920.0, 1080.0);

    assert!(
        !draws_reset(
            &mut app,
            placed_input(egui::Pos2::ZERO, egui::vec2(1280.0, 780.0), fhd, false)
        ),
        "1280 x 780 on a 1920 x 1080 monitor: the fitted design size"
    );
    assert!(
        draws_reset(
            &mut app,
            placed_input(egui::Pos2::ZERO, egui::vec2(1100.0, 780.0), fhd, false)
        ),
        "resized narrower than the design size"
    );
    assert!(
        draws_reset(
            &mut app,
            placed_input(egui::Pos2::ZERO, egui::vec2(1920.0, 1041.0), fhd, true)
        ),
        "maximized"
    );
    assert!(
        !draws_reset(
            &mut app,
            placed_input(
                egui::pos2(400.0, 200.0),
                egui::vec2(1280.0, 780.0),
                fhd,
                false
            )
        ),
        "moved at the design size: the position does not count"
    );
    // A monitor too narrow for the decorated design width fits the window
    // to 1184 x 780, under the design width so at zoom < 1: at that fit
    // the button is not drawn either.
    assert!(
        !draws_reset(
            &mut app,
            placed_input(
                egui::Pos2::ZERO,
                egui::vec2(1184.0, 780.0),
                egui::vec2(1200.0, 2000.0),
                false
            )
        ),
        "at the fit on a narrow monitor, where the zoom is under 1"
    );

    // The same windows on the passes where the width zoom has landed:
    // the viewport info in the zoom's points. The 1100-wide window is
    // off the fit at every zoom; the narrow-monitor fit is its size at
    // zoom 1, drawn or not by the same rule.
    let egui_ctx = test_context();
    land_zoom(&egui_ctx, &mut app, egui::vec2(1100.0, 780.0), fhd, false);
    assert!(
        has_label(
            &run_frame(
                &egui_ctx,
                &mut app,
                placed_input_zoomed(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 780.0),
                    fhd,
                    false,
                    1100.0 / 1280.0,
                ),
            )
            .nodes,
            "Reset window"
        ),
        "resized under the width zoom"
    );
    let egui_ctx = test_context();
    land_zoom(
        &egui_ctx,
        &mut app,
        egui::vec2(1184.0, 780.0),
        egui::vec2(1200.0, 2000.0),
        false,
    );
    assert!(
        !has_label(
            &run_frame(
                &egui_ctx,
                &mut app,
                placed_input_zoomed(
                    egui::Pos2::ZERO,
                    egui::vec2(1184.0, 780.0),
                    egui::vec2(1200.0, 2000.0),
                    false,
                    1184.0 / 1280.0,
                ),
            )
            .nodes,
            "Reset window"
        ),
        "at the narrow monitor's fit, in its zoom's points"
    );

    // A frame reporting a monitor but no window size, and one reporting
    // neither, leave no evidence the window is off its size.
    let mut no_size = raw_input(Vec::new(), true, None, None);
    no_size
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("`RawInput::default` carries the root viewport")
        .monitor_size = Some(fhd);
    assert!(
        !draws_reset(&mut app, no_size),
        "a monitor but no reported size"
    );
    assert!(
        !draws_reset(&mut app, raw_input(Vec::new(), true, None, None)),
        "neither reported"
    );
}

// ST-BAR-06
#[test]
fn the_reset_button_returns_when_the_window_is_maximized_again() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    let monitor = egui::vec2(1920.0, 1080.0);
    let maximized = || placed_input(egui::Pos2::ZERO, egui::vec2(1920.0, 1041.0), monitor, true);

    let nodes = run_frame(&egui_ctx, &mut app, maximized()).nodes;
    assert!(
        has_label(&nodes, "Reset window"),
        "maximized: the button is drawn"
    );
    let button = entry(&nodes, "Reset window");
    let mut press = maximized();
    press.events = pointer(button, true);
    run_frame(&egui_ctx, &mut app, press);
    let mut release = maximized();
    release.events = pointer(button, false);
    let out = run_frame(&egui_ctx, &mut app, release);
    assert!(
        !place_commands(&out).is_empty(),
        "premise: the click asked for the fit"
    );

    // The window follows the click: restored at its fit it draws no button.
    let restored = placed_input(egui::Pos2::ZERO, egui::vec2(1280.0, 780.0), monitor, false);
    let nodes = run_frame(&egui_ctx, &mut app, restored).nodes;
    assert!(!has_label(&nodes, "Reset window"), "at the fit: no button");

    // Maximized again it is a window the click was never tried at, so the
    // button is drawn again.
    let nodes = run_frame(&egui_ctx, &mut app, maximized()).nodes;
    assert!(
        has_label(&nodes, "Reset window"),
        "maximized again: the button is drawn"
    );
}

// A window manager can refuse the size a reset asks for (a dock and a top
// bar leave less than the monitor): the window stays as it was, so the
// button goes after a click that changed nothing, and comes back once the
// window's size changes. The tried window is keyed by its size in points,
// which the third row's held window and its destination share. That needs
// no key in pixels: the zoom lands a frame after the size, and that frame
// reads as another window, which forgets the try.
// ST-BAR-06
#[test]
fn the_reset_button_goes_after_a_click_the_window_did_not_follow() {
    // Each row: the monitor, the held window's pixels and zoom, and the
    // destination's pixels and zoom, every window unmaximized.
    let rows = [
        // Held at 1280 x 700 where the fit on this monitor is 1264 x 720.
        (
            egui::vec2(1280.0, 800.0),
            (egui::vec2(1280.0, 700.0), 1.0),
            (egui::vec2(1300.0, 700.0), 1.0),
        ),
        // Held at 1024 x 640 pixels, where the width zoom is 0.8.
        (
            egui::vec2(1920.0, 1080.0),
            (egui::vec2(1024.0, 640.0), 0.8),
            (egui::vec2(1600.0, 1000.0), 1.0),
        ),
        // The same held window; a destination as wide as its points.
        (
            egui::vec2(1920.0, 1080.0),
            (egui::vec2(1024.0, 640.0), 0.8),
            (egui::vec2(1280.0, 800.0), 1.0),
        ),
    ];
    for (index, (monitor, (held_size, held_zoom), (dest_size, dest_zoom))) in
        rows.into_iter().enumerate()
    {
        let Shell { mut app, _dir, .. } = shell();
        let egui_ctx = test_context();
        land_zoom(&egui_ctx, &mut app, held_size, monitor, false);
        let held = |events: Vec<egui::Event>| {
            let mut input =
                placed_input_zoomed(egui::Pos2::ZERO, held_size, monitor, false, held_zoom);
            input.events = events;
            input
        };
        let out = run_frame(&egui_ctx, &mut app, held(Vec::new()));
        let nodes = &out.nodes;
        assert!(
            has_label(nodes, "Reset window"),
            "row {index}: the held window draws the button"
        );
        let button = entry(nodes, "Reset window");
        if index == 0 {
            // At rest the Reset window button paints no frame of its own, so
            // the bar shows only its text: a framed button would paint the
            // theme's resting fill over its bounds.
            let bounds = button.bounds().expect("the button is drawn");
            assert!(
                !filled_at(&out, bounds),
                "row {index}: the resting Reset window button paints no filled frame: {bounds:?}"
            );
        }
        run_frame(&egui_ctx, &mut app, held(pointer(button, true)));
        let out = run_frame(&egui_ctx, &mut app, held(pointer(button, false)));
        assert!(
            !place_commands(&out).is_empty(),
            "row {index}: premise: the click asked for the fit"
        );

        let nodes = run_frame(&egui_ctx, &mut app, held(Vec::new())).nodes;
        assert!(
            !has_label(&nodes, "Reset window"),
            "row {index}: the window stayed as it was: another click would change nothing"
        );

        // The destination's frames, each reported at the zoom its pass runs
        // at, until the zoom lands, then two more.
        let dest = || {
            placed_input_zoomed(
                egui::Pos2::ZERO,
                dest_size,
                monitor,
                false,
                egui_ctx.zoom_factor(),
            )
        };
        let mut nodes = Vec::new();
        for _ in 0..10 {
            nodes = run_frame(&egui_ctx, &mut app, dest()).nodes;
            if egui_ctx.zoom_factor() == dest_zoom {
                break;
            }
        }
        assert_eq!(
            egui_ctx.zoom_factor(),
            dest_zoom,
            "row {index}: premise: the zoom landed"
        );
        for _ in 0..2 {
            nodes = run_frame(&egui_ctx, &mut app, dest()).nodes;
        }
        assert!(
            has_label(&nodes, "Reset window"),
            "row {index}: resized by hand: the button is back"
        );
    }
}

// ST-BAR-05
#[test]
fn clicking_reset_window_restores_then_fits_and_centres_the_window() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    let maximized = || {
        placed_input(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1041.0),
            egui::vec2(1920.0, 1080.0),
            true,
        )
    };

    let nodes = run_frame(&egui_ctx, &mut app, maximized()).nodes;
    let button = entry(&nodes, "Reset window");
    // The press and release frames report the same maximized window; the
    // click lands on the release frame, so its output holds the commands.
    let mut press = maximized();
    press.events = pointer(button, true);
    run_frame(&egui_ctx, &mut app, press);
    let mut release = maximized();
    release.events = pointer(button, false);
    let out = run_frame(&egui_ctx, &mut app, release);

    assert_eq!(
        place_commands(&out),
        [
            egui::ViewportCommand::Maximized(false),
            egui::ViewportCommand::InnerSize(egui::vec2(1280.0, 780.0)),
            egui::ViewportCommand::OuterPosition(egui::pos2(312.0, 130.5)),
        ],
        "restored first, then the fit centring the window on its monitor"
    );
}

/// Whether `out` paints the hover fill, with no edge, over `rect` alone.
fn lit(egui_ctx: &egui::Context, out: &FrameOutput, rect: egui::Rect) -> bool {
    let hover = egui_ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
    let lit: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == hover => Some(shape),
            _ => None,
        })
        .collect();
    matches!(lit[..], [shape] if shape.stroke.is_empty()
        && shape.rect.contains(rect.center())
        && (shape.rect.width() - rect.width()).abs() < 1.0)
}

// The drafts' frameless buttons light up under the pointer.
#[test]
fn the_dismiss_x_and_reset_window_light_up_under_the_pointer() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    ctx.notify(ready_notice());
    let input = |events: Vec<egui::Event>| {
        let mut input = placed_input(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 1041.0),
            egui::vec2(1920.0, 1080.0),
            true,
        );
        input.events = events;
        input
    };
    run_frame(&egui_ctx, &mut app, input(Vec::new()));
    for label in ["Dismiss", "Reset window"] {
        let out = run_frame(
            &egui_ctx,
            &mut app,
            input(vec![egui::Event::PointerMoved(egui::pos2(640.0, 300.0))]),
        );
        let bounds = entry(&out.nodes, label).bounds().unwrap();
        let rect = egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        );
        let out = run_frame(&egui_ctx, &mut app, input(Vec::new()));
        assert!(!lit(&egui_ctx, &out, rect), "{label} at rest");
        for _ in 0..2 {
            let over = vec![egui::Event::PointerMoved(rect.center())];
            run_frame(&egui_ctx, &mut app, input(over));
        }
        let out = run_frame(&egui_ctx, &mut app, input(Vec::new()));
        assert!(lit(&egui_ctx, &out, rect), "{label} under the pointer");
    }
}

// ST-BAR-05
#[test]
fn clicking_reset_window_under_the_width_zoom_fits_at_zoom_one_points() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    let monitor = egui::vec2(1920.0, 1080.0);
    let size = egui::vec2(1100.0, 780.0);
    let zoom = size.x / crate::shell::window_size::DEFAULT_SIZE.x;
    let input = |events: Vec<egui::Event>| {
        let mut input = placed_input_zoomed(egui::Pos2::ZERO, size, monitor, false, zoom);
        input.events = events;
        input
    };

    land_zoom(&egui_ctx, &mut app, size, monitor, false);
    let nodes = run_frame(&egui_ctx, &mut app, input(Vec::new())).nodes;
    let button = entry(&nodes, "Reset window");
    run_frame(&egui_ctx, &mut app, input(pointer(button, true)));
    let out = run_frame(&egui_ctx, &mut app, input(pointer(button, false)));

    // The fit worked at zoom 1: 1280 x 780 centred on the 1920 x 1080
    // monitor less the (16, 39) decorations; the commands take the
    // zoom's points, so each is the zoom-1 answer over it.
    let expected_size = egui::vec2(1280.0, 780.0) / zoom;
    let expected_position = egui::pos2(312.0, 130.5) / zoom;
    let commands = place_commands(&out);
    assert!(
        commands
            .iter()
            .all(|command| !matches!(command, egui::ViewportCommand::Maximized(_))),
        "no Maximized on a window that was not maximized: {commands:?}"
    );
    for (command, expected) in [
        (
            commands.iter().find_map(|command| match command {
                egui::ViewportCommand::InnerSize(size) => Some(*size),
                _ => None,
            }),
            expected_size,
        ),
        (
            commands.iter().find_map(|command| match command {
                egui::ViewportCommand::OuterPosition(position) => Some(position.to_vec2()),
                _ => None,
            }),
            expected_position.to_vec2(),
        ),
    ] {
        let got = command.unwrap_or_else(|| panic!("a command is missing: {commands:?}"));
        assert!(
            (got - expected).abs().max_elem() <= 0.01,
            "{got:?} vs {expected:?} in the zoom's points"
        );
    }
}

/// The frame's `Shape::Text` carrying exactly `text` painted inside the
/// bottom 24 px of the 800x600 screen (the status bar's row).
fn bar_text_shape<'a>(out: &'a FrameOutput, text: &str) -> Option<&'a egui::epaint::TextShape> {
    out.shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .find(|shape| shape.galley.text() == text && shape.pos.y >= 576.0)
}

// ST-BAR-02
#[test]
fn the_right_slot_shows_the_other_tools_activities_not_the_active_ones() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();

    calls[1].set_activity("B", Some((12, 48)), Duration::from_secs(72));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let activity = nodes
        .iter()
        .find(|node| node.value() == Some("B · 12/48 · 01:12"))
        .expect("the second tool's activity is drawn");
    let bounds = activity.bounds().unwrap();
    assert!(
        bounds.x0 >= 1600.0 / 3.0,
        "the activity sits in the right slot: {bounds:?}"
    );

    // With the second tool active its activity leaves the slot.
    ctx.switch_to_tool("b");
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        !has_text(&nodes, "B · 12/48 · 01:12"),
        "the active tool's activity is its own view's, not the bar's"
    );
}

// ST-BAR-03
#[test]
fn a_notice_that_shows_a_tool_leaves_once_that_tool_is_shown() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    ctx.switch_to_tool("b");
    frame(&egui_ctx, &mut app, Vec::new(), true);
    ctx.notify(ready_notice());
    ctx.switch_to_tool("a");
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert_eq!(app.active, 0, "premise: the other tool is shown");
    assert!(
        has_text(&nodes, "ready"),
        "a switch to another tool keeps it"
    );
    ctx.switch_to_tool("b");
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(!has_text(&nodes, "ready"), "its Go has nothing left to do");

    ctx.notify(ready_notice());
    let out = frame(&egui_ctx, &mut app, Vec::new(), false);
    assert!(
        !has_text(&out.nodes, "ready"),
        "nor has the Go of one that comes once the tool is shown"
    );
    let title = titles(&out).join("");
    assert!(title.contains("ready"), "the title says it: {title}");
}

// ST-BAR-10
#[test]
fn a_notice_that_a_tool_opens_something_for_stays_while_it_is_shown_and_tells_it_once() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    let follows = || [calls[0].follows(), calls[1].follows()];
    // From another tool's view, then with the tool already shown.
    for (shown, followed) in [("a", 1), ("b", 2)] {
        ctx.switch_to_tool(shown);
        ctx.notify(Notice {
            action: Some(NoticeAction {
                label: "Show".to_owned(),
                effect: ActionEffect::ShowInTool("b".to_owned()),
            }),
            ..ready_notice()
        });
        frame(&egui_ctx, &mut app, Vec::new(), true);
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        assert!(has_text(&nodes, "ready"), "{shown} shown: the notice stays");
        click(&egui_ctx, &mut app, entry(&nodes, "Show"));
        assert_eq!(app.active, 1, "{shown} shown before");
        assert_eq!(follows(), [0, followed], "{shown} shown before");
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        assert!(!has_text(&nodes, "ready"), "the click emptied the slot");
    }

    // A notice that only switches tells the tool nothing.
    ctx.switch_to_tool("a");
    ctx.notify(ready_notice());
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Go"));
    assert_eq!((app.active, follows()), (1, [0, 2]));
}

// ST-BAR-03
#[test]
fn a_notice_with_an_action_stays_a_plain_one_leaves_and_a_newer_replaces() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    // The sidebar's poll would ask for its own repaint to the same deadline and mask the
    // notice's; spending the once-per-life auto-switch leaves the expiry the only
    // requester the delay assertion sees.
    app.sidebar.auto_switch_used = true;
    let egui_ctx = test_context();

    // A no-action notice is drawn at t = 1 s and gone at t = 6.1 s.
    ctx.notify(Notice {
        text: "first".to_owned(),
        kind: NoticeKind::Info,
        action: None,
    });
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(1.0)).nodes;
    assert!(has_text(&nodes, "first"), "the notice is drawn");
    // While the notice is up the expiry asks for the repaint that removes it: at t = 3 s
    // three of its five seconds are left (egui trims the request by the predicted frame
    // time, so the bound is a hair under). The t = 2 s frame is not read: the first
    // frame's own request (the window's theme sync) is still settling there.
    frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(2.0));
    let out = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(3.0));
    let delay = out.repaint_delay.as_secs_f64();
    assert!(
        (2.9..=3.0).contains(&delay),
        "the expiry asks for a repaint at the notice's deadline, got {delay} s"
    );
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(5.9)).nodes;
    assert!(
        has_text(&nodes, "first"),
        "still drawn 0.1 s short of the deadline"
    );
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(6.1)).nodes;
    assert!(
        !has_text(&nodes, "first"),
        "a notice without an action leaves after 5 s"
    );

    // A later notice replaces the earlier one.
    ctx.notify(Notice {
        text: "second".to_owned(),
        kind: NoticeKind::Info,
        action: None,
    });
    frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(7.0));
    ctx.notify(Notice {
        text: "third".to_owned(),
        kind: NoticeKind::Info,
        action: None,
    });
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(8.0)).nodes;
    assert!(has_text(&nodes, "third"), "the newer notice shows");
    assert!(!has_text(&nodes, "second"), "the earlier one is replaced");

    // A notice with an action stays past 5 s; clicking the action applies it and
    // empties the slot.
    ctx.notify(ready_notice());
    let out = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(14.0));
    let nodes = &out.nodes;
    assert!(has_text(nodes, "ready"));
    entry(nodes, "Go");

    // The middle slot shows the group — text, action, dismiss — centred in
    // the space the sides leave: the left slot's right edge plus item
    // spacing to the bar's right margin, with no activity up.
    let text = bar_text_shape(&out, "ready").expect("the notice text is painted");
    let spacing = f64::from(egui_ctx.global_style().spacing.item_spacing.x);
    let slot_left = left_slot_right(nodes) + spacing;
    let slot_right = 800.0 - 8.0;
    let dismiss = entry(nodes, "Dismiss").bounds().unwrap();
    let centre = (f64::from(text.pos.x) + dismiss.x1) / 2.0;
    assert!(
        (centre - (slot_left + slot_right) / 2.0).abs() <= 4.0,
        "the notice group centres in the space the sides leave {slot_left}..{slot_right}, centre at {centre}"
    );
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(20.0)).nodes;
    assert!(
        has_text(&nodes, "ready"),
        "an action notice does not expire"
    );
    click(&egui_ctx, &mut app, entry(&nodes, "Go"));
    assert_eq!(app.active, 1, "the SwitchTool effect applied");
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(21.0)).nodes;
    assert!(!has_text(&nodes, "ready"), "the click emptied the slot");

    // The dismiss button empties the slot without applying anything.
    ctx.notify(Notice {
        text: "dismiss me".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Go".to_owned(),
            effect: ActionEffect::SwitchTool("a".to_owned()),
        }),
    });
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(22.0)).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Dismiss"));
    assert_eq!(app.active, 1, "dismiss applies nothing");
    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(23.0)).nodes;
    assert!(!has_text(&nodes, "dismiss me"), "dismissed");
}

// A click in the left slot is not the notice's: the update entry's Details
// applies its own effect and the standing notice is left alone.
#[cfg(not(target_arch = "wasm32"))]
// ST-BAR-03
#[test]
fn a_click_on_the_left_slots_update_entry_keeps_the_notice() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    app.status_bar.set_condition(
        ShellCondition::UpdateAvailable {
            version: "0.0.2".to_owned(),
        },
        true,
    );
    ctx.notify(Notice {
        text: "standing".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Go".to_owned(),
            effect: ActionEffect::SwitchTool("b".to_owned()),
        }),
    });

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Details"));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        has_text(&nodes, "standing"),
        "the left slot's click leaves the notice"
    );

    click(&egui_ctx, &mut app, entry(&nodes, "Go"));
    assert_eq!(app.active, 1, "the notice's own action still applies");
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        !has_text(&nodes, "standing"),
        "the notice's own action still dismisses it"
    );
}

// ST-BAR-03
#[test]
fn a_notice_too_long_for_the_middle_slot_truncates_its_text_and_the_group_fills_the_slot() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    ctx.notify(Notice {
            text: "Although the sidebar is set to PES 2019, this save is from PES 2021, so the editor will keep treating it as a PES 2021 save."
                .to_owned(),
            kind: NoticeKind::Warning,
            action: Some(NoticeAction {
                label: "Go".to_owned(),
                effect: ActionEffect::SwitchTool("b".to_owned()),
            }),
        });
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    // The middle slot is what the sides leave: the left slot's right edge
    // plus item spacing to the bar's right margin (800 less its 8 px side
    // margin, `shell::mod`), with no activity up.
    let spacing = f64::from(egui_ctx.global_style().spacing.item_spacing.x);
    let slot_left = left_slot_right(&nodes) + spacing;
    let slot_right = 800.0 - 8.0;
    let text = nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label && node.value().is_some_and(|v| v.starts_with("Although"))
        })
        .expect("the notice's label")
        .bounds()
        .unwrap();
    let dismiss = entry(&nodes, "Dismiss").bounds().unwrap();
    // The text is cut to what the action and the X leave, so the group spans the slot
    // edge to edge, neither overflowing it nor leaving it half empty.
    assert!(
        (text.x0 - slot_left).abs() <= 1.0 && (dismiss.x1 - slot_right).abs() <= 1.0,
        "the group spans the slot {slot_left}..{slot_right}: text from {}, X to {}",
        text.x0,
        dismiss.x1
    );
}

// ST-BAR-03
#[test]
fn a_cut_text_shows_whole_in_its_tooltip_once_and_a_whole_one_has_none() {
    const CUT_NOTICE: &str = "Although the sidebar is set to PES 2019, this save is from PES 2021, so the editor will keep treating it as a PES 2021 save.";
    const CUT_TOOL: &str = "B and its much longer tool name for the slot cap";
    for (notice, tool, cut) in [(CUT_NOTICE, CUT_TOOL, true), ("ready", "B", false)] {
        let Shell {
            mut app,
            ctx,
            calls,
            _dir,
            ..
        } = shell();
        let egui_ctx = test_context();
        calls[1].set_activity(tool, None, Duration::from_secs(72));
        ctx.notify(Notice {
            text: notice.to_owned(),
            ..ready_notice()
        });
        for text in [notice, &format!("{tool} · 01:12")] {
            // Clock steps age out the tooltip shown for the text before.
            let out = clock_settled(&egui_ctx, &mut app, 0.6);
            let shape = bar_text_shape(&out, text).expect("the text is painted");
            assert_eq!(shape.galley.elided, cut, "the premise: {text:?}");
            frame(
                &egui_ctx,
                &mut app,
                hover(text_node(&out.nodes, text)),
                true,
            );
            let nodes = clock_settled(&egui_ctx, &mut app, 0.6).nodes;
            let labels = nodes
                .iter()
                .filter(|node| node.role() == Role::Label && node.value() == Some(text))
                .count();
            assert_eq!(
                labels,
                if cut { 2 } else { 1 },
                "the bar's own label, and the tooltip's when it is cut: {text:?}"
            );
        }
    }
}

// ST-BAR-03
#[test]
fn a_hundred_character_notice_is_drawn_whole_on_a_1280_point_window() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    const NOTICE_TEXT: &str = "Although the sidebar is set to PES 2019, this save is from PES 2021, so the editor will keep treating it as a PES 2021 save.";
    ctx.notify(Notice {
        text: NOTICE_TEXT.to_owned(),
        kind: NoticeKind::Warning,
        action: Some(NoticeAction {
            label: "Switch to PES 2021".to_owned(),
            effect: ActionEffect::SwitchTool("b".to_owned()),
        }),
    });
    let mut input = raw_input(Vec::new(), true, None, None);
    input.screen_rect = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1280.0, 800.0),
    ));
    let out = run_frame(&egui_ctx, &mut app, input);

    assert!(
        out.nodes
            .iter()
            .any(|node| { node.role() == Role::Label && node.value() == Some(NOTICE_TEXT) }),
        "the notice's label carries the whole text"
    );
    let shape = bar_text_shape(&out, NOTICE_TEXT).expect("the notice text is painted");
    assert!(
        !shape.galley.elided,
        "the painted galley is the notice's whole text, no ellipsis"
    );
}

// ST-BAR-03
#[test]
fn the_activity_ends_at_the_right_margin_and_the_notice_stops_before_it() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    calls[1].set_activity("B", Some((12, 48)), Duration::from_secs(72));
    ctx.notify(Notice {
            text: "Although the sidebar is set to PES 2019, this save is from PES 2021, so the editor will keep treating it as a PES 2021 save.".to_owned(),
            kind: NoticeKind::Warning,
            action: Some(NoticeAction {
                label: "Switch to PES 2021".to_owned(),
                effect: ActionEffect::SwitchTool("b".to_owned()),
            }),
        });
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    let activity = nodes
        .iter()
        .find(|node| node.value() == Some("B · 12/48 · 01:12"))
        .expect("the second tool's activity is drawn")
        .bounds()
        .unwrap();
    assert!(
        (activity.x1 - (800.0 - 8.0)).abs() <= 1.0,
        "the activity's text ends at the bar's right margin: {activity:?}"
    );
    let dismiss = entry(&nodes, "Dismiss").bounds().unwrap();
    assert!(
        dismiss.x1 <= activity.x0,
        "the notice group stops before the activity {activity:?}: {dismiss:?}"
    );
}

// ST-BAR-03's right-slot cap: an activity text wider than a third of
// the bar is drawn in a slot a third of the bar wide, its right edge
// on the bar's (the 800 window's margin holds the bar to 8..792).
#[test]
fn a_wide_activity_is_capped_at_a_third_of_the_bar() {
    let Shell {
        mut app,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    calls[1].set_activity(
        "B and its much longer tool name for the slot cap",
        Some((12, 48)),
        Duration::from_secs(72),
    );
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let bounds = nodes
        .iter()
        .find(|node| {
            node.value()
                .is_some_and(|value| value.starts_with("B and its much longer"))
        })
        .expect("the activity label")
        .bounds()
        .unwrap();
    assert!(
        bounds.x1 - bounds.x0 <= 784.0 / 3.0 + 1.0,
        "the slot is a third of the bar at most ({bounds:?})"
    );
    assert!(
        (bounds.x1 - (800.0 - 8.0)).abs() <= 1.0,
        "its right edge is the bar's right edge ({bounds:?})"
    );
}

// ST-BAR-03's middle slot, beside an activity: the notice's group is
// centred in the space the left and right slots leave (the left
// slot's right edge plus spacing, the right slot's left edge minus
// it).
#[test]
fn the_notice_group_centres_between_the_slots() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    calls[1].set_activity("B", Some((12, 48)), Duration::from_secs(72));
    ctx.notify(ready_notice());
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    let nodes = &out.nodes;

    let activity = nodes
        .iter()
        .find(|node| node.value() == Some("B · 12/48 · 01:12"))
        .expect("the second tool's activity is drawn")
        .bounds()
        .unwrap();
    let text = bar_text_shape(&out, "ready").expect("the notice text is painted");
    let dismiss = entry(nodes, "Dismiss").bounds().unwrap();
    let spacing = f64::from(egui_ctx.global_style().spacing.item_spacing.x);
    let slot_left = left_slot_right(nodes) + spacing;
    let slot_right = activity.x0 - spacing;
    let centre = (f64::from(text.pos.x) + dismiss.x1) / 2.0;
    assert!(
        (centre - (slot_left + slot_right) / 2.0).abs() <= 1.0,
        "the notice group centres in {slot_left}..{slot_right}, centre at {centre}"
    );
}

// ST-BAR-01's left slot centres its content in the bar's height (the
// draft's `.bottom > span` `align-items: center`), not at its top.
#[test]
fn the_version_label_centres_in_the_bars_height() {
    let Shell { mut app, .. } = shell();
    let egui_ctx = test_context();
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    let version = crate::shell::version_label();
    let bounds = nodes
        .iter()
        .find(|node| node.value() == Some(version.as_str()))
        .expect("the version label is drawn")
        .bounds()
        .unwrap();
    // The bar is the 800x600 screen's bottom 24: its centre is 588.
    assert!(
        ((bounds.y0 + bounds.y1) / 2.0 - 588.0).abs() <= 0.5,
        "the version label's box centred in the bar: {bounds:?}"
    );
}

// ST-BAR-02's right slot centres its activity in the bar's height the
// same way: the one slot already drawn centred, so this test is the
// centring checks' control.
// ST-BAR-02
#[test]
fn the_activity_label_centres_in_the_bars_height() {
    let Shell {
        mut app,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    calls[1].set_activity("B", Some((12, 48)), Duration::from_secs(72));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    let bounds = nodes
        .iter()
        .find(|node| node.value() == Some("B · 12/48 · 01:12"))
        .expect("the second tool's activity is drawn")
        .bounds()
        .unwrap();
    assert!(
        ((bounds.y0 + bounds.y1) / 2.0 - 588.0).abs() <= 0.5,
        "the activity's label centred in the bar: {bounds:?}"
    );
}

// ST-BAR-03's middle slot: the notice's row — its text, its action and
// the dismiss X — centres in the bar's height as the side slots' do.
// ST-BAR-03
#[test]
fn the_notice_row_centres_in_the_bars_height() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    ctx.notify(ready_notice());
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    let text = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("ready"))
        .expect("the notice's text label")
        .bounds()
        .unwrap();
    for (what, bounds) in [
        ("the text", text),
        ("the action", entry(&nodes, "Go").bounds().unwrap()),
        ("the dismiss X", entry(&nodes, "Dismiss").bounds().unwrap()),
    ] {
        assert!(
            ((bounds.y0 + bounds.y1) / 2.0 - 588.0).abs() <= 0.5,
            "{what} centred in the bar: {bounds:?}"
        );
    }
    // A screen reader must not announce the notice's dismiss button as
    // disabled: it is a live control a member can press to close the notice.
    assert!(
        !entry(&nodes, "Dismiss").is_disabled(),
        "the dismiss button reads as enabled"
    );
}

// ST-BAR-04
#[test]
fn each_notice_kind_paints_its_text_in_its_own_colour() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    let visuals = egui_ctx.global_style().visuals.clone();
    let cases = [
        (
            NoticeKind::Success,
            "did it",
            crate::theme::Palette::DARK.success,
        ),
        (NoticeKind::Info, "heads up", visuals.hyperlink_color),
        (NoticeKind::Warning, "careful", visuals.warn_fg_color),
        (NoticeKind::Error, "it failed", visuals.error_fg_color),
    ];
    for (kind, text, expected) in cases {
        ctx.notify(Notice {
            text: text.to_owned(),
            kind,
            action: None,
        });
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        let shape = bar_text_shape(&out, text).expect("the notice text is painted");
        let section = shape.galley.job.sections.first().expect("a text section");
        assert_eq!(
            section.format.color, expected,
            "{kind:?} paints its text in {expected:?}"
        );
        assert_eq!(
            section.format.font_id.family,
            egui::FontFamily::Name("label".into()),
            "{kind:?} paints its text in the label family's semibold"
        );
    }
    // The version's text keeps the body weight.
    let version = crate::shell::version_label();
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    let section = bar_text_shape(&out, &version)
        .expect("the version text is painted")
        .galley
        .job
        .sections
        .first()
        .expect("a text section");
    assert_ne!(
        section.format.font_id.family,
        egui::FontFamily::Name("label".into()),
        "the version's text is not the label family"
    );

    // A held condition's text keeps the body weight too.
    app.status_bar.set_condition(
        ShellCondition::SettingsSaveFailed {
            error: "read-only".to_owned(),
        },
        true,
    );
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    let section = bar_text_shape(&out, "Settings could not be saved")
        .expect("the condition's text is painted")
        .galley
        .job
        .sections
        .first()
        .expect("a text section");
    assert_ne!(
        section.format.font_id.family,
        egui::FontFamily::Name("label".into()),
        "the condition's text is not the label family"
    );
}

// ST-SET-03
#[test]
fn a_failed_settings_save_raises_the_save_failed_condition_and_a_save_drops_it() {
    let egui_ctx = test_context();
    egui_ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);

    // A `data_dir` that is a regular file fails the save on every platform.
    let dir = test_dir("status_bar_read_only");
    let data_dir = dir.join("data");
    fs::write(&data_dir, b"").unwrap();

    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(&dir);
    settings.common.pes_version = PesVersion::Pes19;
    let Shell {
        mut app,
        ctx,
        settings,
        ..
    } = shell_with(
        settings,
        vec![a],
        &[],
        Some(data_dir.clone()),
        vec![calls_a],
    );

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, combo(&nodes));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "PES 2021"));

    // The change applies for the session even though the file cannot be written.
    assert_eq!(ctx.common().pes_version, PesVersion::Pes21);
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert_eq!(
        settings.lock().unwrap().common.pes_version,
        PesVersion::Pes21,
        "the in-memory setting kept the pick"
    );
    assert!(
        bottom_texts(&nodes)
            .iter()
            .any(|text| text.contains("Settings could not be saved")),
        "the condition is in the left slot"
    );
    assert!(
        bottom_texts(&nodes).contains(&crate::icons::WARNING),
        "the entry draws the warning glyph"
    );

    // Hovering the entry shows the tooltip. A hover that follows a click within 0.1 s is
    // suppressed, so the pick's click ages out first; `is_still` then takes about 0.1 s
    // of clock.
    let nodes = clock_settled(&egui_ctx, &mut app, 0.2).nodes;
    let node = nodes
        .iter()
        .find(|node| node.value() == Some("Settings could not be saved"))
        .expect("the condition's text label");
    frame(&egui_ctx, &mut app, hover(node), true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.6).nodes;
    // The save's own error text is in the tooltip: the same save on the same
    // path gives it here.
    let expected = {
        let mut settings = crate::settings::Settings::default();
        settings
            .save(&data_dir.join(crate::settings::SETTINGS_FILE_NAME))
            .expect_err("the premise: the path cannot be written")
            .to_string()
    };
    assert!(
        has_text(&nodes, &expected),
        "the tooltip names the save's error: {expected}"
    );
    assert!(
        has_text(&nodes, "tried again at the next save"),
        "the tooltip says what follows"
    );

    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Window)
            .count(),
        1,
        "only the frame's root window node: no dialog opened"
    );

    // The folder made writable, the next save succeeds and the condition drops.
    fs::remove_file(&data_dir).unwrap();
    fs::create_dir(&data_dir).unwrap();
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, combo(&nodes));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "PES 2020"));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        !bottom_texts(&nodes)
            .iter()
            .any(|text| text.contains("Settings could not be saved")),
        "a save that succeeds drops the condition"
    );
    assert_eq!(ctx.common().pes_version, PesVersion::Pes20);
}

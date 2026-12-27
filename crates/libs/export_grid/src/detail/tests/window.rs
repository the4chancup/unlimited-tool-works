use super::title_row::cover;
use super::*;

// TC-GUI-24
#[test]
fn the_pinned_window_s_title_bar_drags_it_and_it_reopens_where_it_was_left() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.wait(APART);
    let drawn = scene.idle();
    let title = drawn.one("/co/ 03");
    let drawn = scene.drag(title.center(), vec2(-100.0, 50.0));
    let moved = drawn.one("/co/ 03");
    assert_eq!(moved.min, title.min + vec2(-100.0, 50.0));
    scene.click(at.three);
    let (_, drawn) = scene.click(at.one);
    assert_eq!(drawn.one("/co/ 01").min, moved.min);
}

/// What the painted text `text` is clipped to: for one of the findings, their scroll area.
fn clip_of(drawn: &Drawn, text: &str) -> Rect {
    let is_text =
        |shape: &Shape| matches!(shape, Shape::Text(shape) if shape.galley.text() == text);
    let at = drawn.shapes.iter().position(is_text);
    drawn.clips[at.unwrap_or_else(|| panic!("{text:?} is painted"))]
}

/// A scene of /t/'s row with two cells, `p1` holding one finding of two lines and `p2` thirty
/// Warnings, on a screen `height` high; their places too.
fn short_and_long(height: f32) -> (Scene, [Pos2; 2]) {
    let mut scene = Scene::new();
    scene.window.screen = vec2(1280.0, height);
    let one = finding("kit_empty", Severity::Warning, folder("Boots/Solo"), &[]);
    scene.rows = vec![look_row(vec![
        cell("p1", "Players/01 - A", vec![one]),
        cell("p2", "Players/02 - B", warnings(30)),
    ])];
    let drawn = scene.settled();
    let at = ["p1", "p2"].map(|text| drawn.one(text).center());
    (scene, at)
}

// TC-GUI-09
#[test]
fn a_window_left_low_moves_up_for_a_cell_that_needs_more_room() {
    let screen = 780.0;
    let (mut scene, [short, long]) = short_and_long(screen);
    let (_, drawn) = scene.click(short);
    let window = window_rect(&drawn);
    let empty = drawn.one("Open folder").top() - drawn.one("Boots/Solo").bottom();
    assert!(empty <= FINDING_GAP + 1.0, "{empty} kept for nothing");
    let down = vec2(-400.0, screen - window.bottom());
    let bar = drawn.one("/t/ p1").center();
    let left = window_rect(&scene.drag(bar, down));
    assert_eq!(left.bottom(), screen, "premise: at the lower edge");

    let (_, drawn) = scene.click(long);
    let tall = window_rect(&drawn);
    assert!(tall.bottom() <= screen, "whole on the screen: {tall:?}");
    let button = drawn.one("Open folder");
    assert!(button.bottom() <= screen, "{button:?}");
    let room = clip_of(&drawn, "slot=01").height();
    assert_eq!(room, LEAST_FINDINGS, "room for some findings");

    let (_, drawn) = scene.click(short);
    assert_eq!(window_rect(&drawn), left, "where it was left");
}

// TC-GUI-09
#[test]
fn a_screen_with_no_room_for_the_findings_still_shows_the_buttons() {
    let screen = 330.0;
    let (mut scene, [_, long]) = short_and_long(screen);
    let (_, drawn) = scene.click(long);
    assert!(
        drawn.one("slot=05").top() > screen,
        "premise: more than fits"
    );
    let button = drawn.one("Open folder");
    assert!(button.bottom() <= screen, "{button:?}");
}

#[test]
fn a_line_runs_across_the_window_under_its_title_bar() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let window = window_rect(&drawn);
    let stroke = dark().widgets.noninteractive.bg_stroke;
    // The bar's bottom: the window's 1 stroke, then its 22.
    let at_y = window.top() + 1.0 + BAR_HEIGHT;
    let lines: Vec<[Pos2; 2]> = crate::testing::lines(&drawn, stroke)
        .into_iter()
        .filter(|[from, to]| from.y == at_y && to.y == at_y)
        .collect();
    assert_eq!(lines.len(), 1, "one line at the bar's bottom: {lines:?}");
    let [from, to] = lines[0];
    assert_eq!(
        (from.x, to.x),
        (window.left() + 1.0, window.right() - 1.0),
        "across the window's width"
    );
}

/// The text the frame put on the clipboard, if any.
fn clipboard(drawn: &Drawn) -> Option<&str> {
    drawn.commands.iter().find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text.as_str()),
        _ => None,
    })
}

// TC-GUI-25
#[test]
fn copy_messages_puts_the_export_s_log_lines_on_the_clipboard() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.label);
    scene.wait(APART);
    let button = scene.idle().one("Copy messages").center();
    scene.frame(press(button));
    // "Copied" reads for 1.5 s from the release frame's clock; each frame adds
    // FRAME to it, so the waits below land the checks just either side.
    let released = scene.window.time;
    let (_, drawn) = scene.frame(release(button));
    assert_eq!(
        clipboard(&drawn),
        Some(
            "Warning - /co/ - shared_folder_orphaned at Boots/Solo\n\
             Info - /co/ - fmdl_weights_not_normalized at Players/03 - B \
             (file=boots.fmdl, count=1662)\n\
             Error - /co/ - fpc_conflict at Players/03 - B"
        )
    );
    scene.idle().one("Copied");
    // egui paints the frame after an input at once: the ask for "Copied" to end shows on
    // the next.
    let drawn = scene.idle();
    assert!(
        drawn.repaint_delay > Duration::ZERO
            && drawn.repaint_delay <= Duration::from_secs_f64(COPIED_FOR),
        "a repaint when Copied ends: {:?}",
        drawn.repaint_delay
    );
    scene.wait(1.4 - (scene.window.time - released));
    scene.idle().one("Copied");
    scene.wait(1.6 - (scene.window.time - released));
    let drawn = scene.idle();
    drawn.one("Copy messages");
    assert!(
        drawn.all("Copied").is_empty(),
        "\"Copied\" is gone: {:?}",
        drawn.all("Copied")
    );
}

// TC-GUI-25
#[test]
fn copy_messages_is_on_a_label_with_log_lines_alone() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    for (spot, title) in [(at.three, "/co/ 03"), (at.portraits, "/co/ portraits")] {
        let (_, drawn) = scene.click(spot);
        assert!(shows(&drawn, title));
        assert!(drawn.all("Copy messages").is_empty(), "{title}");
    }
    let a = scene.idle().one("/a/").center();
    let (_, drawn) = scene.click(a);
    drawn.one("a Midcup Grid");
    assert!(drawn.all("Copy messages").is_empty(), "/a/");
}

// A member clicking a cell sees its window open 8 points inside the screen's right, also
// beside a grid that a wider window leaves in its middle, and right under the grid's title
// row, which a button puts below the screen's top as the Compiler's legend does.
#[test]
fn the_window_opens_8_points_inside_the_pane_under_the_grid_s_title_row() {
    for beside in [0.0, 320.0] {
        let mut scene = Scene::new();
        scene.menu = true;
        scene.right_margin = beside;
        let at = spots(&scene.idle());
        let (_, drawn) = scene.click(at.three);
        // The cover is painted as wide as the rows' view at the grid's top, so its right is
        // the grid's and its bottom the title row's.
        let (window, cover) = (window_rect(&drawn), cover(&drawn));
        assert!(cover.top() > 0.0, "premise: the grid's top: {cover:?}");
        assert_eq!(cover.right(), 1280.0 - beside, "premise: the grid's right");
        assert_eq!(window.width(), 300.0, "the outer box: {window:?}");
        assert_eq!(window.right(), 1272.0, "{beside} beside the grid");
        // The window's position rounds to whole pixels (egui's Area does), so its painted
        // top can sit half a point off the title row's bottom.
        assert!(
            (window.top() - cover.bottom()).abs() <= 0.5,
            "the top under the title row: {window:?} vs {cover:?}"
        );
    }
}

/// A title far wider than the title bar's room.
const LONG_TITLE: &str = "A title that runs well past the end of the bar and would reach the pin";

/// `text`'s width in `font`, for the slack a cut title's end is held to.
fn text_width(ctx: &egui::Context, font: &FontId, text: &str) -> f32 {
    ctx.fonts_mut(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE))
        .size()
        .x
}

/// The cut title's painted end held to its room's right end `room_right`: inside it,
/// and within a glyph and an ellipsis of it — the room a wider title would have
/// used, so a member never sees the title run under the pin or the window's edge.
fn check_title(scene: &Scene, drawn: &Drawn, room_right: f32) {
    let title = crate::testing::text_shape(drawn, LONG_TITLE);
    assert!(title.galley.elided, "premise: the title is cut");
    let text = title.galley.rect.translate(title.pos.to_vec2());
    let font = &title.galley.job.sections[0].format.font_id;
    let ctx = &scene.window.ctx;
    let slack = text_width(ctx, font, "W") + text_width(ctx, font, "…");
    assert!(
        text.right() <= room_right + 0.01,
        "the title ends inside its room: {:?} vs {room_right}",
        text.right()
    );
    assert!(
        room_right - text.right() <= slack,
        "the title uses its room: {:?} ends {:?} short of {room_right}",
        text.right(),
        room_right - text.right()
    );
}

// A member reading a cell's long title sees it cut at the title bar's end: short of
// the pin while the window is pinned, short of the window's edge while it is not.
#[test]
fn a_long_title_is_cut_short_of_the_pin_and_of_the_window_s_edge() {
    let mut scene = Scene::new();
    scene.rows = vec![look_row(vec![Cell {
        title: Some(LONG_TITLE.to_owned()),
        ..cell("p1", "Players/01 - A", Vec::new())
    }])];
    let drawn = scene.settled();
    let cell = drawn.one("p1").center();

    // Pinned: the title's room ends at the pin's left edge.
    let (_, drawn) = scene.click(cell);
    let pin = drawn.one(PIN);
    check_title(&scene, &drawn, pin.left());

    // A click on the grid's empty space unpins; a hover opens the window again,
    // its title's room now ending short of the window's edge.
    scene.click(pos2(600.0, 300.0));
    scene.hover(cell);
    scene.wait(HOVER_DELAY);
    let drawn = scene.settled();
    let window = window_rect(&drawn);
    // The bar's right edge stands one stroke inside the window's; its room ends 4
    // points short of it while unpinned.
    check_title(&scene, &drawn, window.right() - 5.0);
}

// A member sees the pin as the glyph alone while the pointer rests on the grid's
// empty space, and the theme's hover fill under it while the pointer rests on the
// pin: the draft's frame0 button, which shows no border in any state.
#[test]
fn the_pin_button_fills_on_hover_alone() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.hover(at.empty);
    let drawn = scene.settled();
    assert!(shows(&drawn, "/co/ 03"), "premise: still pinned");
    // The pin button's own rect: its node's bounds, the one labelled with the pin
    // glyph (the badge's glyph is painted text, no node).
    let pin = drawn.one(PIN);
    // Its place: BAR_HEIGHT square, its right edge 4 points inside the bar's, which
    // stands one stroke inside the window's.
    let window = window_rect(&drawn);
    let place = Rect::from_min_size(
        pos2(window.right() - 1.0 - BAR_HEIGHT - 4.0, window.top() + 1.0),
        Vec2::splat(BAR_HEIGHT),
    );
    assert_eq!(pin.center(), place.center(), "the pin's place");
    // No shape's stroke shows on the button's rect: a framed button's border
    // would stand on it in the hovered and pressed states.
    let no_stroke = |drawn: &Drawn| {
        !drawn.shapes.iter().any(|shape| match shape {
            Shape::Rect(painted) => painted.rect == pin && !painted.stroke.is_empty(),
            _ => false,
        })
    };
    // The pointer rests on the grid's empty space: no fill over the pin.
    assert_eq!(drawn.fill_at(pin), None, "no fill over the pin button");
    assert!(no_stroke(&drawn), "no stroke on the pin button");

    // The pointer rests on the pin: the hover fill lies under it, still no stroke.
    let drawn = scene.hover(pin.center());
    let hover = dark().widgets.hovered.weak_bg_fill;
    assert_eq!(
        drawn.fill_at(pin),
        Some(hover),
        "the hover fill under the pin"
    );
    assert!(no_stroke(&drawn), "no stroke on the hovered pin button");
}

// TC-GUI-24
#[test]
fn a_click_on_a_greyed_button_or_choice_leaves_the_pinned_window_open() {
    let waits = "Once the run ends";
    let button = GridButton {
        label: "Disable",
        tooltip: None,
        waits: Some(waits),
    };
    let choice = RowChoice {
        options: &["Full", "Midcup"],
        picked: 0,
        tooltip: "What the two are".to_owned(),
        held: false,
        waits,
    };
    for (greyed, actions, choice) in [
        ("Disable", vec![button], None),
        ("Full", Vec::new(), Some(choice)),
    ] {
        let mut scene = Scene::new();
        // Room for the window right of the last column.
        scene.window.screen.x = 2000.0;
        scene.running = true;
        scene.rows[1].actions = actions;
        scene.rows[1].choice = choice;
        let drawn = scene.idle();
        let at = drawn.one(greyed).center();
        let (_, drawn) = scene.click(spots(&drawn).three);
        assert!(shows(&drawn, "/co/ 03"), "premise: pinned");
        assert!(!window_rect(&drawn).contains(at), "premise: beside it");
        let (response, drawn) = scene.click(at);
        assert_eq!(response, GridResponse::default(), "{greyed}");
        assert!(shows(&drawn, "/co/ 03"), "{greyed}");
    }
}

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
    let from = title.center();
    let to = from + vec2(-100.0, 50.0);
    scene.frame(press(from));
    scene.hover(from + vec2(-50.0, 25.0));
    scene.hover(to);
    scene.frame(release(to));
    let moved = scene.idle().one("/co/ 03");
    assert_eq!(moved.min, title.min + vec2(-100.0, 50.0));
    scene.click(at.three);
    let (_, drawn) = scene.click(at.one);
    assert_eq!(drawn.one("/co/ 01").min, moved.min);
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
    scene.wait(COPIED_FOR);
    scene.idle().one("Copy messages");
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

// A member clicking a cell sees its window open at the grid's top right corner: the
// window's outer box WIDTH wide, its right edge INSET inside the grid's right and its
// top INSET below the grid's top — the grid standing below the screen's top, as under
// the Compiler's toolbar.
#[test]
fn the_window_opens_at_the_grid_s_top_right_inset() {
    let mut scene = Scene::new();
    // A button stands above the grid, as the Compiler's toolbar does: the grid's top
    // is not the screen's, so a window placed against the screen would cover it.
    scene.menu = true;
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let window = window_rect(&drawn);
    // The grid's right and top edges are the title row cover's: the cover is painted
    // as wide as the rows' view at the grid's top.
    let cover = cover(&drawn);
    assert!(
        cover.top() > 0.0,
        "premise: the grid's top below the screen's top: {cover:?}"
    );
    assert_eq!(
        window.width(),
        WIDTH,
        "the outer box WIDTH wide: {window:?}"
    );
    assert_eq!(
        window.right(),
        cover.right() - INSET,
        "the right edge INSET left of the grid's: {window:?} vs {cover:?}"
    );
    assert_eq!(
        window.top(),
        cover.top() + INSET,
        "the top INSET below the grid's: {window:?} vs {cover:?}"
    );
}

// A member copying a label's log lines sees "Copied" for the moment it lasts and
// then the button's own words again.
#[test]
fn copied_reads_for_its_time_after_the_click_and_then_goes() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.label);
    scene.wait(APART);
    let button = scene.idle().one("Copy messages").center();
    scene.frame(press(button));
    scene.frame(release(button));
    scene.idle().one("Copied");
    // "Copied" reads for COPIED_FOR after the click: still there a tenth of a
    // second before it ends, gone a fifth of a second past that check.
    scene.wait(COPIED_FOR - 0.1);
    scene.idle().one("Copied");
    scene.wait(0.2);
    let drawn = scene.idle();
    drawn.one("Copy messages");
    assert!(
        drawn.all("Copied").is_empty(),
        "\"Copied\" is gone: {:?}",
        drawn.all("Copied")
    );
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

/// A fill painted inside `rect` that is not the window's own panel fill: a framed
/// button's, were the pin one. The button's painted rect is its own allocated rect,
/// inside the pin's, so `fill_at`'s exact match cannot see it.
fn foreign_fill(drawn: &Drawn, rect: Rect) -> Option<Color32> {
    let panel = dark().panel_fill;
    drawn.shapes.iter().find_map(|shape| match shape {
        Shape::Rect(painted)
            if painted.fill.a() > 0 && painted.fill != panel && painted.rect.intersects(rect) =>
        {
            Some(painted.fill)
        }
        _ => None,
    })
}

// A member sees the pin as the glyph alone while the pointer rests on the grid's
// empty space, and the theme's hover fill under it while the pointer rests on the
// pin: the draft's frame0 button.
#[test]
fn the_pin_button_fills_on_hover_alone() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    scene.click(at.three);
    scene.hover(at.empty);
    let drawn = scene.settled();
    assert!(shows(&drawn, "/co/ 03"), "premise: still pinned");
    // The pin button's rect: BAR_HEIGHT square, its right edge 4 points inside the
    // bar's, which stands one stroke inside the window's.
    let window = window_rect(&drawn);
    let pin = Rect::from_min_size(
        pos2(window.right() - 1.0 - BAR_HEIGHT - 4.0, window.top() + 1.0),
        Vec2::splat(BAR_HEIGHT),
    );
    assert_eq!(drawn.one(PIN).center(), pin.center(), "the pin's place");
    // The pointer rests on the grid's empty space: no fill over the pin.
    assert_eq!(
        foreign_fill(&drawn, pin),
        None,
        "no fill over the pin button"
    );

    // The pointer rests on the pin: the hover fill lies under it.
    let drawn = scene.hover(drawn.one(PIN).center());
    let hover = dark().widgets.hovered.weak_bg_fill;
    let fills = drawn.shapes.iter().any(|shape| match shape {
        Shape::Rect(painted) => painted.fill == hover && painted.rect.intersects(pin),
        _ => false,
    });
    assert!(fills, "the hover fill under the pin: {pin:?}");
}

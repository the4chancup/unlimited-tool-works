use super::title_row::cover;
use super::*;

// A member clicking a cell sees its window open at the grid's top right corner, its
// top INSET below the grid's top and its contents WIDTH wide, ending INSET left of
// the grid's right edge.
#[test]
fn the_window_opens_at_the_grid_s_top_right_inset() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let window = window_rect(&drawn);
    // The grid's right and top edges are the title row cover's: the cover is painted
    // as wide as the rows' view at the grid's top.
    let cover = cover(&drawn);
    // The window's own corner stands at the pos it was given; its frame's stroke
    // reaches a point past the WIDTH it is set to on the right and bottom.
    let stroke = dark().window_stroke().width;
    assert_eq!(
        window.left(),
        cover.right() - INSET - WIDTH,
        "the pos's left: WIDTH and INSET left of the grid's right"
    );
    assert_eq!(
        window.top(),
        cover.top() + INSET,
        "the pos's top: INSET below the grid's"
    );
    assert_eq!(
        window.width(),
        WIDTH + 2.0 * stroke,
        "WIDTH wide with its stroke"
    );
}

// A member copying a label's log lines sees "Copied" for the moment it lasts and
// then the button's own words again.
#[test]
fn copied_reads_for_its_time_after_the_click_and_then_goes() {
    let mut scene = Scene::new();
    // The scene's clock past the pinning click's double-click hold, so the window
    // takes the click at once.
    scene.wait(4.0);
    let at = spots(&scene.idle());
    scene.click(at.label);
    scene.wait(APART);
    let button = scene.idle().one("Copy messages").center();
    scene.frame(press(button));
    scene.frame(release(button));
    scene.idle().one("Copied");
    // "Copied" reads for COPIED_FOR after the click; a tenth of a second past it the
    // button reads "Copy messages" again.
    scene.wait(COPIED_FOR + 0.1);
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

/// The title's painted text shape in `drawn`: the galley of `title` keeps the whole
/// job text even where its rows were cut short.
fn title_text<'a>(drawn: &'a Drawn, title: &str) -> &'a egui::epaint::TextShape {
    drawn
        .shapes
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.text() == title => Some(text),
            _ => None,
        })
        .expect("the title painted")
}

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
    let title = title_text(drawn, LONG_TITLE);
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

// A member resting the pointer on a pinned window's pin sees no button frame
// painted under it: the pin reads as the glyph alone, not a button.
#[test]
fn the_pin_button_paints_no_frame() {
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
    assert_eq!(
        foreign_fill(&drawn, pin),
        None,
        "no fill over the pin button"
    );
}

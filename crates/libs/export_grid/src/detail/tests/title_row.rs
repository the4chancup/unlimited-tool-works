use super::*;

// The title row covers the badge of a pinned cell scrolled under it, as it covers the cell.
// TC-GUI-24
#[test]
fn a_pinned_cell_scrolled_under_the_title_row_shows_no_badge() {
    let mut scene = scrolling_scene();
    let at = spots(&scene.idle());
    scene.click(at.three);
    let first_row = scene.idle().one("03");
    // The last points of 03 show under the title row, which covers its top, where the badge is.
    let drawn = scrolled_by(&mut scene, &at, SLIVER - first_row.height());
    let three = drawn.one("03");
    assert!(
        three.bottom() > first_row.top() && three.top() < first_row.top() - BADGE_SCROLL,
        "premise: 03 under the title row, at {three:?}"
    );
    assert!(shows(&drawn, "/co/ 03"), "premise: still pinned");
    assert_eq!(badge(&drawn), None);
}

// TC-GUI-24
#[test]
fn the_title_row_takes_the_pointer_for_a_cell_scrolled_under_it() {
    let mut scene = scrolling_scene();
    let drawn = scene.idle();
    let at = spots(&drawn);
    let first_row = drawn.one("03").top();
    // The rows scrolled up by one row: /co/'s row stands under the title row, still in
    // view and drawn, with the first /a/ row just below it.
    let drawn = scrolled_by(&mut scene, &at, -28.0);
    let three = drawn.one("03");
    assert!(
        three.center().y < first_row,
        "premise: 03 under the title row: {three:?}"
    );

    // Resting the pointer on the title row over it opens nothing, and a click pins
    // nothing.
    scene.hover(three.center());
    scene.wait(HOVER_DELAY);
    assert!(!any_window(&scene.settled()), "hover on the title row");
    let (_, drawn) = scene.click(three.center());
    assert!(!any_window(&drawn), "click on the title row");

    // A cell just below the title row opens its window as usual.
    let below = drawn.all("/a/")[0];
    scene.hover(below.center());
    scene.wait(HOVER_DELAY);
    assert!(
        shows(&scene.settled(), "a Midcup Grid"),
        "below the title row"
    );
}

/// How many points of a cell the tests leave in sight under the title row: with none, its row
/// is not drawn.
const SLIVER: f32 = 4.0;

/// The title row's cover: the panel-fill rectangle the grid paints over the rows
/// scrolled under it, as wide as the rows' view and as tall as the title row.
pub(super) fn cover(drawn: &Drawn) -> Rect {
    let panel = dark().panel_fill;
    let found: Vec<Rect> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == panel && rect.rect.width() > 500.0 => Some(rect.rect),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "one cover: {found:?}");
    found[0]
}

/// /co/'s grid with 30 spare rows under it and its scroll animation off: the rows
/// scroll, a programmatic scroll landing at once while a wheel's delta over 8
/// points spreads over the frames that follow.
fn scrolling_scene() -> Scene {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    scene.rows.extend(repeated(&a_row(), 30));
    scene
}

/// /co/'s grid with 30 spare rows under it, its scroll animation off, player 03
/// pinned and outlined through `go_to`; returns the scene, the cells' spots and 03's
/// top. 03 already stands under the title row, so the scroll `go_to` asks for leaves
/// it where it stood.
fn scrolled() -> (Scene, Spots, f32) {
    let mut scene = scrolling_scene();
    let drawn = scene.idle();
    let at = spots(&drawn);
    let before = drawn.one("03").top();
    scene.detail.go_to(co(THREE));
    let drawn = scene.settled();
    let top = drawn.one("03").top();
    assert_eq!(
        top, before,
        "go_to leaves 03 under the title row where it stood"
    );
    (scene, at, top)
}

/// `delta` points of wheel scroll at the empty grid, its frames run until the scroll
/// has landed: what the frame after it drew. A wheel delta under 8 points lands in
/// the frame that carries it; a bigger one is spread thinly over the frames that
/// follow, so the scroll goes as chunks that each land whole.
fn scrolled_by(scene: &mut Scene, at: &Spots, delta: f32) -> Drawn {
    let mut events = Vec::new();
    let mut left = delta.abs();
    while left > 0.0 {
        let step = left.min(7.0);
        events.extend(wheel(at.empty, vec2(0.0, delta.signum() * step)));
        left -= step;
    }
    scene.frame(events);
    scene.idle()
}

// A member scrolling the outlined cell's row up under the title row sees the outline
// the log line drew cut at the first row's outline reach — OUTLINE_WIDTH above the
// rows' top — never painted over the title row.
#[test]
fn an_outline_under_the_title_row_is_cut_at_the_rows_top() {
    let (mut scene, at, _) = scrolled();
    let height = scene.idle().one("03").height();
    let drawn = scrolled_by(&mut scene, &at, SLIVER - height);
    let three = drawn.one("03");
    let cover = cover(&drawn);
    assert!(
        three.bottom() > cover.bottom() && three.top() < cover.bottom() - OUTLINE_WIDTH,
        "premise: 03 under the title row, at {three:?}"
    );
    let outlines = outlines(&drawn);
    assert_eq!(outlines.len(), 1, "one outline: {outlines:?}");
    let expected = Rect::from_min_max(
        pos2(cover.left(), cover.bottom() - OUTLINE_WIDTH),
        pos2(cover.right(), scene.window.screen.y),
    );
    assert_eq!(drawn.clips[outlines[0].0], expected, "the outline's clip");
}

/// The wheel scroll, in points, that puts the pinned cell's badge centre 6 points
/// above the top of the clip its disc is cut to: the badge's radius plus the gap,
/// its insets cancelling.
const BADGE_SCROLL: f32 = BADGE_RADIUS + 6.0;

// A member scrolling the pinned cell's badge under the title row sees it cut where a
// first row's badge reaches: the badge's clip lifts by its reach above the cell's
// top (`BADGE_RADIUS - BADGE_INSET`), so the disc's bottom sliver still shows,
// ending above the rows.
#[test]
fn a_badge_under_the_title_row_is_cut_where_a_first_rows_badge_reaches() {
    let (mut scene, at, _) = scrolled();
    let drawn = scrolled_by(&mut scene, &at, -BADGE_SCROLL);
    let cover = cover(&drawn);
    // The premise the scroll was built for, read off the painted disc: its bottom
    // stands 1 point under the clip's top and 4 above the cover's bottom.
    let (index, _) = badge(&drawn).expect("the badge's disc reaches the clip");
    let Shape::Circle(disc) = &drawn.shapes[index] else {
        panic!("the badge's shape is its disc: {:?}", drawn.shapes[index])
    };
    let bottom = disc.center.y + disc.radius;
    let clip_top = drawn.clips[index].top();
    assert!(
        (bottom - clip_top - 1.0).abs() < 0.01,
        "the disc's bottom 1 under the clip's top: {bottom} vs {clip_top}"
    );
    assert!(
        (cover.bottom() - bottom - 4.0).abs() < 0.01,
        "the disc's bottom 4 above the cover's bottom: {bottom} vs {}",
        cover.bottom()
    );
    let clip_top = cover.bottom() - (BADGE_RADIUS - BADGE_INSET);
    let expected = Rect::from_min_max(
        pos2(cover.left(), clip_top),
        pos2(cover.right(), scene.window.screen.y),
    );
    assert_eq!(drawn.clips[index], expected, "the badge's clip");
}

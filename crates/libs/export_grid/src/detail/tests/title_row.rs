use super::*;

// The title row covers the badge of a pinned cell scrolled under it, as it covers the cell.
// TC-GUI-24
#[test]
fn a_pinned_cell_scrolled_under_the_title_row_shows_no_badge() {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    scene.rows.extend(vec![a_row(); 30]);
    let at = spots(&scene.idle());
    scene.click(at.three);
    let first_row = scene.idle().one("03").top();
    // The rows scrolled up by 10 more than the title row's height: 03 stands whole under
    // it, its row still in view and drawn.
    scene.frame(wheel(at.empty, vec2(0.0, -first_row - 10.0)));
    // egui spreads a wheel's delta over the frames that follow: a second has passed it all.
    scene.wait(1.0);
    scene.idle();
    let drawn = scene.idle();
    let three = drawn.one("03");
    assert!(
        three.bottom() > 0.0 && three.bottom() <= first_row,
        "premise: 03 under the title row, at {three:?}"
    );
    assert!(shows(&drawn, "/co/ 03"), "premise: still pinned");
    assert_eq!(badge(&drawn), None);
}

// TC-GUI-24
#[test]
fn the_title_row_takes_the_pointer_for_a_cell_scrolled_under_it() {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    scene.rows.extend(vec![a_row(); 30]);
    let first_row = scene.idle().one("03").top();
    // The rows scrolled up by one row: /co/'s row stands under the title row, still in
    // view and drawn, with the first /a/ row just below it.
    scene.frame(wheel(pos2(600.0, 300.0), vec2(0.0, -28.0)));
    scene.wait(1.0);
    scene.idle();
    let drawn = scene.idle();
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

/// /co/'s grid with 30 spare rows under it and its scroll animation off, player 03
/// pinned and outlined through `go_to`; returns the scene, the cells' spots and the
/// first row's top before any scrolling. The scroll that brings the cell into view
/// lands over the frames that follow: draw until the cell's top holds still, so the
/// wheel below starts from a settled grid.
fn scrolled() -> (Scene, Spots, f32) {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    scene.rows.extend(vec![a_row(); 30]);
    let at = spots(&scene.idle());
    scene.detail.go_to(co(THREE));
    let mut top = f32::NAN;
    let mut held = 0;
    for _ in 0..60 {
        let now = scene.idle().one("03").top();
        if now == top {
            held += 1;
            if held == 2 {
                return (scene, at, now);
            }
        } else {
            held = 0;
            top = now;
        }
    }
    panic!("the cell's top never settled");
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
// the log line drew end at the rows' top edge, never painted over the title row.
#[test]
fn an_outline_under_the_title_row_is_cut_at_the_rows_top() {
    let (mut scene, at, first_row) = scrolled();
    // The rows scrolled up by 10 more than the title row's height: 03 stands whole
    // under it, its row still in view and drawn.
    let drawn = scrolled_by(&mut scene, &at, -first_row - 10.0);
    let three = drawn.one("03");
    let cover = cover(&drawn);
    assert!(
        three.bottom() > 0.0 && three.bottom() <= cover.bottom(),
        "premise: 03 under the title row, at {three:?}"
    );
    let colour = dark().selection.stroke.color;
    let index = drawn
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                shape,
                Shape::Rect(rect)
                    if rect.stroke.color == colour && rect.stroke.width == OUTLINE_WIDTH
            )
        })
        .expect("the outline painted");
    let expected = Rect::from_min_max(
        pos2(cover.left(), cover.bottom() - OUTLINE_WIDTH),
        pos2(cover.right(), scene.window.screen.y),
    );
    assert_eq!(drawn.clips[index], expected, "the outline's clip");
}

/// The wheel scroll, in points, that puts the pinned cell's badge centre 6 points
/// above the top of the clip its disc is cut to: the centre stands `BADGE_INSET`
/// under the cell's top and the clip's top `BADGE_RADIUS - BADGE_INSET` under the
/// cover's bottom, so the cell's top goes `BADGE_RADIUS + 6` points up.
const BADGE_SCROLL: f32 = BADGE_RADIUS + 6.0;

/// The index of the pin badge's disc in `drawn`, when it is painted.
fn badge_index(drawn: &Drawn) -> Option<usize> {
    drawn
        .shapes
        .iter()
        .position(|shape| matches!(shape, Shape::Circle(circle) if circle.radius == BADGE_RADIUS))
}

// A member scrolling the pinned cell's badge under the title row sees it cut where a
// first row's badge reaches: the rows' top edge lifted by the badge's reach above its
// centre, so the disc still shows its bottom sliver inside the rows.
#[test]
fn a_badge_under_the_title_row_is_cut_where_a_first_rows_badge_reaches() {
    let (mut scene, at, _) = scrolled();
    let drawn = scrolled_by(&mut scene, &at, -BADGE_SCROLL);
    let cover = cover(&drawn);
    // The premise the scroll was built for: the badge's centre stands 6 points above
    // the clip's top, its 7-point disc still reaching 1 point into the rows.
    let three = drawn.one("03");
    let clip_top = cover.bottom() - (BADGE_RADIUS - BADGE_INSET);
    let centre_y = three.top() + BADGE_INSET;
    assert!(
        (clip_top - centre_y - 6.0).abs() < 0.01,
        "premise: the badge's centre 6 above the clip's top: {centre_y} vs {clip_top}"
    );
    assert!(
        badge(&drawn).is_some(),
        "the badge is painted while its disc reaches the rows"
    );
    let index = badge_index(&drawn).expect("the badge's disc");
    let expected = Rect::from_min_max(
        pos2(cover.left(), clip_top),
        pos2(cover.right(), scene.window.screen.y),
    );
    assert_eq!(drawn.clips[index], expected, "the badge's clip");
}

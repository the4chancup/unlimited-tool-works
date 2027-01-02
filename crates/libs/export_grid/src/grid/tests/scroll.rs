use super::*;

#[test]
fn only_the_rows_in_view_are_drawn() {
    let rows = repeated(&team_row(), 200);
    let drawn = draw(&COLUMNS, &rows, false);
    let labels = drawn.all("/a/").len();
    assert!((1..40).contains(&labels), "{labels} labels drawn");
}

#[test]
fn rows_taller_than_the_room_the_grid_has_overflow_it() {
    // The room's edges measured, never typed: the first row's top is the title
    // row's bottom, and a row's pitch is the next row's top less the first's. A
    // room of `room` pitches holds `room` rows exactly.
    let mut tops = draw(&COLUMNS, &repeated(&team_row(), 2), false)
        .all("/a/")
        .iter()
        .map(egui::Rect::top)
        .collect::<Vec<_>>();
    tops.sort_by(f32::total_cmp);
    let pitch = tops[1] - tops[0];
    for (count, room, overflows) in [(30, 20, true), (2, 20, false), (20, 20, false)] {
        let mut window = Headless::new();
        window.screen = vec2(1280.0, tops[0] + room as f32 * pitch);
        let rows = repeated(&team_row(), count);
        let (response, drawn) =
            window.frame_with(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
        assert_eq!(
            response.overflows, overflows,
            "{count} rows in a room of {room}"
        );
        if count == room {
            // Premise: the last row's bottom — its top plus its pitch — is the
            // screen's bottom edge.
            let last_top = drawn
                .all("/a/")
                .iter()
                .map(egui::Rect::top)
                .fold(0.0_f32, f32::max);
            let bottom = last_top + pitch;
            assert!(
                (bottom - window.screen.y).abs() < 0.01,
                "premise: the last row's bottom at the screen's: {bottom} vs {}",
                window.screen.y
            );
        }
    }
}

/// The grid scroll area's offset, read without running a frame: one would
/// advance egui's own frame count and input time.
fn scroll_offset_of(ctx: &egui::Context) -> egui::Vec2 {
    let top = egui::ViewportId::ROOT.root_ui_id();
    let id = top.with(egui::IdSalt::new(top.with("grid")));
    egui::containers::scroll_area::State::load(ctx, id)
        .map(|state| state.unclamped_offset())
        .expect("the grid's scroll area")
}

/// A window whose scroll moves at once, for a test that scrolls the grid.
fn scrolling() -> Headless {
    let window = Headless::new();
    window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    window
}

/// One frame of the grid of `rows` with `detail`'s window state kept: what it drew.
fn grid_frame(
    window: &mut Headless,
    rows: &[Row],
    detail: &mut Detail,
    events: Vec<egui::Event>,
) -> Drawn {
    window.frame(events, |ui| {
        let mut sources = Sources {
            catalog: &[],
            pictures: &mut |_| None,
            label_menu: &mut |_, _| false,
            fixes: &|_, _| None,
        };
        show(
            ui,
            "grid",
            &COLUMNS,
            rows,
            Painting::default(),
            detail,
            &mut sources,
        )
    })
}

#[test]
fn the_title_row_stays_in_view_while_the_rows_scroll_under_it() {
    let rows = repeated(&team_row(), 40);
    let mut window = scrolling();
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    let drawn = grid(Vec::new());
    let title = drawn.one("Team");
    let first = drawn.all("/a/")[0];
    grid(wheel(first.center(), vec2(0.0, -300.0)));
    let drawn = grid(Vec::new());
    assert!(drawn.all("/a/")[0].top() < first.top(), "the rows scrolled");
    assert_eq!(drawn.one("Team"), title, "the title row stayed");
}

#[test]
fn a_row_scrolled_half_above_the_view_is_still_drawn() {
    // Of three lines each, so that a row can begin above the view and end below the title row.
    let mut three_lines = team_row();
    let RowBody::Lines(lines) = &mut three_lines.body else {
        unreachable!("team_row has lines")
    };
    lines.extend([lines[0].clone(), lines[0].clone()]);
    let rows = repeated(&three_lines, 40);
    let mut window = scrolling();
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    grid(Vec::new());
    // 49 points, where the first label's top is at 36.7. egui scrolls by a delta this small at
    // once, and spreads a larger one over the next frames.
    let small = wheel(pos2(600.0, 300.0), vec2(0.0, -7.0));
    grid(vec![small; 7].concat());
    let drawn = grid(Vec::new());
    let labels = drawn.all("/a/");
    let above: Vec<_> = labels.iter().filter(|rect| rect.top() < 0.0).collect();
    assert_eq!(above.len(), 1, "the partly visible top row: {labels:?}");
    assert!(
        labels.iter().all(|rect| rect.top() < 600.0),
        "no row drawn below the view"
    );
    // Its name is cut by the view, or it would show over what stands above the grid.
    let clips = drawn.shapes.iter().zip(&drawn.clips);
    let mut names = clips.filter_map(|(shape, clip)| match shape {
        egui::Shape::Text(text) if text.galley.text() == "/a/" => Some((text.pos.y, clip)),
        _ => None,
    });
    let (_, clip) = names.find(|(top, _)| *top < above[0].bottom()).unwrap();
    assert!(clip.top() >= 0.0, "{clip:?}");
}

// A click on the tool's log line scrolls its cell into view under the title row, which
// stays put over the rows.
#[test]
fn a_go_to_scrolls_the_cell_to_just_under_the_title_row() {
    let rows = repeated(&team_row(), 40);
    let mut detail = Detail::default();
    let mut window = scrolling();
    let ctx = window.ctx.clone();
    // The first row's top in an unscrolled frame is the title row's bottom.
    let title_bottom = grid_frame(&mut window, &rows, &mut detail, Vec::new())
        .all("/a/")
        .iter()
        .map(egui::Rect::top)
        .fold(f32::INFINITY, f32::min);
    // A wheel delta under 8 points lands at once; a big one is smoothed over
    // frames, and each of those frames' wheel handling would keep clearing
    // the scroll-to-cell's target.
    let mut to_bottom = Vec::new();
    for _ in 0..90 {
        to_bottom.extend(wheel(pos2(600.0, 300.0), vec2(0.0, -7.0)));
    }
    grid_frame(&mut window, &rows, &mut detail, to_bottom);
    grid_frame(&mut window, &rows, &mut detail, Vec::new());
    assert!(
        scroll_offset_of(&ctx).y > 500.0,
        "premise: scrolled to the bottom: {:?}",
        scroll_offset_of(&ctx)
    );

    detail.go_to(CellKey {
        row: rows[0].key.clone(),
        place: Place::Position {
            line: 0,
            group: 0,
            index: 0,
        },
    });
    grid_frame(&mut window, &rows, &mut detail, Vec::new());
    // The scroll lands over the next frames; run until the cell's top stops moving.
    let mut top = f32::MAX;
    let mut settled = false;
    for _ in 0..120 {
        let drawn = grid_frame(&mut window, &rows, &mut detail, Vec::new());
        let now = drawn
            .all("01")
            .iter()
            .map(egui::Rect::top)
            .fold(f32::INFINITY, f32::min);
        if now == top {
            settled = true;
            break;
        }
        top = now;
    }
    assert!(settled, "the cell's top never settled in 120 frames");
    // The rows are alike, so a scroll to another row would also put an "01" under the
    // title: the offset says it is the first row's.
    assert!(
        scroll_offset_of(&ctx).y < 28.0,
        "scrolled back up to the first row: {:?}",
        scroll_offset_of(&ctx)
    );
    assert!(top.is_finite(), "the cell is drawn: {top}");
    assert!(
        top >= title_bottom,
        "the cell's top is at or below the title row's bottom: {top} vs {title_bottom}"
    );
    // Wheel steps after the settle stay where they land: the
    // scroll-to-cell's target was taken once, so nothing pulls the
    // view back to the first row.
    let mut steps = Vec::new();
    for _ in 0..10 {
        steps.extend(wheel(pos2(600.0, 300.0), vec2(0.0, -7.0)));
    }
    grid_frame(&mut window, &rows, &mut detail, steps);
    grid_frame(&mut window, &rows, &mut detail, Vec::new());
    let offset = scroll_offset_of(&ctx).y;
    assert!(
        offset >= 28.0,
        "the wheel moved the view off the first row: {offset}"
    );
    grid_frame(&mut window, &rows, &mut detail, Vec::new());
    assert_eq!(
        scroll_offset_of(&ctx).y,
        offset,
        "the offset holds a frame later"
    );
}

#[test]
fn the_scroll_area_holds_exactly_the_content_the_rows_make() {
    // 40 rows of 28 under rows_top: the content is 26.65625 + 1120 = 1146.65625
    // high and 1118 + the 42.25 Actions title + the 8 right margin = 1168.25
    // wide. A window 1000 by 600 is too small both ways, so the farthest the
    // scroll goes is the content less the window.
    let rows = repeated(&team_row(), 40);
    let mut window = scrolling();
    window.screen = vec2(1000.0, 600.0);
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    grid(Vec::new());
    grid(wheel(pos2(600.0, 300.0), vec2(-100000.0, -100000.0)));
    grid(Vec::new());
    assert_eq!(scroll_offset_of(&window.ctx), vec2(168.25, 546.65625));
}

#[test]
fn the_last_row_scrolls_wholly_into_view_when_rows_have_a_gap() {
    // 40 rows of 28 with a 6 gap under each: the content is 26.65625 + 40 × 34
    // = 1386.65625 high, so the farthest the scroll goes is 786.65625 — reached
    // only when the gap counts toward the content's height.
    let mut rows = repeated(&team_row(), 40);
    rows.last_mut().unwrap().label.text = "/last/".to_owned();
    let columns = Columns {
        row_gap: 6.0,
        ..COLUMNS
    };
    let mut window = scrolling();
    let mut grid = |events| window.frame(events, |ui| plain(ui, &columns, &rows, false));
    grid(Vec::new());
    grid(wheel(pos2(600.0, 300.0), vec2(-100000.0, -100000.0)));
    let drawn = grid(Vec::new());
    assert_eq!(
        scroll_offset_of(&window.ctx).y,
        786.65625,
        "scrolled to the content's end"
    );
    let last = drawn.one("/last/");
    assert!(
        last.top() >= 0.0 && last.bottom() <= 600.0,
        "the last row's label is wholly inside the window: {last:?}"
    );
}

#[test]
fn the_title_rows_cover_reaches_the_first_row() {
    // The cover over the scrolled rows: the view's width, from its top to rows_top
    // (26.65625), in the panel's fill.
    let drawn = draw(&COLUMNS, &[team_row()], false);
    let cover = Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 26.65625));
    let panel = dark().panel_fill;
    assert!(
        drawn.shapes.iter().any(|shape| matches!(
            shape,
            egui::Shape::Rect(rect) if rect.fill == panel && rect.rect == cover
        )),
        "no panel-fill cover over {cover:?}"
    );
}

/// `team_row` whose players open with an empty wide position, then "10" and "11":
/// "11" is index 2 of its group, past a position that takes two columns.
fn wide_lead_row() -> Row {
    let mut row = team_row();
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("team_row has lines")
    };
    let mut players = vec![Position::EmptyWide, checked("10"), checked("11")];
    players.extend(empty(19));
    lines[0].groups[0] = players;
    row
}

// A member who asks the grid to bring a cell into view (a log line's go-to) watches a
// cell scrolled out across the screen come back wholly into view.
#[test]
fn a_go_to_brings_a_cell_scrolled_out_across_into_view() {
    let rows = [wide_lead_row()];
    let mut detail = Detail::default();
    let mut window = scrolling();
    // A screen too narrow for the grid's width: the rows scroll across.
    window.screen = vec2(700.0, 600.0);
    let ctx = window.ctx.clone();
    // "11" drawn unscrolled: its rect is its place in the content.
    let eleven = grid_frame(&mut window, &rows, &mut detail, Vec::new()).one("11");
    // Scroll right in wheel steps under 8 points until "11" lies wholly left of
    // the screen.
    for _ in 0..60 {
        if scroll_offset_of(&ctx).x > eleven.right() {
            break;
        }
        let mut events = Vec::new();
        for _ in 0..10 {
            events.extend(wheel(pos2(300.0, 300.0), vec2(-7.0, 0.0)));
        }
        grid_frame(&mut window, &rows, &mut detail, events);
        grid_frame(&mut window, &rows, &mut detail, Vec::new());
    }
    let offset = scroll_offset_of(&ctx).x;
    assert!(
        offset > eleven.right(),
        "premise: scrolled past \"11\"'s right edge: {offset} vs {}",
        eleven.right()
    );
    let drawn = grid_frame(&mut window, &rows, &mut detail, Vec::new());
    let left = drawn.all("11");
    assert!(
        left.iter().all(|rect| rect.right() < 0.0),
        "premise: \"11\" lies wholly left of the screen: {left:?}"
    );

    detail.go_to(CellKey {
        row: "a Midcup Grid".to_owned(),
        place: Place::Position {
            line: 0,
            group: 0,
            index: 2,
        },
    });
    let mut drawn = grid_frame(&mut window, &rows, &mut detail, Vec::new());
    // The scroll lands over the next frames: draw until the offset holds.
    let mut held = scroll_offset_of(&ctx);
    let mut settled = false;
    for _ in 0..120 {
        drawn = grid_frame(&mut window, &rows, &mut detail, Vec::new());
        let now = scroll_offset_of(&ctx);
        if now == held {
            settled = true;
            break;
        }
        held = now;
    }
    assert!(settled, "the scroll offset never held in 120 frames");
    let eleven = drawn.one("11");
    let screen = Rect::from_min_size(egui::Pos2::ZERO, window.screen);
    assert!(
        screen.contains_rect(eleven),
        "\"11\" wholly inside the screen: {eleven:?} vs {screen:?}"
    );
    // Brought in from the left, the cell lands where egui puts a rect scrolled into view:
    // its target, the cell grown by the outline's 2, one item spacing (8) inside the
    // view's left edge, here the screen's.
    assert!(
        (eleven.left() - (screen.left() + 8.0 + 2.0)).abs() < 0.01,
        "\"11\" 10 inside the view's left: {eleven:?}"
    );
}

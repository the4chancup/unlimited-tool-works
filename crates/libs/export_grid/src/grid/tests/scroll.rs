use super::*;

#[test]
fn only_the_rows_in_view_are_drawn() {
    let rows = vec![team_row(); 200];
    let drawn = draw(&COLUMNS, &rows, false);
    let labels = drawn.all("/a/").len();
    assert!((1..40).contains(&labels), "{labels} labels drawn");
}

#[test]
fn rows_taller_than_the_room_the_grid_has_overflow_it() {
    // 300 points hold the title row and about nine rows of 28.
    for (count, overflows) in [(30, true), (2, false)] {
        let mut window = Headless::new();
        window.screen = vec2(1280.0, 300.0);
        let rows = vec![team_row(); count];
        let (response, _) = window.frame_with(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
        assert_eq!(response.overflows, overflows, "{count} rows");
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

#[test]
fn the_title_row_stays_in_view_while_the_rows_scroll_under_it() {
    let rows = vec![team_row(); 40];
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
    // A 300 scroll leaves the topmost line in view cut by its top: its span still
    // intersects the view, so exactly one drawn label's top is above it.
    let rows = vec![team_row(); 40];
    let mut window = scrolling();
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    grid(Vec::new());
    grid(wheel(pos2(600.0, 300.0), vec2(0.0, -300.0)));
    let drawn = grid(Vec::new());
    let labels = drawn.all("/a/");
    let above = labels.iter().filter(|rect| rect.top() < 0.0).count();
    assert_eq!(above, 1, "the partly visible top row");
    assert!(
        labels.iter().all(|rect| rect.top() < 600.0),
        "no row drawn below the view"
    );
}

// A click on the tool's log line scrolls its cell into view under the title row, which
// stays put over the rows.
#[test]
fn a_go_to_scrolls_the_cell_to_just_under_the_title_row() {
    let rows = vec![team_row(); 40];
    let mut detail = Detail::default();
    let mut window = scrolling();
    let ctx = window.ctx.clone();
    let mut grid = |detail: &mut Detail, events| {
        let mut sources = Sources {
            catalog: &[],
            pictures: &mut |_| None,
        };
        window.frame(events, |ui| {
            show(
                ui,
                "grid",
                &COLUMNS,
                &rows,
                Painting::default(),
                detail,
                &mut sources,
            )
        })
    };
    // The first row's top in an unscrolled frame is the title row's bottom.
    let title_bottom = grid(&mut detail, Vec::new())
        .all("/a/")
        .iter()
        .map(egui::Rect::top)
        .fold(f32::INFINITY, f32::min);
    // A wheel delta under 8 points lands at once; a big one is smoothed over
    // frames, and each of those frames' wheel handling would keep clearing
    // the scroll-to-cell's target.
    let mut to_bottom = vec![egui::Event::PointerMoved(pos2(600.0, 300.0))];
    to_bottom.extend((0..90).map(|_| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -7.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::default(),
    }));
    grid(&mut detail, to_bottom);
    grid(&mut detail, Vec::new());
    assert!(
        scroll_offset_of(&ctx).y > 500.0,
        "premise: scrolled to the bottom: {:?}",
        scroll_offset_of(&ctx)
    );

    detail.go_to(CellKey {
        row: "a Midcup Grid".to_owned(),
        place: Place::Position {
            line: 0,
            group: 0,
            index: 0,
        },
    });
    grid(&mut detail, Vec::new());
    // The scroll lands over the next frames; run until the cell's top stops moving.
    let mut top = f32::MAX;
    let mut settled = false;
    for _ in 0..120 {
        let drawn = grid(&mut detail, Vec::new());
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
    let mut steps = vec![egui::Event::PointerMoved(pos2(600.0, 300.0))];
    steps.extend((0..10).map(|_| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -7.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::default(),
    }));
    grid(&mut detail, steps);
    grid(&mut detail, Vec::new());
    let offset = scroll_offset_of(&ctx).y;
    assert!(
        offset >= 28.0,
        "the wheel moved the view off the first row: {offset}"
    );
    grid(&mut detail, Vec::new());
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
    let rows = vec![team_row(); 40];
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
    let mut rows = vec![team_row(); 40];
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

// A member whose rows fill the grid's room exactly sees the log panel fold itself away on
// the first frame, though the last row already fits and nothing sits below it to scroll to.
#[test]
fn rows_that_fill_the_room_exactly_do_not_overflow_it() {
    // 20 rows of 28 under the 26.65625 title row are exactly a 586.65625 room high.
    let mut window = Headless::new();
    window.screen = vec2(1280.0, 586.65625);
    let rows = vec![team_row(); 20];
    let (response, _) = window.frame_with(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    assert!(
        !response.overflows,
        "rows as high as the room do not overflow it"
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
    players.extend(empty(20));
    lines[0].groups[0] = players;
    row
}

// A member who asks the grid to bring a cell into view (a log line's go-to) watches it
// stop at the wrong place, the asked cell never pulled under the title row.
#[test]
fn the_scroll_target_of_a_cell_past_its_groups_first_is_where_it_is_drawn() {
    let rows = [wide_lead_row()];
    let drawn = draw(&COLUMNS, &rows, false);
    let layout = Layout::new(&COLUMNS);
    let key = CellKey {
        row: "a Midcup Grid".to_owned(),
        place: Place::Position {
            line: 0,
            group: 0,
            index: 2,
        },
    };
    assert_eq!(
        cell_rect(&layout, &rows, &key, pos2(0.0, 26.65625)),
        Some(drawn.one("11")),
        "the scroll target is where the cell past a two-column position is drawn"
    );
}

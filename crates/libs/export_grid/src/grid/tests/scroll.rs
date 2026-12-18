use super::*;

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

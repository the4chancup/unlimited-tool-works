use super::*;

/// Three rows: `/one/`, two lines of cells, with Enable and Disable; `/two/`, a message
/// with a button of its own, with the longer Move to unused and Upgrade; and `/none/`,
/// with no action.
fn action_rows() -> [Row; 3] {
    let named = |name: &str, row: Row, actions: &[&'static str]| Row {
        key: name.to_owned(),
        label: Cell::new(name, CellState::FullOk),
        actions: actions.iter().map(|&label| plain_button(label)).collect(),
        ..row
    };
    let mut two_lines = team_row();
    let RowBody::Lines(lines) = &mut two_lines.body else {
        unreachable!("team_row has lines")
    };
    lines.push(lines[0].clone());
    [
        named("/one/", two_lines, &["Enable", "Disable"]),
        named(
            "/two/",
            asking_row(vec![plain_button("Full")]),
            &["Move to unused", "Upgrade"],
        ),
        named("/none/", team_row(), &[]),
    ]
}

#[test]
fn a_rows_actions_stand_in_the_last_column_on_its_first_line_and_report_their_label() {
    let rows = action_rows();
    let mut window = Headless::new();
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let column = drawn.one("Actions").left();
    for (row, first, second) in [
        ("/one/", "Enable", "Disable"),
        ("/two/", "Move to unused", "Upgrade"),
    ] {
        let line = drawn.one(row);
        let (left, right) = (drawn.one(first), drawn.one(second));
        assert_eq!(left.left(), column, "{first} under the column's title");
        assert_eq!(right.left(), left.right() + MESSAGE_GAP, "{second}");
        for button in [left, right] {
            assert!(
                (button.center().y - line.center().y).abs() <= 1.0,
                "{button:?} on {row}'s first line, {line:?}"
            );
        }
        for (at, label) in [(left.center(), first), (right.center(), second)] {
            assert_eq!(
                click(&mut window, &rows, at).row_button,
                Some(RowButton {
                    row: row.to_owned(),
                    label,
                })
            );
        }
    }
    let buttons = drawn
        .nodes
        .iter()
        .filter(|node| node.role() == egui::accesskit::Role::Button)
        .count();
    assert_eq!(buttons, 5, "the four actions and the message's Full");
}

#[test]
fn a_window_narrower_than_the_grid_scrolls_to_the_last_actions_right_edge() {
    let rows = action_rows();
    let mut window = Headless::new();
    window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    window.screen = vec2(700.0, 600.0);
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    let before = grid(Vec::new()).one("Upgrade");
    assert!(before.left() > 700.0, "premise: out of view, {before:?}");
    grid(wheel(pos2(300.0, 300.0), vec2(-100000.0, 0.0)));
    let after = grid(Vec::new()).one("Upgrade");
    // Half a pixel of play: the scroll stops on a whole one.
    assert!(
        (after.right() + RIGHT_MARGIN - 700.0).abs() <= 0.5,
        "the widest row's last button ends the margin short of the window's edge: {after:?}"
    );
}

#[test]
fn a_press_on_a_button_released_on_the_one_that_took_its_place_reports_nothing() {
    let row = |label| Row {
        actions: vec![plain_button(label)],
        ..team_row()
    };
    let mut window = Headless::new();
    let mut grid =
        |events, label| window.frame_with(events, |ui| plain(ui, &COLUMNS, &[row(label)], false));
    let at = grid(Vec::new(), "Disable").1.one("Disable").center();
    grid(press(at), "Disable");
    let (response, drawn) = grid(release(at), "Enable");
    assert!(drawn.one("Enable").contains(at), "premise: in its place");
    assert_eq!(response.row_button, None);
}

//! An export's head: its label, its names, its messages and its choice.

use super::*;

/// `row` with a choice showing its first option, its texts the row's own short ones.
fn choosing(row: Row) -> Row {
    Row {
        choice: Some(RowChoice {
            options: SHORT,
            picked: 0,
            tooltip: "What the two are".to_owned(),
            held: false,
            waits: "Once the check or the run ends",
        }),
        ..row
    }
}

/// /co/'s export stopped by a message saying `text`, with the button that opens the folder in
/// its way, and a choice.
fn stopped(text: &str) -> (Row, ExportMap) {
    let button = GridButton {
        waits: Some("Once the run ends"),
        ..plain_button("Open the existing folder")
    };
    let row = Row {
        body: RowBody::Messages(vec![RowMessage {
            text: text.to_owned(),
            tone: Tone::Error,
            buttons: vec![button],
        }]),
        ..choosing(co_row())
    };
    (row, co_map())
}

/// The combos `drawn` holds, from the top one down.
fn combos(drawn: &Drawn) -> Vec<&Node> {
    let nodes = drawn.nodes.iter();
    let mut found: Vec<&Node> = nodes.filter(|node| node.role() == Role::ComboBox).collect();
    found.sort_by(|a, b| bounds(a).top().total_cmp(&bounds(b).top()));
    found
}

// The label's window is titled as the label reads.
#[test]
fn the_label_opens_its_window_and_takes_the_pin_and_opens_nothing_under_its_menu() {
    let mut view = View::co(|row| row.label.open = Some(folder("co")));
    let label = view.idle().one("/co/");
    for menu_open in [true, false] {
        view.menu_open = menu_open;
        view.hover(label.center());
        view.window.time += 0.2;
        view.idle();
        let open = view.idle().all("/co/").len() == 2;
        assert_eq!(open, !menu_open, "menu open: {menu_open}");
        view.hover(MIDDLE);
        view.window.time += APART;
        view.idle();
    }
    let (_, drawn) = view.click(label.center());
    assert_eq!(badges(&drawn), [label.right_top() + vec2(-8.0, 8.0)]);
    let (response, _) = view.double_click(label.center());
    assert_eq!(response.open, Some(folder("co")));
}

#[test]
fn the_head_names_the_old_export_beside_the_label_and_the_upgraded_one_over_its_boxes() {
    let long = "a very long name ".repeat(6);
    let mut view = View::new(vec![(choosing(co_row()), co_map())]);
    let mut check = |old_name: &str, to: &str, cut: bool| {
        view.maps[0].old_name = old_name.to_owned();
        view.rows[0].label.to = Some(to.to_owned());
        let drawn = view.idle();
        let label = drawn.one("/co/");
        let combo = bounds(combos(&drawn)[0]);
        assert!(
            (combo.right() - 1272.0).abs() <= 0.5,
            "at the right end: {combo:?}"
        );
        for (text, left, right) in [
            (old_name, label.right() + 8.0, 488.32),
            (to, drawn.one("Kits/g1").left(), combo.left() - 7.5),
        ] {
            // Its node reads it whole.
            let node = drawn.one(text);
            let (painted, shown) = run(&drawn, text).expect("the name is painted");
            assert_eq!(painted, node);
            assert_eq!(painted.left(), left, "{text}");
            assert!(painted.right() <= right, "{text}: {painted:?}");
            assert!(
                (painted.center().y - label.center().y).abs() <= 1.0,
                "{text}"
            );
            assert_eq!(shown.ends_with('…'), cut, "{shown}");
        }
    };
    check("old_exports/co Midcup Map", "exports/co Midcup Map", false);
    check(
        &format!("old_exports/{long}"),
        &format!("exports/{long}"),
        true,
    );

    // A referee export has no choice, and its name the column's whole width.
    view.rows[0].choice = None;
    let (name, _) = run(&view.idle(), &format!("exports/{long}")).expect("the name is painted");
    assert!(
        (1264.0..=1272.0).contains(&name.right()),
        "less than a letter short of the end: {name:?}"
    );
}

#[test]
fn a_message_stands_in_the_head_in_place_of_the_map_and_wraps_short_of_its_button() {
    let short = "exports/co Midcup Map already exists";
    let long = "The export holds folders of two teams, so it cannot be told which one it is for";
    for text in [short, long] {
        let mut view = View::new(vec![stopped(text), one_player(A, "/a/", "03")]);
        let drawn = view.idle();
        assert!(drawn.all("Kit Configs/").is_empty(), "no box");
        assert!(drawn.all("exports/co Midcup Map").is_empty(), "no path");
        drawn.one("old_exports/co Midcup Map");
        let (label, message) = (drawn.one("/co/"), drawn.one(text));
        let painted = text_shape(&drawn, text);
        assert_eq!(
            painted.galley.job.sections[0].format.color,
            dark().error_fg_color
        );
        let lines = painted.galley.rows.len();
        assert_eq!(lines > 1, text == long, "premise: {lines} lines");
        assert_eq!(message.left(), drawn.one("Players/03 - Player 03").left());
        let first_line = message.top() + message.height() / lines as f32 / 2.0;
        assert!((first_line - label.center().y).abs() <= 1.0, "{message:?}");
        let button = drawn.one("Open the existing folder");
        let combo = combos(&drawn)[0];
        assert_eq!(combo.value(), Some("Full export"), "the maps' own words");
        assert!(
            (button.left() - message.right() - 8.0).abs() <= 1.0,
            "{button:?}"
        );
        assert!(button.right() <= bounds(combo).left() - 7.0, "{button:?}");
        let line_height = message.height() / lines as f32;
        let taller = drawn.one("/a/").top() - label.top() - (26.0 + 26.0);
        let expected = line_height * (lines - 1) as f32;
        assert!((taller - expected).abs() < 0.01, "{taller}, {expected}");

        let (response, _) = view.click(button.center());
        let clicked = response.row_button.expect("the click is reported");
        assert_eq!(
            (clicked.row.as_str(), clicked.label),
            (CO, "Open the existing folder")
        );
    }
}

#[test]
fn a_second_message_stands_under_the_first_one_s_last_line() {
    let long = "The export holds folders of two teams, so it cannot be told which one it is for";
    let second = "It holds no player either";
    for first in ["exports/co Midcup Map already exists", long] {
        let (mut row, map) = stopped(first);
        let RowBody::Messages(messages) = &mut row.body else {
            unreachable!("the row is messages")
        };
        messages.push(RowMessage {
            text: second.to_owned(),
            tone: Tone::Error,
            buttons: vec![plain_button("Show the export")],
        });
        let drawn = View::new(vec![(row, map)]).idle();
        let (above, under) = (drawn.one(first), drawn.one(second));
        let lines = text_shape(&drawn, first).galley.rows.len();
        assert_eq!(lines > 1, first == long, "premise: {lines} lines");
        let line_height = above.height() / lines as f32;
        let expected = 26.0 + line_height * (lines - 1) as f32;
        let lower = under.top() - above.top();
        assert!((lower - expected).abs() < 0.01, "{lower}, {expected}");
        let button = drawn.one("Show the export");
        assert!(
            (button.center().y - under.center().y).abs() <= 1.0,
            "{button:?} beside {under:?}"
        );
    }
}

#[test]
fn a_waiting_button_and_a_choice_are_greyed_during_a_check_or_a_run() {
    for (checking, running) in [(false, false), (true, false), (false, true)] {
        let case = format!("checking {checking}, running {running}");
        let greyed = checking || running;
        let mut view = View::new(vec![stopped("exports/co Midcup Map already exists")]);
        (view.checking, view.running) = (all_or_none(checking), running);
        let drawn = view.idle();
        let combo = combos(&drawn)[0];
        assert_eq!(combo.is_disabled(), greyed, "{case}: the choice");
        let at = bounds(combo).center();
        let button = drawn.one("Open the existing folder").center();
        let (response, _) = view.click(button);
        assert_eq!(response.row_button.is_some(), !greyed, "{case}: the button");
        let (_, list) = view.click(at);
        let open = !list.all("Midcup export").is_empty();
        assert_eq!(open, !greyed, "{case}: the list");
    }
}

#[test]
fn a_pick_is_reported_by_its_row_and_its_place_among_the_options() {
    let (row, map) = one_player(A, "/a/", "03");
    let mut view = View::new(vec![(choosing(co_row()), co_map()), (choosing(row), map)]);
    let at = bounds(combos(&view.idle())[1]).center();
    let (_, list) = view.click(at);
    let item = list.one("Midcup export").center();
    let (response, drawn) = view.click(item);
    let row = A.to_owned();
    assert_eq!(response.picked, Some(RowPick { row, option: 1 }));
    // The view changes nothing itself: the row still says what it said.
    let shown: Vec<_> = combos(&drawn).iter().map(|combo| combo.value()).collect();
    assert_eq!(shown, [Some("Full export"); 2]);
}

#[test]
fn an_export_not_read_yet_is_its_head_alone_with_no_upgraded_name() {
    let mut row = choosing(co_row());
    row.label.to = None;
    row.body = RowBody::Lines(Vec::new());
    let map = ExportMap {
        old: Vec::new(),
        upgraded: Vec::new(),
        lines: Vec::new(),
        ..co_map()
    };
    let mut view = View::new(vec![(row, map), one_player(A, "/a/", "03")]);
    let drawn = view.idle();
    drawn.one("old_exports/co Midcup Map");
    assert_eq!(combos(&drawn).len(), 1);
    let names = drawn.nodes.iter().filter_map(|node| node.value());
    let upgraded: Vec<_> = names.filter(|text| text.starts_with("exports/")).collect();
    assert!(
        upgraded.iter().all(|text| *text == "exports/a Midcup Grid"),
        "{upgraded:?}"
    );
    let label = drawn.one("/co/");
    assert_eq!(drawn.one("/a/").top(), label.bottom() + 26.0);
}

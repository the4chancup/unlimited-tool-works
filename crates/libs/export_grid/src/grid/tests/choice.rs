//! A row's choice: where its combo stands, what it reports, when it is greyed, and its open list
//! while the grid scrolls or a check starts.

use egui::accesskit::{Node, Role};

use super::*;
use crate::rows::RowChoice;
use crate::testing::bounds;

const TIP: &str = "What the two are";
const WAITS: &str = "Once the check or the run ends";

/// `row` with the label `label`, its key [`key`]'s, and a choice showing the option `picked`.
fn choosing(label: &str, picked: usize, row: Row) -> Row {
    Row {
        key: key(label),
        label: Cell::new(label, CellState::FullOk),
        choice: Some(RowChoice {
            options: &["Full", "Midcup"],
            picked,
            tooltip: TIP.to_owned(),
            held: false,
            waits: WAITS,
        }),
        ..row
    }
}

/// The key of [`choosing`]'s row, which its label does not show.
fn key(label: &str) -> String {
    format!("{label} Spring")
}

/// The combos `drawn` holds, from the top one down.
fn combos(drawn: &Drawn) -> Vec<&Node> {
    let nodes = drawn.nodes.iter();
    let mut found: Vec<&Node> = nodes.filter(|node| node.role() == Role::ComboBox).collect();
    found.sort_by(|a, b| bounds(a).top().total_cmp(&bounds(b).top()));
    found
}

/// The open list's item `text`; `None` when no list is open.
fn item(drawn: &Drawn, text: &str) -> Option<Rect> {
    let mut nodes = drawn.nodes.iter();
    let found = nodes.find(|node| node.role() == Role::Button && node.label() == Some(text));
    found.map(bounds)
}

/// A click on the combo at `index` from the top, then a frame that draws the list it opens.
fn open_list(window: &mut Headless, rows: &[Row], index: usize, painting: Painting<'_>) -> Drawn {
    let mut idle = || window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, rows, painting));
    let at = bounds(combos(&idle())[index]).center();
    click_with(window, rows, at, painting);
    window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, rows, painting))
}

/// Whether `tooltip` shows while the pointer rests on `at`.
fn says(
    window: &mut Headless,
    rows: &[Row],
    at: Pos2,
    painting: Painting<'_>,
    tooltip: &str,
) -> bool {
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    let mut frame = |events| window.frame(events, |ui| plain_with(ui, &COLUMNS, rows, painting));
    frame(vec![egui::Event::PointerMoved(at)]);
    (0..5).any(|_| !frame(Vec::new()).all(tooltip).is_empty())
}

#[test]
fn a_choice_stands_in_the_last_column_in_the_middle_of_its_row_s_lines() {
    let mut three_lines = team_row();
    let RowBody::Lines(lines) = &mut three_lines.body else {
        unreachable!("team_row has lines")
    };
    lines.extend([lines[0].clone(), lines[0].clone()]);
    let rows = [
        choosing("/a/", 0, three_lines),
        choosing("/co/", 1, team_row()),
    ];
    let mut window = Headless::new();
    let (needed, drawn) = window.frame_with(Vec::new(), |ui| {
        plain(ui, &COLUMNS, &rows, false);
        combo_width(ui, ["Midcup"])
    });
    let found = combos(&drawn);
    assert_eq!(found.len(), 2);
    for (combo, (label, shown, lines)) in found
        .iter()
        .zip([("/a/", "Full", 3.0), ("/co/", "Midcup", 1.0)])
    {
        let place = bounds(combo);
        assert_eq!(combo.value(), Some(shown), "{label}");
        assert_eq!(place.left(), drawn.one("Actions").left(), "{label}");
        let height = lines * (SQUARE + SPACING) - SPACING;
        let middle = drawn.one(label).top() + height / 2.0;
        let off = (place.center().y - middle).abs();
        assert!(off <= 1.0, "{label}: {off} off its lines' middle");
        // Half a pixel of play: a widget's edges stand on whole ones.
        let width = place.width();
        assert!((width - needed).abs() <= 0.5, "{label}: {width}, {needed}");
        let names = combo.labelled_by().iter();
        let names: Vec<_> = names
            .map(|id| drawn.ids.iter().position(|other| other == id))
            .map(|at| drawn.nodes[at.expect("the label's node is drawn")].value())
            .collect();
        assert_eq!(names, [Some(label)], "its name to a screen reader");
    }
}

#[test]
fn a_window_narrower_than_the_grid_scrolls_to_the_choice_s_right_edge() {
    let rows = [choosing("/a/", 0, team_row())];
    let mut window = Headless::new();
    window.screen = vec2(700.0, 600.0);
    let mut grid = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    let before = bounds(combos(&grid(Vec::new()))[0]);
    assert!(before.left() > 700.0, "premise: out of view, {before:?}");
    grid(wheel(pos2(300.0, 300.0), vec2(-100000.0, 0.0)));
    let after = bounds(combos(&grid(Vec::new()))[0]);
    // Half a pixel of play: the scroll stops on a whole one.
    assert!(
        (after.right() + RIGHT_MARGIN - 700.0).abs() <= 0.5,
        "the combo ends the margin short of the window's edge: {after:?}"
    );
}

#[test]
fn another_option_than_the_one_shown_reports_its_row_and_the_option() {
    let rows = [
        choosing("/a/", 0, team_row()),
        choosing("/co/", 1, team_row()),
    ];
    let idle = idle();
    for (index, text, option) in [
        (0, "Full", None),
        (0, "Midcup", Some(1)),
        (1, "Full", Some(0)),
        (1, "Midcup", None),
    ] {
        let mut window = Headless::new();
        let list = open_list(&mut window, &rows, index, idle);
        let at = item(&list, text).expect("the open list").center();
        let row = rows[index].key.clone();
        let case = format!("{text} in {row}");
        let picked = option.map(|option| RowPick { row, option });
        assert_eq!(click(&mut window, &rows, at).picked, picked, "{case}");
        let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
        assert_eq!(item(&drawn, "Full"), None, "{case}: the list closed");
        // The grid changes nothing itself: the rows still say what they said.
        let shown = combos(&drawn).into_iter().map(|combo| combo.value());
        let shown: Vec<_> = shown.collect();
        assert_eq!(shown, [Some("Full"), Some("Midcup")], "{case}");
    }
}

#[test]
fn a_notch_of_the_wheel_picks_the_next_option_and_stops_at_the_last() {
    for (shown, option) in [(0, Some(1)), (1, None)] {
        let rows = [choosing("/a/", shown, team_row())];
        let mut window = Headless::new();
        let mut frame =
            |events| window.frame_with(events, |ui| plain_with(ui, &COLUMNS, &rows, idle()));
        let at = bounds(combos(&frame(Vec::new()).1)[0]).center();
        frame(vec![egui::Event::PointerMoved(at)]);
        let picked = frame(wheel(at, vec2(0.0, -50.0))).0.picked;
        let row = key("/a/");
        let expected = option.map(|option| RowPick { row, option });
        assert_eq!(picked, expected, "from option {shown}");
    }
}

/// A grid with nothing in flight.
fn idle() -> Painting<'static> {
    Painting::default()
}

#[test]
fn a_greyed_choice_opens_no_list_and_says_why() {
    let checking = Painting {
        checking: Checking::EveryRow,
        ..idle()
    };
    let running = Painting {
        running: true,
        ..idle()
    };
    for (held, painting, greyed, tooltip) in [
        (false, idle(), false, TIP),
        (false, checking, true, WAITS),
        (false, running, true, WAITS),
        (true, idle(), true, TIP),
        (true, checking, true, TIP),
        (true, running, true, TIP),
    ] {
        let case = format!("held {held}, {painting:?}");
        let mut row = choosing("/a/", 0, team_row());
        row.choice.as_mut().expect("the row has a choice").held = held;
        let rows = [row];
        let mut window = Headless::new();
        let drawn = window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, painting));
        let combo = combos(&drawn)[0];
        assert_eq!(combo.is_disabled(), greyed, "{case}");
        let at = bounds(combo).center();
        let other = if tooltip == TIP { WAITS } else { TIP };
        assert!(says(&mut window, &rows, at, painting, tooltip), "{case}");
        assert!(!says(&mut window, &rows, at, painting, other), "{case}");
        let list = open_list(&mut window, &rows, 0, painting);
        assert_eq!(item(&list, "Midcup").is_none(), greyed, "{case}: its list");
    }
}

#[test]
fn a_check_of_one_row_leaves_the_other_rows_choices_open() {
    let rows = [
        choosing("/a/", 0, team_row()),
        choosing("/co/", 0, team_row()),
    ];
    let keys = BTreeSet::from([key("/a/")]);
    let painting = Painting {
        checking: Checking::Rows(&keys),
        ..idle()
    };
    let list = open_list(&mut Headless::new(), &rows, 1, painting);
    let greyed: Vec<bool> = combos(&list)
        .iter()
        .map(|node| node.is_disabled())
        .collect();
    assert_eq!(greyed, [true, false]);
    assert!(item(&list, "Midcup").is_some(), "/co/'s list opens");
}

// A check can start with no click of the member's: the Export upgrader's does when its folder
// changes. The row the pick would name is then being read.
#[test]
fn a_check_that_starts_closes_an_open_list_and_takes_no_pick_from_it() {
    let rows = [choosing("/a/", 0, team_row())];
    let mut window = Headless::new();
    let list = open_list(&mut window, &rows, 0, idle());
    let at = item(&list, "Midcup").expect("premise: open").center();
    window.frame(press(at), |ui| plain(ui, &COLUMNS, &rows, false));
    let (response, _) = window.frame_with(release(at), |ui| plain(ui, &COLUMNS, &rows, true));
    assert_eq!(response.picked, None, "the click ended in the check");

    let mut window = Headless::new();
    open_list(&mut window, &rows, 0, idle());
    window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, true));
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, true));
    assert_eq!(item(&drawn, "Midcup"), None, "the check closed the list");
}

// No cell sweeps during a run, so only the closed list asks for the frame that draws it gone.
#[test]
fn a_run_that_starts_closes_an_open_list_with_no_input_after_it() {
    let rows = [choosing("/a/", 0, team_row())];
    let running = Painting {
        running: true,
        ..idle()
    };
    let mut window = Headless::new();
    open_list(&mut window, &rows, 0, idle());
    // The list's own first frames ask for repaints too.
    for _ in 0..5 {
        window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    }
    let open = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    assert!(item(&open, "Midcup").is_some(), "premise: open");
    assert_eq!(open.repaint_delay, Duration::MAX, "premise: at rest");
    let closing = window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, running));
    assert_eq!(closing.repaint_delay, Duration::ZERO);
    let closed = window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, running));
    assert_eq!(item(&closed, "Midcup"), None);
    // egui draws two frames for one request: `closed`, then this one.
    let after = window.frame(Vec::new(), |ui| plain_with(ui, &COLUMNS, &rows, running));
    assert_eq!(after.repaint_delay, Duration::MAX, "at rest again");
}

#[test]
fn an_open_list_stays_its_row_s_while_the_grid_scrolls() {
    let rows: Vec<Row> = (1..=40)
        .map(|number| choosing(&format!("/{number}/"), 0, team_row()))
        .collect();
    let mut window = Headless::new();
    window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let list = open_list(&mut window, &rows, 9, idle());
    assert!(item(&list, "Midcup").is_some(), "premise: open");
    assert!(
        !list.all("/1/").is_empty(),
        "premise: the first row is drawn"
    );
    let mut frame = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    // egui scrolls by a delta this small at once, and spreads a larger one over the next frames.
    let small = wheel(pos2(300.0, 500.0), vec2(0.0, -7.0));
    frame(vec![small; 10].concat());
    let drawn = frame(Vec::new());
    assert!(drawn.all("/1/").is_empty(), "premise: scrolled out of view");
    let at = item(&drawn, "Midcup")
        .expect("the list stays open")
        .center();
    let row = key("/10/");
    let picked = click(&mut window, &rows, at).picked;
    assert_eq!(picked, Some(RowPick { row, option: 1 }));
}

#[test]
fn a_list_whose_row_goes_behind_the_title_row_closes() {
    let rows: Vec<Row> = (1..=40)
        .map(|number| choosing(&format!("/{number}/"), 0, team_row()))
        .collect();
    let mut window = Headless::new();
    let list = open_list(&mut window, &rows, 0, idle());
    assert!(item(&list, "Midcup").is_some(), "premise: open");
    let row = list.one("/1/");
    let title = list.one("Actions").bottom() + SPACING;
    let behind = row.bottom() + 1.0 - title;
    let mut frame = |events| window.frame(events, |ui| plain(ui, &COLUMNS, &rows, false));
    // egui scrolls by a delta this small at once, and spreads a larger one over the next frames.
    let turns = behind.ceil() as usize;
    let small = wheel(pos2(300.0, 500.0), vec2(0.0, -1.0));
    frame(vec![small; turns].concat());
    let drawn = frame(Vec::new());
    let second = drawn.one("/2/");
    assert!(second.top() < row.bottom(), "premise: scrolled, {second:?}");
    assert!(second.top() > title, "premise: the next row is in sight");
    assert!(drawn.all("/1/").is_empty(), "the hidden row is not drawn");
    assert!(item(&drawn, "Midcup").is_none(), "its list is closed");
}

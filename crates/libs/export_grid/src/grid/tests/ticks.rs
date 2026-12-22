//! The checkboxes' column: where it stands, what moves right of it, and the scroll to a cell
//! beside it.

use egui::accesskit::{Node, Role};

use super::*;
use crate::testing::bounds;

const TOOLTIP: &str = "Compile this export at the next Compile";

/// The Compiler's columns with the checkboxes' one.
const TICK_COLUMNS: Columns = Columns {
    tick_tooltip: Some(TOOLTIP),
    ..COLUMNS
};

/// `row` named `key` by its key and its label, its box `tick`.
fn ticking(key: &str, tick: Option<bool>, row: Row) -> Row {
    Row {
        key: key.to_owned(),
        tick,
        label: Cell::new(key, CellState::FullOk),
        ..row
    }
}

/// The checkboxes `drawn` holds, from the top one down, each with its node's index.
fn boxes(drawn: &Drawn) -> Vec<(usize, &Node)> {
    let mut found: Vec<(usize, &Node)> = drawn
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.role() == Role::CheckBox)
        .collect();
    found.sort_by(|a, b| bounds(a.1).top().total_cmp(&bounds(b.1).top()));
    found
}

// The boxes' column pushes the label and all that follows it 14 to the right: its box stands 4
// from the grid's edge and 4 from the label, which stands at 8 without it.
#[test]
fn the_boxes_stand_left_of_the_labels_and_move_every_other_column_as_far() {
    let mut two_lines = team_row();
    let RowBody::Lines(lines) = &mut two_lines.body else {
        unreachable!("team_row has lines")
    };
    lines.push(lines[0].clone());
    let actions = vec![plain_button("Disable")];
    let rows = [
        ticking(
            "/a/",
            Some(true),
            Row {
                actions,
                ..two_lines
            },
        ),
        ticking("/co/", Some(false), team_row()),
        ticking("/v/", None, asking_row(vec![plain_button("Full")])),
    ];
    let without = draw(&COLUMNS, &rows, false);
    let with = draw(&TICK_COLUMNS, &rows, false);
    assert!(
        boxes(&without).is_empty(),
        "no column, whatever the rows' ticks"
    );

    let found = boxes(&with);
    assert_eq!(found.len(), 2, "/v/ has no box");
    for ((_, node), (label, ticked)) in found.iter().zip([("/a/", true), ("/co/", false)]) {
        let label = with.one(label);
        // The first line's centre: a square starts at the label's top on it.
        let centre = pos2(4.0 + 7.0, label.top() + SQUARE / 2.0);
        let square = Rect::from_center_size(centre, vec2(14.0, 14.0));
        assert_eq!(bounds(node), square, "{label:?}");
        assert_eq!(label.left(), square.right() + 4.0);
        let toggled = egui::accesskit::Toggled::from(ticked);
        assert_eq!(node.toggled(), Some(toggled), "{label:?}");
    }

    for text in [
        "Team",
        "ID",
        "Players",
        "Portraits",
        "Kits",
        "Actions",
        "/a/",
        "/co/",
        "/v/",
        "Disable",
        "Full or Midcup?",
        "Full",
        "702",
        "01",
        "03",
        "1/2",
        "GK",
    ] {
        let sorted = |drawn: &Drawn| {
            let mut found = drawn.all(text);
            found.sort_by(|a, b| a.top().total_cmp(&b.top()));
            found
        };
        let moved: Vec<Rect> = sorted(&without)
            .into_iter()
            .map(|rect| rect.translate(vec2(14.0, 0.0)))
            .collect();
        assert!(!moved.is_empty(), "{text}");
        assert_eq!(sorted(&with), moved, "{text}");
    }
    let stroke = dark().widgets.noninteractive.bg_stroke;
    let moved: Vec<[Pos2; 2]> = lines_of(&without, stroke, 14.0);
    assert_eq!(moved.len(), 2, "the two vertical lines");
    assert_eq!(lines_of(&with, stroke, 0.0), moved);
}

/// The lines `drawn` holds in `stroke`, moved `right`.
fn lines_of(drawn: &Drawn, stroke: egui::Stroke, right: f32) -> Vec<[Pos2; 2]> {
    crate::testing::lines(drawn, stroke)
        .into_iter()
        .map(|ends| ends.map(|end| end + vec2(right, 0.0)))
        .collect()
}

#[test]
fn a_screen_reader_names_a_box_by_its_row_s_label() {
    let rows = [
        ticking("/a/", Some(true), team_row()),
        ticking("/co/", Some(true), team_row()),
    ];
    let drawn = draw(&TICK_COLUMNS, &rows, false);
    let found = boxes(&drawn);
    assert_eq!(found.len(), 2);
    for ((_, node), label) in found.iter().zip(["/a/", "/co/"]) {
        let names: Vec<Option<&str>> = node
            .labelled_by()
            .iter()
            .map(|id| {
                let at = drawn.ids.iter().position(|other| other == id);
                drawn.nodes[at.expect("the label's node is drawn")].value()
            })
            .collect();
        assert_eq!(names, [Some(label)]);
        assert_eq!(
            node.label(),
            None,
            "a text of its own would be read instead"
        );
    }
}

#[test]
fn a_box_s_tooltip_is_the_column_s() {
    let mut window = Headless::new();
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    let rows = [ticking("/a/", Some(true), team_row())];
    let mut frame = |events| window.frame(events, |ui| plain(ui, &TICK_COLUMNS, &rows, false));
    let at = bounds(boxes(&frame(Vec::new()))[0].1).center();
    frame(vec![egui::Event::PointerMoved(at)]);
    let shown = (0..5).any(|_| !frame(Vec::new()).all(TOOLTIP).is_empty());
    assert!(shown, "the pointer rests on the box");
}

// A click on a log line scrolls to its cell: the target is where the cell is drawn.
#[test]
fn a_cell_is_scrolled_to_where_it_stands_beside_the_boxes() {
    let rows = [ticking("/a/", Some(true), team_row())];
    let drawn = draw(&TICK_COLUMNS, &rows, false);
    let layout = Layout::new(&TICK_COLUMNS);
    for (text, place) in [
        ("/a/", Place::Label),
        (
            "03",
            Place::Position {
                line: 0,
                group: 0,
                index: 2,
            },
        ),
        (
            "GK",
            Place::Position {
                line: 0,
                group: 2,
                index: 0,
            },
        ),
    ] {
        let key = CellKey {
            row: "/a/".to_owned(),
            place,
        };
        let target = cell_rect(&layout, &rows, &key, pos2(0.0, 26.65625));
        assert_eq!(target, Some(drawn.one(text)), "{text}");
    }
}

// A member going down the boxes by keyboard keeps their place when the grid scrolls the rows
// above out of view.
#[test]
fn a_box_keeps_the_keyboard_s_focus_when_a_row_above_it_goes() {
    let mut rows = vec![
        ticking("/a/", Some(true), team_row()),
        ticking("/co/", Some(true), team_row()),
    ];
    let mut window = Headless::new();
    let mut focused = |rows: &[Row], events| {
        let drawn = window.frame(events, |ui| plain(ui, &TICK_COLUMNS, rows, false));
        let focus = window.ctx.memory(|memory| memory.focused());
        let found = boxes(&drawn);
        found
            .iter()
            .position(|(index, _)| focus.is_some_and(|id| id.accesskit_id() == drawn.ids[*index]))
    };
    let tab = || {
        vec![egui::Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]
    };
    focused(&rows, Vec::new());
    // egui moves the focus over every widget that takes a click, the cells among them.
    let reached = (0..30).any(|_| {
        focused(&rows, tab());
        focused(&rows, Vec::new()) == Some(1)
    });
    assert!(reached, "premise: Tab reaches /co/'s box");
    rows.remove(0);
    assert_eq!(focused(&rows, Vec::new()), Some(0), "/co/'s box, now first");
    assert_eq!(focused(&rows, Vec::new()), Some(0));
}

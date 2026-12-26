//! The maps' lines and the dimming around the box under the pointer.

use super::*;

/// The width and the colour the line from the old box `from` to the upgraded box `to` is
/// painted in, and its dash and gap when it is dashed. Panics when it is not painted from the
/// middle of the one's right edge to the middle of the other's left one.
fn line_between(drawn: &Drawn, from: &str, to: &str) -> (f32, Color32, Option<[f32; 2]>) {
    let start = drawn.one(from).right_center();
    let end = drawn.one(to).left_center();
    for shape in &drawn.shapes {
        if let Shape::CubicBezier(curve) = shape
            && curve.points[0] == start
            && curve.points[3] == end
        {
            let CubicBezierShape { points, stroke, .. } = curve;
            assert!(!curve.closed, "nothing leads back to its start");
            let middle = (start.x + end.x) / 2.0;
            assert_eq!(points[1], pos2(middle, start.y), "it leaves level");
            assert_eq!(points[2], pos2(middle, end.y), "it arrives level");
            let egui::epaint::ColorMode::Solid(colour) = stroke.color else {
                panic!("a line of one colour")
            };
            return (stroke.width, colour, None);
        }
    }
    // The dashes of one line, in the order they are painted.
    let dashes: Vec<([Pos2; 2], Stroke)> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::LineSegment { points, stroke } => Some((*points, *stroke)),
            _ => None,
        })
        .skip_while(|(points, _)| points[0] != start)
        .take_while(|(points, _)| points[0].x < end.x)
        .collect();
    let (dashes, strokes): (Vec<_>, Vec<_>) = dashes.into_iter().unzip();
    let Some(stroke) = strokes.first() else {
        panic!("no line from {from} to {to}")
    };
    let nearest = dashes
        .iter()
        .map(|points| points[1].distance(end))
        .fold(f32::INFINITY, f32::min);
    assert!(nearest < 8.0, "the dashes end {nearest} from {to}");
    (stroke.width, stroke.color, Some(first_dash(&dashes)))
}

#[test]
fn a_line_joins_its_boxes_in_its_kind_s_colour_dashed_for_what_is_not_carried_or_only_read() {
    let visuals = dark();
    let colours = palette(&visuals);
    let drawn = View::co(|_| {}).idle();
    for (from, to, colour, dashes) in [
        (
            "Faces/XXX01 - Player 01",
            "Players/01 - Player 01",
            colours.map_players,
            None,
        ),
        (
            "Faces/XXX02 - Player 02",
            "Players/02 - Player 02",
            colours.map_items,
            None,
        ),
        ("Kit Configs/", "Kits/p1", colours.map_kits, None),
        ("co Note.txt", "colors.txt", colours.map_team_files, None),
        (
            "co Note.txt",
            "Kits/g1",
            colours.map_team_files,
            Some([6.0, 5.0]),
        ),
        (
            "Readme.txt",
            "Not carried",
            colours.map_left_out,
            Some([5.0, 4.0]),
        ),
    ] {
        let line = line_between(&drawn, from, to);
        assert_eq!(
            line,
            (1.5, colour.gamma_multiply(0.4), dashes),
            "{from} to {to}"
        );
    }
}

// The upgraded box decides: one is not written while its old box is, and one is while its old
// box is not.
#[test]
fn a_line_is_strong_once_its_upgraded_box_is_written() {
    let colours = palette(&dark());
    for (state, written) in [
        (CellState::Done, true),
        (CellState::DoneWithWarnings, true),
        // A run that skipped the export.
        (CellState::Blocked, false),
    ] {
        let mut view = View::co(|row| {
            cell_mut(row, 0).state = state;
            cell_mut(row, 3).state = state;
        });
        view.maps[0].upgraded[0].cells = vec![place(0), place(1)];
        let drawn = view.idle();
        let resting = colours.map_kits.gamma_multiply(0.4);
        let reached = if written { colours.map_kits } else { resting };
        for (from, to, colour) in [
            ("Kit Configs/", "Kits/p1", reached),
            ("Kit Configs/", "Kits/g1", resting),
            (
                "Faces/XXX01 - Player 01",
                "Players/01 - Player 01",
                colours.map_players.gamma_multiply(0.4),
            ),
        ] {
            let line = line_between(&drawn, from, to);
            assert_eq!(line, (1.5, colour, None), "{state:?}: {from} to {to}");
        }
        // The upgraded text is weak until then, and an old box's never is.
        for (text, weak) in [
            ("Kits/p1", !written),
            ("Kits/g1", true),
            ("Players/01 - Player 01", true),
            ("Kit Configs/", false),
        ] {
            let visuals = dark();
            let colour = if weak {
                visuals.weak_text_color()
            } else {
                visuals.text_color()
            };
            let painted = text_shape(&drawn, text).galley.job.sections[0].format.color;
            assert_eq!(painted, colour, "{state:?}: {text}");
        }
    }
}

/// Which of `texts`' boxes are drawn at full strength; panics on one that is neither that nor
/// dimmed to 15%.
fn full<'a>(drawn: &Drawn, texts: &[&'a str]) -> Vec<&'a str> {
    let fill = palette(&dark()).faint_fill;
    let is_full = |text: &&str| match drawn.fill_at(drawn.one(text)) {
        Some(painted) if painted == fill => true,
        painted => {
            assert_eq!(painted, Some(fill.gamma_multiply(0.15)), "{text}");
            false
        }
    };
    texts.iter().copied().filter(is_full).collect()
}

#[test]
fn the_box_under_the_pointer_keeps_its_lines_and_their_other_ends_and_dims_the_rest() {
    let colours = palette(&dark());
    let mut row = co_row();
    // A line that a run has made strong is dimmed too.
    cell_mut(&mut row, 0).state = CellState::Done;
    let mut view = View::new(vec![(row, co_map()), one_player(A, "/a/", "03")]);
    let own = [
        "Kit Configs/",
        "Kits/g1",
        "Kits/p1",
        "co Note.txt",
        "colors.txt",
        "Faces/XXX01 - Player 01",
        "Players/01 - Player 01",
    ];
    let others = ["Faces/XXX03 - Player 03", "Players/03 - Player 03"];
    let drawn = view.idle();
    assert_eq!(full(&drawn, &own), own, "premise: nothing dimmed at rest");
    let player_line = line_between(&drawn, "Faces/XXX01 - Player 01", "Players/01 - Player 01");
    assert_eq!(
        player_line,
        (1.5, colours.map_players, None),
        "premise: strong"
    );
    let (kits, players) = (
        drawn.one("Kit Configs/"),
        drawn.one("Players/01 - Player 01"),
    );

    let drawn = view.hover(kits.center());
    assert_eq!(full(&drawn, &own), ["Kit Configs/", "Kits/g1", "Kits/p1"]);
    assert_eq!(full(&drawn, &others), others, "another export is untouched");
    let kit_line = line_between(&drawn, "Kit Configs/", "Kits/p1");
    assert_eq!(kit_line, (2.5, colours.map_kits, None));
    let player_line = line_between(&drawn, "Faces/XXX01 - Player 01", "Players/01 - Player 01");
    assert_eq!(
        player_line,
        (1.5, colours.map_players.gamma_multiply(0.15), None)
    );
    let other_line = line_between(&drawn, others[0], others[1]);
    assert_eq!(
        other_line,
        (1.5, colours.map_players.gamma_multiply(0.4), None)
    );
    let label = drawn.fill_at(drawn.one("/co/"));
    assert_eq!(label, Some(colours.grid_full_ok), "the head is untouched");

    // An upgraded box keeps its own as an old one does, at once when it takes the pointer over.
    let drawn = view.frame(vec![Event::PointerMoved(players.center())]).1;
    let ends = ["Faces/XXX01 - Player 01", "Players/01 - Player 01"];
    assert_eq!(full(&drawn, &own), ends);
}

#[test]
fn a_box_with_no_line_stays_lit_under_the_pointer() {
    let mut view = View::co(|_| {});
    view.maps[0].lines.clear();
    let boxes = ["Kit Configs/", "Kits/p1"];
    let kits = view.idle().one(boxes[0]).center();
    let drawn = view.hover(kits);
    assert_eq!(full(&drawn, &boxes), ["Kit Configs/"]);
}

#[test]
fn the_dimming_ends_120_ms_after_the_pointer_has_left_the_box() {
    let mut view = View::co(|_| {});
    let kits = view.idle().one("Kit Configs/").center();
    view.hover(kits);
    // A pointer that rested: the wait counts from its leaving.
    view.window.time += 5.0;
    view.idle();
    view.window.time += 5.0;
    let left = view.window.time;
    view.frame(vec![Event::PointerMoved(MIDDLE)]);
    // egui draws a frame of its own after one with input.
    view.idle();
    let boxes = ["Kit Configs/", "co Note.txt"];
    view.window.time = left + 0.1;
    let drawn = view.idle();
    assert_eq!(full(&drawn, &boxes), ["Kit Configs/"], "100 ms after");
    let again = drawn.repaint_delay.as_secs_f64();
    assert!((0.015..=0.021).contains(&again), "a frame asked in {again}");
    view.window.time = left + 0.13;
    let drawn = view.idle();
    assert_eq!(full(&drawn, &boxes), boxes, "130 ms after");
    assert_eq!(drawn.repaint_delay, Duration::MAX, "and none after that");
}

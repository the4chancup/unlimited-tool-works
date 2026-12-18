use std::time::Duration;

use color_tools::icon::pattern_shapes;

use super::*;
use crate::cells::{CellSize, KitIcon, SizeKind, TextSize, Unit, look, size_fill};
use crate::testing::{
    COLUMNS, Drawn, GROUPS, Headless, dark, lines, press, release, text_shape, wheel,
};

mod access;
mod scroll;

/// A checked cell showing `text`.
fn checked(text: &str) -> Position {
    Position::Cell(Box::new(Cell::new(text, CellState::FullOk)))
}

/// `count` empty positions.
fn empty(count: usize) -> Vec<Position> {
    vec![Position::Empty; count]
}

/// /a/'s row, 702: players 01 and 03, its portraits `1/2`, its goalkeeper kit.
fn team_row() -> Row {
    let mut players = vec![checked("01"), Position::Empty, checked("03")];
    players.extend(empty(20));
    let portraits = Cell {
        width: Width::Wide,
        ..Cell::new("1/2", CellState::FullOk)
    };
    let mut kits = vec![checked("GK")];
    kits.extend(empty(9));
    Row {
        key: "a Midcup Grid".to_owned(),
        label: Cell::new("/a/", CellState::FullOk),
        id: Some(IdCell::Known("702".to_owned())),
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![players, vec![Position::Cell(Box::new(portraits))], kits],
        }]),
        log_lines: Vec::new(),
    }
}

/// The row's kit positions: GK, then K1 to K9.
fn kits_mut(row: &mut Row) -> &mut Vec<Position> {
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("the rows are lines")
    };
    &mut lines[0].groups[2]
}

/// `team_row` with GK's menu icon (pattern 7, red on white) under an Error ring.
fn icon_row() -> Row {
    let mut row = team_row();
    let Position::Cell(gk) = &mut kits_mut(&mut row)[0] else {
        unreachable!("GK is a cell")
    };
    gk.outline = Some(Outline::Error);
    gk.kit_icon = Some(KitIcon {
        number: 7,
        colors: [Color32::RED, Color32::WHITE],
    });
    row
}

/// The grid of `rows` in `columns`, with a detail window that has nothing open.
fn plain(ui: &mut egui::Ui, columns: &Columns, rows: &[Row], checking: bool) -> GridResponse {
    plain_with(ui, columns, rows, checking, Colouring::Status)
}

/// `plain` coloured by `colouring`.
fn plain_with(
    ui: &mut egui::Ui,
    columns: &Columns,
    rows: &[Row],
    checking: bool,
    colouring: Colouring,
) -> GridResponse {
    let mut sources = Sources {
        catalog: &[],
        pictures: &mut |_| None,
    };
    show(
        ui,
        "grid",
        columns,
        rows,
        Painting {
            checking,
            colouring,
            unit: Unit::Disk,
        },
        &mut Detail::default(),
        &mut sources,
    )
}

/// One frame of the grid of `rows` in `columns`.
fn draw(columns: &Columns, rows: &[Row], checking: bool) -> Drawn {
    Headless::new().frame(Vec::new(), |ui| plain(ui, columns, rows, checking))
}

#[test]
fn a_row_draws_its_cells_at_their_positions_and_a_faint_square_where_it_has_none() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    for title in ["Team", "ID", "Players", "Portraits", "Kits", "Actions"] {
        drawn.one(title);
    }
    let (first, third) = (drawn.one("01"), drawn.one("03"));
    assert_eq!(first.size(), vec2(SQUARE, SQUARE));
    assert_eq!(third.left() - first.left(), 2.0 * (SQUARE + SPACING));
    assert!(drawn.all("02").is_empty(), "no cell at 02");
    let second = first.translate(vec2(SQUARE + SPACING, 0.0));
    let visuals = dark();
    assert_eq!(drawn.fill_at(second), Some(palette(&visuals).faint_fill));
    assert_eq!(drawn.one("1/2").width(), WIDE);
    assert_eq!(drawn.one("GK").top(), first.top());
    assert_eq!(drawn.one("702").width(), ID_WIDTH);
    assert_eq!(drawn.one("/a/").width(), LABEL_WIDTH);
}

#[test]
fn a_grid_being_checked_draws_every_cell_and_label_in_the_checking_colour() {
    let visuals = dark();
    for (checking, fill) in [
        (false, palette(&visuals).grid_full_ok),
        (true, visuals.strong_text_color()),
    ] {
        let drawn = draw(&COLUMNS, &[team_row()], checking);
        for text in ["/a/", "01", "1/2", "GK"] {
            assert_eq!(
                drawn.fill_at(drawn.one(text)),
                Some(fill),
                "{text} {checking}"
            );
        }
    }
}

#[test]
fn a_run_s_outcomes_keep_their_fill_while_a_check_runs() {
    let visuals = dark();
    let mut row = team_row();
    row.label.state = CellState::Done;
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("the rows are lines")
    };
    let outcomes = [
        ("01", CellState::Done, palette(&visuals).grid_done),
        ("03", CellState::DoneWithWarnings, visuals.warn_fg_color),
        ("GK", CellState::DoneWithErrors, visuals.error_fg_color),
    ];
    for position in lines
        .iter_mut()
        .flat_map(|line| line.groups.iter_mut().flatten())
    {
        if let Position::Cell(cell) = position
            && let Some((_, state, _)) = outcomes.iter().find(|(text, ..)| cell.text == *text)
        {
            cell.state = *state;
        }
    }
    let drawn = draw(&COLUMNS, &[row], true);
    for (text, _, fill) in outcomes {
        assert_eq!(drawn.fill_at(drawn.one(text)), Some(fill), "{text}");
    }
    assert_eq!(
        drawn.fill_at(drawn.one("/a/")),
        Some(palette(&visuals).grid_done),
        "the label's outcome"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("1/2")),
        Some(visuals.strong_text_color()),
        "a checked cell beside them takes the Checking colour"
    );
}

#[test]
fn a_team_the_list_lacks_shows_question_marks_on_the_error_red() {
    let row = Row {
        id: Some(IdCell::Missing { tooltip: None }),
        ..team_row()
    };
    let drawn = draw(&COLUMNS, &[row], false);
    let visuals = dark();
    assert_eq!(
        drawn.fill_at(drawn.one("???")),
        Some(visuals.error_fg_color)
    );
}

#[test]
fn a_missing_id_cell_while_checking_draws_no_field_in_the_checking_colour() {
    let rows = [typing_row("Type its ID")];
    let drawn = draw(&COLUMNS, &rows, true);
    assert!(
        !drawn
            .nodes
            .iter()
            .any(|node| node.role() == egui::accesskit::Role::TextInput),
        "no field while the grid checks"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("???")),
        Some(dark().strong_text_color()),
        "the Checking fill"
    );
}

#[test]
fn an_editable_id_cell_is_the_error_red_with_the_text_edits_own_background() {
    let rows = [typing_row("Type its ID")];
    let drawn = draw(&COLUMNS, &rows, false);
    let visuals = dark();
    // The ID cell stands where the Missing one's does: at 62, on the first
    // row at 26.65625 (the columns test's figures).
    let cell = Rect::from_min_size(pos2(62.0, 26.65625), vec2(ID_WIDTH, SQUARE));
    assert_eq!(
        drawn.fill_at(cell),
        Some(visuals.error_fg_color),
        "the cell's edge is the error red"
    );
    let fills: Vec<_> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::Rect(painted)
                if painted.rect != cell && cell.contains_rect(painted.rect) =>
            {
                Some(painted.fill)
            }
            _ => None,
        })
        .collect();
    assert!(!fills.is_empty(), "the field paints its background inside");
    assert!(
        fills
            .iter()
            .all(|fill| *fill == visuals.text_edit_bg_color()),
        "egui's text-edit background, not the red: {fills:?}"
    );
}

#[test]
fn a_known_id_cell_while_checking_takes_the_checking_colours() {
    let drawn = draw(&COLUMNS, &[team_row()], true);
    let visuals = dark();
    let checking = look(CellState::Checking, None, &visuals);
    // The ID cell stands where /a/'s 702 does.
    let cell = Rect::from_min_size(pos2(62.0, 26.65625), vec2(ID_WIDTH, SQUARE));
    assert_eq!(drawn.fill_at(cell), Some(checking.fill));
    assert_eq!(
        text_shape(&drawn, "702").galley.job.sections[0]
            .format
            .color,
        checking.text,
        "the ID's text in the Checking colour"
    );
}

#[test]
fn a_row_with_no_id_draws_a_blank_id_cell() {
    let row = Row {
        id: Some(IdCell::Blank { tooltip: None }),
        ..team_row()
    };
    let drawn = draw(&COLUMNS, &[row], false);
    // The ID cell stands where the Missing one's does: at 62, on the first
    // row at 26.65625 (the columns test's figures).
    let id = Rect::from_min_size(pos2(62.0, 26.65625), vec2(ID_WIDTH, SQUARE));
    let visuals = dark();
    assert_eq!(
        drawn.fill_at(id),
        Some(visuals.widgets.inactive.bg_fill),
        "the widgets' grey, not the error red"
    );
    let text = drawn.shapes.iter().any(|shape| match shape {
        egui::Shape::Text(text) => id.contains(text.pos) && !text.galley.text().is_empty(),
        _ => false,
    });
    assert!(!text, "no text painted in the blank cell");
    assert!(drawn.all("???").is_empty(), "no question marks");
    // Its node is the one filling the ID cell's rect; `on_hover_text` would leave its
    // text as the node's description.
    let cell = drawn
        .nodes
        .iter()
        .find(|node| {
            node.bounds().is_some_and(|bounds| {
                (bounds.x0 - f64::from(id.min.x)).abs() < 0.01
                    && (bounds.y0 - f64::from(id.min.y)).abs() < 0.01
                    && (bounds.x1 - f64::from(id.max.x)).abs() < 0.01
                    && (bounds.y1 - f64::from(id.max.y)).abs() < 0.01
            })
        })
        .expect("the blank ID cell's node");
    assert_eq!(cell.role(), egui::accesskit::Role::Label);
    assert_eq!(cell.description(), None, "no tooltip");
}

// The ID cell's node reads the ID, but the ID is painted, not drawn by the node.
#[test]
fn a_rows_id_is_painted_inside_its_id_cell() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    let cell = drawn.one("702");
    let at = text_pos(&drawn, "702");
    assert!(cell.contains(at), "the run at {at:?} inside {cell:?}");
}

#[test]
fn a_message_stands_where_the_cells_would_in_its_tone_s_colour() {
    let message = |text: &str, tone| Row {
        body: RowBody::Messages(vec![crate::rows::RowMessage {
            text: text.to_owned(),
            tone,
            buttons: Vec::new(),
        }]),
        ..team_row()
    };
    let rows = [
        team_row(),
        message("Old export format", Tone::Error),
        message("Nothing to do", Tone::Warning),
    ];
    let drawn = draw(&COLUMNS, &rows, false);
    let first = drawn.all("01")[0];
    let text = drawn.one("Old export format");
    assert_eq!(text.left(), first.left());
    assert_eq!(
        text.center().y,
        first.center().y + SQUARE + SPACING,
        "centred on the second row"
    );
    let visuals = dark();
    for (text, colour) in [
        ("Old export format", visuals.error_fg_color),
        ("Nothing to do", visuals.warn_fg_color),
    ] {
        assert_eq!(
            text_shape(&drawn, text).galley.job.sections[0].format.color,
            colour,
            "{text}'s tone"
        );
    }
}

/// `team_row` asking "Full or Midcup?" in place of its cells, with the two buttons that
/// answer it.
fn asking_row() -> Row {
    Row {
        body: RowBody::Messages(vec![crate::rows::RowMessage {
            text: "Full or Midcup?".to_owned(),
            tone: Tone::Warning,
            buttons: vec!["Full", "Midcup"],
        }]),
        ..team_row()
    }
}

/// A click at `pos` on the grid of `rows`: what the release's frame returned.
fn click(window: &mut Headless, rows: &[Row], pos: Pos2) -> GridResponse {
    window.frame(press(pos), |ui| plain(ui, &COLUMNS, rows, false));
    window
        .frame_with(release(pos), |ui| plain(ui, &COLUMNS, rows, false))
        .0
}

#[test]
fn a_messages_buttons_stand_after_its_text_and_report_their_label() {
    let rows = [asking_row()];
    let mut window = Headless::new();
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let text = drawn.one("Full or Midcup?");
    let (full, midcup) = (drawn.one("Full"), drawn.one("Midcup"));
    assert_eq!(full.left(), text.right() + MESSAGE_GAP);
    assert_eq!(midcup.left(), full.right() + MESSAGE_GAP);
    for button in [full, midcup] {
        assert!(
            (button.center().y - text.center().y).abs() <= 1.0,
            "a button on the text's line: {button:?} beside {text:?}"
        );
    }
    for (at, label) in [(full.center(), "Full"), (midcup.center(), "Midcup")] {
        let response = click(&mut window, &rows, at);
        assert_eq!(
            response.row_button,
            Some(RowButton {
                row: "a Midcup Grid".to_owned(),
                label,
            })
        );
    }
    let response = click(&mut window, &rows, text.center());
    assert_eq!(
        response.row_button, None,
        "a click on the text is no answer"
    );
}

#[test]
fn a_rows_second_message_follows_the_first_one_gap_on() {
    let message = |text: &str, tone, buttons| crate::rows::RowMessage {
        text: text.to_owned(),
        tone,
        buttons,
    };
    let rows = [Row {
        body: RowBody::Messages(vec![
            message("Old export format", Tone::Error, Vec::new()),
            message(
                "702 is in use by /a/; reassign?",
                Tone::Warning,
                vec!["Yes", "No"],
            ),
            message("Full or Midcup?", Tone::Warning, Vec::new()),
        ]),
        ..team_row()
    }];
    let mut window = Headless::new();
    // The grid 40 in from the window's edge, so a position taken from the window is not
    // one taken from the grid's left.
    let drawn = window.frame(Vec::new(), |ui| {
        let room = ui.max_rect().with_min_x(ui.max_rect().left() + 40.0);
        ui.scope_builder(UiBuilder::new().max_rect(room), |ui| {
            plain(ui, &COLUMNS, &rows, false)
        })
        .inner
    });
    let old = drawn.one("Old export format");
    let question = drawn.one("702 is in use by /a/; reassign?");
    let (yes, no) = (drawn.one("Yes"), drawn.one("No"));
    let last = drawn.one("Full or Midcup?");
    assert_eq!(question.left(), old.right() + MESSAGE_GAP, "after a text");
    assert_eq!(yes.left(), question.right() + MESSAGE_GAP);
    assert_eq!(last.left(), no.right() + MESSAGE_GAP, "after a button");
}

/// `team_row` with its ID missing, a field to type into, with the tooltip `tooltip`.
fn typing_row(tooltip: &str) -> Row {
    Row {
        id: Some(IdCell::Missing {
            tooltip: Some(tooltip.to_owned()),
        }),
        ..team_row()
    }
}

/// `key` went down.
fn key(key: Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A click into the ID field of `rows`' only row, then `text` typed into it.
fn type_id(window: &mut Headless, rows: &[Row], text: &str) {
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, rows, false));
    click(window, rows, drawn.one("???").center());
    let typed = vec![egui::Event::Text(text.to_owned())];
    window.frame(typed, |ui| plain(ui, &COLUMNS, rows, false));
}

#[test]
fn an_id_typed_into_its_cell_is_handed_over_on_enter() {
    let rows = [typing_row("Type its ID")];
    let mut window = Headless::new();
    type_id(&mut window, &rows, "713");
    let (response, drawn) = window.frame_with(vec![key(Key::Enter)], |ui| {
        plain(ui, &COLUMNS, &rows, false)
    });
    assert_eq!(
        response.entered_id,
        Some(EnteredId {
            row: "a Midcup Grid".to_owned(),
            text: "713".to_owned(),
        })
    );
    // Enter's frame draws the row's cells too.
    assert_eq!(drawn.all("1/2").len(), 1, "the portraits' cell is drawn");
}

#[test]
fn esc_leaves_the_id_field_with_its_text_until_the_tool_empties_it() {
    let rows = [typing_row("Type its ID")];
    let mut window = Headless::new();
    type_id(&mut window, &rows, "71");
    let (response, drawn) = window.frame_with(vec![key(Key::Escape)], |ui| {
        plain(ui, &COLUMNS, &rows, false)
    });
    assert_eq!(response.entered_id, None);
    assert!(!window.ctx.memory(|memory| memory.focused().is_some()));
    assert_eq!(drawn.all("71").len(), 1, "the field keeps 71");
    assert_eq!(
        typed_id(&window.ctx, "a Midcup Grid").as_deref(),
        Some("71")
    );
    // Enter in a field that is not focused hands nothing over.
    let (response, _) = window.frame_with(vec![key(Key::Enter)], |ui| {
        plain(ui, &COLUMNS, &rows, false)
    });
    assert_eq!(response.entered_id, None);
    clear_typed_id(&window.ctx, "a Midcup Grid");
    assert_eq!(typed_id(&window.ctx, "a Midcup Grid"), None);
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    assert!(drawn.all("71").is_empty(), "the field is empty");
}

#[test]
fn each_id_cell_shows_its_tooltip_on_hover() {
    let no_team = Row {
        id: Some(IdCell::Missing { tooltip: None }),
        ..team_row()
    };
    let blank = Row {
        id: Some(IdCell::Blank {
            tooltip: Some("No ID here"),
        }),
        ..team_row()
    };
    // Every row's ID cell stands where /a/'s 702 does.
    let at = draw(&COLUMNS, &[team_row()], false).one("702").center();
    for (row, cell, tooltip) in [
        (team_row(), "702", Some("From teams_list.txt")),
        (blank, "the blank cell", Some("No ID here")),
        (typing_row("Type its ID"), "the field", Some("Type its ID")),
        (no_team, "???", None),
    ] {
        let rows = [row];
        let mut window = Headless::new();
        window
            .ctx
            .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            plain(ui, &COLUMNS, &rows, false)
        });
        let mut shown = Vec::new();
        for _ in 0..5 {
            let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
            shown = ["From teams_list.txt", "No ID here", "Type its ID"]
                .into_iter()
                .filter(|text| !drawn.all(text).is_empty())
                .collect();
        }
        assert_eq!(shown, Vec::from_iter(tooltip), "{cell:?}'s tooltip");
    }
}

// The Export upgrader's shape: three named lines a row, with word cells over two kit
// columns each.
#[test]
fn a_row_of_three_named_lines_draws_its_names_and_its_wide_word_cells() {
    let drawn = draw(&NAMED_COLUMNS, &[named_word_row("/a/")], false);
    let names = ["Face", "Boots", "Gloves"].map(|name| drawn.one(name).center().y);
    assert_eq!(names[1] - names[0], SQUARE + SPACING);
    assert_eq!(names[2] - names[1], SQUARE + SPACING);
    let (logo, common) = (drawn.one("Logo"), drawn.one("Common"));
    // The first kit cell: the 52 name column at 62 + 2, the line's 13 column + 2,
    // the 23 players of (26 + 2), the 6 gap, the 50 portraits and the 6 gap: 839.
    assert_eq!(logo.left(), 839.0);
    assert_eq!(logo.width(), WIDE);
    assert_eq!(common.left() - logo.left(), 2.0 * (SQUARE + SPACING));
    assert_eq!(logo.center().y, names[1], "on the Boots line");
    drawn.one("Export type");
}

#[test]
fn an_empty_wide_position_takes_two_square_columns() {
    let word = |text: &str| {
        Position::Cell(Box::new(Cell {
            width: Width::Wide,
            ..Cell::new(text, CellState::FullOk)
        }))
    };
    let row = Row {
        key: "a Midcup Grid".to_owned(),
        label: Cell::new("/a/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![Line {
            name: Some("Boots"),
            groups: vec![empty(23), vec![Position::Empty], {
                let mut kits = vec![Position::EmptyWide, word("Common")];
                kits.extend(empty(8));
                kits
            }],
        }]),
        log_lines: Vec::new(),
    };
    let drawn = draw(&NAMED_COLUMNS, &[row], false);
    let common = drawn.one("Common");
    // The first kit cell: 839, as the named-lines test's Logo.
    assert_eq!(common.left(), 839.0 + 2.0 * (SQUARE + SPACING));
    let top = common.top();
    let height = common.height();
    let visuals = dark();
    // The empty wide position's faint fill is a wide cell's width at the
    // kit group's start, reaching past where one square column would end.
    let empty_wide = Rect::from_min_size(pos2(839.0, top), vec2(WIDE, height));
    assert_eq!(
        drawn.fill_at(empty_wide),
        Some(palette(&visuals).faint_fill)
    );
    // Past its wide width nothing is painted: no second square's fill.
    let past = Rect::from_min_size(pos2(839.0 + WIDE + 1.0, top), vec2(WIDE, height));
    assert_eq!(drawn.fill_at(past), None);
}

/// A grid whose first group is wide columns, its second square ones.
const WIDE_THEN_SQUARE: [crate::rows::ColumnGroup; 2] = [
    crate::rows::ColumnGroup {
        title: "Wide",
        columns: 3,
        width: Width::Wide,
    },
    crate::rows::ColumnGroup {
        title: "Square",
        columns: 4,
        width: Width::Square,
    },
];
const MIXED_COLUMNS: Columns = Columns {
    id_title: None,
    line_names: false,
    groups: &WIDE_THEN_SQUARE,
    last_title: "End",
    row_gap: 0.0,
    window: crate::testing::COLUMNS.window,
};

#[test]
fn an_empty_wide_position_takes_one_wide_column_or_two_square_ones() {
    let word = |text: &str| {
        Position::Cell(Box::new(Cell {
            width: Width::Wide,
            ..Cell::new(text, CellState::FullOk)
        }))
    };
    let row = Row {
        key: "a Midcup Grid".to_owned(),
        label: Cell::new("/a/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![
                vec![Position::EmptyWide, word("Wide cell")],
                vec![Position::EmptyWide, word("Square cell")],
            ],
        }]),
        log_lines: Vec::new(),
    };
    let drawn = draw(&MIXED_COLUMNS, &[row], false);
    // Group 0 starts at 8 + 52 + 2 (the label) + 13 + 2 (the first line's
    // column): 77. One wide column and its spacing move the cell to 129.
    assert_eq!(drawn.one("Wide cell").left(), 129.0);
    // Group 1 starts at 77 + 3 × 52 + 4 (the groups' gap) + 2 = 239; two
    // square columns move the cell to 295.
    assert_eq!(drawn.one("Square cell").left(), 295.0);
}

#[test]
fn a_long_name_steps_its_font_down_then_takes_two_lines() {
    // The fonts load with the first frame, so the names are measured in one.
    // The last name's halves are too wide for the label even at the smallest size.
    let long = "Spring 2026 Invitational Cup Midcup Exports";
    let mut measured = Vec::new();
    let mut half_width = 0.0;
    Headless::new().frame(Vec::new(), |ui| {
        measured = ["/a/", "/civ4xg/", "Invitational 1", long]
            .map(|name| name_lines(ui.painter(), name))
            .to_vec();
        let galley = ui.painter().layout_no_wrap(
            measured[3].0[0].clone(),
            FontId::monospace(NAME_SMALLEST),
            Color32::PLACEHOLDER,
        );
        half_width = galley.size().x;
    });
    assert_eq!(measured[0], (vec!["/a/".to_owned()], 12.0));
    let (lines, size) = &measured[1];
    assert_eq!(lines, &["/civ4xg/"]);
    assert!((9.0..12.0).contains(size), "smaller, on one line: {size}");
    let (lines, size) = &measured[2];
    assert_eq!(lines, &["Invitat", "ional 1"]);
    assert!(*size <= 9.0, "{size}");
    assert!(half_width > LABEL_TEXT_WIDTH, "premise: {half_width} wide");
    let (lines, size) = &measured[3];
    assert_eq!(lines.len(), 2);
    assert_eq!(*size, NAME_SMALLEST, "no smaller than the smallest size");
}

#[test]
fn the_two_vertical_lines_run_to_the_foot_of_the_area() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    let stroke = dark().widgets.noninteractive.bg_stroke;
    let feet: Vec<_> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment {
                points,
                stroke: drawn,
            } if *drawn == stroke && points[0].x == points[1].x => Some(points[1].y),
            _ => None,
        })
        .collect();
    assert_eq!(feet, [600.0, 600.0], "two lines to the screen's foot");
}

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

/// The Export upgrader's columns: no ID, a name for each line.
const NAMED_COLUMNS: Columns = Columns {
    id_title: None,
    line_names: true,
    groups: &GROUPS,
    last_title: "Export type",
    row_gap: 0.0,
    window: crate::testing::COLUMNS.window,
};

/// Where the text run of `text` is painted: `pos` is the galley's top-left corner.
fn text_pos(drawn: &Drawn, text: &str) -> egui::Pos2 {
    text_shape(drawn, text).pos
}

/// The middle of `text`'s painted run, from its galley's top-left corner and size.
fn text_center(drawn: &Drawn, text: &str) -> egui::Pos2 {
    let shape = text_shape(drawn, text);
    shape.pos + shape.galley.size() / 2.0
}

/// The index in `shapes` where `run` sits as one contiguous run; panics when no
/// window of its length matches it.
fn run_at(shapes: &[egui::Shape], run: &[egui::Shape]) -> usize {
    shapes
        .windows(run.len())
        .position(|window| window == run)
        .expect("the run of shapes")
}

/// A row of three named lines under `label`.
fn named_row(label: &str) -> Row {
    let line = |name| Line {
        name: Some(name),
        groups: vec![empty(23), vec![Position::Empty], empty(10)],
    };
    Row {
        key: label.to_owned(),
        label: Cell::new(label, CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![line("Face"), line("Boots"), line("Gloves")]),
        log_lines: Vec::new(),
    }
}

/// The upgrader's three named lines under `label`, its Boots line holding the wide Logo
/// and Common word cells.
fn named_word_row(label: &str) -> Row {
    let word = |text: &str| {
        Position::Cell(Box::new(Cell {
            width: Width::Wide,
            ..Cell::new(text, CellState::FullOk)
        }))
    };
    let line = |name, kits: Vec<Position>| Line {
        name: Some(name),
        groups: vec![empty(23), vec![Position::Empty], kits],
    };
    let mut files = vec![word("Logo"), word("Common")];
    files.extend(empty(6));
    Row {
        key: label.to_owned(),
        label: Cell::new(label, CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![
            line("Face", empty(10)),
            line("Boots", files),
            line("Gloves", empty(10)),
        ]),
        log_lines: Vec::new(),
    }
}

// The grid's area starts at the frame's (0, 0): the headless window hands the contents
// the whole 1280 by 600 screen and the scroll area's content starts at its viewport's
// own corner.
#[test]
fn the_columns_stand_at_the_drafts_positions() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    // The left margin is the scroll area's 6, then the table's 2 border-spacing.
    assert_eq!(drawn.one("/a/").left(), 8.0);
    // The ID at 8 + the 52 label + 2.
    assert_eq!(drawn.one("702").left(), 62.0);
    // The first player at 62 + the 36 ID + 2 + the line's 13 column + 2.
    assert_eq!(drawn.one("01").left(), 115.0);
    // Portraits at 115 + 23 columns of (26 + 2) + the group's 4 gap + 2.
    assert_eq!(drawn.one("1/2").left(), 765.0);
    // The first kit at 765 + the 50 portraits + 2 + the group's 4 gap + 2.
    assert_eq!(drawn.one("GK").left(), 823.0);
    // Actions at 823 + 10 columns of (26 + 2) + the second line's 13 column + 2.
    assert_eq!(drawn.one("Actions").left(), 1118.0);
    // The title text's top: the spacing 2, then the head's 6 padding above its text.
    assert_eq!(drawn.one("Team").top(), 8.0);
    // The first row's top: 2 + the head (6 + the 14.65625 body row + 2) + 2.
    assert_eq!(drawn.one("/a/").top(), 26.65625);
}

#[test]
fn the_portraits_title_is_centred_over_its_50_wide_column() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    // 765 + 25, the column's middle (the draft's .mid titles, 50 wide and centred).
    assert_eq!(drawn.one("Portraits").center().x, 790.0);
}

#[test]
fn the_vertical_lines_stand_6_into_their_13_wide_columns() {
    let drawn = draw(&COLUMNS, &[team_row()], false);
    // The columns at 100 and 1103, the line 6 in from each left and the half point
    // that keeps a 1-wide line on a whole pixel.
    let xs: Vec<_> = drawn
        .shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { points, stroke }
                if *stroke == dark().widgets.noninteractive.bg_stroke
                    && points[0].x == points[1].x =>
            {
                Some(points[0].x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(xs, [106.5, 1109.5]);
}

#[test]
fn a_row_of_three_lines_is_three_lines_high() {
    // Three lines of 26 with the 2 between them and after: 3 × 28 from the row's top,
    // the next row's label top proves it (26.65625 + 84).
    let drawn = draw(&NAMED_COLUMNS, &[named_row("/a/"), named_row("/b/")], false);
    assert_eq!(drawn.one("/b/").top(), 110.65625);
}

#[test]
fn a_rows_label_spans_its_lines() {
    let drawn = draw(&NAMED_COLUMNS, &[named_word_row("/up/"), team_row()], false);
    let label = drawn.one("/up/");
    let face_top = drawn.one("Face").center().y - SQUARE / 2.0;
    let gloves_bottom = drawn.one("Gloves").center().y + SQUARE / 2.0;
    assert_eq!(label.top(), face_top, "the label starts on the Face line");
    assert_eq!(
        label.bottom(),
        gloves_bottom,
        "the label ends on the Gloves line"
    );
    assert_eq!(drawn.one("/a/").height(), SQUARE, "a one-line row's label");

    // The referees' second line continues the first in a grid without line names: the
    // label stays one square high.
    let mut referees = team_row();
    let RowBody::Lines(lines) = &mut referees.body else {
        unreachable!("team_row has lines")
    };
    lines.push(Line {
        name: None,
        groups: vec![empty(23), vec![Position::Empty], empty(10)],
    });
    let drawn = draw(&COLUMNS, &[referees], false);
    assert_eq!(drawn.one("/a/").height(), SQUARE, "a referee row's label");
}

#[test]
fn the_grid_leaves_its_row_gap_under_each_row() {
    let rows = vec![named_word_row("/a/"), named_word_row("/b/")];
    let gapped = Columns {
        row_gap: 6.0,
        ..NAMED_COLUMNS
    };
    let gapped_drawn = draw(&gapped, &rows, false);
    assert_eq!(
        gapped_drawn.one("/b/").top() - gapped_drawn.one("/a/").top(),
        3.0 * (SQUARE + SPACING) + 6.0,
        "the second row starts under the first's gap"
    );
    let drawn = draw(&NAMED_COLUMNS, &rows, false);
    assert_eq!(
        drawn.one("/b/").top() - drawn.one("/a/").top(),
        3.0 * (SQUARE + SPACING),
        "no gap under a row of the Compiler's columns"
    );

    let mut logos = gapped_drawn.all("Logo");
    assert_eq!(logos.len(), 2, "one Logo cell a row");
    logos.sort_by(|a, b| a.top().total_cmp(&b.top()));
    let layout = Layout::new(&gapped);
    let origin = pos2(0.0, 26.65625);
    let key = CellKey {
        row: "/b/".to_owned(),
        place: Place::Position {
            line: 1,
            group: 2,
            index: 0,
        },
    };
    assert_eq!(
        cell_rect(&layout, &rows, &key, origin),
        Some(logos[1]),
        "the scroll target is where the gapped row's cell is drawn"
    );
}

#[test]
fn a_cell_draws_its_text_at_its_text_size() {
    let sized = |text: &str, text_size| {
        Position::Cell(Box::new(Cell {
            text_size,
            ..Cell::new(text, CellState::FullOk)
        }))
    };
    let row = Row {
        key: "a Midcup Grid".to_owned(),
        label: Cell::new("/a/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(vec![Line {
            name: None,
            groups: vec![
                vec![
                    sized("Usual", TextSize::Usual),
                    sized("Word", TextSize::Word),
                    sized("Id", TextSize::Id),
                ]
                .into_iter()
                .chain(empty(20))
                .collect(),
                vec![Position::Empty],
                empty(10),
            ],
        }]),
        log_lines: Vec::new(),
    };
    let drawn = draw(&COLUMNS, &[row], false);
    for (text, size) in [("Usual", CELL_FONT), ("Word", WORD_FONT), ("Id", ID4_FONT)] {
        assert_eq!(
            text_shape(&drawn, text).galley.job.sections[0]
                .format
                .font_id
                .size,
            size,
            "{text}'s font size"
        );
    }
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

#[test]
fn the_labels_text_stands_4_in_centred_on_one_line_or_two() {
    let long = Row {
        label: Cell::new("Invitational 1", CellState::FullOk),
        ..team_row()
    };
    let drawn = draw(&COLUMNS, &[team_row(), long], false);
    // One line at the usual 12: 4 in from the label's left (8 + 4), its 14-high galley
    // centred on the label's middle (26.65625 + 13 - 7).
    assert_eq!(text_pos(&drawn, "/a/"), pos2(12.0, 32.65625));
    // Two lines at 9, one `size + 1` apart (10): anchored 5 over and under the second
    // label's middle (54.65625 + 13), each galley 10 high.
    assert_eq!(text_pos(&drawn, "Invitat"), pos2(12.0, 57.65625));
    assert_eq!(text_pos(&drawn, "ional 1"), pos2(12.0, 67.65625));
}

#[test]
fn a_lines_name_stands_4_into_its_column_centred_on_the_line() {
    let drawn = draw(&NAMED_COLUMNS, &[named_row("/a/")], false);
    // The name column at 62 (the label's 8 + 52 + 2, no ID): the text 4 in.
    assert_eq!(drawn.one("Face").left(), 66.0);
    // Centred on its 26-high line at 26.65625: 39.65625, the third line's 56 down.
    assert_eq!(drawn.one("Face").center().y, 39.65625);
    assert_eq!(drawn.one("Gloves").center().y, 95.65625);
}

/// The strip a kit cell's menu icon fills, worked out from the cell's `rect` as the
/// draft's `.tc-sw` marks it out: 2 in from the left, right and bottom, 9 high.
fn icon_strip(rect: Rect) -> Rect {
    Rect::from_min_max(
        pos2(rect.left() + 2.0, rect.bottom() - 11.0),
        pos2(rect.right() - 2.0, rect.bottom() - 2.0),
    )
}

#[test]
fn a_kit_cell_paints_its_menu_icon_between_its_fill_and_its_ring() {
    let drawn = draw(&COLUMNS, &[icon_row()], false);
    let cell = drawn.one("GK");
    let pattern = pattern_shapes(icon_strip(cell), 7, [Color32::RED, Color32::WHITE]);
    let run = run_at(&drawn.shapes, &pattern);
    let visuals = dark();
    let fill = drawn
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.rect == cell && rect.fill == palette(&visuals).grid_full_ok
            )
        })
        .expect("the cell's fill");
    let ring = drawn
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.rect == cell && rect.stroke.color == visuals.error_fg_color
            )
        })
        .expect("the cell's Error ring");
    assert!(fill < run, "the fill paints before the pattern");
    assert!(
        run + pattern.len() <= ring,
        "the ring paints after the pattern"
    );
}

#[test]
fn an_icon_cells_label_stands_at_the_top_a_plain_ones_stays_centred() {
    let mut row = icon_row();
    kits_mut(&mut row)[1] = checked("K1");
    let drawn = draw(&COLUMNS, &[row], false);
    let top = text_pos(&drawn, "GK").y - drawn.one("GK").top();
    assert!(
        (top - 3.0).abs() < 0.5,
        "the galley 3 under the cell's top: {top}"
    );
    let off = text_center(&drawn, "K1") - drawn.one("K1").center();
    assert!(off.length() < 0.5, "K1's label stays centred: {off:?}");
}

#[test]
fn a_kit_cell_shows_no_icon_while_checking_blocked_or_unchecked() {
    for (checking, state) in [
        (true, CellState::FullOk),
        (false, CellState::Blocked),
        (false, CellState::Unchecked),
    ] {
        let mut row = icon_row();
        let Position::Cell(gk) = &mut kits_mut(&mut row)[0] else {
            unreachable!("GK is a cell")
        };
        gk.state = state;
        let drawn = draw(&COLUMNS, &[row], checking);
        let cell = drawn.one("GK");
        let pattern = pattern_shapes(icon_strip(cell), 7, [Color32::RED, Color32::WHITE]);
        assert!(
            !drawn
                .shapes
                .windows(pattern.len())
                .any(|window| window == pattern),
            "no icon while {state:?} (checking {checking})"
        );
        let off = text_center(&drawn, "GK") - cell.center();
        assert!(
            off.length() < 0.5,
            "the label stays centred while {state:?} (checking {checking}): {off:?}"
        );
    }
}

#[test]
fn a_kit_cell_shows_its_icon_on_the_states_that_keep_it() {
    for state in [
        CellState::PartialOk,
        CellState::Done,
        CellState::DoneWithErrors,
    ] {
        let mut row = icon_row();
        let Position::Cell(gk) = &mut kits_mut(&mut row)[0] else {
            unreachable!("GK is a cell")
        };
        gk.state = state;
        let drawn = draw(&COLUMNS, &[row], false);
        let cell = drawn.one("GK");
        let pattern = pattern_shapes(icon_strip(cell), 7, [Color32::RED, Color32::WHITE]);
        run_at(&drawn.shapes, &pattern);
        let top = text_pos(&drawn, "GK").y - cell.top();
        assert!(
            (top - 3.0).abs() < 0.5,
            "the label at the top while {state:?}: {top}"
        );
    }
}

/// `team_row` with player 01's cell in flight since egui time `since`.
fn sweeping_row(since: f64) -> Row {
    let mut row = team_row();
    set_in_flight(&mut row, 0, since);
    row
}

/// Puts the player cell at `index` of `row`'s players in flight since egui time `since`.
fn set_in_flight(row: &mut Row, index: usize, since: f64) {
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("team_row has lines")
    };
    let Position::Cell(cell) = &mut lines[0].groups[0][index] else {
        unreachable!("a player cell")
    };
    cell.processing_since = Some(since);
}

/// The sweep bar `cell`'s frame drew, if any, and its clip: the filled rectangle in the
/// strong text colour, 2 points tall with its bottom on the cell's bottom edge, crossing
/// the cell's width.
fn sweep(drawn: &Drawn, cell: Rect) -> Option<(Rect, Rect)> {
    let strong = dark().strong_text_color();
    drawn
        .shapes
        .iter()
        .zip(&drawn.clips)
        .find_map(|(shape, clip)| match shape {
            egui::Shape::Rect(painted)
                if painted.fill == strong
                    && painted.rect.height() <= 2.0
                    && (painted.rect.bottom() - cell.bottom()).abs() < 0.01
                    && painted.rect.right() > cell.left()
                    && painted.rect.left() < cell.right() =>
            {
                Some((painted.rect, *clip))
            }
            _ => None,
        })
}

#[test]
fn a_processing_cells_sweep_bar_follows_its_own_phase() {
    let rows = [sweeping_row(1.0)];
    let mut window = Headless::new();
    window.time = 1.45;
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let cell = drawn.one("01");
    let (bar, _) = sweep(&drawn, cell).expect("the sweep bar");
    assert!(
        (bar.left() - (cell.left() + 0.3 * cell.width())).abs() < 0.01,
        "half a period on, the bar is 0.3 of the width in: {bar:?} in {cell:?}"
    );
    assert!(
        (bar.width() - 0.4 * cell.width()).abs() < 0.01,
        "two fifths of the width: {bar:?}"
    );
    assert!(
        (bar.bottom() - cell.bottom()).abs() < 0.01 && (bar.height() - 2.0).abs() < 0.01,
        "2 points tall on the cell's bottom edge: {bar:?}"
    );
    // One period later the bar is in the same place.
    window.time = 2.35;
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let (bar, _) = sweep(&drawn, drawn.one("01")).expect("the sweep bar a period on");
    let cell = drawn.one("01");
    assert!(
        (bar.left() - (cell.left() + 0.3 * cell.width())).abs() < 0.01,
        "a period on, the same place: {bar:?} in {cell:?}"
    );
}

#[test]
fn the_sweep_bar_enters_from_outside_its_cell_clipped_to_it() {
    let rows = [sweeping_row(1.0)];
    let mut window = Headless::new();
    window.time = 1.045;
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let cell = drawn.one("01");
    let (bar, clip) = sweep(&drawn, cell).expect("the sweep bar");
    assert!(
        (bar.left() - (cell.left() - 0.33 * cell.width())).abs() < 0.01,
        "a twentieth of a period on, the bar enters from the left: {bar:?} in {cell:?}"
    );
    assert_eq!(clip, cell, "the bar is clipped to its cell");
}

#[test]
fn two_cells_in_flight_sweep_each_from_its_own_start() {
    let mut row = sweeping_row(1.0);
    set_in_flight(&mut row, 2, 1.225);
    let rows = [row];
    let mut window = Headless::new();
    window.time = 1.45;
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let (first, third) = (drawn.one("01"), drawn.one("03"));
    let (bar, _) = sweep(&drawn, first).expect("01's bar");
    assert!(
        (bar.left() - (first.left() + 0.3 * first.width())).abs() < 0.01,
        "01, half a period on: {bar:?} in {first:?}"
    );
    let (bar, _) = sweep(&drawn, third).expect("03's bar");
    assert!(
        (bar.left() - (third.left() - 0.05 * third.width())).abs() < 0.01,
        "03, a quarter period on, still entering: {bar:?} in {third:?}"
    );
}

#[test]
fn the_sweep_bar_paints_after_the_error_ring() {
    let mut row = sweeping_row(1.0);
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("team_row has lines")
    };
    let Position::Cell(cell) = &mut lines[0].groups[0][0] else {
        unreachable!("player 01 is a cell")
    };
    cell.outline = Some(Outline::Error);
    let rows = [row];
    let mut window = Headless::new();
    window.time = 1.45;
    let drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    let cell = drawn.one("01");
    let visuals = dark();
    let ring = drawn
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.rect == cell && rect.stroke.color == visuals.error_fg_color
            )
        })
        .expect("the cell's Error ring");
    let bar = drawn
        .shapes
        .iter()
        .position(|shape| {
            matches!(
                shape,
                egui::Shape::Rect(rect)
                    if rect.fill == visuals.strong_text_color() && rect.rect.height() <= 2.0
            )
        })
        .expect("the sweep bar");
    assert!(bar > ring, "the bar paints after the ring: {bar} vs {ring}");
}

#[test]
fn a_cell_in_flight_asks_for_the_next_frame_and_one_out_of_it_asks_nothing() {
    // A fresh window's first frames ask for repaints of their own (its fonts upload);
    // once settled, a frame with no cell in flight asks for nothing.
    let rows = [team_row()];
    let mut window = Headless::new();
    let mut drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    for _ in 0..9 {
        drawn = window.frame(Vec::new(), |ui| plain(ui, &COLUMNS, &rows, false));
    }
    let cell = drawn.one("01");
    assert_eq!(sweep(&drawn, cell), None, "no stamp, no bar");
    assert_eq!(
        drawn.repaint_delay,
        Duration::MAX,
        "no cell in flight asks for no repaint"
    );
    window.time = 1.45;
    let drawn = window.frame(Vec::new(), |ui| {
        plain(ui, &COLUMNS, &[sweeping_row(1.0)], false)
    });
    assert!(
        sweep(&drawn, drawn.one("01")).is_some(),
        "a stamped cell draws its bar"
    );
    assert_eq!(
        drawn.repaint_delay,
        Duration::ZERO,
        "a cell in flight asks for the next frame at once"
    );
}

/// `team_row` sized for the Sizes colouring: player 01 blocked with a Warning outline and
/// a 40 MB size, player 03 never measured, the label 400 MB with a Warning outline.
fn sized_row() -> Row {
    let mut row = team_row();
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("team_row has lines")
    };
    let Position::Cell(first) = &mut lines[0].groups[0][0] else {
        unreachable!("player 01 is a cell")
    };
    first.state = CellState::Blocked;
    first.outline = Some(Outline::Warning);
    first.size = Some(CellSize {
        kind: SizeKind::Player,
        disk: 40 * 1_048_576,
        vram: Some(5 * 1_048_576),
    });
    row.label.outline = Some(Outline::Warning);
    row.label.size = Some(CellSize {
        kind: SizeKind::Export,
        disk: 400 * 1_048_576,
        vram: Some(6 * 1_048_576),
    });
    row
}

#[test]
fn the_sizes_colour_fills_each_cell_by_its_size_with_no_ring_and_no_blocked_edge() {
    let visuals = dark();
    let colours = palette(&visuals);
    let rows = [sized_row()];
    let mut window = Headless::new();
    let drawn = window.frame(Vec::new(), |ui| {
        plain_with(ui, &COLUMNS, &rows, false, Colouring::Sizes)
    });
    let first = drawn.one("01");
    assert_eq!(
        drawn.fill_at(first),
        Some(colours.grid_size_large),
        "40 MB of player is the large colour"
    );
    assert!(
        !drawn.shapes.iter().any(|shape| matches!(
            shape,
            egui::Shape::Rect(rect)
                if rect.rect == first && rect.stroke != egui::Stroke::NONE
        )),
        "no ring on a sized cell"
    );
    assert!(
        lines(&drawn, egui::Stroke::new(1.0, colours.grid_blocked)).is_empty(),
        "no blocked cell's dashed edge in Sizes"
    );
    assert_eq!(
        drawn.fill_at(drawn.one("03")),
        Some(look(CellState::Unchecked, None, &visuals).fill),
        "a cell never measured takes the Unchecked look"
    );
    let label = drawn.one("/a/");
    let blend = size_fill(SizeKind::Export, 400 * 1_048_576, colours);
    assert_eq!(
        drawn.fill_at(label),
        Some(blend),
        "the label's 400 MB blend"
    );
    assert!(
        !drawn.shapes.iter().any(|shape| matches!(
            shape,
            egui::Shape::Rect(rect)
                if rect.rect == label && rect.stroke != egui::Stroke::NONE
        )),
        "no ring on the sized label either"
    );
    // The same row in Status keeps its decorations: 01's blocked dashed edge and the
    // label's Warning ring.
    let drawn = window.frame(Vec::new(), |ui| {
        plain_with(ui, &COLUMNS, &rows, false, Colouring::Status)
    });
    let edge = lines(&drawn, egui::Stroke::new(1.0, colours.grid_blocked));
    let first = drawn.one("01");
    assert!(
        edge.iter().any(|[a, b]| {
            [*a, *b].iter().all(|point| {
                (point.x - first.left()).abs() < 1.0
                    || (point.x - first.right()).abs() < 1.0
                    || (point.y - first.top()).abs() < 1.0
                    || (point.y - first.bottom()).abs() < 1.0
            })
        }),
        "Status keeps the blocked edge: {edge:?} on {first:?}"
    );
    let label = drawn.one("/a/");
    assert!(
        drawn.shapes.iter().any(|shape| matches!(
            shape,
            egui::Shape::Rect(rect)
                if rect.rect == label && rect.stroke.color == visuals.warn_fg_color
        )),
        "Status keeps the label's Warning ring"
    );
}

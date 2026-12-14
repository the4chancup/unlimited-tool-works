use super::typing::{pick_cells, player, press, type_text};
use super::*;

/// `stat_name`'s Finishing heading.
fn finishing() -> String {
    stat_name(PesVersion::Pes21, "finishing")
}

/// The frame's nodes and shapes.
fn frame(
    window: &mut Headless,
    view: &mut SaveView,
) -> (Vec<accesskit::Node>, Vec<egui::epaint::ClippedShape>) {
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    (nodes, shapes)
}

/// A point 10 under the last row's bottom and 300 in from the table's
/// left: the empty space below the rows.
fn empty_below(window: &mut Headless, view: &mut SaveView) -> egui::Pos2 {
    let (nodes, shapes) = frame(window, view);
    let table = table_rect(&shapes, window.ctx.global_style().visuals.extreme_bg_color);
    let last_bottom = heading_bounds(&nodes, "#").y1 + 23.0 * 20.0;
    egui::pos2(table.min.x + 300.0, (last_bottom + 10.0) as f32)
}

/// A press and release at `at`.
fn click_at(window: &mut Headless, view: &mut SaveView, at: egui::Pos2) {
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

// A click below the rows clears the selection: the typing is written
// first, the group goes back to the active cell's player, the editing
// keys do nothing until a move key brings the cell back, and that key
// moves nothing.
// SE-GUI-109
#[test]
fn a_press_below_the_rows_clears_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_below", 1600.0, DEFAULT_PANE.y + 200.0);
    let finishing = finishing();
    for (id, value) in [(72203, 50), (72206, 60), (72210, 70)] {
        let mut entry = player_entry(&view, id);
        entry.stats.finishing = value;
        view.session.as_mut().unwrap().edit_players(vec![entry]);
    }
    pick_cells(
        &mut window,
        &mut view,
        &[
            ("P72203", finishing.as_str(), false),
            ("P72206", "Name", true),
            ("P72210", "Name", true),
        ],
    );
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    let (nodes, shapes) = frame(&mut window, &mut view);
    assert_row_fills(
        &shapes,
        &nodes,
        &window.ctx.global_style().visuals.clone(),
        &["P72203", "P72206", "P72210"],
        true,
    );
    let table = table_rect(&shapes, window.ctx.global_style().visuals.extreme_bg_color);
    let last_bottom = heading_bounds(&nodes, "#").y1 + 23.0 * 20.0;
    assert!(
        last_bottom + 30.0 <= f64::from(table.max.y),
        "premise: room below the rows"
    );
    assert!(
        [72203, 72206, 72210]
            .iter()
            .any(|id| player(&view, *id).stats.finishing != 77),
        "premise: the three do not all read Finishing 77"
    );

    // The scroll bar is outside the scroll area's inner rect: its press
    // clears nothing.
    click_at(
        &mut window,
        &mut view,
        egui::pos2(table.min.x + 100.0, table.max.y - 5.0),
    );
    let (nodes, shapes) = frame(&mut window, &mut view);
    assert_row_fills(
        &shapes,
        &nodes,
        &window.ctx.global_style().visuals.clone(),
        &["P72203", "P72206", "P72210"],
        true,
    );

    type_text(&mut window, &mut view, "77");
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    for id in [72203, 72206, 72210] {
        assert_eq!(
            player(&view, id).stats.finishing,
            77,
            "{id}'s Finishing took the text"
        );
    }
    assert_eq!(view.selected, Some(Selection::Player(722, 9)));
    assert!(view.group.is_empty(), "the group went back to one player");
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.is_empty() && edged.is_empty(),
        "nothing is washed or edged"
    );
    assert_eq!(picked_fill_count(&shapes, &nodes, &visuals), 0);

    type_text(&mut window, &mut view, "88");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(
        player(&view, 72210).stats.finishing,
        77,
        "the typing did nothing"
    );
    assert!(view.squad_typing.is_none(), "no typing started");
    let (_, shapes) = frame(&mut window, &mut view);
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert!(edged.is_empty(), "Enter edged nothing");
    assert_eq!(view.selected, Some(Selection::Player(722, 9)));

    press(&mut window, &mut view, egui::Key::ArrowDown);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "the active cell alone is washed again");
    assert_eq!(edged.len(), 1, "and edged");
    let cell = table_cell_bounds(&nodes, "P72210", &finishing);
    assert!(washed.iter().any(|&rect| painted_cell(rect, cell)));
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 9)),
        "72210 is still selected"
    );
}

// A click beside the rows, right of the last column, clears too.
// SE-GUI-109
#[test]
fn a_press_beside_the_rows_clears_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_beside", 1600.0, DEFAULT_PANE.y);
    press_segment(&mut window, &mut view, "None");
    let nodes = draw(&mut window, &mut view);
    for heading in ["#", "Name", "Pos"] {
        assert!(
            has_heading(&nodes, heading),
            "premise: {heading} still heads a column"
        );
    }
    assert!(
        !has_heading(&nodes, "Finishing"),
        "premise: the scrollable columns are hidden"
    );
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Pos", false);
    let nodes = draw(&mut window, &mut view);
    let pos_right = heading_bounds(&nodes, "Pos").x1;
    let at = egui::pos2(
        (pos_right + 40.0) as f32,
        centre(cell_in_row(&nodes, "P72203", "Pos", Role::Label)).y,
    );
    click_at(&mut window, &mut view, at);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.is_empty() && edged.is_empty(),
        "nothing is washed or edged"
    );
    assert_eq!(picked_fill_count(&shapes, &nodes, &visuals), 0);
}

// The first cell click after a clear selects that cell alone, Ctrl or
// Shift held or not: nothing is selected to add to or widen.
// SE-GUI-109
#[test]
fn the_first_click_after_a_clear_selects_that_cell_alone() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_first", 1600.0, DEFAULT_PANE.y);
    let finishing = finishing();
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", &finishing, true);
    assert!(view.group.is_empty(), "the Ctrl+click added to nothing");
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "72206's cell alone is washed");
    assert_eq!(edged.len(), 1, "and edged");
    let cell = table_cell_bounds(&nodes, "P72206", &finishing);
    assert!(washed.iter().any(|&rect| painted_cell(rect, cell)));
    assert!(edged.iter().any(|&rect| painted_cell(rect, cell)));

    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72210", &finishing, Role::Label);
    super::block::shift_click(&mut window, &mut view, centre(cell));
    assert!(view.group.is_empty(), "the Shift+click widened nothing");
    let (nodes, shapes) = frame(&mut window, &mut view);
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "72210's cell alone is washed");
    assert_eq!(edged.len(), 1, "and edged");
    let cell = table_cell_bounds(&nodes, "P72210", &finishing);
    assert!(washed.iter().any(|&rect| painted_cell(rect, cell)));
    assert!(edged.iter().any(|&rect| painted_cell(rect, cell)));
}

// Entering Squad again puts the active cell back: the follow ends the
// cleared state.
// SE-GUI-109
#[test]
fn entering_squad_again_ends_the_cleared_state() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_enter", 1600.0, DEFAULT_PANE.y);
    let finishing = finishing();
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    press_segment(&mut window, &mut view, "Stats");
    press_segment(&mut window, &mut view, "Squad");
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(edged.len(), 1, "exactly one cell is edged");
    let cell = table_cell_bounds(&nodes, "P72203", &finishing);
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "72203's Finishing is active"
    );
}

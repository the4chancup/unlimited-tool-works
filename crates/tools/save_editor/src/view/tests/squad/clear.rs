use super::typing::{player, press, type_text, undo};
use super::*;

use pes_savefile::interchange::team_toml::labels::POSITIONS;

/// `stat_name`'s Finishing heading.
fn finishing() -> String {
    stat_name(PesVersion::Pes21, "finishing")
}

/// The frame's nodes and shapes.
pub(super) fn frame(
    window: &mut Headless,
    view: &mut SaveView,
) -> (Vec<accesskit::Node>, Vec<egui::epaint::ClippedShape>) {
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    (nodes, shapes)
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
    pick_apart_names(&mut window, &mut view, finishing.as_str());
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
    assert!(
        nodes.iter().any(|node| {
            node.role() == Role::ScrollBar
                && node.bounds().is_some_and(|bounds| {
                    bounds.x1 - bounds.x0 > bounds.y1 - bounds.y0
                        && bounds.y0 >= f64::from(table.max.y) - 12.0
                        && bounds.x0 >= f64::from(table.min.x)
                        && bounds.x1 <= f64::from(table.max.x) + 1.0
                })
        }),
        "premise: the content is wider than the frame"
    );
    assert!(
        [72203, 72206, 72210]
            .iter()
            .all(|id| player(&view, *id).stats.finishing != 88),
        "premise: none of the three reads Finishing 88"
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

    type_text(&mut window, &mut view, "88");
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    for id in [72203, 72206, 72210] {
        assert_eq!(
            player(&view, id).stats.finishing,
            88,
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

    type_text(&mut window, &mut view, "99");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(
        player(&view, 72210).stats.finishing,
        88,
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
    let (nodes, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(
        (washed.len(), edged.len()),
        (1, 1),
        "premise: 72203's Pos is washed and edged"
    );
    let pos_right = heading_bounds(&nodes, "Pos").x1;
    let at = egui::pos2(
        (pos_right + 40.0) as f32,
        centre(cell_in_row(&nodes, "P72203", "Pos", Role::Label)).y,
    );
    click_at(&mut window, &mut view, at);
    let (nodes, shapes) = frame(&mut window, &mut view);
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.is_empty() && edged.is_empty(),
        "nothing is washed or edged"
    );
    assert_eq!(picked_fill_count(&shapes, &nodes, &visuals), 0);
}

// The table's last line, at its right and at its bottom, is not yet empty
// space: a press on it keeps the selection, and one a point past it clears it.
// SE-GUI-109
#[test]
fn a_press_on_the_tables_last_line_keeps_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_last_line", 1600.0, DEFAULT_PANE.y);
    view.squad_groups.retain(|group| group == "abilities");
    let nodes = draw(&mut window, &mut view);
    let last = stat_name(
        PesVersion::Pes21,
        ABILITY_STATS.last().expect("ability stats"),
    );
    let right = heading_bounds(&nodes, &last).x1 as f32;
    let bottom = heading_bounds(&nodes, "#").y1 as f32 + 23.0 * 20.0;
    assert!(
        right.fract() == 0.0 && bottom.fract() == 0.0,
        "premise: a mouse can stop on the lines at {right} and {bottom}"
    );
    let cell = centre(cell_in_row(&nodes, "P72203", "Speed", Role::Label));
    for (side, on, past) in [
        ("right", egui::pos2(right, cell.y), egui::vec2(1.0, 0.0)),
        ("bottom", egui::pos2(cell.x, bottom), egui::vec2(0.0, 1.0)),
    ] {
        click_at(&mut window, &mut view, cell);
        click_at(&mut window, &mut view, on);
        assert!(!view.squad_cell.none, "a press on the {side} line");
        click_at(&mut window, &mut view, on + past);
        assert!(view.squad_cell.none, "a press past the {side} line");
    }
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
    let (_, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.is_empty() && edged.is_empty(),
        "nothing is washed or edged before Stats"
    );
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

// An undo that moves the selected player to another row shows the active
// cell again, on that row; one that changes a value alone leaves the
// selection cleared.
// SE-GUI-109
#[test]
fn an_undo_that_moves_the_player_ends_the_cleared_state() {
    let (mut view, mut window) = squad_selection_window("squad_clear_undo", 1600.0, DEFAULT_PANE.y);
    let finishing = finishing();
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let mut entry = player_entry(&view, 72210);
    assert_ne!(entry.stats.finishing, 50, "premise: the edit changes him");
    entry.stats.finishing = 50;
    view.session.as_mut().unwrap().edit_players(vec![entry]);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", &finishing, false);
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);

    undo(&mut window, &mut view);
    assert_ne!(
        player(&view, 72210).stats.finishing,
        50,
        "premise: the value was undone"
    );
    let (_, shapes) = frame(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.is_empty() && edged.is_empty(),
        "a value's undo shows no cell"
    );

    undo(&mut window, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 9)),
        "premise: the undo moved him back"
    );
    let (nodes, shapes) = frame(&mut window, &mut view);
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "the active cell alone is washed");
    assert_eq!(edged.len(), 1, "and edged");
    let cell = table_cell_bounds(&nodes, "P72210", &finishing);
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "72210's Finishing is active on the row he went back to"
    );
}

// Pos's list open on the last row stands over the empty space below the
// rows: a click on an item writes the position and the cell stays edged —
// the press is on the list's layer, not the table's empty space.
// SE-GUI-109
#[test]
fn a_list_item_over_the_empty_space_writes_and_keeps_the_cell() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_list_below", 1600.0, DEFAULT_PANE.y + 400.0);
    let last = gd_ids(view.session.as_ref().unwrap().file())
        .last()
        .copied()
        .expect("/gd/ has players");
    let name = format!("P{last}");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, &name, "Pos", false);
    press(&mut window, &mut view, egui::Key::Enter);
    let nodes = draw(&mut window, &mut view);
    let item = node_labeled(&nodes, Role::Button, "LB");
    let bounds = item.bounds().expect("the item's bounds");
    let last_bottom = heading_bounds(&nodes, "#").y1 + 23.0 * 20.0;
    assert!(
        bounds.y0 >= last_bottom - 1.0,
        "premise: the item stands below the last row: {bounds:?} vs {last_bottom}"
    );

    let lb = POSITIONS
        .iter()
        .position(|code| *code == "LB")
        .expect("LB is a position") as u8;
    assert_ne!(
        player(&view, last).positions.registered,
        lb,
        "premise: he is not LB yet"
    );
    click(&mut window, item, &mut view);
    assert_eq!(player(&view, last).positions.registered, lb, "LB written");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    let cell = table_cell_bounds(&nodes, &name, "Pos");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "the Pos cell stays edged"
    );
}

// With the selection cleared on Pos, Enter opens no list and edges
// nothing, and Shift+Enter does not bring the cell back.
// SE-GUI-109
#[test]
fn enter_and_shift_enter_do_nothing_while_cleared() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_pos_keys", 1600.0, DEFAULT_PANE.y + 200.0);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Pos", false);
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    assert!(view.squad_cell.none, "premise: the selection is cleared");

    for (which, modifiers) in [
        (egui::Key::Enter, egui::Modifiers::NONE),
        (egui::Key::Enter, egui::Modifiers::SHIFT),
    ] {
        super::block::press_key(&mut window, &mut view, which, modifiers);
        let (nodes, shapes) = frame(&mut window, &mut view);
        assert!(
            !nodes
                .iter()
                .any(|node| node.role() == Role::Button && node.label() == Some("LB")),
            "{modifiers:?}+Enter opened no Pos list"
        );
        let visuals = window.ctx.global_style().visuals.clone();
        let (_, edged) = selection_paint(&shapes, &visuals);
        assert!(edged.is_empty(), "{modifiers:?}+Enter edged nothing");
        assert!(view.squad_cell.none, "{modifiers:?}+Enter kept it cleared");
    }
}

// A move key after a clear brings the active cell back where it was,
// alone and the anchor on it: a Shift+click then blocks from that cell,
// not from the row or the column the cleared block started on.
// SE-GUI-109
#[test]
fn a_move_key_after_a_clear_keeps_the_anchor_on_the_active_cell() {
    let (mut view, mut window) =
        squad_selection_window("squad_clear_anchor", 1600.0, DEFAULT_PANE.y);
    let finishing = finishing();
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    let nodes = draw(&mut window, &mut view);
    super::block::shift_click_squad_label(&mut window, &mut view, &nodes, "P72210", "Speed");
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");
    assert_eq!(
        view.squad_cell.anchor.slot, 2,
        "premise: 72203's is the anchor"
    );
    assert_ne!(
        view.squad_cell.anchor.column, view.squad_cell.column,
        "premise: the block is more than one column wide"
    );
    let at = empty_below(&mut window, &mut view);
    click_at(&mut window, &mut view, at);
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(view.squad_cell.slot, 9, "Down brought the cell back");
    assert_eq!(view.squad_cell.anchor.slot, 9, "the anchor is on his row");
    let (nodes, shapes) = frame(&mut window, &mut view);
    let (washed, _) = selection_paint(&shapes, &window.ctx.global_style().visuals.clone());
    let cell = table_cell_bounds(&nodes, "P72210", "Speed");
    assert_eq!(washed.len(), 1, "one cell is selected");
    assert!(painted_cell(washed[0], cell), "72210's Speed");

    super::block::shift_click_squad_label(&mut window, &mut view, &nodes, "P72215", "Speed");
    assert_eq!(view.squad_cell.slot, 14, "72215's cell is active");
    assert_eq!(
        view.squad_cell.anchor.slot, 9,
        "the block starts at 72210's row"
    );
}

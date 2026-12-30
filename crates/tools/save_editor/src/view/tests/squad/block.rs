use super::typing::{pick, pick_block, player, press, speed, type_text, undo};
use super::*;

/// `gd_named`'s window with /gd/'s players' Finishing set apart — 72210's
/// the greatest, 72204's the least, the rest tying — so the Finishing
/// heading's sort really moves the rows.
pub(super) fn gd_block(test: &str) -> (SaveView, Headless) {
    let path = gd_named(test);
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            file.player_mut(id).unwrap().stats.finishing = 50;
        }
        file.player_mut(72210).unwrap().stats.finishing = 99;
        file.player_mut(72204).unwrap().stats.finishing = 10;
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    (view, window)
}

/// `name`'s row's `heading` cell Shift+clicked: the block's anchor kept,
/// the active cell moved.
pub(super) fn shift_click_squad_label(
    window: &mut Headless,
    view: &mut SaveView,
    nodes: &[accesskit::Node],
    name: &str,
    heading: &str,
) {
    let cell = cell_in_row(nodes, name, heading, Role::Label);
    shift_click(window, view, centre(cell));
}

/// A Shift+click at `at`.
pub(super) fn shift_click(window: &mut Headless, view: &mut SaveView, at: egui::Pos2) {
    window.frame(
        [egui::Event::ModifiersChanged(egui::Modifiers::SHIFT)]
            .into_iter()
            .chain(pointer_at_with(at, true, egui::Modifiers::SHIFT))
            .collect(),
        |ui| show(ui, view, &|| Vec::new()),
    );
    window.frame(pointer_at_with(at, false, egui::Modifiers::SHIFT), |ui| {
        show(ui, view, &|| Vec::new())
    });
    window.frame(
        vec![egui::Event::ModifiersChanged(egui::Modifiers::default())],
        |ui| show(ui, view, &|| Vec::new()),
    );
}

/// One key press frame.
pub(super) fn press_key(
    window: &mut Headless,
    view: &mut SaveView,
    which: egui::Key,
    modifiers: egui::Modifiers,
) {
    window.frame(vec![key(which, modifiers, true)], |ui| {
        show(ui, view, &|| Vec::new())
    });
}

/// Whether `name`'s cell under `heading` is washed.
fn cell_washed(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    visuals: &egui::Visuals,
    name: &str,
    heading: &str,
) -> bool {
    let bounds = table_cell_bounds(nodes, name, heading);
    selection_paint(shapes, visuals)
        .0
        .iter()
        .any(|&rect| painted_cell(rect, bounds))
}

// The block moves as a spreadsheet's: keys step the active cell, Shift
// keeps the anchor, a drag extends it, and a sort leaves the active cell
// alone selected with the block following its players through the new
// order.
// SE-GUI-109
#[test]
fn the_block_moves_by_key_press_and_drag() {
    let (mut view, mut window) = gd_block("squad_block_keys");
    let finishing = stat_name(PesVersion::Pes21, "finishing");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's cell is active");
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 2)),
        "premise: 72203 is the selected player"
    );

    // Down moves to 72204's cell and selects him. Finishing heads a
    // column near the table's right edge, so Left thrice first leaves
    // room for Right and Tab two columns right and Left and Shift+Tab
    // back.
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.slot, 3, "Down steps to 72204's row");
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 3)),
        "the active cell's row is the selected player"
    );
    let column = view.squad_cell.column;
    for _ in 0..3 {
        press_key(
            &mut window,
            &mut view,
            egui::Key::ArrowLeft,
            egui::Modifiers::NONE,
        );
    }
    assert_eq!(view.squad_cell.column, column - 3, "Left three columns");
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowRight,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.column, column - 2, "Right one column");
    press_key(
        &mut window,
        &mut view,
        egui::Key::Tab,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.column, column - 1, "Tab one more");
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowLeft,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.column, column - 2, "Left back one");
    press_key(
        &mut window,
        &mut view,
        egui::Key::Tab,
        egui::Modifiers::SHIFT,
    );
    assert_eq!(view.squad_cell.column, column - 3, "Shift+Tab back again");

    // Shift+Down twice and Shift+Right once: 72204's, 72205's and
    // 72206's cells in those two columns.
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::SHIFT,
    );
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::SHIFT,
    );
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowRight,
        egui::Modifiers::SHIFT,
    );
    assert_eq!(view.squad_cell.slot, 5, "the active cell reached 72206");
    assert_eq!(view.squad_cell.anchor.slot, 3, "the anchor stayed on 72204");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let headings = column_headings(&nodes);
    // Scrollable column `j` heads at `headings[j + 2]`: the frozen `#`,
    // `Name` and `Pos` come first. The block is `column - 3` through
    // `column - 2`.
    let two = [headings[column - 1].0.as_str(), headings[column].0.as_str()];
    assert_eq!(
        selection_paint(&shapes, &visuals).0.len(),
        6,
        "the three rows' two columns are washed"
    );
    for name in ["P72203", "P72207"] {
        for heading in two {
            assert!(
                !cell_washed(&shapes, &nodes, &visuals, name, heading),
                "{name}'s cell under {heading} is not washed"
            );
        }
    }

    // Up collapses to 72205's cell alone.
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowUp,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.slot, 4, "Up stepped back to 72205");
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
        (view.squad_cell.slot, view.squad_cell.column),
        "the active cell alone is selected"
    );

    // Shift+Enter steps up too, and Shift extends no block there: the one
    // Shift+Down made from 72205's to 72207's ends on 72206's cell alone.
    for which in [egui::Key::ArrowDown, egui::Key::ArrowDown, egui::Key::Enter] {
        press_key(&mut window, &mut view, which, egui::Modifiers::SHIFT);
    }
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.slot),
        (5, 5),
        "Shift+Enter stepped up to 72206's cell alone"
    );

    // 72208's Finishing clicked and the pointer dragged to 72210's:
    // the three rows' Finishing cells selected.
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72208", &finishing, false);
    let nodes = draw(&mut window, &mut view);
    let from = centre(cell_in_row(&nodes, "P72208", &finishing, Role::Label));
    let onto = centre(cell_in_row(&nodes, "P72210", &finishing, Role::Label));
    drag(&mut window, from, onto, &mut view);
    assert_eq!(view.squad_cell.slot, 9, "the drag's active cell is 72210's");
    assert_eq!(
        view.squad_cell.anchor.slot, 7,
        "the drag's anchor is 72208's"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 9)),
        "the drag's active cell's row is the selected player"
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    for name in ["P72208", "P72209", "P72210"] {
        assert!(
            cell_washed(&shapes, &nodes, &visuals, name, &finishing),
            "{name}'s Finishing cell is washed"
        );
    }
    assert!(
        !cell_washed(&shapes, &nodes, &visuals, "P72207", &finishing)
            && !cell_washed(&shapes, &nodes, &visuals, "P72211", &finishing),
        "the rows between them are not washed"
    );

    // The Finishing heading's click sorts: the active cell stays on
    // 72210 and alone selected. A Shift+click on 72203's Finishing then
    // blocks the rows between them in the sorted order.
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, &finishing), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 9, "the sort kept the cell on 72210");
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
        (view.squad_cell.slot, view.squad_cell.column),
        "the sort left the active cell alone selected"
    );
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert_eq!(
        selection_paint(&shapes, &visuals).0.len(),
        1,
        "one cell washed after the sort"
    );
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let y = |name: &str| label_bounds(&nodes, name).y0;
    let rows_between = ((y("P72210") - y("P72203")).abs() / 20.0).round() as usize + 1;
    assert_eq!(
        selection_paint(&shapes, &visuals).0.len(),
        rows_between,
        "the block is the rows between 72210's and 72203's in the sorted order"
    );
    for name in ["P72210", "P72203"] {
        assert!(
            cell_washed(&shapes, &nodes, &visuals, name, &finishing),
            "{name}'s Finishing cell is washed"
        );
    }

    // PageDown moves the selected player and the active cell follows.
    let before = view.selected;
    press_key(
        &mut window,
        &mut view,
        egui::Key::PageDown,
        egui::Modifiers::NONE,
    );
    let Some(Selection::Player(_, slot)) = view.selected else {
        panic!("PageDown kept a player selected");
    };
    assert_ne!(view.selected, before, "PageDown selected another player");
    assert_eq!(view.squad_cell.slot, slot, "the active cell is in his row");
}

// The page keys step seven rows and stop at the first and the last, whatever the player list,
// which Squad does not show, would list: its filter here leaves 72210's row alone.
// SE-GUI-109
#[test]
fn the_page_keys_step_through_the_tables_rows() {
    let (mut view, mut window) = squad_selection_window("squad_block_page", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72203", "Speed");
    view.filter = "P72210".to_owned();
    for (which, slot) in [
        (egui::Key::PageDown, 9),
        (egui::Key::PageDown, 16),
        (egui::Key::PageDown, 22),
        (egui::Key::PageUp, 15),
        (egui::Key::PageUp, 8),
        (egui::Key::PageUp, 1),
        (egui::Key::PageUp, 0),
    ] {
        press_key(&mut window, &mut view, which, egui::Modifiers::NONE);
        assert_eq!(view.squad_cell.slot, slot, "{which:?}");
        assert_eq!(view.selected, Some(Selection::Player(722, slot)));
    }
}

// A player selected outside the table, as a Live AATF row's click selects one, takes the active
// cell to his row, scrolled into view; a team picked there leaves the cell's player selected.
#[test]
fn the_active_cell_follows_a_player_selected_elsewhere() {
    let (mut view, mut window) = squad_selection_window("squad_block_follow", 1600.0, 400.0);
    pick_block(
        &mut window,
        &mut view,
        ("P72203", "Speed"),
        ("P72205", "Speed"),
    );
    let column = view.squad_cell.column;
    view.selected = Some(Selection::Player(722, 22));
    draw(&mut window, &mut view);
    // The table takes the scroll one frame after it is asked for.
    draw(&mut window, &mut view);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let alone = |view: &SaveView| {
        let cell = &view.squad_cell;
        (cell.anchor.slot, cell.anchor.column) == (cell.slot, cell.column)
    };
    assert_eq!((view.squad_cell.slot, view.squad_cell.column), (22, column));
    assert!(alone(&view), "the block ended");
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert!(
        matches!(edged[..], [cell] if table.contains_rect(cell)),
        "{edged:?} in {table:?}"
    );

    view.team = TeamChoice::Team(717);
    view.selected = Some(Selection::Team(717));
    draw(&mut window, &mut view);
    let slot = view.squad_cell.slot;
    assert_eq!(view.selected, Some(Selection::Player(717, slot)));
    assert!(alone(&view), "no block carried to another team");
}

// The active cell's own player selected again outside the table, his row scrolled out of view,
// scrolls it back: a Live AATF row's click asks the list to show his row, and Squad's table
// follows the ask though the cell has not moved.
#[test]
fn the_active_cells_player_selected_again_elsewhere_scrolls_his_row_back() {
    let (mut view, mut window) = squad_selection_window("squad_block_again", 1600.0, 400.0);
    view.selected = Some(Selection::Player(722, 2));
    draw(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 2, "premise: the cell is on his row");
    let shown = |window: &mut Headless, view: &mut SaveView| {
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let visuals = window.ctx.global_style().visuals.clone();
        let table = table_rect(&shapes, visuals.extreme_bg_color);
        let (_, edged) = selection_paint(&shapes, &visuals);
        matches!(edged[..], [cell] if table.contains_rect(cell))
    };
    assert!(shown(&mut window, &mut view), "premise: his row shows");
    wheel_down(&mut window, &mut view, 2000.0);
    assert!(!shown(&mut window, &mut view), "premise: scrolled away");

    // What a Live AATF row's click on him leaves (`live_aatf.rs`).
    view.selected = Some(Selection::Player(722, 2));
    view.reveal_selected = Some(Reveal::Nearest);
    draw(&mut window, &mut view);
    // The table takes the scroll one frame after it is asked for.
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 2);
    assert!(shown(&mut window, &mut view), "his row scrolled back");
}

// An undo that moves the players selected together to other rows leaves the
// active cell on one of theirs, and not on the row they left.
#[test]
fn an_undo_that_moves_the_group_keeps_the_active_cell_on_its_rows() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_group_undo", 1600.0, DEFAULT_PANE.y);
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let nodes = draw(&mut window, &mut view);
    let prowess = "Offensive Awareness";
    click_squad_label(&mut window, &mut view, &nodes, "P72203", prowess, false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Name", true);
    assert_eq!(view.group, vec![(722, 3), (722, 2)]);
    assert_eq!(view.squad_cell.slot, 3, "premise: 72210's cell is active");

    undo(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.group, vec![(722, 9), (722, 2)]);
    assert_eq!(view.squad_cell.slot, 9, "on 72210's row, not 72204's");
}

// An undo that moves the active player back to a row the short table
// cannot show scrolls to him; one that moves only a player apart
// scrolls nothing, even with the active cell out of view.
#[test]
fn an_undo_that_moves_the_active_player_back_scrolls_to_him() {
    let (mut view, mut window) = squad_selection_window("squad_block_undo_reveal", 1600.0, 380.0);
    let last_id = *gd_ids(view.session.as_ref().unwrap().file())
        .last()
        .expect("/gd/ has players");
    let last = format!("P{last_id}");
    let last_slot = slot_of(&view, 722, last_id);
    let nodes = draw(&mut window, &mut view);
    assert!(
        !squad_rows(&nodes).iter().any(|(_, name)| name == &last),
        "premise: the last roster player's row is not drawn"
    );

    view.session
        .as_mut()
        .unwrap()
        .move_player(722, last_slot, 5);
    let nodes = draw(&mut window, &mut view);
    assert!(
        squad_rows(&nodes).iter().any(|(_, name)| name == &last),
        "premise: the move brought his row into view"
    );
    click_squad_label(&mut window, &mut view, &nodes, &last, "Speed", false);
    assert_eq!(view.squad_cell.slot, 5, "premise: his cell is active");

    undo(&mut window, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, last_slot)),
        "premise: the selection followed him back"
    );
    assert_eq!(
        view.squad_cell.slot, last_slot,
        "premise: his cell followed"
    );
    draw(&mut window, &mut view);
    draw(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let drawn: Vec<String> = squad_rows(&nodes)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert!(
        drawn.iter().any(|name| name == &last),
        "the undo's frame drew his row; drew {drawn:?}"
    );
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    let cell = table_cell_bounds(&nodes, &last, "Speed");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "his cell is edged"
    );

    // A fresh window puts the table back at its first row: the first
    // half left it scrolled to the last.
    window = Headless::sized(1600.0, 380.0);
    view.session
        .as_mut()
        .unwrap()
        .move_player(722, last_slot, 5);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, &last, "Speed", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Speed", true);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's cell is active");
    assert_eq!(cells_apart(&view)[0].0, 5, "premise: his cell is apart");
    // The rows drawn, by slot: the move back changes who stands on them.
    let slots = |nodes: &[accesskit::Node]| -> Vec<String> {
        squad_rows(nodes)
            .into_iter()
            .map(|(slot, _)| slot)
            .collect()
    };
    let nodes = wheel_down(&mut window, &mut view, 2000.0);
    assert!(
        !squad_rows(&nodes).iter().any(|(_, name)| name == "P72203"),
        "premise: the active cell's row is out of view"
    );
    let before = slots(&nodes);

    undo(&mut window, &mut view);
    assert_eq!(
        cells_apart(&view)[0].0,
        last_slot,
        "premise: the undo moved his cell"
    );
    draw(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(slots(&nodes), before, "the table scrolled nowhere");
}

// An undo that moves the roster keeps each cell in its own column:
// 72210 moved to slot 3, his Age clicked and 72203's Speed
// Ctrl+clicked, the move undone, 55 typed — his Age and 72203's Speed
// take it, and the players around slot 4 keep their values.
#[test]
fn an_undo_that_moves_the_roster_keeps_the_cells_apart_in_their_columns() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_undo_columns", 1600.0, DEFAULT_PANE.y);
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Age", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Speed", true);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's Speed is active");
    assert_eq!(view.squad_cell.apart.len(), 1, "premise: his Age is apart");
    assert_eq!(view.squad_cell.apart[0].slot, 3, "on 72210's moved row");

    undo(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 2, "72203's cell stayed put");
    assert_eq!(
        view.squad_cell.apart[0].slot, 9,
        "his Age followed him back"
    );
    assert_eq!(view.group, vec![(722, 2), (722, 9)]);
    let kept: Vec<(u32, u8, u8)> = [3, 4]
        .into_iter()
        .map(|slot| {
            let id = view
                .session
                .as_ref()
                .unwrap()
                .slot_player(722, slot)
                .expect("the slot holds a player");
            (id, player(&view, id).basic.age, speed(&view, id))
        })
        .collect();
    assert_ne!(
        player(&view, 72210).basic.age,
        55,
        "premise: 72210's Age is not 55"
    );
    assert_ne!(speed(&view, 72203), 55, "premise: 72203's Speed is not 55");

    type_text(&mut window, &mut view, "55");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72210).basic.age, 55, "his Age took the text");
    assert_eq!(speed(&view, 72203), 55, "72203's Speed took the text");
    for (id, age, was) in kept {
        assert_eq!(player(&view, id).basic.age, age, "{id}'s Age kept");
        assert_eq!(speed(&view, id), was, "{id}'s Speed kept");
    }
}

// The same move with the clicks reversed: 72203's Age clicked, 72210's
// Speed Ctrl+clicked, so 72210 is the active cell's player — after the
// undo and 55, 72210's Speed and 72203's Age read 55 and neither's other
// column changed.
#[test]
fn an_undo_that_moves_the_roster_keeps_the_active_cell_on_its_player() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_undo_player", 1600.0, DEFAULT_PANE.y);
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Age", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Speed", true);
    assert_eq!(view.squad_cell.slot, 3, "premise: 72210's Speed is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        1,
        "premise: 72203's Age is apart"
    );

    undo(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 9, "his cell followed him back");
    assert_eq!(view.squad_cell.apart[0].slot, 2, "72203's Age stayed put");
    assert_eq!(view.group, vec![(722, 9), (722, 2)]);
    let kept = [
        (72210, player(&view, 72210).basic.age, speed(&view, 72210)),
        (72203, player(&view, 72203).basic.age, speed(&view, 72203)),
    ];
    assert_ne!(speed(&view, 72210), 55, "premise: 72210's Speed is not 55");
    assert_ne!(
        player(&view, 72203).basic.age,
        55,
        "premise: 72203's Age is not 55"
    );

    type_text(&mut window, &mut view, "55");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(speed(&view, 72210), 55, "his Speed took the text");
    assert_eq!(
        player(&view, 72203).basic.age,
        55,
        "72203's Age took the text"
    );
    for (id, age, was) in kept {
        let (now_age, now_speed) = (player(&view, id).basic.age, speed(&view, id));
        let other = if id == 72210 { now_age } else { now_speed };
        let was_other = if id == 72210 { age } else { was };
        assert_eq!(other, was_other, "{id}'s other column kept its value");
    }
}

// One move shifts slots 3 to 9 together: two moved players' cells apart
// in different columns and a block from a third moved row to a fourth's
// each land back on their own player and column after the undo.
#[test]
fn an_undo_that_moves_the_roster_keeps_every_cells_own_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_undo_all", 1600.0, DEFAULT_PANE.y);
    view.session.as_mut().unwrap().move_player(722, 9, 3);

    let prowess = "Offensive Awareness";
    let mut nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Speed", false);
    nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Age", true);
    nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72208", prowess, true);
    nodes = draw(&mut window, &mut view);
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72209", prowess);
    assert_eq!(view.squad_cell.slot, 9, "premise: 72209's cell is active");
    assert_eq!(view.squad_cell.anchor.slot, 8, "premise: 72208's anchors");
    assert_eq!(view.squad_cell.apart.len(), 2, "premise: two cells apart");
    assert_eq!(
        view.squad_cell.apart[0].slot, 6,
        "premise: 72206's Age is apart"
    );
    assert_eq!(
        view.squad_cell.apart[1].slot, 3,
        "premise: 72210's Speed is apart"
    );
    assert!(
        view.group.contains(&(722, 8)) && view.group.contains(&(722, 9)),
        "premise: the block covers 72208's and 72209's rows"
    );

    let column = view.squad_cell.column;
    let anchor_column = view.squad_cell.anchor.column;
    let apart = cells_apart(&view);

    undo(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 8, "72209's cell is on his row");
    assert_eq!(view.squad_cell.column, column, "the active column kept");
    assert_eq!(view.squad_cell.anchor.slot, 7, "72208's cell anchors");
    assert_eq!(
        view.squad_cell.anchor.column, anchor_column,
        "the anchor column kept"
    );
    assert_eq!(
        cells_apart(&view),
        [(5, apart[0].1.clone()), (9, apart[1].1.clone())],
        "72206's and 72210's cells are on their rows, each in its column"
    );
    assert!(
        view.group.contains(&(722, 7)) && view.group.contains(&(722, 8)),
        "the block's rows are on 72208's and 72209's"
    );
}

// The same cells, the move undone on Stats, where the table is not shown,
// then 72210 selected there: entering Squad puts the active cell on his row
// alone, as every entry does, rather than keeping the cells the undo moved.
#[test]
fn an_undo_on_another_screen_leaves_entering_squad_to_follow_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_undo_elsewhere", 1600.0, DEFAULT_PANE.y);
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Age", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Speed", true);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's Speed is active");
    assert_eq!(view.squad_cell.apart.len(), 1, "premise: his Age is apart");

    press_segment(&mut window, &mut view, "Stats");
    draw(&mut window, &mut view);
    undo(&mut window, &mut view);
    view.selected = Some(Selection::Player(722, 9));
    view.group.clear();
    draw(&mut window, &mut view);
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert_eq!(view.squad_cell.slot, 9, "the active cell is on 72210's row");
    assert!(view.squad_cell.apart.is_empty(), "no cell is kept apart");
}

// With cells apart an arrow steps to the next row, not to the next row
// holding a selected cell: Shift+Up from 72210's widens the block to
// 72209's and keeps the cells apart, a plain Up goes on to 72208's and
// ends them.
// SE-GUI-114
#[test]
fn up_steps_to_the_next_row_and_a_plain_step_ends_the_cells_apart() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_group_step", 1600.0, DEFAULT_PANE.y);
    let prowess = "Offensive Awareness";
    pick_apart_names(&mut window, &mut view, prowess);
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");

    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowUp,
        egui::Modifiers::SHIFT,
    );
    assert_eq!(
        view.squad_cell.slot, 8,
        "Shift+Up stepped to 72209's row, the row above"
    );
    assert_eq!(
        view.squad_cell.anchor.slot, 9,
        "the anchor stayed on 72210's"
    );
    assert_eq!(view.squad_cell.apart.len(), 2, "the cells apart stayed");
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowUp,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        view.squad_cell.slot, 7,
        "Up stepped to 72208's row, not to 72206's"
    );
    assert!(
        view.group.is_empty() && view.squad_cell.apart.is_empty(),
        "the plain step ended the cells apart"
    );
}

// A plain step ends the block and the cells apart even where the
// table's edge stops the move: Up on the first row and Right on the
// last column collapse the selection to the active cell.
// SE-GUI-114
#[test]
fn a_plain_step_at_the_tables_edge_ends_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_edge_step", 12000.0, DEFAULT_PANE.y);
    let speed = stat_name(PesVersion::Pes21, "speed");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &speed, false);
    let nodes = draw(&mut window, &mut view);
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72202", "Age");
    assert_eq!(
        view.squad_cell.slot, 0,
        "premise: 72202's row is the table's first"
    );
    assert_eq!(
        view.squad_cell.anchor.slot, 2,
        "premise: the anchor stayed on 72203's"
    );
    assert_ne!(
        view.squad_cell.anchor.column, view.squad_cell.column,
        "premise: the block spans columns"
    );

    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowUp,
        egui::Modifiers::NONE,
    );
    assert_eq!(view.squad_cell.slot, 0, "Up at the first row moved nothing");
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
        (view.squad_cell.slot, view.squad_cell.column),
        "the plain step at the edge collapsed the block to the active cell"
    );
    assert!(view.group.is_empty(), "and left no group");

    // The last column, in the window wide enough to draw it.
    let nodes = draw(&mut window, &mut view);
    let last = card_name(COM_STYLES[COM_STYLES.len() - 1]);
    assert!(
        has_heading(&nodes, &last),
        "premise: the window shows the last column"
    );
    let cell = cell_in_row(&nodes, "P72203", &last, Role::CheckBox);
    let beside = centre(cell) - egui::vec2(8.0, 0.0);
    press_release(&mut window, beside, |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let nodes = draw(&mut window, &mut view);
    ctrl_click(
        &mut window,
        cell_in_row(&nodes, "P72206", &last, Role::CheckBox),
        &mut view,
    );
    assert_eq!(view.squad_cell.slot, 5, "premise: 72206's cell is active");
    assert_eq!(view.squad_cell.apart.len(), 1, "premise: a cell is apart");
    let column = view.squad_cell.column;

    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowRight,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.column),
        (5, column),
        "Right at the last column moved nothing"
    );
    assert!(
        view.squad_cell.apart.is_empty() && view.group.is_empty(),
        "the plain step at the edge ended the cells apart"
    );
}

// Shift+Right widens the active cell's block alone: its row's cells under
// the two columns wash, the cells apart keep theirs, and the rows between
// are not washed.
// SE-GUI-108
#[test]
fn shift_right_widens_the_active_cells_block_alone() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_group_wash", 1600.0, DEFAULT_PANE.y);
    let prowess = "Offensive Awareness";
    pick_apart_names(&mut window, &mut view, prowess);
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowRight,
        egui::Modifiers::SHIFT,
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let headings = column_headings(&nodes);
    let at = headings
        .iter()
        .position(|(text, _)| text == prowess)
        .expect("Offensive Awareness heads a column");
    let two = [prowess, headings[at + 1].0.as_str()];
    for heading in two {
        assert!(
            cell_washed(&shapes, &nodes, &visuals, "P72210", heading),
            "72210's cell under {heading} is washed"
        );
    }
    for name in ["P72203", "P72206"] {
        assert!(
            cell_washed(&shapes, &nodes, &visuals, name, prowess),
            "{name}'s Offensive Awareness cell is washed"
        );
        assert!(
            !cell_washed(&shapes, &nodes, &visuals, name, headings[at + 1].0.as_str()),
            "{name}'s cell under the next column is not washed"
        );
    }
    for name in ["P72204", "P72205", "P72207", "P72208", "P72209"] {
        for heading in two {
            assert!(
                !cell_washed(&shapes, &nodes, &visuals, name, heading),
                "{name}'s cell under {heading} is not washed"
            );
        }
    }
}

// A Shift+click with cells apart keeps them: the sparse selection's
// cells and the new block's wash together, the anchor on 72210's cell.
// SE-GUI-114
#[test]
fn a_shift_click_keeps_the_cells_apart() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_shift_click", 1600.0, DEFAULT_PANE.y);
    let prowess = "Offensive Awareness";
    pick_apart_names(&mut window, &mut view, prowess);
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        2,
        "premise: two cells are apart"
    );
    let anchor = (view.squad_cell.anchor.slot, view.squad_cell.anchor.column);

    let nodes = draw(&mut window, &mut view);
    shift_click_squad_label(&mut window, &mut view, &nodes, "P72210", "Speed");
    assert_eq!(
        view.squad_cell.slot, 9,
        "the active cell stayed on 72210's row"
    );
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
        anchor,
        "the anchor stayed"
    );
    assert_eq!(view.squad_cell.apart.len(), 2, "the cells apart stayed");
    assert!(
        view.group.contains(&(722, 2)) && view.group.contains(&(722, 5)),
        "the apart players' rows stayed in the group"
    );

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert!(
        cell_washed(&shapes, &nodes, &visuals, "P72210", "Speed"),
        "the new cell washes"
    );
    assert!(
        cell_washed(&shapes, &nodes, &visuals, "P72203", prowess),
        "an apart cell washes"
    );
}

// A press on a name arms no drag, with Shift held or without: pressed on
// 72206's name and dragged across Pos to Age, the release leaves his
// row's cell alone.
#[test]
fn a_drag_from_a_name_arms_no_drag() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_name_drag", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    let column_of = |heading: &str| {
        column_headings(&nodes)
            .iter()
            .position(|(text, _)| text == heading)
            .map(|at| at - 2)
            .unwrap_or_else(|| panic!("{heading} heads a scrollable column"))
    };
    let (speed_column, age_column) = (column_of("Speed"), column_of("Age"));
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Speed", false);
    for modifiers in [egui::Modifiers::NONE, egui::Modifiers::SHIFT] {
        assert_eq!(view.squad_cell.column, speed_column, "premise: on Speed");
        assert_ne!(speed_column, age_column, "premise: not on Age");
        let nodes = draw(&mut window, &mut view);
        let name = centre(cell_in_row(&nodes, "P72206", "Name", Role::Label));
        let age = centre(cell_in_row(&nodes, "P72206", "Age", Role::Label));
        let mut press = vec![egui::Event::ModifiersChanged(modifiers)];
        press.extend(pointer_at_with(name, true, modifiers));
        let mut release = pointer_at_with(age, false, modifiers);
        release.push(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        for events in [press, vec![egui::Event::PointerMoved(age)], release] {
            window.frame(events, |ui| show(ui, &mut view, &|| Vec::new()));
        }
        assert_eq!(view.squad_cell.column, speed_column, "{modifiers:?}: Speed");
        assert!(
            view.squad_cell.apart.is_empty(),
            "{modifiers:?}: none apart"
        );
        assert_eq!(view.squad_cell.slot, 5, "{modifiers:?}: 72206's row");
        assert_eq!(
            (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
            (view.squad_cell.slot, view.squad_cell.column),
            "{modifiers:?}: the block is the active cell alone"
        );
    }
}

// The keys stay with the widget that holds them: a foreign focus, the
// unsaved changes' open list, the running-game question from the frame it
// opens on, or an open menu keeps Down from moving the active cell.
#[test]
fn the_keys_stay_with_the_widget_that_holds_them() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_focus", 1600.0, DEFAULT_PANE.y);
    let finishing = stat_name(PesVersion::Pes21, "finishing");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    let (slot, column) = (view.squad_cell.slot, view.squad_cell.column);

    // A widget holding the keyboard: Down leaves the cell where it was.
    window
        .ctx
        .memory_mut(|memory| memory.request_focus(egui::Id::unique("save_editor test field")));
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.column),
        (slot, column),
        "Down under a foreign focus moved nothing"
    );
    let held = window.ctx.memory(|memory| memory.focused());
    if let Some(id) = held {
        window.ctx.memory_mut(|memory| memory.surrender_focus(id));
    }

    // The unsaved changes' list, which egui does not count among its open
    // popups, holds them until it closes.
    let mut edited = player_entry(&view, 72203);
    edited.basic.height = 170;
    view.session.as_mut().unwrap().edit_player(1, edited);
    changes_popup::click_label(&mut window, &mut view);
    assert!(view.changes_list.is_some(), "premise: the list is open");
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.column),
        (slot, column),
        "Down under the changes' list moved nothing"
    );
    changes_popup::click_label(&mut window, &mut view);
    assert!(view.changes_list.is_none(), "premise: the list is closed");
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(view.squad_cell.slot, slot + 1, "Down moves again");
    press(&mut window, &mut view, egui::Key::ArrowUp);

    // The question holds them on the frame it opens too, when egui does
    // not know its layer yet.
    view.edit_mode_question = Some(EditModeQuestion {
        game: PesVersion::Pes21,
        target: view.session.as_ref().unwrap().path().to_path_buf(),
    });
    for frame in ["the first", "the next"] {
        press(&mut window, &mut view, egui::Key::ArrowDown);
        assert_eq!(
            (view.squad_cell.slot, view.squad_cell.column),
            (slot, column),
            "Down on {frame} frame of the question moved nothing"
        );
    }
    view.edit_mode_question = None;
    draw(&mut window, &mut view);

    // An open menu holds them the same way.
    view.discover = Box::new(|_| Vec::new());
    let nodes = draw(&mut window, &mut view);
    click(&mut window, menu_item(&nodes, "File"), &mut view);
    draw(&mut window, &mut view);
    press_key(
        &mut window,
        &mut view,
        egui::Key::ArrowDown,
        egui::Modifiers::NONE,
    );
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.column),
        (slot, column),
        "Down under an open menu moved nothing"
    );
}

// The pitch goes with Gameplan, and a slot popover left open on it goes too:
// Squad reached by the keyboard, with no press outside it to close it, has
// the keys at once.
#[test]
fn a_popover_left_open_on_gameplan_does_not_hold_the_keys() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_popover", 1600.0, DEFAULT_PANE.y);
    press_segment(&mut window, &mut view, "Gameplan");
    let nodes = draw(&mut window, &mut view);
    let players = team_entry(&view, 722).tactics.presets[0].formations[0].players;
    let at = (0..11)
        .filter(|&index| players[index].position != 0)
        .find_map(|index| marker_point(canvas_of(&nodes), &players, index))
        .expect("a marker a click can reach");
    super::super::click_at(&mut window, at, &mut view);
    assert!(
        view.tactics.popover_area().is_some(),
        "premise: the slot popover is open"
    );
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);
    assert!(
        view.tactics.popover_area().is_none(),
        "the popover went with the pitch"
    );
    let slot = view.squad_cell.slot;
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(view.squad_cell.slot, slot + 1, "Down moves the active cell");
}

// After a key moves the active cell the table scrolls just enough to
// show it whole, right of the frozen columns; a wheel scroll afterwards
// stays where it was left.
#[test]
fn the_active_cell_is_kept_in_view() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_reveal", 1600.0, DEFAULT_PANE.y);
    let finishing = stat_name(PesVersion::Pes21, "finishing");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &finishing, false);
    let frozen_right = heading_bounds(&nodes, "Pos").x1;

    // Right until the active cell's column is past the window's edge:
    // the scroll brings it back right of the frozen columns.
    for _ in 0..40 {
        press_key(
            &mut window,
            &mut view,
            egui::Key::ArrowRight,
            egui::Modifiers::NONE,
        );
    }
    // egui scrolls to a revealed rect at the scroll area's end and asks for
    // another pass, which draws the table at the new offset.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(edged.len(), 1, "the active cell alone is edged");
    let edge = edged[0];
    assert!(
        f64::from(edge.min.x) >= frozen_right - 0.5,
        "the active cell shows right of the frozen columns"
    );
    assert!(
        f64::from(edge.max.x) <= f64::from(table.max.x) + 0.5,
        "the active cell shows inside the window's edge: {edge:?} {table:?} column {}",
        view.squad_cell.column
    );

    // Left back to the table's first scrollable columns: each move
    // scrolls the cell back right of the frozen columns.
    for _ in 2..view.squad_cell.column {
        press_key(
            &mut window,
            &mut view,
            egui::Key::ArrowLeft,
            egui::Modifiers::NONE,
        );
    }
    assert_eq!(view.squad_cell.column, 2, "Left reached the first columns");
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(edged.len(), 1);
    assert!(
        f64::from(edged[0].min.x) >= frozen_right - 0.5
            && f64::from(edged[0].max.x) <= f64::from(table.max.x) + 0.5,
        "the active cell is whole right of the frozen columns"
    );

    // A wheel scroll afterwards stays where it was left: the reveal does
    // not run again. The scroll is read off a heading well inside the
    // view — the active cell itself may slide under the frozen columns —
    // once the wheel's own scroll has settled.
    let probe = column_headings(&nodes)[12].0.clone();
    let before = heading_bounds(&nodes, &probe).x0;
    window.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(800.0, 300.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(-60.0, 0.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    for _ in 0..20 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let after = heading_bounds(&nodes, &probe).x0;
    assert!((after - before).abs() > 1.0, "the wheel moved the table");
    for _ in 0..3 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        (heading_bounds(&nodes, &probe).x0 - after).abs() < 0.5,
        "the scroll stayed where the wheel left it"
    );
}

// The table keeps the keyboard from one frame to the next, so a Tab moves
// the active cell whichever frame it comes on, as an arrow does, and neither
// hands the keyboard to another widget.
#[test]
fn the_table_keeps_the_keyboard() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_keyboard", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Age", false);
    for idle in 2..6 {
        for _ in 0..idle {
            window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        }
        let holder = window.ctx.memory(|memory| memory.focused());
        assert!(holder.is_some(), "the table holds the keyboard");
        let column = view.squad_cell.column;
        press_key(
            &mut window,
            &mut view,
            egui::Key::Tab,
            egui::Modifiers::NONE,
        );
        assert_eq!(
            view.squad_cell.column,
            column + 1,
            "Tab after {idle} frames moves one column"
        );
        assert_eq!(
            window.ctx.memory(|memory| memory.focused()),
            holder,
            "Tab after {idle} frames leaves the keyboard with the table"
        );
    }
    let holder = window.ctx.memory(|memory| memory.focused());
    let (slot, column) = (view.squad_cell.slot, view.squad_cell.column);
    for (which, moved_to) in [
        (egui::Key::ArrowUp, (slot - 1, column)),
        (egui::Key::ArrowDown, (slot, column)),
        (egui::Key::ArrowLeft, (slot, column - 1)),
        (egui::Key::ArrowRight, (slot, column)),
    ] {
        press(&mut window, &mut view, which);
        assert_eq!(
            (view.squad_cell.slot, view.squad_cell.column),
            moved_to,
            "{which:?} moves the active cell"
        );
        assert_eq!(
            window.ctx.memory(|memory| memory.focused()),
            holder,
            "{which:?} leaves the keyboard with the table"
        );
    }
}

// A line between two cells can stand on a whole point, where a mouse stops:
// the pointer on it is in the cell right of it or under it, the first
// scrolling column's against the frozen ones and the first row's against the
// headings.
#[test]
fn a_drag_onto_a_line_between_cells_reaches_the_cell_after_it() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_lines", 1600.0, DEFAULT_PANE.y);
    // Their columns are a whole number of points wide.
    view.squad_groups = vec!["abilities".to_owned()];
    let nodes = draw(&mut window, &mut view);
    let headings = column_headings(&nodes);
    let [_, _, _, (first, _), (second, _), ..] = &headings[..] else {
        panic!("two columns after Pos");
    };
    let column_of = |heading: &str| {
        let at = headings.iter().position(|(text, _)| text == heading);
        at.unwrap_or_else(|| panic!("{heading} heads a column")) - 2
    };
    let from = centre(cell_in_row(&nodes, "P72206", "Speed", Role::Label));
    let row = centre(cell_in_row(&nodes, "P72203", "Speed", Role::Label)).y;
    let left_of = |heading: &str| heading_bounds(&nodes, heading).x0 as f32;
    let headings_bottom = heading_bounds(&nodes, "#").y1 as f32;
    for (line, at, slot, heading) in [
        (
            "Pos and the first scrolling column",
            egui::pos2(left_of(first), row),
            2,
            first.as_str(),
        ),
        (
            "the first two scrolling columns",
            egui::pos2(left_of(second), row),
            2,
            second.as_str(),
        ),
        (
            "72203's and 72204's rows",
            egui::pos2(from.x, row + 10.0),
            3,
            "Speed",
        ),
        (
            "the headings and the first row",
            egui::pos2(from.x, headings_bottom),
            0,
            "Speed",
        ),
    ] {
        assert!(
            at.x == from.x || at.x.fract() == 0.0,
            "premise: a whole point, {at:?}"
        );
        assert!(
            at.y == row || at.y.fract() == 0.0,
            "premise: a whole point, {at:?}"
        );
        drag(&mut window, from, at, &mut view);
        assert_eq!(view.squad_cell.anchor.slot, 5, "premise: from 72206's cell");
        assert_eq!(
            (view.squad_cell.slot, view.squad_cell.column),
            (slot, column_of(heading)),
            "the line between {line}"
        );
    }
}

// A press may slip as far as a click may and still pick its cell alone: six
// points, over the line to the next row, are no drag, and a seventh is one,
// however slowly the pointer got there. Once it is one, it stays one: back
// near the press, the pointer's row is the active cell's again.
#[test]
fn a_drag_starts_past_the_distance_a_click_may_slip() {
    let (mut view, mut window) = squad_selection_window("squad_block_slip", 1600.0, DEFAULT_PANE.y);
    let slip = window
        .ctx
        .options(|options| options.input_options.max_click_dist);
    let nodes = draw(&mut window, &mut view);
    let cell = centre(cell_in_row(&nodes, "P72203", "Speed", Role::Label));
    // Three points over the row's bottom line.
    let from = cell + egui::vec2(0.0, 7.0);
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    for (down, slot) in [(slip - 2.0, 2), (slip, 2), (slip + 1.0, 3), (1.0, 2)] {
        let at = from + egui::vec2(0.0, down);
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        assert_eq!(
            (view.squad_cell.anchor.slot, view.squad_cell.slot),
            (2, slot),
            "{down} points down"
        );
    }
    let at = from + egui::vec2(0.0, 1.0);
    window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
}

// Only the left button selects: after a block was dragged, the right button
// pressed and moved over other cells leaves it as it is.
#[test]
fn the_right_button_leaves_a_dragged_block_alone() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_right_button", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    let at = |name: &str| centre(cell_in_row(&nodes, name, "Age", Role::Label));
    drag(&mut window, at("P72204"), at("P72206"), &mut view);
    let block = |view: &SaveView| (view.squad_cell.anchor.slot, view.squad_cell.slot);
    assert_eq!(block(&view), (3, 5), "premise: a dragged block");
    let button = |name: &str, pressed: bool| egui::Event::PointerButton {
        pos: at(name),
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for event in [
        egui::Event::PointerMoved(at("P72209")),
        button("P72209", true),
        egui::Event::PointerMoved(at("P72210")),
        button("P72210", false),
    ] {
        let step = format!("{event:?}");
        window.frame(vec![event], |ui| show(ui, &mut view, &|| Vec::new()));
        assert_eq!(block(&view), (3, 5), "the block after {step}");
    }
}

// A drag onto the headings of a table scrolled down picks none of the rows
// they cover.
#[test]
fn a_drag_onto_the_headings_picks_no_row() {
    let (mut view, mut window) = squad_selection_window("squad_block_headings", 1600.0, 420.0);
    let nodes = draw(&mut window, &mut view);
    let top = label_bounds(&nodes, "P72201").y0;
    window.frame(
        vec![
            egui::Event::PointerMoved(egui::pos2(800.0, 300.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -600.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    for _ in 0..20 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let nodes = draw(&mut window, &mut view);
    let cell = centre(cell_in_row(&nodes, "P72220", "Age", Role::Label));
    assert!(
        label_bounds(&nodes, "P72220").y0 < top + 19.0 * 20.0 - 60.0,
        "premise: the table is scrolled down"
    );
    let heading = centre(heading_node(&nodes, "Age"));
    drag(&mut window, cell, heading, &mut view);
    assert_eq!(view.squad_cell.slot, 19, "the active cell is still 72220's");
}

// A Ctrl+press arms a drag that adds the dragged block beside the
// cells selected: 72203's Age clicked, then with Ctrl held a press on
// 72206's Age dragged to 72208's Nation selects 72203's Age and the
// block 72206-72208 by Age-Nation apart; a plain drag after selects
// its own block alone.
// SE-GUI-108
#[test]
fn a_ctrl_drag_adds_a_block_beside_the_cells_selected() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_group_drag", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Age", false);
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's Age is active");
    assert!(view.squad_cell.apart.is_empty(), "premise: no cells apart");

    let nodes = draw(&mut window, &mut view);
    let at = |name: &str, heading: &str| centre(cell_in_row(&nodes, name, heading, Role::Label));
    let column = view.squad_cell.column;
    let ctrl = egui::Modifiers::COMMAND;
    window.frame(
        [egui::Event::ModifiersChanged(ctrl)]
            .into_iter()
            .chain(pointer_at_with(at("P72206", "Age"), true, ctrl))
            .collect(),
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        view.squad_cell.slot, 5,
        "premise: the Ctrl+press made 72206's Age active"
    );
    assert_eq!(
        view.squad_cell.apart.len(),
        1,
        "premise: 72203's Age is apart"
    );
    let onto = at("P72208", "Nation");
    window.frame(vec![egui::Event::PointerMoved(onto)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(pointer_at_with(onto, false, ctrl), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![egui::Event::ModifiersChanged(egui::Modifiers::default())],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(view.squad_cell.slot, 7, "the drag's active cell is 72208's");
    assert_eq!(view.squad_cell.column, column + 1, "its column is Nation");
    assert_eq!(view.squad_cell.anchor.slot, 5, "the anchor is 72206's");
    assert_eq!(view.squad_cell.anchor.column, column, "the anchor is Age");
    assert_eq!(view.squad_cell.apart.len(), 1, "72203's Age stayed apart");
    assert_eq!(
        view.group,
        vec![(722, 7), (722, 5), (722, 6), (722, 2)],
        "72208's row, the block's rows and the cell apart's"
    );

    // A plain drag after selects its own block alone.
    let nodes = draw(&mut window, &mut view);
    let at = |name: &str, heading: &str| centre(cell_in_row(&nodes, name, heading, Role::Label));
    drag(
        &mut window,
        at("P72204", "Age"),
        at("P72205", "Age"),
        &mut view,
    );
    assert_eq!(view.squad_cell.slot, 4, "the active cell is 72205's");
    assert_eq!(view.squad_cell.anchor.slot, 3, "the anchor is 72204's");
    assert!(
        view.squad_cell.apart.is_empty() && view.group.is_empty(),
        "the cells apart ended"
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert_eq!(
        selection_paint(&shapes, &visuals).0.len(),
        2,
        "72204's and 72205's Age alone wash"
    );
    for name in ["P72204", "P72205"] {
        assert!(
            cell_washed(&shapes, &nodes, &visuals, name, "Age"),
            "{name}'s Age cell is washed"
        );
    }
    for name in ["P72203", "P72206"] {
        assert!(
            !cell_washed(&shapes, &nodes, &visuals, name, "Age"),
            "{name}'s Age cell is not washed"
        );
    }
}

// A Ctrl+click after a drag keeps the dragged block selected apart: 72206's
// Age dragged to 72208's Nation, then 72210's Age Ctrl+clicked, leaves
// 72210's Age active and the block's six cells apart.
// SE-GUI-114
#[test]
fn a_ctrl_click_after_a_drag_keeps_the_block_apart() {
    let (mut view, mut window) =
        squad_selection_window("squad_block_ctrl_after_drag", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    let at = |name: &str, heading: &str| centre(cell_in_row(&nodes, name, heading, Role::Label));
    drag(
        &mut window,
        at("P72206", "Age"),
        at("P72208", "Nation"),
        &mut view,
    );
    let column = view.squad_cell.anchor.column;
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.anchor.slot),
        (7, 5),
        "premise: the block runs from 72206's row to 72208's"
    );
    assert_eq!(
        view.squad_cell.column,
        column + 1,
        "premise: the block is two columns wide"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Age", true);
    assert_eq!(view.squad_cell.slot, 9, "72210's cell is active");
    assert_eq!(view.squad_cell.column, column, "its column is Age");
    assert_eq!(
        view.squad_cell.apart.len(),
        6,
        "the block's six cells are apart"
    );
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 5), (722, 6), (722, 7)],
        "72210's row and the block's rows"
    );
}

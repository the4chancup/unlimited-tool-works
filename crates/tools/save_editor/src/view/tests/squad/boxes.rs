use super::block::shift_click;
use super::typing::{pick, player, press, speed, type_text, undo};
use super::*;

/// The Heading card's place in `SKILLS`.
fn heading_card() -> usize {
    let card = SKILLS.iter().position(|skill| *skill == "heading");
    card.expect("heading is a skill")
}

/// Squad open on /gd/ in a window that shows every column, 72201 the captain and `holders` the only
/// players with a card, Heading.
pub(super) fn gd_cards(test: &str, holders: &[u32]) -> (SaveView, Headless) {
    let path = gd_named(test);
    let mut file = EditFile::load(&path).unwrap();
    for id in gd_ids(&file) {
        let player = file.player_mut(id).unwrap();
        player.skills = pes_savefile::model::PlayerSkills::default();
        player.skills.skills[heading_card()] = holders.contains(&id);
    }
    let team = file.team_mut(722).unwrap();
    team.tactics.set_pieces.captain = 1;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    (view, window)
}

/// The /gd/ players who hold Heading.
pub(super) fn holders(view: &SaveView) -> Vec<u32> {
    let file = view.session.as_ref().unwrap().file();
    let mut ids = gd_ids(file);
    ids.retain(|&id| player(view, id).skills.skills[heading_card()]);
    ids
}

/// The player /gd/'s captain slot names.
pub(super) fn captain(view: &SaveView) -> u32 {
    let team = view.session.as_ref().unwrap().file().team(722).unwrap();
    team.roster[usize::from(team.tactics.set_pieces.captain)].player_id
}

/// The middle of `name`'s Heading box.
pub(super) fn heading_box(window: &mut Headless, view: &mut SaveView, name: &str) -> egui::Pos2 {
    let nodes = draw(window, view);
    centre(cell_in_row(&nodes, name, "Heading", Role::CheckBox))
}

/// `name`'s Heading box clicked.
fn click_heading(window: &mut Headless, view: &mut SaveView, name: &str) {
    let at = heading_box(window, view, name);
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

/// `name`'s Heading cell clicked beside its box.
fn click_beside_heading(window: &mut Headless, view: &mut SaveView, name: &str) {
    let at = heading_box(window, view, name) - egui::vec2(8.0, 0.0);
    press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
}

/// `name`'s Captain radio clicked.
fn click_captain(window: &mut Headless, view: &mut SaveView, name: &str) {
    let nodes = draw(window, view);
    let radio = cell_in_row(&nodes, name, "Captain", Role::RadioButton);
    click(window, radio, view);
}

// SE-GUI-99
#[test]
fn space_gives_the_selected_cards_one_value_and_a_radio_picks_the_captain() {
    let (mut view, mut window) = gd_cards("squad_boxes_99", &[72203]);
    click_beside_heading(&mut window, &mut view, "P72201");
    let at = heading_box(&mut window, &mut view, "P72203");
    shift_click(&mut window, &mut view, at);
    assert_eq!(holders(&view), [72203], "selecting flips nothing");
    press(&mut window, &mut view, egui::Key::Space);
    assert!(holders(&view).is_empty(), "neither holds it");
    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(holders(&view), [72201, 72203], "both hold it");
    undo(&mut window, &mut view);
    assert!(holders(&view).is_empty(), "each Space is one undo step");
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203]);

    assert_eq!(captain(&view), 72201, "premise");
    click_captain(&mut window, &mut view, "P72205");
    assert_eq!(captain(&view), 72205);
    undo(&mut window, &mut view);
    assert_eq!(captain(&view), 72201);
}

// A COM playing style's box writes that style, and no skill at its place in the skills' list.
#[test]
fn a_com_playing_styles_box_writes_the_style() {
    let (mut view, mut window) = gd_cards("squad_boxes_com", &[]);
    let before = player(&view, 72205).skills.clone();
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72205", &card_name(COM_STYLES[1]), Role::CheckBox);
    click(&mut window, cell, &mut view);
    let mut expected = before.clone();
    expected.com_styles[1] = true;
    assert_eq!(player(&view, 72205).skills, expected);
    undo(&mut window, &mut view);
    assert_eq!(player(&view, 72205).skills, before, "one undo step");
}

// Space on a Captain cell, with a block of three rows selected: the active row's player alone.
#[test]
fn space_on_captain_makes_the_active_rows_player_the_captain() {
    let (mut view, mut window) = gd_cards("squad_boxes_captain_space", &[]);
    click_captain(&mut window, &mut view, "P72203");
    let nodes = draw(&mut window, &mut view);
    let radio = cell_in_row(&nodes, "P72205", "Captain", Role::RadioButton);
    shift_click(&mut window, &mut view, centre(radio));
    assert_eq!(captain(&view), 72203, "Shift+click picks no captain");
    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(captain(&view), 72205);
}

// SE-GUI-108
#[test]
fn a_box_clicked_in_a_group_flips_the_card_for_all_of_it() {
    let (mut view, mut window) = gd_cards("squad_boxes_108", &[72203]);
    click_beside_heading(&mut window, &mut view, "P72203");
    for name in ["P72206", "P72210"] {
        let nodes = draw(&mut window, &mut view);
        let node = cell_in_row(&nodes, name, "Heading", Role::CheckBox);
        ctrl_click(&mut window, node, &mut view);
    }
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");
    assert_eq!(holders(&view), [72203], "premise: only 72203 holds Heading");
    click_heading(&mut window, &mut view, "P72210");
    assert_eq!(holders(&view), [72203, 72206, 72210]);
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 5), (722, 2)],
        "the box click kept the cells apart"
    );
    assert_eq!(view.squad_cell.apart.len(), 2);
    press(&mut window, &mut view, egui::Key::Space);
    assert!(holders(&view).is_empty(), "Space cleared all three cards");
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203, 72206, 72210], "the Space undone");
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203], "the box click undone, one step");

    // Outside the group: his card alone, and the group ends.
    click_heading(&mut window, &mut view, "P72215");
    assert_eq!(holders(&view), [72203, 72215]);
    assert!(view.group.is_empty());
}

// A plain press on a selected card's box flips to the opposite of the
// clicked card's value, not the active one's: 72203's Heading checked,
// 72210's active and unchecked — the click clears all three.
#[test]
fn a_box_clicked_on_a_selected_card_flips_to_the_opposite_of_the_clicked_cards_value() {
    let (mut view, mut window) = gd_cards("squad_boxes_clicked", &[72203]);
    click_beside_heading(&mut window, &mut view, "P72203");
    for name in ["P72206", "P72210"] {
        let nodes = draw(&mut window, &mut view);
        let node = cell_in_row(&nodes, name, "Heading", Role::CheckBox);
        ctrl_click(&mut window, node, &mut view);
    }
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");
    assert_eq!(holders(&view), [72203], "premise: only 72203 holds Heading");

    click_heading(&mut window, &mut view, "P72203");
    assert!(
        holders(&view).is_empty(),
        "the clicked card's check cleared all three"
    );
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 5), (722, 2)],
        "the cells apart stayed"
    );
    assert_eq!(view.squad_cell.apart.len(), 2);
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203], "one undo step");
}

// A held press that never moves is no drag: clearing 72203's Heading
// card re-sorts the rows under the still pointer, and the release
// selects his cell alone.
#[test]
fn a_held_press_that_never_moves_is_no_drag() {
    let (mut view, mut window) = gd_cards("squad_boxes_hold", &[72203]);
    // The card column's Heading is the rightmost of the two headings
    // named Heading; one click sorts the held count greatest first.
    let nodes = draw(&mut window, &mut view);
    let row = headings_y(&nodes);
    let heading = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label
                && node.value() == Some("Heading")
                && node
                    .bounds()
                    .is_some_and(|bounds| (bounds.y0 - row).abs() < 1.0)
        })
        .max_by(|a, b| {
            a.bounds()
                .unwrap()
                .x0
                .partial_cmp(&b.bounds().unwrap().x0)
                .unwrap()
        })
        .expect("the card Heading heading");
    click(&mut window, heading, &mut view);
    assert!(
        view.squad_sort.is_some(),
        "premise: the click sorted the table"
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        squad_rows(&nodes)[0].1,
        "P72203",
        "premise: the holder sorts first"
    );
    let at = centre(cell_in_row(&nodes, "P72203", "Heading", Role::CheckBox));
    window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(holders(&view).is_empty(), "the press cleared his card");
    let (_, moved_nodes, _) = window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_ne!(
        squad_rows(&moved_nodes)[0].1,
        "P72203",
        "premise: the cleared card's row is no longer first"
    );
    window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(holders(&view).is_empty(), "the click cleared his card");
    assert_eq!(view.squad_cell.slot, 2, "his cell stayed on his player");
    let nodes = draw(&mut window, &mut view);
    let row = label_bounds(&nodes, "P72203");
    let centre_y = (row.y0 + row.y1) / 2.0;
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "one cell washes");
    assert!(
        washed
            .iter()
            .any(|rect| ((rect.center().y as f64) - centre_y).abs() < 10.0)
            && edged
                .iter()
                .any(|rect| ((rect.center().y as f64) - centre_y).abs() < 10.0),
        "the washed and edged cell is on his row"
    );
}

// `1` sets a card and `0` clears it over cells apart, as the box does:
// two unticked Heading cells take `1`, one Undo takes it back, `0`
// clears them.
#[test]
fn typed_one_sets_and_zero_clears_the_cards_apart() {
    let (mut view, mut window) = gd_cards("squad_boxes_typed_card", &[]);
    click_beside_heading(&mut window, &mut view, "P72203");
    let nodes = draw(&mut window, &mut view);
    let node = cell_in_row(&nodes, "P72206", "Heading", Role::CheckBox);
    ctrl_click(&mut window, node, &mut view);
    assert_eq!(view.squad_cell.apart.len(), 1, "premise: two cells apart");
    type_text(&mut window, &mut view, "2");
    press(&mut window, &mut view, egui::Key::Enter);
    assert!(holders(&view).is_empty(), "`2` set neither card");
    type_text(&mut window, &mut view, "1");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(holders(&view), [72203, 72206], "`1` set both cards");
    type_text(&mut window, &mut view, "0");
    press(&mut window, &mut view, egui::Key::Enter);
    assert!(holders(&view).is_empty(), "`0` cleared both cards");
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203, 72206], "one Undo restored them");
    undo(&mut window, &mut view);
    assert!(holders(&view).is_empty(), "and the `1` went too");
}

// A plain press on an unselected card's box beside a selected cell is
// a plain press: 72206's Heading clicked beside the selected Speed
// cell picks his Heading alone and the click flips it on for him.
#[test]
fn an_unselected_box_beside_a_selected_cell_is_a_plain_press() {
    let (mut view, mut window) = gd_cards("squad_boxes_beside", &[72203]);
    click_beside_heading(&mut window, &mut view, "P72203");
    let nodes = draw(&mut window, &mut view);
    let node = cell_in_row(&nodes, "P72206", "Speed", Role::Label);
    ctrl_click(&mut window, node, &mut view);
    assert_eq!(view.squad_cell.slot, 5, "premise: 72206's Speed is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        1,
        "premise: his Heading is apart"
    );

    click_heading(&mut window, &mut view, "P72206");
    assert_eq!(holders(&view), [72203, 72206], "72206's Heading flipped on");
    assert!(view.group.is_empty(), "the cells apart ended");
    assert!(view.squad_cell.apart.is_empty());
}

// A plain press on the one selected card's box is a plain press: that
// card flips and a drag from it widens the block.
#[test]
fn a_press_on_the_one_selected_cards_box_is_a_plain_press() {
    let (mut view, mut window) = gd_cards("squad_boxes_one", &[]);
    click_beside_heading(&mut window, &mut view, "P72203");
    assert_eq!(
        view.squad_cell.slot, 2,
        "premise: 72203's Heading cell is active"
    );
    assert!(
        view.squad_cell.apart.is_empty() && view.group.is_empty(),
        "premise: it alone is selected"
    );

    let from = heading_box(&mut window, &mut view, "P72203");
    let onto = heading_box(&mut window, &mut view, "P72205");
    drag(&mut window, from, onto, &mut view);
    assert_eq!(
        holders(&view),
        [72203],
        "72203 holds Heading and no one else"
    );
    assert_eq!(
        view.squad_cell.slot, 4,
        "the drag's active cell is on 72205's row"
    );
    assert_eq!(
        view.squad_cell.anchor.slot, 2,
        "the anchor stayed on 72203's"
    );
}

// A box clicked in a dragged block flips every card of it, as one undo
// step.
// SE-GUI-99
#[test]
fn a_box_clicked_in_a_dragged_block_flips_every_card_of_it() {
    let (mut view, mut window) = gd_cards("squad_boxes_dragged", &[]);
    // A drag beside the boxes selects the block and flips nothing.
    let from = heading_box(&mut window, &mut view, "P72203") - egui::vec2(8.0, 0.0);
    let onto = heading_box(&mut window, &mut view, "P72205") - egui::vec2(8.0, 0.0);
    drag(&mut window, from, onto, &mut view);
    assert!(
        holders(&view).is_empty(),
        "premise: the drag flipped nothing"
    );
    assert_eq!(
        view.squad_cell.slot, 4,
        "premise: 72205's Heading cell is active"
    );
    assert_eq!(
        view.squad_cell.anchor.slot, 2,
        "premise: the anchor is 72203's"
    );

    click_heading(&mut window, &mut view, "P72204");
    assert_eq!(holders(&view), [72203, 72204, 72205]);
    assert_eq!(
        (view.squad_cell.slot, view.squad_cell.anchor.slot),
        (4, 2),
        "the block stayed selected"
    );
    assert!(view.squad_cell.apart.is_empty(), "no cells apart");
    undo(&mut window, &mut view);
    assert!(holders(&view).is_empty(), "one undo step");
}

#[test]
fn space_over_a_card_and_a_stat_changes_the_card_alone() {
    let (mut view, mut window) = gd_cards("squad_boxes_mixed", &[]);
    let before = speed(&view, 72205);
    pick(&mut window, &mut view, "P72205", "Speed");
    let at = heading_box(&mut window, &mut view, "P72205");
    shift_click(&mut window, &mut view, at);
    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(holders(&view), [72205]);
    assert_eq!(speed(&view, 72205), before);
}

// SE-GUI-96
#[test]
fn space_on_a_held_card_changes_nothing() {
    let (mut view, mut window) = gd_cards("squad_boxes_held", &[72203]);
    view.squad_cards = CardsShown::Owned;
    pick(&mut window, &mut view, "P72203", "Cards held");
    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(holders(&view), [72203]);
    assert!(!view.session.as_ref().unwrap().can_undo());
}

#[test]
fn a_sorted_tables_radio_picks_its_rows_player() {
    let (mut view, mut window) = gd_cards("squad_boxes_sorted", &[]);
    let session = view.session.as_mut().unwrap();
    let mut fastest = session.file().player(72220).unwrap().clone();
    fastest.stats.speed = 99;
    session.edit_players(vec![fastest]);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "Speed"), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(squad_rows(&nodes)[0].1, "P72220", "premise: sorted first");
    click_captain(&mut window, &mut view, "P72220");
    assert_eq!(captain(&view), 72220);
}

#[test]
fn a_box_flips_once_on_a_plain_press_and_never_with_ctrl() {
    let (mut view, mut window) = gd_cards("squad_boxes_press", &[]);
    let nodes = draw(&mut window, &mut view);
    let heading = cell_in_row(&nodes, "P72203", "Heading", Role::CheckBox);
    ctrl_click(&mut window, heading, &mut view);
    assert!(holders(&view).is_empty(), "Ctrl+click selects");
    view.group.clear();

    // Dragged from his box over two more.
    let from = heading_box(&mut window, &mut view, "P72203");
    let onto = heading_box(&mut window, &mut view, "P72205");
    drag(&mut window, from, onto, &mut view);
    assert_eq!(holders(&view), [72203]);

    // A touchpad's tap presses and releases in one frame.
    let at = heading_box(&mut window, &mut view, "P72206");
    let tap = [pointer_at(at, true), pointer_at(at, false)].concat();
    window.frame(tap, |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(holders(&view), [72203, 72206]);
}

// After a click on the empty space a Ctrl+click or a Shift+click selects its
// cell alone, as a plain one does, yet flips no box.
// SE-GUI-109
#[test]
fn a_box_clicked_with_ctrl_or_shift_after_a_clear_only_selects() {
    let (mut view, mut window) = gd_cards("squad_boxes_cleared", &[]);
    for ctrl in [true, false] {
        click_beside_heading(&mut window, &mut view, "P72203");
        let empty = empty_below(&mut window, &mut view);
        press_release(&mut window, empty, |ui| show(ui, &mut view, &|| Vec::new()));
        assert!(view.squad_cell.none, "premise: the selection is cleared");

        let nodes = draw(&mut window, &mut view);
        let heading = centre(cell_in_row(&nodes, "P72206", "Heading", Role::CheckBox));
        if ctrl {
            ctrl_click_at(&mut window, heading, &mut view);
        } else {
            shift_click(&mut window, &mut view, heading);
        }
        assert!(holders(&view).is_empty(), "ctrl {ctrl}: no box flipped");
        assert_eq!(
            view.selected,
            Some(Selection::Player(722, 5)),
            "ctrl {ctrl}: 72206's cell was selected"
        );
        assert!(view.group.is_empty(), "ctrl {ctrl}: and no other player");
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let (washed, edged) = selection_paint(&shapes, &window.ctx.global_style().visuals);
        assert_eq!(washed.len(), 1, "ctrl {ctrl}: one cell is selected");
        assert_eq!(edged.len(), 1, "ctrl {ctrl}: and it is active");
        assert!(
            washed[0].contains(heading) && edged[0].contains(heading),
            "ctrl {ctrl}: his Heading box's"
        );
    }
}

#[test]
fn a_box_pressed_while_text_is_typed_writes_the_text_and_flips() {
    let (mut view, mut window) = gd_cards("squad_boxes_typed", &[]);
    pick(&mut window, &mut view, "P72205", "Speed");
    type_text(&mut window, &mut view, "66");
    click_heading(&mut window, &mut view, "P72206");
    assert_eq!(speed(&view, 72205), 66);
    assert_eq!(holders(&view), [72206]);
}

#[test]
fn a_team_with_no_players_takes_no_keys() {
    let (mut view, mut window) = gd_cards("squad_boxes_empty", &[]);
    let session = view.session.as_mut().unwrap();
    let mut team = session.file().team(722).unwrap().clone();
    for place in &mut team.roster {
        place.player_id = 0;
    }
    session.edit_entries(Vec::new(), vec![team]);
    press(&mut window, &mut view, egui::Key::Space);
    type_text(&mut window, &mut view, "6");
    assert!(view.squad_typing.is_none());
}

// A box clicked in a sorted and scrolled table is its own row's.
#[test]
fn a_box_in_a_sorted_and_scrolled_table_is_its_rows() {
    let (mut view, _) = gd_cards("squad_boxes_scrolled", &[]);
    let mut window = Headless::sized(1600.0, 400.0);
    let nodes = draw(&mut window, &mut view);
    let number = heading_node(&nodes, info_strip::NUMBER_LABEL);
    click(&mut window, number, &mut view);
    let place = |nodes: &[accesskit::Node]| {
        centre(cell_in_row(
            nodes,
            "P72220",
            info_strip::HEIGHT_LABEL,
            Role::Label,
        ))
    };
    let before = place(&draw(&mut window, &mut view));
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-300.0, -20.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    let over = egui::Event::PointerMoved(egui::pos2(800.0, 300.0));
    window.frame(vec![over, wheel], |ui| show(ui, &mut view, &|| Vec::new()));
    for _ in 0..20 {
        drain_frame(&mut window, &mut view);
    }
    let name = label_bounds(&draw(&mut window, &mut view), "P72220");
    assert!(
        (f64::from(before.y) - 20.0 - (name.y0 + name.y1) / 2.0).abs() < 0.5,
        "premise: scrolled"
    );
    click_heading(&mut window, &mut view, "P72220");
    assert_eq!(holders(&view), [72220]);
}

#[test]
fn the_boxes_are_12_points_across_in_the_enabled_colours() {
    let (mut view, mut window) = gd_cards("squad_boxes_look", &[72203]);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    for (name, fill) in [
        ("P72203", visuals.selection.bg_fill),
        ("P72206", visuals.widgets.inactive.bg_fill),
    ] {
        let at = centre(cell_in_row(&nodes, name, "Heading", Role::CheckBox));
        // Painted last over the cell's middle, inside the row.
        let painted = shapes
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.rect.contains(at) && shape.rect.height() < 20.0 =>
                {
                    Some(shape)
                }
                _ => None,
            });
        let painted = painted.expect("the box's fill");
        assert_eq!(painted.rect.size(), egui::Vec2::splat(12.0), "{name}");
        assert_eq!(painted.fill, fill, "{name}");
        let off = painted.rect.center() - at;
        assert!(off.length() < 0.6, "{name}'s box is {off} off its cell");
    }
    // The captain's radio, as wide as a box with its 1-point edge, under the middle of its heading.
    let heading = heading_bounds(&nodes, "Captain");
    let row = centre(cell_in_row(&nodes, "P72201", "Captain", Role::RadioButton));
    let circles: Vec<_> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Circle(shape) if shape.fill == visuals.selection.bg_fill => Some(shape),
            _ => None,
        })
        .collect();
    assert_eq!(circles.len(), 1, "one captain: {circles:?}");
    assert_eq!(circles[0].radius * 2.0 + 1.0, 12.0);
    let off = circles[0].center - egui::pos2(((heading.x0 + heading.x1) / 2.0) as f32, row.y);
    assert!(off.length() < 0.8, "the radio is {off} off its cell");
}

// A press on the empty space below the rows clears the selection:
// Space then flips nothing and Tab brings the active cell back where
// it was, moving nothing.
// SE-GUI-109
#[test]
fn a_press_below_the_rows_keeps_space_and_tab_quiet() {
    let (mut view, mut window) = gd_cards("squad_clear_space_tab", &[72203]);
    click_beside_heading(&mut window, &mut view, "P72203");
    let at = empty_below(&mut window, &mut view);
    press_release(&mut window, at, |ui| show(ui, &mut view, &|| Vec::new()));

    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(
        holders(&view),
        [72203],
        "Space flipped nothing while cleared"
    );
    press(&mut window, &mut view, egui::Key::Tab);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(edged.len(), 1, "Tab edged the active cell alone");
    let at = centre(cell_in_row(&nodes, "P72203", "Heading", Role::CheckBox));
    assert!(
        edged[0].contains(at),
        "72203's Heading cell is the one edged, not the next column's"
    );
}

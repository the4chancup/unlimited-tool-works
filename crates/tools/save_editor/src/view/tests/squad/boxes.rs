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
fn gd_cards(test: &str, holders: &[u32]) -> (SaveView, Headless) {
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
fn holders(view: &SaveView) -> Vec<u32> {
    let file = view.session.as_ref().unwrap().file();
    let mut ids = gd_ids(file);
    ids.retain(|&id| player(view, id).skills.skills[heading_card()]);
    ids
}

/// The player /gd/'s captain slot names.
fn captain(view: &SaveView) -> u32 {
    let team = view.session.as_ref().unwrap().file().team(722).unwrap();
    team.roster[usize::from(team.tactics.set_pieces.captain)].player_id
}

/// The middle of `name`'s Heading box.
fn heading_box(window: &mut Headless, view: &mut SaveView, name: &str) -> egui::Pos2 {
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

// Space on a Captain cell, with a block of two rows selected: the active row's player alone.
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
    click_heading(&mut window, &mut view, "P72210");
    assert_eq!(holders(&view), [72203, 72206, 72210]);
    undo(&mut window, &mut view);
    assert_eq!(holders(&view), [72203], "one undo step");

    // Outside the group: his card alone, and the group ends.
    click_heading(&mut window, &mut view, "P72215");
    assert_eq!(holders(&view), [72203, 72215]);
    assert!(view.group.is_empty());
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
// step. SE-GUI-99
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

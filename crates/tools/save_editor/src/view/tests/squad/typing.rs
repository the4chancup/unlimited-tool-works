use super::block::{gd_block, press_key, shift_click_squad_label};
use super::*;

/// `text` typed, a character a frame.
pub(super) fn type_text(window: &mut Headless, view: &mut SaveView, text: &str) {
    for typed in text.chars() {
        window.frame(vec![egui::Event::Text(typed.to_string())], |ui| {
            show(ui, view, &|| Vec::new())
        });
    }
}

/// A key pressed on its own.
pub(super) fn press(window: &mut Headless, view: &mut SaveView, which: egui::Key) {
    press_key(window, view, which, egui::Modifiers::NONE);
}

/// `name`'s cell under `heading` clicked.
pub(super) fn pick(window: &mut Headless, view: &mut SaveView, name: &str, heading: &str) {
    let nodes = draw(window, view);
    click_squad_label(window, view, &nodes, name, heading, false);
}

/// The block from `from`'s cell to `to`'s, each a name and a heading.
pub(super) fn pick_block(
    window: &mut Headless,
    view: &mut SaveView,
    from: (&str, &str),
    to: (&str, &str),
) {
    pick(window, view, from.0, from.1);
    let nodes = draw(window, view);
    shift_click_squad_label(window, view, &nodes, to.0, to.1);
}

/// Each `(name, heading, ctrl)` picked in turn, the nodes drawn before
/// each: the sparse-selection setups the tests share.
pub(super) fn pick_cells(window: &mut Headless, view: &mut SaveView, picks: &[(&str, &str, bool)]) {
    for &(name, heading, ctrl) in picks {
        let nodes = draw(window, view);
        click_squad_label(window, view, &nodes, name, heading, ctrl);
    }
}

/// `id`'s player entry.
pub(super) fn player(view: &SaveView, id: u32) -> &PlayerEntry {
    let file = view.session.as_ref().unwrap().file();
    file.player(id).expect("the save holds the player")
}

/// `id`'s Speed.
pub(super) fn speed(view: &SaveView, id: u32) -> u8 {
    player(view, id).stats.speed
}

/// `id`'s shirt number on /gd/.
fn shirt(view: &SaveView, id: u32) -> u16 {
    let team = view.session.as_ref().unwrap().file().team(722).unwrap();
    let place = team.roster.iter().find(|slot| slot.player_id == id);
    place.expect("the player is on /gd/").number
}

/// Ctrl+Z, outside any text field.
pub(super) fn undo(window: &mut Headless, view: &mut SaveView) {
    press_key(window, view, egui::Key::Z, egui::Modifiers::CTRL);
}

// SE-GUI-98
#[test]
fn typed_text_lands_in_every_selected_cell_that_takes_it() {
    let (mut view, mut window) = squad_selection_window("squad_typing_98", 1600.0, DEFAULT_PANE.y);
    let prowess_name = stat_name(PesVersion::Pes21, "attacking_prowess");
    let prowess = |view: &SaveView, id: u32| player(view, id).stats.attacking_prowess;
    let ids = [72202, 72201, 72203];
    // Every cell of the three in the block: their ratings, all alike, and Offensive Awareness.
    let assert_block = |view: &SaveView, rating: u8, number: u8, when: &str| {
        for id in ids {
            assert_eq!(
                player(view, id).positions.playable,
                [rating; 13],
                "{id}'s ratings {when}"
            );
            assert_eq!(prowess(view, id), number, "{id}'s number {when}");
        }
    };
    let block = |window: &mut Headless, view: &mut SaveView| {
        pick_block(window, view, ("P72202", "GK"), ("P72203", &prowess_name));
    };
    for id in ids {
        let session = view.session.as_mut().unwrap();
        let mut entry = session.file().player(id).unwrap().clone();
        entry.positions.playable = [0; 13];
        session.edit_players(vec![entry]);
    }
    assert_block(&view, 0, 77, "at first");

    block(&mut window, &mut view);
    type_text(&mut window, &mut view, "88");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_block(&view, 0, 88, "after 88");
    let changes = view.session.as_ref().unwrap().unsaved_changes().unwrap();
    assert_eq!(changes.players.len(), ids.len(), "no one else's");
    for id in ids {
        assert!(
            changes.players.iter().any(|(changed, _)| *changed == id),
            "{id} is among the unsaved changes"
        );
    }
    undo(&mut window, &mut view);
    assert_block(&view, 0, 77, "after one Undo");

    block(&mut window, &mut view);
    type_text(&mut window, &mut view, "A");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_block(&view, 2, 77, "after A");

    block(&mut window, &mut view);
    type_text(&mut window, &mut view, "99");
    press(&mut window, &mut view, egui::Key::Escape);
    assert_block(&view, 2, 77, "after 99 and Escape");
    type_text(&mut window, &mut view, "120");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_block(&view, 2, 77, "after 120");

    let heading = stat_name(PesVersion::Pes21, "speed");
    pick(&mut window, &mut view, "P72205", &heading);
    let below = speed(&view, 72206);
    type_text(&mut window, &mut view, "66");
    press(&mut window, &mut view, egui::Key::ArrowDown);
    assert_eq!(speed(&view, 72205), 66);
    assert_eq!(speed(&view, 72206), below);
    assert_eq!(view.squad_cell.slot, 5, "72206's row is the active one");
}

// The players selected together take the text and the rows between them do not.
// SE-GUI-108
#[test]
fn typed_text_lands_in_the_groups_rows_alone() {
    let (mut view, mut window) = squad_selection_window("squad_typing_108", 1600.0, DEFAULT_PANE.y);
    let heading = stat_name(PesVersion::Pes21, "speed");
    pick_apart_names(&mut window, &mut view, heading.as_str());
    assert_eq!(view.squad_cell.slot, 9, "premise: 72210's cell is active");
    assert_eq!(view.squad_cell.apart.len(), 2, "premise: three cells apart");
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 5), (722, 2)],
        "premise: the three rows selected together"
    );
    let file = view.session.as_ref().unwrap().file();
    let before: Vec<(u32, u8)> = gd_ids(file)
        .into_iter()
        .map(|id| (id, speed(&view, id)))
        .collect();
    type_text(&mut window, &mut view, "88");
    press(&mut window, &mut view, egui::Key::Enter);
    for &(id, was) in &before {
        assert_ne!(was, 88, "premise: {id}'s Speed is not 88 yet");
        let now = if [72203, 72206, 72210].contains(&id) {
            88
        } else {
            was
        };
        assert_eq!(speed(&view, id), now, "{id}'s Speed");
    }
    assert_eq!(view.squad_cell.apart.len(), 2, "Enter kept the cells apart");
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 5), (722, 2)],
        "the three stayed selected"
    );
    undo(&mut window, &mut view);
    for (id, was) in before {
        assert_eq!(speed(&view, id), was, "{id}'s Speed after one Undo");
    }
    assert_eq!(view.squad_cell.slot, 9, "the cells apart survived the Undo");
    assert_eq!(view.squad_cell.apart.len(), 2);
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    let column = view.squad_cell.column;
    press(&mut window, &mut view, egui::Key::ArrowUp);
    assert_eq!(view.squad_cell.slot, 8, "Up stepped to 72209's row");
    assert_eq!(view.squad_cell.column, column, "Up kept the column");
    assert!(
        view.squad_cell.apart.is_empty() && view.group.is_empty(),
        "72209's cell alone is selected"
    );
}

// A column takes what its control on the Stats screen can set, and nothing beside it.
#[test]
fn a_column_takes_what_its_control_takes() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_bounds", 1600.0, DEFAULT_PANE.y);
    let schema = schema_for(PesVersion::Pes21);
    let listed = crate::nations::nations(PesVersion::Pes21);
    let (nation, _) = *listed.last().unwrap();
    let no_nation = nation + 1;
    let max = |field| info_strip::max(schema, field).to_string();
    let past = |field| (info_strip::max(schema, field) + 1).to_string();
    let top_shirt = info_strip::roster_number_max(schema);
    let heading = stat_name(PesVersion::Pes21, "speed");
    let small_headings =
        crate::view::abilities::SMALL_STATS.map(|small| small.label_on(PesVersion::Pes21));
    let (_, gk) = crate::view::abilities::playable_index("GK");

    type Read = Box<dyn Fn(&SaveView) -> u64>;
    let of =
        |read: fn(&PlayerEntry) -> u64| -> Read { Box::new(move |view| read(player(view, 72205))) };
    // The heading, what the cell takes with the value then stored, what it refuses, and the
    // stored value.
    type Case<'a> = (&'a str, Vec<(String, u64)>, Vec<String>, Read);
    let mut cases: Vec<Case> = vec![
        (
            info_strip::NUMBER_LABEL,
            vec![("0".into(), 0), (top_shirt.to_string(), top_shirt.into())],
            vec![(u32::from(top_shirt) + 1).to_string(), "A".into()],
            Box::new(|view| shirt(view, 72205).into()),
        ),
        (
            info_strip::AGE_LABEL,
            vec![(
                max(PlayerField::Age),
                info_strip::max(schema, PlayerField::Age),
            )],
            vec![past(PlayerField::Age)],
            of(|player| player.basic.age.into()),
        ),
        (
            info_strip::HEIGHT_LABEL,
            vec![(
                max(PlayerField::Height),
                info_strip::max(schema, PlayerField::Height),
            )],
            vec![past(PlayerField::Height)],
            of(|player| player.basic.height.into()),
        ),
        (
            info_strip::WEIGHT_LABEL,
            vec![(
                max(PlayerField::Weight),
                info_strip::max(schema, PlayerField::Weight),
            )],
            vec![past(PlayerField::Weight)],
            of(|player| player.basic.weight.into()),
        ),
        (
            info_strip::NATION_LABEL,
            vec![(nation.to_string(), nation.into())],
            vec![no_nation.to_string()],
            of(|player| player.basic.nationality.into()),
        ),
        (
            &heading,
            vec![("40".into(), 40), ("99".into(), 99)],
            vec!["39".into(), "100".into()],
            of(|player| player.stats.speed.into()),
        ),
        (
            "GK",
            vec![("a".into(), 2), ("B".into(), 1), ("C".into(), 0)],
            vec!["D".into(), "2".into()],
            Box::new(move |view| player(view, 72205).positions.playable[gk].into()),
        ),
        (
            crate::view::abilities::STRONGER_FOOT_LABEL,
            vec![("L".into(), 1), ("r".into(), 0)],
            vec!["X".into(), "1".into()],
            of(|player| player.positions.stronger_foot.into()),
        ),
        (
            crate::view::abilities::STRONGER_HAND_LABEL,
            vec![("L".into(), 1), ("r".into(), 0)],
            vec!["X".into(), "1".into()],
            of(|player| player.positions.stronger_hand.unwrap().into()),
        ),
    ];
    // The four numbers the save stores one lower than the game shows.
    for (small, small_heading) in crate::view::abilities::SMALL_STATS
        .iter()
        .zip(&small_headings)
    {
        let get = small.get;
        cases.push((
            small_heading,
            vec![
                (small.max.to_string(), u64::from(small.max) - 1),
                (small.min.to_string(), u64::from(small.min) - 1),
            ],
            vec![(small.min - 1).to_string(), (small.max + 1).to_string()],
            Box::new(move |view| get(&player(view, 72205).stats).unwrap().into()),
        ));
    }
    for (heading, taken, refused, read) in cases {
        let (_, first) = taken[0];
        assert_ne!(read(&view), first, "premise: {heading} is not {first}");
        let mut type_in = |text: &str| {
            pick(&mut window, &mut view, "P72205", heading);
            type_text(&mut window, &mut view, text);
            press(&mut window, &mut view, egui::Key::Enter);
            read(&view)
        };
        let mut stored = 0;
        for (text, value) in taken {
            stored = value;
            assert_eq!(type_in(&text), value, "{heading} takes {text}");
        }
        for text in refused {
            assert_eq!(type_in(&text), stored, "{heading} refuses {text}");
        }
    }
}

// A version's own bounds and nations: its shirt numbers' greatest, and a nation that another
// version has and it lacks. Age, Height and Weight take 0 on every one.
#[test]
fn a_column_takes_what_its_version_holds() {
    // The greatest shirt number, a nation listed and one not.
    for (version, top_shirt, listed, missing) in [
        (PesVersion::Pes15, 255_u32, 100_u16, 4_u16),
        (PesVersion::Pes21, 65535, 4, 100),
    ] {
        assert_eq!(
            u32::from(info_strip::roster_number_max(schema_for(version))),
            top_shirt,
            "premise: {version:?}'s shirt numbers"
        );
        let nations = crate::nations::nations(version);
        let has = |nation| nations.iter().any(|&(id, _)| id == nation);
        assert!(
            has(listed) && !has(missing),
            "premise: {version:?} lists {listed} and not {missing}"
        );
        let path = fixture(version, "squad_typing_version");
        let mut file = EditFile::load(&path).unwrap();
        let team = cup_teams(&file).next().expect("a cup team").clone();
        let slot = team.roster.iter().position(|slot| slot.player_id != 0);
        let slot = slot.expect("a player on the team");
        let id = team.roster[slot].player_id;
        file.player_mut(id).unwrap().name = "Typed".to_owned();
        file.save(&path).unwrap();
        let mut view = SaveView::new();
        view.open(&path);
        view.selected = Some(Selection::Player(team.id, slot as u8));
        let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
        press_squad(&mut window, &mut view);
        let shirt = |view: &SaveView, _: u32| {
            let file = view.session.as_ref().unwrap().file();
            u32::from(file.team(team.id).unwrap().roster[slot].number)
        };
        type Read<'a> = &'a dyn Fn(&SaveView, u32) -> u32;
        let cases: [(&str, u32, u32, Read); 5] = [
            (info_strip::NUMBER_LABEL, top_shirt, top_shirt + 1, &shirt),
            (info_strip::AGE_LABEL, 0, 100_000, &|view, id| {
                player(view, id).basic.age.into()
            }),
            (info_strip::HEIGHT_LABEL, 0, 100_000, &|view, id| {
                player(view, id).basic.height.into()
            }),
            (info_strip::WEIGHT_LABEL, 0, 100_000, &|view, id| {
                player(view, id).basic.weight.into()
            }),
            (
                info_strip::NATION_LABEL,
                listed.into(),
                missing.into(),
                &|view, id| player(view, id).basic.nationality.into(),
            ),
        ];
        for (heading, taken, refused, read) in cases {
            assert_ne!(read(&view, id), taken, "premise: {heading} is not {taken}");
            for typed in [taken, refused] {
                pick(&mut window, &mut view, "Typed", heading);
                type_text(&mut window, &mut view, &typed.to_string());
                press(&mut window, &mut view, egui::Key::Enter);
                assert_eq!(
                    read(&view, id),
                    taken,
                    "{version:?}: {typed} typed over {heading}"
                );
            }
        }
    }
}

// The shirt number is the team's and the age the player's: one Undo takes both back.
#[test]
fn a_block_over_the_teams_and_the_players_values_is_one_undo_step() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_shirt_age", 1600.0, DEFAULT_PANE.y);
    pick_block(
        &mut window,
        &mut view,
        ("P72203", info_strip::NUMBER_LABEL),
        ("P72205", info_strip::AGE_LABEL),
    );
    let values = |view: &SaveView| {
        [72203, 72204, 72205].map(|id| (shirt(view, id), player(view, id).basic.age))
    };
    let before = values(&view);
    type_text(&mut window, &mut view, "45");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(values(&view), [(45, 45); 3]);
    undo(&mut window, &mut view);
    assert_eq!(values(&view), before);
}

// Ctrl+S writes the text being typed into the file it saves.
#[test]
fn a_save_holds_the_text_being_typed() {
    let path = gd_named("squad_typing_save");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    pick(&mut window, &mut view, "P72206", info_strip::AGE_LABEL);
    type_text(&mut window, &mut view, "44");
    press_key(&mut window, &mut view, egui::Key::S, egui::Modifiers::CTRL);
    let saved = EditFile::load(&path).unwrap();
    assert_eq!(saved.player(72206).unwrap().basic.age, 44);
}

// Closing the window asks about the text being typed, as about any unsaved change.
#[test]
fn closing_the_window_counts_the_text_being_typed() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_close", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72206", info_strip::AGE_LABEL);
    type_text(&mut window, &mut view, "44");
    assert!(!view.is_dirty(), "premise: nothing written yet");
    let mut tool = crate::Tool::new();
    tool.view = view;
    assert!(
        studio_core::StudioTool::holds_close(&tool),
        "the text would hold a close"
    );
    assert!(
        !tool.view.is_dirty() && tool.view.is_typing(),
        "asking that writes nothing"
    );
    assert!(studio_core::StudioTool::hold_close(&mut tool));
    assert_eq!(player(&tool.view, 72206).basic.age, 44);
}

// Each other segment pressed while a value is being typed writes it, as a
// press anywhere else in the window does.
#[test]
fn leaving_squad_writes_the_text_being_typed() {
    for label in ["Stats", "Appearance", "Gameplan"] {
        let (mut view, mut window) = squad_selection_window(
            &format!("squad_typing_leave_{label}"),
            1600.0,
            DEFAULT_PANE.y,
        );
        pick(&mut window, &mut view, "P72206", info_strip::AGE_LABEL);
        type_text(&mut window, &mut view, "44");
        assert!(!view.is_dirty(), "premise: nothing written yet");
        press_segment(&mut window, &mut view, label);
        draw(&mut window, &mut view);
        assert_eq!(player(&view, 72206).basic.age, 44, "{label} pressed");
    }
}

// A page key writes the text being typed, then moves the selection.
#[test]
fn a_page_key_writes_the_text_being_typed() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_page", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72205", info_strip::AGE_LABEL);
    let selected = view.selected;
    type_text(&mut window, &mut view, "44");
    press(&mut window, &mut view, egui::Key::PageDown);
    assert_eq!(player(&view, 72205).basic.age, 44);
    assert_ne!(view.selected, selected, "PageDown moved the selection");
}

// A press on another player's cell writes the text where it was typed, and selects the player
// pressed even though the write sorts the rows anew.
#[test]
fn a_press_writes_the_text_and_selects_the_player_pressed() {
    let (mut view, mut window) = gd_block("squad_typing_click");
    let heading = stat_name(PesVersion::Pes21, "finishing");
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, &heading), &mut view);
    pick(&mut window, &mut view, "P72206", &heading);
    type_text(&mut window, &mut view, "60 ");
    let nodes = draw(&mut window, &mut view);
    let pressed = centre(cell_in_row(&nodes, "P72203", &heading, Role::Label));
    window.frame(pointer_at(pressed, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(player(&view, 72206).stats.finishing, 60);
    assert_eq!(player(&view, 72203).stats.finishing, 50);
    assert_eq!(view.selected, Some(Selection::Player(722, 2)));
    window.frame(pointer_at(pressed, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });

    // So does a press outside the table.
    type_text(&mut window, &mut view, "61");
    let outside = egui::pos2(2.0, 2.0);
    window.frame(pointer_at(outside, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(player(&view, 72203).stats.finishing, 61);
}

// Ctrl+Z belongs to the field while text is typed.
#[test]
fn ctrl_z_while_typing_leaves_the_save_alone() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_undo", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72205", info_strip::AGE_LABEL);
    type_text(&mut window, &mut view, "55");
    press(&mut window, &mut view, egui::Key::Enter);
    type_text(&mut window, &mut view, "44");
    undo(&mut window, &mut view);
    assert_eq!(player(&view, 72205).basic.age, 55);
}

// Typing over a cell scrolled out of view brings it back, and the whole text is written.
#[test]
fn typing_scrolls_the_active_cell_into_view() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_scrolled", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72205", info_strip::AGE_LABEL);
    let wheel = vec![
        egui::Event::PointerMoved(egui::pos2(800.0, 300.0)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-400.0, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    window.frame(wheel, |ui| show(ui, &mut view, &|| Vec::new()));
    let mut nodes = Vec::new();
    for _ in 0..20 {
        nodes = draw(&mut window, &mut view);
    }
    assert!(
        !has_heading(&nodes, info_strip::AGE_LABEL),
        "premise: Age is scrolled out of view"
    );
    type_text(&mut window, &mut view, "44");
    let nodes = draw(&mut window, &mut view);
    assert!(
        has_heading(&nodes, info_strip::AGE_LABEL),
        "Age is back in view"
    );
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72205).basic.age, 44);
}

// The wheel takes the cell typed in out of view, where it stays until a key changes the text: a
// digit, Delete, a cut, a paste or Backspace brings it back, a key that only moves the caret does
// not.
// SE-GUI-122
#[test]
fn the_next_letter_typed_brings_the_cell_back_into_view() {
    let (mut view, mut window) = squad_selection_window("squad_typing_away", 1600.0, 500.0);
    let heading = stat_name(PesVersion::Pes21, "speed");
    pick(&mut window, &mut view, "P72203", &heading);
    assert_ne!(speed(&view, 72203), 87, "premise: not the value written");
    type_text(&mut window, &mut view, "8");
    let plain = |which| key(which, egui::Modifiers::NONE, true);
    let (home, delete) = (plain(egui::Key::Home), plain(egui::Key::Delete));
    let select_all = key(egui::Key::Home, egui::Modifiers::SHIFT, true);
    for (what, events, text) in [
        ("a digit", vec![egui::Event::Text("5".to_owned())], "85"),
        ("Delete", vec![home, delete], "5"),
        ("a cut", vec![select_all, egui::Event::Cut], ""),
        ("a paste", vec![egui::Event::Paste("877".to_owned())], "877"),
        ("Backspace", vec![plain(egui::Key::Backspace)], "87"),
    ] {
        wheel_down(&mut window, &mut view, 2000.0);
        press(&mut window, &mut view, egui::Key::End);
        for _ in 0..3 {
            draw(&mut window, &mut view);
        }
        let nodes = draw(&mut window, &mut view);
        assert!(view.squad_typing.is_some(), "premise: still typed in");
        assert!(
            !cell_shows(&nodes, "P72203", &heading),
            "the cell stays out of view before {what}"
        );
        window.frame(events, |ui| show(ui, &mut view, &|| Vec::new()));
        draw(&mut window, &mut view);
        let nodes = draw(&mut window, &mut view);
        assert!(
            cell_shows(&nodes, "P72203", &heading),
            "{what} brings the cell back"
        );
        let field = nodes
            .iter()
            .any(|node| node.role() == Role::TextInput && node.value() == Some(text));
        assert!(field, "{text} in the field after {what}");
    }
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(speed(&view, 72203), 87, "the whole text is written");
}

// The active cell may be one that takes no typed text: the block's others still take it.
#[test]
fn typing_with_pos_active_writes_the_blocks_other_cells() {
    let (mut view, mut window) = squad_selection_window("squad_typing_pos", 1600.0, DEFAULT_PANE.y);
    pick_block(
        &mut window,
        &mut view,
        ("P72205", info_strip::AGE_LABEL),
        ("P72205", "Pos"),
    );
    assert_eq!(view.squad_cell.column, 0, "premise: Pos is the active cell");
    let registered = player(&view, 72205).positions.registered;
    type_text(&mut window, &mut view, "44");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72205).basic.age, 44);
    assert_eq!(player(&view, 72205).positions.registered, registered);
}

// An emptied text writes nothing, and the next one typed in the cell reads in order.
#[test]
fn an_emptied_text_writes_nothing() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_emptied", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72205", info_strip::AGE_LABEL);
    let age = player(&view, 72205).basic.age;
    type_text(&mut window, &mut view, "4");
    press(&mut window, &mut view, egui::Key::Backspace);
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72205).basic.age, age);
    pick(&mut window, &mut view, "P72205", info_strip::AGE_LABEL);
    type_text(&mut window, &mut view, "45");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(player(&view, 72205).basic.age, 45);
}

// Tab writes the text and moves to the next cell, where typing goes on.
#[test]
fn the_text_typed_stands_in_its_row_4_points_into_its_cell() {
    let (mut view, mut window) =
        squad_selection_window("squad_typing_place", 1600.0, DEFAULT_PANE.y);
    let prowess = stat_name(PesVersion::Pes21, "attacking_prowess");
    pick(&mut window, &mut view, "P72202", &prowess);
    let nodes = draw(&mut window, &mut view);
    let cell = cell_in_row(&nodes, "P72202", &prowess, Role::Label);
    let (middle, cell) = (centre(cell), cell.bounds().expect("bounds"));
    type_text(&mut window, &mut view, "61");
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let typed = shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(shape) if shape.galley.job.text == "61" => {
            Some(shape.galley.rect.translate(shape.pos.to_vec2()))
        }
        _ => None,
    });
    let typed = typed.expect("the text typed");
    let off = typed.center().y - middle.y;
    assert!(off.abs() <= 0.5, "{off} off the row's middle");
    let inset = typed.left() - cell.x0 as f32;
    assert!((inset - 4.0).abs() <= 0.5, "{inset} into the cell");
}

#[test]
fn tab_writes_the_text_and_moves_right() {
    let (mut view, mut window) = squad_selection_window("squad_typing_tab", 1600.0, DEFAULT_PANE.y);
    pick(&mut window, &mut view, "P72205", info_strip::NUMBER_LABEL);
    type_text(&mut window, &mut view, "45");
    press(&mut window, &mut view, egui::Key::Tab);
    type_text(&mut window, &mut view, "44");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(shirt(&view, 72205), 45);
    assert_eq!(player(&view, 72205).basic.age, 44);
}

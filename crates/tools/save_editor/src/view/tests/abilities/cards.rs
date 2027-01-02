use super::*;

/// The checkbox labels under the `top` panel title down to `bottom`'s
/// (the whole column when `bottom` is `None`), in draw order: the first
/// column top to bottom, then the second.
fn checkboxes_in(nodes: &[accesskit::Node], top: &str, bottom: Option<&str>) -> Vec<String> {
    let top_y = label_bounds(nodes, top).y0;
    let bottom_y = bottom.map_or(f64::MAX, |label| label_bounds(nodes, label).y0);
    let mut cells: Vec<(f64, f64, String)> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::CheckBox
                && node
                    .bounds()
                    .is_some_and(|b| b.y0 > top_y + 1.0 && b.y0 < bottom_y - 1.0)
        })
        .filter_map(|node| {
            node.bounds()
                .and_then(|b| node.label().map(|label| (b.x0, b.y0, label.to_owned())))
        })
        .collect();
    cells.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .expect("ordered bounds")
            .then(a.1.partial_cmp(&b.1).expect("ordered bounds"))
    });
    cells.into_iter().map(|(_, _, label)| label).collect()
}

/// `name`'s index in `labels::SKILLS`, the table the cards index into.
fn skill_index_of(name: &str) -> u8 {
    use pes_savefile::interchange::team_toml::labels::SKILLS;
    u8::try_from(
        SKILLS
            .iter()
            .position(|&label| label == name)
            .unwrap_or_else(|| panic!("{name} is no skill")),
    )
    .expect("a byte index")
}

/// `name`'s checkbox label as the cards' `card_name` draws it.
fn card_label(name: &str) -> String {
    pes_savefile::interchange::team_toml::labels::card_name(name)
}

/// `ids`' card labels in `SKILLS` order (the panels' draw order).
fn card_labels(ids: &[&str]) -> Vec<String> {
    let mut ids: Vec<u8> = ids.iter().map(|name| skill_index_of(name)).collect();
    ids.sort_unstable();
    ids.into_iter()
        .map(|index| {
            card_label(pes_savefile::interchange::team_toml::labels::SKILLS[usize::from(index)])
        })
        .collect()
}

/// `ruleset`'s `tricks` group's card labels in `SKILLS` order.
fn tricks_labels(ruleset: &aatf::Ruleset) -> Vec<String> {
    let mut ids: Vec<u8> = ruleset.card_groups["tricks"]
        .iter()
        .filter_map(|card| match card {
            aatf::Card::Skill(index) => Some(*index),
            aatf::Card::ComStyle(_) => None,
        })
        .collect();
    ids.sort_unstable();
    ids.into_iter()
        .map(|index| {
            card_label(pes_savefile::interchange::team_toml::labels::SKILLS[usize::from(index)])
        })
        .collect()
}

// The Skills panel lists the version's skills but the ruleset's tricks:
// those stand in their own panel between Skills and COM playing styles,
// in the game's order (Autumn 26's eleven), and the rest stay under
// Skills.
#[test]
fn the_tricks_panel_holds_the_rulesets_tricks() {
    let path = fixture(PesVersion::Pes21, "tricks_panel_autumn26");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let expected = tricks_labels(aatf::Rules::official().ruleset());
    assert_eq!(expected.len(), 11, "premise: Autumn 26's eleven tricks");
    assert_eq!(
        checkboxes_in(&nodes, "Tricks", Some("COM playing styles")),
        expected,
        "the Tricks panel's cards in the game's order"
    );
    let skills = checkboxes_in(&nodes, "Skills", Some("Tricks"));
    assert_eq!(
        skills.len(),
        41 - expected.len(),
        "the other skills stay under Skills"
    );
    for label in &expected {
        assert!(!skills.contains(label), "{label} is not under Skills");
    }
    assert!(
        skills.iter().any(|label| label == "Heading"),
        "a non-free card the group does not name stays under Skills"
    );
}

// VGL 26's `tricks` group lists `double_touch` second and `malicia` last:
// the panel draws the twelve in the game's order anyway.
#[test]
fn the_tricks_panel_draws_the_cards_in_the_games_order() {
    let path = fixture(PesVersion::Pes21, "tricks_panel_vgl26");
    let ruleset = aatf::builtin("vgl26").expect("VGL26 is built in");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vgl26".to_owned();
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let expected = tricks_labels(ruleset.ruleset());
    assert_eq!(expected.len(), 12, "premise: VGL 26's twelve tricks");
    assert_eq!(
        checkboxes_in(&nodes, "Tricks", Some("COM playing styles")),
        expected,
        "the Tricks panel's cards in the game's order, not the file's"
    );
}

// A ruleset with no `tricks` group shows the skills free for the player
// instead (VTL 11's thirteen for everyone, the pass trio of a non-medal and
// the captain's Captaincy); a free COM style stays under COM playing styles.
// SE-GUI-128
#[test]
fn a_ruleset_without_tricks_shows_its_free_cards() {
    let path = fixture(PesVersion::Pes21, "free_cards_vtl11");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vtl11".to_owned();
    let id = (view.session.as_ref().unwrap())
        .slot_player(701, 0)
        .expect("a player");
    make_captain(&mut view, 701, 0);
    crate::view::edit_player(view.session.as_mut().unwrap(), id, 1, |player| {
        player.basic.height = 180;
    });
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let nodes = badge_landed(&mut window, &mut view);

    let expected = card_labels(&[
        "no_look_pass",
        "double_touch",
        "rabona",
        "acrobatic_finishing",
        "first_time_shot",
        "dipping_shots",
        "rising_shots",
        "heading",
        "malicia",
        "flip_flap",
        "marseille_turn",
        "scotch_move",
        "crossover_turn",
        "one_touch_pass",
        "weighted_pass",
        "pinpoint_crossing",
        "captaincy",
    ]);
    assert_eq!(expected.len(), 17, "premise: VTL 11's free skills");
    assert_eq!(
        checkboxes_in(&nodes, "Free cards", Some("COM playing styles")),
        expected,
        "the Free cards panel's skills in the game's order"
    );
    assert!(
        checkboxes_in(&nodes, "COM playing styles", None)
            .iter()
            .any(|label| label == "Long Ranger"),
        "a free COM style stays under COM playing styles"
    );
}

/// The roster `slot` of `team_id` made its captain.
fn make_captain(view: &mut SaveView, team_id: u32, slot: u8) {
    let session = view.session.as_mut().expect("an open save");
    crate::view::edit_team(session, team_id, 1, |team| {
        team.tactics.set_pieces.captain = slot;
    });
}

/// The heights and Swerves VTL 12 Friendlies reads a gold, a silver, the two
/// non-medals and a player of no tier by.
const GOLD: (u8, u8) = (197, 99);
const SILVER: (u8, u8) = (192, 88);
const NON_MEDAL: (u8, u8) = (185, 87);
const REGULAR: (u8, u8) = (180, 87);
const NO_TIER: (u8, u8) = (170, 77);

/// `team_id`'s roster `slot` given the height and Swerve, and no card but
/// One Touch Pass.
fn give_build(view: &mut SaveView, team_id: u32, slot: u8, (height, swerve): (u8, u8)) {
    let session = view.session.as_mut().expect("an open save");
    let id = session.slot_player(team_id, slot).expect("a player");
    crate::view::edit_player(session, id, 1, |player| {
        player.basic.height = height;
        player.stats.swerve = swerve;
        player.skills = pes_savefile::model::PlayerSkills::default();
        player.skills.skills[usize::from(skill_index_of("one_touch_pass"))] = true;
    });
}

/// Which of the cards VTL 12 Friendlies makes free for some players only
/// stand under Free cards; the others must stand under Skills.
fn conditional_cards_under_free(nodes: &[accesskit::Node]) -> Vec<&'static str> {
    let skills = checkboxes_in(nodes, "Skills", Some("Free cards"));
    let free = checkboxes_in(nodes, "Free cards", Some("COM playing styles"));
    assert_eq!(skills.len() + free.len(), 41, "every skill, once");
    assert!(
        free.contains(&"Scissors Feint".to_owned()),
        "a card free for everyone is always under Free cards"
    );
    ["One Touch Pass", "Pinpoint Crossing", "Captaincy"]
        .into_iter()
        .filter(|card| {
            let under_free = free.iter().any(|label| label == card);
            assert_ne!(
                under_free,
                skills.iter().any(|label| label == card),
                "{card} stands in one of the two panels"
            );
            under_free
        })
        .collect()
}

// Under VTL 12 Friendlies One Touch Pass and Pinpoint Crossing are free for
// non-medals alone, and Captaincy for the captain: each moves between Skills
// and Free cards as the player's build or the captain changes, and the
// Cards used badge counts the One Touch Pass he holds exactly while it
// stands under Skills.
// SE-GUI-128
#[test]
fn a_card_stands_under_free_cards_only_while_it_is_free() {
    let path = fixture(PesVersion::Pes21, "free_cards_move");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vtl12f".to_owned();
    view.selected = Some(Selection::Player(701, 0));
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let passes = ["One Touch Pass", "Pinpoint Crossing"];
    let every = ["One Touch Pass", "Pinpoint Crossing", "Captaincy"];
    for (build, captain, badge, free) in [
        (NON_MEDAL, false, "Buffed: 0 of 8", &passes[..]),
        (SILVER, false, "Silver: 1 of 8", &[]),
        (SILVER, true, "Silver: 1 of 8", &["Captaincy"]),
        (GOLD, true, "Gold: 1 of 8", &["Captaincy"]),
        (GOLD, false, "Gold: 1 of 8", &[]),
        (REGULAR, true, "Regular: 0 of 8", &every),
        (NO_TIER, true, "No tier matches", &[]),
    ] {
        give_build(&mut view, 701, 0, build);
        make_captain(&mut view, 701, if captain { 0 } else { 1 });
        let nodes = badge_landed(&mut window, &mut view);
        assert_eq!(cards_used_badges(&nodes), [badge], "{build:?}");
        assert_eq!(
            conditional_cards_under_free(&nodes),
            free,
            "{badge}, captain: {captain}"
        );
    }
}

// A group of players, of two teams here, has under Free cards only what is
// free for every one of them, and no badge.
// SE-GUI-128
#[test]
fn a_groups_free_cards_are_free_for_all_of_it() {
    let path = fixture(PesVersion::Pes21, "free_cards_group");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vtl12f".to_owned();
    view.selected = Some(Selection::Player(701, 0));
    view.group = vec![(701, 0), (701, 1), (702, 2)];
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let passes = ["One Touch Pass", "Pinpoint Crossing"];
    for (builds, free) in [
        ([NON_MEDAL, REGULAR, NON_MEDAL], &passes[..]),
        ([SILVER, REGULAR, NON_MEDAL], &[]),
        ([NON_MEDAL, SILVER, NON_MEDAL], &[]),
        ([NON_MEDAL, REGULAR, GOLD], &[]),
    ] {
        for (&(team, slot), build) in view.group.clone().iter().zip(builds) {
            give_build(&mut view, team, slot, build);
            make_captain(&mut view, team, slot + 1);
        }
        let nodes = badge_landed(&mut window, &mut view);
        assert!(cards_used_badges(&nodes).is_empty(), "no badge");
        assert_eq!(conditional_cards_under_free(&nodes), free, "{builds:?}");
    }
}

// Until a player's own answer lands the cards stand where the last player's
// stood, so they do not jump at every pick; under a ruleset with no answer
// yet, only the cards free for everyone stand apart.
#[test]
fn the_cards_wait_where_they_stood_for_the_next_answer() {
    let path = fixture(PesVersion::Pes21, "free_cards_wait");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(701, 0));
    give_build(&mut view, 701, 0, NON_MEDAL);
    give_build(&mut view, 701, 1, SILVER);
    make_captain(&mut view, 701, 2);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    badge_landed(&mut window, &mut view);
    let passes = ["One Touch Pass", "Pinpoint Crossing"];

    // The official ruleset's answer is held, and VTL 12's run is not started
    // while the one in flight has not replied.
    let sender = hold_badge_run(&mut view);
    view.aatf_ruleset = "vtl12f".to_owned();
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(view.cards.pending.is_some(), "premise: no answer yet");
    assert!(conditional_cards_under_free(&nodes).is_empty());
    drop(sender);
    let nodes = badge_landed(&mut window, &mut view);
    assert_eq!(conditional_cards_under_free(&nodes), passes);

    view.selected = Some(Selection::Player(701, 1));
    let sender = hold_badge_run(&mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(view.cards.pending.is_some(), "premise: his run is held");
    assert_eq!(conditional_cards_under_free(&nodes), passes);
    drop(sender);
    let nodes = badge_landed(&mut window, &mut view);
    assert!(conditional_cards_under_free(&nodes).is_empty());
}

// A ruleset with no `tricks` group and no `free_cards` effects shows no
// aside panel at all: every skill stays under Skills (DBC7).
#[test]
fn a_ruleset_without_aside_cards_shows_no_aside_panel() {
    let path = fixture(PesVersion::Pes21, "no_aside_dbc7");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "dbc7".to_owned();
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for title in ["Tricks", "Free cards"] {
        assert!(!label_value(&nodes, title), "no {title} title under DBC7");
    }
    assert_eq!(
        checkboxes_in(&nodes, "Skills", Some("COM playing styles")).len(),
        41,
        "every skill under Skills"
    );
}

// A trick's tick in the Tricks panel is the same one undoable edit as a
// skill's: the card's own `PlayerField::Skill` index.
#[test]
fn a_trick_tick_is_the_same_one_undoable_edit() {
    let path = fixture(PesVersion::Pes21, "trick_tick");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    let held = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .skills
            .skills[usize::from(skill_index_of("double_touch"))]
    };
    let before = held(&view);

    // "Double Touch" is a trick: its checkbox sits under the Tricks
    // title, below the fold, so the tick goes through its AccessKit
    // action.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes: Vec<accesskit::Node> = pairs.iter().map(|(_, node)| node.clone()).collect();
    let tricks_y = label_bounds(&nodes, "Tricks").y0;
    let (card, cell) = pairs
        .iter()
        .find(|(_, node)| node.role() == Role::CheckBox && node.label() == Some("Double Touch"))
        .expect("the Double Touch checkbox");
    assert!(
        cell.bounds().expect("bounds").y0 > tricks_y,
        "premise: the trick's checkbox is under the Tricks title"
    );
    let card = *card;
    action_click(&mut window, &mut view, card);
    assert_ne!(held(&view), before, "the tick wrote the trick's own index");

    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(held(&view), before, "one undo restores it");
    assert!(!view.session.as_ref().unwrap().can_undo(), "one entry only");
}

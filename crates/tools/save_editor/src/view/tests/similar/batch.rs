use super::super::player::{dialog_field, run_stat_dialog};
use super::super::quick_actions::tiered;
use super::*;

/// Every ability of `player` is `value` (the ones the version has).
fn assert_abilities(player: &PlayerEntry, value: u8) {
    for (index, ability) in player.stats.abilities().iter().enumerate() {
        if let Some(ability) = ability {
            assert_eq!(*ability, value, "ability {index}");
        }
    }
}

/// The group's three members each get their own name in `file`, so a
/// write of the first member's whole entry onto the others shows.
fn own_names(file: &mut EditFile) {
    for (id, name) in [
        (72210, "MEMBER 72210"),
        (72212, "MEMBER 72212"),
        (72217, "MEMBER 72217"),
    ] {
        file.player_mut(id).unwrap().name = name.to_owned();
    }
}

/// Each member's abilities are `before`'s plus `by` clamped to 40 to 99,
/// his name his own.
fn assert_bumped(view: &SaveView, before: &[PlayerEntry], members: &[u32], by: u8) {
    for (before, &id) in before.iter().zip(members) {
        let entry = player_entry(view, id);
        let bumped = before.stats.abilities();
        for (index, ability) in entry.stats.abilities().iter().enumerate() {
            match (ability, bumped[index]) {
                (Some(now), Some(was)) => assert_eq!(
                    *now,
                    was.saturating_add(by).clamp(40, 99),
                    "{id}'s ability {index} moved by +{by}"
                ),
                (now, was) => assert_eq!(now, &was, "{id}'s ability {index} stays absent"),
            }
        }
        assert_eq!(entry.name, before.name, "{id}'s name stays his own");
    }
}

// A Make click under a group reaches every member, each read off his own
// team — the group spans /gd/ and /3/ here — and all four writes land as
// one undo step. 72217's registered position is written apart (a field
// the official Gold's specials read), so a click writing the first
// member's entry to all would show on him.
// SE-GUI-92
#[test]
fn a_make_reaches_every_member_from_his_own_team() {
    let path = fixture(PesVersion::Pes21, "similar_batch_make_gold");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let gk = u8::try_from(
        POSITIONS
            .iter()
            .position(|&name| name == "GK")
            .expect("POSITIONS holds GK"),
    )
    .expect("a position index");
    file.player_mut(72217).unwrap().positions.registered = gk;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(701, 0),
        Some(70101),
        "premise: /3/'s first slot is 70101"
    );
    view.group.push((701, 0));
    let rules = aatf::Rules::official();
    let members = [
        (722, 9, 72210),
        (722, 11, 72212),
        (722, 16, 72217),
        (701, 0, 70101),
    ];
    let before: Vec<PlayerEntry> = members
        .iter()
        .map(|&(_, _, id)| player_entry(&view, id))
        .collect();
    let expected: Vec<PlayerEntry> = members
        .iter()
        .map(|&(team, slot, _)| tiered(&view, &rules, team, slot, "gold"))
        .collect();
    assert_ne!(
        expected[2].positions.registered, expected[0].positions.registered,
        "premise: 72217's expected entry keeps his own position, unlike the others'"
    );
    for (expected, before) in expected.iter().zip(&before) {
        assert_ne!(expected, before, "premise: Gold changes each member");
    }

    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Make Gold"),
        &mut view,
    );
    for (expected, &(_, _, id)) in expected.iter().zip(&members) {
        assert_eq!(
            &player_entry(&view, id),
            expected,
            "{id} holds Gold's values"
        );
    }

    ctrl_z(&mut window, &mut view);
    for (before, &(_, _, id)) in before.iter().zip(&members) {
        assert_eq!(&player_entry(&view, id), before, "one undo put {id} back");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the four writes were one undo entry"
    );
}

// A Make that fails on one member writes nobody: the members before the
// failing one keep their entries, the undo stack stays empty and the
// refusal dialog shows the error.
// SE-GUI-92
#[test]
fn a_failed_make_writes_no_member() {
    let (mut view, mut window) = gd_view("similar_batch_make_fails", 9);
    select_gd_group(&mut view);
    // The throw fires only on the second member (place 12, roster slot 11).
    let text = aatf::assemble_file(aatf::Rules::official().ruleset(), None, None).replacen(
        "fn tier_values(player, tier, team, system) {",
        "fn tier_values(player, tier, team, system) {\n    if tier == \"silver\" && player.slot == 11 { throw \"a staged failure\"; }",
        1,
    );
    pick_imported(&mut view, "broken_tier.4ccrules", &text);
    let members = [72210, 72212, 72217];
    let before: Vec<PlayerEntry> = members.iter().map(|&id| player_entry(&view, id)).collect();

    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Make Silver"),
        &mut view,
    );
    for (before, &id) in before.iter().zip(&members) {
        assert_eq!(&player_entry(&view, id), before, "{id} is unchanged");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "nothing on the undo stack"
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        nodes
            .iter()
            .any(|node| node.value() == Some("Cannot apply the tier")),
        "the refusal dialog's heading"
    );
    assert!(
        nodes.iter().any(|node| {
            node.value()
                .is_some_and(|value| value.contains("a staged failure"))
        }),
        "the error's text"
    );
}

// The Set stats cell and the Player menu's Set all stats write every
// member as one undo step each; the dialog's line names the group.
// SE-GUI-92
#[test]
fn set_stats_and_set_all_stats_write_every_member() {
    // Each member gets his own name, so a write of the first member's
    // whole entry onto the others shows.
    let path = fixture(PesVersion::Pes21, "similar_batch_set");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    own_names(&mut file);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let members = [72210, 72212, 72217];
    let before: Vec<PlayerEntry> = members.iter().map(|&id| player_entry(&view, id)).collect();
    assert!(
        before[0].name != before[1].name && before[1].name != before[2].name,
        "premise: each member has his own name"
    );
    view.set_stats = 75;

    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Set stats"),
        &mut view,
    );
    for (before, &id) in before.iter().zip(&members) {
        let entry = player_entry(&view, id);
        assert_abilities(&entry, 75);
        assert_eq!(entry.name, before.name, "{id}'s name stays his own");
    }
    ctrl_z(&mut window, &mut view);
    for (before, &id) in before.iter().zip(&members) {
        assert_eq!(&player_entry(&view, id), before, "one undo put {id} back");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the cell's writes were one undo entry"
    );

    run_stat_dialog(
        &mut window,
        &mut view,
        "Set all stats",
        "Set all of the 3 players' ability stats to",
        "80",
    );
    for (before, &id) in before.iter().zip(&members) {
        let entry = player_entry(&view, id);
        assert_abilities(&entry, 80);
        assert_eq!(entry.name, before.name, "{id}'s name stays his own");
    }
    // The closed dialog's modal layer holds the shortcuts until it has
    // drawn once.
    draw(&mut window, &mut view);
    ctrl_z(&mut window, &mut view);
    for (before, &id) in before.iter().zip(&members) {
        assert_eq!(
            &player_entry(&view, id),
            before,
            "one undo put {id}'s own entry back"
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the dialog's writes were one undo entry"
    );
}

// Bump all stats adds N to every member's own stats — 72217's Attacking
// Prowess is moved off the clones' value and each member gets his own
// name, so writing the first member's bumped stats to all would show.
// One undo step; Ctrl+B opens the same dialog on the group and bumps
// each of them the same.
// SE-GUI-92
#[test]
fn bump_all_stats_moves_each_member_from_his_own() {
    let path = fixture(PesVersion::Pes21, "similar_batch_bump");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let own = file.player(72210).unwrap().stats.attacking_prowess;
    file.player_mut(72217).unwrap().stats.attacking_prowess = own + 3;
    own_names(&mut file);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let members = [72210, 72212, 72217];
    let before: Vec<PlayerEntry> = members.iter().map(|&id| player_entry(&view, id)).collect();
    assert_eq!(
        before[2].stats.attacking_prowess,
        before[0].stats.attacking_prowess + 3,
        "premise: 72217's Attacking Prowess stands apart"
    );
    assert!(
        before[0].name != before[1].name && before[1].name != before[2].name,
        "premise: each member has his own name"
    );

    run_stat_dialog(
        &mut window,
        &mut view,
        "Bump all stats",
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
        "2",
    );
    assert_bumped(&view, &before, &members, 2);

    // The closed dialog's modal layer holds the shortcuts until it has
    // drawn once.
    draw(&mut window, &mut view);
    ctrl_z(&mut window, &mut view);
    for (before, &id) in before.iter().zip(&members) {
        assert_eq!(&player_entry(&view, id), before, "one undo put {id} back");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "one undo entry held the write"
    );

    // Ctrl+B opens the same dialog on the group, its recipients the
    // members: each is bumped from his own stats again, one undo step.
    window.frame(vec![key(egui::Key::B, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = dialog_field(
        &pairs,
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
    );
    click(&mut window, field, &mut view);
    type_text(&mut window, &mut view, "2");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "OK"),
        &mut view,
    );
    assert_bumped(&view, &before, &members, 2);

    draw(&mut window, &mut view);
    ctrl_z(&mut window, &mut view);
    for (before, &id) in before.iter().zip(&members) {
        assert_eq!(
            &player_entry(&view, id),
            before,
            "Ctrl+B's one undo put {id} back"
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "Ctrl+B's writes were one undo entry"
    );
}

// Under a group a Make button's hover names the members' count, the
// draft's `quickActions` wording; one player's is unchanged.
// SE-GUI-92
#[test]
fn a_make_buttons_hover_counts_the_members() {
    let (mut view, mut window) = gd_view("similar_batch_make_hover", 9);
    select_gd_group(&mut view);

    let nodes = draw(&mut window, &mut view);
    let make_gold = node_labeled(&nodes, Role::Button, "Make Gold");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(make_gold), "Give the"),
        Some("Give the 3 players the Gold tier's values from the AATF rules in use".to_owned()),
        "the hover under the group"
    );

    // The group ended, the one-player text stands.
    view.group.clear();
    let nodes = draw(&mut window, &mut view);
    let make_gold = node_labeled(&nodes, Role::Button, "Make Gold");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(make_gold), "Give this"),
        Some("Give this player the Gold tier's values from the AATF rules in use".to_owned()),
        "the hover for one player"
    );
}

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

// A Make click under a group reaches every member, each read off his own
// team — the group spans /gd/ and /3/ here — and all four writes land as
// one undo step.
// SE-GUI-92
#[test]
fn a_make_reaches_every_member_from_his_own_team() {
    let (mut view, mut window) = gd_view("similar_batch_make_gold", 9);
    select_gd_group(&mut view);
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
// SE-GUI-24, SE-GUI-92
#[test]
fn set_stats_and_set_all_stats_write_every_member() {
    let (mut view, mut window) = gd_view("similar_batch_set", 9);
    select_gd_group(&mut view);
    let members = [72210, 72212, 72217];
    let before: Vec<PlayerEntry> = members.iter().map(|&id| player_entry(&view, id)).collect();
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
    for &id in &members {
        assert_abilities(&player_entry(&view, id), 80);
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
// Prowess is moved off the clones' value first, so writing the first
// member's bumped stats to all would show. One undo step; Ctrl+B opens
// the same dialog on the group.
// SE-GUI-24, SE-GUI-92
#[test]
fn bump_all_stats_moves_each_member_from_his_own() {
    let path = fixture(PesVersion::Pes21, "similar_batch_bump");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let own = file.player(72210).unwrap().stats.attacking_prowess;
    file.player_mut(72217).unwrap().stats.attacking_prowess = own + 3;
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

    run_stat_dialog(
        &mut window,
        &mut view,
        "Bump all stats",
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
        "2",
    );
    for (before, &id) in before.iter().zip(&members) {
        let entry = player_entry(&view, id);
        let bumped = before.stats.abilities();
        for (index, ability) in entry.stats.abilities().iter().enumerate() {
            match (ability, bumped[index]) {
                (Some(now), Some(was)) => assert_eq!(
                    *now,
                    was.saturating_add(2).clamp(40, 99),
                    "{id}'s ability {index} moved by +2"
                ),
                (now, was) => assert_eq!(now, &was, "{id}'s ability {index} stays absent"),
            }
        }
        assert_eq!(entry.name, before.name, "{id}'s name stays his own");
    }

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

    // Ctrl+B opens the same dialog on the group.
    window.frame(vec![key(egui::Key::B, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    dialog_field(
        &pairs,
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
    );
}

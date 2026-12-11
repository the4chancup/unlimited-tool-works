use super::super::player::{answer_stat_dialog, assert_abilities, run_stat_dialog};
use super::super::quick_actions::{tier_result, tiered};
use super::*;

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

/// /gd/'s place 11, between two of the group's places and outside it.
const OUTSIDER: u32 = 72211;

/// The PES 2021 fixture with `edit` applied, opened with the /gd/ group
/// selected (`select_gd_group`) and its window made.
fn edited_gd_group(test: &str, edit: impl FnOnce(&mut EditFile)) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    edit(&mut file);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    (view, Headless::sized(DEFAULT_PANE.x, 1000.0))
}

// A Make click under a group reaches every member, each read off his own
// team — the group spans /gd/ and /3/ here — and all four writes land as
// one undo step. 72217's registered position is written apart (a field
// the official Gold's specials read), so a click writing the first
// member's entry to all would show on him.
// SE-GUI-92
#[test]
fn a_make_reaches_every_member_from_his_own_team() {
    let (mut view, mut window) = edited_gd_group("similar_batch_make_gold", |file| {
        let gk = u8::try_from(
            POSITIONS
                .iter()
                .position(|&name| name == "GK")
                .expect("POSITIONS holds GK"),
        )
        .expect("a position index");
        file.player_mut(72217).unwrap().positions.registered = gk;
    });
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

// A Make that fails on one member writes nobody: every member keeps his
// entry, the undo stack stays empty and the refusal dialog shows the
// rules' error headed by the member it met, "MEMBER 70102 (/3/): ". The
// failing member is on /3/ where the first member is on /gd/ (the team
// the list shows), between a /3/ team-mate before him and one after, and
// his and his team's names carry colour codes the head strips, so a head
// naming the first member, his team's first, the last, another team or
// the raw names fails.
// SE-GUI-92
#[test]
fn a_failed_make_writes_no_member() {
    let (mut view, mut window) = edited_gd_group("similar_batch_make_fails", |file| {
        own_names(file);
        file.player_mut(70101).unwrap().name = "MEMBER 70101".to_owned();
        file.player_mut(70102).unwrap().name = "\u{11}cFFD700FFMEMBER 70102".to_owned();
        file.player_mut(70103).unwrap().name = "MEMBER 70103".to_owned();
        file.team_mut(701).unwrap().name = "\u{11}c00FF00FF/3/".to_owned();
    });
    let members = [
        (722, 9, 72210),
        (722, 11, 72212),
        (722, 16, 72217),
        (701, 0, 70101),
        (701, 1, 70102),
        (701, 2, 70103),
    ];
    for &(team, slot, id) in &members[3..] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(team, slot),
            Some(id),
            "premise: /3/'s slot {slot} holds {id}"
        );
        view.group.push((team, slot));
    }
    // The throw fires only on 70102: no other member is in slot 1.
    let text = aatf::assemble_file(aatf::Rules::official().ruleset(), None, None).replacen(
        "fn tier_values(player, tier, team, system) {",
        "fn tier_values(player, tier, team, system) {\n    if tier == \"silver\" && player.slot == 1 { throw \"a staged failure\"; }",
        1,
    );
    pick_imported(&mut view, "broken_tier.4ccrules", &text);
    let broken = view.imported.last().unwrap().rules.clone();
    let before: Vec<PlayerEntry> = members
        .iter()
        .map(|&(_, _, id)| player_entry(&view, id))
        .collect();
    {
        let file = view.session.as_ref().unwrap().file();
        let player = file.player(70102).unwrap();
        let team = file.team(701).unwrap();
        assert_ne!(
            player.name,
            display_name(&player.name),
            "premise: 70102's raw name carries a colour code"
        );
        assert_ne!(
            team.name,
            display_name(&team.name),
            "premise: /3/'s raw name carries a colour code"
        );
    }
    let official = aatf::Rules::official();
    for (&(team, slot, id), before) in members.iter().zip(&before) {
        assert_ne!(
            &tiered(&view, &official, team, slot, "silver"),
            before,
            "premise: Silver would change {id}"
        );
    }

    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Make Silver"),
        &mut view,
    );
    for (before, &(_, _, id)) in before.iter().zip(&members) {
        assert_eq!(&player_entry(&view, id), before, "{id} is unchanged");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "nothing on the undo stack"
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        label_value(&nodes, "Cannot apply the tier"),
        "the refusal dialog's heading"
    );
    let message = format!(
        "MEMBER 70102 (/3/): {:#}",
        tier_result(&view, &broken, 701, 1, "silver").unwrap_err()
    );
    assert!(label_value(&nodes, &message), "the message: {message}");
}

// The Set stats cell and the Player menu's Set all stats write every
// member as one undo step each; the dialog's line names the group.
// SE-GUI-92
#[test]
fn set_stats_and_set_all_stats_write_every_member() {
    // Each member gets his own name, so a write of the first member's
    // whole entry onto the others shows.
    let (mut view, mut window) = edited_gd_group("similar_batch_set", own_names);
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

    // A teammate outside the group, whose stats a write past the group
    // would change.
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(722, 10),
        Some(OUTSIDER),
        "premise: place 11 is {OUTSIDER}"
    );
    let outsider = player_entry(&view, OUTSIDER);
    assert_ne!(
        outsider.stats.attacking_prowess, 80,
        "premise: Set to 80 would change {OUTSIDER}"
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
    assert_eq!(
        player_entry(&view, OUTSIDER),
        outsider,
        "{OUTSIDER}, outside the group, is unchanged"
    );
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
    let (mut view, mut window) = edited_gd_group("similar_batch_bump", |file| {
        let own = file.player(72210).unwrap().stats.attacking_prowess;
        file.player_mut(72217).unwrap().stats.attacking_prowess = own + 3;
        own_names(file);
    });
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

    let outsider = player_entry(&view, OUTSIDER);
    run_stat_dialog(
        &mut window,
        &mut view,
        "Bump all stats",
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
        "2",
    );
    assert_bumped(&view, &before, &members, 2);
    assert_eq!(
        player_entry(&view, OUTSIDER),
        outsider,
        "{OUTSIDER}, outside the group, is unchanged"
    );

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
    answer_stat_dialog(
        &mut window,
        &mut view,
        "Add to all of the 3 players' ability stats, each kept within 40 to 99",
        "2",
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

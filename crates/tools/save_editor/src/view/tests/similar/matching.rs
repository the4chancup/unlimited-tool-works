use super::*;

// `matching` with no box ticked: every rostered row of the scope, the
// anchor first then the rest in list order — the team's roster order,
// or every cup team's in record order.
#[test]
fn matching_with_no_box_ticked_matches_the_whole_scope() {
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let none = similar::Boxes {
        position: false,
        cards: false,
        stats: false,
    };
    let gd: Vec<(u32, u8)> = rostered(file.team(GD).unwrap());
    assert!(gd.contains(&(GD, 9)), "premise: the anchor rostered");
    let expected = anchor_first((GD, 9), gd);
    assert_eq!(
        similar::matching(&file, (GD, 9), none, similar::Scope::Team),
        expected,
        "the whole roster, the anchor first"
    );
    let expected = anchor_first(
        (GD, 9),
        crate::session::cup::cup_teams(&file).flat_map(rostered),
    );
    assert_eq!(
        similar::matching(&file, (GD, 9), none, similar::Scope::All),
        expected,
        "every cup roster, the anchor first"
    );
}

// `matching` under a ticked box: the anchor first, and Every team adds
// the other cup teams' matching rows in record order.
#[test]
fn matching_the_anchor_first_and_every_team_adds_other_teams() {
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let stats = similar::Boxes {
        position: false,
        cards: false,
        stats: true,
    };
    let team = similar::matching(&file, (GD, 9), stats, similar::Scope::Team);
    let every = similar::matching(&file, (GD, 9), stats, similar::Scope::All);
    assert_eq!(team.first(), Some(&(GD, 9)), "the anchor first");
    assert_eq!(every.first(), Some(&(GD, 9)), "the anchor first");
    // The fixture's /gd/ are clones: the whole roster shares 10's stats,
    // him first then roster order; Every team adds the other cup teams'
    // stat-equals.
    let gd: Vec<(u32, u8)> = rostered(file.team(GD).unwrap())
        .into_iter()
        .filter(|&row| row != (GD, 9))
        .collect();
    assert_eq!(
        team,
        anchor_first((GD, 9), gd),
        "the team's stat-equals, roster order"
    );
    let p10 = file.player(72210).unwrap();
    let expected = anchor_first((GD, 9), own_matches(&file, p10, false, false, true));
    assert_eq!(
        every, expected,
        "every stat-equal row in the cup, the anchor first"
    );
    assert!(
        every.iter().any(|&(team_id, _)| team_id != GD),
        "other teams' rows added"
    );
}

// `matching` under Cards: a player matches only when his skills and his
// COM styles are both the anchor's.
#[test]
fn cards_match_on_the_skills_and_the_com_styles_both() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(
        &file,
        GD,
        &[(9, 72210), (11, 72212), (12, 72213), (18, 72219)],
    );
    // The fixture's /gd/ are clones with no cards: the anchor and 19
    // hold one skill and one COM style at the last index of each array;
    // 12 the same skill but another COM style, 13 the same COM style
    // but another skill — one of a kind each, so a count could not tell
    // the three apart, nor a comparison reading only the first entries.
    for id in [72210, 72219, 72212] {
        file.player_mut(id).unwrap().skills.skills[40] = true;
    }
    for id in [72210, 72219, 72213] {
        file.player_mut(id).unwrap().skills.com_styles[6] = true;
    }
    file.player_mut(72212).unwrap().skills.com_styles[5] = true;
    file.player_mut(72213).unwrap().skills.skills[39] = true;
    let cards = |id| {
        let skills = &file.player(id).unwrap().skills;
        (skills.skills, skills.com_styles)
    };
    let (skills, com_styles) = cards(72210);
    assert_eq!(skills.len(), 41, "premise: 41 skills, [40] the last");
    assert_eq!(com_styles.len(), 7, "premise: 7 COM styles, [6] the last");
    let count = |set: &[bool]| set.iter().filter(|&&held| held).count();
    for id in [72210, 72212, 72213, 72219] {
        let (his_skills, his_com_styles) = cards(id);
        assert_eq!(count(&his_skills), 1, "premise: {id} holds one skill");
        assert_eq!(
            count(&his_com_styles),
            1,
            "premise: {id} holds one COM style"
        );
    }
    assert_eq!(cards(72212).0, skills, "premise: 12's skills are 10's");
    assert_ne!(
        cards(72212).1,
        com_styles,
        "premise: 12's COM style differs"
    );
    assert_eq!(
        cards(72213).1,
        com_styles,
        "premise: 13's COM styles are 10's"
    );
    assert_ne!(cards(72213).0, skills, "premise: 13's skill differs");
    assert_eq!(
        cards(72219),
        (skills, com_styles),
        "premise: 19 equal on both"
    );
    let boxes = similar::Boxes {
        position: false,
        cards: true,
        stats: false,
    };
    let matched = similar::matching(&file, (GD, 9), boxes, similar::Scope::Team);
    assert!(matched.contains(&(GD, 18)), "19 matches");
    assert!(!matched.contains(&(GD, 11)), "12's COM styles differ");
    assert!(!matched.contains(&(GD, 12)), "13's skills differ");
}

// `matching` under Stats reads the whole ability line, not Speed
// alone: 12, 10's equal on position, cards and Speed but a point apart
// on the last ability stat, stays out.
#[test]
fn stats_match_on_every_ability_stat_not_speed_alone() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(&file, GD, &[(9, 72210), (11, 72212), (12, 72213)]);
    let last = file.player(72210).unwrap().stats.abilities()[24];
    assert!(
        last.is_some(),
        "premise: PES 21 stores the last ability stat"
    );
    file.player_mut(72212)
        .unwrap()
        .stats
        .set_ability(24, last.unwrap() + 1);
    let p10 = file.player(72210).unwrap();
    let p12 = file.player(72212).unwrap();
    assert_eq!(
        p12.positions.registered, p10.positions.registered,
        "premise: 12's position is 10's"
    );
    assert_eq!(
        (p12.skills.skills, p12.skills.com_styles),
        (p10.skills.skills, p10.skills.com_styles),
        "premise: 12's cards are 10's"
    );
    assert_eq!(
        p12.stats.speed, p10.stats.speed,
        "premise: 12's Speed is 10's"
    );
    let differ: Vec<usize> = (0..25)
        .filter(|&index| p12.stats.abilities()[index] != p10.stats.abilities()[index])
        .collect();
    assert_eq!(
        differ,
        [24],
        "premise: the ability stats differ at the last alone"
    );
    let stats = similar::Boxes {
        position: false,
        cards: false,
        stats: true,
    };
    let matched = similar::matching(&file, (GD, 9), stats, similar::Scope::Team);
    assert!(
        !matched.contains(&(GD, 11)),
        "12's last ability stat differs"
    );
    assert!(matched.contains(&(GD, 12)), "13, unchanged, matches");
}

// `matching` under Every team scans the cup's teams alone: a save
// holding a team outside the cup, as a save made from the stock game
// holds the game's own clubs, adds none of its rows, though every one
// is a rostered player a `file.teams()` scan would take.
#[test]
fn matching_under_every_team_skips_the_teams_outside_the_cup() {
    use crate::test_support::cup_save::{
        OUTSIDE_TEAM, assert_premises, outside_cup_file, outside_players,
    };
    let (file, unrostered) = outside_cup_file(PesVersion::Pes21);
    assert_premises(&file, unrostered);
    let rostered_ids: std::collections::HashSet<u32> = file
        .team(OUTSIDE_TEAM)
        .unwrap()
        .roster
        .iter()
        .map(|slot| slot.player_id)
        .collect();
    for id in outside_players(&file) {
        assert!(
            rostered_ids.contains(&id),
            "premise: {id} is on team {OUTSIDE_TEAM}'s roster"
        );
    }
    let none = similar::Boxes {
        position: false,
        cards: false,
        stats: false,
    };
    let matched = similar::matching(&file, (GD, 9), none, similar::Scope::All);
    assert!(
        matched.iter().all(|&(team_id, _)| team_id != OUTSIDE_TEAM),
        "no row of the outside team"
    );
}

// `matching` reads each ticked box's fields alone: a Weak Foot Usage, a
// Form or a playing style apart — none of them a box's — leaves the row
// in, and so does one player a step apart on every other field the
// boxes leave out, all of them at once (a version comparing any one of
// them leaves him out).
#[test]
fn matching_reads_only_the_ticked_boxes_fields() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(
        &file,
        GD,
        &[
            (9, 72210),
            (4, 72205),
            (11, 72212),
            (12, 72213),
            (16, 72217),
        ],
    );
    let p10 = file.player(72210).unwrap().clone();
    // Each of the four differs from 10 on fields no box reads, each value
    // one step inside its range (Weak Foot Usage 0 to 3, Form 0 to 7, a
    // style index the version lists; Height and Weight a byte each,
    // Weak Foot Accuracy 0 to 3, Injury Resistance and a playable rating
    // 0 to 2, the stronger foot and hand 0 or 1).
    let step = |value: u8, max: u8| {
        if value < max { value + 1 } else { value - 1 }
    };
    let weak_foot = step(p10.stats.weak_foot_usage, 3);
    let form = step(p10.stats.form, 7);
    let style = if playstyle::decode(PesVersion::Pes21, p10.positions.playing_style + 1).is_ok() {
        p10.positions.playing_style + 1
    } else {
        p10.positions.playing_style - 1
    };
    // A playable entry other than the registered position's.
    let at = PLAYABLE_POSITIONS
        .iter()
        .position(|&position| position != usize::from(p10.positions.registered))
        .expect("a playable entry other than the registered position's");
    file.player_mut(72212).unwrap().stats.weak_foot_usage = weak_foot;
    file.player_mut(72213).unwrap().stats.form = form;
    file.player_mut(72217).unwrap().positions.playing_style = style;
    {
        let five = file.player_mut(72205).unwrap();
        five.basic.height = step(p10.basic.height, u8::MAX);
        five.basic.weight = step(p10.basic.weight, u8::MAX);
        five.stats.weak_foot_accuracy = step(p10.stats.weak_foot_accuracy, 3);
        five.stats.injury_resistance = step(p10.stats.injury_resistance, 2);
        five.positions.playable[at] = step(p10.positions.playable[at], 2);
        five.positions.stronger_foot = step(p10.positions.stronger_foot, 1);
        if let Some(hand) = p10.positions.stronger_hand {
            five.positions.stronger_hand = Some(step(hand, 1));
        }
        // Star rating and playing attitude differ too, each a step
        // inside its range (0 to 7, 0 to 3).
        five.stats.star = p10
            .stats
            .star
            .map(|star| if star < 7 { star + 1 } else { star - 1 });
        five.stats.playing_attitude = p10.stats.playing_attitude.map(|attitude| {
            if attitude < 3 {
                attitude + 1
            } else {
                attitude - 1
            }
        });
    }
    type Get = fn(&PlayerEntry) -> u8;
    let cases: [(u32, u8, &str, Get); 3] = [
        (72212, 11, "Weak Foot Usage", |p| p.stats.weak_foot_usage),
        (72213, 12, "Form", |p| p.stats.form),
        (72217, 16, "playing style", |p| p.positions.playing_style),
    ];
    let all = similar::Boxes {
        position: true,
        cards: true,
        stats: true,
    };
    let matched = similar::matching(&file, (GD, 9), all, similar::Scope::Team);
    // Premise: `id`'s player shares 10's fields on every box.
    let boxes_hold = |id: u32, player: &PlayerEntry| {
        assert_eq!(
            player.stats.abilities(),
            p10.stats.abilities(),
            "premise: {id}'s ability stats are 10's"
        );
        assert_eq!(
            player.positions.registered, p10.positions.registered,
            "premise: {id}'s registered position is 10's"
        );
        assert_eq!(
            (player.skills.skills, player.skills.com_styles),
            (p10.skills.skills, p10.skills.com_styles),
            "premise: {id}'s cards are 10's"
        );
    };
    for (id, slot, field, get) in cases {
        let player = file.player(id).unwrap();
        assert_ne!(get(player), get(&p10), "premise: {id}'s {field} differs");
        boxes_hold(id, player);
        assert!(matched.contains(&(GD, slot)), "{id}'s {field} is no box's");
    }
    // 72205's premises: each remaining excluded field differs, and he
    // matches on the boxes all the same.
    let differs: [(&str, Get); 5] = [
        ("Height", |p| p.basic.height),
        ("Weight", |p| p.basic.weight),
        ("Weak Foot Accuracy", |p| p.stats.weak_foot_accuracy),
        ("Injury Resistance", |p| p.stats.injury_resistance),
        ("the stronger foot", |p| p.positions.stronger_foot),
    ];
    let five = file.player(72205).unwrap();
    for (field, get) in differs {
        assert_ne!(get(five), get(&p10), "premise: 72205's {field} differs");
    }
    // Star and playing attitude are `Option`s no box reads: he differs
    // on both, each stored in range on this version.
    assert!(
        [p10.stats.star, five.stats.star]
            .into_iter()
            .all(|star| star.is_some_and(|star| star <= 7))
            && [p10.stats.playing_attitude, five.stats.playing_attitude]
                .into_iter()
                .all(|attitude| attitude.is_some_and(|attitude| attitude <= 3)),
        "premise: star and playing attitude stored in range"
    );
    assert_ne!(
        five.stats.star, p10.stats.star,
        "premise: 72205's star differs"
    );
    assert_ne!(
        five.stats.playing_attitude, p10.stats.playing_attitude,
        "premise: 72205's playing attitude differs"
    );
    assert_ne!(
        five.positions.playable[at], p10.positions.playable[at],
        "premise: 72205's playable rating differs"
    );
    assert!(
        p10.positions.stronger_hand.is_some(),
        "premise: PES 21 stores the stronger hand"
    );
    assert_ne!(
        five.positions.stronger_hand, p10.positions.stronger_hand,
        "premise: 72205's stronger hand differs"
    );
    boxes_hold(72205, five);
    assert!(matched.contains(&(GD, 4)), "72205's fields are no box's");
}

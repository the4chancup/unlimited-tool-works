use super::*;

// A group's view is its players drawn as one, titled `N players`: a
// field they all share shows its value and stays editable; the fields
// outside the set a group edits — the names, their counts gone with
// them, the shirt number, the age, the captain — draw empty and
// locked.
// SE-GUI-92
#[test]
fn a_groups_view_locks_the_fields_outside_its_edit_set() {
    // /gd/'s players are clones: the scenario's sharing is
    // written into the save — 10, 12, 17 and 19 at Height 175 and
    // Speed 82 (Weight 80 and Age 20 they share already), shirt number
    // 30 on their four roster slots, and slot 9 the team's captain, so
    // a Captain radio passed `captain` unchanged would draw ticked.
    let path = fixture(PesVersion::Pes21, "similar_locks");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for id in [72210, 72212, 72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.basic.height = 175;
        player.stats.speed = 82;
    }
    file.team_mut(GD).unwrap().tactics.set_pieces.captain = 9;
    for slot in [9usize, 11, 16, 18] {
        file.team_mut(GD).unwrap().roster[slot].number = 30;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let team = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(GD)
        .expect("the /gd/ team");
    assert_eq!(
        team.tactics.set_pieces.captain, 9,
        "premise: slot 9 is the captain's"
    );
    let slots = [(9, 72210), (11, 72212), (16, 72217), (18, 72219)];
    assert_slots_hold(view.session.as_ref().unwrap().file(), GD, &slots);
    for (slot, id) in slots {
        assert_eq!(
            team.roster[usize::from(slot)].number,
            30,
            "premise: slot {slot}'s shirt number is the shared 30"
        );
        let entry = player_entry(&view, id);
        assert_eq!(
            (
                entry.basic.height,
                entry.basic.weight,
                entry.basic.age,
                entry.stats.speed
            ),
            (175, 80, 20, 82),
            "premise: {id} is 175/80, 20, Speed 82"
        );
    }
    let shared = player_entry(&view, 72210).stats.abilities();
    assert!(
        [72212, 72217, 72219]
            .into_iter()
            .all(|id| player_entry(&view, id).stats.abilities() == shared),
        "premise: the four share every ability stat"
    );

    // Player 9 alone: the enabled boxes' rects.
    let nodes = draw(&mut window, &mut view);
    let name = name_field(&nodes).bounds().expect("the enabled box");
    let number = control_right_of(&nodes, "Shirt number")
        .bounds()
        .expect("the enabled box");
    let age = control_right_of(&nodes, "Age")
        .bounds()
        .expect("the enabled box");

    view.group = vec![(GD, 9), (GD, 11), (GD, 16), (GD, 18)];
    let nodes = draw(&mut window, &mut view);
    assert_eq!(heading(&nodes), Some("4 players"));

    // Height and Speed are shared: drawn, editable.
    assert_editable(&nodes, "Height", "175");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    assert_editable(&nodes, "Speed", "82");

    // Name and Shirt name: empty, disabled, their counts gone.
    let nodes = draw(&mut window, &mut view);
    for label in ["Name", "Shirt name"] {
        assert_locked(&nodes, label);
        assert!(
            !nodes.iter().any(|node| {
                node.role() == Role::Label
                    && node
                        .value()
                        .is_some_and(|value| value.starts_with(&format!("{label} (")))
            }),
            "{label}: no (n/max) count is drawn"
        );
    }
    // Shirt number and Age sit outside the set: locked although shared,
    // the stand-in box where the enabled one stood.
    for (label, unlocked) in [("Name", name), ("Shirt number", number), ("Age", age)] {
        assert_locked(&nodes, label);
        let locked = control_right_of(&nodes, label)
            .bounds()
            .expect("the locked box's bounds");
        assert_box_kept(&unlocked, &locked, label);
    }
    // Captain's radio: disabled and unticked although the group's first
    // row is the team's captain.
    let captain = right_of_label(&nodes, "Captain", Role::RadioButton)[0];
    assert!(
        captain.is_disabled() && captain.toggled() == Some(accesskit::Toggled::False),
        "Captain's radio is disabled and unticked"
    );
}

// A field the players do not share locks empty — Height, Form and
// Speed in the first group, Weight, Injury Resistance and `Weak Foot:
// Usage` in the second — while one they share stays editable: Weight,
// Injury Resistance and the weak foot pair in the first, Height, Form
// and `Accuracy` in the second. A plain click on a row ends the group
// and shows that player's own view.
// SE-GUI-92
#[test]
fn a_group_locks_only_the_fields_the_players_do_not_share() {
    // /gd/'s players are clones: the differences are written
    // into the save — 05's Height 185, Speed 88 and his own Form; the
    // first group's Weak Foot Accuracy, shown 4 against the Usage's 2
    // (the pair shares one row, so a lock read for the wrong half
    // shows); and 19's own Weight, Injury Resistance and Weak Foot
    // Usage beside 17's, the two keeping the /gd/ clones' shared
    // Height, Form and Weak Foot Accuracy.
    let path = fixture(PesVersion::Pes21, "similar_locks_unshared");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    {
        let player = file.player_mut(72205).unwrap();
        player.basic.height = 185;
        player.stats.speed = 88;
        player.stats.form = 5;
    }
    for id in [72210, 72212, 72205] {
        file.player_mut(id).unwrap().stats.weak_foot_accuracy = 3;
    }
    {
        let player = file.player_mut(72219).unwrap();
        player.basic.weight = 90;
        player.stats.injury_resistance = 2;
        player.stats.weak_foot_usage = 2;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    assert_slots_hold(
        view.session.as_ref().unwrap().file(),
        GD,
        &[
            (9, 72210),
            (11, 72212),
            (4, 72205),
            (16, 72217),
            (18, 72219),
        ],
    );
    let (ten, five, seventeen, nineteen) = (
        player_entry(&view, 72210),
        player_entry(&view, 72205),
        player_entry(&view, 72217),
        player_entry(&view, 72219),
    );
    assert_eq!(
        (five.basic.height, five.basic.weight, five.stats.speed),
        (185, 80, 88),
        "premise: 72205 is 185/80, Speed 88"
    );
    assert_ne!(
        five.stats.form, ten.stats.form,
        "premise: 72205's Form differs"
    );
    assert_eq!(
        five.stats.injury_resistance, ten.stats.injury_resistance,
        "premise: 72205's Injury Resistance is 72210's"
    );
    assert_eq!(
        player_entry(&view, 72212).basic.height,
        ten.basic.height,
        "premise: 72212 shares 72210's Height"
    );
    for (id, entry) in [
        (72210, &ten),
        (72212, &player_entry(&view, 72212)),
        (72205, &five),
    ] {
        assert_eq!(
            entry.stats.weak_foot_accuracy, 3,
            "premise: {id}'s Weak Foot Accuracy is the written 3"
        );
    }
    assert_ne!(
        ten.stats.weak_foot_usage, ten.stats.weak_foot_accuracy,
        "premise: the shown Accuracy differs from the Usage's"
    );
    assert_eq!(
        nineteen.basic.weight, 90,
        "premise: 72219's Weight is the written 90, not 72217's"
    );
    assert_eq!(
        (
            nineteen.basic.height,
            nineteen.stats.form,
            nineteen.stats.weak_foot_accuracy
        ),
        (
            seventeen.basic.height,
            seventeen.stats.form,
            seventeen.stats.weak_foot_accuracy
        ),
        "premise: 19 and 17 share Height, Form and Weak Foot Accuracy"
    );
    for (field, his, theirs) in [
        ("Weight", nineteen.basic.weight, seventeen.basic.weight),
        (
            "Injury Resistance",
            nineteen.stats.injury_resistance,
            seventeen.stats.injury_resistance,
        ),
        (
            "Weak Foot Usage",
            nineteen.stats.weak_foot_usage,
            seventeen.stats.weak_foot_usage,
        ),
    ] {
        assert_ne!(his, theirs, "premise: 19's {field} differs from 17's");
    }

    // Player 9 alone: the enabled boxes' rects.
    let nodes = draw(&mut window, &mut view);
    let height = control_right_of(&nodes, "Height")
        .bounds()
        .expect("the enabled box");
    let form = control_right_of(&nodes, "Conditioning")
        .bounds()
        .expect("the enabled box");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    let speed = control_right_of(&nodes, "Speed")
        .bounds()
        .expect("the enabled box");

    view.group = vec![(GD, 9), (GD, 11), (GD, 4)];
    let nodes = draw(&mut window, &mut view);
    for (label, unlocked) in [("Height", height), ("Conditioning", form)] {
        assert_locked(&nodes, label);
        let locked = control_right_of(&nodes, label)
            .bounds()
            .expect("the locked box's bounds");
        assert_box_kept(&unlocked, &locked, label);
    }
    assert_editable(&nodes, "Weight", "80");
    assert_editable(&nodes, "Injury Resistance", "1");
    assert_editable(&nodes, "Weak Foot: Usage", "2");
    assert_editable(&nodes, "Accuracy", "4");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    assert_locked(&nodes, "Speed");
    let locked = control_right_of(&nodes, "Speed")
        .bounds()
        .expect("the locked box's bounds");
    assert_box_kept(&speed, &locked, "Speed");
    // The stat drawn next after Speed shares the group's value: one
    // locked whenever any ability stat differs would be locked too.
    let next = ABILITY_STATS
        .iter()
        .position(|&stat| stat == "speed")
        .expect("Speed is an ability stat")
        + 1;
    assert_editable(
        &nodes,
        &stat_name(
            view.session.as_ref().unwrap().version(),
            ABILITY_STATS[next],
        ),
        &ten.stats.abilities()[next].expect("stored").to_string(),
    );

    // A plain click on row 05: the group ends, 72205's own view drawn.
    click(&mut window, row_at(&nodes, "05 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["05"], "05 alone selected");
    assert_editable(&nodes, "Height", "185");

    // A second group, 17 and 19: the boxes 19 differs on lock; Height,
    // Conditioning and Accuracy stay editable on the /gd/ clones' shared values.
    let shown = |label: &str, entry: &PlayerEntry| {
        let small = SMALL_STATS
            .iter()
            .find(|small| small.shown_on(PesVersion::Pes21) == label)
            .expect("SMALL_STATS holds it");
        ((small.get)(&entry.stats).expect("stored") + small.shift).to_string()
    };
    view.selected = Some(Selection::Player(GD, 16));
    view.group = vec![(GD, 16), (GD, 18)];
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        heading(&nodes),
        Some("2 players"),
        "premise: the second group is on"
    );
    assert_editable(&nodes, "Height", &seventeen.basic.height.to_string());
    assert_editable(&nodes, "Conditioning", &shown("Conditioning", &seventeen));
    assert_editable(&nodes, "Accuracy", &shown("Accuracy", &seventeen));
    for label in ["Weight", "Injury Resistance", "Weak Foot: Usage"] {
        assert_locked(&nodes, label);
    }
}

// `GroupLocks::of` compares every row with the first, across teams:
// on every field under test the six rows follow A A B B A A — 17 and
// 19 against 10, 12 and team 701's two — so a compare that assigns or
// XORs where `of` accumulates, reads the first two rows alone, or
// keeps only the last adjacent pair's leaves the field unlocked. Every
// other field stays the clone teams' shared one.
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn group_locks_compare_every_row_with_the_first() {
    // /gd/'s and 701's players are clones: the B rows' values are written
    // into the save — 17 and 19 at Height 185 and Weight 90, Weak Foot
    // Usage's stored 2, 99 on the first and the last ability stat, their
    // own nation, registered position and playing style, the other foot
    // and hand, another rating on the first and the last playable slot,
    // and the first and the last skill and COM style flipped.
    let path = fixture(PesVersion::Pes21, "similar_locks_first");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let ten = file.player(72210).unwrap().clone();
    let last = ten.stats.abilities().len() - 1;
    let style = (0..=u8::MAX)
        .find(|&index| {
            index != ten.positions.playing_style
                && playstyle::decode(PesVersion::Pes21, index).is_ok()
        })
        .expect("a second listed style exists");
    let nation = crate::nations::nations(PesVersion::Pes21)
        .iter()
        .map(|(id, _)| *id)
        .find(|&id| id != ten.basic.nationality)
        .expect("a second listed nation exists");
    let hand = ten
        .positions
        .stronger_hand
        .expect("premise: 72210's hand is stored");
    for id in [72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.basic.height = 185;
        player.basic.weight = 90;
        player.stats.weak_foot_usage = 2;
        player.stats.set_ability(0, 99);
        player.stats.set_ability(last, 99);
        player.positions.registered = (ten.positions.registered + 1) % 13;
        player.positions.playing_style = style;
        player.basic.nationality = nation;
        player.positions.stronger_foot = 1 - ten.positions.stronger_foot;
        player.positions.stronger_hand = Some(1 - hand);
        player.positions.playable[0] = (ten.positions.playable[0] + 1) % 3;
        player.positions.playable[12] = (ten.positions.playable[12] + 1) % 3;
        player.skills.skills[0] = !ten.skills.skills[0];
        player.skills.skills[40] = !ten.skills.skills[40];
        player.skills.com_styles[0] = !ten.skills.com_styles[0];
        player.skills.com_styles[6] = !ten.skills.com_styles[6];
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let ids = [72210, 72212, 72217, 72219, 70101, 70102];
    let group = [(GD, 9), (GD, 11), (GD, 16), (GD, 18), (701, 0), (701, 1)];
    for (&(team, slot), id) in group.iter().zip(ids) {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(team, slot),
            Some(id),
            "premise: ({team}, {slot}) holds player {id}"
        );
    }
    let entries: Vec<PlayerEntry> = ids.into_iter().map(|id| player_entry(&view, id)).collect();
    for (field, values) in [
        (
            "Height",
            entries
                .iter()
                .map(|entry| entry.basic.height)
                .collect::<Vec<u8>>(),
        ),
        (
            "Weight",
            entries.iter().map(|entry| entry.basic.weight).collect(),
        ),
        (
            "Weak Foot Usage",
            entries
                .iter()
                .map(|entry| entry.stats.weak_foot_usage)
                .collect(),
        ),
        (
            "the first ability stat",
            entries
                .iter()
                .map(|entry| entry.stats.abilities()[0].expect("stored"))
                .collect(),
        ),
        (
            "the last ability stat",
            entries
                .iter()
                .map(|entry| entry.stats.abilities()[last].expect("stored"))
                .collect(),
        ),
        (
            "the registered position",
            entries
                .iter()
                .map(|entry| entry.positions.registered)
                .collect(),
        ),
        (
            "the playing style",
            entries
                .iter()
                .map(|entry| entry.positions.playing_style)
                .collect(),
        ),
        (
            "the stronger foot",
            entries
                .iter()
                .map(|entry| entry.positions.stronger_foot)
                .collect(),
        ),
        (
            "the stronger hand",
            entries
                .iter()
                .map(|entry| entry.positions.stronger_hand.expect("stored"))
                .collect(),
        ),
        (
            "the first playable rating",
            entries
                .iter()
                .map(|entry| entry.positions.playable[0])
                .collect(),
        ),
        (
            "the last playable rating",
            entries
                .iter()
                .map(|entry| entry.positions.playable[12])
                .collect(),
        ),
        (
            "the first skill",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.skills[0]))
                .collect(),
        ),
        (
            "the last skill",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.skills[40]))
                .collect(),
        ),
        (
            "the first COM style",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.com_styles[0]))
                .collect(),
        ),
        (
            "the last COM style",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.com_styles[6]))
                .collect(),
        ),
    ] {
        let (a, b) = (values[0], values[2]);
        assert_ne!(a, b, "premise: {field}'s two values differ");
        assert_eq!(
            values.as_slice(),
            [a, a, b, b, a, a],
            "premise: {field} follows A A B B A A"
        );
    }
    // The nation's IDs are u16, wider than the table's u8 fields': its
    // own row, the same premise.
    let nations: Vec<u16> = entries
        .iter()
        .map(|entry| entry.basic.nationality)
        .collect();
    let (a, b) = (nations[0], nations[2]);
    assert_ne!(a, b, "premise: the nation's two values differ");
    assert_eq!(
        nations.as_slice(),
        [a, a, b, b, a, a],
        "premise: the nation follows A A B B A A"
    );

    let locks = GroupLocks::of(view.session.as_ref().unwrap(), &ids);
    assert!(locks.height, "rows 3 and 4 hold another height");
    assert!(locks.weight, "rows 3 and 4 hold another weight");
    let wfu = SMALL_STATS
        .iter()
        .position(|small| small.label == "Weak Foot Usage")
        .expect("SMALL_STATS holds Weak Foot Usage");
    let mut small = [false; SMALL_STATS.len()];
    small[wfu] = true;
    assert_eq!(locks.small_stats, small, "only Weak Foot Usage locked");
    let mut abilities = [false; ABILITY_STATS.len()];
    abilities[0] = true;
    abilities[last] = true;
    assert_eq!(
        locks.abilities, abilities,
        "the first and the last ability stat locked"
    );
    assert!(locks.nation, "rows 3 and 4 hold another nation");
    assert!(
        locks.registered,
        "rows 3 and 4 hold another registered position"
    );
    assert!(
        locks.playing_style,
        "rows 3 and 4 hold another playing style"
    );
    assert!(locks.stronger_foot, "rows 3 and 4 hold another foot");
    assert!(locks.stronger_hand, "rows 3 and 4 hold another hand");
    let mut playable = [false; 13];
    playable[0] = true;
    playable[12] = true;
    assert_eq!(
        locks.playable, playable,
        "the first and the last playable rating locked"
    );
    let mut skills = [false; 41];
    skills[0] = true;
    skills[40] = true;
    assert_eq!(
        locks.cards.skills, skills,
        "the first and the last skill locked"
    );
    let mut com_styles = [false; 7];
    com_styles[0] = true;
    com_styles[6] = true;
    assert_eq!(
        locks.cards.com_styles, com_styles,
        "the first and the last COM style locked"
    );
}

// Each new field locks on its own comparison, not another's: one case
// per field — a clone of 72210 on another filled /gd/ slot differing on
// it alone under the group — asserts only that field's flag set, every
// other flag clear, the older ones included. (The fields the group's
// whole view already locks under one flag or another, the number
// boxes' and abilities', need no per-flag case: the clones share
// everything not written.)
#[test]
fn each_new_flag_locks_on_its_own_fields_difference() {
    type Write = fn(&mut PlayerEntry, &PlayerEntry);
    let cases: [(&str, Write); 8] = [
        ("nation", |player, first| {
            player.basic.nationality = crate::nations::nations(PesVersion::Pes21)
                .iter()
                .map(|(id, _)| *id)
                .find(|&id| id != first.basic.nationality)
                .expect("a second listed nation");
        }),
        ("registered", |player, first| {
            player.positions.registered = (first.positions.registered + 1) % 13;
        }),
        ("playing style", |player, first| {
            player.positions.playing_style = (0..=u8::MAX)
                .find(|&index| {
                    index != first.positions.playing_style
                        && playstyle::decode(PesVersion::Pes21, index).is_ok()
                })
                .expect("a second listed style");
        }),
        ("the stronger foot", |player, first| {
            player.positions.stronger_foot = 1 - first.positions.stronger_foot;
        }),
        ("the stronger hand", |player, first| {
            player.positions.stronger_hand =
                Some(1 - first.positions.stronger_hand.expect("stored"));
        }),
        ("a playable rating", |player, first| {
            player.positions.playable[0] = (first.positions.playable[0] + 1) % 3;
        }),
        ("a skill", |player, first| {
            player.skills.skills[0] = !first.skills.skills[0];
        }),
        ("a COM style", |player, first| {
            player.skills.com_styles[0] = !first.skills.com_styles[0];
        }),
    ];
    let path = fixture(PesVersion::Pes21, "similar_flag_cases");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let first = file.player(72210).unwrap().clone();
    // The filled slots besides 72210's own, one per case: each takes
    // his entry whole (its own id kept) but for the case's one field.
    let slots: Vec<(u8, u32)> = file
        .team(GD)
        .unwrap()
        .roster
        .iter()
        .enumerate()
        .filter(|(slot, roster)| *slot != 9 && roster.player_id != 0)
        .take(cases.len())
        .map(|(slot, roster)| (u8::try_from(slot).unwrap(), roster.player_id))
        .collect();
    assert_eq!(
        slots.len(),
        cases.len(),
        "premise: /gd/ fills a slot per case"
    );
    for ((_, id), (_, write)) in slots.iter().zip(&cases) {
        let mut cloned = first.clone();
        cloned.id = *id;
        *file.player_mut(*id).unwrap() = cloned;
        write(file.player_mut(*id).unwrap(), &first);
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    for ((slot, id), (field, _)) in slots.iter().zip(&cases) {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(GD, *slot),
            Some(*id),
            "premise: slot {slot} holds {id}, 72210's clone"
        );
        let locks = GroupLocks::of(view.session.as_ref().unwrap(), &[72210, *id]);
        assert!(
            !locks.height && !locks.weight,
            "{field}: the number boxes clear"
        );
        assert_eq!(
            locks.small_stats,
            [false; SMALL_STATS.len()],
            "{field}: no small stat locked"
        );
        assert_eq!(
            locks.abilities,
            [false; ABILITY_STATS.len()],
            "{field}: no ability stat locked"
        );
        assert_eq!(
            (
                locks.nation,
                locks.registered,
                locks.playing_style,
                locks.stronger_foot,
                locks.stronger_hand
            ),
            (
                *field == "nation",
                *field == "registered",
                *field == "playing style",
                *field == "the stronger foot",
                *field == "the stronger hand"
            ),
            "{field}: only its flag set"
        );
        let mut playable = [false; 13];
        playable[0] = *field == "a playable rating";
        assert_eq!(locks.playable, playable, "{field}'s playable flags");
        let mut skills = [false; 41];
        skills[0] = *field == "a skill";
        assert_eq!(locks.cards.skills, skills, "{field}'s skill flags");
        let mut com_styles = [false; 7];
        com_styles[0] = *field == "a COM style";
        assert_eq!(
            locks.cards.com_styles, com_styles,
            "{field}'s COM style flags"
        );
    }
}

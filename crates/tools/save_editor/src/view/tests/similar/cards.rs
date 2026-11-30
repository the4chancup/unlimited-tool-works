use super::*;

// A card only some of a group's players hold shows the checkbox's mixed
// mark — egui's indeterminate, `Toggled::Mixed` to the view's probes —
// and stays live in every card panel (Skills, the Tricks aside panel,
// COM playing styles): drawn checked under the mark, a click unticks it
// for the first player alone, one undoable edit as any card's.
#[test]
fn a_groups_unshared_card_shows_the_mixed_mark() {
    // The fixture's players are clones holding no cards: the holds are
    // written into the save — Heading and Trickster held by 10 and 17
    // but not 12, Double Touch by 17 alone, Interception and Mazing Run
    // by all three, Long Ranger by none.
    let path = fixture(PesVersion::Pes21, "similar_cards_mixed");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for id in [72210, 72212, 72217] {
        let skills = &file.player(id).unwrap().skills;
        assert!(
            skills.skills.iter().all(|held| !held) && skills.com_styles.iter().all(|held| !held),
            "premise: {id} holds no cards"
        );
    }
    for (id, heading, double_touch, trickster) in [
        (72210, true, false, true),
        (72212, false, false, false),
        (72217, true, true, true),
    ] {
        let player = file.player_mut(id).unwrap();
        player.skills.skills[6] = heading; // Heading
        player.skills.skills[28] = double_touch; // Double Touch
        player.skills.skills[38] = true; // Interception, all three
        player.skills.com_styles[0] = trickster; // Trickster
        player.skills.com_styles[1] = true; // Mazing Run, all three
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    for (slot, id) in [(9, 72210), (11, 72212), (16, 72217)] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(GD, slot),
            Some(id),
            "premise: slot {slot} holds player {id}"
        );
    }
    view.group = vec![(GD, 9), (GD, 11), (GD, 16)];

    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes: Vec<accesskit::Node> = pairs.iter().map(|(_, node)| node.clone()).collect();
    assert_eq!(
        heading(&nodes),
        Some("3 players"),
        "premise: the group is on"
    );
    // Autumn 26 puts Double Touch in the Tricks panel, Heading under
    // Skills: the premise the two panels' marks are proven apart.
    let tricks_y = label_bounds(&nodes, "Tricks").y0;
    for (label, above) in [("Heading", true), ("Double Touch", false)] {
        let y0 = node_labeled(&nodes, Role::CheckBox, label)
            .bounds()
            .expect("bounds")
            .y0;
        assert_eq!(y0 < tricks_y, above, "premise: {label} vs the Tricks title");
    }
    for (label, toggled) in [
        ("Heading", accesskit::Toggled::Mixed),
        ("Double Touch", accesskit::Toggled::Mixed),
        ("Interception", accesskit::Toggled::True),
        ("Trickster", accesskit::Toggled::Mixed),
        ("Mazing Run", accesskit::Toggled::True),
        ("Long Ranger", accesskit::Toggled::False),
    ] {
        assert_eq!(
            node_labeled(&nodes, Role::CheckBox, label).toggled(),
            Some(toggled),
            "{label} under the group"
        );
    }

    // A click on a mixed card unticks it — the first player's own flag,
    // the edits still writing to him alone.
    let skill = |view: &SaveView, at: usize| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(72210)
            .unwrap()
            .skills
            .skills[at]
    };
    assert!(skill(&view, 6), "premise: 72210 holds Heading");
    let heading_box = pairs
        .iter()
        .find(|(_, node)| node.role() == Role::CheckBox && node.label() == Some("Heading"))
        .map(|(id, _)| *id)
        .expect("the Heading checkbox");
    action_click(&mut window, &mut view, heading_box);
    assert!(!skill(&view, 6), "the click unticked 72210's Heading");
    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(skill(&view, 6), "one undo gives it back");
    assert!(!view.session.as_ref().unwrap().can_undo(), "one entry only");

    // Double Touch — mixed over a flag the first player does not hold:
    // the click writes the same flag and pushes no undo entry.
    assert!(!skill(&view, 28), "premise: 72210 lacks Double Touch");
    let double_touch_box = pairs
        .iter()
        .find(|(_, node)| node.role() == Role::CheckBox && node.label() == Some("Double Touch"))
        .map(|(id, _)| *id)
        .expect("the Double Touch checkbox");
    action_click(&mut window, &mut view, double_touch_box);
    assert!(!skill(&view, 28), "72210 still lacks it");
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the click that changed nothing pushed no undo entry"
    );

    // The group off: 72210's own view, his own flags, no mixed mark.
    view.group.clear();
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        heading(&nodes).map(str::to_owned),
        Some(own_heading(&view, 9)),
        "72210's own view"
    );
    for (label, toggled) in [
        ("Heading", accesskit::Toggled::True),
        ("Double Touch", accesskit::Toggled::False),
        ("Trickster", accesskit::Toggled::True),
    ] {
        assert_eq!(
            node_labeled(&nodes, Role::CheckBox, label).toggled(),
            Some(toggled),
            "{label} with the group off"
        );
    }
    assert!(
        !nodes
            .iter()
            .any(|node| node.toggled() == Some(accesskit::Toggled::Mixed)),
        "no mixed mark with no group on"
    );
}

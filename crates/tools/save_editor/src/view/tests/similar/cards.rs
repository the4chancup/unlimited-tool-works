use super::*;

/// The PES 2021 fixture save under `test`'s scratch folder, the /gd/
/// trio's cards set: `holds` is `(player id, skill indices, COM style
/// indices)` — /gd/'s players are clones holding no cards,
/// asserted so the holds listed are all they carry.
fn cards_fixture(test: &str, holds: &[(u32, &[usize], &[usize])]) -> PathBuf {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for &(id, skills, com_styles) in holds {
        let player = file.player(id).unwrap();
        assert!(
            player.skills.skills.iter().all(|held| !held)
                && player.skills.com_styles.iter().all(|held| !held),
            "premise: {id} holds no cards"
        );
        let player = file.player_mut(id).unwrap();
        for &index in skills {
            player.skills.skills[index] = true;
        }
        for &index in com_styles {
            player.skills.com_styles[index] = true;
        }
    }
    file.save(&path).unwrap();
    path
}

/// `id`'s flag of the card `at` indexes in `PlayerSkills::skills`, as
/// the view's open save holds it.
fn skill(view: &SaveView, id: u32, at: usize) -> bool {
    view.session
        .as_ref()
        .unwrap()
        .file()
        .player(id)
        .unwrap()
        .skills
        .skills[at]
}

/// `skill` for `PlayerSkills::com_styles`.
fn com(view: &SaveView, id: u32, at: usize) -> bool {
    view.session
        .as_ref()
        .unwrap()
        .file()
        .player(id)
        .unwrap()
        .skills
        .com_styles[at]
}

/// The AccessKit id of `pairs`' CheckBox labeled `label`.
fn checkbox_id(pairs: &[(accesskit::NodeId, accesskit::Node)], label: &str) -> accesskit::NodeId {
    only_pair(
        pairs,
        |node| node.role() == Role::CheckBox && node.label() == Some(label),
        &format!("the {label} checkbox"),
    )
    .map(|(id, _)| id)
    .unwrap_or_else(|| panic!("the {label} checkbox"))
}

// A card only some of a group's players hold shows the checkbox's mixed
// mark — egui's indeterminate, `Toggled::Mixed` to the view's probes —
// and stays live in every card panel (Skills, the Tricks aside panel,
// COM playing styles): drawn checked under the mark, a click takes it
// from every member, the next click gives it to every one, each click
// one undo step.
// SE-GUI-92
#[test]
fn a_groups_unshared_card_shows_the_mixed_mark() {
    // Scissors Feint, Heading and Trickster held by 72210 and 72217 but
    // not 72212, Double Touch by 72217 alone, Interception and Mazing
    // Run by all three, Long Ranger by none (Scissors Feint is skill 0,
    // Heading 6, Double Touch 28, Interception 38; Trickster COM style
    // 0, Mazing Run 1).
    let path = cards_fixture(
        "similar_cards_mixed",
        &[
            (72210, &[0, 6, 38], &[0, 1]),
            (72212, &[38], &[1]),
            (72217, &[0, 6, 28, 38], &[0, 1]),
        ],
    );
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);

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
    for (label, above) in [
        ("Heading", true),
        ("Double Touch", false),
        ("Scissors Feint", false),
    ] {
        let y0 = node_labeled(&nodes, Role::CheckBox, label)
            .bounds()
            .expect("bounds")
            .y0;
        assert_eq!(y0 < tricks_y, above, "premise: {label} vs the Tricks title");
    }
    for (label, toggled) in [
        ("Heading", accesskit::Toggled::Mixed),
        ("Double Touch", accesskit::Toggled::Mixed),
        ("Scissors Feint", accesskit::Toggled::Mixed),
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

    // The checkbox labeled `label`, by the id the group's first frame drew.
    let checkbox = |label: &str| checkbox_id(&pairs, label);

    // A click on a mixed card takes it from every member — Double
    // Touch's lands on a flag 72210 lacks and 72217 holds.
    action_click(&mut window, &mut view, checkbox("Double Touch"));
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 28), "{id} lost Double Touch");
    }
    // A card not clicked keeps each member's own flag: the write is
    // the clicked card's alone, not the first player's whole set.
    for (id, own) in [(72210, true), (72212, false), (72217, true)] {
        assert_eq!(skill(&view, id, 0), own, "{id}'s Scissors Feint is his own");
        assert_eq!(com(&view, id, 0), own, "{id}'s Trickster is his own");
    }

    // Two quick clicks, within the undo's merge pause, on Heading, which
    // 72210 holds: the first takes it from every member, the second gives
    // it to every one, each its own undo step. The give writes 72210
    // first, whom the take changed, so a kept run would merge it into the
    // take; Double Touch's take left 72210 alone, and its give would
    // start an entry of its own whatever the pause.
    action_click(&mut window, &mut view, checkbox("Heading"));
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 6), "{id} lost Heading");
    }
    action_click(&mut window, &mut view, checkbox("Heading"));
    for id in [72210, 72212, 72217] {
        assert!(skill(&view, id, 6), "{id} holds Heading");
    }

    // Each click its own undo step: the first Ctrl+Z takes back the
    // give alone, the next the take, the third Double Touch's take.
    ctrl_z(&mut window, &mut view);
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 6), "{id} back to no Heading");
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [(72210, true), (72212, false), (72217, true)] {
        assert_eq!(skill(&view, id, 6), own, "{id}'s own Heading back");
    }
    ctrl_z(&mut window, &mut view);
    assert!(skill(&view, 72217, 28), "72217's own Double Touch back");
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the three clicks were three undo entries"
    );

    // Heading — mixed over a flag 72210 holds and 72212 lacks: the
    // click takes it from every member.
    assert!(
        skill(&view, 72210, 6) && skill(&view, 72217, 6) && !skill(&view, 72212, 6),
        "premise: two of the three hold Heading"
    );
    action_click(&mut window, &mut view, checkbox("Heading"));
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 6), "{id} lost Heading");
    }

    // A mixed card in each of the other panels is just as live —
    // Scissors Feint under Tricks, Trickster under COM playing styles:
    // the click takes it from every member there too. Long Ranger, a
    // COM style none hold, ticks on for every one (each click its own
    // undo entry, not undone here).
    action_click(&mut window, &mut view, checkbox("Scissors Feint"));
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 0), "{id} lost Scissors Feint");
    }
    action_click(&mut window, &mut view, checkbox("Trickster"));
    for id in [72210, 72212, 72217] {
        assert!(!com(&view, id, 0), "{id} lost Trickster");
    }
    action_click(&mut window, &mut view, checkbox("Long Ranger"));
    for id in [72210, 72212, 72217] {
        assert!(com(&view, id, 6), "{id} holds Long Ranger");
    }

    // The group off: 72210's own view, his own flags — the taken cards
    // unticked, Long Ranger ticked on, Double Touch still not his — no
    // mixed mark.
    view.group.clear();
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        heading(&nodes).map(str::to_owned),
        Some(own_heading(&view, 9)),
        "72210's own view"
    );
    for (label, toggled) in [
        ("Heading", accesskit::Toggled::False),
        ("Double Touch", accesskit::Toggled::False),
        ("Scissors Feint", accesskit::Toggled::False),
        ("Trickster", accesskit::Toggled::False),
        ("Long Ranger", accesskit::Toggled::True),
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

// A card every member holds draws no mixed mark; its click unticks it
// on every member, the three writes one undo step.
// SE-GUI-92
#[test]
fn a_shared_cards_click_writes_every_member_as_one_undo() {
    // Interception (skill 38) held by all three, Scissors Feint (0) by
    // 72217 alone — a card the click does not touch, each member's own.
    let path = cards_fixture(
        "similar_cards_shared",
        &[
            (72210, &[38], &[]),
            (72212, &[38], &[]),
            (72217, &[0, 38], &[]),
        ],
    );
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes: Vec<accesskit::Node> = pairs.iter().map(|(_, node)| node.clone()).collect();
    assert_eq!(
        heading(&nodes),
        Some("3 players"),
        "premise: the group is on"
    );
    assert_eq!(
        node_labeled(&nodes, Role::CheckBox, "Interception").toggled(),
        Some(accesskit::Toggled::True),
        "premise: Interception is a plain ticked card"
    );

    action_click(&mut window, &mut view, checkbox_id(&pairs, "Interception"));
    for id in [72210, 72212, 72217] {
        assert!(!skill(&view, id, 38), "{id} lost Interception");
    }
    // Only the clicked card's flag moved.
    assert!(skill(&view, 72217, 0), "72217's Scissors Feint is his own");
    assert!(!skill(&view, 72212, 0), "72212 still lacks it");

    ctrl_z(&mut window, &mut view);
    for id in [72210, 72212, 72217] {
        assert!(skill(&view, id, 38), "one undo gave {id}'s own back");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the three writes were one undo entry"
    );
}

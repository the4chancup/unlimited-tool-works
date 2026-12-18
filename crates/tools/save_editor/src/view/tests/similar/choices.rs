use super::*;

// A choice the players differ on is blank and live, never disabled:
// the Registered position, Playing style and Nation combos show no
// text, Stronger foot holds neither side, and the LB and RB ratings
// choose no square — and a pick writes it to every member as one undo
// step, one Ctrl+Z putting each one's own back: the foot's unheld
// side, 72217's LB rating, the SS label's click registering it, and
// the Nation and Playing style lists' picks. A blank combo's wheel
// steps nothing, there being no held item to step from. The shared
// hand and CB rating show 72210's own. With the registered positions
// differing no cell is outlined, the labels staying live — in the
// List layout too.
// SE-GUI-92
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn a_groups_differing_choices_are_blank_and_live() {
    // /gd/'s players are clones: the differences are written into
    // the save — 72212 another registered position and playing style,
    // 72217 the other foot, another rating on the LB and RB slots
    // (`playable`'s CF-to-GK order: 9 is CB, 10 LB, 11 RB) and another
    // nation (the first listed ID other than 72210's — the first such ID
    // keeps its row near the list's top, which the pick below needs).
    let path = fixture(PesVersion::Pes21, "similar_blank_choices");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let first = file.player(72210).unwrap().clone();
    // Each written value is another one than 72210's, read off the clean
    // file: a registered position that is also not SS (the test clicks
    // SS's label), a style the version lists, the other foot, and the
    // rating one on.
    let ss = POSITIONS
        .iter()
        .position(|&name| name == "SS")
        .expect("POSITIONS holds SS");
    let registered = (0..POSITIONS.len() as u8)
        .find(|&index| index != first.positions.registered && usize::from(index) != ss)
        .expect("a third position exists");
    let style = (0..=u8::MAX)
        .find(|&index| {
            index != first.positions.playing_style
                && playstyle::decode(PesVersion::Pes21, index).is_ok()
        })
        .expect("a second listed style exists");
    let own = crate::nations::nations(PesVersion::Pes21);
    let nation = own
        .iter()
        .map(|(id, _)| *id)
        .find(|&id| id != first.basic.nationality)
        .expect("a second listed nation exists");
    {
        let player = file.player_mut(72212).unwrap();
        player.positions.registered = registered;
        player.positions.playing_style = style;
    }
    {
        let player = file.player_mut(72217).unwrap();
        player.positions.stronger_foot = 1 - first.positions.stronger_foot;
        player.positions.playable[10] = (first.positions.playable[10] + 1) % 3;
        player.positions.playable[11] = (first.positions.playable[11] + 1) % 3;
        player.basic.nationality = nation;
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
        &[(9, 72210), (11, 72212), (16, 72217)],
    );
    let (ten, twelve, seventeen) = (
        player_entry(&view, 72210),
        player_entry(&view, 72212),
        player_entry(&view, 72217),
    );
    assert_ne!(
        twelve.positions.registered, ten.positions.registered,
        "premise: 72212's registered position differs"
    );
    assert_ne!(
        twelve.positions.playing_style, ten.positions.playing_style,
        "premise: 72212's playing style differs"
    );
    assert!(
        playstyle::decode(PesVersion::Pes21, twelve.positions.playing_style).is_ok(),
        "premise: 72212's style is one the version lists"
    );
    assert_ne!(
        seventeen.positions.stronger_foot, ten.positions.stronger_foot,
        "premise: 72217's foot differs"
    );
    for (at, position) in [(10usize, "LB"), (11, "RB")] {
        assert_eq!(
            seventeen.positions.playable[at],
            (ten.positions.playable[at] + 1) % 3,
            "premise: 72217's {position} rating is another one"
        );
    }
    assert_ne!(
        seventeen.basic.nationality, ten.basic.nationality,
        "premise: 72217's nation is the other listed ID"
    );
    // Still shared across the group: the hand and the CB rating; and SS
    // is none of the three's registered position — a label click on a
    // position a member already holds writes it to the others alone, so
    // a position none of the three holds proves the labels register
    // every member under the group.
    for (id, entry) in [(72210, &ten), (72212, &twelve), (72217, &seventeen)] {
        assert_eq!(
            entry.positions.stronger_hand, ten.positions.stronger_hand,
            "premise: {id}'s hand is 72210's"
        );
        assert_eq!(
            entry.positions.playable[9], ten.positions.playable[9],
            "premise: {id}'s CB rating is 72210's"
        );
        assert_ne!(
            usize::from(entry.positions.registered),
            ss,
            "premise: {id} is not registered SS"
        );
    }
    let hand = ten
        .positions
        .stronger_hand
        .expect("premise: PES 21 stores the hand");
    let foot = usize::from(ten.positions.stronger_foot);
    let cb = usize::from(ten.positions.playable[9]);
    assert!(cb <= 2, "premise: 72210's CB rating is a real one");

    // Player 10 alone: the enabled combos' bounds.
    let nodes = draw(&mut window, &mut view);
    let enabled: Vec<accesskit::Rect> = ["Registered position", "Playing style", "Nation"]
        .iter()
        .map(|label| {
            right_of_label(&nodes, label, Role::ComboBox)
                .first()
                .copied()
                .unwrap_or_else(|| panic!("the {label} combo"))
                .bounds()
                .expect("the combo's bounds")
        })
        .collect();

    // His Nation list opened and closed while he is selected alone: the
    // list keeps the nation it opened on for Escape, so the group's
    // blank opening below must overwrite it, or a later Escape puts his
    // own nation back.
    click(
        &mut window,
        right_of_label(&nodes, "Nation", Role::ComboBox)
            .first()
            .copied()
            .expect("the nation combo"),
        &mut view,
    );
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        player_entry(&view, 72210).basic.nationality,
        ten.basic.nationality,
        "the opened-and-closed list wrote nothing"
    );

    view.group = vec![(GD, 9), (GD, 11), (GD, 16)];
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(heading(&nodes), Some("3 players"), "the group is on");
    for (label, before) in ["Registered position", "Playing style", "Nation"]
        .iter()
        .zip(enabled.iter())
    {
        assert_blank(&nodes, label);
        let blank = right_of_label(&nodes, label, Role::ComboBox)
            .first()
            .copied()
            .unwrap_or_else(|| panic!("the blank {label} combo"))
            .bounds()
            .expect("the blank combo's bounds");
        assert_box_kept(before, &blank, label);
    }
    // Stronger foot: enabled, neither side held.
    let sides = right_of_label(&nodes, "Stronger foot", Role::Button);
    assert_eq!(sides.len(), 2, "the foot's two sides");
    for side in sides {
        assert!(!side.is_disabled(), "a foot side is enabled");
        assert_eq!(
            side.toggled(),
            Some(accesskit::Toggled::False),
            "neither foot side is held"
        );
    }
    // LB's and RB's ratings: enabled, none chosen.
    for position in ["LB", "RB"] {
        let squares = rating_buttons(&nodes, position);
        assert_eq!(squares.len(), 3, "{position}'s three squares");
        for square in squares {
            assert!(!square.is_disabled(), "{position}'s rating is enabled");
            assert_eq!(
                square.toggled(),
                Some(accesskit::Toggled::False),
                "{position}: no rating is chosen"
            );
        }
    }
    // CB's ratings: enabled, 72210's own chosen.
    let squares = rating_buttons(&nodes, "CB");
    assert_eq!(squares.len(), 3, "CB's three squares");
    for (at, square) in squares.iter().enumerate() {
        assert!(!square.is_disabled(), "CB's rating stays enabled");
        let expected = if at == cb {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        };
        assert_eq!(square.toggled(), Some(expected), "72210's CB rating held");
    }
    // Stronger hand (shared): enabled, 72210's side held (sides are Left
    // then Right, the stored index counts Right then Left).
    let sides = right_of_label(&nodes, "Stronger hand", Role::Button);
    assert_eq!(sides.len(), 2, "the hand's two sides");
    for (at, side) in sides.iter().enumerate() {
        assert!(!side.is_disabled(), "the hand's side stays enabled");
        let expected = if at == 1 - usize::from(hand) {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        };
        assert_eq!(side.toggled(), Some(expected), "72210's hand side held");
    }
    assert!(
        outlines(&shapes).is_empty(),
        "no registered outline while the marks differ"
    );

    // A wheel notch over each blank combo: no held item to step from,
    // so nothing is written. The premise: 72210's registered position,
    // nation and playing style each sit before their list's last item,
    // or a step down could never land and the notch would pass untested.
    assert!(
        usize::from(ten.positions.registered) + 1 < POSITIONS.len(),
        "premise: 72210's registered position is not the last item"
    );
    assert!(
        own.iter()
            .position(|(id, _)| *id == ten.basic.nationality)
            .is_some_and(|at| at + 1 < own.len()),
        "premise: 72210's nation is listed, and not the last"
    );
    let listed: Vec<u8> = (0..=u8::MAX)
        .filter(|&index| playstyle::decode(PesVersion::Pes21, index).is_ok())
        .collect();
    assert!(
        listed
            .iter()
            .position(|&index| index == ten.positions.playing_style)
            .is_some_and(|at| at + 1 < listed.len()),
        "premise: 72210's playing style is listed, and not the last"
    );
    for label in ["Registered position", "Nation", "Playing style"] {
        let combo = right_of_label(&nodes, label, Role::ComboBox)
            .first()
            .copied()
            .unwrap_or_else(|| panic!("the {label} combo"));
        notch(&mut window, &mut view, centre(combo), false);
    }
    assert_eq!(
        player_entry(&view, 72210).positions.registered,
        ten.positions.registered,
        "the notch stepped nothing"
    );
    assert_eq!(
        player_entry(&view, 72210).basic.nationality,
        ten.basic.nationality,
        "the notch stepped no nation"
    );
    assert_eq!(
        player_entry(&view, 72210).positions.playing_style,
        ten.positions.playing_style,
        "the notch stepped no style"
    );
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the blank wheels pushed no undo entry"
    );

    // Each blank combo's open list marks no row: a pick knows what to
    // write, so nothing is held. For Nation, no `ID - ?` row either —
    // that row is one player's unlisted ID's, not a group's. Each list
    // is closed with Escape before the next opens.
    for label in ["Registered position", "Playing style", "Nation"] {
        let nodes = draw(&mut window, &mut view);
        let combo = right_of_label(&nodes, label, Role::ComboBox)
            .first()
            .copied()
            .unwrap_or_else(|| panic!("the {label} combo"));
        click(&mut window, combo, &mut view);
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let rows = popup_rows(&pairs);
        assert!(!rows.is_empty(), "{label}'s open list has rows");
        assert!(
            rows.iter()
                .all(|(_, row)| row.toggled() != Some(accesskit::Toggled::True)),
            "{label}: no row marked while blank"
        );
        if label == "Nation" {
            assert_eq!(
                rows.len(),
                own.len(),
                "Nation: the listed nations alone are the rows"
            );
            assert!(
                !rows
                    .iter()
                    .any(|(_, row)| row.label().is_some_and(|l| l.ends_with(" - ?"))),
                "Nation: no `ID - ?` row while blank"
            );
        }
        window.frame(
            vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }

    // Each blank field still drawn blank on this frame, then its pick
    // writes to every member, one undo step putting each one's own back.
    let nodes = draw(&mut window, &mut view);
    let sides = right_of_label(&nodes, "Stronger foot", Role::Button);
    assert_eq!(sides.len(), 2, "the foot's two sides");
    assert!(
        sides
            .iter()
            .all(|side| !side.is_disabled() && side.toggled() == Some(accesskit::Toggled::False)),
        "the foot still blank"
    );
    // The side 72210 does not hold (sides are Left then Right, the
    // stored index counting Right then Left).
    click(&mut window, sides[foot], &mut view);
    for id in [72210, 72212, 72217] {
        assert_eq!(
            usize::from(player_entry(&view, id).positions.stronger_foot),
            1 - foot,
            "{id} holds the picked side"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.stronger_foot),
        (72212, twelve.positions.stronger_foot),
        (72217, seventeen.positions.stronger_foot),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.stronger_foot,
            own,
            "one undo put {id}'s own foot back"
        );
    }

    let nodes = draw(&mut window, &mut view);
    let squares = rating_buttons(&nodes, "LB");
    assert_eq!(squares.len(), 3, "LB's three squares");
    assert!(
        squares
            .iter()
            .all(|square| !square.is_disabled()
                && square.toggled() == Some(accesskit::Toggled::False)),
        "LB still blank"
    );
    let lb = usize::from(seventeen.positions.playable[10]);
    click(&mut window, squares[lb], &mut view);
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.playable[10],
            seventeen.positions.playable[10],
            "{id} holds the picked rating"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.playable[10]),
        (72212, twelve.positions.playable[10]),
        (72217, seventeen.positions.playable[10]),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.playable[10],
            own,
            "one undo put {id}'s own rating back"
        );
    }

    // The registered mark gone, the labels stay live — hand cursor,
    // tooltip and click alike: a click on the SS label registers it.
    let nodes = draw(&mut window, &mut view);
    let ss_label = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("SS"))
        .expect("the SS label");
    let at = centre(ss_label);
    let (cursor, _, _) = window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &|| Vec::new());
        ui.ctx().output(|output| output.cursor_icon)
    });
    assert_eq!(
        cursor,
        egui::CursorIcon::PointingHand,
        "the live label's hand cursor"
    );
    assert_eq!(
        tooltip_containing(&mut window, &mut view, at, "the registered position").as_deref(),
        Some("Make SS the registered position"),
        "the live label's tooltip"
    );
    click(&mut window, ss_label, &mut view);
    for id in [72210, 72212, 72217] {
        assert_eq!(
            usize::from(player_entry(&view, id).positions.registered),
            ss,
            "{id} registered SS on the label's click"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.registered),
        (72212, twelve.positions.registered),
        (72217, seventeen.positions.registered),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            own,
            "one undo put {id}'s own registered position back"
        );
    }

    // A pick in the blank Registered position combo itself: a position
    // none of the three holds.
    let nodes = draw(&mut window, &mut view);
    assert_blank(&nodes, "Registered position");
    let free = (0..POSITIONS.len() as u8)
        .find(|&index| {
            ![72210, 72212, 72217]
                .into_iter()
                .any(|id| player_entry(&view, id).positions.registered == index)
        })
        .expect("a position none of the three holds");
    pick_option(
        &mut window,
        &mut view,
        right_of_label(&nodes, "Registered position", Role::ComboBox)
            .first()
            .copied()
            .expect("the registered combo"),
        &position_label(free),
    );
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            free,
            "{id} registered at the combo's pick"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.registered),
        (72212, twelve.positions.registered),
        (72217, seventeen.positions.registered),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            own,
            "one undo put {id}'s own registered position back"
        );
    }

    let nation_text = own
        .iter()
        .find(|(id, _)| *id == nation)
        .map(|(_, text)| text.as_str())
        .expect("72217's nation is listed");

    // A typed run in the blank list picks as for one player; Escape
    // puts back what the list opened on — nothing while blank — so the
    // pick stands.
    let nodes = draw(&mut window, &mut view);
    assert_blank(&nodes, "Nation");
    click(
        &mut window,
        right_of_label(&nodes, "Nation", Role::ComboBox)
            .first()
            .copied()
            .expect("the nation combo"),
        &mut view,
    );
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    // The shortest prefix of 72217's nation's name that picks it alone.
    let name = nation_text
        .split_once(" - ")
        .map(|(_, name)| name)
        .expect("an `ID - NAME` text");
    let run = (1..=name.len())
        .find(|&len| {
            let run = name[..len].to_uppercase();
            own.iter()
                .find(|(_, text)| {
                    text.split_once(" - ")
                        .is_some_and(|(_, text_name)| text_name.starts_with(run.as_str()))
                })
                .is_some_and(|(id, _)| *id == nation)
        })
        .map(|len| name[..len].to_owned())
        .expect("a prefix picking 72217's nation alone");
    window.frame(vec![egui::Event::Text(run)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).basic.nationality,
            nation,
            "{id} holds the typed run's pick"
        );
    }
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).basic.nationality,
            nation,
            "{id}: Escape put nothing back, the pick stands"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.basic.nationality),
        (72212, twelve.basic.nationality),
        (72217, seventeen.basic.nationality),
    ] {
        assert_eq!(
            player_entry(&view, id).basic.nationality,
            own,
            "one undo put {id}'s own nation back"
        );
    }

    let nodes = draw(&mut window, &mut view);
    assert_blank(&nodes, "Nation");
    // A listed nation none of the three holds at this point, so the
    // pick must change theirs. Its row is off the open list's scroll
    // (the solo opening centred 72210's own), so the pick goes through
    // the row's AccessKit action — the pointer reaches only the drawn
    // rows — and Escape closes the list after.
    let (third, third_text) = own
        .iter()
        .find(|(id, _)| {
            [72210, 72212, 72217]
                .into_iter()
                .all(|player| player_entry(&view, player).basic.nationality != *id)
        })
        .map(|(id, text)| (*id, text.as_str()))
        .expect("a listed nation none of the three holds");
    click(
        &mut window,
        right_of_label(&nodes, "Nation", Role::ComboBox)
            .first()
            .copied()
            .expect("the nation combo"),
        &mut view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (option, _) = popup_rows(&pairs)
        .into_iter()
        .find(|(_, node)| node.label() == Some(third_text))
        .expect("the third nation's row");
    action_click(&mut window, &mut view, option);
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).basic.nationality,
            third,
            "{id} holds the nation none of the three held"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.basic.nationality),
        (72212, twelve.basic.nationality),
        (72217, seventeen.basic.nationality),
    ] {
        assert_eq!(
            player_entry(&view, id).basic.nationality,
            own,
            "one undo put {id}'s own nation back"
        );
    }

    let nodes = draw(&mut window, &mut view);
    assert_blank(&nodes, "Playing style");
    pick_option(
        &mut window,
        &mut view,
        right_of_label(&nodes, "Playing style", Role::ComboBox)
            .first()
            .copied()
            .expect("the style combo"),
        &team_widgets::cards::playing_style_text(PesVersion::Pes21, twelve.positions.playing_style),
    );
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.playing_style,
            twelve.positions.playing_style,
            "{id} holds the picked style"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.playing_style),
        (72212, twelve.positions.playing_style),
        (72217, seventeen.positions.playing_style),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.playing_style,
            own,
            "one undo put {id}'s own style back"
        );
    }

    // The List layout: the same blanks and the same live labels — LB
    // and RB still differ on their ratings (the picks above were each
    // undone), CB's stays 72210's own, no cell is outlined and another
    // position's label registers every member there.
    view.positions_layout = PositionsLayout::List;
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for position in ["LB", "RB"] {
        let squares = right_of_label(&nodes, position, Role::Button);
        assert_eq!(squares.len(), 3, "List: {position}'s three squares");
        for square in squares {
            assert!(
                !square.is_disabled(),
                "List: {position}'s rating is enabled"
            );
            assert_eq!(
                square.toggled(),
                Some(accesskit::Toggled::False),
                "List: {position}: no rating is chosen"
            );
        }
    }
    let squares = right_of_label(&nodes, "CB", Role::Button);
    assert_eq!(squares.len(), 3, "List: CB's three squares");
    for (at, square) in squares.iter().enumerate() {
        assert!(!square.is_disabled(), "List: CB's rating stays enabled");
        let expected = if at == cb {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        };
        assert_eq!(
            square.toggled(),
            Some(expected),
            "List: 72210's CB rating held"
        );
    }
    assert!(
        outlines(&shapes).is_empty(),
        "List: no registered outline while the marks differ"
    );
    // A position none of the three is registered at: its label cell
    // takes the click and registers every member there.
    let free = (0..POSITIONS.len())
        .find(|&index| {
            ![72210, 72212, 72217]
                .into_iter()
                .any(|id| usize::from(player_entry(&view, id).positions.registered) == index)
        })
        .expect("a position none of the three holds");
    let free_label = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some(POSITIONS[free]))
        .expect("the free position's label cell");
    let at = centre(free_label);
    let (cursor, _, _) = window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &|| Vec::new());
        ui.ctx().output(|output| output.cursor_icon)
    });
    assert_eq!(
        cursor,
        egui::CursorIcon::PointingHand,
        "List: the live label cell's hand cursor"
    );
    assert_eq!(
        tooltip_containing(&mut window, &mut view, at, "the registered position").as_deref(),
        Some(format!("Make {} the registered position", POSITIONS[free]).as_str()),
        "List: the live label cell's tooltip"
    );
    click(&mut window, free_label, &mut view);
    for id in [72210, 72212, 72217] {
        assert_eq!(
            usize::from(player_entry(&view, id).positions.registered),
            free,
            "List: {id} registered at the live label cell's click"
        );
    }
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.registered),
        (72212, twelve.positions.registered),
        (72217, seventeen.positions.registered),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            own,
            "List: one undo put {id}'s own registered position back"
        );
    }
}

// The blank Nation list holds no `ID - ?` row even when the group's
// first player's own nation is unlisted: the `?` row is one player's
// unlisted ID's, not a group's — the list holds the version's listed
// nations alone.
#[test]
fn a_groups_blank_nation_list_holds_no_unlisted_row() {
    // 72210's nation written to an ID PES 2021's list does not hold;
    // 72217's stays the /gd/ clones' shared one, so the group still differs.
    let path = fixture(PesVersion::Pes21, "similar_blank_unlisted");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let own = crate::nations::nations(PesVersion::Pes21);
    let unlisted = (0..=u16::MAX)
        .find(|&id| !own.iter().any(|(nation, _)| *nation == id))
        .expect("an ID the version's list lacks");
    file.player_mut(72210).unwrap().basic.nationality = unlisted;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    assert_slots_hold(
        view.session.as_ref().unwrap().file(),
        GD,
        &[(9, 72210), (16, 72217)],
    );
    assert_eq!(
        player_entry(&view, 72210).basic.nationality,
        unlisted,
        "premise: 72210's nation is the unlisted ID"
    );
    assert!(
        own.iter()
            .any(|(id, _)| *id == player_entry(&view, 72217).basic.nationality),
        "premise: 72217's nation is a listed one"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);

    view.group = vec![(GD, 9), (GD, 16)];
    let nodes = draw(&mut window, &mut view);
    assert_blank(&nodes, "Nation");
    click(
        &mut window,
        right_of_label(&nodes, "Nation", Role::ComboBox)
            .first()
            .copied()
            .expect("the nation combo"),
        &mut view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let rows = popup_rows(&pairs);
    assert_eq!(
        rows.len(),
        own.len(),
        "the blank list's rows are the listed nations alone"
    );
    assert!(
        !rows
            .iter()
            .any(|(_, row)| row.label().is_some_and(|label| label.ends_with(" - ?"))),
        "no `ID - ?` row in the blank list"
    );
}

// A group differing on the hand alone blanks that one toggle — both
// sides enabled, neither held — while every shared field stays live on
// the first player's own values: the Registered position and Playing
// style combos read his texts, Stronger foot holds his side, LB's
// ratings hold his, and his registered cell keeps the only outline.
// Nation shows his own too, a combo of the set like the others.
// SE-GUI-92
#[test]
fn a_group_sharing_all_but_the_hand_blanks_it_alone() {
    // /gd/'s players are clones: 72219 takes the other hand, and
    // shares everything else the view draws.
    let path = fixture(PesVersion::Pes21, "similar_locks_hand");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let hand = file
        .player(72210)
        .unwrap()
        .positions
        .stronger_hand
        .expect("premise: 72210's hand is stored");
    file.player_mut(72219).unwrap().positions.stronger_hand = Some(1 - hand);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    assert_slots_hold(
        view.session.as_ref().unwrap().file(),
        GD,
        &[(9, 72210), (18, 72219)],
    );
    let (ten, nineteen) = (player_entry(&view, 72210), player_entry(&view, 72219));
    assert_ne!(
        nineteen.positions.stronger_hand, ten.positions.stronger_hand,
        "premise: 72219's hand differs"
    );
    assert_eq!(
        nineteen.positions.registered, ten.positions.registered,
        "premise: the registered position is shared"
    );
    assert_eq!(
        nineteen.positions.playing_style, ten.positions.playing_style,
        "premise: the playing style is shared"
    );
    assert_eq!(
        nineteen.positions.stronger_foot, ten.positions.stronger_foot,
        "premise: the foot is shared"
    );
    assert_eq!(
        nineteen.positions.playable, ten.positions.playable,
        "premise: every rating is shared"
    );
    assert_eq!(
        nineteen.basic.nationality, ten.basic.nationality,
        "premise: the nation is shared"
    );
    let foot = usize::from(ten.positions.stronger_foot);
    let lb = usize::from(ten.positions.playable[10]);
    assert!(lb <= 2, "premise: 72210's LB rating is a real one");

    view.group = vec![(GD, 9), (GD, 18)];
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(heading(&nodes), Some("2 players"), "the group is on");
    // Stronger hand: enabled, neither side held.
    let sides = right_of_label(&nodes, "Stronger hand", Role::Button);
    assert_eq!(sides.len(), 2, "the hand's two sides");
    for side in sides.iter() {
        assert!(!side.is_disabled(), "a hand side is enabled");
        assert_eq!(
            side.toggled(),
            Some(accesskit::Toggled::False),
            "neither hand side is held"
        );
    }
    // Stronger foot (shared): enabled, 72210's side held.
    let sides = right_of_label(&nodes, "Stronger foot", Role::Button);
    assert_eq!(sides.len(), 2, "the foot's two sides");
    for (at, side) in sides.iter().enumerate() {
        assert!(!side.is_disabled(), "the foot's side stays enabled");
        let expected = if at == 1 - foot {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        };
        assert_eq!(side.toggled(), Some(expected), "72210's foot side held");
    }
    // The combos: enabled, each reading 72210's own text.
    let registered = control_right_of(&nodes, "Registered position");
    assert!(
        !registered.is_disabled(),
        "the registered combo stays enabled"
    );
    assert_eq!(
        registered.value(),
        Some(position_label(ten.positions.registered).as_str()),
        "the registered combo reads 72210's"
    );
    let style = control_right_of(&nodes, "Playing style");
    assert!(!style.is_disabled(), "the style combo stays enabled");
    assert_eq!(
        style.value(),
        Some(
            team_widgets::cards::playing_style_text(PesVersion::Pes21, ten.positions.playing_style)
                .as_str()
        ),
        "the style combo reads 72210's"
    );
    // LB's ratings: enabled, 72210's own chosen.
    let squares = rating_buttons(&nodes, "LB");
    assert_eq!(squares.len(), 3, "LB's three squares");
    for (at, square) in squares.iter().enumerate() {
        assert!(!square.is_disabled(), "LB's rating stays enabled");
        let expected = if at == lb {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        };
        assert_eq!(square.toggled(), Some(expected), "72210's LB rating held");
    }
    // One outline, around 72210's registered cell.
    let strokes = outlines(&shapes);
    assert_eq!(strokes.len(), 1, "exactly one registered outline");
    let position = POSITIONS[usize::from(ten.positions.registered)];
    assert!(
        strokes[0].rect.contains_rect(cell_rect(&nodes, position)),
        "the outline is around 72210's {position} cell, got {:?}",
        strokes[0].rect
    );
    // The List layout: the same one outline around his registered row —
    // it holds the row's label cell and its three squares.
    view.positions_layout = PositionsLayout::List;
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let strokes = outlines(&shapes);
    assert_eq!(strokes.len(), 1, "List: exactly one registered outline");
    let to_rect = |bounds: accesskit::Rect| {
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    };
    assert!(
        strokes[0]
            .rect
            .contains_rect(to_rect(label_bounds(&nodes, position))),
        "List: the outline holds {position}'s label cell"
    );
    let squares = right_of_label(&nodes, position, Role::Button);
    assert_eq!(squares.len(), 3, "List: the registered row's three squares");
    for square in squares {
        assert!(
            strokes[0]
                .rect
                .contains_rect(to_rect(square.bounds().expect("bounds"))),
            "List: the outline holds the square"
        );
    }
    // Nation, a combo of the set like the others, shows 72210's.
    let nation_text = crate::nations::nations(PesVersion::Pes21)
        .iter()
        .find(|(id, _)| *id == ten.basic.nationality)
        .map(|(_, text)| text.as_str())
        .expect("72210's nation is listed");
    assert_editable(&nodes, "Nation", nation_text);

    // The blank pick writes to every member as one undo step: the side
    // 72210 holds — the segments run the other side first — reaches
    // 72219 too.
    let sides = right_of_label(&nodes, "Stronger hand", Role::Button);
    click(&mut window, sides[1 - usize::from(hand)], &mut view);
    assert_eq!(
        player_entry(&view, 72219).positions.stronger_hand,
        Some(hand),
        "72219 holds 72210's side"
    );
    assert_eq!(
        player_entry(&view, 72210).positions.stronger_hand,
        Some(hand),
        "72210 keeps his own"
    );
    ctrl_z(&mut window, &mut view);
    for (id, own) in [(72210, hand), (72219, 1 - hand)] {
        assert_eq!(
            player_entry(&view, id).positions.stronger_hand,
            Some(own),
            "one undo put {id}'s own back"
        );
    }
}

// A held Live AATF check's field marks stay off a group's view — each
// player's own count may differ — while the list's row marks stay.
// SE-GUI-92
#[test]
fn a_group_draws_no_field_marks() {
    // Both players take the marked Height 183: the field stays editable
    // under the group, so a view that dropped marks only on the fields
    // it locks would still draw 73401's.
    let (mut view, mut window) = open_734_with("similar_locks_marks", &[73401, 73404], 183);
    view.live_aatf = true;
    live_checked(&mut window, &mut view, &[734]);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        field_marks(&shapes).len(),
        1,
        "premise: 73401's field mark is drawn"
    );
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(734, 0),
        Some(73401),
        "premise: slot 0 holds 73401"
    );
    let rostered = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(734)
        .expect("team 734")
        .roster
        .len();
    let other = (0..rostered)
        .map(|slot| u8::try_from(slot).unwrap())
        .find(|&slot| view.session.as_ref().unwrap().slot_player(734, slot) == Some(73404))
        .expect("premise: 73404 is rostered on 734");

    view.group = vec![(734, 0), (734, other)];
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_editable(&nodes, "Height", "183");
    assert!(
        field_marks(&shapes).is_empty(),
        "no field mark under a group"
    );
    let row = nodes
        .iter()
        .find(|node| {
            player_row(node)
                && node
                    .label()
                    .is_some_and(|label| label.contains("Muh Spooks"))
        })
        .expect("73401's row");
    let marks = marks_in_row(&shapes, row.bounds().expect("bounds"));
    assert!(
        marks.iter().any(|mark| mark.galley.job.text == "\u{2716}"),
        "73401's row keeps its cross"
    );
}

// The Cards used badge is one player's: drawn on his own view — its
// `Cards used` label with it — it is gone under a group of him and a
// teammate, and no badge run starts.
// SE-GUI-92
#[test]
fn a_group_draws_no_cards_used_badge() {
    let path = fixture(PesVersion::Pes21, "similar_locks_badge");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "premise: the first cup player is selected"
    );
    assert!(
        view.session.as_ref().unwrap().slot_player(701, 1).is_some(),
        "premise: slot 1 holds a teammate"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    workers_replied(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        badge_labels(&nodes).len(),
        1,
        "premise: the badge is drawn for the player alone"
    );
    // The tier badge's `Cards used for` label, or the stand-in's
    // `Cards used:` — either starts the header's badge text.
    let cards_used = |nodes: &[accesskit::Node]| {
        nodes.iter().any(|node| {
            node.role() == Role::Label
                && node
                    .value()
                    .is_some_and(|value| value.starts_with("Cards used"))
        })
    };
    assert!(
        cards_used(&nodes),
        "premise: the badge's `Cards used` label is drawn"
    );

    view.group = vec![(701, 0), (701, 1)];
    // The save changes under the group, so a badge still keyed on the
    // selected player would start a run for the new revision.
    let id = view.session.as_ref().unwrap().slot_player(701, 0).unwrap();
    crate::view::edit_player(view.session.as_mut().unwrap(), id, 1, |player| {
        player.basic.age += 1;
    });
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(view.cards.pending.is_none(), "no badge run started");
    assert!(badge_labels(&nodes).is_empty(), "no badge under a group");
    assert!(!cards_used(&nodes), "no `Cards used` text under a group");
}

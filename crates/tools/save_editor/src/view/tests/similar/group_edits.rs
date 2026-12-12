use super::*;

// A field write on a group's view reaches every selected player, as one
// undo step: a shared number box's edit lands on all three, one Ctrl+Z
// putting each one's own back.
// SE-GUI-92
#[test]
fn a_shared_number_box_writes_every_member_as_one_undo() {
    let (mut view, mut window) = gd_view("similar_group_edits_speed", 9);
    select_gd_group(&mut view);
    let speed = |view: &SaveView, id: u32| player_entry(view, id).stats.speed;
    let before: Vec<u8> = [72210, 72212, 72217]
        .into_iter()
        .map(|id| speed(&view, id))
        .collect();
    assert!(
        before.iter().all(|&own| own == before[0]),
        "premise: the group shares Speed"
    );
    assert_ne!(before[0], 85, "premise: the typed 85 differs");

    // The Speed row sits below the detail pane's fold: scroll it inside
    // the clip, where it takes a click, before aiming the pointer.
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    let speed_box = right_of_label(&nodes, "Speed", Role::SpinButton)
        .first()
        .copied()
        .expect("the Speed control");
    type_number(&mut window, &mut view, speed_box, "85");
    for id in [72210, 72212, 72217] {
        assert_eq!(speed(&view, id), 85, "{id} holds the typed 85");
    }

    // The unsaved changes list shows the write as one Speed row per
    // member.
    super::super::changes_popup::click_label(&mut window, &mut view);
    let speed_rows: Vec<String> = super::super::changes_popup::list_rows(&mut window, &mut view)
        .into_iter()
        .filter(|(item, _, _)| item.ends_with(" · Speed"))
        .map(|(item, _, _)| item)
        .collect();
    assert_eq!(
        speed_rows.len(),
        3,
        "one Speed row per member: {speed_rows:?}"
    );

    ctrl_z(&mut window, &mut view);
    for (id, own) in [(72210, before[0]), (72212, before[1]), (72217, before[2])] {
        assert_eq!(speed(&view, id), own, "one undo put {id}'s own back");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the three writes were one undo entry"
    );
}

/// `label`'s field typed over with `text` under the group `view` shows:
/// the `members` ids asserted to share the field's shown value first
/// (`read`), the typed one differing — then every member holding it,
/// one Ctrl+Z putting each one's own back.
fn typed_writes_every_member(
    window: &mut Headless,
    view: &mut SaveView,
    members: &[u32],
    label: &str,
    text: &str,
    read: impl Fn(&PlayerEntry) -> u8,
) {
    let before: Vec<u8> = members
        .iter()
        .map(|&id| read(&player_entry(view, id)))
        .collect();
    assert!(
        before.iter().all(|&own| own == before[0]),
        "premise: the group shares {label}"
    );
    let written = text.parse::<u8>().expect("a number");
    assert_ne!(before[0], written, "premise: the typed {text} differs");

    let nodes = draw(window, view);
    type_number(window, view, control_right_of(&nodes, label), text);
    for &id in members {
        assert_eq!(
            read(&player_entry(view, id)),
            written,
            "{id} holds the typed {text}"
        );
    }
    ctrl_z(window, view);
    for (&id, own) in members.iter().zip(&before) {
        assert_eq!(
            read(&player_entry(view, id)),
            *own,
            "one undo put {id}'s {label} back"
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the three writes were one undo entry"
    );
}

// A number field the group shares writes every member from a typed
// value — a `number_box` field (Height) and a `small_box` one (Form)
// alike — one Ctrl+Z putting each member's own back.
// SE-GUI-92
#[test]
fn a_typed_number_writes_every_member_as_one_undo() {
    let (mut view, mut window) = gd_view("similar_group_edits_number", 9);
    select_gd_group(&mut view);
    let members = [72210, 72212, 72217];
    typed_writes_every_member(&mut window, &mut view, &members, "Height", "190", |entry| {
        entry.basic.height
    });
    // Conditioning's box draws the stored value one shifted up.
    typed_writes_every_member(
        &mut window,
        &mut view,
        &members,
        "Conditioning",
        "6",
        |entry| entry.stats.form + 1,
    );
}

// A square on a rating the group does not share: the row draws blank
// and stays live, and a click — the first player's own rating's square
// included — writes the square's one rating to every member, the other
// cells' ratings untouched. A shared rating's own square clicked
// writes nothing.
// SE-GUI-92
#[test]
fn a_differing_ratings_click_writes_its_one_rating_to_every_member() {
    // /gd/'s players are clones: 72217's LB and RB one rating on
    // from 72210's (`playable`'s CF-to-GK order: 9 is CB, 10 LB, 11 RB),
    // the CB rating still shared.
    let path = fixture(PesVersion::Pes21, "similar_group_edits_rating");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let first = file.player(72210).unwrap().clone();
    {
        let player = file.player_mut(72217).unwrap();
        player.positions.playable[10] = (first.positions.playable[10] + 1) % 3;
        player.positions.playable[11] = (first.positions.playable[11] + 1) % 3;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let ten = player_entry(&view, 72210);
    let seventeen = player_entry(&view, 72217);
    assert_ne!(
        seventeen.positions.playable[10], ten.positions.playable[10],
        "premise: 72217's LB rating differs"
    );
    assert!(
        ten.positions.playable[9] <= 2,
        "premise: 72210's CB rating is a real one"
    );
    for id in [72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.playable[9],
            ten.positions.playable[9],
            "premise: {id}'s CB rating is the shared one"
        );
    }

    // The shared CB rating's own square: a click writes nothing.
    let nodes = draw(&mut window, &mut view);
    let squares = rating_buttons(&nodes, "CB");
    click(
        &mut window,
        squares[usize::from(ten.positions.playable[9])],
        &mut view,
    );
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "the shared rating's own square pushed no undo entry"
    );

    // LB's row blank, its squares none chosen; a click on the square of
    // 72210's own rating writes it to every member.
    let nodes = draw(&mut window, &mut view);
    let squares = rating_buttons(&nodes, "LB");
    for square in &squares {
        assert_eq!(
            square.toggled(),
            Some(accesskit::Toggled::False),
            "LB's squares draw none chosen"
        );
    }
    click(
        &mut window,
        squares[usize::from(ten.positions.playable[10])],
        &mut view,
    );
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.playable[10],
            ten.positions.playable[10],
            "{id} holds the clicked rating"
        );
    }
    // The other cells' ratings are each player's own: the write was the
    // square's one cell, not the first player's whole array.
    for (id, own) in [
        (72210, ten.positions.playable[11]),
        (72212, ten.positions.playable[11]),
        (72217, seventeen.positions.playable[11]),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.playable[11],
            own,
            "{id}'s RB kept his own rating"
        );
    }

    // One undo step for the three writes.
    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.playable[10]),
        (72212, ten.positions.playable[10]),
        (72217, seventeen.positions.playable[10]),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.playable[10],
            own,
            "one undo put {id}'s own rating back"
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "one undo entry held the write"
    );
}

// A position label's click while the registered positions differ: no
// cell is outlined and every label stays live — a click on 72210's own
// position's label registers it on every member, one undo step.
// SE-GUI-92
#[test]
fn a_differing_registered_positions_label_click_registers_every_member() {
    // 72212 another registered position than 72210's; 72217 keeps the
    // /gd/ clones' own.
    let path = fixture(PesVersion::Pes21, "similar_group_edits_register");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let first = file.player(72210).unwrap().clone();
    let registered = (0..POSITIONS.len() as u8)
        .find(|&index| index != first.positions.registered)
        .expect("a second position exists");
    file.player_mut(72212).unwrap().positions.registered = registered;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    select_gd_group(&mut view);
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let ten = player_entry(&view, 72210);
    let twelve = player_entry(&view, 72212);
    assert_ne!(
        twelve.positions.registered, ten.positions.registered,
        "premise: 72212's registered position differs"
    );

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        outlines(&shapes).is_empty(),
        "no cell outlined while the registered positions differ"
    );
    let label = nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label
                && node.value() == Some(POSITIONS[usize::from(ten.positions.registered)])
        })
        .expect("72210's own position's label");
    click(&mut window, label, &mut view);
    for id in [72210, 72212, 72217] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            ten.positions.registered,
            "{id} registered at 72210's own position"
        );
    }

    ctrl_z(&mut window, &mut view);
    for (id, own) in [
        (72210, ten.positions.registered),
        (72212, twelve.positions.registered),
        (72217, ten.positions.registered),
    ] {
        assert_eq!(
            player_entry(&view, id).positions.registered,
            own,
            "one undo put {id}'s own back"
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "one undo entry held the write"
    );
}

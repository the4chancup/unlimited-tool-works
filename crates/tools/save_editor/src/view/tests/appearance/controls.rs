use super::*;

// Randomize draws every motion but the dribbling one from 1 to the
// version's shown top, one undoable edit: the measured tops, so a draw
// never writes a motion the game does not have. The pinned source lands
// each at its top, so the assertions name the stored tops exactly.
#[test]
fn randomize_draws_within_pes21s_measured_tops_one_undo_entry() {
    let path = fixture(PesVersion::Pes21, "appearance_random_21");
    // A nonzero dribbling motion, so a Randomize that zeroed it shows.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70101).unwrap().motion.dribbling = Some(2);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    view.randomize_draw = Box::new(|top| top);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let motion_of = |view: &SaveView| -> PlayerMotion {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .motion
            .clone()
    };
    let before = motion_of(&view);
    assert_eq!(before.dribbling, Some(2), "premise: the dribbling motion");
    assert_ne!(before.goal_celebration_1, 162, "premise: gc1 starts else");

    // The stored dribbling motion's label paints the normal text colour.
    scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Dribbling motion")
    });
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let text_color = window.ctx.style_of(window.ctx.theme()).visuals.text_color();
    assert_eq!(
        painted_label_color(&nodes, &shapes, "Dribbling motion"),
        text_color,
        "the stored dribbling motion's label paints the normal text colour"
    );

    // The button sits below the fold under the player header: the click
    // goes through its AccessKit action (a pointer click lands only
    // inside the scroll's clip).
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (button, node) = nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Randomize"))
        .expect("the Randomize button");
    assert!(!node.is_disabled(), "unlocked the button is enabled");
    action_click(&mut window, &mut view, *button);

    // The pinned draw returns the shown top, so every motion lands at its
    // measured stored top; the dribbling motion is untouched.
    let motion = motion_of(&view);
    assert_eq!(motion.hunching_dribbling, 4);
    assert_eq!(motion.hunching_running, 4);
    assert_eq!(motion.arm_movement_dribbling, 9);
    assert_eq!(motion.arm_movement_running, 9);
    assert_eq!(motion.corner_kick, 9);
    assert_eq!(motion.free_kick, 19);
    assert_eq!(motion.penalty_kick, 6);
    assert_eq!(motion.goal_celebration_1, 162);
    assert_eq!(motion.goal_celebration_2, 162);
    assert_eq!(motion.dribbling, Some(2), "the dribbling motion is left");

    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(motion_of(&view), before, "the one undo restores them all");
}

// The same rule on a version with no dribbling motion at all (PES 15's
// measured tops are the small ones).
#[test]
fn randomize_draws_within_pes15s_measured_tops_one_undo_entry() {
    let path = fixture(PesVersion::Pes15, "appearance_random_15");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    view.randomize_draw = Box::new(|top| top);
    // The dribbling stand-in sits below the 700-point fold since the
    // physique grid's cap lengthened the section; the hover needs it inside
    // the scroll viewport, so the window is taller.
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    open_appearance(&mut window, &mut view);
    let motion_of = |view: &SaveView| -> PlayerMotion {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .motion
            .clone()
    };
    let before = motion_of(&view);
    assert_eq!(before.dribbling, None, "PES 15 has no dribbling motion");

    // Its stand-in control is disabled with the version tooltip — the
    // hover needs it inside the scroll's clip.
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Dribbling motion")
    });
    let dribbling = disabled_dash(&nodes, "Dribbling motion");
    assert_eq!(
        tooltip_after_hover(&mut window, &mut view, centre(dribbling)),
        Some("PES 20+".to_string()),
        "the dribbling motion's tooltip"
    );
    // Its label is dimmed with the stand-in and answers the same hover.
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let dimmed = dimmed_text_color(&visuals);
    assert_ne!(
        dimmed,
        visuals.text_color(),
        "premise: the disabled grey is not the normal text colour"
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        painted_label_color(&nodes, &shapes, "Dribbling motion"),
        dimmed,
        "the dribbling motion's label dimmed with its stand-in"
    );
    let label = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("Dribbling motion"))
        .expect("the dribbling motion's label");
    assert_eq!(
        tooltip_after_hover(&mut window, &mut view, centre(label)),
        Some("PES 20+".to_string()),
        "the label's hover names the same first version"
    );
    // Below the fold: the click goes through the AccessKit action.
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (button, _) = nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Randomize"))
        .expect("the Randomize button");
    action_click(&mut window, &mut view, *button);

    let motion = motion_of(&view);
    assert_eq!(motion.hunching_dribbling, 2);
    assert_eq!(motion.hunching_running, 2);
    assert_eq!(motion.arm_movement_dribbling, 4);
    assert_eq!(motion.arm_movement_running, 4);
    assert_eq!(motion.corner_kick, 5);
    assert_eq!(motion.free_kick, 15);
    assert_eq!(motion.penalty_kick, 3);
    assert_eq!(motion.goal_celebration_1, 112);
    assert_eq!(motion.goal_celebration_2, 112);
    assert_eq!(motion.dribbling, None, "still none on PES 15");

    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(motion_of(&view), before, "the one undo restores them all");
}

// A value the save holds outside its range draws as stored and changes
// only when edited, as in the player view's columns: drawing a player
// never edits him (the egui clamping trap stays off).
#[test]
fn a_stored_celebration_past_its_top_draws_as_stored_without_marking_the_player() {
    let path = fixture(PesVersion::Pes21, "appearance_celebration_200");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70101).unwrap().motion.goal_celebration_1 = 200;
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    for _ in 0..5 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let celebration = right_of_label(&nodes, "Goal celebration 1", Role::SpinButton)
        .first()
        .copied()
        .expect("the celebration control");
    assert_eq!(
        celebration.value(),
        Some("200"),
        "the control draws the stored 200"
    );
    assert_drawing_edited_nothing(&view);
    let session = view.session.as_ref().unwrap();
    assert_eq!(
        session
            .file()
            .player(70101)
            .unwrap()
            .motion
            .goal_celebration_1,
        200,
        "the value stands as stored"
    );
}

// The same rule on a signed physique field: a stored 15 on Neck length
// (a ±7 scale) draws the 8 it means, never clamped to the shown top.
#[test]
fn a_stored_physique_past_its_top_draws_as_stored_without_marking_the_player() {
    let path = fixture(PesVersion::Pes21, "appearance_neck_15");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_ne!(
        file.player(70101).unwrap().appearance.neck_length,
        15,
        "premise: Neck length starts else"
    );
    file.player_mut(70101).unwrap().appearance.neck_length = 15;
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Neck length")
    });
    let neck = right_of_label(&nodes, "Neck length", Role::SpinButton)
        .first()
        .copied()
        .expect("the Neck length control");
    assert_eq!(neck.value(), Some("8"), "the control draws the stored 15");
    assert_drawing_edited_nothing(&view);
    let session = view.session.as_ref().unwrap();
    assert_eq!(
        session.file().player(70101).unwrap().appearance.neck_length,
        15,
        "the value stands as stored"
    );
}

// A wheel notch down on a signed physique field showing 0 steps it to
// -1 (stored 6 on the ±7 scale), not to the range's other end.
#[test]
fn a_wheel_notch_down_on_a_physique_field_at_zero_steps_below() {
    let path = fixture(PesVersion::Pes21, "appearance_neck_wheel");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70101).unwrap().appearance.neck_length = 7;
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let neck_of = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .neck_length
    };
    assert_eq!(neck_of(&view), 7, "premise: Neck length shows 0");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Neck length")
    });
    let neck = right_of_label(&nodes, "Neck length", Role::SpinButton)
        .first()
        .copied()
        .expect("the Neck length control");
    assert_eq!(neck.value(), Some("0"), "premise: the stored 7 shows 0");
    // The scroll's own wheel leaves the pane's wheel unrested 500 ms.
    idle_frames(&mut window, &mut view, 31);
    notch(&mut window, &mut view, centre(neck), false);

    assert_eq!(neck_of(&view), 6, "a notch down from 0 stores -1's 6");
    let nodes = draw(&mut window, &mut view);
    let neck = right_of_label(&nodes, "Neck length", Role::SpinButton)
        .first()
        .copied()
        .expect("the Neck length control");
    assert_eq!(neck.value(), Some("-1"), "the control draws -1");
}

// A stored star the save holds draws in the Presentation group's box.
#[test]
fn a_stored_star_draws_in_the_presentation_box() {
    let path = fixture(PesVersion::Pes21, "appearance_star_3");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_ne!(
        file.player(70101).unwrap().stats.star,
        Some(3),
        "premise: Star starts else"
    );
    file.player_mut(70101).unwrap().stats.star = Some(3);
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Star rating")
    });
    let star = right_of_label(&nodes, "Star rating", Role::SpinButton)
        .first()
        .copied()
        .expect("the Star control");
    assert_eq!(star.value(), Some("3"), "the box draws the stored star");
}

// The same rule's low end: a draw of 1 stores 0 in a 1-based motion and 1
// in a celebration (a celebration is never OFF), the dribbling motion
// unchanged.
#[test]
fn randomize_low_end_stores_zero_for_one_based_and_one_for_celebrations() {
    let path = fixture(PesVersion::Pes21, "appearance_random_low");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    view.randomize_draw = Box::new(|_| 1);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let motion_of = |view: &SaveView| -> PlayerMotion {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .motion
            .clone()
    };

    // Below the fold: the click goes through the AccessKit action.
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (button, _) = nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Randomize"))
        .expect("the Randomize button");
    action_click(&mut window, &mut view, *button);

    let motion = motion_of(&view);
    for (label, value) in [
        ("hunching dribbling", motion.hunching_dribbling),
        ("hunching running", motion.hunching_running),
        ("arm dribbling", motion.arm_movement_dribbling),
        ("arm running", motion.arm_movement_running),
        ("corner", motion.corner_kick),
        ("free", motion.free_kick),
        ("penalty", motion.penalty_kick),
    ] {
        assert_eq!(value, 0, "{label} stores 0 for a drawn 1");
    }
    assert_eq!(motion.goal_celebration_1, 1, "a celebration stores 1");
    assert_eq!(motion.goal_celebration_2, 1, "a celebration stores 1");
    assert_eq!(motion.dribbling, Some(0), "the dribbling motion is left");
}

// The physique scale: a `Signed` key shows `stored - limit` and stores
// `shown + limit` (limit 7). Stored 12 draws 5; typing 3 stores 10.
#[test]
fn a_physique_field_shows_stored_minus_limit_and_stores_shown_plus_it() {
    let path = fixture(PesVersion::Pes21, "physique_scale");
    // A stored value off the neutral 7, so `- limit` and `/ limit` differ.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70101).unwrap().appearance.neck_length = 12;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let neck_length = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .neck_length
    };
    assert_eq!(neck_length(&view), 12, "premise: stored 12");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Neck length")
    });
    let neck = right_of_label(&nodes, "Neck length", Role::SpinButton)
        .first()
        .copied()
        .expect("the Neck length control");
    assert_eq!(neck.value(), Some("5"), "stored 12 shows 5");
    click(&mut window, neck, &mut view);
    window.frame(vec![egui::Event::Text("3".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(neck_length(&view), 10, "typed 3 stores 3 + 7");
}

// The physique scale's arrow step on the same ±7 range: an ArrowDown
// takes the shown value down one and an ArrowUp puts it back.
// SE-GUI-57
#[test]
fn a_physique_fields_arrow_press_steps_the_shown_value_by_one() {
    let path = fixture(PesVersion::Pes21, "physique_arrows");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(70101).unwrap().appearance.neck_length = 12;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let neck_length = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .neck_length
    };
    assert_eq!(neck_length(&view), 12, "premise: stored 12");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Neck length")
    });
    let neck = right_of_label(&nodes, "Neck length", Role::SpinButton)
        .first()
        .copied()
        .expect("the Neck length control");
    assert_eq!(neck.value(), Some("5"), "stored 12 shows 5");
    click(&mut window, neck, &mut view);
    // The settle frame lets the field's edit install its key filter,
    // which keeps the arrows for itself.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        window.ctx.egui_wants_keyboard_input(),
        "premise: the Neck length field holds the keyboard"
    );
    window.frame(
        vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(neck_length(&view), 11, "one ArrowDown stores 4 + 7");
    window.frame(
        vec![key(egui::Key::ArrowUp, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(neck_length(&view), 12, "one ArrowUp stores 5 + 7 again");
}

// A palette swatch click writes its index as one undoable edit.
#[test]
fn a_swatch_click_stores_its_index() {
    let path = fixture(PesVersion::Pes21, "appearance_swatch");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let skin_of = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .ingame_face
            .get(IngameFaceField::SkinColor)
            .unwrap()
    };
    assert_eq!(skin_of(&view), 1, "premise: skin is light (1)");

    // The swatch sits below the fold under the player header: the click
    // goes through its AccessKit action (a pointer click lands only
    // inside the scroll's clip).
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (swatch, _) = nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ColorWell && node.label() == Some("Skin Brown"))
        .expect("the brown swatch");
    action_click(&mut window, &mut view, *swatch);

    assert_eq!(skin_of(&view), 5, "brown stores 5");
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(skin_of(&view), 1, "the undo restores it");
}

// The motion fields' scales (`motion_number`): a 1-based motion shows
// `stored + 1` and its range ends at the version's shown top (a typed value
// past it clamps there), storing `shown - 1`; a celebration shows as stored.
#[test]
fn a_one_based_motion_shows_one_above_stored_within_the_measured_top() {
    let path = fixture(PesVersion::Pes21, "motion_one_based");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    // Taller than 700 so the motion rows stay inside the scroll viewport
    // for the click and typing below (the physique cap lengthened the
    // section).
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    open_appearance(&mut window, &mut view);
    let motion_of = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .motion
            .clone()
    };
    let stored = motion_of(&view).free_kick;

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let free = right_of_label(&nodes, "Free kick", Role::SpinButton)
        .first()
        .copied()
        .expect("the Free kick control");
    assert_eq!(
        free.value(),
        Some((stored + 1).to_string()).as_deref(),
        "a 1-based motion shows stored + 1"
    );
    let celebration = right_of_label(&nodes, "Goal celebration 1", Role::SpinButton)
        .first()
        .copied()
        .expect("the Goal celebration 1 control");
    assert_eq!(
        celebration.value(),
        Some(motion_of(&view).goal_celebration_1.to_string()).as_deref(),
        "a celebration shows as stored"
    );

    // Typing 7 stores 6; typing past the shown top clamps to it (PES 21's
    // free-kick top 19, shown 20) and stores 19.
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Free kick")
    });
    let free = right_of_label(&nodes, "Free kick", Role::SpinButton)
        .first()
        .copied()
        .expect("the Free kick control");
    click(&mut window, free, &mut view);
    window.frame(vec![egui::Event::Text("7".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(motion_of(&view).free_kick, 6, "typed 7 stores 6");
    click(&mut window, free, &mut view);
    window.frame(vec![egui::Event::Text("99".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        motion_of(&view).free_kick,
        19,
        "past the shown top it stops at 20, stored 19"
    );
}

// A combo pick stores the option's index (`combo`'s `picked != stored`
// write): Sleeves' "Long" is index 2, one undo entry.
#[test]
fn a_combo_pick_stores_the_options_index_as_one_undo_entry() {
    let path = fixture(PesVersion::Pes21, "combo_sleeves");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let sleeves = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .sleeves
    };
    assert_ne!(sleeves(&view), 2, "premise: not Long");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Sleeves")
    });
    let combo = right_of_label(&nodes, "Sleeves", Role::ComboBox)
        .first()
        .copied()
        .expect("the Sleeves combo");
    click(&mut window, combo, &mut view);
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (item, _) = nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Long"))
        .expect("the Long option");
    action_click(&mut window, &mut view, *item);

    assert_eq!(sleeves(&view), 2, "Long stores 2");
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
}

// The Outfielder gloves dropdown lists `Off` and `Worn in winter` over
// the face run's PlayerGloves: a stored 0 reads Off, any non-zero Worn
// in winter; picking Worn in winter writes 1, one undo entry, and the
// unsaved-changes table's row reads `Outfielder gloves`, Off to Worn in
// winter.
// SE-GUI-84
#[test]
fn the_outfielder_gloves_dropdown_writes_the_runs_flag() {
    let path = fixture(PesVersion::Pes21, "outfielder_gloves");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for (id, gloves) in [(70101u32, 0u8), (70102, 1)] {
        file.player_mut(id)
            .unwrap()
            .appearance
            .ingame_face
            .set(IngameFaceField::PlayerGloves, gloves)
            .unwrap();
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let gloves = |view: &SaveView| {
        player_entry(view, 70101)
            .appearance
            .ingame_face
            .get(IngameFaceField::PlayerGloves)
            .unwrap()
    };
    assert_eq!(gloves(&view), 0, "premise: 70101's run holds 0");
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_appearance(&mut window, &mut view);

    // The dropdown lists the two readings; 70102's stored 1 shows Worn
    // in winter (the flag's reading, not its number).
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo = right_of_label(&nodes, "Outfielder gloves", Role::ComboBox)
        .first()
        .copied()
        .expect("the Outfielder gloves dropdown");
    click(&mut window, combo, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for option in ["Off", "Worn in winter"] {
        assert!(
            pairs.iter().any(|(_, node)| node.label() == Some(option)),
            "{option} is listed"
        );
    }
    let (winter, _) = pairs
        .iter()
        .find(|(_, node)| node.label() == Some("Worn in winter"))
        .expect("the Worn in winter item");
    action_click(&mut window, &mut view, *winter);

    assert_eq!(gloves(&view), 1, "Worn in winter writes 1");
    // The unsaved-changes table's row, the view's own words.
    let rows = crate::view::prompt::rows(view.session.as_ref().unwrap()).unwrap();
    let row = rows
        .iter()
        .find(|row| row.cells.term.label == "Outfielder gloves")
        .expect("the gloves row");
    assert_eq!(
        (row.cells.term.old.as_str(), row.cells.term.new.as_str()),
        ("Off", "Worn in winter"),
        "the row's values"
    );
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(gloves(&view), 0, "the undo restores 0");

    // 70102's stored 1 draws Worn in winter, the flag's reading.
    view.selected = Some(Selection::Player(701, 1));
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo = right_of_label(&nodes, "Outfielder gloves", Role::ComboBox)
        .first()
        .copied()
        .expect("the Outfielder gloves dropdown");
    assert_eq!(combo.value(), Some("Worn in winter"), "a stored non-zero");
}

/// The swatches of the Skin row (`Role::ColorWell`, labeled "Skin …"),
/// in x order.
fn skin_swatches(nodes: &[accesskit::Node]) -> Vec<&accesskit::Node> {
    let mut swatches: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::ColorWell
                && node.label().is_some_and(|label| label.starts_with("Skin "))
        })
        .collect();
    swatches.sort_by(|a, b| {
        a.bounds()
            .expect("bounds")
            .x0
            .partial_cmp(&b.bounds().expect("bounds").x0)
            .expect("ordered bounds")
    });
    swatches
}

/// A Label node with `value` on `row`'s y (within four points).
fn label_on_row<'a>(
    nodes: &'a [accesskit::Node],
    row: &accesskit::Node,
    value: &str,
) -> Option<&'a accesskit::Node> {
    let y = row.bounds().expect("the row's bounds").y0;
    nodes.iter().find(|node| {
        node.role() == Role::Label
            && node.value() == Some(value)
            && node.bounds().is_some_and(|b| (b.y0 - y).abs() < 4.0)
    })
}

// The Skin palette draws the skin colours the version has: on PES 21 the
// six (White it lacks stays out, Custom too), on PES 20 the seven (White
// among them, Custom still out), on PES 17 the whole palette; the held
// index's swatch alone reports selected and is outlined; a stored value outside the drawn
// entries, below the first or past the top, draws its number after the
// swatches.
#[test]
fn the_skin_palette_draws_its_entries_held_swatch_and_the_number_of_one_it_lacks() {
    let path = fixture(PesVersion::Pes21, "palette_skin");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let mut view = SaveView::new();
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    // One below the first entry, the first, the last and one past it: a
    // PES 21 save can hold each.
    for (stored, held) in [
        (0, None),
        (1, Some("Skin Light")),
        (6, Some("Skin Black")),
        (7, None),
    ] {
        file.player_mut(70101)
            .unwrap()
            .appearance
            .ingame_face
            .set(IngameFaceField::SkinColor, stored)
            .unwrap();
        file.save(&path).unwrap();
        view.open(&path);
        open_appearance(&mut window, &mut view);
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let swatches = skin_swatches(&nodes);
        assert_eq!(swatches.len(), 6, "PES 21 draws entries 1 to 6");
        // The first swatch drawn is the stored 1's, in name and in colour.
        assert_eq!(swatches[0].label(), Some("Skin Light"));
        assert_eq!(
            fill_at(&shapes, swatches[0].bounds().expect("bounds")),
            Some(egui::Color32::from_rgb(0xE8, 0xBF, 0xA0)),
            "Light's colour, not White's"
        );
        for absent in ["Skin White", "Skin Custom"] {
            assert!(
                !swatches.iter().any(|sw| sw.label() == Some(absent)),
                "no {absent} swatch on PES 21"
            );
        }
        let selected: Vec<Option<&str>> = swatches
            .iter()
            .filter(|sw| sw.toggled() == Some(accesskit::Toggled::True))
            .map(|sw| sw.label())
            .collect();
        assert_eq!(
            selected,
            Vec::from_iter(held.map(Some)),
            "the swatch {stored} holds"
        );
        // The outline stands a point outside the swatch it marks.
        let outline = egui::Stroke::new(
            1.0,
            window.ctx.global_style().visuals.selection.stroke.color,
        );
        let outlined: Vec<Option<&str>> = swatches
            .iter()
            .filter(|sw| {
                let swatch = sw.bounds().expect("bounds");
                let edge = accesskit::Rect {
                    x0: swatch.x0 - 1.0,
                    y0: swatch.y0 - 1.0,
                    x1: swatch.x1 + 1.0,
                    y1: swatch.y1 + 1.0,
                };
                strokes_over(&shapes, edge) == [outline]
            })
            .map(|sw| sw.label())
            .collect();
        assert_eq!(outlined, selected, "the outlined swatch on {stored}");
        // Every swatch has its own edge, the held one's under its outline.
        let edge = studio_core::theme::palette(&window.ctx.global_style().visuals).swatch_edge;
        for swatch in &swatches {
            assert_eq!(
                strokes_over(&shapes, swatch.bounds().expect("bounds")),
                [egui::Stroke::new(1.0, edge)],
                "{:?}'s edge on {stored}",
                swatch.label()
            );
        }
        let number = label_on_row(&nodes, swatches[0], &stored.to_string());
        assert_eq!(
            number.is_some(),
            held.is_none(),
            "{stored}'s number draws only where no swatch is its own"
        );
        // The number stands the view's item gap after the last swatch, not
        // the 2 points the swatches stand apart.
        if let Some(number) = number {
            let gap =
                number.bounds().expect("bounds").x0 - swatches[5].bounds().expect("bounds").x1;
            let item_gap = f64::from(window.ctx.global_style().spacing.item_spacing.x);
            assert!(
                (gap - item_gap).abs() <= 0.25,
                "{stored}'s number {gap} after the last swatch, not {item_gap}"
            );
        }
    }

    // PES 20 keeps White, and pre-Fox draws the whole palette, Custom included.
    for (version, name, count, kept) in [
        (PesVersion::Pes20, "palette_skin_20", 7, "Skin White"),
        (PesVersion::Pes17, "palette_skin_17", 8, "Skin Custom"),
    ] {
        let mut view = SaveView::new();
        view.open(&fixture(version, name));
        view.aesthetics_from_exports = true;
        view.edit_aesthetics = true;
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        open_appearance(&mut window, &mut view);
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let swatches = skin_swatches(&nodes);
        assert_eq!(swatches.len(), count, "{version:?}'s swatches");
        assert!(
            swatches.iter().any(|sw| sw.label() == Some(kept)),
            "{kept} on {version:?}"
        );
    }
}

// `Palette::shown` names a stored value the palette draws and shows its
// number for one it does not: PES 21's skin runs from Light to Black, so a
// stored 0 draws "0" and a 7 draws "7"; PES 20's 0 is "White".
#[test]
fn a_palette_shows_a_value_it_does_not_draw_as_its_number() {
    let palette = |version| {
        crate::view::appearance::fields::palette(
            version,
            pes_savefile::settings_toml::SettingKey::SkinColor,
        )
    };
    assert_eq!(palette(PesVersion::Pes21).shown(0), "0");
    assert_eq!(palette(PesVersion::Pes21).shown(1), "Light");
    assert_eq!(palette(PesVersion::Pes21).shown(6), "Black");
    assert_eq!(palette(PesVersion::Pes21).shown(7), "7");
    assert_eq!(palette(PesVersion::Pes20).shown(0), "White");
}

// The Full Player Customization group says that nothing interferes with
// what the player wears, and says it only then: a finding stands in the
// line's place.
#[test]
fn the_fpc_group_says_no_interference_only_without_a_finding() {
    for (gloves, finds) in [(0, false), (1, true)] {
        let path = fixture_player(PesVersion::Pes21, "fpc_no_interference", |player| {
            player.appearance.gloves_id = 0;
            let face = &mut player.appearance.ingame_face;
            face.set(IngameFaceField::PlayerGloves, gloves).unwrap();
        });
        let (mut view, mut window) = unlocked_appearance(&path);
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let group = group_frame(&window, &nodes, &shapes, "Full Player Customization");
        let says = |text: &str| {
            nodes.iter().any(|node| {
                node.value().is_some_and(|value| value.contains(text))
                    && group.contains(centre(node))
            })
        };
        assert_eq!(
            [
                says("Outfielder gloves is Worn in winter"),
                says("No interference found.")
            ],
            [finds, !finds],
            "the finding and the line, Outfielder gloves at {gloves}"
        );
    }
}

// The strip and motion grids break a row after the draft's cells (three
// for the strip, two for the motion): the first row's controls share one
// top, the next cell starts the row below.
#[test]
fn the_strip_and_motion_grids_break_after_the_plans_cells() {
    let path = fixture(PesVersion::Pes21, "grid_wraps");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_appearance(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let y = |label: &str| control_right_of(&nodes, label).bounds().expect("bounds").y0;

    let first = y("Boots ID");
    for label in ["Sleeves", "Inners"] {
        assert!((y(label) - first).abs() < 1.0, "{label} on the first row");
    }
    assert!(
        y("Gloves ID") > first + 5.0,
        "Gloves ID opens the second row"
    );

    let first = y("Hunching (dribbling)");
    assert!(
        (y("Hunching (running)") - first).abs() < 1.0,
        "Hunching (running) on the first row"
    );
    assert!(
        y("Arm movement (dribbling)") > first + 5.0,
        "Arm movement (dribbling) wraps below"
    );
}

// The four strip colours are dropdowns of the colours' names — the
// gloves' and the spectacles' list White to Turquoise — and no swatch of
// theirs remains; skin and iris keep their swatch rows in Colors.
// SE-GUI-84
#[test]
fn the_strip_colours_are_dropdowns_and_the_swatch_rows_stay_in_colors() {
    let path = fixture(PesVersion::Pes21, "strip_colour_dropdowns");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_appearance(&mut window, &mut view);

    for label in ["Gloves color", "Spectacles color"] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let combo = right_of_label(&nodes, label, Role::ComboBox)
            .first()
            .copied()
            .unwrap_or_else(|| panic!("the {label} dropdown"));
        click(&mut window, combo, &mut view);
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        for name in [
            "White",
            "Black",
            "Red",
            "Blue",
            "Yellow",
            "Green",
            "Pink",
            "Turquoise",
        ] {
            assert!(
                pairs.iter().any(|(_, node)| node.label() == Some(name)),
                "{label} lists {name}"
            );
        }
        window.frame(
            vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for prefix in ["Gloves color", "Spectacles color", "Wrist tape"] {
        assert!(
            !nodes.iter().any(|node| {
                node.role() == Role::ColorWell
                    && node.label().is_some_and(|label| label.starts_with(prefix))
            }),
            "no {prefix} swatch remains"
        );
    }
    for prefix in ["Skin ", "Iris "] {
        assert!(
            nodes.iter().any(|node| {
                node.role() == Role::ColorWell
                    && node.label().is_some_and(|label| label.starts_with(prefix))
            }),
            "the {prefix}swatch row stays"
        );
    }
}

// The wrist tape dropdowns list the game's four colours by name (the
// strip's own, White, Black, Beige), not the strip palette's eight: a
// pick of Beige stores 3, one undo entry.
#[test]
fn the_wrist_tape_dropdown_lists_the_four_named_colours() {
    let path = fixture(PesVersion::Pes21, "wrist_tape_dropdown");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let tape = |view: &SaveView| player_entry(view, 70101).appearance.wrist_tape_color_left;
    assert_ne!(tape(&view), 3, "premise: not Beige");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Wrist tape left")
    });
    let combo = right_of_label(&nodes, "Wrist tape left", Role::ComboBox)
        .first()
        .copied()
        .expect("the Wrist tape left dropdown");
    click(&mut window, combo, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The open list's rows are the Buttons inside the popup's `ListBox`.
    let rows = popup_rows(&pairs);
    let labels: Vec<&str> = rows
        .iter()
        .map(|(_, node)| node.label().expect("a labeled row"))
        .collect();
    assert_eq!(labels, ["Strip Colour", "White", "Black", "Beige"]);

    let (beige, _) = rows
        .iter()
        .find(|(_, node)| node.label() == Some("Beige"))
        .expect("the Beige row");
    action_click(&mut window, &mut view, *beige);
    assert_eq!(tape(&view), 3, "Beige stores 3");
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
}

// The id controls take the record's own bound (`player_max_value`, the
// codec's 14-bit field — wider than `settings.toml`'s 0 to 100 stock
// range): a compile-allocated 627 types and stores.
#[test]
fn the_boots_id_control_takes_the_records_bound() {
    let path = fixture(PesVersion::Pes21, "boots_id_627");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Boots ID")
    });
    let boots = right_of_label(&nodes, "Boots ID", Role::SpinButton)
        .first()
        .copied()
        .expect("the Boots ID control");
    click(&mut window, boots, &mut view);
    window.frame(vec![egui::Event::Text("627".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .boots_id,
        627,
        "a compile-allocated id stores"
    );
}

// Ticking Base copy sets the seven gameplay edit flags in the same edit
// (a copy's sections count as edited); unticking clears `base_copy`
// alone. On PES 18, the last version with the flag.
#[test]
fn ticking_base_copy_sets_the_seven_gameplay_flags_one_undoable_edit() {
    let path = fixture(PesVersion::Pes18, "base_copy_flags");
    // The eight cleared, so each set bit is the tick's doing.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes18)).unwrap();
    {
        let flags = &mut file.player_mut(70101).unwrap().edit_flags;
        flags.base_copy = Some(false);
        flags.abilities = false;
        flags.com_styles = false;
        flags.motion = false;
        flags.playable_positions = false;
        flags.registered_position = false;
        flags.skills = false;
        flags.playing_style = false;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    view.selected = Some(Selection::Player(701, 0));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let flags_of = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .edit_flags
            .clone()
    };
    let all_set = |view: &SaveView| {
        let flags = flags_of(view);
        flags.base_copy == Some(true)
            && flags.abilities
            && flags.com_styles
            && flags.motion
            && flags.playable_positions
            && flags.registered_position
            && flags.skills
            && flags.playing_style
    };
    assert!(!all_set(&view), "premise: the eight start cleared");
    let before = flags_of(&view);
    let base_copy_of = |view: &SaveView| flags_of(view).base_copy;
    let seven_set = |view: &SaveView| {
        let flags = flags_of(view);
        flags.abilities
            && flags.com_styles
            && flags.motion
            && flags.playable_positions
            && flags.registered_position
            && flags.skills
            && flags.playing_style
    };

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::CheckBox && node.label() == Some("Base copy")
    });
    let checkbox = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("Base copy"))
        .expect("the Base copy flag on PES 18");
    assert!(!checkbox.is_disabled(), "PES 18 holds the flag");
    click(&mut window, checkbox, &mut view);
    assert!(all_set(&view), "the tick sets base copy and the seven");

    // One undo step restores all eight.
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(flags_of(&view), before, "the undo restores all eight");

    // Ticked again, then unticked: `base_copy` alone clears.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let checkbox = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("Base copy"))
        .expect("the Base copy flag");
    click(&mut window, checkbox, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let checkbox = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("Base copy"))
        .expect("the Base copy flag");
    click(&mut window, checkbox, &mut view);
    assert_eq!(
        base_copy_of(&view),
        Some(false),
        "the untick clears base copy alone"
    );
    assert!(seven_set(&view), "the seven stay set");
}

// On a version that has no `base_copy` flag (PES 19 and on) the Base copy
// checkbox is drawn disabled in place with `PES 15 to 18 only` on hover —
// the group's gate, like the gated `-` stand-ins.
// SE-GUI-06
#[test]
fn the_base_copy_flag_is_disabled_in_place_on_pes21() {
    let path = fixture(PesVersion::Pes21, "base_copy_gated");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    view.selected = Some(Selection::Player(701, 0));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);

    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::CheckBox && node.label() == Some("Base copy")
    });
    // The group is unlocked, so a disabled box is the version gate, not
    // the lock.
    assert!(
        !right_of_label(&nodes, "Copy from ID", Role::SpinButton)[0].is_disabled(),
        "premise: the group is unlocked"
    );
    let base_copy = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("Base copy"))
        .expect("the Base copy flag on PES 21");
    assert!(base_copy.is_disabled(), "PES 21 holds no such flag");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(base_copy), "PES 15 to 18"),
        Some("PES 15 to 18 only".to_owned()),
        "the gate's hover"
    );
}

// Every edit flag's control on every version is enabled where the
// version's record stores the flag and drawn disabled, off, where it does
// not, its hover naming the versions that do. Motion is the one PES 2015
// lacks beside Base copy's own gate.
// SE-GUI-06
#[test]
fn each_edit_flag_is_enabled_where_the_version_stores_it() {
    for version in PesVersion::ALL {
        let path = fixture(version, "edit_flags_by_version");
        let (mut view, mut window) = unlocked_appearance(&path);
        let stored = pes_savefile::schema::schema_for(version).player_field_set();
        for (field, label, tooltip) in [
            (PlayerField::EditedFace, "Face", ""),
            (PlayerField::EditedHair, "Hair", ""),
            (PlayerField::EditedPhysique, "Physique", ""),
            (PlayerField::EditedStrip, "Strip", ""),
            (PlayerField::EditedMotion, "Motion", "PES 16+"),
            (PlayerField::BaseCopy, "Base copy", "PES 15 to 18 only"),
        ] {
            let nodes = scroll_into_view(&mut window, &mut view, |node| {
                node.role() == Role::CheckBox && node.label() == Some(label)
            });
            let checkbox = node_labeled(&nodes, Role::CheckBox, label);
            assert_eq!(
                checkbox.is_disabled(),
                !stored.contains(&field),
                "{version:?}: {label}"
            );
            if checkbox.is_disabled() {
                assert_shown(checkbox, label, false);
                assert_eq!(
                    tooltip_after_hover(&mut window, &mut view, centre(checkbox)).as_deref(),
                    Some(tooltip),
                    "{version:?}: {label}'s hover"
                );
            }
        }
        assert!(
            stored.contains(&PlayerField::BaseCopyId),
            "premise: {version:?} stores Copy from ID, which is always enabled"
        );
    }
}

// On PES 2015, whose record holds none of the seven gameplay flags, Base
// copy ticks itself alone: a flag the save cannot hold would leave it
// unsaved with nothing listed.
#[test]
fn base_copy_on_pes15_sets_no_flag_the_save_cannot_hold() {
    let path = fixture_player(PesVersion::Pes15, "base_copy_15", |player| {
        player.edit_flags.base_copy = Some(false);
    });
    let (mut view, mut window) = unlocked_appearance(&path);
    let before = player_entry(&view, 70101).edit_flags;
    click_flag(&mut window, &mut view, "Base copy", false);
    let mut expected = before.clone();
    expected.base_copy = Some(true);
    assert_eq!(player_entry(&view, 70101).edit_flags, expected);

    click_flag(&mut window, &mut view, "Base copy", true);
    assert_eq!(player_entry(&view, 70101).edit_flags, before);
    assert!(!view.is_dirty(), "the untick leaves nothing unsaved");
}

// The Appearance controls' shared drives: a fixture with `edit` already on
// player 70101, the unlocked screen, and the save's readback.
fn fixture_player(version: PesVersion, test: &str, edit: impl FnOnce(&mut PlayerEntry)) -> PathBuf {
    let path = crate::test_support::scratch(test).join("EDIT00000000");
    let mut file = EditFile::from_bytes(&fixture_save(version)).expect("the fixture save reads");
    edit(file.player_mut(70101).unwrap());
    file.save(&path).unwrap();
    path
}

fn unlocked_appearance(path: &Path) -> (SaveView, Headless) {
    let mut view = SaveView::new();
    view.open(path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_appearance(&mut window, &mut view);
    (view, window)
}

fn save_reopened(path: &Path, view: &mut SaveView) -> PlayerEntry {
    assert!(save(view, &|| Vec::new()), "the save wrote");
    EditFile::load(path).unwrap().player(70101).unwrap().clone()
}

fn pick_combo(window: &mut Headless, view: &mut SaveView, label: &str, shown: &str, option: &str) {
    let nodes = scroll_into_view(window, view, |node| {
        node.role() == Role::Label && node.value() == Some(label)
    });
    let combo = right_of_label(&nodes, label, Role::ComboBox)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("the {label} combo"));
    assert_eq!(combo.value(), Some(shown), "{label} shows its start");
    click(window, combo, view);
    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (item, _) = nodes
        .iter()
        .find(|(_, node)| node.label() == Some(option))
        .unwrap_or_else(|| panic!("the {option} option of {label}"));
    action_click(window, view, *item);
}

fn type_right_of_label(
    window: &mut Headless,
    view: &mut SaveView,
    label: &str,
    shown: &str,
    text: &str,
) {
    let nodes = scroll_into_view(window, view, |node| {
        node.role() == Role::Label && node.value() == Some(label)
    });
    let field = right_of_label(&nodes, label, Role::SpinButton)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("the {label} field"));
    assert_eq!(field.value(), Some(shown), "{label} shows its start");
    type_number(window, view, field, text);
}

/// The checkbox's shown state is the fixture's stored `shown`: a box
/// inverted on both sides (shown `!stored`, written `!v`) fails here.
fn assert_shown(checkbox: &accesskit::Node, label: &str, shown: bool) {
    assert_eq!(
        checkbox.toggled(),
        Some(if shown {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        }),
        "{label} shows the stored value"
    );
}

fn click_flag(window: &mut Headless, view: &mut SaveView, label: &str, shown: bool) {
    let nodes = scroll_into_view(window, view, |node| {
        node.role() == Role::CheckBox && node.label() == Some(label)
    });
    let checkbox = node_labeled(&nodes, Role::CheckBox, label);
    assert_shown(checkbox, label, shown);
    click(window, checkbox, view);
}

fn click_strip_checkbox(window: &mut Headless, view: &mut SaveView, label: &str, shown: bool) {
    let nodes = scroll_into_view(window, view, |node| {
        node.role() == Role::Label && node.value() == Some(label)
    });
    let checkbox = right_of_label(&nodes, label, Role::CheckBox)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("the {label} checkbox"));
    assert_shown(checkbox, label, shown);
    click(window, checkbox, view);
}

#[derive(Clone, Copy)]
enum StripValue {
    WristTaping,
    WristTapeLeft,
    WristTapeRight,
    SpectaclesStyle,
    SpectaclesColor,
    GlovesColor,
    PlayerGloves,
}

fn strip_value(entry: &PlayerEntry, value: StripValue) -> u8 {
    match value {
        StripValue::WristTaping => entry.appearance.wrist_taping,
        StripValue::WristTapeLeft => entry.appearance.wrist_tape_color_left,
        StripValue::WristTapeRight => entry.appearance.wrist_tape_color_right,
        StripValue::SpectaclesStyle => entry.appearance.spectacles_style,
        StripValue::SpectaclesColor => entry.appearance.spectacles_color,
        StripValue::GlovesColor => entry
            .appearance
            .ingame_face
            .get(IngameFaceField::PlayerGlovesColor)
            .unwrap(),
        StripValue::PlayerGloves => entry
            .appearance
            .ingame_face
            .get(IngameFaceField::PlayerGloves)
            .unwrap(),
    }
}

#[derive(Clone, Copy)]
enum StripBool {
    AnkleTaping,
    ShirttailOut,
}

fn strip_bool(entry: &PlayerEntry, value: StripBool) -> bool {
    match value {
        StripBool::AnkleTaping => entry.appearance.ankle_taping,
        StripBool::ShirttailOut => entry.appearance.untucked,
    }
}

#[derive(Clone, Copy)]
enum EditFlag {
    Face,
    Hair,
    Physique,
    Strip,
    Motion,
}

fn edit_flag(entry: &PlayerEntry, flag: EditFlag) -> bool {
    match flag {
        EditFlag::Face => entry.edit_flags.face,
        EditFlag::Hair => entry.edit_flags.hair,
        EditFlag::Physique => entry.edit_flags.physique,
        EditFlag::Strip => entry.edit_flags.strip,
        EditFlag::Motion => entry.edit_flags.motion,
    }
}

fn set_edit_flag(entry: &mut PlayerEntry, flag: EditFlag, value: bool) {
    match flag {
        EditFlag::Face => entry.edit_flags.face = value,
        EditFlag::Hair => entry.edit_flags.hair = value,
        EditFlag::Physique => entry.edit_flags.physique = value,
        EditFlag::Strip => entry.edit_flags.strip = value,
        EditFlag::Motion => entry.edit_flags.motion = value,
    }
}

fn strip_starts(player: &mut PlayerEntry) {
    player.appearance.wrist_taping = 2;
    player.appearance.wrist_tape_color_left = 1;
    player.appearance.wrist_tape_color_right = 0;
    player.appearance.spectacles_style = 4;
    player.appearance.spectacles_color = 1;
    player.appearance.ankle_taping = false;
    player.appearance.untucked = true;
    player
        .appearance
        .ingame_face
        .set(IngameFaceField::PlayerGloves, 1)
        .unwrap();
    player
        .appearance
        .ingame_face
        .set(IngameFaceField::PlayerGlovesColor, 2)
        .unwrap();
}

// The strip's dropdowns write their own fields and leave the cell beside
// them: Wrist taping, Wrist tape right, Gloves color, Spectacles,
// Spectacles color and Outfielder gloves' Off.
#[test]
fn the_strip_combos_write_their_fields_and_leave_their_neighbours() {
    let cases = [
        (
            StripValue::WristTaping,
            StripValue::WristTapeLeft,
            "Wrist taping",
            "Left",
            "Both",
            3,
        ),
        (
            StripValue::WristTapeRight,
            StripValue::WristTapeLeft,
            "Wrist tape right",
            "Strip Colour",
            "Beige",
            3,
        ),
        (
            StripValue::GlovesColor,
            StripValue::PlayerGloves,
            "Gloves color",
            "Red",
            "Turquoise",
            7,
        ),
        (
            StripValue::SpectaclesStyle,
            StripValue::SpectaclesColor,
            "Spectacles",
            "Oval rimless",
            "Round full frame",
            7,
        ),
        (
            StripValue::SpectaclesColor,
            StripValue::SpectaclesStyle,
            "Spectacles color",
            "Black",
            "Turquoise",
            7,
        ),
        (
            StripValue::PlayerGloves,
            StripValue::GlovesColor,
            "Outfielder gloves",
            "Worn in winter",
            "Off",
            0,
        ),
    ];
    for (read, neighbour, label, shown, option, expected) in cases {
        let path = fixture_player(PesVersion::Pes21, "appearance_combo", strip_starts);
        let (mut view, mut window) = unlocked_appearance(&path);
        let before = player_entry(&view, 70101);

        pick_combo(&mut window, &mut view, label, shown, option);

        let after = save_reopened(&path, &mut view);
        assert_eq!(
            strip_value(&after, read),
            expected,
            "{label} writes {expected}"
        );
        assert_eq!(
            strip_value(&after, neighbour),
            strip_value(&before, neighbour),
            "{label}'s neighbour stays"
        );
    }
}

// The strip's two bare checkboxes write their own flags: Ankle taping and
// Shirttail out.
#[test]
fn the_strip_checkboxes_write_their_fields_and_leave_their_neighbours() {
    let cases = [
        (
            StripBool::AnkleTaping,
            StripValue::GlovesColor,
            "Ankle taping",
        ),
        (
            StripBool::ShirttailOut,
            StripValue::SpectaclesColor,
            "Shirttail out",
        ),
    ];
    for (read, neighbour, label) in cases {
        let path = fixture_player(PesVersion::Pes21, "appearance_strip_box", strip_starts);
        let (mut view, mut window) = unlocked_appearance(&path);
        let before = player_entry(&view, 70101);

        click_strip_checkbox(&mut window, &mut view, label, strip_bool(&before, read));

        let after = save_reopened(&path, &mut view);
        assert_eq!(
            strip_bool(&after, read),
            !strip_bool(&before, read),
            "{label} toggles"
        );
        assert_eq!(
            strip_value(&after, neighbour),
            strip_value(&before, neighbour),
            "{label}'s neighbour stays"
        );
    }
}

// The strip's ID boxes, Copy from ID and the dribbling motion write their
// own fields and leave the control beside them.
#[test]
fn the_number_controls_write_their_fields_and_leave_their_neighbours() {
    let path = fixture_player(PesVersion::Pes21, "appearance_gloves_id", |player| {
        player.appearance.gloves_id = 10;
        player.appearance.boots_id = 20;
    });
    let (mut view, mut window) = unlocked_appearance(&path);
    let before = player_entry(&view, 70101);
    type_right_of_label(&mut window, &mut view, "Gloves ID", "10", "12");
    let after = save_reopened(&path, &mut view);
    assert_eq!(after.appearance.gloves_id, 12, "Gloves ID writes 12");
    assert_eq!(
        after.appearance.boots_id, before.appearance.boots_id,
        "Boots ID stays"
    );

    // PES 18, the last version whose record stores the Base copy flag.
    let path = fixture_player(PesVersion::Pes18, "appearance_copy_from", |player| {
        player.appearance.base_copy_id = 70103;
        player.edit_flags.base_copy = Some(false);
    });
    let (mut view, mut window) = unlocked_appearance(&path);
    // The readback reads player 70101, team 701's first slot: the screen edits him.
    view.selected = Some(Selection::Player(701, 0));
    let before = player_entry(&view, 70101);
    type_right_of_label(&mut window, &mut view, "Copy from ID", "70103", "70102");
    let after = save_reopened(&path, &mut view);
    assert_eq!(
        after.appearance.base_copy_id, 70102,
        "Copy from ID writes 70102"
    );
    assert_eq!(
        after.edit_flags.base_copy, before.edit_flags.base_copy,
        "the Base copy flag stays"
    );

    let path = fixture_player(PesVersion::Pes21, "appearance_dribbling", |player| {
        player.motion.dribbling = Some(0);
        player.motion.penalty_kick = 4;
    });
    let (mut view, mut window) = unlocked_appearance(&path);
    let before = player_entry(&view, 70101);
    // Shown from 1: stored 0 draws 1.
    type_right_of_label(&mut window, &mut view, "Dribbling motion", "1", "3");
    let after = save_reopened(&path, &mut view);
    assert_eq!(after.motion.dribbling, Some(2), "shown 3 stores 2");
    assert_eq!(
        after.motion.penalty_kick, before.motion.penalty_kick,
        "Penalty kick stays"
    );
}

fn flag_starts(player: &mut PlayerEntry) {
    player.edit_flags.face = false;
    player.edit_flags.hair = true;
    player.edit_flags.physique = false;
    player.edit_flags.strip = true;
    player.edit_flags.motion = false;
}

// The edit flags' five checkboxes a version without Base copy shows write
// their own flags and leave every other flag as it was.
#[test]
fn the_edit_flag_checkboxes_write_their_flags_and_leave_their_neighbours() {
    let cases = [
        (EditFlag::Face, "Face"),
        (EditFlag::Hair, "Hair"),
        (EditFlag::Physique, "Physique"),
        (EditFlag::Strip, "Strip"),
        (EditFlag::Motion, "Motion"),
    ];
    for (flag, label) in cases {
        let path = fixture_player(PesVersion::Pes21, "appearance_flag", flag_starts);
        let (mut view, mut window) = unlocked_appearance(&path);
        let before = player_entry(&view, 70101);

        click_flag(&mut window, &mut view, label, edit_flag(&before, flag));

        let after = save_reopened(&path, &mut view);
        let mut expected = before.clone();
        set_edit_flag(&mut expected, flag, !edit_flag(&before, flag));
        assert_eq!(
            after.edit_flags, expected.edit_flags,
            "{label} toggles alone"
        );
    }
}

// Quick presses of one checkbox, within the undo's merge pause, are an
// undo step each, a tick and an untick alike: a run kept across them
// would merge a press into the one before, and Undo could not take back
// the last press alone.
#[test]
fn quick_presses_of_a_checkbox_are_an_undo_step_each() {
    let path = fixture_player(PesVersion::Pes21, "appearance_flag_twice", flag_starts);
    let (mut view, mut window) = unlocked_appearance(&path);
    let face = |view: &SaveView| player_entry(view, 70101).edit_flags.face;

    for shown in [false, true, false] {
        click_flag(&mut window, &mut view, "Face", shown);
    }
    assert!(face(&view), "premise: three presses leave Face on");

    for (step, expected) in [false, true, false].into_iter().enumerate() {
        ctrl_z(&mut window, &mut view);
        assert_eq!(
            face(&view),
            expected,
            "Undo {} takes back one press",
            step + 1
        );
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "three presses, three undo steps"
    );
}

// An Iris swatch click writes its index and leaves the Skin row's colour
// alone, the swatch drive `a_swatch_click_stores_its_index` covers for Skin.
#[test]
fn an_iris_swatch_click_stores_its_index_and_leaves_the_skin() {
    let path = fixture_player(PesVersion::Pes21, "appearance_iris", |player| {
        player
            .appearance
            .ingame_face
            .set(IngameFaceField::SkinColor, 1)
            .unwrap();
        player
            .appearance
            .ingame_face
            .set(IngameFaceField::IrisColor, 0)
            .unwrap();
    });
    let (mut view, mut window) = unlocked_appearance(&path);
    let before = player_entry(&view, 70101);

    let (_, nodes, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (swatch, _) = nodes
        .iter()
        .find(|(_, node)| node.role() == Role::ColorWell && node.label() == Some("Iris Blue"))
        .expect("the Iris Blue swatch");
    action_click(&mut window, &mut view, *swatch);

    let after = save_reopened(&path, &mut view);
    assert_eq!(
        after
            .appearance
            .ingame_face
            .get(IngameFaceField::IrisColor)
            .unwrap(),
        7,
        "Iris Blue stores 7"
    );
    assert_eq!(
        after
            .appearance
            .ingame_face
            .get(IngameFaceField::SkinColor)
            .unwrap(),
        before
            .appearance
            .ingame_face
            .get(IngameFaceField::SkinColor)
            .unwrap(),
        "Skin stays"
    );
}

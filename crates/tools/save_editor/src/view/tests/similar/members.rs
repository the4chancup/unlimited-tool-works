use super::*;

// A Ctrl+click adding a row to the group draws the new group's locks in
// the click's own frame: Height, which only the new member differs on, is
// already locked. The selected row stays the group's first, so this is
// the frame the members' second resolve, after the list, must reach (a
// click that selects another player draws new widget ids, and egui
// redraws that frame from the start).
#[test]
fn a_ctrl_click_adding_a_member_draws_the_new_groups_locks() {
    // 72217's Height written off the clones' shared 180.
    let path = fixture(PesVersion::Pes21, "similar_members_ctrl_click");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(72217).unwrap().basic.height = 185;
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    view.group = vec![(GD, 9), (GD, 11)];
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    for (slot, id) in [(9, 72210), (11, 72212), (16, 72217)] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(GD, slot),
            Some(id),
            "premise: slot {slot} holds player {id}"
        );
    }
    assert_eq!(
        player_entry(&view, 72210).basic.height,
        player_entry(&view, 72212).basic.height,
        "premise: the group shares Height"
    );
    assert_ne!(
        player_entry(&view, 72217).basic.height,
        player_entry(&view, 72210).basic.height,
        "premise: 72217's Height differs"
    );

    let nodes = draw(&mut window, &mut view);
    assert_editable(&nodes, "Height", "180");
    // A Ctrl+click on 17's row: the press frame with `command` held,
    // then the release frame the toggle lands in — its own nodes.
    let at = centre(row_at(&nodes, "17 "));
    window.frame(
        [egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)]
            .into_iter()
            .chain(pointer_at_with(at, true, egui::Modifiers::COMMAND))
            .collect(),
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let (_, nodes, _) = window.frame(pointer_at_with(at, false, egui::Modifiers::COMMAND), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(view.group.len(), 3, "premise: 17 joined the group");
    assert_locked(&nodes, "Height");
}

// A selection moved onto a team row — Up from the team's first player,
// or a team picked in the selector above the quick actions — draws Make
// Gold disabled in the move's own frame: the actions draw before the
// members' after-list resolve, so they resolve the members again first.
// SE-GUI-37
#[test]
fn a_selection_moved_onto_a_team_row_disables_make_in_its_frame() {
    let (mut view, mut window) = gd_view("similar_members_team_row", 0);
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 0)),
        "premise: /gd/'s first player selected"
    );

    // Up lands the selection on the team row: the frame's own nodes.
    let (_, nodes, _) = window.frame(
        vec![key(egui::Key::ArrowUp, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        view.selected,
        Some(Selection::Team(GD)),
        "premise: Up landed on the team row"
    );
    assert!(
        node_labeled(&nodes, Role::Button, "Make Gold").is_disabled(),
        "Make Gold disabled in the frame Up moved the selection"
    );

    // A player selected again, then a team picked in the selector: the
    // pick's own frame moves the selection to the team's row.
    view.selected = Some(Selection::Player(GD, 0));
    let mut pick_frame = None;
    for _ in 0..10 {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        if let Some((item, _)) = pairs
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some("/f/"))
        {
            let (_, nodes, _) = window.frame(
                vec![egui::Event::AccessKitActionRequest(
                    accesskit::ActionRequest {
                        action: accesskit::Action::Click,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: *item,
                        data: None,
                    },
                )],
                |ui| show(ui, &mut view, &|| Vec::new()),
            );
            pick_frame = Some(nodes);
            break;
        }
        let combo = pairs
            .iter()
            .map(|(_, node)| node)
            .find(|node| {
                node.role() == Role::ComboBox
                    && node.bounds().is_some_and(|bounds| bounds.x1 < 300.0)
            })
            .expect("the list's team selector");
        click(&mut window, combo, &mut view);
    }
    let nodes = pick_frame.expect("the selector's pick frame");
    assert_eq!(
        view.selected,
        Some(Selection::Team(718)),
        "premise: the pick landed on /f/'s team row"
    );
    assert!(
        node_labeled(&nodes, Role::Button, "Make Gold").is_disabled(),
        "Make Gold disabled in the frame the pick moved the selection"
    );
}

// The kept locks key on the session's revision too: a member's Height
// typed before the group formed is undone while it stands — the members
// do not move, so the revision is what recomputes them — and the next
// frame draws Height editable at the shared value.
// SE-GUI-92
#[test]
fn an_undo_recomputes_the_kept_locks_under_a_standing_group() {
    let (mut view, mut window) = gd_view("similar_locks_undo", 16);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(GD, 16),
        Some(72217),
        "premise: place 17 holds 72217"
    );
    let nodes = draw(&mut window, &mut view);
    type_number(
        &mut window,
        &mut view,
        control_right_of(&nodes, "Height"),
        "185",
    );
    assert_eq!(
        player_entry(&view, 72217).basic.height,
        185,
        "premise: the typed Height landed"
    );

    select_gd_group(&mut view);
    let nodes = draw(&mut window, &mut view);
    assert_locked(&nodes, "Height");

    ctrl_z(&mut window, &mut view);
    assert_eq!(
        player_entry(&view, 72217).basic.height,
        player_entry(&view, 72210).basic.height,
        "premise: the undo put Height back to the shared value"
    );
    assert!(
        group_on(view.selected, &view.group),
        "premise: the group stands"
    );
    let nodes = draw(&mut window, &mut view);
    assert_editable(&nodes, "Height", "180");
}

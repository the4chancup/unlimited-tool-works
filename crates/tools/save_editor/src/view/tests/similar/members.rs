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

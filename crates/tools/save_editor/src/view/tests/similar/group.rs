use super::*;

// Ctrl+click on a player row adds it to the selection or takes it out:
// the selected one first, then the clicked rows. Taking out the group's
// first row selects the next one; a plain click ends the group. Select
// all similar's clause of SE-GUI-93 is
// `the_button_is_disabled_under_a_group_or_a_team_row`'s.
// SE-GUI-93
#[test]
fn ctrl_click_builds_the_group_and_a_plain_click_ends_it() {
    let (mut view, mut window) = gd_view("similar_93", 9);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(GD, 11),
        Some(72212),
        "premise: slot 12 holds player 72212"
    );
    let nodes = draw(&mut window, &mut view);

    // Ctrl+click player 12: rows 10 and 12 report selected, the view is
    // titled `2 players`.
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(selected_places(&nodes), ["10", "12"], "the group's rows");
    assert_eq!(heading(&nodes), Some("2 players"));
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 9)),
        "the group's first row stays selected"
    );
    // Both group rows paint the selection fill, the neighbouring player
    // rows none.
    let selection = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .selection
        .bg_fill;
    let filled = |node: &accesskit::Node| {
        let at = centre(node);
        shapes.iter().any(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(shape) if shape.fill == selection && shape.rect.contains(at)
            )
        })
    };
    for place in ["10 ", "12 "] {
        assert!(filled(row_at(&nodes, place)), "{place} filled");
    }
    for place in ["11 ", "13 "] {
        assert!(!filled(row_at(&nodes, place)), "{place} unfilled");
    }

    // Ctrl+click the group's first row: player 12 alone is selected,
    // his own view shown.
    ctrl_click(&mut window, row_at(&nodes, "10 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["12"], "12 alone selected");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 11)),
        "the next entry became the selection"
    );
    assert_eq!(heading(&nodes), Some(own_heading(&view, 11).as_str()));

    // Ctrl+click 13 then a plain click on 19: 19 alone is selected.
    ctrl_click(&mut window, row_at(&nodes, "13 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["12", "13"],
        "premise: the group re-formed"
    );
    click(&mut window, row_at(&nodes, "19 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["19"], "19 alone selected");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 18)),
        "the plain click selected 19 alone"
    );
    assert_eq!(heading(&nodes), Some(own_heading(&view, 18).as_str()));
}

// Ctrl+click takes a member out of the group wherever it sits: a middle
// one leaves the others grouped, the first leaves the rest grouped
// under the next one, selected.
#[test]
fn ctrl_click_takes_out_a_middle_member_then_the_first() {
    let (mut view, mut window) = gd_view("similar_remove", 9);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    ctrl_click(&mut window, row_at(&nodes, "13 "), &mut view);
    let nodes = ctrl_click(&mut window, row_at(&nodes, "17 "), &mut view);
    assert_eq!(
        view.group,
        [(GD, 9), (GD, 11), (GD, 12), (GD, 16)],
        "premise: 10, 12, 13 and 17 selected together"
    );

    // 12 out of the middle: 10, 13 and 17 stay grouped.
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "13", "17"], "12 out");
    assert_eq!(view.group, [(GD, 9), (GD, 12), (GD, 16)]);

    // 10, the first, out: 13 and 17 grouped under 13's row, selected.
    ctrl_click(&mut window, row_at(&nodes, "10 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["13", "17"], "10 out");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 12)),
        "the next entry became the selection"
    );
    assert_eq!(heading(&nodes), Some("2 players"));
}

// Taking out the group's first entry selects the next entry in the
// group's order, not the topmost row: 12 out of {12, 17, 10} leaves
// {17, 10} grouped under 17's row, 17 selected.
#[test]
fn taking_out_the_first_selects_the_next_group_entry() {
    let (mut view, mut window) = gd_view("similar_remove_first", 11);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "17 "), &mut view);
    ctrl_click(&mut window, row_at(&nodes, "10 "), &mut view);
    assert_eq!(
        view.group,
        [(GD, 11), (GD, 16), (GD, 9)],
        "premise: 12, 17 and 10 selected together"
    );

    // 12, the first, out: 17 and 10 stay grouped, 17 the selected row.
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 16)),
        "the next entry became the selection"
    );
    assert_eq!(view.group, [(GD, 16), (GD, 9)]);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "17"], "both rows filled");
    assert_eq!(heading(&nodes), Some("2 players"));
}

// A Ctrl+click on a row earlier than the selected one adds it after it,
// not before: the group's first entry stays the selected row.
#[test]
fn ctrl_click_on_an_earlier_row_appends_it() {
    let (mut view, mut window) = gd_view("similar_earlier", 11);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "10 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "12"], "both rows filled");
    assert_eq!(heading(&nodes), Some("2 players"));
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 11)),
        "12 still the selected row"
    );
    assert_eq!(view.group, [(GD, 11), (GD, 9)], "10 added after 12");

    // Down steps from the selected row — the group's first entry, not
    // its topmost filled row: 13 alone, the group ended.
    window.frame(
        vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["13"], "Down stepped one row");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 12)),
        "13 alone selected"
    );
    assert!(view.group.is_empty(), "the group ended");
}

// Ctrl+click toggles a row of its own team: under All teams, where two
// teams' rows can stand at one place, another team's row at a grouped
// slot joins the group instead of taking the grouped row out.
#[test]
fn ctrl_click_groups_rows_across_teams() {
    let path = fixture(PesVersion::Pes21, "similar_cross_team");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    // 701's slots 0 and 1 and 702's slot 1 renamed apart: a row's label
    // carries no team, so the names tell the rows apart.
    file.player_mut(70101).unwrap().name = "HOME".to_owned();
    file.player_mut(70102).unwrap().name = "SECOND".to_owned();
    let other_id = file.team(702).unwrap().roster[1].player_id;
    assert_ne!(other_id, 0, "premise: 702's slot 1 rosters a player");
    file.player_mut(other_id).unwrap().name = "OTHER".to_owned();
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(view.team, TeamChoice::All, "open selects All teams");
    view.selected = Some(Selection::Player(701, 0));
    // Tall enough for team 702's block to be drawn under team 701's.
    let mut window = Headless::sized(DEFAULT_PANE.x, 1100.0);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_named(&nodes, "SECOND"), &mut view);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_named(&nodes, "OTHER"), &mut view);
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "702's slot 1 joined 701's two"
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["01", "02", "02"],
        "the three rows filled"
    );

    // The same row clicked again leaves; the two of 701 stay grouped.
    ctrl_click(&mut window, row_named(&nodes, "OTHER"), &mut view);
    assert_eq!(view.group, [(701, 0), (701, 1)], "702's slot 1 out");

    // Re-formed: the first player's own team keeps the group, a member
    // on another team included, and so does All teams; 702 picked in
    // the selector — a team holding a member but not the first
    // player's — ends it.
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_named(&nodes, "OTHER"), &mut view);
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "premise: the group re-formed"
    );
    let home_name = display_name(
        &view
            .session
            .as_ref()
            .unwrap()
            .file()
            .team(701)
            .unwrap()
            .name,
    );
    pick_team(&mut window, &mut view, &home_name);
    assert_eq!(view.team, TeamChoice::Team(701), "701 picked");
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "701's pick kept the group"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "the selection unmoved"
    );
    pick_team(&mut window, &mut view, "All teams");
    assert_eq!(view.team, TeamChoice::All, "All teams picked");
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "All teams kept the group"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "the selection unmoved"
    );
    let team_name = display_name(
        &view
            .session
            .as_ref()
            .unwrap()
            .file()
            .team(702)
            .unwrap()
            .name,
    );
    pick_team(&mut window, &mut view, &team_name);
    assert_eq!(view.team, TeamChoice::Team(702), "702 picked");
    assert_eq!(
        view.selected,
        Some(Selection::Team(702)),
        "702's team row selected"
    );
    assert!(view.group.is_empty(), "the group ended");
}

// The last selected row's Ctrl+click does nothing (one stays
// selected); with a team row selected, or Ctrl+clicked, the click
// selects as a plain click does.
#[test]
fn ctrl_click_on_the_only_selected_row_or_on_a_team_row() {
    let (mut view, mut window) = gd_view("similar_ctrl_edges", 9);
    let nodes = draw(&mut window, &mut view);

    // Ctrl+click the only selected row: nothing changes.
    ctrl_click(&mut window, row_at(&nodes, "10 "), &mut view);
    assert_eq!(view.selected, Some(Selection::Player(GD, 9)), "unchanged");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10"], "10 alone still");

    // With the team's row selected, a Ctrl+click selects the player
    // alone.
    view.selected = Some(Selection::Team(GD));
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 11)),
        "12 alone selected"
    );

    // A Ctrl+click on the team row selects the team, as a plain click
    // does.
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, team_row(&nodes, &view, GD), &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(GD)),
        "the team row selected"
    );
}

// A plain click on the group's first row — the row `selected` already
// names — ends the group all the same (a value comparison on `selected`
// sees no move, so the click itself empties it).
#[test]
fn a_plain_click_on_the_groups_first_row_ends_it() {
    let (mut view, mut window) = gd_view("similar_first_row", 9);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["10", "12"],
        "premise: the group is on"
    );

    click(&mut window, row_at(&nodes, "10 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10"], "10 alone selected");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 9)),
        "10 stays selected"
    );
    assert_eq!(heading(&nodes), Some(own_heading(&view, 9).as_str()));
}

// Every other way of selecting ends the group: an arrow key's step, a
// team picked in the selector, the toggle's Gameplan.
#[test]
fn the_group_ends_on_the_other_ways_of_selecting() {
    // Down steps the selection to the next row, alone.
    let (mut view, mut window) = gd_view("similar_end_down", 9);
    form_group(&mut window, &mut view);
    window.frame(
        vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["11"], "Down stepped one row");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 10)),
        "the next row alone"
    );

    // A team picked in the selector selects its row, alone.
    let (mut view, mut window) = gd_view("similar_end_selector", 9);
    form_group(&mut window, &mut view);
    pick_team(&mut window, &mut view, "/f/");
    assert_eq!(
        view.selected,
        Some(Selection::Team(718)),
        "picking /f/ selected its team row"
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), Vec::<String>::new(), "none");

    // The toggle's Gameplan selects the team's row, alone.
    let (mut view, mut window) = gd_view("similar_end_gameplan", 9);
    form_group(&mut window, &mut view);
    press_segment(&mut window, &mut view, "Gameplan");
    assert_eq!(
        view.selected,
        Some(Selection::Team(GD)),
        "Gameplan selected the team's row"
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), Vec::<String>::new(), "none");
}

// Picking All teams, or the team the group's first player is on, keeps
// the group the way it keeps a lone selected player: neither moves the
// selection (`/f/` above ends it).
#[test]
fn the_selector_keeps_the_group_on_all_teams_and_the_groups_team() {
    let (mut view, mut window) = gd_view("similar_keep_pick", 9);
    form_group(&mut window, &mut view);

    // From /gd/, All teams keeps the group and its rows' fills. The
    // pick's `Nearest` scroll lands his row at the clip's bottom edge,
    // the row below it out of view: a wheel down brings both into the
    // clip before the fills are read.
    pick_team(&mut window, &mut view, "All teams");
    assert_eq!(view.team, TeamChoice::All, "All teams picked");
    draw(&mut window, &mut view);
    assert_eq!(view.group, [(GD, 9), (GD, 11)], "the group kept");
    assert_eq!(
        view.selected,
        Some(Selection::Player(GD, 9)),
        "the selection unmoved"
    );
    for _ in 0..3 {
        window.frame(
            vec![
                egui::Event::PointerMoved(egui::pos2(120.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -10.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "12"], "both rows filled");

    // From All teams, /gd/ keeps them the same way.
    pick_team(&mut window, &mut view, "/gd/");
    assert_eq!(view.team, TeamChoice::Team(GD), "/gd/ picked");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(view.group, [(GD, 9), (GD, 11)], "the group kept");
    assert_eq!(selected_places(&nodes), ["10", "12"], "both rows filled");
}

// A category pick under a group: `4cc` holds /gd/'s team, so the group
// and its fills stay; `VGL` leaves the first player's team out, so the
// selection moves to the list's first player row and the group ends.
#[test]
fn a_category_pick_keeps_or_ends_the_group() {
    // /gd/'s group survives a pick of `4cc`.
    let (mut view, mut window) = gd_view("similar_category_keep", 9);
    assert_eq!(
        view.team_category,
        TeamCategory::All,
        "premise: the category starts at All"
    );
    form_group(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, selector_combo(nodes.iter()), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::RadioButton, "4cc"),
        &mut view,
    );
    assert_eq!(view.team_category, TeamCategory::FourCc, "4cc picked");
    assert_eq!(view.team, TeamChoice::Team(GD), "the selector kept /gd/");
    assert_eq!(view.group, [(GD, 9), (GD, 11)], "the group kept");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "12"], "both rows filled");

    // A group led by a /gd/ player with a member on a VGL team ends on
    // a pick of `VGL`: the first player's team leaves the category, so
    // the selection moves to the list's first player row.
    let (mut view, mut window) = gd_view("similar_category_end", 9);
    let file = view.session.as_ref().unwrap().file();
    let vgl = crate::session::cup::cup_teams(file)
        .find(|team| TeamCategory::Vgl.contains(team.id))
        .expect("a VGL team in the cup")
        .id;
    let member = rostered(file.team(vgl).unwrap())
        .into_iter()
        .next()
        .expect("a rostered VGL row");
    assert!(
        TeamCategory::Vgl.contains(member.0),
        "premise: the member's team is VGL's"
    );
    view.group = vec![(GD, 9), member];
    view.selected = Some(Selection::Player(GD, 9));
    let nodes = draw(&mut window, &mut view);
    assert_eq!(heading(&nodes), Some("2 players"), "premise: the group on");

    let nodes = draw(&mut window, &mut view);
    click(&mut window, selector_combo(nodes.iter()), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::RadioButton, "VGL"),
        &mut view,
    );
    assert_eq!(view.team_category, TeamCategory::Vgl, "VGL picked");
    assert!(view.group.is_empty(), "the group ended");
    let expected = selection::list(
        view.session.as_ref().unwrap().file(),
        &view.team,
        &view.filter,
        view.team_category,
    )
    .into_iter()
    .find_map(|row| match row {
        selection::ListRow::Player(row) => Some(Selection::Player(row.team_id, row.slot)),
        selection::ListRow::Team(_) => None,
    });
    assert!(expected.is_some(), "premise: the VGL list has a player row");
    assert_eq!(view.selected, expected, "the list's first player row");

    // The same pick under a filter that leaves the VGL list empty: the
    // selection has no row to move to and stays on 10, alone.
    let (mut view, mut window) = gd_view("similar_category_end_filtered", 9);
    form_group(&mut window, &mut view);
    view.filter = "/gd/".to_owned();
    let nodes = draw(&mut window, &mut view);
    assert_eq!(heading(&nodes), Some("2 players"), "premise: the group on");
    click(&mut window, selector_combo(nodes.iter()), &mut view);
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::RadioButton, "VGL"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        row_labels(&nodes),
        Vec::<String>::new(),
        "premise: no row listed"
    );
    assert_eq!(
        heading(&nodes),
        Some(own_heading(&view, 9).as_str()),
        "10 alone"
    );
}

// An undo keeps the group: the selected players stand through it, so
// the next edit still writes to all of them.
// SE-GUI-92
#[test]
fn an_undo_keeps_the_group() {
    let (mut view, mut window) = gd_view("similar_undo", 9);
    form_group(&mut window, &mut view);
    let before = player_entry(&view, 72210).basic.age;
    {
        let session = view.session.as_mut().expect("the open save");
        edit_player(session, 72210, 0, |player| {
            player.basic.age = player.basic.age.wrapping_add(1);
        });
    }
    assert!(
        view.session.as_ref().unwrap().can_undo(),
        "premise: the edit pushed an entry"
    );

    ctrl_z(&mut window, &mut view);
    assert_eq!(
        player_entry(&view, 72210).basic.age,
        before,
        "the undo put the age back"
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["10", "12"], "the group still on");
    assert_eq!(heading(&nodes), Some("2 players"));
}

// An undo or a redo of a roster move trades the players' records
// between the slots: each row of the group follows its record to the
// slot the step puts it in, so the players selected together stay
// selected, the first still the selected row.
// SE-GUI-08
#[test]
fn an_undo_or_redo_of_a_move_keeps_the_group_on_its_players() {
    let path = fixture(PesVersion::Pes21, "similar_undo_move");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    // /gd/'s slots 0, 4, 5 and 6 renamed apart: the move and its undo
    // trade their records between the slots, and the names tell the
    // rows apart.
    for (slot, name) in [(0usize, "ZERO"), (4, "FOUR"), (5, "FIVE"), (6, "SIX")] {
        let id = file.team(GD).unwrap().roster[slot].player_id;
        file.player_mut(id).unwrap().name = name.to_owned();
    }
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 0));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);

    // Slot 4's record moved to slot 6 (the records at 5 and 6 shift up
    // one slot): the step the undo below takes back.
    view.session
        .as_mut()
        .expect("the save opened")
        .move_player(GD, 4, 6);
    assert!(
        view.session.as_ref().unwrap().can_undo(),
        "premise: the move pushed an entry"
    );

    // The group forms on ZERO's and FIVE's rows, FIVE's record now
    // holding slot 4 (place "05").
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "05 "), &mut view);
    assert_eq!(
        view.group,
        [(GD, 0), (GD, 4)],
        "premise: ZERO and FIVE selected together"
    );

    // Ctrl+Z: the move taken back, FIVE's record lands on slot 5 and
    // the group's second row follows it there.
    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_names(&nodes),
        ["ZERO", "FIVE"],
        "the two players picked still selected"
    );
    assert_eq!(
        view.group,
        [(GD, 0), (GD, 5)],
        "FIVE's row followed its record to slot 5"
    );
    assert_eq!(heading(&nodes), Some("2 players"));

    // Ctrl+Y: the move redone, FIVE's record back on slot 4.
    window.frame(vec![key(egui::Key::Y, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_names(&nodes),
        ["ZERO", "FIVE"],
        "the same two players selected"
    );
    assert_eq!(
        view.group,
        [(GD, 0), (GD, 4)],
        "FIVE's row followed its record back to slot 4"
    );
}

// The same following under All teams, where a group holds rows of
// several teams: an undo or a redo moves each member's row in its own
// team — the selected first row's move included, and a move in another
// member's team moving that row alone.
// SE-GUI-08
#[test]
fn every_group_row_follows_its_player_across_teams() {
    let path = fixture(PesVersion::Pes21, "similar_undo_move_teams");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    // 701's slots 0, 1 and 2 and 702's slots 1, 2 and 3 renamed apart: a
    // row's label carries no team, so the names tell the rows apart.
    for (team, slot, name) in [
        (701, 0, "A0"),
        (701, 1, "A1"),
        (701, 2, "A2"),
        (702, 1, "B1"),
        (702, 2, "B2"),
        (702, 3, "B3"),
    ] {
        let id = file.team(team).unwrap().roster[slot].player_id;
        assert_ne!(id, 0, "premise: {team}'s slot {slot} rosters a player");
        file.player_mut(id).unwrap().name = name.to_owned();
    }
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(view.team, TeamChoice::All, "open selects All teams");
    // 701's slot 0's record moved to slot 2 (701 reads A1, A2, A0) and
    // 702's slot 1's to slot 3 (B2, B3, B1): one undo entry each, 702's
    // the one the first Ctrl+Z takes back.
    let session = view.session.as_mut().expect("the save opened");
    session.move_player(701, 0, 2);
    session.move_player(702, 1, 3);
    assert!(session.can_undo(), "premise: the moves pushed entries");
    view.selected = Some(Selection::Player(701, 2));
    // Tall enough for team 702's block to be drawn under team 701's.
    let mut window = Headless::sized(DEFAULT_PANE.x, 1100.0);

    // A0's row selected, A1's and B1's Ctrl+clicked: the group's first
    // row in one team, its last in another.
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_named(&nodes, "A1"), &mut view);
    let nodes = ctrl_click(&mut window, row_named(&nodes, "B1"), &mut view);
    assert_eq!(
        view.group,
        [(701, 2), (701, 0), (702, 3)],
        "premise: A0, A1 and B1 selected together"
    );
    assert_eq!(heading(&nodes), Some("3 players"));

    // Ctrl+Z: 702's move taken back, B1's record lands on slot 1 and his
    // row follows it there.
    ctrl_z(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        view.group,
        [(701, 2), (701, 0), (702, 1)],
        "B1's row followed its record to 702's slot 1"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 2)),
        "A0's row still selected"
    );
    assert_eq!(
        selected_names(&nodes),
        ["A1", "A0", "B1"],
        "the three players still selected"
    );

    // Ctrl+Z again: 701's move taken back — the group's first row
    // follows A0's record to slot 0 and stays the selected row.
    ctrl_z(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "A0's and A1's rows followed their records back"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 0)),
        "A0's row still the first"
    );
    assert_eq!(
        selected_names(&nodes),
        ["A0", "A1", "B1"],
        "the same three players selected"
    );
    assert_eq!(heading(&nodes), Some("3 players"));

    // Ctrl+Y: 701's move redone, the two records back on slots 0 and 2.
    window.frame(vec![key(egui::Key::Y, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        view.group,
        [(701, 2), (701, 0), (702, 1)],
        "A0's and A1's rows followed their records forward again"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(701, 2)),
        "A0's row selected again"
    );
    assert_eq!(
        selected_names(&nodes),
        ["A1", "A0", "B1"],
        "the same three players selected"
    );
}

// A group is on only while its first entry is the selected row: a
// selection moved off it any other way — a write to `selected` that
// knew nothing of the group — ends it for good, and moving the
// selection back does not bring it back (`show` empties a stale group
// once a frame, before the list draws).
#[test]
fn a_stale_group_does_not_come_back() {
    let (mut view, mut window) = gd_view("similar_stale", 9);
    form_group(&mut window, &mut view);

    view.selected = Some(Selection::Player(GD, 18));
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["19"], "19 alone selected");
    assert_eq!(heading(&nodes), Some(own_heading(&view, 18).as_str()));

    view.selected = Some(Selection::Player(GD, 9));
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["10"],
        "10 alone: the old group did not come back"
    );
    assert_eq!(heading(&nodes), Some(own_heading(&view, 9).as_str()));
}

// The on rule itself: two or more entries, the first of them the
// selected row — a group holding entries whose first is not selected is
// not on.
#[test]
fn group_on_needs_two_or_more_with_the_first_selected() {
    let group = vec![(GD, 9), (GD, 11)];
    assert!(
        group_on(Some(Selection::Player(GD, 9)), &group),
        "the first entry selected is on"
    );
    assert!(
        !group_on(Some(Selection::Player(GD, 11)), &group),
        "a later entry selected is not"
    );
    assert!(
        !group_on(Some(Selection::Team(GD)), &group),
        "a team row selected is not"
    );
    assert!(
        !group_on(Some(Selection::Player(GD, 9)), &group[..1]),
        "one entry is not"
    );
}

// While the group is on the toggle shows Stats as the screen —
// whichever screen stood before — with Appearance disabled, its reason
// on hover; the screen that stood before comes back when the group ends.
// SE-GUI-92
#[test]
fn the_toggle_shows_stats_with_appearance_disabled_while_the_group_is_on() {
    let (mut view, mut window) = gd_view("similar_toggle", 9);
    open_appearance(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(appearance_shown(&nodes), "premise: the Appearance screen");
    assert!(chosen(&nodes, "Appearance"), "its segment held");

    ctrl_click(&mut window, row_at(&nodes, "12 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["10", "12"],
        "premise: the group is on"
    );
    assert!(chosen(&nodes, "Stats"), "Stats is the shown screen");
    assert!(
        !appearance_shown(&nodes),
        "the Stats screen, not Appearance's"
    );
    let appearance = segment(&nodes, "Appearance");
    assert!(
        appearance.is_disabled(),
        "Appearance disabled while the group is on"
    );
    assert!(!chosen(&nodes, "Appearance"), "Stats alone is held");
    assert_eq!(
        tooltip_containing(
            &mut window,
            &mut view,
            centre(appearance),
            "Appearance is one player's"
        )
        .as_deref(),
        Some("Appearance is one player's: select one row"),
        "its tooltip"
    );

    // A plain click ends the group: Appearance shows again.
    let nodes = draw(&mut window, &mut view);
    click(&mut window, row_at(&nodes, "19 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(appearance_shown(&nodes), "Appearance shown again");
    assert!(chosen(&nodes, "Appearance"), "its segment held again");
}

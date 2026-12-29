use super::*;

// The window opens on the selected player, its boxes ticked
// and his team chosen, the button reading `Select N players` (`No other
// player matches`, disabled, when he alone matches); each box or radio
// change recounts the match. Select makes the match the group, him
// first, and the view is titled `N players`.
// SE-GUI-91
#[test]
fn the_window_counts_the_matches_as_the_boxes_and_scope_change() {
    let (mut view, mut window) = similar_91_view("similar_91");
    // The premises from the save itself: 12 and 17 share 10's ability
    // stats and cards but not his registered position, 13 his ability
    // stats alone, 19 all three.
    let p10 = player_entry(&view, 72210);
    for id in [72212, 72217] {
        let player = player_entry(&view, id);
        assert_eq!(
            player.stats.abilities(),
            p10.stats.abilities(),
            "premise: {id}'s stats are 10's"
        );
        assert_eq!(
            (player.skills.skills, player.skills.com_styles),
            (p10.skills.skills, p10.skills.com_styles),
            "premise: {id}'s cards are 10's"
        );
        assert_ne!(
            player.positions.registered, p10.positions.registered,
            "premise: {id}'s position is not 10's"
        );
    }
    let p13 = player_entry(&view, 72213);
    assert_eq!(
        p13.stats.abilities(),
        p10.stats.abilities(),
        "premise: 13's stats are 10's"
    );
    assert_ne!(
        p13.positions.registered, p10.positions.registered,
        "premise: 13's position is not 10's"
    );
    assert!(
        (p13.skills.skills, p13.skills.com_styles) != (p10.skills.skills, p10.skills.com_styles),
        "premise: 13's cards are not 10's"
    );
    let p19 = player_entry(&view, 72219);
    assert_eq!(
        (
            p19.stats.abilities(),
            p19.skills.skills,
            p19.skills.com_styles,
            p19.positions.registered,
        ),
        (
            p10.stats.abilities(),
            p10.skills.skills,
            p10.skills.com_styles,
            p10.positions.registered,
        ),
        "premise: 19 shares all three"
    );
    let others = own_matches(
        view.session.as_ref().unwrap().file(),
        &p10,
        false,
        false,
        true,
    )
    .into_iter()
    .filter(|&(team_id, _)| team_id != GD)
    .count();
    assert!(others > 0, "premise: other teams' stat-equals exist");

    // The window opens with the three boxes ticked and /gd/ chosen, its
    // button `Select 2 players`.
    let pairs = open_similar(&mut window, &mut view);
    let name = display_name(&p10.name);
    assert!(
        similar_nodes(&pairs).iter().any(|node| {
            node.role() == Role::Label && node.value() == Some(format!("Match {name} on:").as_str())
        }),
        "the `Match <name> on:` line"
    );
    for (label, whole) in [
        ("Position", "Position (registered)"),
        ("Cards", "Cards (skills, COM playing styles)"),
        ("Stats", "Stats (ability stats)"),
    ] {
        let node = similar_checkbox(&pairs, label);
        assert_eq!(node.label(), Some(whole), "{label}'s whole label");
        assert_eq!(
            node.toggled(),
            Some(accesskit::Toggled::True),
            "{label} ticked at open"
        );
    }
    assert_eq!(
        similar_radio(&pairs, "/gd/").toggled(),
        Some(accesskit::Toggled::True),
        "/gd/ chosen at open"
    );
    assert_ne!(
        similar_radio(&pairs, "Every team").toggled(),
        Some(accesskit::Toggled::True),
        "Every team off at open"
    );
    assert_eq!(
        select_button(&pairs).label(),
        Some("Select 2 players"),
        "10 and 19 match on the three"
    );

    // Position unticked: 12 and 17 join, `Select 4 players`; Cards
    // unticked too: 13 joins, `Select 5 players`.
    click(&mut window, similar_checkbox(&pairs, "Position"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 4 players"));
    click(&mut window, similar_checkbox(&pairs, "Cards"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 5 players"));

    // Stats unticked too — no box left: every /gd/ rostered row counts.
    click(&mut window, similar_checkbox(&pairs, "Stats"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    let rostered_n = rostered(view.session.as_ref().unwrap().file().team(GD).unwrap()).len();
    assert_ne!(
        rostered_n, 5,
        "premise: the no-box count is not the stats-only one"
    );
    assert_eq!(
        select_button(&pairs).label(),
        Some(format!("Select {rostered_n} players").as_str()),
        "no box ticked counts every rostered row"
    );
    click(&mut window, similar_checkbox(&pairs, "Stats"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 5 players"));

    // Every team: the count adds every other team's stat-equal.
    click(&mut window, similar_radio(&pairs, "Every team"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(
        select_button(&pairs).label(),
        Some(format!("Select {} players", 5 + others).as_str()),
        "Every team adds the other teams' stat-equals"
    );

    // Back on /gd/, its own five again; the three boxes ticked: `Select 2
    // players`, and Select makes 10 and 19 the group.
    click(&mut window, similar_radio(&pairs, "/gd/"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 5 players"));
    click(&mut window, similar_checkbox(&pairs, "Position"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    click(&mut window, similar_checkbox(&pairs, "Cards"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 2 players"));
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["10", "19"],
        "rows 10 and 19 filled"
    );
    assert_eq!(heading(&nodes), Some("2 players"));
}

// The count the button reads is the set Select writes, a box unticked
// included: under Position unticked the group Select makes is the four
// cards-and-stats matches, in the window's order.
// SE-GUI-91
#[test]
fn a_select_with_a_box_unticked_groups_the_count_shown() {
    let (mut view, mut window) = similar_91_view("similar_91_select_unticked");
    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, similar_checkbox(&pairs, "Position"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 4 players"));
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    assert_eq!(
        view.group,
        [(GD, 9), (GD, 11), (GD, 16), (GD, 18)],
        "10's, 12's, 17's and 19's rows in the window's order"
    );
}

// The Select under `Every team` holds every matching cup roster; the
// selector moves to `All teams`, the typed filter is cleared and a
// category that leaves one of the teams out widens to `All`, so every
// selected row is in the list.
// SE-GUI-91
#[test]
fn select_under_every_team_moves_the_selector_and_lists_every_row() {
    // /gd/'s players are clones named PLACEHOLDER: a name of his own
    // lets the anchor's row be found under All teams, where the clone
    // teams' place-10 rows read alike.
    let path = fixture(PesVersion::Pes21, "similar_every_select");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(72210).unwrap().name = "ZZ ANCHOR".to_owned();
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    // Premise: with the category on 4cc, some match is on a team it
    // leaves out (the cup's clone teams reach the VGL range).
    let p10 = player_entry(&view, 72210);
    let expected = own_matches(
        view.session.as_ref().unwrap().file(),
        &p10,
        true,
        true,
        true,
    );
    let outside = expected
        .iter()
        .filter(|&&(team_id, _)| !TeamCategory::FourCc.contains(team_id))
        .count();
    assert!(
        outside > 0,
        "premise: a match on a team the category leaves out"
    );
    view.team_category = TeamCategory::FourCc;
    view.filter = "no such".to_owned();
    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, similar_radio(&pairs, "Every team"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(
        select_button(&pairs).label(),
        Some(format!("Select {} players", expected.len()).as_str()),
        "the count is every cup all-three-equal"
    );
    click(&mut window, select_button(&pairs), &mut view);
    assert_eq!(view.team, TeamChoice::All, "the selector on All teams");
    assert!(view.filter.is_empty(), "the filter cleared");
    assert_eq!(
        view.team_category,
        TeamCategory::All,
        "the category widened to All"
    );
    assert_eq!(view.selected, Some(Selection::Player(GD, 9)));
    // The Select asks the arrow keys' scroll: his row's bottom edge
    // lands at the clip's on the next frame (`Reveal::Nearest`; `Top`
    // would stand it at the top). His row is found by its label —
    // every group row reports selected, so `toggled` does not name it.
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let position = POSITIONS
        .get(usize::from(p10.positions.registered))
        .copied()
        .unwrap_or("?");
    let label = format!("10 {position} {}", display_name(&p10.name));
    let bounds = nodes
        .iter()
        .find(|node| player_row(node) && node.label() == Some(label.as_str()))
        .and_then(accesskit::Node::bounds)
        .unwrap_or_else(|| panic!("his row drawn under All teams: {label}"));
    let clip = list_clip(&window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "his row inside the list's clip: {bounds:?} vs {clip:?}"
    );
    assert!(
        (bounds.y1 - f64::from(clip.bottom())).abs() <= 1.0,
        "his row at the clip's bottom edge, `Nearest` ({bounds:?} vs {clip:?})"
    );
    // The window's order: the anchor's row first, then every match in
    // cup record order (`own_matches`'s).
    let group = anchor_first((GD, 9), expected.iter().copied());
    assert_eq!(
        view.group, group,
        "every matching row in the window's order"
    );
    let listed: std::collections::HashSet<(u32, u8)> = selection::rows(
        view.session.as_ref().unwrap().file(),
        &view.team,
        &view.filter,
        view.team_category,
    )
    .into_iter()
    .map(|row| (row.team_id, row.slot))
    .collect();
    for &row in &view.group {
        assert!(listed.contains(&row), "row {row:?} in the list");
    }
}

// The Select on the player's own team asks the same `Nearest` scroll,
// and his row already shows: the list's top row is where it was and
// his row is still inside the clip — the list has not moved.
// SE-GUI-91
#[test]
fn select_on_the_team_keeps_the_list_where_it_is() {
    let path = fixture(PesVersion::Pes21, "similar_select_keeps_list");
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 400.0);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    // Premises: the list scrolls (not every rostered row is drawn), and
    // his row is inside the clip and is not the clip's top row — so a
    // `Top` scroll would move it.
    let rostered = rostered(view.session.as_ref().unwrap().file().team(GD).unwrap()).len();
    let drawn = nodes.iter().filter(|node| player_row(node)).count();
    assert!(
        drawn < rostered,
        "premise: the list scrolls ({drawn} drawn of {rostered})"
    );
    let bounds = row_at(&nodes, "10 ").bounds().expect("his row's bounds");
    let clip = list_clip(&window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "premise: his row inside the clip ({bounds:?} vs {clip:?})"
    );
    assert!(
        bounds.y0 > f64::from(clip.top()) + 1.0,
        "premise: his row is not the clip's top row ({bounds:?} vs {clip:?})"
    );
    let top_before = top_list_row(&nodes);

    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        top_list_row(&nodes),
        top_before,
        "the Select kept the list where it was"
    );
    let bounds = row_at(&nodes, "10 ").bounds().expect("his row's bounds");
    let clip = list_clip(&window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "his row still inside the clip ({bounds:?} vs {clip:?})"
    );
}

// The same Select's scroll when the anchor's row is off screen: his row
// comes inside the clip — on his team, and under `Every team` when
// every match is on his team.
#[test]
fn select_scrolls_the_anchor_into_the_clip() {
    // On his team: the roster's last row, off screen at this height.
    let path = fixture(PesVersion::Pes21, "similar_select_scrolls");
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    let roster = rostered(view.session.as_ref().unwrap().file().team(GD).unwrap());
    let anchor_slot = roster.last().expect("a rostered row").1;
    view.selected = Some(Selection::Player(GD, anchor_slot));
    let mut window = Headless::sized(DEFAULT_PANE.x, 400.0);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let row_label = format!("{} ", roster_place(anchor_slot));
    assert!(
        nodes.iter().all(|node| {
            !(player_row(node)
                && node
                    .label()
                    .is_some_and(|label| label.starts_with(row_label.as_str())))
        }),
        "premise: his row ({row_label}) is off screen"
    );
    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let bounds = row_at(&nodes, &row_label)
        .bounds()
        .expect("his row's bounds");
    let clip = list_clip(&window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "his row inside the list's clip ({bounds:?} vs {clip:?})"
    );

    // Under `Every team` with every match on his team: the last two
    // rostered rows made LB with 82 speed, matching each other and no
    // one outside /gd/; the anchor renamed so his row reads apart under
    // All teams.
    let path = fixture(PesVersion::Pes21, "similar_select_scrolls_all");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let roster = rostered(file.team(GD).unwrap());
    assert!(roster.len() >= 2, "premise: two rows to match");
    let anchor = *roster.last().expect("a rostered row");
    let partner = roster[roster.len() - 2];
    let lb = u8::try_from(POSITIONS.iter().position(|&p| p == "LB").unwrap()).unwrap();
    for &(_, slot) in &[anchor, partner] {
        let id = file.team(GD).unwrap().roster[usize::from(slot)].player_id;
        let player = file.player_mut(id).unwrap();
        player.positions.registered = lb;
        player.stats.speed = 82;
    }
    let anchor_id = file.team(GD).unwrap().roster[usize::from(anchor.1)].player_id;
    file.player_mut(anchor_id).unwrap().name = "ANCHORX".to_owned();
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, anchor.1));
    let boxes = similar::Boxes {
        position: true,
        cards: true,
        stats: true,
    };
    let matched = similar::matching(
        view.session.as_ref().unwrap().file(),
        (GD, anchor.1),
        boxes,
        similar::Scope::All,
    );
    assert!(
        matched.len() >= 2
            && matched.contains(&partner)
            && matched.iter().all(|&(team, _)| team == GD),
        "premise: every match on his team ({matched:?})"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 400.0);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        nodes.iter().all(|node| {
            !(player_row(node) && node.label().is_some_and(|label| label.contains("ANCHORX")))
        }),
        "premise: his row is off screen"
    );
    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, similar_radio(&pairs, "Every team"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    assert_eq!(view.team, TeamChoice::All, "Every team's selector move");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let bounds = row_named(&nodes, "ANCHORX")
        .bounds()
        .expect("his row's bounds");
    let clip = list_clip(&window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "his row inside the list's clip ({bounds:?} vs {clip:?})"
    );
}

// A Select on the team radio (the window's default) moves none of the
// list's controls that already show his team, a selector on it or on All
// teams and a category holding it, and clears the typed filter: the window's
// team radio is a scope of its own, so All teams stays.
// SE-GUI-91
#[test]
fn select_on_the_team_clears_the_filter_and_keeps_controls_showing_his_team() {
    for (start, test) in [
        (TeamChoice::Team(GD), "similar_team_select_keeps_controls"),
        (TeamChoice::All, "similar_all_select_keeps"),
    ] {
        let (mut view, mut window) = gd_view(test, 9);
        view.team = start;
        view.team_category = TeamCategory::FourCc;
        // A filter the anchor's row passes: the start of his name.
        let name = display_name(&player_entry(&view, 72210).name);
        view.filter = name[..4].to_owned();
        assert!(
            selection::rows(
                view.session.as_ref().unwrap().file(),
                &view.team,
                &view.filter,
                view.team_category,
            )
            .iter()
            .any(|row| (row.team_id, row.slot) == (GD, 9)),
            "{start:?}: premise: his row is listed"
        );
        let expected = similar::matching(
            view.session.as_ref().unwrap().file(),
            (GD, 9),
            similar::Boxes {
                position: true,
                cards: true,
                stats: true,
            },
            similar::Scope::Team,
        );

        let pairs = open_similar(&mut window, &mut view);
        assert_eq!(
            similar_radio(&pairs, "/gd/").toggled(),
            Some(accesskit::Toggled::True),
            "{start:?}: premise: his team chosen at open"
        );
        click(&mut window, select_button(&pairs), &mut view);
        assert!(
            view.similar.is_none(),
            "{start:?}: Select closed the window"
        );
        assert_eq!(view.team, start, "{start:?}: the selector unmoved");
        assert_eq!(view.filter, "", "{start:?}: the filter cleared");
        assert_eq!(
            view.team_category,
            TeamCategory::FourCc,
            "{start:?}: the category kept"
        );
        assert_eq!(view.group, expected, "{start:?}: the Select made the group");
    }
}

// A Select on the team radio brings his team into the list where the
// controls left it out: a selector on another team moves to his, one on All
// teams stays, a category without his team widens, and the filter is cleared.
// The two selected rows are then both listed.
// SE-GUI-91
#[test]
fn select_on_the_team_brings_every_selected_row_into_the_list() {
    for (test, team, category, team_after, category_after) in [
        (
            "similar_team_select_other_team",
            TeamChoice::Team(701),
            TeamCategory::All,
            TeamChoice::Team(GD),
            TeamCategory::All,
        ),
        (
            "similar_team_select_all_teams",
            TeamChoice::All,
            TeamCategory::All,
            TeamChoice::All,
            TeamCategory::All,
        ),
        (
            "similar_team_select_category",
            TeamChoice::All,
            TeamCategory::Vgl,
            TeamChoice::All,
            TeamCategory::All,
        ),
        (
            "similar_team_select_other_team_and_category",
            TeamChoice::Team(701),
            TeamCategory::Vgl,
            TeamChoice::Team(GD),
            TeamCategory::All,
        ),
    ] {
        let (mut view, mut window) = similar_91_view(test);
        view.selected = None;
        view.team = team;
        // The filter lists his row whatever team the selector names, so he
        // is clicked before the category is set.
        view.filter = "72210".to_owned();
        let nodes = draw(&mut window, &mut view);
        click(&mut window, row_at(&nodes, "10"), &mut view);
        assert_eq!(
            view.selected,
            Some(Selection::Player(GD, 9)),
            "{test}: premise: the click selected him"
        );
        view.team_category = category;
        let pairs = open_similar(&mut window, &mut view);
        assert_eq!(select_button(&pairs).label(), Some("Select 2 players"));
        click(&mut window, select_button(&pairs), &mut view);
        assert_eq!(view.team, team_after, "{test}: the selector");
        assert_eq!(view.filter, "", "{test}: the filter");
        assert_eq!(view.team_category, category_after, "{test}: the category");
        assert_eq!(view.group, [(GD, 9), (GD, 18)], "{test}: the group");
        let listed = selection::rows(
            view.session.as_ref().unwrap().file(),
            &view.team,
            &view.filter,
            view.team_category,
        );
        for (team_id, slot) in [(GD, 9), (GD, 18)] {
            assert!(
                listed
                    .iter()
                    .any(|row| (row.team_id, row.slot) == (team_id, slot)),
                "{test}: slot {slot} in the list"
            );
        }
    }
}

// The team-scoped match reads the roster, not the filtered rows: a
// filter showing the anchor and hiding one of his matches still groups
// him.
#[test]
fn select_on_the_team_matches_a_row_the_filter_hides() {
    let (mut view, mut window) = gd_view("similar_team_select_hidden", 9);
    // 19 renamed off the anchor's name, and the filter is his id: it
    // shows his row and hides 19's (a name filter would match every
    // team's PLACEHOLDER clone, his shirt name included).
    edit_player(view.session.as_mut().unwrap(), 72219, 0, |player| {
        player.name = "HIDDEN NAME".to_owned();
    });
    view.filter = "72210".to_owned();
    let listed = selection::rows(
        view.session.as_ref().unwrap().file(),
        &view.team,
        &view.filter,
        view.team_category,
    )
    .into_iter()
    .map(|row| (row.team_id, row.slot))
    .collect::<Vec<_>>();
    assert!(
        listed.contains(&(GD, 9)) && !listed.contains(&(GD, 18)),
        "premise: the filter shows the anchor and hides 19 ({listed:?})"
    );
    let expected = similar::matching(
        view.session.as_ref().unwrap().file(),
        (GD, 9),
        similar::Boxes {
            position: true,
            cards: true,
            stats: true,
        },
        similar::Scope::Team,
    );
    assert!(
        expected.contains(&(GD, 18)),
        "premise: 19 matches on the three boxes"
    );

    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    assert_eq!(view.group, expected, "the Select made the group");
    assert!(
        view.group.contains(&(GD, 18)),
        "the filtered-out match is in the group"
    );
    assert_eq!(view.filter, "", "the filter cleared");
}

// The Select under `Every team` keeps a category that already lists
// every matching row.
#[test]
fn select_under_every_team_keeps_a_category_holding_every_match() {
    let (mut view, mut window) = gd_view("similar_every_keeps_category", 9);
    // 10 and 19 made LBs with 82 speed: on the three boxes they match
    // each other and no player outside /gd/.
    let session = view.session.as_mut().expect("the open save");
    let lb = u8::try_from(POSITIONS.iter().position(|&p| p == "LB").unwrap()).unwrap();
    for (key, id) in [(0, 72210), (1, 72219)] {
        edit_player(session, id, key, |player| {
            player.positions.registered = lb;
            player.stats.speed = 82;
        });
    }
    let p10 = player_entry(&view, 72210);
    let expected = own_matches(
        view.session.as_ref().unwrap().file(),
        &p10,
        true,
        true,
        true,
    );
    assert_eq!(expected, [(GD, 9), (GD, 18)], "premise: 10 and 19 alone");
    assert!(
        expected
            .iter()
            .all(|&(team_id, _)| TeamCategory::FourCc.contains(team_id)),
        "premise: the 4cc category holds every match"
    );
    view.team_category = TeamCategory::FourCc;
    // A typed filter his row passes: the Select clears it, so every
    // selected row is in the list.
    view.filter = display_name(&p10.name)[..4].to_owned();
    assert!(
        selection::rows(
            view.session.as_ref().unwrap().file(),
            &view.team,
            &view.filter,
            view.team_category,
        )
        .iter()
        .any(|row| (row.team_id, row.slot) == (GD, 9)),
        "premise: his row is listed"
    );
    let pairs = open_similar(&mut window, &mut view);
    click(&mut window, similar_radio(&pairs, "Every team"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(select_button(&pairs).label(), Some("Select 2 players"));
    click(&mut window, select_button(&pairs), &mut view);
    assert_eq!(view.group, [(GD, 9), (GD, 18)], "the Select made the group");
    assert_eq!(view.team, TeamChoice::All, "the selector on All teams");
    assert!(view.filter.is_empty(), "the filter cleared");
    assert_eq!(
        view.team_category,
        TeamCategory::FourCc,
        "the category stays 4cc"
    );
}

// `No other player matches`, disabled, when the player alone matches on
// the three boxes (the fixture's 78119 has no all-three match in the
// cup).
#[test]
fn the_button_reads_no_other_player_matches_when_he_alone_matches() {
    let path = fixture(PesVersion::Pes21, "similar_no_match");
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(781);
    view.selected = Some(Selection::Player(781, 18));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(781, 18),
        Some(78119),
        "premise: slot 18 holds 78119"
    );
    let player = player_entry(&view, 78119);
    assert!(
        own_matches(
            view.session.as_ref().unwrap().file(),
            &player,
            true,
            true,
            true
        ) == [(781, 18)],
        "premise: no all-three match in the cup"
    );
    let pairs = open_similar(&mut window, &mut view);
    let button = select_button(&pairs);
    assert_eq!(button.label(), Some("No other player matches"));
    assert!(
        button.is_disabled(),
        "Select disabled when he alone matches"
    );
}

// With several rows selected the button is disabled, its tooltip
// `Select one player first`; on a team row the same, on a lone player
// row enabled with the other tooltip.
// SE-GUI-93
#[test]
fn the_button_is_disabled_under_a_group_or_a_team_row() {
    let (mut view, mut window) = gd_view("similar_93_button", 11);
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_at(&nodes, "13 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selected_places(&nodes),
        ["12", "13"],
        "premise: the group is on"
    );
    let button = similar_button(&nodes);
    assert!(button.is_disabled(), "disabled under a group");
    assert_eq!(
        tooltip_containing(
            &mut window,
            &mut view,
            centre(button),
            "Select one player first"
        )
        .as_deref(),
        Some("Select one player first"),
        "its tooltip"
    );

    // On a team row: the same.
    let nodes = draw(&mut window, &mut view);
    click(&mut window, team_row(&nodes, &view, GD), &mut view);
    let nodes = draw(&mut window, &mut view);
    let button = similar_button(&nodes);
    assert!(button.is_disabled(), "disabled on a team row");
    assert_eq!(
        tooltip_containing(
            &mut window,
            &mut view,
            centre(button),
            "Select one player first"
        )
        .as_deref(),
        Some("Select one player first"),
        "its tooltip on a team row"
    );

    // On a lone player row: enabled, the other tooltip.
    click(&mut window, row_at(&nodes, "10 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    let button = similar_button(&nodes);
    assert!(!button.is_disabled(), "enabled on a lone player row");
    assert_eq!(
        tooltip_containing(
            &mut window,
            &mut view,
            centre(button),
            "Select the players like this one"
        )
        .as_deref(),
        Some("Select the players like this one, to edit their stats together"),
        "its tooltip"
    );
}

// The draft's `Look in` row stands 10 under the boxes: its `.col` gap
// plus the row's `margin-top`.
#[test]
fn the_look_in_row_stands_10_under_the_boxes_as_drafted() {
    let (mut view, mut window) = gd_view("similar_look_in_gap", 9);
    let pairs = open_similar(&mut window, &mut view);
    let stats = similar_checkbox(&pairs, "Stats")
        .bounds()
        .expect("the Stats box's bounds");
    let cards = similar_checkbox(&pairs, "Cards")
        .bounds()
        .expect("the Cards box's bounds");
    let position = similar_checkbox(&pairs, "Position")
        .bounds()
        .expect("the Position box's bounds");
    let radio = similar_radio(&pairs, "/gd/")
        .bounds()
        .expect("the team radio's bounds");
    let every = similar_radio(&pairs, "Every team")
        .bounds()
        .expect("the `Every team` radio's bounds");
    let name = display_name(&player_entry(&view, 72210).name);
    let match_line = similar_nodes(&pairs)
        .into_iter()
        .find(|node| {
            node.role() == Role::Label && node.value() == Some(format!("Match {name} on:").as_str())
        })
        .and_then(accesskit::Node::bounds)
        .expect("the `Match` line's bounds");
    let look_in = similar_nodes(&pairs)
        .into_iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("Look in"))
        .and_then(accesskit::Node::bounds)
        .expect("the `Look in` label's bounds");
    let select = select_button(&pairs)
        .bounds()
        .expect("the Select button's bounds");
    let cancel = prompt::modal_button(&pairs, "Select all similar players", "Cancel")
        .bounds()
        .expect("Cancel's bounds");
    assert!(
        (position.y0 - match_line.y1 - 4.0).abs() <= 0.1,
        "the `Match` line stands 4 over the Position box: {}",
        position.y0 - match_line.y1
    );
    assert!(
        (radio.y0 - stats.y1 - 10.0).abs() <= 0.5,
        "`Look in` stands 10 under the Stats box: {}",
        radio.y0 - stats.y1
    );
    assert!(
        (stats.y0 - cards.y0 - 22.0).abs() <= 0.5,
        "the Cards-to-Stats pitch is 22: {}",
        stats.y0 - cards.y0
    );
    assert!(
        (cards.y0 - position.y0 - 22.0).abs() <= 0.5,
        "the Position-to-Cards pitch is 22 too: {}",
        cards.y0 - position.y0
    );
    assert!(
        position.y0 < cards.y0 && cards.y0 < stats.y0,
        "the boxes' tops increase in the order Position, Cards, Stats"
    );
    assert!(
        look_in.x1 <= radio.x0,
        "the `Look in` label at or left of the team radio: {look_in:?} vs {radio:?}"
    );
    assert!(
        radio.x1 <= every.x0,
        "the team radio at or left of `Every team`: {radio:?} vs {every:?}"
    );
    assert!(
        select.x1 <= cancel.x0,
        "Select at or left of Cancel: {select:?} vs {cancel:?}"
    );
}

// The button heads the grid as its `.wide` row, as wide as the two
// columns: its left edge at the left column's and the frame's, its
// right edge at the frame's.
#[test]
fn the_button_spans_the_quick_actions_grid() {
    let (mut view, mut window) = gd_view("similar_button_span", 9);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let frame = list_frame(&window, &shapes);
    assert!(
        (frame.width() - 245.0).abs() <= 1.0,
        "premise: the default 245-point frame ({frame:?})"
    );
    let button = similar_button(&nodes)
        .bounds()
        .expect("the button's bounds");
    let gold = node_labeled(&nodes, Role::Button, "Make Gold")
        .bounds()
        .expect("Make Gold's bounds");
    assert!(
        (button.x0 - gold.x0).abs() <= 1.0,
        "the button's left edge at Make Gold's ({button:?} vs {gold:?})"
    );
    assert!(
        (button.x0 - f64::from(frame.min.x)).abs() <= 1.0,
        "the button's left edge at the frame's ({button:?} vs {frame:?})"
    );
    assert!(
        (button.x1 - f64::from(frame.max.x)).abs() <= 1.0,
        "the button's right edge at the frame's ({button:?} vs {frame:?})"
    );
}

// Cancel and Escape close the window, the selection and the group
// unchanged.
#[test]
fn cancel_and_escape_close_the_window_changing_nothing() {
    let (mut view, mut window) = gd_view("similar_cancel_escape", 9);
    let pairs = open_similar(&mut window, &mut view);
    // A box and a scope the next opening does not keep.
    click(&mut window, similar_checkbox(&pairs, "Cards"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    click(&mut window, similar_radio(&pairs, "Every team"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    assert_eq!(
        similar_checkbox(&pairs, "Cards").toggled(),
        Some(accesskit::Toggled::False),
        "Cards unticked"
    );
    assert_eq!(
        similar_radio(&pairs, "Every team").toggled(),
        Some(accesskit::Toggled::True),
        "Every team chosen"
    );
    click(
        &mut window,
        prompt::modal_button(&pairs, "Select all similar players", "Cancel"),
        &mut view,
    );
    assert!(view.similar.is_none(), "Cancel closed it");
    assert_eq!(view.selected, Some(Selection::Player(GD, 9)), "unchanged");
    assert!(view.group.is_empty(), "no group formed");

    // A reopened window starts every box ticked and his team chosen.
    let pairs = open_similar(&mut window, &mut view);
    for label in ["Position", "Cards", "Stats"] {
        assert_eq!(
            similar_checkbox(&pairs, label).toggled(),
            Some(accesskit::Toggled::True),
            "{label} ticked at reopen"
        );
    }
    assert_eq!(
        similar_radio(&pairs, "/gd/").toggled(),
        Some(accesskit::Toggled::True),
        "/gd/ chosen at reopen"
    );
    assert_ne!(
        similar_radio(&pairs, "Every team").toggled(),
        Some(accesskit::Toggled::True),
        "Every team off at reopen"
    );
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.similar.is_none(), "Escape closed it");
    assert_eq!(view.selected, Some(Selection::Player(GD, 9)), "unchanged");
    assert!(view.group.is_empty(), "no group formed");
}

// A window reopened on another player matches on him, the first
// opening's anchor kept nowhere: the `Match <name> on:` line names him
// and the button's count is his.
#[test]
fn a_reopened_window_matches_on_the_player_now_selected() {
    let (mut view, mut window) = similar_91_view("similar_reopen");
    // 835's first rostered player renamed: a name of his own for the
    // reopened `Match` line, and a count of his own (his team's three
    // speed-82 clones, against 10's one other match).
    let other = view
        .session
        .as_ref()
        .unwrap()
        .slot_player(835, 0)
        .expect("835's slot 0 rostered");
    edit_player(view.session.as_mut().unwrap(), other, 0, |player| {
        player.name = "HIS NAME".to_owned();
    });
    assert_eq!(
        display_name(&player_entry(&view, other).name),
        "HIS NAME",
        "premise: he was renamed"
    );
    let pairs = open_similar(&mut window, &mut view);
    assert_eq!(
        select_button(&pairs).label(),
        Some("Select 2 players"),
        "premise: 10's own count"
    );
    click(
        &mut window,
        prompt::modal_button(&pairs, "Select all similar players", "Cancel"),
        &mut view,
    );
    assert!(view.similar.is_none(), "Cancel closed it");

    view.selected = Some(Selection::Player(835, 0));
    let pairs = open_similar(&mut window, &mut view);
    assert!(
        similar_nodes(&pairs).iter().any(|node| {
            node.role() == Role::Label && node.value() == Some("Match HIS NAME on:")
        }),
        "the reopened line names him"
    );
    assert_eq!(
        select_button(&pairs).label(),
        Some("Select 3 players"),
        "the reopened count is his"
    );
    // His team's radio is chosen, named for it — not the list's
    // selector's team (/gd/, where the window first opened).
    let team_name = display_name(
        &view
            .session
            .as_ref()
            .unwrap()
            .file()
            .team(835)
            .expect("team 835")
            .name,
    );
    assert_eq!(
        similar_radio(&pairs, &team_name).toggled(),
        Some(accesskit::Toggled::True),
        "his team's radio chosen"
    );
    assert_ne!(
        similar_radio(&pairs, "Every team").toggled(),
        Some(accesskit::Toggled::True),
        "Every team off"
    );
}

// The `Match <name> on:` line draws the name's colour codes as they
// are, as the view's heading does.
#[test]
fn the_match_line_draws_the_names_colour_codes() {
    let path = fixture(PesVersion::Pes21, "similar_coded_name");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.player_mut(72210).unwrap().name = "\u{11}cc9002bffPEPSI".to_owned();
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    assert_eq!(
        display_name(&player_entry(&view, 72210).name),
        "PEPSI",
        "premise: the coded name's display name"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, similar_button(&nodes), &mut view);
    assert!(view.similar.is_some(), "the window opened");
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let shape = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "Match PEPSI on:" => Some(shape),
            _ => None,
        })
        .expect("the `Match PEPSI on:` line painted");
    let colour = |text: &str| {
        shape
            .galley
            .job
            .sections
            .iter()
            .find(|section| {
                shape.galley.job.text[section.byte_range.start.0..section.byte_range.end.0] == *text
            })
            .map(|section| section.format.color)
            .unwrap_or_else(|| panic!("no {text:?} run in the line"))
    };
    let pep = colour("PEPSI");
    assert_eq!(
        pep,
        egui::Color32::from_rgba_unmultiplied(0xc9, 0x00, 0x2b, 0xff),
        "the name's run in its code's colour"
    );
    assert_eq!(
        colour("Match "),
        egui::Color32::PLACEHOLDER,
        "`Match ` in the plain colour"
    );
    assert_eq!(
        colour(" on:"),
        egui::Color32::PLACEHOLDER,
        "` on:` in the plain colour"
    );
}

// A box's label paints its hint in the weak colour: the bracketed run
// weak, the word before it in the body colour.
#[test]
fn the_box_hints_draw_in_the_weak_colour() {
    let (mut view, mut window) = gd_view("similar_hint_colour", 9);
    open_similar(&mut window, &mut view);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let shape = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "Position (registered)" => {
                Some(shape)
            }
            _ => None,
        })
        .expect("the Position box's label painted");
    let colour = |text: &str| {
        shape
            .galley
            .job
            .sections
            .iter()
            .find(|section| {
                shape.galley.job.text[section.byte_range.start.0..section.byte_range.end.0] == *text
            })
            .map(|section| section.format.color)
            .unwrap_or_else(|| panic!("no {text:?} run in the label"))
    };
    let weak = window.ctx.global_style().visuals.weak_text_color();
    assert_eq!(
        colour("(registered)"),
        weak,
        "the bracketed hint in the weak colour"
    );
    assert_eq!(
        colour("Position "),
        egui::Color32::PLACEHOLDER,
        "the word before it in the plain colour"
    );
}

// The window opened under All teams still looks in the player's team:
// the radio names it and the count is its roster's matches, not the
// cup's.
#[test]
fn the_window_opened_under_all_teams_looks_in_the_players_team() {
    let path = fixture(PesVersion::Pes21, "similar_all_teams_scope");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        view.team,
        TeamChoice::All,
        "premise: `open` leaves the selector on All teams"
    );
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let boxes = similar::Boxes {
        position: true,
        cards: true,
        stats: true,
    };
    let file = view.session.as_ref().unwrap().file();
    let team_n = similar::matching(file, (GD, 9), boxes, similar::Scope::Team).len();
    let every_n = similar::matching(file, (GD, 9), boxes, similar::Scope::All).len();
    assert!(
        team_n < every_n,
        "premise: Every team adds matches ({team_n} vs {every_n})"
    );
    let pairs = open_similar(&mut window, &mut view);
    assert_eq!(
        similar_radio(&pairs, "/gd/").toggled(),
        Some(accesskit::Toggled::True),
        "/gd/ chosen under All teams"
    );
    assert_eq!(
        select_button(&pairs).label(),
        Some(format!("Select {team_n} players").as_str()),
        "the count is /gd/'s"
    );
}

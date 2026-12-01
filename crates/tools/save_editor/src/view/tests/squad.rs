use super::*;

use crate::session::cup::cup_teams;

/// The PES 2021 fixture with /gd/'s players named `P<id>` (the fixture
/// names every player alike) and its first two roster slots swapped, so
/// the roster's order and the players' ids' differ. Asserts the teams the
/// scenarios name: /gd/ is 722 (23 players), /e/ 717, /f/ 718.
fn gd_named(test: &str) -> PathBuf {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for (id, name) in [(722, "/gd/"), (717, "/e/"), (718, "/f/")] {
        assert_eq!(file.team(id).unwrap().name, name, "premise: {id} is {name}");
    }
    assert_eq!(
        file.team(722)
            .unwrap()
            .roster
            .iter()
            .filter(|slot| slot.player_id != 0)
            .count(),
        23,
        "premise: /gd/ has 23 players"
    );
    file.team_mut(722).unwrap().roster.swap(0, 1);
    let ids: Vec<u32> = file
        .team(722)
        .unwrap()
        .roster
        .iter()
        .map(|slot| slot.player_id)
        .filter(|&id| id != 0)
        .collect();
    for id in ids {
        file.player_mut(id).unwrap().name = format!("P{id}");
    }
    file.save(&path).unwrap();
    path
}

/// Whether the player list is drawn: its filter box, found by its hint.
fn list_shown(nodes: &[accesskit::Node]) -> bool {
    nodes.iter().any(|node| {
        node.role() == Role::TextInput
            && node.placeholder() == Some("Team or player: name, shirt name or ID")
    })
}

/// The category radio button labeled `label` in the open popup.
fn radio<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    node_labeled(nodes, Role::RadioButton, label)
}

/// The Squad screen's rows as drawn, top to bottom, as `(place, name)`
/// pairs: the Labels sharing a row's y, sorted by it.
fn squad_rows(nodes: &[accesskit::Node]) -> Vec<(String, String)> {
    let mut cells: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label
                && node.value().is_some_and(|value| {
                    // The row's two cells: the name `P<id>` and its place.
                    value
                        .strip_prefix('P')
                        .is_some_and(|rest| rest.parse::<u32>().is_ok())
                        || (value.len() == 2 && value.parse::<u32>().is_ok())
                })
        })
        .collect();
    cells.sort_by(|a, b| {
        let key = |node: &&accesskit::Node| {
            let bounds = node.bounds().expect("bounds");
            (bounds.y0, bounds.x0)
        };
        key(a).partial_cmp(&key(b)).expect("ordered bounds")
    });
    cells
        .chunks(2)
        .map(|row| {
            (
                row[0].value().expect("a place").to_owned(),
                row[1].value().expect("a name").to_owned(),
            )
        })
        .collect()
}

// Squad clicked on All teams with a /gd/ player selected: the player
// list is gone, the Team selector stands on the toggle's row reading
// /gd/ and lists no All teams, the table shows /gd/'s players in roster
// order and the toggle's four segments stand where they stood on Stats.
// SE-GUI-94
#[test]
fn squad_lists_the_whole_team_with_the_selector_on_the_title_row() {
    let path = gd_named("squad_rows");
    let file = EditFile::load(&path).unwrap();
    // The rows the table must draw: place, then the slot's player's name,
    // in the roster's order — the swapped first pair makes it differ
    // from the ids' order.
    let roster: Vec<(String, String)> = file
        .team(722)
        .unwrap()
        .roster
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.player_id != 0)
        .map(|(slot, roster_slot)| {
            (
                format!("{:02}", slot + 1),
                format!("P{}", roster_slot.player_id),
            )
        })
        .collect();
    assert_eq!(
        roster[..2]
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>(),
        ["P72202", "P72201"],
        "premise: the swap put 72202 on place 01, 72201 on 02"
    );

    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(view.team, TeamChoice::All, "premise: All teams");
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(722, 4),
        Some(72205),
        "premise: /gd/'s place 05 holds player 72205"
    );
    view.selected = Some(Selection::Player(722, 4));
    let mut window = Headless::new();
    let nodes = draw(&mut window, &mut view);
    let segments = ["Stats", "Appearance", "Gameplan", "Squad"];
    let before: Vec<accesskit::Rect> = segments
        .iter()
        .map(|label| segment(&nodes, label).bounds().expect("bounds"))
        .collect();
    assert!(list_shown(&nodes), "premise: the filter box shows on Stats");

    press_segment(&mut window, &mut view, "Squad");
    let nodes = draw(&mut window, &mut view);
    assert!(!list_shown(&nodes), "the player list is gone");

    // The Team selector on the toggle's row reads /gd/, the selected
    // row's team, and its popup lists no All teams entry (nor the
    // category's `… teams`).
    let combo = selector_combo(nodes.iter());
    assert_eq!(combo.value(), Some("/gd/"), "the selector reads /gd/");
    click(&mut window, combo, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for absent in ["All teams", "4cc teams"] {
        assert!(
            !nodes
                .iter()
                .any(|node| { node.role() == Role::Button && node.label() == Some(absent) }),
            "the popup lists no {absent} entry"
        );
    }
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some("/gd/")),
        "/gd/ is listed"
    );
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );

    // The title names the team — `722 /gd/`, never `23 players` — and the
    // table draws the roster's filled slots in order, a row each.
    let nodes = draw(&mut window, &mut view);
    let title = right_of(&nodes, segment(&nodes, "Squad"), Role::Label);
    assert_eq!(title.value(), Some("722 /gd/"), "the title names the team");
    assert_eq!(squad_rows(&nodes), roster, "the rows in roster order");
    let after: Vec<accesskit::Rect> = segments
        .iter()
        .map(|label| segment(&nodes, label).bounds().expect("bounds"))
        .collect();
    assert_eq!(
        after, before,
        "each of the four segments stands where it stood on Stats"
    );
}

// /f/ picked on Squad, Stats clicked: the selector is back on All
// teams, where it stood when Squad was picked.
// SE-GUI-94
#[test]
fn leaving_squad_restores_all_teams_when_it_stood_there() {
    let path = fixture(PesVersion::Pes21, "squad_back_all");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(view.team, TeamChoice::All, "premise: All teams");
    view.selected = Some(Selection::Player(722, 4));
    let mut window = Headless::new();

    press_segment(&mut window, &mut view, "Squad");
    pick_team(&mut window, &mut view, "/f/");
    // The combo's text laid out on the pick's own frame is the old
    // team's: the frame after it shows the pick.
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/f/"),
        "premise: /f/ picked on Squad"
    );
    press_segment(&mut window, &mut view, "Stats");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("All teams"),
        "the selector reads All teams"
    );
}

// The selector on /e/ instead, its 71701 selected: Squad, /f/ picked,
// Stats clicked — the selector keeps /f/, the team the table showed.
// SE-GUI-94
#[test]
fn leaving_squad_keeps_a_team_picked_there() {
    let path = fixture(PesVersion::Pes21, "squad_keeps_f");
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(717);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(717, 0),
        Some(71701),
        "premise: /e/'s place 01 holds player 71701"
    );
    view.selected = Some(Selection::Player(717, 0));
    let mut window = Headless::new();

    press_segment(&mut window, &mut view, "Squad");
    assert_eq!(
        view.team,
        TeamChoice::Team(717),
        "premise: Squad moved the selector to the selected row's team"
    );
    pick_team(&mut window, &mut view, "/f/");
    press_segment(&mut window, &mut view, "Stats");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/f/"),
        "the selector reads /f/"
    );
}

// Squad shows one team, and its edits will reach only the rows it shows:
// switching to it drops the selected players of other teams from the
// group, the selected row's own — the group's first — keeping its place.
#[test]
fn picking_squad_trims_the_group_to_the_shown_team() {
    let path = fixture(PesVersion::Pes21, "squad_group_trim");
    let mut view = SaveView::new();
    view.open(&path);
    for (team, slot, id) in [(722, 9, 72210), (722, 11, 72212), (717, 0, 71701)] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(team, slot),
            Some(id),
            "premise: place {} of {team} is player {id}",
            slot + 1
        );
    }
    // /gd/'s 72210 and 72212 and /e/'s 71701 selected together, 72210
    // first, on All teams.
    view.selected = Some(Selection::Player(722, 9));
    view.group = vec![(722, 9), (722, 11), (717, 0)];
    assert!(
        group_on(view.selected, &view.group),
        "premise: the group is on"
    );
    let mut window = Headless::new();
    draw(&mut window, &mut view);

    press_segment(&mut window, &mut view, "Squad");
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 11)],
        "the other team's entry left the group"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 9)),
        "the selection does not move"
    );
    assert_eq!(
        view.team,
        TeamChoice::Team(722),
        "the selector moved to the selected row's team"
    );
    // A group survives on Squad, but the title names the team, never
    // `N players`.
    let nodes = draw(&mut window, &mut view);
    let title = right_of(&nodes, segment(&nodes, "Squad"), Role::Label);
    assert_eq!(title.value(), Some("722 /gd/"), "the title names the team");

    // With only 72210 and 71701 selected, one entry survives the trim,
    // and the group is empty after the click.
    press_segment(&mut window, &mut view, "Stats");
    assert_eq!(view.team, TeamChoice::All, "premise: All teams restored");
    view.selected = Some(Selection::Player(722, 9));
    view.group = vec![(722, 9), (717, 0)];
    assert!(
        group_on(view.selected, &view.group),
        "premise: the group is on"
    );
    draw(&mut window, &mut view);

    press_segment(&mut window, &mut view, "Squad");
    assert!(
        view.group.is_empty(),
        "a lone survivor is no group: {:?}",
        view.group
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 9)),
        "the selection does not move"
    );
}

// A save opened while Squad shows opens as any open does: on the player
// list, the selector on All teams — not on Squad, whose selector has no
// All teams to read.
#[test]
fn a_save_opened_on_squad_opens_on_the_player_list() {
    let path = fixture(PesVersion::Pes21, "squad_reopen");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 4));
    let mut window = Headless::new();
    press_segment(&mut window, &mut view, "Squad");
    let nodes = draw(&mut window, &mut view);
    assert!(!list_shown(&nodes), "premise: Squad shows");

    view.open(&path);
    let nodes = draw(&mut window, &mut view);
    assert!(list_shown(&nodes), "the player list is back");
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("All teams"),
        "the selector reads All teams"
    );
}

// The Squad selector's wheel steps through its teams alone: a notch up
// on the save's first cup team stays there, where the list's selector
// steps up to All teams.
#[test]
fn the_squad_selectors_wheel_never_reaches_all_teams() {
    let path = fixture(PesVersion::Pes21, "squad_wheel");
    let mut view = SaveView::new();
    view.open(&path);
    let first = cup_teams(view.session.as_ref().unwrap().file())
        .next()
        .map(|team| (team.id, display_name(&team.name)));
    assert_eq!(
        first,
        Some((701, "/3/".to_owned())),
        "premise: the save's first cup team"
    );
    view.selected = Some(Selection::Player(701, 0));
    let mut window = Headless::new();
    press_segment(&mut window, &mut view, "Squad");
    assert_eq!(view.team, TeamChoice::Team(701), "premise: Squad on /3/");
    let nodes = draw(&mut window, &mut view);
    // One notch up over the closed combo.
    window.frame(
        vec![
            egui::Event::PointerMoved(centre(selector_combo(&nodes))),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let nodes = draw(&mut window, &mut view);
    assert_eq!(view.team, TeamChoice::Team(701), "the wheel stays on /3/");
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/3/"),
        "the selector reads /3/"
    );
}

// A category pick whose list leaves /gd/ out on Squad: the selector
// moves to that category's first listed team, never All teams (the
// Squad selector has no such entry).
#[test]
fn a_category_pick_on_squad_moves_to_its_first_listed_team() {
    let path = fixture(PesVersion::Pes21, "squad_category");
    let file = EditFile::load(&path).unwrap();
    // The VGL category (781 to 850) leaves /gd/ out; its first cup team
    // in the save is 781, /@/.
    let first_vgl = cup_teams(&file)
        .find(|team| TeamCategory::Vgl.contains(team.id))
        .expect("a VGL team in the save");
    assert_eq!(
        (first_vgl.id, display_name(&first_vgl.name)),
        (781, "/@/".to_owned()),
        "premise: the VGL category's first team"
    );
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 4));
    let mut window = Headless::new();

    press_segment(&mut window, &mut view, "Squad");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/gd/"),
        "premise: the selector reads /gd/"
    );
    click(&mut window, selector_combo(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, radio(&nodes, "VGL"), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/@/"),
        "the selector reads the category's first team"
    );
}

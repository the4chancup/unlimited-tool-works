use super::*;

use pes_savefile::interchange::team_toml::labels::{
    ABILITY_STATS, COM_STYLES, RATINGS, SKILLS, card_name, stat_name,
};
use pes_savefile::schema::fields::ABILITY_FIELDS;
use pes_savefile::schema::schema_for;
use studio_core::theme::palette;
use team_widgets::cards::playing_style_text;

use super::prompt::click_prompt_x;
use crate::session::cup::cup_teams;
use crate::view::prompt::{self, Pending};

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
    let ids = gd_ids(&file);
    for id in ids {
        file.player_mut(id).unwrap().name = format!("P{id}");
    }
    file.save(&path).unwrap();
    path
}

/// /gd/'s players' ids in roster order.
fn gd_ids(file: &EditFile) -> Vec<u32> {
    file.team(722)
        .unwrap()
        .roster
        .iter()
        .map(|slot| slot.player_id)
        .filter(|&id| id != 0)
        .collect()
}

/// Shows the Squad screen by its toggle segment.
fn press_squad(window: &mut Headless, view: &mut SaveView) {
    press_segment(window, view, "Squad");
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
/// pairs: the Labels sharing a row's y inside the frozen columns'
/// cells (the place's column, the name's), sorted by it.
fn squad_rows(nodes: &[accesskit::Node]) -> Vec<(String, String)> {
    let mut cells: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label
                && node.bounds().is_some_and(|bounds| {
                    // The place cell stands left of the name's, which
                    // ends before the Pos column's left edge.
                    (bounds.x0 < 40.0
                        && node
                            .value()
                            .is_some_and(|value| value.len() == 2 && value.parse::<u32>().is_ok()))
                        || (bounds.x0 < 195.0
                            && node.value().is_some_and(|value| {
                                value
                                    .strip_prefix('P')
                                    .is_some_and(|rest| rest.parse::<u32>().is_ok())
                            }))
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
    let list_selector = selector_combo(&nodes).bounds();
    assert!(list_shown(&nodes), "premise: the filter box shows on Stats");

    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(!list_shown(&nodes), "the player list is gone");

    // The Team selector on the toggle's row reads /gd/, the selected
    // row's team, and its popup lists no All teams entry (nor the
    // category's `… teams`).
    let combo = selector_combo(nodes.iter());
    assert_eq!(combo.value(), Some("/gd/"), "the selector reads /gd/");
    assert_eq!(
        combo.bounds(),
        list_selector,
        "the selector stands where the player list's own does"
    );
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

    press_squad(&mut window, &mut view);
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

    // All teams is given back once: a team picked in the list afterwards
    // stays, whichever screen is chosen next.
    pick_team(&mut window, &mut view, "/f/");
    press_segment(&mut window, &mut view, "Appearance");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("/f/"),
        "the selector keeps the team picked after Squad"
    );
}

// Squad entered again from Gameplan, which left /gd/'s row selected, and
// Appearance pressed: Appearance shows the active cell's player, 72205.
// SE-GUI-94
#[test]
fn appearance_after_a_trip_through_gameplan_shows_the_active_cells_player() {
    let path = fixture(PesVersion::Pes21, "squad_leave_walk");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        view.session.as_ref().unwrap().slot_player(722, 4),
        Some(72205),
        "premise: /gd/'s slot 4 holds 72205"
    );
    view.selected = Some(Selection::Player(722, 4));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    press_segment(&mut window, &mut view, "Gameplan");
    draw(&mut window, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(722)),
        "premise: Gameplan selects /gd/'s row"
    );
    press_squad(&mut window, &mut view);
    press_segment(&mut window, &mut view, "Appearance");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        segment(&nodes, "Appearance").toggled(),
        Some(accesskit::Toggled::True),
        "Appearance is held"
    );
    assert_eq!(
        view.selected,
        Some(Selection::Player(722, 4)),
        "72205 selected"
    );
}

// Every segment pressed from every other is the one held on the next
// frame, with the row it selects: the screen drawn is the segment held
// and the selection together. From Squad the active cell is first moved
// to 72215's row, so Stats and Appearance show its player — not the one
// selected before Squad — and Squad is entered from Appearance for the
// Stats pair and from Stats for the Appearance one, so a press that
// leaves Squad without setting the page fails the held assertion.
// Gameplan selects the shown team's row; Squad the selected player's —
// the table's first row's from Gameplan, the cell never having been on
// Squad. SE-GUI-94
#[test]
fn every_segment_pressed_from_another_is_held() {
    let path = gd_named("toggle_each_pair");
    let segments = ["Stats", "Appearance", "Gameplan", "Squad"];
    for from in segments {
        for to in segments.into_iter().filter(|&to| to != from) {
            let mut view = SaveView::new();
            view.open(&path);
            assert_eq!(
                view.session.as_ref().unwrap().slot_player(722, 4),
                Some(72205),
                "premise: /gd/'s slot 4 holds 72205"
            );
            view.selected = Some(Selection::Player(722, 4));
            let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
            draw(&mut window, &mut view);
            match from {
                "Stats" => {}
                "Appearance" | "Gameplan" => press_segment(&mut window, &mut view, from),
                _ => {
                    if to == "Stats" {
                        press_segment(&mut window, &mut view, "Appearance");
                    }
                    press_squad(&mut window, &mut view);
                }
            }
            let nodes = draw(&mut window, &mut view);
            assert_eq!(
                segment(&nodes, from).toggled(),
                Some(accesskit::Toggled::True),
                "premise: {from} held ({from} -> {to})"
            );
            if from == "Squad" {
                assert_eq!(
                    view.session.as_ref().unwrap().slot_player(722, 14),
                    Some(72215),
                    "premise: /gd/'s slot 14 holds 72215"
                );
                click_squad_label(&mut window, &mut view, &nodes, "P72215", "Speed", false);
                assert_eq!(
                    view.selected,
                    Some(Selection::Player(722, 14)),
                    "premise: the active cell's move selected 72215"
                );
            }
            let expected = match (from, to) {
                (_, "Gameplan") => Selection::Team(722),
                ("Squad", "Stats" | "Appearance") => Selection::Player(722, 14),
                ("Gameplan", "Squad") => Selection::Player(722, 0),
                _ => Selection::Player(722, 4),
            };
            press_segment(&mut window, &mut view, to);
            let nodes = draw(&mut window, &mut view);
            assert_eq!(
                segment(&nodes, to).toggled(),
                Some(accesskit::Toggled::True),
                "{to} pressed on {from}: {to} is held"
            );
            assert_eq!(
                view.selected,
                Some(expected),
                "{to} pressed on {from}: the row selected"
            );
        }
    }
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

    press_squad(&mut window, &mut view);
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

    press_squad(&mut window, &mut view);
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

    press_squad(&mut window, &mut view);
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
    press_squad(&mut window, &mut view);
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

// 72210 moved, the unsaved-changes prompt asked by another save's opening and
// the move put back there by its X, which moves the closing save's cells and
// opens the other save: Squad entered on it draws one cell, in the selected
// player's row and the table's first column, none of the closed save's.
#[test]
fn the_closed_saves_cells_do_not_reach_the_next_save() {
    let (mut view, mut window) =
        squad_selection_window("squad_cells_closed", 1600.0, DEFAULT_PANE.y);
    let other = gd_named("squad_cells_opened");
    view.session.as_mut().unwrap().move_player(722, 9, 3);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Age", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", "Speed", true);
    assert_eq!(view.squad_cell.slot, 3, "premise: 72210's cell is active");
    assert_eq!(cells_apart(&view).len(), 1, "premise: with 72203's apart");

    prompt::open(&mut view, Pending::Open(other.clone()));
    click_prompt_x(&mut window, &mut view, "/gd/ · Player order");
    assert_eq!(
        view.session.as_ref().unwrap().path(),
        other.as_path(),
        "premise: the other save is open"
    );

    view.selected = Some(Selection::Player(722, 5));
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (washed, edged) = selection_paint(&shapes, &window.ctx.global_style().visuals);
    let cell = table_cell_bounds(&nodes, "P72206", "Pos");
    assert_eq!(washed.len(), 1, "one cell is selected");
    assert_eq!(edged.len(), 1, "and it is active");
    assert!(
        painted_cell(washed[0], cell) && painted_cell(edged[0], cell),
        "72206's Pos: washed {washed:?}, edged {edged:?}, expected {cell:?}"
    );
}

// The Squad selector's wheel steps through its teams alone: a notch up
// on the save's first cup team stays there, where the list's selector
// steps up to All teams.
// ST-WHEEL-08
#[test]
fn the_squad_selectors_wheel_steps_its_teams_and_never_reaches_all_teams() {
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
    press_squad(&mut window, &mut view);
    assert_eq!(view.team, TeamChoice::Team(701), "premise: Squad on /3/");
    let nodes = draw(&mut window, &mut view);
    let at = centre(selector_combo(&nodes));
    for (up, team, what) in [
        (false, 702, "a notch down takes the next team"),
        (true, 701, "a notch up takes the one before"),
        (true, 701, "the wheel stays on /3/"),
    ] {
        notch(&mut window, &mut view, at, up);
        idle_frames(&mut window, &mut view, 3);
        assert_eq!(view.team, TeamChoice::Team(team), "{what}");
    }
    let nodes = draw(&mut window, &mut view);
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

    press_squad(&mut window, &mut view);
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

/// The Squad screen's table cells of `name`'s row, in column order: the
/// Label, RadioButton and CheckBox nodes whose centre is on the name
/// label's row (the rows are 20 apart, so nothing of a neighbour's
/// joins).
fn row_cells<'a>(nodes: &'a [accesskit::Node], name: &str) -> Vec<&'a accesskit::Node> {
    let name_node = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(name))
            .collect(),
        &format!("row for {name:?}"),
    );
    let centre = {
        let bounds = name_node.bounds().expect("the name's bounds");
        (bounds.y0 + bounds.y1) / 2.0
    };
    let mut cells: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            matches!(
                node.role(),
                Role::Label | Role::RadioButton | Role::CheckBox
            ) && node
                .bounds()
                .is_some_and(|b| ((b.y0 + b.y1) / 2.0 - centre).abs() < 10.0)
        })
        .collect();
    cells.sort_by(|a, b| {
        let x = |node: &&accesskit::Node| node.bounds().expect("bounds").x0;
        x(a).partial_cmp(&x(b)).expect("ordered bounds")
    });
    cells
}

/// `bounds`' sides within `eps` of `other`'s.
fn bounds_near(bounds: accesskit::Rect, other: accesskit::Rect, eps: f64) -> bool {
    (bounds.x0 - other.x0).abs() < eps
        && (bounds.y0 - other.y0).abs() < eps
        && (bounds.x1 - other.x1).abs() < eps
        && (bounds.y1 - other.y1).abs() < eps
}

/// The column headings' row's y: the `#` heading's own.
fn headings_y(nodes: &[accesskit::Node]) -> f64 {
    label_bounds(nodes, "#").y0
}

/// The column heading `text`'s node: a Label in the column headings'
/// row, not a cell with the same text — a position's code shows in the
/// Pos cells too.
fn heading_node<'a>(nodes: &'a [accesskit::Node], text: &str) -> &'a accesskit::Node {
    let row = headings_y(nodes);
    only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value() == Some(text)
                    && node.bounds().is_some_and(|b| (b.y0 - row).abs() < 1.0)
            })
            .collect(),
        &format!("column heading {text:?}"),
    )
}

/// The bounds of the column heading `text`.
fn heading_bounds(nodes: &[accesskit::Node], text: &str) -> accesskit::Rect {
    heading_node(nodes, text)
        .bounds()
        .expect("a heading's bounds")
}

/// Whether `text` heads a column.
fn has_heading(nodes: &[accesskit::Node], text: &str) -> bool {
    let row = headings_y(nodes);
    nodes.iter().any(|node| {
        node.role() == Role::Label
            && node.value() == Some(text)
            && node.bounds().is_some_and(|b| (b.y0 - row).abs() < 1.0)
    })
}

/// The `(text, bounds)` pairs of the column headings, left to right
/// (the frozen `#`, `Name`, `Pos` included — they head the frozen
/// columns).
fn column_headings(nodes: &[accesskit::Node]) -> Vec<(String, accesskit::Rect)> {
    let row = headings_y(nodes);
    let mut headings: Vec<(String, accesskit::Rect)> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label && node.bounds().is_some_and(|b| (b.y0 - row).abs() < 1.0)
        })
        .filter_map(|node| {
            node.bounds()
                .and_then(|bounds| node.value().map(|value| (value.to_owned(), bounds)))
        })
        .collect();
    headings.sort_by(|a, b| a.1.x0.partial_cmp(&b.1.x0).expect("ordered headings"));
    headings
}

/// The held cells' `(card, bounds)` pairs as drawn, top to bottom then
/// left to right: every Label below the headings' row whose text is a
/// card's name — the held run is the only place a card's name labels a
/// cell.
fn held_cells(window: &mut Headless, view: &mut SaveView) -> Vec<(String, accesskit::Rect)> {
    let nodes = draw(window, view);
    let row = headings_y(&nodes);
    let cards: std::collections::BTreeSet<String> = SKILLS
        .iter()
        .chain(COM_STYLES.iter())
        .map(|&card| card_name(card))
        .collect();
    let mut cells: Vec<(String, accesskit::Rect)> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label && node.value().is_some_and(|value| cards.contains(value))
        })
        .filter_map(|node| {
            let bounds = node.bounds()?;
            if bounds.y0 > row {
                Some((node.value()?.to_owned(), bounds))
            } else {
                None
            }
        })
        .collect();
    cells.sort_by(|a, b| {
        (a.1.y0, a.1.x0)
            .partial_cmp(&(b.1.y0, b.1.x0))
            .expect("drawn bounds")
    });
    cells
}

/// `name`'s row's cell under `heading`: the `role` node whose centre is
/// inside the column's span and the row's 20-point band. Heading names a
/// stat and a card, which differ in `role`.
fn cell_in_row<'a>(
    nodes: &'a [accesskit::Node],
    name: &str,
    heading: &str,
    role: Role,
) -> &'a accesskit::Node {
    let columns = column_headings(nodes);
    let row_y = {
        let bounds = label_bounds(nodes, name);
        (bounds.y0 + bounds.y1) / 2.0
    };
    only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == role
                    && node.bounds().is_some_and(|b| {
                        let (x, y) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
                        (y - row_y).abs() < 10.0
                            && columns
                                .iter()
                                .any(|(text, at)| text == heading && x >= at.x0 && x < at.x1)
                    })
            })
            .collect(),
        &format!("{role:?} under {heading:?} on {name:?}'s row"),
    )
}

/// The table's frame rect: the biggest `extreme_bg` fill among the
/// painted shapes (the scroll bars' track is transparent).
fn table_rect(shapes: &[egui::epaint::ClippedShape], extreme: egui::Color32) -> egui::Rect {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.fill == extreme => Some(rect.rect),
            _ => None,
        })
        .max_by(|a, b| a.area().partial_cmp(&b.area()).expect("ordered areas"))
        .expect("the table's frame fill")
}

/// A point 10 under /gd/'s last row and 300 in from the table's left: the
/// empty space below the rows, in a window tall enough to show some.
fn empty_below(window: &mut Headless, view: &mut SaveView) -> egui::Pos2 {
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let table = table_rect(&shapes, window.ctx.global_style().visuals.extreme_bg_color);
    let last_bottom = heading_bounds(&nodes, "#").y1 + 23.0 * 20.0;
    let at = egui::pos2(table.min.x + 300.0, (last_bottom + 10.0) as f32);
    assert!(
        at.y + 20.0 <= table.max.y,
        "premise: room below the rows, over the scroll bar"
    );
    at
}

/// The title row's separator's right end: the lowest horizontal line
/// above the table's top (`table`'s `min.y`).
fn title_right(shapes: &[egui::epaint::ClippedShape], table_top: f32) -> f64 {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, .. }
                if points[0].y == points[1].y && points[0].y < table_top =>
            {
                Some((points[0].y, f64::from(points[0].x.max(points[1].x))))
            }
            _ => None,
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).expect("ordered lines"))
        .map(|(_, right)| right)
        .expect("the title row's separator")
}

// The table's headings on /gd/: the frozen `#`, `Name`, `Pos`, the
// group headings `General info` and `Main stats` in that order over
// their columns, each column's heading in the Stats screen's order,
// `Stronger hand` among them on PES 21.
// SE-GUI-95
#[test]
fn the_squad_tables_headings() {
    let path = fixture(PesVersion::Pes21, "squad_headings");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that every column is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    let heading = |text: &str| label_bounds(&nodes, text);
    let (place, name, pos) = (heading("#"), heading("Name"), heading("Pos"));
    assert!(
        place.x0 < name.x0 && name.x0 < pos.x0,
        "the frozen headings #, Name, Pos in order"
    );
    let (general, main) = (heading("General info"), heading("Main stats"));
    assert!(
        general.x0 < main.x0,
        "the group headings in the Stats screen's order"
    );
    assert!(
        general.y0 < place.y0,
        "the group row stands over the column headings' row"
    );
    let order = [
        "Shirt number",
        "Age",
        "Nation",
        "Captain",
        "Height",
        "Weight",
        "Injury Resistance",
        "Conditioning",
        "Weak Foot Usage",
        "Weak Foot Accuracy",
        "Stronger foot",
        "Stronger hand",
        "Playing style",
    ];
    let xs: Vec<f64> = order.iter().map(|text| heading(text).x0).collect();
    assert!(
        xs.windows(2).all(|pair| pair[0] < pair[1]),
        "the column headings in the Stats screen's order"
    );
    assert!(
        pos.x1 <= xs[0],
        "the frozen headings stand left of the columns'"
    );
    // A screen reader reads each as a heading in use, not a greyed one.
    let greyed: Vec<Option<&str>> = nodes
        .iter()
        .filter(|node| {
            let bounds = node.bounds();
            node.is_disabled() && bounds.is_some_and(|b| (b.y0 - place.y0).abs() < 1.0)
        })
        .map(accesskit::Node::value)
        .collect();
    assert!(greyed.is_empty(), "headings read as greyed: {greyed:?}");
    // Each group heading stands over its own first column.
    assert!(
        general.x0 >= xs[0] && general.x0 < xs[1],
        "General info over its first column"
    );
    assert!(
        main.x0 >= xs[3] && main.x0 < xs[4],
        "Main stats over its first column"
    );
}

// Player 72203's row reads his values in the columns' order — the
// save's own numbers, the small stats shifted to the game's — and the
// Captain radio is on in the team's captain's row alone.
// SE-GUI-95
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn a_row_reads_the_players_values() {
    let path = gd_named("squad_cells");
    let mut file = EditFile::load(&path).unwrap();
    // Every /gd/ player is a clone: give 72203 a value of his own on
    // each field the row shows, 72204's entry the template of the
    // others', and read on another row the test must fail (its cells
    // would read the next row's values).
    {
        let other = file.player(72204).unwrap().clone();
        let player = file.player_mut(72203).unwrap();
        player.basic.nationality = other.basic.nationality + 1;
        player.basic.age = other.basic.age + 1;
        player.basic.height = other.basic.height + 1;
        player.basic.weight = other.basic.weight + 1;
        player.stats.form = (other.stats.form + 1) % 8;
        player.stats.injury_resistance = (other.stats.injury_resistance + 1) % 3;
        player.stats.weak_foot_usage = (other.stats.weak_foot_usage + 1) % 4;
        player.stats.weak_foot_accuracy = (other.stats.weak_foot_accuracy + 1) % 4;
        player.positions.registered = (other.positions.registered + 1) % 13;
        player.positions.stronger_foot = 1 - other.positions.stronger_foot;
        player.positions.stronger_hand = other.positions.stronger_hand.map(|side| 1 - side);
        // A style index whose name differs from the clones'.
        player.positions.playing_style = (0..=u8::MAX)
            .find(|index| {
                playing_style_text(PesVersion::Pes21, *index)
                    != playing_style_text(PesVersion::Pes21, other.positions.playing_style)
            })
            .expect("a differently named style");
        let slot = file
            .team(722)
            .unwrap()
            .roster
            .iter()
            .position(|slot| slot.player_id == 72203)
            .expect("72203 rostered");
        file.team_mut(722).unwrap().roster[slot].number = 97;
        // The captaincy on a slot that is not 0, so "on for slot 0" is
        // wrong.
        let captain = file.team(722).unwrap().tactics.set_pieces.captain;
        if captain == 0 {
            file.team_mut(722).unwrap().tactics.set_pieces.captain = 4;
        }
        file.save(&path).unwrap();
    }
    let file = EditFile::load(&path).unwrap();
    let team = file.team(722).unwrap();
    let player = file.player(72203).unwrap();
    let other = file.player(72204).unwrap();
    let slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id == 72203)
        .expect("72203 rostered");
    let other_slot = team
        .roster
        .iter()
        .position(|slot| slot.player_id == 72204)
        .expect("72204 rostered");
    for (name, his, theirs) in [
        (
            "shirt number",
            team.roster[slot].number as u32,
            team.roster[other_slot].number as u32,
        ),
        ("age", player.basic.age as u32, other.basic.age as u32),
        (
            "nationality",
            player.basic.nationality as u32,
            other.basic.nationality as u32,
        ),
        (
            "height",
            player.basic.height as u32,
            other.basic.height as u32,
        ),
        (
            "weight",
            player.basic.weight as u32,
            other.basic.weight as u32,
        ),
        ("form", player.stats.form as u32, other.stats.form as u32),
        (
            "injury resistance",
            player.stats.injury_resistance as u32,
            other.stats.injury_resistance as u32,
        ),
        (
            "weak foot usage",
            player.stats.weak_foot_usage as u32,
            other.stats.weak_foot_usage as u32,
        ),
        (
            "weak foot accuracy",
            player.stats.weak_foot_accuracy as u32,
            other.stats.weak_foot_accuracy as u32,
        ),
        (
            "registered",
            player.positions.registered as u32,
            other.positions.registered as u32,
        ),
        (
            "stronger foot",
            player.positions.stronger_foot as u32,
            other.positions.stronger_foot as u32,
        ),
        (
            "stronger hand",
            player.positions.stronger_hand.unwrap_or(9) as u32,
            other.positions.stronger_hand.unwrap_or(9) as u32,
        ),
        (
            "playing style",
            player.positions.playing_style as u32,
            other.positions.playing_style as u32,
        ),
    ] {
        assert_ne!(his, theirs, "premise: 72203's {name} is his own");
    }
    let slot = slot as u8;
    let captain = team.tactics.set_pieces.captain;
    assert_ne!(captain, 0, "premise: the captain is not slot 0");

    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, slot));
    // Wide enough that every column of the table draws.
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    let cells = row_cells(&nodes, "P72203");
    let texts: Vec<Option<String>> = cells
        .iter()
        .map(|node| match node.role() {
            Role::Label => node.value().map(str::to_owned),
            Role::RadioButton => None,
            Role::CheckBox => Some(
                if node.toggled() == Some(accesskit::Toggled::True) {
                    "on"
                } else {
                    "off"
                }
                .to_owned(),
            ),
            role => panic!("a {role:?} in the row"),
        })
        .collect();
    let mut expected: Vec<Option<String>> = vec![
        Some(crate::view::player_list::roster_place(slot)),
        Some("P72203".to_owned()),
        Some(POSITIONS[usize::from(player.positions.registered)].to_owned()),
        Some(team.roster[usize::from(slot)].number.to_string()),
        Some(player.basic.age.to_string()),
        Some(player.basic.nationality.to_string()),
        None,
        Some(player.basic.height.to_string()),
        Some(player.basic.weight.to_string()),
        Some((player.stats.injury_resistance + 1).to_string()),
        Some((player.stats.form + 1).to_string()),
        Some((player.stats.weak_foot_usage + 1).to_string()),
        Some((player.stats.weak_foot_accuracy + 1).to_string()),
        Some(
            if player.positions.stronger_foot == 1 {
                "L"
            } else {
                "R"
            }
            .to_owned(),
        ),
        Some(
            if player.positions.stronger_hand == Some(1) {
                "L"
            } else {
                "R"
            }
            .to_owned(),
        ),
        Some(playing_style_text(
            PesVersion::Pes21,
            player.positions.playing_style,
        )),
    ];
    // The other groups, from the save and the official ruleset's split
    // of the cards (the view's ruleset is the official one): the
    // positions' letters in POSITIONS order — the rating read at the
    // position's `playable` index — the stats' numbers, and "on"/"off"
    // per card column: the skills the ruleset does not set apart, its
    // apart cards, then the COM styles.
    let fields = schema_for(PesVersion::Pes21).player_field_set();
    let aside = crate::view::abilities::shared_aside_cards(aatf::Rules::official().ruleset())
        .map(|(_, cards)| cards)
        .unwrap_or_default();
    expected.extend(POSITIONS.iter().enumerate().map(|(index, _)| {
        let at = PLAYABLE_POSITIONS
            .iter()
            .position(|&p| p == index)
            .expect("a playable index");
        Some(RATINGS[usize::from(player.positions.playable[at])].to_owned())
    }));
    expected.extend(
        ABILITY_STATS
            .iter()
            .enumerate()
            .filter(|(index, _)| fields.contains(&ABILITY_FIELDS[*index]))
            .map(|(index, _)| {
                Some(
                    player.stats.abilities()[index]
                        .expect("a stored stat")
                        .to_string(),
                )
            }),
    );
    let check = |held: bool| Some(if held { "on" } else { "off" }.to_owned());
    expected.extend(
        SKILLS
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                fields.contains(&PlayerField::Skill(*index as u8))
                    && !aside.contains(&(*index as u8))
            })
            .map(|(index, _)| check(player.skills.skills[index])),
    );
    expected.extend(
        aside
            .iter()
            .filter(|index| fields.contains(&PlayerField::Skill(**index)))
            .map(|&index| check(player.skills.skills[usize::from(index)])),
    );
    expected.extend(
        COM_STYLES
            .iter()
            .enumerate()
            .filter(|(index, _)| fields.contains(&PlayerField::ComStyle(*index as u8)))
            .map(|(index, _)| check(player.skills.com_styles[index])),
    );
    assert_eq!(texts, expected, "the row's cells in column order");

    // The Captain radio is on in the captain's row alone.
    let on: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::RadioButton && node.toggled() == Some(accesskit::Toggled::True)
        })
        .collect();
    assert_eq!(on.len(), 1, "only the captain's row has its radio on");
    let captain_name = format!("P{}", team.roster[usize::from(captain)].player_id);
    let row = row_cells(&nodes, &captain_name);
    assert!(
        row.iter().any(|node| {
            node.role() == Role::RadioButton && node.toggled() == Some(accesskit::Toggled::True)
        }),
        "the on radio is on the captain's row"
    );
}

// The table's other groups on /gd/ under the official ruleset: the
// group headings in the Stats screen's order through COM playing
// styles, the positions' codes in POSITIONS order, the ability stats'
// names, and Scissors Feint a column of Tricks, not of Skills.
// SE-GUI-95
#[test]
fn the_other_groups_headings() {
    let path = fixture(PesVersion::Pes21, "squad_headings_groups");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that every column is in view.
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    let groups = [
        "General info",
        "Main stats",
        "Playable positions",
        "Ability stats",
        "Skills",
        "Tricks",
        "COM playing styles",
    ];
    let xs: Vec<f64> = groups
        .iter()
        .map(|text| label_bounds(&nodes, text).x0)
        .collect();
    assert!(
        xs.windows(2).all(|pair| pair[0] < pair[1]),
        "the group headings in the Stats screen's order"
    );
    // Scissors Feint heads a column of the Tricks run: right of the
    // Skills run's last column (Through Passing's) and left of COM
    // playing styles' start — and it is the only one, no Skills
    // column of the same name.
    let scissors: Vec<accesskit::Rect> = nodes
        .iter()
        .filter_map(|node| {
            (node.role() == Role::Label && node.value() == Some("Scissors Feint"))
                .then(|| node.bounds())
                .flatten()
        })
        .collect();
    assert_eq!(scissors.len(), 1, "one Scissors Feint heading");
    let through = heading_bounds(&nodes, "Through Passing");
    assert!(
        through.x0 < scissors[0].x0 && scissors[0].x0 < xs[6],
        "Scissors Feint's heading stands under Tricks, past the last Skills column"
    );
    // The positions' codes head the Playable positions columns in
    // POSITIONS order, GK first, CF last.
    let positions: Vec<f64> = POSITIONS
        .iter()
        .map(|code| heading_bounds(&nodes, code).x0)
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the positions' headings in POSITIONS order"
    );
    // The run stands under its group: after Main stats' last column,
    // before Ability stats' first.
    let playing_style = heading_bounds(&nodes, "Playing style");
    let attacking = heading_bounds(&nodes, &stat_name(PesVersion::Pes21, "attacking_prowess"));
    assert!(
        playing_style.x1 <= positions[0],
        "the positions stand after Main stats"
    );
    assert!(
        *positions.last().expect("thirteen") < attacking.x0,
        "the positions stand before Ability stats"
    );
    // The ability stats' columns carry the version's stat names.
    for stat in ["tight_possession", "aggression"] {
        heading_bounds(&nodes, &stat_name(PesVersion::Pes21, stat));
    }
}

// On PES 15 there is no `Stronger hand` column (the version does not
// store the field); every other heading stands.
// SE-GUI-95
#[test]
fn pes15_has_no_stronger_hand_column() {
    assert!(
        !schema_for(PesVersion::Pes15)
            .player_field_set()
            .contains(&PlayerField::StrongerHand),
        "premise: PES 15 does not store a stronger hand"
    );
    assert!(
        schema_for(PesVersion::Pes21)
            .player_field_set()
            .contains(&PlayerField::StrongerHand),
        "premise: PES 21 stores a stronger hand"
    );
    let path = fixture(PesVersion::Pes15, "squad_headings_15");
    let file = EditFile::load(&path).unwrap();
    let team = cup_teams(&file).next().expect("a cup team").id;
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(team, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    assert!(
        nodes
            .iter()
            .all(|node| node.value() != Some("Stronger hand")),
        "no Stronger hand column on PES 15"
    );
    for text in [
        "#",
        "Name",
        "Pos",
        "General info",
        "Main stats",
        "Shirt number",
        "Age",
        "Nation",
        "Captain",
        "Height",
        "Weight",
        "Injury Resistance",
        "Form",
        "Weak Foot Usage",
        "Weak Foot Accuracy",
        "Stronger foot",
        "Playing style",
    ] {
        label_bounds(&nodes, text);
    }
}

// On PES 15 the stats and the skills the version does not store have
// no column: none of Tight Possession, Aggression, Physical Contact,
// Clearing, Reflexes or Coverage (each asserted absent from its schema
// and present in PES 21's), and no column for a skill its schema lacks.
// SE-GUI-95
#[test]
fn pes15_has_no_columns_for_what_it_does_not_store() {
    let fields15 = schema_for(PesVersion::Pes15).player_field_set();
    let fields21 = schema_for(PesVersion::Pes21).player_field_set();
    let gated = [
        "tight_possession",
        "aggression",
        "physical_contact",
        "clearing",
        "reflexes",
        "coverage",
    ];
    for stat in gated {
        let index = ABILITY_STATS
            .iter()
            .position(|name| *name == stat)
            .expect("an ability stat");
        assert!(
            !fields15.contains(&ABILITY_FIELDS[index]),
            "premise: PES 15 lacks {stat}"
        );
        assert!(
            fields21.contains(&ABILITY_FIELDS[index]),
            "premise: PES 21 has {stat}"
        );
    }
    // A skill PES 15 lacks whose heading no other column spells (PES 15
    // calls the Heading stat Header, so the Heading skill's name is its own).
    let (missing, missing_name) = SKILLS
        .iter()
        .enumerate()
        .filter(|(index, _)| !fields15.contains(&PlayerField::Skill(*index as u8)))
        .map(|(index, skill)| (index, card_name(skill)))
        .find(|(index, name)| {
            ABILITY_STATS
                .iter()
                .all(|stat| stat_name(PesVersion::Pes15, stat) != *name)
                && SKILLS
                    .iter()
                    .enumerate()
                    .all(|(other, skill)| other == *index || card_name(skill) != *name)
                && COM_STYLES.iter().all(|style| card_name(style) != *name)
        })
        .expect("a skill PES 15 lacks with a name of its own");
    assert_eq!(
        missing_name, "Heading",
        "premise: the first missing skill named for no other column"
    );
    let path = fixture(PesVersion::Pes15, "squad_columns_15");
    let file = EditFile::load(&path).unwrap();
    let team = cup_teams(&file).next().expect("a cup team").id;
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(team, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    // The other groups stand, minus the fields the version lacks.
    for group in [
        "Playable positions",
        "Ability stats",
        "Skills",
        "Tricks",
        "COM playing styles",
    ] {
        label_bounds(&nodes, group);
    }
    for stat in gated {
        assert!(
            !has_heading(&nodes, &stat_name(PesVersion::Pes15, stat)),
            "no {stat} column on PES 15"
        );
    }
    assert!(
        !has_heading(&nodes, &missing_name),
        "no {missing_name} column on PES 15 (skill {missing})"
    );
}

// The names stand at the Name column's left padding, as its heading
// does (the draft's `.fz1` `text-align: left`), not centred in the
// cell, each in its row's band; a name wider than the cell is cut at
// its right padding.
// SE-GUI-95
#[test]
fn the_names_stand_at_the_name_columns_left() {
    let path = gd_named("squad_names_left");
    // Within the save's name length, about twice the cell's width.
    let long = "P72203 ".repeat(6);
    {
        let mut file = EditFile::load(&path).unwrap();
        file.player_mut(72203).unwrap().name = long.clone();
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    // The body rows start at the column headings' row's bottom, each
    // 20 high: a name's centre is 10 into its band.
    let band_bottom = heading_bounds(&nodes, "#").y1;
    // The Name cell's text span: past the place column, inside the
    // padding each side.
    let left = table.min.x + 30.0 + 4.0;
    let right = table.min.x + 30.0 + 180.0 - 4.0;
    // Each painted text's own rect: a label's node spans its whole cell
    // when the label is put centred, so only the paint shows where the
    // text stands.
    let painted = |wanted: &dyn Fn(&str) -> bool| -> Vec<egui::Rect> {
        shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if wanted(&shape.galley.job.text) => {
                    Some(shape.galley.rect.translate(shape.pos.to_vec2()))
                }
                _ => None,
            })
            .collect()
    };
    let names = painted(&|text| {
        text == "Name"
            || text
                .strip_prefix('P')
                .is_some_and(|rest| rest.parse::<u32>().is_ok())
    });
    assert_eq!(
        names.len(),
        23,
        "premise: the heading and /gd/'s 22 short names"
    );
    for rect in &names {
        assert!(
            rect.width() < right - left - 20.0,
            "premise: a name narrower than its cell"
        );
        assert!(
            (rect.min.x - left).abs() < 0.5,
            "a name at the cell's left padding, not at {}",
            rect.min.x
        );
        // The heading's text stands over the headings row's bottom;
        // only the body names follow the rows' 20-point bands.
        if f64::from(rect.center().y) > band_bottom {
            let centre = f64::from(rect.center().y) - band_bottom;
            assert!(
                (centre.rem_euclid(20.0) - 10.0).abs() < 0.5,
                "a name centred in its row's height"
            );
        }
    }
    let cut = painted(&|text| text.starts_with("P72203 P72203"));
    assert_eq!(cut.len(), 1, "the long name painted once");
    assert!(
        (cut[0].min.x - left).abs() < 0.5 && cut[0].max.x <= right + 0.5,
        "the long name from the left padding, cut at the right one: {:?}",
        cut[0]
    );
}

// A name has as much room in the table as in the player list, so one that
// the list shows whole is whole here too, and the same room in every team.
// SE-GUI-95
#[test]
fn a_name_has_the_player_lists_room_in_every_team() {
    let path = gd_named("squad_names_room");
    let long = "P72203 ".repeat(6);
    let teams = [722, 717, 718];
    {
        let mut file = EditFile::load(&path).unwrap();
        for team in teams {
            let id = file.team(team).unwrap().roster[2].player_id;
            file.player_mut(id).unwrap().name = long.clone();
        }
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    // The width the long name is cut at.
    let room = |window: &mut Headless, view: &mut SaveView| -> f32 {
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let cut: Vec<f32> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.job.text.starts_with(&long[..14]) => {
                    Some(shape.galley.job.wrap.max_width)
                }
                _ => None,
            })
            .collect();
        *cut.first().expect("the long name is drawn")
    };
    view.team = TeamChoice::Team(722);
    view.selected = Some(Selection::Player(722, 0));
    let list = room(&mut window, &mut view);
    press_squad(&mut window, &mut view);
    let table = teams.map(|team| {
        view.team = TeamChoice::Team(team);
        view.selected = Some(Selection::Player(team, 0));
        room(&mut window, &mut view)
    });
    assert_eq!(table, [list; 3]);
}

// The groups' left edges and the frozen columns' right edge end at the
// last row's bottom when the rows end above the frame's (the draft's
// edges are cell borders), and inside the frame when the rows run past
// it.
// SE-GUI-95
#[test]
fn the_edges_end_at_the_last_row() {
    let path = gd_named("squad_edges_end");
    // The vertical lines starting inside the table's rect (the window's
    // other lines stand above it), and the table's rect, in a window
    // `height` high.
    let edges = |height: f32| {
        let mut view = SaveView::new();
        view.open(&path);
        view.selected = Some(Selection::Player(722, 0));
        let mut window = Headless::sized(1600.0, height);
        press_squad(&mut window, &mut view);
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let visuals = window.ctx.global_style().visuals.clone();
        let table = table_rect(&shapes, visuals.extreme_bg_color);
        let band_bottom = heading_bounds(&nodes, "#").y1;
        let lines: Vec<(f32, f32)> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, .. }
                    if points[0].x == points[1].x
                        && points[0].x > table.min.x
                        && points[0].x < table.max.x
                        && points[0].y.min(points[1].y) >= table.min.y - 0.5 =>
                {
                    Some((points[0].y.min(points[1].y), points[0].y.max(points[1].y)))
                }
                _ => None,
            })
            .collect();
        (table, lines, band_bottom)
    };
    // /gd/'s 23 rows under the group row and the column headings' row.
    let rows_bottom = |band_bottom: f64| band_bottom + 23.0 * 20.0;

    let (table, lines, band_bottom) = edges(DEFAULT_PANE.y);
    assert!(
        rows_bottom(band_bottom) < f64::from(table.max.y) - 20.0,
        "premise: the rows end above the frame's bottom"
    );
    assert!(
        lines.len() >= 3,
        "premise: the frozen edge and the groups' edges in view, got {lines:?}"
    );
    for &(_, end) in &lines {
        assert!(
            (f64::from(end) - rows_bottom(band_bottom)).abs() < 0.5,
            "an edge ends at the last row's bottom ({}), not at {end}",
            rows_bottom(band_bottom)
        );
    }

    let (table, lines, band_bottom) = edges(400.0);
    assert!(
        rows_bottom(band_bottom) > f64::from(table.max.y),
        "premise: the rows run past the frame's bottom"
    );
    assert!(
        lines.len() >= 3,
        "premise: the edges in view, got {lines:?}"
    );
    for &(_, end) in &lines {
        assert!(
            end <= table.max.y + 0.5,
            "an edge ends inside the frame ({}), not at {end}",
            table.max.y
        );
    }
}

// With every group unticked the headings' band and the rows' lines end at
// Pos, the last column, and the lines have the draft's grey.
#[test]
fn a_narrow_tables_band_and_lines_end_at_its_last_column() {
    let path = gd_named("squad_narrow");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_groups.clear();
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    // The number, the name and Pos.
    let last = table.min.x + 30.0 + 180.0 + 44.0;
    assert!(last < table.max.x - 100.0, "premise: the frame is wider");
    let lines: Vec<f32> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke }
                if points[0].y == points[1].y
                    && points[0].y > table.min.y
                    && points[0].y < table.max.y
                    && stroke.color == palette(&visuals).faint_fill =>
            {
                Some(points[0].x.max(points[1].x))
            }
            _ => None,
        })
        .collect();
    assert!(lines.len() > 10, "premise: the rows' lines, got {lines:?}");
    let bands: Vec<f32> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == visuals.panel_fill
                    && (shape.rect.min.y - table.min.y).abs() < 3.0 =>
            {
                Some(shape.rect.max.x)
            }
            _ => None,
        })
        .collect();
    assert_eq!(bands.len(), 1, "premise: the headings' band");
    for right in lines.into_iter().chain(bands) {
        assert!((right - last).abs() < 2.5, "ends at {right}, not {last}");
    }
}

// Scrolled to the table's right and bottom ends, the frozen columns and
// both heading rows stand where they stood; the last row and the last
// column come into view and the first row leaves it.
// SE-GUI-95
#[test]
fn the_frozen_columns_and_headings_stay_put() {
    let path = gd_named("squad_scrolled");
    let file = EditFile::load(&path).unwrap();
    // The last rostered slot's player (the last row) and the last
    // column's heading.
    let last = file
        .team(722)
        .unwrap()
        .roster
        .iter()
        .rfind(|slot| slot.player_id != 0)
        .expect("a last player")
        .player_id;
    let last_name = format!("P{last}");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Small enough that the table scrolls both ways.
    let mut window = Headless::sized(588.0, 400.0);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        nodes
            .iter()
            .all(|node| node.value() != Some(last_name.as_str())),
        "premise: the last row is below the fold"
    );
    assert!(
        nodes.iter().all(|node| node.value() != Some("Long Ranger")),
        "premise: the last column is past the right edge"
    );
    let heading = |nodes: &[accesskit::Node], text: &str| label_bounds(nodes, text);
    let before: Vec<accesskit::Rect> = ["#", "Name", "Pos", "Main stats"]
        .iter()
        .map(|text| heading(&nodes, text))
        .collect();
    // A frozen cell's x: a name's left edge.
    let name_x = heading(&nodes, "P72202").x0;

    // Wheel to both ends, the pointer over the table.
    let at = egui::pos2(300.0, 300.0);
    let wheel = || {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(-400.0, -400.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    };
    let mut nodes = Vec::new();
    let mut in_view = false;
    for _ in 0..60 {
        let (_, drawn, _) = window.frame(wheel(), |ui| show(ui, &mut view, &|| Vec::new()));
        nodes = drawn;
        in_view = nodes
            .iter()
            .any(|node| node.value() == Some(last_name.as_str()))
            && nodes.iter().any(|node| node.value() == Some("Long Ranger"));
        if in_view {
            break;
        }
    }
    assert!(in_view, "the table never reached its right and bottom ends");
    // The wheel's rest drains over the next frames.
    for _ in 0..20 {
        nodes = drain_frame(&mut window, &mut view);
        in_view = nodes
            .iter()
            .any(|node| node.value() == Some(last_name.as_str()))
            && nodes.iter().any(|node| node.value() == Some("Long Ranger"));
    }
    assert!(in_view, "the last row and column left the view again");

    for (text, was) in ["#", "Name", "Pos"].iter().zip(before.iter()) {
        assert!(
            bounds_near(heading(&nodes, text), *was, 0.5),
            "the {text} heading stands where it stood"
        );
    }
    // The group row keeps its place: the earlier groups' names left the
    // view with their columns. Tricks' title sticks at the frozen
    // columns' edge while its run is only partly in view — its first
    // column stands half under the frozen columns — while COM playing
    // styles' run is fully in view and its title stands over its first
    // column.
    let frozen_right = heading(&nodes, "#").x0 + 254.0;
    let tricks = heading(&nodes, "Tricks");
    assert!(
        (tricks.x0 - (frozen_right + 4.0)).abs() < 0.5 && tricks.y0 == before[3].y0,
        "Tricks' group heading sticks at the frozen edge in its row"
    );
    assert!(
        heading(&nodes, "Cut Behind & Turn").x0 < frozen_right,
        "premise: Tricks' first column is half under the frozen columns"
    );
    let com = heading(&nodes, "COM playing styles");
    let trickster = heading(&nodes, "Trickster");
    assert!(
        (com.x0 - (trickster.x0 + 4.0)).abs() < 0.5 && com.y0 == before[3].y0,
        "COM playing styles' group heading stands over its first column"
    );
    for title in ["General info", "Main stats", "Playable positions"] {
        assert!(
            nodes.iter().all(|node| node.value() != Some(title)),
            "{title}'s group heading scrolled out with its columns"
        );
    }
    // The last row's cells: its name still at the frozen column's x.
    assert!(
        (label_bounds(&nodes, &last_name).x0 - name_x).abs() < 0.5,
        "the name column stays at the left edge"
    );
    assert!(
        nodes.iter().all(|node| node.value() != Some("P72202")),
        "the first row is out of view"
    );
}

// A cell is the same node to Windows' accessibility before and after a
// scroll takes a column out of view. With ids counted from the first
// column drawn, every cell on screen would be another node, which took
// Windows about two frames' time as each scroll began.
#[test]
fn a_cell_keeps_its_node_when_a_column_leaves_the_view() {
    let (mut view, mut window) = squad_selection_window("squad_cell_node", 1282.0, 700.0);
    let wheel = |points: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(-points, 0.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    let mut cell_nodes = |events: Vec<egui::Event>| {
        for event in events {
            window.frame(vec![event], |ui| show(ui, &mut view, &|| Vec::new()));
        }
        for _ in 0..20 {
            drain_frame(&mut window, &mut view);
        }
        let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let nodes: Vec<accesskit::Node> = ids.iter().map(|(_, node)| node.clone()).collect();
        let cells = [("Low Pass", Role::Label), ("Captain", Role::RadioButton)];
        let found = cells.map(|(heading, role)| {
            let cell = cell_in_row(&nodes, "P72209", heading, role);
            let (id, _) = ids
                .iter()
                .find(|(_, node)| node.role() == role && node.bounds() == cell.bounds())
                .expect("the cell's node is the frame's");
            *id
        });
        (found, has_heading(&nodes, "Age"))
    };
    let (before, age_shown) = cell_nodes(Vec::new());
    assert!(age_shown, "premise: the Age column is in view");
    let over = egui::Event::PointerMoved(egui::pos2(800.0, 300.0));
    let (after, age_shown) = cell_nodes(vec![over, wheel(70.0)]);
    assert!(
        !age_shown,
        "premise: the scroll took the Age column out of view"
    );
    assert_eq!(after, before);
}

// Scrolled by exactly the first column's width, the table hides that column
// whole behind the frozen ones, and a screen reader finds neither its heading
// nor its cells.
#[test]
fn a_column_that_ends_at_the_frozen_ones_is_not_drawn() {
    let (mut view, mut window) = squad_selection_window("squad_hidden_column", 1282.0, 500.0);
    // Their columns are a whole number of points wide, and a scroll is one too.
    view.squad_groups = vec!["abilities".to_owned(), "skills".to_owned()];
    let nodes = draw(&mut window, &mut view);
    let headings = column_headings(&nodes);
    let [_, _, (_, pos), (hidden, first), (next, _), ..] = &headings[..] else {
        panic!("two columns after Pos");
    };
    let nodes = wheel_by(
        &mut window,
        &mut view,
        egui::vec2((first.x1 - pos.x1) as f32, 0.0),
    );
    assert_eq!(
        heading_bounds(&nodes, next).x0,
        pos.x1,
        "premise: {next} starts where {hidden} ends, at the frozen columns"
    );
    assert!(!has_heading(&nodes, hidden), "{hidden}'s heading");
    let cells = row_cells(&nodes, "P72203");
    let after_pos = cells[3].bounds().expect("the first scrolled cell's bounds");
    assert_eq!(
        after_pos.x0, pos.x1,
        "{next}'s cell comes right after Pos's"
    );
}

// The frozen cells and the groups' names are the same nodes too: a row's `#`,
// name and Pos once a row above it left the view, and a group's name once a
// group before it did.
#[test]
fn the_frozen_cells_and_the_groups_names_keep_their_nodes_through_a_scroll() {
    let (mut view, mut window) = squad_selection_window("squad_frozen_node", 1282.0, 500.0);
    let mut ids_after = |by: egui::Vec2| {
        wheel_by(&mut window, &mut view, by);
        let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let nodes: Vec<accesskit::Node> = ids.iter().map(|(_, node)| node.clone()).collect();
        let id_at = |bounds: Option<accesskit::Rect>| {
            let found = ids
                .iter()
                .find(|(_, node)| node.role() == Role::Label && node.bounds() == bounds);
            found.expect("a label of the frame").0
        };
        let frozen: Vec<_> = row_cells(&nodes, "P72209")
            .into_iter()
            .take(3)
            .map(|cell| (cell.value().map(str::to_owned), id_at(cell.bounds())))
            .collect();
        let group = id_at(Some(label_bounds(&nodes, "Playable positions")));
        let first_row = squad_rows(&nodes).remove(0).1;
        let general = label_value(&nodes, "General info");
        (frozen, group, first_row, general)
    };
    let (frozen, group, first_row, general) = ids_after(egui::Vec2::ZERO);
    let texts: Vec<_> = frozen.iter().map(|(text, _)| text.as_deref()).collect();
    assert_eq!(
        texts,
        [Some("09"), Some("P72209"), Some("CB")],
        "premise: 72209's `#`, name and Pos"
    );
    assert!(general, "premise: General info's columns are in view");
    let (frozen_after, group_after, first_row_after, general) = ids_after(egui::vec2(200.0, 20.0));
    assert_ne!(first_row, first_row_after, "premise: a row left the view");
    assert!(!general, "premise: a group's name left it");
    assert_eq!(frozen_after, frozen, "72209's frozen cells");
    assert_eq!(group_after, group, "the name of Playable positions");
}

// Scrolled by steps that are no whole number of pixels, a heading keeps
// its place over its column's cells at every frame.
// SE-GUI-95
#[test]
fn a_heading_scrolls_with_its_column() {
    let (mut view, mut window) = squad_selection_window("squad_heading_scroll", 1282.0, 700.0);
    let middle = |bounds: accesskit::Rect| (bounds.x0 + bounds.x1) / 2.0;
    let mut placed = Vec::new();
    for _ in 0..40 {
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(-3.3, 0.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        let over = egui::Event::PointerMoved(egui::pos2(800.0, 300.0));
        let (_, nodes, _) = window.frame(vec![over, wheel], |ui| {
            show(ui, &mut view, &|| Vec::new());
        });
        let heading = middle(heading_bounds(&nodes, "Low Pass"));
        let cell = cell_in_row(&nodes, "P72209", "Low Pass", Role::Label);
        let cell = middle(cell.bounds().expect("a drawn cell has bounds"));
        placed.push((heading, heading - cell));
    }
    let (first, last) = (placed[0].0, placed[placed.len() - 1].0);
    assert!(first - last > 50.0, "premise: the table scrolled");
    for (heading, from_cell) in placed {
        assert!(
            from_cell.abs() < 0.05,
            "at {heading}, {from_cell} points from its cell"
        );
    }
}

// A window wider and taller than the default: the table's left and
// right edges each move out by half the extra width past the head's,
// and its bottom down by the extra height, while the Team selector and
// the toggle's segments stay where they stand at the default.
// SE-GUI-95
#[test]
fn the_table_takes_the_wider_window() {
    let path = fixture(PesVersion::Pes21, "squad_wide");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let (extra_w, extra_h) = (400.0_f32, 120.0_f32);
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let extreme = window.ctx.global_style().visuals.extreme_bg_color;
    let table = table_rect(&shapes, extreme);
    let selector = selector_combo(nodes.iter()).bounds().expect("bounds");
    let segments = ["Stats", "Appearance", "Gameplan", "Squad"]
        .iter()
        .map(|label| segment(&nodes, label).bounds().expect("bounds"))
        .collect::<Vec<_>>();
    let head_right = title_right(&shapes, table.min.y);
    let gaps = (
        selector.x0 - f64::from(table.min.x),
        f64::from(table.max.x) - head_right,
    );

    let mut window = Headless::sized(DEFAULT_PANE.x + extra_w, DEFAULT_PANE.y + extra_h);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let big = table_rect(&shapes, extreme);
    let selector_big = selector_combo(nodes.iter()).bounds().expect("bounds");
    let head_right_big = title_right(&shapes, big.min.y);
    assert!(
        (selector_big.x0 - f64::from(big.min.x) - (gaps.0 + f64::from(extra_w) / 2.0)).abs() < 0.5,
        "the table's left edge moved out by half the extra width"
    );
    assert!(
        (f64::from(big.max.x) - head_right_big - (gaps.1 + f64::from(extra_w) / 2.0)).abs() < 0.5,
        "the table's right edge moved out by half the extra width"
    );
    assert!(
        (f64::from(big.max.y - table.max.y) - f64::from(extra_h)).abs() < 0.5,
        "the table's bottom moved down by the extra height"
    );
    for (label, was) in ["Stats", "Appearance", "Gameplan", "Squad"]
        .iter()
        .zip(segments.iter())
    {
        let now = segment(&nodes, label).bounds().expect("bounds");
        assert!(
            bounds_near(
                now,
                accesskit::Rect::new(
                    was.x0 + f64::from(extra_w) / 2.0,
                    was.y0,
                    was.x1 + f64::from(extra_w) / 2.0,
                    was.y1,
                ),
                0.5,
            ),
            "the {label} segment stays where it stands at the default"
        );
    }
    assert!(
        bounds_near(
            selector_big,
            accesskit::Rect::new(
                selector.x0 + f64::from(extra_w) / 2.0,
                selector.y0,
                selector.x1 + f64::from(extra_w) / 2.0,
                selector.y1,
            ),
            0.5,
        ),
        "the Team selector stays where it stands at the default"
    );
}

// The table's right edge ends where the other screens' frames do:
// `PANE_RIGHT` at the default window, and 14 before a wider window's
// edge.
// SE-GUI-95
#[test]
fn the_table_ends_where_the_other_screens_do() {
    let path = fixture(PesVersion::Pes21, "squad_right_edge");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let extreme = window.ctx.global_style().visuals.extreme_bg_color;
    let table = table_rect(&shapes, extreme);
    let head = title_right(&shapes, table.min.y);
    assert!(
        (f64::from(table.max.x) - f64::from(PANE_RIGHT)).abs() < 0.5,
        "the table ends at PANE_RIGHT ({})",
        table.max.x
    );
    assert!(
        (head - f64::from(PANE_RIGHT)).abs() < 0.5,
        "the title's separator ends at PANE_RIGHT ({head})"
    );

    let wide = DEFAULT_PANE.x + 400.0;
    let mut window = Headless::sized(wide, DEFAULT_PANE.y);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let table = table_rect(&shapes, extreme);
    assert!(
        (f64::from(table.max.x) - (f64::from(wide) - 14.0)).abs() < 0.5,
        "the table ends 14 before the wider window's edge ({})",
        table.max.x
    );
}

// In the fixture's edit 72203 gets an A at GK and a B at CB —
// positions whose POSITIONS index differs from their `playable`
// index — a Speed no other /gd/ player holds, and three cards (a
// skill, the trick Scissors Feint and a COM style); his row reads the
// letters, the stat and the checks on for those three cards alone,
// the A cell filled the rating green, the B's the selection colour
// and a C cell unfilled and weak.
// SE-GUI-95
#[test]
fn a_row_reads_the_positions_stats_and_cards() {
    let path = gd_named("squad_cells_cards");
    let aside = crate::view::abilities::shared_aside_cards(aatf::Rules::official().ruleset())
        .map(|(_, cards)| cards)
        .unwrap_or_default();
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill") as u8;
    assert!(
        aside.contains(&scissors),
        "premise: the official ruleset makes Scissors Feint a trick"
    );
    let speed = ABILITY_STATS
        .iter()
        .position(|stat| *stat == "speed")
        .expect("speed is an ability stat");
    // GK and CB, whose POSITIONS indices (0, 1) are not their `playable`
    // indices — a rating read at the POSITIONS index shows another
    // position's letter.
    let at_gk = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 0)
        .expect("GK's playable index");
    let at_cb = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 1)
        .expect("CB's playable index");
    assert_ne!(at_gk, 0, "premise: GK's indices differ");
    assert_ne!(at_cb, 1, "premise: CB's indices differ");

    let mut file = EditFile::load(&path).unwrap();
    let (skill, com, speed_value) = {
        let other = file.player(72204).unwrap().clone();
        let held: Vec<u8> = file
            .team(722)
            .unwrap()
            .roster
            .iter()
            .filter(|slot| slot.player_id != 0 && slot.player_id != 72203)
            .filter_map(|slot| file.player(slot.player_id))
            .filter_map(|player| player.stats.abilities()[speed])
            .collect();
        let value = (0..=u8::MAX)
            .find(|value| !held.contains(value))
            .expect("a Speed value no other /gd/ player holds");
        let skill = (0..SKILLS.len())
            .find(|&index| !aside.contains(&(index as u8)) && !other.skills.skills[index])
            .expect("a non-trick skill 72204 lacks");
        let com = (0..COM_STYLES.len())
            .find(|&index| !other.skills.com_styles[index])
            .expect("a COM style 72204 lacks");
        // The premises against 72204, the template every other /gd/
        // player clones: a cell read on his row would differ at every
        // field the edit touches.
        assert_ne!(
            other.positions.playable[at_gk], 2,
            "premise: 72204 has no A at GK"
        );
        assert_ne!(
            other.positions.playable[at_cb], 1,
            "premise: 72204 has no B at CB"
        );
        assert_ne!(
            other.stats.abilities()[speed],
            Some(value),
            "premise: 72204's Speed differs"
        );
        assert!(
            !other.skills.skills[skill],
            "premise: 72204 lacks the skill"
        );
        assert!(
            !other.skills.skills[usize::from(scissors)],
            "premise: 72204 lacks Scissors Feint"
        );
        assert!(
            !other.skills.com_styles[com],
            "premise: 72204 lacks the COM style"
        );
        let player = file.player_mut(72203).unwrap();
        player.positions.playable[at_gk] = 2;
        player.positions.playable[at_cb] = 1;
        player.stats.set_ability(speed, value);
        player.skills = pes_savefile::model::PlayerSkills::default();
        player.skills.skills[skill] = true;
        player.skills.skills[usize::from(scissors)] = true;
        player.skills.com_styles[com] = true;
        // A read at the POSITIONS index must not land on the A or the B
        // by chance.
        assert_ne!(
            player.positions.playable[0], 2,
            "premise: no A read at GK's POSITIONS index"
        );
        assert_ne!(
            player.positions.playable[1], 1,
            "premise: no B read at CB's POSITIONS index"
        );
        file.save(&path).unwrap();
        (skill, com, value)
    };
    let file = EditFile::load(&path).unwrap();
    let player = file.player(72203).unwrap();
    let slot = file
        .team(722)
        .unwrap()
        .roster
        .iter()
        .position(|slot| slot.player_id == 72203)
        .expect("72203 rostered") as u8;
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, slot));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The letters and the stat.
    assert_eq!(
        cell_in_row(&nodes, "P72203", "GK", Role::Label).value(),
        Some("A")
    );
    assert_eq!(
        cell_in_row(&nodes, "P72203", "CB", Role::Label).value(),
        Some("B")
    );
    assert_eq!(
        cell_in_row(&nodes, "P72203", "CF", Role::Label).value(),
        Some(RATINGS[usize::from(player.positions.playable[0])]),
        "CF's letter reads his playable[0]"
    );
    let stat_heading = stat_name(PesVersion::Pes21, "speed");
    assert_eq!(
        cell_in_row(&nodes, "P72203", &stat_heading, Role::Label).value(),
        Some(speed_value.to_string()).as_deref(),
        "his Speed under its column"
    );

    // The checks: on for the three cards alone.
    let cards = [
        card_name(SKILLS[skill]),
        card_name(SKILLS[usize::from(scissors)]),
        card_name(COM_STYLES[com]),
    ];
    for heading in &cards {
        assert_eq!(
            cell_in_row(&nodes, "P72203", heading, Role::CheckBox).toggled(),
            Some(accesskit::Toggled::True),
            "{heading} checked"
        );
    }
    let on = row_cells(&nodes, "P72203")
        .iter()
        .filter(|node| {
            node.role() == Role::CheckBox && node.toggled() == Some(accesskit::Toggled::True)
        })
        .count();
    assert_eq!(on, 3, "the three cards checked, every other check off");

    // The fills: A on its green, B on the selection colour, a C cell
    // unfilled with a weak letter.
    let visuals = window.ctx.global_style().visuals.clone();
    let palette = studio_core::theme::palette(&visuals);
    let a = cell_in_row(&nodes, "P72203", "GK", Role::Label)
        .bounds()
        .expect("bounds");
    let a_fill = rect_of_fill_at(&shapes, a, palette.rating_a_fill);
    assert!(
        (f64::from(a_fill.rect.min.x) - a.x0).abs() < 0.5
            && (f64::from(a_fill.rect.max.x) - a.x1).abs() < 0.5
            && (f64::from(a_fill.rect.min.y) - a.y0).abs() < 0.5
            && (f64::from(a_fill.rect.max.y) - a.y1).abs() < 0.5,
        "the A cell's own rect is filled the rating green"
    );
    let b = cell_in_row(&nodes, "P72203", "CB", Role::Label)
        .bounds()
        .expect("bounds");
    rect_of_fill_at(&shapes, b, visuals.selection.bg_fill);
    let c_index = (0..POSITIONS.len())
        .find(|&index| {
            let at = PLAYABLE_POSITIONS
                .iter()
                .position(|&p| p == index)
                .expect("a playable index");
            player.positions.playable[at] == 0
        })
        .expect("a C position of his");
    let c = cell_in_row(&nodes, "P72203", POSITIONS[c_index], Role::Label);
    assert_eq!(c.value(), Some("C"), "premise: an unfilled C cell");
    let c_bounds = c.bounds().expect("bounds");
    let c_centre = egui::pos2(
        ((c_bounds.x0 + c_bounds.x1) / 2.0) as f32,
        ((c_bounds.y0 + c_bounds.y1) / 2.0) as f32,
    );
    // The smallest opaque rect under it is the table's own fill: an A's
    // green or a B's selection rect would cover the cell tighter.
    let c_fill = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill != egui::Color32::TRANSPARENT && shape.rect.contains(c_centre) =>
            {
                Some((shape.fill, shape.rect.area()))
            }
            _ => None,
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).expect("areas"))
        .map(|(fill, _)| fill);
    assert_eq!(
        c_fill,
        Some(visuals.extreme_bg_color),
        "nothing but the table's fill under the C cell"
    );
    assert_eq!(
        painted_text_color(&shapes, "C", c_bounds),
        visuals.weak_text_color(),
        "the C letter paints in the weak colour"
    );
}

// The ruleset switched mid-session: under the official ruleset
// Scissors Feint heads a Tricks column; under dbc7, which names
// neither tricks nor free cards, the aside group is gone, Scissors
// Feint heads a Skills column, and every column heading's rect equals
// the one a fresh view opened under dbc7 draws — the widths measured
// under the first ruleset were not kept for the second's columns.
#[test]
fn the_widths_follow_the_ruleset() {
    let dbc7 = aatf::builtin("dbc7").expect("dbc7 is built in");
    assert!(
        crate::view::abilities::shared_aside_cards(dbc7.ruleset()).is_none(),
        "premise: dbc7 names no tricks and no free cards"
    );
    let path = fixture(PesVersion::Pes21, "squad_widths_ruleset");
    let dir = path.parent().expect("the fixture's folder").to_path_buf();

    // A corrected rules file imported under the same file name keeps the
    // ruleset's key, so the measure `widths` kept under it must be
    // forgotten: the correction moves Scissors Feint out of the aside
    // group, and the kept widths would land on the reordered held cards.
    std::fs::create_dir_all(dir.join("rules")).unwrap();
    let file = aatf::official_file().replacen("name: \"4cc Autumn 26\"", "name: \"4cc Cup 25\"", 1);
    assert!(
        file.contains("4cc Cup 25"),
        "premise: the name was replaced"
    );
    let correction = file.replacen("\"scissors_feint\", ", "", 1);
    assert_ne!(file, correction, "premise: the correction differs");
    std::fs::write(dir.join("rules").join("cup.4ccrules"), &file).unwrap();
    let picked = dir.join("picked").join("cup.4ccrules");
    std::fs::create_dir_all(picked.parent().unwrap()).unwrap();
    std::fs::write(&picked, &correction).unwrap();

    // No fixture player holds a card, so /gd/'s first slot's player is
    // given Scissors Feint and the longest-named skill after it: the
    // correction moves Scissors Feint from after every skill to before
    // that one, so the two cards change places and columns.
    let mut save = EditFile::load(&path).unwrap();
    let player_id = save.team(722).unwrap().roster[0].player_id;
    assert_ne!(player_id, 0, "premise: /gd/'s first slot is filled");
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill");
    let later = (scissors + 1..SKILLS.len())
        .max_by_key(|index| card_name(SKILLS[*index]).len())
        .expect("a skill after Scissors Feint");
    let player = save.player_mut(player_id).unwrap();
    player.skills = pes_savefile::model::PlayerSkills::default();
    player.skills.skills[scissors] = true;
    player.skills.skills[later] = true;
    save.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        label_value(&nodes, "Tricks"),
        "premise: the official ruleset's Tricks group"
    );

    view.aatf_ruleset = "dbc7".to_owned();
    let nodes = draw(&mut window, &mut view);
    for title in ["Tricks", "Free cards"] {
        assert!(!label_value(&nodes, title), "no {title} group under dbc7");
    }
    let expected = column_headings(&nodes);

    let mut fresh = SaveView::new();
    fresh.open(&path);
    fresh.aatf_ruleset = "dbc7".to_owned();
    fresh.selected = Some(Selection::Player(722, 0));
    press_squad(&mut window, &mut fresh);
    let fresh_nodes = draw(&mut window, &mut fresh);
    assert_eq!(
        column_headings(&fresh_nodes),
        expected,
        "every column heading's rect equals a fresh view's under dbc7"
    );
    let scissors = heading_bounds(&nodes, "Scissors Feint");
    let aggression = heading_bounds(&nodes, "Aggression");
    assert!(
        scissors.x0 >= aggression.x1 && scissors.x0 < label_bounds(&nodes, "COM playing styles").x0,
        "Scissors Feint heads a Skills column (past Ability stats, before COM)"
    );

    // The same view under the uncorrected import, its held cells measured
    // before the correction lands.
    view.data_dir = Some(dir.clone());
    view.imported = crate::session::rules::imported(Some(&dir));
    view.aatf_ruleset = "cup.4ccrules".to_owned();
    view.squad_cards = CardsShown::Owned;
    let before = held_cells(&mut window, &mut view);
    assert_eq!(before.len(), 2, "premise: the player's two held chips");

    view.rules_file_dialog = Box::new({
        let picked = picked.clone();
        move || Some(picked.clone())
    });
    view.rules_dialog = Some(crate::view::ruleset_picker::RulesDialog::Pick);
    for _ in 0..10 {
        draw(&mut window, &mut view);
        if view.notice.as_ref().is_some_and(|notice| {
            notice.text == "4cc Cup 25 imported, replacing the earlier import."
        }) {
            break;
        }
    }
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some("4cc Cup 25 imported, replacing the earlier import.")
    );

    // Read before any other view draws in this window: another view's
    // measure would replace the kept one.
    let kept = held_cells(&mut window, &mut view);

    // One fresh view under the correction, measured once for the premise
    // and the comparison.
    let mut corrected = SaveView::new();
    corrected.open(&path);
    corrected.data_dir = Some(dir.clone());
    corrected.squad_cards = CardsShown::Owned;
    corrected.selected = Some(Selection::Player(722, 0));
    pick_imported(&mut corrected, "cup.4ccrules", &correction);
    press_squad(&mut window, &mut corrected);
    let corrected_cells = held_cells(&mut window, &mut corrected);
    assert_eq!(
        corrected_cells.len(),
        2,
        "premise: the correction's two held chips"
    );

    // The premise compares the second chip's left edge alone, whatever
    // its name: under equal-width columns a swap of the two chips moves
    // no bound, where the (card, bounds) pairs would still differ.
    assert_ne!(
        before[1].1.x0, corrected_cells[1].1.x0,
        "premise: the two files draw the held cells at different bounds"
    );
    assert_eq!(
        kept, corrected_cells,
        "the held cells' bounds equal a fresh view's under the correction"
    );
}

/// The text shape painted for `text` inside the column headings' row
/// (`row` is any heading node's bounds — they all span the row). Pos
/// cells repeat the positions' codes in the body, so the row's y range
/// picks the heading.
fn painted_heading(
    shapes: &[egui::epaint::ClippedShape],
    row: accesskit::Rect,
    text: &str,
) -> egui::epaint::TextShape {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.job.text == text
                    && f64::from(shape.visual_bounding_rect().center().y) > row.y0
                    && f64::from(shape.visual_bounding_rect().center().y) < row.y1 =>
            {
                Some(shape.clone())
            }
            _ => None,
        })
        .next()
        .unwrap_or_else(|| panic!("no {text} heading painted"))
}

// The column headings' row on /gd/: a stat's heading reads upwards —
// its text centred across the column, its start 18 over the row's
// bottom — while a position's code, `#` and `Pos` read across and
// centred, their bottoms 15 over the row's bottom, and `Name` starts at
// its cell's left padding.
// SE-GUI-95
#[test]
fn the_headings_read_upwards() {
    let path = fixture(PesVersion::Pes21, "squad_headings_up");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Speed column is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let row = heading_bounds(&nodes, "#");
    let speed = stat_name(PesVersion::Pes21, "speed");
    let speed_shape = painted_heading(&shapes, row, &speed);
    assert_eq!(
        speed_shape.angle,
        -std::f32::consts::FRAC_PI_2,
        "the {speed} heading reads upwards"
    );
    let column = heading_bounds(&nodes, &speed);
    let visual = speed_shape.visual_bounding_rect();
    assert!(
        (f64::from(visual.center().x) - (column.x0 + column.x1) / 2.0).abs() < 0.5,
        "the {speed} text is centred across its column"
    );
    assert!(
        (f64::from(visual.max.y) - (row.y1 - 18.0)).abs() < 0.5,
        "the {speed} text starts 18 over the row's bottom"
    );

    for text in ["CB", "#", "Pos"] {
        let shape = painted_heading(&shapes, row, text);
        assert_eq!(shape.angle, 0.0, "the {text} heading reads across");
        let column = heading_bounds(&nodes, text);
        let visual = shape.visual_bounding_rect();
        assert!(
            (f64::from(visual.center().x) - (column.x0 + column.x1) / 2.0).abs() < 0.5,
            "the {text} text is centred across its column"
        );
        assert!(
            (f64::from(visual.max.y) - (row.y1 - 15.0)).abs() < 0.5,
            "the {text} text's bottom stands 15 over the row's bottom"
        );
    }

    let name = painted_heading(&shapes, row, "Name");
    assert_eq!(name.angle, 0.0, "the Name heading reads across");
    let column = heading_bounds(&nodes, "Name");
    assert!(
        (f64::from(name.visual_bounding_rect().min.x) - column.x0 - 4.0).abs() < 1.5,
        "the Name text starts at its cell's left padding"
    );
}

// Scrolled from the table's left end to its right end in steps of the
// view's width, the column headings' row stays the height of the
// tallest upward heading over the whole table plus 18 — not the tallest
// in view — and the first body row starts at its bottom.
// SE-GUI-95
#[test]
fn the_headings_row_is_as_tall_as_the_longest_heading() {
    let path = fixture(PesVersion::Pes21, "squad_head_height");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let table = table_rect(&shapes, window.ctx.global_style().visuals.extreme_bg_color);
    // The scrollable view's width: the table minus the frozen columns.
    let step = table.width() - 254.0;
    let at = table.center();

    // The row's height (a heading node's bounds) and the tallest upward
    // heading painted, measured at each stop.
    let measure = |nodes: &[accesskit::Node], shapes: &[egui::epaint::ClippedShape]| {
        let row = heading_bounds(nodes, "#");
        let tallest = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if (shape.angle + std::f32::consts::FRAC_PI_2).abs() < 0.01 =>
                {
                    Some(f64::from(shape.visual_bounding_rect().height()))
                }
                _ => None,
            })
            .fold(0.0, f64::max);
        (row.y1 - row.y0, tallest)
    };
    // The first scrollable column's left edge, as a scroll marker.
    let first_left = |nodes: &[accesskit::Node]| column_headings(nodes)[3].1.x0;

    let mut stops = vec![measure(&nodes, &shapes)];
    let mut last_left = first_left(&nodes);
    let mut reached_end = false;
    for _ in 0..40 {
        window.frame(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(-step, 0.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
        // Let the rest of the scroll land before measuring.
        let mut nodes = Vec::new();
        let mut previous = f64::NAN;
        for _ in 0..30 {
            nodes = draw(&mut window, &mut view);
            let left = first_left(&nodes);
            if (left - previous).abs() < 0.5 {
                break;
            }
            previous = left;
        }
        if (first_left(&nodes) - last_left).abs() < 0.5 {
            reached_end = true;
            break;
        }
        last_left = first_left(&nodes);
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        stops.push(measure(&nodes, &shapes));
    }
    assert!(reached_end, "the table reached its right end");
    let nodes = draw(&mut window, &mut view);
    assert!(
        has_heading(&nodes, "Long Ranger"),
        "premise: the last column is in view at the right end"
    );

    let row_height = stops[0].0;
    for (height, _) in &stops {
        assert!(
            (height - row_height).abs() < 0.5,
            "the row's height is the same at every stop"
        );
    }
    let tallest = stops
        .iter()
        .map(|&(_, tallest)| tallest)
        .fold(0.0, f64::max);
    let shortest = stops
        .iter()
        .map(|&(_, tallest)| tallest)
        .fold(f64::MAX, f64::min);
    assert!(
        tallest - shortest > 0.5,
        "premise: the tallest heading in view differs between stops ({shortest} vs {tallest})"
    );
    assert!(
        (row_height - (tallest + 18.0)).abs() < 0.5,
        "the row ({row_height}) is as tall as the longest heading plus 18"
    );
    // The first body row's top stands at the row's bottom: its cells'
    // centres sit 10 under it.
    let row = heading_bounds(&nodes, "#");
    let place = label_bounds(&nodes, "01");
    assert!(
        ((place.y0 + place.y1) / 2.0 - (row.y1 + 10.0)).abs() < 0.5,
        "the first body row starts at the headings row's bottom"
    );
}

// Weak Foot Accuracy's column is as wide as its one-digit values plus
// padding — the upward heading's line height plus 4 a side — not its
// heading's width across.
// SE-GUI-95
#[test]
fn an_upward_column_is_as_narrow_as_its_values() {
    let path = fixture(PesVersion::Pes21, "squad_narrow_column");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let column = heading_bounds(&nodes, "Weak Foot Accuracy");
    let galley = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "Weak Foot Accuracy" => {
                Some(shape.galley.clone())
            }
            _ => None,
        })
        .next()
        .expect("the Weak Foot Accuracy heading's galley");
    let width = column.x1 - column.x0;
    assert!(
        galley.rect.width() > 40.0,
        "premise: the heading is wide across ({})",
        galley.rect.width()
    );
    assert!(
        (width - (f64::from(galley.rect.height()) + 8.0)).abs() < 0.5,
        "the column is the text's line height plus 4 a side, not {width}"
    );
    assert!(
        width < f64::from(galley.rect.width()),
        "the column is narrower than the heading across"
    );
}

// A heading's tooltip opens as soon as egui can draw it, with no hover
// delay: Speed's reads its full name, CB's its position spelled out, Pos's
// `Registered position`, Form's on this PES 2021 save `Conditioning`, the
// game's name; `#` gets none.
// SE-GUI-95
#[test]
fn a_headings_tooltip_opens_at_once() {
    let path = fixture(PesVersion::Pes21, "squad_head_tip");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Speed column is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    // The harness zeroes every tooltip's delay; restoring egui's
    // default leaves the headings' own way of showing it as the only
    // way a tooltip opens at once.
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.5);
    press_squad(&mut window, &mut view);

    let count = |nodes: &[accesskit::Node], text: &str| {
        nodes.iter().filter(|n| n.value() == Some(text)).count()
    };
    let away = egui::pos2(5.0, 5.0);
    for (heading, text, added) in [
        ("Speed", "Speed", true),
        ("CB", "Centre Back", true),
        ("Pos", "Registered position", true),
        ("Conditioning", "Conditioning", true),
        ("#", "#", false),
    ] {
        let nodes = draw(&mut window, &mut view);
        let bounds = heading_bounds(&nodes, heading);
        let at = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        // Rest on the heading so its tooltip is up, then leave for one
        // frame, then land on it again.
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        idle_frames(&mut window, &mut view, 8);
        let (_, away_nodes, _) = window.frame(vec![egui::Event::PointerMoved(away)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        // egui measures a freshly opened popup in a sizing pass, so the
        // tooltip's node joins the tree on the frame after the pointer
        // lands — with no hover delay, not thirty frames later.
        let on_nodes = draw(&mut window, &mut view);
        assert_eq!(
            count(&on_nodes, text),
            count(&away_nodes, text) + usize::from(added),
            "{heading}'s tooltip {text:?} opens as soon as the pointer lands on it"
        );
    }
}

// A tooltip open on a heading fits the name it shows: with the pointer at rest
// there, a screen reader's press on a group's box puts another column under it,
// and that one's longer name stays on one line.
#[test]
fn a_headings_open_tooltip_fits_the_name_that_replaces_its_own() {
    let (mut view, mut window) = squad_selection_window("squad_tip_width", 1600.0, DEFAULT_PANE.y);
    view.squad_groups = vec!["main".to_owned(), "abilities".to_owned()];
    let (short, long) = ("Captain", stat_name(PesVersion::Pes21, ABILITY_STATS[0]));
    let nodes = draw(&mut window, &mut view);
    let cell = heading_bounds(&nodes, short);
    let at = egui::pos2(cell.x0 as f32 + 5.0, cell.y0 as f32 + 5.0);
    window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    // How many lines the tooltip gives `name`. The tooltip's text reads across,
    // and the two headings upwards.
    let tip_lines = |window: &mut Headless, view: &mut SaveView, name: &str| -> Vec<usize> {
        idle_frames(window, view, 5);
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let lines = |clipped: &egui::epaint::ClippedShape| match &clipped.shape {
            egui::Shape::Text(text) if text.angle == 0.0 && text.galley.job.text == name => {
                Some(text.galley.rows.len())
            }
            _ => None,
        };
        shapes.iter().filter_map(lines).collect()
    };
    assert_eq!(
        tip_lines(&mut window, &mut view, short),
        [1],
        "premise: {short}'s tooltip is open"
    );

    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (id, _) = ids
        .iter()
        .find(|(_, node)| node.role() == Role::CheckBox && node.label() == Some("Main stats"))
        .expect("Main stats' box");
    action_click(&mut window, &mut view, *id);
    let nodes = draw(&mut window, &mut view);
    let cell = heading_bounds(&nodes, &long);
    assert!(
        !has_heading(&nodes, short) && (cell.x0..cell.x1).contains(&f64::from(at.x)),
        "premise: the pointer is on {long}'s heading now"
    );
    assert_eq!(
        tip_lines(&mut window, &mut view, &long),
        [1],
        "{long} on one line"
    );
}

/// Squad open on /gd/ in a window `width` by `height`, its players named
/// `P<id>` and the roster slots the selection tests use asserted.
fn squad_selection_window(test: &str, width: f32, height: f32) -> (SaveView, Headless) {
    let path = gd_named(test);
    let mut view = SaveView::new();
    view.open(&path);
    for (slot, id) in [
        (2, 72203),
        (5, 72206),
        (7, 72208),
        (8, 72209),
        (9, 72210),
        (11, 72212),
        (14, 72215),
    ] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(722, slot),
            Some(id),
            "premise: /gd/'s slot {slot} holds player {id}"
        );
    }
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(width, height);
    press_squad(&mut window, &mut view);
    (view, window)
}

/// `player_id`'s roster slot on `team`.
fn slot_of(view: &SaveView, team: u32, player_id: u32) -> u8 {
    view.session
        .as_ref()
        .unwrap()
        .file()
        .team(team)
        .unwrap()
        .roster
        .iter()
        .position(|slot| slot.player_id == player_id)
        .expect("rostered") as u8
}

/// The wheel turned `points` down over the table and the scroll run to its end: the last
/// frame's nodes.
fn wheel_down(window: &mut Headless, view: &mut SaveView, points: f32) -> Vec<accesskit::Node> {
    wheel_by(window, view, egui::vec2(0.0, points))
}

/// `wheel_down` both ways: the table scrolled `by` that much right and down.
fn wheel_by(window: &mut Headless, view: &mut SaveView, by: egui::Vec2) -> Vec<accesskit::Node> {
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: -by,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::NONE,
    };
    // Right of a list open beside its cell, which would take the wheel.
    let over = egui::Event::PointerMoved(egui::pos2(1100.0, 300.0));
    window.frame(vec![over, wheel], |ui| show(ui, view, &|| Vec::new()));
    let mut nodes = Vec::new();
    for _ in 0..20 {
        nodes = drain_frame(window, view);
    }
    nodes
}

// The wheel scrolls the rows while some are out of view, and the columns once
// they all fit, the room that the bar under them takes counted.
// SE-GUI-127
#[test]
fn the_wheel_scrolls_sideways_once_every_row_is_in_view() {
    let tall = DEFAULT_PANE.y;
    let (mut view, mut window) = squad_selection_window("squad_wheel_room", DEFAULT_PANE.x, tall);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let table = table_rect(&shapes, window.ctx.global_style().visuals.extreme_bg_color);
    let rows_bottom = heading_bounds(&nodes, "#").y1 as f32 + 23.0 * 20.0;
    let bar = egui::style::ScrollStyle::solid().allocated_width();
    let spare = table.max.y - bar - rows_bottom;
    assert!(spare > 20.0, "premise: every row fits by default: {spare}");
    for (height, moved) in [
        (tall, (40.0, 0.0)),
        (tall - spare + 2.0, (40.0, 0.0)),
        // The rows end just where their room does.
        (tall - spare, (40.0, 0.0)),
        // Two points short, which the wheel scrolls and no more.
        (tall - spare - 2.0, (0.0, 2.0)),
        (tall - spare - 100.0, (0.0, 40.0)),
    ] {
        let (mut view, mut window) =
            squad_selection_window("squad_wheel_sideways", DEFAULT_PANE.x, height);
        let place = |nodes: &[accesskit::Node]| {
            let x = heading_bounds(nodes, "GK").x0;
            (x, label_bounds(nodes, "P72206").y0)
        };
        let before = place(&draw(&mut window, &mut view));
        let after = place(&wheel_down(&mut window, &mut view, 40.0));
        let by = (before.0 - after.0, before.1 - after.1);
        assert!(
            (by.0 - moved.0).abs() < 1.5 && (by.1 - moved.1).abs() < 1.5,
            "{height} high: moved by {by:?}, not {moved:?}"
        );
    }
}

/// How far `name`'s cell under `heading` is from being half covered by the
/// headings over it and, but for a Pos cell, by the frozen columns left of it.
fn to_half_covered(nodes: &[accesskit::Node], name: &str, heading: &str) -> egui::Vec2 {
    let edge = heading_bounds(nodes, "Pos");
    let cell = table_cell_bounds(nodes, name, heading);
    egui::vec2(
        ((cell.x0 + cell.x1) / 2.0 - edge.x1) as f32,
        ((cell.y0 + cell.y1) / 2.0 - edge.y1) as f32,
    )
}

/// Whether a part of `name`'s cell under `heading` stands clear of the
/// headings and of the frozen columns.
fn cell_shows(nodes: &[accesskit::Node], name: &str, heading: &str) -> bool {
    let drawn = |node: &accesskit::Node| node.role() == Role::Label && node.value() == Some(name);
    if !nodes.iter().any(drawn) || !has_heading(nodes, heading) {
        return false;
    }
    let edge = heading_bounds(nodes, "Pos");
    let cell = table_cell_bounds(nodes, name, heading);
    cell.y1 > edge.y1 + 0.5 && (heading == "Pos" || cell.x1 > edge.x1 + 0.5)
}

/// Each cell selected apart, as its roster slot and its column's key.
fn cells_apart(view: &SaveView) -> Vec<(u8, String)> {
    view.squad_cell
        .apart
        .iter()
        .map(|cell| (cell.slot, cell.key.clone()))
        .collect()
}

/// 72203's `heading` cell clicked, 72206's and 72210's names
/// Ctrl+clicked: the cells-apart scene the tests share.
fn pick_apart_names(window: &mut Headless, view: &mut SaveView, heading: &str) {
    typing::pick_cells(
        window,
        view,
        &[
            ("P72203", heading, false),
            ("P72206", "Name", true),
            ("P72210", "Name", true),
        ],
    );
}

/// A click, or a Ctrl+click with `ctrl`, on `name`'s row's Label cell
/// under `heading`, using the already drawn `nodes` for its place.
fn click_squad_label(
    window: &mut Headless,
    view: &mut SaveView,
    nodes: &[accesskit::Node],
    name: &str,
    heading: &str,
    ctrl: bool,
) {
    let cell = cell_in_row(nodes, name, heading, Role::Label);
    if ctrl {
        ctrl_click(window, cell, view);
    } else {
        click(window, cell, view);
    }
}

/// The Squad selection's painted cell rects, `(washed, edged)`: the
/// washed cells in the selection colour at the draft's alpha and the
/// active cells edged two points wide in the selection stroke, each
/// filtered to a body row's height so the toggle's own paint stays out.
fn selection_paint(
    shapes: &[egui::epaint::ClippedShape],
    visuals: &egui::Visuals,
) -> (Vec<egui::Rect>, Vec<egui::Rect>) {
    let wash_fill = visuals.selection.bg_fill.gamma_multiply(112.0 / 255.0);
    let mut washed = Vec::new();
    let mut edged = Vec::new();
    for clipped in shapes {
        let egui::Shape::Rect(shape) = &clipped.shape else {
            continue;
        };
        if (shape.rect.height() - 20.0).abs() > 0.5 {
            continue;
        }
        if shape.fill == wash_fill {
            washed.push(shape.rect);
        }
        if (shape.stroke.width - 2.0).abs() < 0.01
            && shape.stroke.color == visuals.selection.stroke.color
        {
            edged.push(shape.rect);
        }
    }
    (washed, edged)
}

/// Whether the painted `rect` is the cell whose AccessKit `bounds` are
/// given, within half a point a side.
fn painted_cell(rect: egui::Rect, bounds: accesskit::Rect) -> bool {
    (f64::from(rect.min.x) - bounds.x0).abs() <= 0.5
        && (f64::from(rect.min.y) - bounds.y0).abs() <= 0.5
        && (f64::from(rect.max.x) - bounds.x1).abs() <= 0.5
        && (f64::from(rect.max.y) - bounds.y1).abs() <= 0.5
}

/// The bounds of `name`'s row's cell under `heading`: the column's x
/// span from its heading's node, the row's 20-point y span from its
/// Name node (a frozen Name label's own node is only as wide as its text).
fn table_cell_bounds(nodes: &[accesskit::Node], name: &str, heading: &str) -> accesskit::Rect {
    let column = heading_bounds(nodes, heading);
    let row = label_bounds(nodes, name);
    let centre = (row.y0 + row.y1) / 2.0;
    accesskit::Rect::new(column.x0, centre - 10.0, column.x1, centre + 10.0)
}

/// Assert each of `names`' `#` and Name cells is or is not filled in
/// the selection colour, as `filled` says.
fn assert_row_fills(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    visuals: &egui::Visuals,
    names: &[&str],
    filled: bool,
) {
    for name in names {
        for heading in ["#", "Name"] {
            assert_eq!(
                cell_filled(
                    shapes,
                    table_cell_bounds(nodes, name, heading),
                    visuals.selection.bg_fill,
                ),
                filled,
                "{name}'s {heading} cell filled is {filled}"
            );
        }
    }
}

/// The filled `#` or Name cells painted in the frozen columns: a group
/// row's two picked cells and nothing else there shares their fill.
fn picked_fill_count(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    visuals: &egui::Visuals,
) -> usize {
    let right = heading_bounds(nodes, "Pos").x1;
    shapes
        .iter()
        .filter(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => {
                shape.fill == visuals.selection.bg_fill
                    && (shape.rect.height() - 20.0).abs() <= 0.5
                    && f64::from(shape.rect.max.x) <= right + 0.5
            }
            _ => false,
        })
        .count()
}

/// Whether a rect of `fill` painted over the centre of `bounds` covers
/// the whole cell: a group row's filled `#` or Name cell.
fn cell_filled(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
    fill: egui::Color32,
) -> bool {
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => {
            shape.fill == fill && shape.rect.contains(centre) && painted_cell(shape.rect, bounds)
        }
        _ => false,
    })
}

// A plain click picks its cell and its player: the cell is the only washed
// one and carries the active edge, no # or Name cell fills, and a second
// click moves both marks. Scrolled down two rows, the marks still stand on
// the clicked cell rather than at the row's unscrolled y.
// SE-GUI-108
#[test]
fn a_click_picks_the_active_cell_and_its_player() {
    let check =
        |window: &mut Headless, view: &mut SaveView, name: &str, heading: &str, slot: u8| {
            let nodes = draw(window, view);
            click_squad_label(window, view, &nodes, name, heading, false);
            assert_eq!(view.selected, Some(Selection::Player(722, slot)));
            assert!(view.group.is_empty(), "no group after a plain click");
            let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
            let visuals = window.ctx.global_style().visuals.clone();
            let cell = table_cell_bounds(&nodes, name, heading);
            let (washed, edged) = selection_paint(&shapes, &visuals);
            assert_eq!(washed.len(), 1, "the clicked cell alone is washed");
            assert!(
                washed.iter().any(|&rect| painted_cell(rect, cell)),
                "the wash stands on the clicked cell's rect"
            );
            assert_eq!(edged.len(), 1, "the clicked cell alone is edged");
            assert!(
                edged.iter().any(|&rect| painted_cell(rect, cell)),
                "the active edge stands on the clicked cell's rect"
            );
            for frozen in ["#", "Name"] {
                let bounds = table_cell_bounds(&nodes, name, frozen);
                assert!(
                    !cell_filled(&shapes, bounds, visuals.selection.bg_fill),
                    "no {frozen} cell fills without players selected together"
                );
            }
            assert_eq!(
                picked_fill_count(&shapes, &nodes, &visuals),
                0,
                "no row's # or Name cell is filled"
            );
        };
    let (mut view, mut window) =
        squad_selection_window("squad_click_active", 1600.0, DEFAULT_PANE.y);
    check(&mut window, &mut view, "P72206", "Speed", 5);
    check(&mut window, &mut view, "P72215", "Offensive Awareness", 14);

    // A short window, scrolled down two rows before the click.
    let (mut view, mut window) = squad_selection_window("squad_click_scrolled", 1600.0, 400.0);
    let nodes = draw(&mut window, &mut view);
    assert!(
        nodes.iter().all(|node| node.value() != Some("P72223")),
        "premise: the last row is out of view at first"
    );
    let before = label_bounds(&nodes, "P72203").y0;
    let nodes = wheel_down(&mut window, &mut view, 40.0);
    assert!(
        (before - label_bounds(&nodes, "P72203").y0 - 40.0).abs() < 0.5,
        "premise: the table scrolled down two rows"
    );
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Speed", false);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let cell = table_cell_bounds(&nodes, "P72206", "Speed");
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, cell)),
        "the scrolled wash stands on the clicked cell's rect"
    );
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "the scrolled active edge stands on the clicked cell's rect"
    );
}

// Ctrl+clicking two names after 72203's Offensive Awareness selects the
// three cells apart: their # and Name cells fill, their Offensive
// Awareness cells alone wash, and the last pressed cell is active. Taking
// one out moves the active cell to a remaining cell; a plain click ends
// the cells apart and selects the pressed cell alone.
// SE-GUI-108
#[test]
fn ctrl_click_selects_players_together_in_the_active_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_ctrl_selection", 1600.0, DEFAULT_PANE.y);
    pick_apart_names(&mut window, &mut view, "Offensive Awareness");
    assert_eq!(view.group, vec![(722, 9), (722, 5), (722, 2)]);
    assert_eq!(view.selected, Some(Selection::Player(722, 9)));

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert_row_fills(
        &shapes,
        &nodes,
        &visuals,
        &["P72203", "P72206", "P72210"],
        true,
    );
    assert_row_fills(&shapes, &nodes, &visuals, &["P72204", "P72205"], false);
    assert_eq!(
        picked_fill_count(&shapes, &nodes, &visuals),
        6,
        "the three rows' # and Name cells alone are filled"
    );
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(
        washed.len(),
        3,
        "the three Offensive Awareness cells alone wash"
    );
    for name in ["P72203", "P72206", "P72210"] {
        let cell = table_cell_bounds(&nodes, name, "Offensive Awareness");
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "{name}'s Offensive Awareness cell is washed"
        );
    }
    let active = table_cell_bounds(&nodes, "P72210", "Offensive Awareness");
    assert_eq!(edged.len(), 1, "one active cell");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "72210's Offensive Awareness is active"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Name", true);
    assert_eq!(view.group, vec![(722, 2), (722, 9)], "72206 left the group");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert_row_fills(&shapes, &nodes, &visuals, &["P72206"], false);
    let (_, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72203", "Offensive Awareness");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "the active cell stands on a remaining row"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Speed", false);
    assert!(view.group.is_empty(), "a plain click ends the cells apart");
    assert_eq!(view.selected, Some(Selection::Player(722, 2)));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 1, "Speed washes in 72203's row alone");
    let active = table_cell_bounds(&nodes, "P72203", "Speed");
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, active))
            && edged.iter().any(|&rect| painted_cell(rect, active)),
        "72203's Speed is washed and edged"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72215", "Speed", false);
    assert_eq!(view.selected, Some(Selection::Player(722, 14)));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    assert_row_fills(
        &shapes,
        &nodes,
        &visuals,
        &["P72203", "P72210", "P72215"],
        false,
    );
    assert_eq!(
        picked_fill_count(&shapes, &nodes, &visuals),
        0,
        "no row stays filled"
    );
    let (washed, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72215", "Speed");
    assert_eq!(washed.len(), 1, "72215's Speed alone is washed");
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, active))
            && edged.iter().any(|&rect| painted_cell(rect, active)),
        "72215's Speed is washed and edged"
    );

    // A Ctrl+press that takes a cell out arms no drag: the pointer
    // moved before the release changes nothing, and neither does a
    // press on the one selected cell itself.
    let heading = "Offensive Awareness";
    typing::pick_cells(
        &mut window,
        &mut view,
        &[
            ("P72203", heading, false),
            ("P72210", "Name", true),
            ("P72206", "Name", true),
        ],
    );
    assert_eq!(view.squad_cell.slot, 5, "premise: 72206's cell is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        2,
        "premise: two cells are apart"
    );
    let nodes = draw(&mut window, &mut view);
    let at = |name: &str, heading: &str| centre(cell_in_row(&nodes, name, heading, Role::Label));
    let ctrl = egui::Modifiers::COMMAND;
    let ctrl_drag =
        |window: &mut Headless, view: &mut SaveView, from: egui::Pos2, onto: egui::Pos2| {
            window.frame(
                [egui::Event::ModifiersChanged(ctrl)]
                    .into_iter()
                    .chain(pointer_at_with(from, true, ctrl))
                    .collect(),
                |ui| show(ui, view, &|| Vec::new()),
            );
            window.frame(vec![egui::Event::PointerMoved(onto)], |ui| {
                show(ui, view, &|| Vec::new())
            });
            window.frame(pointer_at_with(onto, false, ctrl), |ui| {
                show(ui, view, &|| Vec::new())
            });
            window.frame(
                vec![egui::Event::ModifiersChanged(egui::Modifiers::default())],
                |ui| show(ui, view, &|| Vec::new()),
            );
        };
    let onto = at("P72204", "Speed");

    // 72206's cell Ctrl+pressed takes it out, then the pointer moves.
    ctrl_drag(&mut window, &mut view, at("P72206", heading), onto);
    assert_eq!(view.squad_cell.slot, 2, "72203's cell is active");
    assert_eq!(view.squad_cell.apart.len(), 1, "72210's cell stayed apart");
    assert_eq!(view.group, vec![(722, 2), (722, 9)]);

    // 72210's cell Ctrl+pressed takes the last other cell out.
    ctrl_drag(&mut window, &mut view, at("P72210", heading), onto);
    assert_eq!(view.squad_cell.slot, 2, "72203's cell is active alone");
    assert!(view.squad_cell.apart.is_empty(), "no cells are apart");
    assert!(view.group.is_empty(), "no group is on");

    // A Ctrl+press on the one selected cell itself changes nothing.
    ctrl_drag(&mut window, &mut view, at("P72203", heading), onto);
    assert_eq!(view.squad_cell.slot, 2, "the cell stayed put");
    assert!(view.squad_cell.apart.is_empty());
    assert!(view.group.is_empty());
}

// Ctrl+click adds the pressed cell alone, in its own column, and takes
// a selected one out again: 72203's Offensive Awareness clicked, 72206's
// Speed and 72201's Heading Ctrl+clicked select the three apart, each
// washed in its own column and no other's, 72201's Heading the active
// cell; 72206's Speed Ctrl+clicked again takes it out, and 72206's row
// is no longer filled.
// SE-GUI-108
#[test]
fn ctrl_click_selects_cells_in_different_columns() {
    let (mut view, mut window) =
        squad_selection_window("squad_ctrl_columns", 1600.0, DEFAULT_PANE.y);
    typing::pick_cells(
        &mut window,
        &mut view,
        &[
            ("P72203", "Offensive Awareness", false),
            ("P72206", "Speed", true),
            ("P72201", "Heading", true),
        ],
    );
    assert_eq!(view.group, vec![(722, 1), (722, 5), (722, 2)]);
    assert_eq!(view.selected, Some(Selection::Player(722, 1)));
    assert_eq!(view.squad_cell.slot, 1);
    assert_eq!(view.squad_cell.apart.len(), 2, "two cells are apart");

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 3, "the three cells alone wash");
    // "Heading" heads the ability stat and a card; the stat's is the
    // leftmost, its cells Labels where the card's are CheckBoxes.
    let stat_heading = |nodes: &[accesskit::Node], name: &str| {
        let column = column_headings(nodes)
            .iter()
            .find(|(text, _)| text == "Heading")
            .map(|(_, bounds)| *bounds)
            .expect("the stat's Heading column");
        let row = label_bounds(nodes, name);
        let centre = (row.y0 + row.y1) / 2.0;
        accesskit::Rect::new(column.x0, centre - 10.0, column.x1, centre + 10.0)
    };
    for (name, heading) in [
        ("P72203", "Offensive Awareness"),
        ("P72206", "Speed"),
        ("P72201", "Heading"),
    ] {
        let cell = if heading == "Heading" {
            stat_heading(&nodes, name)
        } else {
            table_cell_bounds(&nodes, name, heading)
        };
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "{name}'s {heading} cell is washed"
        );
    }
    let active = stat_heading(&nodes, "P72201");
    assert_eq!(edged.len(), 1, "one active cell");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "72201's Heading is active"
    );
    assert_row_fills(
        &shapes,
        &nodes,
        &visuals,
        &["P72201", "P72206", "P72203"],
        true,
    );
    assert_eq!(picked_fill_count(&shapes, &nodes, &visuals), 6);

    // 72206's Speed Ctrl+clicked again takes it out.
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Speed", true);
    assert_eq!(view.group, vec![(722, 2), (722, 1)]);
    assert_eq!(view.squad_cell.slot, 2, "72203's cell is active again");
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 2, "the two cells left alone wash");
    for (name, heading) in [("P72203", "Offensive Awareness"), ("P72201", "Heading")] {
        let cell = if heading == "Heading" {
            stat_heading(&nodes, name)
        } else {
            table_cell_bounds(&nodes, name, heading)
        };
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "{name}'s {heading} cell is washed"
        );
    }
    let active = table_cell_bounds(&nodes, "P72203", "Offensive Awareness");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "72203's Offensive Awareness is active"
    );
    assert_row_fills(&shapes, &nodes, &visuals, &["P72206"], false);
    assert_row_fills(&shapes, &nodes, &visuals, &["P72201", "P72203"], true);
    assert_eq!(picked_fill_count(&shapes, &nodes, &visuals), 4);
}

// Enter writes each cell apart in its own column: 72203's Speed and
// 72206's Age take the typed value, each row's other column keeping
// its own.
// SE-GUI-114
#[test]
fn enter_writes_each_cell_apart_in_its_own_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_ctrl_columns_enter", 1600.0, DEFAULT_PANE.y);
    let speed = stat_name(PesVersion::Pes21, "speed");
    typing::pick_cells(
        &mut window,
        &mut view,
        &[("P72203", speed.as_str(), false), ("P72206", "Age", true)],
    );
    assert_eq!(
        view.group,
        vec![(722, 5), (722, 2)],
        "premise: 72203's Speed and 72206's Age are apart"
    );
    let age = |view: &SaveView, id: u32| typing::player(view, id).basic.age;
    assert_ne!(
        typing::speed(&view, 72203),
        55,
        "premise: 72203's Speed is not 55"
    );
    assert_ne!(age(&view, 72206), 55, "premise: 72206's Age is not 55");
    let kept = [
        (72203, age(&view, 72203)),
        (72206, typing::speed(&view, 72206)),
    ];

    typing::type_text(&mut window, &mut view, "55");
    typing::press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(
        typing::speed(&view, 72203),
        55,
        "72203's Speed took the text"
    );
    assert_eq!(age(&view, 72206), 55, "72206's Age took the text");
    for (id, was) in kept {
        let now = if id == 72203 {
            age(&view, id)
        } else {
            typing::speed(&view, id)
        };
        assert_eq!(now, was, "{id}'s other column kept its value");
    }

    // A third cell on a row already selected: 72203's Offensive
    // Awareness joins, and one Undo takes all three writes back.
    let prowess = stat_name(PesVersion::Pes21, "attacking_prowess");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", &prowess, true);
    assert_eq!(
        view.squad_cell.apart.len(),
        2,
        "premise: three cells are selected apart"
    );
    let oa = |view: &SaveView| typing::player(view, 72203).stats.attacking_prowess;
    let oa_was = oa(&view);
    assert_ne!(oa_was, 47, "premise: 72203's Offensive Awareness is not 47");
    let column = view.squad_cell.column;
    let anchor = (view.squad_cell.anchor.slot, view.squad_cell.anchor.column);
    let apart = cells_apart(&view);
    typing::type_text(&mut window, &mut view, "47");
    typing::press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(
        typing::speed(&view, 72203),
        47,
        "72203's Speed took the text"
    );
    assert_eq!(oa(&view), 47, "72203's Offensive Awareness took the text");
    assert_eq!(age(&view, 72206), 47, "72206's Age took the text");
    typing::undo(&mut window, &mut view);
    assert_eq!(
        typing::speed(&view, 72203),
        55,
        "one Undo took the Speed back"
    );
    assert_eq!(oa(&view), oa_was, "and the Offensive Awareness");
    assert_eq!(age(&view, 72206), 55, "and the Age");
    assert_eq!(view.squad_cell.column, column, "the active column kept");
    assert_eq!(
        (view.squad_cell.anchor.slot, view.squad_cell.anchor.column),
        anchor,
        "the anchor kept"
    );
    assert_eq!(
        cells_apart(&view),
        apart,
        "each apart cell kept its slot and key"
    );
}

// Two cells apart in one row: 72203's Speed and Age wash together, his
// row's # and Name fill though no group is on, and Enter writes both
// and keeps them selected.
#[test]
fn two_cells_apart_in_one_row_fill_its_row_and_keep_the_selection() {
    let (mut view, mut window) =
        squad_selection_window("squad_one_row_apart", 1600.0, DEFAULT_PANE.y);
    let speed = stat_name(PesVersion::Pes21, "speed");
    typing::pick_cells(
        &mut window,
        &mut view,
        &[("P72203", speed.as_str(), false), ("P72203", "Age", true)],
    );
    assert_eq!(view.squad_cell.slot, 2, "premise: 72203's cell is active");
    assert_eq!(
        view.squad_cell.apart.len(),
        1,
        "premise: two cells are apart in his one row"
    );
    assert!(view.group.is_empty(), "premise: one row is no group");

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, _) = selection_paint(&shapes, &visuals);
    assert_eq!(washed.len(), 2, "his Speed and Age cells alone wash");
    for heading in [speed.as_str(), "Age"] {
        let cell = table_cell_bounds(&nodes, "P72203", heading);
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "72203's {heading} cell is washed"
        );
    }
    assert_row_fills(&shapes, &nodes, &visuals, &["P72203"], true);
    assert_eq!(
        picked_fill_count(&shapes, &nodes, &visuals),
        2,
        "his row's # and Name cells alone are filled"
    );

    let age = |view: &SaveView| typing::player(view, 72203).basic.age;
    let column = view.squad_cell.column;
    let apart_key = view.squad_cell.apart[0].key.clone();
    assert_ne!(typing::speed(&view, 72203), 55, "premise");
    assert_ne!(age(&view), 55, "premise");
    typing::type_text(&mut window, &mut view, "55");
    typing::press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(typing::speed(&view, 72203), 55, "his Speed took the text");
    assert_eq!(age(&view), 55, "his Age took the text");
    assert_eq!(view.squad_cell.apart.len(), 1, "Enter kept the cells apart");
    assert_eq!(view.squad_cell.slot, 2, "and the active cell did not move");
    assert_eq!(view.squad_cell.column, column, "the active column stayed");
    assert_eq!(
        view.squad_cell.apart[0].key, apart_key,
        "the apart key stayed"
    );
}

// A press during the draw shows from the next frame: with the active
// cell on the table's fifth row, a press on the first scrollable
// column other than Speed of the third row leaves the pressed cell
// unedged and unwashed on the press frame, and selects it on the next.
#[test]
fn a_press_shows_its_selection_from_the_next_frame() {
    let (mut view, mut window) =
        squad_selection_window("squad_press_frame", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72205", "Speed", false);
    assert_eq!(
        view.squad_cell.slot, 4,
        "premise: the fifth row's cell is active"
    );

    // The first scrollable column other than Speed, of the third row.
    let speed = stat_name(PesVersion::Pes21, "speed");
    let headings = column_headings(&nodes);
    let pressed_heading = headings
        .iter()
        .skip(3)
        .map(|heading| heading.0.as_str())
        .find(|text| *text != speed)
        .expect("a scrollable column");
    let at = centre(cell_in_row(&nodes, "P72203", pressed_heading, Role::Label));
    let events = pointer_at(at, true);
    let (_, press_nodes, press_shapes) =
        window.frame(events, |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&press_shapes, &visuals);
    let pressed = table_cell_bounds(&press_nodes, "P72203", pressed_heading);
    assert!(
        !washed.iter().any(|&rect| painted_cell(rect, pressed)),
        "the press frame does not wash the pressed cell"
    );
    assert!(
        !edged.iter().any(|&rect| painted_cell(rect, pressed)),
        "the press frame does not edge the pressed cell"
    );
    let old = table_cell_bounds(&press_nodes, "P72205", "Speed");
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, old))
            && edged.iter().any(|&rect| painted_cell(rect, old)),
        "the press frame still shows the selection the press replaced"
    );

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (washed, edged) = selection_paint(&shapes, &visuals);
    let pressed = table_cell_bounds(&nodes, "P72203", pressed_heading);
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, pressed))
            && edged.iter().any(|&rect| painted_cell(rect, pressed)),
        "the next frame selects the pressed cell"
    );

    // The frozen Pos cell's edge reads the frame's column the same way:
    // from fifth-row Pos to an earlier row's scrollable cell.
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72205", "Pos", false);
    assert_eq!(
        view.squad_cell.column, 0,
        "premise: Pos is the active column"
    );
    let nodes = draw(&mut window, &mut view);
    let at = centre(cell_in_row(&nodes, "P72203", "Age", Role::Label));
    let (_, press_nodes, press_shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let pos_cell = table_cell_bounds(&press_nodes, "P72205", "Pos");
    let (washed, edged) = selection_paint(&press_shapes, &visuals);
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, pos_cell))
            && edged.iter().any(|&rect| painted_cell(rect, pos_cell)),
        "the press frame still washes and edges the Pos cell"
    );
    let (_, nodes, shapes) = window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (washed, edged) = selection_paint(&shapes, &visuals);
    let pressed = table_cell_bounds(&nodes, "P72203", "Age");
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, pressed))
            && edged.iter().any(|&rect| painted_cell(rect, pressed)),
        "the release frame selects the pressed cell"
    );
    let pos_cell = table_cell_bounds(&nodes, "P72205", "Pos");
    assert!(
        !washed.iter().any(|&rect| painted_cell(rect, pos_cell))
            && !edged.iter().any(|&rect| painted_cell(rect, pos_cell)),
        "and the Pos cell is no longer selected"
    );
}

// Leaving Squad and entering it again puts the active cell on the selected
// player's row in the column it kept; with players selected together, on
// the first one's row. Without a group, the player Stats shows is the
// active row's.
// SE-GUI-108
#[test]
fn entering_squad_puts_the_active_cell_on_the_selected_players_row() {
    let (mut view, mut window) =
        squad_selection_window("squad_enter_follow", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(
        &mut window,
        &mut view,
        &nodes,
        "P72203",
        "Offensive Awareness",
        false,
    );
    press_segment(&mut window, &mut view, "Stats");
    view.selected = Some(Selection::Player(722, 9));
    draw(&mut window, &mut view);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72210", "Offensive Awareness");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "entering Squad edges 72210's Offensive Awareness"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72215", "Speed", false);
    press_segment(&mut window, &mut view, "Stats");
    let nodes = draw(&mut window, &mut view);
    let title = right_of(&nodes, segment(&nodes, "Stats"), Role::Label);
    assert_eq!(
        title.value(),
        Some("72215 P72215"),
        "Stats titles the player the active row was on"
    );

    view.selected = Some(Selection::Player(722, 9));
    view.group = vec![(722, 9), (722, 11), (717, 3)];
    assert!(
        group_on(view.selected, &view.group),
        "premise: 72210, 72212 and an /e/ player selected together, 72210 first"
    );
    draw(&mut window, &mut view);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72210", "Speed");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "entering Squad with the group edges 72210's row in the kept column"
    );
    assert_eq!(
        view.group,
        vec![(722, 9), (722, 11)],
        "the /e/ player stays out"
    );
    assert_eq!(washed.len(), 2, "the two /gd/ cells alone wash");
    for name in ["P72210", "P72212"] {
        let cell = table_cell_bounds(&nodes, name, "Speed");
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "{name}'s Speed cell is washed"
        );
    }
    assert_row_fills(&shapes, &nodes, &visuals, &["P72210", "P72212"], true);
    assert_row_fills(&shapes, &nodes, &visuals, &["P72203", "P72206"], false);

    // Back on Stats the group kept its two /gd/ rows: the selector reads
    // All teams and the view is titled `2 players`.
    press_segment(&mut window, &mut view, "Stats");
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        selector_combo(nodes.iter()).value(),
        Some("All teams"),
        "the selector reads All teams"
    );
    let title = right_of(&nodes, segment(&nodes, "Stats"), Role::Label);
    assert_eq!(
        title.value(),
        Some("2 players"),
        "the view is titled 2 players"
    );
}

// Cells apart end when the Team selector picks another team: the /gd/
// cells' slots mean nothing on /e/, so only the active cell lands, and
// the next write reaches its player alone.
#[test]
fn picking_another_team_ends_the_cells_apart() {
    let (mut view, mut window) = squad_selection_window("squad_team_apart", 1600.0, DEFAULT_PANE.y);
    let speed = stat_name(PesVersion::Pes21, "speed");
    typing::pick_cells(
        &mut window,
        &mut view,
        &[("P72203", speed.as_str(), false), ("P72206", &speed, true)],
    );
    assert_eq!(
        view.squad_cell.apart.len(),
        1,
        "premise: cells apart on /gd/"
    );
    let kept = [72203, 72206].map(|id| typing::speed(&view, id));

    pick_team(&mut window, &mut view, "/e/");
    draw(&mut window, &mut view);
    assert!(
        view.squad_cell.apart.is_empty(),
        "the /gd/ cells apart ended"
    );
    assert!(view.group.is_empty(), "and no group is on");
    let slot = view.squad_cell.slot;
    let id = view
        .session
        .as_ref()
        .unwrap()
        .slot_player(717, slot)
        .expect("premise: /e/'s active slot holds a player");
    assert_ne!(
        typing::speed(&view, id),
        55,
        "premise: the /e/ player's Speed is not 55"
    );

    typing::type_text(&mut window, &mut view, "55");
    typing::press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(typing::speed(&view, id), 55, "the /e/ cell took the text");
    for (id, was) in [72203, 72206].into_iter().zip(kept) {
        assert_eq!(typing::speed(&view, id), was, "{id} kept his Speed");
    }
}

// A press on # or Name is a press on the row in the active cell's column:
// with 72203's Speed active, 72206's # makes his Speed active. A press on
// the frozen Pos cell itself picks column 0, edged there.
// SE-GUI-108
#[test]
fn a_frozen_press_keeps_the_active_column() {
    let (mut view, mut window) =
        squad_selection_window("squad_frozen_press", 1600.0, DEFAULT_PANE.y);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72203", "Speed", false);
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "#", false);
    assert_eq!(view.selected, Some(Selection::Player(722, 5)));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72206", "Speed");
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "the # press keeps Speed the active column"
    );

    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72206", "Pos", false);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, edged) = selection_paint(&shapes, &visuals);
    let active = table_cell_bounds(&nodes, "P72206", "Pos");
    assert_eq!(edged.len(), 1, "one active cell");
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, active)),
        "the Pos press washes the frozen Pos cell"
    );
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, active)),
        "the Pos press edges the frozen Pos cell"
    );
}

// A cell left past a smaller table comes back inside it: the slot to
// the first row's, the column to the last scrollable one (Pos is
// column 0).
#[test]
fn a_cell_past_the_table_comes_back_inside_it() {
    let path = gd_named("squad_cell_clamped");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);

    let (unheld, first) = {
        let file = view.session.as_ref().unwrap().file();
        let roster = &file.team(722).unwrap().roster;
        (
            // A slot the shown team does not hold: one past its end.
            roster.len() as u8,
            roster
                .iter()
                .position(|slot| slot.player_id != 0)
                .expect("/gd/ has a player") as u8,
        )
    };
    view.squad_cell.slot = unheld;
    view.squad_cell.column = 1000;
    let nodes = draw(&mut window, &mut view);

    assert_eq!(
        view.squad_cell.slot, first,
        "the first row's slot, which the team holds"
    );
    // The frozen #, Name and Pos headings are not scrollable columns.
    assert_eq!(
        view.squad_cell.column,
        column_headings(&nodes).len() - 3,
        "the last scrollable column"
    );
}

mod bands;
mod block;
mod boxes;
mod clear;
mod clipboard;
mod keys;
mod lists;
mod marks;
mod medals;
mod shown;
mod sort;
mod typing;
pub(super) mod windows;

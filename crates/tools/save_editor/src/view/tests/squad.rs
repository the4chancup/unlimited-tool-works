use super::*;

use pes_savefile::schema::schema_for;
use team_widgets::cards::playing_style_text;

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

/// The Squad screen's table cells of `name`'s row, in column order: the
/// Label and RadioButton nodes whose centre is on the name label's row
/// (the rows are 20 apart, so nothing of a neighbour's joins).
fn row_cells<'a>(nodes: &'a [accesskit::Node], name: &str) -> Vec<&'a accesskit::Node> {
    let name_node = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some(name))
        .unwrap_or_else(|| panic!("no row for {name:?}"));
    let centre = {
        let bounds = name_node.bounds().expect("the name's bounds");
        (bounds.y0 + bounds.y1) / 2.0
    };
    let mut cells: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            matches!(node.role(), Role::Label | Role::RadioButton)
                && node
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
    press_segment(&mut window, &mut view, "Squad");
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
        "Form",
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
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_segment(&mut window, &mut view, "Squad");
    let nodes = draw(&mut window, &mut view);

    let cells = row_cells(&nodes, "P72203");
    let texts: Vec<Option<String>> = cells
        .iter()
        .map(|node| match node.role() {
            Role::Label => node.value().map(str::to_owned),
            Role::RadioButton => None,
            role => panic!("a {role:?} in the row"),
        })
        .collect();
    let expected: Vec<Option<String>> = vec![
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
    press_segment(&mut window, &mut view, "Squad");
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
    let mut window = Headless::sized(560.0, 400.0);
    press_segment(&mut window, &mut view, "Squad");
    let nodes = draw(&mut window, &mut view);
    assert!(
        nodes
            .iter()
            .all(|node| node.value() != Some(last_name.as_str())),
        "premise: the last row is below the fold"
    );
    assert!(
        nodes
            .iter()
            .all(|node| node.value() != Some("Playing style")),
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
            && nodes
                .iter()
                .any(|node| node.value() == Some("Playing style"));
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
            && nodes
                .iter()
                .any(|node| node.value() == Some("Playing style"));
    }
    assert!(in_view, "the last row and column left the view again");

    for (text, was) in ["#", "Name", "Pos"].iter().zip(before.iter()) {
        assert!(
            bounds_near(heading(&nodes, text), *was, 0.5),
            "the {text} heading stands where it stood"
        );
    }
    // The group row keeps its place: General info's name left the view
    // with its columns, Main stats' sticks at the frozen columns' edge.
    let main = heading(&nodes, "Main stats");
    let place_x = heading(&nodes, "#").x0;
    assert!(
        (main.x0 - (place_x + 236.0)).abs() < 0.5 && main.y0 == before[3].y0,
        "Main stats' group heading sticks at the frozen edge in its row"
    );
    assert!(
        nodes
            .iter()
            .all(|node| node.value() != Some("General info")),
        "General info's group heading scrolled out with its columns"
    );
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
    press_segment(&mut window, &mut view, "Squad");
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

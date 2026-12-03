use pes_savefile::interchange::team_toml::labels::{ABILITY_STATS, stat_name};
use pes_savefile::schema::playstyle;

use super::copy_stats::pick_option;
use super::list::top_list_row;
use super::*;
use crate::view::abilities::{PositionsLayout, SMALL_STATS, position_label};
use crate::view::group_locks::GroupLocks;
use crate::view::player_list::roster_place;
use crate::view::similar;

/// The fixture's /gd/ team's id; its roster places 10, 12, 13 and 19
/// (slots 9, 11, 12 and 18) are the players the scenarios select
/// together.
const GD: u32 = 722;

/// The fixture save open on /gd/'s list, `slot`'s player selected: the
/// selector names the team so its rows are drawn.
fn gd_view(test: &str, slot: u8) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, slot));
    (view, Headless::sized(DEFAULT_PANE.x, 1000.0))
}

/// The player row whose label starts `place` ("10 " is roster slot 9).
fn row_at<'a>(nodes: &'a [accesskit::Node], place: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| player_row(node) && node.label().is_some_and(|l| l.starts_with(place)))
        .unwrap_or_else(|| panic!("no player row at place {place:?}"))
}

/// The player row whose label's name is `name` (the label's third word:
/// `{place} {position} {name}`, a dirty row's `●` after it). A row's
/// label carries no team, so a name unique in the list names the row.
fn row_named<'a>(nodes: &'a [accesskit::Node], name: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| {
            player_row(node)
                && node
                    .label()
                    .is_some_and(|label| label.split_whitespace().nth(2) == Some(name))
        })
        .unwrap_or_else(|| panic!("no player row named {name:?}"))
}

/// The labels of the player rows reporting selected (`toggled`), in
/// draw order (the update's nodes are unordered, so sorted by top).
fn selected_labels(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut rows: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| player_row(node) && node.toggled() == Some(accesskit::Toggled::True))
        .collect();
    rows.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().map(|b| b.y0).unwrap_or(0.0);
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    rows.iter()
        .map(|node| node.label().expect("a player row's label").to_owned())
        .collect()
}

/// The names of the selected rows, in draw order (each label's third
/// word, as `row_named` reads it).
fn selected_names(nodes: &[accesskit::Node]) -> Vec<String> {
    selected_labels(nodes)
        .iter()
        .map(|label| label.split_whitespace().nth(2).expect("a name").to_owned())
        .collect()
}

/// The places of the player rows reporting selected (`toggled`), in
/// draw order (each label's first word).
fn selected_places(nodes: &[accesskit::Node]) -> Vec<String> {
    selected_labels(nodes)
        .iter()
        .map(|label| label.split_whitespace().next().expect("a place").to_owned())
        .collect()
}

/// The heading the title row reads: the Label right of the toggle's
/// Gameplan segment (`<id> <name>` for one player, `N players` for a
/// group).
fn heading(nodes: &[accesskit::Node]) -> Option<&str> {
    let segment = nodes
        .iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("Gameplan"))?;
    first_right_of(nodes, segment, |node| node.role() == Role::Label).and_then(|node| node.value())
}

/// The heading `<id> <name>` `slot`'s rostered player gets: his id by
/// the slot rule (`team × 100 + place`) and his display name.
fn own_heading(view: &SaveView, slot: u8) -> String {
    let session = view.session.as_ref().expect("the save opened");
    let id = session.slot_player(GD, slot).expect("a rostered player");
    let name = display_name(&player_entry(view, id).name);
    format!("{id} {name}")
}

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

    // Re-formed, then 702 picked in the selector: a team holding a
    // member but not the first player's ends the group.
    let nodes = draw(&mut window, &mut view);
    ctrl_click(&mut window, row_named(&nodes, "OTHER"), &mut view);
    assert_eq!(
        view.group,
        [(701, 0), (701, 1), (702, 1)],
        "premise: the group re-formed"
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

/// The group {10, 12} formed through its Ctrl+click; the frame that
/// shows it, the premise checked.
fn form_group(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let nodes = draw(window, view);
    ctrl_click(window, row_at(&nodes, "12 "), view);
    let nodes = draw(window, view);
    assert_eq!(
        selected_places(&nodes),
        ["10", "12"],
        "premise: the group is on"
    );
    nodes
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

/// Asserts `label`'s field is the blank choice: enabled and carrying no
/// value — not the shared one, not a disabled stand-in.
fn assert_blank(nodes: &[accesskit::Node], label: &str) {
    let field = control_right_of(nodes, label);
    assert!(!field.is_disabled(), "{label}: the blank field is enabled");
    assert!(
        field.label().is_none_or(|text| text.is_empty())
            && field.value().is_none_or(|value| value.is_empty()),
        "{label}: the blank field shows nothing (label {:?}, value {:?})",
        field.label(),
        field.value()
    );
}

/// Asserts `label`'s field is the locked stand-in: a disabled control
/// carrying no value — not the shared one disabled.
fn assert_locked(nodes: &[accesskit::Node], label: &str) {
    let field = control_right_of(nodes, label);
    assert!(field.is_disabled(), "{label}: the locked field is disabled");
    assert!(
        field.label().is_none_or(|text| text.is_empty())
            && field.value().is_none_or(|value| value.is_empty()),
        "{label}: the locked field is empty (label {:?}, value {:?})",
        field.label(),
        field.value()
    );
}

/// Asserts `label`'s field draws `value` and is editable.
fn assert_editable(nodes: &[accesskit::Node], label: &str, value: &str) {
    let field = control_right_of(nodes, label);
    assert!(
        !field.is_disabled() && field.value() == Some(value),
        "{label}: editable, showing {value}"
    );
}

/// Asserts the stand-in box `after` stands where the enabled box
/// `before` stood — a locked number box or a blank combo alike: the
/// same width and the same right edge, within half a point.
fn assert_box_kept(before: &accesskit::Rect, after: &accesskit::Rect, label: &str) {
    assert!(
        (after.x1 - after.x0 - (before.x1 - before.x0)).abs() <= 0.5
            && (after.x1 - before.x1).abs() <= 0.5,
        "{label}: the stand-in box keeps the enabled one's width and right edge"
    );
}

// A group's view is its players drawn as one, titled `N players`: a
// field they all share shows its value and stays editable; the fields
// outside the set a group edits — the names, their counts gone with
// them, the shirt number, the age, the captain — draw empty and
// locked.
// SE-GUI-92
#[test]
fn a_groups_view_locks_the_fields_outside_its_edit_set() {
    // /gd/'s players are clones: the scenario's sharing is
    // written into the save — 10, 12, 17 and 19 at Height 175 and
    // Speed 82 (Weight 80 and Age 20 they share already), shirt number
    // 30 on their four roster slots, and slot 9 the team's captain, so
    // a Captain radio passed `captain` unchanged would draw ticked.
    let path = fixture(PesVersion::Pes21, "similar_locks");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for id in [72210, 72212, 72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.basic.height = 175;
        player.stats.speed = 82;
    }
    file.team_mut(GD).unwrap().tactics.set_pieces.captain = 9;
    for slot in [9usize, 11, 16, 18] {
        file.team_mut(GD).unwrap().roster[slot].number = 30;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    let mut window = Headless::sized(DEFAULT_PANE.x, 1000.0);
    let team = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(GD)
        .expect("the /gd/ team");
    assert_eq!(
        team.tactics.set_pieces.captain, 9,
        "premise: slot 9 is the captain's"
    );
    let slots = [(9, 72210), (11, 72212), (16, 72217), (18, 72219)];
    assert_slots_hold(view.session.as_ref().unwrap().file(), GD, &slots);
    for (slot, id) in slots {
        assert_eq!(
            team.roster[usize::from(slot)].number,
            30,
            "premise: slot {slot}'s shirt number is the shared 30"
        );
        let entry = player_entry(&view, id);
        assert_eq!(
            (
                entry.basic.height,
                entry.basic.weight,
                entry.basic.age,
                entry.stats.speed
            ),
            (175, 80, 20, 82),
            "premise: {id} is 175/80, 20, Speed 82"
        );
    }
    let shared = player_entry(&view, 72210).stats.abilities();
    assert!(
        [72212, 72217, 72219]
            .into_iter()
            .all(|id| player_entry(&view, id).stats.abilities() == shared),
        "premise: the four share every ability stat"
    );

    // Player 9 alone: the enabled boxes' rects.
    let nodes = draw(&mut window, &mut view);
    let name = name_field(&nodes).bounds().expect("the enabled box");
    let number = control_right_of(&nodes, "Shirt number")
        .bounds()
        .expect("the enabled box");
    let age = control_right_of(&nodes, "Age")
        .bounds()
        .expect("the enabled box");

    view.group = vec![(GD, 9), (GD, 11), (GD, 16), (GD, 18)];
    let nodes = draw(&mut window, &mut view);
    assert_eq!(heading(&nodes), Some("4 players"));

    // Height and Speed are shared: drawn, editable.
    assert_editable(&nodes, "Height", "175");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    assert_editable(&nodes, "Speed", "82");

    // Name and Shirt name: empty, disabled, their counts gone.
    let nodes = draw(&mut window, &mut view);
    for label in ["Name", "Shirt name"] {
        assert_locked(&nodes, label);
        assert!(
            !nodes.iter().any(|node| {
                node.role() == Role::Label
                    && node
                        .value()
                        .is_some_and(|value| value.starts_with(&format!("{label} (")))
            }),
            "{label}: no (n/max) count is drawn"
        );
    }
    // Shirt number and Age sit outside the set: locked although shared,
    // the stand-in box where the enabled one stood.
    for (label, unlocked) in [("Name", name), ("Shirt number", number), ("Age", age)] {
        assert_locked(&nodes, label);
        let locked = control_right_of(&nodes, label)
            .bounds()
            .expect("the locked box's bounds");
        assert_box_kept(&unlocked, &locked, label);
    }
    // Captain's radio: disabled and unticked although the group's first
    // row is the team's captain.
    let captain = right_of_label(&nodes, "Captain", Role::RadioButton)[0];
    assert!(
        captain.is_disabled() && captain.toggled() == Some(accesskit::Toggled::False),
        "Captain's radio is disabled and unticked"
    );
}

// A field the players do not share locks empty — Height, Form and
// Speed in the first group, Weight, Injury Resistance and `Weak Foot:
// Usage` in the second — while one they share stays editable: Weight,
// Injury Resistance and the weak foot pair in the first, Height, Form
// and `Accuracy` in the second. A plain click on a row ends the group
// and shows that player's own view.
// SE-GUI-92
#[test]
fn a_group_locks_only_the_fields_the_players_do_not_share() {
    // /gd/'s players are clones: the differences are written
    // into the save — 05's Height 185, Speed 88 and his own Form; the
    // first group's Weak Foot Accuracy, shown 4 against the Usage's 2
    // (the pair shares one row, so a lock read for the wrong half
    // shows); and 19's own Weight, Injury Resistance and Weak Foot
    // Usage beside 17's, the two keeping the /gd/ clones' shared
    // Height, Form and Weak Foot Accuracy.
    let path = fixture(PesVersion::Pes21, "similar_locks_unshared");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    {
        let player = file.player_mut(72205).unwrap();
        player.basic.height = 185;
        player.stats.speed = 88;
        player.stats.form = 5;
    }
    for id in [72210, 72212, 72205] {
        file.player_mut(id).unwrap().stats.weak_foot_accuracy = 3;
    }
    {
        let player = file.player_mut(72219).unwrap();
        player.basic.weight = 90;
        player.stats.injury_resistance = 2;
        player.stats.weak_foot_usage = 2;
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
        &[
            (9, 72210),
            (11, 72212),
            (4, 72205),
            (16, 72217),
            (18, 72219),
        ],
    );
    let (ten, five, seventeen, nineteen) = (
        player_entry(&view, 72210),
        player_entry(&view, 72205),
        player_entry(&view, 72217),
        player_entry(&view, 72219),
    );
    assert_eq!(
        (five.basic.height, five.basic.weight, five.stats.speed),
        (185, 80, 88),
        "premise: 72205 is 185/80, Speed 88"
    );
    assert_ne!(
        five.stats.form, ten.stats.form,
        "premise: 72205's Form differs"
    );
    assert_eq!(
        five.stats.injury_resistance, ten.stats.injury_resistance,
        "premise: 72205's Injury Resistance is 72210's"
    );
    assert_eq!(
        player_entry(&view, 72212).basic.height,
        ten.basic.height,
        "premise: 72212 shares 72210's Height"
    );
    for (id, entry) in [
        (72210, &ten),
        (72212, &player_entry(&view, 72212)),
        (72205, &five),
    ] {
        assert_eq!(
            entry.stats.weak_foot_accuracy, 3,
            "premise: {id}'s Weak Foot Accuracy is the written 3"
        );
    }
    assert_ne!(
        ten.stats.weak_foot_usage, ten.stats.weak_foot_accuracy,
        "premise: the shown Accuracy differs from the Usage's"
    );
    assert_eq!(
        nineteen.basic.weight, 90,
        "premise: 72219's Weight is the written 90, not 72217's"
    );
    assert_eq!(
        (
            nineteen.basic.height,
            nineteen.stats.form,
            nineteen.stats.weak_foot_accuracy
        ),
        (
            seventeen.basic.height,
            seventeen.stats.form,
            seventeen.stats.weak_foot_accuracy
        ),
        "premise: 19 and 17 share Height, Form and Weak Foot Accuracy"
    );
    for (field, his, theirs) in [
        ("Weight", nineteen.basic.weight, seventeen.basic.weight),
        (
            "Injury Resistance",
            nineteen.stats.injury_resistance,
            seventeen.stats.injury_resistance,
        ),
        (
            "Weak Foot Usage",
            nineteen.stats.weak_foot_usage,
            seventeen.stats.weak_foot_usage,
        ),
    ] {
        assert_ne!(his, theirs, "premise: 19's {field} differs from 17's");
    }

    // Player 9 alone: the enabled boxes' rects.
    let nodes = draw(&mut window, &mut view);
    let height = control_right_of(&nodes, "Height")
        .bounds()
        .expect("the enabled box");
    let form = control_right_of(&nodes, "Form")
        .bounds()
        .expect("the enabled box");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    let speed = control_right_of(&nodes, "Speed")
        .bounds()
        .expect("the enabled box");

    view.group = vec![(GD, 9), (GD, 11), (GD, 4)];
    let nodes = draw(&mut window, &mut view);
    for (label, unlocked) in [("Height", height), ("Form", form)] {
        assert_locked(&nodes, label);
        let locked = control_right_of(&nodes, label)
            .bounds()
            .expect("the locked box's bounds");
        assert_box_kept(&unlocked, &locked, label);
    }
    assert_editable(&nodes, "Weight", "80");
    assert_editable(&nodes, "Injury Resistance", "1");
    assert_editable(&nodes, "Weak Foot: Usage", "2");
    assert_editable(&nodes, "Accuracy", "4");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Speed")
    });
    assert_locked(&nodes, "Speed");
    let locked = control_right_of(&nodes, "Speed")
        .bounds()
        .expect("the locked box's bounds");
    assert_box_kept(&speed, &locked, "Speed");
    // The stat drawn next after Speed shares the group's value: one
    // locked whenever any ability stat differs would be locked too.
    let next = ABILITY_STATS
        .iter()
        .position(|&stat| stat == "speed")
        .expect("Speed is an ability stat")
        + 1;
    assert_editable(
        &nodes,
        &stat_name(
            view.session.as_ref().unwrap().version(),
            ABILITY_STATS[next],
        ),
        &ten.stats.abilities()[next].expect("stored").to_string(),
    );

    // A plain click on row 05: the group ends, 72205's own view drawn.
    click(&mut window, row_at(&nodes, "05 "), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(selected_places(&nodes), ["05"], "05 alone selected");
    assert_editable(&nodes, "Height", "185");

    // A second group, 17 and 19: the boxes 19 differs on lock; Height,
    // Form and Accuracy stay editable on the /gd/ clones' shared values.
    let shown = |label: &str, entry: &PlayerEntry| {
        let small = SMALL_STATS
            .iter()
            .find(|small| small.shown == label)
            .expect("SMALL_STATS holds it");
        ((small.get)(&entry.stats).expect("stored") + small.shift).to_string()
    };
    view.selected = Some(Selection::Player(GD, 16));
    view.group = vec![(GD, 16), (GD, 18)];
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        heading(&nodes),
        Some("2 players"),
        "premise: the second group is on"
    );
    assert_editable(&nodes, "Height", &seventeen.basic.height.to_string());
    assert_editable(&nodes, "Form", &shown("Form", &seventeen));
    assert_editable(&nodes, "Accuracy", &shown("Accuracy", &seventeen));
    for label in ["Weight", "Injury Resistance", "Weak Foot: Usage"] {
        assert_locked(&nodes, label);
    }
}

// `GroupLocks::of` compares every row with the first, across teams:
// on every field under test the six rows follow A A B B A A — 17 and
// 19 against 10, 12 and team 701's two — so a compare that assigns or
// XORs where `of` accumulates, reads the first two rows alone, or
// keeps only the last adjacent pair's leaves the field unlocked. Every
// other field stays the clone teams' shared one.
#[test]
fn group_locks_compare_every_row_with_the_first() {
    // /gd/'s and 701's players are clones: the B rows' values are written
    // into the save — 17 and 19 at Height 185 and Weight 90, Weak Foot
    // Usage's stored 2, 99 on the first and the last ability stat, their
    // own nation, registered position and playing style, the other foot
    // and hand, another rating on the first and the last playable slot,
    // and the first and the last skill and COM style flipped.
    let path = fixture(PesVersion::Pes21, "similar_locks_first");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let ten = file.player(72210).unwrap().clone();
    let last = ten.stats.abilities().len() - 1;
    let style = (0..=u8::MAX)
        .find(|&index| {
            index != ten.positions.playing_style
                && playstyle::decode(PesVersion::Pes21, index).is_ok()
        })
        .expect("a second listed style exists");
    let nation = crate::nations::nations(PesVersion::Pes21)
        .iter()
        .map(|(id, _)| *id)
        .find(|&id| id != ten.basic.nationality)
        .expect("a second listed nation exists");
    let hand = ten
        .positions
        .stronger_hand
        .expect("premise: 72210's hand is stored");
    for id in [72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.basic.height = 185;
        player.basic.weight = 90;
        player.stats.weak_foot_usage = 2;
        player.stats.set_ability(0, 99);
        player.stats.set_ability(last, 99);
        player.positions.registered = (ten.positions.registered + 1) % 13;
        player.positions.playing_style = style;
        player.basic.nationality = nation;
        player.positions.stronger_foot = 1 - ten.positions.stronger_foot;
        player.positions.stronger_hand = Some(1 - hand);
        player.positions.playable[0] = (ten.positions.playable[0] + 1) % 3;
        player.positions.playable[12] = (ten.positions.playable[12] + 1) % 3;
        player.skills.skills[0] = !ten.skills.skills[0];
        player.skills.skills[40] = !ten.skills.skills[40];
        player.skills.com_styles[0] = !ten.skills.com_styles[0];
        player.skills.com_styles[6] = !ten.skills.com_styles[6];
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let ids = [72210, 72212, 72217, 72219, 70101, 70102];
    let group = [(GD, 9), (GD, 11), (GD, 16), (GD, 18), (701, 0), (701, 1)];
    for (&(team, slot), id) in group.iter().zip(ids) {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(team, slot),
            Some(id),
            "premise: ({team}, {slot}) holds player {id}"
        );
    }
    let entries: Vec<PlayerEntry> = ids.into_iter().map(|id| player_entry(&view, id)).collect();
    for (field, values) in [
        (
            "Height",
            entries
                .iter()
                .map(|entry| entry.basic.height)
                .collect::<Vec<u8>>(),
        ),
        (
            "Weight",
            entries.iter().map(|entry| entry.basic.weight).collect(),
        ),
        (
            "Weak Foot Usage",
            entries
                .iter()
                .map(|entry| entry.stats.weak_foot_usage)
                .collect(),
        ),
        (
            "the first ability stat",
            entries
                .iter()
                .map(|entry| entry.stats.abilities()[0].expect("stored"))
                .collect(),
        ),
        (
            "the last ability stat",
            entries
                .iter()
                .map(|entry| entry.stats.abilities()[last].expect("stored"))
                .collect(),
        ),
        (
            "the registered position",
            entries
                .iter()
                .map(|entry| entry.positions.registered)
                .collect(),
        ),
        (
            "the playing style",
            entries
                .iter()
                .map(|entry| entry.positions.playing_style)
                .collect(),
        ),
        (
            "the stronger foot",
            entries
                .iter()
                .map(|entry| entry.positions.stronger_foot)
                .collect(),
        ),
        (
            "the stronger hand",
            entries
                .iter()
                .map(|entry| entry.positions.stronger_hand.expect("stored"))
                .collect(),
        ),
        (
            "the first playable rating",
            entries
                .iter()
                .map(|entry| entry.positions.playable[0])
                .collect(),
        ),
        (
            "the last playable rating",
            entries
                .iter()
                .map(|entry| entry.positions.playable[12])
                .collect(),
        ),
        (
            "the first skill",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.skills[0]))
                .collect(),
        ),
        (
            "the last skill",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.skills[40]))
                .collect(),
        ),
        (
            "the first COM style",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.com_styles[0]))
                .collect(),
        ),
        (
            "the last COM style",
            entries
                .iter()
                .map(|entry| u8::from(entry.skills.com_styles[6]))
                .collect(),
        ),
    ] {
        let (a, b) = (values[0], values[2]);
        assert_ne!(a, b, "premise: {field}'s two values differ");
        assert_eq!(
            values.as_slice(),
            [a, a, b, b, a, a],
            "premise: {field} follows A A B B A A"
        );
    }
    // The nation's IDs are u16, wider than the table's u8 fields': its
    // own row, the same premise.
    let nations: Vec<u16> = entries
        .iter()
        .map(|entry| entry.basic.nationality)
        .collect();
    let (a, b) = (nations[0], nations[2]);
    assert_ne!(a, b, "premise: the nation's two values differ");
    assert_eq!(
        nations.as_slice(),
        [a, a, b, b, a, a],
        "premise: the nation follows A A B B A A"
    );

    let locks = GroupLocks::of(view.session.as_ref().unwrap(), &ids);
    assert!(locks.height, "rows 3 and 4 hold another height");
    assert!(locks.weight, "rows 3 and 4 hold another weight");
    let wfu = SMALL_STATS
        .iter()
        .position(|small| small.label == "Weak Foot Usage")
        .expect("SMALL_STATS holds Weak Foot Usage");
    let mut small = [false; SMALL_STATS.len()];
    small[wfu] = true;
    assert_eq!(locks.small_stats, small, "only Weak Foot Usage locked");
    let mut abilities = [false; ABILITY_STATS.len()];
    abilities[0] = true;
    abilities[last] = true;
    assert_eq!(
        locks.abilities, abilities,
        "the first and the last ability stat locked"
    );
    assert!(locks.nation, "rows 3 and 4 hold another nation");
    assert!(
        locks.registered,
        "rows 3 and 4 hold another registered position"
    );
    assert!(
        locks.playing_style,
        "rows 3 and 4 hold another playing style"
    );
    assert!(locks.stronger_foot, "rows 3 and 4 hold another foot");
    assert!(locks.stronger_hand, "rows 3 and 4 hold another hand");
    let mut playable = [false; 13];
    playable[0] = true;
    playable[12] = true;
    assert_eq!(
        locks.playable, playable,
        "the first and the last playable rating locked"
    );
    let mut skills = [false; 41];
    skills[0] = true;
    skills[40] = true;
    assert_eq!(
        locks.cards.skills, skills,
        "the first and the last skill locked"
    );
    let mut com_styles = [false; 7];
    com_styles[0] = true;
    com_styles[6] = true;
    assert_eq!(
        locks.cards.com_styles, com_styles,
        "the first and the last COM style locked"
    );
}

// Each new field locks on its own comparison, not another's: one case
// per field — a clone of 72210 on another filled /gd/ slot differing on
// it alone under the group — asserts only that field's flag set, every
// other flag clear, the older ones included. (The fields the group's
// whole view already locks under one flag or another, the number
// boxes' and abilities', need no per-flag case: the clones share
// everything not written.)
#[test]
fn each_new_flag_locks_on_its_own_fields_difference() {
    type Write = fn(&mut PlayerEntry, &PlayerEntry);
    let cases: [(&str, Write); 8] = [
        ("nation", |player, first| {
            player.basic.nationality = crate::nations::nations(PesVersion::Pes21)
                .iter()
                .map(|(id, _)| *id)
                .find(|&id| id != first.basic.nationality)
                .expect("a second listed nation");
        }),
        ("registered", |player, first| {
            player.positions.registered = (first.positions.registered + 1) % 13;
        }),
        ("playing style", |player, first| {
            player.positions.playing_style = (0..=u8::MAX)
                .find(|&index| {
                    index != first.positions.playing_style
                        && playstyle::decode(PesVersion::Pes21, index).is_ok()
                })
                .expect("a second listed style");
        }),
        ("the stronger foot", |player, first| {
            player.positions.stronger_foot = 1 - first.positions.stronger_foot;
        }),
        ("the stronger hand", |player, first| {
            player.positions.stronger_hand =
                Some(1 - first.positions.stronger_hand.expect("stored"));
        }),
        ("a playable rating", |player, first| {
            player.positions.playable[0] = (first.positions.playable[0] + 1) % 3;
        }),
        ("a skill", |player, first| {
            player.skills.skills[0] = !first.skills.skills[0];
        }),
        ("a COM style", |player, first| {
            player.skills.com_styles[0] = !first.skills.com_styles[0];
        }),
    ];
    let path = fixture(PesVersion::Pes21, "similar_flag_cases");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let first = file.player(72210).unwrap().clone();
    // The filled slots besides 72210's own, one per case: each takes
    // his entry whole (its own id kept) but for the case's one field.
    let slots: Vec<(u8, u32)> = file
        .team(GD)
        .unwrap()
        .roster
        .iter()
        .enumerate()
        .filter(|(slot, roster)| *slot != 9 && roster.player_id != 0)
        .take(cases.len())
        .map(|(slot, roster)| (u8::try_from(slot).unwrap(), roster.player_id))
        .collect();
    assert_eq!(
        slots.len(),
        cases.len(),
        "premise: /gd/ fills a slot per case"
    );
    for ((_, id), (_, write)) in slots.iter().zip(&cases) {
        let mut cloned = first.clone();
        cloned.id = *id;
        *file.player_mut(*id).unwrap() = cloned;
        write(file.player_mut(*id).unwrap(), &first);
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    for ((slot, id), (field, _)) in slots.iter().zip(&cases) {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(GD, *slot),
            Some(*id),
            "premise: slot {slot} holds {id}, 72210's clone"
        );
        let locks = GroupLocks::of(view.session.as_ref().unwrap(), &[72210, *id]);
        assert!(
            !locks.height && !locks.weight,
            "{field}: the number boxes clear"
        );
        assert_eq!(
            locks.small_stats,
            [false; SMALL_STATS.len()],
            "{field}: no small stat locked"
        );
        assert_eq!(
            locks.abilities,
            [false; ABILITY_STATS.len()],
            "{field}: no ability stat locked"
        );
        assert_eq!(
            (
                locks.nation,
                locks.registered,
                locks.playing_style,
                locks.stronger_foot,
                locks.stronger_hand
            ),
            (
                *field == "nation",
                *field == "registered",
                *field == "playing style",
                *field == "the stronger foot",
                *field == "the stronger hand"
            ),
            "{field}: only its flag set"
        );
        let mut playable = [false; 13];
        playable[0] = *field == "a playable rating";
        assert_eq!(locks.playable, playable, "{field}'s playable flags");
        let mut skills = [false; 41];
        skills[0] = *field == "a skill";
        assert_eq!(locks.cards.skills, skills, "{field}'s skill flags");
        let mut com_styles = [false; 7];
        com_styles[0] = *field == "a COM style";
        assert_eq!(
            locks.cards.com_styles, com_styles,
            "{field}'s COM style flags"
        );
    }
}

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

/// The badge texts a frame's Skills header drew (`"<tier>: <non-free>
/// of <limit>"`): the Label nodes of that shape.
fn badge_labels(nodes: &[accesskit::Node]) -> Vec<&str> {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter_map(accesskit::Node::value)
        .filter(|value| {
            value.rsplit_once(": ").is_some_and(|(_, count)| {
                count.split_once(" of ").is_some_and(|(non_free, limit)| {
                    non_free.parse::<i32>().is_ok() && limit.parse::<u8>().is_ok()
                })
            })
        })
        .collect()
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

/// The Select all similar players button's node (the quick actions'
/// head, under the list).
fn similar_button(nodes: &[accesskit::Node]) -> &accesskit::Node {
    node_labeled(nodes, Role::Button, "Select all similar players")
}

/// The window's nodes: `dialog_nodes` for its title, `pairs` a
/// `frame_ids` frame's.
fn similar_nodes(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<&accesskit::Node> {
    prompt::dialog_nodes(pairs, "Select all similar players")
}

/// The window's CheckBox whose label starts with `label` (`Position`,
/// `Cards`, `Stats`).
fn similar_checkbox<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> &'a accesskit::Node {
    similar_nodes(pairs)
        .into_iter()
        .find(|node| {
            node.role() == Role::CheckBox
                && node.label().is_some_and(|text| text.starts_with(label))
        })
        .unwrap_or_else(|| panic!("no box {label:?} in the window"))
}

/// The window's RadioButton labeled `label` (the team's name, `Every
/// team`).
fn similar_radio<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> &'a accesskit::Node {
    similar_nodes(pairs)
        .into_iter()
        .find(|node| node.role() == Role::RadioButton && node.label() == Some(label))
        .unwrap_or_else(|| panic!("no radio {label:?} in the window"))
}

/// The window's action button: `Select N players`, or the disabled `No
/// other player matches` when he alone matches.
fn select_button(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> &accesskit::Node {
    similar_nodes(pairs)
        .into_iter()
        .find(|node| {
            node.role() == Role::Button
                && node.label().is_some_and(|label| {
                    label.starts_with("Select ") || label == "No other player matches"
                })
        })
        .expect("the window's Select button")
}

/// One `frame_ids` frame's pairs (the window's nodes are looked up in
/// them).
fn draw_pairs(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    pairs
}

/// The button clicked: the window open on the selected player, its
/// frame's pairs returned.
fn open_similar(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let nodes = draw(window, view);
    click(window, similar_button(&nodes), view);
    assert!(view.similar.is_some(), "the window opened");
    draw_pairs(window, view)
}

/// `team`'s rostered rows as `(team id, slot)`, in roster order: the
/// slots holding a player id other than 0.
fn rostered(team: &TeamEntry) -> Vec<(u32, u8)> {
    team.roster
        .iter()
        .enumerate()
        .filter(|(_, roster)| roster.player_id != 0)
        .map(|(slot, _)| (team.id, u8::try_from(slot).unwrap()))
        .collect()
}

/// Premise: `team`'s roster holds `id` at each of `slots`' `(slot, id)`
/// pairs.
fn assert_slots_hold(file: &EditFile, team: u32, slots: &[(u8, u32)]) {
    for &(slot, id) in slots {
        assert_eq!(
            file.team(team).unwrap().roster[usize::from(slot)].player_id,
            id,
            "premise: slot {slot} holds player {id}"
        );
    }
}

/// The cup rows matching `player` on the named boxes, as a test's own
/// loop counts them: `position` the registered position, `cards` the
/// skills and COM styles both, `stats` the ability stats. Every cup
/// team's roster (a player on two teams is two rows).
fn own_matches(
    file: &EditFile,
    player: &PlayerEntry,
    position: bool,
    cards: bool,
    stats: bool,
) -> Vec<(u32, u8)> {
    let players: HashMap<u32, &PlayerEntry> = file
        .players()
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();
    crate::session::cup::cup_teams(file)
        .flat_map(|team| {
            rostered(team).into_iter().filter_map(|(team_id, slot)| {
                players
                    .get(&team.roster[usize::from(slot)].player_id)
                    .map(|entry| (team_id, slot, entry))
            })
        })
        .filter(|(_, _, entry)| {
            (!position || entry.positions.registered == player.positions.registered)
                && (!cards
                    || entry.skills.skills == player.skills.skills
                        && entry.skills.com_styles == player.skills.com_styles)
                && (!stats || entry.stats.abilities() == player.stats.abilities())
        })
        .map(|(team_id, slot, _)| (team_id, slot))
        .collect()
}

/// `anchor` first, then `rows` without it: the order `matching` answers
/// in — his row leads the scope's, the rest in list order.
fn anchor_first(anchor: (u32, u8), rows: impl IntoIterator<Item = (u32, u8)>) -> Vec<(u32, u8)> {
    std::iter::once(anchor)
        .chain(rows.into_iter().filter(|&row| row != anchor))
        .collect()
}

/// The SE-GUI-91 save's view, opened on /gd/'s player 10: /gd/'s and
/// 835's players are clones (all CB, all stats 77, no cards) with the
/// scenario's premise written in — 10 and 19 alike on the three boxes as
/// LBs, 12 and 17 on the stats and cards as RBs, 13 on the stats alone,
/// and three of 835's on the stats, so Every team's count reaches a team
/// outside the 4cc category.
fn similar_91_view(test: &str) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let position =
        |name: &str| u8::try_from(POSITIONS.iter().position(|&p| p == name).unwrap()).unwrap();
    for (id, byte) in [(72210, "LB"), (72219, "LB"), (72212, "RB"), (72217, "RB")] {
        file.player_mut(id).unwrap().positions.registered = position(byte);
    }
    for id in [72210, 72212, 72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.skills.skills[0] = true;
        player.skills.com_styles[0] = true;
    }
    for id in [72210, 72212, 72213, 72217, 72219] {
        file.player_mut(id).unwrap().stats.speed = 82;
    }
    for slot in 0..3 {
        let id = file.team(835).unwrap().roster[slot].player_id;
        file.player_mut(id).unwrap().stats.speed = 82;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    (view, Headless::sized(DEFAULT_PANE.x, 1000.0))
}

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

    // The three ticked again on /gd/: `Select 2 players`, and Select
    // makes 10 and 19 the group.
    click(&mut window, similar_checkbox(&pairs, "Position"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    click(&mut window, similar_checkbox(&pairs, "Cards"), &mut view);
    let pairs = draw_pairs(&mut window, &mut view);
    click(&mut window, similar_radio(&pairs, "/gd/"), &mut view);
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

// A Select on the team radio (the window's default) leaves the list's
// controls alone: the selector, the typed filter and the category stay.
// The `Every team` arm's writes are not a team-scoped Select's.
#[test]
fn select_on_the_team_leaves_the_selector_filter_and_category_alone() {
    let (mut view, mut window) = gd_view("similar_team_select_keeps_controls", 9);
    view.team_category = TeamCategory::FourCc;
    // A filter the anchor's row passes: the start of his name.
    let name = display_name(&player_entry(&view, 72210).name);
    let filter = name[..4].to_owned();
    view.filter = filter.clone();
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
        "premise: his team chosen at open"
    );
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    assert_eq!(view.team, TeamChoice::Team(GD), "the selector unmoved");
    assert_eq!(view.filter, filter, "the filter kept");
    assert_eq!(
        view.team_category,
        TeamCategory::FourCc,
        "the category kept"
    );
    assert_eq!(view.group, expected, "the Select made the group");
}

// The team-scoped match reads the roster, not the filtered rows: a
// filter showing the anchor and hiding one of his matches still groups
// him (the Select keeps the filter, so only his row would stay listed).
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
    assert_eq!(view.filter, "72210", "the filter kept");
    assert_eq!(view.group, expected, "the Select made the group");
    assert!(
        view.group.contains(&(GD, 18)),
        "the filtered-out match is in the group"
    );
}

// The same Select opened under an All-teams selector: the window's team
// radio is a scope of its own, so the selector, the filter and the
// category stay as they were.
#[test]
fn select_on_the_team_under_all_teams_keeps_the_selector() {
    let (mut view, mut window) = gd_view("similar_all_select_keeps", 9);
    view.team = TeamChoice::All;
    view.team_category = TeamCategory::FourCc;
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
        "premise: his row is listed"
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
        "premise: his team chosen at open"
    );
    click(&mut window, select_button(&pairs), &mut view);
    assert!(view.similar.is_none(), "Select closed the window");
    assert_eq!(view.team, TeamChoice::All, "the selector unmoved");
    assert_eq!(view.filter, name[..4], "the filter kept");
    assert_eq!(
        view.team_category,
        TeamCategory::FourCc,
        "the category kept"
    );
    assert_eq!(view.group, expected, "the Select made the group");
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
        (position.y0 - match_line.y1 - 4.0).abs() <= 0.5,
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

// `matching` with no box ticked: every rostered row of the scope, the
// anchor first then the rest in list order — the team's roster order,
// or every cup team's in record order.
#[test]
fn matching_with_no_box_ticked_matches_the_whole_scope() {
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let none = similar::Boxes {
        position: false,
        cards: false,
        stats: false,
    };
    let gd: Vec<(u32, u8)> = rostered(file.team(GD).unwrap());
    assert!(gd.contains(&(GD, 9)), "premise: the anchor rostered");
    let expected = anchor_first((GD, 9), gd);
    assert_eq!(
        similar::matching(&file, (GD, 9), none, similar::Scope::Team),
        expected,
        "the whole roster, the anchor first"
    );
    let expected = anchor_first(
        (GD, 9),
        crate::session::cup::cup_teams(&file).flat_map(rostered),
    );
    assert_eq!(
        similar::matching(&file, (GD, 9), none, similar::Scope::All),
        expected,
        "every cup roster, the anchor first"
    );
}

// `matching` under a ticked box: the anchor first, and Every team adds
// the other cup teams' matching rows in record order.
#[test]
fn matching_the_anchor_first_and_every_team_adds_other_teams() {
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let stats = similar::Boxes {
        position: false,
        cards: false,
        stats: true,
    };
    let team = similar::matching(&file, (GD, 9), stats, similar::Scope::Team);
    let every = similar::matching(&file, (GD, 9), stats, similar::Scope::All);
    assert_eq!(team.first(), Some(&(GD, 9)), "the anchor first");
    assert_eq!(every.first(), Some(&(GD, 9)), "the anchor first");
    // The fixture's /gd/ are clones: the whole roster shares 10's stats,
    // him first then roster order; Every team adds the other cup teams'
    // stat-equals.
    let gd: Vec<(u32, u8)> = rostered(file.team(GD).unwrap())
        .into_iter()
        .filter(|&row| row != (GD, 9))
        .collect();
    assert_eq!(
        team,
        anchor_first((GD, 9), gd),
        "the team's stat-equals, roster order"
    );
    let p10 = file.player(72210).unwrap();
    let expected = anchor_first((GD, 9), own_matches(&file, p10, false, false, true));
    assert_eq!(
        every, expected,
        "every stat-equal row in the cup, the anchor first"
    );
    assert!(
        every.iter().any(|&(team_id, _)| team_id != GD),
        "other teams' rows added"
    );
}

// `matching` under Cards: a player matches only when his skills and his
// COM styles are both the anchor's.
#[test]
fn cards_match_on_the_skills_and_the_com_styles_both() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(
        &file,
        GD,
        &[(9, 72210), (11, 72212), (12, 72213), (18, 72219)],
    );
    // The fixture's /gd/ are clones with no cards: the anchor and 19
    // hold one skill and one COM style; 12 the same skill but another
    // COM style, 13 the same COM style but another skill — one of a
    // kind each, so a count of them could not tell the three apart.
    for id in [72210, 72219, 72212] {
        file.player_mut(id).unwrap().skills.skills[0] = true;
    }
    for id in [72210, 72219, 72213] {
        file.player_mut(id).unwrap().skills.com_styles[0] = true;
    }
    file.player_mut(72212).unwrap().skills.com_styles[6] = true;
    file.player_mut(72213).unwrap().skills.skills[40] = true;
    let cards = |id| {
        let skills = &file.player(id).unwrap().skills;
        (skills.skills, skills.com_styles)
    };
    let (skills, com_styles) = cards(72210);
    let count = |set: &[bool]| set.iter().filter(|&&held| held).count();
    for id in [72210, 72212, 72213, 72219] {
        let (his_skills, his_com_styles) = cards(id);
        assert_eq!(count(&his_skills), 1, "premise: {id} holds one skill");
        assert_eq!(
            count(&his_com_styles),
            1,
            "premise: {id} holds one COM style"
        );
    }
    assert_eq!(cards(72212).0, skills, "premise: 12's skills are 10's");
    assert_ne!(
        cards(72212).1,
        com_styles,
        "premise: 12's COM style differs"
    );
    assert_eq!(
        cards(72213).1,
        com_styles,
        "premise: 13's COM styles are 10's"
    );
    assert_ne!(cards(72213).0, skills, "premise: 13's skill differs");
    assert_eq!(
        cards(72219),
        (skills, com_styles),
        "premise: 19 equal on both"
    );
    let boxes = similar::Boxes {
        position: false,
        cards: true,
        stats: false,
    };
    let matched = similar::matching(&file, (GD, 9), boxes, similar::Scope::Team);
    assert!(matched.contains(&(GD, 18)), "19 matches");
    assert!(!matched.contains(&(GD, 11)), "12's COM styles differ");
    assert!(!matched.contains(&(GD, 12)), "13's skills differ");
}

// `matching` under Stats reads the whole ability line, not Speed
// alone: 12, 10's equal on position, cards and Speed but a point apart
// on the last ability stat, stays out.
#[test]
fn stats_match_on_every_ability_stat_not_speed_alone() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(&file, GD, &[(9, 72210), (11, 72212), (12, 72213)]);
    let last = file.player(72210).unwrap().stats.abilities()[24];
    assert!(
        last.is_some(),
        "premise: PES 21 stores the last ability stat"
    );
    file.player_mut(72212)
        .unwrap()
        .stats
        .set_ability(24, last.unwrap() + 1);
    let p10 = file.player(72210).unwrap();
    let p12 = file.player(72212).unwrap();
    assert_eq!(
        p12.positions.registered, p10.positions.registered,
        "premise: 12's position is 10's"
    );
    assert_eq!(
        (p12.skills.skills, p12.skills.com_styles),
        (p10.skills.skills, p10.skills.com_styles),
        "premise: 12's cards are 10's"
    );
    assert_eq!(
        p12.stats.speed, p10.stats.speed,
        "premise: 12's Speed is 10's"
    );
    let differ: Vec<usize> = (0..25)
        .filter(|&index| p12.stats.abilities()[index] != p10.stats.abilities()[index])
        .collect();
    assert_eq!(
        differ,
        [24],
        "premise: the ability stats differ at the last alone"
    );
    let stats = similar::Boxes {
        position: false,
        cards: false,
        stats: true,
    };
    let matched = similar::matching(&file, (GD, 9), stats, similar::Scope::Team);
    assert!(
        !matched.contains(&(GD, 11)),
        "12's last ability stat differs"
    );
    assert!(matched.contains(&(GD, 12)), "13, unchanged, matches");
}

// `matching` under Every team scans the cup's teams alone: a save
// holding a team outside the cup, as a save made from the stock game
// holds the game's own clubs, adds none of its rows, though every one
// is a rostered player a `file.teams()` scan would take.
#[test]
fn matching_under_every_team_skips_the_teams_outside_the_cup() {
    use crate::test_support::cup_save::{
        OUTSIDE_TEAM, assert_premises, outside_cup_file, outside_players,
    };
    let (file, unrostered) = outside_cup_file(PesVersion::Pes21);
    assert_premises(&file, unrostered);
    let rostered_ids: std::collections::HashSet<u32> = file
        .team(OUTSIDE_TEAM)
        .unwrap()
        .roster
        .iter()
        .map(|slot| slot.player_id)
        .collect();
    for id in outside_players(&file) {
        assert!(
            rostered_ids.contains(&id),
            "premise: {id} is on team {OUTSIDE_TEAM}'s roster"
        );
    }
    let none = similar::Boxes {
        position: false,
        cards: false,
        stats: false,
    };
    let matched = similar::matching(&file, (GD, 9), none, similar::Scope::All);
    assert!(
        matched.iter().all(|&(team_id, _)| team_id != OUTSIDE_TEAM),
        "no row of the outside team"
    );
}

// `matching` reads each ticked box's fields alone: a Weak Foot Usage, a
// Form or a playing style apart — none of them a box's — leaves the row
// in, and so does one player a step apart on every other field the
// boxes leave out, all of them at once (a version comparing any one of
// them leaves him out).
#[test]
fn matching_reads_only_the_ticked_boxes_fields() {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    assert_slots_hold(
        &file,
        GD,
        &[
            (9, 72210),
            (4, 72205),
            (11, 72212),
            (12, 72213),
            (16, 72217),
        ],
    );
    let p10 = file.player(72210).unwrap().clone();
    // Each of the four differs from 10 on fields no box reads, each value
    // one step inside its range (Weak Foot Usage 0 to 3, Form 0 to 7, a
    // style index the version lists; Height and Weight a byte each,
    // Weak Foot Accuracy 0 to 3, Injury Resistance and a playable rating
    // 0 to 2, the stronger foot and hand 0 or 1).
    let step = |value: u8, max: u8| {
        if value < max { value + 1 } else { value - 1 }
    };
    let weak_foot = step(p10.stats.weak_foot_usage, 3);
    let form = step(p10.stats.form, 7);
    let style = if playstyle::decode(PesVersion::Pes21, p10.positions.playing_style + 1).is_ok() {
        p10.positions.playing_style + 1
    } else {
        p10.positions.playing_style - 1
    };
    // A playable entry other than the registered position's.
    let at = PLAYABLE_POSITIONS
        .iter()
        .position(|&position| position != usize::from(p10.positions.registered))
        .expect("a playable entry other than the registered position's");
    file.player_mut(72212).unwrap().stats.weak_foot_usage = weak_foot;
    file.player_mut(72213).unwrap().stats.form = form;
    file.player_mut(72217).unwrap().positions.playing_style = style;
    {
        let five = file.player_mut(72205).unwrap();
        five.basic.height = step(p10.basic.height, u8::MAX);
        five.basic.weight = step(p10.basic.weight, u8::MAX);
        five.stats.weak_foot_accuracy = step(p10.stats.weak_foot_accuracy, 3);
        five.stats.injury_resistance = step(p10.stats.injury_resistance, 2);
        five.positions.playable[at] = step(p10.positions.playable[at], 2);
        five.positions.stronger_foot = step(p10.positions.stronger_foot, 1);
        if let Some(hand) = p10.positions.stronger_hand {
            five.positions.stronger_hand = Some(step(hand, 1));
        }
        // Star rating and playing attitude differ too, each a step
        // inside its range (0 to 7, 0 to 3).
        five.stats.star = p10
            .stats
            .star
            .map(|star| if star < 7 { star + 1 } else { star - 1 });
        five.stats.playing_attitude = p10.stats.playing_attitude.map(|attitude| {
            if attitude < 3 {
                attitude + 1
            } else {
                attitude - 1
            }
        });
    }
    type Get = fn(&PlayerEntry) -> u8;
    let cases: [(u32, u8, &str, Get); 3] = [
        (72212, 11, "Weak Foot Usage", |p| p.stats.weak_foot_usage),
        (72213, 12, "Form", |p| p.stats.form),
        (72217, 16, "playing style", |p| p.positions.playing_style),
    ];
    let all = similar::Boxes {
        position: true,
        cards: true,
        stats: true,
    };
    let matched = similar::matching(&file, (GD, 9), all, similar::Scope::Team);
    // Premise: `id`'s player shares 10's fields on every box.
    let boxes_hold = |id: u32, player: &PlayerEntry| {
        assert_eq!(
            player.stats.abilities(),
            p10.stats.abilities(),
            "premise: {id}'s ability stats are 10's"
        );
        assert_eq!(
            player.positions.registered, p10.positions.registered,
            "premise: {id}'s registered position is 10's"
        );
        assert_eq!(
            (player.skills.skills, player.skills.com_styles),
            (p10.skills.skills, p10.skills.com_styles),
            "premise: {id}'s cards are 10's"
        );
    };
    for (id, slot, field, get) in cases {
        let player = file.player(id).unwrap();
        assert_ne!(get(player), get(&p10), "premise: {id}'s {field} differs");
        boxes_hold(id, player);
        assert!(matched.contains(&(GD, slot)), "{id}'s {field} is no box's");
    }
    // 72205's premises: each remaining excluded field differs, and he
    // matches on the boxes all the same.
    let differs: [(&str, Get); 5] = [
        ("Height", |p| p.basic.height),
        ("Weight", |p| p.basic.weight),
        ("Weak Foot Accuracy", |p| p.stats.weak_foot_accuracy),
        ("Injury Resistance", |p| p.stats.injury_resistance),
        ("the stronger foot", |p| p.positions.stronger_foot),
    ];
    let five = file.player(72205).unwrap();
    for (field, get) in differs {
        assert_ne!(get(five), get(&p10), "premise: 72205's {field} differs");
    }
    // Star and playing attitude are `Option`s no box reads: he differs
    // on both, each stored in range on this version.
    assert!(
        [p10.stats.star, five.stats.star]
            .into_iter()
            .all(|star| star.is_some_and(|star| star <= 7))
            && [p10.stats.playing_attitude, five.stats.playing_attitude]
                .into_iter()
                .all(|attitude| attitude.is_some_and(|attitude| attitude <= 3)),
        "premise: star and playing attitude stored in range"
    );
    assert_ne!(
        five.stats.star, p10.stats.star,
        "premise: 72205's star differs"
    );
    assert_ne!(
        five.stats.playing_attitude, p10.stats.playing_attitude,
        "premise: 72205's playing attitude differs"
    );
    assert_ne!(
        five.positions.playable[at], p10.positions.playable[at],
        "premise: 72205's playable rating differs"
    );
    assert!(
        p10.positions.stronger_hand.is_some(),
        "premise: PES 21 stores the stronger hand"
    );
    assert_ne!(
        five.positions.stronger_hand, p10.positions.stronger_hand,
        "premise: 72205's stronger hand differs"
    );
    boxes_hold(72205, five);
    assert!(matched.contains(&(GD, 4)), "72205's fields are no box's");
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

mod batch;
mod cards;
mod group_edits;
mod members;

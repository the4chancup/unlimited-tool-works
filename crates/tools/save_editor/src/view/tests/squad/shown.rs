use super::*;

use crate::view::squad::{COM_STYLE_SHORT, SKILL_SHORT};
use studio_core::StudioTool;

/// `gd_named`'s save with every /gd/ player's cards cleared and only
/// 72203's Heading and Scissors Feint and 72207's Heading set — the
/// SE-GUI-96 premise that no other player holds a card.
fn gd_held(test: &str) -> PathBuf {
    let path = gd_named(test);
    let heading = SKILLS
        .iter()
        .position(|skill| *skill == "heading")
        .expect("heading is a skill");
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill");
    let mut file = EditFile::load(&path).unwrap();
    let ids = gd_ids(&file);
    assert!(
        ids.contains(&72203) && ids.contains(&72207),
        "premise: 72203 and 72207 are /gd/ players"
    );
    for id in ids {
        let player = file.player_mut(id).unwrap();
        player.skills = pes_savefile::model::PlayerSkills::default();
        if id == 72203 {
            player.skills.skills[heading] = true;
            player.skills.skills[scissors] = true;
        }
        if id == 72207 {
            player.skills.skills[heading] = true;
        }
    }
    file.save(&path).unwrap();
    path
}

/// Whether a node of `role` labeled `label` stands in `nodes` — the
/// `node_labeled` find without its panic; a Label's text is its value.
fn has_labeled(nodes: &[accesskit::Node], role: Role, label: &str) -> bool {
    nodes.iter().any(|node| {
        node.role() == role && (node.label() == Some(label) || node.value() == Some(label))
    })
}

/// The Show row's `All` beside `None`, the groups' one: the Cards
/// toggle's first word is an `All` button too.
fn groups_all(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let none = node_labeled(nodes, Role::Button, "None")
        .bounds()
        .expect("None's bounds");
    let x = |node: &&accesskit::Node| node.bounds().expect("All's bounds").x0;
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some("All"))
        .filter(|node| x(node) < none.x0)
        .max_by(|a, b| x(a).total_cmp(&x(b)))
        .expect("an All left of None")
}

/// `name`'s row's cell texts in column order.
fn row_texts(nodes: &[accesskit::Node], name: &str) -> Vec<String> {
    row_cells(nodes, name)
        .iter()
        .filter_map(|node| node.value().map(str::to_owned))
        .collect()
}

// The Show row by its clicks on /gd/ under the official ruleset, with
// 72203 holding Heading and Scissors Feint and 72207 Heading alone:
// unticking Ability stats takes its group heading and columns, None
// leaves the slot, name and Pos columns alone, All restores every
// group, and the Cards toggle's Owned swaps the Skills, Tricks and COM
// playing styles columns for two Cards held columns — 72203's row
// reading Heading then Scissors Feint, 72207's Heading in the first,
// every other row empty. A held card clicked and Space pressed changes
// nothing.
// SE-GUI-96
#[test]
fn the_show_row_by_clicks() {
    let path = gd_held("squad_show_clicks");
    {
        let file = EditFile::load(&path).unwrap();
        let holding: Vec<u32> = gd_ids(&file)
            .into_iter()
            .filter(|id| {
                let player = file.player(*id).unwrap();
                player.skills.skills.iter().any(|&held| held)
                    || player.skills.com_styles.iter().any(|&held| held)
            })
            .collect();
        assert_eq!(
            holding,
            vec![72203, 72207],
            "premise: only they hold a card"
        );
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that every column is in view.
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        has_labeled(&nodes, Role::Label, "Ability stats"),
        "premise: the group shows"
    );

    // Unticking Ability stats takes its heading and columns.
    click(
        &mut window,
        node_labeled(&nodes, Role::CheckBox, "Ability stats"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        !has_labeled(&nodes, Role::Label, "Ability stats"),
        "the group heading is gone"
    );
    let stat = stat_name(PesVersion::Pes21, ABILITY_STATS[0]);
    assert!(!has_heading(&nodes, &stat), "its columns are gone");
    for title in [
        "General info",
        "Main stats",
        "Playable positions",
        "Ability stats",
        "Skills",
        "Tricks",
        "COM playing styles",
    ] {
        assert_eq!(
            node_labeled(&nodes, Role::CheckBox, title).toggled(),
            Some(if title == "Ability stats" {
                accesskit::Toggled::False
            } else {
                accesskit::Toggled::True
            }),
            "{title}'s box, only Ability stats unticked"
        );
    }

    // None leaves the slot, name and Pos columns alone.
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "None"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    let headings: Vec<String> = column_headings(&nodes)
        .iter()
        .map(|(text, _)| text.clone())
        .collect();
    assert_eq!(
        headings,
        ["#", "Name", "Pos"],
        "only the frozen columns' headings"
    );

    // All restores every group.
    click(&mut window, groups_all(&nodes), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        has_labeled(&nodes, Role::Label, "Ability stats"),
        "All restored the group"
    );

    // The Cards toggle's Owned swaps the card columns for each player's
    // own cards.
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Owned"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert!(has_heading(&nodes, "Cards held"), "the run's heading");
    for gone in ["Skills", "Tricks", "COM playing styles"] {
        assert!(
            !has_labeled(&nodes, Role::Label, gone),
            "the {gone} group gave way"
        );
    }
    assert!(
        !has_heading(&nodes, "Scissors Feint"),
        "the card columns are gone"
    );
    assert!(chosen(&nodes, "Owned"), "the Owned segment is held");

    // The run's right edge is the last chip's right edge plus the held
    // cell's padding: no column stands empty past the chips.
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let run_right = heading_bounds(&nodes, "Cards held").x1;
    let row_bottom = heading_bounds(&nodes, "#").y1 as f32;
    let visuals = window.ctx.global_style().visuals.clone();
    let chip_right = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.fill == palette(&visuals).faint_fill
                    && (rect.rect.height() - 16.0).abs() < 0.5
                    && rect.rect.min.y > row_bottom =>
            {
                Some(f64::from(rect.rect.max.x))
            }
            _ => None,
        })
        .fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (run_right - chip_right - 2.0).abs() < 0.5,
        "the run's right edge {run_right} is the last chip's right edge {chip_right} plus the cell padding"
    );

    // 72203's row reads Heading then Scissors Feint; 72207's Heading
    // alone in the first column; every other row's places empty.
    let cells = row_texts(&nodes, "P72203");
    let heading_at = cells
        .iter()
        .position(|text| text == "Heading")
        .expect("72203's Heading chip");
    let scissors_at = cells
        .iter()
        .position(|text| text == "Scissors Feint")
        .expect("72203's Scissors Feint chip");
    assert!(
        heading_at < scissors_at,
        "Heading then Scissors Feint: {cells:?}"
    );
    let cells = row_texts(&nodes, "P72207");
    assert_eq!(
        cells
            .iter()
            .filter(|text| text.as_str() == "Heading" || text.as_str() == "Scissors Feint")
            .count(),
        1,
        "72207's Heading alone: {cells:?}"
    );
    // The n-th card of every player stands in the n-th column.
    let left = |name: &str, card: &str| {
        row_cells(&nodes, name)
            .into_iter()
            .find(|node| node.value() == Some(card))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("{name} holds {card}"))
            .x0
    };
    assert_eq!(left("P72207", "Heading"), left("P72203", "Heading"));
    for name in ["P72204", "P72210"] {
        let cells = row_texts(&nodes, name);
        assert!(
            !cells
                .iter()
                .any(|text| text == "Heading" || text == "Scissors Feint"),
            "{name}'s held places are empty: {cells:?}"
        );
    }

    // A held card clicked and Space pressed changes nothing.
    let before: Vec<String> = squad_rows(&nodes)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let chip = row_cells(&nodes, "P72203")
        .into_iter()
        .find(|node| node.value() == Some("Heading"))
        .expect("72203's Heading chip node");
    click(&mut window, chip, &mut view);
    window.frame(
        vec![
            key(egui::Key::Space, egui::Modifiers::NONE, true),
            key(egui::Key::Space, egui::Modifiers::NONE, false),
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let nodes = draw(&mut window, &mut view);
    let after: Vec<String> = squad_rows(&nodes)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(
        after, before,
        "a held card's click and Space changed nothing"
    );
    assert!(
        !view.session.as_ref().unwrap().is_dirty(),
        "no unsaved change"
    );
}

// The Cards toggle's held segment is the selection colour under its
// foreground, edged in the selection's own edge (the draft's plain
// `.rate`): the choice changes what the table shows. The positions
// layout's toggle keeps its quiet grey
// (`a_positions_cells_ratings_edge_by_their_fills_and_the_layout_toggle`).
#[test]
fn the_cards_toggles_held_segment_is_the_selection_blue() {
    let path = gd_held("squad_cards_blue");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Owned"),
        &mut view,
    );
    // The pointer leaves the toggle, so its segments are at rest.
    window.frame(vec![egui::Event::PointerGone], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let blue = visuals.selection.bg_fill;

    let owned = node_labeled(&nodes, Role::Button, "Owned")
        .bounds()
        .expect("bounds");
    assert_eq!(fill_at(&shapes, owned), Some(blue), "Owned's fill");
    assert_eq!(
        strokes_over(&shapes, owned).last(),
        Some(&egui::Stroke::new(
            1.0,
            studio_core::theme::edge_color(&visuals, blue)
        )),
        "Owned's edge"
    );
    assert_eq!(
        painted_text_color(&shapes, "Owned", owned),
        visuals.selection.stroke.color,
        "Owned's word"
    );

    // An unheld segment keeps the panel's look.
    let short = node_labeled(&nodes, Role::Button, "Short")
        .bounds()
        .expect("bounds");
    assert_ne!(fill_at(&shapes, short), Some(blue), "Short's fill");
    assert_eq!(
        painted_text_color(&shapes, "Short", short),
        visuals.text_color(),
        "Short's word"
    );
}

// The Show row's two settings survive a restart, as the positions
// layout's does: Skills unticked and the Cards toggle's Short picked
// by the row's own clicks are written on the frame, and a new Tool
// reads them; a spelling the toggle does not know reads as All.
// SE-GUI-96
#[test]
fn the_squad_show_settings_survive_a_restart() {
    let dir = crate::test_support::scratch("squad_show_settings");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, fixture_save(PesVersion::Pes21)).unwrap();
    let (ctx, _shared, _events_rx, _requests_rx) =
        crate::test_support::shared_tool_context(&dir, studio_core::Settings::default());
    let mut tool = crate::Tool::new();
    tool.view.open(&path);
    // Wide enough that every box of the row is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut tool.view);

    // The row's own clicks, delivered through the Tool's draw so the
    // settings write-back sees them.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let skills = node_labeled(&nodes, Role::CheckBox, "Skills");
    press_release(&mut window, centre(skills), |ui| tool.view(ui, &ctx));
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let short = node_labeled(&nodes, Role::Button, "Short");
    press_release(&mut window, centre(short), |ui| tool.view(ui, &ctx));
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));

    let settings = ctx.tool_settings(crate::messages::TOOL_ID);
    let groups = settings
        .get("squad_groups")
        .and_then(toml::Value::as_array)
        .expect("squad_groups written");
    assert!(
        groups.iter().any(|group| group.as_str() == Some("main")),
        "the other keys written"
    );
    assert!(
        !groups.iter().any(|group| group.as_str() == Some("skills")),
        "the unticked key left the list"
    );
    assert_eq!(
        settings.get("squad_cards").and_then(toml::Value::as_str),
        Some("short"),
        "the Cards toggle's pick written"
    );

    // The editor started again holds both.
    let mut restarted = crate::Tool::new();
    restarted.view.open(&path);
    window.frame(Vec::new(), |ui| restarted.view(ui, &ctx));
    assert!(
        !restarted
            .view
            .squad_groups
            .iter()
            .any(|group| group == "skills"),
        "the restart holds the untick"
    );
    assert_eq!(
        restarted.view.squad_cards,
        CardsShown::Short,
        "the restart holds the Cards toggle's pick"
    );
    assert_eq!(
        CardsShown::from_setting("bogus"),
        CardsShown::All,
        "an unknown spelling reads as All"
    );

    // Owned clicked through the Tool's draw the same way: the setting
    // reads `owned` and the reopened screen holds Owned's segment.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let owned = node_labeled(&nodes, Role::Button, "Owned");
    press_release(&mut window, centre(owned), |ui| tool.view(ui, &ctx));
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let settings = ctx.tool_settings(crate::messages::TOOL_ID);
    assert_eq!(
        settings.get("squad_cards").and_then(toml::Value::as_str),
        Some("owned"),
        "Owned written"
    );
    let mut owned_again = crate::Tool::new();
    owned_again.view.open(&path);
    press_squad(&mut window, &mut owned_again.view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| owned_again.view(ui, &ctx));
    assert_eq!(
        owned_again.view.squad_cards,
        CardsShown::Owned,
        "the reopen holds Owned"
    );
    assert!(chosen(&nodes, "Owned"), "Owned's segment held");

    // And the toggle's own All.
    let all = cards_all(&nodes);
    press_release(&mut window, centre(all), |ui| owned_again.view(ui, &ctx));
    window.frame(Vec::new(), |ui| owned_again.view(ui, &ctx));
    let settings = ctx.tool_settings(crate::messages::TOOL_ID);
    assert_eq!(
        settings.get("squad_cards").and_then(toml::Value::as_str),
        Some("all"),
        "All written"
    );
    let mut all_again = crate::Tool::new();
    all_again.view.open(&path);
    press_squad(&mut window, &mut all_again.view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| all_again.view(ui, &ctx));
    assert_eq!(
        all_again.view.squad_cards,
        CardsShown::All,
        "the reopen holds All"
    );
    let all = cards_all(&nodes);
    assert_eq!(
        all.toggled(),
        Some(accesskit::Toggled::True),
        "All's segment held"
    );
}

// SE-GUI-97's held clause: with the Cards toggle's Owned picked, the
// first Cards held heading clicked puts 72203 (two cards) first and
// 72207 (one) second; the second click puts the other players first,
// in roster order, then 72207, then 72203 — the sort ranks by how
// many cards a player holds, not by a card's name.
// SE-GUI-97
#[test]
fn the_cards_held_heading_sorts_by_count() {
    let path = gd_held("squad_held_sort");
    let file = EditFile::load(&path).unwrap();
    let roster: Vec<String> = gd_ids(&file).iter().map(|id| format!("P{id}")).collect();
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_cards = CardsShown::Owned;
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let order = |nodes: &[accesskit::Node]| -> Vec<String> {
        squad_rows(nodes)
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    };

    // Greatest first: 72203's two cards, 72207's one, the rest tied.
    let nodes = draw(&mut window, &mut view);
    assert!(has_heading(&nodes, "Cards held"), "premise: they show");
    click(&mut window, heading_node(&nodes, "Cards held"), &mut view);
    let nodes = draw(&mut window, &mut view);
    let greatest: Vec<String> = ["P72203".to_owned(), "P72207".to_owned()]
        .into_iter()
        .chain(
            roster
                .iter()
                .filter(|name| name.as_str() != "P72203" && name.as_str() != "P72207")
                .cloned(),
        )
        .collect();
    assert_eq!(order(&nodes), greatest, "greatest first by count");

    // Smallest first turns it: the empty rows in roster order, then
    // 72207, then 72203.
    click(&mut window, heading_node(&nodes, "Cards held"), &mut view);
    let nodes = draw(&mut window, &mut view);
    let smallest: Vec<String> = roster
        .iter()
        .filter(|name| name.as_str() != "P72203" && name.as_str() != "P72207")
        .cloned()
        .chain(["P72207".to_owned(), "P72203".to_owned()])
        .collect();
    assert_eq!(order(&nodes), smallest, "smallest first by count");
}

// The held list follows the groups: one player holding one skill and
// one COM style; with Skills unticked the Cards held column reads the
// COM style and is as wide as a first draw with that choice makes it —
// the widths' cache keeps the shown groups and Cards mode beside the
// ruleset.
// SE-GUI-96
#[test]
fn the_held_list_follows_the_groups() {
    let path = gd_named("squad_held_groups");
    let heading = SKILLS
        .iter()
        .position(|skill| *skill == "heading")
        .expect("heading is a skill");
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            let player = file.player_mut(id).unwrap();
            player.skills = pes_savefile::model::PlayerSkills::default();
            if id == 72203 {
                player.skills.skills[heading] = true;
                player.skills.com_styles[0] = true;
            }
        }
        file.save(&path).unwrap();
    }
    let com_name = card_name(COM_STYLES[0]);
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_cards = CardsShown::Owned;
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    // A draw with every group ticked, so the widths' cache holds that
    // choice's measure before Skills is unticked.
    draw(&mut window, &mut view);
    // Unticking Skills leaves the COM style as the one held card.
    view.squad_groups.retain(|group| group != "skills");
    let nodes = draw(&mut window, &mut view);
    let cells = row_texts(&nodes, "P72203");
    assert_eq!(
        cells
            .iter()
            .filter(|text| **text == "Heading" || **text == com_name)
            .collect::<Vec<_>>(),
        [&com_name],
        "the column reads the COM style alone: {cells:?}"
    );

    // As wide as a first draw with that choice makes it.
    let mut fresh = SaveView::new();
    fresh.open(&path);
    fresh.selected = Some(Selection::Player(722, 0));
    fresh.squad_cards = CardsShown::Owned;
    fresh.squad_groups.retain(|group| group != "skills");
    let mut fresh_window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut fresh_window, &mut fresh);
    let fresh_nodes = draw(&mut fresh_window, &mut fresh);
    let run = |nodes: &[accesskit::Node]| {
        let bounds = heading_bounds(nodes, "Cards held");
        bounds.x1 - bounds.x0
    };
    assert!(
        (run(&nodes) - run(&fresh_nodes)).abs() < 0.5,
        "the unticked draw's held run is a fresh draw's width: {} vs {}",
        run(&nodes),
        run(&fresh_nodes)
    );
}

// The rows share the columns, so the Free cards group holds the cards free
// for everyone: under VTL 12 Friendlies One Touch Pass and Pinpoint Crossing,
// free for non-medals alone, and Captaincy, free for the captain, are columns
// of Skills, before the group's fourteen.
// SE-GUI-128
#[test]
fn the_free_cards_columns_are_free_for_everyone() {
    let path = gd_named("squad_free_for_everyone");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vtl12f".to_owned();
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(label_value(&nodes, "Free cards"), "the group stands");
    let headings = column_headings(&nodes);
    let at = |card: &str| {
        headings
            .iter()
            .rposition(|(heading, _)| heading == card)
            .unwrap_or_else(|| panic!("{card} has a column"))
    };
    let (first, end) = (at("Scissors Feint"), at("Trickster"));
    assert_eq!(end - first, 14, "the cards free for everyone");
    for card in ["Heading", "Malicia", "No Look Pass"] {
        assert!((first..end).contains(&at(card)), "{card} is one of them");
    }
    for card in ["One Touch Pass", "Pinpoint Crossing", "Captaincy"] {
        assert!(
            (at("Cut Behind & Turn")..first).contains(&at(card)),
            "{card} is a column of Skills"
        );
    }
}

// A ruleset that sets no cards apart gets no box for them: dbc7 has no
// Tricks or Free cards checkbox.
// SE-GUI-96
#[test]
fn no_box_for_a_group_the_ruleset_lacks() {
    let path = gd_named("squad_show_ruleset");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "dbc7".to_owned();
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        has_labeled(&nodes, Role::CheckBox, "Skills"),
        "premise: the other boxes stand"
    );
    for absent in ["Tricks", "Free cards"] {
        assert!(
            !has_labeled(&nodes, Role::CheckBox, absent),
            "no {absent} box"
        );
    }

    // None and All reach the tricks' group all the same, and leave a group
    // only a later version knows.
    view.squad_groups.push("later".to_owned());
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "None"),
        &mut view,
    );
    assert_eq!(view.squad_groups, ["later"]);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, groups_all(&nodes), &mut view);
    let mut every = vec!["later".to_owned()];
    every.extend(crate::settings::default_squad_groups());
    assert_eq!(view.squad_groups, every);
}

// With None clicked no shown column gives the headings' row an upward
// heading: the row's height still comes from every heading the
// version has, so the painted #, Name and Pos lie inside their cells.
#[test]
fn none_keeps_the_frozen_headings_whole() {
    let path = gd_named("squad_show_none_head");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "None"),
        &mut view,
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let row = heading_bounds(&nodes, "#");
    for text in ["#", "Name", "Pos"] {
        let shape = painted_heading(&shapes, row, text);
        let visual = shape.visual_bounding_rect();
        let cell = heading_bounds(&nodes, text);
        assert!(
            f64::from(visual.min.y) >= cell.y0 - 0.5
                && f64::from(visual.max.y) <= cell.y1 + 0.5
                && f64::from(visual.min.x) >= cell.x0 - 0.5
                && f64::from(visual.max.x) <= cell.x1 + 0.5,
            "the {text} heading's paint {visual:?} inside its cell {cell:?}"
        );
    }
}

/// The Show row's words, boxes and buttons, from left to right.
fn show_row(nodes: &[accesskit::Node]) -> Vec<&str> {
    let row = label_bounds(nodes, "Show");
    let middle = (row.y0 + row.y1) / 2.0;
    let mut items: Vec<(f64, &str)> = nodes
        .iter()
        .filter(|node| matches!(node.role(), Role::Label | Role::CheckBox | Role::Button))
        .filter_map(|node| Some((node.bounds()?, node.label().or(node.value())?)))
        .filter(|(bounds, _)| (bounds.y0..bounds.y1).contains(&middle))
        .map(|(bounds, text)| (bounds.x0, text))
        .collect();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    items.into_iter().map(|(_, text)| text).collect()
}

// A wide window: the Show row's right end is the title's right edge —
// its room runs left under the Team selector — whichever ruleset's boxes
// it holds, and the row stands clear of the title's line over it and of
// the table under it. Its words, boxes and buttons keep one order, the box
// of the cards a ruleset sets apart between Skills and COM playing styles.
// SE-GUI-96
#[test]
fn a_wide_windows_show_row_ends_at_the_titles_edge() {
    let path = gd_named("squad_show_wide");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(2400.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    // The row's last item, the Cards toggle's Short segment, ends at
    // the title's right edge.
    let short_right = |nodes: &[accesskit::Node]| {
        let short = node_labeled(nodes, Role::Button, "Short");
        short.bounds().expect("the Short segment's bounds").x1
    };
    let right = title_right(&shapes, table.min.y);
    assert!(
        (short_right(&nodes) - right).abs() < 1.0,
        "the row's right end at the title's right edge: {} vs {right}",
        short_right(&nodes)
    );

    // The row is as high as the vertical line in it, the lowest of those
    // over the table, as the title's is of the horizontal ones.
    let lowest = |vertical: bool| {
        let lines = shapes.iter().filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, .. }
                if points[0].y < table.min.y && (points[0].x == points[1].x) == vertical =>
            {
                Some(*points)
            }
            _ => None,
        });
        lines
            .max_by(|a, b| a[0].y.total_cmp(&b[0].y))
            .expect("a line over the table")
    };
    let ([title_line, _], [row_top, row_bottom]) = (lowest(false), lowest(true));
    // The line parts the groups' boxes and buttons from the Cards toggle.
    let none = node_labeled(&nodes, Role::Button, "None").bounds();
    let (left, right_of_line) = (
        none.expect("None's bounds").x1,
        label_bounds(&nodes, "Cards").x0,
    );
    assert!(
        (left..right_of_line).contains(&f64::from(row_top.x)),
        "the line at {} between None and Cards, {left} to {right_of_line}",
        row_top.x
    );
    let (title_line, row_top, row_bottom) = (title_line.y, row_top.y, row_bottom.y);
    assert!(
        (row_top - title_line - 11.5).abs() <= 0.5,
        "the row starts 11.5 under the title's line: {row_top} vs {title_line}"
    );
    assert!(
        (table.min.y - row_bottom - 7.0).abs() <= 0.5,
        "the table starts 7 under the row: {} vs {row_bottom}",
        table.min.y
    );

    // A ruleset with no Tricks box makes the row shorter: it still ends there.
    assert!(
        has_labeled(&nodes, Role::CheckBox, "Tricks"),
        "premise: the official ruleset has the box"
    );
    let mut items = vec![
        "Show",
        "General info",
        "Main stats",
        "Playable positions",
        "Ability stats",
        "Skills",
        "Tricks",
        "COM playing styles",
        "All",
        "None",
        "Cards",
        "All",
        "Owned",
        "Short",
    ];
    assert_eq!(show_row(&nodes), items, "the official ruleset's row");
    view.aatf_ruleset = "dbc7".to_owned();
    let nodes = draw(&mut window, &mut view);
    assert!(
        !has_labeled(&nodes, Role::CheckBox, "Tricks"),
        "premise: dbc7 has none"
    );
    items.retain(|item| *item != "Tricks");
    assert_eq!(show_row(&nodes), items, "dbc7's row");
    assert!(
        (short_right(&nodes) - right).abs() < 1.0,
        "the shorter row's right end: {} vs {right}",
        short_right(&nodes)
    );
}

// The Cards toggle's Short draws each held card under its short name,
// the full name on hover; Owned draws the full names.
// SE-GUI-96
#[test]
fn the_cards_short_names_hover_the_full() {
    let path = gd_held("squad_cards_short");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);

    // Short pressed through its segment.
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Short"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    let cells = row_texts(&nodes, "P72203");
    let heading = cells
        .iter()
        .position(|text| text.as_str() == "Heading")
        .expect("the Heading chip");
    let scissors = cells
        .iter()
        .position(|text| text.as_str() == "Scissors")
        .expect("the Scissors short chip");
    assert!(heading < scissors, "Heading then Scissors: {cells:?}");
    assert!(
        !cells.iter().any(|text| text == "Scissors Feint"),
        "no full name under Short: {cells:?}"
    );

    // Hovering the short chip names the full card: the chip is the
    // Scissors-valued cell of 72203's row — the headings' row carries a
    // Scissors label of its own.
    let chip = only(
        row_cells(&nodes, "P72203")
            .into_iter()
            .filter(|node| node.value() == Some("Scissors"))
            .collect(),
        "the Scissors chip on 72203's row",
    );
    let chip_bounds = chip.bounds().expect("the chip's bounds");
    let row_bounds = label_bounds(&nodes, "P72203");
    assert!(
        chip_bounds.y0 < row_bounds.y1 && chip_bounds.y1 > row_bounds.y0,
        "premise: the hovered chip lies on 72203's row: {chip_bounds:?} vs {row_bounds:?}"
    );
    let tip = tooltip_containing(&mut window, &mut view, centre(chip), "Scissors Feint")
        .expect("the chip's hover names the full card");
    assert!(tip.contains("Scissors Feint"), "{tip:?}");

    // Owned draws the full names again.
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Owned"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    let cells = row_texts(&nodes, "P72203");
    assert!(
        cells.iter().any(|text| text == "Scissors Feint"),
        "Owned's full name: {cells:?}"
    );
    assert!(
        !cells.iter().any(|text| text.as_str() == "Scissors"),
        "no short name under Owned: {cells:?}"
    );
}

// The short names are the editor's own, one word each: every entry
// non-empty and holding no space, all 48 distinct across the two
// tables, and the draft's `CARD_SHORT` pairs holding.
#[test]
fn the_cards_short_names_table() {
    // The draft's CARD_SHORT (docs/prototypes/tools/save_editor.js),
    // each card's id and short name as it has them.
    const CARD_SHORT: [(&str, &str); 48] = [
        ("scissors_feint", "Scissors"),
        ("flip_flap", "FlipFlap"),
        ("marseille_turn", "Marseille"),
        ("sombrero", "Sombrero"),
        ("cut_behind_and_turn", "CutBehind"),
        ("scotch_move", "Scotch"),
        ("heading", "Heading"),
        ("long_range_drive", "LongDrive"),
        ("knuckle_shot", "Knuckle"),
        ("acrobatic_finishing", "AcroFinish"),
        ("heel_trick", "HeelTrick"),
        ("first_time_shot", "FirstTime"),
        ("one_touch_pass", "OneTouch"),
        ("weighted_pass", "Weighted"),
        ("pinpoint_crossing", "Pinpoint"),
        ("outside_curler", "OutCurler"),
        ("rabona", "Rabona"),
        ("low_lofted_pass", "LowLofted"),
        ("low_punt_trajectory", "LowPunt"),
        ("long_throw", "LongThrow"),
        ("gk_long_throw", "GKThrow"),
        ("malicia", "Malicia"),
        ("man_marking", "ManMark"),
        ("track_back", "TrackBack"),
        ("acrobatic_clear", "AcroClear"),
        ("captaincy", "Captaincy"),
        ("super_sub", "SuperSub"),
        ("fighting_spirit", "Fighting"),
        ("double_touch", "DblTouch"),
        ("crossover_turn", "Crossover"),
        ("step_on_skill", "StepOn"),
        ("chip_shot", "ChipShot"),
        ("dipping_shots", "Dipping"),
        ("rising_shots", "Rising"),
        ("no_look_pass", "NoLook"),
        ("gk_high_punt", "GKPunt"),
        ("penalty_specialist", "PenSpec"),
        ("gk_penalty_specialist", "GKPenSpec"),
        ("interception", "Intercept"),
        ("long_range_shooting", "LongShoot"),
        ("through_passing", "ThruPass"),
        ("trickster", "Trickster"),
        ("mazing_run", "MazingRun"),
        ("speeding_bullet", "Speeding"),
        ("incisive_run", "Incisive"),
        ("long_ball_expert", "LongBall"),
        ("early_cross", "EarlyCross"),
        ("long_ranger", "LongRanger"),
    ];
    let all: Vec<&str> = SKILL_SHORT
        .iter()
        .chain(COM_STYLE_SHORT.iter())
        .copied()
        .collect();
    assert_eq!(all.len(), 48, "41 skills and 7 COM styles");
    for name in &all {
        assert!(!name.is_empty(), "a short name is empty");
        assert!(!name.contains(' '), "{name:?} holds a space");
    }
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 48, "the short names are distinct");

    for (id, want) in CARD_SHORT {
        let got = SKILLS
            .iter()
            .chain(COM_STYLES.iter())
            .position(|card| *card == id)
            .map(|index| {
                if index < SKILLS.len() {
                    SKILL_SHORT[index]
                } else {
                    COM_STYLE_SHORT[index - SKILLS.len()]
                }
            });
        assert_eq!(got, Some(want), "the short name of {id}");
    }
}

// Under Short the held chips are narrower than under Owned, so more of
// a player's cards fit on screen: the first held column is narrower.
#[test]
fn the_cards_short_columns_are_narrower() {
    let path = gd_named("squad_cards_width");
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill");
    let ranger = COM_STYLES
        .iter()
        .position(|style| *style == "long_ranger")
        .expect("long_ranger is a COM style");
    let heading = SKILLS
        .iter()
        .position(|skill| *skill == "heading")
        .expect("heading is a skill");
    let track = SKILLS
        .iter()
        .position(|skill| *skill == "track_back")
        .expect("track_back is a skill");
    let last_name = {
        let file = EditFile::load(&path).unwrap();
        format!("P{}", *gd_ids(&file).last().unwrap())
    };
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            let player = file.player_mut(id).unwrap();
            player.skills = pes_savefile::model::PlayerSkills::default();
            if id == 72203 {
                player.skills.skills[heading] = true;
                player.skills.com_styles[ranger] = true;
            }
        }
        let last = gd_ids(&file).last().copied().unwrap();
        let player = file.player_mut(last).unwrap();
        player.skills.skills[scissors] = true;
        player.skills.skills[track] = true;
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);

    // The first held column's width: each chip's label starts the same
    // inset into its cell, so the second label's left edge stands one
    // column width right of the first's.
    let column_width = |nodes: &[accesskit::Node], first: &str, second: &str| {
        let cells = row_cells(nodes, "P72203");
        let left = |text: &str| {
            cells
                .iter()
                .find(|node| node.value() == Some(text))
                .and_then(|node| node.bounds())
                .unwrap_or_else(|| panic!("the {text} chip's bounds"))
                .x0
        };
        left(second) - left(first)
    };

    // A held column is as wide as the widest first chip in it, not one
    // row's: the later holder's Track Back is wider than the first
    // holder's Heading, and both players' second chips start at one x.
    view.squad_cards = CardsShown::Owned;
    let nodes = draw(&mut window, &mut view);
    let owned = column_width(&nodes, "Heading", "Long Ranger");
    let (first, second, other_first, other_second) = {
        let cells = row_cells(&nodes, "P72203");
        let bounds = |text: &str| {
            cells
                .iter()
                .find(|node| node.value() == Some(text))
                .and_then(|node| node.bounds())
                .unwrap_or_else(|| panic!("P72203 holds {text}"))
        };
        let other = row_cells(&nodes, &last_name);
        let other_bounds = |text: &str| {
            other
                .iter()
                .find(|node| node.value() == Some(text))
                .and_then(|node| node.bounds())
                .unwrap_or_else(|| panic!("{last_name} holds {text}"))
        };
        (
            bounds("Heading"),
            bounds("Long Ranger"),
            other_bounds("Track Back"),
            other_bounds("Scissors Feint"),
        )
    };
    assert!(
        other_first.x1 > first.x1,
        "premise: the later holder's first chip is the wider one"
    );
    assert_eq!(
        second.x0, other_second.x0,
        "both players' second chips start at one x"
    );
    assert!(
        second.x0 > first.x1 && other_second.x0 > other_first.x1,
        "the second column starts past both first chips"
    );
    view.squad_cards = CardsShown::Short;
    let nodes = draw(&mut window, &mut view);
    let short = column_width(&nodes, "Heading", "LongRanger");
    assert!(
        short < owned,
        "Short's first held column {short} is narrower than Owned's {owned}"
    );
}

// The headings' row keeps the height of the longest heading the save's
// version has, shown or not: Cards Owned, Cards Short, Show's None
// and All again leave the first row's top where All put it.
// SE-GUI-96
#[test]
fn the_heading_row_keeps_its_height_under_every_show_choice() {
    let path = gd_named("squad_cards_height");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);

    let top = |nodes: &[accesskit::Node]| {
        let name = squad_rows(nodes)
            .into_iter()
            .next()
            .expect("a player row")
            .1;
        label_bounds(nodes, &name).y0
    };
    let nodes = draw(&mut window, &mut view);
    let all = top(&nodes);
    for cards in [CardsShown::Owned, CardsShown::Short] {
        view.squad_cards = cards;
        let nodes = draw(&mut window, &mut view);
        assert!(
            (top(&nodes) - all).abs() < 0.5,
            "{cards:?} moved the first row's top"
        );
    }
    view.squad_groups.clear();
    let nodes = draw(&mut window, &mut view);
    assert!(
        (top(&nodes) - all).abs() < 0.5,
        "Show's None moved the first row's top"
    );
    view.squad_groups = crate::settings::default_squad_groups();
    view.squad_cards = CardsShown::All;
    let nodes = draw(&mut window, &mut view);
    assert!(
        (top(&nodes) - all).abs() < 0.5,
        "All again moved the first row's top"
    );

    // The same under All by the Show row's own clicks: None, All and
    // one box leave the first row's top where it was.
    let nodes = draw(&mut window, &mut view);
    let all_top = top(&nodes);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "None"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        (top(&nodes) - all_top).abs() < 0.5,
        "None's click moved the first row's top"
    );
    click(&mut window, groups_all(&nodes), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert!(
        (top(&nodes) - all_top).abs() < 0.5,
        "All's click moved the first row's top"
    );
    click(
        &mut window,
        node_labeled(&nodes, Role::CheckBox, "Skills"),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    assert!(
        (top(&nodes) - all_top).abs() < 0.5,
        "one box's click moved the first row's top"
    );
}

/// The Cards toggle's `All`: the first `All` button right of the Show
/// row's `None`, whose own `All` stands left of it.
fn cards_all(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let none_x = node_labeled(nodes, Role::Button, "None")
        .bounds()
        .expect("None's bounds")
        .x0;
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some("All"))
        .filter(|node| node.bounds().expect("All's bounds").x0 > none_x)
        .min_by(|a, b| {
            a.bounds()
                .expect("All's bounds")
                .x0
                .total_cmp(&b.bounds().expect("All's bounds").x0)
        })
        .expect("the Cards toggle's All")
}

/// A press — a Ctrl+click with `ctrl` — on `name`'s row's cell under
/// `heading`, at the cell's left edge so a card cell's box is not hit
/// (a press on the box flips the card instead of selecting the cell).
fn click_squad_cell(
    window: &mut Headless,
    view: &mut SaveView,
    nodes: &[accesskit::Node],
    name: &str,
    heading: &str,
    ctrl: bool,
) {
    let bounds = table_cell_bounds(nodes, name, heading);
    let at = egui::pos2(
        (bounds.x0 + 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    if ctrl {
        ctrl_click_at(window, at, view);
    } else {
        press_release(window, at, |ui| show(ui, view, &|| Vec::new()));
    }
}

/// /gd/ open on Squad with 72203's Pinpoint Crossing pressed, then
/// 72207's Man Marking and 72203's Acrobatic Clear Ctrl+clicked: the
/// first two cells selected apart, the last the active cell.
fn apart_cells(test: &str) -> (SaveView, Headless, Vec<accesskit::Node>) {
    let path = gd_named(test);
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let mut nodes = draw(&mut window, &mut view);
    click_squad_cell(
        &mut window,
        &mut view,
        &nodes,
        "P72203",
        "Pinpoint Crossing",
        false,
    );
    nodes = draw(&mut window, &mut view);
    click_squad_cell(
        &mut window,
        &mut view,
        &nodes,
        "P72207",
        "Man Marking",
        true,
    );
    nodes = draw(&mut window, &mut view);
    click_squad_cell(
        &mut window,
        &mut view,
        &nodes,
        "P72203",
        "Acrobatic Clear",
        true,
    );
    let nodes = draw(&mut window, &mut view);
    (view, window, nodes)
}

/// Untick Ability stats on the drawn `nodes`: every column right of it
/// moves left.
fn untick_abilities(window: &mut Headless, view: &mut SaveView, nodes: &[accesskit::Node]) {
    click(
        window,
        node_labeled(nodes, Role::CheckBox, "Ability stats"),
        view,
    );
    let hidden = draw(window, view);
    assert!(
        has_heading(nodes, "Speed") && !has_heading(&hidden, "Speed"),
        "premise: the ability columns are gone"
    );
}

// A cell selected apart is kept by its column's key: unticking Ability
// stats moves every Skills, Tricks and COM column's index, and the two
// cells selected apart stay on their cards.
#[test]
fn a_cell_selected_apart_stays_on_its_card() {
    let (mut view, mut window, nodes) = apart_cells("squad_apart_card");
    untick_abilities(&mut window, &mut view, &nodes);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, _) = selection_paint(&shapes, &visuals);
    for (name, heading) in [("P72203", "Pinpoint Crossing"), ("P72207", "Man Marking")] {
        let cell = table_cell_bounds(&nodes, name, heading);
        assert!(
            washed.iter().any(|&rect| painted_cell(rect, cell)),
            "{name}'s {heading} cell is still washed after the columns moved"
        );
    }
}

// While cells are selected apart the players selected together follow
// the cells on each draw: Cards Owned hides the card columns the cells
// name, taking their players out of the group, and All puts them back.
#[test]
fn a_hidden_apart_cell_leaves_the_group_and_a_shown_one_returns() {
    let (mut view, mut window, nodes) = apart_cells("squad_apart_group");
    untick_abilities(&mut window, &mut view, &nodes);
    let nodes = draw(&mut window, &mut view);
    let slot_72207 = slot_of(&view, 722, 72207);
    let slot_72203 = slot_of(&view, 722, 72203);
    assert!(
        view.group.contains(&(722, slot_72207)) && view.group.contains(&(722, slot_72203)),
        "premise: both players are selected together: {:?}",
        view.group
    );

    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Owned"),
        &mut view,
    );
    let _ = draw(&mut window, &mut view);
    assert!(
        !view.group.contains(&(722, slot_72207)),
        "the player whose cell is hidden left the group: {:?}",
        view.group
    );

    let nodes = draw(&mut window, &mut view);
    let all = cards_all(&nodes);
    click(&mut window, all, &mut view);
    let _ = draw(&mut window, &mut view);
    assert!(
        view.group.contains(&(722, slot_72207)),
        "the player is back once his cell shows: {:?}",
        view.group
    );
    assert!(
        view.group.contains(&(722, slot_72203)),
        "and the other stays: {:?}",
        view.group
    );
}

// A skill cell selected apart hides with Skills unticked; the COM style
// cell selected apart after it stays washed — the hidden key does not
// end the wash.
#[test]
fn a_hidden_apart_cell_does_not_hide_the_shown_one() {
    let path = gd_named("squad_apart_com");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let com = card_name(COM_STYLES[0]);
    let nodes = draw(&mut window, &mut view);
    click_squad_cell(&mut window, &mut view, &nodes, "P72207", &com, false);
    let nodes = draw(&mut window, &mut view);
    click_squad_cell(
        &mut window,
        &mut view,
        &nodes,
        "P72203",
        "Pinpoint Crossing",
        true,
    );
    let nodes = draw(&mut window, &mut view);
    click_squad_cell(&mut window, &mut view, &nodes, "P72203", "Pos", true);
    assert_eq!(view.squad_cell.apart.len(), 2, "premise: two cells apart");

    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::CheckBox, "Skills"),
        &mut view,
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let visuals = window.ctx.global_style().visuals.clone();
    let (washed, _) = selection_paint(&shapes, &visuals);
    assert!(
        !has_heading(&nodes, "Pinpoint Crossing"),
        "premise: the Skills columns are gone"
    );
    let cell = table_cell_bounds(&nodes, "P72207", &com);
    assert!(
        washed.iter().any(|&rect| painted_cell(rect, cell)),
        "the COM style's cell stays washed after Skills is unticked"
    );
}

// A click on All or on None leaves every item of the Show row where it stands,
// on the frame of the click and on the next. Neither frame is drawn again: a
// row measured at another width would be, and egui draws a frame only so many
// times before it shows it wherever the row then is.
#[test]
fn the_show_row_stays_in_place_at_a_click_on_all_or_none() {
    let (mut view, mut window) = squad_selection_window("squad_show_place", 1600.0, DEFAULT_PANE.y);
    let place = |nodes: &[accesskit::Node]| {
        let short = node_labeled(nodes, Role::Button, "Short");
        (label_bounds(nodes, "Show"), short.bounds())
    };
    for button in ["None", "All"] {
        let nodes = draw(&mut window, &mut view);
        let before = place(&nodes);
        let at = match button {
            "All" => centre(groups_all(&nodes)),
            _ => centre(node_labeled(&nodes, Role::Button, button)),
        };
        let passes = window.ctx.cumulative_pass_nr();
        let clicked = click_at(&mut window, at, &mut view);
        assert_eq!(
            view.squad_groups.is_empty(),
            button == "None",
            "premise: the click on {button}"
        );
        assert_eq!(place(&clicked), before, "the frame {button} is clicked on");
        let next = draw(&mut window, &mut view);
        assert_eq!(place(&next), before, "the frame after {button}");
        // The press, the release and the frame after.
        let drawn = window.ctx.cumulative_pass_nr() - passes;
        assert_eq!(drawn, 3, "the passes of three frames, {button} clicked");
    }
}

// An empty run of held columns is as wide as its `Cards held` heading:
// with only the COM playing styles group shown and no player holding a
// COM style, the one held column still holds the heading's text.
#[test]
fn the_empty_held_run_holds_its_heading() {
    let path = gd_named("squad_held_heading_width");
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            file.player_mut(id).unwrap().skills = pes_savefile::model::PlayerSkills::default();
        }
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_groups = vec!["com".to_owned()];
    view.squad_cards = CardsShown::Owned;
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let bounds = heading_bounds(&nodes, "Cards held");
    let shape = painted_heading(&shapes, heading_bounds(&nodes, "#"), "Cards held");
    let visual = shape.visual_bounding_rect();
    assert!(
        f64::from(visual.min.x) >= bounds.x0 - 1.0 && f64::from(visual.max.x) <= bounds.x1 + 1.0,
        "the Cards held text ({:?}..{:?}) lies inside its run's columns ({:?}..{:?})",
        visual.min.x,
        visual.max.x,
        bounds.x0,
        bounds.x1
    );
}

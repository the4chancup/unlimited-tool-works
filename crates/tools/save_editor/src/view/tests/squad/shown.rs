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
// SE-GUI-96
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

// A wide window: the Show row's right end is the title's right edge —
// its room runs left under the Team selector — and the table's top
// lies under the row.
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
    let short = node_labeled(&nodes, Role::Button, "Short");
    let bounds = short.bounds().expect("the Short segment's bounds");
    let right = title_right(&shapes, table.min.y);
    assert!(
        (bounds.x1 - right).abs() < 1.0,
        "the row's right end at the title's right edge: {} vs {right}",
        bounds.x1
    );
    // The table's top lies under the row.
    assert!(
        f64::from(table.min.y) > bounds.y1,
        "the table starts under the Show row"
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

    // Hovering the short chip names the full card.
    let chip = nodes
        .iter()
        .find(|node| node.value() == Some("Scissors"))
        .expect("the Scissors chip's node");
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
// tables, and the draft's pairs holding.
// SE-GUI-96
#[test]
fn the_cards_short_names_table() {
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

    let skill = |id: &str| {
        SKILLS
            .iter()
            .position(|skill| *skill == id)
            .map(|index| SKILL_SHORT[index])
    };
    let com = |id: &str| {
        COM_STYLES
            .iter()
            .position(|style| *style == id)
            .map(|index| COM_STYLE_SHORT[index])
    };
    for (got, want) in [
        (skill("scissors_feint"), Some("Scissors")),
        (skill("outside_curler"), Some("OutCurler")),
        (skill("man_marking"), Some("ManMark")),
        (skill("acrobatic_clear"), Some("AcroClear")),
        (skill("through_passing"), Some("ThruPass")),
        (com("trickster"), Some("Trickster")),
        (com("long_ranger"), Some("LongRanger")),
    ] {
        assert_eq!(got, want, "the short name of {want:?}");
    }
}

// Under Short the held chips are narrower than under Owned, so more of
// a player's cards fit on screen: the first held column is narrower.
// SE-GUI-96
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
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            let player = file.player_mut(id).unwrap();
            player.skills = pes_savefile::model::PlayerSkills::default();
            if id == 72203 {
                player.skills.skills[scissors] = true;
                player.skills.com_styles[ranger] = true;
            }
        }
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

    view.squad_cards = CardsShown::Owned;
    let nodes = draw(&mut window, &mut view);
    let owned = column_width(&nodes, "Scissors Feint", "Long Ranger");
    view.squad_cards = CardsShown::Short;
    let nodes = draw(&mut window, &mut view);
    let short = column_width(&nodes, "Scissors", "LongRanger");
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
}

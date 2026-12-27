use super::*;

// SE-GUI-13
#[test]
fn a_refused_pick_clears_the_held_result() {
    // A save of another version, and a file that is no save.
    for (test, other_version) in [
        ("comparator_refusal_clears", true),
        ("comparator_refusal_clears_unread", false),
    ] {
        let (mut view, mut window, _) = compared_73401(test);
        let dir = scratch_of(&view);
        let (picked, refusal) = if other_version {
            let refusal = "The picked save is a PES 2021 save: pick a PES 2017 one.";
            (picked_pes21(&dir), refusal.to_owned())
        } else {
            let path = dir.join("notes.txt");
            std::fs::write(&path, "not a save").unwrap();
            let refusal = format!("{}: cannot open the save", path.display());
            (path, refusal)
        };
        pick(&mut window, &mut view, picked);
        let lines = window_lines(&mut window, &mut view, "Comparator");
        // The second's goes on with the reason.
        let refused = |line: &String| match other_version {
            true => *line == refusal,
            false => line.starts_with(&refusal),
        };
        assert!(
            lines.iter().any(refused),
            "the refusal {refusal:?} in {lines:?}"
        );
        assert!(
            !lines.iter().any(|line| line.starts_with("Pick a save")),
            "the refusal says what to pick, so the prompt goes: {lines:?}"
        );
        assert!(
            !lines.iter().any(|line| line == "Team 734 /lit/"),
            "the landed result's rows are gone: {lines:?}"
        );
        let comparison = &view.comparator.comparison;
        assert!(
            comparison.result.is_none() && comparison.pending.is_none(),
            "the comparison reset"
        );
    }
}

// SE-GUI-13
#[test]
fn the_pick_prompt_stands_until_a_pick_is_refused() {
    let (mut view, mut window) = open_734_with("comparator_pick_prompt", &[73401], 183);
    view.panel = Some(Panel::Comparator);
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line == "Pick a save of the same version to compare against."),
        "the prompt with nothing picked: {lines:?}"
    );

    // A picked file that does not open: its error stands in the prompt's
    // place, as a save of another version's refusal does.
    let dir = scratch_of(&view);
    let not_a_save = dir.join("notasave.txt");
    std::fs::write(&not_a_save, b"not a save").unwrap();
    pick(&mut window, &mut view, not_a_save);
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("cannot open the save")),
        "premise: the open error drawn: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.starts_with("Pick a save")),
        "the open error stands in the prompt's place: {lines:?}"
    );
}

// SE-GUI-13
#[test]
fn a_repick_of_the_same_path_recompares() {
    let (mut view, mut window, _) = compared_73401("comparator_repick");
    let dir = scratch_of(&view);
    // The picked file rewritten on disk under the same path (the member
    // changed the reference in the game): a second edit lands.
    let picked = picked_save(&dir, "picked", |file| {
        file.player_mut(73404)
            .expect("73404 is a player")
            .basic
            .height = 180;
    });
    pick(&mut window, &mut view, picked);
    compared(&mut window, &mut view);
    let pairs = scroll_to(&mut window, &mut view, "Height 180 \u{2192} 185");
    comparator_button(&pairs, "Height 180 \u{2192} 185");
    comparator_button(&pairs, "Height 185 \u{2192} 183");
}

// SE-GUI-13
#[test]
fn another_save_keeps_the_pick_and_recompares() {
    let (mut view, mut window, _) = compared_73401("comparator_reopen");
    let dir = scratch_of(&view);
    // A second save of the same version, carrying another edit: the pick
    // stays and the result is the new save's (a member compares several
    // saves against one reference).
    let second = picked_save(&dir, "second", |file| {
        file.player_mut(73402)
            .expect("73402 is a player")
            .basic
            .height = 180;
    });
    view.open(&second);
    compared(&mut window, &mut view);
    assert_eq!(
        second_save_text(&mut window, &mut view),
        crate::view::file_menu::folder_and_file(&dir.join("picked")),
        "the dropdown still reads the picked save"
    );
    let pairs = scroll_to(&mut window, &mut view, "Height 185 \u{2192} 180");
    comparator_button(&pairs, "Height 185 \u{2192} 180");
    assert!(
        !comparator_nodes(&pairs)
            .iter()
            .any(|node| node.label() == Some("Height 185 \u{2192} 183")),
        "the first save's row is gone"
    );

    // A save of another version: the pick is refused naming both, the
    // pick dropped.
    let pes21 = picked_pes21(&dir);
    view.open(&pes21);
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert_eq!(
        second_save_text(&mut window, &mut view),
        "(pick a save)",
        "the pick dropped"
    );
    assert!(
        lines
            .iter()
            .any(|line| line == "The picked save is a PES 2017 save: pick a PES 2021 one."),
        "the refusal's literal: {lines:?}"
    );
    assert!(
        !lines
            .iter()
            .any(|line| line.starts_with("Player ") || line.starts_with("Team ")),
        "no rows: {lines:?}"
    );
}

/// Asserts nothing is picked: the dropdown asks for a save and the window
/// does too, with no row, no `<path> written` line and no `Comparing…` left
/// of the last pick.
fn assert_nothing_picked(window: &mut Headless, view: &mut SaveView) {
    assert!(view.comparator.picked.is_none(), "nothing is picked");
    assert_eq!(second_save_text(window, view), "(pick a save)");
    let lines = window_lines(window, view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line == "Pick a save of the same version to compare against."),
        "the window asks for a save: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.starts_with("Player ")
            || line.ends_with(" written")
            || line == "Comparing\u{2026}"),
        "nothing of the last comparison: {lines:?}"
    );
}

/// `path` spelled another way, up from its folder and down again.
fn respelled(path: &Path) -> PathBuf {
    let folder = path.parent().expect("a folder");
    folder
        .join("..")
        .join(folder.file_name().expect("a folder's name"))
        .join(path.file_name().expect("a file's name"))
}

// The picked save opened, under another spelling of its path, is picked no
// more. Edited and saved, it is picked again from the first save, and the
// rows have what was saved, not what it held when it was first picked.
// SE-GUI-13
#[test]
fn the_picked_save_opened_is_picked_no_more() {
    let (mut view, mut window, _) = compared_73401("comparator_pick_opened");
    let dir = scratch_of(&view);
    let (first, picked) = (dir.join("EDIT00000000"), dir.join("picked"));
    view.open(&respelled(&picked));
    assert_nothing_picked(&mut window, &mut view);

    edit_player(view.session.as_mut().unwrap(), 73401, 1, |player| {
        assert_ne!(player.basic.height, 171, "premise: a real change");
        player.basic.height = 171;
    });
    assert!(save(&mut view, &|| Vec::new()), "the picked save written");
    view.open(&first);
    assert_nothing_picked(&mut window, &mut view);
    pick(&mut window, &mut view, picked);
    compared(&mut window, &mut view);
    let pairs = scroll_to(&mut window, &mut view, "Height 171 \u{2192} 185");
    comparator_button(&pairs, "Height 171 \u{2192} 185");
}

// Save as onto another file keeps the pick; onto the picked save it picks
// nothing, and the comparison and the written line go.
// SE-GUI-13
#[test]
fn save_as_over_the_picked_save_picks_nothing() {
    let (mut view, mut window, _) = compared_73401("comparator_pick_saved_over");
    let dir = scratch_of(&view);
    let written = dir.join("diff.txt");
    view.export_dialog = Box::new(move |_| Some(written.clone()));
    let pairs = draw_pairs(&mut window, &mut view);
    let (_, export) = comparator_button(&pairs, "Export\u{2026}");
    click(&mut window, export, &mut view);

    for (target, kept) in [(dir.join("elsewhere"), true), (dir.join("picked"), false)] {
        let target = respelled(&target);
        view.save_as_dialog = Box::new(move |_| Some(target.clone()));
        choose(&mut window, &mut view, "File", "Save as\u{2026}");
        assert!(view.refusal.is_none(), "premise: the save is written");
        if kept {
            assert!(
                view.comparator.picked.is_some(),
                "another file: still picked"
            );
            assert!(view.comparator.exported.is_some(), "premise: exported");
        } else {
            assert_nothing_picked(&mut window, &mut view);
        }
    }
}

// SE-GUI-13
#[test]
fn the_team_filter_narrows_the_list_without_recomparing() {
    let (mut view, mut window) = open_734_with("comparator_filter", &[73401], 183);
    let dir = scratch_of(&view);
    // A second team's edit: 74301's height (189 in the fixture) to 183.
    let mut entry = player_entry(&view, 74301);
    assert_eq!(entry.basic.height, 189, "premise: 74301's height");
    entry.basic.height = 183;
    view.session
        .as_mut()
        .expect("the save opened")
        .edit_players(vec![entry]);
    let picked = picked_save(&dir, "picked", |_| {});
    view.panel = Some(Panel::Comparator);
    pick(&mut window, &mut view, picked);
    compared(&mut window, &mut view);
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines.iter().any(|line| line == "Team 734 /lit/"),
        "premise: 734's heading under All: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "Team 743 /pol/"),
        "premise: 743's heading under All: {lines:?}"
    );
    let key = view
        .comparator
        .comparison
        .result
        .as_ref()
        .expect("the comparison landed")
        .0
        .clone();

    pick_comparator_team(&mut window, &mut view, "/lit/");
    assert_eq!(
        view.comparator.filter_team,
        TeamChoice::Team(734),
        "734 picked"
    );
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines.iter().any(|line| line == "Team 734 /lit/"),
        "734's heading kept: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "Height 185 \u{2192} 183"),
        "73401's row kept: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line == "Team 743 /pol/"),
        "743's heading narrowed out: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line == "Height 189 \u{2192} 183"),
        "74301's row narrowed out: {lines:?}"
    );
    assert!(
        view.comparator.comparison.pending.is_none(),
        "the filter started no comparison"
    );
    assert_eq!(
        view.comparator.comparison.result.as_ref().unwrap().0,
        key,
        "the held result's key is the one before the filter"
    );

    pick_comparator_team(&mut window, &mut view, "All teams");
    assert_eq!(
        view.comparator.filter_team,
        TeamChoice::All,
        "All teams again"
    );
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines.iter().any(|line| line == "Team 734 /lit/")
            && lines.iter().any(|line| line == "Team 743 /pol/"),
        "both headings under All again: {lines:?}"
    );
    assert!(
        view.comparator.comparison.pending.is_none(),
        "still no comparison run"
    );
}

// SE-GUI-13
#[test]
fn the_team_filter_keeps_an_only_in_section_by_its_roster() {
    let (mut view, mut window) = open_734_with("comparator_only_in_filter", &[], 183);
    let dir = scratch_of(&view);
    // `the_players_only_in_one_save_list_under_their_headings`' pair:
    // 73410 renumbered out of the picked save — 9_999_999 (on no picked
    // roster) is picked-only, 73410 (on 734's open roster) open-only. And
    // 74302 renumbered with his place on 743's picked roster: 9_999_998
    // is picked-only on the picked save's 743, 74302 open-only on the open
    // save's.
    let picked = picked_save(&dir, "picked", |file| {
        file.player_mut(73410).expect("73410 is a player").id = 9_999_999;
        file.player_mut(74302).expect("74302 is a player").id = 9_999_998;
        file.team_mut(743)
            .expect("team 743")
            .roster
            .iter_mut()
            .find(|entry| entry.player_id == 74302)
            .expect("74302 on 743's roster")
            .player_id = 9_999_998;
    });
    view.panel = Some(Panel::Comparator);
    pick(&mut window, &mut view, picked);
    compared(&mut window, &mut view);
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines.iter().any(|line| line == "Only in the picked save")
            && lines.iter().any(|line| line == "Only in the open save"),
        "premise: both sections under All: {lines:?}"
    );

    pick_comparator_team(&mut window, &mut view, "/lit/");
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        lines.iter().any(|line| line == "Only in the open save"),
        "73410's section keeps its heading: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line == "Player 73410 - 46 - DFW"),
        "73410's head kept: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line == "Only in the picked save"),
        "the picked-only section's heading is gone: {lines:?}"
    );

    // On 743, each section keeps its 743 player: the picked-only one by
    // the picked save's roster, the open-only one by the open save's.
    pick_comparator_team(&mut window, &mut view, "/pol/");
    let lines = window_lines(&mut window, &mut view, "Comparator");
    // The combo's popup can still be open, its team names among the lines:
    // the sections' headings and heads alone are compared.
    assert_eq!(
        lines
            .iter()
            .map(String::as_str)
            .filter(|line| line.starts_with("Only in ") || line.starts_with("Player "))
            .collect::<Vec<_>>(),
        [
            "Only in the picked save",
            "Player 9999998 - 50 - STOP WATCHING PORN",
            "Only in the open save",
            "Player 74302 - 50 - STOP WATCHING PORN",
        ],
        "743's only-in players under their headings: {lines:?}"
    );

    // A team no line holds.
    pick_comparator_team(&mut window, &mut view, "/pw/");
    let lines = window_lines(&mut window, &mut view, "Comparator");
    assert!(
        !lines.iter().any(|line| line == "Only in the open save")
            && !lines.iter().any(|line| line == "Only in the picked save"),
        "no section holds a 744 player: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line == "No differences in this team."),
        "the empty-team read: {lines:?}"
    );
}

// The comparator's team filter reads `All teams` too and lists every cup
// team, whatever the player list's category: its combo carries the
// player's salt, not its radios.
// SE-GUI-83
#[test]
fn the_comparators_team_filter_lists_every_cup_team() {
    let (mut view, mut window, _) = compared_73401("comparator_filter_all_teams");
    view.team_category = TeamCategory::Vgl;
    let file = view.session.as_ref().expect("an open save").file();
    let all_names: Vec<String> = file
        .teams()
        .iter()
        .map(|team| display_name(&team.name))
        .collect();
    assert_eq!(all_names.len(), 220, "premise: the cup teams");

    // The comparator's Team combo, opened: `All teams`, then
    // every cup team, and no radio button.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes = comparator_nodes(&pairs);
    let combo = team_combo(&nodes).clone();
    assert_eq!(combo.value(), Some("All teams"), "the filter's text");
    click(&mut window, &combo, &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let mut items: Vec<&accesskit::Node> = comparator_nodes(&pairs)
        .into_iter()
        .filter(|node| {
            node.role() == Role::Button
                && node.label().is_some_and(|label| {
                    label == "All teams" || all_names.iter().any(|name| name == label)
                })
        })
        .collect();
    items.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().map(|r| r.y0).unwrap_or(0.0);
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    let items: Vec<String> = items
        .iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .collect();
    let expected: Vec<String> = std::iter::once("All teams".to_owned())
        .chain(all_names)
        .collect();
    assert_eq!(items, expected, "every cup team under a category");
    assert!(
        !comparator_nodes(&pairs)
            .iter()
            .any(|node| node.role() == Role::RadioButton),
        "no radio button in the filter"
    );
}

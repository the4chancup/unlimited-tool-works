use super::*;

use super::super::abilities::{badge_landed, cards_used_badges};
use super::super::savefile::multi_checked;
use super::super::tactics::{medal_colour, medal_outlines, medals_landed};
use crate::test_support::{journal_bundle, steps_with, zip_entry};

/// The official file with its description `description`.
fn renamed(description: &str) -> String {
    let text = aatf::official_file().replacen(
        "name: \"4cc Autumn 26\"",
        &format!("name: \"{description}\""),
        1,
    );
    assert!(text.contains(description), "premise: the name was replaced");
    text
}

/// `text` written as `folder`'s `picked/<name>`, outside `rules/`: the file
/// a member picks to import. Its path.
fn picked(folder: &Path, name: &str, text: &str) -> PathBuf {
    let folder = folder.join("picked");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// `text` placed in `dir`'s `rules/` as `name`: a ruleset imported before
/// the tool's first frame.
fn place_import(dir: &Path, name: &str, text: &str) {
    std::fs::create_dir_all(dir.join("rules")).unwrap();
    std::fs::write(dir.join("rules").join(name), text).unwrap();
}

/// `tool`'s Import rules file… picker answering `pick`; the count of its
/// calls.
fn stub_picker(tool: &mut crate::Tool, pick: Option<PathBuf>) -> std::rc::Rc<std::cell::Cell<u32>> {
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = std::rc::Rc::clone(&calls);
    tool.view.rules_file_dialog = Box::new(move || {
        counted.set(counted.get() + 1);
        pick.clone()
    });
    calls
}

/// The dropdown open: a click on the closed combo unless its list is
/// already up. The open frame's node pairs.
fn open_dropdown(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let pairs = tool_frame(window, tool, ctx, Vec::new());
    if pairs.iter().any(|(_, node)| node.role() == Role::ListBox) {
        return pairs;
    }
    let at = centre(dropdown(&nodes_of(&pairs)));
    tool_frame(window, tool, ctx, pointer_at(at, true));
    tool_frame(window, tool, ctx, pointer_at(at, false));
    tool_frame(window, tool, ctx, Vec::new())
}

/// The open dropdown's Button labeled `label` (a row, an ×, the command)
/// clicked through its AccessKit action.
fn click_in_dropdown(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
    label: &str,
) {
    let pairs = open_dropdown(window, tool, ctx);
    let (id, _) = only_pair(
        &pairs,
        |node| node.role() == Role::Button && node.label() == Some(label),
        &format!("{label:?} in the open dropdown"),
    )
    .unwrap_or_else(|| panic!("no {label:?} in the open dropdown"));
    let click = egui::Event::AccessKitActionRequest(accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: id,
        data: None,
    });
    tool_frame(window, tool, ctx, vec![click]);
}

/// The modal holding `heading`: its Label values and Button labels, top
/// to bottom and left to right.
fn dialog_lines(pairs: &[(accesskit::NodeId, accesskit::Node)], heading: &str) -> Vec<String> {
    let mut lines: Vec<(f64, f64, String)> = super::prompt::dialog_nodes(pairs, heading)
        .into_iter()
        .filter_map(|node| {
            let text = match node.role() {
                Role::Label => node.value(),
                Role::Button => node.label(),
                _ => None,
            }?;
            let bounds = node.bounds()?;
            Some((bounds.y0, bounds.x0, text.to_owned()))
        })
        .collect();
    lines.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .expect("drawn bounds")
            .then(a.1.partial_cmp(&b.1).expect("drawn bounds"))
    });
    lines.into_iter().map(|(_, _, text)| text).collect()
}

/// A pointer click on the Button `label` of the modal holding `heading`.
fn click_in_dialog(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
    heading: &str,
    label: &str,
) {
    let pairs = tool_frame(window, tool, ctx, Vec::new());
    let button = only(
        super::prompt::dialog_nodes(&pairs, heading)
            .into_iter()
            .filter(|node| node.role() == Role::Button && node.label() == Some(label))
            .collect(),
        &format!("{label:?} in {heading:?}"),
    );
    let at = centre(button);
    tool_frame(window, tool, ctx, pointer_at(at, true));
    tool_frame(window, tool, ctx, pointer_at(at, false));
}

/// Whether a modal is up.
fn dialog_up(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> bool {
    pairs.iter().any(|(_, node)| node.role() == Role::Dialog)
}

/// The open dropdown's rows expected: the built-ins, `imported` (each its
/// row then its ×) and the command.
fn rows_with(imported: &[&str]) -> Vec<String> {
    let mut rows: Vec<String> = BUILTINS.iter().map(|name| (*name).to_owned()).collect();
    for name in imported {
        rows.push((*name).to_owned());
        rows.push(format!("Remove {name}"));
    }
    rows.push(IMPORT_ROW.to_owned());
    rows
}

/// Import rules file… is a command, not a value: picking it opens the
/// file picker, and a cancelled pick leaves the ruleset, the setting and
/// the data folder as they were, with no dialog.
// SE-GUI-15
#[test]
fn import_rules_file_opens_the_picker_and_never_becomes_the_selection() {
    let (mut tool, ctx, requests, dir) = tool_with("ruleset_import_command", "autumn26");
    let calls = stub_picker(&mut tool, None);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    assert_eq!(calls.get(), 1, "the picker opened once");
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(dropdown(&nodes_of(&pairs)).value(), Some("4cc Autumn 26"));
    assert_eq!(
        ctx.tool_settings("save-editor")["aatf_ruleset"].as_str(),
        Some("autumn26")
    );
    assert!(!dialog_up(&pairs), "no dialog");
    assert!(notices(&requests).is_empty(), "no notice");
    assert!(!dir.join("rules").exists(), "nothing copied");
}

/// Where the rules file's errors dialog draws the text or the button `text`.
fn errors_dialog_bounds(
    pairs: &[(accesskit::NodeId, accesskit::Node)],
    text: &str,
) -> accesskit::Rect {
    super::super::prompt::dialog_nodes(pairs, "The rules file has errors")
        .into_iter()
        .find(|node| node.value() == Some(text) || node.label() == Some(text))
        .and_then(accesskit::Node::bounds)
        .unwrap_or_else(|| panic!("{text:?} in the dialog"))
}

/// A file the loader refuses: a dialog lists its findings, one a line in
/// the monospace font, each with its key path; nothing is copied, and
/// after OK the list is as it was.
// SE-GUI-15
#[test]
fn a_file_with_errors_is_refused_listing_its_findings() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_errors", "autumn26");
    let text = renamed("4cc Autumn 25")
        .replacen(
            "label: \"Gold\", count: 1,",
            "label: \"Gold\", count: 21,",
            1,
        )
        .replacen("suggestions: [\"cards\"", "suggestions: [\"bogus\"", 1);
    let path = picked(&dir, "autumn25.4ccrules", &text);
    stub_picker(&mut tool, Some(path.clone()));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let findings = [
        "tiers: counts total 25 over the squad of 23",
        "suggestions[0]: unknown suggestion \"bogus\"",
    ];
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        dialog_lines(&pairs, "The rules file has errors"),
        [
            "The rules file has errors",
            "autumn25.4ccrules was not imported. Fix these errors, then import it again:",
            findings[0],
            findings[1],
            "OK"
        ]
    );
    for finding in findings {
        let family = &text_shape(&shapes, finding).galley.job.sections[0]
            .format
            .font_id
            .family;
        assert_eq!(*family, egui::FontFamily::Monospace, "{finding}");
    }
    let sentence = "autumn25.4ccrules was not imported. Fix these errors, then import it again:";
    let [sentence, first, second] =
        [sentence, findings[0], findings[1]].map(|text| errors_dialog_bounds(&pairs, text));
    let (under_sentence, between) = (first.y0 - sentence.y1, second.y0 - first.y1);
    assert!(
        (under_sentence - 8.0).abs() < 0.5 && (between - 8.0).abs() < 0.5,
        "each finding 8 points under the line before it: {under_sentence}, {between}"
    );
    assert!(!dir.join("rules").exists(), "nothing copied");

    click_in_dialog(
        &mut window,
        &mut tool,
        &ctx,
        "The rules file has errors",
        "OK",
    );
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "OK closed it"
    );
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(popup_labels(&pairs), rows_with(&[]), "the list as it was");

    // The refused file is a `could not read` step with its bytes kept —
    // not a `picked` one, the loader never took it.
    let lines = ctx.recorder().step_lines();
    let failed = steps_with(&lines, "could not read ");
    assert_eq!(failed.len(), 1, "one could not read step: {lines:?}");
    assert!(
        failed[0].starts_with(&format!("could not read {}: ", path.display())),
        "the step names the file: {}",
        failed[0]
    );
    assert!(
        steps_with(&lines, "picked ").is_empty(),
        "no picked step: {lines:?}"
    );
    let bundle = journal_bundle(ctx.recorder(), &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/0-autumn25.4ccrules"),
        text.as_bytes(),
        "the refused file's bytes are kept"
    );
}

/// 4cc Autumn 25's rules with one unknown suggestion for each number of
/// `bogus`, each of them an error.
fn with_bogus_suggestions(bogus: std::ops::Range<usize>) -> String {
    let words: Vec<String> = bogus.map(|n| format!("\"bogus{n}\"")).collect();
    renamed("4cc Autumn 25").replacen(
        "suggestions: [\"cards\"",
        &format!("suggestions: [{}, \"cards\"", words.join(", ")),
        1,
    )
}

/// The error that `bogus<n>` gives as the list's entry `index`.
fn bogus_error(index: usize, n: usize) -> String {
    format!("suggestions[{index}]: unknown suggestion \"bogus{n}\"")
}

/// The wheel turned down over the errors at `at`, past their end, then the
/// nodes of a frame.
fn wheel_to_the_end(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
    at: egui::Pos2,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    for _ in 0..40 {
        tool_frame(
            window,
            tool,
            ctx,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -300.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    tool_frame(window, tool, ctx, Vec::new())
}

/// The errors read down to the last, the first one mended and the file
/// imported again: the errors left open at the first of them.
// SE-GUI-124
#[test]
fn the_errors_left_after_a_fix_open_at_the_first() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_again", "autumn26");
    let path = picked(&dir, "autumn25.4ccrules", &with_bogus_suggestions(0..40));
    stub_picker(&mut tool, Some(path));
    let mut window = Headless::sized(DEFAULT_PANE.x, 576.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let first = errors_dialog_bounds(&pairs, &bogus_error(0, 0));
    let at = egui::pos2(first.x0 as f32 + 4.0, first.y0 as f32 + 4.0);
    let pairs = wheel_to_the_end(&mut window, &mut tool, &ctx, at);
    assert!(
        errors_dialog_bounds(&pairs, &bogus_error(0, 0)).y1 < first.y0,
        "premise: the first error is scrolled out"
    );
    click_in_dialog(
        &mut window,
        &mut tool,
        &ctx,
        "The rules file has errors",
        "OK",
    );

    picked(&dir, "autumn25.4ccrules", &with_bogus_suggestions(1..40));
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let opened = errors_dialog_bounds(&pairs, &bogus_error(0, 1));
    assert!(
        (opened.y0 - first.y0).abs() < 0.5,
        "at the list's top: {opened:?}, {first:?}"
    );
}

/// A file with forty errors, in the pane of the shortest window the app
/// allows (600 points, the status bar's 24 taken off): the list scrolls
/// between the sentence and OK, which stays on the screen, its bar beside
/// the errors and not over them, and the wheel brings the last error into
/// view.
// SE-GUI-124
#[test]
fn forty_errors_scroll_and_ok_stays_on_the_screen() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_forty", "autumn26");
    let path = picked(&dir, "autumn25.4ccrules", &with_bogus_suggestions(0..40));
    stub_picker(&mut tool, Some(path));
    let mut window = Headless::sized(DEFAULT_PANE.x, 576.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let title = "The rules file has errors";
    let finding = |n: usize| bogus_error(n, n);
    let on_screen = |bounds: accesskit::Rect| {
        bounds.x0 >= 0.0 && bounds.y0 >= 0.0 && bounds.x1 <= 1224.0 && bounds.y1 <= 576.0
    };
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let ok = errors_dialog_bounds(&pairs, "OK");
    assert!(on_screen(ok), "OK on the screen: {ok:?}");
    let first = errors_dialog_bounds(&pairs, &finding(0));
    assert!(
        on_screen(first),
        "premise: the first error in view: {first:?}"
    );
    assert!(
        errors_dialog_bounds(&pairs, &finding(39)).y1 > ok.y0,
        "premise: the last error is past the list's end"
    );
    let bar = super::super::prompt::dialog_nodes(&pairs, title)
        .into_iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .find_map(accesskit::Node::bounds)
        .expect("premise: the list has a scroll bar");
    let end = (0..40)
        .map(|n| errors_dialog_bounds(&pairs, &finding(n)).x1)
        .fold(0.0, f64::max);
    assert!(
        end < bar.x0,
        "the longest error ends at {end}, before the bar: {bar:?}"
    );

    let at = egui::pos2(first.x0 as f32 + 4.0, first.y0 as f32 + 4.0);
    let pairs = wheel_to_the_end(&mut window, &mut tool, &ctx, at);
    let last = errors_dialog_bounds(&pairs, &finding(39));
    assert!(
        last.y0 >= first.y0 && last.y1 <= ok.y0,
        "the last error in the list's box: {last:?}, between {first:?} and {ok:?}"
    );
    assert_eq!(errors_dialog_bounds(&pairs, "OK"), ok, "OK has not moved");
    click_in_dialog(&mut window, &mut tool, &ctx, title, "OK");
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "OK closed it"
    );
}

/// A clean file named like no built-in is copied into the data folder's
/// `rules/`, listed under the built-ins with an × at its row's right end,
/// and picked, with a success notice. Imported again, a file replaces the
/// earlier import with no question, and one row is left, the new file's:
/// the corrected rules under the same file name (the notice names the
/// import replaced, and the new copy is the ruleset in use), a second
/// correction keeping the file name and the description (the notice says
/// it replaces the earlier import), and a file of another name whose
/// description the import has (the notice names it, and the old copy is
/// deleted).
// SE-GUI-15
// SE-GUI-79
#[test]
fn a_clean_file_is_copied_listed_and_picked_and_a_reimport_replaces_it() {
    let (mut tool, ctx, requests, dir) = tool_with("ruleset_import_clean", "autumn26");
    let first = renamed("4cc Autumn 25");
    stub_picker(&mut tool, Some(picked(&dir, "autumn25.4ccrules", &first)));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let copy = dir.join("rules").join("autumn25.4ccrules");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), first, "copied");
    assert_eq!(
        ctx.tool_settings("save-editor")["aatf_ruleset"].as_str(),
        Some("autumn25.4ccrules"),
        "picked"
    );
    let success: Vec<(String, studio_core::NoticeKind)> = requests
        .try_iter()
        .filter_map(|request| match request {
            studio_core::ShellRequest::Notify(notice) => Some((notice.text, notice.kind)),
            _ => None,
        })
        .collect();
    assert_eq!(
        success,
        [(
            "4cc Autumn 25 imported.".to_owned(),
            studio_core::NoticeKind::Success
        )]
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(dropdown(&nodes).value(), Some("4cc Autumn 25"));
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(popup_labels(&pairs), rows_with(&["4cc Autumn 25"]));
    let bounds = |label: &str| {
        pairs
            .iter()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("{label:?}'s bounds"))
    };
    let (row, remove) = (bounds("4cc Autumn 25"), bounds("Remove 4cc Autumn 25"));
    assert!(
        remove.y0 >= row.y0
            && remove.y1 <= row.y1
            && remove.x1 <= row.x1 + 0.5
            && remove.x1 >= row.x1 - 4.0,
        "the × at its row's right end ({remove:?} in {row:?})"
    );

    // The corrected rules, under the same file name: imported again with
    // no question, the copy replaced and the notice naming it.
    let corrected = renamed("4cc Autumn 25 corrected");
    stub_picker(
        &mut tool,
        Some(picked(&dir.join("v2"), "autumn25.4ccrules", &corrected)),
    );
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "no question"
    );
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), corrected);
    assert_eq!(
        notices(&requests),
        ["4cc Autumn 25 corrected imported, replacing 4cc Autumn 25 \
          (autumn25.4ccrules)."]
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(
        dropdown(&nodes).value(),
        Some("4cc Autumn 25 corrected"),
        "the new copy is the ruleset in use"
    );
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(
        popup_labels(&pairs),
        rows_with(&["4cc Autumn 25 corrected"])
    );

    // A second correction keeping the file name and description: the
    // copy rewritten, the notice saying it replaces the earlier import,
    // and still one row.
    let again = format!("{corrected}\n// The cup's second correction.\n");
    stub_picker(
        &mut tool,
        Some(picked(&dir.join("v3"), "autumn25.4ccrules", &again)),
    );
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "no question"
    );
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), again);
    assert_eq!(
        notices(&requests),
        ["4cc Autumn 25 corrected imported, replacing the earlier import."]
    );
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(
        popup_labels(&pairs),
        rows_with(&["4cc Autumn 25 corrected"]),
        "one row"
    );

    // A file of another name whose description the import has, holding
    // other bytes than its copy: the notice names that import, its copy
    // deleted, the new copy the picked file's bytes, one row the new
    // file's.
    stub_picker(
        &mut tool,
        Some(picked(&dir.join("v4"), "fixed.4ccrules", &corrected)),
    );
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "no question"
    );
    assert_eq!(
        notices(&requests),
        [
            "4cc Autumn 25 corrected imported, replacing 4cc Autumn 25 corrected \
          (autumn25.4ccrules)."
        ]
    );
    assert!(
        !dir.join("rules").join("autumn25.4ccrules").exists(),
        "the other name's copy is gone"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("rules").join("fixed.4ccrules")).unwrap(),
        corrected
    );
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(
        popup_labels(&pairs),
        rows_with(&["4cc Autumn 25 corrected"])
    );
}

// A corrected rules file imported over the first under the same name: the
// player's Cards used badge, which names his tier, is read again under the
// new rules. The save and the player are the same, so nothing else asks.
#[test]
fn a_corrected_ruleset_of_the_same_name_reads_the_cards_used_again() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_corrected_badge", "autumn26");
    let mut window = Headless::new();
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let rules = renamed("The cup's rules");
    for tier in ["Regular", "Ordinary"] {
        let text = rules.replacen("label: \"Regular\"", &format!("label: \"{tier}\""), 1);
        assert!(text.contains(tier), "premise: the tier's name is {tier}");
        stub_picker(
            &mut tool,
            Some(picked(&dir.join(tier), "cup.4ccrules", &text)),
        );
        click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
        tool_frame(&mut window, &mut tool, &ctx, Vec::new());
        let nodes = badge_landed(&mut window, &mut tool.view);
        let badges = cards_used_badges(&nodes);
        assert!(
            badges.len() == 1 && badges[0].starts_with(&format!("{tier}: ")),
            "under the rules that call the tier {tier}: {badges:?}"
        );
    }
}

// A corrected rules file imported over the first under the same name: Live
// AATF's list, the medals round the pitch's badges and Multi-team AATF's list
// are read again under it. It swaps the two best tiers, so 701's one player
// at 99 is a gold under the first file and a silver under the second, and
// both lists find the other of the two tiers empty.
#[test]
fn a_corrected_ruleset_of_the_same_name_checks_the_teams_again() {
    use team_widgets::tactics::Medal::{Gold, Silver};
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_corrected_checks", "autumn26");
    let mut window = Headless::sized(1600.0, 1400.0);
    // The starter whose medal is read: the best of his stats is a gold's.
    let team = team_entry(&tool.view, 701);
    let index = 10;
    let slot = usize::from(team.tactics.starting_eleven[index]);
    let mut starter = player_entry(&tool.view, team.roster[slot].player_id);
    starter.stats.speed = 99;
    tool.view
        .session
        .as_mut()
        .expect("the save opened")
        .edit_player(1, starter);
    tool.view.selected = Some(Selection::Team(701));
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let toggle = centre(live_toggle(&nodes_of(&pairs)));
    tool_frame(&mut window, &mut tool, &ctx, pointer_at(toggle, true));
    tool_frame(&mut window, &mut tool, &ctx, pointer_at(toggle, false));
    assert!(tool.view.live_aatf, "premise: Live AATF is on");

    let (gold, silver) = (
        "id: \"gold\", label: \"Gold\"",
        "id: \"silver\", label: \"Silver\"",
    );
    let first = renamed("The cup's rules");
    let second = first
        .replacen(gold, "SWAPPED", 1)
        .replacen(silver, gold, 1)
        .replacen("SWAPPED", silver, 1);
    assert_ne!(first, second, "premise: the second file swaps the tiers");
    for (name, rules, medal, empty) in [
        ("first", first, Gold, "Silver"),
        ("second", second, Silver, "Gold"),
    ] {
        stub_picker(
            &mut tool,
            Some(picked(&dir.join(name), "cup.4ccrules", &rules)),
        );
        click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
        tool_frame(&mut window, &mut tool, &ctx, Vec::new());
        let line = format!("Tier count: 0 {empty} players, where the rules want 2");
        let lists_it = |node: &accesskit::Node| node.value() == Some(line.as_str());
        let view = &mut tool.view;

        let nodes = live_checked(&mut window, view, &[701]);
        assert!(
            nodes.iter().any(lists_it),
            "Live AATF under the {name} file"
        );

        medals_landed(&mut window, view);
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let players = team.tactics.presets[0].formations[0].players;
        let badge = egui::Rect::from_center_size(
            clamped_centre(canvas_of(&nodes), players[index]),
            egui::vec2(50.0, 14.0),
        );
        let outlines: Vec<egui::Color32> = medal_outlines(&shapes, badge)
            .iter()
            .map(|outline| outline.stroke.color)
            .collect();
        assert_eq!(
            outlines,
            [medal_colour(medal)],
            "the medal under the {name} file"
        );

        choose(&mut window, view, "Savefile", "Multi-team AATF\u{2026}");
        let pairs = multi_checked(&mut window, view, &[701]);
        let title = "Multi-team AATF (The cup's rules)";
        assert!(
            super::prompt::dialog_nodes(&pairs, title)
                .into_iter()
                .any(lists_it),
            "Multi-team AATF under the {name} file"
        );
        window.frame(
            vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
            |ui| show(ui, view, &|| Vec::new()),
        );
    }
}

/// An imported row whose description is longer than every built-in's
/// ends its text clear of its ×, and the ×'s glyph is drawn inside the
/// ×'s own bounds.
// SE-GUI-15
#[test]
fn an_imported_rows_text_stays_clear_of_its_x() {
    let long = "Divegrass Before Christmas 7 and a half";
    assert!(
        BUILTINS.iter().all(|name| name.len() < long.len()),
        "premise: longer than every built-in"
    );
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_clear_of_x", "autumn26");
    place_import(&dir, "dbc7half.4ccrules", &renamed(long));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    open_dropdown(&mut window, &mut tool, &ctx);
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| tool.view(ui, &ctx));
    let remove = pairs
        .iter()
        .find(|(_, node)| {
            node.role() == Role::Button && node.label() == Some(&format!("Remove {long}"))
        })
        .and_then(|(_, node)| node.bounds())
        .expect("the ×'s bounds");
    let text = text_shape(&shapes, long).visual_bounding_rect();
    assert!(
        f64::from(text.max.x) <= remove.x0 - 2.0,
        "the row's text ends at {} and the × starts at {}",
        text.max.x,
        remove.x0
    );
    let glyph = text_shape(&shapes, studio_core::icons::X).visual_bounding_rect();
    assert!(
        f64::from(glyph.min.x) >= remove.x0
            && f64::from(glyph.max.x) <= remove.x1
            && f64::from(glyph.min.y) >= remove.y0
            && f64::from(glyph.max.y) <= remove.y1,
        "the × glyph {glyph:?} inside its bounds {remove:?}"
    );
}

/// An imported row's × reports its `Remove <name>` label and enabled,
/// like any working button — a disabled report would read it as greyed
/// out while it still works (its `WidgetInfo` is hand-set: the glyph
/// names nothing).
// SE-GUI-15
#[test]
fn an_imported_rows_x_reports_its_name_enabled() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_picker_x_enabled", "autumn26");
    place_import(&dir, "autumn25.4ccrules", &renamed("4cc Autumn 25"));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    let nodes = nodes_of(&pairs);
    assert_widget_named(
        node_labeled(&nodes, Role::Button, "Remove 4cc Autumn 25"),
        Role::Button,
        "Remove 4cc Autumn 25",
    );
}

/// A file matching one import by its file name and another by its
/// description replaces both with no question, the notice naming each;
/// the import matching neither keeps its row.
// SE-GUI-15
#[test]
fn a_reimport_matching_two_imports_names_both() {
    let (mut tool, ctx, requests, dir) = tool_with("ruleset_import_two", "autumn26");
    place_import(&dir, "autumn25.4ccrules", &renamed("4cc Autumn 25"));
    place_import(&dir, "vgl25.4ccrules", &renamed("/vg/ League 25"));
    place_import(&dir, "spring25.4ccrules", &renamed("4cc Spring 25"));
    let correction = format!("{}\n// The cup's correction.\n", renamed("/vg/ League 25"));
    stub_picker(
        &mut tool,
        Some(picked(&dir, "autumn25.4ccrules", &correction)),
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        !pairs.iter().any(|(_, node)| node.role() == Role::ListBox),
        "the import leaves the combo's popup closed"
    );
    assert!(!dialog_up(&pairs), "no question");
    assert_eq!(
        notices(&requests),
        [
            "/vg/ League 25 imported, replacing /vg/ League 25 (vgl25.4ccrules) and 4cc Autumn 25 \
          (autumn25.4ccrules)."
        ]
    );
    assert!(!dir.join("rules").join("vgl25.4ccrules").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("rules").join("autumn25.4ccrules")).unwrap(),
        correction,
        "the copy holds the picked file's bytes"
    );
    assert!(
        dir.join("rules").join("spring25.4ccrules").exists(),
        "the import no collision touched survives"
    );
    assert_eq!(
        ctx.tool_settings("save-editor")["aatf_ruleset"].as_str(),
        Some("autumn25.4ccrules"),
        "the new copy is picked"
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(dropdown(&nodes).value(), Some("/vg/ League 25"));

    // The replaced copy of the other name is a `removed` step; the one of
    // the same name was overwritten, not deleted.
    let lines = ctx.recorder().step_lines();
    assert_eq!(
        steps_with(&lines, "removed "),
        [&format!(
            "removed {}",
            dir.join("rules").join("vgl25.4ccrules").display()
        )],
        "the other name's copy: {lines:?}"
    );
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(
        popup_labels(&pairs),
        rows_with(&["/vg/ League 25", "4cc Spring 25"])
    );
}

/// A file whose description a built-in ruleset has is refused naming the
/// built-in, and nothing is copied.
// SE-GUI-15
#[test]
fn a_file_named_like_a_builtin_is_refused_naming_it() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_builtin", "autumn26");
    let text = renamed("/vg/ League 27");
    let path = picked(&dir, "vgl27.4ccrules", &text);
    stub_picker(&mut tool, Some(path.clone()));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let title = "The rules file was not imported";
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(
        dialog_lines(&pairs, title),
        [
            title,
            "vgl27.4ccrules is named /vg/ League 27, as a built-in ruleset is. Rename it in its \
             RULESET block, then import it again.",
            "OK"
        ]
    );
    assert!(!dir.join("rules").exists(), "nothing copied");
    assert_eq!(
        ctx.tool_settings("save-editor")["aatf_ruleset"].as_str(),
        Some("autumn26")
    );

    // The file is a `picked` step with its bytes kept, then `refused`
    // with the dialog's message.
    let lines = ctx.recorder().step_lines();
    assert_eq!(
        steps_with(&lines, "picked "),
        [&format!("picked {}", path.display())],
        "the file is a pick too: {lines:?}"
    );
    let refused = steps_with(&lines, "refused ");
    assert_eq!(refused.len(), 1, "one refused step: {lines:?}");
    assert!(
        refused[0].starts_with(&format!("refused {}: ", path.display())),
        "the step names the file: {}",
        refused[0]
    );
    let bundle = journal_bundle(ctx.recorder(), &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/0-vgl27.4ccrules"),
        text.as_bytes(),
        "the picked file's bytes are kept"
    );
}

/// With no data folder there is nowhere to keep a copy: a clean file is
/// refused saying so.
// SE-GUI-15
#[test]
fn with_no_data_folder_an_import_is_refused() {
    let dir = crate::test_support::scratch("ruleset_import_no_data_folder");
    let path = picked(&dir, "autumn25.4ccrules", &renamed("4cc Autumn 25"));
    let mut view = SaveView::new();
    view.discover = Box::new(|_| Vec::new());
    view.rules_file_dialog = Box::new({
        let path = path.clone();
        move || Some(path.clone())
    });
    let mut window = Headless::new();
    let nodes = draw(&mut window, &mut view);
    click(&mut window, dropdown(&nodes), &mut view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (row, _) = pairs
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some(IMPORT_ROW))
        .expect("the command row");
    action_click(&mut window, &mut view, *row);
    let title = "The rules file was not imported";
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        dialog_lines(&pairs, title),
        [
            title,
            "autumn25.4ccrules was not imported because there is no data folder to keep its \
             copy in.",
            "OK"
        ]
    );
    assert_eq!(view.aatf_ruleset, "autumn26");

    // The pick's `picked` step stands (the file loaded), the refusal is
    // a `refused` step, and no copy lands, so no `imported` step.
    let lines = view.recorder.step_lines();
    assert_eq!(
        steps_with(&lines, "picked "),
        [&format!("picked {}", path.display())],
        "the file is a pick: {lines:?}"
    );
    let refused = steps_with(&lines, "refused ");
    assert_eq!(refused.len(), 1, "one refused step: {lines:?}");
    assert!(
        refused[0].starts_with(&format!("refused {}: ", path.display())),
        "the step names the picked file: {}",
        refused[0]
    );
    assert!(
        steps_with(&lines, "imported ").is_empty(),
        "no copy written: {lines:?}"
    );
}

/// The imported row's × asks first, naming the ruleset and saying its
/// copy is deleted and the file it came from stays; Cancel keeps it;
/// Remove deletes the copy, the row is gone and, the ruleset having been
/// in use, the first built-in one is, with no notice.
// SE-GUI-15
#[test]
fn the_x_asks_then_deletes_the_copy_and_falls_back_to_the_first_builtin() {
    let (mut tool, ctx, requests, dir) = tool_with("ruleset_import_remove", "autumn25.4ccrules");
    place_import(&dir, "autumn25.4ccrules", &renamed("4cc Autumn 25"));
    let copy = dir.join("rules").join("autumn25.4ccrules");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(
        dropdown(&nodes).value(),
        Some("4cc Autumn 25"),
        "premise: the import is in use"
    );

    let title = "Remove an imported ruleset?";
    click_in_dropdown(&mut window, &mut tool, &ctx, "Remove 4cc Autumn 25");
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(
        dialog_lines(&pairs, title),
        [
            title,
            "Remove 4cc Autumn 25 from the list? Its copy in the data folder is deleted; the \
             file you imported it from (autumn25.4ccrules) stays.",
            "Remove",
            "Cancel"
        ]
    );
    assert!(copy.exists(), "nothing deleted before the answer");
    click_in_dialog(&mut window, &mut tool, &ctx, title, "Cancel");
    assert!(copy.exists(), "Cancel deleted nothing");
    let lines = ctx.recorder().step_lines();
    assert!(
        steps_with(&lines, "removed ").is_empty(),
        "Cancel removes nothing: {lines:?}"
    );

    // Esc answers Cancel too: the copy stands and the pick stays.
    click_in_dropdown(&mut window, &mut tool, &ctx, "Remove 4cc Autumn 25");
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        dialog_lines(&pairs, title).first().map(String::as_str) == Some(title),
        "premise: the question is up"
    );
    tool_frame(
        &mut window,
        &mut tool,
        &ctx,
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
    );
    assert!(
        !dialog_up(&tool_frame(&mut window, &mut tool, &ctx, Vec::new())),
        "Esc closed the question"
    );
    assert!(copy.exists(), "Esc deleted nothing");
    let lines = ctx.recorder().step_lines();
    assert!(
        steps_with(&lines, "removed ").is_empty(),
        "Esc removes nothing: {lines:?}"
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(
        dropdown(&nodes).value(),
        Some("4cc Autumn 25"),
        "the import stays in use"
    );

    click_in_dropdown(&mut window, &mut tool, &ctx, "Remove 4cc Autumn 25");
    click_in_dialog(&mut window, &mut tool, &ctx, title, "Remove");
    assert!(!copy.exists(), "the copy is deleted");
    let lines = ctx.recorder().step_lines();
    assert_eq!(
        steps_with(&lines, "removed "),
        [&format!("removed {}", copy.display())],
        "the copy's removal is a step: {lines:?}"
    );
    assert_eq!(
        ctx.tool_settings("save-editor")["aatf_ruleset"].as_str(),
        Some("autumn26")
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(dropdown(&nodes).value(), Some("4cc Autumn 26"));
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(popup_labels(&pairs), rows_with(&[]), "the row is gone");
    assert!(notices(&requests).is_empty(), "no notice");
}

/// The × of a ruleset in use whose copy was deleted from the data folder
/// while the tool ran: Remove refuses nothing, records the copy as removed,
/// and the first built-in ruleset is in use, no notice saying that the picked
/// one is gone.
// SE-GUI-124
#[test]
fn removing_a_ruleset_whose_copy_is_gone_is_no_refusal() {
    let (mut tool, ctx, requests, dir) = tool_with("ruleset_remove_gone", "autumn25.4ccrules");
    place_import(&dir, "autumn25.4ccrules", &renamed("4cc Autumn 25"));
    let copy = dir.join("rules").join("autumn25.4ccrules");
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(
        dropdown(&nodes).value(),
        Some("4cc Autumn 25"),
        "premise: the import is in use"
    );
    std::fs::remove_file(&copy).unwrap();

    click_in_dropdown(&mut window, &mut tool, &ctx, "Remove 4cc Autumn 25");
    let title = "Remove an imported ruleset?";
    click_in_dialog(&mut window, &mut tool, &ctx, title, "Remove");
    assert!(tool.view.refusal.is_none(), "no refusal");
    let lines = ctx.recorder().step_lines();
    assert_eq!(
        steps_with(&lines, "removed "),
        [&format!("removed {}", copy.display())],
        "a removed step: {lines:?}"
    );
    let nodes = nodes_of(&tool_frame(&mut window, &mut tool, &ctx, Vec::new()));
    assert_eq!(dropdown(&nodes).value(), Some("4cc Autumn 26"));
    let pairs = open_dropdown(&mut window, &mut tool, &ctx);
    assert_eq!(popup_labels(&pairs), rows_with(&[]), "the row is gone");
    assert_eq!(notices(&requests), Vec::<String>::new(), "no notice");
}

// A clean import's journal: the picked file's `picked` step and its
// bytes kept as an input, then the copy's `imported … as …` step — the
// app's own copies stay out of the bundle, so no `wrote` step and no
// kept output.
#[test]
fn a_clean_import_records_the_pick_and_the_imported_step() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_journal", "autumn26");
    let text = renamed("4cc Autumn 25");
    let path = picked(&dir, "autumn25.4ccrules", &text);
    stub_picker(&mut tool, Some(path.clone()));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let copy = dir.join("rules").join("autumn25.4ccrules");
    assert!(copy.exists(), "premise: the copy is written");

    let lines = ctx.recorder().step_lines();
    assert_eq!(
        steps_with(&lines, "picked "),
        [&format!("picked {}", path.display())],
        "the picked file's step: {lines:?}"
    );
    let bundle = journal_bundle(ctx.recorder(), &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/0-autumn25.4ccrules"),
        text.as_bytes(),
        "the picked file's bytes are kept"
    );
    assert_eq!(
        steps_with(&lines, "imported "),
        [&format!(
            "imported {} as {}",
            path.display(),
            copy.display()
        )],
        "the import's step: {lines:?}"
    );
    assert!(
        steps_with(&lines, "wrote ").is_empty(),
        "no wrote step: {lines:?}"
    );
    let doc: toml::Table =
        toml::from_str(&String::from_utf8(zip_entry(&bundle, "journal.toml")).unwrap()).unwrap();
    assert!(
        doc.get("output")
            .is_none_or(|outputs| outputs.as_array().unwrap().is_empty()),
        "the copy keeps no output: {doc:?}"
    );
}

// A pick that cannot be read at all is the `cannot read the file` finding
// and a `could not read` step, keeping nothing.
#[test]
fn a_pick_that_cannot_be_read_records_could_not_read_and_keeps_nothing() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_unreadable", "autumn26");
    let path = dir.join("picked").join("gone.4ccrules");
    stub_picker(&mut tool, Some(path.clone()));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        dialog_lines(&pairs, "The rules file has errors")
            .iter()
            .any(|line| line.starts_with("cannot read the file: ")),
        "the read failure is a finding"
    );

    let lines = ctx.recorder().step_lines();
    let failed = steps_with(&lines, "could not read ");
    assert_eq!(failed.len(), 1, "one could not read step: {lines:?}");
    assert!(
        failed[0].starts_with(&format!("could not read {}: ", path.display())),
        "the step names the file: {}",
        failed[0]
    );
    let bundle = journal_bundle(ctx.recorder(), &dir);
    let doc: toml::Table =
        toml::from_str(&String::from_utf8(zip_entry(&bundle, "journal.toml")).unwrap()).unwrap();
    assert!(
        doc.get("input")
            .is_none_or(|inputs| inputs.as_array().unwrap().is_empty()),
        "an unreadable file keeps nothing: {doc:?}"
    );
}

// A pick whose bytes are not UTF-8 is a `could not read` step with the
// bytes kept, as a file the loader refuses keeps them.
#[test]
fn a_non_utf8_pick_records_could_not_read_and_keeps_the_bytes() {
    let (mut tool, ctx, _requests, dir) = tool_with("ruleset_import_utf8", "autumn26");
    let bytes = b"not \xff utf8";
    let folder = dir.join("picked");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("bad.4ccrules");
    std::fs::write(&path, bytes).unwrap();
    stub_picker(&mut tool, Some(path.clone()));
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    click_in_dropdown(&mut window, &mut tool, &ctx, IMPORT_ROW);
    let pairs = tool_frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        dialog_lines(&pairs, "The rules file has errors")
            .iter()
            .any(|line| line.starts_with("cannot read the file: ")),
        "the read failure is a finding"
    );

    let lines = ctx.recorder().step_lines();
    let failed = steps_with(&lines, "could not read ");
    assert_eq!(failed.len(), 1, "one could not read step: {lines:?}");
    assert!(
        failed[0].starts_with(&format!("could not read {}: ", path.display())),
        "the step names the file: {}",
        failed[0]
    );
    let bundle = journal_bundle(ctx.recorder(), &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/0-bad.4ccrules"),
        &bytes[..],
        "the unreadable file's bytes are kept"
    );
}

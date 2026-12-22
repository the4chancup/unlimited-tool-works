//! Full and Midcup, the buttons on the row of an export whose name says neither: the rename
//! a click makes, the refusal of a taken name, and when the buttons wait.

use super::id_cell::{enter_id, id_on_disk, list_text};
use super::*;

/// The untagged folder export most scenes hold, and the name Full gives it.
const FOLDER: (&str, &str) = ("asp Aesthetics", "asp Full Aesthetics");

/// `root`'s untagged export `name`: for a `.zip` the tracer's archive, else a folder; each
/// has player 05 alone.
fn add_untagged(root: &Path, name: &str) {
    if name.ends_with(".zip") {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/sources/egg Midcup Tracer.zip");
        fs::copy(fixture, root.join("exports").join(name)).unwrap();
    } else {
        add_player(root, name, "05 - B");
    }
}

/// A sandbox with the untagged export `name` beside the tracer's, `/asp/` and `/co/` on its
/// teams list.
fn untagged(test: &str, name: &str) -> ScratchFolder {
    let temp = sandbox(test);
    write_teams_list(temp.path(), "706\t/asp/\n792\t/egg/\n");
    add_untagged(temp.path(), name);
    temp
}

/// The window over `root` once its first check has ended, with that frame's nodes.
fn open(root: &Path) -> (ToolContext, Tool, Headless, Vec<accesskit::Node>) {
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(shows_text(&nodes, "Full or Midcup?"), "premise: untagged");
    (ctx, tool, window, nodes)
}

/// The names in `root`'s exports folder, sorted.
fn exports(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join("exports"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// How many cells of the grid read `05`: the tracer's player, and the untagged export's
/// once it is renamed.
fn players_05(nodes: &[accesskit::Node]) -> usize {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some("05"))
        .count()
}

// TC-GUI-08
#[test]
fn a_click_on_a_tag_renames_the_export_and_its_row_comes_back_with_its_cells() {
    let (folder, tagged) = FOLDER;
    for (test, name, label, renamed) in [
        ("view_row_tag_folder", folder, "Full", tagged),
        (
            "view_row_tag_zip",
            "co Spring 2026.zip",
            "Midcup",
            "co Midcup Spring 2026.zip",
        ),
    ] {
        let temp = untagged(test, name);
        let root = temp.path();
        let (ctx, mut tool, mut window, nodes) = open(root);
        assert_eq!(players_05(&nodes), 1, "{name}: the tracer's alone");
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
        assert_eq!(exports(root), [renamed, "egg Midcup Tracer"]);
        assert!(tool.live_check.is_running(), "{name}: checked again");
        finish_check(&mut tool, &ctx);
        let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
        assert!(!shows_text(&nodes, "Full or Midcup?"), "{name}");
        assert_eq!(players_05(&nodes), 2, "{name}: its player's cell too");
        let keys: Vec<&str> = tool.rows().iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, [renamed, "egg Midcup Tracer"]);
    }
}

// The exports folder setting now names a folder that is not there, so the check it started was
// refused and the grid kept its rows: a click still renames the export its row shows.
// TC-GUI-08
#[test]
fn a_tag_renames_the_export_the_row_was_read_from_whatever_the_setting_names_now() {
    let (folder, tagged) = FOLDER;
    let temp = untagged("view_row_tag_path", folder);
    let root = temp.path();
    let (ctx, settings, _requests) = tool_context_with_settings(root, PesVersion::Pes21);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    settings.lock().unwrap().common.exports_folder_path = root.join("missing");
    let nodes = first_check(&mut tool, &ctx, &mut window);
    click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    assert_eq!(exports(root), [tagged, "egg Midcup Tracer"]);
    finish_check(&mut tool, &ctx);
}

// TC-GUI-08
#[test]
fn each_tag_button_s_tooltip_shows_the_name_it_gives() {
    for (test, name, full, midcup) in [
        (
            "view_row_tag_tooltip_folder",
            "asp Aesthetics",
            "Renames the export: asp Full Aesthetics",
            "Renames the export: asp Midcup Aesthetics",
        ),
        (
            "view_row_tag_tooltip_zip",
            "co Spring 2026.zip",
            "Renames the export: co Full Spring 2026.zip",
            "Renames the export: co Midcup Spring 2026.zip",
        ),
    ] {
        let temp = untagged(test, name);
        let (ctx, mut tool, mut window, nodes) = open(temp.path());
        for (label, tooltip) in [("Full", full), ("Midcup", midcup)] {
            tooltip_is(
                &mut window,
                button(&nodes, label),
                tooltip,
                |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
            );
        }
    }
}

// TC-GUI-08
#[test]
fn a_tag_whose_name_is_taken_renames_nothing_and_the_log_names_it() {
    let (folder, tagged) = FOLDER;
    for (test, name, taken, twin) in [
        (
            "view_row_tag_taken_zip",
            "co Spring 2026.zip",
            "co Full Spring 2026.zip",
            "co Full Spring 2026.zip",
        ),
        (
            "view_row_tag_taken_folder",
            folder,
            tagged,
            "asp Full Aesthetics/notes.txt",
        ),
    ] {
        let temp = untagged(test, name);
        let root = temp.path();
        add_file(root, twin, b"the twin's own bytes");
        let before = exports(root);
        let (ctx, mut tool, mut window, nodes) = open(root);
        click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
        assert_eq!(exports(root), before, "both kept");
        assert_eq!(
            fs::read(root.join("exports").join(twin)).unwrap(),
            b"the twin's own bytes"
        );
        assert_eq!(
            tool.run_log.texts().pop(),
            Some(format!(
                "Error - cannot rename {name} to {}, because that name is already taken",
                root.join("exports").join(taken).display()
            ))
        );
        assert!(!tool.live_check.is_running(), "{name}: no check started");
    }
}

// TC-GUI-08
#[test]
fn a_rename_the_system_refuses_gives_its_reason_in_the_log() {
    let (folder, _) = FOLDER;
    let temp = untagged("view_row_tag_gone", folder);
    let root = temp.path();
    let (ctx, mut tool, mut window, nodes) = open(root);
    let export = root.join("exports").join(folder);
    fs::remove_dir_all(&export).unwrap();
    click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    let line = tool.run_log.texts().pop().unwrap();
    let named = format!("Error - cannot rename {} to ", export.display());
    assert!(line.starts_with(&named), "{line}");
    assert!(
        line.ends_with("(os error 2)"),
        "the system's reason: {line}"
    );
}

// TC-GUI-08
#[test]
fn the_tag_buttons_wait_for_a_check_and_for_a_compile() {
    let (folder, tagged) = FOLDER;
    let temp = untagged("view_row_tag_waits", folder);
    let root = temp.path();
    let (ctx, mut tool, mut window, nodes) = open(root);
    let lines = tool.run_log.texts();
    // No `tick` runs until `finish_check`, so the check the first click starts stays in
    // flight.
    let nodes = click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    assert_eq!(exports(root), [tagged, "egg Midcup Tracer"], "premise");
    for label in ["Full", "Midcup"] {
        assert!(button(&nodes, label).is_disabled(), "{label}, checking");
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
    }
    assert_eq!(tool.run_log.texts(), lines, "no refusal logged");
    assert_eq!(exports(root), [tagged, "egg Midcup Tracer"]);
    finish_check(&mut tool, &ctx);

    let temp = untagged("view_row_tag_waits_compile", folder);
    let root = temp.path();
    let (ctx, mut tool, mut window, _) = open(root);
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    for label in ["Full", "Midcup"] {
        assert!(button(&nodes, label).is_disabled(), "{label}, compiling");
        let waits = "Available once the check or compile ends";
        tooltip_is(
            &mut window,
            button(&nodes, label),
            waits,
            |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
        );
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
    }
    assert_eq!(exports(root), [folder, "egg Midcup Tracer"]);
    assert_eq!(tool.run_log.texts(), Vec::<String>::new());
    assert!(!tool.live_check.is_running(), "no check started");
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.run_log.poll(Instant::now());
        tool.run_log.is_running()
    });
}

// TC-GUI-08
#[test]
fn a_tag_and_the_reassign_question_each_answer_for_themselves() {
    let (folder, tagged) = FOLDER;
    for (test, label, export, asp) in [
        ("view_row_tag_beside_question", "Full", tagged, None),
        ("view_row_question_beside_tag", "Yes", folder, Some(702)),
    ] {
        let temp = sandbox(test);
        let root = temp.path();
        list_teams(root);
        add_untagged(root, folder);
        let before = list_text(root);
        let (ctx, mut tool, mut window, _) = open(root);
        let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
        for text in ["Full or Midcup?", "702 is in use by /a/; reassign?"] {
            assert!(shows_text(&nodes, text), "premise: {text}");
        }
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
        assert_eq!(exports(root), [export, "egg Midcup Tracer"], "{label}");
        assert_eq!(id_on_disk(root, "asp"), asp, "{label}");
        assert_eq!(list_text(root) == before, asp.is_none(), "{label}");
        finish_check(&mut tool, &ctx);
    }
}

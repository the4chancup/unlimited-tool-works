//! The buttons on a row that change the exports folder: the rename Full and Midcup make on an
//! untagged export's row, the marker Enable removes and Disable writes, the archive Move to
//! unused moves, the old export Upgrade hands over; what each refuses, and when they wait.

use super::grid::codes;
use super::id_cell::{enter_id, id_on_disk, list_text};
use super::*;
use crate::row_actions::RowAction;
use crate::testing::tool_context_with_requests;

/// The untagged folder export most scenes hold, and the name Full gives it.
const FOLDER: (&str, &str) = ("asp Aesthetics", "asp Full Aesthetics");

/// `root`'s untagged export `name`: for a `.zip` the tracer's archive, else a folder; each
/// has player 05 alone.
fn add_untagged(root: &Path, name: &str) {
    if name.ends_with(".zip") {
        add_archive(root, "egg Midcup Tracer.zip", name);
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
    let opened = open_any(root);
    assert!(
        shows_text(&opened.3, "Full or Midcup?"),
        "premise: untagged"
    );
    opened
}

/// `open` on exports with no untagged one among them.
fn open_any(root: &Path) -> (ToolContext, Tool, Headless, Vec<accesskit::Node>) {
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    (ctx, tool, window, nodes)
}

/// The names in `root`'s exports folder, sorted.
fn exports(root: &Path) -> Vec<String> {
    names_in(&root.join("exports"))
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

// The setting named an exports folder of the member's own, then another, whose check was refused,
// so the grid kept its rows. A click still renames the export its row shows.
// TC-GUI-08
#[test]
fn a_tag_renames_the_export_the_row_was_read_from_whatever_the_setting_names_now() {
    let (folder, tagged) = FOLDER;
    let temp = untagged("view_row_tag_path", folder);
    let root = temp.path();
    let cup = root.join("cup");
    fs::rename(root.join("exports"), &cup).unwrap();
    let (ctx, settings, _requests) = tool_context_with_settings(root, PesVersion::Pes21);
    settings.lock().unwrap().common.exports_folder_path = cup.clone();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    name_another_folder_unchecked(root, &settings);
    let nodes = first_check(&mut tool, &ctx, &mut window);
    click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    assert_eq!(names_in(&cup), [tagged, "egg Midcup Tracer"]);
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
                "Error - cannot rename, because the new name is already taken: {name} to {taken}"
            ))
        );
        assert!(!tool.live_check.is_running(), "{name}: no check started");
    }
}

// TC-GUI-08
#[test]
fn a_rename_the_system_refuses_gives_its_reason_in_the_log() {
    let (folder, tagged) = FOLDER;
    let temp = untagged("view_row_tag_gone", folder);
    let root = temp.path();
    let (ctx, mut tool, mut window, nodes) = open(root);
    let export = root.join("exports").join(folder);
    fs::remove_dir_all(&export).unwrap();
    click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    let line = tool.run_log.texts().pop().unwrap();
    let named = format!(
        "Error - cannot rename, perhaps because another program has it open: {folder} to \
         {tagged}: "
    );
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
fn a_tag_s_click_draws_its_row_alone_as_checked_and_greys_no_other_button() {
    let (folder, tagged) = FOLDER;
    let temp = untagged("view_row_tag_alone", folder);
    let root = temp.path();
    add_player(root, "a Midcup Off", "05 - B");
    add_file(root, "a Midcup Off/NO_USE", b"");
    let (ctx, mut tool, mut window, nodes) = open(root);
    let nodes = click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    for label in ["Full", "Midcup"] {
        assert!(button(&nodes, label).is_disabled(), "{label}");
    }
    let alone = |window: &Headless, nodes: &[accesskit::Node], when: &str| {
        assert!(!button(nodes, "Enable").is_disabled(), "{when}");
        assert!(drawn_as_checked(window, nodes, "/asp/"), "{when}");
        assert!(!drawn_as_checked(window, nodes, "/egg/"), "{when}");
    };
    alone(&window, &nodes, "the next frame");
    // The renamed export's own row is then in the grid, and the old one has gone with its
    // buttons.
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    assert_eq!(keyed(tool.rows(), tagged).label.text, "/asp/");
    for label in ["Full", "Midcup"] {
        assert!(!labeled(&nodes, label), "{label}, renamed");
    }
    alone(&window, &nodes, "renamed");

    // Enable is in use during that check, which one of both exports then replaces.
    click_labeled(&mut window, &nodes, "Enable", &mut tool, &ctx);
    assert!(!root.join("exports/a Midcup Off/NO_USE").exists());
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    assert!(button(&nodes, "Enable").is_disabled(), "the next check");
    assert!(drawn_as_checked(&window, &nodes, "/asp/"), "not read yet");
    finish_check(&mut tool, &ctx);
    assert!(!keyed(tool.rows(), "a Midcup Off").off);
    keyed(tool.rows(), tagged);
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

/// The folder export and the archive of /co/ that stop each other.
const CLASH: [&str; 2] = ["co Midcup Map", "co Midcup Tracer.zip"];

/// `root`'s export `name`: players 01 and 03 and the goalkeeper kit.
fn add_folder(root: &Path, name: &str) {
    add_player(root, name, "01 - A");
    add_player(root, name, "03 - C");
    add_kit(root, name, "g1");
}

/// A sandbox with `CLASH`'s two exports beside the tracer's: the folder with players 01 and
/// 03, the archive with player 05.
fn clash(test: &str) -> ScratchFolder {
    let temp = sandbox(test);
    let [folder, archive] = CLASH;
    list_teams(temp.path());
    add_folder(temp.path(), folder);
    add_archive(temp.path(), "egg Midcup Tracer.zip", archive);
    temp
}

/// The check a click started ended: the rows it made, and the next frame's nodes.
fn checked_again(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
) -> (Vec<Row>, Vec<accesskit::Node>) {
    assert!(tool.live_check.is_running(), "the click started a check");
    finish_check(tool, ctx);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1;
    (tool.rows().to_vec(), nodes)
}

/// The labels of `row`'s actions.
fn actions(row: &Row) -> Vec<&str> {
    row.actions.iter().map(|button| button.label).collect()
}

/// The states of `row`'s cells for the players `slots`.
fn states<const N: usize>(row: &Row, slots: [usize; N]) -> [Option<CellState>; N] {
    slots.map(|slot| player(row, slot).map(|cell| cell.state))
}

/// The `.zip` `name` in `root`'s exports, holding `files`.
fn write_zip(root: &Path, name: &str, files: &[(&str, &[u8])]) {
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, bytes) in files {
        archive
            .start_file(*path, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut archive, bytes).unwrap();
    }
    add_file(root, name, archive.finish().unwrap().get_ref());
}

// TC-GUI-40
#[test]
fn a_disabled_folder_s_row_is_grey_and_enable_brings_it_back() {
    let name = "co Midcup Map";
    for (test, markers) in [
        ("view_row_enable_txt", ["NO_USE.txt"].as_slice()),
        ("view_row_enable_both", ["no_use", "No_Use.TXT"].as_slice()),
    ] {
        let temp = sandbox(test);
        let root = temp.path();
        list_teams(root);
        add_folder(root, name);
        add_file(root, &format!("{name}/notes.txt"), b"kit from Spring");
        for marker in markers {
            add_file(root, &format!("{name}/{marker}"), b"redone next week");
        }
        let (ctx, mut tool, mut window, nodes) = open_any(root);
        let team = keyed(tool.rows(), name).clone();
        assert!(team.off, "{markers:?}");
        assert_eq!(codes(&team.label), ["export_disabled"], "{markers:?}");
        assert!(kit(&team, 0).is_some(), "{markers:?}: the kit's cell");
        let grey = studio_core::theme::palette(&window.ctx.global_style().visuals).grid_off;
        let is_grey = |window: &Headless, nodes: &[accesskit::Node], when: &str| {
            for text in ["/co/", "01", "03"] {
                let fill = painted_fill(window, cell_rect(nodes, text));
                assert_eq!(fill, grey, "{markers:?}: {text}, {when}");
            }
        };
        is_grey(&window, &nodes, "checked");
        let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
        is_grey(&window, &nodes, "in Sizes");
        let nodes = click_labeled(&mut window, &nodes, "Status", &mut tool, &ctx);

        let cell = cell_rect(&nodes, "01").center();
        window.frame(press(cell), |ui| tool.view(ui, &ctx));
        window.frame(release(cell), |ui| tool.view(ui, &ctx));
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
        assert!(shows_text(&nodes, "Off: not compiled"), "its window");
        let nodes = window
            .frame(vec![key(egui::Key::Escape)], |ui| tool.view(ui, &ctx))
            .1;

        tooltip_is(
            &mut window,
            button(&nodes, "Enable"),
            "Removes the export's NO_USE marker",
            |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
        );
        // No `tick` runs until `checked_again`, so the check the click starts is in flight.
        let nodes = click_labeled(&mut window, &nodes, "Enable", &mut tool, &ctx);
        is_grey(&window, &nodes, "checking");
        let left = names_in(&root.join("exports").join(name));
        assert_eq!(
            left,
            ["Kits", "Players", "notes.txt"],
            "{markers:?}: the markers alone gone"
        );
        let (rows, nodes) = checked_again(&mut window, &mut tool, &ctx);
        let team = keyed(&rows, name);
        assert!(!team.off, "{markers:?}");
        assert_eq!(states(team, [1, 3]), [Some(CellState::FullOk); 2]);
        assert!(!labeled(&nodes, "Enable"), "{markers:?}");
    }
}

// TC-GUI-40
#[test]
fn a_disabled_archive_s_row_is_off_with_its_cells_and_no_button() {
    let temp = sandbox("view_row_disabled_zip");
    let root = temp.path();
    list_teams(root);
    let (listed, unparsed) = ("co Midcup Map.zip", "a Midcup Case.zip");
    let marker = ("NO_USE", b"".as_slice());
    let keeper = ("players.txt", b"07 Keeper\n".as_slice());
    let face = ("Players/Keeper/face_high.fmdl", b"".as_slice());
    write_zip(root, listed, &[marker, keeper, face]);
    // Two names that are one on Windows: the listing does not parse.
    write_zip(
        root,
        unparsed,
        &[marker, keeper, face, ("Players.txt", b"")],
    );
    let (_ctx, mut tool, _window, nodes) = open_any(root);
    let rows = tool.rows();
    for name in [listed, unparsed] {
        let disabled = keyed(rows, name);
        assert!(disabled.off, "{name}");
        assert_eq!(codes(&disabled.label), ["export_disabled"], "{name}");
        assert_eq!(actions(disabled), Vec::<&str>::new(), "{name}");
    }
    let at_his_slot = player(keyed(rows, listed), 7);
    assert!(at_his_slot.is_some(), "the roster's player");
    let cells = export_grid::cell_places(keyed(rows, unparsed)).count();
    assert_eq!(cells, 1, "its label alone");
    assert!(!labeled(&nodes, "Enable"));
}

// At the default size the shell's panel is what the sidebar and the status bar leave of the
// window, and the view is drawn inside its margins: the widest button of the last column is
// whole there, and the line under the legend runs from the sidebar to the window's edge.
#[test]
fn the_default_window_shows_the_last_column_s_buttons_whole() {
    let temp = clash("view_row_default_window");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let panel = egui::Rect::from_min_max(egui::pos2(56.0, 0.0), egui::pos2(1280.0, 756.0));
    let nodes = window
        .frame(Vec::new(), |ui| {
            let margins = egui::UiBuilder::new().max_rect(panel.shrink(8.0));
            tool.view(&mut ui.new_child(margins), &ctx);
        })
        .1;
    let button = node_rect(button(&nodes, "Move to unused")).expect("drawn");
    assert!(
        button.right() <= panel.right() - 8.0,
        "{button} in {panel}, a margin before its edge"
    );
    let legend = panel_lines(&window)
        .into_iter()
        .filter(|[left, right]| left.y == right.y)
        .min_by(|a, b| a[0].y.total_cmp(&b[0].y))
        .expect("the line under the legend");
    assert_eq!([legend[0].x, legend[1].x], [panel.left(), panel.right()]);
}

// TC-GUI-41
#[test]
fn two_exports_of_one_team_are_settled_from_either_row() {
    let [folder, archive] = CLASH;
    let blocked = Some(CellState::Blocked);
    let checked = Some(CellState::FullOk);
    for (test, label, tooltip) in [
        (
            "view_row_clash_disable",
            "Disable",
            "Writes the export's NO_USE marker, so it isn't compiled",
        ),
        (
            "view_row_clash_move",
            "Move to unused",
            "Moves the archive into the exports folder's unused folder: no NO_USE marker can \
             be written inside an archive",
        ),
    ] {
        let temp = clash(test);
        let root = temp.path();
        let bytes = fs::read(root.join("exports").join(archive)).unwrap();
        let (ctx, mut tool, mut window, nodes) = open_any(root);
        let rows = tool.rows();
        assert_eq!(states(keyed(rows, folder), [1, 3]), [blocked; 2]);
        assert_eq!(states(keyed(rows, archive), [5]), [blocked]);
        assert_eq!(actions(keyed(rows, folder)), ["Disable"]);
        assert_eq!(actions(keyed(rows, archive)), ["Move to unused"]);

        tooltip_is(
            &mut window,
            button(&nodes, label),
            tooltip,
            |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
        );
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
        let (rows, nodes) = checked_again(&mut window, &mut tool, &ctx);
        let other = if label == "Disable" {
            assert_eq!(exports(root), [folder, archive, "egg Midcup Tracer"]);
            assert_eq!(
                fs::read(root.join("exports").join(folder).join("NO_USE")).unwrap(),
                b""
            );
            assert!(keyed(&rows, folder).off);
            assert_eq!(actions(keyed(&rows, folder)), ["Enable"]);
            assert_eq!(states(keyed(&rows, archive), [5]), [checked]);
            archive
        } else {
            assert_eq!(exports(root), [folder, "egg Midcup Tracer", "unused"]);
            assert_eq!(names_in(root), ["data", "exports"]);
            assert!(fs::read(root.join("exports/unused").join(archive)).unwrap() == bytes);
            assert_eq!(rows.len(), 2, "the folder's row and the tracer's");
            assert_eq!(states(keyed(&rows, folder), [1, 3]), [checked; 2]);
            folder
        };
        assert_eq!(actions(keyed(&rows, other)), Vec::<&str>::new());
        for gone in ["Disable", "Move to unused"] {
            assert!(!labeled(&nodes, gone), "{label}: {gone}");
        }
    }
}

// TC-GUI-41
#[test]
fn disabling_one_of_three_exports_of_a_team_leaves_the_other_two_blocked() {
    let temp = clash("view_row_clash_three");
    let [folder, archive] = CLASH;
    let third = "co Midcup Map 2";
    add_player(temp.path(), third, "07 - D");
    let (ctx, mut tool, _, _) = open_any(temp.path());
    // One the member wrote since the check: Disable leaves its text.
    let marker = format!("{folder}/NO_USE");
    add_file(temp.path(), &marker, b"redone next week");
    tool.act_on_export(&ctx, folder, RowAction::Disable);
    finish_check(&mut tool, &ctx);
    let kept = fs::read(temp.path().join("exports").join(marker)).unwrap();
    assert_eq!(kept, b"redone next week");
    let rows = tool.rows();
    assert!(keyed(rows, folder).off);
    for (name, slot) in [(archive, 5), (third, 7)] {
        let row = keyed(rows, name);
        assert_eq!(states(row, [slot]), [Some(CellState::Blocked)], "{name}");
    }
}

// TC-GUI-41
#[test]
fn two_referee_exports_draw_their_rosters_and_disable_clears_the_other() {
    let temp = sandbox("view_row_refs_disable");
    let root = temp.path();
    let names = ["refs Cup", "refs Old"];
    for name in names {
        add_file(
            root,
            &format!("{name}/players.txt"),
            b"02 Keeper\n35 Keeper\n",
        );
        add_player(root, name, "Keeper");
    }
    let (ctx, mut tool, mut window, nodes) = open_any(root);
    for name in names {
        let referees = keyed(tool.rows(), name);
        assert_eq!(codes(&referees.label), ["multiple_ref_exports"], "{name}");
        assert_eq!(
            states(referees, [1, 2, 35]),
            [None, Some(CellState::Blocked), Some(CellState::Blocked)],
            "{name}"
        );
        assert_eq!(actions(referees), ["Disable"], "{name}");
    }
    // The rows stand in name order, so the upper button is `refs Cup`'s.
    let upper = nodes
        .iter()
        .filter(|node| node.label() == Some("Disable"))
        .min_by(|a, b| centre(a).y.total_cmp(&centre(b).y))
        .unwrap();
    click_on(&mut window, upper, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    let (rows, _) = checked_again(&mut window, &mut tool, &ctx);
    assert!(root.join("exports/refs Cup/NO_USE").is_file());
    assert!(keyed(&rows, "refs Cup").off);
    let other = keyed(&rows, "refs Old");
    assert_eq!(states(other, [2, 35]), [Some(CellState::FullOk); 2]);
    assert_eq!(actions(other), Vec::<&str>::new());
}

// With no roster in the archive, its players stand at the slots their folders' names claim.
// TC-GUI-41
#[test]
fn a_conflicting_referee_7z_draws_its_players_and_moves_to_unused() {
    let temp = sandbox("view_row_refs_7z");
    let root = temp.path();
    add_file(root, "refs Cup/players.txt", b"02 Keeper\n");
    add_player(root, "refs Cup", "Keeper");
    add_archive(root, "egg Midcup Tracer.7z", "refs Old.7z");
    let (ctx, mut tool, mut window, nodes) = open_any(root);
    let archive = keyed(tool.rows(), "refs Old.7z");
    assert_eq!(states(archive, [5]), [Some(CellState::Blocked)]);
    assert_eq!(actions(archive), ["Move to unused"]);
    click_labeled(&mut window, &nodes, "Move to unused", &mut tool, &ctx);
    let (rows, _) = checked_again(&mut window, &mut tool, &ctx);
    assert_eq!(names_in(&root.join("exports/unused")), ["refs Old.7z"]);
    let cup = keyed(&rows, "refs Cup");
    assert_eq!(states(cup, [2]), [Some(CellState::FullOk)]);
}

// Only the roster says which slot `Keeper` has, and a `.7z` is never decompressed to draw a row
// that is set aside: its row has no player cell.
// TC-GUI-41
#[test]
fn a_conflicting_referee_7z_is_not_read_for_its_roster() {
    let temp = sandbox("view_row_refs_7z_roster");
    let root = temp.path();
    add_file(root, "refs Cup/players.txt", b"02 Keeper\n");
    add_player(root, "refs Cup", "Keeper");
    add_archive(root, "refs Cup.7z", "refs Old.7z");
    let (_, mut tool, _, _) = open_any(root);
    let archive = keyed(tool.rows(), "refs Old.7z");
    assert_eq!(states(archive, [2]), [None]);
    assert_eq!(actions(archive), ["Move to unused"]);

    // Alone, the archive is checked whole, and its roster places him.
    fs::remove_dir_all(root.join("exports/refs Cup")).unwrap();
    let (_, mut tool, _, _) = open_any(root);
    let archive = keyed(tool.rows(), "refs Old.7z");
    assert!(states(archive, [2])[0].is_some());
}

// TC-GUI-41
#[test]
fn an_archive_whose_name_unused_already_holds_stays_and_the_log_names_it() {
    let temp = clash("view_row_move_taken");
    let root = temp.path();
    let [folder, archive] = CLASH;
    let bytes = fs::read(root.join("exports").join(archive)).unwrap();
    add_file(root, &format!("unused/{archive}"), b"the twin's own bytes");
    let (ctx, mut tool, mut window, nodes) = open_any(root);
    click_labeled(&mut window, &nodes, "Move to unused", &mut tool, &ctx);
    let unused = root.join("exports").join("unused");
    let twin = unused.join(archive);
    let kept = fs::read(&twin).unwrap() == b"the twin's own bytes";
    assert!(kept, "the archive already there keeps its bytes");
    assert!(fs::read(root.join("exports").join(archive)).unwrap() == bytes);
    assert_eq!(
        exports(root),
        [folder, archive, "egg Midcup Tracer", "unused"]
    );
    assert_eq!(
        tool.run_log.texts().pop(),
        Some(format!(
            "Error - cannot move, because the folder already has one: {archive} to {}",
            unused.display()
        ))
    );
    assert!(!tool.live_check.is_running(), "no check started");
}

// TC-GUI-41
#[test]
fn an_action_the_system_refuses_gives_its_reason_in_the_log() {
    let [folder, archive] = CLASH;
    let exports_folder = |root: &Path| root.join("exports");
    // Each scene breaks what the check saw: the folder gone, or a file where `unused` goes.
    for (test, label, marker, refusal) in [
        ("view_row_disable_gone", "Disable", None, "cannot write"),
        (
            "view_row_enable_gone",
            "Enable",
            Some("NO_USE"),
            "cannot read",
        ),
        (
            "view_row_move_file",
            "Move to unused",
            None,
            "cannot create",
        ),
    ] {
        let temp = clash(test);
        let root = temp.path();
        if let Some(marker) = marker {
            add_file(root, &format!("{folder}/{marker}"), b"");
        }
        let (ctx, mut tool, mut window, nodes) = open_any(root);
        let path = if label == "Move to unused" {
            add_file(root, "unused", b"");
            exports_folder(root).join("unused")
        } else {
            fs::remove_dir_all(exports_folder(root).join(folder)).unwrap();
            let export = exports_folder(root).join(folder);
            if label == "Disable" {
                export.join("NO_USE")
            } else {
                export
            }
        };
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
        let line = tool.run_log.texts().pop().unwrap();
        let start = format!("Error - {refusal} {}: ", path.display());
        assert!(line.starts_with(&start), "{line} after {start}");
        assert!(line.contains("(os error "), "the system's reason: {line}");
        assert!(!tool.live_check.is_running(), "{label}: no check started");
        assert!(exports_folder(root).join(archive).is_file(), "{label}");
    }
}

/// `/3/`'s export, whose files are `OLD_TEAM`'s.
const OLD: &str = "3 Midcup Spring";

/// A team export of the old layout, which keeps its kit configs in a folder of their own.
const OLD_TEAM: &[(&str, &[u8])] = &[("Kit Configs/3_DEF_1st_realUni.bin", b"old")];

/// A referee export whose player folder is of the old kind, with a folder for the boots.
const OLD_REFEREE_FOLDER: &[(&str, &[u8])] = &[
    ("players.txt", b"02 Keeper\n"),
    ("Players/Keeper/boots/boots.model", b"old"),
];

/// A referee export of the old layout with its referees at the root, not in `Players/`.
const OLD_REFEREES_AT_ROOT: &[(&str, &[u8])] = &[
    ("Refs list.txt", b"01 boston\n02 cena\n"),
    ("boston/Face/boston.model", b"old"),
    ("boston/Common/kwt.dds", b"old"),
    ("cena/Face/cena.model", b"old"),
    ("cena/Common/kwt.dds", b"old"),
];

/// `root`'s export `name` holding `files`: an archive when the name ends in `.zip`, else a
/// folder.
fn add_old(root: &Path, name: &str, files: &[(&str, &[u8])]) {
    if name.ends_with(".zip") {
        write_zip(root, name, files);
    } else {
        for (path, bytes) in files {
            add_file(root, &format!("{name}/{path}"), bytes);
        }
    }
}

/// The tools the shell was asked to show, among the requests `requests` holds.
fn tools_shown(requests: &Receiver<ShellRequest>) -> Vec<String> {
    requests
        .try_iter()
        .filter_map(|request| match request {
            ShellRequest::SwitchTool(id) => Some(id),
            _ => None,
        })
        .collect()
}

// TC-GUI-46
#[test]
fn upgrade_moves_an_old_export_to_old_exports_and_shows_the_upgrader() {
    for (test, name, files) in [
        ("view_row_upgrade_folder", OLD, OLD_TEAM),
        ("view_row_upgrade_zip", "3 Midcup Spring.zip", OLD_TEAM),
        ("view_row_upgrade_referees", "refs Cup", OLD_REFEREE_FOLDER),
        (
            "view_row_upgrade_referees_zip",
            "refs Cup.zip",
            OLD_REFEREE_FOLDER,
        ),
        ("view_row_upgrade_root", "refs Cup", OLD_REFEREES_AT_ROOT),
    ] {
        let temp = sandbox(test);
        let root = temp.path();
        add_old(root, name, files);
        let (ctx, requests) = tool_context_with_requests(root, "");
        let mut tool = Tool::new();
        let mut window = Headless::new();
        let nodes = first_check(&mut tool, &ctx, &mut window);
        let old_exports = root.join("old_exports");
        assert!(!old_exports.exists(), "{name}: premise");
        assert_eq!(tools_shown(&requests), Vec::<String>::new(), "{name}");

        click_labeled(&mut window, &nodes, "Upgrade", &mut tool, &ctx);

        assert_eq!(names_in(&old_exports), [name]);
        assert_eq!(tools_shown(&requests), ["export-upgrader"], "{name}");
        let (rows, _) = checked_again(&mut window, &mut tool, &ctx);
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["egg Midcup Tracer"]);
    }
}

// TC-GUI-46
#[test]
fn an_upgrade_whose_name_old_exports_already_holds_moves_nothing_and_shows_no_tool() {
    let temp = sandbox("view_row_upgrade_taken");
    let root = temp.path();
    add_old(root, OLD, OLD_TEAM);
    let old_exports = root.join("old_exports");
    let twin = old_exports.join(OLD);
    fs::create_dir_all(&twin).unwrap();
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);

    click_labeled(&mut window, &nodes, "Upgrade", &mut tool, &ctx);

    assert_eq!(exports(root), [OLD, "egg Midcup Tracer"]);
    assert_eq!(names_in(&twin), Vec::<String>::new(), "left as it was");
    assert_eq!(
        tool.run_log.texts().pop(),
        Some(format!(
            "Error - cannot move, because the folder already has one: {OLD} to {}",
            old_exports.display()
        ))
    );
    assert_eq!(tools_shown(&requests), Vec::<String>::new());
    assert!(!tool.live_check.is_running(), "no check started");
}

/// The buttons of the rows the scene of `the_buttons_wait_for_a_compile_and_for_a_check` holds.
const WAITING: [&str; 4] = ["Enable", "Disable", "Move to unused", "Upgrade"];

// TC-GUI-41, TC-GUI-46
#[test]
fn the_buttons_wait_for_a_compile_and_for_a_check() {
    let temp = clash("view_row_action_waits");
    let root = temp.path();
    let [folder, archive] = CLASH;
    add_old(root, OLD, OLD_TEAM);
    add_player(root, "a Midcup Off", "05 - B");
    add_file(root, "a Midcup Off/NO_USE", b"");
    let (ctx, mut tool, mut window, _) = open_any(root);
    let untouched = |root: &Path| {
        let names = [OLD, "a Midcup Off", folder, archive, "egg Midcup Tracer"];
        exports(root) == names && !root.join("exports").join(folder).join("NO_USE").exists()
    };
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    for label in WAITING {
        assert!(button(&nodes, label).is_disabled(), "{label}, compiling");
        tooltip_is(
            &mut window,
            button(&nodes, label),
            "Available once the check or compile ends",
            |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
        );
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
    }
    assert!(untouched(root) && root.join("exports/a Midcup Off/NO_USE").exists());
    assert!(!tool.live_check.is_running(), "no check started");
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.run_log.poll(Instant::now());
        tool.run_log.is_running()
    });

    // A check of every export, in flight until the next `tick`.
    tool.start_check(&ctx, Reach::Every);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    for label in WAITING {
        assert!(button(&nodes, label).is_disabled(), "{label}, checking");
        click_labeled(&mut window, &nodes, label, &mut tool, &ctx);
    }
    assert!(untouched(root) && root.join("exports/a Midcup Off/NO_USE").exists());
    finish_check(&mut tool, &ctx);

    // Enable's click starts a check of what it changed, which greys Enable.
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    let nodes = click_labeled(&mut window, &nodes, "Enable", &mut tool, &ctx);
    assert!(!root.join("exports/a Midcup Off/NO_USE").exists());
    assert!(button(&nodes, "Enable").is_disabled(), "its own check");
    finish_check(&mut tool, &ctx);
}

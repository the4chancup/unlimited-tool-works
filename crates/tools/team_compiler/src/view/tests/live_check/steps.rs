//! What the grid shows while a check goes, step by step. Where a scene holds a folder export and
//! a `.7z` of different teams, the steps have one order: the first, the shallow checks', the
//! folder's, the archive's.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::check::live::DEEP_CHECKED;

/// The scenes' folder export, `/a/`'s.
const FOLDER: &str = "a Midcup Cup";

/// The scenes' `.7z`, `/co/`'s.
const ARCHIVE: &str = "co Midcup Map.7z";

/// The archive fixture whose player folder is numbered, with no roster file.
const TRACER: &str = "egg Midcup Tracer.7z";

/// A sandbox whose exports are `exports` alone, each an archive fixture and the name it takes.
/// Its list holds the teams `/a/`, `/co/` and `/egg/`.
fn archives(test: &str, exports: &[(&str, &str)]) -> ScratchFolder {
    let temp = sandbox(test);
    let root = temp.path();
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    list_teams(root);
    for (fixture, name) in exports {
        add_archive(root, fixture, name);
    }
    temp
}

/// A sandbox whose exports are `FOLDER` and `ARCHIVE` alone, both teams on its list.
fn folder_and_archive(test: &str) -> ScratchFolder {
    let temp = archives(test, &[(TRACER, ARCHIVE)]);
    add_rostered(temp.path(), FOLDER);
    temp
}

/// Puts another archive in the place of `root`'s `ARCHIVE`.
fn replace_archive(root: &Path) {
    add_archive(root, "co Midcup Spring.7z", ARCHIVE);
}

/// The next step's frame.
fn step_frame(window: &mut Headless, tool: &mut Tool, ctx: &ToolContext) -> Vec<accesskit::Node> {
    next_step(tool, ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1
}

/// The cells of `row`, a row with cells, its label's first.
fn cells(row: &Row) -> Vec<&Cell> {
    let RowBody::Lines(lines) = &row.body else {
        panic!("{} has a message in place of its cells", row.key);
    };
    let positions = lines.iter().flat_map(|line| line.groups.iter().flatten());
    let cells = positions.filter_map(|position| match position {
        Position::Cell(cell) => Some(&**cell),
        Position::Empty | Position::EmptyWide => None,
    });
    let cells: Vec<&Cell> = std::iter::once(&row.label).chain(cells).collect();
    assert!(cells.len() > 1, "{} has no cells", row.key);
    cells
}

/// The state every cell of `row` shows, its label's included.
fn state(row: &Row) -> CellState {
    let state = row.label.state;
    for cell in cells(row) {
        assert_eq!(cell.state, state, "{}: {}", row.key, cell.text);
    }
    state
}

/// The codes of the findings on `row`'s cells.
fn row_codes(row: &Row) -> Vec<&str> {
    cells(row).into_iter().flat_map(codes).collect()
}

/// A window's first check of the exports `temp` holds, started and none of its steps taken.
fn started(temp: &ScratchFolder) -> (ToolContext, Tool, Headless) {
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    (ctx, tool, window)
}

// TC-GUI-04
#[test]
fn every_export_is_a_row_at_once_and_takes_its_cells_once_it_is_checked() {
    let temp = folder_and_archive("view_steps_every_row");
    let last = TRACER;
    add_archive(temp.path(), last, last);
    let (ctx, mut tool, mut window) = started(&temp);
    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), [FOLDER, ARCHIVE, last]);
    for (key, label, id) in [
        (FOLDER, "/a/", "702"),
        (ARCHIVE, "/co/", "714"),
        (last, "/egg/", "792"),
    ] {
        let row = keyed(tool.rows(), key);
        assert_eq!(row.label.text, label);
        assert_eq!(row.label.place, key, "the file its detail window names");
        assert_eq!(row.id, Some(IdCell::Known(id.to_owned())));
        assert!(!has_cells(row), "{label}");
        assert!(drawn_as_checked(&window, &nodes, label), "{label}");
    }

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    for (key, label) in [(ARCHIVE, "/co/"), (last, "/egg/")] {
        let row = keyed(tool.rows(), key);
        assert!(player(row, 5).is_some(), "{label}");
        assert_eq!(state(row), CellState::PartialOk);
        assert!(!drawn_as_checked(&window, &nodes, label), "{label}");
    }
    assert!(!has_cells(keyed(tool.rows(), FOLDER)));
    assert!(drawn_as_checked(&window, &nodes, "/a/"), "to come");

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert!(player(keyed(tool.rows(), FOLDER), 1).is_some());
    assert!(!drawn_as_checked(&window, &nodes, "/a/"), "checked");
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::PartialOk);
    assert!(!drawn_as_checked(&window, &nodes, "/co/"), "still blue");

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::FullOk);
    assert!(!drawn_as_checked(&window, &nodes, "/co/"), "checked too");
    let other = state(keyed(tool.rows(), last));
    assert_eq!(other, CellState::PartialOk, "one `.7z` at a time");
    assert!(!drawn_as_checked(&window, &nodes, "/egg/"), "still blue");

    step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), last)), CellState::FullOk);
    finish_check(&mut tool, &ctx);
}

// The archive comes first in the folder, so one that took its turn with the folder export, on
// the one thread both would share, would be read before it.
// TC-GUI-04
#[test]
fn with_threads_at_one_a_folder_export_is_still_read_before_an_archive() {
    let (archive, folder) = ("a Midcup Map.7z", "co Midcup Cup");
    let temp = archives("view_steps_one_thread", &[(TRACER, archive)]);
    add_rostered(temp.path(), folder);
    let ctx = tool_context(temp.path(), "thread_count = 1\n");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    for _ in 0..3 {
        next_step(&mut tool, &ctx);
    }
    assert!(deep_checked(keyed(tool.rows(), folder)));
    assert!(!deep_checked(keyed(tool.rows(), archive)), "to come");
    next_step(&mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), archive)));
    finish_check(&mut tool, &ctx);
}

// The archive's packed data is damaged, so whatever reads a file of it fails.
// TC-GUI-04
#[test]
fn an_archive_s_first_cells_come_from_its_entry_table_with_nothing_unpacked() {
    let temp = archives("view_steps_damaged", &[(TRACER, ARCHIVE)]);
    let path = temp.path().join("exports").join(ARCHIVE);
    let mut bytes = fs::read(&path).unwrap();
    bytes[1000..2000].fill(0);
    fs::write(&path, bytes).unwrap();
    let (ctx, mut tool, _window) = started(&temp);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), ARCHIVE);
    assert_eq!(state(row), CellState::PartialOk);
    assert_eq!(row_codes(row), ["export_identified"]);

    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), ARCHIVE);
    assert!(row_codes(row).contains(&"source_read_failed"), "premise");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn a_shallow_check_reports_what_the_names_show_and_nothing_of_a_file_s_text() {
    let temp = archives("view_steps_names", &[("co Midcup Notes.7z", ARCHIVE)]);
    let (ctx, mut tool, _window) = started(&temp);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), ARCHIVE);
    assert_eq!(state(row), CellState::PartialOk);
    assert_eq!(row.label.outline, Some(Outline::Warning));
    assert!(codes(&row.label).contains(&"root_file_unexpected"));
    let of_the_notes = |row: &Row| -> Vec<String> {
        let messages = cells(row).into_iter().flat_map(|cell| &cell.messages);
        messages
            .filter(|message| {
                matches!(&message.scope, Scope::File { path, .. } if path.as_str() == "notes.txt")
            })
            .map(|message| message.code.code.to_string())
            .collect()
    };
    assert_eq!(of_the_notes(row), Vec::<String>::new());

    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), ARCHIVE);
    assert_eq!(of_the_notes(row), ["notes_found"], "premise: it holds text");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn an_archive_of_an_unknown_team_is_blocked_before_its_deep_check() {
    let unknown = "v Midcup Map.7z";
    let temp = archives(
        "view_steps_unknown_team",
        &[(TRACER, ARCHIVE), (TRACER, unknown)],
    );
    let (ctx, mut tool, _window) = started(&temp);
    tool.detail.picks.toggle_column();
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), unknown);
    assert_eq!(row.label.state, CellState::PartialOk, "not deep-checked");
    assert_eq!(codes(&row.label), ["team_name_unknown"]);
    assert_eq!(player(row, 5).unwrap().state, CellState::Blocked);
    assert_eq!(row.tick, None, "a compile skips it, so it has no box");
    let known = keyed(tool.rows(), ARCHIVE);
    assert_eq!(state(known), CellState::PartialOk);
    assert_eq!(known.tick, Some(true));
    finish_check(&mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), unknown)));

    tool.start_check(&ctx, Reach::Every);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let row = keyed(tool.rows(), unknown);
    assert_eq!(row.label.state, CellState::FullOk, "its deep check's row");
    assert_eq!(player(row, 5).unwrap().state, CellState::Blocked);
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn an_archive_with_a_roster_file_has_no_cells_until_its_deep_check() {
    let temp = archives(
        "view_steps_roster",
        &[("co Midcup Spring.7z", ARCHIVE), (TRACER, TRACER)],
    );
    let (ctx, mut tool, mut window) = started(&temp);
    next_step(&mut tool, &ctx);
    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), TRACER)), CellState::PartialOk);
    assert!(!has_cells(keyed(tool.rows(), ARCHIVE)));
    assert!(drawn_as_checked(&window, &nodes, "/co/"));

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), ARCHIVE)));
    assert!(!drawn_as_checked(&window, &nodes, "/co/"));
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn an_archive_checked_again_keeps_its_deep_check_s_cells_until_the_next_one() {
    let temp = folder_and_archive("view_steps_deep_row_stays");
    let (ctx, mut tool, mut window) = started(&temp);
    finish_check(&mut tool, &ctx);
    tool.start_check(&ctx, Reach::Every);
    for step in ["first", "the shallow checks'", "the folder's"] {
        let nodes = step_frame(&mut window, &mut tool, &ctx);
        let row = keyed(tool.rows(), ARCHIVE);
        assert_eq!(state(row), CellState::FullOk, "step: {step}");
        assert!(drawn_as_checked(&window, &nodes, "/co/"), "step: {step}");
        let laid_out = tool.live_check.layouts().contains_key(ARCHIVE);
        assert!(laid_out, "step: {step}");
    }
    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::FullOk);
    assert!(!drawn_as_checked(&window, &nodes, "/co/"), "checked again");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn a_check_replaced_after_its_shallow_step_leaves_the_blue_cells_to_the_next_one() {
    let temp = archives("view_steps_replaced_shallow", &[(TRACER, ARCHIVE)]);
    let (ctx, mut tool, mut window) = started(&temp);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    tool.start_check(&ctx, Reach::Changed);
    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::PartialOk);
    assert!(!drawn_as_checked(&window, &nodes, "/co/"));
    assert!(tool.live_check.layouts().contains_key(ARCHIVE));

    finish_check(&mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::FullOk);
}

// TC-GUI-04
#[test]
fn a_disabled_archive_does_not_wait_for_another_s_deep_check() {
    // Another team's, then one of the other's own team.
    for disabled in ["egg Midcup Map.7z", "co Midcup Disabled.7z"] {
        let temp = archives(
            "view_steps_disabled",
            &[(TRACER, ARCHIVE), ("co Midcup Disabled.7z", disabled)],
        );
        let (ctx, mut tool, _window) = started(&temp);
        next_step(&mut tool, &ctx);
        next_step(&mut tool, &ctx);
        assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::PartialOk);
        let row = keyed(tool.rows(), disabled);
        assert!(!has_cells(row), "nothing to show: {disabled}");

        next_step(&mut tool, &ctx);
        let row = keyed(tool.rows(), disabled);
        assert!(row.off, "{disabled}");
        assert_eq!(player(row, 5).unwrap().state, CellState::Blocked);
        let other = state(keyed(tool.rows(), ARCHIVE));
        assert_eq!(other, CellState::PartialOk, "its turn to come: {disabled}");
        finish_check(&mut tool, &ctx);
        assert!(deep_checked(keyed(tool.rows(), ARCHIVE)));
    }
}

// TC-GUI-06
#[test]
fn a_changed_export_s_old_row_stands_until_the_export_is_read() {
    let temp = folder_and_archive("view_steps_old_row");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let old = keyed(tool.rows(), ARCHIVE).clone();
    assert!(has_cells(&old), "premise");
    replace_archive(temp.path());
    tool.start_check(&ctx, Reach::Changed);

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    // Not `assert_eq!`, which would print two whole rows.
    assert!(*keyed(tool.rows(), ARCHIVE) == old, "the old row");
    assert!(tool.live_check.layouts().contains_key(ARCHIVE));
    assert!(drawn_as_checked(&window, &nodes, "/co/"));
    assert!(!drawn_as_checked(&window, &nodes, "/a/"));

    next_step(&mut tool, &ctx);
    assert!(*keyed(tool.rows(), ARCHIVE) != old, "read again");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-05
#[test]
fn a_gone_export_s_row_leaves_before_the_others_are_read() {
    let temp = folder_and_archive("view_steps_gone_row");
    let root = temp.path();
    let gone = "egg Midcup Tracer";
    add_rostered(root, gone);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    assert_eq!(shown_exports(&mut tool), [FOLDER, ARCHIVE, gone], "premise");
    let old = keyed(tool.rows(), ARCHIVE).clone();
    fs::remove_dir_all(root.join("exports").join(gone)).unwrap();
    replace_archive(root);
    tool.start_check(&ctx, Reach::Changed);

    next_step(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), [FOLDER, ARCHIVE]);
    assert!(*keyed(tool.rows(), ARCHIVE) == old, "premise: not read yet");
    finish_check(&mut tool, &ctx);
}

// The check's thread asks for a frame at each step it sends, and waits there once the shallow
// checks are sent: before the first archive's turn, as while it unpacks a large one.
// TC-GUI-12
#[test]
fn a_compile_started_before_an_archive_s_turn_leaves_the_archive_to_the_check_after_it() {
    let temp = archives("view_steps_let_go", &[(TRACER, ARCHIVE), (TRACER, TRACER)]);
    let exports = temp.path().join("exports");
    let ctx = tool_context(temp.path(), "");
    let (sent, waiting) = unbounded();
    let (release, until) = unbounded::<()>();
    let steps = AtomicUsize::new(0);
    ctx.set_wake(move |_| {
        if steps.fetch_add(1, Ordering::SeqCst) == 1 {
            sent.send(()).unwrap();
            until.recv().unwrap();
        }
    });
    let read = || {
        let checked = DEEP_CHECKED.lock().unwrap();
        let here = checked.iter().filter(|path| path.starts_with(&exports));
        here.map(|path| path.file_name().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let mut tool = tool_without_edit_search();
    tool.start_check(&ctx, Reach::Every);
    waiting.recv_timeout(Duration::from_secs(120)).unwrap();
    assert!(read().is_empty(), "premise: no archive's turn yet");
    tool.start(&ctx, a_compile());
    release.send(()).unwrap();
    poll_until_done(|| !tool.live_check.has_ended());
    assert_eq!(read(), [ARCHIVE], "the one whose turn had come");

    finish_run_and_check(&mut tool, &ctx);
    assert_eq!(read(), [ARCHIVE, ARCHIVE, TRACER], "every one, after it");
    assert!(deep_checked(keyed(tool.live_check.rows(), TRACER)));
}

/// The window's first check of `folder_and_archive`'s exports, stopped where `FOLDER` is read
/// and `ARCHIVE` is not; `FOLDER`'s roster is then broken unseen.
fn stopped_after_the_folder(test: &str) -> (ScratchFolder, ToolContext, Tool) {
    let temp = folder_and_archive(test);
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    for _ in 0..3 {
        next_step(&mut tool, &ctx);
    }
    assert!(has_cells(keyed(tool.rows(), FOLDER)), "premise");
    assert!(!deep_checked(keyed(tool.rows(), ARCHIVE)), "premise");
    break_unseen(temp.path(), FOLDER);
    (temp, ctx, tool)
}

// TC-GUI-06
#[test]
fn a_check_that_replaces_another_keeps_the_rows_it_handed_over_and_reads_the_rest() {
    let (_temp, ctx, mut tool) = stopped_after_the_folder("view_steps_replaced");
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), ARCHIVE)), "read at last");
    assert!(has_cells(keyed(tool.rows(), FOLDER)), "its row stays");
    assert!(!line_unreadable(&mut tool, "/a/"), "not read again");
}

// TC-GUI-06
#[test]
fn a_changed_setting_has_every_export_read_though_a_check_had_read_some() {
    let (_temp, ctx, mut tool) = stopped_after_the_folder("view_steps_replaced_setting");
    change_a_setting(&ctx);
    tool.recheck_settings(&ctx);
    finish_check(&mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), ARCHIVE)), "read at last");
    assert!(line_unreadable(&mut tool, "/a/"), "read again");
}

// TC-GUI-04
#[test]
fn the_exports_of_one_team_take_their_results_together() {
    let temp = sandbox("view_steps_team");
    let root = temp.path();
    list_teams(root);
    let folder = "co Midcup Cup";
    add_rostered(root, folder);
    add_archive(root, "egg Midcup Tracer.7z", ARCHIVE);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    for _ in 0..3 {
        next_step(&mut tool, &ctx);
    }
    let read = |tool: &mut Tool, name: &str| deep_checked(keyed(tool.rows(), name));
    assert!(read(&mut tool, "egg Midcup Tracer"));
    assert!(!read(&mut tool, folder), "waits for the archive");

    next_step(&mut tool, &ctx);
    for name in [folder, ARCHIVE] {
        assert!(read(&mut tool, name), "{name}");
        let found = codes(&keyed(tool.rows(), name).label).contains(&"duplicate_aesthetics_export");
        assert!(found, "{name}: the clash");
    }
    finish_check(&mut tool, &ctx);
}

// TC-GUI-04
#[test]
fn a_zip_export_is_checked_with_the_folders_and_has_no_shallow_check() {
    // Its name comes after the archive's: one that took a turn would have it second.
    let zip = "egg Midcup Tracer.zip";
    let temp = archives("view_steps_zip", &[(zip, zip), (TRACER, ARCHIVE)]);
    let (ctx, mut tool, _window) = started(&temp);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::PartialOk);
    assert!(!has_cells(keyed(tool.rows(), zip)));

    next_step(&mut tool, &ctx);
    assert!(deep_checked(keyed(tool.rows(), zip)));
    assert_eq!(state(keyed(tool.rows(), ARCHIVE)), CellState::PartialOk);
    finish_check(&mut tool, &ctx);
}

// Its size in the game too is known only from its deep check.
// TC-GUI-04, TC-GUI-05, TC-GUI-29
#[test]
fn an_archive_copied_in_shows_its_shallow_check_first() {
    let temp = archives("view_steps_copied_in", &[]);
    add_rostered(temp.path(), FOLDER);
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    add_archive(temp.path(), TRACER, ARCHIVE);
    tool.start_check(&ctx, Reach::Changed);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let measured_in_game = |row: &Row| row.label.size.map(|size| size.vram.is_some());
    let row = keyed(tool.rows(), ARCHIVE);
    assert_eq!(state(row), CellState::PartialOk);
    assert_eq!(measured_in_game(row), Some(false));
    finish_check(&mut tool, &ctx);
    let row = keyed(tool.rows(), ARCHIVE);
    assert!(deep_checked(row));
    assert_eq!(measured_in_game(row), Some(true));
}

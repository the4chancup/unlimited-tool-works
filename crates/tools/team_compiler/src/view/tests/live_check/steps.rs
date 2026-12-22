//! What the grid shows while a check goes, step by step. The scenes hold a folder export and a
//! `.7z`, since the folder's step always comes first, and one of them a second `.7z`.

use super::*;

/// The scenes' folder export, `/a/`'s.
const FOLDER: &str = "a Midcup Cup";

/// The scenes' `.7z`, `/co/`'s.
const ARCHIVE: &str = "co Midcup Map.7z";

/// A sandbox whose exports are `FOLDER` and `ARCHIVE` alone, both teams on its list.
fn folder_and_archive(test: &str) -> ScratchFolder {
    let temp = sandbox(test);
    let root = temp.path();
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    list_teams(root);
    add_rostered(root, FOLDER);
    add_archive(root, "egg Midcup Tracer.7z", ARCHIVE);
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

// TC-GUI-04
#[test]
fn every_export_is_a_row_at_once_and_takes_its_cells_once_it_is_checked() {
    let temp = folder_and_archive("view_steps_every_row");
    let last = "egg Midcup Tracer.7z";
    add_archive(temp.path(), last, last);
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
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
    assert!(player(keyed(tool.rows(), FOLDER), 1).is_some());
    assert!(!drawn_as_checked(&window, &nodes, "/a/"), "checked");
    assert!(!has_cells(keyed(tool.rows(), ARCHIVE)));
    assert!(
        drawn_as_checked(&window, &nodes, "/co/"),
        "its turn to come"
    );

    let nodes = step_frame(&mut window, &mut tool, &ctx);
    assert!(player(keyed(tool.rows(), ARCHIVE), 5).is_some());
    assert!(!drawn_as_checked(&window, &nodes, "/co/"), "checked too");
    assert!(!has_cells(keyed(tool.rows(), last)), "one `.7z` at a time");

    step_frame(&mut window, &mut tool, &ctx);
    assert!(player(keyed(tool.rows(), last), 5).is_some());
    finish_check(&mut tool, &ctx);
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

/// The window's first check of `folder_and_archive`'s exports, stopped where `FOLDER` is read
/// and `ARCHIVE` is not; `FOLDER`'s roster is then broken unseen.
fn stopped_after_the_folder(test: &str) -> (ScratchFolder, ToolContext, Tool) {
    let temp = folder_and_archive(test);
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    assert!(has_cells(keyed(tool.rows(), FOLDER)), "premise");
    assert!(!has_cells(keyed(tool.rows(), ARCHIVE)), "premise");
    break_unseen(temp.path(), FOLDER);
    (temp, ctx, tool)
}

// TC-GUI-06
#[test]
fn a_check_that_replaces_another_keeps_the_rows_it_handed_over_and_reads_the_rest() {
    let (_temp, ctx, mut tool) = stopped_after_the_folder("view_steps_replaced");
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert!(has_cells(keyed(tool.rows(), ARCHIVE)), "read at last");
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
    assert!(has_cells(keyed(tool.rows(), ARCHIVE)), "read at last");
    assert!(line_unreadable(&mut tool, "/a/"), "read again");
}

// TC-GUI-06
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
    next_step(&mut tool, &ctx);
    next_step(&mut tool, &ctx);
    let read = |tool: &mut Tool, name: &str| has_cells(keyed(tool.rows(), name));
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

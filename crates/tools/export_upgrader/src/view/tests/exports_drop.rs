//! The old exports dropped on the window: what is copied into `old_exports`, what is refused,
//! and what the box, the strip, the notices and the log say of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::unbounded;
use egui::accesskit;
use export_grid::RowBody;
use pes_version::PesVersion;
use studio_core::{AppPaths, NoticeKind, ShellRequest, ToolContext};

use super::{
    Window, at_export, button, clean_old_export, dashed_frame, draw_empty, game_save, labeled,
    old_export, open, painted, read_to_end, released_run, replace_save, scripted_run, tick,
    tick_until_done, tree, wait_until, written,
};
use crate::gui_run::watch_folder;

/// The old exports of /co/ dropped in these tests, a folder and an archive. Their names differ,
/// or the archive would be skipped for the folder.
const FOLDER: &str = "co Spring";
const SEVEN_Z: &str = "co Winter.7z";
/// The old export the filled folder starts with.
const LISTED: &str = "co Summer";

const EMPTY: &str = "No old exports found";

/// A file or a folder dropped on the window.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        panic!("a dropped export is copied from its path")
    }
}

/// A window not drawn yet: a save to read the exports with, no `old_exports`, and beside it a
/// `desk` with the exports to drop.
fn unopened(test: &str) -> Window {
    let w = open(test, PesVersion::Pes21);
    game_save(&w.documents, PesVersion::Pes21, None);
    old_export(&w, FOLDER);
    fs::rename(w.root.join("old_exports"), desk(&w)).unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    fs::copy(fixtures.join("co Spring.7z"), desk(&w).join(SEVEN_Z)).unwrap();
    w
}

/// `unopened`, then drawn over an `old_exports` that is empty, or holds `LISTED` when `filled`,
/// its read done.
fn opened(test: &str, filled: bool) -> Window {
    let mut w = unopened(test);
    fs::create_dir(old_exports(&w)).unwrap();
    if filled {
        clean_old_export(&w, LISTED);
    }
    draw_empty(&mut w);
    read_to_end(&mut w);
    w
}

fn desk(w: &Window) -> PathBuf {
    w.root.join("desk")
}

fn old_exports(w: &Window) -> PathBuf {
    w.root.join("old_exports")
}

/// The frame `paths` are dropped in.
fn drop_paths(w: &mut Window, paths: &[PathBuf]) -> Vec<accesskit::Node> {
    w.window.dropped = paths
        .iter()
        .map(|path| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle)
        .collect();
    draw_empty(w)
}

/// `drop_paths` for the desk's `names`.
fn drop_from_desk(w: &mut Window, names: &[&str]) -> Vec<accesskit::Node> {
    let paths: Vec<PathBuf> = names.iter().map(|name| desk(w).join(name)).collect();
    drop_paths(w, &paths)
}

/// Ticks the tool until the shell has been asked for one more notice: its kind and its text.
fn notice(w: &mut Window) -> (NoticeKind, String) {
    let mut shown = None;
    wait_until("no notice", || {
        tick(w);
        shown = w.requests.try_iter().find_map(|request| match request {
            ShellRequest::Notify(notice) => Some(notice),
            _ => None,
        });
        shown.is_some()
    });
    let notice = shown.expect("the wait ends on a notice");
    assert_eq!(notice.action, None, "{}", notice.text);
    (notice.kind, notice.text)
}

fn copied(name: &str) -> (NoticeKind, String) {
    let text = format!("{name} copied into the old_exports folder");
    (NoticeKind::Success, text)
}

fn warning(text: &str) -> (NoticeKind, String) {
    (NoticeKind::Warning, text.to_owned())
}

/// The log's lines after the read's.
fn lines_after_the_read(w: &Window) -> Vec<String> {
    let lines = w.tool.lines[w.tool.read_len..].iter();
    lines.map(studio_core::LogLine::text).collect()
}

/// Whether the last frame painted a text that starts with `start`.
fn shows(w: &Window, start: &str) -> bool {
    painted(w).iter().any(|text| text.starts_with(start))
}

/// Draws and ticks until the watch has had `names`, and nothing else, listed and read: each a
/// row of cells.
fn read_by_the_watch(w: &mut Window, names: &[&str]) {
    wait_until("the exports dropped were not listed and read", || {
        draw_empty(w);
        tick(w);
        let rows = w.tool.reads.rows().iter();
        !w.tool.reads.is_running() && rows.map(|row| row.key.as_str()).eq(names.iter().copied())
    });
    for row in w.tool.reads.rows() {
        let read = matches!(&row.body, RowBody::Lines(lines) if !lines.is_empty());
        assert!(read, "{}: read", row.key);
    }
}

// EU-GUI-09
#[test]
fn an_empty_folder_shows_its_path_and_the_drops_invitation() {
    let w = opened("drop_empty_box", false);
    let path = old_exports(&w).display().to_string();
    let invitation = "Drop an old export here: a folder, a .zip or a .7z.";
    for text in [EMPTY, path.as_str(), invitation] {
        assert!(painted(&w).iter().any(|run| run == text), "{text}");
    }
}

// EU-GUI-09
#[test]
fn exports_dropped_on_the_empty_box_are_copied_listed_and_read() {
    let mut w = unopened("drop_on_empty_box");
    w.tool.make_watch = watch_folder;
    fs::create_dir(old_exports(&w)).unwrap();
    draw_empty(&mut w);
    assert!(shows(&w, EMPTY), "premise");
    let dropped = tree(&desk(&w));

    drop_from_desk(&mut w, &[FOLDER, SEVEN_Z]);
    for name in [FOLDER, SEVEN_Z] {
        let line = format!("Copying {name}…");
        assert!(painted(&w).contains(&line), "{line}");
        assert_eq!(notice(&mut w), copied(name));
        draw_empty(&mut w);
    }
    assert!(!shows(&w, "Copying"), "the strip after");
    assert_eq!(tree(&desk(&w)), dropped, "the originals");
    assert_eq!(tree(&old_exports(&w)), dropped, "the copies");

    read_by_the_watch(&mut w, &[FOLDER, SEVEN_Z]);
    draw_empty(&mut w);
    assert!(!shows(&w, EMPTY), "the grid took the box's place");
}

// EU-GUI-09
#[test]
fn a_missing_old_exports_is_created_for_an_export_dropped() {
    let mut w = unopened("drop_folder_missing");
    w.tool.make_watch = watch_folder;
    draw_empty(&mut w);
    let notes = desk(&w).join("notes.txt");
    fs::write(&notes, "a note").unwrap();
    drop_paths(&mut w, &[notes]);
    assert!(!old_exports(&w).exists(), "no export was dropped");
    assert_eq!(notice(&mut w).0, NoticeKind::Warning);

    drop_from_desk(&mut w, &[FOLDER]);
    assert!(w.tool.watch.is_some(), "listed again, under a watch");
    assert_eq!(notice(&mut w), copied(FOLDER));
    let copy = tree(&old_exports(&w).join(FOLDER));
    assert_eq!(copy, tree(&desk(&w).join(FOLDER)));
    read_by_the_watch(&mut w, &[FOLDER]);
}

// EU-GUI-09
#[test]
fn an_old_exports_that_cannot_be_created_fails_the_drop_with_the_systems_reason() {
    let mut w = unopened("drop_folder_refused");
    // A file stands where the program's folder should be.
    let exe_dir = w.root.join("UTW");
    fs::write(&exe_dir, "a file").unwrap();
    let (events, _) = unbounded();
    let (requests, received) = unbounded();
    let paths = AppPaths {
        exe_dir: exe_dir.clone(),
        data_dir: None,
    };
    w.ctx = ToolContext::new(Arc::clone(&w.settings), paths, events, requests);
    w.requests = received;
    draw_empty(&mut w);

    drop_from_desk(&mut w, &[FOLDER]);
    let reason = fs::create_dir_all(exe_dir.join("old_exports")).unwrap_err();
    let text = format!("co Spring not copied: {reason}");
    assert_eq!(notice(&mut w), (NoticeKind::Error, text.clone()));
    assert_eq!(lines_after_the_read(&w), [format!("Error - {text}")]);
    draw_empty(&mut w);
    assert!(!shows(&w, "Copying"), "no copy goes on");
}

// EU-GUI-09
#[test]
fn an_export_dropped_on_a_filled_list_is_copied() {
    let mut w = opened("drop_on_list", true);
    assert!(!shows(&w, EMPTY), "premise");
    drop_from_desk(&mut w, &[FOLDER]);
    assert_eq!(notice(&mut w), copied(FOLDER));
    let copy = tree(&old_exports(&w).join(FOLDER));
    assert_eq!(copy, tree(&desk(&w).join(FOLDER)));
    assert!(old_exports(&w).join(LISTED).is_dir(), "beside the other");
}

// EU-GUI-09
#[test]
fn a_name_old_exports_holds_is_refused() {
    let mut w = unopened("drop_name_taken");
    clean_old_export(&w, FOLDER);
    fs::write(old_exports(&w).join(SEVEN_Z), b"ours").unwrap();
    draw_empty(&mut w);
    read_to_end(&mut w);
    let before = tree(&old_exports(&w));
    assert_ne!(before, tree(&desk(&w)), "premise");
    // A run that wrote an export leaves its line after the read's.
    let events = vec![at_export(0, written())];
    let (release_run, _) = scripted_run(&mut w, &[FOLDER], events, Vec::new());
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let of_run = lines_after_the_read(&w);
    assert!(!of_run.is_empty() && w.tool.read_len > 0, "premise");
    // The run's own notice.
    w.requests.try_iter().for_each(drop);

    drop_from_desk(&mut w, &[FOLDER, SEVEN_Z]);
    let refusals = [FOLDER, SEVEN_Z]
        .map(|name| format!("{name} is already in the old_exports folder: nothing copied"));
    for refusal in &refusals {
        assert_eq!(notice(&mut w), warning(refusal));
    }
    assert_eq!(tree(&old_exports(&w)), before);
    let logged = [
        of_run,
        refusals.map(|text| format!("Error - {text}")).into(),
    ]
    .concat();
    assert_eq!(lines_after_the_read(&w), logged);

    let read = w.tool.read_len;
    replace_save(&mut w, "");
    read_to_end(&mut w);
    assert_ne!(w.tool.read_len, read, "premise: the read changed its lines");
    assert_eq!(lines_after_the_read(&w), logged, "after another read");
}

// EU-GUI-09
#[test]
fn only_a_folder_or_an_archive_in_any_letter_case_is_taken() {
    let mut w = opened("drop_refused", false);
    let notes = desk(&w).join("notes.txt");
    fs::write(&notes, "a note").unwrap();
    let capitals = "co Winter.7Z";
    fs::rename(desk(&w).join(SEVEN_Z), desk(&w).join(capitals)).unwrap();
    let paths = [notes, w.root.clone(), desk(&w).join(capitals)];
    drop_paths(&mut w, &paths);
    let refusals = [
        "notes.txt not copied: an export is a folder, a .zip or a .7z",
        "drop_refused not copied: the old_exports folder is inside it",
    ];
    for refusal in refusals {
        assert_eq!(notice(&mut w), warning(refusal));
    }
    assert_eq!(notice(&mut w), copied(capitals));
    let there: Vec<String> = tree(&old_exports(&w))
        .into_iter()
        .map(|file| file.0)
        .collect();
    assert_eq!(there, [capitals]);
    let logged = refusals.map(|text| format!("Error - {text}"));
    assert_eq!(lines_after_the_read(&w), logged);
}

// EU-GUI-09
#[test]
fn a_copys_end_shows_while_an_upgrade_runs() {
    let mut w = opened("drop_during_run", true);
    let release_run = released_run(&mut w);
    drop_from_desk(&mut w, &[FOLDER]);
    assert_eq!(notice(&mut w), copied(FOLDER));
    assert!(w.tool.run.is_some(), "the upgrade still runs");
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
}

// EU-GUI-09
#[test]
fn the_strip_names_the_export_being_copied_unless_an_upgrade_runs() {
    let mut w = opened("drop_strip", true);
    draw_empty(&mut w);
    assert!(shows(&w, "1 old export"), "premise");
    drop_from_desk(&mut w, &[FOLDER]);
    assert!(shows(&w, "Copying co Spring…"), "before a run");
    assert!(!shows(&w, "1 old export"), "the counts");
    assert_eq!(notice(&mut w), copied(FOLDER));

    let release_run = released_run(&mut w);
    drop_from_desk(&mut w, &[SEVEN_Z]);
    assert!(shows(&w, "Upgrading · "), "the upgrade's own line");
    assert!(!shows(&w, "Copying"), "beside the upgrade's line");
    assert_eq!(notice(&mut w), copied(SEVEN_Z));
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    // The run's own notice.
    w.requests.try_iter().for_each(drop);

    draw_empty(&mut w);
    assert!(shows(&w, "Upgrade finished in "), "premise");
    drop_from_desk(&mut w, &[SEVEN_Z]);
    assert!(shows(&w, "Copying co Winter.7z…"), "after a run");
    assert!(!shows(&w, "Upgrade finished in "), "the last run's line");
    assert_eq!(notice(&mut w).0, NoticeKind::Warning);
    draw_empty(&mut w);
    assert!(shows(&w, "Upgrade finished in "), "back after the copy");
}

// With no watch over the folder, as here, only the copy itself holds the button.
// EU-GUI-16
#[test]
fn upgrade_waits_for_a_dropped_exports_copy() {
    let mut w = opened("drop_holds_upgrade", true);
    assert_eq!(w.tool.upgrade_off(), None, "premise");
    drop_from_desk(&mut w, &[SEVEN_Z]);
    let reason = "Waiting for the old exports to be read";
    assert_eq!(w.tool.upgrade_off(), Some(reason));
    assert_eq!(notice(&mut w), copied(SEVEN_Z));
    assert_eq!(w.tool.upgrade_off(), None, "after the copy");
}

/// The edge of what is outlined for a drop: the lines the last frame drew in the outline's
/// stroke.
pub(super) fn outline(w: &Window) -> Option<egui::Rect> {
    let color = w.window.ctx.global_style().visuals.selection.stroke.color;
    let stroke = egui::Stroke::new(2.0, color);
    let shapes = w.window.shapes.iter();
    shapes
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s } if *s == stroke => {
                Some(egui::Rect::from_two_pos(points[0], points[1]))
            }
            _ => None,
        })
        .reduce(egui::Rect::union)
}

/// The top and the bottom of `node`.
fn top_and_bottom(node: &accesskit::Node) -> [f32; 2] {
    let bounds = node.bounds().expect("a drawn node has bounds");
    [bounds.y0 as f32, bounds.y1 as f32]
}

/// Drags files over the window for one frame: the outline's edge and the frame's nodes.
fn hover(w: &mut Window) -> (egui::Rect, Vec<accesskit::Node>) {
    draw_empty(w);
    assert_eq!(outline(w), None, "premise");
    w.window.hovered = vec![egui::HoveredFile::default()];
    let nodes = draw_empty(w);
    let edge = outline(w).expect("an outline");
    // 4 points inside the area, and `dashed_rect` draws half a point further in.
    assert_eq!([edge.left(), edge.right()], [4.5, 1219.5]);
    let [toolbar, _] = top_and_bottom(button(&nodes, "Upgrade"));
    let above = toolbar - edge.bottom();
    assert!((0.0..40.0).contains(&above), "down to the toolbar: {above}");
    let [_, arguments] = top_and_bottom(labeled(&nodes, "Save"));
    assert!(edge.top() > arguments, "under the arguments");
    w.window.hovered.clear();
    (edge, nodes)
}

// EU-GUI-09
#[test]
fn the_lists_area_is_outlined_while_files_are_dragged_over_the_window() {
    let mut w = opened("drop_hover_list", true);
    let (edge, nodes) = hover(&mut w);
    let [_, legend] = top_and_bottom(labeled(&nodes, "Not read yet"));
    assert!(edge.top() > legend, "under the legend");
    let [titles, _] = top_and_bottom(labeled(&nodes, "Export type"));
    assert!(edge.top() < titles, "around the grid");
    draw_empty(&mut w);
    assert_eq!(outline(&w), None, "gone after");

    let mut w = opened("drop_hover_box", false);
    let (edge, _) = hover(&mut w);
    draw_empty(&mut w);
    assert!(edge.contains_rect(dashed_frame(&w)), "around the box");
    assert_eq!(outline(&w), None, "gone after");

    // `old_exports` as a file: the list gives the reason it cannot be read.
    let mut w = unopened("drop_hover_unreadable");
    fs::write(old_exports(&w), b"x").unwrap();
    let (edge, nodes) = hover(&mut w);
    let [title, _] = top_and_bottom(labeled(&nodes, "Old export"));
    assert!(edge.top() < title, "around the reason");
}

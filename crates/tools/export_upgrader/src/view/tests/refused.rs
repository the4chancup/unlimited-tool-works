//! The two exports the window cannot upgrade although nothing in them is wrong: one already in
//! the UTW format, and one whose upgraded folder is already in the exports folder. Each is one
//! message at its row, with the button that resolves it.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use export_grid::{Open, Outline, RowBody, Tone};
use pes_version::PesVersion;
use pipeline::FolderChange;
use studio_core::{LogLine, NoticeKind, ShellRequest};

use super::coverage::pick;
use super::detail::record_opens;
use super::outcome::{colours, label_rects};
use super::{
    Window, asked_frames, button, centre, clean_old_export, click, draw_empty, fills_over,
    grid_row, old_export, open, read_to_end, read_with_a_save, released_run, shown_exports, tick,
    tick_until_done, tooltip_shows, tree, upgrade_to_end, wait_until, write_zip, written_alone,
};
use crate::gui_run::watch_folder;
use crate::test_support::complete_old_with_a_face;

const MOVE: &str = "Move to exports";
const OPEN: &str = "Open the existing folder";
const ALREADY: &str = "The export is already in the UTW format.";

/// The one message `name`'s row shows, with its buttons' labels; `None` for a row of cells.
/// Asserts that it is in the error colour, the row's label outlined Error.
fn message<'a>(w: &'a Window, name: &str) -> Option<(&'a str, Vec<&'static str>)> {
    let row = grid_row(w, name);
    let RowBody::Messages(messages) = &row.body else {
        return None;
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(message.tone, Tone::Error, "{name}");
    assert_eq!(row.label.outline, Some(Outline::Error), "{name}");
    let labels = message.buttons.iter().map(|button| button.label).collect();
    Some((&message.text, labels))
}

/// The log's lines, as the log shows them.
fn log(w: &Window) -> Vec<String> {
    w.tool.lines.iter().map(LogLine::text).collect()
}

/// The notices asked for since the last call: the kind and the text of each.
fn notices(w: &Window) -> Vec<(NoticeKind, String)> {
    let requests = w.requests.try_iter();
    requests
        .filter_map(|request| match request {
            ShellRequest::Notify(notice) => Some((notice.kind, notice.text)),
            _ => None,
        })
        .collect()
}

/// The export the upgrade of `/co/`'s fixture writes put in `old_exports`, as a folder or, when
/// `zipped`, as an archive holding it. Returns its file name.
fn upgraded_export(w: &Window, zipped: bool) -> String {
    old_export(w, "co Spring");
    written_alone(w, "co Spring", None, None);
    let old_exports = w.root.join("old_exports");
    fs::remove_dir_all(old_exports.join("co Spring")).unwrap();
    let name = "co Full Spring";
    let written = w.root.join("alone/co Spring None").join(name);
    assert!(written.join("notes.txt").is_file(), "premise: a Note");
    if !zipped {
        fs::rename(written, old_exports.join(name)).unwrap();
        return name.to_owned();
    }
    let archive = format!("{name}.zip");
    write_zip(&old_exports.join(&archive), tree(&written));
    archive
}

/// Move to exports clicked, on the one row that has it.
fn click_move(w: &mut Window) {
    let nodes = draw_empty(w);
    click(w, button(&nodes, MOVE));
}

// The window under test does not watch the folders: only the click can have them read again.
// EU-GUI-18
#[test]
fn an_export_already_upgraded_moves_to_exports_at_its_button() {
    for (test, zipped) in [("refused_move", false), ("refused_move_zip", true)] {
        let mut w = open(test, PesVersion::Pes21);
        let name = upgraded_export(&w, zipped);
        let export = tree(&w.root.join("old_exports"));
        clean_old_export(&w, "co Winter");
        read_with_a_save(&mut w);
        assert_eq!(message(&w, &name), Some((ALREADY, vec![MOVE])), "{test}");
        assert_eq!(w.tool.reads.ready(), [false, true], "{test}");
        let line = "Error - /co/ - already_upgraded";
        let lines = log(&w);
        let its_lines = lines.iter().filter(|text| text.starts_with(line));
        assert_eq!(its_lines.count(), 1, "{test}: {lines:?}");
        let nodes = draw_empty(&mut w);
        let at = centre(button(&nodes, MOVE));
        let tip = "It needs no upgrade: the Compiler reads it as it is";
        assert!(tooltip_shows(&mut w, at, |text| text == tip), "{test}");

        assert!(!w.root.join("exports").exists(), "premise: {test}");
        click_move(&mut w);
        assert!(tree(&w.root.join("exports")) == export, "{test}: unchanged");
        assert!(!w.root.join("old_exports").join(&name).exists(), "{test}");
        let text = format!("{name} moved into the exports folder");
        assert_eq!(notices(&w), [(NoticeKind::Success, text)], "{test}");
        assert!(w.tool.reads.is_running(), "{test}: read again");
        read_to_end(&mut w);
        assert_eq!(shown_exports(&w), ["co Winter"], "{test}");
        let lines = log(&w);
        let mut about_it = lines
            .iter()
            .filter(|text| text.contains("already_upgraded"));
        assert_eq!(about_it.next(), None, "{test}: its line went with it");
    }
}

// EU-GUI-18
#[test]
fn an_export_whose_name_exports_holds_is_not_moved() {
    for (test, zipped) in [("refused_taken", false), ("refused_taken_zip", true)] {
        let mut w = open(test, PesVersion::Pes21);
        let name = upgraded_export(&w, zipped);
        let taken = w.root.join("exports").join(&name);
        fs::create_dir_all(w.root.join("exports")).unwrap();
        if zipped {
            fs::write(&taken, "another export").unwrap();
        } else {
            fs::create_dir(&taken).unwrap();
            fs::write(taken.join("colors.txt"), "another export").unwrap();
        }
        read_with_a_save(&mut w);
        let trees = |w: &Window| ["old_exports", "exports"].map(|name| tree(&w.root.join(name)));
        let before = trees(&w);

        click_move(&mut w);
        assert!(trees(&w) == before, "{test}: both as before");
        assert!(!w.tool.reads.is_running(), "{test}: nothing to read again");
        let text = format!("{name} is already in the exports folder: not moved");
        let line = format!("Error - {text}");
        assert_eq!(notices(&w), [(NoticeKind::Error, text)], "{test}");
        assert_eq!(log(&w).last(), Some(&line), "{test}");
        assert_eq!(message(&w, &name), Some((ALREADY, vec![MOVE])), "{test}");
    }
}

// EU-GUI-18
#[test]
fn a_move_the_system_refuses_says_its_error() {
    // The exports folder cannot be made; the export is gone since its read.
    for (test, blocked) in [("refused_no_folder", true), ("refused_gone", false)] {
        let mut w = open(test, PesVersion::Pes21);
        let name = upgraded_export(&w, false);
        let (from, folder) = (w.root.join("old_exports").join(&name), "file/exports");
        fs::write(w.root.join("file"), "a file").unwrap();
        if blocked {
            w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from(folder);
        }
        read_with_a_save(&mut w);
        let error = if blocked {
            fs::create_dir_all(w.root.join(folder)).unwrap_err()
        } else {
            fs::remove_dir_all(&from).unwrap();
            fs::rename(&from, w.root.join("nowhere")).unwrap_err()
        };
        click_move(&mut w);
        assert_eq!(from.exists(), blocked, "{test}");
        let text = format!("{name} not moved: {error}");
        assert_eq!(log(&w).last(), Some(&format!("Error - {text}")), "{test}");
        assert_eq!(notices(&w), [(NoticeKind::Error, text)], "{test}");
    }
}

// EU-GUI-04, EU-GUI-18
#[test]
fn a_run_greys_move_to_exports_and_not_open_the_existing_folder() {
    let mut w = open("refused_run", PesVersion::Pes21);
    upgraded_export(&w, false);
    clean_old_export(&w, "co Winter");
    fs::create_dir_all(w.root.join("exports/co Full Winter")).unwrap();
    read_with_a_save(&mut w);
    let greyed = |w: &mut Window| {
        let nodes = draw_empty(w);
        [MOVE, OPEN].map(|label| button(&nodes, label).is_disabled())
    };
    assert_eq!(greyed(&mut w), [false, false]);
    let release_run = released_run(&mut w);
    assert_eq!(greyed(&mut w), [true, false], "a run goes");
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    assert_eq!(greyed(&mut w), [false, false]);
}

/// Makes `exports/<name>`, the folder an earlier upgrade left.
fn existing(w: &Window, name: &str) -> PathBuf {
    let folder = w.root.join("exports").join(name);
    fs::create_dir_all(&folder).unwrap();
    folder
}

// EU-GUI-04
#[test]
fn an_export_whose_upgraded_folder_exists_says_so_and_opens_it() {
    let mut w = open("refused_existing", PesVersion::Pes21);
    // Its Other/ folder gives its read a finding: the message row carries none.
    old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old_with_a_face(&refs);
    let folders = ["co Full Spring", "refs 2026 upgraded"].map(|name| existing(&w, name));
    // An export of the old name is no output of its upgrade.
    existing(&w, "co Winter");
    read_with_a_save(&mut w);

    for loose in [false, true] {
        w.tool.loose = loose;
        draw_empty(&mut w);
        read_to_end(&mut w);
        for (name, text) in [
            ("co Spring", "exports/co Full Spring already exists"),
            ("refs 2026", "exports/refs 2026 upgraded already exists"),
        ] {
            assert_eq!(message(&w, name), Some((text, vec![OPEN])), "{loose}");
        }
        assert_eq!(message(&w, "co Winter"), None, "{loose}");
        assert_eq!(w.tool.reads.ready(), [false, true, false], "{loose}");
    }
    let lines = log(&w);
    let about = |text: &str| lines.iter().filter(|line| line.contains(text)).count();
    let line = "Error - /co/ - exports/co Full Spring already exists";
    assert_eq!(about(line), 1, "{lines:?}");
    assert_eq!(about("leftover_dropped"), 0, "{lines:?}");
    let choice = |name| grid_row(&w, name).choice.is_some();
    let choices = ["co Spring", "co Winter", "refs 2026"].map(choice);
    assert_eq!(choices, [true, true, false]);

    let opened = record_opens(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "one is ready");
    let mut buttons: Vec<_> = nodes
        .iter()
        .filter(|node| node.label() == Some(OPEN))
        .collect();
    buttons.sort_by(|a, b| centre(a).y.total_cmp(&centre(b).y));
    for button in buttons {
        click(&mut w, button);
    }
    assert_eq!(*opened.lock().unwrap(), folders.map(Open::Folder));
}

// The window under test watches no folder, so only a read can have it look.
// EU-GUI-04
#[test]
fn the_other_tag_brings_the_cells_back_and_each_read_looks_again() {
    let mut w = open("refused_other_tag", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    let folder = existing(&w, "co Full Spring");
    read_with_a_save(&mut w);
    let full = "exports/co Full Spring already exists";
    assert_eq!(message(&w, "co Spring"), Some((full, vec![OPEN])));
    let nodes = draw_empty(&mut w);
    assert!(button(&nodes, "Upgrade").is_disabled(), "none is ready");

    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert_eq!(message(&w, "co Spring"), None);
    assert_eq!(w.tool.reads.ready(), [true]);

    pick(&mut w, 0, "Full");
    read_to_end(&mut w);
    assert_eq!(message(&w, "co Spring"), Some((full, vec![OPEN])));
    assert_eq!(w.tool.reads.ready(), [false]);

    fs::remove_dir(folder).unwrap();
    draw_empty(&mut w);
    tick(&mut w);
    assert!(
        message(&w, "co Spring").is_some(),
        "no frame looks by itself"
    );
}

// EU-GUI-04
#[test]
fn a_pick_after_a_run_says_the_other_s_folder_exists() {
    let mut w = open("refused_after_run", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    read_with_a_save(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    for name in ["co Spring", "co Winter"] {
        assert_eq!(message(&w, name), None, "{name}: its outcome shows");
    }
    pick(&mut w, 0, "Midcup");
    read_to_end(&mut w);
    assert_eq!(message(&w, "co Spring"), None);
    let text = "exports/co Full Winter already exists";
    assert_eq!(message(&w, "co Winter"), Some((text, vec![OPEN])));
    assert_eq!(w.tool.reads.ready(), [true, false]);
}

/// What the watch over the exports folder has seen since the last look; `None` without one.
fn exports_change(w: &Window) -> Option<FolderChange> {
    let watch = w.tool.output_watch.as_ref();
    watch.map(|watch| watch.change(Instant::now()))
}

/// Draws until the window has looked again after a change made in the exports folder before the
/// call. Asserts that no read starts: nothing ticks, so one that did would still run.
fn looked_again(w: &mut Window) {
    assert!(exports_change(w).is_some(), "the exports folder is watched");
    wait_until("the watch saw no change", || {
        exports_change(w) != Some(FolderChange::None)
    });
    wait_until("the window did not look again", || {
        draw_empty(w);
        assert!(!w.tool.reads.is_running(), "a read started");
        !matches!(
            exports_change(w),
            Some(FolderChange::Settling(_) | FolderChange::Settled)
        )
    });
}

// EU-GUI-04
#[test]
fn a_row_is_back_once_its_upgraded_folder_is_gone() {
    let mut w = open("refused_removed", PesVersion::Pes21);
    w.tool.make_watch = watch_folder;
    for name in ["co Autumn", "co Spring", "co Winter"] {
        clean_old_export(&w, name);
    }
    // A file no step of the upgrade takes: an Error, so its export is never ready.
    let unknown = w.root.join("old_exports/co Autumn/Players/05/face.fmdl");
    fs::create_dir_all(unknown.parent().unwrap()).unwrap();
    fs::write(unknown, "face").unwrap();
    read_with_a_save(&mut w);
    assert!(exports_change(&w).is_none(), "no row says a folder exists");
    assert_eq!(w.tool.reads.ready(), [false, true, true], "premise");
    let as_read = ["co Autumn", "co Spring"].map(|name| grid_row(&w, name).clone());
    let folders = ["co Full Autumn", "co Full Spring"].map(|name| existing(&w, name));
    pick(&mut w, 2, "Midcup");
    read_to_end(&mut w);
    let text = "exports/co Full Autumn already exists";
    assert_eq!(message(&w, "co Autumn"), Some((text, vec![OPEN])));
    assert_eq!(w.tool.reads.ready(), [false, false, true], "premise");
    let untouched = grid_row(&w, "co Winter").clone();

    let asked = asked_frames(&w);
    let [autumn, spring] = &folders;
    fs::remove_dir(autumn).unwrap();
    looked_again(&mut w);
    // The frame that looked again asks for another, or a log that became shorter than its
    // scroll position would stay blank.
    assert_eq!(asked.lock().unwrap().last(), Some(&Duration::ZERO));
    assert_eq!(grid_row(&w, "co Autumn"), &as_read[0]);
    assert!(message(&w, "co Spring").is_some(), "its folder is there");
    assert_eq!(w.tool.reads.ready(), [false, false, true]);
    let lines = log(&w);
    let existing = lines.iter().filter(|text| text.contains("already exists"));
    assert_eq!(existing.count(), 1, "{lines:?}");
    assert_eq!(w.tool.read_cells.len(), w.tool.read_len, "a cell a line");

    fs::remove_dir(spring).unwrap();
    looked_again(&mut w);
    assert_eq!(grid_row(&w, "co Spring"), &as_read[1]);
    assert_eq!(grid_row(&w, "co Winter"), &untouched);
    assert_eq!(w.tool.reads.ready(), [false, true, true]);
    assert!(exports_change(&w).is_none(), "nothing left to watch for");
}

// EU-GUI-04
#[test]
fn a_row_back_while_its_pick_is_read_shows_the_pick() {
    let mut w = open("refused_removed_pick", PesVersion::Pes21);
    w.tool.make_watch = watch_folder;
    clean_old_export(&w, "co Spring");
    let folder = existing(&w, "co Full Spring");
    read_with_a_save(&mut w);
    assert!(message(&w, "co Spring").is_some(), "premise");
    pick(&mut w, 0, "Midcup");
    fs::remove_dir(folder).unwrap();
    // The pick's read stays unpolled, so it runs for the window all along.
    wait_until("the row did not come back", || {
        draw_empty(&mut w);
        message(&w, "co Spring").is_none()
    });
    let choice = grid_row(&w, "co Spring").choice.as_ref().unwrap();
    assert_eq!(choice.options[choice.picked], "Midcup");
}

// The run writes into the exports folder, which is watched for the other row.
// EU-GUI-04
#[test]
fn a_run_s_own_writes_leave_its_outcomes_on_the_grid() {
    let mut w = open("refused_run_writes", PesVersion::Pes21);
    w.tool.make_watch = watch_folder;
    clean_old_export(&w, "co Spring");
    clean_old_export(&w, "co Winter");
    let folder = existing(&w, "co Full Spring");
    read_with_a_save(&mut w);
    let as_read = |w: &Window| w.tool.reads.ready().to_vec();
    assert_eq!(as_read(&w), [false, true], "premise");
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert!(w.root.join("exports/co Full Winter").is_dir(), "premise");

    // Whether the first row's label is in the colour of a read export, and the second's in the
    // one of an upgraded export.
    let states = |w: &mut Window| {
        let nodes = draw_empty(w);
        let (done, read, ..) = colours(w);
        let labels = label_rects(&nodes, "/co/");
        let fills = |at: usize, colour| fills_over(&w.window.shapes, labels[at], colour);
        assert!(w.tool.run_line.is_some(), "the run's line");
        [fills(0, read), fills(1, done)]
    };
    assert_eq!(states(&mut w), [true, true]);
    // On a busy machine that frame may already have looked after the run's writes.
    fs::write(w.root.join("exports/a file"), "").unwrap();
    looked_again(&mut w);
    assert_eq!(states(&mut w), [true, true], "after the quiet second");
    assert!(message(&w, "co Spring").is_some());

    fs::remove_dir(folder).unwrap();
    looked_again(&mut w);
    assert_eq!(states(&mut w), [true, true], "the first as read");
    let shown = &w.tool.outcome_rows.as_ref().expect("the outcomes")[0];
    assert_eq!(shown, grid_row(&w, "co Spring"));
    assert_eq!(message(&w, "co Spring"), None);
    assert_eq!(as_read(&w), [true, true]);
}

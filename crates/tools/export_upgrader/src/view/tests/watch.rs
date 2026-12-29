//! The window reads its exports again once `old_exports` or the save's file has changed: the
//! real watches over the test's own folders.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pes_version::PesVersion;
use pipeline::{FolderChange, FolderWatch};

use super::refused::message;
use super::save_args::save_with_trg;
use super::{
    Window, asked_frames, button, click, draw_empty, game_save, minimal_old_export, old_export,
    open, painted, read_to_end, read_with_a_save, released_run, shown_exports, tick,
    tick_until_done, wait_until,
};
use crate::gui_run::{Watched, start_watch};
use crate::view::strip;

// waitbound: a window in which a read nothing asked for must not start, never a bound on a wait.
/// A little over the second after which a changed `old_exports` or save is read again.
const PAST_THE_QUIET_SECOND: Duration = Duration::from_millis(1200);

/// A window whose tool watches `old_exports`, as the program's does. `co Spring` is there
/// with a save to read it with, and its read is done.
fn watching_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    w.tool.make_watch = start_watch;
    old_export(&w, "co Spring");
    read_with_a_save(&mut w);
    assert_eq!(shown_exports(&w), ["co Spring"], "premise");
    w
}

/// One of the tool's watches.
type WatchOf = fn(&Window) -> Option<&FolderWatch>;

/// The watch over `old_exports`, made at each listing.
const OLD_EXPORTS: WatchOf = |w| w.tool.watch.as_ref();

/// The watch over the save's file, made at each read of every export.
const SAVE: WatchOf = |w| w.tool.save_watch.as_ref();

/// What `watch` says at `now` of what it is over, since it was made.
fn change_at(w: &Window, watch: WatchOf, now: Instant) -> FolderChange {
    watch(w).map_or(FolderChange::None, |watch| watch.change(now))
}

/// Whether `watch` has seen a change since it was made.
fn sees_change(w: &Window, watch: WatchOf) -> bool {
    change_at(w, watch, Instant::now()) != FolderChange::None
}

/// Waits until `watch` has seen a change made before the call.
fn change_seen(w: &Window, watch: WatchOf) {
    assert!(watch(w).is_some(), "premise: watched");
    wait_until("the watch saw no change", || sees_change(w, watch));
}

/// Draws until `change`, made before the call to what `watch` is over, starts a read once it
/// has settled, and leaves the read unpolled.
fn changed_read_starts(w: &mut Window, watch: WatchOf, change: &str) {
    assert!(!w.tool.reads.is_running(), "premise: no read in flight");
    change_seen(w, watch);
    let mut settles = Instant::now();
    wait_until("the change did not settle", || {
        let now = Instant::now();
        if let FolderChange::Settling(left) = change_at(w, watch, now) {
            settles = now + left;
        }
        draw_empty(w);
        let reading = w.tool.reads.is_running();
        // A watch made anew has seen no change.
        assert!(
            reading || sees_change(w, watch),
            "{change}: taken but not read"
        );
        assert!(
            !reading || Instant::now() >= settles,
            "{change}: read before it settled"
        );
        reading
    });
}

/// Draws and ticks until the read that `change`, made in `old_exports`, starts has ended, then
/// draws its rows.
fn changed_read(w: &mut Window, change: &str) {
    changed_read_starts(w, OLD_EXPORTS, change);
    read_to_end(w);
    draw_empty(w);
}

/// Draws and ticks until a change made before the call has settled: no read starts.
fn no_read_starts(w: &mut Window, why: &str) {
    let until = Instant::now() + PAST_THE_QUIET_SECOND;
    wait_until("the quiet second did not pass", || {
        draw_empty(w);
        assert!(!w.tool.reads.is_running(), "{why}");
        tick(w);
        Instant::now() >= until
    });
}

/// How many of the log's lines are about `team`.
fn lines_about(w: &Window, team: &str) -> usize {
    let source = format!(" - {team} - ");
    let lines = w.tool.lines.iter();
    lines.filter(|line| line.head.contains(&source)).count()
}

/// Deletes `old_exports/<name>`.
fn delete_export(w: &Window, name: &str) {
    fs::remove_dir_all(w.root.join("old_exports").join(name)).unwrap();
}

/// Whether the last frame painted `text` as a whole run.
fn shows(w: &Window, text: &str) -> bool {
    painted(w).iter().any(|run| run == text)
}

// EU-GUI-16
#[test]
fn a_change_in_old_exports_reads_it_again() {
    let mut w = watching_window("view_watch_changes");

    minimal_old_export(&w, "a Winter", "/a/");
    changed_read(&mut w, "an export copied in");
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
    let lines = lines_about(&w, "/a/");
    assert!(lines > 0, "its log lines");

    // The listing is the same as before: only a read of the export tells.
    let stray = w.root.join("old_exports/a Winter/Stray");
    fs::create_dir(&stray).unwrap();
    fs::write(stray.join("readme.txt"), b"x").unwrap();
    changed_read(&mut w, "an export changed in place");
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
    assert!(lines_about(&w, "/a/") > lines, "the new finding's line");

    delete_export(&w, "a Winter");
    changed_read(&mut w, "an export deleted");
    assert_eq!(shown_exports(&w), ["co Spring"]);
    assert_eq!(lines_about(&w, "/a/"), 0, "its log lines went with it");
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "premise");
    assert!(!strip::parts(&w.tool).is_empty(), "premise: its counts");

    delete_export(&w, "co Spring");
    changed_read(&mut w, "the last export deleted");
    assert!(shows(&w, "No old exports found"), "the list");
    let nodes = draw_empty(&mut w);
    assert!(button(&nodes, "Upgrade").is_disabled(), "none to upgrade");
    assert!(strip::parts(&w.tool).is_empty(), "no count");

    old_export(&w, "co Spring");
    changed_read(&mut w, "an export copied into the emptied folder");
    assert_eq!(shown_exports(&w), ["co Spring"]);
    assert!(shows(&w, "/co/"), "its row is drawn");

    fs::remove_dir_all(w.root.join("old_exports")).unwrap();
    changed_read(&mut w, "the folder itself deleted");
    assert!(shows(&w, "No old exports found"), "the list");
    assert!(strip::parts(&w.tool).is_empty(), "no count without it");
    // The old watch, kept, would tell of the same change at every frame.
    no_read_starts(&mut w, "a second read of the folder that is gone");

    old_export(&w, "co Spring");
    changed_read(&mut w, "the folder made again");
    assert_eq!(shown_exports(&w), ["co Spring"]);
    minimal_old_export(&w, "a Winter", "/a/");
    changed_read(&mut w, "an export copied into the folder made again");
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
}

// EU-GUI-16
#[test]
fn a_changed_folder_is_read_once() {
    let mut w = watching_window("view_watch_once");
    minimal_old_export(&w, "a Winter", "/a/");
    changed_read(&mut w, "an export copied in");
    no_read_starts(&mut w, "a second read of one change");
}

// The read in flight is itself a change's: the watch that sees the second change is the one
// made for that read's listing.
// EU-GUI-16
#[test]
fn a_change_made_while_a_read_runs_is_read_after_it() {
    let mut w = watching_window("view_watch_during_read");
    minimal_old_export(&w, "a Winter", "/a/");
    changed_read_starts(&mut w, OLD_EXPORTS, "the first change");
    minimal_old_export(&w, "b Autumn", "/b/");
    change_seen(&w, OLD_EXPORTS);
    // The first read stays unpolled, so it still runs for the window once the
    // second change has settled and is listed, by a watch that has seen none.
    wait_until("the second change was not listed", || {
        draw_empty(&mut w);
        !sees_change(&w, OLD_EXPORTS)
    });
    assert!(w.tool.reads.is_running(), "premise");

    read_to_end(&mut w);
    assert_eq!(shown_exports(&w), ["a Winter", "b Autumn", "co Spring"]);
}

// EU-GUI-16
#[test]
fn a_changed_folder_holds_upgrade_back_until_it_is_read() {
    let mut w = watching_window("view_watch_upgrade");
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "premise");

    minimal_old_export(&w, "a Winter", "/a/");
    change_seen(&w, OLD_EXPORTS);
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(upgrade.is_disabled(), "an export is being copied in");
    click(&mut w, upgrade);
    assert!(w.tool.run.is_none(), "the click started a run");

    wait_until("the export copied in was not read", || {
        draw_empty(&mut w);
        tick(&mut w);
        !w.tool.reads.is_running() && shown_exports(&w) == ["a Winter", "co Spring"]
    });
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled(), "read");
}

// The watch's maker adds an export here, and the listing holds it: a watch begun any later
// would miss what changes between the listing and its start.
// EU-GUI-16
#[test]
fn the_watch_begins_before_old_exports_is_listed() {
    let mut w = open("view_watch_before_listing", PesVersion::Pes21);
    old_export(&w, "co Spring");
    w.tool.make_watch = |watched, _| {
        if let Watched::Folder(old_exports) = watched {
            fs::create_dir(old_exports.join("a Winter")).unwrap();
        }
        None
    };
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
}

/// Draws and ticks until the read that a change made to the save before the call starts has
/// ended.
fn read_again(w: &mut Window) {
    changed_read_starts(w, SAVE, "the save's change");
    read_to_end(w);
}

/// A window over one export of `/trg/`, watched as the program's is and read with the save
/// found, which does not hold the team; the path of that save and of one that holds it.
fn watched_save_window(test: &str) -> (Window, [PathBuf; 2]) {
    let mut w = open(test, PesVersion::Pes21);
    w.tool.make_watch = start_watch;
    minimal_old_export(&w, "trg Spring", "/trg/");
    let with_trg = save_with_trg(&w);
    read_with_a_save(&mut w);
    assert_eq!(w.tool.reads.ready(), [false], "premise");
    let found = PathBuf::from(&w.tool.save_text);
    (w, [found, with_trg])
}

// EU-GUI-25
#[test]
fn a_save_replaced_on_the_disk_is_read_again_and_a_file_beside_it_is_not() {
    // Written over as PES does it, and renamed onto as the Save editor does it.
    type Replace = fn(&Path, &Path);
    let replaces: [(&str, Replace); 2] = [
        ("view_watch_save_written", |from, save| {
            fs::copy(from, save).unwrap();
        }),
        ("view_watch_save_renamed", |from, save| {
            let beside = save.with_extension("tmp");
            fs::copy(from, &beside).unwrap();
            fs::rename(beside, save).unwrap();
        }),
    ];
    for (test, replace) in replaces {
        let (mut w, [found, with_trg]) = watched_save_window(test);
        fs::write(found.with_file_name("SYSTEM00000000"), b"beside").unwrap();
        no_read_starts(&mut w, "a read for a file beside the save");

        replace(&with_trg, &found);
        read_again(&mut w);
        assert_eq!(w.tool.reads.ready(), [true], "{test}: no longer refused");
        no_read_starts(&mut w, "a second read of one change");
    }
}

// The second read is made by a watch that began with no file there.
// EU-GUI-25
#[test]
fn a_save_deleted_and_made_again_is_read_both_times() {
    let (mut w, [found, with_trg]) = watched_save_window("view_watch_save_made_again");
    fs::remove_file(&found).unwrap();
    read_again(&mut w);
    assert_eq!(w.tool.reads.ready(), [false], "no save to read it with");
    let (text, buttons) = message(&w, "trg Spring").expect("its row says so");
    let refusal = format!("cannot read the savefile {}", found.display());
    assert!(text.starts_with(&refusal), "{text}");
    assert!(buttons.is_empty(), "{buttons:?}");
    fs::copy(with_trg, found).unwrap();
    read_again(&mut w);
    assert_eq!(w.tool.reads.ready(), [true]);
}

// EU-GUI-25
#[test]
fn the_watch_follows_the_save_that_the_exports_are_read_with() {
    let (mut w, [found, with_trg]) = watched_save_window("view_watch_save_picked");
    let picked = with_trg.clone();
    w.tool.pick_save = Box::new(move |_| Some(picked.clone()));
    w.tool.browse(&w.ctx);
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true], "premise: read with the other");

    fs::write(&found, b"the first one").unwrap();
    no_read_starts(&mut w, "a read for the save no longer picked");
    fs::write(&with_trg, b"no save").unwrap();
    read_again(&mut w);
    assert_eq!(w.tool.reads.ready(), [false]);

    // Without the save, what becomes of it changes nothing.
    w.tool.loose = true;
    draw_empty(&mut w);
    read_to_end(&mut w);
    fs::write(&with_trg, b"no save again").unwrap();
    no_read_starts(&mut w, "a read for a save that is not used");
}

// The watch's maker mends the save here, and the read finds it mended: a watch begun once the
// read has ended would miss what changes during it.
// EU-GUI-25
#[test]
fn the_watch_begins_before_the_save_is_read() {
    let mut w = open("view_watch_before_save", PesVersion::Pes21);
    minimal_old_export(&w, "trg Spring", "/trg/");
    let found = game_save(&w.documents, PesVersion::Pes21, None);
    fs::rename(save_with_trg(&w), found.with_extension("mended")).unwrap();
    w.tool.make_watch = |watched, _| {
        if let Watched::Save(save) = watched {
            fs::copy(save.with_extension("mended"), save).unwrap();
        }
        None
    };
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true]);
}

// EU-GUI-25
#[test]
fn a_run_holds_back_the_read_of_a_changed_save() {
    let (mut w, [found, with_trg]) = watched_save_window("view_watch_save_under_run");
    let release_run = released_run(&mut w);
    fs::copy(with_trg, found).unwrap();
    no_read_starts(&mut w, "a read under the run");
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    read_again(&mut w);
    assert_eq!(w.tool.reads.ready(), [true]);
}

#[test]
fn a_changed_folder_asks_for_a_frame_once_it_will_have_settled() {
    let mut w = watching_window("view_watch_frame");
    let asked = asked_frames(&w);
    minimal_old_export(&w, "a Winter", "/a/");
    wait_until("the change asked for no frame", || {
        !asked.lock().unwrap().is_empty()
    });

    draw_empty(&mut w);
    // The watch's own frames, asked at each change, have no delay. On a machine that stalled
    // for the whole second before the frame, the folder had settled and its read runs, with no
    // frame to ask.
    let in_time = |delay: &Duration| !delay.is_zero() && *delay <= Duration::from_secs(1);
    let asked = asked.lock().unwrap();
    assert!(
        w.tool.reads.is_running() || asked.iter().any(in_time),
        "{asked:?}"
    );
}

// EU-GUI-16
#[test]
fn a_run_holds_back_the_read_of_a_changed_folder() {
    let mut w = watching_window("view_watch_under_run");
    let release_run = released_run(&mut w);
    minimal_old_export(&w, "a Winter", "/a/");
    change_seen(&w, OLD_EXPORTS);
    no_read_starts(&mut w, "a read under the run");
    let listed = w.tool.exports.as_ref().unwrap().as_ref().unwrap().len();
    assert_eq!(listed, 1, "the listing waits too");

    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    changed_read(&mut w, "the change made during the run");
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
    draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "one read, after the run");
}

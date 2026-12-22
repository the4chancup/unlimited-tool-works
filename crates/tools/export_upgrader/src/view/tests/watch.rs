//! The window reads its exports again once `old_exports` has changed: the real watch over
//! the test's own folder.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pes_version::PesVersion;
use pipeline::FolderChange;

use super::{
    Window, button, click, draw_empty, game_save, minimal_old_export, old_export, open, painted,
    read_to_end, released_run, tick, tick_until_done,
};
use crate::gui_run::watch_old_exports;
use crate::view::strip;

// waitbound: a window in which a read nothing asked for must not start, never a bound on a wait.
/// A little over the second after which a changed `old_exports` is read again.
const PAST_THE_QUIET_SECOND: Duration = Duration::from_millis(1200);

/// A window whose tool watches `old_exports`, as the program's does. `co Spring` is there
/// with a save to read it with, and its read is done.
fn watching_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    w.tool.make_watch = watch_old_exports;
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(shown_exports(&w), ["co Spring"], "premise");
    w
}

/// Calls `done` until it answers true, bounded: a test fails, it never hangs. `never` says
/// what did not happen.
fn wait_until(never: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !done() {
        assert!(Instant::now() < deadline, "{never} in 120 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What the tool's watch says at `now` of the folder since the last listing.
fn change_at(w: &Window, now: Instant) -> FolderChange {
    let watch = w.tool.watch.as_ref();
    watch.map_or(FolderChange::None, |watch| watch.change(now))
}

/// Whether the tool's watch has seen a change since the last listing.
fn sees_change(w: &Window) -> bool {
    change_at(w, Instant::now()) != FolderChange::None
}

/// Waits until the tool's watch has seen a change made before the call.
fn change_seen(w: &Window) {
    assert!(w.tool.watch.is_some(), "the last listing has a watch");
    wait_until("the watch saw no change", || sees_change(w));
}

/// Draws until `change`, made in `old_exports` before the call, starts a read once the
/// folder has settled, and leaves the read unpolled.
fn changed_read_starts(w: &mut Window, change: &str) {
    assert!(!w.tool.reads.is_running(), "premise: no read in flight");
    change_seen(w);
    let mut settles = Instant::now();
    wait_until("the change did not settle", || {
        let now = Instant::now();
        if let FolderChange::Settling(left) = change_at(w, now) {
            settles = now + left;
        }
        draw_empty(w);
        let reading = w.tool.reads.is_running();
        // A new listing's watch has seen no change.
        assert!(reading || sees_change(w), "{change}: listed but not read");
        assert!(
            !reading || Instant::now() >= settles,
            "{change}: read before it settled"
        );
        reading
    });
}

/// Draws and ticks until the read `change` starts has ended, then draws its rows.
fn changed_read(w: &mut Window, change: &str) {
    changed_read_starts(w, change);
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

/// The keys of the grid's rows, in its order: each export's folder name.
fn shown_exports(w: &Window) -> Vec<&str> {
    let rows = w.tool.reads.rows().iter();
    rows.map(|row| row.key.as_str()).collect()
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
    // No new watch can be made over a folder that is gone, and the old one,
    // kept, would tell of the same change at every frame.
    no_read_starts(&mut w, "a second read of the folder that is gone");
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
    changed_read_starts(&mut w, "the first change");
    minimal_old_export(&w, "b Autumn", "/b/");
    change_seen(&w);
    // The first read stays unpolled, so it still runs for the window once the
    // second change has settled and is listed, by a watch that has seen none.
    wait_until("the second change was not listed", || {
        draw_empty(&mut w);
        !sees_change(&w)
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
    change_seen(&w);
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
    w.tool.make_watch = |old_exports: &Path, _| {
        fs::create_dir(old_exports.join("a Winter")).unwrap();
        None
    };
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(shown_exports(&w), ["a Winter", "co Spring"]);
}

// EU-GUI-16
#[test]
fn a_changed_folder_asks_for_a_frame_once_it_will_have_settled() {
    let mut w = watching_window("view_watch_frame");
    let asked: Arc<Mutex<Vec<Duration>>> = Arc::default();
    w.ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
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
    change_seen(&w);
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

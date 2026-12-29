//! The grid check's lifecycle: when the window starts one, what holds its rows
//! back, what a refused check leaves behind, and the re-check after a change of the
//! settings or of the exports folder.

use super::autorun::gui_matches;
use super::grid::codes;
use super::*;
use crate::Asked;
use crate::check::INSTALLED_BINS_CALLS;
use crate::check::live::{Watched, watch_inputs};
use crate::id_cell::Note;

mod steps;

/// `root`'s PES folder switched to `other`'s through the shared settings, as the sidebar's
/// pick writes it, then the check `tick` starts for the change run to its end.
fn switch_install(
    settings: &Arc<Mutex<Settings>>,
    other: &Path,
    tool: &mut Tool,
    ctx: &ToolContext,
) {
    set_pes_folder(settings, &other.join("PES"));
    tool.tick(ctx);
    // The check the change starts may be over within the same `tick`, which polls it:
    // the settings a started check keeps are read.
    assert_eq!(
        tool.checked_settings
            .as_ref()
            .map(|(common, _)| common.pes_folder_path.clone()),
        Some(other.join("PES").display().to_string()),
        "the settings change started a check"
    );
    finish_check(tool, ctx);
}

// The outdated list's button and disabled Compile describe the install the check ran on:
// a switch to an install whose list is the official one checks the grid again, and they
// are gone once that check ends.
#[test]
fn switching_to_an_official_install_checks_the_grid_again() {
    let templates = crate::templates::Templates::embedded();
    let official = templates.official_list_file();
    let (_temp, other, ctx, settings) =
        two_installs("view_check_to_official", &pes17_list(), official);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(labeled(&nodes, "Upgrade DpFileList"), "premise: the button");
    assert!(
        button(&nodes, "Compile").is_disabled(),
        "premise: Compile disabled"
    );

    switch_install(&settings, other.path(), &mut tool, &ctx);

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(!labeled(&nodes, "Upgrade DpFileList"), "the button is gone");
    assert!(
        !button(&nodes, "Compile").is_disabled(),
        "Compile is enabled"
    );
}

// The other way: a switch to an install whose list is the outdated one checks the grid
// again, and the button is up with Compile disabled once that check ends.
#[test]
fn switching_to_an_outdated_install_checks_the_grid_again() {
    let templates = crate::templates::Templates::embedded();
    let official = templates.official_list_file();
    let (_temp, other, ctx, settings) =
        two_installs("view_check_to_outdated", official, &pes17_list());
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(
        !labeled(&nodes, "Upgrade DpFileList") && !button(&nodes, "Compile").is_disabled(),
        "premise: no button, Compile enabled"
    );

    switch_install(&settings, other.path(), &mut tool, &ctx);

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(labeled(&nodes, "Upgrade DpFileList"), "the button is back");
    assert!(
        button(&nodes, "Compile").is_disabled(),
        "Compile is disabled"
    );
}

// The shell writes `last_tool` at every tool switch, and the window's own settings
// (the theme, the update check, the window's place) change without the install: none of
// them checks the grid again.
#[test]
fn a_tool_switch_or_a_theme_change_starts_no_check() {
    let temp = sandbox("view_check_tool_switch");
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes17);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);

    let checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.last_tool = Some("save-editor".to_owned());
    tool.tick(&ctx);
    assert_eq!(
        tool.checked_settings, checked,
        "a tool switch starts no check"
    );
    let checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.theme = studio_core::Theme::Light;
    tool.tick(&ctx);
    assert_eq!(
        tool.checked_settings, checked,
        "a theme change starts no check"
    );
}

// The wheel's direction, the update check, the release the member skipped, the
// version last run and the window's place are the window's own records: none
// changes what the grid checks, so changing one must not check every export
// again — the member would watch the whole grid re-validate for nothing.
#[test]
fn the_wheel_the_update_check_and_the_window_s_own_records_start_no_check() {
    let temp = sandbox("view_check_window_records");
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes17);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);

    let mut checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.invert_number_scrolling = true;
    tool.tick(&ctx);
    assert_eq!(tool.checked_settings, checked, "invert_number_scrolling");
    checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.check_for_updates = false;
    tool.tick(&ctx);
    assert_eq!(tool.checked_settings, checked, "check_for_updates");
    checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.skipped_version = Some("0.0.0".to_owned());
    tool.tick(&ctx);
    assert_eq!(tool.checked_settings, checked, "skipped_version");
    checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.last_run_version = Some("0.0.0".to_owned());
    tool.tick(&ctx);
    assert_eq!(tool.checked_settings, checked, "last_run_version");
    checked = tool.checked_settings.clone();
    settings.lock().unwrap().common.window_main = Some(studio_core::settings::WindowPlace {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
        scale: 1.0,
        maximized: false,
    });
    tool.tick(&ctx);
    assert_eq!(tool.checked_settings, checked, "window_main");
}

// The exports folder is a setting the check reads: pointing it elsewhere checks the
// grid again (the new folder's exports, or its refusal in the log).
#[test]
fn an_exports_folder_change_checks_the_grid_again() {
    let temp = sandbox("view_check_exports_folder");
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes17);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);

    settings.lock().unwrap().common.exports_folder_path = PathBuf::from("elsewhere");
    tool.tick(&ctx);
    // The check it starts may be over within the same `tick`, which polls it: the
    // settings a started check keeps are read.
    assert_eq!(
        tool.checked_settings
            .as_ref()
            .map(|(common, _)| common.exports_folder_path.clone()),
        Some(PathBuf::from("elsewhere")),
        "an exports folder change started a check"
    );
    finish_check(&mut tool, &ctx);
}

#[test]
fn a_check_s_rows_reach_the_grid_only_once_the_compile_has_ended() {
    let temp = sandbox("view_grid_compile_guard");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (release_check, check_until) = unbounded();
    tool.live_check = LiveCheck::in_flight(check_until, vec![label_only_row()]);
    let (release_run, run_until) = unbounded();
    tool.run_log = RunLog::in_flight(run_until);
    release_check.send(()).unwrap();
    poll_until_done(|| !tool.live_check.has_ended());
    tool.tick(&ctx);
    assert!(
        tool.live_check.rows().is_empty(),
        "held while the Compile runs"
    );

    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    // The ended check's step is never taken: it predates the check the run's end
    // asks for, which delivers its own rows.
    assert!(
        tool.live_check.rows().is_empty(),
        "the stale check's rows never reach the grid"
    );
    assert!(tool.live_check.is_running(), "the run's end starts a check");
    finish_check(&mut tool, &ctx);
    assert_eq!(tool.live_check.rows()[0].label.text, "/egg/");
}

#[test]
fn a_compile_s_end_starts_a_check() {
    let temp = sandbox("view_grid_compile_end");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, run_until) = unbounded();
    tool.run_log = RunLog::in_flight(run_until);
    tool.tick(&ctx);
    assert!(!tool.live_check.has_started());
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    // The `tick` that ends the run starts the check and polls it at once, so the
    // check may already be over: whether one started is what holds either way.
    assert!(tool.live_check.has_started());
    finish_check(&mut tool, &ctx);
    assert_eq!(
        row(tool.live_check.rows(), "/egg/").id,
        Some(IdCell::Known("792".to_owned()))
    );
}

// The window starts no check of its own while a Compile run is in flight, nor once a
// check has started.
#[test]
fn the_window_starts_no_check_under_a_run_or_once_one_has_started() {
    let temp = sandbox("view_grid_check_once");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, run_until) = unbounded();
    tool.run_log = RunLog::in_flight(run_until);
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(!tool.live_check.has_started(), "none under the run");

    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert!(
        tool.live_check.has_started(),
        "premise: the run's end checks"
    );
    finish_check(&mut tool, &ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(!tool.live_check.is_running(), "no other once one started");
}

// While a check is in flight the window asks for a repaint, so its rows show without
// an input.
#[test]
fn the_window_repaints_while_a_check_is_in_flight() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = |checking| {
        window.frame(Vec::new(), |ui| {
            show(ui, &ctx, &log, &mut panel, &[], checking, &mut detail)
        });
        window.repaint_delay
    };
    // A new window's first two frames ask for an immediate repaint of their own.
    frame(Checking::NoRow);
    frame(Checking::NoRow);
    let idle = frame(Checking::NoRow);
    assert_eq!(idle, Duration::MAX, "premise: none asked when idle");
    // The second: a check that has not said yet which rows it reads.
    for checking in [Checking::EveryRow, Checking::Rows(&BTreeSet::new())] {
        let asked = frame(checking);
        assert!(asked <= Duration::from_millis(100), "{checking:?}");
    }

    // A run holds the checks back, so no row is on its way: with nothing else to draw, the
    // window rests. The first frames under the run ask for repaints of their own.
    let (_release, until) = unbounded();
    let log = RunLog::in_flight(until);
    let reading = BTreeSet::from(["egg Midcup Tracer".to_owned()]);
    for keys in [&BTreeSet::new(), &reading] {
        let mut asked = Duration::ZERO;
        for _ in 0..5 {
            window.frame(Vec::new(), |ui| {
                let checking = Checking::Rows(keys);
                show(ui, &ctx, &log, &mut panel, &[], checking, &mut detail)
            });
            asked = window.repaint_delay;
        }
        assert!(asked > Duration::from_millis(100), "{keys:?}: {asked:?}");
    }
}

#[test]
fn a_refused_check_is_a_log_line_and_the_grid_keeps_its_rows() {
    let temp = sandbox("view_grid_refused");
    // The preflight refuses a teams list that cannot be read.
    fs::write(temp.path().join("data/teams_list.txt"), "no team\n").unwrap();
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (release_check, check_until) = unbounded();
    tool.live_check = LiveCheck::in_flight(check_until, vec![label_only_row()]);
    release_check.send(()).unwrap();
    finish_check(&mut tool, &ctx);
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert_eq!(tool.live_check.rows(), [label_only_row()]);
    let lines = tool.run_log.texts();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("Error - "), "{lines:?}");
}

// A refused check's `Error - ` line is the check's own line of the log: it replaces the
// check's lines, and the check after its folder comes back replaces it.
#[test]
fn a_refused_check_s_line_is_replaced_by_the_next_check_s() {
    let temp = sandbox("view_check_refused_then_good");
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes21);
    let exports = settings.lock().unwrap().common.exports_folder_path.clone();
    let mut tool = tool_without_edit_search();
    let mut window = Headless::new();
    first_check_alone(&mut tool, &ctx, &mut window);
    let check = tool.run_log.texts();
    assert!(!check.is_empty(), "premise: the first check logged lines");

    // The exports folder gone (an absolute path that is not there, which a check
    // refuses: a relative one is created instead), the check its change starts is
    // refused: its `Error - ` line in place of the check's. The frame that takes it asks for
    // another, or a log that became shorter than its scroll position would stay blank.
    let asked = asked_frames(&ctx);
    settings.lock().unwrap().common.exports_folder_path = temp.path().join("missing");
    finish_check(&mut tool, &ctx);
    let texts = tool.run_log.texts();
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].starts_with("Error - "), "{texts:?}");
    assert_eq!(*asked.lock().unwrap(), [Duration::ZERO]);

    // The folder back, the next check's lines are there and the refusal is gone.
    settings.lock().unwrap().common.exports_folder_path = exports;
    finish_check(&mut tool, &ctx);
    assert_eq!(tool.run_log.texts(), check);
}

// The rows' buttons act on the exports they were read from, which the settings no longer name.
#[test]
fn a_missing_exports_folder_takes_its_rows_until_it_is_back() {
    let temp = sandbox("view_check_missing_rows");
    let root = temp.path();
    list_teams_but_egg(root);
    add_rostered(root, PAIR[0]);
    let (ctx, settings, _requests) = tool_context_with_settings(root, PesVersion::Pes21);
    let exports = settings.lock().unwrap().common.exports_folder_path.clone();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    // The window pinned on /a/'s row, that row unticked, the only one with a box, and what an
    // entry left in /egg/'s ID cell.
    let (listed, unlisted) = (PAIR[0], "egg Midcup Tracer");
    let both = [listed, unlisted];
    let label = cell_rect(&nodes, "/a/").center();
    window.frame(press(label), |ui| tool.view(ui, &ctx));
    window.frame(release(label), |ui| tool.view(ui, &ctx));
    tool.detail.picks.toggle_column();
    tool.detail.picks.toggle(listed.to_owned());
    tool.id_notes.set(unlisted, Some(Note::NotAnId));
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(shows_text(&nodes, listed), "premise: the window is open");
    assert!(button(&nodes, "Compile").is_disabled(), "premise: unticked");

    let by_setting = |tool: &mut Tool, folder: &Path| {
        settings.lock().unwrap().common.exports_folder_path = folder.to_owned();
        finish_check(tool, &ctx);
    };
    by_setting(&mut tool, &root.join("missing"));
    assert_eq!(shown_exports(&mut tool), Vec::<String>::new());
    assert!(tool.live_check.layouts().is_empty());
    assert_eq!(tool.id_notes.get(unlisted), None);
    let texts = tool.run_log.texts();
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert_eq!(tool.run_log.cell_of(0), None, "the line acts for no cell");
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(!shows_text(&nodes, listed), "the window went with its cell");
    assert!(!button(&nodes, "Compile").is_disabled(), "no box is shown");

    by_setting(&mut tool, &exports);
    assert_eq!(shown_exports(&mut tool), both);
    assert_eq!(tool.id_notes.get(unlisted), None, "back with no note");
    assert_eq!(tool.rows()[0].tick, Some(false), "unticked as it was");

    // The folder itself taken away and put back, its exports as they were: the check after it
    // reads what changed alone, and there is no row to keep.
    let (folder, away) = (root.join("exports"), root.join("away"));
    fs::rename(&folder, &away).unwrap();
    // A relative folder is made again when it is missing, so the setting names it whole.
    by_setting(&mut tool, &folder);
    assert_eq!(shown_exports(&mut tool), Vec::<String>::new());
    fs::rename(&away, &folder).unwrap();
    settled_check(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), both);
    fs::rename(&folder, &away).unwrap();
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), Vec::<String>::new());
    fs::rename(&away, &folder).unwrap();
    settled_check(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), both);
    assert!(has_cells(&tool.rows()[0]));
}

// The refusal's line tells the member to create the folder and put their exports inside, and the
// window sees them do it. The folder's own parent is missing too, as on a drive not plugged in.
// TC-GUI-47
#[test]
fn a_missing_exports_folder_is_checked_once_it_is_there() {
    let temp = sandbox("view_check_folder_made");
    let missing = temp.path().join("cup/exports");
    let setting = format!("exports_folder_path = '{}'\n", missing.display());
    let ctx = tool_context(temp.path(), &setting);
    let mut tool = tool_without_edit_search();
    let mut window = Headless::new();
    first_check_alone(&mut tool, &ctx, &mut window);
    let refused = tool.run_log.texts();
    assert!(refused[0].starts_with("Error - "), "premise: {refused:?}");
    tool.tick(&ctx);
    assert!(!tool.live_check.is_running(), "nothing to check yet");

    let asked = asked_frames(&ctx);
    fs::create_dir(temp.path().join("cup")).unwrap();
    fs::rename(temp.path().join("exports"), &missing).unwrap();
    // A window at rest draws no frame, and ticks nothing, until one is asked for.
    poll_until_done(|| asked.lock().unwrap().is_empty());
    settled_check(&mut tool, &ctx);
    assert!(!tool.live_check.rows().is_empty(), "the exports' rows");
    let texts = tool.run_log.texts();
    assert!(!texts.contains(&refused[0]), "{texts:?}");
    no_check_starts(&mut tool, &ctx, "the folder was found once");
}

// A fresh install has no exports folder: the first check makes it, and watches it from then on.
// TC-GUI-05
#[test]
fn the_exports_folder_the_first_check_makes_is_watched() {
    let temp = sandbox("view_check_default_folder");
    let exports = temp.path().join("exports");
    fs::remove_dir_all(&exports).unwrap();
    let ctx = tool_context(temp.path(), "");
    let mut tool = watching_tool();
    first_check_alone(&mut tool, &ctx, &mut Headless::new());
    assert!(exports.is_dir(), "premise: made by the check");
    assert!(tool.live_check.rows().is_empty(), "premise");

    add_player(temp.path(), "co Midcup Map", "05 - B");
    settled_check(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), ["co Midcup Map"]);
}

// Waiting for a folder that is already there would check again without end. The folder is watched
// all the same, so what a member does in it starts the next check.
// TC-GUI-05
#[test]
fn a_check_refused_with_its_exports_folder_there_waits_for_a_change_in_it() {
    let temp = sandbox("view_check_refused_folder_there");
    // A team added by copying another's line, its ID left as it was.
    write_teams_list(temp.path(), "714\t/egg/\n");
    let ctx = tool_context(temp.path(), "");
    // The exports folder's watch alone, since the list's sees it corrected too.
    let mut tool = tool_without_edit_search();
    tool.live_check = LiveCheck::new(|watched, ctx| match watched {
        Watched::Exports(_) => watch_inputs(watched, ctx),
        Watched::TeamsList(_) => None,
    });
    let mut window = Headless::new();
    first_check_alone(&mut tool, &ctx, &mut window);
    let refused = tool.run_log.texts();
    assert!(
        refused[0].contains("is not a valid teams list"),
        "premise: {refused:?}"
    );
    no_check_starts(&mut tool, &ctx, "nothing has changed");

    write_teams_list(temp.path(), "");
    let asked = asked_frames(&ctx);
    add_player(temp.path(), "co Midcup Map", "05 - B");
    // A window at rest draws no frame, and ticks nothing, until one is asked for.
    poll_until_done(|| asked.lock().unwrap().is_empty());
    settled_check(&mut tool, &ctx);
    let both = ["co Midcup Map", "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), both);
}

// waitbound: a window in which a check nothing asked for must not start, never a bound on a wait.
/// A little over the second after which a changed exports folder is checked again.
const PAST_THE_QUIET_SECOND: Duration = Duration::from_millis(1200);

/// A tool whose checks watch the exports folder and the teams list, as the program's do.
pub(super) fn watching_tool() -> Tool {
    let mut tool = tool_without_edit_search();
    tool.live_check = LiveCheck::new(watch_inputs);
    tool
}

/// Ticks `tool` until a check of the changed exports folder has replaced the rows, and until
/// no check is in flight.
fn settled_check(tool: &mut Tool, ctx: &ToolContext) {
    let before = tool.live_check.rows_version();
    poll_until_done(|| {
        tool.tick(ctx);
        tool.live_check.rows_version() == before
    });
    finish_check(tool, ctx);
}

/// Ticks `tool` until a change made before the call has settled: no check starts.
pub(super) fn no_check_starts(tool: &mut Tool, ctx: &ToolContext, why: &str) {
    let until = Instant::now() + PAST_THE_QUIET_SECOND;
    poll_until_done(|| {
        tool.tick(ctx);
        assert!(!tool.live_check.is_running(), "{why}");
        Instant::now() < until
    });
}

/// The delays of the frames asked of `ctx` from now on.
fn asked_frames(ctx: &ToolContext) -> Arc<Mutex<Vec<Duration>>> {
    let asked = Arc::new(Mutex::new(Vec::new()));
    ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
    asked
}

/// Makes the `players.txt` of `root`'s tracer export one line that cannot be read, and waits
/// until the watch has seen the change and asked for a frame, among `asked`.
fn break_roster(root: &Path, asked: &Mutex<Vec<Duration>>) {
    asked.lock().unwrap().clear();
    add_file(root, "egg Midcup Tracer/players.txt", b"Hibiki\n");
    poll_until_done(|| asked.lock().unwrap().is_empty());
}

/// Asserts the tick just made asked, among `asked`, for a frame at most a second later: the
/// watch's own, asked at each change, have no delay. On a machine that stalled for the whole
/// second before the tick, the folder had settled and its check runs, with no frame to ask.
fn frame_asked_within_a_second(tool: &Tool, asked: &Mutex<Vec<Duration>>) {
    let asked = asked.lock().unwrap();
    let in_time = |delay: &Duration| !delay.is_zero() && *delay <= Duration::from_secs(1);
    assert!(
        tool.live_check.is_running() || asked.iter().any(in_time),
        "{asked:?}"
    );
}

/// What a click on Compile starts, in the mode that writes to the output folder alone.
pub(super) fn a_compile() -> Asked {
    Asked::Compile {
        mode: Mode::Test,
        quick: false,
        exports: Vec::new(),
    }
}

/// Ticks `tool` until its run has ended and the check after it too.
pub(super) fn finish_run_and_check(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

// The check goes on reading beside the compile no longer than it must, and what it would find is
// the compile's end's to find.
// TC-GUI-12
#[test]
fn a_run_lets_the_check_in_flight_go_and_draws_no_row_as_checked() {
    type Start = fn(&mut Tool, &ToolContext);
    let checks: [(&str, Start); 2] = [
        ("every", |tool, ctx| tool.start_check(ctx, Reach::Every)),
        ("one row's", |tool, ctx| tool.check_from_row(ctx, PAIR[0])),
    ];
    let upgrade: Start = |tool, ctx| {
        let download = ctx.common().pes_folder().join("download");
        tool.start_upgrade(ctx, download, BTreeSet::new());
    };
    let runs: [(&str, Start); 2] = [
        ("compile", |tool, ctx| tool.start(ctx, a_compile())),
        ("upgrade", upgrade),
    ];
    for (run, start_run) in runs {
        for (check, start_check) in checks {
            let case = format!("{run}, {check} check");
            let temp = sandbox(&format!("view_let_go_{run}_{}", check.len()));
            let root = temp.path();
            install_pes(root);
            let ctx = tool_context(root, "");
            let mut tool = Tool::new();
            let mut window = Headless::new();
            unseen_break(root, &mut tool, &ctx, &mut window);
            start_check(&mut tool, &ctx);
            let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
            assert!(drawn_as_checked(&window, &nodes, "/a/"), "premise: {case}");

            // No `tick` until the end: the run is in flight as far as the window knows.
            start_run(&mut tool, &ctx);
            assert!(tool.run_log.is_running(), "premise: {case}");
            let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
            for team in ["/a/", "/co/", "/egg/"] {
                assert!(!drawn_as_checked(&window, &nodes, team), "{case}: {team}");
                assert!(has_cells(row(tool.rows(), team)), "{case}: {team}'s cells");
            }

            let before = tool.live_check.rows_version();
            finish_run_and_check(&mut tool, &ctx);
            one_check_of_every_export(&mut tool, before, &case);
            assert!(line_unreadable(&mut tool, "/a/"), "{case}: read again");
        }
    }
}

/// The names of the exports the grid shows, in its order.
fn shown_exports(tool: &mut Tool) -> Vec<String> {
    tool.rows().iter().map(|row| row.key.clone()).collect()
}

// TC-GUI-05
#[test]
fn a_change_in_the_exports_folder_checks_the_grid_again() {
    let temp = sandbox("view_watch_changes");
    let root = temp.path();
    list_teams(root);
    let ctx = tool_context(root, "");
    let mut tool = watching_tool();
    first_check_alone(&mut tool, &ctx, &mut Headless::new());
    assert_eq!(shown_exports(&mut tool), ["egg Midcup Tracer"], "premise");

    add_file(root, "co Midcup Map/players.txt", b"01 Hibiki\n");
    add_player(root, "co Midcup Map", "Hibiki");
    settled_check(&mut tool, &ctx);
    let both = ["co Midcup Map", "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), both, "copied in");
    assert!(player(row(tool.rows(), "/co/"), 1).is_some(), "its cells");
    assert!(!line_unreadable(&mut tool, "/co/"), "premise");

    add_file(root, "co Midcup Map/players.txt", b"01 Hibiki\nHibiki\n");
    settled_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/co/"), "edited");

    let renamed = root.join("exports/co Midcup Spring");
    fs::rename(root.join("exports/co Midcup Map"), &renamed).unwrap();
    settled_check(&mut tool, &ctx);
    let both = ["co Midcup Spring", "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), both, "renamed");

    fs::remove_dir_all(&renamed).unwrap();
    settled_check(&mut tool, &ctx);
    assert_eq!(shown_exports(&mut tool), ["egg Midcup Tracer"], "deleted");
}

// TC-GUI-05
#[test]
fn a_change_made_while_a_check_reads_is_checked_after_it() {
    let temp = sandbox("view_watch_during_check");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let asked = asked_frames(&ctx);
    let mut tool = watching_tool();
    Headless::new().frame(Vec::new(), |ui| tool.view(ui, &ctx));
    // The check has read the export, and no tick has taken any of its steps.
    poll_until_done(|| !tool.live_check.has_ended());
    break_roster(root, &asked);
    for _ in 0..2 {
        next_step(&mut tool, &ctx);
    }
    assert!(player(row(tool.rows(), "/egg/"), 5).is_some(), "premise");
    assert!(!line_unreadable(&mut tool, "/egg/"), "premise");
    // This tick takes the check's end, and the folder's watch with it.
    tool.tick(&ctx);
    frame_asked_within_a_second(&tool, &asked);

    settled_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/egg/"));
}

// The watch's maker adds an export here, and the check lists it: a watch begun any later
// would miss what changes between the listing and its start.
// TC-GUI-05
#[test]
fn a_check_s_watch_begins_before_the_folder_is_listed() {
    let temp = sandbox("view_watch_before_listing");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.live_check = LiveCheck::new(|watched, _| {
        if let Watched::Exports(folder) = watched {
            fs::create_dir(folder.join("co Midcup Map")).unwrap();
        }
        None
    });
    first_check(&mut tool, &ctx, &mut Headless::new());
    let both = ["co Midcup Map", "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), both);
}

// As above, the watch's maker correcting the list.
// TC-GUI-05
#[test]
fn a_check_s_watch_of_the_teams_list_begins_before_the_list_is_read() {
    let temp = sandbox("view_watch_before_list");
    fs::write(temp.path().join("data/teams_list.txt"), "no team\n").unwrap();
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.live_check = LiveCheck::new(|watched, _| {
        if let Watched::TeamsList(file) = watched {
            fs::write(file, "ID\tName\n799\t/egg/\n").unwrap();
        }
        None
    });
    first_check(&mut tool, &ctx, &mut Headless::new());
    let id = &row(tool.rows(), "/egg/").id;
    assert_eq!(*id, Some(IdCell::Known("799".to_owned())));
}

// The refusal's line tells the member to correct the list, and the window sees them do it. A list
// that is not there is not refused: the bundled one stands in for it until it is made. The list
// is the one that the settings name.
// TC-GUI-05
#[test]
fn a_teams_list_corrected_or_made_in_an_editor_checks_the_grid_again() {
    let usual = "data/teams_list.txt";
    for (test, named, before) in [
        ("view_watch_list_corrected", usual, Some("no team\n")),
        ("view_watch_list_made", usual, None),
        ("view_watch_list_named", "lists/cup.txt", Some("no team\n")),
    ] {
        let temp = sandbox(test);
        let list = temp.path().join(named);
        fs::create_dir_all(list.parent().unwrap()).unwrap();
        match before {
            Some(text) => fs::write(&list, text).unwrap(),
            None => fs::remove_file(&list).unwrap(),
        }
        let ctx = tool_context(temp.path(), "");
        // At its usual place, the default setting names it.
        if named != usual {
            name_teams_list(&ctx, &list.display().to_string());
        }
        let mut tool = watching_tool();
        first_check_alone(&mut tool, &ctx, &mut Headless::new());
        let refused = tool.run_log.texts()[0].contains("is not a valid teams list");
        assert_eq!(refused, before.is_some(), "premise: {test}");
        no_check_starts(&mut tool, &ctx, "nothing has changed");

        let asked = asked_frames(&ctx);
        fs::write(&list, "ID\tName\n799\t/egg/\n").unwrap();
        // A window at rest draws no frame, and ticks nothing, until one is asked for.
        poll_until_done(|| asked.lock().unwrap().is_empty());
        settled_check(&mut tool, &ctx);
        let id = row(tool.rows(), "/egg/").id.clone();
        assert_eq!(id, Some(IdCell::Known("799".to_owned())), "{test}");
    }
}

// The app keeps its settings and its log beside the list.
// TC-GUI-05, TC-GUI-06
#[test]
fn a_team_s_id_changed_in_the_list_has_its_exports_alone_checked_and_another_file_none() {
    let temp = sandbox("view_watch_list_one_team");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let mut tool = watching_tool();
    unseen_break(root, &mut tool, &ctx, &mut Headless::new());
    // The break is a change in the exports folder, though the check after it reads no export.
    settled_check(&mut tool, &ctx);
    fs::write(root.join("data/settings.toml"), "# written\n").unwrap();
    no_check_starts(&mut tool, &ctx, "a file beside the list");

    let list = fs::read_to_string(root.join("data/teams_list.txt")).unwrap();
    assert!(list.contains("714\t/co/"), "premise");
    let list = list.replace("714\t/co/", "715\t/co/");
    fs::write(root.join("data/teams_list.txt"), list).unwrap();
    settled_check(&mut tool, &ctx);
    let id = row(tool.rows(), "/co/").id.clone();
    assert_eq!(id, Some(IdCell::Known("715".to_owned())));
    assert!(!line_unreadable(&mut tool, "/a/"), "not read");
    no_check_starts(&mut tool, &ctx, "one check for one change");
}

// TC-GUI-05
#[test]
fn a_click_that_changes_the_exports_folder_starts_one_check() {
    let temp = sandbox("view_watch_own_click");
    let root = temp.path();
    write_teams_list(root, "706\t/asp/\n792\t/egg/\n");
    add_player(root, "asp Aesthetics", "05 - B");
    let ctx = tool_context(root, "");
    let mut tool = watching_tool();
    let mut window = Headless::new();
    let nodes = first_check_alone(&mut tool, &ctx, &mut window);
    click_labeled(&mut window, &nodes, "Full", &mut tool, &ctx);
    assert!(tool.live_check.is_running(), "premise: the click's check");
    finish_check(&mut tool, &ctx);
    let both = ["asp Full Aesthetics", "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), both, "premise: renamed");
    no_check_starts(&mut tool, &ctx, "a second check after the click's");
}

// TC-GUI-05
#[test]
fn a_changed_folder_asks_for_a_frame_once_it_will_have_settled() {
    let temp = sandbox("view_watch_frame");
    let ctx = tool_context(temp.path(), "");
    let asked = asked_frames(&ctx);
    let mut tool = watching_tool();
    first_check_alone(&mut tool, &ctx, &mut Headless::new());
    break_roster(temp.path(), &asked);
    tool.tick(&ctx);
    frame_asked_within_a_second(&tool, &asked);
    finish_check(&mut tool, &ctx);
}

// TC-GUI-05
#[test]
fn a_run_holds_back_the_check_of_a_changed_folder() {
    let temp = sandbox("view_watch_under_run");
    let ctx = tool_context(temp.path(), "");
    let asked = asked_frames(&ctx);
    let mut tool = watching_tool();
    first_check_alone(&mut tool, &ctx, &mut Headless::new());
    let before = tool.live_check.rows_version();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    break_roster(temp.path(), &asked);
    no_check_starts(&mut tool, &ctx, "a check under the run");

    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
    one_check_of_every_export(&mut tool, before, "the run's end's");
    assert!(line_unreadable(&mut tool, "/egg/"));
}

// The tick that takes a check's end starts the compile that waited for it, and finds the
// folder's change settled: the compile's end checks it.
// TC-GUI-05
#[test]
fn a_compile_that_waited_for_the_check_goes_before_the_changed_folder() {
    let temp = sandbox("view_watch_autorun");
    let ctx = tool_context(temp.path(), "");
    let asked = asked_frames(&ctx);
    let mut tool = watching_tool();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    Headless::new().frame(Vec::new(), |ui| tool.view(ui, &ctx));
    poll_until_done(|| !tool.live_check.has_ended());
    break_roster(temp.path(), &asked);
    let until = Instant::now() + PAST_THE_QUIET_SECOND;
    poll_until_done(|| Instant::now() < until);

    for _ in 0..2 {
        next_step(&mut tool, &ctx);
    }
    tool.tick(&ctx);
    assert!(tool.run_log.is_running(), "premise: the compile started");
    assert!(!tool.live_check.is_running(), "no check beside it");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/egg/"));
}

// The change that started the refused check is settled for good: a watch kept past the refusal
// would start a check at every tick.
// TC-GUI-05
#[test]
fn a_refused_check_of_a_changed_folder_is_not_repeated() {
    let temp = sandbox("view_watch_refused");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let asked = asked_frames(&ctx);
    let mut tool = watching_tool();
    first_check_alone(&mut tool, &ctx, &mut Headless::new());
    fs::write(root.join("data/teams_list.txt"), "no team\n").unwrap();
    break_roster(root, &asked);
    poll_until_done(|| {
        tool.tick(&ctx);
        !tool.live_check.is_running()
    });
    poll_until_done(|| !tool.live_check.has_ended());
    tool.tick(&ctx);
    let lines = tool.run_log.texts();
    assert_eq!(lines.len(), 1, "premise, refused: {lines:?}");
    assert!(lines[0].starts_with("Error - "), "{lines:?}");
    assert!(!tool.live_check.is_running(), "no check after the refusal");
}

/// `/a/`'s and `/co/`'s exports, which most of the tests below hold beside the tracer's.
const PAIR: [&str; 2] = ["a Midcup Cup", "co Midcup Map"];

/// `root`'s exports with `PAIR`'s two added, checked once by `tool`, and `/a/`'s then broken
/// unseen: its row shows the finding only once a check has read it again.
fn unseen_break(root: &Path, tool: &mut Tool, ctx: &ToolContext, window: &mut Headless) {
    list_teams(root);
    for name in PAIR {
        add_rostered(root, name);
    }
    first_check_alone(tool, ctx, window);
    for team in ["/a/", "/co/"] {
        assert!(!line_unreadable(tool, team), "premise: {team}'s roster");
    }
    break_unseen(root, PAIR[0]);
}

// TC-GUI-06
#[test]
fn a_changed_export_alone_is_checked_and_drawn_as_checked() {
    let temp = sandbox("view_kept_changed_alone");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let mut tool = watching_tool();
    let mut window = Headless::new();
    unseen_break(root, &mut tool, &ctx, &mut window);
    add_file(root, "co Midcup Map/players.txt", b"01 Hibiki\nHibiki\n");
    poll_until_done(|| {
        tool.tick(&ctx);
        !tool.live_check.is_running()
    });
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    assert!(drawn_as_checked(&window, &nodes, "/co/"), "the changed one");
    for other in ["/a/", "/egg/"] {
        assert!(!drawn_as_checked(&window, &nodes, other), "{other}");
    }

    finish_check(&mut tool, &ctx);
    let shown = [PAIR[0], PAIR[1], "egg Midcup Tracer"];
    assert_eq!(shown_exports(&mut tool), shown);
    assert!(line_unreadable(&mut tool, "/co/"), "read again");
    assert!(!line_unreadable(&mut tool, "/a/"), "kept");
    let laid_out: Vec<&String> = tool.live_check.layouts().keys().collect();
    assert_eq!(laid_out, shown, "a kept row keeps its layout");

    // The premise: a check that reads /a/'s export finds the line.
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/a/"));
}

// TC-GUI-06
#[test]
fn a_check_of_an_unchanged_folder_keeps_every_row_and_wakes_the_window() {
    let temp = sandbox("view_kept_unchanged");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let asked = asked_frames(&ctx);
    let mut tool = tool_without_edit_search();
    let mut window = Headless::new();
    unseen_break(root, &mut tool, &ctx, &mut window);
    let rows = tool.live_check.rows().to_vec();
    let findings = tool.live_check.list_findings().to_vec();
    asked.lock().unwrap().clear();
    tool.start_check(&ctx, Reach::Changed);
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    for label in ["/a/", "/co/", "/egg/"] {
        assert!(!drawn_as_checked(&window, &nodes, label), "{label}");
    }
    // The check's one step may be taken before its thread asks for the frame.
    poll_until_done(|| !tool.live_check.has_ended());
    let frames = asked.lock().unwrap().clone();
    assert_eq!(
        frames,
        [Duration::ZERO],
        "once it knows which rows it reads"
    );
    finish_check(&mut tool, &ctx);
    // Not `assert_eq!`, which would print two whole grids.
    assert!(tool.live_check.rows() == rows, "every row as it was");
    assert_eq!(tool.live_check.list_findings(), findings);
}

/// The keys of the rows whose label shows the finding `code`.
fn rows_showing(tool: &mut Tool, code: &str) -> Vec<String> {
    let rows = tool.rows().iter();
    rows.filter(|row| codes(&row.label).contains(&code))
        .map(|row| row.key.clone())
        .collect()
}

// TC-GUI-06
#[test]
fn an_export_come_or_gone_has_the_other_of_its_team_checked() {
    let temp = sandbox("view_kept_team");
    let root = temp.path();
    list_teams(root);
    let [stays, moves] = ["co Midcup Cup", "co Midcup Map"];
    for name in [stays, moves] {
        add_rostered(root, name);
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    let clashing = |tool: &mut Tool| rows_showing(tool, "duplicate_aesthetics_export");
    assert_eq!(clashing(&mut tool), [stays, moves], "premise");

    fs::remove_dir_all(root.join("exports").join(moves)).unwrap();
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(clashing(&mut tool), Vec::<String>::new(), "one gone");
    let cell = player(row(tool.rows(), "/co/"), 1).map(|cell| cell.state);
    assert_eq!(cell, Some(CellState::FullOk), "its cells are back");

    add_rostered(root, moves);
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(clashing(&mut tool), [stays, moves], "one copied in");
}

/// Adds the export `name` to `root`'s, replacing stock collar 13.
fn add_with_collar(root: &Path, name: &str) {
    add_rostered(root, name);
    let model = tracer().join("Players/05 - The Chad Stormworks Player/boots.fmdl");
    let path = format!("{name}/Collars/collar_13.fmdl");
    add_file(root, &path, &fs::read(model).unwrap());
}

/// Checks what changed in the exports folder, to its end, and gives the rows of the exports
/// that lost their collar to an earlier one's.
fn recheck_collars(tool: &mut Tool, ctx: &ToolContext) -> Vec<String> {
    tool.start_check(ctx, Reach::Changed);
    finish_check(tool, ctx);
    rows_showing(tool, "collar_id_conflict")
}

// TC-GUI-06
#[test]
fn a_collar_is_the_next_export_s_once_the_first_to_replace_it_goes() {
    let temp = sandbox("view_kept_collar_gone");
    let root = temp.path();
    list_teams(root);
    for name in PAIR {
        add_with_collar(root, name);
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    assert_eq!(recheck_collars(&mut tool, &ctx), [PAIR[1]], "/a/ keeps it");

    fs::remove_dir_all(root.join("exports").join(PAIR[0])).unwrap();
    assert_eq!(recheck_collars(&mut tool, &ctx), Vec::<String>::new());
}

// TC-GUI-06
#[test]
fn an_export_copied_in_takes_the_collar_from_a_later_one() {
    let temp = sandbox("view_kept_collar_come");
    let root = temp.path();
    list_teams(root);
    add_with_collar(root, PAIR[1]);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    assert_eq!(recheck_collars(&mut tool, &ctx), Vec::<String>::new());

    add_with_collar(root, PAIR[0]);
    assert_eq!(recheck_collars(&mut tool, &ctx), [PAIR[1]]);
}

// TC-GUI-06
#[test]
fn an_export_with_no_collar_is_not_checked_when_another_s_collar_comes_or_goes() {
    let temp = sandbox("view_kept_no_collar");
    let root = temp.path();
    let collarless = "egg Midcup Tracer";
    list_teams(root);
    add_rostered(root, collarless);
    for name in PAIR {
        add_with_collar(root, name);
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    assert_eq!(recheck_collars(&mut tool, &ctx), [PAIR[1]], "premise");
    assert!(!line_unreadable(&mut tool, "/egg/"), "premise");
    break_unseen(root, collarless);

    fs::remove_dir_all(root.join("exports").join(PAIR[0])).unwrap();
    assert_eq!(recheck_collars(&mut tool, &ctx), Vec::<String>::new());
    assert!(!line_unreadable(&mut tool, "/egg/"), "one gone");
    add_with_collar(root, PAIR[0]);
    assert_eq!(recheck_collars(&mut tool, &ctx), [PAIR[1]]);
    assert!(!line_unreadable(&mut tool, "/egg/"), "one copied in");

    // The premise: a check that reads /egg/'s export finds the line.
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/egg/"));
}

// TC-GUI-04
#[test]
fn an_installed_kit_the_compile_cannot_change_is_a_warning_on_its_team_s_row() {
    let temp = sandbox("view_installed_kits");
    let root = temp.path();
    install_pes(root);
    // The installed bin holds no kit config, for the full-body values to go into.
    let configs = uniparam::UniformParameter::new().write();
    install_file(root, crate::paths::UNIFORM_PARAMETER, &configs);
    list_teams(root);
    for name in PAIR {
        add_rostered(root, name);
        add_file(root, &format!("{name}/Players/Hibiki/fpc_on"), b"");
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    let unpatched = rows_showing(&mut tool, "kit_config_fpc_unpatched");
    assert_eq!(unpatched, PAIR);

    assert_eq!(bins_opened(root), 1, "once for all the teams, each apart");
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(bins_opened(root), 1, "not by a check that reads no export");
}

// On PES 17 the bundled bins hold each team's kits and no kit config, so a check that reads them
// warns of every kit the export lacks. The installed CPKs here hold no bin of their own.
#[test]
fn the_bundled_bins_give_no_warning_when_the_installed_cpks_cannot_be_looked_in() {
    let temp = sandbox("view_installed_kits_unknown");
    let root = temp.path();
    install_pes(root);
    list_teams(root);
    for name in PAIR {
        add_rostered(root, name);
        add_file(root, &format!("{name}/Players/Hibiki/fpc_on"), b"");
    }
    let ctx = tool_context_at(root, PesVersion::Pes17);
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    let unpatched = rows_showing(&mut tool, "kit_config_fpc_unpatched");
    assert_eq!(unpatched, PAIR, "premise");

    fs::remove_file(root.join("PES/download/DpFileList.bin")).unwrap();
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let unpatched = rows_showing(&mut tool, "kit_config_fpc_unpatched");
    assert_eq!(unpatched, Vec::<String>::new());
}

/// How many times a check has opened the installed bins of `root`'s PES folder.
fn bins_opened(root: &Path) -> usize {
    let pes_folder = root.join("PES");
    let calls = INSTALLED_BINS_CALLS.lock().unwrap();
    calls.iter().filter(|folder| **folder == pes_folder).count()
}

#[test]
fn the_installed_bins_are_opened_for_an_export_that_changes_the_installed_kits_alone() {
    let temp = sandbox("view_installed_kits_unread");
    let root = temp.path();
    install_pes(root);
    list_teams(root);
    add_rostered(root, PAIR[0]);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    assert_eq!(bins_opened(root), 0, "no full-body player and no collar");

    add_with_collar(root, PAIR[1]);
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(bins_opened(root), 1, "a collar");
}

#[test]
fn a_dropped_kit_and_an_installed_kit_s_edits_open_the_installed_bins_once_between_them() {
    let temp = sandbox("view_installed_kits_dropped");
    let root = temp.path();
    install_pes(root);
    list_teams(root);
    add_rostered(root, PAIR[0]);
    add_kit(root, PAIR[0], "p1");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    first_check(&mut tool, &ctx, &mut Headless::new());
    assert_eq!(bins_opened(root), 0, "a kept kit");

    let config = format!("{}/Kits/p1/config.toml", PAIR[0]);
    add_file(root, &config, b"not toml [");
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(bins_opened(root), 1, "a dropped kit");

    add_with_collar(root, PAIR[1]);
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert_eq!(
        bins_opened(root),
        2,
        "once more, for the kit and the collar"
    );
}

/// Asserts that the steps taken since `rows_version` was `before` are those of one check of every
/// export, each of a team of its own: the first, and one for each export the grid shows.
fn one_check_of_every_export(tool: &mut Tool, before: u64, whose: &str) {
    let steps = 1 + shown_exports(tool).len() as u64;
    let taken = tool.live_check.rows_version() - before;
    assert_eq!(taken, steps, "one check, {whose}");
}

/// Changes a setting of the tool's that its check reads.
pub(super) fn change_a_setting(ctx: &ToolContext) {
    let mut table = ctx.tool_settings(TOOL_ID);
    let changed = table.insert(
        "strict_file_type_check".to_owned(),
        toml::Value::Boolean(false),
    );
    assert_eq!(changed, Some(toml::Value::Boolean(true)), "premise");
    ctx.set_tool_settings(TOOL_ID, table);
}

// TC-GUI-06
#[test]
fn a_changed_setting_a_run_s_end_and_the_referees_have_every_export_checked() {
    let setting = |_: &Path, tool: &mut Tool, ctx: &ToolContext| {
        change_a_setting(ctx);
        tool.tick(ctx);
    };
    let run = |_: &Path, tool: &mut Tool, ctx: &ToolContext| {
        let (release_run, until) = unbounded();
        tool.run_log = RunLog::in_flight(until);
        release_run.send(()).unwrap();
        poll_until_done(|| {
            tool.tick(ctx);
            tool.run_log.is_running()
        });
    };
    let referees = |root: &Path, tool: &mut Tool, ctx: &ToolContext| {
        add_rostered(root, "refs Cup");
        tool.start_check(ctx, Reach::Changed);
    };
    type Cause = fn(&Path, &mut Tool, &ToolContext);
    let causes: [(&str, Cause); 3] = [
        ("view_kept_not_setting", setting),
        ("view_kept_not_run", run),
        ("view_kept_not_referees", referees),
    ];
    for (test, cause) in causes {
        let temp = sandbox(test);
        let root = temp.path();
        let ctx = tool_context(root, "");
        let mut tool = Tool::new();
        unseen_break(root, &mut tool, &ctx, &mut Headless::new());
        let before = tool.live_check.rows_version();
        cause(root, &mut tool, &ctx);
        finish_check(&mut tool, &ctx);
        one_check_of_every_export(&mut tool, before, test);
        assert!(line_unreadable(&mut tool, "/a/"), "{test}");
    }
}

// The check in flight is replaced before any of its steps is taken, so what it read is on no
// row.
// TC-GUI-06
#[test]
fn the_check_that_replaces_another_has_the_wider_reach_of_the_two() {
    for (test, first, second) in [
        ("view_kept_wider_second", Reach::Changed, Reach::Every),
        ("view_kept_wider_first", Reach::Every, Reach::Changed),
    ] {
        let temp = sandbox(test);
        let root = temp.path();
        let ctx = tool_context(root, "");
        let mut tool = Tool::new();
        unseen_break(root, &mut tool, &ctx, &mut Headless::new());
        let before = tool.live_check.rows_version();
        tool.start_check(&ctx, first);
        match second {
            Reach::Every => {
                change_a_setting(&ctx);
                tool.recheck_settings(&ctx);
            }
            Reach::Changed => tool.start_check(&ctx, second),
        }
        poll_until_done(|| !tool.live_check.has_ended());
        tool.tick(&ctx);
        let after = tool.live_check.rows_version();
        assert_eq!(after, before, "{test}: no step of the replaced check");
        finish_check(&mut tool, &ctx);
        assert!(line_unreadable(&mut tool, "/a/"), "{test}");
    }
}

// The grid keeps the rows made under the old setting when the check of the new one is refused,
// so the check after it cannot keep any of them.
// TC-GUI-06
#[test]
fn the_check_after_a_refused_one_makes_up_for_it() {
    let temp = sandbox("view_kept_after_refusal");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    unseen_break(root, &mut tool, &ctx, &mut Headless::new());
    let before = tool.live_check.rows_version();
    fs::write(root.join("data/teams_list.txt"), "no team\n").unwrap();
    change_a_setting(&ctx);
    finish_check(&mut tool, &ctx);
    assert_eq!(tool.live_check.rows_version(), before, "premise: refused");
    list_teams(root);
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert!(line_unreadable(&mut tool, "/a/"));
}

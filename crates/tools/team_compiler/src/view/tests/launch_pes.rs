//! The game's two starts. The toolbar's Launch PES button: shown while the
//! sideload mode is picked, starting the selected version's exe from its game
//! folder, and disabled while that version runs (TC-GUI-36). And `run_pes`: a
//! compile's end starting the game the compile was for (TC-GUI-37).

use std::cell::RefCell;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::RunningPes;

use super::*;
use crate::Autorun;
use crate::testing::{ScratchFolder, tool_context_with_requests};

/// The Compile button's arrow, labelled by the arrow alone (the mode entries and
/// the menu buttons carry their text first).
const ARROW: &str = "\u{23f7}";

/// A game folder for `version` in `temp`, for a scene's settings. It is not there, so no check reads
/// a game's files.
pub(super) fn game_folder(temp: &ScratchFolder, version: PesVersion) -> PathBuf {
    temp.path().join(version.to_string())
}

/// The probe reporting no game.
pub(super) fn no_pes() -> Vec<RunningPes> {
    Vec::new()
}

/// The probe reporting PES 2021 running.
pub(super) fn pes21_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes21,
        exe: None,
    }]
}

/// The probe reporting PES 2019 running.
pub(super) fn pes19_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes19,
        exe: None,
    }]
}

/// A launcher recording each exe path it is handed into the returned list.
pub(super) fn recorder() -> (Arc<Mutex<Vec<PathBuf>>>, crate::Launcher) {
    let launched = Arc::new(Mutex::new(Vec::new()));
    let record = launched.clone();
    (
        launched,
        Box::new(move |exe| {
            record.lock().unwrap().push(exe.to_path_buf());
            Ok(())
        }),
    )
}

/// The scene the launch tests share: a sandbox with `install_pes`'s PES 2021
/// install, a `Tool` on `probe` whose launcher is `launch`, its first check done
/// and the sideload mode picked through the arrow's menu.
fn sideload_scene(
    name: &str,
    probe: fn() -> Vec<RunningPes>,
    launch: crate::Launcher,
) -> (ScratchFolder, ToolContext, Tool, Headless) {
    let temp = sandbox(name);
    install_pes(temp.path());
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::with_running_probe(probe);
    tool.launcher = launch;
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
    click_labeled(
        &mut window,
        &nodes,
        "Compile for sideloading",
        &mut tool,
        &ctx,
    );
    (temp, ctx, tool, window)
}

// TC-GUI-36
#[test]
fn a_launch_pes_click_starts_the_selected_versions_exe() {
    let (launched, launch) = recorder();
    let (_temp, ctx, mut tool, mut window) =
        sideload_scene("view_launch_pes_starts", no_pes, launch);
    tool.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        !button(&nodes, "Launch PES").is_disabled(),
        "premise: nothing runs, the button is enabled"
    );
    click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the selected version's exe in its game folder"
    );
}

// TC-GUI-36
#[test]
fn launch_pes_shows_only_while_the_sideload_mode_is_picked() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert!(
        !labeled(&nodes, "Launch PES"),
        "premise: the normal mode shows no Launch PES"
    );
    let nodes = click_on(
        &mut window,
        button(&nodes, ARROW),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    let nodes = click_on(
        &mut window,
        button(&nodes, "Compile for sideloading"),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    assert!(
        labeled(&nodes, "Launch PES"),
        "the sideload pick shows Launch PES"
    );
    tooltip_is(
        &mut window,
        button(&nodes, "Launch PES"),
        "Starts the selected version's game from its install folder",
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    let nodes = click_on(
        &mut window,
        button(&nodes, ARROW),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    let nodes = click_on(
        &mut window,
        button(&nodes, "Test output"),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    assert_eq!(detail.mode, Mode::Test, "premise: the test mode is picked");
    assert!(
        !labeled(&nodes, "Launch PES"),
        "the test mode shows no Launch PES"
    );
}

// TC-GUI-36
#[test]
fn launch_pes_shows_during_a_compile_and_on_a_version_no_runtime_serves() {
    let (_release, until) = unbounded();
    for (name, log, version) in [
        (
            "a compile runs",
            RunLog::in_flight_mode(until, Mode::Sideload),
            PesVersion::Pes21,
        ),
        ("PES 2015", RunLog::default(), PesVersion::Pes15),
    ] {
        let ctx = tool_context_at(Path::new("exe"), version);
        let mut panel = LogPanel::new(TOOL_ID);
        let mut detail = GridDetail::new();
        detail.mode = Mode::Sideload;
        let mut window = Headless::new();
        let nodes = view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, Vec::new());
        assert!(!button(&nodes, "Launch PES").is_disabled(), "{name}");
    }
}

// TC-GUI-36
#[test]
fn launch_pes_is_disabled_while_the_selected_version_runs() {
    let (launched, launch) = recorder();
    let (_temp, ctx, mut tool, mut window) =
        sideload_scene("view_launch_pes_running", pes21_running, launch);
    tool.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let running = button(&nodes, "Launch PES");
    assert!(running.is_disabled(), "premise: PES 2021 runs");
    assert!(
        !shows_text(&nodes, "\u{26a0}"),
        "the sideload mode draws no writability badge while its game runs"
    );
    tooltip_is(
        &mut window,
        running,
        "PES 2021 is already running",
        |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
    );
    click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    assert!(
        launched.lock().unwrap().is_empty(),
        "a disabled button hands the launcher nothing"
    );

    // Another version running leaves the selected one's button enabled.
    let (launched, launch) = recorder();
    let (_temp, ctx, mut tool, mut window) =
        sideload_scene("view_launch_pes_other_version", pes19_running, launch);
    tool.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        !button(&nodes, "Launch PES").is_disabled(),
        "PES 2019 running does not disable launching PES 2021"
    );
    click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(launched.lock().unwrap().as_slice(), [expected].as_slice());
}

thread_local! {
    /// The games `changing_probe` reports to the test on this thread, which ticks its tool itself.
    static RUNNING_NOW: RefCell<Vec<PesVersion>> = const { RefCell::new(Vec::new()) };
}

/// The probe reporting `RUNNING_NOW`, for a game that starts or closes between two reads.
fn changing_probe() -> Vec<RunningPes> {
    let running = RUNNING_NOW.with_borrow(Clone::clone);
    running
        .into_iter()
        .map(|version| RunningPes { version, exe: None })
        .collect()
}

// TC-GUI-36
#[test]
fn launch_pes_follows_each_read_of_the_probe() {
    let ctx = settings_only_context();
    let mut tool = Tool::with_running_probe(changing_probe);
    tool.detail.mode = Mode::Sideload;
    let mut panel = LogPanel::new(TOOL_ID);
    let mut window = Headless::new();
    for (running, disabled) in [
        (vec![], false),
        (vec![PesVersion::Pes19, PesVersion::Pes21], true),
        (vec![PesVersion::Pes19], false),
    ] {
        RUNNING_NOW.set(running.clone());
        tool.running_read = None;
        tool.tick(&ctx);
        let log = RunLog::default();
        let nodes = view_frame(&ctx, &log, &mut panel, &mut tool.detail)(&mut window, Vec::new());
        assert_eq!(
            button(&nodes, "Launch PES").is_disabled(),
            disabled,
            "running: {running:?}"
        );
    }
}

static PROBE_CALLS: AtomicUsize = AtomicUsize::new(0);

/// The probe counting its calls, reporting no game.
fn counting_probe() -> Vec<RunningPes> {
    PROBE_CALLS.fetch_add(1, Ordering::Relaxed);
    Vec::new()
}

#[test]
fn the_probe_is_read_at_most_once_every_5_seconds_in_compile_and_sideload_and_never_in_test() {
    let ctx = settings_only_context();
    // Without the read, Launch PES stays enabled for a version already running, and a
    // click starts a second game.
    for (name, mode) in [("compile", Mode::Normal), ("sideload", Mode::Sideload)] {
        PROBE_CALLS.store(0, Ordering::Relaxed);
        let mut tool = Tool::with_running_probe(counting_probe);
        tool.detail.mode = mode;
        tool.tick(&ctx);
        tool.tick(&ctx);
        assert_eq!(
            PROBE_CALLS.load(Ordering::Relaxed),
            1,
            "{name}: two ticks read the probe once"
        );
        tool.running_read = Some(Instant::now() - Duration::from_secs(4));
        tool.tick(&ctx);
        assert_eq!(
            PROBE_CALLS.load(Ordering::Relaxed),
            1,
            "{name}: a reading 4 s old reads nothing"
        );
        tool.running_read = Some(Instant::now() - Duration::from_secs(6));
        tool.tick(&ctx);
        assert_eq!(
            PROBE_CALLS.load(Ordering::Relaxed),
            2,
            "{name}: a reading 6 s old reads again"
        );
    }

    // A tool that never read the probe, so only the mode keeps it from reading.
    PROBE_CALLS.store(0, Ordering::Relaxed);
    let mut tool = Tool::with_running_probe(counting_probe);
    tool.detail.mode = Mode::Test;
    tool.tick(&ctx);
    tool.tick(&ctx);
    assert_eq!(
        PROBE_CALLS.load(Ordering::Relaxed),
        0,
        "the test mode never reads the probe"
    );
}

// TC-GUI-36
#[test]
fn a_launch_that_fails_is_a_log_line() {
    let launch: crate::Launcher =
        Box::new(|_| Err(io::Error::new(io::ErrorKind::NotFound, "no exe")));
    let (_temp, ctx, mut tool, mut window) =
        sideload_scene("view_launch_pes_refused", no_pes, launch);
    tool.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    let exe = ctx.common().pes_folder().join("PES2021.exe");
    let texts = tool.run_log.texts();
    let last = texts.last().map_or("", String::as_str);
    assert!(
        last.starts_with("Error - cannot start ") && last.contains(&exe.display().to_string()),
        "{last}"
    );
}

// TC-GUI-36
#[test]
fn a_second_click_after_a_start_launches_nothing() {
    let (launched, launch) = recorder();
    let (_temp, ctx, mut tool, mut window) =
        sideload_scene("view_launch_pes_twice", no_pes, launch);
    tool.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    assert!(
        button(&nodes, "Launch PES").is_disabled(),
        "premise: the started version is kept as running"
    );
    click_labeled(&mut window, &nodes, "Launch PES", &mut tool, &ctx);
    assert_eq!(
        launched.lock().unwrap().len(),
        1,
        "the second click handed the launcher nothing"
    );
}

/// The settings line that turns `run_pes` on.
const RUN_PES: &str = "[compiler]\nrun_pes = true\n";

/// `run_pes` and `quick_compile_close_on_success` both on.
pub(super) const RUN_PES_AND_CLOSE: &str =
    "[compiler]\nrun_pes = true\nquick_compile_close_on_success = true\n";

/// The run-end launch tests' scene: a scratch root, `ctx` over it holding `extra`'s
/// settings lines, a `Tool` on `probe` whose launcher records each exe it is handed
/// into the returned list. No install: the launcher is a recorder, and the check a
/// run's end starts finds no exports folder under the root.
fn run_end_scene(
    name: &str,
    probe: fn() -> Vec<RunningPes>,
    extra: &str,
) -> (ScratchFolder, ToolContext, Tool, Arc<Mutex<Vec<PathBuf>>>) {
    let temp = crate::testing::scratch(name);
    let ctx = tool_context(temp.path(), extra);
    let (launched, launch) = recorder();
    let mut tool = Tool::with_running_probe(probe);
    tool.launcher = launch;
    (temp, ctx, tool, launched)
}

/// `entries` set into the shared settings' `[compiler]` table, as the settings
/// menu writes them.
pub(super) fn set_compiler_entries(settings: &Arc<Mutex<Settings>>, entries: &toml::Table) {
    let mut locked = settings.lock().unwrap();
    let mut table = locked.tool(TOOL_ID).cloned().unwrap_or_default();
    for (key, value) in entries {
        table.insert(key.clone(), value.clone());
    }
    locked.set_tool(TOOL_ID, table);
}

/// What `run_end_scene_settings` hands a test: the scratch folder, the context,
/// its shared settings, the tool and the launched-exe recorder.
type RunEndSceneSettings = (
    ScratchFolder,
    ToolContext,
    Arc<Mutex<Settings>>,
    Tool,
    Arc<Mutex<Vec<PathBuf>>>,
);

/// `run_end_scene` over `tool_context_with_settings`, which hands the shared
/// settings to the test: the sidebar's mid-run writes (`pes_version`, `run_pes`)
/// land in the same settings the tool reads. `extra`'s `[compiler]` keys are
/// written into the tool's table after its defaults merged.
fn run_end_scene_settings(
    name: &str,
    probe: fn() -> Vec<RunningPes>,
    extra: &str,
) -> RunEndSceneSettings {
    let temp = crate::testing::scratch(name);
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes21);
    if !extra.is_empty() {
        let parsed: toml::Table = toml::from_str(extra).unwrap();
        if let Some(toml::Value::Table(compiler)) = parsed.get("compiler") {
            set_compiler_entries(&settings, compiler);
        }
    }
    let (launched, launch) = recorder();
    let mut tool = Tool::with_running_probe(probe);
    tool.launcher = launch;
    (temp, ctx, settings, tool, launched)
}

/// `tool`'s in-flight run brought to its end — `release` sent for exit code 0, its
/// sender dropped for 1 — and ticked until the run and the check its end starts
/// have ended.
pub(super) fn finish_run(
    tool: &mut Tool,
    ctx: &ToolContext,
    release: crossbeam_channel::Sender<()>,
    clean: bool,
) {
    if clean {
        release.send(()).unwrap();
    }
    drop(release);
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

// `run_pes` starts the game a compile in the window was for, once it ends with exit
// code 0 and no Cancel, through the Launch PES button's launcher.
// TC-GUI-37
#[test]
fn a_normal_compile_ending_with_no_error_starts_its_versions_exe() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_normal", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    finish_run(&mut tool, &ctx, release, true);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the compile's version's exe once"
    );
}

// TC-GUI-37
#[test]
fn a_sideload_compile_starts_pes_and_a_test_compile_does_not() {
    for (name, mode, launches) in [
        ("view_run_pes_sideload", Mode::Sideload, true),
        ("view_run_pes_test", Mode::Test, false),
    ] {
        let (_temp, ctx, mut tool, launched) = run_end_scene(name, no_pes, RUN_PES);
        let (release, until) = unbounded();
        tool.run_log = RunLog::in_flight_mode(until, mode).for_game(&ctx);
        finish_run(&mut tool, &ctx, release, true);
        let handed = launched.lock().unwrap();
        if launches {
            let expected = ctx.common().pes_folder().join("PES2021.exe");
            assert_eq!(
                handed.as_slice(),
                [expected].as_slice(),
                "{name}: the launcher was handed the exe once"
            );
        } else {
            assert!(handed.is_empty(), "{name}: a test compile starts no game");
        }
    }
}

// TC-GUI-37
#[test]
fn with_run_pes_off_a_clean_compile_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_off", no_pes, "");
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    finish_run(&mut tool, &ctx, release, true);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0"),
        "premise: the run ended with no error"
    );
    assert!(
        launched.lock().unwrap().is_empty(),
        "run_pes off: the launcher was handed nothing"
    );
}

// TC-GUI-37
#[test]
fn a_compile_ending_with_an_error_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_error", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    // The sender dropped without a send: the run ends with exit code 1.
    finish_run(&mut tool, &ctx, release, false);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 1"),
        "premise: the run ended with exit code 1"
    );
    assert!(
        launched.lock().unwrap().is_empty(),
        "an error end: the launcher was handed nothing"
    );
}

// TC-GUI-37
#[test]
fn a_cancelled_compile_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_cancelled", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    tool.run_log.cancel();
    finish_run(&mut tool, &ctx, release, true);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0"),
        "premise: the run ended with no error"
    );
    assert!(
        launched.lock().unwrap().is_empty(),
        "a cancelled run: the launcher was handed nothing"
    );
}

// TC-GUI-37
#[test]
fn run_pes_starts_nothing_for_a_version_already_running() {
    for (name, probe, running, launches) in [
        (
            "view_run_pes_pes21_running",
            pes21_running as fn() -> Vec<RunningPes>,
            PesVersion::Pes21,
            false,
        ),
        (
            "view_run_pes_pes19_running",
            pes19_running,
            PesVersion::Pes19,
            true,
        ),
    ] {
        let (_temp, ctx, mut tool, launched) = run_end_scene(name, probe, RUN_PES);
        let (release, until) = unbounded();
        tool.run_log = RunLog::in_flight(until).for_game(&ctx);
        tool.tick(&ctx);
        assert!(
            tool.detail.running_versions.contains(&running),
            "{name}: premise, the probe's version reads as running"
        );
        finish_run(&mut tool, &ctx, release, true);
        let handed = launched.lock().unwrap();
        if launches {
            let expected = ctx.common().pes_folder().join("PES2021.exe");
            assert_eq!(
                handed.as_slice(),
                [expected].as_slice(),
                "{name}: another version running does not hold the launch"
            );
        } else {
            assert!(
                handed.is_empty(),
                "{name}: the compile's version already runs, nothing starts"
            );
        }
    }
}

// Each game starts or closes in the seconds between two of the window's own reads of the probe.
// TC-GUI-37
#[test]
fn run_pes_goes_by_the_games_that_run_as_the_compile_ends() {
    let pes21 = || vec![PesVersion::Pes21];
    for (name, before, at_end, launches) in [
        ("view_run_pes_closed_during", pes21(), Vec::new(), 1),
        ("view_run_pes_started_during", Vec::new(), pes21(), 0),
    ] {
        let (_temp, ctx, mut tool, launched) = run_end_scene(name, changing_probe, RUN_PES);
        let (release, until) = unbounded();
        tool.run_log = RunLog::in_flight(until).for_game(&ctx);
        RUNNING_NOW.set(before.clone());
        tool.tick(&ctx);
        assert_eq!(tool.detail.running_versions, before, "premise: {name}");
        RUNNING_NOW.set(at_end);
        // The run's end is within five seconds of this read, whatever the machine does.
        tool.running_read = Some(Instant::now() + Duration::from_secs(3600));
        finish_run(&mut tool, &ctx, release, true);
        assert_eq!(launched.lock().unwrap().len(), launches, "{name}");
        assert_eq!(tool.detail.running_versions, pes21(), "{name}: runs now");
    }
}

// The probe looks at every process, so an end that starts no game reads nothing.
#[test]
fn a_compile_s_end_that_starts_no_game_reads_no_probe() {
    let (_temp, ctx, mut tool, _launched) =
        run_end_scene("view_run_pes_no_read", || panic!("the probe is read"), "");
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    tool.running_read = Some(Instant::now() + Duration::from_secs(3600));
    finish_run(&mut tool, &ctx, release, true);
}

// TC-GUI-37
#[test]
fn a_version_picked_during_the_compile_is_not_the_one_started() {
    let (temp, ctx, settings, mut tool, launched) =
        run_end_scene_settings("view_run_pes_version_during", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    // While the compile runs, the sidebar's pick of a version with a folder of its own, and
    // another folder for PES 2021: the game the compile was for stays the PES 2021 of its
    // start.
    {
        let mut settings = settings.lock().unwrap();
        settings.common.pes_version = PesVersion::Pes19;
        for version in [PesVersion::Pes19, PesVersion::Pes21] {
            let folder = game_folder(&temp, version).display().to_string();
            settings.common.pes_folders.insert(version, folder);
        }
    }
    finish_run(&mut tool, &ctx, release, true);
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the compile's own version's exe, in the folder it had, once"
    );
}

// TC-GUI-37
#[test]
fn run_pes_holds_the_compile_s_version_against_the_running_probe() {
    let (_temp, ctx, settings, mut tool, launched) = run_end_scene_settings(
        "view_run_pes_running_compile_version",
        pes21_running,
        RUN_PES,
    );
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    tool.tick(&ctx);
    assert!(
        tool.detail.running_versions.contains(&PesVersion::Pes21),
        "premise: the probe's PES 2021 reads as running"
    );
    // The sidebar's pick while the compile runs does not change what it was for.
    settings.lock().unwrap().common.pes_version = PesVersion::Pes19;
    finish_run(&mut tool, &ctx, release, true);
    assert!(
        launched.lock().unwrap().is_empty(),
        "PES 2021, the compile's version, is running: nothing starts"
    );
}

// TC-GUI-37
#[test]
fn a_start_that_fails_keeps_the_window_open() {
    let temp = crate::testing::scratch("view_run_pes_start_failed");
    let (ctx, requests) = tool_context_with_requests(temp.path(), RUN_PES_AND_CLOSE);
    let launch: crate::Launcher = Box::new(|_| Err(io::Error::other("the game refused to start")));
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = launch;
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    tool.autorun = Autorun::Running;
    finish_run(&mut tool, &ctx, release, true);
    assert!(
        !asked_to_close(&requests),
        "a start that failed keeps the window open for its error line"
    );
    let exe = ctx.common().pes_folder().join("PES2021.exe");
    let last = tool.run_log.texts().last().cloned().unwrap_or_default();
    assert!(
        last.starts_with(&format!("Error - cannot start {}: ", exe.display())),
        "the failed start is the log's last line: {last}"
    );
}

// TC-GUI-37
#[test]
fn run_pes_turned_on_during_the_run_counts() {
    let (_temp, ctx, settings, mut tool, launched) =
        run_end_scene_settings("view_run_pes_late_on", no_pes, "");
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    // Off when the compile started, on before it ended: the end reads it then.
    let on: toml::Table = toml::from_str("run_pes = true").unwrap();
    set_compiler_entries(&settings, &on);
    finish_run(&mut tool, &ctx, release, true);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the exe once"
    );
}

#[test]
fn an_upgrade_ending_after_a_compile_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_upgrade", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight_upgrade(until);
    finish_run(&mut tool, &ctx, release, true);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0"),
        "premise: the upgrade ended with no error"
    );
    assert!(
        launched.lock().unwrap().is_empty(),
        "the upgrade is no compile: the launcher was handed nothing"
    );
}

// A quick compile's run is a compile like a clicked one's: with both settings on it
// starts the game and the window is still asked to close.
// TC-GUI-37
#[test]
fn a_quick_compile_ending_with_no_error_starts_pes_and_closes_the_window() {
    let temp = crate::testing::scratch("view_run_pes_autorun");
    let (ctx, requests) = tool_context_with_requests(temp.path(), RUN_PES_AND_CLOSE);
    let (launched, launch) = recorder();
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = launch;
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    tool.autorun = Autorun::Running;
    finish_run(&mut tool, &ctx, release, true);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the compile's version's exe once"
    );
    assert!(
        asked_to_close(&requests),
        "quick_compile_close_on_success still asks the window to close"
    );
}

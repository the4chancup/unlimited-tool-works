//! The toolbar's Launch PES button: shown while the sideload mode is picked,
//! starting the selected version's exe from its game folder, and disabled
//! while that version runs (TC-GUI-17).

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::RunningPes;

use super::*;
use crate::Autorun;
use crate::testing::{ScratchFolder, tool_context_with_requests};

/// The Compile button's arrow, labelled by the arrow alone (the mode entries and
/// the menu buttons carry their text first).
const ARROW: &str = "\u{23f7}";

/// One frame of the bare view over `log` and `detail`, for `click_on`.
fn view_frame<'a>(
    ctx: &'a ToolContext,
    log: &'a RunLog,
    panel: &'a mut LogPanel,
    detail: &'a mut GridDetail,
) -> impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node> + 'a {
    move |window, events| {
        window
            .frame(events, |ui| show(ui, ctx, log, panel, &[], false, detail))
            .1
    }
}

/// The probe reporting no game.
fn no_pes() -> Vec<RunningPes> {
    Vec::new()
}

/// The probe reporting PES 2021 running.
fn pes21_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes21,
        exe: None,
    }]
}

/// The probe reporting PES 2019 running.
fn pes19_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes19,
        exe: None,
    }]
}

/// A launcher recording each exe path it is handed into the returned list.
fn recorder() -> (Arc<Mutex<Vec<PathBuf>>>, crate::Launcher) {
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

// TC-GUI-17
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

// TC-GUI-17
#[test]
fn launch_pes_shows_only_while_the_sideload_mode_is_picked() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(ui, &ctx, &log, &mut panel, &[], false, &mut detail)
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
}

// TC-GUI-17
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

static PROBE_CALLS: AtomicUsize = AtomicUsize::new(0);

/// The probe counting its calls, reporting no game.
fn counting_probe() -> Vec<RunningPes> {
    PROBE_CALLS.fetch_add(1, Ordering::Relaxed);
    Vec::new()
}

// TC-GUI-17
#[test]
fn the_probe_is_read_at_most_once_every_5_seconds_in_compile_and_sideload_and_never_in_test() {
    PROBE_CALLS.store(0, Ordering::Relaxed);
    let ctx = settings_only_context();
    let mut tool = Tool::with_running_probe(counting_probe);
    tool.detail.mode = Mode::Normal;
    tool.tick(&ctx);
    tool.tick(&ctx);
    assert_eq!(
        PROBE_CALLS.load(Ordering::Relaxed),
        1,
        "two ticks in the Compile mode read the probe once"
    );
    tool.running_read = Some(Instant::now() - Duration::from_secs(6));
    tool.tick(&ctx);
    assert_eq!(
        PROBE_CALLS.load(Ordering::Relaxed),
        2,
        "a tick once the last read is over 5 seconds old reads it again"
    );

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

    // Without the read, Launch PES stays enabled for a version already running, and a
    // click starts a second game.
    PROBE_CALLS.store(0, Ordering::Relaxed);
    let mut tool = Tool::with_running_probe(counting_probe);
    tool.detail.mode = Mode::Sideload;
    tool.tick(&ctx);
    tool.tick(&ctx);
    assert_eq!(
        PROBE_CALLS.load(Ordering::Relaxed),
        1,
        "two ticks in the sideload mode read the probe once"
    );
}

// TC-GUI-17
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

// TC-GUI-17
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
const RUN_PES_AND_CLOSE: &str =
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

/// `tool`'s in-flight run brought to its end — `release` sent for exit code 0, its
/// sender dropped for 1 — and ticked until the run and the check its end starts
/// have ended.
fn finish_run(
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

// `run_pes` starts the selected version's game once a compile in the window ends
// with exit code 0 and no Cancel, through the Launch PES button's launcher.
#[test]
fn a_normal_compile_ending_with_no_error_starts_the_selected_versions_exe() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_normal", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    finish_run(&mut tool, &ctx, release, true);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the selected version's exe once"
    );
}

#[test]
fn a_sideload_compile_starts_pes_and_a_test_compile_does_not() {
    for (name, mode, launches) in [
        ("view_run_pes_sideload", Mode::Sideload, true),
        ("view_run_pes_test", Mode::Test, false),
    ] {
        let (_temp, ctx, mut tool, launched) = run_end_scene(name, no_pes, RUN_PES);
        let (release, until) = unbounded();
        tool.run_log = RunLog::in_flight_mode(until, mode);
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

#[test]
fn with_run_pes_off_a_clean_compile_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_off", no_pes, "");
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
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

#[test]
fn a_compile_ending_with_an_error_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_error", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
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

#[test]
fn a_cancelled_compile_starts_no_pes() {
    let (_temp, ctx, mut tool, launched) = run_end_scene("view_run_pes_cancelled", no_pes, RUN_PES);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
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
        tool.run_log = RunLog::in_flight(until);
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
                "{name}: the selected version already runs, nothing starts"
            );
        }
    }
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
#[test]
fn a_quick_compile_ending_with_no_error_starts_pes_and_closes_the_window() {
    let temp = crate::testing::scratch("view_run_pes_autorun");
    let (ctx, requests) = tool_context_with_requests(temp.path(), RUN_PES_AND_CLOSE);
    let (launched, launch) = recorder();
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = launch;
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    tool.autorun = Autorun::Running;
    finish_run(&mut tool, &ctx, release, true);
    let expected = ctx.common().pes_folder().join("PES2021.exe");
    assert_eq!(
        launched.lock().unwrap().as_slice(),
        [expected].as_slice(),
        "the launcher was handed the selected version's exe once"
    );
    assert!(
        asked_to_close(&requests),
        "quick_compile_close_on_success still asks the window to close"
    );
}

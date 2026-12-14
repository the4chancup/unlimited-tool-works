//! The toolbar's Launch PES button: shown while the sideload mode is picked,
//! starting the selected version's exe from its game folder, and disabled
//! while that version runs (TC-GUI-17).

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::RunningPes;

use super::*;
use crate::testing::ScratchFolder;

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
fn the_probe_is_read_at_most_once_every_5_seconds_in_compile_and_test() {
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

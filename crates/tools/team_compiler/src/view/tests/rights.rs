//! Restarting the app as administrator: the clicks and the starts that ask the shell for it,
//! what each refusal does, and what the new window carries on with (TC-GUI-38, TC-GUI-39).

use std::io;

use elevation::ElevationError;
use studio_core::{RestartRefusal, RunningPes};

use super::autorun::{CLOSE_ON_SUCCESS, autorun_through, gui_matches};
use super::launch_pes::{
    finish_run, no_pes, pes19_running, pes21_running, recorder, set_compiler_entries,
};
use super::pick::{CO, add_co, click_box_during_the_first_check};
use super::writability::readonly_test_cpk;
use super::*;
use crate::testing::tool_context_with_requests;
use crate::{Asked, Autorun, cli};

/// Windows' error for a program that runs only as administrator, and its "file not found".
const NEEDS_RIGHTS: i32 = 740;
const NOT_FOUND: i32 = 2;

/// What the tool asked of the shell since the last read of `requests`: the arguments of each
/// restart as administrator, and whether the window's close.
pub(super) fn shell_asks(requests: &Receiver<ShellRequest>) -> (Vec<String>, bool) {
    let mut restarts = Vec::new();
    let mut closes = false;
    for request in requests.try_iter() {
        match request {
            ShellRequest::RestartElevated { tool, args } => {
                assert_eq!(tool, TOOL_ID, "the answer comes back to the Compiler");
                let args: Vec<&str> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
                restarts.push(args.join(" "));
            }
            ShellRequest::Close => closes = true,
            _ => {}
        }
    }
    (restarts, closes)
}

/// `tool`'s run in flight ticked to its end, and the check after it.
pub(super) fn run_to_end(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

/// A sandbox with a PES 2021 install that lacks one of the CPKs its list names: Compile and
/// Upgrade DpFileList then both take a click.
fn both_buttons_sandbox(name: &str) -> ScratchFolder {
    let temp = sandbox(name);
    install_pes(temp.path());
    let download = temp.path().join("PES/download");
    let cpk = fs::read_dir(&download)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|extension| extension == "cpk"))
        .expect("the install holds the list's CPKs");
    fs::remove_file(cpk).unwrap();
    temp
}

/// A tool over `ctx` after a click on the button `label` in `mode`, its first check ended.
/// `needed` takes the place of the check's answer on whether the game folder needs
/// administrator rights, since the test's own folder takes writes.
fn after_click(ctx: &ToolContext, mode: Mode, label: &str, needed: bool) -> Tool {
    let mut tool = Tool::with_running_probe(no_pes);
    let mut window = Headless::new();
    first_check(&mut tool, ctx, &mut window);
    tool.detail.elevation_needed = needed;
    tool.detail.mode = mode;
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    assert!(
        !button(&nodes, label).is_disabled(),
        "premise: {label} takes a click"
    );
    click_labeled(&mut window, &nodes, label, &mut tool, ctx);
    answer_click(&mut tool, ctx);
    tool
}

const UPGRADE: &str = "Upgrade DpFileList";

// TC-GUI-38
#[test]
fn a_click_that_needs_the_rights_asks_for_them_before_it_starts_anything() {
    let temp = both_buttons_sandbox("view_rights_clicks");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    for (mode, label, needed, restart) in [
        (Mode::Normal, "Compile", true, Some("resume compile")),
        (
            Mode::Sideload,
            "Compile for sideloading",
            true,
            Some("resume sideload"),
        ),
        (Mode::Normal, UPGRADE, true, Some("resume upgrade-dpfl")),
        (Mode::Test, "Test output", true, None),
        (Mode::Normal, "Compile", false, None),
    ] {
        let mut tool = after_click(&ctx, mode, label, needed);
        let what = format!("{label}, rights needed: {needed}");
        let (restarts, closes) = shell_asks(&requests);
        assert_eq!(restarts, Vec::from_iter(restart), "{what}");
        assert!(!closes, "{what}: the shell closes the window, not the tool");
        assert_eq!(tool.run_log.is_running(), restart.is_none(), "{what}: run");
        assert!(tool.detail.dpfl_dialog.is_none(), "{what}: no dialog");
        if restart.is_none() {
            run_to_end(&mut tool, &ctx);
        }
    }
}

/// What a refusal leaves to do.
#[derive(Clone, Copy)]
enum Then {
    /// The compile starts.
    Starts,
    /// Nothing, with no word in the log.
    Nothing,
    /// Nothing but this line, the log's last.
    Line(&'static str),
}

// TC-GUI-38
#[test]
fn a_refused_restart_starts_the_normal_compile_alone_and_nothing_while_a_tool_holds_the_close() {
    let temp = both_buttons_sandbox("view_rights_refusals");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let failed = Then::Line(
        "Error - cannot restart the app as administrator: this platform has no elevation prompt",
    );
    let held = Then::Line(
        "Error - Writing to the game folder needs the app restarted as administrator. Save or \
         finish your work in the Save editor first, then try again",
    );
    for (mode, label, on_declined, on_failed) in [
        (Mode::Normal, "Compile", Then::Starts, Then::Starts),
        (
            Mode::Sideload,
            "Compile for sideloading",
            Then::Nothing,
            failed,
        ),
        (Mode::Normal, UPGRADE, Then::Nothing, failed),
    ] {
        for (refusal, then) in [
            (RestartRefusal::Declined, on_declined),
            (
                RestartRefusal::Failed("this platform has no elevation prompt".to_owned()),
                on_failed,
            ),
            (RestartRefusal::Held("Save editor"), held),
        ] {
            let what = format!("{label}, {refusal:?}");
            let mut tool = after_click(&ctx, mode, label, true);
            assert_eq!(shell_asks(&requests).0.len(), 1, "premise: {what}");
            let mut texts = tool.run_log.texts();
            tool.restart_refused(refusal, &ctx);
            assert!(tool.detail.dpfl_dialog.is_none(), "{what}: no dialog");
            assert_eq!(
                tool.run_log.is_running(),
                matches!(then, Then::Starts),
                "{what}: run"
            );
            match then {
                Then::Starts => {
                    run_to_end(&mut tool, &ctx);
                    let (mode, _) = tool.run_log.ended_compile().expect("a compile ended");
                    assert_eq!(mode, Mode::Normal, "{what}");
                }
                Then::Nothing => assert_eq!(tool.run_log.texts(), texts, "{what}"),
                Then::Line(line) => {
                    texts.push(line.to_owned());
                    assert_eq!(tool.run_log.texts(), texts, "{what}");
                }
            }
            assert_eq!(shell_asks(&requests), (Vec::new(), false), "{what}");
        }
    }
}

#[test]
fn what_was_asked_comes_back_from_its_own_arguments() {
    let compile_of = |mode, quick, exports: &[&str]| Asked::Compile {
        mode,
        quick,
        exports: exports.iter().map(PathBuf::from).collect(),
    };
    let compile = |mode, quick| compile_of(mode, quick, &[]);
    let one = ["E:/PES cup/co Midcup Map"];
    let two = ["E:/PES cup/co Midcup Map", "E:/exports/egg.zip"];
    for (asked, spelled) in [
        (
            compile_of(Mode::Normal, false, &one),
            "resume compile --export E:/PES cup/co Midcup Map",
        ),
        (
            compile_of(Mode::Normal, false, &two),
            "resume compile --export E:/PES cup/co Midcup Map --export E:/exports/egg.zip",
        ),
        (
            compile_of(Mode::Sideload, false, &one),
            "resume sideload --export E:/PES cup/co Midcup Map",
        ),
        (
            compile_of(Mode::Sideload, false, &two),
            "resume sideload --export E:/PES cup/co Midcup Map --export E:/exports/egg.zip",
        ),
        (compile(Mode::Normal, true), "compile --mode normal"),
        (compile(Mode::Sideload, true), "compile --mode sideload"),
        (compile(Mode::Test, true), "compile --mode test"),
        (compile(Mode::Normal, false), "resume compile"),
        (compile(Mode::Sideload, false), "resume sideload"),
        (Asked::Upgrade, "resume upgrade-dpfl"),
        (
            Asked::Game(PesVersion::Pes15),
            "resume launch-pes --pes-version 15",
        ),
        (
            Asked::Game(PesVersion::Pes21),
            "resume launch-pes --pes-version 21",
        ),
    ] {
        let args = cli::gui_args(&asked);
        let args: Vec<&str> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
        assert_eq!(args.join(" "), spelled, "{asked:?}");
        assert_eq!(cli::gui_asked(&gui_matches(&args)).unwrap(), asked);
    }

    // A quick compile of some of the exports comes back as an ordinary one of the same.
    for (mode, spelled) in [(Mode::Normal, "compile"), (Mode::Sideload, "sideload")] {
        let args = cli::gui_args(&compile_of(mode, true, &two));
        let args: Vec<&str> = args.iter().map(|arg| arg.to_str().unwrap()).collect();
        let expected = ["resume", spelled, "--export", two[0], "--export", two[1]];
        assert_eq!(args, expected);
        let asked = cli::gui_asked(&gui_matches(&args)).unwrap();
        assert_eq!(asked, compile_of(mode, false, &two));
    }
}

// TC-GUI-38
#[test]
fn a_resumed_compile_starts_after_the_check_and_leaves_the_window_open() {
    for (name, args, closes) in [
        ("view_rights_resumed", &["resume", "compile"][..], false),
        ("view_rights_quick", &["compile"], true),
    ] {
        let temp = sandbox(name);
        install_pes(temp.path());
        let (ctx, requests) = tool_context_with_requests(temp.path(), CLOSE_ON_SUCCESS);
        let mut tool = Tool::with_running_probe(no_pes);
        tool.gui_run(&gui_matches(args), &ctx).unwrap();
        autorun_through(&mut tool, &ctx, &mut Headless::new());
        assert_eq!(
            tool.run_log.texts().last().map(String::as_str),
            Some("Info - Run finished with exit code 0"),
            "{name}: premise, a clean end"
        );
        assert_eq!(shell_asks(&requests), (Vec::new(), closes), "{name}");
    }
}

// TC-GUI-38
#[test]
fn a_resumed_upgrade_opens_its_dialog_once_the_check_ends() {
    let temp = sandbox("view_rights_resumed_upgrade");
    install(temp.path(), 2017, &pes17_list(), None);
    let ctx = tool_context_at(temp.path(), PesVersion::Pes17);
    let mut tool = Tool::with_running_probe(no_pes);
    tool.gui_run(&gui_matches(&["resume", "upgrade-dpfl"]), &ctx)
        .unwrap();
    let mut window = Headless::new();
    // The shell ticks before it draws, so the first tick comes before the check starts.
    tool.tick(&ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        tool.live_check.is_running(),
        "premise: the first frame started the check"
    );
    assert!(tool.detail.dpfl_dialog.is_none(), "not before its end");
    finish_check(&mut tool, &ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(tool.detail.dpfl_dialog.is_some(), "the check has ended");
    assert!(!tool.run_log.is_running(), "the dialog asks first");
}

// TC-GUI-38
#[test]
fn a_quick_compile_that_needs_the_rights_asks_once_its_check_ends() {
    let temp = sandbox("view_rights_quick_refused");
    install_pes(temp.path());
    readonly_test_cpk(&temp);
    let (ctx, requests) = tool_context_with_requests(temp.path(), CLOSE_ON_SUCCESS);
    let old_cpk = temp.path().join("PES/download/4cc_99_test.cpk");
    // The run's exit code and whether the window closes on it. The folder that still refuses
    // the CPK is an Error, which keeps the window open. Only a run that installs its CPK, the
    // old one gone by then, shows that the compile is still a quick one after the No.
    for (refusal, freed, end) in [
        (RestartRefusal::Held("Save editor"), false, None),
        (RestartRefusal::Declined, false, Some((1, false))),
        (RestartRefusal::Declined, true, Some((0, true))),
    ] {
        let mut tool = Tool::with_running_probe(no_pes);
        tool.elevated = false;
        tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
        tool.tick(&ctx);
        Headless::new().frame(Vec::new(), |ui| tool.view(ui, &ctx));
        assert_eq!(shell_asks(&requests), (Vec::new(), false), "too early");
        finish_check(&mut tool, &ctx);
        assert!(!tool.run_log.is_running(), "{refusal:?}: only asked");
        assert_eq!(
            shell_asks(&requests),
            (vec!["compile --mode normal".to_owned()], false),
            "{refusal:?}"
        );
        if freed {
            fs::rename(&old_cpk, temp.path().join("the old CPK")).unwrap();
        }
        let what = format!("{refusal:?}, the old CPK gone: {freed}");
        tool.restart_refused(refusal, &ctx);
        assert_eq!(tool.run_log.is_running(), end.is_some(), "{what}: run");
        if let Some((exit_code, _)) = end {
            run_to_end(&mut tool, &ctx);
            assert_eq!(
                tool.run_log.texts().pop(),
                Some(format!("Info - Run finished with exit code {exit_code}")),
                "{what}"
            );
        }
        // A compile clicked after a dropped one keeps the window open.
        assert_eq!(tool.autorun, Autorun::Idle, "{what}");
        let closes = end.is_some_and(|(_, closes)| closes);
        assert_eq!(shell_asks(&requests), (Vec::new(), closes), "{what}");
    }
}

// TC-GUI-45
#[test]
fn a_quick_compile_that_leaves_an_export_out_keeps_it_out_through_the_restart() {
    let temp = sandbox("view_rights_quick_picks");
    let root = temp.path();
    list_teams(root);
    add_co(root);
    install_pes(root);
    readonly_test_cpk(&temp);
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::with_running_probe(no_pes);
    tool.elevated = false;
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    click_box_during_the_first_check(&mut tool, &ctx, "/egg/");
    finish_check(&mut tool, &ctx);
    assert!(!tool.run_log.is_running(), "only asked");
    let co = root.join("exports").join(CO);
    let spelled = format!("resume compile --export {}", co.display());
    assert_eq!(shell_asks(&requests), (vec![spelled], false));
    let args = ["resume", "compile", "--export", co.to_str().unwrap()];
    assert_eq!(
        cli::gui_asked(&gui_matches(&args)).unwrap(),
        Asked::Compile {
            mode: Mode::Normal,
            quick: false,
            exports: vec![co],
        }
    );
}

/// A window on PES 2021, which has a game folder of its own, as PES 2019 has.
struct GameScene {
    _temp: ScratchFolder,
    ctx: ToolContext,
    settings: Arc<Mutex<Settings>>,
    requests: Receiver<ShellRequest>,
    tool: Tool,
    /// The exes started through the permission prompt.
    prompted: Arc<Mutex<Vec<PathBuf>>>,
}

/// `GameScene` with `compiler`'s settings: a plain start of a game fails with the system error
/// `error`, and the permission prompt is answered No when `declined`.
fn game_scene(name: &str, compiler: &str, error: i32, declined: bool) -> GameScene {
    let temp = crate::testing::scratch(name);
    let (ctx, settings, requests) = tool_context_with_settings(temp.path(), PesVersion::Pes21);
    set_compiler_entries(&settings, &toml::from_str(compiler).unwrap());
    settings.lock().unwrap().common.pes_folders.extend([
        (PesVersion::Pes19, "E:/PES 2019".to_owned()),
        (PesVersion::Pes21, "E:/PES 2021".to_owned()),
    ]);
    let prompted = Arc::new(Mutex::new(Vec::new()));
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = Box::new(move |_| Err(io::Error::from_raw_os_error(error)));
    tool.elevated_launcher = Box::new({
        let prompted = Arc::clone(&prompted);
        move |exe| {
            prompted.lock().unwrap().push(exe.to_path_buf());
            if declined {
                Err(ElevationError::Declined)
            } else {
                Ok(())
            }
        }
    });
    GameScene {
        _temp: temp,
        ctx,
        settings,
        requests,
        tool,
        prompted,
    }
}

/// PES 2021's exe in `game_scene`'s settings, whichever version is selected.
fn pes21_exe() -> PathBuf {
    Path::new("E:/PES 2021").join("PES2021.exe")
}

/// The log's line for PES 2021's start that failed with `error`.
fn cannot_start(error: &str) -> String {
    format!("Error - cannot start {}: {error}", pes21_exe().display())
}

impl GameScene {
    /// A click on Launch PES, then PES 2019 selected. Returns the log's lines before the click.
    fn click_launch(&mut self) -> Vec<String> {
        let (tool, ctx) = (&mut self.tool, &self.ctx);
        let mut window = Headless::new();
        tool.detail.mode = Mode::Sideload;
        let nodes = first_check(tool, ctx, &mut window);
        let texts = tool.run_log.texts();
        click_labeled(&mut window, &nodes, "Launch PES", tool, ctx);
        self.select_pes19();
        texts
    }

    /// A compile for PES 2021 brought to a clean end, a quick one when `quick`, with PES 2019
    /// selected while it ran. Returns the log's last line.
    fn end_compile(&mut self, quick: bool) -> String {
        self.end_compile_with(quick, None)
    }

    /// `end_compile`, the run reporting `finding` when given.
    fn end_compile_with(&mut self, quick: bool, finding: Option<Message>) -> String {
        let (release, until) = unbounded();
        self.tool.run_log = RunLog::in_flight(until).for_game(&self.ctx);
        let events = finding.into_iter().map(studio_core::PipelineEvent::Message);
        self.tool.run_log.append_test_events(events);
        if quick {
            self.tool.autorun = Autorun::Running;
        }
        self.select_pes19();
        finish_run(&mut self.tool, &self.ctx, release, true);
        self.tool.run_log.texts().pop().expect("the run's lines")
    }

    fn select_pes19(&self) {
        self.settings.lock().unwrap().common.pes_version = PesVersion::Pes19;
    }

    fn prompted(&self) -> Vec<PathBuf> {
        self.prompted.lock().unwrap().clone()
    }
}

const FINISHED: &str = "Info - Run finished with exit code 0";
const RESUME_PES21: &str = "resume launch-pes --pes-version 21";
const RUN_AND_CLOSE: &str = "run_pes = true\nquick_compile_close_on_success = true";

// TC-GUI-39
#[test]
fn a_game_that_needs_the_rights_has_the_app_restarted_to_start_it() {
    let mut scene = game_scene("view_rights_game_click", "", NEEDS_RIGHTS, false);
    let texts = scene.click_launch();
    assert_eq!(scene.tool.run_log.texts(), texts, "a click: no line");
    let asked = (vec![RESUME_PES21.to_owned()], false);
    assert_eq!(shell_asks(&scene.requests), asked, "a click");
    assert_eq!(scene.prompted(), Vec::<PathBuf>::new(), "a click");

    for (name, compiler, quick) in [
        ("view_rights_game_end", RUN_AND_CLOSE, false),
        ("view_rights_game_quick_stays", "run_pes = true", true),
    ] {
        let mut scene = game_scene(name, compiler, NEEDS_RIGHTS, false);
        assert_eq!(scene.end_compile(quick), FINISHED, "{name}: no line");
        assert_eq!(shell_asks(&scene.requests), asked, "{name}");
        assert_eq!(scene.prompted(), Vec::<PathBuf>::new(), "{name}");
    }
}

// TC-GUI-39
#[test]
fn a_quick_compile_about_to_close_starts_the_game_alone_and_stays_open_when_it_fails() {
    for (name, declined, last) in [
        ("view_rights_alone", false, FINISHED.to_owned()),
        (
            "view_rights_alone_declined",
            true,
            cannot_start("the elevation prompt was declined"),
        ),
    ] {
        let mut scene = game_scene(name, RUN_AND_CLOSE, NEEDS_RIGHTS, declined);
        assert_eq!(scene.end_compile(true), last, "{name}");
        assert_eq!(scene.prompted(), [pes21_exe()], "{name}");
        let asks = shell_asks(&scene.requests);
        assert_eq!(asks, (Vec::new(), !declined), "{name}: only the close");
    }
}

// A restart would take the Warning away unread.
// TC-GUI-39
#[test]
fn a_compile_that_wrote_over_edits_made_in_pes_starts_the_game_alone() {
    for quick in [true, false] {
        let name = format!("view_rights_alone_overwritten_{quick}");
        let mut scene = game_scene(&name, RUN_AND_CLOSE, NEEDS_RIGHTS, false);
        let lost = finding("savefile_edits_overwritten", Severity::Warning);
        let last = scene.end_compile_with(quick, Some(lost));
        assert_eq!(last, FINISHED, "quick: {quick}");
        assert_eq!(scene.prompted(), [pes21_exe()], "quick: {quick}");
        let asks = shell_asks(&scene.requests);
        assert_eq!(asks, (Vec::new(), false), "quick: {quick}");
    }
}

// TC-GUI-39
#[test]
fn launch_pes_after_a_compile_that_wrote_over_edits_starts_the_game_alone() {
    let mut scene = game_scene("view_rights_click_overwritten", "", NEEDS_RIGHTS, false);
    let mut window = Headless::new();
    scene.tool.detail.mode = Mode::Sideload;
    first_check(&mut scene.tool, &scene.ctx, &mut window);
    let lost = finding("savefile_edits_overwritten", Severity::Warning);
    scene.end_compile_with(false, Some(lost));
    assert!(scene.prompted().is_empty(), "premise: run_pes is off");
    scene.settings.lock().unwrap().common.pes_version = PesVersion::Pes21;
    let (tool, ctx) = (&mut scene.tool, &scene.ctx);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1;
    click_labeled(&mut window, &nodes, "Launch PES", tool, ctx);
    assert_eq!(scene.prompted(), [pes21_exe()]);
    assert_eq!(shell_asks(&scene.requests), (Vec::new(), false));
}

// TC-GUI-39
#[test]
fn a_game_that_fails_for_another_reason_opens_no_prompt() {
    let line = cannot_start(&io::Error::from_raw_os_error(NOT_FOUND).to_string());
    let mut clicked = game_scene("view_rights_other_click", "", NOT_FOUND, false);
    clicked.click_launch();
    let last = clicked.tool.run_log.texts().pop();
    assert_eq!(last.as_ref(), Some(&line), "a click");
    let mut closing = game_scene("view_rights_other_end", RUN_AND_CLOSE, NOT_FOUND, false);
    assert_eq!(closing.end_compile(true), line, "a compile's end");
    for scene in [clicked, closing] {
        assert_eq!(shell_asks(&scene.requests), (Vec::new(), false));
        assert_eq!(scene.prompted(), Vec::<PathBuf>::new());
    }
}

// TC-GUI-39
#[test]
fn a_game_s_refused_restart_is_a_failed_start_unless_a_tool_holds_the_close() {
    let held = || RestartRefusal::Held("Save editor");
    let declined_line = cannot_start("the elevation prompt was declined");
    for (name, refusal, alone_declined, line, prompts) in [
        (
            "view_rights_game_declined",
            RestartRefusal::Declined,
            false,
            Some(declined_line.clone()),
            0,
        ),
        (
            "view_rights_game_failed",
            RestartRefusal::Failed("elevation failed: no such file".to_owned()),
            false,
            Some(cannot_start("elevation failed: no such file")),
            0,
        ),
        ("view_rights_game_held", held(), false, None, 1),
        (
            "view_rights_game_held_declined",
            held(),
            true,
            Some(declined_line),
            1,
        ),
    ] {
        let mut scene = game_scene(name, "", NEEDS_RIGHTS, alone_declined);
        let mut texts = scene.click_launch();
        assert_eq!(shell_asks(&scene.requests).0, [RESUME_PES21], "premise");
        scene.tool.restart_refused(refusal, &scene.ctx);
        let started = line.is_none();
        texts.extend(line);
        assert_eq!(scene.tool.run_log.texts(), texts, "{name}");
        assert_eq!(scene.prompted(), vec![pes21_exe(); prompts], "{name}");
        assert_eq!(
            scene
                .tool
                .detail
                .running_versions
                .contains(&PesVersion::Pes21),
            started,
            "{name}: kept as running"
        );
        assert_eq!(shell_asks(&scene.requests), (Vec::new(), false), "{name}");
    }
}

// TC-GUI-39
#[test]
fn a_resumed_game_start_is_made_on_the_first_tick_unless_the_game_runs() {
    for (name, probe, starts) in [
        (
            "view_rights_resumed_game",
            no_pes as fn() -> Vec<RunningPes>,
            true,
        ),
        ("view_rights_resumed_game_19", pes19_running, true),
        ("view_rights_resumed_game_21", pes21_running, false),
    ] {
        let scene = game_scene(name, "", NOT_FOUND, false);
        scene.select_pes19();
        let mut tool = Tool::with_running_probe(probe);
        let (launched, launch) = recorder();
        tool.launcher = launch;
        let args: Vec<&str> = RESUME_PES21.split(' ').collect();
        tool.gui_run(&gui_matches(&args), &scene.ctx).unwrap();
        let expected = if starts {
            vec![pes21_exe()]
        } else {
            Vec::new()
        };
        for tick in ["first", "second"] {
            tool.tick(&scene.ctx);
            assert_eq!(
                *launched.lock().unwrap(),
                expected,
                "{name}: {tick} tick, before any check"
            );
            // The second tick reads the probe again, as after the member has closed the game:
            // only the start being made once keeps it from being made again.
            tool.running_read = None;
        }
        assert!(!tool.live_check.has_started(), "{name}: premise, no check");
    }
}

//! A `UTW --gui compiler compile` launch's autorun: the command `gui_run` accepts, the compile
//! that starts by itself once the grid's first check ends, and the window's close after it.

use super::launch_pes::{RUN_PES_AND_CLOSE, recorder};
use super::pick::{CO, add_co, click_box_during_the_first_check, patch_teams};
use super::rights::run_to_end;
use super::*;
use crate::testing::tool_context_with_requests;
use crate::{Asked, Autorun, cli};
use studio_core::PipelineEvent;

/// The `compiler` command line's matches for `args`, as a `UTW --gui compiler <args>` launch
/// hands them to `gui_run`.
pub(super) fn gui_matches(args: &[&str]) -> clap::ArgMatches {
    cli::command()
        .try_get_matches_from(std::iter::once(TOOL_ID).chain(args.iter().copied()))
        .unwrap()
}

/// The settings line that turns `quick_compile_close_on_success` on.
pub(super) const CLOSE_ON_SUCCESS: &str = "[compiler]\nquick_compile_close_on_success = true\n";

/// A launch's autorun from the window's first frame on: no run while the grid's first check
/// goes, a run started by itself at the check's end, then ticks until that run and the check
/// after it have ended. Returns the nodes of the frame after.
pub(super) fn autorun_through(
    tool: &mut Tool,
    ctx: &ToolContext,
    window: &mut Headless,
) -> Vec<accesskit::Node> {
    // The shell ticks before it draws. The first frame starts the grid's check; no tick has
    // polled it yet.
    tool.tick(ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    assert!(
        !tool.run_log.is_running(),
        "no run starts before the check ends"
    );
    assert!(
        tool.live_check.is_running(),
        "the first frame started the check"
    );
    finish_check(tool, ctx);
    assert!(
        tool.run_log.is_running(),
        "the tick that saw the check end started the run"
    );
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1
}

// TC-GUI-18
#[test]
fn an_autorun_compiles_once_the_first_check_ends_as_a_click_does() {
    let temp = sandbox("view_autorun");
    let root = temp.path();
    install_pes(root);
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    let mut window = Headless::new();
    let nodes = autorun_through(&mut tool, &ctx, &mut window);
    // The run started once the check had listed the row, so the run's lines are headed
    // by its label, as a click's are once the grid shows the row.
    assert_eq!(tool.run_log.texts(), tracer_compile_log(root, "/egg/"));
    assert!(labeled(&nodes, "Compile"));
    assert!(
        !asked_to_close(&requests),
        "quick_compile_close_on_success is off by default"
    );
}

// On a first start the shell ticks the tool but draws no view until the data location and
// the PES version are chosen.
// TC-GUI-18
#[test]
fn an_autorun_waits_for_the_first_view_and_compiles_for_the_version_chosen_before_it() {
    let temp = sandbox("view_autorun_first_run");
    let root = temp.path();
    install_pes(root);
    let (ctx, settings, _requests) = tool_context_with_settings(root, PesVersion::Pes19);
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    for _ in 0..3 {
        tool.tick(&ctx);
        assert!(!tool.live_check.has_started(), "no check before a view");
        assert!(!tool.run_log.is_running(), "no compile before a view");
    }

    settings.lock().unwrap().common.pes_version = PesVersion::Pes21;
    autorun_through(&mut tool, &ctx, &mut Headless::new());
    let compiled = tool.run_log.ended_compile().map(|(_, game)| game.version);
    assert_eq!(compiled, Some(PesVersion::Pes21));
    assert_eq!(tool.run_log.texts(), tracer_compile_log(root, "/egg/"));
}

// TC-GUI-05
#[test]
fn an_autorun_waits_for_the_whole_check_not_for_a_step_of_it() {
    let temp = sandbox("view_autorun_steps");
    let root = temp.path();
    list_teams(root);
    let archive = "co Midcup Map.7z";
    add_archive(root, "egg Midcup Tracer.7z", archive);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    Headless::new().frame(Vec::new(), |ui| tool.view(ui, &ctx));
    for step in ["first", "the shallow check's", "the folder's"] {
        next_step(&mut tool, &ctx);
        assert!(!tool.run_log.is_running(), "step: {step}");
    }
    let read = |tool: &Tool| deep_checked(keyed(tool.live_check.rows(), archive));
    assert!(!read(&tool), "premise: not read");
    finish_check(&mut tool, &ctx);
    assert!(read(&tool));
    assert!(tool.run_log.is_running(), "the check's end starts it");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// TC-GUI-18
#[test]
fn a_compile_clicked_during_the_first_check_takes_the_autorun_s_place() {
    // The clicked run drops the autorun whatever its exit code: one ending 1 as well.
    for (name, disallowed, exit_code) in [
        ("view_autorun_click_during_check", false, 0),
        ("view_autorun_click_during_check_errors", true, 1),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        install_pes(root);
        if disallowed {
            add_file(
                root,
                "egg Midcup Tracer/Players/05 - The Chad Stormworks Player/readme.doc",
                b"notes",
            );
        }
        let (ctx, requests) = tool_context_with_requests(root, CLOSE_ON_SUCCESS);
        let mut tool = Tool::new();
        tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
        let mut window = Headless::new();
        let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
        assert!(
            tool.live_check.is_running(),
            "{name}: the first frame started the check"
        );
        click_labeled(&mut window, &nodes, "Compile", &mut tool, &ctx);
        answer_click(&mut tool, &ctx);
        assert!(tool.run_log.is_running(), "{name}: the click started a run");
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(
            tool.run_log.texts().last().cloned(),
            Some(format!("Info - Run finished with exit code {exit_code}")),
            "{name}: premise, the clicked run's exit code"
        );
        finish_check(&mut tool, &ctx);
        assert!(
            !tool.run_log.is_running(),
            "{name}: the dropped autorun did not compile again"
        );
        assert_eq!(tool.autorun, Autorun::Idle, "{name}");
        assert!(
            !asked_to_close(&requests),
            "{name}: a clicked compile keeps the window open, the setting on"
        );
    }
}

// TC-GUI-18
#[test]
fn an_autorun_runs_the_launch_s_mode_and_the_button_reads_it() {
    let temp = sandbox("view_autorun_test_mode");
    let root = temp.path();
    install_pes(root);
    let (ctx, requests) = tool_context_with_requests(root, CLOSE_ON_SUCCESS);
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile", "--mode", "test"]), &ctx)
        .unwrap();
    let mut window = Headless::new();
    let nodes = autorun_through(&mut tool, &ctx, &mut window);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0")
    );
    // Test mode unpacks the export into the output folder's `test_output/` and installs
    // nothing: a normal run would have put the CPK in the game's `download/`.
    assert!(
        root.join("output/test_output/egg Midcup Tracer").is_dir(),
        "the test output holds the export"
    );
    assert!(!root.join("PES/download/4cc_99_test.cpk").exists());
    assert!(labeled(&nodes, "Test output"));
    assert!(
        asked_to_close(&requests),
        "the setting closes the window after a Test-mode autorun too"
    );
}

// TC-GUI-45
#[test]
fn an_autorun_takes_the_ticked_exports_and_a_restart_keeps_its_own() {
    let a = "a Midcup Map";
    for (name, args, own) in [
        (
            "view_autorun_picks",
            &["compile", "--mode", "test"][..],
            None,
        ),
        (
            "view_autorun_picks_resumed",
            &["resume", "compile", "--export"],
            Some(CO),
        ),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        list_teams(root);
        add_co(root);
        add_player(root, a, "03 - B");
        install_pes(root);
        let ctx = tool_context(root, "");
        let own = own.map(|own| root.join("exports").join(own).display().to_string());
        let args: Vec<&str> = args.iter().copied().chain(own.as_deref()).collect();
        let mut tool = Tool::new();
        tool.gui_run(&gui_matches(&args), &ctx).unwrap();
        click_box_during_the_first_check(&mut tool, &ctx, "/egg/");
        finish_check(&mut tool, &ctx);
        assert!(
            tool.run_log.is_running(),
            "{name}: the check's end starts it"
        );
        run_to_end(&mut tool, &ctx);
        if own.is_none() {
            let output = root.join("output/test_output");
            assert_eq!(names_in(&output), ["_bins", a, CO], "{name}");
        } else {
            assert_eq!(patch_teams(&tool), ["714"], "{name}: /co/ alone");
        }
    }
}

// TC-GUI-45
#[test]
fn an_autorun_with_no_box_ticked_is_dropped() {
    let temp = sandbox("view_autorun_none_ticked");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile", "--mode", "test"]), &ctx)
        .unwrap();
    click_box_during_the_first_check(&mut tool, &ctx, "/egg/");
    finish_check(&mut tool, &ctx);
    assert!(!tool.run_log.is_running(), "every export would be compiled");
    assert_eq!(tool.autorun, Autorun::Idle);
}

// TC-GUI-38
#[test]
fn the_button_reads_the_resumed_compile_s_mode_while_the_first_check_runs() {
    let temp = sandbox("view_autorun_resumed_mode");
    install_pes(temp.path());
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["resume", "sideload"]), &ctx)
        .unwrap();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        tool.live_check.is_running(),
        "premise: the first frame started the check"
    );
    assert!(
        !button(&nodes, "Compile for sideloading").is_disabled(),
        "a click now compiles in the mode the restart was for"
    );

    // Another mode picked meanwhile does not change what the restart was for.
    tool.detail.mode = Mode::Test;
    finish_check(&mut tool, &ctx);
    assert_eq!(tool.detail.mode, Mode::Sideload);
    assert!(tool.run_log.is_running(), "the check's end starts it");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// The game started is the one the compile kept as it began, a real compile's from its start.
// TC-GUI-18, TC-GUI-37
#[test]
fn only_an_autorun_ending_with_code_0_starts_pes_and_closes_the_window() {
    for (name, disallowed, exit_code, closes) in [
        ("view_autorun_close_clean", false, 0, true),
        ("view_autorun_close_errors", true, 1, false),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        install_pes(root);
        if disallowed {
            // A file type an export may not hold, an Error with the strict check on (its
            // default): the run ends with exit code 1.
            add_file(
                root,
                "egg Midcup Tracer/Players/05 - The Chad Stormworks Player/readme.doc",
                b"notes",
            );
        }
        let (ctx, requests) = tool_context_with_requests(root, RUN_PES_AND_CLOSE);
        let (launched, launch) = recorder();
        let mut tool = Tool::new();
        tool.launcher = launch;
        tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
        autorun_through(&mut tool, &ctx, &mut Headless::new());
        assert_eq!(
            tool.run_log.texts().last().cloned(),
            Some(format!("Info - Run finished with exit code {exit_code}")),
            "{name}"
        );
        assert_eq!(asked_to_close(&requests), closes, "{name}");
        let started = if closes {
            vec![root.join("PES/PES2021.exe")]
        } else {
            Vec::new()
        };
        assert_eq!(*launched.lock().unwrap(), started, "{name}");
    }
}

// TC-GUI-18
#[test]
fn the_close_setting_is_read_when_the_autorun_s_run_ends() {
    for (name, at_launch, at_end, closes) in [
        ("view_autorun_close_flipped_on", false, true, true),
        ("view_autorun_close_flipped_off", true, false, false),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        install_pes(root);
        let extra = if at_launch { CLOSE_ON_SUCCESS } else { "" };
        let (ctx, requests) = tool_context_with_requests(root, extra);
        let mut tool = Tool::new();
        tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
        let mut window = Headless::new();
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        finish_check(&mut tool, &ctx);
        assert!(
            tool.run_log.is_running(),
            "{name}: premise, the check's end started the run"
        );
        let mut table = ctx.tool_settings(TOOL_ID);
        table.insert(
            "quick_compile_close_on_success".to_owned(),
            toml::Value::Boolean(at_end),
        );
        ctx.set_tool_settings(TOOL_ID, table);
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(
            tool.run_log.texts().last().map(String::as_str),
            Some("Info - Run finished with exit code 0"),
            "{name}"
        );
        assert_eq!(asked_to_close(&requests), closes, "{name}");
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-18
#[test]
fn an_autorun_that_wrote_over_edits_made_in_pes_keeps_the_window_and_other_warnings_do_not() {
    let temp = crate::testing::scratch("view_autorun_edits_overwritten");
    let (ctx, requests) = tool_context_with_requests(temp.path(), CLOSE_ON_SUCCESS);
    for (code, closes) in [
        ("savefile_edits_overwritten", false),
        ("cpk_size_over_limit", true),
    ] {
        let mut tool = Tool::new();
        let (release_run, until) = unbounded();
        tool.run_log = RunLog::in_flight(until);
        tool.autorun = Autorun::Running;
        // The Warning is not the run's last message.
        tool.run_log.append_test_events([
            PipelineEvent::Message(finding(code, Severity::Warning)),
            PipelineEvent::Message(finding("savefile_written", Severity::Info)),
        ]);
        release_run.send(()).unwrap();
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(
            tool.run_log.texts().last().map(String::as_str),
            Some("Info - Run finished with exit code 0"),
            "{code}: premise, a clean end"
        );
        assert_eq!(asked_to_close(&requests), closes, "{code}");
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-18
#[test]
fn a_cancelled_autorun_never_closes_the_window_whatever_its_exit_code() {
    let temp = crate::testing::scratch("view_autorun_cancelled");
    let (ctx, requests) = tool_context_with_requests(temp.path(), CLOSE_ON_SUCCESS);
    for cancelled in [false, true] {
        let mut tool = Tool::new();
        let (release_run, until) = unbounded();
        tool.run_log = RunLog::in_flight(until);
        tool.autorun = Autorun::Running;
        if cancelled {
            tool.run_log.cancel();
        }
        release_run.send(()).unwrap();
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(
            tool.run_log.texts().last().map(String::as_str),
            Some("Info - Run finished with exit code 0"),
            "premise: a clean end, cancelled: {cancelled}"
        );
        assert_eq!(
            asked_to_close(&requests),
            !cancelled,
            "cancelled: {cancelled}"
        );
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-18
#[test]
fn a_compile_clicked_after_the_autorun_never_closes_the_window() {
    let temp = sandbox("view_autorun_then_click");
    let root = temp.path();
    install_pes(root);
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    let mut window = Headless::new();
    autorun_through(&mut tool, &ctx, &mut window);
    assert!(!asked_to_close(&requests), "the setting is off");

    let mut table = ctx.tool_settings(TOOL_ID);
    table.insert(
        "quick_compile_close_on_success".to_owned(),
        toml::Value::Boolean(true),
    );
    ctx.set_tool_settings(TOOL_ID, table);
    // The changed setting starts a check and a search.
    let nodes = first_check(&mut tool, &ctx, &mut window);
    click_labeled(&mut window, &nodes, "Compile", &mut tool, &ctx);
    answer_click(&mut tool, &ctx);
    assert!(tool.run_log.is_running(), "the click started a run");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0")
    );
    assert!(
        !asked_to_close(&requests),
        "a clicked compile keeps the window open, the setting on"
    );
    finish_check(&mut tool, &ctx);
}

// A refused check ends the check too, and the Compile button still takes a click, so the
// autorun runs; the compile's own preflight then refuses the missing folder.
// TC-GUI-18
#[test]
fn a_refused_first_check_still_runs_the_autorun_and_its_refusal_keeps_the_window() {
    let temp = sandbox("view_autorun_refused_check");
    // An absolute exports folder that does not exist: the check refuses it.
    let missing = temp.path().join("missing");
    let settings = format!(
        "exports_folder_path = '{}'\n{CLOSE_ON_SUCCESS}",
        missing.display()
    );
    let (ctx, requests) = tool_context_with_requests(temp.path(), &settings);
    let mut tool = Tool::new();
    tool.gui_run(&gui_matches(&["compile"]), &ctx).unwrap();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_check(&mut tool, &ctx);
    assert!(
        tool.run_log.is_running(),
        "the tick that saw the check refused started the run"
    );
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run ended with exit code 2")
    );
    assert!(
        !asked_to_close(&requests),
        "a refused run keeps the window open, the setting on"
    );
    finish_check(&mut tool, &ctx);
}

// TC-GUI-18
#[test]
fn an_outdated_list_drops_a_normal_autorun_and_test_mode_still_runs() {
    for (name, args, runs) in [
        ("view_autorun_outdated", &["compile"][..], false),
        (
            "view_autorun_outdated_test",
            &["compile", "--mode", "test"],
            true,
        ),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        install(root, 2017, &pes17_list(), None);
        let ctx = tool_context_at(root, PesVersion::Pes17);
        let mut tool = Tool::new();
        tool.gui_run(&gui_matches(args), &ctx).unwrap();
        let mut window = Headless::new();
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        finish_check(&mut tool, &ctx);
        assert!(
            tool.run_log.dpfl_outdated(),
            "{name}: premise, the check found the outdated list"
        );
        if runs {
            // Read at once: a tick could poll a quick Test run's end.
            assert!(tool.run_log.is_running(), "{name}");
        } else {
            for _ in 0..3 {
                tool.tick(&ctx);
            }
            assert!(
                !tool
                    .run_log
                    .texts()
                    .iter()
                    .any(|line| { line.contains("Run finished") || line.contains("Run ended") }),
                "{name}: a dropped autorun leaves no run's closing line"
            );
            assert!(!tool.run_log.is_running(), "{name}");
        }
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(tool.autorun, Autorun::Idle, "{name}");
        if runs {
            finish_check(&mut tool, &ctx);
        }
    }
}

#[test]
fn a_running_compile_asks_for_a_frame_by_its_next_whole_second() {
    let temp = crate::testing::scratch("view_autorun_repaint");
    let ctx = tool_context(temp.path(), "");
    let delays = Arc::new(Mutex::new(Vec::new()));
    ctx.set_wake({
        let delays = Arc::clone(&delays);
        move |delay| delays.lock().unwrap().push(delay)
    });
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    tool.tick(&ctx);
    {
        let delays = delays.lock().unwrap();
        assert_eq!(delays.len(), 1, "one tick asks for one frame");
        assert!(
            delays[0] > std::time::Duration::ZERO && delays[0] <= std::time::Duration::from_secs(1),
            "the delay is over zero and at most one second: {:?}",
            delays[0]
        );
    }
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// ST-RUN-03
#[test]
fn gui_run_takes_compile_with_mode_alone() {
    let ctx = settings_only_context();
    for args in [
        &["check"][..],
        &["upgrade-dpfl"],
        &["compile", "exports"],
        &["compile", "--export", "a Full Aesthetics Export"],
        &["compile", "--timestamps"],
        &["compile", "--no-deploy"],
        &["compile", "--edit-mode-closed"],
    ] {
        let Err(error) = Tool::new().gui_run(&gui_matches(args), &ctx) else {
            panic!("{args:?} is refused");
        };
        assert_eq!(
            error.to_string(),
            "With --gui, the Compiler runs compile alone, with --mode as its only option. \
             Run anything else without --gui.",
            "{args:?}"
        );
    }
    for (args, mode) in [
        (&["compile"][..], Mode::Normal),
        (&["compile", "--mode", "sideload"], Mode::Sideload),
    ] {
        let mut tool = Tool::new();
        tool.gui_run(&gui_matches(args), &ctx).unwrap();
        assert_eq!(
            tool.autorun,
            Autorun::Queued(Asked::Compile {
                mode,
                quick: true,
                exports: Vec::new(),
            }),
            "{args:?}"
        );
    }
}

//! The status bar's notice at a compile's end (TC-GUI-51): the exports it compiled, or that
//! the log says why there are none.

use studio_core::{
    ActionEffect, Disposition, Notice, NoticeAction, NoticeKind, PipelineEvent,
    PipelineEventEnvelope, RunId, Scope,
};

use super::run_cells::{run_complete, started};
use super::save_question::notices;
use super::*;
use crate::Asked;
use crate::messages::{Code, deploy_message, tool_message};
use crate::testing::tool_context_with_requests;

/// Ticks `tool` until its run has ended, then lets the check that end starts finish.
fn to_the_end(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

/// A notice that a compile gave nothing: an error with no action.
fn failure(text: &str) -> Notice {
    Notice {
        text: text.to_owned(),
        kind: NoticeKind::Error,
        action: None,
    }
}

/// Sends `event` as a run's.
fn emit(ctx: &ToolContext, event: PipelineEvent) {
    ctx.emit(PipelineEventEnvelope {
        run_id: RunId(0),
        export_id: None,
        export_revision: None,
        made_at: None,
        event,
    });
}

// `/eg/` is no team of the list, so its export is refused whole and not counted.
// TC-GUI-51
#[test]
fn a_compile_s_end_counts_the_exports_it_compiled() {
    for (name, others, text) in [
        (
            "view_end_notice_one",
            &["eg Midcup Map"][..],
            "Compiled 1 export",
        ),
        (
            "view_end_notice_two",
            &["eg Midcup Map", "co Midcup Map"],
            "Compiled 2 exports",
        ),
    ] {
        let temp = sandbox(name);
        let root = temp.path();
        install_pes(root);
        list_teams(root);
        for export in others {
            add_player(root, export, "03 - B");
        }
        let (ctx, requests) = tool_context_with_requests(root, "");
        let mut tool = Tool::new();
        let compile = Asked::Compile {
            mode: Mode::Normal,
            quick: false,
            exports: Vec::new(),
        };
        tool.start(&ctx, compile);
        to_the_end(&mut tool, &ctx);
        assert_eq!(
            notices(&requests),
            [with_output(text, NoticeKind::Success, root)]
        );
        assert!(root.join("output").is_dir(), "the folder is there to open");
    }
}

// TC-GUI-51
#[test]
fn a_compile_that_gave_nothing_points_at_the_log() {
    let temp = crate::testing::scratch("view_end_notice_nothing");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let (failed, none) = (
        "The compile failed: check the log",
        "No export compiled: check the log",
    );
    for (events, exit_code, text) in [
        // Refused before it compiled, then stopped at the save, its CPKs left in the output
        // folder.
        (Vec::new(), 2, failed),
        (
            vec![started(1, "egg Midcup Tracer"), run_complete(3, 0)],
            3,
            failed,
        ),
        // Every export refused whole, then one whose folders all failed.
        (
            vec![started(1, "egg Midcup Tracer"), run_complete(3, 1)],
            1,
            none,
        ),
        (
            vec![started(1, "egg Midcup Tracer"), run_complete(0, 0)],
            1,
            none,
        ),
        // An exports folder with nothing in it, beside an `overrides/` whose files are written: no Error.
        (vec![run_complete(3, 0)], 0, none),
    ] {
        let mut tool = Tool::new();
        tool.run_log = RunLog::in_flight_running(&ctx, move |ctx, _| {
            for event in events {
                emit(ctx, event);
            }
            Ok(exit_code)
        });
        to_the_end(&mut tool, &ctx);
        assert_eq!(notices(&requests), [failure(text)], "exit code {exit_code}");
    }
}

/// A notice with Open output, which opens `root`'s output folder.
fn with_output(text: &str, kind: NoticeKind, root: &Path) -> Notice {
    Notice {
        text: text.to_owned(),
        kind,
        action: Some(NoticeAction {
            label: "Open output".to_owned(),
            effect: ActionEffect::OpenFolder(root.join("output")),
        }),
    }
}

// TC-GUI-51
#[test]
fn open_output_opens_the_folder_the_compile_wrote_into() {
    let temp = crate::testing::scratch("view_end_notice_output_changed");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let (release, released) = std::sync::mpsc::channel::<()>();
    let mut tool = Tool::new();
    tool.run_log = RunLog::in_flight_running(&ctx, move |ctx, _| {
        released.recv().expect("the test releases the compile");
        emit(ctx, started(1, "egg Midcup Tracer"));
        emit(ctx, run_complete(3, 0));
        Ok(0)
    });

    let mut table = ctx.tool_settings(TOOL_ID);
    table.insert("output_folder_path".to_owned(), "elsewhere".into());
    ctx.set_tool_settings(TOOL_ID, table);
    assert_eq!(
        crate::cli::output_folder(&ctx).ok(),
        Some(temp.path().join("elsewhere")),
        "premise: the setting has changed"
    );
    release.send(()).unwrap();
    to_the_end(&mut tool, &ctx);
    assert_eq!(
        notices(&requests),
        [with_output(
            "Compiled 1 export",
            NoticeKind::Success,
            temp.path()
        )]
    );
}

// The first start asks for no folder, so a game installed elsewhere ends here.
// TC-GUI-51
#[test]
fn a_compile_with_no_game_to_install_into_says_so() {
    let temp = sandbox("view_end_notice_no_game");
    let root = temp.path();
    assert!(!root.join("PES").exists(), "premise: no game");
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::new();
    let compile = Asked::Compile {
        mode: Mode::Normal,
        quick: false,
        exports: Vec::new(),
    };
    tool.start(&ctx, compile);
    to_the_end(&mut tool, &ctx);
    assert_eq!(
        notices(&requests),
        [with_output(
            "Compiled 1 export, but not into the game: check the log",
            NoticeKind::Error,
            root
        )]
    );
    assert!(root.join("output/4cc_99_test.cpk").is_file());
}

// TC-GUI-51
#[test]
fn only_a_finding_that_stopped_the_install_says_the_game_has_nothing() {
    let temp = crate::testing::scratch("view_end_notice_not_installed");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let not_installed = "Compiled 2 exports, but not into the game: check the log";
    let of = |code| tool_message(code, Scope::Run, Disposition::Keep, Vec::new());
    let list_missing = |deploys| {
        let code = Code::DpfilelistMissing;
        deploy_message(code, Scope::Run, Disposition::Keep, Vec::new(), deploys)
    };
    let in_output = |text, kind| with_output(text, kind, temp.path());
    let green = || in_output("Compiled 2 exports", NoticeKind::Success);
    let red = || in_output(not_installed, NoticeKind::Error);
    for (finding, skipped, exit_code, notice) in [
        (of(Code::PesFolderNotFound), 0, 1, red()),
        (list_missing(true), 0, 1, red()),
        (of(Code::DeployTargetUnwritable), 0, 1, red()),
        (of(Code::OldCpkLocked), 0, 1, red()),
        // A run that installs nothing on purpose, then an Error about something else.
        (list_missing(false), 0, 0, green()),
        (of(Code::TeamnotesWriteFailed), 0, 1, green()),
        // With nothing compiled, or a run that was aborted, that is what matters.
        (
            of(Code::PesFolderNotFound),
            2,
            1,
            failure("No export compiled: check the log"),
        ),
        (
            of(Code::PesFolderNotFound),
            0,
            3,
            failure("The compile failed: check the log"),
        ),
    ] {
        let case = format!("{} {skipped} {exit_code}", finding.code.code);
        let mut tool = Tool::new();
        tool.run_log = RunLog::in_flight_running(&ctx, move |ctx, _| {
            emit(ctx, PipelineEvent::Message(finding));
            emit(ctx, started(1, "egg Midcup Tracer"));
            emit(ctx, started(2, "co Midcup Map"));
            emit(ctx, run_complete(3, skipped));
            Ok(exit_code)
        });
        to_the_end(&mut tool, &ctx);
        assert_eq!(notices(&requests), [notice], "{case}");
    }
}

// TC-GUI-51
#[test]
fn only_a_compile_its_cancel_stopped_ends_with_no_notice() {
    let temp = crate::testing::scratch("view_end_notice_cancel");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    for (in_time, count) in [(true, 0), (false, 1)] {
        let mut tool = Tool::new();
        tool.run_log = RunLog::in_flight_running(&ctx, move |ctx, cancel| {
            if in_time {
                cancel.cancel();
            }
            cancel.stop_run();
            cancel.cancel();
            emit(ctx, started(1, "egg Midcup Tracer"));
            emit(ctx, run_complete(3, 0));
            Ok(0)
        });
        to_the_end(&mut tool, &ctx);
        assert!(tool.run_log.cancelled(), "premise: Cancel was clicked");
        assert_eq!(notices(&requests).len(), count, "in time: {in_time}");
    }
}

// The compile before it ended with a notice of its own.
// TC-GUI-51
#[test]
fn the_dpfilelist_upgrade_ends_with_no_notice() {
    let temp = crate::testing::scratch("view_end_notice_upgrade");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let (release, until) = unbounded();
    let mut tool = Tool::new();
    tool.run_log = RunLog::in_flight_upgrade(until);
    release.send(()).unwrap();
    to_the_end(&mut tool, &ctx);
    assert_eq!(notices(&requests), []);
}

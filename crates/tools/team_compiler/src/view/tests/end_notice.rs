//! The status bar's notice at a compile's end (TC-GUI-51): the exports it compiled, or that
//! the log says why there are none.

use studio_core::{
    ActionEffect, Notice, NoticeAction, NoticeKind, PipelineEvent, PipelineEventEnvelope, RunId,
};

use super::run_cells::started;
use super::save_question::notices;
use super::*;
use crate::Asked;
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

/// `files` files written and `skipped` exports refused whole: the run's `Complete`.
fn run_complete(files: usize, skipped: usize) -> PipelineEvent {
    PipelineEvent::Complete {
        success: skipped == 0,
        files_written: files,
        bytes_written: 0,
        skipped_exports: skipped,
        skipped_folders: 0,
        duplicates: 0,
        folders_with_errors: 0,
    }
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
            [Notice {
                text: text.to_owned(),
                kind: NoticeKind::Success,
                action: Some(NoticeAction {
                    label: "Open output".to_owned(),
                    effect: ActionEffect::OpenFolder(root.join("output")),
                }),
            }]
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
        // Refused before it compiled, then an install that failed with the CPKs left in the
        // output folder.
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

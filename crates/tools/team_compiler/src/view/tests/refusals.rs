//! A click that could not do what it is for: the reason is the log's last line and, since the log
//! may be collapsed, a notice too.

use std::io;

use aesthetics_export::ExportCoverage;
use studio_core::{Notice, NoticeKind, RestartRefusal};

use super::launch_pes::{finish_run, no_pes};
use super::save_question::notices;
use super::*;
use crate::testing::tool_context_with_requests;
use crate::{Asked, FixClick, fixes, row_actions::RowAction};

/// The launcher of a game that does not start.
fn no_start() -> crate::Launcher {
    Box::new(|_| Err(io::Error::other("the game refused to start")))
}

/// The notice of an Error saying `text`, with no action.
fn error(text: &str) -> Notice {
    Notice {
        text: text.to_owned(),
        kind: NoticeKind::Error,
        action: None,
    }
}

// TC-GUI-08, TC-GUI-11, TC-GUI-36, TC-GUI-38, TC-GUI-48
#[test]
fn a_refused_click_is_a_line_in_the_log_and_a_notice_and_the_log_stays_collapsed() {
    type Click = fn(&mut Tool, &ToolContext);
    let temp = sandbox("view_refusals");
    let root = temp.path();
    list_teams(root);
    // Each rename's new name is taken, no output folder can be made in a file, and there is no
    // PES folder.
    for (export, player) in [
        ("co Map", "05 - B"),
        ("co Full Map", "05 - B"),
        ("a Midcup Cup", "15_Snuffy"),
        ("a Midcup Cup", "15 - Snuffy"),
    ] {
        add_player(root, export, player);
    }
    fs::write(root.join("blocker"), b"").unwrap();
    let folder = root.join("blocker/out");
    let setting = format!("[compiler]\noutput_folder_path = '{}'\n", folder.display());
    let (ctx, requests) = tool_context_with_requests(root, &setting);
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = no_start();
    first_check(&mut tool, &ctx, &mut Headless::new());
    tool.log_panel.collapse();

    let clicks: [(&str, Click, &str); 7] = [
        (
            "a row's button",
            |tool, ctx| {
                let tag = RowAction::Tag(ExportCoverage::Full);
                tool.act_on_export(ctx, "co Map", tag);
            },
            "cannot rename, because the new name is already taken: co Map to co Full Map",
        ),
        (
            "a finding's button",
            |tool, ctx| {
                let row = keyed(tool.rows(), "a Midcup Cup");
                let mut findings = row.label.messages.iter();
                let finding = findings.find(|finding| fixes::button(row, finding).is_some());
                let click = FixClick {
                    row: row.key.clone(),
                    finding: finding.expect("the folder's name has its fix").clone(),
                };
                tool.fix_finding(ctx, &click);
            },
            "cannot rename, because the new name is already taken: 15_Snuffy to 15 - Snuffy",
        ),
        (
            "Upgrade DpFileList",
            |tool, ctx| tool.start(ctx, Asked::Upgrade),
            "upgrade-dpfl works in the game's download folder",
        ),
        (
            "Open output folder",
            |tool, ctx| tool.open_output_folder(ctx),
            "cannot create the output folder ",
        ),
        (
            "Launch PES",
            |tool, ctx| tool.start(ctx, Asked::Game(PesVersion::Pes21)),
            "cannot start ",
        ),
        (
            "a restart held by another tool",
            |tool, ctx| {
                tool.asked = Some(Asked::Upgrade);
                tool.restart_refused(RestartRefusal::Held("Save editor"), ctx);
            },
            "Writing to the game folder needs the app restarted as administrator.",
        ),
        (
            "a restart that failed",
            |tool, ctx| {
                tool.asked = Some(Asked::Upgrade);
                tool.restart_refused(RestartRefusal::Failed("no prompt".to_owned()), ctx);
            },
            "cannot restart the app as administrator: no prompt",
        ),
    ];
    assert_eq!(notices(&requests), [], "premise");
    for (name, click, start) in clicks {
        let before = tool.run_log.texts();
        click(&mut tool, &ctx);
        let after = tool.run_log.texts();
        assert_eq!(after.len(), before.len() + 1, "{name}: one line");
        let line = after[before.len()].strip_prefix("Error - ").unwrap();
        assert!(line.starts_with(start), "{name}: {line}");
        assert_eq!(notices(&requests), [error(line)], "{name}: one notice");
        assert!(!tool.log_panel.is_expanded(), "{name}");
    }
}

// The grid shows what the compile did, and nothing but the notice shows that no game came.
// TC-GUI-37
#[test]
fn a_game_that_does_not_start_at_a_compile_s_end_takes_the_place_of_the_compile_s_notice() {
    let temp = crate::testing::scratch("view_refusals_run_end");
    let run_pes = "[compiler]\nrun_pes = true\n";
    let (ctx, requests) = tool_context_with_requests(temp.path(), run_pes);
    let mut tool = Tool::with_running_probe(no_pes);
    tool.launcher = no_start();
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until).for_game(&ctx);
    finish_run(&mut tool, &ctx, release, true);
    let exe = ctx.common().pes_folder().join("PES2021.exe");
    let start = format!("cannot start {}: the game refused to start", exe.display());
    let shown = notices(&requests);
    assert_eq!(shown.len(), 2, "the compile's, then the game's: {shown:?}");
    assert_eq!(shown[1], error(&start));
}

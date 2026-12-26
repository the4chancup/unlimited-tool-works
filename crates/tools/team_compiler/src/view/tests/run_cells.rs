//! The run's outcomes over the grid's cells: each cell turns done, done with
//! warnings or done with errors as its tasks end, the team label takes its
//! export's outcome, and a run that wrote nothing leaves none.

use std::borrow::Cow;

use studio_core::{FolderStatus, PipelineEvent, Severity};
use teams_list::{TeamId, TeamName};
use vtree::ScopePath;

use super::*;
use crate::id_cell::Note;
use crate::messages::TOOL_ID;

mod bar;
mod outcomes;
mod rings;
mod steps;

/// `root`'s `co Midcup Map` export: players 01, 03 and 07 — 07's `fpc_on`/`fpc_off`
/// pair gives his cell an Error ring — and the goalkeeper kit, completed for PES 21.
fn compiling(
    test: &str,
    build: impl FnOnce(&Path),
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    crossbeam_channel::Sender<()>,
) {
    let temp = sandbox(test);
    let root = temp.path();
    list_teams(root);
    for folder in ["01 - A", "03 - B", "07 - C"] {
        add_player(root, "co Midcup Map", folder);
    }
    add_file(root, "co Midcup Map/Players/07 - C/fpc_on", b"");
    add_file(root, "co Midcup Map/Players/07 - C/fpc_off", b"");
    add_kit(root, "co Midcup Map", "g1");
    complete(&root.join("exports/co Midcup Map"), PesVersion::Pes21, &[]);
    build(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let (release, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    // The in-flight log knows no rows: the check's labels head a run's lines and
    // name the exports the grid has a row for.
    tool.run_log
        .set_check(tool.live_check.rows(), tool.live_check.list_findings());
    (temp, ctx, tool, release)
}

/// Ends the in-flight run and the check its end starts, leaving nothing running.
fn end_run(tool: &mut Tool, ctx: &ToolContext, release: crossbeam_channel::Sender<()>) {
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

/// `export_id`'s `ExportStarted`, `display_name` the row's key.
pub(super) fn started(export_id: u64, display_name: &str) -> PipelineEvent {
    PipelineEvent::ExportStarted {
        export_id: ExportId(export_id),
        display_name: display_name.to_owned(),
    }
}

/// A task's `FolderStatus` on `path` of export `export_id`.
fn status(export_id: u64, path: &str, status: FolderStatus) -> PipelineEvent {
    PipelineEvent::FolderStatus {
        export_id: ExportId(export_id),
        path: ScopePath::new(path).unwrap(),
        status,
    }
}

/// The export `export_id` left the run.
fn processed(export_id: u64) -> PipelineEvent {
    PipelineEvent::ExportProcessed {
        export_id: ExportId(export_id),
    }
}

/// `files` files written: the run's `Complete`.
fn written(files: usize) -> PipelineEvent {
    run_complete(files, 0)
}

/// `files` files written and `skipped` exports refused whole: the run's `Complete`.
pub(super) fn run_complete(files: usize, skipped: usize) -> PipelineEvent {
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

/// A run finding of `code` at `severity`, scoped `scope`.
fn finding(code: &'static str, severity: Severity, scope: Scope) -> PipelineEvent {
    PipelineEvent::Message(Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code),
        },
        severity,
        disposition: Disposition::Keep,
        scope,
        context: Vec::new(),
    })
}

/// The run's finding of `code` that dropped the export `export_id` whole.
fn dropped(code: &'static str, export_id: u64) -> PipelineEvent {
    PipelineEvent::Message(Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code),
        },
        severity: Severity::Error,
        disposition: Disposition::DropExport,
        scope: Scope::Export {
            export_id: ExportId(export_id),
        },
        context: Vec::new(),
    })
}

/// `export`'s players `folders` and its `g1` kit, completed for PES 21: an export
/// whose cells carry no check ring, so a label test's outcome comes from the run
/// alone.
fn ringless_export(root: &Path, export: &str, folders: &[&str]) {
    for folder in folders {
        add_player(root, export, folder);
    }
    add_kit(root, export, "g1");
    complete(&root.join("exports").join(export), PesVersion::Pes21, &[]);
}

/// The `(state, outline)` of `cell`.
pub(super) fn look(cell: &Cell) -> (CellState, Option<Outline>) {
    (cell.state, cell.outline)
}

/// Whether no cell of `row`, its label included, carries a check ring.
fn ringless(row: &Row) -> bool {
    export_grid::cell_places(row).all(|(_, cell)| cell.outline.is_none())
}

/// `row`'s team label's `(state, outline)`.
pub(super) fn label_look(row: &Row) -> (CellState, Option<Outline>) {
    look(&row.label)
}

/// `compiling`'s scene with player 01's task `Processing`, its events placed: the cell
/// in flight, unstamped until a frame of the window stamps it.
fn in_flight(
    test: &str,
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    crossbeam_channel::Sender<()>,
    String,
) {
    let (temp, ctx, mut tool, release) = compiling(test, |_| {});
    let place = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 1).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    (temp, ctx, tool, release, place)
}

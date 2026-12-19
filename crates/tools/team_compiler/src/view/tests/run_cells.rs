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
    tool.live_check.start(&ctx);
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
fn started(export_id: u64, display_name: &str) -> PipelineEvent {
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
    PipelineEvent::Complete {
        success: true,
        files_written: files,
        bytes_written: 0,
        skipped_exports: 0,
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

// TC-GUI-12
#[test]
fn a_cell_keeps_its_check_state_while_its_task_is_in_flight_and_shows_done_when_it_ends() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_one_task", |_| {});
    let place = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 1).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "a task in flight keeps the check's look"
        );
    }
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None)
        );
    }
    end_run(&mut tool, &ctx, release);
}

// A member would see a cell keep a ring while its folder still has a task going, or lose the ring a failed task earned.
// TC-GUI-12
#[test]
fn a_failed_task_s_cell_has_the_run_ring_while_another_task_runs() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_error_in_flight", |_| {});
    let (place, check_look) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        (cell.place.clone(), look(cell))
    };
    assert_eq!(
        check_look,
        (CellState::FullOk, None),
        "premise: player 01's cell is clean"
    );
    // The sequence a failed folder task sends (`compile.rs`): its dropping finding,
    // then its `Error` status, while the folder's other task still runs.
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Processing),
        PipelineEvent::Message(Message {
            code: MessageCode {
                tool_id: TOOL_ID,
                code: Cow::Borrowed("folder_pack_failed"),
            },
            severity: Severity::Error,
            disposition: Disposition::DropFolder,
            scope: Scope::Folder {
                export_id: ExportId(1),
                path: ScopePath::new(&place).unwrap(),
            },
            context: Vec::new(),
        }),
        status(1, &place, FolderStatus::Error),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        assert_eq!(
            look(cell),
            (check_look.0, Some(Outline::Error)),
            "the failed task's finding rings the cell while another task runs"
        );
        assert!(
            cell.run_ring,
            "the ring is the run's while a task is in flight"
        );
    }
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        assert_eq!(
            look(cell),
            (check_look.0, Some(Outline::Error)),
            "the failed task's ring shows once no task is in flight"
        );
        assert!(cell.run_ring, "the ring is the run's once every task ended");
    }
    end_run(&mut tool, &ctx, release);
}

// A member would see the check's ring counted as the run's.
// TC-GUI-12
#[test]
fn a_cell_ringed_by_the_check_alone_has_no_run_ring() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_check_ring", |_| {});
    let (place, check_look) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 7).unwrap();
        (cell.place.clone(), look(cell))
    };
    assert_eq!(
        check_look.1,
        Some(Outline::Error),
        "premise: player 07's cell carries the check's Error ring"
    );
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 7).unwrap();
        assert_eq!(
            look(cell),
            check_look,
            "a task in flight keeps the check's look"
        );
        assert!(
            !cell.run_ring,
            "the ring the check gave is not drawn as the run's"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_cell_s_check_ring_raises_its_outcome() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_ring", |root| {
        add_kit(root, "co Midcup Map", "p1 - Home");
        add_file(root, "co Midcup Map/Kits/p1 - Home/icon_99", b"");
    });
    let (player_place, kit_place) = {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        (
            player(team, 7).unwrap().place.clone(),
            kit(team, 1).unwrap().place.clone(),
        )
    };
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(player(team, 7).unwrap().outline, Some(Outline::Error));
        assert_eq!(kit(team, 1).unwrap().outline, Some(Outline::Warning));
    }
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &player_place, FolderStatus::Processing),
        status(1, &player_place, FolderStatus::Done),
        status(1, &kit_place, FolderStatus::Processing),
        status(1, &kit_place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(
            look(player(team, 7).unwrap()),
            (CellState::DoneWithErrors, None),
            "an Error ring raises Done to done with errors"
        );
        assert_eq!(
            look(kit(team, 1).unwrap()),
            (CellState::DoneWithWarnings, None),
            "a Warning ring raises Done to done with warnings"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_cell_shows_the_worst_outcome_once_all_its_tasks_end() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_worst", |_| {});
    // A folder's tasks report its own path: its Models and Textures tasks alike.
    let folder = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 1).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &folder, FolderStatus::Processing),
        status(1, &folder, FolderStatus::Processing),
        status(1, &folder, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "tasks in flight keep the check's look"
        );
    }
    // Done, then done with errors, then done with warnings: the worst is neither the
    // first nor the latest.
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "two tasks still in flight keep the check's look"
        );
    }
    tool.run_log.append_test_events([
        status(1, &folder, FolderStatus::DoneWithErrors),
        status(1, &folder, FolderStatus::DoneWithWarning),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::DoneWithErrors, None),
            "the worst ended outcome shows"
        );
    }
    // A task in flight again shows the check's look; its Done brings the worst back.
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Processing)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "a task in flight shows the check's look again"
        );
    }
    tool.run_log
        .append_test_events([status(1, &folder, FolderStatus::Done)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::DoneWithErrors, None),
            "the ended outcomes' worst stands once the new task ended"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_failed_task_keeps_the_check_state_under_an_error_ring_and_a_portraits_task_shows_done() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_error", |root| {
        let portrait =
            fs::read(tracer().join("Players/05 - The Chad Stormworks Player/portrait.dds"))
                .unwrap();
        add_file(root, "co Midcup Map/Portraits/03.dds", &portrait);
        ringless_export(root, "a Midcup Grid", &["01 - A"]);
    });
    let (a_kit_place, a_kit_before, portraits_place) = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        assert!(
            ringless(a),
            "premise: /a/'s cells and label carry no check ring"
        );
        (
            kit(a, 0).unwrap().place.clone(),
            look(kit(a, 0).unwrap()),
            // A real portrait task names a file under `Portraits/`, not the folder.
            format!("{}/03.dds", portraits(row(rows, "/co/")).unwrap().place),
        )
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        status(2, &a_kit_place, FolderStatus::Processing),
        status(2, &a_kit_place, FolderStatus::Error),
        status(1, &portraits_place, FolderStatus::Processing),
        status(1, &portraits_place, FolderStatus::Done),
        processed(1),
        processed(2),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(kit(row(rows, "/a/"), 0).unwrap()),
            (a_kit_before.0, Some(Outline::Error)),
            "a failed task keeps the check's state under an Error ring"
        );
        assert_eq!(
            look(portraits(row(rows, "/co/")).unwrap()),
            (CellState::Done, None),
            "the portraits cell's task ended Done"
        );
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithErrors, None),
            "the export's failed task makes its label done with errors"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_label_shows_its_export_s_outcome_once_the_export_is_processed() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_label", |root| {
        // `/3/` (701) joins the list `compiling` wrote, so its export is not
        // blocked as a team the list lacks.
        write_teams_list(root, "792\t/egg/\n701\t/3/\n");
        ringless_export(root, "a Midcup Grid", &["01 - A", "03 - B"]);
        ringless_export(root, "3 Midcup Grid", &["01 - A"]);
    });
    // `/a/`'s cells end done, done with errors, done in drawing order, the worst
    // neither first nor last; `/3/`'s all end done; `/co/` is processed with no
    // task outcome, and `/egg/` (the sandbox's own) gets no event.
    let (a_places, three_places, before) = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        let three = row(rows, "/3/");
        for team in [a, three] {
            assert!(
                ringless(team),
                "premise: the row's cells and label carry no check ring"
            );
        }
        (
            [
                player(a, 1).unwrap().place.clone(),
                player(a, 3).unwrap().place.clone(),
                kit(a, 0).unwrap().place.clone(),
            ],
            [
                player(three, 1).unwrap().place.clone(),
                kit(three, 0).unwrap().place.clone(),
            ],
            ["/co/", "/a/", "/3/", "/egg/"].map(|name| label_look(row(rows, name))),
        )
    };
    let mut events = vec![
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        started(3, "3 Midcup Grid"),
    ];
    for (place, outcome) in a_places.iter().zip([
        FolderStatus::Done,
        FolderStatus::DoneWithErrors,
        FolderStatus::Done,
    ]) {
        events.push(status(2, place, FolderStatus::Processing));
        events.push(status(2, place, outcome));
    }
    for place in &three_places {
        events.push(status(3, place, FolderStatus::Processing));
        events.push(status(3, place, FolderStatus::Done));
    }
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            ["/co/", "/a/", "/3/", "/egg/"].map(|name| label_look(row(rows, name))),
            before,
            "before ExportProcessed a label is unchanged, and so is the label of a row no \
             task reached"
        );
    }
    tool.run_log
        .append_test_events([processed(1), processed(2), processed(3)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/co/")),
            before[0],
            "/co/ was processed with no task outcome: its label is kept"
        );
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithErrors, None),
            "a cell ending done with errors between cells ending done makes its label so"
        );
        assert_eq!(
            label_look(row(rows, "/3/")),
            (CellState::Done, None),
            "cells all ending done make their label done"
        );
        assert_eq!(
            label_look(row(rows, "/egg/")),
            before[3],
            "a row the run never reached keeps its label"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_run_s_finding_lands_last_in_its_cell_s_messages() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_finding", |root| {
        add_file(root, "co Midcup Map/Players/03 - B/notes.exe", b"");
    });
    let (place, check_messages) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 3).unwrap();
        (cell.place.clone(), cell.messages.len())
    };
    assert!(
        check_messages > 0,
        "premise: the check gave the cell a message"
    );
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        finding(
            "model_repacked",
            Severity::Info,
            Scope::Folder {
                export_id: ExportId(1),
                path: ScopePath::new(&place).unwrap(),
            },
        ),
        finding(
            "kit_repacked",
            Severity::Info,
            Scope::Export {
                export_id: ExportId(1),
            },
        ),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        let cell = player(team, 3).unwrap();
        assert_eq!(cell.messages.len(), check_messages + 1);
        assert_eq!(
            cell.messages.last().unwrap().code.code.as_ref(),
            "model_repacked"
        );
        assert_eq!(
            team.label.messages.last().unwrap().code.code.as_ref(),
            "kit_repacked",
            "an export-scoped finding lands last in the label's messages"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_outcomes_stay_through_the_check_the_run_s_end_starts_until_the_next_compile() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_outcomes_stay", install_pes);
    let (place, check_look, dropped) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        let dropped = player(row(rows, "/co/"), 3).unwrap();
        assert_eq!(dropped.outline, None, "premise: the check gave 03 no ring");
        (cell.place.clone(), look(cell), dropped.place.clone())
    };
    // 03's task fails and drops its folder: the run leaves it in its check colour with an
    // Error ring.
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Done),
        status(1, &dropped, FolderStatus::Processing),
        status(1, &dropped, FolderStatus::Error),
        written(3),
    ]);
    tool.tick(&ctx);
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert!(
        tool.live_check.is_running(),
        "premise: the run's end started a check, which no tick has polled yet"
    );
    let mut window = Headless::new();
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        studio_core::theme::palette(&visuals).grid_done,
        "the outcome is painted while that check runs"
    );
    let dropped_rect = cell_rect(&nodes, "03");
    assert!(
        window.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            egui::Shape::Rect(rect)
                if rect.rect == dropped_rect && rect.stroke.color == visuals.error_fg_color
        )),
        "the dropped folder's Error ring is painted while that check runs"
    );
    finish_check(&mut tool, &ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcomes outlive the check the run's end starts"
        );
    }
    tool.run_log
        .start_compile(&ctx, crate::cli::Mode::Normal, Vec::new);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            check_look,
            "the next compile's start clears them before any tick"
        );
    }
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// TC-GUI-13
#[test]
fn a_run_that_wrote_nothing_leaves_every_cell_at_its_check_state() {
    for (index, files) in [Some(0), None].into_iter().enumerate() {
        let (_temp, ctx, mut tool, release) =
            compiling(&format!("run_cells_wrote_nothing_{index}"), |_| {});
        let (place, checks) = {
            let rows = tool.rows();
            let team = row(rows, "/co/");
            (
                player(team, 1).unwrap().place.clone(),
                [
                    look(player(team, 1).unwrap()),
                    look(player(team, 7).unwrap()),
                    look(kit(team, 0).unwrap()),
                    label_look(team),
                ],
            )
        };
        let mut events = vec![
            started(1, "co Midcup Map"),
            status(1, &place, FolderStatus::Processing),
            status(1, &place, FolderStatus::Done),
            processed(1),
        ];
        if let Some(files) = files {
            events.push(written(files));
        }
        tool.run_log.append_test_events(events);
        tool.tick(&ctx);
        {
            let rows = tool.rows();
            assert_eq!(
                look(player(row(rows, "/co/"), 1).unwrap()),
                (CellState::Done, None),
                "files {files:?}: the outcome showed while the run was in flight"
            );
        }
        end_run(&mut tool, &ctx, release);
        {
            let rows = tool.rows();
            let team = row(rows, "/co/");
            assert_eq!(
                [
                    look(player(team, 1).unwrap()),
                    look(player(team, 7).unwrap()),
                    look(kit(team, 0).unwrap()),
                    label_look(team),
                ],
                checks,
                "files {files:?}: a run that wrote nothing leaves no outcome"
            );
        }
    }
}

// TC-GUI-12
#[test]
fn an_id_note_and_a_run_s_outcome_are_both_drawn_whichever_came_first() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_notes", |root| {
        add_player(root, "a Midcup Grid", "01 - A");
        add_kit(root, "a Midcup Grid", "g1");
        complete(&root.join("exports/a Midcup Grid"), PesVersion::Pes21, &[]);
    });
    let in_use = || Note::InUse {
        id: TeamId::new(702).unwrap(),
        holder: TeamName::new("a").unwrap(),
    };
    let (co_place, a_place) = {
        let rows = tool.rows();
        (
            player(row(rows, "/co/"), 1).unwrap().place.clone(),
            player(row(rows, "/a/"), 1).unwrap().place.clone(),
        )
    };
    // The note first, the outcomes second: /co/'s own cell and /a/'s.
    tool.id_notes
        .set("co Midcup Map", Some(in_use()), tool.live_check.rows());
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &co_place, FolderStatus::Processing),
        status(1, &co_place, FolderStatus::Done),
        started(2, "a Midcup Grid"),
        status(2, &a_place, FolderStatus::Processing),
        status(2, &a_place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Messages(_)),
            "the note's question stands in place of the cells"
        );
        assert_eq!(
            look(player(row(rows, "/a/"), 1).unwrap()),
            (CellState::Done, None)
        );
    }
    // The note lifted, the noted row's own cell shows the outcome its run sent.
    tool.id_notes
        .set("co Midcup Map", None, tool.live_check.rows());
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Lines(_)),
            "the note taken away is drawn"
        );
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the noted row's own cell took the outcome"
        );
    }
    // Then the note again once the outcome is drawn, and lifted once more.
    tool.id_notes
        .set("co Midcup Map", Some(in_use()), tool.live_check.rows());
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Messages(_)),
            "a note entered after the outcomes is drawn"
        );
        assert_eq!(
            look(player(row(rows, "/a/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcome stays"
        );
    }
    tool.id_notes
        .set("co Midcup Map", None, tool.live_check.rows());
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::Done, None),
            "the outcome outlives the note either way round"
        );
    }
    end_run(&mut tool, &ctx, release);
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

// TC-GUI-12
#[test]
fn a_cell_in_flight_is_stamped_at_the_frames_time_once_and_forgets_it_at_done() {
    let (_temp, ctx, mut tool, release, place) = in_flight("run_cells_stamp");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let stamped = window.ctx.input(|input| input.time);
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            Some(stamped),
            "the frame's egui time stamps the cell first drawn in flight"
        );
    }
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            Some(stamped),
            "a later frame keeps the first stamp"
        );
    }
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    {
        let rows = tool.rows();
        assert_eq!(
            player(row(rows, "/co/"), 1).unwrap().processing_since,
            None,
            "the cell left flight: its time is forgotten"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_label_s_own_task_ends_done_with_warnings() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_label_task", |root| {
        ringless_export(root, "a Midcup Grid", &["01 - A"]);
    });
    // `/a/`'s cells all end done; its logo task — the path `TaskKind::Logo` names,
    // which `target` places on the label — ends done with warnings.
    let a_places = {
        let rows = tool.rows();
        let a = row(rows, "/a/");
        [
            player(a, 1).unwrap().place.clone(),
            kit(a, 0).unwrap().place.clone(),
        ]
    };
    let mut events = vec![started(2, "a Midcup Grid")];
    for place in &a_places {
        events.push(status(2, place, FolderStatus::Processing));
        events.push(status(2, place, FolderStatus::Done));
    }
    events.push(status(2, "logo.png", FolderStatus::Processing));
    events.push(status(2, "logo.png", FolderStatus::DoneWithWarning));
    events.push(processed(2));
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithWarnings, None),
            "the label's own task ending done with warnings makes its label so"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_run_s_finding_raises_a_ring_and_never_lowers_one() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_run_ring", |_| {});
    let (place, seven_place, label_before, seven_before) = {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(
            label_look(team).1,
            None,
            "premise: /co/'s label carries no ring"
        );
        assert_eq!(
            look(player(team, 7).unwrap()).1,
            Some(Outline::Error),
            "premise: player 07's check ring is Error"
        );
        (
            player(team, 3).unwrap().place.clone(),
            player(team, 7).unwrap().place.clone(),
            label_look(team),
            look(player(team, 7).unwrap()),
        )
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        finding(
            "deep_check_failed",
            Severity::Error,
            Scope::Folder {
                export_id: ExportId(1),
                path: ScopePath::new(&place).unwrap(),
            },
        ),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 3).unwrap()),
            (CellState::FullOk, Some(Outline::Error)),
            "a run's Error finding raises its cell's ring as a check finding does"
        );
    }
    // An export-scoped Error finding rings the label too, its state kept.
    tool.run_log.append_test_events([finding(
        "pack_failed",
        Severity::Error,
        Scope::Export {
            export_id: ExportId(1),
        },
    )]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/co/")),
            (label_before.0, Some(Outline::Error)),
            "a run's Error finding rings the label without touching its state"
        );
    }
    // A Warning finding on 07's folder never lowers his check's Error ring.
    tool.run_log.append_test_events([finding(
        "model_repacked",
        Severity::Warning,
        Scope::Folder {
            export_id: ExportId(1),
            path: ScopePath::new(&seven_place).unwrap(),
        },
    )]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 7).unwrap()),
            seven_before,
            "a run's Warning finding never lowers a cell's Error ring"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_done_cell_is_painted_in_the_done_fill() {
    let (_temp, ctx, mut tool, release, place) = in_flight("run_cells_painted");
    tool.run_log
        .append_test_events([status(1, &place, FolderStatus::Done)]);
    tool.tick(&ctx);
    let mut window = Headless::new();
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let done_fill = studio_core::theme::palette(&visuals).grid_done;
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        painted_fill(&window, cell_rect(&nodes, "01")),
        done_fill,
        "the cell the run ended done is painted in the done fill, not the check's"
    );
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn a_frame_with_nothing_new_leaves_the_run_cells_version() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_version");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let version = tool.run_log.run_cells().version();
    let built = tool.shown_rows.rows.as_ptr();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        tool.run_log.run_cells().version(),
        version,
        "a frame that stamps nothing moves no version"
    );
    // A rebuild makes its rows while the old ones are still held, so rebuilt rows sit
    // elsewhere.
    assert_eq!(
        tool.shown_rows.rows.as_ptr(),
        built,
        "a frame that stamps nothing rebuilds no row"
    );
    end_run(&mut tool, &ctx, release);
}

// Two cells set off on different frames each keep their own frame's time, so their bars
// do not move in step.
// TC-GUI-12
#[test]
fn a_second_cell_in_flight_takes_its_own_frame_s_stamp() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_two");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let first = window.ctx.input(|input| input.time);
    let third = {
        let rows = tool.rows();
        player(row(rows, "/co/"), 3).unwrap().place.clone()
    };
    tool.run_log
        .append_test_events([status(1, &third, FolderStatus::Processing)]);
    tool.tick(&ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let second = window.ctx.input(|input| input.time);
    assert!(second > first, "premise: the second frame's time is later");
    {
        let rows = tool.rows();
        let co = row(rows, "/co/");
        assert_eq!(
            player(co, 1).unwrap().processing_since,
            Some(first),
            "the first cell keeps its own stamp"
        );
        assert_eq!(
            player(co, 3).unwrap().processing_since,
            Some(second),
            "the second cell takes the frame that first found it in flight"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// The frame that stamps a cell moves the version itself, so the rows are rebuilt with its
// time even when nothing else changed since the last rebuild.
// TC-GUI-12
#[test]
fn a_frame_that_stamps_a_cell_moves_the_run_cells_version() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_moves");
    tool.rows();
    let version = tool.run_log.run_cells().version();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        tool.run_log.run_cells().version() > version,
        "a stamp the shown rows do not hold yet rebuilds them"
    );
    end_run(&mut tool, &ctx, release);
}

// A referee past the 23rd is drawn on the export's second line, and his task's outcome
// reaches that cell.
// TC-GUI-12, TC-GUI-20
#[test]
fn a_referee_on_the_second_line_shows_his_task_s_outcome() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_referee_line", |root| {
        add_file(root, "refs Cup/players.txt", b"01 A\n35 B\n");
        add_player(root, "refs Cup", "A");
        add_player(root, "refs Cup", "B");
    });
    let place = {
        let rows = tool.rows();
        player(row(rows, "/refs/"), 35).unwrap().place.clone()
    };
    tool.run_log.append_test_events([
        started(2, "refs Cup"),
        status(2, &place, FolderStatus::Processing),
        status(2, &place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let referees = row(rows, "/refs/");
        assert_eq!(
            look(player(referees, 35).unwrap()),
            (CellState::Done, None),
            "the second line's cell takes its task's outcome"
        );
    }
    end_run(&mut tool, &ctx, release);
}

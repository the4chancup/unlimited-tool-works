//! The rings and messages a run's findings and failed tasks give the cells and the label.

use super::*;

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

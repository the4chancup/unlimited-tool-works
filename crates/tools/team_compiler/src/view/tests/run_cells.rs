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

/// The `(state, outline)` of `cell`.
fn look(cell: &Cell) -> (CellState, Option<Outline>) {
    (cell.state, cell.outline)
}

/// `row`'s team label's `(state, outline)`.
fn label_look(row: &Row) -> (CellState, Option<Outline>) {
    look(&row.label)
}

/// `test`'s sandbox with `build`'s exports added, its PES installed, the window's first
/// check ended and the frame after it drawn: the state a Compile click starts from.
fn checked_window(
    test: &str,
    build: impl FnOnce(&Path),
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    Headless,
    Vec<egui::accesskit::Node>,
) {
    let temp = sandbox(test);
    let root = temp.path();
    install_pes(root);
    build(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    (temp, ctx, tool, window, nodes)
}

/// The Compile click on `nodes`, its run polled to its end and the check that end starts
/// finished: the state the run's outcomes are read from.
fn compile(
    window: &mut Headless,
    nodes: &[egui::accesskit::Node],
    tool: &mut Tool,
    ctx: &ToolContext,
) {
    click_labeled(window, nodes, "Compile", tool, ctx);
    assert!(tool.run_log.is_running(), "the Compile click started a run");
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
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
    let (folder, portrait) = {
        let rows = tool.rows();
        let place = player(row(rows, "/co/"), 1).unwrap().place.clone();
        (place.clone(), format!("{place}/portrait.dds"))
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &folder, FolderStatus::Processing),
        status(1, &portrait, FolderStatus::Processing),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "two tasks in flight keep the check's look"
        );
    }
    tool.run_log
        .append_test_events([status(1, &portrait, FolderStatus::DoneWithErrors)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            look(player(row(rows, "/co/"), 1).unwrap()),
            (CellState::FullOk, None),
            "one task still in flight keeps the check's look"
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
            "the worst ended outcome shows"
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
    });
    let (kit_place, portraits_place) = {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        (
            kit(team, 0).unwrap().place.clone(),
            portraits(team).unwrap().place.clone(),
        )
    };
    let kit_before = {
        let rows = tool.rows();
        look(kit(row(rows, "/co/"), 0).unwrap())
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &kit_place, FolderStatus::Processing),
        status(1, &kit_place, FolderStatus::Error),
        status(1, &portraits_place, FolderStatus::Processing),
        status(1, &portraits_place, FolderStatus::Done),
    ]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        let team = row(rows, "/co/");
        assert_eq!(
            look(kit(team, 0).unwrap()),
            (kit_before.0, Some(Outline::Error)),
            "a failed task keeps the check's state under an Error ring"
        );
        assert_eq!(
            look(portraits(team).unwrap()),
            (CellState::Done, None),
            "the portraits cell's task ended Done"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_label_shows_its_export_s_outcome_once_the_export_is_processed() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_label", |root| {
        for export in ["a Midcup Grid", "egg Midcup Grid"] {
            add_player(root, export, "01 - A");
            add_kit(root, export, "g1");
            complete(&root.join("exports").join(export), PesVersion::Pes21, &[]);
        }
    });
    // `/co/`'s cells all end Done, player 07's raised by his Error ring; `/a/`'s end
    // Done and its own task, the logo's, done with warnings; `/egg/` gets no task.
    let (co_places, a_places, before) = {
        let rows = tool.rows();
        let co = row(rows, "/co/");
        let a = row(rows, "/a/");
        (
            [1, 3, 7].map(|slot| player(co, slot).unwrap().place.clone()),
            [
                player(a, 1).unwrap().place.clone(),
                kit(a, 0).unwrap().place.clone(),
                "logo.png".to_owned(),
            ],
            ["/co/", "/a/", "/egg/"].map(|name| label_look(row(rows, name))),
        )
    };
    let mut events = vec![
        started(1, "co Midcup Map"),
        started(2, "a Midcup Grid"),
        started(3, "egg Midcup Grid"),
    ];
    for place in &co_places {
        events.push(status(1, place, FolderStatus::Processing));
        events.push(status(1, place, FolderStatus::Done));
    }
    for (place, outcome) in a_places.iter().zip([
        FolderStatus::Done,
        FolderStatus::Done,
        FolderStatus::DoneWithWarning,
    ]) {
        events.push(status(2, place, FolderStatus::Processing));
        events.push(status(2, place, outcome));
    }
    events.push(processed(3));
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            ["/co/", "/a/", "/egg/"].map(|name| label_look(row(rows, name))),
            before,
            "before ExportProcessed a label is unchanged, and so is the label of a row no \
             task reached"
        );
    }
    tool.run_log
        .append_test_events([processed(1), processed(2)]);
    tool.tick(&ctx);
    {
        let rows = tool.rows();
        assert_eq!(
            label_look(row(rows, "/co/")),
            (CellState::DoneWithErrors, None),
            "a cell showing done with errors, raised by its ring, makes its label so"
        );
        assert_eq!(
            label_look(row(rows, "/a/")),
            (CellState::DoneWithWarnings, None),
            "the label's own task counts"
        );
        assert_eq!(
            label_look(row(rows, "/egg/")),
            before[2],
            "a row no cell of which has an outcome keeps its label"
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
        assert!(
            !team
                .label
                .messages
                .iter()
                .any(|message| message.code.code.as_ref() == "model_repacked"),
            "the finding is the cell's, not the label's"
        );
    }
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-12
#[test]
fn the_outcomes_stay_through_the_check_the_run_s_end_starts_until_the_next_compile() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_outcomes_stay", install_pes);
    let (place, check_look) = {
        let rows = tool.rows();
        let cell = player(row(rows, "/co/"), 1).unwrap();
        (cell.place.clone(), look(cell))
    };
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, &place, FolderStatus::Processing),
        status(1, &place, FolderStatus::Done),
        written(3),
    ]);
    tool.tick(&ctx);
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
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
    let place = {
        let rows = tool.rows();
        player(row(rows, "/a/"), 1).unwrap().place.clone()
    };
    // The note first, the outcome second.
    tool.id_notes
        .set("co Midcup Map", Some(in_use()), tool.live_check.rows());
    tool.run_log.append_test_events([
        started(2, "a Midcup Grid"),
        status(2, &place, FolderStatus::Processing),
        status(2, &place, FolderStatus::Done),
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
    // Then the note again once the outcome is drawn.
    tool.id_notes
        .set("co Midcup Map", None, tool.live_check.rows());
    {
        let rows = tool.rows();
        assert!(
            matches!(row(rows, "/co/").body, RowBody::Lines(_)),
            "the note taken away is drawn"
        );
    }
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
    end_run(&mut tool, &ctx, release);
}

// TC-GUI-14
#[test]
fn a_dropped_export_stays_blocked_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_cells_dropped_export", |root| {
            add_player(root, "v Midcup Map", "03 - B");
        });
    let (v_player, v_label, egg_player) = {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        (
            look(player(v, 3).unwrap()),
            label_look(v),
            look(player(egg, 5).unwrap()),
        )
    };
    assert_eq!(
        v_player,
        (CellState::Blocked, None),
        "premise: /v/ is dropped"
    );
    assert_ne!(
        egg_player,
        (CellState::Done, None),
        "premise: 05 has no compile outcome yet"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        assert_eq!(look(player(egg, 5).unwrap()), (CellState::Done, None));
        assert_eq!(look(player(v, 3).unwrap()), v_player, "/v/ stays blocked");
        assert_eq!(label_look(v), v_label, "/v/'s label keeps its look");
    }

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let cell = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("03"))
        .expect("/v/'s player 03 cell");
    click_on(&mut window, cell, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(
        shows_text(
            &nodes,
            "Blocked: this export is skipped (team_name_unknown)"
        ),
        "the detail window names the export-level cause"
    );
}

// TC-GUI-14
#[test]
fn a_folder_with_a_drop_file_finding_ends_done_with_errors_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) = checked_window("run_cells_drop_file", |root| {
        add_player(root, "egg Midcup Tracer", "07 - B");
        add_file(
            root,
            "egg Midcup Tracer/Players/05 - The Chad Stormworks Player/settings.toml",
            b"name = 5\n",
        );
    });
    let (player05, player07, label) = {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        (
            look(player(egg, 5).unwrap()),
            look(player(egg, 7).unwrap()),
            label_look(egg),
        )
    };
    assert_ne!(
        player05,
        (CellState::DoneWithErrors, None),
        "premise: 05 has no compile outcome yet"
    );
    assert_ne!(
        player07,
        (CellState::Done, None),
        "premise: 07 has no compile outcome yet"
    );
    assert_ne!(
        label,
        (CellState::DoneWithErrors, None),
        "premise: the label has no compile outcome yet"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        assert_eq!(
            look(player(egg, 5).unwrap()),
            (CellState::DoneWithErrors, None)
        );
        assert_eq!(look(player(egg, 7).unwrap()), (CellState::Done, None));
        assert_eq!(label_look(egg), (CellState::DoneWithErrors, None));
    }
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
fn a_frame_with_nothing_new_leaves_the_run_cells_version() {
    let (_temp, ctx, mut tool, release, _place) = in_flight("run_cells_stamp_version");
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let version = tool.run_log.run_cells().version();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        tool.run_log.run_cells().version(),
        version,
        "a frame that stamps nothing rebuilds no row"
    );
    end_run(&mut tool, &ctx, release);
}

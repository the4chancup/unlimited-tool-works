//! A run's outcomes through the steps of the check its end starts.

use super::*;

/// Sends the run's end and ticks until `tool` has seen it, which starts the check after it.
fn end_run_alone(tool: &mut Tool, ctx: &ToolContext, release: &crossbeam_channel::Sender<()>) {
    release.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
}

/// The exports of `copied_in_and_compiled`'s scene: the folder has a player 01, the archive a
/// player 05.
const FOLDER: &str = "a Midcup Grid";
const ARCHIVE: &str = "egg Midcup Cup.7z";

/// `compiling`'s scene with `FOLDER` and `ARCHIVE` copied in after the last check, and compiled by
/// a run that has ended. The last value is how often the rows had been replaced by then: the check
/// after the run is started, and no step of it is waited for.
fn copied_in_and_compiled(test: &str) -> (ScratchFolder, ToolContext, Tool, u64) {
    let (temp, ctx, mut tool, release) = compiling(test, |_| {});
    let root = temp.path();
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    ringless_export(root, FOLDER, &["01 - A"]);
    add_archive(root, "egg Midcup Tracer.7z", ARCHIVE);
    let mut events = Vec::new();
    for (id, export, player) in [
        (1, FOLDER, "Players/01 - A"),
        (2, ARCHIVE, "Players/05 - The Chad Stormworks Player"),
    ] {
        events.extend([
            started(id, export),
            status(id, player, FolderStatus::Processing),
            status(id, player, FolderStatus::Done),
            processed(id),
        ]);
    }
    events.push(written(3));
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    let before = tool.live_check.rows_version();
    end_run_alone(&mut tool, &ctx, &release);
    (temp, ctx, tool, before)
}

// TC-GUI-12
#[test]
fn an_export_copied_in_after_the_last_check_shows_its_outcomes_at_the_step_that_reads_it() {
    let (_temp, ctx, mut tool, before) = copied_in_and_compiled("run_cells_steps_copied_in");
    // The first step, the shallow check's, then /co/'s and /a/'s in either order.
    steps_up_to(&mut tool, &ctx, before + 4);
    let done = (CellState::Done, None);
    let shown = look(player(keyed(tool.rows(), FOLDER), 1).unwrap());
    assert_eq!(shown, done, "the folder's");
    let read = deep_checked(keyed(tool.live_check.rows(), ARCHIVE));
    assert!(!read, "premise: not read");
    next_step(&mut tool, &ctx);
    let shown = look(player(keyed(tool.rows(), ARCHIVE), 5).unwrap());
    assert_eq!(shown, done, "the archive's");
    finish_check(&mut tool, &ctx);
    let shown = look(player(keyed(tool.rows(), ARCHIVE), 5).unwrap());
    assert_eq!(shown, done, "once the check has ended");
}

// TC-GUI-12
#[test]
fn a_run_s_outcomes_wait_for_the_next_check_when_the_one_after_it_is_replaced() {
    let (_temp, ctx, mut tool, before) = copied_in_and_compiled("run_cells_steps_replaced");
    steps_up_to(&mut tool, &ctx, before + 1);
    for export in [FOLDER, ARCHIVE] {
        let read = has_cells(keyed(tool.rows(), export));
        assert!(!read, "premise: {export} has no cells yet");
    }
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    for (export, slot) in [(FOLDER, 1), (ARCHIVE, 5)] {
        let shown = look(player(keyed(tool.rows(), export), slot).unwrap());
        assert_eq!(shown, (CellState::Done, None), "{export}");
    }
}

/// `message` as the run numbered 9 makes it, the check having numbered the export another way.
fn as_the_run_s(message: &Message) -> PipelineEvent {
    let export_id = ExportId(9);
    let scope = match message.scope.clone() {
        Scope::Export { .. } => Scope::Export { export_id },
        Scope::Folder { path, .. } => Scope::Folder { export_id, path },
        Scope::File { path, .. } => Scope::File { export_id, path },
        scope @ (Scope::Run | Scope::RosterEntry { .. }) => panic!("no such finding: {scope:?}"),
    };
    assert_ne!(scope, message.scope, "premise: numbered another way");
    PipelineEvent::Message(Message {
        scope,
        ..message.clone()
    })
}

// A compile makes the check's findings again, each with its button, beside those that only it
// can make. The member mends the files once the check after the compile has ended, or while it
// still reads, once it has listed the exports or read this one. The check before the compile had
// read the export, or not yet: Compile clicked as the window opens.
// TC-GUI-05, TC-GUI-12, TC-GUI-48
#[test]
fn a_run_s_finding_that_the_check_gives_too_goes_once_its_file_is_mended() {
    for read_before in [true, false] {
        for mended in [Mended::Listed, Mended::Read, Mended::Ended] {
            mended_after(read_before, mended);
        }
    }
}

/// When a member mends an export's files, by what the check after a compile has done.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mended {
    /// It has listed the exports.
    Listed,
    /// It has read this export, and others are left.
    Read,
    /// It has ended.
    Ended,
}

/// Mends two files that a compile had findings on, at `mended`, and asserts that the findings
/// go. Without `read_before` no check has read an export when the compile starts.
fn mended_after(read_before: bool, mended: Mended) {
    let export = "co Midcup Map";
    let misnamed = ["Players/03 - B/settings.toml.txt", "players.txt.txt"];
    let test = format!("run_cells_steps_mended_{mended:?}_{read_before}");
    let (temp, ctx, mut tool, release) = compiling(&test, |root| {
        for file in misnamed {
            add_file(root, &format!("{export}/{file}"), b"# Bob's\n");
        }
    });
    // Player 03's cell, then the label: its state, how many of its findings a rename fixes, and
    // how many are the run's own.
    let shown = |rows: &[Row]| {
        let row = keyed(rows, export);
        [player(row, 3).unwrap(), &row.label].map(|cell| {
            let messages = || cell.messages.iter();
            let fixable = messages().filter(|message| crate::fixes::button(row, message).is_some());
            let failed = messages().filter(|message| message.code.code == "pack_failed");
            (cell.state, fixable.count(), failed.count())
        })
    };
    assert_eq!(
        shown(tool.rows()),
        [(CellState::FullOk, 1, 0); 2],
        "premise"
    );
    let export_id = ExportId(9);
    let place = player(keyed(tool.rows(), export), 3).unwrap().place.clone();
    let path = ScopePath::new(&place).unwrap();
    let mut events = vec![started(9, export)];
    let checked = keyed(tool.live_check.rows(), export);
    for cell in [player(checked, 3).unwrap(), &checked.label] {
        events.extend(cell.messages.iter().map(as_the_run_s));
    }
    events.extend([
        PipelineEvent::ExportsValidated,
        status(9, &place, FolderStatus::Processing),
        finding("pack_failed", Severity::Error, Scope::Export { export_id }),
        finding(
            "pack_failed",
            Severity::Error,
            Scope::Folder { export_id, path },
        ),
        status(9, &place, FolderStatus::DoneWithErrors),
        processed(9),
        written(3),
    ]);
    if !read_before {
        tool.live_check = LiveCheck::new(crate::inputs_watch());
    }
    tool.run_log.append_test_events(events);
    tool.tick(&ctx);
    end_run_alone(&mut tool, &ctx, &release);
    next_step(&mut tool, &ctx);
    match mended {
        Mended::Listed => {}
        Mended::Read => {
            // `checking(true)` gives the rows still to read, whatever the check's reach.
            while matches!(tool.live_check.checking(true), Checking::Rows(rows) if rows.contains(export))
            {
                next_step(&mut tool, &ctx);
            }
        }
        Mended::Ended => finish_check(&mut tool, &ctx),
    }
    assert_eq!(
        tool.live_check.is_running(),
        mended != Mended::Ended,
        "premise: {test}"
    );
    let compiled = CellState::DoneWithErrors;
    if read_before || mended != Mended::Listed {
        assert_eq!(
            shown(tool.rows()),
            [(compiled, 1, 1); 2],
            "{test}: listed once"
        );
    }

    for file in misnamed {
        fs::remove_file(temp.path().join("exports").join(export).join(file)).unwrap();
    }
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(shown(tool.rows()), [(compiled, 0, 1); 2], "{test}: mended");
}

// TC-GUI-12
#[test]
fn a_label_s_finding_and_the_portraits_outcome_stay_through_the_steps() {
    let (_temp, ctx, mut tool, release) = compiling("run_cells_steps_kept", |root| {
        let portrait = "Players/05 - The Chad Stormworks Player/portrait.dds";
        let portrait = fs::read(tracer().join(portrait)).unwrap();
        add_file(root, "co Midcup Map/Portraits/03.dds", &portrait);
    });
    let export_id = ExportId(1);
    tool.run_log.append_test_events([
        started(1, "co Midcup Map"),
        status(1, "Portraits/03.dds", FolderStatus::Processing),
        status(1, "Portraits/03.dds", FolderStatus::Done),
        finding("pack_failed", Severity::Error, Scope::Export { export_id }),
        written(3),
    ]);
    tool.tick(&ctx);
    let shown = |tool: &mut Tool, when: &str| {
        let team = row(tool.rows(), "/co/");
        let portraits = portraits(team).unwrap();
        assert_eq!(look(portraits), (CellState::Done, None), "{when}");
        assert!(team.label.from_run, "{when}: the label's ring");
        let failed = |message: &&Message| message.code.code == "pack_failed";
        let messages = team.label.messages.iter().filter(failed).count();
        assert_eq!(messages, 1, "{when}: the label's message");
    };
    shown(&mut tool, "premise: during the run");
    let before = tool.live_check.rows_version();
    end_run_alone(&mut tool, &ctx, &release);

    // The first step, then /co/'s and /egg/'s.
    for step in 1..=3 {
        steps_up_to(&mut tool, &ctx, before + step);
        shown(&mut tool, &format!("step {step}"));
    }
    let placed = tool.run_log.run_cells().version();
    finish_check(&mut tool, &ctx);
    shown(&mut tool, "once the check has ended");
    let after = tool.run_log.run_cells().version();
    assert_eq!(after, placed, "the ticks after the last step place nothing");

    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    shown(&mut tool, "after a later check");
    let after = tool.run_log.run_cells().version();
    assert_eq!(after, placed, "the later check finds no event to place");
}

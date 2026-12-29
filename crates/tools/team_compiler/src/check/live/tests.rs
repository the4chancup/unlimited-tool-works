use std::fs;
use std::sync::Mutex;

use crossbeam_channel::unbounded;
use export_grid::{Cell, CellState, RowBody};

use super::*;
use crate::testing::{poll_until_done, sandbox, tool_context};

/// A row the replaced check's step holds.
fn stale_row() -> Row {
    Row {
        key: "co Midcup Map".to_owned(),
        label: Cell::new("/co/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

// The step may predate what made the caller ask (an upgrade run, whose own drained findings
// set the button's state from the newer list).
#[test]
fn a_check_another_replaces_has_no_step_taken_and_the_other_starts_once_it_has_ended() {
    let temp = sandbox("live_check_stale");
    let ctx = tool_context(temp.path(), "");
    let (release, until) = unbounded();
    let mut check = LiveCheck::in_flight(until, vec![stale_row()]);
    check.start(&ctx, Reach::Every);
    // Two checks at once could each hold a decompressed archive.
    assert_eq!(check.poll(&ctx), Polled::Nothing);
    let steps = |check: &LiveCheck| check.running.as_ref().unwrap().steps.is_some();
    assert!(!steps(&check), "the asked-for check waits for the thread");

    release.send(()).unwrap();
    poll_until_done(|| !check.has_ended());
    assert_eq!(check.poll(&ctx), Polled::Nothing);
    assert!(check.rows().is_empty(), "the replaced check's step");
    assert!(steps(&check), "the asked-for check runs");
}

// The window reads again the pictures of the exports a step names, and a shallow check has
// opened none.
#[test]
fn the_step_of_the_shallow_checks_names_no_export_read() {
    let temp = sandbox("live_check_shallow_step");
    let exports = temp.path().join("exports");
    fs::remove_dir_all(exports.join("egg Midcup Tracer")).unwrap();
    let archive = exports.join("egg Midcup Tracer.7z");
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources");
    fs::copy(sources.join("egg Midcup Tracer.7z"), &archive).unwrap();
    let ctx = tool_context(temp.path(), "");
    let mut check = LiveCheck::new(crate::inputs_watch());
    check.start(&ctx, Reach::Every);
    poll_until_done(|| !check.has_ended());
    assert_eq!(check.poll(&ctx), Polled::Step(Vec::new()), "the first");
    assert_eq!(check.poll(&ctx), Polled::Step(Vec::new()));
    assert_eq!(check.rows()[0].label.state, CellState::PartialOk);
    assert_eq!(check.poll(&ctx), Polled::Step(vec![archive]));
    assert_eq!(check.poll(&ctx), Polled::Ended);
}

// A run shows as being checked the rows whose ID was entered since a check last said anything of
// them; an earlier one's would stay marked through the whole run.
#[test]
fn a_step_and_the_end_of_a_check_each_settle_the_rows_entered_before() {
    let temp = sandbox("live_check_entered");
    let ctx = tool_context(temp.path(), "");
    let tracer = temp.path().join("exports/egg Midcup Tracer");
    for (steps_before, settled_by) in [(1, Polled::Step(vec![tracer])), (2, Polled::Ended)] {
        let mut check = LiveCheck::new(crate::inputs_watch());
        check.start(&ctx, Reach::Every);
        poll_until_done(|| !check.has_ended());
        for _ in 0..steps_before {
            check.poll(&ctx);
        }
        check.mark_entered("egg Midcup Tracer");
        assert!(!check.entered.is_empty(), "premise: a row to settle");
        assert_eq!(check.poll(&ctx), settled_by);
        check.let_go();
        assert!(
            matches!(check.checking(true), Checking::Rows(rows) if rows.is_empty()),
            "after {settled_by:?}"
        );
    }
}

#[test]
fn an_entered_row_is_drawn_as_checked_until_a_step_has_read_it() {
    let row = |key: &str, state| {
        Box::new(Row {
            key: key.to_owned(),
            label: Cell::new("/co/", state),
            ..stale_row()
        })
    };
    // `partly` shows its shallow check, as an archive's row does until it is unpacked. `changed`
    // is an archive that an earlier check has unpacked.
    let (read, partly) = ("co Midcup Map", "egg Midcup Cup.7z");
    let changed = "u Midcup Autumn.7z";
    let mut check = LiveCheck::new(crate::inputs_watch());
    for key in [read, partly, changed] {
        check.mark_entered(key);
    }
    check.take_exports(vec![
        StepExport::Read(row(read, CellState::FullOk), None),
        StepExport::ToRead(row(partly, CellState::PartialOk)),
        StepExport::ToRead(row("v Midcup Spring.7z", CellState::PartialOk)),
        StepExport::ToRead(row("a Midcup Grid", CellState::FullOk)),
        StepExport::ToRead(row(changed, CellState::FullOk)),
    ]);
    let marked = |check: &LiveCheck| {
        let Checking::Rows(rows) = check.checking(true) else {
            panic!("a run marks rows by their keys")
        };
        rows.iter().cloned().collect::<Vec<_>>()
    };
    assert_eq!(marked(&check), ["a Midcup Grid", partly, changed]);
    check.let_go();
    assert_eq!(
        marked(&check),
        [partly, changed],
        "a run's start keeps them"
    );

    // `partly`'s new row has the ID. The other's old row stays, still without it.
    check.take_exports(vec![
        StepExport::Shallow(row(partly, CellState::PartialOk), None),
        StepExport::Shallow(row(changed, CellState::PartialOk), None),
    ]);
    assert_eq!(marked(&check), [changed]);
    check.let_go();
    assert_eq!(marked(&check), [changed], "a run's start keeps it");
}

// The watches of the check before would find again the change that the crashed one was started
// for, and start another at every tick.
#[test]
fn a_check_that_crashes_leaves_no_watch() {
    let temp = sandbox("live_check_crash_watches");
    let ctx = tool_context(temp.path(), "");
    let mut check = LiveCheck::new(watch_inputs);
    check.start(&ctx, Reach::Every);
    poll_until_done(|| !check.has_ended());
    poll_until_done(|| {
        check.poll(&ctx);
        check.is_running()
    });
    assert!(!check.watches.is_empty(), "premise: the folder is watched");

    let (_, steps) = unbounded();
    check.running = Some(Running {
        steps: Some(steps),
        thread: std::thread::spawn(|| -> End { panic!("the test's check crashes") }),
    });
    poll_until_done(|| !check.has_ended());
    assert!(matches!(check.poll(&ctx), Polled::Refused(_)));
    assert!(check.watches.is_empty());
}

// Taken all at once, the steps before the last would never be drawn.
#[test]
fn a_poll_takes_one_step_and_asks_for_a_frame_while_others_wait() {
    let temp = sandbox("live_check_one_step");
    let ctx = tool_context(temp.path(), "");
    let asked = Arc::new(Mutex::new(Vec::new()));
    ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
    let mut check = LiveCheck::new(crate::inputs_watch());
    check.start(&ctx, Reach::Every);
    poll_until_done(|| !check.has_ended());
    let sent = std::mem::take(&mut *asked.lock().unwrap());
    assert_eq!(sent, [Duration::ZERO; 2], "one frame a step sent");

    let tracer = temp.path().join("exports/egg Midcup Tracer");
    assert_eq!(check.poll(&ctx), Polled::Step(Vec::new()));
    assert_eq!(*asked.lock().unwrap(), [Duration::ZERO], "one more waits");
    assert_eq!(check.poll(&ctx), Polled::Step(vec![tracer]));
    assert_eq!(asked.lock().unwrap().len(), 1, "none waits");
    assert!(check.is_running(), "the end is a poll of its own");
    assert_eq!(check.poll(&ctx), Polled::Ended);
    assert!(!check.is_running());
}

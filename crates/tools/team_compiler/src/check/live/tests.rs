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
    let mut check = LiveCheck::new(crate::exports_watch());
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

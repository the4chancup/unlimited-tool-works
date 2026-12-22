use crossbeam_channel::unbounded;
use export_grid::{Cell, CellState, RowBody};

use super::*;
use crate::testing::{poll_until_done, sandbox, tool_context};

/// A row the ended check's outcome holds.
fn stale_row() -> Row {
    Row {
        key: "co Midcup Map".to_owned(),
        label: Cell::new("/co/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        off: false,
        log_lines: Vec::new(),
    }
}

// A check asked for while one ran starts once it ends, and the ended one's outcome is
// dropped: it may predate what made the caller ask (an upgrade run, whose own drained
// findings set the button's state from the newer list).
#[test]
fn a_check_ended_while_another_was_asked_for_drops_its_outcome() {
    let temp = sandbox("live_check_stale");
    let ctx = tool_context(temp.path(), "");
    let (release, until) = unbounded();
    let mut check = LiveCheck::in_flight(until, vec![stale_row()]);
    check.start(&ctx, Reach::Every);
    release.send(()).unwrap();
    poll_until_done(|| !check.has_ended());

    assert_eq!(check.poll(&ctx), Polled::Nothing);
    assert!(
        check.rows().is_empty(),
        "the ended check's rows are dropped"
    );
    assert!(check.is_running(), "the asked-for check is running");
}

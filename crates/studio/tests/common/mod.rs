//! What the binary's end-to-end tests share: a bounded wait on a process they start.

use std::process::{Child, ExitStatus};
use std::time::{Duration, Instant};

/// The longest a wait on a process the tests start may take: a bound that
/// stops a hang, never a measure of speed.
pub const WAIT: Duration = Duration::from_secs(120);

/// `child`'s exit status, waited on up to `WAIT` and killed past it —
/// `what` names what never happened in the panic.
pub fn await_exit(child: &mut Child, what: &str) -> ExitStatus {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("{what} after {WAIT:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

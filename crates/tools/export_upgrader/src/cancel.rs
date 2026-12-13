//! The window's Cancel, as an upgrade run reads it.

#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicBool, Ordering};

/// A run's cancel, held by the window that clicks it and read by the run.
/// Cancelling stops the run at its next check: before an export's upgrade
/// begins, and before each file the run writes into its staging folder. The
/// run then ends before it puts anything else in place. The command line
/// hands its run one never cancelled.
#[derive(Default)]
pub(crate) struct RunCancel {
    /// Whether Cancel was clicked.
    cancelled: AtomicBool,
    /// Whether the run ended because of the cancel.
    stopped_run: AtomicBool,
    /// The `stop_here` call `at_check` cancels from, in tests only.
    #[cfg(test)]
    cancel_at: Option<usize>,
    /// The `stop_here` calls so far, in tests only.
    #[cfg(test)]
    checks: AtomicUsize,
}

impl RunCancel {
    /// Cancels the run at its next check. A second call changes nothing.
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Whether Cancel was clicked, whether the run stopped for it or had
    /// already gone past the point where it could.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// The run's check before an export or a staged file: true when Cancel was
    /// clicked, and from then on [`RunCancel::stopped_run`] says the run
    /// stopped for it.
    pub(crate) fn stop_here(&self) -> bool {
        #[cfg(test)]
        {
            let check = self.checks.fetch_add(1, Ordering::SeqCst) + 1;
            if self.cancel_at.is_some_and(|at| check >= at) {
                self.cancelled.store(true, Ordering::SeqCst);
            }
        }
        if self.is_cancelled() {
            self.stopped_run.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }

    /// Whether the run stopped for the cancel: false for a cancel clicked
    /// once the run had gone past its last check.
    pub(crate) fn stopped_run(&self) -> bool {
        self.stopped_run.load(Ordering::SeqCst)
    }

    /// A cancel as if clicked just before the `check`-th `stop_here` call
    /// (1-based), for tests.
    #[cfg(test)]
    pub(crate) fn at_check(check: usize) -> RunCancel {
        RunCancel {
            cancel_at: Some(check),
            ..RunCancel::default()
        }
    }

    /// The `stop_here` calls so far, for tests.
    #[cfg(test)]
    pub(crate) fn checks(&self) -> usize {
        self.checks.load(Ordering::SeqCst)
    }
}

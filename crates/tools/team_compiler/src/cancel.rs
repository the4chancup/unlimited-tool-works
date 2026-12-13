//! The window's Cancel, as a compile reads it.

use std::sync::{Arc, Mutex};

use pipeline::MemoryBudget;

/// A compile's cancel, held by the window that clicks it and read by the run. Cancelling
/// cancels the run's memory budget, so no further task is read and a texture task stops
/// before its next texture, while the other tasks already read finish.
/// The run then ends before it puts anything in place, unless it had already passed its
/// last chance to stop ([`RunCancel::stop_run`]). The command line hands its run one never
/// cancelled.
#[derive(Default)]
pub(crate) struct RunCancel {
    state: Mutex<CancelState>,
}

#[derive(Default)]
struct CancelState {
    /// Whether Cancel was clicked.
    cancelled: bool,
    /// The run's memory budget, once the run has made it.
    budget: Option<Arc<MemoryBudget>>,
    /// Whether the run ended because of the cancel.
    stopped_run: bool,
}

impl RunCancel {
    /// Cancels the run: its budget at once when the run has made it, or as soon as it does
    /// ([`RunCancel::register`]). A second call changes nothing.
    pub(crate) fn cancel(&self) {
        let mut state = self.state.lock().unwrap();
        state.cancelled = true;
        if let Some(budget) = &state.budget {
            budget.cancel();
        }
    }

    /// Takes the run's `budget`, which the run makes once it starts planning: cancelled at
    /// once when Cancel was clicked before.
    pub(crate) fn register(&self, budget: &Arc<MemoryBudget>) {
        let mut state = self.state.lock().unwrap();
        if state.cancelled {
            budget.cancel();
        }
        state.budget = Some(Arc::clone(budget));
    }

    /// Whether Cancel was clicked, whether the run stopped for it or had already gone past
    /// the point where it could.
    pub(crate) fn is_cancelled(&self) -> bool {
        self.state.lock().unwrap().cancelled
    }

    /// The run's last chance to stop, once all its work is done and before it puts anything
    /// in place: true when Cancel was clicked, and from then on [`RunCancel::stopped_run`]
    /// says the run stopped for it.
    pub(crate) fn stop_run(&self) -> bool {
        let mut state = self.state.lock().unwrap();
        state.stopped_run = state.cancelled;
        state.stopped_run
    }

    /// Whether the run stopped for the cancel: false for a cancel clicked once the run had
    /// gone past `stop_run`.
    pub(crate) fn stopped_run(&self) -> bool {
        self.state.lock().unwrap().stopped_run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancel_reaches_the_budget_whether_it_is_made_before_or_after() {
        let cancel = RunCancel::default();
        cancel.cancel();
        let budget = MemoryBudget::new(1 << 20);
        cancel.register(&budget);
        assert!(budget.is_cancelled(), "a budget made after the click");

        let cancel = RunCancel::default();
        let budget = MemoryBudget::new(1 << 20);
        cancel.register(&budget);
        assert!(
            !budget.is_cancelled(),
            "premise: registering cancels nothing"
        );
        cancel.cancel();
        assert!(budget.is_cancelled(), "a budget made before the click");
    }

    #[test]
    fn a_cancel_stops_the_run_only_when_it_comes_before_the_run_s_last_chance() {
        let cancel = RunCancel::default();
        assert!(!cancel.stop_run(), "no click, no stop");
        cancel.cancel();
        assert!(cancel.is_cancelled());
        assert!(!cancel.stopped_run(), "the click came too late");

        let cancel = RunCancel::default();
        cancel.cancel();
        assert!(cancel.stop_run());
        assert!(cancel.stopped_run());
    }
}

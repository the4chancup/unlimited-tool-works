//! What the window asks at a compile's savefile step: whether to update the save while its own
//! game runs. The run asks from its own thread and waits; the window shows the question and
//! answers it.

use std::sync::Mutex;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use pes_version::PesVersion;
use studio_core::ToolContext;

/// One compile's question, shared by the run and the window.
pub(crate) struct SaveQuestion {
    /// Wakes the window when the run asks.
    ctx: ToolContext,
    /// The save's PES version, from the run's question to its answer.
    asked: Mutex<Option<PesVersion>>,
    answers: (Sender<bool>, Receiver<bool>),
}

impl SaveQuestion {
    /// A question not asked yet, whose window `ctx` wakes.
    pub(crate) fn new(ctx: ToolContext) -> SaveQuestion {
        SaveQuestion {
            ctx,
            asked: Mutex::new(None),
            answers: unbounded(),
        }
    }

    /// Asks whether to update `version`'s save, waits for the answer and returns it. An answer
    /// given before the question, as a cancelled run's is, is taken at once.
    pub(crate) fn ask(&self, version: PesVersion) -> bool {
        *self.asked.lock().unwrap() = Some(version);
        self.ctx.request_repaint_after(Duration::ZERO);
        let update = self
            .answers
            .1
            .recv()
            .expect("the question holds the sender of its own answers");
        *self.asked.lock().unwrap() = None;
        update
    }

    /// The version whose save the run waits to hear about; `None` while it asks nothing.
    pub(crate) fn asked(&self) -> Option<PesVersion> {
        *self.asked.lock().unwrap()
    }

    /// Answers the run: `true` updates the save, `false` leaves it as it is.
    pub(crate) fn answer(&self, update: bool) {
        *self.asked.lock().unwrap() = None;
        self.answers
            .0
            .send(update)
            .expect("the question holds the receiver of its own answers");
    }
}

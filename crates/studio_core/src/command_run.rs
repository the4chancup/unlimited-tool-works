//! A tool's command run from its window: on a thread of its own, its events sent to the
//! window.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use crossbeam_channel::{Receiver, bounded, unbounded};
use log::debug;

use crate::events::{PipelineEventEnvelope, Severity};
use crate::tool::{CliError, ToolContext};
use crate::widgets::LogLine;

/// What a run's command came to: what it returned, or the payload of its panic.
type Outcome = std::thread::Result<Result<u8, CliError>>;

/// A tool's command run from its window: on a thread of its own, its events sent to the
/// window. Dropped while the command runs, it does not stop the command: the thread goes on
/// to its end, and the events it sends from then on are lost.
pub struct CommandRun {
    events: Receiver<PipelineEventEnvelope>,
    /// The command's outcome, which the thread sends after the command's last event: the
    /// run has ended once it is there.
    end: Receiver<Outcome>,
}

/// What a poll of a [`CommandRun`] found: the run still going, or its closing lines once
/// it has ended.
pub enum Polled {
    /// The run is still going; the `CommandRun` comes back for the next poll.
    Running(CommandRun),
    /// The run has ended.
    Ended {
        /// Its closing lines. A command that returned `Ok` gives one `Info` line with its
        /// exit code; one that returned a `CliError` gives the error's text as an `Error`
        /// line, then an `Info` line with its exit code; one that panicked gives one
        /// `Error` line saying the run crashed.
        lines: Vec<LogLine>,
        /// The exit code those lines name: the one the command returned, or its
        /// `CliError`'s. `None` for a command that panicked.
        exit_code: Option<u8>,
    },
}

impl CommandRun {
    /// Starts `command` on a thread of its own, with a copy of `ctx` whose events reach this
    /// run. Once the command has returned or panicked, the thread sends its outcome, then
    /// wakes the window as a sent event does, so a run that ends without an event (a
    /// command refused before its first) still reaches a frame.
    pub fn start(
        ctx: &ToolContext,
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) -> CommandRun {
        let (sender, events) = unbounded();
        let (end_sender, end) = bounded(1);
        let ctx = ctx.with_events(sender);
        std::thread::spawn(move || {
            // Nothing the command left half-done is read after a panic: the outcome
            // carries the payload alone, and the wake reads only the context's waker.
            let outcome = catch_unwind(AssertUnwindSafe(|| command(&ctx)));
            if end_sender.send(outcome).is_err() {
                debug!("a run's end dropped: its window no longer holds the run");
            }
            ctx.request_repaint_after(Duration::ZERO);
        });
        CommandRun { events, end }
    }

    /// Hands each event sent so far to `each`, in order. While the command runs, returns
    /// `Running(self)`. Once its outcome has arrived: hands over the events left, and returns
    /// `Ended` with the closing lines and the exit code.
    pub fn poll(self, mut each: impl FnMut(&PipelineEventEnvelope)) -> Polled {
        // The outcome is read before the last drain: the thread sends it after its last
        // event, so every event is waiting once it is here, whereas a drain before the read
        // could miss those sent in between, which this run's end would then drop.
        let Ok(outcome) = self.end.try_recv() else {
            drain(&self.events, &mut each);
            return Polled::Running(self);
        };
        drain(&self.events, &mut each);
        let exit_code = match &outcome {
            Ok(Ok(code)) => Some(*code),
            Ok(Err(error)) => Some(error.exit_code),
            Err(_) => None,
        };
        Polled::Ended {
            lines: ended_lines(outcome),
            exit_code,
        }
    }
}

/// Hands every event waiting on `events` to `each`, in the order they were sent.
fn drain(events: &Receiver<PipelineEventEnvelope>, each: &mut impl FnMut(&PipelineEventEnvelope)) {
    for envelope in events.try_iter() {
        each(&envelope);
    }
}

/// The closing lines of a run whose command came to `outcome`.
fn ended_lines(outcome: Outcome) -> Vec<LogLine> {
    match outcome {
        Ok(Ok(code)) => vec![LogLine::plain(
            Severity::Info,
            format!("Run finished with exit code {code}"),
        )],
        Ok(Err(error)) => vec![
            LogLine::plain(Severity::Error, error.to_string()),
            LogLine::plain(
                Severity::Info,
                format!("Run ended with exit code {}", error.exit_code),
            ),
        ],
        Err(_) => vec![LogLine::plain(
            Severity::Error,
            "Run stopped because it crashed".to_owned(),
        )],
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::*;
    use crate::events::{PipelineEvent, RunId};
    use crate::settings::Settings;
    use crate::tool::AppPaths;

    /// How long a test waits for a run's thread to end or a poll to answer before failing.
    const WAIT: Duration = Duration::from_secs(120);

    /// A context whose own event and request receivers are dropped: a run's events go
    /// through `with_events`, so the command's `emit` still reaches the run.
    fn context() -> ToolContext {
        let (events_tx, _events_rx) = unbounded();
        let (requests_tx, _requests_rx) = unbounded();
        ToolContext::new(
            Arc::new(Mutex::new(Settings::default())),
            AppPaths {
                exe_dir: PathBuf::from("exe"),
                data_dir: None,
            },
            events_tx,
            requests_tx,
        )
    }

    fn envelope() -> PipelineEventEnvelope {
        PipelineEventEnvelope {
            run_id: RunId(0),
            export_id: None,
            export_revision: None,
            made_at: None,
            event: PipelineEvent::UnmigratedContentFound,
        }
    }

    /// The events `run` hands over until it ends, its `Ended` lines' texts and its exit
    /// code, polled until then; fails past `WAIT`.
    fn poll_to_end(mut run: CommandRun) -> (Vec<PipelineEventEnvelope>, Vec<String>, Option<u8>) {
        let deadline = Instant::now() + WAIT;
        let mut seen = Vec::new();
        loop {
            match run.poll(|envelope| seen.push(envelope.clone())) {
                Polled::Ended { lines, exit_code } => {
                    return (seen, lines.iter().map(LogLine::text).collect(), exit_code);
                }
                Polled::Running(going) => run = going,
            }
            assert!(Instant::now() < deadline, "the run did not end");
            std::thread::yield_now();
        }
    }

    /// The events, the `Ended` lines' texts and the exit code of a run of `command`.
    fn ended_texts(
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) -> (Vec<PipelineEventEnvelope>, Vec<String>, Option<u8>) {
        poll_to_end(CommandRun::start(&context(), command))
    }

    /// The `Ended` lines' texts and the exit code of `polled`; `None` for a run still going.
    fn ended(polled: Polled) -> Option<(Vec<String>, Option<u8>)> {
        match polled {
            Polled::Ended { lines, exit_code } => {
                Some((lines.iter().map(LogLine::text).collect(), exit_code))
            }
            Polled::Running(_) => None,
        }
    }

    #[test]
    fn the_last_event_reaches_each_before_the_ended_lines() {
        let (seen, ended, _) = ended_texts(|ctx| {
            ctx.emit(envelope());
            Ok(0)
        });
        assert_eq!(seen, [envelope()], "the event sent as the command returned");
        assert_eq!(ended, ["Info - Run finished with exit code 0"]);
    }

    /// What each wake's poll found of a run of `command`, the poll made within the wake, on the
    /// run's thread, as the soonest frame it asks for would: `None` for a run still going.
    fn polls_at_each_wake(
        command: fn(&ToolContext) -> Result<u8, CliError>,
    ) -> Vec<Option<(Vec<String>, Option<u8>)>> {
        let ctx = context();
        let held: Arc<Mutex<Option<CommandRun>>> = Arc::default();
        let (polled_tx, polled_rx) = unbounded();
        let waking = Arc::clone(&held);
        ctx.set_wake(move |delay| {
            assert_eq!(
                delay,
                Duration::ZERO,
                "a run's wake asks for a frame at once"
            );
            let mut held = waking.lock().unwrap();
            if let Some(run) = held.take() {
                let polled = match run.poll(|_| {}) {
                    Polled::Running(run) => {
                        *held = Some(run);
                        None
                    }
                    polled => ended(polled),
                };
                polled_tx.send(polled).unwrap();
            }
        });
        // The command waits for the run to be held, so no wake finds an empty hand.
        let (release_tx, release_rx) = unbounded::<()>();
        let run = CommandRun::start(&ctx, move |ctx| {
            release_rx.recv().unwrap();
            command(ctx)
        });
        *held.lock().unwrap() = Some(run);
        // The run's thread then holds the last copy of the wake, whose channel closes as the
        // thread ends: a run that never woke the window leaves the list short, not waiting.
        drop(ctx);
        release_tx.send(()).unwrap();
        std::iter::from_fn(|| polled_rx.recv_timeout(WAIT).ok()).collect()
    }

    // TC-GUI-22
    #[test]
    fn a_run_s_end_wakes_the_window_once_it_can_be_polled() {
        let refused = polls_at_each_wake(|_| {
            Err(CliError::new(
                2,
                anyhow::anyhow!("the exports folder does not exist"),
            ))
        });
        assert_eq!(
            refused,
            [Some((
                vec![
                    "Error - the exports folder does not exist".to_owned(),
                    "Info - Run ended with exit code 2".to_owned(),
                ],
                Some(2),
            ))],
            "a run refused before any event"
        );

        let finished = polls_at_each_wake(|ctx| {
            ctx.emit(envelope());
            Ok(0)
        });
        assert_eq!(
            finished,
            [
                None,
                Some((
                    vec!["Info - Run finished with exit code 0".to_owned()],
                    Some(0),
                )),
            ],
            "the event's wake, then the end's"
        );
    }

    #[test]
    fn a_panicking_command_still_ends_the_run_and_wakes_the_window() {
        let ctx = context();
        let (woken_tx, woken_rx) = unbounded();
        ctx.set_wake(move |_| woken_tx.send(()).unwrap());
        let run = CommandRun::start(&ctx, |_| -> Result<u8, CliError> {
            panic!("the command panicked")
        });

        woken_rx
            .recv_timeout(WAIT)
            .expect("the crashed run never woke the window");
        assert_eq!(
            ended(run.poll(|_| {})),
            Some((
                vec!["Error - Run stopped because it crashed".to_owned()],
                None
            )),
            "the poll after the wake"
        );
    }

    #[test]
    fn an_ended_run_s_closing_lines_and_exit_code() {
        for (outcome, lines, exit_code) in [
            (Ok(0), &["Info - Run finished with exit code 0"][..], 0),
            (Ok(1), &["Info - Run finished with exit code 1"], 1),
            (
                Err(CliError::new(2, anyhow::anyhow!("the command refused"))),
                &[
                    "Error - the command refused",
                    "Info - Run ended with exit code 2",
                ],
                2,
            ),
        ] {
            let (_, texts, code) = ended_texts(move |_| outcome);
            assert_eq!(texts, lines);
            assert_eq!(code, Some(exit_code), "{lines:?}");
        }
    }

    #[test]
    fn a_panicking_command_hands_over_its_events_then_ends_with_the_crash_line() {
        let (seen, lines, exit_code) = ended_texts(|ctx| -> Result<u8, CliError> {
            ctx.emit(envelope());
            panic!("the command panicked")
        });
        assert_eq!(seen, [envelope()], "the event sent before the panic");
        assert_eq!(lines, ["Error - Run stopped because it crashed"]);
        assert_eq!(exit_code, None, "a run that panicked has no exit code");
    }

    #[test]
    fn a_run_still_going_polls_as_running_with_the_events_sent_so_far() {
        let (sent_tx, sent_rx) = unbounded::<()>();
        let (release_tx, release_rx) = unbounded::<()>();
        let run = CommandRun::start(&context(), move |ctx| {
            ctx.emit(envelope());
            sent_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            Ok(0)
        });
        // The command emits its event, then waits for the test's release: the run is
        // still going when the first poll runs.
        sent_rx
            .recv_timeout(WAIT)
            .expect("the command did not send its event");
        // `poll` runs on a thread of its own so a poll that waited for the run's end
        // fails the bound below instead of hanging the test.
        let (answered_tx, answered_rx) = unbounded();
        let poller = std::thread::spawn(move || {
            let mut seen = Vec::new();
            let polled = run.poll(|envelope| seen.push(envelope.clone()));
            answered_tx.send((seen, polled)).unwrap();
        });
        let (seen, polled) = answered_rx
            .recv_timeout(WAIT)
            .expect("poll did not answer while the run was still going");
        poller.join().unwrap();
        let Polled::Running(run) = polled else {
            panic!("a run in flight must poll as running")
        };
        assert_eq!(seen, [envelope()], "the event sent so far");

        release_tx.send(()).unwrap();
        let (seen, lines, _) = poll_to_end(run);
        assert_eq!(lines, ["Info - Run finished with exit code 0"]);
        assert!(seen.is_empty(), "the first poll drained every event");
    }
}

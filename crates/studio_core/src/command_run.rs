//! A tool's command run from its window: on a thread of its own, its events sent to the
//! window.

use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, unbounded};

use crate::events::{PipelineEventEnvelope, Severity};
use crate::tool::{CliError, ToolContext};
use crate::widgets::LogLine;

/// A tool's command run from its window: on a thread of its own, its events sent to the
/// window. Dropped while the command runs, it does not stop the command: the thread goes on
/// to its end, and the events it sends from then on are lost.
pub struct CommandRun {
    events: Receiver<PipelineEventEnvelope>,
    thread: JoinHandle<Result<u8, CliError>>,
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
    /// run.
    pub fn start(
        ctx: &ToolContext,
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) -> CommandRun {
        let (sender, events) = unbounded();
        let ctx = ctx.with_events(sender);
        let thread = std::thread::spawn(move || command(&ctx));
        CommandRun { events, thread }
    }

    /// Hands each event sent so far to `each`, in order. While the thread runs, returns
    /// `Running(self)`. Once it has ended: joins it, hands over the events left, and returns
    /// `Ended` with the closing lines and the exit code.
    pub fn poll(self, mut each: impl FnMut(&PipelineEventEnvelope)) -> Polled {
        if self.thread.is_finished() {
            // The end is checked before the last drain: a thread that has ended has sent all
            // its events, whereas a drain before the check could miss those sent in between,
            // which this run's end would then drop.
            let outcome = self.thread.join();
            drain(&self.events, &mut each);
            let exit_code = match &outcome {
                Ok(Ok(code)) => Some(*code),
                Ok(Err(error)) => Some(error.exit_code),
                Err(_) => None,
            };
            return Polled::Ended {
                lines: ended_lines(outcome),
                exit_code,
            };
        }
        drain(&self.events, &mut each);
        Polled::Running(self)
    }
}

/// Hands every event waiting on `events` to `each`, in the order they were sent.
fn drain(events: &Receiver<PipelineEventEnvelope>, each: &mut impl FnMut(&PipelineEventEnvelope)) {
    for envelope in events.try_iter() {
        each(&envelope);
    }
}

/// The closing lines of a run whose thread returned `outcome`.
fn ended_lines(outcome: std::thread::Result<Result<u8, CliError>>) -> Vec<LogLine> {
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

    /// Spins until `run`'s thread has finished, failing past `WAIT`.
    fn wait_finished(run: &CommandRun) {
        let deadline = Instant::now() + WAIT;
        while !run.thread.is_finished() {
            assert!(Instant::now() < deadline, "the run's thread did not finish");
            std::thread::yield_now();
        }
    }

    /// The events, the `Ended` lines' texts and the exit code of a run of `command`, polled
    /// once its thread has ended.
    fn ended_texts(
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) -> (Vec<PipelineEventEnvelope>, Vec<String>, Option<u8>) {
        let run = CommandRun::start(&context(), command);
        wait_finished(&run);
        let mut seen = Vec::new();
        match run.poll(|envelope| seen.push(envelope.clone())) {
            Polled::Ended { lines, exit_code } => {
                (seen, lines.iter().map(LogLine::text).collect(), exit_code)
            }
            Polled::Running(_) => panic!("a finished run must poll as ended"),
        }
    }

    #[test]
    fn the_last_event_reaches_each_before_the_ended_lines() {
        let run = CommandRun::start(&context(), |ctx| {
            ctx.emit(envelope());
            Ok(0)
        });
        wait_finished(&run);
        let mut seen = Vec::new();
        let ended = match run.poll(|envelope| seen.push(envelope.clone())) {
            Polled::Ended { lines, .. } => lines,
            Polled::Running(_) => panic!("a finished run must poll as ended"),
        };
        assert_eq!(seen, [envelope()], "the event sent as the command returned");
        assert_eq!(
            ended.iter().map(LogLine::text).collect::<Vec<_>>(),
            ["Info - Run finished with exit code 0"],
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
        wait_finished(&run);
        let mut seen = Vec::new();
        match run.poll(|envelope| seen.push(envelope.clone())) {
            Polled::Ended { lines, .. } => assert_eq!(
                lines.iter().map(LogLine::text).collect::<Vec<_>>(),
                ["Info - Run finished with exit code 0"],
            ),
            Polled::Running(_) => panic!("the released run must poll as ended"),
        }
        assert!(seen.is_empty(), "the first poll drained every event");
    }
}

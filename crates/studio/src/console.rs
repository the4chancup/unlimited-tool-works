//! The CLI's event and notice printers: each drains its channel on its own thread while a
//! command runs. Events' lines go to stdout, as `studio_core::EventLines` formats them.
//! Notices' texts go to stderr: the status bar's middle slot, rendered as lines. On a terminal
//! stderr the event printer also draws the run's progress line and leaves its summary;
//! piped, it prints stdout alone. With a run's log (`--log-file`) both printers also write
//! every line to it, and stdout leaves the Info findings out.

use std::fs::{File, OpenOptions};
use std::io::{self, IsTerminal, Write};
use std::panic;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use crossbeam_channel::Receiver;
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressState, ProgressStyle};
use studio_core::{
    EventLines, PipelineEvent, PipelineEventEnvelope, RunId, Severity, ShellRequest,
};

use crate::gui_log::backtrace_lines;

/// The file a CLI run appends everything it prints to (`--log-file`), its Info findings
/// included. The event printer's thread, the notice printer's thread, `main` and the panic
/// hook all write to it, so the file sits behind a lock and each line is written whole.
pub(crate) struct RunLog {
    file: Mutex<File>,
}

impl RunLog {
    /// Opens `path` for appending, creating it when missing: a script that starts the exe
    /// more than once keeps one log of all its runs, and deletes the file to start afresh.
    pub(crate) fn open(path: &Path) -> io::Result<RunLog> {
        let file = OpenOptions::new().append(true).create(true).open(path)?;
        Ok(RunLog {
            file: Mutex::new(file),
        })
    }

    /// Appends `text` and a newline.
    pub(crate) fn line(&self, text: &str) -> io::Result<()> {
        writeln!(self.file.lock().unwrap(), "{text}")
    }

    /// `line` for the panic hook, which must not panic itself: a thread that panicked
    /// while writing leaves the lock poisoned, and the panic is still worth writing after
    /// its line.
    fn line_while_panicking(&self, text: &str) -> io::Result<()> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        writeln!(file, "{text}")
    }
}

/// Installs a panic hook that also writes the panic to `log`: its message and location,
/// then the stack frames. A member who posts the log after a crash posts the panic too.
/// The hook installed before runs first, so the terminal shows the panic as it would
/// without the log, whatever then happens to the write. A write that fails is dropped:
/// the run is ending, and the log was the last place left to report anything.
pub(crate) fn log_panics(log: Arc<RunLog>) {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        previous(info);
        let text = format!("{info}\n{}", backtrace_lines());
        if let Err(error) = log.line_while_panicking(&text) {
            log::debug!("the panic could not be written to the log file: {error}");
        }
    }));
}

/// Drains the channel on its own thread, printing each line to stdout, until every sender is
/// gone. Whether stderr is a terminal decides whether the progress line is drawn; it is read
/// here alone, so `print_events` takes the target the line switches to and its writers as
/// arguments.
pub(crate) fn spawn_printer(
    events: Receiver<PipelineEventEnvelope>,
    log: Option<Arc<RunLog>>,
) -> JoinHandle<io::Result<()>> {
    let draw = io::stderr().is_terminal();
    std::thread::spawn(move || {
        // The unlocked handles lock per write, as the notice printer's do.
        print_events(
            events,
            move || {
                if draw {
                    ProgressDrawTarget::stderr_with_hz(10)
                } else {
                    ProgressDrawTarget::hidden()
                }
            },
            log.as_deref(),
            &mut io::stdout(),
            &mut io::stderr(),
        )
    })
}

/// The run's events as lines on `out`, as `EventLines` formats them, each after the time it
/// was made when its envelope carries one (`--timestamps`, `timestamp_prefix`). When
/// `draw_target` is a live one, the run's progress line
/// (`[ 3/12 exports | 1,284/4,010 parts | 0:42 ]`) is drawn by indicatif on it — the
/// process's stderr when `spawn_printer` calls — redrawn in place at its rate and cleared
/// while each line goes to `out` (`suspend`); on `Complete` it is replaced on `err` by the
/// run's summary, and a stream that ends without one (a `check`, an upgrade, a run stopped
/// before it compiled) leaves no line. A `hidden` target draws nothing and nothing touches
/// `err`, so piped stdout is byte-for-byte what it is on a terminal. With a `log`, every
/// line `out` would get goes to the log first, and an Info finding's line goes to the log
/// alone; the summary goes to the log whether or not it is drawn, and the progress line
/// never does.
fn print_events(
    events: Receiver<PipelineEventEnvelope>,
    draw_target: impl FnOnce() -> ProgressDrawTarget,
    log: Option<&RunLog>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> io::Result<()> {
    let mut lines = EventLines::new();
    let mut counts = RunCounts::new();
    // indicatif draws on its target itself (the Windows console handled), at the rate the
    // caller's target sets; the line is the counters message and the `{clock}` key, no bar
    // graphic.
    let target = draw_target();
    let draw = !target.is_hidden();
    let mut target = Some(target);
    let bar = if draw {
        // Hidden until the first export: a bar redraws after every `suspend`, so it would
        // draw an empty frame while the findings before it print.
        let bar = ProgressBar::with_draw_target(None, ProgressDrawTarget::hidden());
        bar.set_style(
            ProgressStyle::with_template("[ {msg} | {clock} ]")
                .expect("a literal template parses")
                .with_key(
                    "clock",
                    |state: &ProgressState, w: &mut dyn std::fmt::Write| {
                        // Rendered from the bar's state on every draw, so the clock moves
                        // between events too.
                        write!(w, "{}", elapsed_text(state.elapsed()))
                            .expect("writing into the draw buffer does not fail");
                    },
                ),
        );
        bar
    } else {
        ProgressBar::hidden()
    };
    let mut drawing = false;
    for envelope in events {
        counts.observe(&envelope);
        // The line draws from the first event that gives it its counters (the first export
        // started, or the exports expected), not the first finding; its message is set
        // before the bar has a target, so its first frame already holds the counters.
        if let Some(line) = counts.line() {
            bar.set_message(line);
            if draw && !drawing {
                drawing = true;
                bar.set_draw_target(
                    target
                        .take()
                        .expect("the draw target is switched to once, on the first counters"),
                );
                // The steady tick makes the clock tick between findings, from its own
                // thread: enabled once the message is up, so no empty brackets draw.
                bar.enable_steady_tick(Duration::from_millis(500));
            }
        }
        let summary = match &envelope.event {
            PipelineEvent::Complete {
                files_written,
                skipped_exports,
                skipped_folders,
                folders_with_errors,
                ..
            } => Some((
                *files_written,
                *skipped_exports,
                *skipped_folders,
                *folders_with_errors,
            )),
            PipelineEvent::ExportStarted { .. }
            | PipelineEvent::ExportsExpected { .. }
            | PipelineEvent::ExportsValidated
            | PipelineEvent::ExportProcessed { .. }
            | PipelineEvent::ExportNamed { .. }
            | PipelineEvent::FolderStatus { .. }
            | PipelineEvent::Message(_)
            | PipelineEvent::Output(_)
            | PipelineEvent::ExportRefused { .. }
            | PipelineEvent::StageChanged { .. }
            | PipelineEvent::MetricsUpdated { .. }
            | PipelineEvent::Progress { .. }
            | PipelineEvent::UnmigratedContentFound => None,
        };
        match summary {
            Some((files, skipped_exports, skipped_folders, folders_with_errors)) => {
                bar.finish_and_clear();
                let summary = summary_line(
                    files,
                    skipped_exports,
                    skipped_folders,
                    folders_with_errors,
                    bar.elapsed(),
                );
                if let Some(log) = log {
                    log.line(&summary)?;
                }
                if draw {
                    writeln!(err, "{summary}")?;
                }
            }
            None => {
                if let Some(line) = lines.line(&envelope.event) {
                    let prefix = envelope.made_at.map(timestamp_prefix).unwrap_or_default();
                    let line = format!("{prefix}{line}");
                    if let Some(log) = log {
                        log.line(&line)?;
                    }
                    // The log holds the Info findings, so the console keeps the lines a
                    // member has to act on.
                    let info = matches!(
                        &envelope.event,
                        PipelineEvent::Message(message) if message.severity == Severity::Info
                    );
                    if !(info && log.is_some()) {
                        bar.suspend(|| writeln!(out, "{line}"))?;
                    }
                }
            }
        }
    }
    // A stream that ends without `Complete` leaves no line: dropping a bar still in
    // progress clears it (indicatif's default finish), so no explicit clear is needed.
    Ok(())
}

/// The run's counters the progress line draws: the exports processed of all (the exports
/// started, or the exports expected when a command announced more), and the parts the
/// `Progress` events reported. Counting lives here, away from the bar's real stderr, so a
/// test can read the line's text.
struct RunCounts {
    exports_done: usize,
    exports_started: usize,
    /// The `ExportsExpected` total (0 until one arrives): a command that starts its exports
    /// one after the other announces them all before the first starts.
    exports_expected: usize,
    /// The current run's last `Progress` pair (`None` until one arrives): the run's parts
    /// done of all, which are a compile's manifest tasks and an upgrade's files written.
    parts: Option<(usize, usize)>,
    /// The run of the last event observed. A command that runs its exports one after the
    /// other makes each a run of its own; a compile is one run.
    run_id: Option<RunId>,
}

impl RunCounts {
    fn new() -> RunCounts {
        RunCounts {
            exports_done: 0,
            exports_started: 0,
            exports_expected: 0,
            parts: None,
            run_id: None,
        }
    }

    /// One event's effect on the counters. An event of another run than the last clears
    /// the parts: they are the previous export's, and an export refused before its upgrade
    /// starts (a path that does not exist) sends no `ExportStarted` that could clear them
    /// instead.
    fn observe(&mut self, envelope: &PipelineEventEnvelope) {
        if self.run_id.is_some_and(|run_id| run_id != envelope.run_id) {
            self.parts = None;
        }
        self.run_id = Some(envelope.run_id);
        match &envelope.event {
            PipelineEvent::ExportStarted { .. } => self.exports_started += 1,
            PipelineEvent::ExportsExpected { total } => self.exports_expected = *total,
            PipelineEvent::ExportProcessed { .. } => self.exports_done += 1,
            PipelineEvent::Progress { processed, total } => {
                self.parts = Some((*processed, *total));
            }
            PipelineEvent::ExportNamed { .. }
            | PipelineEvent::ExportsValidated
            | PipelineEvent::FolderStatus { .. }
            | PipelineEvent::Message(_)
            | PipelineEvent::Output(_)
            | PipelineEvent::ExportRefused { .. }
            | PipelineEvent::StageChanged { .. }
            | PipelineEvent::MetricsUpdated { .. }
            | PipelineEvent::Complete { .. }
            | PipelineEvent::UnmigratedContentFound => {}
        }
    }

    /// The exports of the run: those started, or those expected while fewer have started.
    fn exports_total(&self) -> usize {
        self.exports_started.max(self.exports_expected)
    }

    /// The progress line's counters text, `None` before the first export started or
    /// expected.
    fn line(&self) -> Option<String> {
        let total = self.exports_total();
        (total > 0).then(|| progress_line(self.exports_done, total, self.parts))
    }
}

/// The progress line's counters, which `set_message` puts inside the template's `[ ... ]`:
/// the exports done of all started, then the parts done once a `Progress` arrived.
fn progress_line(
    exports_done: usize,
    exports_total: usize,
    parts: Option<(usize, usize)>,
) -> String {
    let parts = match parts {
        Some((done, total)) => format!(" | {}/{} parts", grouped(done), grouped(total)),
        None => String::new(),
    };
    format!(
        "{}/{} exports{parts}",
        grouped(exports_done),
        grouped(exports_total)
    )
}

/// The summary line a `Complete` leaves: the files written, the exports skipped, the
/// folders skipped and the folders with errors, each a count of distinct exports or folders
/// with its plural right, and the run's elapsed `m:ss`.
fn summary_line(
    files: usize,
    skipped_exports: usize,
    skipped_folders: usize,
    folders_with_errors: usize,
    elapsed: Duration,
) -> String {
    format!(
        "Done: {} file{} written, {} export{} skipped, {} folder{} skipped, {} folder{} with errors, {}",
        grouped(files),
        plural_s(files),
        grouped(skipped_exports),
        plural_s(skipped_exports),
        grouped(skipped_folders),
        plural_s(skipped_folders),
        grouped(folders_with_errors),
        plural_s(folders_with_errors),
        elapsed_text(elapsed)
    )
}

/// `n`'s digits grouped by threes with commas (`1,284`).
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut text = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// `elapsed` as `m:ss` (`0:42`, `62:07`).
fn elapsed_text(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The `+s.mmm ` a timed finding's line starts with: `made_at`'s whole seconds, unpadded,
/// then its milliseconds truncated to three digits (`+0.042 `, `+125.500 `).
fn timestamp_prefix(made_at: Duration) -> String {
    format!("+{}.{:03} ", made_at.as_secs(), made_at.subsec_millis())
}

/// The plural `s`, absent for a count of one.
fn plural_s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// Drains the shell-request channel, printing each notice's text to `out` on its own line,
/// and to the `log` when there is one, until every sender is gone. Other requests are the
/// shell's alone and are skipped; the action a notice may carry cannot be clicked in a
/// terminal.
fn print_notices(
    requests: Receiver<ShellRequest>,
    log: Option<&RunLog>,
    out: &mut impl Write,
) -> io::Result<()> {
    for request in requests {
        if let ShellRequest::Notify(notice) = request {
            writeln!(out, "{}", notice.text)?;
            if let Some(log) = log {
                log.line(&notice.text)?;
            }
        }
    }
    Ok(())
}

/// Runs `print_notices` on stderr on its own thread; the join carries the writes' outcome.
pub(crate) fn spawn_notice_printer(
    requests: Receiver<ShellRequest>,
    log: Option<Arc<RunLog>>,
) -> JoinHandle<io::Result<()>> {
    std::thread::spawn(move || {
        // The unlocked handle locks per write: holding `stderr().lock()` for the command's
        // whole run would block every other thread's stderr write, the logger's included, and
        // hang the command at its first warning.
        print_notices(requests, log.as_deref(), &mut std::io::stderr())
    })
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use crossbeam_channel::unbounded;
    use indicatif::TermLike;
    use pes_version::PesVersion;
    use studio_core::{
        AppPaths, Disposition, ExportId, Message, MessageCode, Notice, NoticeKind, RunId, Scope,
        Settings, Severity, StudioTool, ToolContext,
    };

    use super::*;
    use crate::test_dir::TestDir;

    /// The `export_id`-less envelope every run's events share.
    fn envelope(event: PipelineEvent) -> PipelineEventEnvelope {
        PipelineEventEnvelope {
            run_id: RunId(1),
            export_id: None,
            export_revision: None,
            made_at: None,
            event,
        }
    }

    /// A Compiler finding of `severity` with `code` and no context, on export 1.
    fn finding(severity: Severity, code: &'static str) -> PipelineEvent {
        PipelineEvent::Message(Message {
            code: MessageCode {
                tool_id: "compiler",
                code: Cow::Borrowed(code),
            },
            severity,
            disposition: Disposition::Keep,
            scope: Scope::Export {
                export_id: ExportId(1),
            },
            context: Vec::new(),
        })
    }

    /// One run's stream: two exports started, a finding, three parts, both exports done,
    /// the run's end.
    fn run_events() -> Receiver<PipelineEventEnvelope> {
        let (tx, rx) = unbounded();
        let finding = finding(Severity::Warning, "bad_file");
        for event in [
            PipelineEvent::ExportStarted {
                export_id: ExportId(1),
                display_name: "co One".to_owned(),
            },
            PipelineEvent::ExportStarted {
                export_id: ExportId(2),
                display_name: "co Two".to_owned(),
            },
            finding,
            PipelineEvent::Progress {
                processed: 1,
                total: 3,
            },
            PipelineEvent::Progress {
                processed: 2,
                total: 3,
            },
            PipelineEvent::Progress {
                processed: 3,
                total: 3,
            },
            PipelineEvent::ExportProcessed {
                export_id: ExportId(1),
            },
            PipelineEvent::ExportProcessed {
                export_id: ExportId(2),
            },
            PipelineEvent::Complete {
                success: false,
                files_written: 12,
                bytes_written: 4096,
                skipped_exports: 1,
                skipped_folders: 2,
                duplicates: 0,
                folders_with_errors: 3,
            },
        ] {
            tx.send(envelope(event)).unwrap();
        }
        drop(tx);
        rx
    }

    /// The files below `folder`, counted; a folder itself is no file.
    fn file_count(folder: &Path) -> usize {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                if path.is_dir() { file_count(&path) } else { 1 }
            })
            .sum()
    }

    /// A counters line's parts pair (`1/9 parts`), `None` when it has none.
    fn parts_of(line: &str) -> Option<(usize, usize)> {
        let pair = line.strip_suffix(" parts")?.rsplit(" | ").next()?;
        let (done, total) = pair.split_once('/')?;
        let count = |text: &str| text.replace(',', "").parse().ok();
        Some((count(done)?, count(total)?))
    }

    /// EU-CLI-01's export at `dir/<name>`, its Note naming `team`: `Other/readme.txt`, a
    /// team colour and one face folder, completed by `complete_old` (the fixture logo), so
    /// that its upgrade is clean.
    fn old_export(dir: &TestDir, name: &str, team: &str) -> PathBuf {
        let export = dir.path().join(name);
        fs::create_dir_all(export.join("Other")).unwrap();
        fs::write(export.join("Other/readme.txt"), b"x").unwrap();
        fs::write(
            export.join("co Note.txt"),
            format!("Team: {team}\r\n\r\nTeam Colours:\r\n- 1st: 048 146 082\r\n"),
        )
        .unwrap();
        let face = export.join("Faces/XXX05 - A");
        fs::create_dir_all(&face).unwrap();
        for (name, bytes) in export_upgrader::test_exports::FACE_FILES {
            fs::write(face.join(name), bytes).unwrap();
        }
        export_upgrader::test_exports::complete_old(&export, &[]);
        export
    }

    /// `export-upgrader upgrade <exports>... --savefile <the PES 21 fixture save>`, run
    /// in-process through the tool's command line as the binary's sandbox runs it: its exit
    /// code and its events.
    fn upgrade(dir: &TestDir, exports: &[PathBuf]) -> (u8, Vec<PipelineEventEnvelope>) {
        let save = dir.path().join("EDIT");
        fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();

        let tool = export_upgrader::Tool::new();
        let mut settings = Settings::parse("").unwrap();
        settings.merge_defaults(tool.id(), &tool.default_settings());
        let (events_tx, events_rx) = unbounded();
        let (requests_tx, _requests_rx) = unbounded();
        let ctx = ToolContext::new(
            Arc::new(Mutex::new(settings)),
            AppPaths {
                exe_dir: dir.path().to_path_buf(),
                data_dir: Some(dir.path().join("data")),
            },
            events_tx,
            requests_tx,
        );
        let mut args = vec!["export-upgrader", "upgrade"];
        args.extend(exports.iter().map(|export| export.to_str().unwrap()));
        args.extend(["--savefile", save.to_str().unwrap()]);
        let matches = tool.cli_command().try_get_matches_from(args).unwrap();
        let exit_code = tool.cli_run(&matches, &ctx).unwrap();
        drop(ctx);
        (exit_code, events_rx.iter().collect())
    }

    /// The counters the line draws, after each event that gives it some.
    fn drawn_lines(events: &[PipelineEventEnvelope]) -> Vec<String> {
        let mut counts = RunCounts::new();
        events
            .iter()
            .filter_map(|envelope| {
                counts.observe(envelope);
                counts.line()
            })
            .collect()
    }

    // EU-CLI-12
    #[test]
    fn an_upgrades_progress_line_counts_its_one_export_and_the_files_it_writes() {
        // EU-CLI-01's /co/ export and its save.
        let dir = TestDir::new("console_upgrade");
        let export = old_export(&dir, "co - Spring", "/co/");
        let (exit_code, events) = upgrade(&dir, &[export]);
        assert_eq!(exit_code, 0);

        let lines = drawn_lines(&events);
        assert_eq!(lines.first().map(String::as_str), Some("0/1 exports"));
        assert!(
            lines.iter().all(|line| !line.contains("/2 exports")),
            "one upgrade is one export, never two: {lines:?}"
        );
        // The parts are the files the output holds: `colors.txt`, the face
        // folder's files and its `settings.toml` here.
        let files = file_count(&dir.path().join("co Full - Spring"));
        // A line keeps its parts pair until the next `Progress`, so
        // consecutive duplicates collapse to the events' own sequence.
        let mut parts: Vec<(usize, usize)> =
            lines.iter().filter_map(|line| parts_of(line)).collect();
        parts.dedup();
        assert!(
            !parts.is_empty(),
            "the parts counter appears once the files are planned"
        );
        assert!(
            parts.iter().all(|(_, total)| *total == files),
            "the parts total is the output's file count: {parts:?} for {files} files"
        );
        assert!(
            parts.windows(2).all(|pair| pair[0].0 + 1 == pair[1].0),
            "each write counts one part: {parts:?}"
        );
        assert_eq!(parts.last().unwrap().0, files);
        assert_eq!(
            lines.last().unwrap(),
            &format!("1/1 exports | {0}/{0} parts", grouped(files))
        );

        // The finding lines are the run's, the line drawn or not.
        let printed = |draw: bool| {
            let (tx, rx) = unbounded();
            for envelope in events.iter().cloned() {
                tx.send(envelope).unwrap();
            }
            drop(tx);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            print_events(
                rx,
                draw_target(draw, TestTerm::default()),
                None,
                &mut out,
                &mut err,
            )
            .unwrap();
            (out, err)
        };
        let (out_draw, _) = printed(true);
        let (out_piped, err_piped) = printed(false);
        assert_eq!(out_draw, out_piped, "the line changes no stdout byte");
        assert_eq!(err_piped, b"", "nothing is drawn on a piped stderr");
    }

    // EU-CLI-15
    #[test]
    fn an_upgrade_of_two_exports_counts_both_from_the_first_line_and_the_refused_one_as_done() {
        // The second export's team, /trg/, is not in the fixture save, so its upgrade is
        // refused.
        let dir = TestDir::new("console_upgrade_two");
        let exports = [
            old_export(&dir, "co - Spring", "/co/"),
            old_export(&dir, "trg Spring", "/trg/"),
        ];
        let (exit_code, events) = upgrade(&dir, &exports);
        assert_eq!(exit_code, 2);

        let lines = drawn_lines(&events);
        assert_eq!(lines.first().map(String::as_str), Some("0/2 exports"));
        assert!(
            lines
                .iter()
                .all(|line| !line.contains("/1 exports") && !line.contains("/3 exports")),
            "the run's total is its two exports from the first line on: {lines:?}"
        );
        // The first export's parts are drawn while it runs; the refused one has none.
        assert!(lines.iter().any(|line| line.contains(" | ")), "{lines:?}");
        assert_eq!(lines.last().map(String::as_str), Some("2/2 exports"));
    }

    #[test]
    fn the_lines_print_the_same_stdout_whether_the_progress_line_draws_or_not() {
        let mut out_no_draw = Vec::new();
        let mut err_no_draw = Vec::new();
        print_events(
            run_events(),
            ProgressDrawTarget::hidden,
            None,
            &mut out_no_draw,
            &mut err_no_draw,
        )
        .unwrap();
        assert_eq!(out_no_draw, b"- co One: Warning bad_file\n");
        assert_eq!(err_no_draw, b"", "nothing is drawn on a piped stderr");

        let mut out_draw = Vec::new();
        let mut err_draw = Vec::new();
        print_events(
            run_events(),
            draw_target(true, TestTerm::default()),
            None,
            &mut out_draw,
            &mut err_draw,
        )
        .unwrap();
        assert_eq!(out_draw, out_no_draw, "the line changes no stdout byte");
        let err = String::from_utf8(err_draw).unwrap();
        assert!(
            err.starts_with(
                "Done: 12 files written, 1 export skipped, 2 folders skipped, 3 folders with errors, 0:"
            ),
            "the summary is all a drawn run leaves on stderr: {err}"
        );
    }

    #[test]
    fn the_progress_line_is_the_counters_alone_the_template_adding_brackets_and_clock() {
        assert_eq!(
            progress_line(3, 12, Some((1284, 4010))),
            "3/12 exports | 1,284/4,010 parts"
        );
        assert_eq!(progress_line(0, 1, None), "0/1 exports");
    }

    /// A terminal the progress line draws on: `TermLike` over a shared `Screen`, so a
    /// test reads what the draws left — every flushed bar line in `frames`, the screen's
    /// rows in `lines`. `out`/`err` write on the same screen through `ScreenWrite`, as
    /// they do on the real terminal.
    #[derive(Clone, Debug, Default)]
    struct TestTerm(Arc<Mutex<Screen>>);

    /// What the terminal shows: `lines` is the screen, the bar's line the one the cursor
    /// (`row`) is on; `frames` is every flushed bar line — a draw's line, padding trimmed,
    /// a clear's emptiness.
    #[derive(Debug, Default)]
    struct Screen {
        lines: Vec<String>,
        row: usize,
        frames: Vec<String>,
    }

    impl Screen {
        /// The row the cursor is on, a blank row when nothing wrote there yet.
        fn cursor_line(&mut self) -> &mut String {
            while self.lines.len() <= self.row {
                self.lines.push(String::new());
            }
            &mut self.lines[self.row]
        }

        /// `text` written where the cursor is, each `\n` moving to the next row.
        fn write(&mut self, text: &str) {
            for (index, part) in text.split('\n').enumerate() {
                if index > 0 {
                    self.row += 1;
                }
                self.cursor_line().push_str(part);
            }
        }
    }

    impl TermLike for TestTerm {
        fn width(&self) -> u16 {
            80
        }

        fn move_cursor_up(&self, n: usize) -> io::Result<()> {
            let mut screen = self.0.lock().unwrap();
            screen.row = screen.row.saturating_sub(n);
            Ok(())
        }

        fn move_cursor_down(&self, n: usize) -> io::Result<()> {
            self.0.lock().unwrap().row += n;
            Ok(())
        }

        fn move_cursor_right(&self, _n: usize) -> io::Result<()> {
            Ok(())
        }

        fn move_cursor_left(&self, _n: usize) -> io::Result<()> {
            Ok(())
        }

        fn write_line(&self, s: &str) -> io::Result<()> {
            self.0.lock().unwrap().write(&format!("{s}\n"));
            Ok(())
        }

        fn write_str(&self, s: &str) -> io::Result<()> {
            self.0.lock().unwrap().write(s);
            Ok(())
        }

        fn clear_line(&self) -> io::Result<()> {
            self.0.lock().unwrap().cursor_line().clear();
            Ok(())
        }

        fn flush(&self) -> io::Result<()> {
            let mut screen = self.0.lock().unwrap();
            let line = screen.lines.get(screen.row).cloned().unwrap_or_default();
            screen.frames.push(line.trim_end().to_owned());
            Ok(())
        }
    }

    impl TestTerm {
        /// The line each bar draw flushed, a `""` for a clear nothing followed.
        fn frames(&self) -> Vec<String> {
            self.0.lock().unwrap().frames.clone()
        }

        /// The screen's rows as they stand.
        fn lines(&self) -> Vec<String> {
            self.0.lock().unwrap().lines.clone()
        }
    }

    /// A `Write` whose bytes land on `term`'s screen: `out` and `err` write on the same
    /// terminal the bar draws on.
    struct ScreenWrite(TestTerm);

    impl Write for ScreenWrite {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let text = String::from_utf8_lossy(buf);
            self.0.0.lock().unwrap().write(&text);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// The `draw_target` `print_events` is given: `term` as the target for a drawn run,
    /// `hidden` for a piped one — where `term` goes unused.
    fn draw_target(draw: bool, term: TestTerm) -> impl FnOnce() -> ProgressDrawTarget {
        move || {
            if draw {
                ProgressDrawTarget::term_like(Box::new(term))
            } else {
                ProgressDrawTarget::hidden()
            }
        }
    }

    /// `line` is a drawn progress line with `counters` and a clock: `[ <counters> | m:ss ]`.
    fn is_progress_line(line: &str, counters: &str) -> bool {
        let Some(inner) = line
            .strip_prefix("[ ")
            .and_then(|line| line.strip_suffix(" ]"))
        else {
            return false;
        };
        let Some((got, clock)) = inner.rsplit_once(" | ") else {
            return false;
        };
        got == counters && is_clock(clock)
    }

    /// `m:ss`: one or more digits, a colon, two digits.
    fn is_clock(text: &str) -> bool {
        let Some((minutes, seconds)) = text.split_once(':') else {
            return false;
        };
        !minutes.is_empty()
            && seconds.len() == 2
            && minutes.bytes().all(|byte| byte.is_ascii_digit())
            && seconds.bytes().all(|byte| byte.is_ascii_digit())
    }

    // The line indicatif draws on the terminal: `[ <counters> | m:ss ]` — the counters
    // message the run sets and the clock the style renders on every draw.
    #[test]
    fn the_drawn_progress_line_is_the_counters_and_the_clock() {
        let term = TestTerm::default();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        print_events(
            run_events(),
            draw_target(true, term.clone()),
            None,
            &mut out,
            &mut err,
        )
        .unwrap();

        let frames = term.frames();
        assert!(
            frames
                .iter()
                .any(|line| is_progress_line(line, "0/2 exports")),
            "the first counters line drawn, with its clock: {frames:?}"
        );
        assert!(
            frames
                .iter()
                .any(|line| is_progress_line(line, "2/2 exports | 3/3 parts")),
            "the last counters line drawn: {frames:?}"
        );
    }

    // The steady tick redraws the line from its own thread while no event comes, so the
    // clock moves between findings.
    #[test]
    fn the_line_draws_again_while_no_event_comes() {
        let term = TestTerm::default();
        let (tx, rx) = unbounded();
        let printer = {
            let term = term.clone();
            std::thread::spawn(move || {
                let (mut out, mut err) = (Vec::new(), Vec::new());
                print_events(rx, draw_target(true, term), None, &mut out, &mut err).unwrap();
            })
        };
        for event in [
            PipelineEvent::ExportStarted {
                export_id: ExportId(1),
                display_name: "co One".to_owned(),
            },
            PipelineEvent::Progress {
                processed: 1,
                total: 3,
            },
        ] {
            tx.send(envelope(event)).unwrap();
        }

        // The events' own draw lands first.
        let deadline = Instant::now() + Duration::from_secs(120);
        while term.frames().is_empty() {
            assert!(Instant::now() < deadline, "the events' draw never landed");
            std::thread::sleep(Duration::from_millis(10));
        }
        // The next frame can only be the steady tick's: no event is coming. The
        // count is read while the channel is still open — after it ends the run's
        // own finish draws one more.
        let seen = term.frames().len();
        let deadline = Instant::now() + Duration::from_secs(120);
        while term.frames().len() == seen && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        let drew_again = term.frames().len() > seen;
        drop(tx);
        printer.join().unwrap();

        assert!(
            drew_again,
            "no draw came while the channel was quiet: {:?}",
            term.frames()
        );
    }

    // `Complete` clears the line, then prints the summary where it stood: the terminal's
    // last line is the `Done:` line, with nothing of the progress line left on it.
    #[test]
    fn a_completed_run_clears_the_line_before_the_summary() {
        let term = TestTerm::default();
        let (mut out, mut err) = (ScreenWrite(term.clone()), ScreenWrite(term.clone()));
        print_events(
            run_events(),
            draw_target(true, term.clone()),
            None,
            &mut out,
            &mut err,
        )
        .unwrap();

        let frames = term.frames();
        assert!(
            frames
                .iter()
                .any(|line| is_progress_line(line, "2/2 exports | 3/3 parts")),
            "the line drew before it was cleared: {frames:?}"
        );
        let lines = term.lines();
        let last = lines.iter().rev().find(|line| !line.trim_end().is_empty());
        assert!(
            last.is_some_and(|line| {
                line.starts_with(
                    "Done: 12 files written, 1 export skipped, 2 folders skipped, 3 folders with errors, 0:",
                )
            }),
            "the summary stands where the line was: {lines:?}"
        );
    }

    // A stream that ends without `Complete` (a `check`, an upgrade stopped early) leaves
    // the terminal as it was: the last draw is the cleared line.
    #[test]
    fn a_run_ending_without_complete_leaves_the_terminal_cleared() {
        let term = TestTerm::default();
        let (tx, rx) = unbounded();
        for event in [
            PipelineEvent::ExportStarted {
                export_id: ExportId(1),
                display_name: "co One".to_owned(),
            },
            PipelineEvent::Progress {
                processed: 1,
                total: 3,
            },
        ] {
            tx.send(envelope(event)).unwrap();
        }
        drop(tx);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        print_events(
            rx,
            draw_target(true, term.clone()),
            None,
            &mut out,
            &mut err,
        )
        .unwrap();

        let frames = term.frames();
        assert!(
            frames
                .iter()
                .any(|line| is_progress_line(line, "0/1 exports | 1/3 parts")),
            "the line drew: {frames:?}"
        );
        assert_eq!(
            frames.last().map(String::as_str),
            Some(""),
            "the last thing the terminal saw is the line cleared: {frames:?}"
        );
    }

    #[test]
    fn the_summary_line_counts_the_run_with_each_plural_right() {
        assert_eq!(
            summary_line(1284, 2, 2, 1, Duration::from_secs(42)),
            "Done: 1,284 files written, 2 exports skipped, 2 folders skipped, 1 folder with errors, 0:42"
        );
        assert_eq!(
            summary_line(1, 1, 1, 0, Duration::from_secs(5)),
            "Done: 1 file written, 1 export skipped, 1 folder skipped, 0 folders with errors, 0:05"
        );
        assert_eq!(
            summary_line(0, 0, 0, 3, Duration::from_secs(62 * 60 + 7)),
            "Done: 0 files written, 0 exports skipped, 0 folders skipped, 3 folders with errors, 62:07"
        );
    }

    #[test]
    fn the_progress_counters_start_empty_and_count_exports_and_parts() {
        let mut counts = RunCounts::new();
        assert_eq!(counts.line(), None, "no line before the first export");
        let finding = run_events()
            .iter()
            .find(|envelope| matches!(envelope.event, PipelineEvent::Message(_)))
            .unwrap();
        counts.observe(&finding);
        assert_eq!(counts.line(), None, "a finding is no export either");
        counts.observe(&envelope(PipelineEvent::ExportStarted {
            export_id: ExportId(1),
            display_name: "co One".to_owned(),
        }));
        counts.observe(&envelope(PipelineEvent::ExportStarted {
            export_id: ExportId(2),
            display_name: "co Two".to_owned(),
        }));
        assert_eq!(counts.line().as_deref(), Some("0/2 exports"));
        counts.observe(&envelope(PipelineEvent::ExportProcessed {
            export_id: ExportId(1),
        }));
        counts.observe(&envelope(PipelineEvent::Progress {
            processed: 3,
            total: 6,
        }));
        assert_eq!(counts.line().as_deref(), Some("1/2 exports | 3/6 parts"));
    }

    #[test]
    fn the_parts_counter_is_the_current_runs() {
        // A run of several exports, each export a run of its own: the first one's parts
        // leave the line with the second's first event, until the second's own arrive.
        let mut counts = RunCounts::new();
        for (run, event, line) in [
            (
                1,
                PipelineEvent::ExportsExpected { total: 2 },
                "0/2 exports",
            ),
            (
                1,
                PipelineEvent::Progress {
                    processed: 1,
                    total: 4,
                },
                "0/2 exports | 1/4 parts",
            ),
            (
                1,
                PipelineEvent::ExportProcessed {
                    export_id: ExportId(1),
                },
                "1/2 exports | 1/4 parts",
            ),
            (
                2,
                PipelineEvent::Output("Upgrading co - Autumn".to_owned()),
                "1/2 exports",
            ),
            (
                2,
                PipelineEvent::Progress {
                    processed: 2,
                    total: 7,
                },
                "1/2 exports | 2/7 parts",
            ),
            (
                2,
                PipelineEvent::ExportProcessed {
                    export_id: ExportId(1),
                },
                "2/2 exports | 2/7 parts",
            ),
        ] {
            counts.observe(&PipelineEventEnvelope {
                run_id: RunId(run),
                ..envelope(event)
            });
            assert_eq!(counts.line().as_deref(), Some(line), "run {run}");
        }

        // A compile is one run: its parts stay on every line after the first `Progress`.
        let events: Vec<PipelineEventEnvelope> = run_events().iter().collect();
        let lines = drawn_lines(&events);
        let first = lines.iter().position(|line| line.contains(" | ")).unwrap();
        assert!(
            lines[first..].iter().all(|line| line.contains(" | ")),
            "{lines:?}"
        );
    }

    #[test]
    fn an_exports_name_alone_is_no_export_started() {
        // A name for an id that is no export of its own (the upgrader's
        // output) neither starts the drawing nor raises the total.
        let mut counts = RunCounts::new();
        counts.observe(&envelope(PipelineEvent::ExportStarted {
            export_id: ExportId(1),
            display_name: "co Spring".to_owned(),
        }));
        counts.observe(&envelope(PipelineEvent::ExportNamed {
            export_id: ExportId(2),
            display_name: "co Full Spring".to_owned(),
        }));
        assert_eq!(counts.line().as_deref(), Some("0/1 exports"));
    }

    #[test]
    fn the_progress_counters_never_count_more_exports_done_than_started() {
        let mut counts = RunCounts::new();
        for envelope in run_events() {
            counts.observe(&envelope);
        }
        assert!(
            counts.exports_done <= counts.exports_total(),
            "{} of {}",
            counts.exports_done,
            counts.exports_total()
        );
        assert_eq!(counts.line().as_deref(), Some("2/2 exports | 3/3 parts"));
    }

    #[test]
    fn grouped_groups_digits_by_threes() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(284), "284");
        assert_eq!(grouped(284_010), "284,010");
    }

    #[test]
    fn the_notice_printer_writes_each_notices_text_and_skips_other_requests() {
        let (tx, rx) = unbounded();
        tx.send(ShellRequest::Notify(Notice {
            text: "Switched to PES 2019".to_owned(),
            kind: NoticeKind::Info,
            action: None,
        }))
        .unwrap();
        tx.send(ShellRequest::SettingsChanged).unwrap();
        tx.send(ShellRequest::Close).unwrap();
        tx.send(ShellRequest::Notify(Notice {
            text: "Compiled 48 exports".to_owned(),
            kind: NoticeKind::Success,
            action: None,
        }))
        .unwrap();
        drop(tx);
        let mut out = Vec::new();
        print_notices(rx, None, &mut out).unwrap();
        assert_eq!(out, b"Switched to PES 2019\nCompiled 48 exports\n");
    }

    /// A run's log in a fresh file of `dir`, and the file's path to read it back.
    fn run_log(dir: &TestDir) -> (RunLog, PathBuf) {
        let path = dir.path().join("run_log.txt");
        (RunLog::open(&path).unwrap(), path)
    }

    #[test]
    fn with_a_log_an_info_line_goes_to_the_log_alone_and_every_other_line_to_both() {
        let dir = TestDir::new("console_log");
        let (log, path) = run_log(&dir);
        let (tx, rx) = unbounded();
        tx.send(envelope(PipelineEvent::ExportStarted {
            export_id: ExportId(1),
            display_name: "co One".to_owned(),
        }))
        .unwrap();
        tx.send(envelope(finding(Severity::Info, "export_identified")))
            .unwrap();
        tx.send(PipelineEventEnvelope {
            made_at: Some(Duration::from_millis(42)),
            ..envelope(finding(Severity::Warning, "bad_file"))
        })
        .unwrap();
        tx.send(envelope(PipelineEvent::Output(
            "Written: out.cpk".to_owned(),
        )))
        .unwrap();
        tx.send(envelope(PipelineEvent::Complete {
            success: true,
            files_written: 1,
            bytes_written: 512,
            skipped_exports: 0,
            skipped_folders: 0,
            duplicates: 0,
            folders_with_errors: 0,
        }))
        .unwrap();
        drop(tx);

        let (mut out, mut err) = (Vec::new(), Vec::new());
        print_events(
            rx,
            ProgressDrawTarget::hidden,
            Some(&log),
            &mut out,
            &mut err,
        )
        .unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "+0.042 - co One: Warning bad_file\nWritten: out.cpk\n"
        );
        assert_eq!(err, b"", "the summary reaches stderr only when drawn");
        let logged = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = logged.lines().collect();
        assert_eq!(
            lines[..lines.len().min(3)],
            [
                "- co One: Info export_identified",
                "+0.042 - co One: Warning bad_file",
                "Written: out.cpk",
            ],
            "{logged}"
        );
        assert_eq!(lines.len(), 4, "{logged}");
        assert!(
            lines[3].starts_with(
                "Done: 1 file written, 0 exports skipped, 0 folders skipped, 0 folders with errors, 0:"
            ),
            "{logged}"
        );
    }

    #[test]
    fn with_a_log_each_notice_goes_to_stderr_and_to_the_log() {
        let dir = TestDir::new("console_notice_log");
        let (log, path) = run_log(&dir);
        let (tx, rx) = unbounded();
        tx.send(ShellRequest::Notify(Notice {
            text: "Compiled 48 exports".to_owned(),
            kind: NoticeKind::Success,
            action: None,
        }))
        .unwrap();
        drop(tx);

        let mut out = Vec::new();
        print_notices(rx, Some(&log), &mut out).unwrap();

        assert_eq!(out, b"Compiled 48 exports\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "Compiled 48 exports\n");
    }

    #[test]
    fn the_panic_hook_writes_the_panic_and_its_frames_to_the_run_log() {
        test_scratch::install_panic_hook();
        let dir = TestDir::new("console_panic");
        let (log, path) = run_log(&dir);
        // The harness's hook is parked aside and restored before any assertion, so a
        // failing assertion panics through it.
        let hooks = crate::gui_log::PANIC_HOOK_TESTS.lock().unwrap();
        let saved = panic::take_hook();
        // The hook `log_panics` chains before its own, standing in for the
        // harness's.
        let previous_ran = Arc::new(AtomicBool::new(false));
        panic::set_hook({
            let previous_ran = Arc::clone(&previous_ran);
            Box::new(move |_| previous_ran.store(true, Ordering::Relaxed))
        });
        log_panics(Arc::new(log));
        let result = panic::catch_unwind(|| panic!("probe 9"));
        panic::set_hook(saved);
        drop(hooks);
        assert!(result.is_err());
        assert!(previous_ran.load(Ordering::Relaxed));

        let logged = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = logged.lines().collect();
        let probe = lines
            .iter()
            .position(|line| line.contains("probe 9"))
            .unwrap_or_else(|| panic!("no panic line in {logged:?}"));
        // A frame line is `  <index>: 0x<address>`, the module's offset or not.
        let frame = |line: &&str| {
            line.trim_start()
                .split_once(": 0x")
                .is_some_and(|(index, _)| index.parse::<usize>().is_ok())
        };
        assert!(lines[probe + 1..].iter().any(frame), "{logged}");
    }

    #[test]
    fn the_timestamp_prefix_is_whole_seconds_then_three_truncated_milliseconds() {
        assert_eq!(timestamp_prefix(Duration::from_millis(42)), "+0.042 ");
        assert_eq!(
            timestamp_prefix(Duration::from_micros(125_500_999)),
            "+125.500 "
        );
    }

    // TC-CLI-13
    #[test]
    fn a_timed_finding_prints_its_seconds_since_the_run_started_before_the_line() {
        let (tx, rx) = unbounded();
        tx.send(envelope(PipelineEvent::ExportStarted {
            export_id: ExportId(1),
            display_name: "co Spring.zip".to_owned(),
        }))
        .unwrap();
        tx.send(PipelineEventEnvelope {
            made_at: Some(Duration::from_millis(12_345)),
            ..envelope(finding(Severity::Warning, "bad_file"))
        })
        .unwrap();
        tx.send(envelope(finding(Severity::Warning, "bad_file")))
            .unwrap();
        drop(tx);

        let mut out = Vec::new();
        print_events(
            rx,
            ProgressDrawTarget::hidden,
            None,
            &mut out,
            &mut Vec::new(),
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "+12.345 - co Spring.zip: Warning bad_file\n- co Spring.zip: Warning bad_file\n"
        );
    }
}

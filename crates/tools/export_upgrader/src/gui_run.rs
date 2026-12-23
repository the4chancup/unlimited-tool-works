//! The window's reads and its run.
//!
//! `old_exports` is listed on the first frame, and again a second after the
//! last change in it. The listed exports are read on a thread, each as the
//! upgrade reads it up to the write, and shown as grid rows. Save discovery
//! fills the Save field until the member edits it.
//!
//! An export dropped on the window is copied into `old_exports`.
//!
//! The Upgrade button upgrades the exports `old_exports` then holds, on a
//! thread of its own: each has its own `upgrade` command, parsed by the command
//! line's own parser, and `upgrade::run_each` runs them. Its events are drained
//! into the log each frame.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use pes_savefile::discovery::SavefileCandidate;
use pes_version::PesVersion;
use pipeline::{FolderChange, FolderWatch};
use studio_core::{
    ActionEffect, CliError, CommandRun, EventLines, LogLine, Notice, NoticeAction, NoticeKind,
    PipelineEvent, PipelineEventEnvelope, Polled, Severity, ToolContext, until_next_second,
};

use export_grid::{CellKey, Row};

use crate::cancel::RunCancel;
use crate::cli::{UpgradeArgs, upgrade_args};
use crate::grid_rows::{self, ReadRow};
use crate::messages::Code;
use crate::source::{is_archive, source_name};
use crate::{Tool, upgrade};

/// Save discovery for the window's Save field: the saves of one version under
/// Documents, newest first (`discover_savefiles` in the window, a folder of the
/// test's own under `cargo test`, which must never list the developer's saves).
pub(crate) type Discover = Box<dyn Fn(PesVersion) -> Vec<SavefileCandidate>>;

/// Discovery under the shell's Documents folder.
#[cfg(not(test))]
pub(crate) fn default_discover() -> Discover {
    Box::new(pes_savefile::discovery::discover_savefiles)
}

/// `default_discover` under `cargo test`: a test reaching the real Documents
/// folder panics; the tests build the tool with `Tool::with_documents`.
#[cfg(test)]
pub(crate) fn default_discover() -> Discover {
    Box::new(|_| {
        panic!("a test reached the real Documents folder: build the tool with with_documents")
    })
}

/// What makes the watch over `old_exports` just before it is listed; `None` when
/// the folder is not watched.
pub(crate) type MakeWatch = fn(&Path, &ToolContext) -> Option<FolderWatch>;

/// The system's watch.
#[cfg(not(test))]
pub(crate) fn default_watch() -> MakeWatch {
    watch_old_exports
}

/// `default_watch` under `cargo test`: no watch, or a test that writes an export
/// and then takes over a second on a loaded machine would meet a read it never
/// asked for. A test of the watch gives its tool the real one.
#[cfg(test)]
pub(crate) fn default_watch() -> MakeWatch {
    |_, _| None
}

/// The watch over `folder` in the window. Each change asks `ctx` for a frame, so
/// a window at rest looks at the watch again. A folder that cannot be watched is
/// a line in the diagnostic log, and its changes do not show.
pub(crate) fn watch_old_exports(folder: &Path, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    match FolderWatch::new(folder, move || {
        wake.request_repaint_after(Duration::ZERO);
    }) {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("the old exports are not read again when their folder changes: {error}");
            None
        }
    }
}

/// `exe_dir`'s `old_exports` folder, the one the window lists and the run
/// upgrades.
pub(crate) fn old_exports(ctx: &ToolContext) -> PathBuf {
    ctx.paths().exe_dir.join("old_exports")
}

/// Whether a path dropped on the window is taken for an old export, as
/// `upgrade::exports_in` takes one: a folder, a `.zip` or a `.7z`.
pub(crate) fn is_export(path: &Path) -> bool {
    path.is_dir() || is_archive(path)
}

/// The exports folder `-o` writes and the arguments row names: the
/// executable's folder joined with `exports_folder_path`, an absolute path
/// replacing it (`Path::join`).
pub(crate) fn exports_folder(ctx: &ToolContext) -> PathBuf {
    ctx.paths().exe_dir.join(ctx.common().exports_folder_path)
}

/// What a read of the listed exports runs with: their paths, the Save text
/// and the exports folder `-o` writes.
struct ReadRequest {
    /// The listed exports' paths, in listing order.
    paths: Vec<PathBuf>,
    /// The Save field's text: the save a team export is read with.
    save_text: String,
    /// The exports folder, `-o`.
    output: PathBuf,
}

/// What `Reads::poll` found this frame.
pub(crate) enum ReadPoll {
    /// No read ended.
    Nothing,
    /// A read ended: its rows are the grid's.
    Rows {
        /// The rows' log lines, those `grid_rows::row_lines` gives each row, in
        /// the rows' order.
        lines: Vec<LogLine>,
        /// The grid cell each of `lines` acts for, in the same order.
        cells: Vec<CellKey>,
    },
    /// A read's thread panicked: the rows stay, the log gets one Error line.
    Stopped,
}

/// The window's read of the listed exports: a thread has every export read as
/// the upgrade reads it up to the write, a few at once
/// ([`grid_rows::read_rows`]), its ended rows the grid's. `Tool::refresh` says
/// when a read starts. One asked for while another runs starts once that one
/// ends, the ended read's rows dropped then.
#[derive(Default)]
pub(crate) struct Reads {
    /// The rows the grid shows: the last ended read's. When there are none at a
    /// start, the listing's take their place until a read ends.
    rows: Vec<Row>,
    /// Each row's readiness, in the same order: `rows` and `ready` are
    /// written together and never apart.
    ready: Vec<bool>,
    /// The read in flight.
    running: Option<JoinHandle<Vec<ReadRow>>>,
    /// The read to start once the one in flight ends: the last one asked for
    /// meanwhile.
    queued: Option<ReadRequest>,
    /// The Save text and the exports folder of the last start; `None` before
    /// the first.
    started_with: Option<(String, PathBuf)>,
}

impl Reads {
    /// Starts a read of `paths` with `save_text` and `output`, or queues it
    /// when one is in flight. When the grid has no rows, before the first read
    /// or after a read of no export, the listing's take their place until a
    /// read ends.
    pub(crate) fn start(&mut self, paths: Vec<PathBuf>, save_text: String, output: PathBuf) {
        if self.rows.is_empty() {
            let listing = grid_rows::listing_rows(&paths);
            self.ready = vec![false; listing.len()];
            self.rows = listing.into_iter().map(|read| read.row).collect();
        }
        self.started_with = Some((save_text.clone(), output.clone()));
        let request = ReadRequest {
            paths,
            save_text,
            output,
        };
        if self.running.is_some() {
            self.queued = Some(request);
        } else {
            self.launch(request);
        }
    }

    /// Whether the last start was made with `save_text` and `output`.
    fn started_with(&self, save_text: &str, output: &Path) -> bool {
        self.started_with
            .as_ref()
            .is_some_and(|(save, folder)| save == save_text && folder == output)
    }

    /// Spawns the read `request` asks for.
    fn launch(&mut self, request: ReadRequest) {
        self.running = Some(std::thread::spawn(move || {
            grid_rows::read_rows(request.paths, request.save_text, request.output)
        }));
    }

    /// The read in flight's end, polled once a frame: an ended read's rows
    /// become the grid's; a queued one starts at once and the ended one's rows
    /// are dropped; a panicked thread reports `Stopped`, the rows kept.
    pub(crate) fn poll(&mut self) -> ReadPoll {
        let Some(running) = self.running.take_if(|running| running.is_finished()) else {
            return ReadPoll::Nothing;
        };
        let outcome = running.join();
        if let Some(request) = self.queued.take() {
            self.launch(request);
            return ReadPoll::Nothing;
        }
        match outcome {
            Ok(rows) => {
                let mut lines = Vec::new();
                let mut cells = Vec::new();
                let (rows, ready): (Vec<Row>, Vec<bool>) = rows
                    .into_iter()
                    .map(|mut read| {
                        let (row_lines, row_cells) = grid_rows::row_lines(&mut read.row);
                        lines.extend(row_lines);
                        cells.extend(row_cells);
                        (read.row, read.ready)
                    })
                    .unzip();
                self.rows = rows;
                self.ready = ready;
                ReadPoll::Rows { lines, cells }
            }
            Err(_) => ReadPoll::Stopped,
        }
    }

    /// Whether a read is in flight, or ended and not yet polled.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The rows the grid shows.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Each row's readiness, in `rows`' order: whether the read left the
    /// export ready to upgrade.
    pub(crate) fn ready(&self) -> &[bool] {
        &self.ready
    }

    /// Whether the last ended read left an export ready to upgrade.
    pub(crate) fn any_ready(&self) -> bool {
        self.ready.iter().any(|ready| *ready)
    }
}

impl Tool {
    /// What the window looks up before it draws: `old_exports`' listing, on the
    /// first frame and once the folder has changed (`folder_settled`), and save
    /// discovery, once per selected version. While the member has not edited
    /// the Save field it takes the newest save found; once edited, discovery
    /// never changes it.
    ///
    /// A changed folder's listing always starts a read, an empty one or one that
    /// failed too: a read of no export ends with no rows, which clears the last
    /// read's. Otherwise a read starts when the listing holds an export and the
    /// Save text or the exports folder differs from the last start's.
    ///
    /// During a run nothing is looked up, because a read's end takes the run's
    /// outcomes off the grid. What changes meanwhile (`old_exports`, the exports
    /// folder or the selected version) waits for the first frame after the run's
    /// end.
    pub(crate) fn refresh(&mut self, ctx: &ToolContext) {
        if self.run.is_some() {
            return;
        }
        let changed = self.folder_settled(ctx);
        if changed || self.exports.is_none() {
            self.list_old_exports(ctx);
        }
        let version = ctx.common().pes_version;
        if self.discovered_for != Some(version) {
            self.discovered_for = Some(version);
            if !self.save_edited {
                self.save_text = (self.discover)(version)
                    .into_iter()
                    .next()
                    .map(|candidate| candidate.path.display().to_string())
                    .unwrap_or_default();
            }
        }
        let listed: &[PathBuf] = match &self.exports {
            Some(Ok(paths)) => paths,
            Some(Err(_)) | None => &[],
        };
        let output = exports_folder(ctx);
        let outdated = !self.reads.started_with(&self.save_text, &output);
        if changed || (outdated && !listed.is_empty()) {
            self.reads
                .start(listed.to_vec(), self.save_text.clone(), output);
        }
    }

    /// Lists `old_exports` under a new watch.
    fn list_old_exports(&mut self, ctx: &ToolContext) {
        let folder = old_exports(ctx);
        // Before the listing, so that a change made during it is seen.
        self.watch = (self.make_watch)(&folder, ctx);
        self.exports = Some(upgrade::exports_in(&folder));
    }

    /// Takes the files and folders dropped in a frame, the exports to be copied
    /// into `old_exports`. When an export is among them and the folder is
    /// missing, it is created, and listed before the copy starts: the listing's
    /// watch is what sees the copy.
    pub(crate) fn take_dropped(&mut self, ctx: &ToolContext, dropped: &[egui::DroppedFileHandle]) {
        let folder = old_exports(ctx);
        let mut created = Ok(());
        if dropped.iter().any(|file| is_export(file.path())) && !folder.exists() {
            created = fs::create_dir_all(&folder);
            self.list_old_exports(ctx);
        }
        let folder = created.map(|()| folder);
        let refusals = self.exports_drop.take(ctx, dropped, folder);
        self.log_refusals(refusals);
    }

    /// Adds an `Error - ` line at the log's end for each of `refusals`: what a
    /// drop did not copy, and why.
    pub(crate) fn log_refusals(&mut self, refusals: impl IntoIterator<Item = String>) {
        let lines = refusals.into_iter();
        self.lines
            .extend(lines.map(|text| LogLine::plain(Severity::Error, text)));
    }

    /// Whether `old_exports` has changed since its watch began and then been
    /// quiet for a second. Until that second is over, a frame is asked for at
    /// its end.
    fn folder_settled(&self, ctx: &ToolContext) -> bool {
        let Some(watch) = &self.watch else {
            return false;
        };
        match watch.change(Instant::now()) {
            FolderChange::None => false,
            FolderChange::Settling(left) => {
                ctx.request_repaint_after(left);
                false
            }
            FolderChange::Settled => true,
        }
    }

    /// Why Upgrade cannot start, as its tip says it; `None` when it can. A
    /// changed `old_exports` holds it back until the read that follows has
    /// ended: the run upgrades what the folder holds, and an export still being
    /// copied in would be upgraded by half. An empty Save field holds it back
    /// when a team export is listed, even beside a ready referee export: the
    /// run would leave the team's out.
    pub(crate) fn upgrade_off(&self) -> Option<&'static str> {
        let changing = self
            .watch
            .as_ref()
            .is_some_and(|watch| watch.change(Instant::now()) != FolderChange::None);
        // An archive's key keeps its extension, which its first word never holds.
        let lists_team = || {
            let mut rows = self.reads.rows().iter();
            rows.any(|row| !upgrade::is_referee_export(&row.key))
        };
        if changing || self.reads.is_running() {
            Some("Waiting for the old exports to be read")
        } else if self.save_text.is_empty() && lists_team() {
            Some("Fill in the Save field first")
        } else if !self.reads.any_ready() {
            Some("No old export is ready to upgrade")
        } else {
            None
        }
    }

    /// Upgrade's click: the exports `old_exports` holds now, each upgraded by
    /// its own command ([`Self::commands`]), so the button cannot upgrade
    /// anything the command line would refuse. When the folder cannot be listed
    /// or the parser refuses a command, no run starts and the log gets one
    /// `Error` line after what it holds; an earlier run's lines go only when a
    /// run starts (`start_run`).
    pub(crate) fn upgrade(&mut self, ctx: &ToolContext) {
        let commands = match self.commands(ctx) {
            Ok(commands) => commands,
            Err(error) => {
                self.lines
                    .push(LogLine::plain(Severity::Error, error.to_string()));
                return;
            }
        };
        let keys = commands
            .iter()
            .map(|(path, _)| grid_rows::key_of(path, &source_name(path)))
            .collect();
        let cancel = Arc::new(RunCancel::default());
        let command_cancel = Arc::clone(&cancel);
        self.start_run(ctx, keys, cancel, move |ctx| {
            let exports: Vec<(&Path, &UpgradeArgs)> = commands
                .iter()
                .map(|(path, args)| (path.as_path(), args))
                .collect();
            // Every command that names a save names the field's.
            let save = exports
                .iter()
                .find(|(_, args)| args.savefile.is_some())
                .map_or(Ok(None), |(_, args)| upgrade::load_save(args));
            Ok(upgrade::run_each(&exports, &save, ctx, &command_cancel))
        });
    }

    /// Each export in `old_exports`, in the listing's order, with its command:
    /// `upgrade <the export> -o <the exports folder>`, and for a team export
    /// `--savefile` with the Save field's text.
    fn commands(&self, ctx: &ToolContext) -> anyhow::Result<Vec<(PathBuf, UpgradeArgs)>> {
        let output = exports_folder(ctx);
        let mut commands = Vec::new();
        for path in upgrade::exports_in(&old_exports(ctx))? {
            let mut words = vec![path.as_os_str(), OsStr::new("-o"), output.as_os_str()];
            if !upgrade::is_referee_export(&source_name(&path)) {
                words.extend([OsStr::new("--savefile"), OsStr::new(&self.save_text)]);
            }
            let args = upgrade_args(&words)?;
            commands.push((path, args));
        }
        Ok(commands)
    }

    /// Cancel's click while a run goes: the command reads it at its next
    /// check.
    pub(crate) fn cancel_run(&self) {
        if self.run.is_some() {
            self.cancel.cancel();
        }
    }

    /// Starts `command` on a thread of its own as the window's run: an
    /// earlier run's lines go, the read's stay ahead of the run's, a fresh
    /// formatter (export ids restart with each run), the written-export
    /// count and the accent reset. `keys` are the rows the run's events
    /// name, in the run's order. The click calls it with the upgrade's
    /// command; a test calls it with a command that waits on it.
    pub(crate) fn start_run(
        &mut self,
        ctx: &ToolContext,
        keys: Vec<String>,
        cancel: Arc<RunCancel>,
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) {
        self.lines.truncate(self.read_len);
        self.formatter = EventLines::new();
        self.upgraded = 0;
        self.written = false;
        self.cancel = cancel;
        self.ended = 0;
        self.run_keys = keys;
        self.run_written = vec![false; self.run_keys.len()];
        self.passed = 0;
        self.outcome_rows = None;
        self.run_line = None;
        self.run_started = Instant::now();
        self.run = Some(CommandRun::start(ctx, command));
    }

    /// `tick`'s poll of the run: each event the log shows becomes a line
    /// (`LogLine::from_event` returns `None` for some), a `migration_clean`
    /// finding counting one written export; once the run has ended its
    /// closing lines are appended and its end told ([`Self::finish_run`]).
    /// A close waiting for the run's end then goes to the shell, the run's
    /// last line already in the log (`RunClose::run_ended`). While the run
    /// goes a frame is asked for at each whole second of its elapsed time,
    /// which the strip, the status bar and the window title show.
    pub(crate) fn tick_run(&mut self, ctx: &ToolContext) {
        let Some(run) = self.run.take() else {
            return;
        };
        match run.poll(|envelope| self.append_event(envelope)) {
            Polled::Running(run) => {
                self.run = Some(run);
                ctx.request_repaint_after(until_next_second(self.run_started.elapsed()));
            }
            Polled::Ended { lines, .. } => {
                self.lines.extend(lines);
                self.finish_run(ctx);
                self.run_close.run_ended(ctx);
            }
        }
    }

    /// `tick`'s poll of the read, beside `tick_run`'s: an ended read's rows
    /// reach the grid and its lines the head of the log, the last run's
    /// outcomes going with them: the read's states are the truth from then
    /// on; a new read's lines replacing the
    /// old read's ahead of the run's; a read whose thread panicked leaves the
    /// rows and logs one line after the read's.
    pub(crate) fn tick_reads(&mut self) {
        match self.reads.poll() {
            ReadPoll::Rows { lines, cells } => {
                self.run_keys.clear();
                self.run_written.clear();
                self.passed = 0;
                self.ended = 0;
                self.outcome_rows = None;
                self.run_line = None;
                let read_len = lines.len();
                self.lines.splice(..self.read_len, lines);
                self.read_len = read_len;
                self.read_cells = cells;
            }
            ReadPoll::Stopped => {
                self.lines.insert(
                    self.read_len,
                    LogLine::plain(
                        Severity::Error,
                        "Reading the old exports stopped unexpectedly".to_owned(),
                    ),
                );
                self.read_len += 1;
            }
            ReadPoll::Nothing => {}
        }
    }

    /// The grid cell the line at `line` in `lines` acts for: a read's line
    /// has one, a run's line and a stopped read's line none.
    pub(crate) fn cell_of(&self, line: usize) -> Option<&CellKey> {
        self.read_cells.get(line)
    }

    /// The run past its first `count` exports: their written marks are final,
    /// so the grid's rows take their outcomes.
    fn pass_exports(&mut self, count: usize) {
        if count > self.passed {
            self.passed = count;
            self.outcome_rows = Some(grid_rows::with_outcomes(
                self.reads.rows(),
                &self.run_keys,
                &self.run_written[..count],
            ));
        }
    }

    /// `envelope`'s line pushed to the log when the log shows the event. A
    /// `migration_clean` finding counts one written export and marks its key's
    /// run written; an event of a later run passes every export before it.
    fn append_event(&mut self, envelope: &PipelineEventEnvelope) {
        let clean = matches!(
            &envelope.event,
            PipelineEvent::Message(message)
                if message.code.code.as_ref() == Code::MigrationClean.as_str()
        );
        if let Some(index) = envelope
            .run_id
            .0
            .checked_sub(upgrade::FIRST_RUN.0)
            .map(|index| index as usize)
            && index < self.run_keys.len()
        {
            self.pass_exports(index);
            if clean {
                self.run_written[index] = true;
            }
            if matches!(envelope.event, PipelineEvent::ExportProcessed { .. }) {
                self.ended = index + 1;
            }
        }
        if clean {
            self.upgraded += 1;
        }
        let source = |name: &str| name.to_owned();
        if let Some(line) = LogLine::from_event(&mut self.formatter, &envelope.event, &source) {
            self.lines.push(line);
        }
    }

    /// The run's end. A run that stopped for its Cancel gives the exports it
    /// ended their outcomes and logs that it was cancelled, with no notice.
    /// Any other gives every export it has not passed its outcome, then
    /// publishes a notice, the exports it wrote counted from its
    /// `migration_clean` findings: `Upgraded N export(s)` with Open exports
    /// folder when at least one was written, `No export upgraded: check the
    /// log` in the error colour with no action when none was. After either,
    /// Switch to the Compiler takes the accent until the next run starts when
    /// at least one export was written.
    fn finish_run(&mut self, ctx: &ToolContext) {
        if self.cancel.stopped_run() {
            self.lines
                .push(LogLine::plain(Severity::Warning, "The run was cancelled"));
            self.pass_exports(self.ended);
            self.run_line = Some(crate::view::strip::cancelled_line(
                self.run_started.elapsed(),
                self.upgraded,
            ));
            self.written = self.upgraded > 0;
            return;
        }
        self.pass_exports(self.run_keys.len());
        self.run_line = Some(crate::view::strip::run_line(
            self.run_started.elapsed(),
            self.upgraded,
        ));
        if self.upgraded == 0 {
            ctx.notify(Notice {
                text: "No export upgraded: check the log".to_owned(),
                kind: NoticeKind::Error,
                action: None,
            });
            return;
        }
        self.written = true;
        let exports = self.upgraded;
        let noun = if exports == 1 { "export" } else { "exports" };
        ctx.notify(Notice {
            text: format!("Upgraded {exports} {noun}"),
            kind: NoticeKind::Success,
            action: Some(NoticeAction {
                label: "Open exports folder".to_owned(),
                effect: ActionEffect::OpenFolder(exports_folder(ctx)),
            }),
        });
    }
}

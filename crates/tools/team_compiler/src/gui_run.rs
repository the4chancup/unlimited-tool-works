//! The window's log: the grid's check's findings, then the `compile` the window starts, of every
//! export or of a picked one, on a thread of its own and through the command line's own parser,
//! preflight and verdict (`cli`), its events drained into the log each frame. The Upgrade
//! DpFileList button's upgrade runs the same way, its lines appended after the run's it answers.

use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(test)]
use crossbeam_channel::Receiver;
use export_grid::{CellKey, Row};
use pes_version::PesVersion;
use studio_core::{
    CommandRun, EventLines, LogLine, LogLink, Message, PipelineEvent, PipelineEventEnvelope,
    Polled, RunningPes, Severity, ToolContext, elapsed_text,
};

use crate::cancel::RunCancel;
use crate::check::live::LiveCheck;
use crate::made_sizes::MadeSizes;
use crate::messages::{Code, TOOL_ID};
use crate::run_cells::RunCells;
use crate::save_question::SaveQuestion;
use crate::view::mode_label;
use crate::written_menus::WrittenMenus;
use crate::{cli, upgrade};

/// The bytes of the run strip's `MB`, as the app's other `MB` texts count them.
const MEGABYTE: u64 = 1_048_576;

/// `bytes` in whole MB, rounded to the nearest.
fn megabytes(bytes: u64) -> u64 {
    (bytes + MEGABYTE / 2) / MEGABYTE
}

/// `N files written (S MB)`, `files` and their `bytes`; `1 file written` for one.
fn files_written(files: usize, bytes: u64) -> String {
    let noun = if files == 1 { "file" } else { "files" };
    format!("{files} {noun} written ({} MB)", megabytes(bytes))
}

/// A compile's latest `MetricsUpdated`.
#[derive(Debug, Clone, Copy)]
struct Metrics {
    files_written: usize,
    bytes_written: u64,
    memory_in_use: usize,
}

/// How a compile ended, as the run strip's line tells it.
#[derive(Debug, Clone, Copy)]
enum CompileEnd {
    /// It ended this long after its start, as the poll that saw the end measured it.
    Finished(Duration),
    /// It stopped for its Cancel ([`RunCancel::stopped_run`]).
    Cancelled,
}

/// An installed game: its PES version and the folder it is in.
#[derive(Debug, Clone)]
pub(crate) struct Game {
    pub(crate) version: PesVersion,
    pub(crate) folder: PathBuf,
}

impl Game {
    /// The game `ctx`'s settings name: the selected version and the folder it is
    /// installed in (`CommonSettings::pes_folder` resolves per version).
    pub(crate) fn of(ctx: &ToolContext) -> Game {
        let common = ctx.common();
        Game {
            version: common.pes_version,
            folder: common.pes_folder(),
        }
    }
}

/// What a compile has reported for the run strip, the toolbar's line beside the Compile
/// button, and for the notice at its end: kept until the next compile starts, whatever runs
/// in between.
struct CompileStrip {
    /// When the compile started: the elapsed time counts from it.
    started: Instant,
    /// The mode the compile runs in.
    mode: cli::Mode,
    /// The game the compile is for, kept from its start so its end names the same one
    /// whatever the settings say by then.
    game: Game,
    /// The output folder the compile writes into, kept from its start as `game` is; `None`
    /// when the settings could not be read.
    output: Option<PathBuf>,
    /// The latest `StageChanged`'s stage.
    stage: Option<String>,
    metrics: Option<Metrics>,
    /// The latest `Progress`, as `(processed, total)`.
    progress: Option<(usize, usize)>,
    /// `Complete`'s files written and their bytes.
    written: Option<(usize, u64)>,
    /// The exports that entered the run so far (`ExportStarted`).
    started_exports: usize,
    /// The exports the run compiled, once its `Complete` came: those started but the ones a
    /// finding refused whole, and none when the run put no file in place.
    compiled_exports: usize,
    /// Whether a finding said the CPKs could not be installed ([`stopped_install`]).
    not_installed: bool,
    /// Whether `savefile_edits_overwritten` was reported.
    edits_overwritten: bool,
    /// `None` while the compile runs.
    end: Option<CompileEnd>,
}

impl CompileStrip {
    /// A compile in `mode` with `ctx`'s settings, started at `started`, that has reported
    /// nothing yet.
    fn new(mode: cli::Mode, ctx: &ToolContext, started: Instant) -> CompileStrip {
        CompileStrip {
            started,
            mode,
            game: Game::of(ctx),
            output: cli::output_folder(ctx).ok(),
            stage: None,
            metrics: None,
            progress: None,
            written: None,
            started_exports: 0,
            compiled_exports: 0,
            not_installed: false,
            edits_overwritten: false,
            end: None,
        }
    }

    /// Keeps what `event` reports for the strip.
    fn take(&mut self, event: &PipelineEvent) {
        match event {
            PipelineEvent::StageChanged { stage } => self.stage = Some(stage.clone()),
            PipelineEvent::MetricsUpdated {
                files_written,
                bytes_written,
                memory_in_use,
            } => {
                self.metrics = Some(Metrics {
                    files_written: *files_written,
                    bytes_written: *bytes_written,
                    memory_in_use: *memory_in_use,
                });
            }
            PipelineEvent::Progress { processed, total } => {
                self.progress = Some((*processed, *total));
            }
            PipelineEvent::Complete {
                files_written,
                bytes_written,
                skipped_exports,
                ..
            } => {
                self.written = Some((*files_written, *bytes_written));
                if *files_written > 0 {
                    self.compiled_exports = self.started_exports - skipped_exports;
                }
            }
            PipelineEvent::ExportStarted { .. } => self.started_exports += 1,
            PipelineEvent::Message(message) => {
                self.not_installed |= stopped_install(message);
                self.edits_overwritten |=
                    message.code.code == Code::SavefileEditsOverwritten.as_str();
            }
            PipelineEvent::ExportNamed { .. }
            | PipelineEvent::ExportsExpected { .. }
            | PipelineEvent::ExportsValidated
            | PipelineEvent::ExportProcessed { .. }
            | PipelineEvent::FolderStatus { .. }
            | PipelineEvent::Output(_)
            | PipelineEvent::ExportRefused { .. }
            | PipelineEvent::UnmigratedContentFound => {}
        }
    }

    /// The line while the compile runs, at `now`: the stage once one came, the elapsed time,
    /// then the files written with their size and the memory in use once the first
    /// `MetricsUpdated` came, joined by ` · `.
    fn live_line(&self, now: Instant) -> String {
        let mut parts = Vec::new();
        parts.extend(self.stage.clone());
        parts.push(elapsed_text(now.saturating_duration_since(self.started)));
        if let Some(metrics) = self.metrics {
            parts.push(files_written(metrics.files_written, metrics.bytes_written));
            parts.push(format!(
                "{} MB of system memory in use",
                megabytes(metrics.memory_in_use as u64)
            ));
        }
        parts.join(" · ")
    }

    /// The line once the compile has ended: `<mode> finished in mm:ss · N files written (S
    /// MB)` from its `Complete`, or `Cancelled: nothing was written`. `None` while it runs,
    /// and for a compile that sent no `Complete` (refused before it compiled).
    fn run_line(&self) -> Option<String> {
        match self.end? {
            CompileEnd::Cancelled => Some("Cancelled: nothing was written".to_owned()),
            CompileEnd::Finished(elapsed) => {
                let (files, bytes) = self.written?;
                Some(format!(
                    "{} finished in {} · {}",
                    mode_label(self.mode),
                    elapsed_text(elapsed),
                    files_written(files, bytes)
                ))
            }
        }
    }
}

/// What the last check, or a run's messages since, found of the game's `DpFileList.bin`.
#[derive(Default, PartialEq)]
enum Dpfl {
    /// The official one (or nothing found yet): no Upgrade DpFileList button.
    #[default]
    Official,
    /// The cup's outdated one (`dpfilelist_outdated`): a compile's preflight would stop it,
    /// so Compile is disabled.
    Outdated,
    /// Neither (`dpfilelist_not_official` or `dpfilelist_cpk_missing`, both Warnings): the
    /// button shows, Compile stays enabled.
    Other,
}

/// The window's log: the grid's last check's findings, then the lines of the latest run,
/// ending with the run's exit code, or with a line saying that it crashed. A run that stopped
/// for its Cancel ends with the cancel line, in place of the exit code or after the crash's.
/// A finding's line is headed by its row's label (`Warning - /co/ - `) for an export with a row
/// in the grid, by the export's file name for one the grid has no row for yet, and by no source
/// for a finding about no export; the console names the export's file instead.
#[derive(Default)]
pub(crate) struct RunLog {
    /// The check's lines, then the run's.
    lines: Vec<LogLine>,
    /// How many of `lines` are the check's: the first `cells.len()`, one per cell line, then
    /// one per run-scoped finding ([`crate::check::live::LiveCheck::list_findings`]), or
    /// a refused check's one `Error - ` line.
    check_len: usize,
    /// The cell each of the check's lines acts for, one per cell line: the cell lines are the
    /// first `cells.len()` of `lines`, so a run-scoped line's `cell_of` is `None`.
    cells: Vec<CellKey>,
    formatter: EventLines,
    /// Each row's label by the row's key, from the last check not refused. A row's key is
    /// the file name a run's `ExportStarted` gives its export, an archive's extension
    /// included, so a run's finding is headed by its row's label.
    labels: HashMap<String, String>,
    run: Option<CommandRun>,
    /// The latest compile's Cancel. It is kept once the run has ended, so the tick that sees
    /// the end can still ask whether Cancel was clicked. `None` before any compile and after
    /// an upgrade, which has no Cancel.
    cancel: Option<Arc<RunCancel>>,
    /// What the latest compile may ask at its savefile step. `None` before any compile and
    /// after an upgrade, which asks nothing.
    save_question: Option<Arc<SaveQuestion>>,
    /// The last check's verdict on the game's `DpFileList.bin`, or a run's latest word on it
    /// since: the toolbar's Upgrade DpFileList button shows unless `Official`, and Compile is
    /// disabled while `Outdated`.
    dpfl: Dpfl,
    /// What the latest compile has reported; `None` before any compile.
    compile: Option<CompileStrip>,
    /// The mode of the compile the run that last ended was and the game it was for,
    /// `None` when that run was not a compile; `poll` sets it at each run's end. The
    /// strip cannot say this: an upgrade keeps the last compile's, its end already kept.
    ended_compile: Option<(cli::Mode, Game)>,
    /// The compile's outcomes over the grid's cells ([`crate::run_cells`]): cleared
    /// when a compile starts, kept once it ends having written files, and cleared
    /// after a run that wrote nothing ([`Self::clear_cells`]).
    run_cells: RunCells,
    /// Where the latest compile leaves the kits' menu icons and colors it wrote, which
    /// `run_cells` takes at its `Complete`.
    written_menus: Arc<WrittenMenus>,
}

/// The findings of a check's `rows` as the log shows them: `row_log_lines` row by row.
fn check_lines(rows: &[Row]) -> (Vec<LogLine>, Vec<CellKey>) {
    let mut lines = Vec::new();
    let mut cells = Vec::new();
    for row in rows {
        let (row_lines, row_cells) = export_grid::row_log_lines(row);
        lines.extend(row_lines);
        cells.extend(row_cells);
    }
    (lines, cells)
}

impl RunLog {
    /// Starts `compile --mode <mode>` on a thread of its own, with an `--export <path>` for each
    /// of `exports`: with none, it takes every export of the exports folder. It goes through the
    /// command line's own parser, preflight and verdict, so the window cannot compile anything
    /// the command line would refuse. A mode the command refuses (sideload where no runtime
    /// serves it), or an export that is gone, is an `Error - ` line in the log. `running` is
    /// the tool's running-PES probe and `made_sizes` the sizes its checks read
    /// ([`LiveCheck::made_sizes`]), both handed to `cli::run`. The previous run's lines go, and
    /// so does what the previous compile reported for the run strip; the check's lines stay.
    /// Called only while no run is in flight: while one runs, the Compile button cancels it or
    /// is disabled, and a row's Compile only this export is greyed.
    pub(crate) fn start_compile(
        &mut self,
        ctx: &ToolContext,
        mode: cli::Mode,
        exports: &[PathBuf],
        running: fn() -> Vec<RunningPes>,
        made_sizes: &Arc<MadeSizes>,
    ) {
        self.lines.truncate(self.check_len);
        // The check's verdict on the game's list stays: the run's preflight reports it again
        // when the list still is not the official one, and the check after the run sets it.
        // A fresh formatter: export ids restart with each run.
        self.formatter = EventLines::new();
        self.compile = Some(CompileStrip::new(mode, ctx, Instant::now()));
        self.run_cells.reset();
        let mode = cli::mode_name(mode);
        let args = [TOOL_ID, "compile", "--mode", mode.as_str()].map(OsString::from);
        let matches = cli::command()
            .try_get_matches_from(args.into_iter().chain(cli::export_args(exports)))
            .expect("every `Mode` is a `--mode` value and any path an `--export` one");
        let cancel = Arc::new(RunCancel::default());
        self.cancel = Some(Arc::clone(&cancel));
        let question = Arc::new(SaveQuestion::new(ctx.clone()));
        self.save_question = Some(Arc::clone(&question));
        let made_sizes = Arc::clone(made_sizes);
        let written_menus = Arc::new(WrittenMenus::default());
        self.written_menus = Arc::clone(&written_menus);
        self.run = Some(CommandRun::start(ctx, move |ctx| {
            cli::run(
                &matches,
                ctx,
                running,
                &cancel,
                &made_sizes,
                &written_menus,
                Some(&question),
            )
        }));
    }

    /// Starts the DpFileList upgrade on a thread of its own: `upgrade::run` applied in
    /// `download`, the folder its preview was made for, never one resolved again from
    /// the settings in the click's frame, with `delete`, the dropped CPKs the dialog
    /// ticked for deletion, which the command line's `--yes` never deletes. The upgrade's
    /// lines are appended after the run's it answers: what the preflight said stays in
    /// the log. Called only while no run is in flight (the dialog opens only then).
    pub(crate) fn start_upgrade(
        &mut self,
        download: PathBuf,
        delete: BTreeSet<String>,
        ctx: &ToolContext,
    ) {
        // A fresh formatter: export ids restart with each run.
        self.formatter = EventLines::new();
        self.cancel = None;
        self.save_question = None;
        self.run = Some(CommandRun::start(ctx, move |ctx| {
            cli::verdict(upgrade::run(&download, true, &delete, ctx))
        }));
    }

    /// Whether the run in flight is a compile, which Cancel can stop: the upgrade cannot be.
    pub(crate) fn can_cancel(&self) -> bool {
        self.run.is_some() && self.cancel.is_some()
    }

    /// Cancels the compile in flight ([`RunCancel::cancel`]); nothing without one. One past the
    /// point where it can stop leaves the save as it is rather than ask about it: the window may
    /// be waiting for the run's end to close.
    pub(crate) fn cancel(&self) {
        if let Some(cancel) = &self.cancel
            && self.run.is_some()
        {
            cancel.cancel();
            self.answer_save(false);
        }
    }

    /// The PES version whose save the compile in flight asks to update; `None` while it asks
    /// nothing.
    pub(crate) fn save_asked(&self) -> Option<PesVersion> {
        self.save_question.as_ref()?.asked()
    }

    /// Answers the compile's question about the save ([`SaveQuestion::answer`]).
    pub(crate) fn answer_save(&self, update: bool) {
        if let Some(question) = &self.save_question {
            question.answer(update);
        }
    }

    /// Whether Cancel was clicked during the latest compile, whether the run stopped for it
    /// or not.
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|cancel| cancel.is_cancelled())
    }

    /// Whether the game's `DpFileList.bin` is not the official one as the last check, or a
    /// run's messages since, found it (`dpfilelist_outdated`, `dpfilelist_not_official` or
    /// `dpfilelist_cpk_missing`): the Upgrade DpFileList button's condition beside "no run in
    /// flight".
    pub(crate) fn dpfl_found(&self) -> bool {
        self.dpfl != Dpfl::Official
    }

    /// Whether the game's `DpFileList.bin` is the cup's outdated one (`dpfilelist_outdated`),
    /// whose Fatal finding a compile's preflight would make: the Compile button's disabled
    /// condition beside "a run in flight".
    pub(crate) fn dpfl_outdated(&self) -> bool {
        self.dpfl == Dpfl::Outdated
    }

    /// Moves what the run has reported into the lines: every event so far while it runs; once
    /// it has ended, the rest and then its closing lines. A compile that stopped for its
    /// Cancel ([`RunCancel::stopped_run`]) gets `The run was cancelled` in place of them, since
    /// they would say that it finished; a crash's line stays, ahead of that one. A
    /// compile's end is kept for the run strip as seen at `now`. Returns the run's exit code
    /// when it ended at this poll; `None` while it runs, with no run, and for a run that
    /// crashed.
    pub(crate) fn poll(&mut self, now: Instant) -> Option<u8> {
        let run = self.run.take()?;
        match run.poll(|envelope| self.append_event(envelope)) {
            Polled::Running(run) => {
                self.run = Some(run);
                None
            }
            Polled::Ended { lines, exit_code } => {
                let stopped = self
                    .cancel
                    .as_ref()
                    .is_some_and(|cancel| cancel.stopped_run());
                let crashed = exit_code.is_none();
                if crashed || !stopped {
                    self.lines.extend(lines);
                }
                if stopped {
                    self.lines
                        .push(LogLine::plain(Severity::Warning, "The run was cancelled"));
                }
                // An upgrade ends after the compile it follows, whose end is already kept.
                self.ended_compile = match &mut self.compile {
                    Some(compile) if compile.end.is_none() => {
                        compile.end = Some(if stopped {
                            CompileEnd::Cancelled
                        } else {
                            CompileEnd::Finished(now.saturating_duration_since(compile.started))
                        });
                        Some((compile.mode, compile.game.clone()))
                    }
                    _ => None,
                };
                exit_code
            }
        }
    }

    /// The compile in flight, if any: not the DpFileList upgrade.
    fn running_compile(&self) -> Option<&CompileStrip> {
        self.compile
            .as_ref()
            .filter(|compile| compile.end.is_none())
    }

    /// The run strip's line while a compile runs, at `now`; `None` with no compile in flight.
    pub(crate) fn live_line(&self, now: Instant) -> Option<String> {
        self.running_compile().map(|compile| compile.live_line(now))
    }

    /// The run strip's line for the last compile once it has ended; `None` before any
    /// compile, while one runs, and after one that sent no `Complete`.
    pub(crate) fn run_line(&self) -> Option<String> {
        self.compile.as_ref().and_then(CompileStrip::run_line)
    }

    /// The mode of the compile the run that last ended was and the game it was for,
    /// `None` when that run was not a compile (the DpFileList upgrade) or none has
    /// ended: for the tick that saw the end, before the next run starts.
    pub(crate) fn ended_compile(&self) -> Option<(cli::Mode, Game)> {
        self.ended_compile.clone()
    }

    /// How many exports the compile that last ended compiled, for the tick that saw the end,
    /// as `ended_compile`. `None` too for a compile that stopped for its Cancel.
    pub(crate) fn compiled_exports(&self) -> Option<usize> {
        self.ended_compile.as_ref()?;
        let compile = self.compile.as_ref()?;
        matches!(compile.end, Some(CompileEnd::Finished(_))).then_some(compile.compiled_exports)
    }

    /// The output folder the latest compile wrote into, whatever the settings say by now.
    pub(crate) fn output_folder(&self) -> Option<&Path> {
        self.compile.as_ref()?.output.as_deref()
    }

    /// Whether the latest compile left its CPKs in the output folder because they could not be
    /// installed ([`stopped_install`]).
    pub(crate) fn not_installed(&self) -> bool {
        self.compile
            .as_ref()
            .is_some_and(|compile| compile.not_installed)
    }

    /// Whether the latest compile reported `savefile_edits_overwritten`: its `.bak` holds the
    /// changes only until the next compile writes the save.
    pub(crate) fn edits_overwritten(&self) -> bool {
        self.compile
            .as_ref()
            .is_some_and(|compile| compile.edits_overwritten)
    }

    /// While a compile runs: its latest `Progress` as `(processed, total)`, `None` before
    /// one came, and the time since its start at `now`. `None` with no compile in flight.
    pub(crate) fn compile_activity(
        &self,
        now: Instant,
    ) -> Option<(Option<(usize, usize)>, Duration)> {
        self.running_compile().map(|compile| {
            (
                compile.progress,
                now.saturating_duration_since(compile.started),
            )
        })
    }

    /// Adds a refusal's line, `Error - ` followed by `error`'s text, at the log's end: that of a
    /// click (`Tool::refuse`) or of a drop that could not do what it is for. A refused check's
    /// is `set_check_refusal`'s.
    pub(crate) fn append_refusal(&mut self, error: &str) {
        self.lines.push(LogLine::plain(Severity::Error, error));
    }

    /// Replaces the check's lines with the refused check's one `Error - ` line, the run's
    /// kept after it: the refusal is the check's whole outcome, so it counts as the
    /// check's `check_len` alone and acts for no cell. `dpfl` keeps what it held (the last
    /// check's verdict, or a run's word since), and so do the rows' labels: a refused check
    /// found nothing of the game's list or of the exports.
    pub(crate) fn set_check_refusal(&mut self, error: &str) {
        self.lines
            .splice(..self.check_len, [LogLine::plain(Severity::Error, error)]);
        self.check_len = 1;
        self.cells = Vec::new();
    }

    /// Replaces the check's lines with those of `rows` and of `list`, its run-scoped
    /// findings, as a step of a check leaves them, ahead of the run's: the rows' lines each
    /// act for their cell, then one line per list finding, headed by its severity alone and
    /// acting for no cell. `dpfl` is set from `list`, and the labels that head a run's lines from
    /// `rows`.
    pub(crate) fn set_check(&mut self, rows: &[Row], list: &[Message]) {
        let (mut lines, cells) = check_lines(rows);
        lines.extend(list.iter().map(|message| LogLine::finding(None, message)));
        let check_len = lines.len();
        self.lines.splice(..self.check_len, lines);
        self.check_len = check_len;
        self.cells = cells;
        self.labels = rows
            .iter()
            .map(|row| (row.key.clone(), row.label.text.clone()))
            .collect();
        self.dpfl = list
            .iter()
            .find_map(|message| dpfl_flag(message.code.code.as_ref()))
            .unwrap_or(Dpfl::Official);
    }

    /// Whether a run is in flight.
    pub(crate) fn is_running(&self) -> bool {
        self.run.is_some()
    }

    /// Every line's text, the check's then the run's, joined with `\n`: the whole log, so a
    /// report holds the findings too; the log panel's filter hides lines for drawing only.
    pub(crate) fn report(&self) -> String {
        self.lines
            .iter()
            .map(LogLine::text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The lines shown, oldest first.
    pub(crate) fn lines(&self) -> &[LogLine] {
        &self.lines
    }

    /// The grid cell the line at `line` in `lines` acts for: a check's cell line has one,
    /// a check's run-scoped list line and a run's line none.
    pub(crate) fn cell_of(&self, line: usize) -> Option<&CellKey> {
        self.cells.get(line)
    }

    /// `envelope`'s line, pushed when the log shows the event, and what it reports for the
    /// run strip kept: a run's events reach the log through `poll`'s `CommandRun::poll`, a
    /// test's through `append_test_events`.
    fn append_event(&mut self, envelope: &PipelineEventEnvelope) {
        // An export no row names (one the check has not listed yet) keeps its file name.
        let label = |name: &str| {
            self.labels
                .get(name)
                .cloned()
                .unwrap_or_else(|| name.to_owned())
        };
        if let PipelineEvent::Message(message) = &envelope.event
            && let Some(dpfl) = dpfl_flag(message.code.code.as_ref())
        {
            self.dpfl = dpfl;
        }
        if let Some(compile) = &mut self.compile {
            compile.take(&envelope.event);
        }
        // The cells are the compile's, never an upgrade's: a refused compile's events
        // are queued all the same and dropped at its end, it having written nothing.
        if self.running_compile().is_some() {
            match &envelope.event {
                PipelineEvent::ExportStarted {
                    export_id,
                    display_name,
                } => {
                    self.run_cells.export_started(*export_id, display_name);
                }
                PipelineEvent::FolderStatus { .. }
                | PipelineEvent::Message(_)
                | PipelineEvent::ExportProcessed { .. } => {
                    self.run_cells.queue(envelope.event.clone());
                }
                PipelineEvent::ExportsValidated => self.run_cells.exports_validated(),
                PipelineEvent::Complete { files_written, .. } => {
                    self.run_cells
                        .complete(*files_written, self.written_menus.take());
                }
                _ => {}
            }
        }
        if let Some(mut line) = LogLine::from_event(&mut self.formatter, &envelope.event, &label) {
            if let PipelineEvent::Message(message) = &envelope.event {
                line.link = apply_link(message);
            }
            self.lines.push(line);
        }
    }

    /// The compile's outcomes over the grid's cells, for the rows the grid draws.
    pub(crate) fn run_cells(&self) -> &RunCells {
        &self.run_cells
    }

    /// Stamps the egui time `now` on the cells in flight not stamped yet
    /// ([`RunCells::stamp`]): called from the tool's view before the rows refresh.
    pub(crate) fn stamp_processing(&mut self, now: f64) {
        self.run_cells.stamp(now);
    }

    /// Places the compile's queued cell events through `check`'s row layouts.
    pub(crate) fn place_cells(&mut self, check: &LiveCheck) {
        self.run_cells.place(check.layouts());
    }

    /// Places all of the compile's cell events again through the row layouts of
    /// `check`, at each step of the check after the run ([`RunCells::place_again`]).
    pub(crate) fn place_cells_again(&mut self, check: &LiveCheck, read: &[PathBuf]) {
        self.run_cells.place_again(check.layouts(), read);
    }

    /// The grid's check has ended, and places the compile's cell events no more
    /// ([`RunCells::check_ended`]).
    pub(crate) fn check_ended(&mut self) {
        self.run_cells.check_ended();
    }

    /// Whether the run that ended keeps its cells' outcomes: it wrote files.
    pub(crate) fn cells_kept(&self) -> bool {
        self.run_cells.keeps_outcomes()
    }

    /// Drops the run's cells' state after a run that wrote nothing; a compile's start
    /// resets them itself (`start_compile`).
    pub(crate) fn clear_cells(&mut self) {
        self.run_cells.reset();
    }
}

/// Whether `message` says that a compile's CPKs could not be installed, which leaves them in the
/// output folder. Only an Error does: `dpfilelist_missing` is a Warning in a run that was never
/// going to install.
fn stopped_install(message: &Message) -> bool {
    message.severity == Severity::Error
        && [
            Code::PesFolderNotFound.as_str(),
            Code::DpfilelistMissing.as_str(),
            Code::DeployTargetUnwritable.as_str(),
            Code::OldCpkLocked.as_str(),
        ]
        .contains(&message.code.code.as_ref())
}

/// The link a `savefile_missing` line ends in: the Save editor, opened with the patch the
/// finding names. `None` for any other finding.
fn apply_link(message: &Message) -> Option<LogLink> {
    if message.code.code != Code::SavefileMissing.as_str() {
        return None;
    }
    let (_, patch) = message.context.iter().find(|(key, _)| *key == "patch")?;
    Some(LogLink {
        label: "Apply in Save editor",
        tip: "Opens the Save editor with this run's patch",
        tool: "save-editor",
        file: PathBuf::from(patch),
    })
}

/// The `Dpfl` a `DpFileList.bin` finding of `code` sets — a run's message in `append_event`, a
/// check's list finding in `set_check`: `Outdated` for `dpfilelist_outdated`, `Other`
/// for the two Warnings the upgrade remedies, `Official` for the upgrade's own report that
/// the list is now the official one (a replacement, or nothing to do): an upgrade stopped
/// before the list is replaced emits neither, so its button stays for the retry. `None` for
/// every other code.
fn dpfl_flag(code: &str) -> Option<Dpfl> {
    if code == Code::DpfilelistOutdated.as_str() {
        return Some(Dpfl::Outdated);
    }
    if [
        Code::DpfilelistNotOfficial.as_str(),
        Code::DpfilelistCpkMissing.as_str(),
    ]
    .contains(&code)
    {
        return Some(Dpfl::Other);
    }
    [
        Code::DpfilelistReplaced.as_str(),
        Code::DpfilelistUpToDate.as_str(),
    ]
    .contains(&code)
    .then_some(Dpfl::Official)
}

/// A context whose own receivers are dropped: `in_flight`'s run emits nothing, and what it
/// emitted would reach the run's own channel through `with_events` anyway.
#[cfg(test)]
fn context() -> ToolContext {
    use std::sync::{Arc, Mutex};

    use crossbeam_channel::unbounded;
    use studio_core::{AppPaths, Settings};

    let (events_tx, _events_rx) = unbounded();
    let (requests_tx, _requests_rx) = unbounded();
    ToolContext::new(
        Arc::new(Mutex::new(Settings::default())),
        AppPaths {
            exe_dir: PathBuf::new(),
            data_dir: None,
        },
        events_tx,
        requests_tx,
    )
}

#[cfg(test)]
impl RunLog {
    /// A log whose compile, in the normal mode, is in flight until `until` delivers (exit
    /// code 0) or its sender is gone (exit code 1), emitting nothing: a run that stays
    /// running for as long as a test needs. It has a Cancel, as a compile does, which the run
    /// itself never reads.
    pub(crate) fn in_flight(until: Receiver<()>) -> RunLog {
        RunLog::in_flight_mode(until, cli::Mode::Normal)
    }

    /// `in_flight`'s compile in `mode`.
    pub(crate) fn in_flight_mode(until: Receiver<()>, mode: cli::Mode) -> RunLog {
        let run = CommandRun::start(&context(), move |_| Ok(u8::from(until.recv().is_err())));
        RunLog {
            lines: Vec::new(),
            check_len: 0,
            cells: Vec::new(),
            formatter: EventLines::new(),
            labels: HashMap::new(),
            run: Some(run),
            cancel: Some(Arc::default()),
            save_question: None,
            dpfl: Dpfl::Official,
            compile: Some(CompileStrip::new(mode, &context(), Instant::now())),
            ended_compile: None,
            run_cells: RunCells::default(),
            written_menus: Arc::default(),
        }
    }

    /// A log whose compile, in `ctx`'s window, is `command`, which gets the compile's Cancel.
    #[cfg(test)]
    pub(crate) fn in_flight_running(
        ctx: &ToolContext,
        command: impl FnOnce(&ToolContext, &RunCancel) -> Result<u8, studio_core::CliError>
        + Send
        + 'static,
    ) -> RunLog {
        let cancel = Arc::new(RunCancel::default());
        let given = Arc::clone(&cancel);
        RunLog {
            run: Some(CommandRun::start(ctx, move |ctx| command(ctx, &given))),
            cancel: Some(cancel),
            compile: Some(CompileStrip::new(cli::Mode::Normal, ctx, Instant::now())),
            ..RunLog::default()
        }
    }

    /// A log whose compile, in `ctx`'s window, is at its savefile step and asks whether to
    /// update PES 2021's save. It ends with the answer: exit code 1 for a yes, 0 for a no.
    #[cfg(test)]
    pub(crate) fn in_flight_asking(ctx: &ToolContext) -> RunLog {
        let (reach, reached) = crossbeam_channel::unbounded();
        reach.send(()).unwrap();
        RunLog::in_flight_asking_once(ctx, reached)
    }

    /// `in_flight_asking`'s compile, which gets to its savefile step once `reached` delivers.
    #[cfg(test)]
    pub(crate) fn in_flight_asking_once(ctx: &ToolContext, reached: Receiver<()>) -> RunLog {
        let question = Arc::new(SaveQuestion::new(ctx.clone()));
        let asked = Arc::clone(&question);
        let run = CommandRun::start(ctx, move |_| {
            reached.recv().expect("the test says when");
            Ok(u8::from(asked.ask(PesVersion::Pes21)))
        });
        RunLog {
            cancel: Some(Arc::default()),
            save_question: Some(question),
            compile: Some(CompileStrip::new(cli::Mode::Sideload, ctx, Instant::now())),
            run: Some(run),
            ..RunLog::default()
        }
    }

    /// `self`'s compile aimed at the game and the output folder `ctx` names, as
    /// `start_compile` would have kept them: `in_flight`'s own are its test context's,
    /// and a run-end test's compile is for the context the tool ticks with.
    #[cfg(test)]
    pub(crate) fn for_game(mut self, ctx: &ToolContext) -> RunLog {
        if let Some(compile) = &mut self.compile {
            compile.game = Game::of(ctx);
            compile.output = cli::output_folder(ctx).ok();
        }
        self
    }

    /// `in_flight` as the DpFileList upgrade `start_upgrade` runs after a compile: no
    /// Cancel, and the ended compile's strip and game kept, its end already set, so the
    /// run in flight is no compile whatever they say.
    #[cfg(test)]
    pub(crate) fn in_flight_upgrade(until: Receiver<()>) -> RunLog {
        let mut log = RunLog::in_flight(until);
        log.cancel = None;
        if let Some(compile) = &mut log.compile {
            compile.end = Some(CompileEnd::Finished(Duration::ZERO));
            log.ended_compile = Some((compile.mode, compile.game.clone()));
        }
        log
    }

    /// `in_flight` as the DpFileList upgrade, which has no Cancel, started from a check that
    /// found the cup's outdated list: the `dpfl` a drained `dpfilelist_outdated` message
    /// sets, which shows the Upgrade DpFileList button and disables Compile once the run
    /// ends. No compile ran before it.
    #[cfg(test)]
    pub(crate) fn in_flight_dpfl(until: Receiver<()>) -> RunLog {
        let mut log = RunLog::in_flight(until);
        log.cancel = None;
        log.compile = None;
        log.dpfl = Dpfl::Outdated;
        log
    }

    /// A log whose last compile ran in `mode` and ended `elapsed` after its start, its
    /// `Complete` reporting `files` written holding `bytes`: what the run strip shows once a
    /// compile has ended, with no run in flight.
    #[cfg(test)]
    pub(crate) fn compiled(mode: cli::Mode, elapsed: Duration, files: usize, bytes: u64) -> RunLog {
        let mut compile = CompileStrip::new(mode, &context(), Instant::now());
        compile.written = Some((files, bytes));
        compile.end = Some(CompileEnd::Finished(elapsed));
        RunLog {
            compile: Some(compile),
            ..RunLog::default()
        }
    }

    /// Feeds the log `events` as a run's, the way `poll` drains them.
    #[cfg(test)]
    pub(crate) fn append_test_events(&mut self, events: impl IntoIterator<Item = PipelineEvent>) {
        for event in events {
            self.append_event(&PipelineEventEnvelope {
                run_id: studio_core::RunId(0),
                export_id: None,
                export_revision: None,
                made_at: None,
                event,
            });
        }
    }

    /// Where the run in flight leaves the kits' menu icons and colors it wrote: a test puts there
    /// what its `Complete` hands over.
    #[cfg(test)]
    pub(crate) fn written_menus(&self) -> &WrittenMenus {
        &self.written_menus
    }

    /// A log whose `dpfl` is `Other`, as a drained `dpfilelist_not_official` or
    /// `dpfilelist_cpk_missing` sets it, with no run: the Upgrade DpFileList button shows
    /// and Compile is enabled.
    #[cfg(test)]
    pub(crate) fn dpfl_other() -> RunLog {
        RunLog {
            dpfl: Dpfl::Other,
            ..RunLog::default()
        }
    }

    /// Appends `lines`, as a run's events append them: a view test's overflowed log.
    #[cfg(test)]
    pub(crate) fn append_test_lines(&mut self, lines: &[&str]) {
        self.lines.extend(
            lines
                .iter()
                .map(|line| LogLine::plain(Severity::Info, *line)),
        );
    }

    /// Appends one line of `severity`: a view test's log with warnings and errors in it.
    #[cfg(test)]
    pub(crate) fn append_test_line(&mut self, severity: Severity, text: &str) {
        self.lines.push(LogLine::plain(severity, text));
    }

    /// The line texts, for assertions about the text the member reads.
    #[cfg(test)]
    pub(crate) fn texts(&self) -> Vec<String> {
        self.lines.iter().map(LogLine::text).collect()
    }
}

#[cfg(test)]
mod tests {
    use studio_core::StudioTool;

    use std::borrow::Cow;
    use std::path::Path;

    use crossbeam_channel::unbounded;
    use export_grid::{Cell, CellState, Line, Place, Position, RowBody};
    use studio_core::{Disposition, ExportId, MessageCode, Scope};
    use vtree::ScopePath;

    use super::*;
    use crate::Tool;
    use crate::testing::{install_pes, poll_until_done, sandbox, scratch, tool_context};

    /// The lines of a clean compile of the sandbox's tracer export, installed into its PES
    /// folder (`install_pes`), up to `patch_written`, whose path `tracer_lines` fills in.
    /// No check has run, so no row names the export: its lines are headed by its file name.
    const TRACER_LINES: [&str; 7] = [
        "Info - bin_source (bin=TeamColor.bin, cpk=bundled)",
        "Info - bin_source (bin=UniColor.bin, cpk=bundled)",
        "Info - bin_source (bin=UniformParameter.bin, cpk=bundled)",
        "Info - egg Midcup Tracer - fmdl_weights_not_normalized at Players/05 - The Chad Stormworks Player (file=boots.fmdl, count=1662)",
        "Info - egg Midcup Tracer - fmdl_weights_not_normalized at Players/05 - The Chad Stormworks Player (file=fcl_hair.fmdl, count=1662)",
        "Info - egg Midcup Tracer - fmdl_weights_not_normalized at Players/05 - The Chad Stormworks Player (file=glove_l.fmdl, count=2)",
        "Info - egg Midcup Tracer - export_identified (team=/egg/, id=792)",
    ];

    /// `TRACER_LINES`, then the `patch_written` line naming `root`'s output patch, the
    /// `savefile_missing` warning (`tool_context` names a save under `root` that is not
    /// there), and the run's exit line.
    fn tracer_lines(root: &Path) -> Vec<String> {
        TRACER_LINES
            .iter()
            .map(|line| (*line).to_owned())
            .chain([
                format!(
                    "Info - patch_written (path={}, teams=792)",
                    root.join("output").join("aesthetics_patch.toml").display()
                ),
                format!(
                    "Warning - savefile_missing (patch={}, path={}, command={})",
                    root.join("output").join("aesthetics_patch.toml").display(),
                    root.join("save").join("EDIT00000000").display(),
                    crate::output::savefile::APPLY_COMMAND
                ),
                "Info - Run finished with exit code 0".to_owned(),
            ])
            .collect()
    }

    /// Polls the log until its run has ended.
    fn finish(log: &mut RunLog) {
        poll_until_done(|| {
            log.poll(Instant::now());
            log.is_running()
        });
    }

    // TC-GUI-02
    #[test]
    fn a_compile_logs_the_run_s_lines_then_its_exit_code_and_a_rerun_replaces_them() {
        let temp = sandbox("gui_run_compile");
        let root = temp.path();
        install_pes(root);
        let ctx = tool_context(root, "");
        let mut log = RunLog::default();
        assert!(!log.is_running());

        log.start_compile(&ctx, cli::Mode::Normal, &[], Vec::new, &Arc::default());
        assert!(log.is_running());
        finish(&mut log);
        assert_eq!(log.texts(), tracer_lines(root));
        assert!(root.join("PES/download/4cc_99_test.cpk").is_file());

        log.start_compile(&ctx, cli::Mode::Normal, &[], Vec::new, &Arc::default());
        finish(&mut log);
        assert_eq!(log.texts(), tracer_lines(root));
    }

    #[test]
    fn polling_a_run_in_flight_returns_at_once_and_keeps_it_running() {
        let (release, until) = unbounded();
        let log = RunLog::in_flight(until);
        // `poll` runs on the GUI thread every frame: one that waited for the run to end would
        // freeze the window for the whole compile (here, forever: the run ends only on release).
        // It runs on a thread of its own, so such a poll fails the bound instead of hanging.
        let (answered_tx, answered_rx) = unbounded();
        let poller = std::thread::spawn(move || {
            let mut log = log;
            log.poll(Instant::now());
            answered_tx.send(log).unwrap();
        });
        let mut log = answered_rx
            .recv_timeout(std::time::Duration::from_secs(120))
            .expect("poll did not answer while the run was still going");
        poller.join().unwrap();
        assert!(log.is_running());
        release.send(()).unwrap();
        poll_until_done(|| {
            log.poll(Instant::now());
            log.is_running()
        });
        assert_eq!(log.texts(), ["Info - Run finished with exit code 0"]);
    }

    #[test]
    fn a_compile_that_stopped_for_its_cancel_ends_with_the_cancel_line() {
        for (stops, crashes, lines) in [
            (true, false, &["Warning - The run was cancelled"][..]),
            (
                true,
                true,
                &[
                    "Error - Run stopped because it crashed",
                    "Warning - The run was cancelled",
                ],
            ),
            (false, false, &["Info - Run finished with exit code 0"]),
        ] {
            // The compile takes each step only when the test hands it one: the first
            // brings it to its last chance to stop, the second ends it.
            let (step, steps) = crossbeam_channel::bounded(0);
            let cancel = Arc::new(RunCancel::default());
            let compile = Arc::clone(&cancel);
            let run = CommandRun::start(&context(), move |_| {
                steps.recv().unwrap();
                compile.stop_run();
                steps.recv().unwrap();
                assert!(!crashes, "the crash this case is about");
                Ok(0)
            });
            let mut log = RunLog {
                run: Some(run),
                cancel: Some(cancel),
                ..RunLog::default()
            };
            if stops {
                log.cancel();
            }
            step.send(()).unwrap();
            // Taken only once the compile has passed its last chance.
            step.send(()).unwrap();
            if !stops {
                log.cancel();
                assert!(log.cancelled(), "premise: the click reached the compile");
            }
            finish(&mut log);
            assert_eq!(log.texts(), lines, "stops: {stops}, crashes: {crashes}");
        }
    }

    #[test]
    fn an_upgrade_after_a_cancelled_compile_has_neither_its_cancel_nor_its_cancel_line() {
        let temp = scratch("gui_run_upgrade_after_cancel");
        let root = temp.path();
        install_pes(root);
        let cancel = Arc::new(RunCancel::default());
        let compile = Arc::clone(&cancel);
        cancel.cancel();
        let run = CommandRun::start(&context(), move |_| {
            compile.stop_run();
            Ok(1)
        });
        let mut log = RunLog {
            run: Some(run),
            cancel: Some(cancel),
            ..RunLog::default()
        };
        finish(&mut log);
        let compile_lines = ["Warning - The run was cancelled"];
        assert_eq!(log.texts(), compile_lines, "premise");

        let download = root.join("PES/download");
        log.start_upgrade(download, BTreeSet::new(), &tool_context(root, ""));
        assert!(!log.can_cancel(), "an upgrade has no Cancel");
        finish(&mut log);
        let texts = log.texts();
        assert_eq!(texts[..1], compile_lines, "the compile's line stays");
        assert_eq!(
            texts.last().map(String::as_str),
            Some("Info - Run finished with exit code 0"),
            "{texts:?}"
        );
    }

    #[test]
    fn the_tool_ticks_its_run_to_the_end() {
        let temp = sandbox("gui_run_tool_tick");
        let root = temp.path();
        install_pes(root);
        let ctx = tool_context(root, "");
        let mut tool = Tool::new();
        tool.run_log
            .start_compile(&ctx, cli::Mode::Normal, &[], Vec::new, &Arc::default());
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        // The run's end starts a check (`tick`), whose lines land ahead of the run's;
        // whether they are already in depends on the worker, so the run's lines are
        // read at the log's tail.
        let (texts, run_lines) = (tool.run_log.texts(), tracer_lines(root));
        assert!(
            texts.len() >= run_lines.len(),
            "the run's lines, a check's ahead: {texts:?}"
        );
        assert_eq!(texts[texts.len() - run_lines.len()..], run_lines[..]);
    }

    /// A log whose compile, in the normal mode, started at `start`, with no run behind it:
    /// what the strip reads is fed by hand.
    fn compiling_since(start: Instant) -> RunLog {
        RunLog {
            compile: Some(CompileStrip::new(cli::Mode::Normal, &context(), start)),
            ..RunLog::default()
        }
    }

    #[test]
    fn a_compile_s_live_line_reads_its_stage_its_time_and_its_figures() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut log = compiling_since(start);
        drain(
            &mut log,
            [PipelineEvent::StageChanged {
                stage: "Processing".to_owned(),
            }],
        );
        assert_eq!(log.live_line(at(3)).unwrap(), "Processing · 00:03");
        drain(
            &mut log,
            [PipelineEvent::StageChanged {
                stage: "Packing the CPKs".to_owned(),
            }],
        );

        drain(
            &mut log,
            [PipelineEvent::MetricsUpdated {
                files_written: 592,
                bytes_written: 321_500_000,
                memory_in_use: 325_058_560,
            }],
        );
        assert_eq!(
            log.live_line(at(72)).unwrap(),
            "Packing the CPKs · 01:12 · 592 files written (307 MB) · 310 MB of system memory in use"
        );
        assert_eq!(
            log.live_line(at(3725)).unwrap(),
            "Packing the CPKs · 62:05 · 592 files written (307 MB) · 310 MB of system memory in use"
        );

        // One file, and half a MB rounded up.
        drain(
            &mut log,
            [PipelineEvent::MetricsUpdated {
                files_written: 1,
                bytes_written: 524_288,
                memory_in_use: 0,
            }],
        );
        assert_eq!(
            log.live_line(at(3)).unwrap(),
            "Packing the CPKs · 00:03 · 1 file written (1 MB) · 0 MB of system memory in use"
        );
        assert_eq!(files_written(0, 0), "0 files written (0 MB)");
    }

    /// The `Complete` of a compile that wrote 1184 files holding 641,728,512 bytes (612 MB).
    fn complete_1184() -> PipelineEventEnvelope {
        PipelineEventEnvelope {
            run_id: studio_core::RunId(0),
            export_id: None,
            export_revision: None,
            made_at: None,
            event: PipelineEvent::Complete {
                success: true,
                files_written: 1184,
                bytes_written: 641_728_512,
                skipped_exports: 0,
                skipped_folders: 0,
                duplicates: 0,
                folders_with_errors: 0,
            },
        }
    }

    /// When a compile's Cancel is clicked, if ever: before the run's last chance to stop,
    /// which the run then stops for, or after it.
    #[derive(Clone, Copy)]
    enum Click {
        Never,
        Before,
        Late,
    }

    /// The run strip's line once a compile in `mode` has ended, its end polled 42 s after
    /// its start: a compile that sends `complete_1184`, its Cancel clicked as `click` says.
    fn ended_line(mode: cli::Mode, click: Click) -> Option<String> {
        let start = Instant::now();
        let cancel = Arc::new(RunCancel::default());
        let compile = Arc::clone(&cancel);
        let run = CommandRun::start(&context(), move |ctx| {
            if let Click::Before = click {
                compile.cancel();
            }
            compile.stop_run();
            if let Click::Late = click {
                compile.cancel();
            }
            ctx.emit(complete_1184());
            Ok(0)
        });
        let mut log = RunLog {
            run: Some(run),
            cancel: Some(cancel),
            compile: Some(CompileStrip::new(mode, &context(), start)),
            ..RunLog::default()
        };
        poll_until_done(|| {
            log.poll(start + Duration::from_secs(42));
            log.is_running()
        });
        log.run_line()
    }

    #[test]
    fn a_compile_s_line_once_it_ends_names_its_mode_its_time_and_what_it_wrote() {
        let finished = "Compile finished in 00:42 · 1184 files written (612 MB)";
        for (mode, click, line) in [
            (cli::Mode::Normal, Click::Never, finished),
            (
                cli::Mode::Test,
                Click::Never,
                "Test output finished in 00:42 · 1184 files written (612 MB)",
            ),
            (
                cli::Mode::Normal,
                Click::Before,
                "Cancelled: nothing was written",
            ),
            (cli::Mode::Normal, Click::Late, finished),
        ] {
            assert_eq!(ended_line(mode, click).as_deref(), Some(line));
        }
    }

    #[test]
    fn a_second_compile_shows_none_of_the_first_s_figures_and_no_line_without_complete() {
        let start = Instant::now();
        let mut log = compiling_since(start);
        drain(
            &mut log,
            [
                PipelineEvent::StageChanged {
                    stage: "Processing".to_owned(),
                },
                PipelineEvent::MetricsUpdated {
                    files_written: 592,
                    bytes_written: 321_500_000,
                    memory_in_use: 325_058_560,
                },
                complete_1184().event,
            ],
        );
        log.compile.as_mut().unwrap().end = Some(CompileEnd::Finished(Duration::from_secs(42)));
        assert_eq!(
            log.run_line().as_deref(),
            Some("Compile finished in 00:42 · 1184 files written (612 MB)"),
            "the first compile's line, from its `Complete` alone"
        );

        // A compile the command line refuses before it compiles: it sends nothing.
        let temp = sandbox("gui_run_strip_second");
        let ctx = tool_context(temp.path(), "[compiler]\ncpk_name = 'a/b'\n");
        log.start_compile(&ctx, cli::Mode::Normal, &[], Vec::new, &Arc::default());
        let now = Instant::now();
        assert_eq!(log.run_line(), None, "no line while it runs");
        let live = log.live_line(now).unwrap();
        assert_eq!(live.split(" · ").count(), 1, "the time alone: {live}");
        finish(&mut log);
        assert_eq!(
            log.run_line(),
            None,
            "a run with no Complete leaves no line"
        );
    }

    #[test]
    fn a_dpfilelist_upgrade_after_a_compile_leaves_the_compile_s_line() {
        let (release, until) = unbounded();
        let mut log = RunLog::in_flight_dpfl(until);
        log.compile = RunLog::compiled(
            cli::Mode::Normal,
            Duration::from_secs(42),
            1184,
            641_728_512,
        )
        .compile;
        let line = "Compile finished in 00:42 · 1184 files written (612 MB)";
        assert_eq!(log.run_line().as_deref(), Some(line), "premise");

        // The upgrade in flight is no compile, whatever the strip keeps of the last one.
        let now = Instant::now();
        assert_eq!(log.live_line(now), None);
        assert_eq!(log.compile_activity(now), None);
        release.send(()).unwrap();
        finish(&mut log);
        assert_eq!(log.run_line().as_deref(), Some(line));
    }

    /// A finding of the Compiler's `code` at `severity` about `scope`, with `context`.
    fn finding(
        code: &'static str,
        severity: Severity,
        scope: Scope,
        context: &[(&str, &str)],
    ) -> Message {
        Message {
            code: MessageCode {
                tool_id: TOOL_ID,
                code: Cow::Borrowed(code),
            },
            severity,
            disposition: Disposition::Keep,
            scope,
            context: context
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    /// Feeds `log` `events` as a run's events, the way `poll` drains them.
    fn drain(log: &mut RunLog, events: impl IntoIterator<Item = PipelineEvent>) {
        log.append_test_events(events);
    }

    /// The folder `path` of export 1.
    fn folder(path: &str) -> Scope {
        Scope::Folder {
            export_id: ExportId(1),
            path: ScopePath::new(path).unwrap(),
        }
    }

    /// A row keyed `key`, labelled `team`, holding one `export_identified` finding.
    fn identified_row(key: &str, team: &str, id: &str) -> Row {
        row(
            key,
            team,
            vec![finding(
                "export_identified",
                Severity::Info,
                Scope::Export {
                    export_id: ExportId(1),
                },
                &[("team", team), ("id", id)],
            )],
            Vec::new(),
        )
    }

    /// A checked cell showing `text`, holding `messages`.
    fn cell(text: &str, messages: Vec<Message>) -> Position {
        Position::Cell(Box::new(Cell {
            messages,
            ..Cell::new(text, CellState::FullOk)
        }))
    }

    /// A row keyed `key` and labelled `label`, its label holding `label_messages`, its lines
    /// `lines` of player positions alone.
    fn row(key: &str, label: &str, label_messages: Vec<Message>, lines: Vec<Vec<Position>>) -> Row {
        Row {
            key: key.to_owned(),
            label: Cell {
                messages: label_messages,
                ..Cell::new(label, CellState::FullOk)
            },
            id: None,
            body: RowBody::Lines(
                lines
                    .into_iter()
                    .map(|players| Line {
                        name: None,
                        groups: vec![players],
                    })
                    .collect(),
            ),
            actions: Vec::new(),
            choice: None,
            tick: None,
            off: false,
            log_lines: Vec::new(),
        }
    }

    #[test]
    fn the_check_s_lines_are_each_row_s_findings_in_cell_order_one_per_finding() {
        let orphaned = finding(
            "shared_folder_orphaned",
            Severity::Warning,
            folder("Boots/Solo"),
            &[],
        );
        let identified = finding(
            "export_identified",
            Severity::Info,
            Scope::Export {
                export_id: ExportId(1),
            },
            &[("team", "/co/"), ("id", "714")],
        );
        let fpc = finding(
            "fpc_conflict",
            Severity::Error,
            folder("Players/01 - A"),
            &[],
        );
        let console = studio_core::message_line(Some("co Midcup Map"), &orphaned);
        let co = row(
            "co Midcup Map",
            "/co/",
            vec![orphaned, identified],
            vec![vec![cell("01", vec![fpc])]],
        );
        // A referee folder backing slots 01 and 35: its finding is on both cells.
        let disallowed = finding(
            "file_type_disallowed",
            Severity::Error,
            folder("Players/A"),
            &[("file", "notes.exe")],
        );
        let mut second_line = vec![Position::Empty; 11];
        second_line.push(cell("35", vec![disallowed.clone()]));
        let refs = row(
            "refs Cup",
            "/refs/",
            Vec::new(),
            vec![vec![cell("01", vec![disallowed])], second_line],
        );

        let (lines, cells) = check_lines(&[co, refs]);
        let texts: Vec<String> = lines.iter().map(LogLine::text).collect();
        assert_eq!(
            texts,
            [
                "Warning - /co/ - shared_folder_orphaned at Boots/Solo",
                "Info - /co/ - export_identified (team=/co/, id=714)",
                "Error - /co/ - fpc_conflict at Players/01 - A",
                "Error - /refs/ - file_type_disallowed at Players/A (file=notes.exe)",
            ],
            "each line is headed by its row's label, not its key"
        );
        assert_eq!(
            console, "- co Midcup Map: Warning shared_folder_orphaned at Boots/Solo",
            "the console's line for the same finding still names the file"
        );
        let severities: Vec<Severity> = lines.iter().map(|line| line.severity).collect();
        assert_eq!(
            severities,
            [
                Severity::Warning,
                Severity::Info,
                Severity::Error,
                Severity::Error
            ]
        );
        assert_eq!(
            lines[0].code.as_ref().map(|code| code.code.as_ref()),
            Some("shared_folder_orphaned"),
            "the line keeps its help link"
        );
        let first_player = Place::Position {
            line: 0,
            group: 0,
            index: 0,
        };
        let key = |row: &str, place| CellKey {
            row: row.to_owned(),
            place,
        };
        assert_eq!(
            cells,
            [
                key("co Midcup Map", Place::Label),
                key("co Midcup Map", Place::Label),
                key("co Midcup Map", first_player),
                key("refs Cup", first_player),
            ]
        );
    }

    #[test]
    fn a_new_check_replaces_the_check_s_lines_and_keeps_the_run_s() {
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map", "/co/", "714")], &[]);
        log.append_test_line(Severity::Info, "Run finished with exit code 0");
        log.set_check(
            &[
                identified_row("a Midcup Grid", "/a/", "702"),
                identified_row("co Midcup Map", "/co/", "714"),
            ],
            &[],
        );
        assert_eq!(
            log.texts(),
            [
                "Info - /a/ - export_identified (team=/a/, id=702)",
                "Info - /co/ - export_identified (team=/co/, id=714)",
                "Info - Run finished with exit code 0",
            ]
        );
        assert_eq!(
            log.cell_of(1).map(|cell| cell.row.as_str()),
            Some("co Midcup Map")
        );
        assert_eq!(log.cell_of(2), None, "a run's line acts for no cell");
    }

    #[test]
    fn a_check_s_list_findings_are_lines_after_the_cell_lines_acting_for_none() {
        let identified = finding(
            "export_identified",
            Severity::Info,
            Scope::Export {
                export_id: ExportId(1),
            },
            &[("team", "/co/"), ("id", "714")],
        );
        let outdated = finding(
            "dpfilelist_outdated",
            Severity::Fatal,
            Scope::Run,
            &[
                ("cpk", "4cc_99_test.cpk"),
                ("command", crate::output::deploy::UPGRADE_COMMAND),
            ],
        );
        let mut log = RunLog::default();
        log.set_check(
            &[row("co Midcup Map", "/co/", vec![identified], Vec::new())],
            &[outdated],
        );
        assert_eq!(
            log.texts(),
            [
                "Info - /co/ - export_identified (team=/co/, id=714)".to_owned(),
                format!(
                    "Fatal - dpfilelist_outdated (cpk=4cc_99_test.cpk, command={})",
                    crate::output::deploy::UPGRADE_COMMAND
                ),
            ]
        );
        assert_eq!(log.cell_of(1), None, "a list line acts for no cell");
        assert!(log.dpfl_outdated(), "the outdated list disables Compile");
    }

    #[test]
    fn a_run_s_finding_is_headed_by_its_row_s_label_or_else_its_file_name() {
        let started = |export_id, name: &str| PipelineEvent::ExportStarted {
            export_id: ExportId(export_id),
            display_name: name.to_owned(),
        };
        let identified = |export_id, team: &str| {
            PipelineEvent::Message(finding(
                "export_identified",
                Severity::Info,
                Scope::Export {
                    export_id: ExportId(export_id),
                },
                &[("team", team)],
            ))
        };
        let outdated = PipelineEvent::Message(finding(
            "dpfilelist_outdated",
            Severity::Fatal,
            Scope::Run,
            &[],
        ));
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map", "/co/", "714")], &[]);
        drain(
            &mut log,
            [
                started(1, "co Midcup Map"),
                identified(1, "/co/"),
                started(2, "a Midcup Grid"),
                identified(2, "/a/"),
                outdated,
            ],
        );
        assert_eq!(
            log.texts()[1..],
            [
                "Info - /co/ - export_identified (team=/co/)",
                "Info - a Midcup Grid - export_identified (team=/a/)",
                "Fatal - dpfilelist_outdated",
            ],
            "after the check's line: the row's label, the file name of an export no row \
             names, and no source for a finding about no export"
        );

        // A refused check found no rows: the last check's labels still head the lines.
        log.set_check_refusal("the exports folder could not be read");
        drain(
            &mut log,
            [started(1, "co Midcup Map"), identified(1, "/co/")],
        );
        assert_eq!(
            log.texts().last().map(String::as_str),
            Some("Info - /co/ - export_identified (team=/co/)")
        );

        // An archive's row is keyed by its file name, extension included, and a run's
        // `ExportStarted` names it the same way. The row stands alone so no folder row of
        // the same stem can give a wrong lookup the right label.
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map.zip", "/co/", "714")], &[]);
        drain(
            &mut log,
            [started(1, "co Midcup Map.zip"), identified(1, "/co/")],
        );
        assert_eq!(
            log.texts().last().map(String::as_str),
            Some("Info - /co/ - export_identified (team=/co/)")
        );
    }

    #[test]
    fn a_run_s_dpfilelist_messages_set_the_button_s_state() {
        for (code, start, found, outdated) in [
            ("dpfilelist_outdated", Dpfl::Other, true, true),
            ("dpfilelist_not_official", Dpfl::Outdated, true, false),
            ("dpfilelist_cpk_missing", Dpfl::Outdated, true, false),
            ("dpfilelist_replaced", Dpfl::Outdated, false, false),
            ("dpfilelist_up_to_date", Dpfl::Other, false, false),
            // Not about the game's list: each leaves the state as it was.
            ("cpk_name_unlisted", Dpfl::Outdated, true, true),
            ("dpfilelist_missing", Dpfl::Other, true, false),
        ] {
            let mut log = RunLog {
                dpfl: start,
                ..RunLog::default()
            };
            drain(
                &mut log,
                [PipelineEvent::Message(finding(
                    code,
                    Severity::Warning,
                    Scope::Run,
                    &[],
                ))],
            );
            assert_eq!(log.dpfl_found(), found, "{code}");
            assert_eq!(log.dpfl_outdated(), outdated, "{code}");
        }
    }

    #[test]
    fn a_check_that_finds_nothing_clears_the_button_s_state() {
        let outdated = finding(
            "dpfilelist_outdated",
            Severity::Fatal,
            Scope::Run,
            &[("cpk", "4cc_99_test.cpk")],
        );
        let mut log = RunLog::default();
        log.set_check(
            &[row("co Midcup Map", "/co/", Vec::new(), Vec::new())],
            &[outdated],
        );
        assert!(log.dpfl_found() && log.dpfl_outdated(), "premise: set");

        log.set_check(&[row("co Midcup Map", "/co/", Vec::new(), Vec::new())], &[]);
        assert!(
            !log.dpfl_found() && !log.dpfl_outdated(),
            "a check with no list finding clears the state"
        );
    }

    #[test]
    fn a_check_s_list_line_is_replaced_by_the_next_check_s_and_the_run_s_kept() {
        let cpk_missing = finding(
            "dpfilelist_cpk_missing",
            Severity::Warning,
            Scope::Run,
            &[("files", "4cc_16_balls.cpk")],
        );
        let outdated = finding(
            "dpfilelist_outdated",
            Severity::Fatal,
            Scope::Run,
            &[("cpk", "4cc_99_test.cpk")],
        );
        let mut log = RunLog::default();
        log.set_check(
            &[identified_row("co Midcup Map", "/co/", "714")],
            &[cpk_missing],
        );
        assert!(
            !log.dpfl_outdated(),
            "a Warning alone leaves Compile enabled"
        );
        assert!(log.dpfl_found());
        log.append_test_line(Severity::Info, "Run finished with exit code 0");
        log.set_check(
            &[identified_row("a Midcup Grid", "/a/", "702")],
            &[outdated],
        );
        assert_eq!(
            log.texts(),
            [
                "Info - /a/ - export_identified (team=/a/, id=702)",
                "Fatal - dpfilelist_outdated (cpk=4cc_99_test.cpk)",
                "Info - Run finished with exit code 0",
            ]
        );
        assert!(log.dpfl_outdated());
    }

    #[test]
    fn a_refused_check_replaces_the_check_s_lines_and_a_good_check_replaces_it() {
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map", "/co/", "714")], &[]);
        log.set_check_refusal("the exports folder could not be read");
        assert_eq!(
            log.texts(),
            ["Error - the exports folder could not be read"]
        );
        assert_eq!(log.cell_of(0), None, "the refusal acts for no cell");

        log.set_check(&[identified_row("a Midcup Grid", "/a/", "702")], &[]);
        assert_eq!(
            log.texts(),
            ["Info - /a/ - export_identified (team=/a/, id=702)"]
        );
        assert_eq!(
            log.cell_of(0).map(|cell| cell.row.as_str()),
            Some("a Midcup Grid")
        );
    }

    #[test]
    fn a_refused_check_s_line_goes_ahead_of_the_run_s() {
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map", "/co/", "714")], &[]);
        log.append_test_line(Severity::Info, "Run finished with exit code 0");
        log.set_check_refusal("the exports folder could not be read");
        assert_eq!(
            log.texts(),
            [
                "Error - the exports folder could not be read",
                "Info - Run finished with exit code 0",
            ]
        );
    }

    #[test]
    fn a_refused_compile_logs_the_error_line_then_its_exit_code() {
        let temp = sandbox("gui_run_refused");
        let root = temp.path();
        let ctx = tool_context(root, "[compiler]\ncpk_name = 'a/b'\n");
        let mut log = RunLog::default();
        log.set_check(&[identified_row("co Midcup Map", "/co/", "714")], &[]);
        log.start_compile(&ctx, cli::Mode::Normal, &[], Vec::new, &Arc::default());
        finish(&mut log);
        let lines = log.lines();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert_eq!(
            lines[0].text(),
            "Info - /co/ - export_identified (team=/co/, id=714)",
            "the check's lines stay"
        );
        assert_eq!(lines[1].head, "Error - ", "{lines:?}");
        assert!(
            !lines[1].body.starts_with("error: "),
            "the head says it is an error: {lines:?}"
        );
        assert_eq!(
            lines[1].severity,
            Severity::Error,
            "the refusal is an error"
        );
        assert_eq!(lines[2].text(), "Info - Run ended with exit code 2");
        assert_eq!(lines[2].severity, Severity::Info, "the exit line is info");
    }
}

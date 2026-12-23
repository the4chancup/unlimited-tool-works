//! The window's reads and its run.
//!
//! `old_exports` is listed on the first frame, and again a second after the
//! last change in it. The listed exports are read on a thread, each as the
//! upgrade reads it up to the write, and shown as grid rows. Save discovery
//! fills the Save field until the member edits it or picks a save with Browse.
//!
//! With Upgrade without the save ticked, the reads and the run take no save
//! (`--loose`), and the Save field's text waits for the switch to be unticked.
//!
//! Full or Midcup picked in a row's combo reads that row's export again, alone,
//! and both the reads and the run pass it as the export's `--coverage`.
//!
//! An export dropped on the window is copied into `old_exports`. One already in
//! the UTW format is moved into the exports folder at its row's button.
//!
//! The end of a read also looks which exports' upgraded folders already exist:
//! their rows say so in place of their cells, and are not ready. While one does,
//! the exports folder is watched, and a second after the last change in it those
//! rows alone are looked at again, with nothing read.
//!
//! The Upgrade button upgrades the exports `old_exports` then holds, on a
//! thread of its own: each has its own `upgrade` command, parsed by the command
//! line's own parser, and `upgrade::run_each` runs them. Its events are drained
//! into the log each frame.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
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

use export_grid::{CellKey, Open, Row, RowPick};
use teams_list::TeamName;

use crate::cancel::RunCancel;
use crate::cli::{UpgradeArgs, upgrade_args};
use crate::grid_rows::{self, ListedExport, ReadRow};
use crate::messages::Code;
use crate::source::{is_archive, source_name};
use crate::{Tool, upgrade};

/// Save discovery for the window's Save field and for the folder Browse starts
/// in: the saves of one version under Documents, newest first
/// (`discover_savefiles` in the window, a folder of the test's own under
/// `cargo test`, which must never list the developer's saves).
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

/// Browse's file picker: the folder it starts in, or `None` for the system's
/// own choice, to the picked file, or `None` when it is cancelled.
pub(crate) type PickSave = Box<dyn FnMut(Option<&Path>) -> Option<PathBuf>>;

/// The system's file picker.
#[cfg(not(test))]
pub(crate) fn default_pick_save() -> PickSave {
    Box::new(|start| {
        let mut dialog = rfd::FileDialog::new();
        if let Some(folder) = start {
            dialog = dialog.set_directory(folder);
        }
        dialog.pick_file()
    })
}

/// `default_pick_save` under `cargo test`: a test reaching the system's picker
/// panics; the tests give the tool a picker of their own.
#[cfg(test)]
pub(crate) fn default_pick_save() -> PickSave {
    Box::new(|_| panic!("a test reached the system's file picker: set the tool's pick_save"))
}

/// What makes the watch over `old_exports` just before it is listed, and over the
/// exports folder just before the upgraded folders are looked for; `None` when
/// the folder is not watched.
pub(crate) type MakeWatch = fn(&Path, &ToolContext) -> Option<FolderWatch>;

/// The system's watch.
#[cfg(not(test))]
pub(crate) fn default_watch() -> MakeWatch {
    watch_folder
}

/// `default_watch` under `cargo test`: no watch, or a test that writes an export
/// and then takes over a second on a loaded machine would meet a read it never
/// asked for. A test of the watch gives its tool the real one.
#[cfg(test)]
pub(crate) fn default_watch() -> MakeWatch {
    |_, _| None
}

/// The watch over `folder`, `old_exports` or the exports folder, in the window.
/// Each change asks `ctx` for a frame, so a window at rest looks at the watch
/// again. A folder that cannot be watched is a line in the diagnostic log, and
/// its changes do not show.
pub(crate) fn watch_folder(folder: &Path, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    match FolderWatch::new(folder, move || {
        wake.request_repaint_after(Duration::ZERO);
    }) {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("the folder's changes do not show in the window: {error}");
            None
        }
    }
}

/// Whether the folder `watch` is over has changed since the watch began and then
/// been quiet for a second; never without a watch. Until that second is over, a
/// frame is asked for at its end.
fn settled(watch: Option<&FolderWatch>, ctx: &ToolContext) -> bool {
    let change = watch.map_or(FolderChange::None, |watch| watch.change(Instant::now()));
    match change {
        FolderChange::None => false,
        FolderChange::Settling(left) => {
            ctx.request_repaint_after(left);
            false
        }
        FolderChange::Settled => true,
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

/// The rows a read gives the grid.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RowsRead {
    /// Every row: the read's rows replace the grid's.
    Every,
    /// The rows with these keys, each replaced in its place.
    Only(BTreeSet<String>),
}

/// What a read of listed exports runs with.
struct ReadRequest {
    /// The exports to read, in listing order when they are every one.
    exports: Vec<ListedExport>,
    /// The rows the read of `exports` gives.
    rows: RowsRead,
    /// The Save field's text, the save a team export is read with; `None` to
    /// read it without a save.
    save_text: Option<String>,
    /// The exports folder, `-o`.
    output: PathBuf,
}

/// The read in flight.
struct RunningRead {
    /// Its thread, which ends with the read's rows.
    thread: JoinHandle<Vec<ReadRow>>,
    /// The rows it gives.
    rows: RowsRead,
}

/// What `Reads::poll` found this frame.
pub(crate) enum ReadPoll {
    /// No read ended, or one whose rows are dropped.
    Nothing,
    /// A read ended and its rows are in the grid.
    Rows,
    /// A read's thread panicked: the rows stay, the log gets one Error line.
    Stopped,
}

/// The folder a read export's upgrade writes, and what its row was before it
/// said that the folder exists.
struct Output {
    /// The folder.
    folder: PathBuf,
    /// The row and the readiness the read gave, while the grid's row is
    /// [`grid_rows::existing_row`] in their place; `None` otherwise.
    as_read: Option<(Row, bool)>,
}

impl Output {
    /// `folder`, not looked for yet.
    fn new(folder: PathBuf) -> Output {
        Output {
            folder,
            as_read: None,
        }
    }
}

/// The window's reads of the listed exports: a thread has each export read as
/// the upgrade reads it up to the write, a few at once
/// ([`grid_rows::read_rows`]), and the rows it ends with go in the grid. A read
/// is of every export ([`Self::start`], which `Tool::read_every` calls) or of one
/// the member made a pick for ([`Self::read_alone`]). One asked for while
/// another runs starts once that one ends:
/// - a read of every export takes the place of what was queued, and the rows
///   of the read in flight are dropped, since it reads them again;
/// - the picks made meanwhile are read together, and the rows of the read in
///   flight are kept.
#[derive(Default)]
pub(crate) struct Reads {
    /// The rows the grid shows: the last read of every export's, each row read
    /// alone since then in its place, and [`grid_rows::existing_row`] for one
    /// whose upgraded folder exists. When there are none at a start, the
    /// listing's take their place until a read ends.
    rows: Vec<Row>,
    /// Each row's readiness, in the same order: a read writes `rows`, `ready`,
    /// `missing` and `outputs` together, never apart.
    ready: Vec<bool>,
    /// Each row's team when the save does not hold it, in the same order.
    missing: Vec<Option<TeamName>>,
    /// What each row's upgrade writes, in the same order; `None` for a row whose
    /// export was not read through.
    outputs: Vec<Option<Output>>,
    /// The read in flight.
    running: Option<RunningRead>,
    /// The read to start once the one in flight ends.
    queued: Option<ReadRequest>,
    /// The Save text, `None` without a save, and the exports folder of the last
    /// start; `None` before the first.
    started_with: Option<(Option<String>, PathBuf)>,
}

impl Reads {
    /// Asks for a read of `exports`, every listed one, into `output` and with
    /// the save `save_text` names, or without one when it is `None`. When the
    /// grid has no rows, before the first read or after a read of no export, the
    /// listing's take their place until a read ends.
    pub(crate) fn start(
        &mut self,
        exports: Vec<ListedExport>,
        save_text: Option<String>,
        output: PathBuf,
    ) {
        if self.rows.is_empty() {
            self.replace_rows(grid_rows::listing_rows(&exports));
        }
        self.started_with = Some((save_text.clone(), output.clone()));
        self.ask(ReadRequest {
            exports,
            rows: RowsRead::Every,
            save_text,
            output,
        });
    }

    /// Puts `read`'s rows in the place of the grid's.
    fn replace_rows(&mut self, read: Vec<ReadRow>) {
        self.rows.clear();
        self.ready.clear();
        self.missing.clear();
        self.outputs.clear();
        for read in read {
            self.rows.push(read.row);
            self.ready.push(read.ready);
            self.missing.push(read.missing);
            self.outputs.push(read.output.map(Output::new));
        }
    }

    /// Looks whether the upgraded folder of the export at `at` in the rows
    /// exists. If so its row says that, and is not ready; if not the row and its
    /// readiness are as its read gave them. An export that was not read through
    /// has no such folder, and its row stays.
    fn look_at_output(&mut self, at: usize) {
        let Some(output) = &mut self.outputs[at] else {
            return;
        };
        let exists = output.folder.exists();
        if exists && output.as_read.is_none() {
            let existing = grid_rows::existing_row(&self.rows[at], &output.folder);
            let row = std::mem::replace(&mut self.rows[at], existing);
            let ready = std::mem::replace(&mut self.ready[at], false);
            output.as_read = Some((row, ready));
        } else if !exists && let Some((row, ready)) = output.as_read.take() {
            self.rows[at] = row;
            self.ready[at] = ready;
        }
    }

    /// The places of the rows that say their upgraded folder exists.
    fn existing_outputs(&self) -> Vec<usize> {
        let says_so = |at: &usize| {
            let output = self.outputs[*at].as_ref();
            output.is_some_and(|output| output.as_read.is_some())
        };
        (0..self.outputs.len()).filter(says_so).collect()
    }

    /// The upgraded folder of the export whose row is keyed `key`.
    fn output_of(&self, key: &str) -> Option<&Path> {
        let at = self.rows.iter().position(|row| row.key == key)?;
        let output = self.outputs[at].as_ref()?;
        Some(&output.folder)
    }

    /// The log lines of every row, those [`grid_rows::row_lines`] gives each, in
    /// the rows' order, and the grid cell each acts for.
    fn log_lines(&mut self) -> (Vec<LogLine>, Vec<CellKey>) {
        let mut lines = Vec::new();
        let mut cells = Vec::new();
        for row in &mut self.rows {
            let (row_lines, row_cells) = grid_rows::row_lines(row);
            lines.extend(row_lines);
            cells.extend(row_cells);
        }
        (lines, cells)
    }

    /// Asks for a read of `export` alone, the row keyed `key`, with or without
    /// a save as the last start, and with its exports folder.
    fn read_alone(&mut self, key: String, export: ListedExport) {
        if let Some(queued) = &mut self.queued
            && let RowsRead::Only(keys) = &mut queued.rows
        {
            queued.exports.push(export);
            keys.insert(key);
            return;
        }
        let (save_text, output) = self
            .started_with
            .clone()
            .expect("the grid has rows to pick in only once a read has started");
        self.ask(ReadRequest {
            exports: vec![export],
            rows: RowsRead::Only(BTreeSet::from([key])),
            save_text,
            output,
        });
    }

    /// Starts the read `request` asks for, or queues it in the place of any
    /// other when a read is in flight.
    fn ask(&mut self, request: ReadRequest) {
        if self.running.is_some() {
            self.queued = Some(request);
        } else {
            self.launch(request);
        }
    }

    /// Whether the last start was made with `save_text`, or without a save when
    /// it is `None`, and with `output`.
    fn started_with(&self, save_text: Option<&str>, output: &Path) -> bool {
        self.started_with
            .as_ref()
            .is_some_and(|(save, folder)| save.as_deref() == save_text && folder == output)
    }

    /// Spawns the read `request` asks for.
    fn launch(&mut self, request: ReadRequest) {
        let ReadRequest {
            exports,
            rows,
            save_text,
            output,
        } = request;
        let thread = std::thread::spawn(move || grid_rows::read_rows(exports, save_text, output));
        self.running = Some(RunningRead { thread, rows });
    }

    /// The read in flight's end, polled once a frame. A queued read starts at
    /// once, and when it is of every export the ended one's outcome is dropped.
    /// Otherwise the ended read's rows go in the grid; a panicked thread
    /// reports `Stopped`, the rows kept.
    pub(crate) fn poll(&mut self) -> ReadPoll {
        let ended = |running: &mut RunningRead| running.thread.is_finished();
        let Some(running) = self.running.take_if(ended) else {
            return ReadPoll::Nothing;
        };
        let outcome = running.thread.join();
        if let Some(request) = self.queued.take() {
            let every = request.rows == RowsRead::Every;
            self.launch(request);
            if every {
                return ReadPoll::Nothing;
            }
        }
        let Ok(read) = outcome else {
            return ReadPoll::Stopped;
        };
        match running.rows {
            RowsRead::Every => self.replace_rows(read),
            RowsRead::Only(_) => {
                for read in read {
                    if let Some(at) = self.rows.iter().position(|row| row.key == read.row.key) {
                        self.rows[at] = read.row;
                        self.ready[at] = read.ready;
                        self.missing[at] = read.missing;
                        self.outputs[at] = read.output.map(Output::new);
                    }
                }
            }
        }
        ReadPoll::Rows
    }

    /// The rows being read, by the read in flight or the queued one: none when
    /// there is no read.
    pub(crate) fn rows_read(&self) -> RowsRead {
        let running = self.running.as_ref().map(|running| &running.rows);
        let queued = self.queued.as_ref().map(|queued| &queued.rows);
        let mut reading = BTreeSet::new();
        for rows in running.into_iter().chain(queued) {
            match rows {
                RowsRead::Every => return RowsRead::Every,
                RowsRead::Only(keys) => reading.extend(keys.iter().cloned()),
            }
        }
        RowsRead::Only(reading)
    }

    /// Whether a read is in flight, or ended and not yet polled.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The rows the grid shows.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Each row's readiness, in `rows`' order: whether the read left the export
    /// ready to upgrade; never while its row says its upgraded folder exists.
    pub(crate) fn ready(&self) -> &[bool] {
        &self.ready
    }

    /// Whether an export is ready to upgrade, as [`Self::ready`] says it.
    pub(crate) fn any_ready(&self) -> bool {
        self.ready.iter().any(|ready| *ready)
    }

    /// The teams of `rows` the save does not hold, in the rows' order, each
    /// once.
    pub(crate) fn missing_teams(&self) -> Vec<&TeamName> {
        let mut teams = Vec::new();
        for team in self.missing.iter().flatten() {
            if !teams.contains(&team) {
                teams.push(team);
            }
        }
        teams
    }
}

impl Tool {
    /// What the window looks up before it draws: `old_exports`' listing, on the
    /// first frame and once the folder has changed (`settled`), the upgraded
    /// folders its rows say exist, once the exports folder has changed, and save
    /// discovery, once per selected version. While the member has neither edited
    /// the Save field nor picked a save it takes the newest save found, greyed
    /// under the switch or not; after that, discovery never changes it.
    ///
    /// A changed folder's listing always starts a read, an empty one or one that
    /// failed too: a read of no export ends with no rows, which clears the last
    /// read's. Otherwise a read starts when the listing holds an export and what
    /// the last start was made with differs: the exports folder, the switch, or
    /// the Save text while the switch is off.
    ///
    /// During a run nothing is looked up, because a read's end takes the run's
    /// outcomes off the grid. What changes meanwhile (`old_exports`, the exports
    /// folder, what it holds or the selected version) waits for the first frame
    /// after the run's end.
    pub(crate) fn refresh(&mut self, ctx: &ToolContext) {
        if self.run.is_some() {
            return;
        }
        if settled(self.output_watch.as_ref(), ctx) {
            self.look_at_outputs(ctx, self.reads.existing_outputs());
        }
        let changed = settled(self.watch.as_ref(), ctx);
        if changed || self.exports.is_none() {
            self.list_old_exports(ctx);
        }
        let version = ctx.common().pes_version;
        if self.discovered_for != Some(version) {
            self.discovered_for = Some(version);
            if !self.save_edited {
                self.save_text = self
                    .newest_save(version)
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
            }
        }
        let save_text = self.save_to_read();
        let output = exports_folder(ctx);
        let outdated = !self.reads.started_with(save_text.as_deref(), &output);
        if changed || (outdated && !self.listed().is_empty()) {
            self.read_every(ctx);
        }
    }

    /// The exports `old_exports`' last listing holds; none before the first and
    /// when it failed.
    fn listed(&self) -> &[PathBuf] {
        match &self.exports {
            Some(Ok(paths)) => paths,
            Some(Err(_)) | None => &[],
        }
    }

    /// The Save field's text, for a read; `None` with the switch ticked.
    fn save_to_read(&self) -> Option<String> {
        (!self.loose).then(|| self.save_text.clone())
    }

    /// Asks for a read of every listed export.
    fn read_every(&mut self, ctx: &ToolContext) {
        let listed = self.listed().iter();
        let exports = listed.map(|path| self.with_pick(path)).collect();
        self.reads
            .start(exports, self.save_to_read(), exports_folder(ctx));
    }

    /// Looks whether the upgraded folder of each of `rows`, by their places in
    /// the grid, exists ([`Reads::look_at_output`]), and makes the log's lines of
    /// the rows again. After a run, a row looked at shows no outcome; the others
    /// keep theirs. The exports folder is watched while a row says its folder
    /// exists.
    fn look_at_outputs(&mut self, ctx: &ToolContext, rows: Vec<usize>) {
        let folder = exports_folder(ctx);
        // Before the look, so that a folder removed during it is seen.
        let watch = if folder.is_dir() {
            (self.make_watch)(&folder, ctx)
        } else {
            None
        };
        for &at in &rows {
            self.reads.look_at_output(at);
        }
        self.output_watch = watch.filter(|_| !self.reads.existing_outputs().is_empty());
        let (lines, cells) = self.reads.log_lines();
        let read_len = lines.len();
        self.lines.splice(..self.read_len, lines);
        self.read_len = read_len;
        self.read_cells = cells;
        if let Some(outcomes) = &mut self.outcome_rows {
            for at in rows {
                outcomes[at] = self.reads.rows[at].clone();
            }
        }
    }

    /// The newest save discovery finds for `version`.
    fn newest_save(&self, version: PesVersion) -> Option<PathBuf> {
        let found = (self.discover)(version).into_iter().next();
        found.map(|candidate| candidate.path)
    }

    /// Browse's click, beside the Save field or on a row: the file picker, which
    /// starts in the folder of the newest save found for the selected version.
    /// The picked file fills the Save field as the member's edit; a cancelled
    /// picker changes nothing.
    pub(crate) fn browse(&mut self, ctx: &ToolContext) {
        let newest = self.newest_save(ctx.common().pes_version);
        let start = newest.as_deref().and_then(Path::parent);
        if let Some(picked) = (self.pick_save)(start) {
            self.save_text = picked.display().to_string();
            self.save_edited = true;
        }
    }

    /// The export at `path` with the member's pick for it.
    fn with_pick(&self, path: &Path) -> ListedExport {
        let key = grid_rows::key_of(path, &source_name(path));
        ListedExport {
            path: path.to_path_buf(),
            pick: self.picks.get(&key).copied(),
        }
    }

    /// Takes the Full or Midcup picked in a row's combo. It is kept when it
    /// differs from the name's guess, and the row shows it at once, a run's
    /// outcomes showing or not. So does the row its read gave, kept while the
    /// grid's says that its upgraded folder exists. The export is read again,
    /// because the tag decides its kits and settings and not its name alone.
    pub(crate) fn pick_coverage(&mut self, ctx: &ToolContext, pick: RowPick) {
        let RowPick { row: key, option } = pick;
        let path = old_exports(ctx).join(&key);
        match grid_rows::pick_of(&source_name(&path), option) {
            Some(coverage) => self.picks.insert(key.clone(), coverage),
            None => self.picks.remove(&key),
        };
        let outcomes = self.outcome_rows.iter_mut().flatten();
        let outputs = self.reads.outputs.iter_mut().flatten();
        let as_read = outputs.filter_map(|output| output.as_read.as_mut().map(|(row, _)| row));
        for row in self.reads.rows.iter_mut().chain(outcomes).chain(as_read) {
            if row.key == key
                && let Some(choice) = &mut row.choice
            {
                choice.picked = option;
            }
        }
        let export = self.with_pick(&path);
        self.reads.read_alone(key, export);
    }

    /// Lists `old_exports` under a new watch.
    fn list_old_exports(&mut self, ctx: &ToolContext) {
        let folder = old_exports(ctx);
        // Before the listing, so that a change made during it is seen.
        self.watch = (self.make_watch)(&folder, ctx);
        self.exports = Some(upgrade::exports_in(&folder));
    }

    /// Creates `old_exports` when it is missing, and lists it then: the
    /// listing's watch is what sees an export put in it.
    fn create_old_exports(&mut self, ctx: &ToolContext) -> io::Result<()> {
        let folder = old_exports(ctx);
        if folder.exists() {
            return Ok(());
        }
        let created = fs::create_dir_all(&folder);
        self.list_old_exports(ctx);
        created
    }

    /// Takes the files and folders dropped in a frame, the exports to be copied
    /// into `old_exports`. When an export is among them, a missing folder is
    /// created before the copy starts.
    pub(crate) fn take_dropped(&mut self, ctx: &ToolContext, dropped: &[egui::DroppedFileHandle]) {
        let mut created = Ok(());
        if dropped.iter().any(|file| is_export(file.path())) {
            created = self.create_old_exports(ctx);
        }
        let folder = created.map(|()| old_exports(ctx));
        let refusals = self.exports_drop.take(ctx, dropped, folder);
        self.log_refusals(refusals);
    }

    /// Opens `old_exports` in the file manager, as `open_folder` says.
    pub(crate) fn open_old_exports(&mut self, ctx: &ToolContext) {
        let created = self.create_old_exports(ctx);
        self.open_folder(old_exports(ctx), created);
    }

    /// Opens the exports folder in the file manager, as `open_folder` says.
    pub(crate) fn open_exports(&mut self, ctx: &ToolContext) {
        let folder = exports_folder(ctx);
        let created = fs::create_dir_all(&folder);
        self.open_folder(folder, created);
    }

    /// Opens `folder` in the file manager once `created`, since a file manager
    /// asked for a missing folder opens another one instead. A folder that
    /// could not be created is a line in the log.
    fn open_folder(&mut self, folder: PathBuf, created: io::Result<()>) {
        match created {
            Ok(()) => (self.file_manager)(&Open::Folder(folder)),
            Err(error) => {
                let refusal = format!("cannot create the folder {}: {error}", folder.display());
                self.log_refusals([refusal]);
            }
        }
    }

    /// Open the existing folder's click, on the row keyed `key`: the export's
    /// upgraded folder, which its row says exists, opens in the file manager.
    pub(crate) fn open_existing(&mut self, key: &str) {
        if let Some(folder) = self.reads.output_of(key) {
            self.open_folder(folder.to_path_buf(), Ok(()));
        }
    }

    /// Move to exports' click, on the row keyed `key`: the export, a folder or an
    /// archive, is moved from `old_exports` into the exports folder, made when
    /// missing, and `old_exports` is listed and read again at once. The export
    /// stays where it is when the exports folder already holds its name, or when
    /// the system refuses the move. A notice says how it went, and a refusal is a
    /// line in the log too.
    pub(crate) fn move_to_exports(&mut self, ctx: &ToolContext, key: &str) {
        let folder = exports_folder(ctx);
        let target = folder.join(key);
        let refusal = if target.exists() {
            Some(format!("{key} is already in the exports folder: not moved"))
        } else {
            let moved = fs::create_dir_all(&folder)
                .and_then(|()| fs::rename(old_exports(ctx).join(key), &target));
            moved.err().map(|error| format!("{key} not moved: {error}"))
        };
        let (kind, text) = match &refusal {
            Some(refusal) => (NoticeKind::Error, refusal.clone()),
            None => {
                let text = format!("{key} moved into the exports folder");
                (NoticeKind::Success, text)
            }
        };
        ctx.notify(Notice {
            text,
            kind,
            action: None,
        });
        if refusal.is_none() {
            self.list_old_exports(ctx);
            self.read_every(ctx);
        }
        self.log_refusals(refusal);
    }

    /// Adds an `Error - ` line at the log's end for each of `refusals`: what a
    /// drop did not copy, which export was not moved or which folder did not
    /// open, and why.
    pub(crate) fn log_refusals(&mut self, refusals: impl IntoIterator<Item = String>) {
        let lines = refusals.into_iter();
        self.lines
            .extend(lines.map(|text| LogLine::plain(Severity::Error, text)));
    }

    /// Why Upgrade cannot start, as its tip says it; `None` when it can. A
    /// changed `old_exports` holds it back until the read that follows has
    /// ended: the run upgrades what the folder holds, and an export still being
    /// copied in would be upgraded by half. An empty Save field holds it back
    /// when a team export is listed, even beside a ready referee export: the
    /// run would leave the team's out. It does not with the switch ticked, when
    /// no export needs the save.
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
        } else if !self.loose && self.save_text.is_empty() && lists_team() {
            Some("Fill in the Save field first")
        } else if !self.reads.any_ready() {
            Some("No old export is ready to upgrade")
        } else {
            None
        }
    }

    /// Upgrade's click, the dialog's when the switch is ticked: the exports
    /// `old_exports` holds now, each upgraded by its own command
    /// ([`Self::commands`]), so the button cannot upgrade anything the command
    /// line would refuse. When the folder cannot be listed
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
    /// `upgrade <the export> -o <the exports folder>`, for a team export
    /// `--savefile` with the Save field's text, or `--loose` with the switch
    /// ticked, and for one with a pick its `--coverage`.
    fn commands(&self, ctx: &ToolContext) -> anyhow::Result<Vec<(PathBuf, UpgradeArgs)>> {
        let output = exports_folder(ctx);
        let mut commands = Vec::new();
        for path in upgrade::exports_in(&old_exports(ctx))? {
            let mut words = vec![path.as_os_str(), OsStr::new("-o"), output.as_os_str()];
            if !upgrade::is_referee_export(&source_name(&path)) {
                if self.loose {
                    words.push(OsStr::new("--loose"));
                } else {
                    words.extend([OsStr::new("--savefile"), OsStr::new(&self.save_text)]);
                }
            }
            if let Some(pick) = self.with_pick(&path).pick {
                words.extend([OsStr::new("--coverage"), OsStr::new(pick.as_str())]);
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

    /// `tick`'s poll of the read, beside `tick_run`'s:
    /// - once a read's rows are in the grid, one export's or every one's, the
    ///   last run's outcomes leave every row, because the reads' states are the
    ///   truth from then on. The upgraded folder of every row is looked for,
    ///   since a run may have written those the read did not reach. The rows'
    ///   lines take the place of the earlier ones, ahead of the run's in the log;
    /// - a read whose thread panicked leaves the rows, and logs one line after
    ///   theirs.
    pub(crate) fn tick_reads(&mut self, ctx: &ToolContext) {
        match self.reads.poll() {
            ReadPoll::Rows => {
                self.run_keys.clear();
                self.run_written.clear();
                self.passed = 0;
                self.ended = 0;
                self.outcome_rows = None;
                self.run_line = None;
                self.look_at_outputs(ctx, (0..self.reads.rows.len()).collect());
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

//! The window's reads and its run.
//!
//! `old_exports` is listed on the first frame, and again a second after the
//! last change in it. The listed exports are read on a thread, each as the
//! upgrade reads it up to the write, and shown as grid rows. Save discovery
//! fills the Save field until the member edits it or picks a save with Browse.
//!
//! A path typed in the Save field counts once Enter is pressed or the field is
//! left: the reads and the run take the one last taken from it. The save's file is
//! watched too, and a second after it changes every export is read again.
//!
//! With Upgrade without the save ticked, the reads and the run take no save
//! (`--loose`), and the Save field's text waits for the switch to be unticked.
//!
//! Full or Midcup picked in a row's combo reads that row's export again, alone.
//! One that is not the name's guess is the export's `--coverage` in the reads and
//! in the run.
//!
//! An export dropped on the window is copied into `old_exports`. One already in
//! the UTW format is moved into the exports folder at its row's button.
//!
//! The end of a read also looks which exports' upgraded folders already exist, or
//! will be written for a ready export above them: their rows say so in place of
//! their cells, and are not ready. While a row says that its folder exists, the
//! exports folder is watched, and a second after the last change in it the rows
//! that say that are looked at again, with nothing read.
//!
//! The Upgrade button first looks for every upgraded folder again, then upgrades
//! the exports `old_exports` holds, on a thread of its own. Each export whose row
//! is no message has its own `upgrade` command, parsed by the command line's own
//! parser, and `upgrade::run_each` runs them. Its events are drained into the log
//! each frame.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pes_savefile::discovery::SavefileCandidate;
use pes_version::PesVersion;
use pipeline::{FolderChange, FolderWatch};
use studio_core::{
    ActionEffect, CliError, CommandRun, EventLines, LogLine, Notice, NoticeAction, NoticeKind,
    PipelineEvent, PipelineEventEnvelope, Polled, Severity, ToolContext, until_next_second,
};

use export_grid::{CellKey, Open, Row, RowBody, RowPick};

use crate::cancel::RunCancel;
use crate::cli::{UpgradeArgs, upgrade_args};
use crate::grid_rows::{self, ListedExport};
use crate::messages::Code;
use crate::reads::ReadPoll;
use crate::source::{is_archive, source_name};
use crate::view::loose_question::LooseQuestion;
use crate::view::strip;
use crate::{Tool, upgrade};

/// Save discovery for the window's Save field and for the folder Browse starts
/// in: the saves of one version under Documents, newest first
/// (`discover_savefiles` in the window, a folder of the test's own under
/// `cargo test`, which must never list the developer's saves).
pub(crate) type Discover = Box<dyn Fn(PesVersion) -> Vec<SavefileCandidate>>;

/// Discovery in the Documents folders that can hold the games' saves
/// (`pes_savefile::discovery::documents_folders`).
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

/// What the window watches for changes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Watched<'a> {
    /// A folder and everything under it: `old_exports` or the exports folder.
    Folder(&'a Path),
    /// The save's file, there or not.
    Save(&'a Path),
}

/// What makes the watch over `old_exports` just before it is listed, over the
/// exports folder just before the upgraded folders are looked for, and over the
/// save just before every export is read with it; `None` when it is not watched.
pub(crate) type MakeWatch = fn(Watched<'_>, &ToolContext) -> Option<FolderWatch>;

/// The system's watch.
#[cfg(not(test))]
pub(crate) fn default_watch() -> MakeWatch {
    start_watch
}

/// `default_watch` under `cargo test`: no watch, or a test that writes an export
/// and then takes over a second on a loaded machine would meet a read it never
/// asked for. A test of the watch gives its tool the real one.
#[cfg(test)]
pub(crate) fn default_watch() -> MakeWatch {
    |_, _| None
}

/// The watch over `watched` in the window. Each change asks `ctx` for a frame, so
/// a window at rest looks at the watch again. What cannot be watched is a line in
/// the diagnostic log, and its changes do not show.
pub(crate) fn start_watch(watched: Watched<'_>, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    let wake = move || wake.request_repaint_after(Duration::ZERO);
    let watch = match watched {
        Watched::Folder(folder) => FolderWatch::new(folder, wake),
        Watched::Save(file) => FolderWatch::of_file(file, wake),
    };
    match watch {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("what changes there does not show in the window: {error}");
            None
        }
    }
}

/// Whether what `watch` is over has changed since the watch began and then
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
    /// read's. Otherwise a read starts when the listing holds an export and the
    /// save's file has changed, or what the last start was made with differs: the
    /// exports folder, the switch, or the save's path while the switch is off.
    ///
    /// During a run nothing is looked up, because a read's end takes the run's
    /// outcomes off the grid. What changes meanwhile (`old_exports`, the save's
    /// file, the exports folder, what it holds or the selected version) waits for
    /// the first frame after the run's end.
    pub(crate) fn refresh(&mut self, ctx: &ToolContext) {
        if self.run.is_some() {
            return;
        }
        if settled(self.output_watch.as_ref(), ctx) {
            self.look_at_outputs(ctx, self.reads.existing_outputs());
            // For the scroll positions, as at a read's end (`tick_reads`).
            ctx.request_repaint_after(Duration::ZERO);
        }
        let changed = settled(self.watch.as_ref(), ctx);
        if changed || self.exports.is_none() {
            self.list_old_exports(ctx);
        }
        let version = ctx.common().pes_version;
        if self.discovered_for != Some(version) {
            self.discovered_for = Some(version);
            if !self.save_edited {
                let newest = self.newest_save(version);
                self.set_save(newest.map(|path| path.display().to_string()));
            }
        }
        let save_text = self.save_to_read();
        let output = exports_folder(ctx);
        let outdated = !self.reads.started_with(save_text.as_deref(), &output);
        let save_changed = settled(self.save_watch.as_ref(), ctx);
        if changed || ((outdated || save_changed) && !self.listed().is_empty()) {
            self.read_every(ctx);
        }
    }

    /// Fills the Save field with `path`, found or picked, which counts at once;
    /// empties it when there is none.
    pub(crate) fn set_save(&mut self, path: Option<String>) {
        self.save_field = path.unwrap_or_default();
        self.save_text.clone_from(&self.save_field);
    }

    /// The exports `old_exports`' last listing holds; none before the first and
    /// when it failed.
    pub(crate) fn listed(&self) -> &[PathBuf] {
        match &self.exports {
            Some(Ok(paths)) => paths,
            Some(Err(_)) | None => &[],
        }
    }

    /// The save's path, for a read; `None` with the switch ticked.
    fn save_to_read(&self) -> Option<String> {
        (!self.loose).then(|| self.save_text.clone())
    }

    /// Asks for a read of every listed export, under a new watch of the save it
    /// is made with, when it is made with one.
    fn read_every(&mut self, ctx: &ToolContext) {
        let save_text = self.save_to_read();
        let save = save_text.as_deref().filter(|text| !text.is_empty());
        // Before the read, so that a change made during it is seen.
        self.save_watch =
            save.and_then(|save| (self.make_watch)(Watched::Save(Path::new(save)), ctx));
        let listed = self.listed().iter();
        let exports = listed.map(|path| self.with_pick(path)).collect();
        self.reads.start(exports, save_text, exports_folder(ctx));
    }

    /// Looks whether the upgraded folder of each of `rows`, their places in the
    /// grid from the top, holds it back ([`Reads::look_at_output`]), and makes
    /// the log's lines of the rows again. After a run, a row that is a message
    /// after the look, or was one before it, is shown as the look left it; the
    /// others keep their outcomes. The exports folder is watched while a row says
    /// its folder exists.
    fn look_at_outputs(&mut self, ctx: &ToolContext, rows: Vec<usize>) {
        let folder = exports_folder(ctx);
        // Before the look, so that a folder removed during it is seen.
        let watch = if folder.is_dir() {
            (self.make_watch)(Watched::Folder(&folder), ctx)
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
            let is_message = |row: &Row| matches!(row.body, RowBody::Messages(_));
            for at in rows {
                let looked_at = &self.reads.rows()[at];
                if is_message(looked_at) || is_message(&outcomes[at]) {
                    outcomes[at] = looked_at.clone();
                }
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
    /// The picked file fills the Save field as the member's edit, and every
    /// export is read again with it, the path the field already held included:
    /// PES writes over its save. A cancelled picker changes nothing.
    pub(crate) fn browse(&mut self, ctx: &ToolContext) {
        let newest = self.newest_save(ctx.common().pes_version);
        let start = newest.as_deref().and_then(Path::parent);
        if let Some(picked) = (self.pick_save)(start) {
            self.set_save(Some(picked.display().to_string()));
            self.save_edited = true;
            self.read_every(ctx);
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
    /// outcomes showing or not. So does the row its read gave, kept while a
    /// message stands in its place. The export is read again, because the tag
    /// decides its kits and settings and not its name alone.
    pub(crate) fn pick_coverage(&mut self, ctx: &ToolContext, pick: RowPick) {
        let RowPick { row: key, option } = pick;
        let path = old_exports(ctx).join(&key);
        match grid_rows::pick_of(&source_name(&path), option) {
            Some(coverage) => self.picks.insert(key.clone(), coverage),
            None => self.picks.remove(&key),
        };
        let outcomes = self.outcome_rows.iter_mut().flatten();
        for row in self.reads.every_row().chain(outcomes) {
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
        self.watch = (self.make_watch)(Watched::Folder(&folder), ctx);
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
    /// drop did not copy, which export was not moved or which folder could not
    /// be created, and why.
    pub(crate) fn log_refusals(&mut self, refusals: impl IntoIterator<Item = String>) {
        let lines = refusals.into_iter();
        self.lines
            .extend(lines.map(|text| LogLine::plain(Severity::Error, text)));
    }

    /// Why Upgrade cannot start, as its tip says it; `None` when it can. A
    /// changed `old_exports` holds it back until the read that follows has
    /// ended: the run upgrades what the folder holds, and an export still being
    /// copied in would be upgraded by half. A dropped export's copy holds it back
    /// by itself: the folder shows no change while a large archive is copied, and
    /// the run would leave the export out. An empty Save field holds it back
    /// when a team export is listed, even beside a ready referee export: the
    /// run would leave the team's out. It does not with the switch ticked, when
    /// no export needs the save. A path still being typed in the field holds it
    /// back too, since the run would take the one before it.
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
        if self.exports_drop.is_copying() || changing || self.reads.is_running() {
            Some("Waiting for the old exports to be read")
        } else if !self.loose && self.save_field.is_empty() && lists_team() {
            Some("Fill in the Save field first")
        } else if self.save_field != self.save_text {
            // Never with the switch ticked: ticking it leaves the field.
            Some("Press Enter in the Save field first")
        } else if !self.reads.any_ready() {
            Some("No old export is ready to upgrade")
        } else {
            None
        }
    }

    /// Upgrade's click, or the dialog's when `confirmed`. It first looks at the
    /// upgraded folder of every row, so that an export written since the read
    /// says that its folder exists and stays out of the run. When none is ready
    /// after that, nothing else happens. With the switch ticked, a click not yet
    /// `confirmed` opens the dialog.
    ///
    /// The run is the command of each export that has one ([`Self::commands`]),
    /// so the button cannot upgrade anything the command line would refuse. When
    /// `old_exports` cannot be listed or the parser refuses a command, no run
    /// starts and the log gets one `Error` line after what it holds; an earlier
    /// run's lines go only when a run starts (`start_run`).
    pub(crate) fn upgrade(&mut self, ctx: &ToolContext, confirmed: bool) {
        self.look_at_outputs(ctx, (0..self.reads.rows().len()).collect());
        if !self.reads.any_ready() {
            return;
        }
        if self.loose && !confirmed {
            self.loose_question = Some(LooseQuestion::default());
            return;
        }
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
        self.start_run(ctx, keys, move |ctx, cancel| {
            let exports: Vec<(&Path, &UpgradeArgs)> = commands
                .iter()
                .map(|(path, args)| (path.as_path(), args))
                .collect();
            // Every command that names a save names the field's.
            let save = exports
                .iter()
                .find(|(_, args)| args.savefile.is_some())
                .map_or(Ok(None), |(_, args)| upgrade::load_save(args));
            Ok(upgrade::run_each(&exports, &save, ctx, cancel))
        });
    }

    /// Each export in `old_exports` whose row is no message, in the listing's
    /// order, with its command: `upgrade <the export> -o <the exports folder>`,
    /// for a team export `--savefile` with the save's path, or `--loose`
    /// with the switch ticked, and for one with a pick its `--coverage`. One whose
    /// row is a message would be read again, only for the run to refuse it. One
    /// added since the last read has no row yet, and gets a command.
    fn commands(&self, ctx: &ToolContext) -> anyhow::Result<Vec<(PathBuf, UpgradeArgs)>> {
        let output = exports_folder(ctx);
        let mut commands = Vec::new();
        for path in upgrade::exports_in(&old_exports(ctx))? {
            let name = source_name(&path);
            if self.reads.is_message(&grid_rows::key_of(&path, &name)) {
                continue;
            }
            let mut words = vec![path.as_os_str(), OsStr::new("-o"), output.as_os_str()];
            if !upgrade::is_referee_export(&name) {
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
    /// earlier run's lines and outcomes go, the read's lines stay ahead of the
    /// run's, a fresh formatter (export ids restart with each run), the
    /// written-export count and the accent reset. `keys` are the rows the run's events
    /// name, in the run's order. The command gets the run's own Cancel, the
    /// one a click cancels. The click calls it with the upgrade's
    /// command; a test calls it with a command that waits on it.
    pub(crate) fn start_run(
        &mut self,
        ctx: &ToolContext,
        keys: Vec<String>,
        command: impl FnOnce(&ToolContext, &Arc<RunCancel>) -> Result<u8, CliError> + Send + 'static,
    ) {
        self.lines.truncate(self.read_len);
        self.formatter = EventLines::new();
        self.upgraded = 0;
        self.written = false;
        self.cancel = Arc::default();
        self.ended = 0;
        self.run_keys = keys;
        self.run_written = vec![false; self.run_keys.len()];
        self.passed = 0;
        self.outcome_rows = None;
        self.run_line = None;
        self.run_started = Instant::now();
        self.run_output = exports_folder(ctx);
        let cancel = Arc::clone(&self.cancel);
        self.run = Some(CommandRun::start(ctx, move |ctx| command(ctx, &cancel)));
    }

    /// `tick`'s poll of the run: each event the log shows becomes a line
    /// (`LogLine::from_event` returns `None` for some), a `migration_clean`
    /// finding counting one written export; once the run has ended its
    /// closing lines are appended and its end told ([`Self::finish_run`]).
    /// A run its Cancel stopped leaves the closing lines out, since they would
    /// say that it finished; a crash's line stays.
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
            Polled::Ended { lines, exit_code } => {
                let crashed = exit_code.is_none();
                if crashed || !self.cancel.stopped_run() {
                    self.lines.extend(lines);
                }
                self.finish_run(ctx, crashed);
                self.run_close.run_ended(ctx);
            }
        }
    }

    /// `tick`'s poll of the read, beside `tick_run`'s:
    /// - once a read's rows are in the grid, one export's or every one's, the
    ///   last run's outcomes leave every row, because the reads' states are the
    ///   truth from then on. The upgraded folder of every row is looked at,
    ///   since a run may have written those the read did not reach, and the read
    ///   may have changed which exports share one. The rows' lines take the
    ///   place of the earlier ones, ahead of the run's in the log;
    /// - a read whose thread panicked leaves the rows, and logs one line after
    ///   theirs.
    ///
    /// Either asks for a second frame. egui fits a scroll position to what its
    /// area holds only after drawing it, so the first one can draw a list or a
    /// log that became shorter past its end, blank.
    pub(crate) fn tick_reads(&mut self, ctx: &ToolContext) {
        match self.reads.poll() {
            ReadPoll::Rows => {
                self.run_keys.clear();
                self.run_written.clear();
                self.passed = 0;
                self.ended = 0;
                self.outcome_rows = None;
                self.run_line = None;
                self.look_at_outputs(ctx, (0..self.reads.rows().len()).collect());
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
            ReadPoll::Nothing => return,
        }
        ctx.request_repaint_after(Duration::ZERO);
    }

    /// The grid cell the line at `line` in `lines` acts for: a read's line
    /// has one, a run's line and a stopped read's line none.
    pub(crate) fn cell_of(&self, line: usize) -> Option<&CellKey> {
        self.read_cells.get(line)
    }

    /// How many exports the run has passed, written or not, of how many it takes.
    pub(crate) fn run_progress(&self) -> (usize, usize) {
        (self.passed, self.run_keys.len())
    }

    /// Once the run has passed its first `count` exports, their written marks
    /// are final, so the grid's rows take their outcomes.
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
    /// run written. An export is passed at its verdict or its refusal, the last
    /// the upgrade says of it, not at `ExportProcessed`, which comes before its
    /// folder is in place. One whose read stopped on a finding has neither: an
    /// event of a later export passes every export before that one, and the end
    /// of a run cut short those that `ended` counts.
    fn append_event(&mut self, envelope: &PipelineEventEnvelope) {
        let is_finding = |code: Code| {
            matches!(
                &envelope.event,
                PipelineEvent::Message(message) if message.code.code.as_ref() == code.as_str()
            )
        };
        let clean = is_finding(Code::MigrationClean);
        let ends_export = clean
            || is_finding(Code::MigrationNotClean)
            || matches!(envelope.event, PipelineEvent::ExportRefused { .. });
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
            if ends_export {
                self.pass_exports(index + 1);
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

    /// The run's end. A run cut short, by its Cancel or because it `crashed`,
    /// gives the exports it ended their outcomes, and the others keep their
    /// read's. A Cancel is logged, with no notice. A crash, whose line the log
    /// already has, publishes an error notice with no action.
    ///
    /// Any other run gives every export it has not passed its outcome, then
    /// publishes a notice, the exports it wrote counted from its
    /// `migration_clean` findings: `Upgraded N export(s)` with Open exports
    /// folder when at least one was written, `No export upgraded: check the
    /// log` in the error colour with no action when none was. After each of the
    /// three, Switch to the Compiler takes the accent until the next run starts
    /// when at least one export was written.
    fn finish_run(&mut self, ctx: &ToolContext, crashed: bool) {
        let cancelled = self.cancel.stopped_run();
        let (passed, ended) = if cancelled {
            (self.ended, "Cancelled after")
        } else if crashed {
            (self.ended, "Stopped after")
        } else {
            (self.run_keys.len(), "Upgrade finished in")
        };
        self.pass_exports(passed);
        let elapsed = self.run_started.elapsed();
        self.run_line = Some(strip::run_line(ended, elapsed, self.upgraded));
        self.written = self.upgraded > 0;
        if cancelled {
            self.lines
                .push(LogLine::plain(Severity::Warning, "The run was cancelled"));
            return;
        }
        if crashed || !self.written {
            let text = if crashed {
                "The upgrade crashed: check the log"
            } else {
                "No export upgraded: check the log"
            };
            ctx.notify(Notice {
                text: text.to_owned(),
                kind: NoticeKind::Error,
                action: None,
            });
            return;
        }
        let exports = self.upgraded;
        let noun = if exports == 1 { "export" } else { "exports" };
        ctx.notify(Notice {
            text: format!("Upgraded {exports} {noun}"),
            kind: NoticeKind::Success,
            action: Some(NoticeAction {
                label: "Open exports folder".to_owned(),
                effect: ActionEffect::OpenFolder(self.run_output.clone()),
            }),
        });
    }
}

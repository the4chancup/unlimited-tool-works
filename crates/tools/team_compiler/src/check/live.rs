//! The window's grid check: `check`'s own validation, run on a thread of its own, each export's
//! result turned there into the row the grid paints (`rows`). The thread hands the rows over in
//! steps: first every export of the folder, then the shallow checks of the `.7z` exports
//! (`validation::shallow_check`), then the results of each group of exports checked together
//! (`seen::Tie`) as soon as they are. The check also watches the exports folder and the teams
//! list's file, so that the window checks again once either has changed: then only the exports
//! that changed are read, or whose team's ID did, with those whose rows depend on them, and the
//! others keep their rows.

pub(crate) mod rows;
mod seen;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError, bounded, unbounded};
use export_grid::{Checking, IdCell, Row};
use pipeline::{FolderChange, FolderWatch};
use rayon::prelude::*;
use studio_core::{Disposition, Message, Scope, ToolContext};
use teams_list::TeamsList;

use self::rows::{Layout, export_row, shows_deep, shows_shallow, unread_row};
use self::seen::{Seen, exports_to_read, tied_groups};
use crate::bins::installed::InstalledPaths;
use crate::check::{InstalledKits, installed_paths};
use crate::cli::{self, RunInputs};
use crate::compile;
use crate::made_sizes::MadeSizes;
use crate::messages::{Code, TOOL_ID, tool_message};
use crate::reader::{self, Route, Routed, SourceKind};
use crate::settings;
use crate::validation::{
    AfterCheck, CheckedSource, check_routed, run_budget, run_findings, run_pool, shallow_check,
};

/// What a check's thread gives at its end. The window checks again on a change in the exports
/// folder or in the teams list or, when that folder is missing, once it is there, whether the
/// check was refused or not.
struct End {
    /// The watches over the teams list's file and the exports folder, each made just before the
    /// check read what it watches.
    watches: Vec<FolderWatch>,
    /// The exports folder, when it is missing.
    missing: Option<PathBuf>,
    /// The text of the `Error - ` line that says why the check was refused.
    refused: Option<String>,
}

/// How often a missing exports folder is looked for.
const LOOK_EVERY: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 2000 });

/// The wait for a missing exports folder, on a thread of its own, since looking at a path on a
/// network may take seconds. The thread ends once the folder is there or the wait is dropped.
struct FolderWait {
    /// Holds a message once the folder is there.
    found: Receiver<()>,
    /// Closed as the wait is dropped, which ends the thread.
    _stop: Sender<()>,
}

impl FolderWait {
    /// Waits for `folder`, then asks `ctx` for a frame, so a window at rest ticks again.
    fn new(folder: PathBuf, ctx: &ToolContext) -> FolderWait {
        let (there, found) = bounded(1);
        let (stop, stopped) = bounded::<()>(1);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            while !folder.is_dir() {
                if stopped.recv_timeout(LOOK_EVERY) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
            if there.send(()).is_ok() {
                ctx.request_repaint_after(Duration::ZERO);
            }
        });
        FolderWait { found, _stop: stop }
    }
}

/// What a check has found so far. Each step holds the whole of it, so the window replaces all it
/// has with the step's.
struct Step {
    /// Every export of the folder, in discovery order.
    exports: Vec<StepExport>,
    /// The paths of the exports read in this step; a shallow check reads none.
    read: Vec<PathBuf>,
    /// [`LiveCheck::list_findings`].
    list: Vec<Message>,
    /// [`LiveCheck::download_refused`].
    download_refused: bool,
    /// What the check saw of the exports, those still to read marked so.
    seen: Seen,
    /// [`LiveCheck::teams_list_file`].
    teams_list_file: Option<PathBuf>,
}

/// An export in a step.
enum StepExport {
    /// Read in this step: its row, and the row's layout when it has cells.
    Read(Box<Row>, Option<Layout>),
    /// Its row in the grid stays, with its layout: the check has nothing new to read in it, or
    /// an earlier step brought the row. The string is the row's key.
    Kept(String),
    /// Still to read: its shallow check's row, and the row's layout when it has cells. They take
    /// the place of its row and layout in the grid, unless that row shows a deep check.
    Shallow(Box<Row>, Option<Layout>),
    /// Still to read. Its row in the grid stays too, with its layout; an export with none gets
    /// this one, which shows its label and its ID alone.
    ToRead(Box<Row>),
}

/// How many of the exports a check reads, the fewer first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reach {
    /// Those that changed since a check last read them, or that none has read yet, with the
    /// others of their teams and, when one holds a collar, the others holding one
    /// ([`exports_to_read`]).
    Changed,
    /// Every export: something the check reads beside them (the settings, the installed
    /// CPKs) may have changed.
    Every,
}

/// What a check watches for changes.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Watched<'a> {
    /// The exports folder and everything under it.
    Exports(&'a Path),
    /// The teams list's file, there or not.
    TeamsList(&'a Path),
}

/// What makes the watch over something a check is about to read; `None` when it is not watched.
pub(crate) type MakeWatch = fn(Watched<'_>, &ToolContext) -> Option<FolderWatch>;

/// The exports each deep check a grid's check made was given, by path, for the test that tells
/// which ones a check let go never reads.
#[cfg(test)]
pub(crate) static DEEP_CHECKED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// What `LiveCheck::poll` found.
#[derive(Debug, PartialEq)]
pub(crate) enum Polled {
    /// No step was waiting, and no check has ended.
    Nothing,
    /// A step was taken: the grid's rows, the run-scoped findings
    /// ([`LiveCheck::list_findings`]) and the download refusal
    /// ([`LiveCheck::download_refused`]) are the step's. It holds the paths of the exports read
    /// in the step.
    Step(Vec<PathBuf>),
    /// The check ended, its last step taken before.
    Ended,
    /// The check was refused, or it crashed: the text of its `Error - ` line, for the log.
    Refused(String),
}

/// The grid's check: the rows as the last step left them, with its run-scoped findings and its
/// download refusal, the watches over what it read, and the check in flight.
pub(crate) struct LiveCheck {
    rows: Vec<Row>,
    /// Each row's `Layout` by row key, from the check that made the row: where a run's
    /// tasks and findings land in the row's cells.
    layouts: BTreeMap<String, Layout>,
    /// How many times `rows` has been replaced, once a step: the count the outcome rows
    /// rebuild on.
    rows_version: u64,
    /// The findings the last step's check made about the run rather than one export: a skipped
    /// `.upgrading` staging folder's, `no_exports_found`, and the game's `DpFileList.bin`'s.
    list: Vec<Message>,
    /// Whether the last step's check found a CPK the run installs cannot be written in the
    /// game's `download/` for want of rights.
    download_refused: bool,
    /// What the exports looked like when `rows` were read from them, replaced with `rows` and
    /// never apart from them: a row is kept because its export still looks as it does here.
    /// `None` before a check's first step.
    seen: Option<Arc<Seen>>,
    /// The file `seen`'s teams list was read from; `None` before a check's first step, or for a
    /// relative `teams_list_path` with no data folder to resolve it in.
    teams_list_file: Option<PathBuf>,
    /// Makes each check's watches: `watch_inputs` in production, none under `cargo test`
    /// (`inputs_watch` in `lib.rs`).
    make_watch: MakeWatch,
    /// The watches the last check that ended made ([`End::watches`]); none before a check has
    /// ended, after one that crashed, and of what could not be watched.
    watches: Vec<FolderWatch>,
    /// The wait for the exports folder, after a check that found it missing and until the next
    /// check starts.
    wait: Option<FolderWait>,
    running: Option<Running>,
    /// The widest reach asked for since a check's first step was last taken. From that step on
    /// `seen` says which exports are left to read, so the reach goes back to `Changed`. A check
    /// refused or replaced before it leaves the reach, so the next one makes up for it. It
    /// starts at every export.
    reach: Reach,
    /// The keys of the rows drawn as being checked while `reach` is `Changed`, or while a run
    /// goes: those the last step still had to read, but for the ones showing a shallow check,
    /// and the row whose button or ID field asked for a check since. A run's start leaves it
    /// `entered`'s alone.
    reading: BTreeSet<String>,
    /// The keys of the rows whose team's ID was entered and that still read `???`, up to the end
    /// of the check that this asked for: a run's start keeps them in `reading`, or the cell would
    /// be a field again, as if the ID had been refused.
    entered: BTreeSet<String>,
    started: bool,
    /// The sizes the window's compiles leave its checks (`RunInputs::made_sizes`).
    made_sizes: Arc<MadeSizes>,
}

/// A check on its thread.
struct Running {
    thread: JoinHandle<End>,
    /// The check's steps, closed at its end. `None` once another check was asked for or a run
    /// started ([`LiveCheck::let_go`]): the thread, no longer heard, ends early (`read_teams`),
    /// and the check asked for, at the run's end if not before, then starts.
    steps: Option<Receiver<Step>>,
}

impl LiveCheck {
    /// No check started, and `make_watch` to make each one's watches.
    pub(crate) fn new(make_watch: MakeWatch) -> LiveCheck {
        LiveCheck {
            rows: Vec::new(),
            layouts: BTreeMap::new(),
            rows_version: 0,
            list: Vec::new(),
            download_refused: false,
            seen: None,
            teams_list_file: None,
            make_watch,
            watches: Vec::new(),
            wait: None,
            running: None,
            reach: Reach::Every,
            reading: BTreeSet::new(),
            entered: BTreeSet::new(),
            started: false,
            made_sizes: Arc::default(),
        }
    }

    /// Starts a check of `reach` on a thread of its own. While another runs, that one's steps
    /// are no longer taken, since it may have read the exports before what made the caller ask,
    /// and the asked-for check starts once its thread has ended: never two at once, since each
    /// may hold a decompressed archive. The rows the replaced check handed over stay. A check
    /// watches what it reads from before it reads it.
    pub(crate) fn start(&mut self, ctx: &ToolContext, reach: Reach) {
        self.started = true;
        self.reach = self.reach.max(reach);
        if let Some(running) = &mut self.running {
            running.steps = None;
            return;
        }
        self.wait = None;
        let last = match self.reach {
            Reach::Changed => self.seen.clone(),
            Reach::Every => None,
        };
        let ctx = ctx.clone();
        let make_watch = self.make_watch;
        let made_sizes = Arc::clone(&self.made_sizes);
        let (sender, steps) = unbounded();
        let thread = std::thread::spawn(move || {
            check_and_watch(&ctx, make_watch, last.as_deref(), made_sizes, &sender)
        });
        self.running = Some(Running {
            thread,
            steps: Some(steps),
        });
    }

    /// Lets the check in flight go as a run starts: it would read beside the run, for results
    /// that the check at the run's end makes again. Its thread ends early, its steps no longer
    /// taken, and no row is being checked, but for one whose ID was entered and has not come yet.
    /// `reach` stays, for that later check to make up for this one.
    pub(crate) fn let_go(&mut self) {
        if let Some(running) = &mut self.running {
            running.steps = None;
        }
        self.reading.clone_from(&self.entered);
    }

    /// The member just changed the export of the row keyed `row`, so the row is being checked,
    /// from now until the first step of the check started for it says so itself.
    pub(crate) fn mark_row(&mut self, row: &str) {
        self.reading.insert(row.to_owned());
    }

    /// The member just entered an ID for the team of the row keyed `row`: as
    /// [`LiveCheck::mark_row`], and through a run too, up to the check at its end.
    pub(crate) fn mark_entered(&mut self, row: &str) {
        self.mark_row(row);
        self.entered.insert(row.to_owned());
    }

    /// The rows drawn as being checked, as far as the steps taken have said. While a run goes
    /// (`during_run`) no check does, and they are the ones whose ID was entered, during the run or
    /// just before it ([`LiveCheck::let_go`]).
    pub(crate) fn checking(&self, during_run: bool) -> Checking<'_> {
        if during_run {
            return Checking::Rows(&self.reading);
        }
        if self.running.is_none() {
            return Checking::NoRow;
        }
        match self.reach {
            Reach::Changed => Checking::Rows(&self.reading),
            Reach::Every => Checking::EveryRow,
        }
    }

    /// Takes the next step of the check in flight, or its end once it has no more. At most one
    /// step a call, so that each is drawn; a frame is asked for at once when more are waiting.
    /// At the end the check's watches take the last ones' place, with a wait for the exports
    /// folder when that is missing. A check that is refused or crashes leaves the rows, unless
    /// it found that folder missing ([`LiveCheck::drop_rows`]), and a crash neither watch nor
    /// wait. A replaced check gives nothing: the call that finds
    /// its thread ended starts the check that was asked for. Never waits for the check.
    pub(crate) fn poll(&mut self, ctx: &ToolContext) -> Polled {
        let Some(running) = &self.running else {
            return Polled::Nothing;
        };
        let Some(steps) = &running.steps else {
            if running.thread.is_finished() {
                self.running = None;
                self.start(ctx, self.reach);
            }
            return Polled::Nothing;
        };
        match steps.try_recv() {
            Ok(step) => {
                if !steps.is_empty() {
                    ctx.request_repaint_after(Duration::ZERO);
                }
                Polled::Step(self.take_step(step))
            }
            Err(TryRecvError::Empty) => Polled::Nothing,
            Err(TryRecvError::Disconnected) => self.take_end(ctx),
        }
    }

    /// Makes `step` what the grid shows, and gives the paths of the exports read in it.
    fn take_step(&mut self, step: Step) -> Vec<PathBuf> {
        // Replaced together: a list older than the rows would gate Compile on a
        // `DpFileList.bin` that may have changed since, and a file older than
        // the list would take an ID write to a list the check never read.
        self.take_exports(step.exports);
        self.list = step.list;
        self.download_refused = step.download_refused;
        self.seen = Some(Arc::new(step.seen));
        self.teams_list_file = step.teams_list_file;
        self.reach = Reach::Changed;
        self.rows_version += 1;
        step.read
    }

    /// Takes the end of the check in flight, whose steps are closed: its thread is over but for
    /// its last instructions.
    fn take_end(&mut self, ctx: &ToolContext) -> Polled {
        let running = self.running.take().expect("the check whose steps closed");
        self.entered.clear();
        // Dropped whatever the outcome: the change this check was started for would stay
        // settled in them, and start another check at every tick.
        self.watches.clear();
        match running.thread.join() {
            Ok(end) => {
                self.watches = end.watches;
                if end.missing.is_some() {
                    self.drop_rows();
                }
                self.wait = end.missing.map(|folder| FolderWait::new(folder, ctx));
                end.refused.map_or(Polled::Ended, Polled::Refused)
            }
            Err(_) => Polled::Refused("the grid's check stopped because it crashed".to_owned()),
        }
    }

    /// Leaves the grid with no row, the exports folder being missing: the rows are those of a
    /// folder that is gone or that the settings no longer name, and their buttons would act in
    /// it. `seen` goes with them, or the next check would keep the row of an export that has
    /// none.
    fn drop_rows(&mut self) {
        self.rows.clear();
        self.layouts.clear();
        self.seen = None;
        self.teams_list_file = None;
        self.rows_version += 1;
    }

    /// Makes `rows` and `layouts` those of `exports`, in their order, and `reading` the ones
    /// still to read whose row shows no shallow check.
    fn take_exports(&mut self, exports: Vec<StepExport>) {
        let mut last_rows: BTreeMap<String, Row> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(|row| (row.key.clone(), row))
            .collect();
        let mut last_layouts = std::mem::take(&mut self.layouts);
        self.reading.clear();
        for export in exports {
            let (row, layout) = match export {
                StepExport::Read(row, layout) => (*row, layout),
                StepExport::Kept(key) => {
                    let row = last_rows
                        .remove(&key)
                        .expect("an export kept is one `seen` holds, whose row is in `rows`");
                    (row, last_layouts.remove(&key))
                }
                StepExport::Shallow(row, layout) => match last_rows.remove(&row.key) {
                    Some(last) if shows_deep(&last) => {
                        self.reading.insert(row.key.clone());
                        (last, last_layouts.remove(&row.key))
                    }
                    _ => (*row, layout),
                },
                StepExport::ToRead(unread) => {
                    let layout = last_layouts.remove(&unread.key);
                    let row = last_rows.remove(&unread.key).unwrap_or(*unread);
                    if !shows_shallow(&row) {
                        self.reading.insert(row.key.clone());
                    }
                    (row, layout)
                }
            };
            if let Some(layout) = layout {
                self.layouts.insert(row.key.clone(), layout);
            }
            self.rows.push(row);
        }
        self.entered.retain(|key| {
            self.rows
                .iter()
                .any(|row| row.key == *key && matches!(row.id, Some(IdCell::Missing { .. })))
        });
    }

    /// What has happened in the exports folder and the teams list, as of `now`, since the last
    /// check read them or was refused, or since it found the folder missing: `Settled` once that
    /// folder is there. `None` while a check is in flight, whose own watches come at its end, and
    /// while nothing is watched or waited for.
    pub(crate) fn folder_change(&self, now: Instant) -> FolderChange {
        if self.is_running() {
            return FolderChange::None;
        }
        match &self.wait {
            Some(wait) if !wait.found.is_empty() => FolderChange::Settled,
            _ => FolderWatch::change_of_any(&self.watches, now),
        }
    }

    /// Whether a check is in flight.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The sizes this window's checks read, which its compiles are given to add to.
    pub(crate) fn made_sizes(&self) -> &Arc<MadeSizes> {
        &self.made_sizes
    }

    /// Whether a check was ever started.
    pub(crate) fn has_started(&self) -> bool {
        self.started
    }

    /// The rows as the last step left them, in discovery order.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Each row's layout by row key, from the check that made the row.
    pub(crate) fn layouts(&self) -> &BTreeMap<String, Layout> {
        &self.layouts
    }

    /// How many times `rows` has been replaced.
    pub(crate) fn rows_version(&self) -> u64 {
        self.rows_version
    }

    /// The last step's findings about the run rather than one export: a skipped
    /// `.upgrading` staging folder's `export_upgrade_unfinished` and `no_exports_found`, as
    /// `check` reports them, then the findings about the game's `DpFileList.bin`
    /// (`compile::list_findings` as a normal compile's preflight makes them); a refused
    /// check keeps the last ones. The same check's download verdict is `download_refused`.
    pub(crate) fn list_findings(&self) -> &[Message] {
        &self.list
    }

    /// Whether the last step's check found a CPK the run installs cannot be written in the
    /// game's `download/` for want of rights; a refused check keeps the last verdict.
    pub(crate) fn download_refused(&self) -> bool {
        self.download_refused
    }

    /// The teams list the last step's check read; `None` before a check's first step.
    pub(crate) fn teams_list(&self) -> Option<&TeamsList> {
        self.seen.as_ref().map(|seen| &seen.teams_list)
    }

    /// The file the last step's check read its teams list from; `None` before a check's first
    /// step, or for a relative `teams_list_path` with no data folder to resolve it in.
    pub(crate) fn teams_list_file(&self) -> Option<&Path> {
        self.teams_list_file.as_deref()
    }
}

/// The watch over `watched` in production. Each change asks `ctx` for a frame, so a
/// window at rest ticks again. What cannot be watched is a line in the diagnostic
/// log, and its changes show at the next check.
pub(crate) fn watch_inputs(watched: Watched<'_>, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    let wake = move || wake.request_repaint_after(Duration::ZERO);
    let watch = match watched {
        Watched::Exports(folder) => FolderWatch::new(folder, wake),
        Watched::TeamsList(file) => FolderWatch::of_file(file, wake),
    };
    match watch {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("the grid is not checked again when what it reads changes: {error}");
            None
        }
    }
}

/// The file the settings name for the teams list, whatever it holds; `None` for settings that
/// cannot be read, and as [`cli::teams_list_path`] says.
fn named_teams_list(ctx: &ToolContext) -> Option<PathBuf> {
    // The check that follows is refused for settings that cannot be read, and says why.
    let settings = settings::from_table(&ctx.tool_settings(TOOL_ID)).ok()?;
    cli::teams_list_path(&settings.teams_list_path, ctx.paths().data_dir.as_deref())
}

/// The check a thread runs, with the watches that `make_watch` makes over the teams list and the
/// exports folder, or that folder itself when it is missing. Each watch begins before what it
/// watches is read, so a change made while the check reads is seen: the list's before the
/// preflight, which reads it, and the folder's after, since the preflight creates the default
/// one.
fn check_and_watch(
    ctx: &ToolContext,
    make_watch: MakeWatch,
    last: Option<&Seen>,
    made_sizes: Arc<MadeSizes>,
    steps: &Sender<Step>,
) -> End {
    let list_watch =
        named_teams_list(ctx).and_then(|file| make_watch(Watched::TeamsList(&file), ctx));
    let inputs = cli::check_inputs(ctx);
    let folder = cli::exports_root(None, &ctx.common(), &ctx.paths().exe_dir);
    let (exports_watch, missing) = if folder.is_dir() {
        (make_watch(Watched::Exports(&folder), ctx), None)
    } else {
        (None, Some(folder))
    };
    let checked = inputs.map_err(anyhow::Error::from).and_then(|inputs| {
        let inputs = RunInputs {
            made_sizes,
            ..inputs
        };
        check_rows(ctx, &inputs, last, steps)
    });
    End {
        watches: list_watch.into_iter().chain(exports_watch).collect(),
        missing,
        refused: checked.err().map(|error| format!("{error:#}")),
    }
}

/// `check` with no arguments, over `inputs` from its own preflight, but over the
/// exports [`exports_to_read`] picks alone, their results sent to `steps`. The first step goes
/// out before any of them is read, and so does the one holding the `.7z` exports' shallow checks
/// (`shallow_check`), which is not sent when there is none; `read_teams` sends the others.
/// `last` is what the last check saw, `None` to read every export.
///
/// The findings about the run rather than one export are made at each check: the
/// `.upgrading` staging folders' and `run_findings`', as `check` reports them, then the
/// `DpFileList.bin` ones a normal compile's preflight would report, with the download
/// folder's writability verdict beside them.
fn check_rows(
    ctx: &ToolContext,
    inputs: &RunInputs,
    last: Option<&Seen>,
    steps: &Sender<Step>,
) -> anyhow::Result<()> {
    let discovery = reader::discover(&inputs.exports_root, &inputs.exports)?;
    let referees = reader::holds_referees(&discovery.sources);
    let mut list: Vec<Message> = discovery
        .skipped
        .iter()
        .map(|path| {
            tool_message(
                Code::ExportUpgradeUnfinished,
                Scope::Run,
                Disposition::Keep,
                vec![("path", path.display().to_string())],
            )
        })
        .collect();
    let data_dir = ctx.paths().data_dir.as_deref();
    list.extend(run_findings(inputs, &discovery.sources));
    let (compile_list, download_refused) = compile::list_findings(inputs, referees, data_dir);
    list.extend(compile_list);
    let pool = run_pool(inputs)?;
    let mut routed = pool.install(|| reader::route(discovery.sources));
    let seen = Seen::new(&routed, &inputs.teams_list, referees);
    let to_read = exports_to_read(last, &seen);
    routed.retain(|routed| to_read.contains(&routed.source.file_name));
    let mut found = Found {
        ctx,
        steps,
        installed_kits: InstalledKits::new(inputs, referees, data_dir),
        unread: routed
            .iter()
            .map(|routed| unread_row(&routed.source, &inputs.teams_list))
            .map(|row| (row.key.clone(), row))
            .collect(),
        seen,
        list,
        download_refused,
        // The file the list was read from, as `load_teams_list` resolves it: an ID the
        // grid writes goes back to this file, whatever the setting says by then.
        teams_list_file: cli::teams_list_path(&inputs.settings.teams_list_path, data_dir),
    };
    if found.send(Vec::new()) {
        let installed = installed_paths(inputs, referees);
        let shallow: Vec<CheckedSource> = pool.install(|| {
            routed
                .par_iter()
                .filter(|routed| routed.source.kind == SourceKind::SevenZ)
                .filter_map(|routed| shallow_check(inputs, &installed, routed))
                .collect()
        });
        if shallow.is_empty() || found.send_shallow(shallow) {
            read_teams(inputs, &installed, routed, &pool, &mut found);
        }
    }
    Ok(())
}

/// Checks `routed` group by group ([`tied_groups`]: a team, or several joined by their collars),
/// each group's results a step of `found`: first the groups with no `.7z` to validate, all at
/// once on `pool`, then the others one after another. A `.7z` set aside (a disabled one) is not
/// decompressed, so it waits for no turn. Stops once `found` is no longer listened to; the
/// groups checked at once are finished all the same.
fn read_teams(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: Vec<Routed>,
    pool: &rayon::ThreadPool,
    found: &mut Found,
) {
    let budget = run_budget(inputs);
    // No tasks follow a check, so no archive is kept past its check, only its pictures.
    let after_check = AfterCheck::ReadPictures;
    let check = |group: Vec<Routed>| {
        #[cfg(test)]
        DEEP_CHECKED
            .lock()
            .unwrap()
            .extend(group.iter().map(|routed| routed.source.path.clone()));
        check_routed(inputs, installed, group, &budget, pool, after_check)
    };
    // A `.7z`'s check waits for memory, and one waiting on a worker of the pool could wait for
    // a `.7z` suspended below it on the same worker, which never resumes.
    let (in_turn, at_once): (Vec<_>, Vec<_>) = tied_groups(routed).into_iter().partition(|group| {
        group.iter().any(|routed| {
            routed.source.kind == SourceKind::SevenZ
                && matches!(routed.route, Route::Validate { .. })
        })
    });
    let (done, checked) = unbounded();
    let heard = pool.in_place_scope(|scope| {
        for group in at_once {
            let (check, done) = (&check, done.clone());
            scope.spawn(move |_| {
                done.send(check(group))
                    .expect("the receiver outlives the scope");
            });
        }
        // The spawned groups hold the other senders: the loop below ends with the last of them.
        drop(done);
        checked.iter().all(|group| found.send(group))
    });
    if !heard {
        return;
    }
    for group in in_turn {
        if !found.send(check(group)) {
            return;
        }
    }
}

/// What a check's thread has found so far, which it makes each step from.
struct Found<'a> {
    ctx: &'a ToolContext,
    steps: &'a Sender<Step>,
    installed_kits: InstalledKits<'a>,
    /// The exports still to read, by row key, those with a shallow check included, each with its
    /// [`StepExport::ToRead`] row.
    unread: BTreeMap<String, Row>,
    /// What the check saw of every export.
    seen: Seen,
    list: Vec<Message>,
    download_refused: bool,
    teams_list_file: Option<PathBuf>,
}

impl Found<'_> {
    /// Sends the step that `read`, the exports just checked, makes (`send_step`). The findings on
    /// the installed kits and the dropped kits' menu colors are added to them first.
    fn send(&mut self, mut read: Vec<CheckedSource>) -> bool {
        self.installed_kits.check(&mut read);
        self.installed_kits.add_dropped_menus(&mut read);

        let paths = read
            .iter()
            .map(|checked| checked.source.path.clone())
            .collect();
        let rows: BTreeMap<String, StepExport> = read
            .into_iter()
            .map(|checked| export_row(checked, &self.seen.teams_list, false))
            .map(|(row, layout)| (row.key.clone(), StepExport::Read(Box::new(row), layout)))
            .collect();
        self.unread.retain(|key, _| !rows.contains_key(key));
        self.send_step(paths, rows)
    }

    /// Sends the step that `shallow`, the exports' shallow checks, makes (`send_step`): they are
    /// all still to read.
    fn send_shallow(&self, shallow: Vec<CheckedSource>) -> bool {
        let rows = shallow
            .into_iter()
            .map(|checked| export_row(checked, &self.seen.teams_list, true))
            .map(|(row, layout)| (row.key.clone(), StepExport::Shallow(Box::new(row), layout)))
            .collect();
        self.send_step(Vec::new(), rows)
    }

    /// Sends a step and asks for a frame to take it in: `rows`, by row key, are the exports it has
    /// something new for, and `read` the paths of those read. Gives whether the step was heard: it
    /// is not once the window is closed or has asked for another check.
    fn send_step(&self, read: Vec<PathBuf>, mut rows: BTreeMap<String, StepExport>) -> bool {
        let exports = self
            .seen
            .exports
            .iter()
            .map(|export| {
                let key = &export.file_name;
                if let Some(new) = rows.remove(key) {
                    new
                } else if let Some(row) = self.unread.get(key) {
                    StepExport::ToRead(Box::new(row.clone()))
                } else {
                    StepExport::Kept(key.clone())
                }
            })
            .collect();
        let step = Step {
            exports,
            read,
            list: self.list.clone(),
            download_refused: self.download_refused,
            seen: self
                .seen
                .with_unread(|file_name| self.unread.contains_key(file_name)),
            teams_list_file: self.teams_list_file.clone(),
        };
        let heard = self.steps.send(step).is_ok();
        if heard {
            self.ctx.request_repaint_after(Duration::ZERO);
        }
        heard
    }
}

#[cfg(test)]
impl LiveCheck {
    /// A check in flight until `until` delivers, which then hands over `rows` in one step and
    /// ends: a check that stays running for as long as a test needs.
    pub(crate) fn in_flight(until: Receiver<()>, rows: Vec<Row>) -> LiveCheck {
        let (sender, steps) = unbounded();
        let thread = std::thread::spawn(move || {
            let end = |refused| End {
                watches: Vec::new(),
                missing: None,
                refused,
            };
            if until.recv().is_err() {
                return end(Some("the test dropped its check".to_owned()));
            }
            let teams_list =
                TeamsList::parse("ID\tName\n").expect("a header alone is a teams list");
            let step = Step {
                exports: rows
                    .into_iter()
                    .map(|row| StepExport::Read(Box::new(row), None))
                    .collect(),
                read: Vec::new(),
                list: Vec::new(),
                download_refused: false,
                seen: Seen::new(&[], &teams_list, false),
                teams_list_file: None,
            };
            if sender.send(step).is_err() {
                log::debug!("the test's check was replaced");
            }
            end(None)
        });
        LiveCheck {
            running: Some(Running {
                thread,
                steps: Some(steps),
            }),
            started: true,
            ..LiveCheck::new(crate::inputs_watch())
        }
    }

    /// Whether the thread of the check in flight has ended: every step it sent is waiting, but
    /// for those already taken.
    pub(crate) fn has_ended(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.thread.is_finished())
    }
}

#[cfg(test)]
mod tests;

//! The window's grid check: `check`'s own validation, run on a thread of its own, its outcome
//! turned there into the rows the grid paints, one per export. Each finding goes to the cell
//! of what it is about: a player's, the portraits', a kit's, or the team label's. The check
//! also watches the exports folder, so that the window checks again once it has changed: then
//! only the exports that changed are read, and the others keep their rows.

pub(crate) mod rows;
mod seen;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, bounded};
use export_grid::{Checking, Row};
use pipeline::{FolderChange, FolderWatch};
use studio_core::{Disposition, Message, Scope, ToolContext};
use teams_list::TeamsList;

use self::rows::{Layout, export_row};
use self::seen::{Seen, exports_to_read};
use crate::check::installed_paths;
use crate::cli;
use crate::compile;
use crate::messages::{Code, tool_message};
use crate::reader;
use crate::validation::{check_routed, run_budget, run_findings, run_pool};

/// What a check's thread hands back: what the check found, or the text of the refusal's
/// `Error - ` line. A refusal has no watch: no change in the exports folder lifts one.
type Outcome = Result<Ended, String>;

/// What a check that was not refused found.
struct Ended {
    /// Every export of the folder, in discovery order.
    exports: Vec<CheckedExport>,
    /// [`LiveCheck::list_findings`].
    list: Vec<Message>,
    /// [`LiveCheck::download_refused`].
    download_refused: bool,
    /// What the check saw of the exports.
    seen: Seen,
    /// [`LiveCheck::teams_list_file`].
    teams_list_file: Option<PathBuf>,
    /// The watch over the exports folder, made just before the check listed it.
    watch: Option<FolderWatch>,
}

/// An export of an ended check.
enum CheckedExport {
    /// The check read it: its row, and the row's layout when it has cells.
    Read(Box<Row>, Option<Layout>),
    /// The check did not read it: the row with this key stays, with its layout.
    Kept(String),
}

/// How many of the exports a check reads, the fewer first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reach {
    /// Those that changed since the last check, with the others of their teams
    /// ([`exports_to_read`]).
    Changed,
    /// Every export: something the check reads beside them (the settings, the installed
    /// CPKs) may have changed.
    Every,
}

/// What makes the watch over the exports folder a check is about to read; `None` when the
/// folder is not watched.
pub(crate) type MakeWatch = fn(&Path, &ToolContext) -> Option<FolderWatch>;

/// What `LiveCheck::poll` found.
#[derive(Debug, PartialEq)]
pub(crate) enum Polled {
    /// No check ended since the last poll.
    Nothing,
    /// A check ended: the rows of the exports it read replaced theirs in the grid, and its
    /// run-scoped findings ([`LiveCheck::list_findings`]) and download refusal
    /// ([`LiveCheck::download_refused`]) the last check's.
    Rows,
    /// A check ended refused: the text of its `Error - ` line, for the log.
    Refused(String),
}

/// The grid's check: the rows of the last check that ended, its run-scoped findings and
/// its download refusal, the watch over the exports folder, and the check in flight.
pub(crate) struct LiveCheck {
    rows: Vec<Row>,
    /// Each row's `Layout` by row key, from the check that made the row: where a run's
    /// tasks and findings land in the row's cells.
    layouts: BTreeMap<String, Layout>,
    /// How many times `rows` has been replaced: the count the outcome rows rebuild on.
    rows_version: u64,
    /// The findings `rows`' check made about the run rather than one export: a skipped
    /// `.upgrading` staging folder's, `no_exports_found`, and the game's `DpFileList.bin`'s.
    list: Vec<Message>,
    /// Whether `rows`' check found a CPK the run installs cannot be written in the game's
    /// `download/` for want of rights.
    download_refused: bool,
    /// What the last check that ended saw, replaced with `rows` and never apart from them:
    /// a row is kept because its export still looks as it does here. `None` before a check
    /// has ended.
    seen: Option<Arc<Seen>>,
    /// The file `seen`'s teams list was read from; `None` before a check has ended, or for a
    /// relative `teams_list_path` with no data folder to resolve it in.
    teams_list_file: Option<PathBuf>,
    /// Makes each check's watch: `watch_exports` in production, none under `cargo test`
    /// (`exports_watch` in `lib.rs`).
    make_watch: MakeWatch,
    /// The watch the last check that ended made just before it listed the exports folder;
    /// `None` before a check has ended, after a refused one, and when it could not be made.
    watch: Option<FolderWatch>,
    running: Option<Running>,
    /// The widest reach asked for since a check's rows were last taken. A check whose outcome
    /// is dropped or refused leaves it, so the next one makes up for it. It starts at every
    /// export.
    reach: Reach,
    /// The keys of the rows being checked, for a check of the changed exports: the row whose
    /// button or ID field asked for it, then the ones the check reads. Emptied when a check's
    /// outcome is taken.
    reading: BTreeSet<String>,
    /// A check was asked for while one ran: it starts once that one ends, and the ended
    /// one's outcome is dropped, since it may predate what made the caller ask.
    again: bool,
    started: bool,
}

/// A check on its thread.
struct Running {
    thread: JoinHandle<Outcome>,
    /// Gets the keys of the rows the check reads, once it has compared the exports with the
    /// last check's.
    compared: Receiver<BTreeSet<String>>,
}

impl LiveCheck {
    /// No check started, and `make_watch` to make each one's watch.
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
            watch: None,
            running: None,
            reach: Reach::Every,
            reading: BTreeSet::new(),
            again: false,
            started: false,
        }
    }

    /// Starts a check of `reach` on a thread of its own, or, while one runs, asks for another
    /// once it ends. The check watches the exports folder from before it lists it.
    pub(crate) fn start(&mut self, ctx: &ToolContext, reach: Reach) {
        self.started = true;
        self.reach = self.reach.max(reach);
        if self.running.is_some() {
            self.again = true;
            return;
        }
        let last = match self.reach {
            Reach::Changed => self.seen.clone(),
            Reach::Every => None,
        };
        let ctx = ctx.clone();
        let make_watch = self.make_watch;
        let (compared_tx, compared) = bounded(1);
        let thread =
            std::thread::spawn(move || check_rows(&ctx, make_watch, last.as_deref(), &compared_tx));
        self.running = Some(Running { thread, compared });
    }

    /// The row keyed `row` is being checked, from now until a check's outcome is taken: the
    /// member just changed its export or its team's ID, which the check started for it reads.
    pub(crate) fn mark_row(&mut self, row: &str) {
        self.reading.insert(row.to_owned());
    }

    /// The rows being checked, as far as the check in flight has said.
    pub(crate) fn checking(&mut self) -> Checking<'_> {
        let Some(running) = &self.running else {
            return Checking::NoRow;
        };
        self.reading.extend(running.compared.try_iter().flatten());
        match self.reach {
            Reach::Changed => Checking::Rows(&self.reading),
            Reach::Every => Checking::EveryRow,
        }
    }

    /// Takes the check's outcome once its thread has ended: the rows of the exports it read
    /// replace theirs, the others staying, and its watch the last check's. A refused check
    /// leaves the rows and no watch, and its refusal is returned for the log. The outcome is
    /// dropped instead, its watch with it, when another check was asked for while it ran — it
    /// may predate what made the caller ask — and the asked-for check starts, with the wider
    /// of the two reaches. Returns at once while the check runs.
    pub(crate) fn poll(&mut self, ctx: &ToolContext) -> Polled {
        let ended = self.running.take_if(|running| running.thread.is_finished());
        let Some(running) = ended else {
            return Polled::Nothing;
        };
        let outcome = running.thread.join();
        if std::mem::take(&mut self.again) {
            self.start(ctx, self.reach);
            return Polled::Nothing;
        }
        self.reading.clear();
        // Dropped whatever the outcome: the change this check was started for would stay
        // settled in it, and start another check at every tick.
        self.watch = None;
        match outcome {
            Ok(Ok(ended)) => {
                // Replaced together: a list older than the rows would gate Compile on a
                // `DpFileList.bin` that may have changed since, and a file older than
                // the list would take an ID write to a list the check never read.
                self.take_exports(ended.exports);
                self.list = ended.list;
                self.download_refused = ended.download_refused;
                self.seen = Some(Arc::new(ended.seen));
                self.teams_list_file = ended.teams_list_file;
                self.watch = ended.watch;
                self.reach = Reach::Changed;
                self.rows_version += 1;
                Polled::Rows
            }
            Ok(Err(error)) => Polled::Refused(error),
            Err(_) => Polled::Refused("the grid's check stopped because it crashed".to_owned()),
        }
    }

    /// Makes `rows` and `layouts` those of `exports`, in their order.
    fn take_exports(&mut self, exports: Vec<CheckedExport>) {
        let mut last_rows: BTreeMap<String, Row> = std::mem::take(&mut self.rows)
            .into_iter()
            .map(|row| (row.key.clone(), row))
            .collect();
        let mut last_layouts = std::mem::take(&mut self.layouts);
        for export in exports {
            let (row, layout) = match export {
                CheckedExport::Read(row, layout) => (*row, layout),
                CheckedExport::Kept(key) => {
                    let row = last_rows
                        .remove(&key)
                        .expect("an export kept is one `seen` holds, whose row is in `rows`");
                    (row, last_layouts.remove(&key))
                }
            };
            if let Some(layout) = layout {
                self.layouts.insert(row.key.clone(), layout);
            }
            self.rows.push(row);
        }
    }

    /// What has happened in the exports folder, as of `now`, since the last check listed it.
    /// `None` while a check is in flight, whose own watch comes with its outcome, and while
    /// the folder is not watched.
    pub(crate) fn folder_change(&self, now: Instant) -> FolderChange {
        match &self.watch {
            Some(watch) if !self.is_running() => watch.change(now),
            _ => FolderChange::None,
        }
    }

    /// Whether a check is in flight.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether a check was ever started.
    pub(crate) fn has_started(&self) -> bool {
        self.started
    }

    /// The rows of the last check that ended, in discovery order.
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

    /// The last check's findings about the run rather than one export: a skipped
    /// `.upgrading` staging folder's `export_upgrade_unfinished` and `no_exports_found`, as
    /// `check` reports them, then the findings about the game's `DpFileList.bin`
    /// (`compile::list_findings` as a normal compile's preflight makes them); a refused
    /// check keeps the last ones. The same check's download verdict is `download_refused`.
    pub(crate) fn list_findings(&self) -> &[Message] {
        &self.list
    }

    /// Whether the last check found a CPK the run installs cannot be written in the game's
    /// `download/` for want of rights; a refused check keeps the last verdict.
    pub(crate) fn download_refused(&self) -> bool {
        self.download_refused
    }

    /// The teams list the last check that ended read; `None` before one has.
    pub(crate) fn teams_list(&self) -> Option<&TeamsList> {
        self.seen.as_ref().map(|seen| &seen.teams_list)
    }

    /// The file the last check that ended read its teams list from; `None` before one
    /// has, or for a relative `teams_list_path` with no data folder to resolve it in.
    pub(crate) fn teams_list_file(&self) -> Option<&Path> {
        self.teams_list_file.as_deref()
    }
}

/// The watch over `exports_root` in production. Each change asks `ctx` for a frame, so a
/// window at rest ticks again. A folder that cannot be watched is a line in the diagnostic
/// log, and its changes show at the next check.
pub(crate) fn watch_exports(exports_root: &Path, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    match FolderWatch::new(exports_root, move || {
        wake.request_repaint_after(Duration::ZERO);
    }) {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::warn!("the grid is not checked again when its exports change: {error}");
            None
        }
    }
}

/// The check a thread runs: `check` with no arguments, its preflight included, but over the
/// exports [`exports_to_read`] picks alone, each one's outcome made a row. The keys of those
/// rows go to `compared` as soon as they are known. `last` is what the last check saw, `None`
/// to read every export.
///
/// The findings about the run rather than one export are made at each check: the
/// `.upgrading` staging folders' and `run_findings`', as `check` reports them, then the
/// `DpFileList.bin` ones a normal compile's preflight would report, with the download
/// folder's writability verdict beside them. `make_watch`'s watch begins before the exports
/// folder is listed, so a change made while the check reads is seen.
fn check_rows(
    ctx: &ToolContext,
    make_watch: MakeWatch,
    last: Option<&Seen>,
    compared: &Sender<BTreeSet<String>>,
) -> Outcome {
    let inputs = cli::check_inputs(ctx).map_err(|error| error.to_string())?;
    let watch = make_watch(&inputs.exports_root, ctx);
    let discovery = reader::discover(&inputs.exports_root, &inputs.exports)
        .map_err(|error| format!("{error:#}"))?;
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
    list.extend(run_findings(&inputs, &discovery.sources));
    let pool = run_pool(&inputs).map_err(|error| format!("{error:#}"))?;
    let mut routed = pool.install(|| reader::route(discovery.sources));
    let seen = Seen::new(&routed, &inputs.teams_list, referees);
    let to_read = exports_to_read(last, &seen);
    routed.retain(|routed| to_read.contains(&routed.source.file_name));
    // A closed window no longer listens, and needs no frame.
    if compared.send(to_read).is_ok() {
        ctx.request_repaint_after(Duration::ZERO);
    }
    let installed = installed_paths(&inputs, referees);
    // No tasks follow a check, so no archive is kept past its check.
    let checked = check_routed(
        &inputs,
        &installed,
        routed,
        &run_budget(&inputs),
        &pool,
        false,
    );
    let mut read: BTreeMap<String, (Row, Option<Layout>)> = checked
        .into_iter()
        .map(|checked| export_row(checked, &inputs.teams_list))
        .map(|(row, layout)| (row.key.clone(), (row, layout)))
        .collect();
    let exports = seen
        .exports
        .iter()
        .map(|export| match read.remove(&export.file_name) {
            Some((row, layout)) => CheckedExport::Read(Box::new(row), layout),
            None => CheckedExport::Kept(export.file_name.clone()),
        })
        .collect();
    let (compile_list, download_refused) =
        compile::list_findings(&inputs, referees, ctx.paths().data_dir.as_deref());
    list.extend(compile_list);
    // The file the list was read from, as `load_teams_list` resolves it: an ID the
    // grid writes goes back to this file, whatever the setting says by then.
    let teams_list_file = cli::teams_list_path(
        &inputs.settings.teams_list_path,
        ctx.paths().data_dir.as_deref(),
    );
    Ok(Ended {
        exports,
        list,
        download_refused,
        seen,
        teams_list_file,
        watch,
    })
}

#[cfg(test)]
impl LiveCheck {
    /// A check in flight until `until` delivers, which then ends with `rows`: a check that
    /// stays running for as long as a test needs.
    pub(crate) fn in_flight(until: Receiver<()>, rows: Vec<Row>) -> LiveCheck {
        let thread = std::thread::spawn(move || {
            until
                .recv()
                .map_err(|_| "the test dropped its check".to_owned())?;
            let teams_list =
                TeamsList::parse("ID\tName\n").expect("a header alone is a teams list");
            Ok(Ended {
                exports: rows
                    .into_iter()
                    .map(|row| CheckedExport::Read(Box::new(row), None))
                    .collect(),
                list: Vec::new(),
                download_refused: false,
                seen: Seen::new(&[], &teams_list, false),
                teams_list_file: None,
                watch: None,
            })
        });
        let (_, compared) = bounded(1);
        LiveCheck {
            running: Some(Running { thread, compared }),
            started: true,
            ..LiveCheck::new(crate::exports_watch())
        }
    }

    /// Whether the check in flight has ended, its outcome not taken yet.
    pub(crate) fn has_ended(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.thread.is_finished())
    }
}

#[cfg(test)]
mod tests;

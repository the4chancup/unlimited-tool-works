//! The window's grid check: `check`'s own validation, run on a thread of its own, its outcome
//! turned there into the rows the grid paints, one per export. Each finding goes to the cell
//! of what it is about: a player's, the portraits', a kit's, or the team label's. The check
//! also watches the exports folder, so that the window checks again once it has changed: then
//! only the exports that changed are read, and the others keep their rows.

mod seen;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use aesthetics_export::{
    AestheticsExportDraft, ExportKind, FileDescriptor, FileKind, FolderDraft, KitTextureSource,
    ParsedAestheticsExport, PlayerSlot, RefSlot, ResolvedAestheticsExport, ValidatedRoster,
    folder_slot, is_referee_marker, kit_textures, logo_parts, split_folder_name,
};
use crossbeam_channel::{Receiver, Sender, bounded};
use egui::Color32;
use export_grid::{
    Cell, CellSize, CellState, Checking, IdCell, KitIcon, Line, Open, Outline, PictureFile,
    Position, Row, RowBody, RowMessage, SizeKind, Tone, TopBox, Width,
};
use kit_config::KitSlot;
use pipeline::{FolderChange, FolderWatch};
use studio_core::{Disposition, LogLine, Message, Scope, Severity, ToolContext};
use teams_list::{TeamName, TeamsList};
use vtree::{ScopePath, fold_name};

use self::seen::{Seen, exports_to_read};
use crate::check::installed_paths;
use crate::cli;
use crate::compile;
use crate::id_cell::unknown_team_tooltip;
use crate::messages::{Code, tool_message};
use crate::plan::roles::linked_folder;
use crate::reader::{self, SourceKind};
use crate::row_actions::{action_buttons, tag_buttons};
use crate::validation::{CheckedSource, KitMenu, check_routed, run_budget, run_findings, run_pool};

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

/// What the row of the export named `file_name` (its folder's or archive's name) shows in
/// place of its cells when `message` is one of the two that leave it none: an export whose
/// name says neither `Full` nor `Midcup`, with a button for each, and one in the old layout,
/// which only the Export upgrader reads.
fn row_message(message: &Message, file_name: &str) -> Option<RowMessage> {
    let (tone, text, buttons) = match message.code.code.as_ref() {
        "export_tag_missing" => (Tone::Warning, "Full or Midcup?", tag_buttons(file_name)),
        "export_layout_old" => (Tone::Error, "Old export format", Vec::new()),
        _ => return None,
    };
    Some(RowMessage {
        text: text.to_owned(),
        tone,
        buttons,
    })
}

/// The player columns of a line: a referee row's slots past them take a second line.
pub(crate) const PLAYER_COLUMNS: u8 = 23;

/// The kit columns, left to right, and the text of each one's cell.
pub(crate) const KIT_COLUMNS: [(KitSlot, &str); 10] = [
    (KitSlot::G1, "GK"),
    (KitSlot::P1, "K1"),
    (KitSlot::P2, "K2"),
    (KitSlot::P3, "K3"),
    (KitSlot::P4, "K4"),
    (KitSlot::P5, "K5"),
    (KitSlot::P6, "K6"),
    (KitSlot::P7, "K7"),
    (KitSlot::P8, "K8"),
    (KitSlot::P9, "K9"),
];

/// `checked`'s row, its team's ID read from `teams_list`; a team the list lacks gets an ID cell the
/// member types its ID into. Its label is the export's `/xx/` team name, or its display name (the
/// folder's name, or the archive's without its extension) when that starts with no team name. An
/// export whose listing was not parsed (a balls export, an archive that cannot be read) shows its
/// label alone. A disabled export's row is off, its cells those of its listing. The row is keyed by
/// the export's folder or archive name. Its log lines, which the label's Copy messages copies, are
/// its findings as the log shows them, headed by the label, when one is a Warning or worse, and
/// none otherwise: every export the check identifies carries an Info, and a clean export has
/// nothing to send its member. Also gives the row's `Layout`, `None` for a row with no cells — one
/// showing a message in place of them, or its label alone: where a run's tasks and findings land.
fn export_row(checked: CheckedSource, teams_list: &TeamsList) -> (Row, Option<Layout>) {
    let source = &checked.source;
    let referee = source.is_referees();
    let disk = Disk {
        path: &source.path,
        files: checked
            .parsed
            .as_ref()
            .map(|parsed| listed_files(&parsed.draft).collect())
            .unwrap_or_default(),
        archive: match source.kind {
            SourceKind::Folder => false,
            SourceKind::Zip | SourceKind::SevenZ => true,
        },
        shallow: source.kind == SourceKind::SevenZ,
    };
    let shallow = disk.shallow;
    // An export whose listing was not parsed shows no box: nothing is known of its files.
    // Nor does a `.7z`: reading a picture out of the solid archive decompresses it
    // whole, which only its deep check does.
    let boxes = (source.kind != SourceKind::SevenZ && checked.parsed.is_some()).then(|| Boxes {
        export: source.path.clone(),
        logo: logo_file(&checked, referee).map(|file| picture(&source.path, &file)),
    });
    let to_send = checked
        .messages
        .iter()
        .any(|message| message.severity >= Severity::Warning);
    let name = source
        .team_name
        .as_ref()
        .map_or_else(|| source.display_name.clone(), ToString::to_string);
    let id = match source
        .team_name
        .as_ref()
        .and_then(|team| teams_list.id_of(team))
    {
        _ if referee => IdCell::Blank {
            tooltip: Some("The referee export has no team ID"),
        },
        _ if source.team_name.as_ref().is_some_and(TeamName::is_balls) => {
            IdCell::Blank { tooltip: None }
        }
        Some(id) => IdCell::Known(id.get().to_string()),
        None => IdCell::Missing {
            tooltip: source.team_name.as_ref().map(unknown_team_tooltip),
        },
    };
    let message = checked
        .messages
        .iter()
        .find_map(|message| row_message(message, &source.file_name));
    // A dropped export has no validated roster: its cells are its listing's folders.
    // Validation gives every export it resolves its listing too, so none is without one.
    let layout = match (&checked.resolved, &checked.parsed) {
        _ if message.is_some() => None,
        (Some(resolved), Some(parsed)) => {
            let mut layout = with_dropped(resolved_layout(resolved), draft_layout(parsed));
            layout.kit_menus = checked.kit_menus;
            Some(layout)
        }
        (None, Some(parsed)) => Some(draft_layout(parsed)),
        (_, None) => None,
    };
    // The sizes the Sizes colouring paints: the disk sizes from the listing, the VRAM ones
    // from the deep pass's map, so a row showing a message in place of its cells still has
    // its label's.
    let sizes = checked.parsed.as_ref().map(|parsed| {
        sizes(
            parsed,
            checked.resolved.as_ref(),
            layout.as_ref(),
            checked.vram.as_ref(),
        )
    });
    let blocked = checked.resolved.is_none();
    let actions = action_buttons(&checked.messages, disk.archive, &source.file_name);
    let off = checked
        .messages
        .iter()
        .any(|message| message.code.code == "export_disabled");
    let mut label = Vec::new();
    let body = match (message, layout.as_ref()) {
        (Some(message), _) => {
            label = checked.messages;
            RowBody::Messages(vec![message])
        }
        (None, Some(layout)) => {
            let lines = lines(
                layout,
                sizes.as_ref().expect("a layout comes from a parsed export"),
                checked.messages,
                &disk,
                boxes.as_ref(),
                blocked,
                &mut label,
            );
            RowBody::Lines(lines)
        }
        (None, None) => {
            label = checked.messages;
            RowBody::Lines(Vec::new())
        }
    };
    let mut row = Row {
        key: source.file_name.clone(),
        label: Cell {
            place: source.file_name.clone(),
            open: Some(disk.root()),
            top: boxes.as_ref().map_or(TopBox::Empty, Boxes::label),
            size: sizes.map(|sizes| CellSize {
                kind: SizeKind::Export,
                disk: sizes.label.disk,
                vram: sizes.label.vram,
            }),
            ..cell(name, label, shallow, false)
        },
        id: Some(id),
        body,
        actions,
        off,
        log_lines: Vec::new(),
    };
    if to_send {
        row.log_lines = export_grid::row_log_lines(&row)
            .0
            .iter()
            .map(LogLine::text)
            .collect();
    }
    (row, layout)
}

/// Where an export is on disk, which its cells' folders open from.
struct Disk<'a> {
    /// The export's folder or archive.
    path: &'a Path,
    /// The export's files as its listing gives them, which a flattened layer's folders are
    /// found on disk through.
    files: Vec<&'a FileDescriptor>,
    /// Whether it is an archive, whose folders have no place of their own on disk.
    archive: bool,
    /// Whether its cells draw the partial-ok ("Shallow check done (archive)") state: a
    /// `.7z`'s alone; a `.zip` gets the folder's deep check.
    shallow: bool,
}

impl Disk<'_> {
    /// What opens the export itself: its folder, or for an archive the folder holding it
    /// ([`studio_core::files::show_in_folder`]).
    fn root(&self) -> Open {
        if self.archive {
            Open::Select(self.path.to_owned())
        } else {
            Open::Folder(self.path.to_owned())
        }
    }

    /// What opens `folder`, a folder inside the export, or `None` for a cell with none. Any
    /// cell of an archive opens the folder holding the archive
    /// ([`studio_core::files::show_in_folder`]). Under a
    /// layer the listing flattened (a wrapper folder, a doubled content folder), the
    /// folder's own path names nothing on disk: the first file the listing has inside it
    /// gives the place, its path's segments past the folder's dropped. A folder holding no
    /// file is opened as it was named.
    fn open(&self, folder: Option<&ScopePath>) -> Option<Open> {
        if self.archive {
            return Some(self.root());
        }
        let folder = folder?;
        let mut path = self.path.to_owned();
        if let Some(file) = self.files.iter().find(|file| within(&file.path, folder)) {
            let past_folder = file.path.segments().count() - folder.segments().count();
            for segment in file
                .source
                .segments()
                .take(file.source.segments().count() - past_folder)
            {
                path.push(segment);
            }
        } else {
            for segment in folder.segments() {
                path.push(segment);
            }
        }
        Some(Open::Folder(path))
    }

    /// A cell for `folder`, a folder inside the export (`cell` for the rest): it prints the
    /// folder and opens it.
    fn cell(
        &self,
        text: String,
        messages: Vec<Message>,
        blocked: bool,
        folder: Option<&ScopePath>,
    ) -> Cell {
        Cell {
            place: folder.map(ScopePath::as_str).unwrap_or_default().to_owned(),
            open: self.open(folder),
            ..cell(text, messages, self.shallow, blocked)
        }
    }
}

/// A cell showing `text` for `messages`: checked (partial-ok when `shallow`, a `.7z`),
/// ringed by the worst Warning or Error, an Info changing nothing; blocked, with no ring, when
/// its export will not compile. It has no folder: `Disk::cell` gives one.
fn cell(text: String, messages: Vec<Message>, shallow: bool, blocked: bool) -> Cell {
    let worst = messages.iter().map(|message| message.severity).max();
    let (state, outline) = match (blocked, shallow, worst) {
        (true, _, _) => (CellState::Blocked, None),
        (false, true, worst) => (CellState::PartialOk, outline(worst)),
        (false, false, worst) => (CellState::FullOk, outline(worst)),
    };
    Cell {
        outline,
        messages,
        ..Cell::new(text, state)
    }
}

/// The ring of a cell whose worst finding is `worst`.
pub(crate) fn outline(worst: Option<Severity>) -> Option<Outline> {
    match worst {
        Some(Severity::Error | Severity::Fatal) => Some(Outline::Error),
        Some(Severity::Warning) => Some(Outline::Warning),
        Some(Severity::Info) | None => None,
    }
}

/// Where an export's findings land: the folders behind its cells.
pub(crate) struct Layout {
    /// Each player folder and the slots it backs (two referee slots may share one).
    players: Vec<(ScopePath, Vec<u8>)>,
    /// Each kit's folder.
    kits: Vec<(KitSlot, ScopePath)>,
    /// How many player slots have a portrait; `None` when the row has no portraits cell.
    portraits: Option<usize>,
    /// The export's `Portraits/` folder, as its listing spells it; `None` without one.
    portraits_folder: Option<ScopePath>,
    /// Whether the export is the referees': its slots run to 35, on two lines, and its
    /// compile packs no portrait or kit file, so `portrait_files` and `kit_textures`
    /// stay empty.
    referee: bool,
    /// Each slot's portrait, the one the compile packs: the portrait in the player's folder
    /// when he has one, else the slot's `Portraits/` file, a slot with no player folder
    /// included.
    portrait_files: BTreeMap<u8, FileDescriptor>,
    /// Each kit's main texture.
    kit_textures: BTreeMap<KitSlot, FileDescriptor>,
    /// Each kept kit's menu colors and menu icon, by slot; filled from the check where the
    /// layout is a validated export's, empty for one drawn from a listing alone.
    kit_menus: BTreeMap<KitSlot, KitMenu>,
}

/// A validated export's layout: its roster's folders, its kits and their pictures. It counts
/// no portraits: the count is its listing's (`draft_layout`), which `with_dropped` takes.
fn resolved_layout(resolved: &ResolvedAestheticsExport) -> Layout {
    let export = &resolved.export;
    let mut slots: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let referee = matches!(export.roster, ValidatedRoster::Referees(_));
    let pairs: Vec<(u8, usize)> = match &export.roster {
        ValidatedRoster::Team(roster) => roster
            .iter()
            .map(|(slot, index)| (slot.get(), index.0))
            .collect(),
        ValidatedRoster::Referees(roster) => roster
            .iter()
            .map(|(slot, index)| (slot.get(), index.0))
            .collect(),
    };
    for (slot, index) in pairs {
        slots.entry(index).or_default().push(slot);
    }
    let mut portrait_files = BTreeMap::new();
    if !referee {
        // A `Portraits/` file is packed for its slot whether a folder backs it or not, so
        // the tiles seed from them all; a player's own portrait then keeps its slot's.
        for (slot, file) in &export.portraits {
            portrait_files.insert(slot.get(), file.clone());
        }
        for (index, slots) in &slots {
            for slot in slots {
                if let Some(file) = export.players[*index].portrait.as_ref() {
                    portrait_files.insert(*slot, file.clone());
                }
            }
        }
    }
    let kit_textures = if referee {
        BTreeMap::new()
    } else {
        export
            .kits
            .kits
            .iter()
            .filter_map(|(slot, kit)| {
                let main = kit.textures.iter().find(|texture| texture.stem == "kit")?;
                Some((*slot, main.file.clone()))
            })
            .collect()
    };
    Layout {
        players: slots
            .into_iter()
            .map(|(index, slots)| (export.players[index].path.clone(), slots))
            .collect(),
        kits: export
            .kits
            .kits
            .iter()
            .map(|(slot, kit)| (*slot, kit.path.clone()))
            .collect(),
        portraits: None,
        portraits_folder: None,
        referee,
        portrait_files,
        kit_textures,
        kit_menus: BTreeMap::new(),
    }
}

/// `kept`, a validated export's layout, with the folders a finding dropped from it added
/// from `listed`, its listing's layout, so a dropped folder keeps its cell and its finding
/// colours its own player or kit rather than the label. A dropped player folder joins at the
/// slots its listing gives it that no kept folder holds. The kits are `listed`'s outright:
/// it holds every kit folder of the export that claims a slot, a dropped one included;
/// the empty `Kits/p1` or `Kits/g1` a `Full` export is given where no kit of the kind
/// survived is not there, since it is no folder of the export.
/// The portraits count is `listed`'s: a dropped folder's portrait is still in the export,
/// and the portraits cell counts the players that have one, as it does for an export dropped
/// whole (`draft_layout`). The pictures stay `kept`'s, the files the compile packs.
fn with_dropped(mut kept: Layout, listed: Layout) -> Layout {
    kept.portraits = listed.portraits;
    kept.portraits_folder = listed.portraits_folder;
    kept.kits = listed.kits;
    let taken: BTreeSet<u8> = kept
        .players
        .iter()
        .flat_map(|(_, slots)| slots.iter().copied())
        .collect();
    for (folder, slots) in listed.players {
        if kept.players.iter().any(|(path, _)| *path == folder) {
            continue;
        }
        let free: Vec<u8> = slots
            .into_iter()
            .filter(|slot| !taken.contains(slot))
            .collect();
        if !free.is_empty() {
            kept.players.push((folder, free));
        }
    }
    kept
}

/// An export's layout as its listing gives it, before any finding dropped a part of it: each
/// player folder at the slots its roster file gives it, or, with no roster file, at the slot
/// its name claims; each kit folder at the slot its name claims; their pictures. Names are
/// read as validation reads them.
fn draft_layout(parsed: &ParsedAestheticsExport) -> Layout {
    let draft = &parsed.draft;
    let referee = draft.kind() == ExportKind::Referees;
    let in_range = |slot: u16| {
        u8::try_from(slot).ok().filter(|&slot| {
            if referee {
                RefSlot::new(slot).is_some()
            } else {
                PlayerSlot::new(slot).is_some()
            }
        })
    };
    let mut slots: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    match &parsed.raw_roster {
        Some(roster) => {
            for entry in &roster.entries {
                let (Some(slot), Some(name)) = (entry.slot.and_then(in_range), &entry.folder_name)
                else {
                    continue;
                };
                let named = |folder: &FolderDraft| fold_name(folder.path.name()) == fold_name(name);
                if let Some(index) = draft.players.iter().position(named) {
                    slots.entry(index).or_default().push(slot);
                }
            }
        }
        None => {
            for (index, folder) in draft.players.iter().enumerate() {
                if let Some(slot) = folder_slot(folder.path.name()) {
                    slots.entry(index).or_default().push(slot.get());
                }
            }
        }
    }
    let at_slots: Vec<(&FolderDraft, u8)> = slots
        .iter()
        .flat_map(|(index, slots)| {
            slots
                .iter()
                .map(move |slot| (&draft.players[*index], *slot))
        })
        .collect();
    // Two folders claiming one slot still draw one cell and still count it once: the count
    // is of the slots that have a portrait.
    let portraits = (!referee).then(|| {
        at_slots
            .iter()
            .filter(|(folder, slot)| draft_portrait(parsed, folder, *slot).is_some())
            .map(|(_, slot)| *slot)
            .collect::<BTreeSet<u8>>()
            .len()
    });
    let portrait_files = if referee {
        BTreeMap::new()
    } else {
        // As `resolved_layout`: the `Portraits/` files seed the tiles, the first claimant
        // of a slot kept as `draft_portrait`'s match keeps it, and each folder's own
        // portrait then takes its slot's tile.
        let mut files = BTreeMap::new();
        for file in &draft.portraits {
            if let Some(slot) = folder_slot(stem(file.path.name())) {
                files.entry(slot.get()).or_insert_with(|| file.clone());
            }
        }
        for (folder, slot) in &at_slots {
            if let Some(file) = draft_portrait(parsed, folder, *slot) {
                files.insert(*slot, file.clone());
            }
        }
        files
    };
    let kit_textures = if referee {
        BTreeMap::new()
    } else {
        draft
            .kits
            .iter()
            .filter_map(|kit| {
                let (head, _) = split_folder_name(kit.path.name());
                let main = kit_textures(kit)
                    .find(|file| stem(file.path.name()).eq_ignore_ascii_case("kit"))?;
                Some((KitSlot::parse(head)?, main.clone()))
            })
            .collect()
    };
    Layout {
        players: slots
            .into_iter()
            .map(|(index, slots)| (draft.players[index].path.clone(), slots))
            .collect(),
        kits: draft
            .kits
            .iter()
            .filter_map(|kit| {
                let (head, _) = split_folder_name(kit.path.name());
                Some((KitSlot::parse(head)?, kit.path.clone()))
            })
            .collect(),
        portraits,
        portraits_folder: draft
            .portraits
            .first()
            .and_then(|file| file.path.segments().next())
            .and_then(|folder| ScopePath::new(folder).ok()),
        referee,
        portrait_files,
        kit_textures,
        kit_menus: BTreeMap::new(),
    }
}

/// The file standing for `checked`'s export in its boxes: a referee export's marker
/// (`None` without one), since its logo reaches no output while the referees wear the
/// marker in game; a team export's main logo. Taken from the validated export when there
/// is one, else from the export's listing; `None` without either.
fn logo_file(checked: &CheckedSource, referee: bool) -> Option<FileDescriptor> {
    if let Some(resolved) = &checked.resolved {
        let export = &resolved.export;
        if referee {
            return export.root.referee_marker.clone();
        }
        return export.logo.as_ref().map(|logo| logo.main.file.clone());
    }
    let draft = &checked.parsed.as_ref()?.draft;
    if referee {
        return draft
            .root_files
            .iter()
            .find(|file| file.kind == FileKind::Texture && is_referee_marker(file.path.name()))
            .cloned();
    }
    draft
        .root_files
        .iter()
        .find(|file| {
            file.kind == FileKind::Texture
                && logo_parts(stem(file.path.name())).is_some_and(|(small, _)| !small)
        })
        .cloned()
}

/// What an export's top boxes show: its files as pictures, and the file standing for the
/// export (`logo_file`). A `.7z` export is never given one: reading a picture out of the
/// solid archive would decompress it whole.
struct Boxes {
    /// The export's folder, or its `.zip` file.
    export: PathBuf,
    /// The logo, or a referee export's marker.
    logo: Option<PictureFile>,
}

/// `file`, a file of the export `export`, as the picture a window reads. `export` is the
/// export's folder, or its `.zip` file; `path` is the file's `source`: an entry name for
/// a `.zip`, and the path on disk for a folder, which differs from the export's own under
/// a folder layer the listing flattened.
fn picture(export: &Path, file: &FileDescriptor) -> PictureFile {
    PictureFile {
        export: export.to_owned(),
        path: file.source.as_str().to_owned(),
    }
}

impl Boxes {
    /// A label's box: the logo.
    fn label(&self) -> TopBox {
        TopBox::Logo(self.logo.clone())
    }

    /// A player's box: his `portrait` and the logo.
    fn player(&self, portrait: Option<&FileDescriptor>) -> TopBox {
        TopBox::Player {
            portrait: portrait.map(|file| picture(&self.export, file)),
            logo: self.logo.clone(),
        }
    }

    /// A kit's box: its main `texture`, or nothing without one.
    fn kit(&self, texture: Option<&FileDescriptor>) -> TopBox {
        texture.map_or(TopBox::Empty, |file| {
            TopBox::Picture(picture(&self.export, file))
        })
    }

    /// The portraits cell's box: `portraits` in slot order, and the logo.
    fn portraits<'a>(&self, portraits: impl Iterator<Item = Option<&'a FileDescriptor>>) -> TopBox {
        TopBox::Portraits {
            portraits: portraits
                .map(|portrait| portrait.map(|file| picture(&self.export, file)))
                .collect(),
            logo: self.logo.clone(),
        }
    }
}

/// The portrait in the listing of the player at `slot`, in `folder`: a `portrait.*` file
/// directly in his folder, else a `Portraits/` file named for his slot.
fn draft_portrait<'a>(
    parsed: &'a ParsedAestheticsExport,
    folder: &'a FolderDraft,
    slot: u8,
) -> Option<&'a FileDescriptor> {
    let in_folder = folder.files.iter().find(|file| {
        file.path.parent().as_ref() == Some(&folder.path)
            && stem(file.path.name()).eq_ignore_ascii_case("portrait")
    });
    let in_portraits = || {
        parsed
            .draft
            .portraits
            .iter()
            .find(|file| folder_slot(stem(file.path.name())).map(PlayerSlot::get) == Some(slot))
    };
    in_folder.or_else(in_portraits)
}

/// Every file `draft`'s listing holds, whatever folder holds it: `Disk` finds a folder's
/// place on disk through their `source` paths.
fn listed_files(draft: &AestheticsExportDraft) -> impl Iterator<Item = &FileDescriptor> {
    draft
        .root_files
        .iter()
        .chain(&draft.stray_files)
        .chain(&draft.portraits)
        .chain(&draft.collars)
        .chain(&draft.common)
        .chain(draft.players.iter().flat_map(|folder| &folder.files))
        .chain(draft.faces.iter().flat_map(|folder| &folder.files))
        .chain(draft.boots.iter().flat_map(|folder| &folder.files))
        .chain(draft.gloves.iter().flat_map(|folder| &folder.files))
        .chain(draft.kits.iter().flat_map(|folder| &folder.files))
        .chain(draft.root_folders.iter().flat_map(|folder| &folder.files))
}

/// A file name without its extension.
fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// Where one finding or task lands.
pub(crate) enum Target {
    /// The cells of these player slots.
    Players(Vec<u8>),
    /// The portraits' cell.
    Portraits,
    /// This kit's cell.
    Kit(KitSlot),
    /// The team label.
    Label,
}

/// The cell a task or finding about `path`, a folder's or file's canonical path inside
/// the export, lands in: a player folder or a file in one (a portrait included) is every
/// slot that folder backs; a `Portraits/` file the portraits' cell; a kit folder or a
/// file in one that kit's cell; anything else (a shared folder, `Common/`, `Collars/`,
/// a root file, a player folder at no slot) the label.
pub(crate) fn target(path: &ScopePath, layout: &Layout) -> Target {
    if let Some((_, slots)) = layout
        .players
        .iter()
        .find(|(folder, _)| within(path, folder))
    {
        return Target::Players(slots.clone());
    }
    let in_portraits = path
        .segments()
        .next()
        .is_some_and(|folder| folder.eq_ignore_ascii_case("Portraits"));
    if in_portraits && layout.portraits.is_some() {
        return Target::Portraits;
    }
    match layout.kits.iter().find(|(_, folder)| within(path, folder)) {
        Some((slot, _)) => Target::Kit(*slot),
        None => Target::Label,
    }
}

/// The cell a finding about `scope` lands in: a folder's or file's as `target` places
/// its path, the label for the run, the export or a roster line.
pub(crate) fn scope_target(scope: &Scope, layout: &Layout) -> Target {
    match scope {
        Scope::Folder { path, .. } | Scope::File { path, .. } => target(path, layout),
        Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => Target::Label,
    }
}

/// Whether `path` is `folder` or inside it. Both are spelled as the export's listing spells
/// them, so their text is compared as it is.
fn within(path: &ScopePath, folder: &ScopePath) -> bool {
    path.as_str()
        .strip_prefix(folder.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A cell's two sizes: its files' bytes on disk, and their bytes in the game's video
/// memory — `None` when the deep pass did not run, so the second was never measured.
#[derive(Clone, Copy)]
struct Measures {
    /// The files' sizes on disk, summed.
    disk: u64,
    /// The files' VRAM sizes, summed: each file's size in the deep pass's map when it
    /// holds one, else its size on disk.
    vram: Option<u64>,
}

impl Measures {
    /// The sum of `files`' measures under the deep pass's per-file VRAM map `vram`
    /// (`None` when the pass did not run).
    fn of<'a>(
        files: impl Iterator<Item = &'a FileDescriptor>,
        vram: Option<&'a BTreeMap<ScopePath, u64>>,
    ) -> Measures {
        let mut disk = 0;
        let mut memory = 0;
        for file in files {
            disk += file.size;
            memory += vram.map_or(0, |map| map.get(&file.path).copied().unwrap_or(file.size));
        }
        Measures {
            disk,
            vram: vram.map(|_| memory),
        }
    }

    /// `self` and `other` summed; the VRAM sum is `None` when either side was not
    /// measured.
    fn plus(self, other: Measures) -> Measures {
        Measures {
            disk: self.disk + other.disk,
            vram: match (self.vram, other.vram) {
                (Some(a), Some(b)) => Some(a + b),
                _ => None,
            },
        }
    }
}

/// Each cell's sizes, read from the files' listed sizes at check time and the deep
/// pass's VRAM map: nothing is opened, a `.zip`'s or `.7z`'s entry table gives the
/// sizes too.
struct Sizes {
    /// A player folder's own files' bytes, plus, for a validated export, each shared
    /// folder its links name, each folder once, by the player folder's path.
    players: BTreeMap<ScopePath, Measures>,
    /// A kit folder's own files' bytes plus the `all/` textures it takes, by folder path.
    kits: BTreeMap<ScopePath, Measures>,
    /// The portraits cell's bytes: the row's portraits, the ones its layout holds;
    /// `None` on a row with no portraits cell.
    portraits: Option<Measures>,
    /// The label's bytes: every file the listing holds.
    label: Measures,
}

/// `parsed`'s export's cell sizes, `layout`'s cells the ones measured: a player folder's
/// own files in the draft plus, when `resolved` holds the validated export, the shared
/// folders his links name (a dropped export's links were never resolved, so its folders
/// measure their own files only); a kit folder's own files plus the `all/` textures its
/// `KitFolder::textures` takes as `Shared`; for the portraits cell, the portraits the layout
/// holds; for the label, every listed file. `vram`, the deep pass's per-file VRAM sizes
/// (`CheckedSource::vram`), is `None` when the pass did not run, and then every cell's VRAM
/// size is `None`.
fn sizes(
    parsed: &ParsedAestheticsExport,
    resolved: Option<&ResolvedAestheticsExport>,
    layout: Option<&Layout>,
    vram: Option<&BTreeMap<ScopePath, u64>>,
) -> Sizes {
    let draft = &parsed.draft;
    // Every folder's own files' bytes, by path: a player or kit folder's base, and the
    // shared folders a validated export's links resolve to are read from it too.
    let mut folders: BTreeMap<ScopePath, Measures> = BTreeMap::new();
    for folder in draft
        .players
        .iter()
        .chain(&draft.faces)
        .chain(&draft.boots)
        .chain(&draft.gloves)
        .chain(&draft.kits)
    {
        folders.insert(folder.path.clone(), Measures::of(folder.files.iter(), vram));
    }
    let mut players = BTreeMap::new();
    let mut kits = BTreeMap::new();
    if let Some(layout) = layout {
        for (folder, _) in &layout.players {
            if let Some(&own) = folders.get(folder) {
                players.insert(folder.clone(), own);
            }
        }
        for (_, folder) in &layout.kits {
            if let Some(&own) = folders.get(folder) {
                kits.insert(folder.clone(), own);
            }
        }
    }
    if let Some(resolved) = resolved {
        let export = &resolved.export;
        for player in &export.players {
            // A folder no slot of the roster names has no cell.
            let Some(entry) = players.get_mut(&player.path) else {
                continue;
            };
            for link in &player.links {
                if let Some(shared) = linked_folder(export, link)
                    && let Some(&shared) = folders.get(&shared.path)
                {
                    *entry = entry.plus(shared);
                }
            }
        }
        for kit in export.kits.kits.values() {
            // The empty kit a `Full` export is given has no cell.
            let Some(entry) = kits.get_mut(&kit.path) else {
                continue;
            };
            let shared = Measures::of(
                kit.textures
                    .iter()
                    .filter(|texture| texture.source == KitTextureSource::Shared)
                    .map(|texture| &texture.file),
                vram,
            );
            *entry = entry.plus(shared);
        }
    }
    Sizes {
        players,
        kits,
        portraits: layout.and_then(|layout| {
            layout
                .portraits
                .map(|_| Measures::of(layout.portrait_files.values(), vram))
        }),
        label: Measures::of(listed_files(draft), vram),
    }
}

/// The lines of an export laid out as `layout`, on `disk`, each cell holding the `messages`
/// that land in it, the rest going to `label`, and its pictures from `boxes` (`None`: no
/// pictures): one line of 23 player positions, the portraits and the kits, and on a referee
/// row a second line under it for the slots past 23.
fn lines(
    layout: &Layout,
    sizes: &Sizes,
    messages: Vec<Message>,
    disk: &Disk,
    boxes: Option<&Boxes>,
    blocked: bool,
    label: &mut Vec<Message>,
) -> Vec<Line> {
    let shallow = disk.shallow;
    let folders: BTreeMap<u8, &ScopePath> = layout
        .players
        .iter()
        .flat_map(|(folder, slots)| slots.iter().map(move |slot| (*slot, folder)))
        .collect();
    let mut players: BTreeMap<u8, Vec<Message>> = layout
        .players
        .iter()
        .flat_map(|(_, slots)| slots)
        .map(|slot| (*slot, Vec::new()))
        .collect();
    let mut kits: BTreeMap<KitSlot, Vec<Message>> = layout
        .kits
        .iter()
        .map(|(slot, _)| (*slot, Vec::new()))
        .collect();
    let mut portraits = Vec::new();
    for message in messages {
        match scope_target(&message.scope, layout) {
            Target::Players(slots) => {
                for slot in slots {
                    players.entry(slot).or_default().push(message.clone());
                }
            }
            Target::Portraits => portraits.push(message),
            Target::Kit(slot) => kits.entry(slot).or_default().push(message),
            Target::Label => label.push(message),
        }
    }
    let player_count = players.len();
    let mut player_line = |first: u8| -> Vec<Position> {
        (first..first + PLAYER_COLUMNS)
            .map(|slot| match players.remove(&slot) {
                Some(messages) => {
                    let folder = folders.get(&slot).copied();
                    let portrait = layout.portrait_files.get(&slot);
                    Position::Cell(Box::new(Cell {
                        top: boxes.map_or(TopBox::Empty, |boxes| boxes.player(portrait)),
                        size: folder
                            .and_then(|folder| sizes.players.get(folder))
                            .map(|size| CellSize {
                                kind: SizeKind::Player,
                                disk: size.disk,
                                vram: size.vram,
                            }),
                        ..disk.cell(format!("{slot:02}"), messages, blocked, folder)
                    }))
                }
                None => Position::Empty,
            })
            .collect()
    };
    let first_players = player_line(1);
    let portraits = match layout.portraits {
        Some(with_portrait) => {
            // With no `Portraits/`, each portrait is in its player's folder, and a finding
            // about one is on that player's cell: this cell has no folder.
            let folder = layout.portraits_folder.as_ref();
            Position::Cell(Box::new(Cell {
                width: Width::Wide,
                size: sizes.portraits.map(|size| CellSize {
                    kind: SizeKind::Portraits,
                    disk: size.disk,
                    vram: size.vram,
                }),
                place: folder.map_or_else(
                    || "Portraits in the player folders".to_owned(),
                    |folder| folder.as_str().to_owned(),
                ),
                open: disk.open(folder),
                top: boxes.map_or(TopBox::Empty, |boxes| {
                    let slots = 1..=PLAYER_COLUMNS;
                    boxes.portraits(slots.map(|slot| layout.portrait_files.get(&slot)))
                }),
                ..cell(
                    format!("{with_portrait}/{player_count}"),
                    portraits,
                    shallow,
                    blocked,
                )
            }))
        }
        None => Position::Empty,
    };
    let kit_folders: BTreeMap<KitSlot, &ScopePath> = layout
        .kits
        .iter()
        .map(|(slot, folder)| (*slot, folder))
        .collect();
    let kits = KIT_COLUMNS
        .iter()
        .map(|(slot, text)| match kits.remove(slot) {
            Some(messages) => {
                let folder = kit_folders.get(slot).copied();
                let texture = layout.kit_textures.get(slot);
                Position::Cell(Box::new(Cell {
                    kit_icon: layout.kit_menus.get(slot).map(|menu| KitIcon {
                        number: menu.icon,
                        colors: menu.colors.map(|[r, g, b]| Color32::from_rgb(r, g, b)),
                    }),
                    size: folder
                        .and_then(|folder| sizes.kits.get(folder))
                        .map(|size| CellSize {
                            kind: SizeKind::Kit,
                            disk: size.disk,
                            vram: size.vram,
                        }),
                    top: boxes.map_or(TopBox::Empty, |boxes| boxes.kit(texture)),
                    ..disk.cell((*text).to_owned(), messages, blocked, folder)
                }))
            }
            None => Position::Empty,
        })
        .collect();
    let mut lines = vec![Line {
        name: None,
        groups: vec![first_players, vec![portraits], kits],
    }];
    if layout.referee {
        lines.push(Line {
            name: None,
            groups: vec![
                player_line(PLAYER_COLUMNS + 1),
                vec![Position::Empty],
                vec![Position::Empty; KIT_COLUMNS.len()],
            ],
        });
    }
    lines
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

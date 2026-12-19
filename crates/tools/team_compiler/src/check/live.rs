//! The window's grid check: `check`'s own validation, run on a thread of its own, its outcome
//! turned there into the rows the grid paints, one per export. Each finding goes to the cell
//! of what it is about: a player's, the portraits', a kit's, or the team label's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use aesthetics_export::{
    AestheticsExportDraft, ExportKind, FileDescriptor, FileKind, FolderDraft, KitTextureSource,
    ParsedAestheticsExport, PlayerSlot, RefSlot, ResolvedAestheticsExport, ValidatedRoster,
    folder_slot, is_referee_marker, kit_textures, logo_parts, split_folder_name,
};
use egui::Color32;
use export_grid::{
    Cell, CellSize, CellState, IdCell, KitIcon, Line, Open, Outline, PictureFile, Position, Row,
    RowBody, RowMessage, SizeKind, Tone, TopBox, Width,
};
use kit_config::KitSlot;
use studio_core::{Disposition, LogLine, Message, Scope, Severity, ToolContext};
use teams_list::{TeamName, TeamsList};
use vtree::{ScopePath, fold_name};

use crate::check::validate;
use crate::cli;
use crate::compile;
use crate::id_cell::unknown_team_tooltip;
use crate::messages::{Code, tool_message};
use crate::plan::roles::linked_folder;
use crate::reader::{self, SourceKind};
use crate::validation::{CheckedSource, KitMenu};

/// What a check's thread hands back: the rows, their `Layout`s by row key (where a run's
/// tasks and findings land), the run-scoped findings, whether a CPK the run installs cannot
/// be written for want of rights, the teams list the check read and the file it read it
/// from, or the text of the refusal's `Error - ` line.
type Outcome = Result<
    (
        Vec<Row>,
        BTreeMap<String, Layout>,
        Vec<Message>,
        bool,
        TeamsList,
        Option<PathBuf>,
    ),
    String,
>;

/// What `LiveCheck::poll` found.
#[derive(Debug, PartialEq)]
pub(crate) enum Polled {
    /// No check ended since the last poll.
    Nothing,
    /// A check ended: its rows replaced the grid's, and its run-scoped findings
    /// ([`LiveCheck::list_findings`]) and download refusal ([`LiveCheck::download_refused`])
    /// the last check's.
    Rows,
    /// A check ended refused: the text of its `Error - ` line, for the log.
    Refused(String),
}

/// The grid's check: the rows of the last check that ended, its run-scoped findings and
/// its download refusal, and the check in flight.
#[derive(Default)]
pub(crate) struct LiveCheck {
    rows: Vec<Row>,
    /// Each row's `Layout` by row key, from the same check as `rows`: where a run's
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
    /// The teams list `rows`' check read; `None` before a check has ended.
    teams_list: Option<TeamsList>,
    /// The file `rows`' check read `teams_list` from; `None` before a check has ended,
    /// or for a relative `teams_list_path` with no data folder to resolve it in.
    teams_list_file: Option<PathBuf>,
    running: Option<JoinHandle<Outcome>>,
    /// A check was asked for while one ran: it starts once that one ends, and the ended
    /// one's outcome is dropped, since it may predate what made the caller ask.
    again: bool,
    started: bool,
}

impl LiveCheck {
    /// Starts a check on a thread of its own, or, while one runs, asks for another once it
    /// ends.
    pub(crate) fn start(&mut self, ctx: &ToolContext) {
        self.started = true;
        if self.running.is_some() {
            self.again = true;
            return;
        }
        let ctx = ctx.clone();
        self.running = Some(std::thread::spawn(move || check_rows(&ctx)));
    }

    /// Takes the check's outcome once its thread has ended: its rows replace the grid's, or
    /// the grid keeps its rows and the refusal is returned for the log. The outcome is
    /// dropped instead when another check was asked for while it ran — it may predate what
    /// made the caller ask — and the asked-for check starts. Returns at once while the
    /// check runs.
    pub(crate) fn poll(&mut self, ctx: &ToolContext) -> Polled {
        let Some(running) = self.running.take_if(|running| running.is_finished()) else {
            return Polled::Nothing;
        };
        let outcome = running.join();
        if std::mem::take(&mut self.again) {
            self.start(ctx);
            return Polled::Nothing;
        }
        match outcome {
            Ok(Ok((rows, layouts, list, download_refused, teams_list, teams_list_file))) => {
                // Replaced together: a list older than the rows would gate Compile on a
                // `DpFileList.bin` that may have changed since, and a file older than
                // the list would take an ID write to a list the check never read.
                self.rows = rows;
                self.layouts = layouts;
                self.list = list;
                self.download_refused = download_refused;
                self.teams_list = Some(teams_list);
                self.teams_list_file = teams_list_file;
                self.rows_version += 1;
                Polled::Rows
            }
            Ok(Err(error)) => Polled::Refused(error),
            Err(_) => Polled::Refused("the grid's check stopped because it crashed".to_owned()),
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

    /// Each row's layout by row key, from the same check as `rows`.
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
        self.teams_list.as_ref()
    }

    /// The file the last check that ended read its teams list from; `None` before one
    /// has, or for a relative `teams_list_path` with no data folder to resolve it in.
    pub(crate) fn teams_list_file(&self) -> Option<&Path> {
        self.teams_list_file.as_deref()
    }
}

/// The check a thread runs: `check` with no arguments, its preflight included, each export's
/// outcome made a row, and the findings about the run rather than one export (the
/// `.upgrading` staging folders' and the validate pass's, as `check` reports them, then the
/// `DpFileList.bin` ones a normal compile's preflight would report) with the download
/// folder's writability verdict beside them.
fn check_rows(ctx: &ToolContext) -> Outcome {
    let inputs = cli::check_inputs(ctx).map_err(|error| error.to_string())?;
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
    let pass = validate(&inputs, discovery.sources).map_err(|error| format!("{error:#}"))?;
    list.extend(pass.run_messages);
    let mut rows = Vec::new();
    let mut layouts = BTreeMap::new();
    for checked in pass.sources {
        let (row, layout) = export_row(checked, &inputs.teams_list);
        if let Some(layout) = layout {
            layouts.insert(row.key.clone(), layout);
        }
        rows.push(row);
    }
    let (compile_list, download_refused) =
        compile::list_findings(&inputs, referees, ctx.paths().data_dir.as_deref());
    list.extend(compile_list);
    // The file the list was read from, as `load_teams_list` resolves it: an ID the
    // grid writes goes back to this file, whatever the setting says by then.
    let teams_list_file = cli::teams_list_path(
        &inputs.settings.teams_list_path,
        ctx.paths().data_dir.as_deref(),
    );
    Ok((
        rows,
        layouts,
        list,
        download_refused,
        inputs.teams_list,
        teams_list_file,
    ))
}

/// The message a row shows in place of its cells when `message` is one of the two that leave
/// it none, and its colour: an export whose name says neither `Full` nor `Midcup`, and one in
/// the old layout, which only the Export upgrader reads.
fn row_message(message: &Message) -> Option<(Tone, &'static str)> {
    match message.code.code.as_ref() {
        "export_tag_missing" => Some((Tone::Warning, "Full or Midcup?")),
        "export_layout_old" => Some((Tone::Error, "Old export format")),
        _ => None,
    }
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

/// `checked`'s row, its team's ID read from `teams_list`; a team the list lacks gets an ID
/// cell the member types its ID into. Its label is the export's `/xx/`
/// team name, or its display name (the folder's name, or the archive's without its
/// extension) when that starts with no team name. An export
/// set aside before its files were listed (disabled, an archive that cannot be read) shows
/// its label alone. The row is keyed by the export's folder or archive name. Its log lines,
/// which the label's Copy messages copies, are its findings as the log shows them, headed by
/// the label, when one is a Warning or worse, and none otherwise: every export the check
/// identifies carries an Info, and a clean export has nothing to send its member. Also
/// gives the row's `Layout`, `None` for a row with no cells — one showing a message in
/// place of them, or its label alone: where a run's tasks and findings land.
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
    // An export set aside before its files were listed shows no box: nothing is known of
    // it. Nor does a `.7z`: reading a picture out of the solid archive decompresses it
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
    let message = checked.messages.iter().find_map(row_message);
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
    // The sizes the Sizes colouring paints: measured from the listing's own sizes, so a
    // row showing a message in place of its cells still has its label's.
    let sizes = checked.parsed.as_ref().map(|parsed| {
        sizes(
            parsed,
            checked.resolved.as_ref(),
            layout.as_ref(),
            checked.vram.as_ref(),
        )
    });
    let blocked = checked.resolved.is_none();
    let mut label = Vec::new();
    let body = match (message, layout.as_ref()) {
        (Some((tone, text)), _) => {
            label = checked.messages;
            RowBody::Messages(vec![RowMessage {
                text: text.to_owned(),
                tone,
                buttons: Vec::new(),
            }])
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

    /// No files' measures: zero on disk, and zero in video memory when it was measured.
    fn zero(vram: Option<&BTreeMap<ScopePath, u64>>) -> Measures {
        Measures {
            disk: 0,
            vram: vram.map(|_| 0),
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
    /// The portraits cell's bytes: the files the compile packs; `None` on a row with no
    /// portraits cell.
    portraits: Option<Measures>,
    /// The label's bytes: every file the listing holds.
    label: Measures,
}

/// `parsed`'s export's cell sizes, `layout`'s cells the ones measured: a player folder's
/// own files in the draft plus, when `resolved` holds the validated export, the shared
/// folders his links name (a dropped export's links were never resolved, so its folders
/// measure their own files only); a kit folder's own files plus the `all/` textures its
/// `KitFolder::textures` takes as `Shared`; the portraits cell's packed files; the label's
/// every listed file. `vram`, the deep pass's per-file VRAM sizes (`CheckedSource::vram`),
/// is `None` when the pass did not run, and then every cell's VRAM size is `None`.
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
            players.insert(
                folder.clone(),
                folders
                    .get(folder)
                    .copied()
                    .unwrap_or_else(|| Measures::zero(vram)),
            );
        }
        for (_, folder) in &layout.kits {
            kits.insert(
                folder.clone(),
                folders
                    .get(folder)
                    .copied()
                    .unwrap_or_else(|| Measures::zero(vram)),
            );
        }
    }
    if let Some(resolved) = resolved {
        let export = &resolved.export;
        for player in &export.players {
            let mut total = folders
                .get(&player.path)
                .copied()
                .unwrap_or_else(|| Measures::zero(vram));
            let mut linked = BTreeSet::new();
            for link in &player.links {
                if let Some(shared) = linked_folder(export, link)
                    && linked.insert(shared.path.clone())
                {
                    total = total.plus(Measures::of(shared.files.iter(), vram));
                }
            }
            players.insert(player.path.clone(), total);
        }
        for kit in export.kits.kits.values() {
            let shared = Measures::of(
                kit.textures
                    .iter()
                    .filter(|texture| texture.source == KitTextureSource::Shared)
                    .map(|texture| &texture.file),
                vram,
            );
            let entry = kits
                .entry(kit.path.clone())
                .or_insert_with(|| Measures::zero(vram));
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
    pub(crate) fn in_flight(until: crossbeam_channel::Receiver<()>, rows: Vec<Row>) -> LiveCheck {
        let running = std::thread::spawn(move || {
            until
                .recv()
                .map_err(|_| "the test dropped its check".to_owned())?;
            let teams_list =
                TeamsList::parse("ID\tName\n").expect("a header alone is a teams list");
            Ok((rows, BTreeMap::new(), Vec::new(), false, teams_list, None))
        });
        LiveCheck {
            rows: Vec::new(),
            layouts: BTreeMap::new(),
            rows_version: 0,
            list: Vec::new(),
            download_refused: false,
            teams_list: None,
            teams_list_file: None,
            running: Some(running),
            again: false,
            started: true,
        }
    }

    /// Whether the check in flight has ended, its outcome not taken yet.
    pub(crate) fn has_ended(&self) -> bool {
        self.running.as_ref().is_some_and(JoinHandle::is_finished)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as StdBTreeSet;

    use aesthetics_export::test_exports::{Requirement, TestExport};
    use aesthetics_export::{ValidationContext, parse_listing, team_name};
    use crossbeam_channel::unbounded;
    use export_grid::{Cell, CellState, RowBody};
    use pes_version::PesVersion;
    use studio_core::{ExportId, MessageCode};

    use super::*;
    use crate::reader::ExportSource;
    use crate::testing::{poll_until_done, sandbox, tool_context};

    /// A row the ended check's outcome holds.
    fn stale_row() -> Row {
        Row {
            key: "co Midcup Map".to_owned(),
            label: Cell::new("/co/", CellState::FullOk),
            id: None,
            body: RowBody::Lines(Vec::new()),
            log_lines: Vec::new(),
        }
    }

    // A check asked for while one ran starts once it ends, and the ended one's outcome is
    // dropped: it may predate what made the caller ask (an upgrade run, whose own drained
    // findings set the button's state from the newer list).
    #[test]
    fn a_check_ended_while_another_was_asked_for_drops_its_outcome() {
        let temp = sandbox("live_check_stale");
        let ctx = tool_context(temp.path(), "");
        let (release, until) = unbounded();
        let mut check = LiveCheck::in_flight(until, vec![stale_row()]);
        check.start(&ctx);
        release.send(()).unwrap();
        poll_until_done(|| !check.has_ended());

        assert_eq!(check.poll(&ctx), Polled::Nothing);
        assert!(
            check.rows().is_empty(),
            "the ended check's rows are dropped"
        );
        assert!(check.is_running(), "the asked-for check is running");
    }

    /// The cell of `lines`' first line showing `text`, panicking when there is none.
    fn cell_of<'a>(lines: &'a [Line], text: &str) -> &'a Cell {
        lines[0]
            .groups
            .iter()
            .flatten()
            .find_map(|position| match position {
                Position::Cell(cell) if cell.text == text => Some(cell.as_ref()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no cell {text:?}"))
    }

    /// The row of the sizes tests' export, checked with the deep pass's VRAM map `vram`.
    fn sizes_row(vram: Option<BTreeMap<ScopePath, u64>>) -> Row {
        let (checked, teams) = sizes_checked(vram);
        export_row(checked, &teams).0
    }

    /// The sizes tests' export and its teams list, the export checked with the deep pass's
    /// VRAM map `vram`: two players linking one Boots folder, the second through two link
    /// files and with a portrait of his own, the first's portrait in `Portraits/`, and a kit
    /// taking the `all/` textures.
    fn sizes_checked(vram: Option<BTreeMap<ScopePath, u64>>) -> (CheckedSource, TeamsList) {
        let mb = 1_048_576;
        let export = TestExport::new("a Midcup Sizes", PesVersion::Pes21)
            .without(Requirement::Portraits)
            .sized("Portraits/01.png", 1000)
            .sized("Players/01 - A/face.dds", 10 * mb)
            .sized("Players/01 - A/Crocs.boots", 10)
            .sized("Boots/Crocs/boots.dds", 15 * mb)
            .sized("Players/02 - B/face.dds", 5 * mb)
            .sized("Players/02 - B/portrait.png", 500)
            .sized("Players/02 - B/Crocs.boots", 10)
            .sized("Players/02 - B/inner/Crocs.boots", 10)
            .sized("Kits/p1/kit.dds", 2 * mb)
            .sized("Kits/p1/config.toml", 100)
            .sized("Kits/all/kit_mask.dds", 3 * mb)
            .sized("Kits/all/kit_nrm.dds", mb)
            .sized("Kits/all/kit_spec.dds", mb)
            .sized("Kits/all/kit_srm.dds", mb)
            .sized("Kits/all/kit_back.dds", mb);
        checked_source(&export, vram, true)
    }

    /// `export` checked as the sizes tests' export is, the deep pass's VRAM map `vram`:
    /// parsed, validated against Pes 21 and resolved against the tests' teams list, as far
    /// as it gets — an export the grammar or the list refuses resolves to `None`, unless
    /// `must_resolve`, which unwraps the validation and the identity resolution so a
    /// fixture that stops resolving fails the test that built it.
    fn checked_source(
        export: &TestExport,
        vram: Option<BTreeMap<ScopePath, u64>>,
        must_resolve: bool,
    ) -> (CheckedSource, TeamsList) {
        let (listing, metadata) = export.listing();
        let parsed = parse_listing(listing, metadata).unwrap();
        let (listing, metadata) = export.listing();
        let report = parse_listing(listing, metadata)
            .unwrap()
            .validate(&ValidationContext {
                version: PesVersion::Pes21,
                strict_file_type_check: true,
                pass_through: false,
                installed_common_textures: StdBTreeSet::new(),
                installed_portrait_slots: None,
            });
        let teams = TeamsList::parse("ID\tName\n702\t/a/\n").unwrap();
        let resolved = if must_resolve {
            Some(report.validated.unwrap().resolve_identity(&teams).unwrap())
        } else {
            report
                .validated
                .and_then(|validated| validated.resolve_identity(&teams).ok())
        };
        let checked = CheckedSource {
            source: ExportSource {
                export_id: ExportId(0),
                path: export.name().into(),
                kind: SourceKind::Folder,
                file_name: export.name().to_owned(),
                display_name: export.name().to_owned(),
                team_name: team_name(export.name()),
            },
            messages: Vec::new(),
            resolved,
            parsed: Some(parsed),
            team_colors: None,
            kit_menus: BTreeMap::new(),
            notes: None,
            hand_weighted: BTreeSet::new(),
            metal_models: BTreeSet::new(),
            settings: BTreeMap::new(),
            settings_refused: BTreeSet::new(),
            vram,
            revision: None,
            content: None,
        };
        (checked, teams)
    }

    // The sizes the check measures: a player's own folder files plus the shared folders
    // his links name (each once, however many link files name it), a kit's own files plus
    // the `all/` textures it takes, the label's every listed file.
    #[test]
    fn a_rows_cells_carry_their_disk_sizes() {
        let mb = 1_048_576;
        let row = sizes_row(None);
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        // 10 MB own plus the 15 MB Boots/Crocs his link names.
        assert_eq!(
            cell_of(lines, "01").size.map(|size| size.disk),
            Some(25 * mb + 10)
        );
        // Two link files naming Boots/Crocs still add it once: 5 MB own plus 15 MB.
        assert_eq!(
            cell_of(lines, "02").size.map(|size| size.disk),
            Some(20 * mb + 520)
        );
        // The kit's own files plus the all/ textures it takes as Shared.
        assert_eq!(
            cell_of(lines, "K1").size.map(|size| size.disk),
            Some(9 * mb + 100)
        );
        let Position::Cell(portraits) = &lines[0].groups[1][0] else {
            panic!("the row has a portraits cell")
        };
        // The file in `Portraits/` plus 02's own.
        assert_eq!(portraits.size.map(|size| size.disk), Some(1500));
        // The label measures every file the listing holds.
        assert_eq!(row.label.size.map(|size| size.disk), Some(39 * mb + 1630));
    }

    // An export the structure pass refused has no resolved links: each cell still has the size
    // of its own folder's files.
    #[test]
    fn a_refused_exports_cells_carry_their_own_folders_sizes() {
        let mb = 1_048_576;
        let (mut checked, teams) = sizes_checked(None);
        checked.resolved = None;
        let row = export_row(checked, &teams).0;
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        for (text, size) in [
            ("01", 10 * mb + 10),
            ("02", 5 * mb + 520),
            ("K1", 2 * mb + 100),
        ] {
            let cell = cell_of(lines, text);
            assert_eq!(cell.size.map(|size| size.disk), Some(size), "{text}");
        }
    }

    // Each cell's VRAM size sums the same files its disk size sums: a file the
    // deep pass measured takes its map size, any other its size on disk; no map
    // (the deep pass did not run) leaves every cell's VRAM size `None`.
    #[test]
    fn a_rows_cells_carry_their_vram_sizes() {
        let mb = 1_048_576;
        let mut vram = BTreeMap::new();
        vram.insert(ScopePath::new("Players/01 - A/face.dds").unwrap(), 100);
        vram.insert(ScopePath::new("Boots/Crocs/boots.dds").unwrap(), 200);
        vram.insert(ScopePath::new("Kits/all/kit_mask.dds").unwrap(), 50);
        vram.insert(ScopePath::new("Portraits/01.png").unwrap(), 300);
        let row = sizes_row(Some(vram));
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        let vram_of = |lines: &[Line], text: &str| {
            cell_of(lines, text)
                .size
                .and_then(|size| size.bytes(export_grid::Unit::Vram))
        };
        // 100 own texture + 200 linked Boots + the 10-byte link file on disk.
        assert_eq!(vram_of(lines, "01"), Some(310));
        // 02's own files on disk; the shared Boots folder his link names adds
        // its texture at the map's 200 once, the two link files on disk.
        assert_eq!(vram_of(lines, "02"), Some(5 * mb + 720));
        // The kit's own files on disk plus the measured all/ texture.
        assert_eq!(vram_of(lines, "K1"), Some(6 * mb + 150));
        let Position::Cell(portraits) = &lines[0].groups[1][0] else {
            panic!("the row has a portraits cell")
        };
        // The measured file in `Portraits/` plus 02's own on disk.
        assert_eq!(
            portraits
                .size
                .and_then(|size| size.bytes(export_grid::Unit::Vram)),
            Some(800)
        );
        // The label sums the map's sizes where it has them, disk for the rest.
        assert_eq!(
            row.label
                .size
                .and_then(|size| size.bytes(export_grid::Unit::Vram)),
            Some(11 * mb + 1280)
        );

        // The deep pass did not run: no cell and not the label has a VRAM size.
        let row = sizes_row(None);
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        for position in lines.iter().flat_map(|line| line.groups.iter().flatten()) {
            let Position::Cell(cell) = position else {
                continue;
            };
            if let Some(size) = cell.size {
                assert_eq!(size.vram, None, "{}", cell.text);
            }
        }
        assert_eq!(row.label.size.and_then(|size| size.vram), None);
    }

    // A kit folder the export lists but leaves empty — a placeholder kit — still draws its
    // cell, and the cell opens that folder: a member double-clicking K1 lands in
    // `Kits/p1`, not back at the export's root.
    #[test]
    fn an_empty_kit_folder_s_cell_opens_that_folder() {
        let export = TestExport::new("a Midcup Empty Kit", PesVersion::Pes21)
            .folder("Kits/p1")
            .sized("Players/03 - A/face.dds", 100);
        let (checked, teams) = checked_source(&export, None, false);
        let row = export_row(checked, &teams).0;
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        let cell = cell_of(lines, "K1");
        assert_eq!(
            cell.open,
            Some(Open::Folder(
                Path::new("a Midcup Empty Kit").join("Kits").join("p1")
            )),
            "K1 opens its own folder"
        );
    }

    // A finding about a file under `PORTRAITS/` — the folder named in capitals — lands on
    // the portraits cell, as one under `Portraits/` does: a member reading the cell sees
    // it either way.
    #[test]
    fn a_finding_in_a_portraits_folder_named_in_capitals_lands_on_the_portraits_cell() {
        let export = TestExport::new("a Midcup Portraits", PesVersion::Pes21)
            .sized("PORTRAITS/05.dds", 100)
            .sized("Players/05 - A/face.dds", 100);
        let (mut checked, teams) = checked_source(&export, None, true);
        checked.messages.push(Message {
            code: MessageCode {
                tool_id: crate::messages::TOOL_ID,
                code: std::borrow::Cow::Borrowed("portraits_capital_finding"),
            },
            severity: Severity::Warning,
            disposition: Disposition::Keep,
            scope: Scope::File {
                export_id: ExportId(0),
                path: ScopePath::new("PORTRAITS/05.dds").unwrap(),
            },
            context: Vec::new(),
        });
        let row = export_row(checked, &teams).0;
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        let Position::Cell(portraits) = &lines[0].groups[1][0] else {
            panic!("the row has a portraits cell")
        };
        let landed = |messages: &[Message]| {
            messages
                .iter()
                .any(|message| message.code.code == "portraits_capital_finding")
        };
        assert!(landed(&portraits.messages), "the portraits cell holds it");
        assert!(!landed(&row.label.messages), "the label does not");
    }
}

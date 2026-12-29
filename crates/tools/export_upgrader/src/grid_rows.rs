//! The window's read of each listed export: the read `upgrade` makes up to
//! the write, turned into the export grid's rows, one per export: its label,
//! then a team's Face, Boots and Gloves lines and its Full or Midcup choice, or
//! a referee export's two lines. An export that cannot be read, or whose upgraded
//! folder already exists or is another export's too, has one message line in place
//! of them, with the button that resolves it when there is one.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use aesthetics_export::{DEFAULT_KIT_ICON, ExportCoverage, read_colors_txt, team_name};
use egui::Color32;
use export_grid::{
    Cell, CellKey, CellState, GridButton, KitIcon, Line, Open, Outline, Position, Row, RowBody,
    RowChoice, RowMessage, TextSize, Tone, Width,
};
use kit_config::KitSlot;
use pes_savefile::EditFile;
use studio_core::{CatalogRow, CliError, LogLine, Message, Scope, Severity};
use teams_list::TeamName;

use crate::ahead::read_ahead;
use crate::cli::{Coverage, UpgradeArgs};
use crate::kits;
use crate::messages;
use crate::naming::{TagSource, flagged_coverage, guessed_coverage, source_text};
use crate::note;
use crate::players::{ItemKind, WornFolder};
use crate::source::{self, OldExport};
use crate::staging::PlannedWrite;
use crate::upgrade::{self, ExportRead, ReadOutcome, TeamNotInSave};

pub(crate) use map::map_of;

mod map;
mod referee;

/// An export of `old_exports`, and what the member picked for it.
pub(crate) struct ListedExport {
    /// The export's folder or archive.
    pub(crate) path: PathBuf,
    /// The coverage picked in its row's combo; `None` while the name's guess
    /// stands.
    pub(crate) pick: Option<Coverage>,
}

/// One export's grid row, and what its read says of the export's upgrade.
pub(crate) struct ReadRow {
    /// The export's row.
    pub(crate) row: Row,
    /// Whether the export's read ended `ReadOutcome::Read` with no finding that
    /// stops the export ([`upgrade::stops_export`]).
    pub(crate) ready: bool,
    /// The export's team when the save does not hold it, which refused the
    /// read.
    pub(crate) missing: Option<TeamName>,
    /// The folder the export's upgrade writes, when the read ended
    /// `ReadOutcome::Read`. The run refuses the export when it exists by then.
    pub(crate) output: Option<PathBuf>,
}

/// The button that opens the picker for another save: the arguments row's, and
/// the one on the row of an export whose team the save does not hold.
pub(crate) const BROWSE: &str = "Browse…";

/// The button on the row of an export already in the UTW format: it moves the
/// export into the exports folder.
pub(crate) const MOVE_TO_EXPORTS: &str = "Move to exports";

/// The button on the row of an export whose upgraded folder already exists: it
/// opens that folder.
pub(crate) const OPEN_EXISTING: &str = "Open the existing folder";

/// What a row's combo or button says while its row is read or a run goes,
/// which greys it.
const WAITS: &str = "Available once the read or the upgrade ends";

/// `row`'s findings as the log shows them — [`export_grid::row_log_lines`],
/// plus the one `Error - ` line a message row with no finding gets, a refused
/// read's, an [`existing_row`] or a [`skipped_row`] (its message line's text,
/// acting for the label; a stopped read's finding already sits on the label, so it gets that
/// finding's line alone) — each line with the cell it acts for, and `row`'s
/// `log_lines` filled from them ([`export_grid::lines_to_send`]).
pub(crate) fn row_lines(row: &mut Row) -> (Vec<LogLine>, Vec<CellKey>) {
    let (mut lines, mut cells) = export_grid::row_log_lines(row);
    if lines.is_empty()
        && let RowBody::Messages(messages) = &row.body
        && let Some(message) = messages.first()
    {
        lines.push(LogLine {
            severity: Severity::Error,
            code: None,
            head: format!("{} - {} - ", Severity::Error.name(), row.label.text),
            body: message.text.clone(),
            link: None,
        });
        cells.push(CellKey {
            row: row.key.clone(),
            place: export_grid::Place::Label,
        });
    }
    row.log_lines = export_grid::lines_to_send(&lines);
    (lines, cells)
}

/// Reads each of `exports` as the upgrade reads it up to the write and returns
/// their rows. `output` is the folder the run writes into, `-o`'s. A referee
/// export is read with no save, a team export with its pick's `--coverage` and
/// what `save_text` says:
/// - a path: the save there, loaded once for the whole read;
/// - an empty text: nothing to read it with, so it is left unread;
/// - `None`: no save, `--loose`.
pub(crate) fn read_rows(
    exports: Vec<ListedExport>,
    save_text: Option<String>,
    output: PathBuf,
) -> Vec<ReadRow> {
    let catalog = messages::catalog();
    let save_text = save_text.as_deref();
    let save = load_save(save_text);
    let mut rows = Vec::with_capacity(exports.len());
    read_ahead(
        &exports,
        |export| read_row(export, save_text, &output, &save, &catalog),
        |_, row| {
            rows.push(row);
            ControlFlow::Continue(())
        },
    );
    rows
}

/// The rows an empty grid shows until a read ends: each export's label, not
/// read yet, and a team export's choice.
pub(crate) fn listing_rows(exports: &[ListedExport]) -> Vec<ReadRow> {
    exports
        .iter()
        .map(|ListedExport { path, pick }| {
            let name = source::source_name(path);
            let choice = row_choice(&name, *pick);
            unread_row(key_of(path), label_text(&name), path, choice)
        })
        .collect()
}

/// The options of a team export's choice.
const OPTIONS: [&str; 2] = ["Full", "Midcup"];
/// The coverage each of `OPTIONS` picks, in the same order.
const COVERAGES: [Coverage; 2] = [Coverage::Full, Coverage::Midcup];

/// `coverage`'s place in `OPTIONS`.
fn option_of(coverage: ExportCoverage) -> usize {
    match coverage {
        ExportCoverage::Full => 0,
        ExportCoverage::Midcup => 1,
    }
}

/// The `--coverage` the export named `name` takes once `option` is picked in
/// its choice; `None` when the name gives that one by itself.
pub(crate) fn pick_of(name: &str, option: usize) -> Option<Coverage> {
    let (guess, _) = guessed_coverage(name);
    (option != option_of(guess)).then_some(COVERAGES[option])
}

/// The Full or Midcup choice of the export named `name`: it shows `pick`, or
/// the name's guess without one, and its tooltip says what the name says. It
/// is held when the name carries the tag, which `--coverage` cannot change.
/// `None` for a referee export, whose name takes no tag.
fn row_choice(name: &str, pick: Option<Coverage>) -> Option<RowChoice> {
    if upgrade::is_referee_export(name) {
        return None;
    }
    let (guess, source) = guessed_coverage(name);
    let held = source == TagSource::Name;
    let tooltip = if held {
        let tag = guess.as_str();
        format!("The old name already says {tag}. To change it, rename the old export.")
    } else {
        let start = match source_text(name, source) {
            Some(text) => format!("The old name says \"{text}\", so it starts as Midcup."),
            None => {
                "The old name does not say Midcup or Additions, so it starts as Full.".to_owned()
            }
        };
        format!("Full is everything the team has. Midcup only adds to what is installed.\n{start}")
    };
    Some(RowChoice {
        options: &OPTIONS,
        picked: option_of(pick.map_or(guess, flagged_coverage)),
        tooltip,
        held,
        waits: WAITS,
    })
}

/// `rows` with each export the run has passed painted by its outcome: a
/// written export's cells and label turn Done, DoneWithWarnings where a
/// Warning stood, but for the left-out cell, which keeps the read's state;
/// one not written keeps an Error-outlined cell as read and blocks the rest,
/// its label DoneWithErrors. Each of these cells keeps its look while the next
/// read runs. Rows the run has not reached,
/// message rows and unread rows stay as `rows` has them.
pub(crate) fn with_outcomes(rows: &[Row], keys: &[String], outcomes: &[bool]) -> Vec<Row> {
    rows.iter()
        .map(|row| {
            let Some(index) = keys.iter().position(|key| key == &row.key) else {
                return row.clone();
            };
            let Some(&written) = outcomes.get(index) else {
                return row.clone();
            };
            let mut row = row.clone();
            if row.label.state == CellState::Unchecked {
                return row;
            }
            let RowBody::Lines(lines) = &mut row.body else {
                return row;
            };
            let cells = lines
                .iter_mut()
                .flat_map(|line| line.groups.iter_mut())
                .flat_map(|group| group.iter_mut())
                .filter_map(|position| match position {
                    Position::Cell(cell) => Some(cell),
                    Position::Empty | Position::EmptyWide => None,
                });
            let mut warned = row.label.outline == Some(Outline::Warning);
            for cell in cells {
                cell.from_run = true;
                let warning = cell.outline == Some(Outline::Warning);
                if written {
                    warned |= warning;
                    if cell.to.as_deref() == Some(LEFT_OUT_TO) {
                        continue;
                    }
                    cell.state = if warning {
                        CellState::DoneWithWarnings
                    } else {
                        CellState::Done
                    };
                    cell.outline = None;
                } else if cell.outline != Some(Outline::Error) {
                    cell.state = CellState::Blocked;
                }
            }
            row.label.state = match (written, warned) {
                (false, _) => CellState::DoneWithErrors,
                (true, true) => CellState::DoneWithWarnings,
                (true, false) => CellState::Done,
            };
            row.label.outline = None;
            row
        })
        .collect()
}

/// The save `save_text` names, loaded once for the whole read; `None` when it
/// names none: an empty text, or no text at all.
fn load_save(save_text: Option<&str>) -> Result<Option<EditFile>, CliError> {
    let path = save_text.filter(|text| !text.is_empty()).map(Path::new);
    path.map(upgrade::load_savefile).transpose()
}

/// One export's row: read, its message when it cannot be, or its label and
/// choice alone when it is a team export and `save_text` is empty.
fn read_row(
    export: &ListedExport,
    save_text: Option<&str>,
    output: &Path,
    save: &Result<Option<EditFile>, CliError>,
    catalog: &[CatalogRow],
) -> ReadRow {
    let path = export.path.as_path();
    let name = source::source_name(path);
    let label = label_text(&name);
    let key = key_of(path);
    let choice = row_choice(&name, export.pick);
    let referee = upgrade::is_referee_export(&name);
    if !referee && save_text == Some("") {
        return unread_row(key, label, path, choice);
    }
    let args = UpgradeArgs {
        exports: Vec::new(),
        all: None,
        savefile: save_text.filter(|_| !referee).map(PathBuf::from),
        loose: !referee && save_text.is_none(),
        coverage: export.pick,
        output: Some(output.to_path_buf()),
    };
    match upgrade::read_with_save(path, &args, save) {
        Err(error) => refused_row(key, label, &error, path),
        Ok((_, ReadOutcome::Stopped(finding))) => stopped_row(key, label, finding, catalog, path),
        Ok((_, ReadOutcome::Read(read))) => {
            read_outcome_row(key, label, &read, referee, path, output, choice)
        }
    }
}

/// An export not read: its label and its `choice` alone.
fn unread_row(key: String, label: String, path: &Path, choice: Option<RowChoice>) -> ReadRow {
    ReadRow {
        row: Row {
            key,
            label: export_label(Cell::new(label, CellState::Unchecked), path, None),
            id: None,
            body: RowBody::Lines(Vec::new()),
            actions: Vec::new(),
            choice,
            tick: None,
            off: false,
            log_lines: Vec::new(),
        },
        ready: false,
        missing: None,
        output: None,
    }
}

/// A read refused before it named a finding: one message line, the label
/// outlined Error. When the save does not hold the export's team, the message
/// names the team, with the button that picks another save. Any other refusal
/// (the input missing or not an export, the flags wrong, the save unloadable, a
/// read error) gives `error`'s own text.
fn refused_row(key: String, label: String, error: &CliError, path: &Path) -> ReadRow {
    let refusal = error.error.downcast_ref::<TeamNotInSave>();
    let missing = refusal.map(|refusal| refusal.team.clone());
    let (text, buttons) = match &missing {
        Some(team) => {
            let browse = GridButton {
                label: BROWSE,
                tooltip: None,
                waits: Some(WAITS),
            };
            (format!("The save holds no team named {team}"), vec![browse])
        }
        None => (error.to_string(), Vec::new()),
    };
    ReadRow {
        row: Row {
            key,
            label: export_label(
                Cell {
                    outline: Some(Outline::Error),
                    ..Cell::new(label, CellState::FullOk)
                },
                path,
                None,
            ),
            id: None,
            body: RowBody::Messages(vec![RowMessage {
                text,
                tone: Tone::Error,
                buttons,
            }]),
            actions: Vec::new(),
            choice: None,
            tick: None,
            off: false,
            log_lines: Vec::new(),
        },
        ready: false,
        missing,
        output: None,
    }
}

/// The row of an export whose upgraded folder, `output`, already exists, with the
/// button that opens the folder: a [`held_back_row`] of `read`.
pub(crate) fn existing_row(read: &Row, output: &Path) -> Row {
    let folder = match &read.label.to {
        Some(to) => to.clone(),
        None => output.display().to_string(),
    };
    let open = GridButton {
        label: OPEN_EXISTING,
        tooltip: None,
        waits: None,
    };
    held_back_row(read, format!("{folder} already exists"), vec![open])
}

/// The row of an export that upgrades to the same folder as the one keyed
/// `first`, which the run writes: a [`held_back_row`] of `read`. It has no button,
/// since an archive left beside the folder extracted from it leaves nothing to do.
pub(crate) fn skipped_row(read: &Row, first: &str) -> Row {
    let text = format!("Skipped: {first} upgrades to the same folder");
    held_back_row(read, text, Vec::new())
}

/// `read`, the row an export's read gave, with the message `text` and its `buttons`
/// in place of its cells, and its label outlined Error, with no finding of the
/// read's on it. It keeps the choice, since the other tag's folder has another
/// name.
fn held_back_row(read: &Row, text: String, buttons: Vec<GridButton>) -> Row {
    Row {
        label: Cell {
            outline: Some(Outline::Error),
            messages: Vec::new(),
            ..read.label.clone()
        },
        body: RowBody::Messages(vec![RowMessage {
            text,
            tone: Tone::Error,
            buttons,
        }]),
        ..read.clone()
    }
}

/// A read that stopped on a finding: one message line naming what the
/// catalog says stopped it, the finding on the label. An export already in the
/// UTW format has the button that moves it into the exports folder.
fn stopped_row(
    key: String,
    label: String,
    finding: Message,
    catalog: &[CatalogRow],
    path: &Path,
) -> ReadRow {
    let text = catalog
        .iter()
        .find(|row| row.code == finding.code.code.as_ref())
        .map_or_else(
            || finding.code.code.to_string(),
            |row| row.when.replace('`', ""),
        );
    let mut buttons = Vec::new();
    if finding.code.code.as_ref() == messages::Code::AlreadyUpgraded.as_str() {
        buttons.push(GridButton {
            label: MOVE_TO_EXPORTS,
            tooltip: Some("It needs no upgrade: the Compiler reads it as it is".to_owned()),
            waits: Some(WAITS),
        });
    }
    ReadRow {
        row: Row {
            key,
            label: export_label(found_cell(label, vec![finding]), path, None),
            id: None,
            body: RowBody::Messages(vec![RowMessage {
                text,
                tone: Tone::Error,
                buttons,
            }]),
            actions: Vec::new(),
            choice: None,
            tick: None,
            off: false,
            log_lines: Vec::new(),
        },
        ready: false,
        missing: None,
        output: None,
    }
}

/// A read that ended `ReadOutcome::Read`: a referee export's label and its
/// two lines ([`referee::lines`]); a team export's label, its Face, Boots and
/// Gloves lines, each finding on the one cell its path belongs to, and its
/// `choice`. The findings are the read's own and those the run would report on
/// what it writes. `path` is the export's own and `output` the folder the run writes
/// into, for the label's window.
fn read_outcome_row(
    key: String,
    label: String,
    read: &ExportRead,
    referee: bool,
    path: &Path,
    output: &Path,
    choice: Option<RowChoice>,
) -> ReadRow {
    let findings: Vec<Message> = read
        .heading
        .iter()
        .chain(&read.root)
        .chain(&read.steps)
        .chain(&read.fallback)
        .cloned()
        .chain(upgrade::planned_findings(read))
        .map(upgrade::as_reported)
        .collect();
    let ready = !findings.iter().any(upgrade::stops_export);
    let to = output
        .file_name()
        .map(|folder| format!("{}/{}", folder.to_string_lossy(), read.output_name));
    if referee {
        let (mut lines, label_messages) = referee::lines(read, findings, &label);
        if !ready {
            unwritten(&mut lines);
        }
        return ReadRow {
            row: Row {
                key,
                label: export_label(found_cell(label, label_messages), path, to),
                id: None,
                body: RowBody::Lines(lines),
                actions: Vec::new(),
                choice: None,
                tick: None,
                off: false,
                log_lines: Vec::new(),
            },
            ready,
            missing: None,
            output: Some(read.output.clone()),
        };
    }
    let note_path = note::find(&read.export.files);
    let mut face_slots: BTreeMap<u8, Vec<Message>> = BTreeMap::new();
    let mut portraits = Vec::new();
    let mut note_cell = Vec::new();
    let mut team_files: BTreeMap<&'static str, Vec<Message>> = BTreeMap::new();
    let mut kit_cells: BTreeMap<KitSlot, Vec<Message>> = BTreeMap::new();
    let mut worn: BTreeMap<(ItemKind, u8), Vec<Message>> = BTreeMap::new();
    let mut left_out = Vec::new();
    let mut label_messages = Vec::new();
    for finding in findings {
        match place_of(&finding, read, note_path) {
            Place::Slot(slot) => face_slots.entry(slot).or_default().push(finding),
            Place::Portraits => portraits.push(finding),
            Place::Note => note_cell.push(finding),
            Place::TeamFile(file) => team_files.entry(file).or_default().push(finding),
            Place::Kit(slot) => kit_cells.entry(slot).or_default().push(finding),
            Place::Worn { kind, wearers } => {
                for wearer in wearers {
                    worn.entry((kind, wearer))
                        .or_default()
                        .push(finding.clone());
                }
            }
            Place::LeftOut => left_out.push(finding),
            Place::Label => label_messages.push(finding),
        }
    }
    let mut lines = vec![
        face_line(read, &face_slots, portraits, &kit_cells, &label, note_path),
        boots_line(read, &worn, note_path, note_cell, &team_files, &label),
        gloves_line(read, &worn, left_out, &label),
    ];
    if !ready {
        unwritten(&mut lines);
    }
    ReadRow {
        row: Row {
            key,
            label: export_label(found_cell(label, label_messages), path, to),
            id: None,
            body: RowBody::Lines(lines),
            actions: Vec::new(),
            choice,
            tick: None,
            off: false,
            log_lines: Vec::new(),
        },
        ready,
        missing: None,
        output: Some(read.output.clone()),
    }
}

/// The team's own files' cells on the Boots line's kit group: each the
/// cell's text and its folder's first path segment, letter case aside.
const TEAM_FILES: [(&str, &str); 3] = [
    ("Logo", "logo"),
    ("Common", "common"),
    ("Collar", "collars"),
];

/// Where a finding lands: the first rule that matches wins.
enum Place {
    /// The player slot (1-23) whose kept face folder, or whose player folder
    /// in the output, the finding's path is or lies in, or the one that a
    /// finding about the whole export names in its `slot` context: the Face
    /// line's player position.
    Slot(u8),
    /// A path under `Portraits/`: the Face line's portraits cell.
    Portraits,
    /// The Note's own path, or the output's `notes.txt`, which is made from it:
    /// the Boots line's Note cell.
    Note,
    /// A path under `Logo/`, `Common/` or `Collars/`, or a `logo_missing`:
    /// that file's cell on the Boots line's kit group.
    TeamFile(&'static str),
    /// A kit config's or texture's slot, a kit's folder in the output, or a
    /// `kit_without_config`'s `slot` context: that kit's cell on the Face line.
    Kit(KitSlot),
    /// A path that is or lies in a worn folder's input path: that folder's
    /// cell on its kind's line, under the wearer that the finding's `slot`
    /// context names, or under each of them.
    Worn {
        /// Boots or gloves.
        kind: ItemKind,
        /// The slots of the wearers the finding is about.
        wearers: Vec<u8>,
    },
    /// Any other `leftover_dropped`: the Gloves line's left-out cell.
    LeftOut,
    /// Everything else: the row's label.
    Label,
}

/// The cell a finding stands on, the first rule that matches winning: a
/// `kit_without_config` on the kit its `slot` context names; a finding about the
/// whole export on the player its `slot` context names, when he has a player
/// folder; a `logo_missing` on the Logo; a kept face folder's slot, or a player
/// folder's; a worn folder's cell, under the one wearer its `slot` context names
/// or under each; `Portraits/`; a kit config's or texture's slot, or a
/// kit folder's; the Note's own path or the output's `notes.txt`; `Logo/`,
/// `Common/` or `Collars/`; any other `leftover_dropped` on the left-out cell;
/// every other finding on the label, and one on a team's file whose cell the
/// row does not have. First segments compare letter case aside.
fn place_of(finding: &Message, read: &ExportRead, note_path: Option<&str>) -> Place {
    let slot_context = || {
        let (_, value) = finding.context.iter().find(|(key, _)| key == "slot")?;
        Some(value.as_str())
    };
    if finding.code.code.as_ref() == messages::Code::KitWithoutConfig.as_str()
        && let Some(slot) = slot_context().and_then(KitSlot::parse)
    {
        return Place::Kit(slot);
    }
    let player: Option<u8> = slot_context().and_then(|value| value.parse().ok());
    if let Scope::Export { .. } = finding.scope
        && let Some(slot) = player
        && read.folders.contains_key(&slot)
    {
        return Place::Slot(slot);
    }
    if finding.code.code.as_ref() == "logo_missing" && segment_of(read, "logo").is_some() {
        return Place::TeamFile("Logo");
    }
    let Some(path) = finding_path(finding) else {
        return Place::Label;
    };
    for (slot, folder) in read.faces.iter().chain(&read.folders) {
        if within(path, folder) {
            return Place::Slot(*slot);
        }
    }
    for folder in &read.worn {
        if within(path, &folder.folder) {
            let named = player.filter(|slot| folder.wearers.contains(slot));
            return Place::Worn {
                kind: folder.kind,
                wearers: named.map_or_else(|| folder.wearers.clone(), |slot| vec![slot]),
            };
        }
    }
    let first = path.split('/').next().unwrap_or_default();
    if first.eq_ignore_ascii_case("portraits") {
        return Place::Portraits;
    }
    let last = path.rsplit('/').next().unwrap_or_default();
    if first.eq_ignore_ascii_case("kit configs") {
        if let Some(slot) = kits::config_slot(last) {
            return Place::Kit(slot);
        }
    } else if first.eq_ignore_ascii_case("kit textures")
        && let Some((slot, _, _)) = kits::texture_slot(last)
    {
        return Place::Kit(slot);
    } else if first == "Kits"
        && let Some(slot) = path.split('/').nth(1).and_then(KitSlot::parse)
    {
        return Place::Kit(slot);
    }
    if note_path.is_some_and(|note| path == note) || path == "notes.txt" {
        return Place::Note;
    }
    for (text, segment) in TEAM_FILES {
        if first.eq_ignore_ascii_case(segment) && segment_of(read, segment).is_some() {
            return Place::TeamFile(text);
        }
    }
    if finding.code.code.as_ref() == messages::Code::LeftoverDropped.as_str() {
        return Place::LeftOut;
    }
    Place::Label
}

/// The input path a finding is about; `None` for one about no file or folder.
fn finding_path(finding: &Message) -> Option<&str> {
    match &finding.scope {
        Scope::File { path, .. } | Scope::Folder { path, .. } => Some(path.as_str()),
        Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => None,
    }
}

/// Whether `path` is `folder` or lies inside it: `folder`, then a `/` or
/// nothing.
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The row's `Face` line: a cell per player slot that has a folder, the
/// portraits count, and a kit cell per kit the read plans or flags. `label` is
/// the row label's text, for the cells' windows, and `note_path` the Note's
/// path, for a kit cell's colors line.
fn face_line(
    read: &ExportRead,
    slots: &BTreeMap<u8, Vec<Message>>,
    portraits: Vec<Message>,
    kits: &BTreeMap<KitSlot, Vec<Message>>,
    label: &str,
    note_path: Option<&str>,
) -> Line {
    let players: Vec<Position> = (1..=23)
        .map(|slot| {
            if !read.folders.contains_key(&slot) {
                return Position::Empty;
            }
            let messages = slots.get(&slot).cloned().unwrap_or_default();
            let face = read.faces.get(&slot).map(String::as_str);
            let to = read.folders.get(&slot).cloned();
            let mut cell = slot_cell(read, slot, "face", messages, face, to, label);
            if let Some(folder) = cell.from.first_mut()
                && !read.export.files.iter().any(|file| within(file, folder))
            {
                folder.push_str(FACE_EMPTY);
            }
            Position::Cell(Box::new(cell))
        })
        .collect();
    let mut portrait = found_cell(
        format!("{}/{}", portraits_held(read), read.folders.len()),
        portraits,
    );
    portrait.width = Width::Wide;
    portrait.title = Some(format!("{label} portraits"));
    let folder = segment_of(read, "portraits");
    portrait.from = folder.iter().cloned().collect();
    portrait.to = portraits_planned(read).then(|| "Portraits".to_owned());
    portrait.open = folder.map(|folder| cell_open(&read.export, &folder, Open::Folder));
    Line {
        name: Some("Face"),
        groups: vec![
            players,
            vec![Position::Cell(Box::new(portrait))],
            kit_positions(read, kits, label, note_path),
        ],
    }
}

/// What follows a face folder's path in the `from` of its player when no file is in it: he
/// gets no face from it.
const FACE_EMPTY: &str = ": empty";

/// The cell of a player's or a referee's `slot`, holding `messages`. `what`
/// names the slot in its window's title (`face`, `referee`), `from` is its
/// folder's input path, which a double-click opens, and `to` its output path.
/// `label` is the row label's text.
fn slot_cell(
    read: &ExportRead,
    slot: u8,
    what: &str,
    messages: Vec<Message>,
    from: Option<&str>,
    to: Option<String>,
    label: &str,
) -> Cell {
    let mut cell = found_cell(format!("{slot:02}"), messages);
    cell.title = Some(format!("{label} {what} {slot:02}"));
    cell.from = from.map(str::to_owned).into_iter().collect();
    cell.to = to;
    cell.open = from.map(|folder| cell_open(&read.export, folder, Open::Folder));
    cell
}

/// The wide cell of a file or folder at the export's root, holding `messages`:
/// `text` its name in the row, `from` its input path and `to` where it is
/// written. `open` says how a double-click opens it: `Open::Folder` for a
/// folder, `Open::Select` for a file. `label` is the row label's text.
fn root_cell(
    read: &ExportRead,
    text: &str,
    messages: Vec<Message>,
    from: &str,
    to: Option<String>,
    open: fn(PathBuf) -> Open,
    label: &str,
) -> Cell {
    let mut cell = found_cell(text.to_owned(), messages);
    cell.width = Width::Wide;
    cell.text_size = TextSize::Word;
    cell.title = Some(format!("{label} file {text}"));
    cell.from = vec![from.to_owned()];
    cell.to = to;
    cell.open = Some(cell_open(&read.export, from, open));
    cell
}

/// The row's `Boots` line: each worn boots folder's ID in four digits under
/// its wearers, the Note cell — or its empty place — in the portraits
/// group, and Logo, Common and Collar on the kit group. `label` is the row
/// label's text, for the cells' windows, and `note_path` the Note's path.
fn boots_line(
    read: &ExportRead,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    note_path: Option<&str>,
    note: Vec<Message>,
    team_files: &BTreeMap<&'static str, Vec<Message>>,
    label: &str,
) -> Line {
    let portraits = if let Some(note_path) = note_path {
        let to = note_to(read);
        let cell = root_cell(read, "Note", note, note_path, to, Open::Select, label);
        Position::Cell(Box::new(cell))
    } else {
        Position::Empty
    };
    item_line(
        read,
        ItemKind::Boots,
        worn,
        vec![portraits],
        team_file_positions(read, team_files, label),
        label,
    )
}

/// The To of the cell counting what the upgrade leaves out, which marks that
/// cell: a run that writes its export writes none of those files, so the
/// cell keeps the read's state (`with_outcomes`).
const LEFT_OUT_TO: &str = "not carried: listed here and in the log";

/// The row's `Gloves` line: each worn gloves folder's ID in four digits
/// under its wearers, the cell counting what the upgrade leaves out — or
/// its empty place — in the portraits group, and ten empty kit columns.
/// `label` is the row label's text, for the cells' windows.
fn gloves_line(
    read: &ExportRead,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    left_out: Vec<Message>,
    label: &str,
) -> Line {
    item_line(
        read,
        ItemKind::Gloves,
        worn,
        vec![left_out_position(left_out, label)],
        vec![Position::Empty; 10],
        label,
    )
}

/// The cell counting what the upgrade leaves out, holding `left_out`, or
/// `Empty` when it leaves nothing out. `label` is the row label's text.
fn left_out_position(left_out: Vec<Message>, label: &str) -> Position {
    if left_out.is_empty() {
        return Position::Empty;
    }
    let mut cell = found_cell(format!("{} out", left_out.len()), left_out);
    cell.width = Width::Wide;
    cell.text_size = TextSize::Word;
    cell.title = Some(format!("{label} left"));
    cell.from = cell
        .messages
        .iter()
        .filter_map(|message| finding_path(message).map(str::to_owned))
        .collect();
    cell.to = Some(LEFT_OUT_TO.to_owned());
    Position::Cell(Box::new(cell))
}

/// A Boots or Gloves line: its players group from the worn folders, then
/// the caller's portraits-group position and kit-group positions. `label` is
/// the row label's text, for the worn cells' windows.
fn item_line(
    read: &ExportRead,
    kind: ItemKind,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    middle: Vec<Position>,
    kit_group: Vec<Position>,
    label: &str,
) -> Line {
    Line {
        name: Some(match kind {
            ItemKind::Boots => "Boots",
            ItemKind::Gloves => "Gloves",
        }),
        groups: vec![worn_players(read, kind, worn, label), middle, kit_group],
    }
}

/// A Boots or Gloves line's player positions: under each wearer of a folder of
/// `kind`, a cell holding the folder's own ID in four digits and the findings
/// on it; `Empty` elsewhere. `label` is the row
/// label's text, for the cells' windows.
fn worn_players(
    read: &ExportRead,
    kind: ItemKind,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    label: &str,
) -> Vec<Position> {
    let mut cells: BTreeMap<u8, (u32, &WornFolder, Vec<Message>)> = BTreeMap::new();
    for folder in read.worn.iter().filter(|folder| folder.kind == kind) {
        for &wearer in &folder.wearers {
            let entry = cells
                .entry(wearer)
                .or_insert_with(|| (folder.id, folder, Vec::new()));
            entry
                .2
                .extend(worn.get(&(kind, wearer)).into_iter().flatten().cloned());
        }
    }
    (1..=23)
        .map(|slot| match cells.get(&slot) {
            Some(&(id, folder, ref messages)) => {
                let mut cell = found_cell(format!("{id:04}"), messages.clone());
                cell.text_size = TextSize::Id;
                cell.title = Some(format!("{label} {} {slot:02}", kind.word()));
                cell.from = vec![folder.folder.clone()];
                cell.open = Some(cell_open(&read.export, &folder.folder, Open::Folder));
                let (to, note) = worn_destination(read, folder, slot, kind);
                cell.to = to;
                cell.notes.extend(note);
                Position::Cell(Box::new(cell))
            }
            None => Position::Empty,
        })
        .collect()
}

/// A worn cell's `to` and note: the wearer's folder itself for a folder that
/// merges into it ([`WornFolder::merged`], whether its files are copied,
/// rewritten or already there), the link file the read plans in the wearer's player folder for
/// a folder that stays shared, `(None, None)` for a folder nothing of which is
/// written.
fn worn_destination(
    read: &ExportRead,
    folder: &WornFolder,
    wearer: u8,
    kind: ItemKind,
) -> (Option<String>, Option<String>) {
    let Some(player) = read.folders.get(&wearer) else {
        return (None, None);
    };
    if folder.merged {
        let note = worn_note(folder, false, read.loose);
        return (Some(player.clone()), Some(note));
    }
    let prefix = format!("{player}/");
    let suffix = format!(".{}", kind.word());
    let link = read.planned.iter().find_map(|write| match write {
        PlannedWrite::Bytes { output, .. } => {
            let rest = output.strip_prefix(&prefix)?;
            (rest.ends_with(&suffix) && !rest.contains('/')).then(|| output.clone())
        }
        _ => None,
    });
    match link {
        Some(link) => (Some(link), Some(worn_note(folder, true, read.loose))),
        None => (None, None),
    }
}

/// The note a worn cell carries (`detailPanel`): who wears the folder and
/// so whether it stays shared — a link in each player's folder, or in the
/// one wearer's — or moves into his. `linked` says a link file is planned
/// in the wearer's folder; without one the folder moved. `loose` says the
/// export was read without a save: the folder's ID gives its wearer, always
/// one player. A paired folder ([`WornFolder::paired`]) is worn against what
/// the save says, so its note says that too.
fn worn_note(folder: &WornFolder, linked: bool, loose: bool) -> String {
    let wearers = folder
        .wearers
        .iter()
        .map(|wearer| format!("{wearer:02}"))
        .collect::<Vec<_>>()
        .join(", ");
    if loose {
        let place = if linked {
            "the folder stays shared, a link in his folder."
        } else {
            "they move into his folder."
        };
        return format!(
            "Without the save, the folder's ID gives them to player {wearers}: {place}"
        );
    }
    let several = folder.wearers.len() > 1;
    let who = match (folder.paired, several) {
        (true, true) => format!("Paired with players {wearers}, who wear another ID in the save"),
        (true, false) => format!("Paired with player {wearers}, who wears another ID in the save"),
        (false, true) => format!("The save has players {wearers} wear them"),
        (false, false) => format!("The save has player {wearers} alone wear them"),
    };
    let place = if several {
        "the folder stays shared, a link in each player's folder."
    } else if linked {
        "the folder stays shared, a link in his folder."
    } else {
        "they move into his folder."
    };
    format!("{who}: {place}")
}

/// The Boots line's kit group: Logo, Common and Collar, each a wide cell —
/// or `EmptyWide` where the export holds no file under that folder — then
/// four empty columns. `label` is the row label's text, for the cells'
/// windows.
fn team_file_positions(
    read: &ExportRead,
    team_files: &BTreeMap<&'static str, Vec<Message>>,
    label: &str,
) -> Vec<Position> {
    let mut positions: Vec<Position> = TEAM_FILES
        .into_iter()
        .map(|(text, segment)| {
            let messages = team_files.get(text).cloned().unwrap_or_default();
            carried_position(read, (text, segment), messages, label)
        })
        .collect();
    positions.extend(std::iter::repeat_n(Position::Empty, 4));
    positions
}

/// A carried root folder's wide cell, holding `messages`, or `EmptyWide` where
/// the export holds no file under it. `text` is the cell's and `segment` the
/// folder's name, any letter case. `label` is the row label's text.
fn carried_position(
    read: &ExportRead,
    (text, segment): (&str, &str),
    messages: Vec<Message>,
    label: &str,
) -> Position {
    let Some(folder) = segment_of(read, segment) else {
        return Position::EmptyWide;
    };
    let to = carried_to(read, &folder);
    let cell = root_cell(read, text, messages, &folder, to, Open::Folder, label);
    Position::Cell(Box::new(cell))
}

/// The first segment of the export file lying under `segment`, as the
/// export spells it (`Logo`'s `logo`, `Collars`'s `collars`); first
/// segments compare letter case aside.
fn segment_of(read: &ExportRead, segment: &str) -> Option<String> {
    read.export.files.iter().find_map(|file| {
        let first = file.split('/').next()?;
        first
            .eq_ignore_ascii_case(segment)
            .then(|| first.to_owned())
    })
}

/// What a double-click on a cell opens: `open` of the file or folder at
/// `inner`, a path below `export`'s root, or an archive export's own file
/// selected.
fn cell_open(export: &OldExport, inner: &str, open: fn(PathBuf) -> Open) -> Open {
    export
        .on_disk(inner)
        .map_or_else(|| Open::Select(export.path.clone()), open)
}

/// The `to` of a carried folder's cell (Logo, Common, Collar): the distinct
/// first segments of the outputs the planned copies write for inputs under
/// `folder`, in planned order, joined `, `; `None` when none is planned.
fn carried_to(read: &ExportRead, folder: &str) -> Option<String> {
    let mut tops: Vec<&str> = Vec::new();
    for write in &read.planned {
        let PlannedWrite::Copy { input, output } = write else {
            continue;
        };
        let Some((first, _)) = input.split_once('/') else {
            continue;
        };
        if !first.eq_ignore_ascii_case(folder) {
            continue;
        }
        let top = output.split('/').next().unwrap_or(output);
        if !tops.contains(&top) {
            tops.push(top);
        }
    }
    (!tops.is_empty()).then(|| tops.join(", "))
}

/// The Note cell's `to`: the root files the Note writes, `colors.txt` and
/// `notes.txt`, joined `, `. A team export has no other root file.
fn note_to(read: &ExportRead) -> Option<String> {
    let names: Vec<&str> = read.root_files.iter().map(|(name, _)| *name).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

/// Whether a planned write lands under `Portraits/`.
fn portraits_planned(read: &ExportRead) -> bool {
    read.planned.iter().any(|write| {
        write
            .output()
            .split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case("portraits"))
    })
}

/// The Face line's kit positions, left to right: a cell where the read
/// plans a write under the kit's folder or a finding lands on it, `Empty`
/// elsewhere. A kit with no write planned has no To. `label` is the row label's
/// text, for the cells' windows, and `note_path` the Note's path, for a kit
/// cell's colors line.
fn kit_positions(
    read: &ExportRead,
    kits: &BTreeMap<KitSlot, Vec<Message>>,
    label: &str,
    note_path: Option<&str>,
) -> Vec<Position> {
    KIT_SLOTS
        .iter()
        .map(|slot| {
            let messages = kits.get(slot).cloned().unwrap_or_default();
            let planned = kit_planned(read, *slot);
            if messages.is_empty() && !planned {
                return Position::Empty;
            }
            let name = kit_name(*slot);
            let mut cell = found_cell(name.clone(), messages);
            cell.kit_icon = kit_icon(read, *slot);
            cell.title = Some(format!("{label} kit {name}"));
            let folder = format!("Kits/{}/", slot.as_str());
            // The inputs the kit's files are generated from — a decoded
            // config, a converted texture — then the copied inputs, then
            // the inputs of the copies the hoist took out (`kit_hoisted`
            // keeps the kit folder each one had), each once, each list in
            // its own order.
            let generated = read
                .kit_converted
                .iter()
                .map(|(input, output)| (input, output, ""));
            let copies = read.planned.iter().filter_map(|write| match write {
                PlannedWrite::Copy { input, output } => Some((input, output, "")),
                _ => None,
            });
            let hoisted = read
                .kit_hoisted
                .iter()
                .map(|(input, output)| (input, output, KIT_SHARED));
            let mut inputs: Vec<&str> = Vec::new();
            let mut from = Vec::new();
            for (input, output, remark) in generated.chain(copies).chain(hoisted) {
                if output.starts_with(&folder) && !inputs.contains(&input.as_str()) {
                    inputs.push(input);
                    from.push(format!("{input}{remark}"));
                }
            }
            // Then the files that the findings name. One left out of a kit that is
            // written is no input of it, unless with an Error.
            for message in &cell.messages {
                if let Some(path) = finding_path(message)
                    && (!planned || message.severity >= Severity::Error)
                    && !path.starts_with("Kits/")
                    && !inputs.contains(&path)
                {
                    inputs.push(path);
                    from.push(path.to_owned());
                }
            }
            let mut first_input = inputs.first().copied();
            let colors = format!("Kits/{}/colors.txt", slot.as_str());
            if let Some(note) = note_path
                && read.planned.iter().any(|write| {
                    matches!(write, PlannedWrite::Bytes { output, .. } if output == &colors)
                })
            {
                from.push(format!("{note}{KIT_COLORS}"));
                first_input = first_input.or(Some(note));
            }
            cell.from = from;
            let shares = read
                .kit_hoisted
                .iter()
                .any(|(_, output)| output.starts_with(&folder));
            let shared = if shares { ", Kits/all" } else { "" };
            cell.to = planned.then(|| format!("Kits/{}{shared}", slot.as_str()));
            cell.open = first_input.map(|input| cell_open(&read.export, input, Open::Select));
            Position::Cell(Box::new(cell))
        })
        .collect()
}

/// What follows the Note's path in the `from` of a kit whose colors it gives.
const KIT_COLORS: &str = ": the kit's colors";

/// What follows a texture's path in the `from` of a kit when its one copy is written in
/// `Kits/all/` and none in the kit's own folder. A longer remark would wrap in the
/// detail window.
const KIT_SHARED: &str = ": shared";

/// The Face line's kit columns, left to right: the goalkeeper kit, then
/// player kits 1 to 9.
const KIT_SLOTS: [KitSlot; 10] = [
    KitSlot::G1,
    KitSlot::P1,
    KitSlot::P2,
    KitSlot::P3,
    KitSlot::P4,
    KitSlot::P5,
    KitSlot::P6,
    KitSlot::P7,
    KitSlot::P8,
    KitSlot::P9,
];

/// A kit column's name: `GK` for the goalkeeper kit, `K1` to `K9` for the
/// player kits.
fn kit_name(slot: KitSlot) -> String {
    match slot {
        KitSlot::G1 => "GK".to_owned(),
        _ => format!("K{}", &slot.as_str()[1..]),
    }
}

/// Whether the read plans any write under `Kits/<slot>/`.
fn kit_planned(read: &ExportRead, slot: KitSlot) -> bool {
    let folder = format!("Kits/{}/", slot.as_str());
    read.planned
        .iter()
        .any(|write| write.output().starts_with(&folder))
}

/// The kit's swatch for its cell: the two colors its planned `colors.txt`
/// gives and the number of its planned `icon_<N>` marker — the default
/// icon without one. `None` when no `colors.txt` is planned or it does not
/// give exactly two colors.
fn kit_icon(read: &ExportRead, slot: KitSlot) -> Option<KitIcon> {
    let colors_path = format!("Kits/{}/colors.txt", slot.as_str());
    let bytes = read.planned.iter().find_map(|write| match write {
        PlannedWrite::Bytes { output, bytes } if output == &colors_path => Some(bytes),
        _ => None,
    })?;
    let colors = read_colors_txt(bytes, 2);
    let [first, second] = colors.colors.as_slice() else {
        return None;
    };
    let swatch = |color: &[u8; 3]| Color32::from_rgb(color[0], color[1], color[2]);
    Some(KitIcon {
        number: kit_icon_number(read, slot),
        colors: [swatch(first), swatch(second)],
    })
}

/// The number of the kit's planned `icon_<N>` marker, the default icon
/// without one.
fn kit_icon_number(read: &ExportRead, slot: KitSlot) -> u8 {
    let folder = format!("Kits/{}/", slot.as_str());
    read.planned
        .iter()
        .find_map(|write| match write {
            PlannedWrite::Bytes { output, .. } => {
                let file = output.strip_prefix(&folder)?.rsplit('/').next()?;
                file.strip_prefix("icon_")?.parse().ok()
            }
            _ => None,
        })
        .unwrap_or(DEFAULT_KIT_ICON)
}

/// How many of the player folders' slots hold a portrait in the upgraded
/// export: a planned `Portraits/NN.<ext>` naming the slot, or a
/// `portrait.<ext>` planned directly in the slot's folder, each slot once.
fn portraits_held(read: &ExportRead) -> usize {
    let mut held = BTreeSet::new();
    for write in &read.planned {
        let Some((folder, file)) = write.output().rsplit_once('/') else {
            continue;
        };
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        if folder.eq_ignore_ascii_case("portraits") {
            if let Ok(slot) = stem.parse::<u8>() {
                held.insert(slot);
            }
        } else if stem.eq_ignore_ascii_case("portrait") {
            for (slot, player) in &read.folders {
                if player == folder {
                    held.insert(*slot);
                }
            }
        }
    }
    held.iter()
        .filter(|slot| read.folders.contains_key(*slot))
        .count()
}

/// The note every cell but the label carries while the export's read left a
/// finding that stops it (`ready` false): the export is not written until
/// the red cell is fixed — the draft's words.
const UNWRITTEN: &str = "An export with an Error is not written: fix the red cell first";

/// `lines`' cells each carry [`UNWRITTEN`] in their notes.
fn unwritten(lines: &mut [Line]) {
    for line in lines {
        for group in &mut line.groups {
            for position in group {
                if let Position::Cell(cell) = position {
                    cell.notes.push(UNWRITTEN.to_owned());
                }
            }
        }
    }
}

/// `cell`, a row's label, given what its detail window reads and opens: the
/// export's `open` — its folder, or the archive file selected for an archive —
/// its `from` under the old-exports folder, and `to` the output folder's path
/// for a read export.
fn export_label(mut cell: Cell, path: &Path, to: Option<String>) -> Cell {
    let archive = source::is_archive(path);
    cell.open = Some(if archive {
        Open::Select(path.to_path_buf())
    } else {
        Open::Folder(path.to_path_buf())
    });
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = path
        .parent()
        .and_then(Path::file_name)
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut from = if folder.is_empty() {
        file
    } else {
        format!("{folder}/{file}")
    };
    if archive {
        from.push_str(" (an archive: extracted to read it)");
    }
    cell.from = vec![from];
    cell.to = to;
    cell
}

/// A cell in the read's `FullOk` state, outlined by its findings' worst and
/// holding them.
fn found_cell(text: String, messages: Vec<Message>) -> Cell {
    Cell {
        outline: outline_of(&messages),
        messages,
        ..Cell::new(text, CellState::FullOk)
    }
}

/// The ring a cell's findings call for: red for one that stops the export, an
/// Error or a Warning that drops content; else a Warning's amber; Info or none
/// no ring.
fn outline_of(messages: &[Message]) -> Option<Outline> {
    if messages.iter().any(upgrade::stops_export) {
        return Some(Outline::Error);
    }
    match messages.iter().map(|message| message.severity).max() {
        Some(Severity::Warning) => Some(Outline::Warning),
        _ => None,
    }
}

/// The row's key: the folder's or archive file's name.
pub(crate) fn key_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// The label's text: the name's `/xx/` team name, else the name itself.
fn label_text(name: &str) -> String {
    team_name(name).map_or_else(|| name.to_owned(), |team| team.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pes_version::PesVersion;
    use studio_core::Disposition;

    use super::*;
    use crate::test_support::{complete_old, scratch};

    #[test]
    fn a_cell_is_ringed_by_its_worst_finding_a_warning_that_stops_the_export_as_an_error() {
        let found = |(severity, disposition)| {
            let scope = Scope::Export {
                export_id: messages::OUTPUT,
            };
            let mut message = messages::tool_message(
                messages::Code::CoverageTagChosen,
                scope,
                disposition,
                vec![],
            );
            message.severity = severity;
            message
        };
        let info = (Severity::Info, Disposition::Keep);
        let warning = (Severity::Warning, Disposition::Keep);
        let stops = (Severity::Warning, Disposition::DropFolder);
        for (findings, outline) in [
            (vec![warning], Outline::Warning),
            (vec![info, warning], Outline::Warning),
            (vec![warning, info], Outline::Warning),
            (vec![stops], Outline::Error),
            (vec![warning, stops], Outline::Error),
            (vec![stops, warning], Outline::Error),
        ] {
            let messages = findings.iter().copied().map(found).collect();
            let cell = found_cell("05".to_owned(), messages);
            assert_eq!(cell.outline, Some(outline), "{findings:?}");
        }
    }

    /// `co Spring` below `root`, holding `files`, read with the PES 21 fixture save edited by
    /// `edit`.
    fn read_co(root: &Path, files: &[&str], edit: impl FnOnce(&mut EditFile)) -> Box<ExportRead> {
        let export = root.join("co Spring");
        for path in files {
            let path = export.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"model").unwrap();
        }
        complete_old(&export);
        let mut save = EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21))
            .expect("the fixture save loads");
        edit(&mut save);
        let args = UpgradeArgs {
            exports: Vec::new(),
            all: None,
            savefile: Some(root.join("EDIT00000000")),
            loose: false,
            coverage: None,
            output: Some(root.join("exports")),
        };
        let invocation = upgrade::check_export(&export, &args).unwrap();
        match upgrade::read_export(&invocation, &args, Some(&save)).unwrap() {
            ReadOutcome::Read(read) => read,
            ReadOutcome::Stopped(finding) => panic!("the export reads through: {finding:?}"),
        }
    }

    #[test]
    fn a_finding_on_one_player_lands_on_his_cell_or_on_the_label_when_he_has_no_folder() {
        use messages::Code;
        let root = scratch("grid_player_findings");
        let read = read_co(&root, &["Faces/XXX05 - A/face.fmdl"], |_| {});
        assert!(read.folders.contains_key(&5) && !read.folders.contains_key(&6));
        let lands = |code, slot: &str| {
            let scope = Scope::Export {
                export_id: messages::INPUT,
            };
            let context = vec![("slot", slot.to_owned())];
            place_of(
                &messages::tool_message(code, scope, Disposition::Keep, context),
                &read,
                None,
            )
        };
        for code in [
            Code::CustomModelHidden,
            Code::CustomModelNotWorn,
            Code::CustomModelUnpaired,
            Code::SettingsValueRefused,
            Code::SettingsNotGenerated,
        ] {
            assert!(matches!(lands(code, "05"), Place::Slot(5)), "{code:?}");
            assert!(matches!(lands(code, "06"), Place::Label), "{code:?}");
        }
        // It comes for a player with no folder alone.
        let missing = lands(Code::CustomModelMissing, "06");
        assert!(matches!(missing, Place::Label));
        // A kit's slot is no player's.
        let of_a_kit = lands(Code::KitWithoutConfig, "p5");
        assert!(matches!(of_a_kit, Place::Kit(KitSlot::P5)));
    }

    #[test]
    fn a_finding_on_a_worn_folder_lands_on_the_wearer_it_names_or_on_all() {
        let root = scratch("grid_wearer_findings");
        let read = read_co(&root, &["Gloves/g0432/glove_l.fmdl"], |save| {
            for id in [71405, 71406] {
                save.player_mut(id).unwrap().appearance.gloves_id = 432;
            }
        });
        for (slot, expected) in [
            (Some("05"), vec![5]),
            (Some("06"), vec![6]),
            (Some("07"), vec![5, 6]),
            (None, vec![5, 6]),
        ] {
            let scope = Scope::Folder {
                export_id: messages::INPUT,
                path: vtree::ScopePath::new("Gloves/g0432").unwrap(),
            };
            let context = slot.map(|slot| ("slot", slot.to_owned()));
            let finding = messages::tool_message(
                messages::Code::WearerByName,
                scope,
                Disposition::Keep,
                context.into_iter().collect(),
            );
            let Place::Worn { kind, wearers } = place_of(&finding, &read, None) else {
                panic!("{slot:?}: the finding is the folder's")
            };
            assert_eq!((kind, wearers), (ItemKind::Gloves, expected), "{slot:?}");
        }
    }

    #[test]
    fn a_base_copys_finding_lands_on_the_players_face_cell() {
        let root = scratch("grid_base_copies");
        let export = root.join("co Spring");
        for (path, bytes) in [
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Faces/XXX06 - B/torso.fmdl", b"torso"),
        ] {
            let path = export.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        complete_old(&export);
        let mut save = EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21))
            .expect("the fixture save loads");
        save.player_mut(71405).unwrap().appearance.boots_id = 430;
        for (id, copied) in [(71405, 71402), (71406, 7511)] {
            save.player_mut(id).unwrap().appearance.base_copy_id = copied;
        }
        let save_path = root.join("EDIT00000000");
        fs::write(&save_path, save.to_bytes(&[7; 320]).unwrap()).unwrap();

        let listed = ListedExport {
            path: export,
            pick: None,
        };
        let save_text = save_path.to_str().unwrap().to_owned();
        let rows = read_rows(vec![listed], Some(save_text), root.join("exports"));
        let RowBody::Lines(lines) = &rows[0].row.body else {
            panic!("the export was read: {:?}", rows[0].row.body);
        };
        let cells = lines
            .iter()
            .flat_map(|line| line.groups.iter().flatten())
            .filter_map(|position| match position {
                Position::Cell(cell) => Some(cell.as_ref()),
                Position::Empty | Position::EmptyWide => None,
            });
        let mut landed = Vec::new();
        for cell in cells.chain([&rows[0].row.label]) {
            for message in &cell.messages {
                if message.code.code.starts_with("base_copy_") {
                    let title = cell.title.clone().unwrap_or_default();
                    landed.push((title, message.code.code.as_ref()));
                }
            }
        }
        assert_eq!(
            landed,
            [
                ("/co/ face 05".to_owned(), "base_copy_of_save_player"),
                ("/co/ face 06".to_owned(), "base_copy_beside_face"),
            ]
        );
    }
}

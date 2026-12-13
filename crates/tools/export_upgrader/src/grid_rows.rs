//! The window's read of each listed export: the read `upgrade` makes up to
//! the write, turned into the export grid's rows — one row per export, its
//! label and its Face line, or one message line when it cannot be read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use aesthetics_export::team_name;
use export_grid::{Cell, CellState, Line, Outline, Position, Row, RowBody, Tone, Width};
use pes_savefile::EditFile;
use studio_core::{CatalogRow, CliError, Message, Scope, Severity};

use crate::cli::UpgradeArgs;
use crate::messages;
use crate::source;
use crate::staging::PlannedWrite;
use crate::upgrade::{self, ExportRead, ReadOutcome};

/// One export's grid row, and whether its read left it ready to upgrade.
pub(crate) struct ReadRow {
    /// The export's row.
    pub(crate) row: Row,
    /// Whether the export's read ended `ReadOutcome::Read` with no finding at
    /// Error or Fatal.
    pub(crate) ready: bool,
}

/// Reads every export in `paths` as the upgrade reads it up to the write —
/// a referee export with no save, a team export with the save `save_text`
/// names (loaded once for the whole read; an empty `save_text` leaves team
/// exports unread) — and returns their rows. `output` is the folder the run
/// writes into, `-o`'s.
pub(crate) fn read_rows(paths: Vec<PathBuf>, save_text: String, output: PathBuf) -> Vec<ReadRow> {
    let catalog = messages::catalog();
    let save = load_save(&save_text);
    paths
        .into_iter()
        .map(|path| read_row(&path, &save_text, &output, &save, &catalog))
        .collect()
}

/// The rows the grid shows before the first read ends: each export's label
/// alone, not read yet.
pub(crate) fn listing_rows(paths: &[PathBuf]) -> Vec<ReadRow> {
    paths
        .iter()
        .map(|path| {
            let name = source::source_name(path);
            unread_row(key_of(path, &name), label_text(&name))
        })
        .collect()
}

/// The save `save_text` names, loaded once for the whole read; `None` on an
/// empty text, which reads no team export.
fn load_save(save_text: &str) -> Result<Option<EditFile>, CliError> {
    if save_text.is_empty() {
        return Ok(None);
    }
    upgrade::load_save(&UpgradeArgs {
        exports: Vec::new(),
        all: None,
        savefile: Some(PathBuf::from(save_text)),
        loose: false,
        coverage: None,
        output: None,
    })
}

/// One export's row: read, or its message when it cannot be.
fn read_row(
    path: &Path,
    save_text: &str,
    output: &Path,
    save: &Result<Option<EditFile>, CliError>,
    catalog: &[CatalogRow],
) -> ReadRow {
    let name = source::source_name(path);
    let label = label_text(&name);
    let key = key_of(path, &name);
    let referee = upgrade::is_referee_export(&name);
    if !referee && save_text.is_empty() {
        return unread_row(key, label);
    }
    let args = UpgradeArgs {
        exports: Vec::new(),
        all: None,
        savefile: (!referee).then(|| PathBuf::from(save_text)),
        loose: false,
        coverage: None,
        output: Some(output.to_path_buf()),
    };
    let result = match upgrade::check_export(path, &args) {
        Err(error) => Err(error.to_string()),
        Ok(invocation) if referee => {
            upgrade::read_export(&invocation, &args, None).map_err(|error| error.to_string())
        }
        Ok(invocation) => match save {
            Err(error) => Err(error.to_string()),
            Ok(save) => upgrade::read_export(&invocation, &args, save.as_ref())
                .map_err(|error| error.to_string()),
        },
    };
    match result {
        Err(text) => ReadRow {
            row: refused_row(key, label, text),
            ready: false,
        },
        Ok(ReadOutcome::Stopped(finding)) => stopped_row(key, label, finding, catalog),
        Ok(ReadOutcome::Read(read)) => read_outcome_row(key, label, &read, referee),
    }
}

/// A team export the Save text leaves unread: its label alone.
fn unread_row(key: String, label: String) -> ReadRow {
    ReadRow {
        row: Row {
            key,
            label: Cell::new(label, CellState::Unchecked),
            id: None,
            body: RowBody::Lines(Vec::new()),
            log_lines: Vec::new(),
        },
        ready: false,
    }
}

/// A read refused before it named a finding — the input missing or not an
/// export, the flags wrong, the save unloadable, a read error: one message
/// line, the label outlined Error.
fn refused_row(key: String, label: String, text: String) -> Row {
    Row {
        key,
        label: Cell {
            outline: Some(Outline::Error),
            ..Cell::new(label, CellState::FullOk)
        },
        id: None,
        body: RowBody::Message {
            text,
            tone: Tone::Error,
            buttons: Vec::new(),
        },
        log_lines: Vec::new(),
    }
}

/// A read that stopped on a finding: one message line naming what the
/// catalog says stopped it, the finding on the label.
fn stopped_row(key: String, label: String, finding: Message, catalog: &[CatalogRow]) -> ReadRow {
    let text = catalog
        .iter()
        .find(|row| row.code == finding.code.code.as_ref())
        .map_or_else(
            || finding.code.code.to_string(),
            |row| row.when.replace('`', ""),
        );
    ReadRow {
        row: Row {
            key,
            label: found_cell(label, vec![finding]),
            id: None,
            body: RowBody::Message {
                text,
                tone: Tone::Error,
                buttons: Vec::new(),
            },
            log_lines: Vec::new(),
        },
        ready: false,
    }
}

/// A read that ended `ReadOutcome::Read`: a referee export's label alone,
/// every finding on it; a team export's label and its Face line, each
/// finding on the cell whose old folder holds it.
fn read_outcome_row(key: String, label: String, read: &ExportRead, referee: bool) -> ReadRow {
    let findings: Vec<Message> = read
        .heading
        .iter()
        .chain(&read.root)
        .chain(&read.steps)
        .chain(&read.fallback)
        .cloned()
        .collect();
    let ready = !findings
        .iter()
        .any(|finding| finding.severity >= Severity::Error);
    if referee {
        return ReadRow {
            row: Row {
                key,
                label: found_cell(label, findings),
                id: None,
                body: RowBody::Lines(Vec::new()),
                log_lines: Vec::new(),
            },
            ready,
        };
    }
    let mut slots: BTreeMap<u8, Vec<Message>> = BTreeMap::new();
    let mut portraits = Vec::new();
    let mut label_messages = Vec::new();
    for finding in findings {
        match place_of(&finding, &read.faces) {
            Place::Slot(slot) => slots.entry(slot).or_default().push(finding),
            Place::Portraits => portraits.push(finding),
            Place::Label => label_messages.push(finding),
        }
    }
    ReadRow {
        row: Row {
            key,
            label: found_cell(label, label_messages),
            id: None,
            body: RowBody::Lines(vec![face_line(read, &slots, portraits)]),
            log_lines: Vec::new(),
        },
        ready,
    }
}

/// Where a finding lands: the slot whose kept face folder holds it, the
/// portraits cell, or the label.
enum Place {
    /// The player slot (1-23) whose face folder the finding's path is or lies in.
    Slot(u8),
    /// The `Portraits/` cell.
    Portraits,
    /// The row's label.
    Label,
}

/// The cell a finding stands on: a `File` or `Folder` scope inside a kept
/// face folder lands on that slot; a path whose first segment is `Portraits`
/// on the portraits cell; every other finding on the label.
fn place_of(finding: &Message, faces: &BTreeMap<u8, String>) -> Place {
    let path = match &finding.scope {
        Scope::File { path, .. } | Scope::Folder { path, .. } => path,
        _ => return Place::Label,
    };
    for (slot, folder) in faces {
        if within(path.as_str(), folder) {
            return Place::Slot(*slot);
        }
    }
    if path
        .segments()
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case("portraits"))
    {
        return Place::Portraits;
    }
    Place::Label
}

/// Whether `path` is `folder` or lies inside it: `folder`, then a `/` or
/// nothing.
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The row's `Face` line: a cell per player slot that has a folder, the
/// portraits count, and the kit positions left empty until the kits line.
fn face_line(
    read: &ExportRead,
    slots: &BTreeMap<u8, Vec<Message>>,
    portraits: Vec<Message>,
) -> Line {
    let players: Vec<Position> = (1..=23)
        .map(|slot| {
            if read.folders.contains_key(&slot) {
                Position::Cell(Box::new(found_cell(
                    format!("{slot:02}"),
                    slots.get(&slot).cloned().unwrap_or_default(),
                )))
            } else {
                Position::Empty
            }
        })
        .collect();
    let mut portrait = found_cell(
        format!("{}/{}", portraits_held(read), read.folders.len()),
        portraits,
    );
    portrait.width = Width::Wide;
    Line {
        name: Some("Face"),
        groups: vec![
            players,
            vec![Position::Cell(Box::new(portrait))],
            vec![Position::Empty; 10],
        ],
    }
}

/// How many of the player folders' slots hold a portrait in the upgraded
/// export: a planned `Portraits/NN.<ext>` naming the slot, or a
/// `portrait.<ext>` planned directly in the slot's folder, each slot once.
fn portraits_held(read: &ExportRead) -> usize {
    let mut held = BTreeSet::new();
    for write in &read.planned {
        let output = match write {
            PlannedWrite::Copy { output, .. } | PlannedWrite::Bytes { output, .. } => output,
        };
        let Some((folder, file)) = output.rsplit_once('/') else {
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

/// A cell in the read's `FullOk` state, outlined by its findings' worst and
/// holding them.
fn found_cell(text: String, messages: Vec<Message>) -> Cell {
    Cell {
        outline: outline_of(&messages),
        messages,
        ..Cell::new(text, CellState::FullOk)
    }
}

/// The ring a cell's findings call for: the worst one's — Error or Fatal red,
/// Warning amber, Info or none no ring.
fn outline_of(messages: &[Message]) -> Option<Outline> {
    match messages.iter().map(|message| message.severity).max() {
        Some(Severity::Error | Severity::Fatal) => Some(Outline::Error),
        Some(Severity::Warning) => Some(Outline::Warning),
        _ => None,
    }
}

/// The row's key: the folder's or archive file's name.
fn key_of(path: &Path, name: &str) -> String {
    path.file_name().map_or_else(
        || name.to_owned(),
        |file| file.to_string_lossy().into_owned(),
    )
}

/// The label's text: the name's `/xx/` team name, else the name itself.
fn label_text(name: &str) -> String {
    team_name(name).map_or_else(|| name.to_owned(), |team| team.to_string())
}

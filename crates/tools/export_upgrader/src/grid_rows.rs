//! The window's read of each listed export: the read `upgrade` makes up to
//! the write, turned into the export grid's rows — one row per export, its
//! label and its Face, Boots and Gloves lines, or one message line when it
//! cannot be read.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use aesthetics_export::{DEFAULT_KIT_ICON, read_colors_txt, team_name};
use egui::Color32;
use export_grid::{
    Cell, CellState, KitIcon, Line, Open, Outline, Position, Row, RowBody, TextSize, Tone, Width,
};
use kit_config::KitSlot;
use pes_savefile::EditFile;
use studio_core::{CatalogRow, CliError, Message, Scope, Severity};

use crate::cli::UpgradeArgs;
use crate::kits;
use crate::messages;
use crate::note;
use crate::players::ItemKind;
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
            unread_row(key_of(path, &name), label_text(&name), path)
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
        return unread_row(key, label, path);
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
            row: refused_row(key, label, text, path),
            ready: false,
        },
        Ok(ReadOutcome::Stopped(finding)) => stopped_row(key, label, finding, catalog, path),
        Ok(ReadOutcome::Read(read)) => read_outcome_row(key, label, &read, referee, path, output),
    }
}

/// A team export the Save text leaves unread: its label alone.
fn unread_row(key: String, label: String, path: &Path) -> ReadRow {
    ReadRow {
        row: Row {
            key,
            label: export_label(Cell::new(label, CellState::Unchecked), path, None),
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
fn refused_row(key: String, label: String, text: String, path: &Path) -> Row {
    Row {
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
    ReadRow {
        row: Row {
            key,
            label: export_label(found_cell(label, vec![finding]), path, None),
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
/// every finding on it; a team export's label and its Face, Boots and
/// Gloves lines, each finding on the one cell its old path belongs to. `path`
/// is the export's own and `output` the folder the run writes into, for the
/// windows' From and To.
fn read_outcome_row(
    key: String,
    label: String,
    read: &ExportRead,
    referee: bool,
    path: &Path,
    output: &Path,
) -> ReadRow {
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
    let to = output
        .file_name()
        .map(|folder| format!("{}/{}", folder.to_string_lossy(), read.output_name));
    if referee {
        return ReadRow {
            row: Row {
                key,
                label: export_label(found_cell(label, findings), path, to),
                id: None,
                body: RowBody::Lines(Vec::new()),
                log_lines: Vec::new(),
            },
            ready,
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
        face_line(read, &face_slots, portraits, &kit_cells, path, &label),
        boots_line(read, &worn, note_path.is_some(), note_cell, &team_files),
        gloves_line(read, &worn, left_out),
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
            log_lines: Vec::new(),
        },
        ready,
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
    /// The player slot (1-23) whose kept face folder the finding's path is
    /// or lies in: the Face line's player position.
    Slot(u8),
    /// A path under `Portraits/`: the Face line's portraits cell.
    Portraits,
    /// The Note's own path: the Boots line's Note cell.
    Note,
    /// A path under `Logo/`, `Common/` or `Collars/`: that file's cell on
    /// the Boots line's kit group.
    TeamFile(&'static str),
    /// A kit config's or texture's slot, or a `kit_without_config`'s `slot`
    /// context: that kit's cell on the Face line.
    Kit(KitSlot),
    /// A path that is or lies in a worn folder's input path: that folder's
    /// cell under each of its wearers, on its kind's line.
    Worn {
        /// Boots or gloves.
        kind: ItemKind,
        /// The folder's wearers' slots.
        wearers: Vec<u8>,
    },
    /// Any other `leftover_dropped`: the Gloves line's left-out cell.
    LeftOut,
    /// Everything else: the row's label.
    Label,
}

/// The cell a finding stands on, the first rule that matches winning: a
/// `kit_without_config` on the kit its `slot` context names; a kept face
/// folder's slot; a worn folder's cell under each wearer; `Portraits/`; a
/// kit config's or texture's slot; the Note's own path; `Logo/`, `Common/`
/// or `Collars/`; any other `leftover_dropped` on the left-out cell; every
/// other finding on the label. First segments compare letter case aside.
fn place_of(finding: &Message, read: &ExportRead, note_path: Option<&str>) -> Place {
    if finding.code.code.as_ref() == messages::Code::KitWithoutConfig.as_str()
        && let Some(slot) = finding
            .context
            .iter()
            .find(|(key, _)| key == "slot")
            .and_then(|(_, value)| KitSlot::parse(value))
    {
        return Place::Kit(slot);
    }
    let path = match &finding.scope {
        Scope::File { path, .. } | Scope::Folder { path, .. } => path.as_str(),
        _ => return Place::Label,
    };
    for (slot, folder) in &read.faces {
        if within(path, folder) {
            return Place::Slot(*slot);
        }
    }
    for folder in &read.worn {
        if within(path, &folder.folder) {
            return Place::Worn {
                kind: folder.kind,
                wearers: folder.wearers.clone(),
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
    }
    if note_path.is_some_and(|note| path == note) {
        return Place::Note;
    }
    for (text, segment) in TEAM_FILES {
        if first.eq_ignore_ascii_case(segment) {
            return Place::TeamFile(text);
        }
    }
    if finding.code.code.as_ref() == messages::Code::LeftoverDropped.as_str() {
        return Place::LeftOut;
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
/// portraits count, and a kit cell per kit the read plans or flags. `path` is
/// the export's own and `label` the row label's text, for the cells' windows.
fn face_line(
    read: &ExportRead,
    slots: &BTreeMap<u8, Vec<Message>>,
    portraits: Vec<Message>,
    kits: &BTreeMap<KitSlot, Vec<Message>>,
    path: &Path,
    label: &str,
) -> Line {
    let archive = source::is_archive(path);
    let players: Vec<Position> = (1..=23)
        .map(|slot| {
            if !read.folders.contains_key(&slot) {
                return Position::Empty;
            }
            let mut cell = found_cell(
                format!("{slot:02}"),
                slots.get(&slot).cloned().unwrap_or_default(),
            );
            cell.title = Some(format!("{label} face {slot:02}"));
            cell.from = read
                .faces
                .get(&slot)
                .map(|face| vec![face.clone()])
                .unwrap_or_default();
            cell.to = read.folders.get(&slot).cloned();
            cell.open = if archive {
                Some(Open::Select(path.to_path_buf()))
            } else {
                read.faces
                    .get(&slot)
                    .map(|face| Open::Folder(path.join(face)))
            };
            Position::Cell(Box::new(cell))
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
            kit_positions(read, kits),
        ],
    }
}

/// The row's `Boots` line: each worn boots folder's ID in four digits under
/// its wearers, the Note cell — or its empty place — in the portraits
/// group, and Logo, Common and Collar on the kit group.
fn boots_line(
    read: &ExportRead,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    has_note: bool,
    note: Vec<Message>,
    team_files: &BTreeMap<&'static str, Vec<Message>>,
) -> Line {
    let portraits = if has_note {
        let mut cell = found_cell("Note".to_owned(), note);
        cell.width = Width::Wide;
        cell.text_size = TextSize::Word;
        Position::Cell(Box::new(cell))
    } else {
        Position::Empty
    };
    item_line(
        read,
        ItemKind::Boots,
        worn,
        vec![portraits],
        team_file_positions(read, team_files),
    )
}

/// The row's `Gloves` line: each worn gloves folder's ID in four digits
/// under its wearers, the cell counting what the upgrade leaves out — or
/// its empty place — in the portraits group, and ten empty kit columns.
fn gloves_line(
    read: &ExportRead,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    left_out: Vec<Message>,
) -> Line {
    let portraits = if left_out.is_empty() {
        Position::Empty
    } else {
        let mut cell = found_cell(format!("{} out", left_out.len()), left_out);
        cell.width = Width::Wide;
        cell.text_size = TextSize::Word;
        Position::Cell(Box::new(cell))
    };
    item_line(
        read,
        ItemKind::Gloves,
        worn,
        vec![portraits],
        vec![Position::Empty; 10],
    )
}

/// A Boots or Gloves line: its players group from the worn folders, then
/// the caller's portraits-group position and kit-group positions.
fn item_line(
    read: &ExportRead,
    kind: ItemKind,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
    middle: Vec<Position>,
    kit_group: Vec<Position>,
) -> Line {
    Line {
        name: Some(match kind {
            ItemKind::Boots => "Boots",
            ItemKind::Gloves => "Gloves",
        }),
        groups: vec![worn_players(read, kind, worn), middle, kit_group],
    }
}

/// A Boots or Gloves line's player positions: under each slot whose save
/// record wears a folder of `kind`, a cell holding the folder's own ID in
/// four digits and the findings on it; `Empty` elsewhere.
fn worn_players(
    read: &ExportRead,
    kind: ItemKind,
    worn: &BTreeMap<(ItemKind, u8), Vec<Message>>,
) -> Vec<Position> {
    let mut cells: BTreeMap<u8, (u32, Vec<Message>)> = BTreeMap::new();
    for folder in read.worn.iter().filter(|folder| folder.kind == kind) {
        for &wearer in &folder.wearers {
            let entry = cells
                .entry(wearer)
                .or_insert_with(|| (folder.id, Vec::new()));
            entry
                .1
                .extend(worn.get(&(kind, wearer)).into_iter().flatten().cloned());
        }
    }
    (1..=23)
        .map(|slot| match cells.get(&slot) {
            Some((id, messages)) => {
                let mut cell = found_cell(format!("{id:04}"), messages.clone());
                cell.text_size = TextSize::Id;
                Position::Cell(Box::new(cell))
            }
            None => Position::Empty,
        })
        .collect()
}

/// The Boots line's kit group: Logo, Common and Collar, each a wide cell —
/// or `EmptyWide` where the export holds no file under that folder — then
/// four empty columns.
fn team_file_positions(
    read: &ExportRead,
    team_files: &BTreeMap<&'static str, Vec<Message>>,
) -> Vec<Position> {
    let mut positions: Vec<Position> = TEAM_FILES
        .into_iter()
        .map(|(text, segment)| {
            if has_segment(read, segment) {
                let mut cell = found_cell(
                    text.to_owned(),
                    team_files.get(text).cloned().unwrap_or_default(),
                );
                cell.width = Width::Wide;
                cell.text_size = TextSize::Word;
                Position::Cell(Box::new(cell))
            } else {
                Position::EmptyWide
            }
        })
        .collect();
    positions.extend(std::iter::repeat_n(Position::Empty, 4));
    positions
}

/// Whether some file of the export has `segment` as its first path
/// segment, letter case aside.
fn has_segment(read: &ExportRead, segment: &str) -> bool {
    read.export.files.iter().any(|file| {
        file.split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case(segment))
    })
}

/// The Face line's kit positions, left to right: a cell where the read
/// plans a write under the kit's folder or a finding lands on it, `Empty`
/// elsewhere.
fn kit_positions(read: &ExportRead, kits: &BTreeMap<KitSlot, Vec<Message>>) -> Vec<Position> {
    KIT_SLOTS
        .iter()
        .map(|slot| {
            let messages = kits.get(slot).cloned().unwrap_or_default();
            if messages.is_empty() && !kit_planned(read, *slot) {
                return Position::Empty;
            }
            let mut cell = found_cell(kit_name(*slot), messages);
            cell.kit_icon = kit_icon(read, *slot);
            Position::Cell(Box::new(cell))
        })
        .collect()
}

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
    read.planned.iter().any(|write| {
        let output = match write {
            PlannedWrite::Copy { output, .. } | PlannedWrite::Bytes { output, .. } => output,
        };
        output.starts_with(&folder)
    })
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

/// The note every cell but the label carries while the export's read left a
/// finding at Error or Fatal (`ready` false): the export is not written until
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

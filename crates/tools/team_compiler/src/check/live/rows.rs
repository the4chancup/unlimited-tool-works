//! The row the grid paints for a checked export: its label, its ID cell and its cells, each
//! holding the findings about it, and the `Layout` that says where a run's tasks and findings
//! land in them.

mod sizes;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use aesthetics_export::{
    AestheticsExportDraft, ExportKind, FileDescriptor, FileKind, FolderDraft,
    ParsedAestheticsExport, PlayerSlot, RefSlot, ResolvedAestheticsExport, ValidatedRoster,
    folder_slot, is_portrait_name, is_referee_marker, kit_textures, logo_parts, portrait_slot,
    split_folder_name,
};
use egui::{Color32, ColorImage};
use export_grid::{
    Cell, CellState, IdCell, KitIcon, Line, Open, Outline, PictureFile, Position, Row, RowBody,
    RowMessage, Tone, TopBox, Width,
};
use kit_config::KitSlot;
use studio_core::{Message, Scope, Severity};
use teams_list::{TeamName, TeamsList};
use vtree::{ScopePath, fold_name};

use self::sizes::{Sizes, sizes, with_size};
use crate::bins::KitMenu;
use crate::id_cell::unknown_team_tooltip;
use crate::reader::{ExportSource, SourceKind};
use crate::row_actions::{RowAction, action_buttons, tag_buttons};
use crate::validation::CheckedSource;

/// What the row of the export named `file_name` (its folder's or archive's name) shows in
/// place of its cells when `message` is one of the two that leave it none: an export whose
/// name says neither `Full` nor `Midcup`, with a button for each, and one in the old layout,
/// which only the Export upgrader reads, with the button that hands it over.
fn row_message(message: &Message, file_name: &str) -> Option<RowMessage> {
    let (tone, text, buttons) = match message.code.code.as_ref() {
        "export_tag_missing" => (Tone::Warning, "Full or Midcup?", tag_buttons(file_name)),
        "export_layout_old" => {
            let upgrade = RowAction::Upgrade.button(file_name);
            (Tone::Error, "Old export format", vec![upgrade])
        }
        _ => return None,
    };
    Some(RowMessage {
        text: text.to_owned(),
        tone,
        buttons,
    })
}

/// What `checked`'s row shows in place of its cells, when a finding leaves it none
/// (`row_message`).
fn in_place_of_cells(checked: &CheckedSource) -> Option<RowMessage> {
    checked
        .messages
        .iter()
        .find_map(|message| row_message(message, &checked.source.file_name))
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

/// The text of `source`'s label: the export's `/xx/` team name, or its display name (the folder's
/// name, or the archive's without its extension) when that starts with no team name.
pub(crate) fn label_text(source: &ExportSource) -> String {
    source
        .team_name
        .as_ref()
        .map_or_else(|| source.display_name.clone(), ToString::to_string)
}

/// `source`'s ID cell, its team's ID read from `teams_list`; a team the list lacks gets a cell the
/// member types its ID into.
fn id_cell(source: &ExportSource, teams_list: &TeamsList) -> IdCell {
    match source
        .team_name
        .as_ref()
        .and_then(|team| teams_list.id_of(team))
    {
        _ if source.is_referees() => IdCell::Blank {
            tooltip: Some("The referee export has no team ID"),
        },
        _ if source.team_name.as_ref().is_some_and(TeamName::is_balls) => {
            IdCell::Blank { tooltip: None }
        }
        Some(id) => IdCell::Known(id.get().to_string()),
        None => IdCell::Missing {
            tooltip: source.team_name.as_ref().map(unknown_team_tooltip),
        },
    }
}

/// The row of an export new to the grid until its first check, shallow or deep, has a result:
/// its label (`label_text`) and its ID (`id_cell`), with no cells and no buttons. It has the key
/// `export_row`'s will have, and its label opens the export as that one's will: a compile picked
/// from the grid finds the export there.
pub(super) fn unread_row(source: &ExportSource, teams_list: &TeamsList) -> Row {
    let open = match source.kind {
        SourceKind::Folder => Open::Folder(source.path.clone()),
        SourceKind::Zip | SourceKind::SevenZ => Open::Select(source.path.clone()),
    };
    Row {
        key: source.file_name.clone(),
        label: Cell {
            place: source.file_name.clone(),
            open: Some(open),
            ..Cell::new(label_text(source), CellState::Unchecked)
        },
        id: Some(id_cell(source, teams_list)),
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

/// Whether `row` shows a shallow check (`validation::shallow_check`).
pub(super) fn shows_shallow(row: &Row) -> bool {
    row.label.state == CellState::PartialOk
}

/// Whether `row` shows a deep check.
pub(super) fn shows_deep(row: &Row) -> bool {
    row.label.state == CellState::FullOk
}

/// `checked`'s row: its label (`label_text`), its ID (`id_cell`, from `teams_list`) and its cells,
/// partial-ok when the check was `shallow` (`validation::shallow_check`) and full-ok otherwise.
/// An export whose listing was not parsed (a balls export, an archive that cannot be read) has no
/// cells. A disabled export's row is off, its cells those of its listing. The row is keyed by
/// the export's folder or archive name. Its log lines, which the label's Copy messages copies, are
/// its findings as the log shows them, headed by the label, when one is a Warning or worse, and
/// none otherwise: every export the check identifies carries an Info, and a clean export has
/// nothing to send its member. Also gives the row's `Layout`, `None` for a row with no cells — one
/// showing a message in place of them, or its label alone: where a run's tasks and findings land.
pub(super) fn export_row(
    checked: CheckedSource,
    teams_list: &TeamsList,
    shallow: bool,
) -> (Row, Option<Layout>) {
    let source = &checked.source;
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
        shallow,
    };
    // An export whose listing was not parsed shows no box: nothing is known of its files.
    // Nor does a `.7z` whose check read no pictures: the window cannot read them itself, since
    // it would decompress the whole archive again for each.
    let has_boxes = match source.kind {
        SourceKind::Folder | SourceKind::Zip => checked.parsed.is_some(),
        SourceKind::SevenZ => checked.pictures.is_some(),
    };
    let logo = logo_file(&checked, source.is_referees());
    let boxes = has_boxes.then(|| Boxes {
        export: &source.path,
        logo,
        pictures: checked.pictures.as_ref(),
    });
    let name = label_text(source);
    let id = id_cell(source, teams_list);
    let message = in_place_of_cells(&checked);
    let mut layout = cells_layout(&checked);
    if checked.resolved.is_some()
        && let Some(layout) = &mut layout
    {
        layout.kit_menus = checked.kit_menus;
    }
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
    let label = Cell {
        place: source.file_name.clone(),
        open: Some(disk.root()),
        top: boxes.as_ref().map_or(TopBox::Empty, Boxes::label),
        ..cell(name, label, shallow, false)
    };
    let mut row = Row {
        key: source.file_name.clone(),
        label: with_size(label, sizes.as_ref().map(|sizes| &sizes.label)),
        id: Some(id),
        body,
        actions,
        choice: None,
        tick: None,
        off,
        log_lines: Vec::new(),
    };
    row.log_lines = export_grid::lines_to_send(&export_grid::row_log_lines(&row).0);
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
    /// Whether its check was the shallow one, whose cells draw the partial-ok ("Shallow check
    /// done (archive)") state.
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

/// A cell showing `text` for `messages`: checked (partial-ok when the check was `shallow`),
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

/// `menu` as a kit's cell shows it.
pub(crate) fn kit_icon(menu: &KitMenu) -> KitIcon {
    KitIcon {
        number: menu.icon,
        colors: menu.colors.map(|[r, g, b]| Color32::from_rgb(r, g, b)),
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
    /// [`CheckedSource::kit_menus`] where the layout is a validated export's; empty for one drawn
    /// from a listing alone.
    kit_menus: BTreeMap<KitSlot, KitMenu>,
}

/// The layout of the cells of `checked`'s row, its `kit_menus` left empty; `None` for a row with
/// no cells.
fn cells_layout(checked: &CheckedSource) -> Option<Layout> {
    if in_place_of_cells(checked).is_some() {
        return None;
    }
    // Validation gives every export it resolves its listing too, so none is without one.
    let listed = draft_layout(checked.parsed.as_ref()?);
    Some(match &checked.resolved {
        Some(resolved) => with_dropped(resolved_layout(resolved), listed),
        // A dropped export has no validated roster: its cells are its listing's folders.
        None => listed,
    })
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
    // A set, since a roster file may give a folder the same slot on two of its lines.
    let mut slots: BTreeMap<usize, BTreeSet<u8>> = BTreeMap::new();
    match &parsed.raw_roster {
        Some(roster) => {
            for entry in &roster.entries {
                let (Some(slot), Some(name)) = (entry.slot.and_then(in_range), &entry.folder_name)
                else {
                    continue;
                };
                let named = |folder: &FolderDraft| fold_name(folder.path.name()) == fold_name(name);
                if let Some(index) = draft.players.iter().position(named) {
                    slots.entry(index).or_default().insert(slot);
                }
            }
        }
        None => {
            for (index, folder) in draft.players.iter().enumerate() {
                if let Some(slot) = folder_slot(folder.path.name()) {
                    slots.entry(index).or_default().insert(slot.get());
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
            if let Some(slot) = portrait_slot(file) {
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
                let main = kit_textures(kit)
                    .find(|file| stem(file.path.name()).eq_ignore_ascii_case("kit"))?;
                Some((kit_folder_slot(kit)?, main.clone()))
            })
            .collect()
    };
    Layout {
        players: slots
            .into_iter()
            .map(|(index, slots)| (draft.players[index].path.clone(), Vec::from_iter(slots)))
            .collect(),
        kits: draft
            .kits
            .iter()
            .filter_map(|kit| Some((kit_folder_slot(kit)?, kit.path.clone())))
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

/// The slot the name of the kit folder `kit` claims, read as validation reads it: `p1` for
/// `p1 - Home`. `None` for a name that claims none.
pub(crate) fn kit_folder_slot(kit: &FolderDraft) -> Option<KitSlot> {
    let (head, _) = split_folder_name(kit.path.name());
    KitSlot::parse(head)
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

/// The files the boxes of `checked`'s row name, each once, by its `source` path: the one
/// standing for the export (`logo_file`) and, when the row has cells, the portraits and the
/// kits' main textures.
pub(crate) fn pictured_files(checked: &CheckedSource) -> BTreeSet<String> {
    let logo = logo_file(checked, checked.source.is_referees());
    let layout = cells_layout(checked);
    let in_cells = layout.iter().flat_map(|layout| {
        let portraits = layout.portrait_files.values();
        portraits.chain(layout.kit_textures.values())
    });
    logo.iter()
        .chain(in_cells)
        .map(|file| file.source.as_str().to_owned())
        .collect()
}

/// What an export's top boxes show: its files as pictures, and the file standing for the
/// export (`logo_file`). `export_row` says which exports have none.
struct Boxes<'a> {
    /// The export's folder or archive.
    export: &'a Path,
    /// The logo, or a referee export's marker.
    logo: Option<FileDescriptor>,
    /// The pictures a `.7z`'s check read ([`CheckedSource::pictures`]); `None` for a folder or a
    /// `.zip`, whose files the window reads.
    pictures: Option<&'a BTreeMap<String, Arc<ColorImage>>>,
}

impl Boxes<'_> {
    /// `file`, a file of the export, as a box names it, with the picture the check read of it
    /// when there is one. Its `path` is the file's `source`: an entry name for an archive, and
    /// the path on disk for a folder, which differs from the export's own under a folder layer
    /// the listing flattened.
    fn picture(&self, file: &FileDescriptor) -> PictureFile {
        let path = file.source.as_str();
        PictureFile {
            export: self.export.to_owned(),
            path: path.to_owned(),
            kept: self
                .pictures
                .and_then(|pictures| pictures.get(path))
                .cloned(),
        }
    }

    /// The logo, or a referee export's marker, as a box names it.
    fn logo(&self) -> Option<PictureFile> {
        self.logo.as_ref().map(|file| self.picture(file))
    }

    /// A label's box: the logo.
    fn label(&self) -> TopBox {
        TopBox::Logo(self.logo())
    }

    /// A player's box: his `portrait` and the logo.
    fn player(&self, portrait: Option<&FileDescriptor>) -> TopBox {
        TopBox::Player {
            portrait: portrait.map(|file| self.picture(file)),
            logo: self.logo(),
        }
    }

    /// A kit's box: its main `texture`, or nothing without one.
    fn kit(&self, texture: Option<&FileDescriptor>) -> TopBox {
        texture.map_or(TopBox::Empty, |file| TopBox::Picture(self.picture(file)))
    }

    /// The portraits cell's box: `portraits` in slot order, and the logo.
    fn portraits<'a>(&self, portraits: impl Iterator<Item = Option<&'a FileDescriptor>>) -> TopBox {
        TopBox::Portraits {
            portraits: portraits
                .map(|portrait| portrait.map(|file| self.picture(file)))
                .collect(),
            logo: self.logo(),
        }
    }
}

/// The portrait in the listing of the player at `slot`, in `folder`: a `portrait.*` texture
/// directly in his folder, else the `Portraits/` file that is his slot's ([`portrait_slot`]).
fn draft_portrait<'a>(
    parsed: &'a ParsedAestheticsExport,
    folder: &'a FolderDraft,
    slot: u8,
) -> Option<&'a FileDescriptor> {
    let in_folder = folder.files.iter().find(|file| {
        file.path.parent().as_ref() == Some(&folder.path)
            && file.kind == FileKind::Texture
            && is_portrait_name(file.path.name())
    });
    let in_portraits = || {
        parsed
            .draft
            .portraits
            .iter()
            .find(|file| portrait_slot(file).map(PlayerSlot::get) == Some(slot))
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
                    let measured = folder.and_then(|folder| sizes.players.get(folder));
                    let cell = Cell {
                        top: boxes.map_or(TopBox::Empty, |boxes| boxes.player(portrait)),
                        ..disk.cell(format!("{slot:02}"), messages, blocked, folder)
                    };
                    Position::Cell(Box::new(with_size(cell, measured)))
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
            let cell = Cell {
                width: Width::Wide,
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
            };
            Position::Cell(Box::new(with_size(cell, sizes.portraits.as_ref())))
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
                let measured = folder.and_then(|folder| sizes.kits.get(folder));
                let cell = Cell {
                    kit_icon: layout.kit_menus.get(slot).map(kit_icon),
                    top: boxes.map_or(TopBox::Empty, |boxes| boxes.kit(texture)),
                    ..disk.cell((*text).to_owned(), messages, blocked, folder)
                };
                Position::Cell(Box::new(with_size(cell, measured)))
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
mod tests;

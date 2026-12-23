//! A referee export's lines: a cell per slot its list names, over two lines,
//! then the list, the marker, `Common` and the count of what is left out.

use std::collections::BTreeMap;

use export_grid::{Line, Open, Position};
use studio_core::{Message, Scope};

use super::{carried_position, finding_path, left_out_position, root_cell, slot_cell, within};
use crate::carried::under;
use crate::messages::Code;
use crate::referees::{find_refs_txt, folder_name};
use crate::upgrade::ExportRead;

/// Where a finding lands: the first rule that matches wins.
enum Place {
    /// A path that is or lies in a slot's folder, the old one or the output's:
    /// the cell of every slot the list gives that folder to. Or one line of the
    /// output's list: its slot's cell.
    Slots(Vec<u8>),
    /// The list's own path, or a line of it with no slot in the row.
    List,
    /// The marker's path, in any letter case.
    Marker,
    /// A path under `Common/`.
    Common,
    /// Any other `leftover_dropped`: the count of what is left out.
    LeftOut,
    /// Everything else: the row's label.
    Label,
}

/// The row's two lines, and the findings that belong on its label. `label` is
/// the row label's text, for the cells' windows.
pub(super) fn lines(
    read: &ExportRead,
    findings: Vec<Message>,
    label: &str,
) -> (Vec<Line>, Vec<Message>) {
    let list = find_refs_txt(&read.export.files)
        .expect("the read of a referee export stops when it finds no list");
    let mut slots: BTreeMap<u8, Vec<Message>> = BTreeMap::new();
    let mut on_list = Vec::new();
    let mut on_marker = Vec::new();
    let mut on_common = Vec::new();
    let mut left_out = Vec::new();
    let mut on_label = Vec::new();
    for finding in findings {
        match place_of(&finding, read, list) {
            Place::Slots(sharing) => {
                for slot in sharing {
                    slots.entry(slot).or_default().push(finding.clone());
                }
            }
            Place::List => on_list.push(finding),
            Place::Marker => on_marker.push(finding),
            Place::Common => on_common.push(finding),
            Place::LeftOut => left_out.push(finding),
            Place::Label => on_label.push(finding),
        }
    }
    let mut files = vec![
        marker_position(read, on_marker, label),
        carried_position(read, ("Common", "common"), on_common, label),
    ];
    files.extend(std::iter::repeat_n(Position::Empty, 6));
    let lines = vec![
        Line {
            name: Some("Refs"),
            groups: vec![
                slot_positions(read, 1, &slots, list, label),
                vec![list_position(read, list, on_list, label)],
                files,
            ],
        },
        Line {
            name: None,
            groups: vec![
                slot_positions(read, 24, &slots, list, label),
                vec![left_out_position(left_out, label)],
                vec![Position::Empty; 10],
            ],
        },
    ];
    (lines, on_label)
}

/// The cell a finding stands on, [`Place`]'s rules in order; `list` is the
/// list's path.
fn place_of(finding: &Message, read: &ExportRead, list: &str) -> Place {
    if let Scope::RosterEntry { slot, .. } = &finding.scope {
        let slot = slot.and_then(|slot| u8::try_from(slot).ok());
        return match slot {
            Some(slot) if read.referees.contains_key(&slot) => Place::Slots(vec![slot]),
            _ => Place::List,
        };
    }
    let Some(path) = finding_path(finding) else {
        return Place::Label;
    };
    let sharing: Vec<u8> = read
        .referees
        .iter()
        .filter(|(_, folder)| {
            let folder = folder.as_deref();
            folder.is_some_and(|folder| within(path, folder) || within(path, &output_of(folder)))
        })
        .map(|(slot, _)| *slot)
        .collect();
    if !sharing.is_empty() {
        Place::Slots(sharing)
    } else if path == list {
        Place::List
    } else if is_marker(path) {
        Place::Marker
    } else if under(path, "common").is_some() {
        Place::Common
    } else if finding.code.code.as_ref() == Code::LeftoverDropped.as_str() {
        Place::LeftOut
    } else {
        Place::Label
    }
}

/// The output's folder for a slot's `folder`.
fn output_of(folder: &str) -> String {
    format!("Players/{}", folder_name(folder))
}

/// Whether `path` is the root's `ref_marker.dds`, in any letter case.
fn is_marker(path: &str) -> bool {
    path.eq_ignore_ascii_case("ref_marker.dds")
}

/// A line's 23 player positions, slot `first` at the left: a cell for a slot
/// the list names, `Empty` for any other.
fn slot_positions(
    read: &ExportRead,
    first: u8,
    messages: &BTreeMap<u8, Vec<Message>>,
    list: &str,
    label: &str,
) -> Vec<Position> {
    (first..first + 23)
        .map(|slot| {
            let Some(folder) = read.referees.get(&slot) else {
                return Position::Empty;
            };
            let messages = messages.get(&slot).cloned().unwrap_or_default();
            let folder = folder.as_deref();
            let to = folder.map(output_of);
            let mut cell = slot_cell(read, slot, "referee", messages, folder, to, label);
            cell.notes
                .extend(folder.and_then(|folder| shared_note(read, folder, list)));
            Position::Cell(Box::new(cell))
        })
        .collect()
}

/// The note on the cells of the slots that share `folder`, naming them all;
/// `None` for a folder of one slot.
fn shared_note(read: &ExportRead, folder: &str, list: &str) -> Option<String> {
    let slots: Vec<String> = read
        .referees
        .iter()
        .filter(|(_, other)| other.as_deref() == Some(folder))
        .map(|(slot, _)| format!("{slot:02}"))
        .collect();
    (slots.len() > 1).then(|| format!("{list} gives this folder to slots {}.", slots.join(", ")))
}

/// The list's cell, `list` its path. Its To is the `players.txt` made from it,
/// which a list that is not UTF-8 gives none of.
fn list_position(read: &ExportRead, list: &str, messages: Vec<Message>, label: &str) -> Position {
    let to = read
        .root_files
        .iter()
        .find(|(name, _)| *name == "players.txt")
        .map(|(name, _)| (*name).to_owned());
    let cell = root_cell(read, "List", messages, list, to, Open::Select, label);
    Position::Cell(Box::new(cell))
}

/// The marker's cell, or `EmptyWide` when the export holds none. It is copied
/// under its own name.
fn marker_position(read: &ExportRead, messages: Vec<Message>, label: &str) -> Position {
    let Some(marker) = read.export.files.iter().find(|file| is_marker(file)) else {
        return Position::EmptyWide;
    };
    let to = Some(marker.clone());
    let cell = root_cell(read, "Marker", messages, marker, to, Open::Select, label);
    Position::Cell(Box::new(cell))
}

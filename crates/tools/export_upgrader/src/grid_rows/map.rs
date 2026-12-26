//! An export's map for the Files look, made from its row, so that both looks say
//! the same: a box stands for the cells that are read from its folder or file, or
//! written to it.

use export_grid::{Cell, ExportMap, MapBox, MapKind, MapLine, Place, Row, cell_places};

use super::{FACE_EMPTY, KIT_COLORS, KIT_SHARED, kind_word};
use crate::players::ItemKind;
use crate::upgrade;

/// `row`'s map. It has no box while its export is not read, nor when the row holds
/// a message in place of its cells.
pub(crate) fn map_of(row: &Row) -> ExportMap {
    let mut map = ExportMap {
        old_name: format!("old_exports/{}", row.key),
        old: Vec::new(),
        upgraded: Vec::new(),
        lines: Vec::new(),
    };
    let middle = |line| cells(row, line, 1).next();
    if upgrade::is_referee_export(&row.key) {
        let missing = referees(&mut map, row);
        if let Some((_, place, list)) = middle(0) {
            let list = team_file(&mut map, place, list);
            if let Some(list) = list {
                map.old[list].cells.extend(missing);
            }
        }
        for (_, place, cell) in cells(row, 0, 2) {
            team_file(&mut map, place, cell);
        }
        left_out(&mut map, middle(1));
    } else {
        players(&mut map, row);
        kits(&mut map, row);
        if let Some((_, place, cell)) = middle(1) {
            team_file(&mut map, place, cell);
        }
        if let Some((_, place, cell)) = middle(0) {
            portraits(&mut map, place, cell);
        }
        for (_, place, cell) in cells(row, 1, 2) {
            team_file(&mut map, place, cell);
        }
        left_out(&mut map, middle(2));
    }
    map
}

/// The cells of `row`'s line `line` in its column group `group`, left to right, each
/// with its index in the group and its place.
fn cells(row: &Row, line: usize, group: usize) -> impl Iterator<Item = (usize, Place, &Cell)> {
    cell_places(row).filter_map(move |(place, cell)| match place {
        Place::Position {
            line: at_line,
            group: at_group,
            index,
        } if (at_line, at_group) == (line, group) => Some((index, place, cell)),
        Place::Position { .. } | Place::Label => None,
    })
}

/// The place among `boxes` of the one that reads `text`, made with `kind` when there
/// is none yet. It stands for the cell at `place` too from now on.
fn box_of(boxes: &mut Vec<MapBox>, text: &str, kind: MapKind, place: Place) -> usize {
    let at = boxes.iter().position(|known| known.text == text);
    let at = at.unwrap_or_else(|| {
        boxes.push(MapBox {
            text: text.to_owned(),
            note: None,
            kind,
            cells: Vec::new(),
            ends_section: false,
        });
        boxes.len() - 1
    });
    if !boxes[at].cells.contains(&place) {
        boxes[at].cells.push(place);
    }
    at
}

/// Adds the line from the old box `from` to the upgraded box `to`, once.
fn line(map: &mut ExportMap, from: usize, to: usize, information: bool) {
    let line = MapLine {
        from,
        to,
        information,
    };
    if !map.lines.contains(&line) {
        map.lines.push(line);
    }
}

/// The last of `boxes`, if any, ends a section.
fn end_section(boxes: &mut [MapBox]) {
    if let Some(last) = boxes.last_mut() {
        last.ends_section = true;
    }
}

/// Adds `text` to the note of `noted`, after a comma when it has one.
fn add_note(noted: &mut MapBox, text: &str) {
    match &mut noted.note {
        Some(note) => {
            note.push_str(", ");
            note.push_str(text);
        }
        None => noted.note = Some(text.to_owned()),
    }
}

/// A team's players, then their boots and gloves: each face folder to its player's
/// own, and each boots or gloves folder to the player folder of every wearer. One that
/// stays shared goes to its shared folder too, which the link in a wearer's folder
/// names. One nothing of which is written still sets something in its wearer's
/// settings, so its line is information. So is an empty face folder's, which gives its
/// player no face.
fn players(map: &mut ExportMap, row: &Row) {
    let mut folders = [None; 23];
    for (index, place, cell) in cells(row, 0, 0) {
        let Some(to) = &cell.to else { continue };
        let folder = box_of(&mut map.upgraded, to, MapKind::Players, place);
        folders[index] = Some(folder);
        if let Some(from) = cell.from.first() {
            let empty = from.strip_suffix(FACE_EMPTY);
            let face = box_of(&mut map.old, empty.unwrap_or(from), MapKind::Players, place);
            line(map, face, folder, empty.is_some());
            match empty {
                Some(_) => add_note(&mut map.old[face], "empty"),
                None => add_note(&mut map.upgraded[folder], "face"),
            }
        }
    }
    end_section(&mut map.old);
    end_section(&mut map.upgraded);
    for (at_line, kind) in [(1, ItemKind::Boots), (2, ItemKind::Gloves)] {
        for (index, place, cell) in cells(row, at_line, 0) {
            let Some(from) = cell.from.first() else {
                continue;
            };
            let item = box_of(&mut map.old, from, MapKind::Items, place);
            let Some(folder) = folders[index] else {
                continue;
            };
            let Some(to) = &cell.to else {
                line(map, item, folder, true);
                continue;
            };
            line(map, item, folder, false);
            map.upgraded[folder].cells.push(place);
            let Some((_, link)) = to
                .strip_prefix(&map.upgraded[folder].text)
                .and_then(|rest| rest.split_once('/'))
            else {
                add_note(&mut map.upgraded[folder], kind_word(kind));
                continue;
            };
            add_note(&mut map.upgraded[folder], link);
            let name = link.strip_suffix(&format!(".{}", kind_word(kind)));
            let name = name.unwrap_or(link);
            let shared = format!("{}/{name}", kind.shared_top());
            let shared = box_of(&mut map.upgraded, &shared, MapKind::Items, place);
            line(map, item, shared, false);
            let wearer = match map.upgraded[shared].note {
                Some(_) => format!("{:02}", index + 1),
                None => format!("worn by {:02}", index + 1),
            };
            add_note(&mut map.upgraded[shared], &wearer);
        }
    }
    end_section(&mut map.old);
    end_section(&mut map.upgraded);
}

/// The kits: `Kit Configs/` and `Kit Textures/`, each to the folder of every kit with a
/// file from it, and `Kit Textures/` to the folder of the textures every kit shares, which
/// each kit's To names after the kit's own. A kit with no To has no folder, and stands in
/// the boxes it is read from. A kit whose colors the Note gives has a line from the Note,
/// which is information. A kit that the Note alone gives stands in the Note's box when its
/// colors cannot be read.
fn kits(map: &mut ExportMap, row: &Row) {
    let mut inputs = Vec::new();
    let mut colors = Vec::new();
    let mut sharing = Vec::new();
    for (_, place, cell) in cells(row, 0, 2) {
        let kit = cell.to.as_ref().map(|to| {
            let own = match to.split_once(", ") {
                Some((own, shared)) => {
                    sharing.push((shared, place));
                    own
                }
                None => to,
            };
            let kit = box_of(&mut map.upgraded, own, MapKind::Kits, place);
            add_note(&mut map.upgraded[kit], &cell.text);
            kit
        });
        for from in &cell.from {
            match from.strip_suffix(KIT_COLORS) {
                Some(note) => colors.push((note, kit, place)),
                // Every other file of a kit is in a folder.
                None if !from.contains('/') => colors.push((from, None, place)),
                None => {
                    let folder = from.split('/').next().unwrap_or(from);
                    let written_to = kit.filter(|_| !from.ends_with(KIT_SHARED));
                    inputs.push((format!("{folder}/"), written_to, place));
                }
            }
        }
    }
    let mut shared_textures = None;
    for (folder, place) in sharing {
        let shared = box_of(&mut map.upgraded, folder, MapKind::Kits, place);
        map.upgraded[shared].note = Some("textures every kit shares".to_owned());
        shared_textures = Some(shared);
    }
    end_section(&mut map.upgraded);
    // `Kit Configs/` above `Kit Textures/`, whichever the first kit is read from.
    inputs.sort_by(|(one, ..), (other, ..)| one.cmp(other));
    for (folder, written_to, place) in inputs {
        let input = box_of(&mut map.old, &folder, MapKind::Kits, place);
        if let Some(kit) = written_to {
            line(map, input, kit, false);
        }
        if let Some(shared) = shared_textures
            && folder.eq_ignore_ascii_case("Kit Textures/")
        {
            line(map, input, shared, false);
        }
    }
    // The Note's own cell: the one on the Boots line.
    if let Some((_, place, _)) = cells(row, 1, 1).next() {
        for (text, kit, kit_place) in colors {
            let note = box_of(&mut map.old, text, MapKind::TeamFiles, place);
            match kit {
                Some(kit) => line(map, note, kit, true),
                None => {
                    box_of(&mut map.old, text, MapKind::TeamFiles, kit_place);
                }
            }
        }
    }
}

/// One of the team's files, or a folder of its own that is carried over. Returns the
/// place of its old box.
fn team_file(map: &mut ExportMap, place: Place, cell: &Cell) -> Option<usize> {
    let from = cell.from.first()?;
    let file = box_of(&mut map.old, from, MapKind::TeamFiles, place);
    if let Some(to) = &cell.to {
        let to = box_of(&mut map.upgraded, to, MapKind::TeamFiles, place);
        line(map, file, to, false);
    }
    Some(file)
}

/// The portraits' folder. Portraits kept in the players' own folders need no box, but
/// for one that holds a finding: it stands on the upgraded side alone.
fn portraits(map: &mut ExportMap, place: Place, cell: &Cell) {
    let folder = cell.from.first().map(|from| {
        let text = format!("{from}/");
        box_of(&mut map.old, &text, MapKind::TeamFiles, place)
    });
    if cell.to.is_some() || (folder.is_none() && !cell.messages.is_empty()) {
        let to = box_of(&mut map.upgraded, "Portraits/", MapKind::TeamFiles, place);
        if let Some(folder) = folder {
            line(map, folder, to, false);
        }
    }
}

/// Each file or folder the upgrade leaves out, to one box that says so.
fn left_out(map: &mut ExportMap, count: Option<(usize, Place, &Cell)>) {
    let Some((_, place, cell)) = count else {
        return;
    };
    end_section(&mut map.old);
    end_section(&mut map.upgraded);
    let out = box_of(&mut map.upgraded, "Not carried", MapKind::LeftOut, place);
    map.upgraded[out].note = Some("left out, listed in the log".to_owned());
    for from in &cell.from {
        let left = box_of(&mut map.old, from, MapKind::LeftOut, place);
        line(map, left, out, false);
    }
}

/// A referee export's folders, each to its folder in the upgraded export, which names
/// the slots the list gives it to. Returns the cells of the slots whose folder the
/// export lacks. They stand in the list's box: the line that names each is what to fix.
fn referees(map: &mut ExportMap, row: &Row) -> Vec<Place> {
    let mut missing = Vec::new();
    let mut slots: Vec<Vec<String>> = Vec::new();
    for (_, place, cell) in cells(row, 0, 0).chain(cells(row, 1, 0)) {
        let (Some(from), Some(to)) = (cell.from.first(), &cell.to) else {
            missing.push(place);
            continue;
        };
        let old = box_of(&mut map.old, from, MapKind::Players, place);
        let upgraded = box_of(&mut map.upgraded, to, MapKind::Players, place);
        line(map, old, upgraded, false);
        slots.resize_with(map.upgraded.len(), Vec::new);
        slots[upgraded].push(cell.text.clone());
    }
    for (folder, slots) in map.upgraded.iter_mut().zip(slots) {
        let word = if slots.len() > 1 { "slots" } else { "slot" };
        folder.note = Some(format!("{word} {}", slots.join(", ")));
    }
    end_section(&mut map.old);
    end_section(&mut map.upgraded);
    missing
}

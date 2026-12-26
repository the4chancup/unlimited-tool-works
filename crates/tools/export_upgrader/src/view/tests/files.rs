//! The Files look: each export's map, made from the cells of its row.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use export_grid::{ExportMap, MapBox, MapKind, Position, Row, RowBody, cell_places};
use pes_version::PesVersion;

use super::coverage::pick;
use super::detail::shared_back_window;
use super::referee::{REFS, full_window, read_window as referee_window};
use super::{
    KIT_NOTE, Window, draw_empty, fixture_export, game_save, grid_row, minimal_old_export, open,
    planned_outputs, read_directly, read_to_end, wear,
};
use crate::grid_rows::map_of;

/// The map of the export keyed `key`.
fn map<'a>(w: &'a Window, key: &str) -> &'a ExportMap {
    let rows = w.tool.reads.rows();
    let at = rows.iter().position(|row| row.key == key);
    &w.tool.reads.maps()[at.unwrap_or_else(|| panic!("no row keyed {key}"))]
}

/// `map`'s lines in the order of their boxes, each as `<old box> > <upgraded box>`,
/// with a `?` in place of the `>` for a line of information.
fn lines(map: &ExportMap) -> Vec<String> {
    let mut lines: Vec<_> = map.lines.iter().collect();
    lines.sort_by_key(|line| (line.from, line.to));
    let text = |line: &export_grid::MapLine| {
        let arrow = if line.information { '?' } else { '>' };
        let (from, to) = (&map.old[line.from], &map.upgraded[line.to]);
        format!("{} {arrow} {}", from.text, to.text)
    };
    lines.into_iter().map(text).collect()
}

/// `boxes`, each as `<text> | <note>`, and a `--` after each that ends a section.
fn column(boxes: &[MapBox]) -> Vec<String> {
    let mut column = Vec::new();
    for shown in boxes {
        column.push(match &shown.note {
            Some(note) => format!("{} | {note}", shown.text),
            None => shown.text.clone(),
        });
        if shown.ends_section {
            column.push("--".to_owned());
        }
    }
    column
}

/// The texts of the cells of `row` that the box reading `text` stands for.
fn cells_of(row: &Row, boxes: &[MapBox], text: &str) -> Vec<String> {
    let shown = boxes.iter().find(|shown| shown.text == text);
    let shown = shown.unwrap_or_else(|| panic!("no box reads {text:?}"));
    let cell = |place| {
        let found = cell_places(row).find(|(at, _)| at == place);
        found.expect("a box stands for cells of its row").1
    };
    shown
        .cells
        .iter()
        .map(|place| cell(place).text.clone())
        .collect()
}

/// Every cell of `row` with a finding has a box in `map`, but for the label.
fn assert_each_finding_has_a_box(row: &Row, map: &ExportMap) {
    for (place, cell) in cell_places(row).skip(1) {
        let mut boxes = map.old.iter().chain(&map.upgraded);
        assert!(
            cell.messages.is_empty() || boxes.any(|shown| shown.cells.contains(&place)),
            "{} has a finding and no box",
            cell.text
        );
    }
}

/// A team export with a folder of each kind, on a save where slot 05 wears boots 430
/// and gloves 432, slots 03 and 04 boots 431, and slot 06 boots 434, a folder with no
/// model in it. Its first kit, the keeper's, has a texture and no config.
fn team_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let config = fs::read(fixtures.join("kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin")).unwrap();
    fixture_export(
        &w,
        "co Spring",
        &[
            ("co Note.txt", KIT_NOTE.as_bytes()),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", &config),
            ("Kit Textures/u0XXXg1.dds", b"kit"),
            ("Kit Textures/u0XXXp1.dds", b"kit"),
            ("Faces/XXX05 - Ann/face_high.fmdl", b"face"),
            ("Faces/XXX03 - Bob/face_high.fmdl", b"face"),
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Boots/k0431 - Clogs/boots.fmdl", b"boots"),
            ("Boots/k0434/readme.txt", b"no model"),
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Portraits/player_XXX05.dds", b"portrait"),
            ("Common/sock.dds", b"sock"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let wears = [
        (71405, 430, 432),
        (71403, 431, 0),
        (71404, 431, 0),
        (71406, 434, 0),
    ];
    wear(&save, &wears);
    draw_empty(&mut w);
    read_to_end(&mut w);
    w
}

#[test]
fn a_team_s_map_joins_each_old_folder_to_every_place_it_goes() {
    let w = team_window("files_team");
    let map = map(&w, "co Spring");
    assert_eq!(map.old_name, "old_exports/co Spring");
    assert_eq!(
        column(&map.old),
        [
            "Faces/XXX03 - Bob",
            "Faces/XXX05 - Ann",
            "--",
            "Boots/k0431 - Clogs",
            "Boots/k0430 - Crocs",
            "Boots/k0434",
            "Gloves/g0432 - Mitts",
            "--",
            "Kit Configs/",
            "Kit Textures/",
            "co Note.txt",
            "Portraits/",
            "Logo",
            "Common",
            "--",
            "Other/readme.txt",
        ]
    );
    assert_eq!(
        column(&map.upgraded),
        [
            "Players/03 - Bob | face, Clogs.boots",
            "Players/04 - Clogs | Clogs.boots",
            "Players/05 - Ann | face, boots, gloves",
            "Players/06 - PLACEHOLDER",
            "--",
            "Boots/Clogs | worn by 03, 04",
            "--",
            "Kits/g1 | GK",
            "Kits/p1 | K1",
            "Kits/p2 | K2",
            "--",
            "Portraits/",
            "logo.png",
            "Common",
            "--",
            "Not carried | left out, listed in the log",
        ]
    );
    assert_eq!(
        lines(map),
        [
            "Faces/XXX03 - Bob > Players/03 - Bob",
            "Faces/XXX05 - Ann > Players/05 - Ann",
            "Boots/k0431 - Clogs > Players/03 - Bob",
            "Boots/k0431 - Clogs > Players/04 - Clogs",
            "Boots/k0431 - Clogs > Boots/Clogs",
            "Boots/k0430 - Crocs > Players/05 - Ann",
            "Boots/k0434 ? Players/06 - PLACEHOLDER",
            "Gloves/g0432 - Mitts > Players/05 - Ann",
            "Kit Configs/ > Kits/p1",
            "Kit Textures/ > Kits/g1",
            "Kit Textures/ > Kits/p1",
            "co Note.txt ? Kits/g1",
            "co Note.txt ? Kits/p1",
            "co Note.txt ? Kits/p2",
            "Portraits/ > Portraits/",
            "Logo > logo.png",
            "Common > Common",
            "Other/readme.txt > Not carried",
        ]
    );
}

#[test]
fn a_team_s_boxes_stand_for_the_cells_of_what_they_hold() {
    let w = team_window("files_team_cells");
    let row = grid_row(&w, "co Spring");
    let map = map(&w, "co Spring");
    let old = |text: &str| cells_of(row, &map.old, text);
    let upgraded = |text: &str| cells_of(row, &map.upgraded, text);
    assert_eq!(old("Faces/XXX05 - Ann"), ["05"]);
    assert_eq!(old("Boots/k0431 - Clogs"), ["0431", "0431"], "each wearer");
    assert_eq!(old("Kit Configs/"), ["K1"], "the one kit read from it");
    assert_eq!(old("co Note.txt"), ["Note"]);
    assert_eq!(old("Other/readme.txt"), ["1 out"]);
    assert_eq!(upgraded("Players/05 - Ann"), ["05", "0430", "0432"]);
    assert_eq!(
        upgraded("Players/06 - PLACEHOLDER"),
        ["06"],
        "0434 is not in it"
    );
    assert_eq!(upgraded("Boots/Clogs"), ["0431", "0431"]);
    assert_eq!(upgraded("Not carried"), ["1 out"]);
    assert_each_finding_has_a_box(row, map);

    let kind = |boxes: &[MapBox], text: &str| {
        let shown = boxes.iter().find(|shown| shown.text == text);
        shown.expect("a box reads it").kind
    };
    for (boxes, text, expected) in [
        (&map.old, "Faces/XXX05 - Ann", MapKind::Players),
        (&map.upgraded, "Players/05 - Ann", MapKind::Players),
        (&map.old, "Gloves/g0432 - Mitts", MapKind::Items),
        (&map.upgraded, "Boots/Clogs", MapKind::Items),
        (&map.old, "Kit Textures/", MapKind::Kits),
        (&map.upgraded, "Kits/p1", MapKind::Kits),
        (&map.old, "co Note.txt", MapKind::TeamFiles),
        (&map.old, "Portraits/", MapKind::TeamFiles),
        (&map.upgraded, "Portraits/", MapKind::TeamFiles),
        (&map.old, "Logo", MapKind::TeamFiles),
        (&map.upgraded, "logo.png", MapKind::TeamFiles),
        (&map.old, "Other/readme.txt", MapKind::LeftOut),
        (&map.upgraded, "Not carried", MapKind::LeftOut),
    ] {
        assert_eq!(kind(boxes, text), expected, "{text}");
    }
}

#[test]
fn the_textures_every_kit_shares_have_a_box_after_the_kits() {
    let (w, save) = shared_back_window("files_shared_textures");
    let map = map(&w, "co Spring");
    let read = read_directly(&w, "co Spring", &save);
    // What the upgrade writes under `Kits/` is what the boxes name.
    let written = planned_outputs(&read).into_iter().filter_map(|output| {
        let (folder, _) = output.rsplit_once('/')?;
        folder.starts_with("Kits/").then_some(folder)
    });
    let written: BTreeSet<&str> = written.collect();
    let kits = map.upgraded.iter();
    let kits: Vec<_> = kits.filter(|shown| shown.kind == MapKind::Kits).collect();
    let named: BTreeSet<&str> = kits.iter().map(|shown| shown.text.as_str()).collect();
    assert_eq!(named, written);

    let kits: Vec<MapBox> = kits.into_iter().cloned().collect();
    assert_eq!(
        column(&kits),
        [
            "Kits/g1 | GK",
            "Kits/p1 | K1",
            "Kits/p2 | K2",
            "Kits/all | textures every kit shares",
            "--",
        ]
    );
    assert_eq!(
        lines(map)
            .into_iter()
            .filter(|line| line.starts_with("Kit "))
            .collect::<Vec<_>>(),
        [
            "Kit Configs/ > Kits/g1",
            "Kit Configs/ > Kits/p1",
            "Kit Configs/ > Kits/p2",
            // The first kit alone has a texture of its own too.
            "Kit Textures/ > Kits/p1",
            "Kit Textures/ > Kits/all",
        ]
    );
    let row = grid_row(&w, "co Spring");
    assert_eq!(cells_of(row, &map.upgraded, "Kits/all"), ["GK", "K1", "K2"]);
    assert_eq!(cells_of(row, &map.upgraded, "Kits/p1"), ["K1"]);
    assert_eq!(cells_of(row, &map.old, "Kit Textures/"), ["GK", "K1", "K2"]);

    // A member may spell the folder in another case.
    let mut row = row.clone();
    let RowBody::Lines(row_lines) = &mut row.body else {
        panic!("a read export is lines")
    };
    for position in row_lines
        .iter_mut()
        .flat_map(|line| &mut line.groups)
        .flatten()
    {
        if let Position::Cell(cell) = position {
            for from in &mut cell.from {
                *from = from.replace("Kit Textures/", "kit textures/");
            }
        }
    }
    let respelled = lines(&map_of(&row));
    assert!(respelled.contains(&"kit textures/ > Kits/all".to_owned()));
}

/// Members empty a player's face folder so that his full-body model shows no face.
#[test]
fn an_empty_face_folder_gives_its_player_no_face() {
    let mut w = open("files_empty_face", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Faces/XXX03 - Cat/face_high.fmdl", b"face"),
            // A folder whose only file is in a folder inside it is not empty.
            ("Faces/XXX04 - Dan/Common/face_high.fmdl", b"face"),
            ("Boots/k0430 - FBM/boots.fmdl", b"boots"),
        ],
    );
    let faces = w.root.join("old_exports/co Spring/Faces");
    fs::create_dir(faces.join("XXX05 - Bob")).unwrap();
    // A folder that holds folders alone is as empty.
    fs::create_dir_all(faces.join("XXX06 - Ann/Common")).unwrap();
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71405, 430, 0)]);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let map = map(&w, "co Spring");
    let players = |boxes: &[MapBox]| {
        let players = boxes.iter().filter(|shown| shown.kind == MapKind::Players);
        column(&players.cloned().collect::<Vec<_>>())
    };
    assert_eq!(
        players(&map.old),
        [
            "Faces/XXX03 - Cat",
            "Faces/XXX04 - Dan",
            "Faces/XXX05 - Bob | empty",
            "Faces/XXX06 - Ann | empty",
            "--",
        ]
    );
    assert_eq!(
        players(&map.upgraded),
        [
            "Players/03 - Cat | face",
            "Players/04 - Dan | face",
            "Players/05 - Bob | boots",
            "Players/06 - Ann",
            "--",
        ]
    );
    let to_players = lines(map)
        .into_iter()
        .filter(|line| line.contains(" Players/"));
    assert_eq!(
        to_players.collect::<Vec<_>>(),
        [
            "Faces/XXX03 - Cat > Players/03 - Cat",
            "Faces/XXX04 - Dan > Players/04 - Dan",
            "Faces/XXX05 - Bob ? Players/05 - Bob",
            "Faces/XXX06 - Ann ? Players/06 - Ann",
            "Boots/k0430 - FBM > Players/05 - Bob",
        ]
    );
}

/// A config that cannot be read, and a texture left out of a kit nothing else gives.
#[test]
fn a_kit_with_nothing_to_write_stands_in_the_folder_of_its_file_alone() {
    let mut w = open("files_kit_unwritten", PesVersion::Pes21);
    let files: [(&str, &[u8]); 2] = [
        ("Kit Configs/XXX_DEF_5th_realUni.bin", b"bad"),
        ("Kit Textures/u0XXXp4.ftex", b"left"),
    ];
    fixture_export(&w, "co Spring", &files);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let (row, map) = (grid_row(&w, "co Spring"), map(&w, "co Spring"));
    assert_eq!(cells_of(row, &map.old, "Kit Configs/"), ["K5"]);
    assert_eq!(cells_of(row, &map.old, "Kit Textures/"), ["K4"]);
    assert_each_finding_has_a_box(row, map);
    let kit_lines = lines(map)
        .into_iter()
        .filter(|line| line.starts_with("Kit "));
    assert_eq!(kit_lines.collect::<Vec<_>>(), [""; 0]);
    for unwritten in ["Kits/p4", "Kits/p5"] {
        assert!(map.upgraded.iter().all(|shown| shown.text != unwritten));
    }
}

/// A kit that the Note alone gives, whose colors cannot be read.
#[test]
fn a_kit_the_note_alone_gives_stands_in_the_note_s_box_when_its_colors_cannot_be_read() {
    let mut w = open("files_kit_bad_colors", PesVersion::Pes21);
    let note = KIT_NOTE.replace("035 035 035", "035 035 O35");
    assert_ne!(note, KIT_NOTE, "premise: a mistyped color");
    fixture_export(&w, "co Spring", &[("co Note.txt", note.as_bytes())]);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let (row, map) = (grid_row(&w, "co Spring"), map(&w, "co Spring"));
    assert_eq!(cells_of(row, &map.old, "co Note.txt"), ["Note", "K2"]);
    assert_each_finding_has_a_box(row, map);
    let shown = map.old.iter().map(|shown| shown.text.as_str());
    assert_eq!(shown.filter(|text| text.contains("Note")).count(), 1);
    assert!(map.upgraded.iter().all(|shown| shown.text != "Kits/p2"));
}

/// Portraits kept in the players' own folders go nowhere of their own.
#[test]
fn portraits_with_no_folder_have_a_box_only_for_a_finding() {
    let w = team_window("files_portraits");
    let mut row = grid_row(&w, "co Spring").clone();
    let finding = row.label.messages.first().expect("the tag's line").clone();
    let RowBody::Lines(lines) = &mut row.body else {
        panic!("a read export is lines")
    };
    let Position::Cell(portraits) = &mut lines[0].groups[1][0] else {
        panic!("the portraits' cell")
    };
    portraits.from.clear();
    portraits.to = None;
    portraits.messages.clear();
    let boxes = |row: &Row| {
        let map = map_of(row);
        let reads = |boxes: &[MapBox]| boxes.iter().any(|shown| shown.text == "Portraits/");
        [reads(&map.old), reads(&map.upgraded)]
    };
    let clean = row.clone();
    let RowBody::Lines(lines) = &mut row.body else {
        panic!("a read export is lines")
    };
    if let Position::Cell(portraits) = &mut lines[0].groups[1][0] {
        portraits.messages.push(finding);
    }
    assert_eq!(
        [boxes(&clean), boxes(&row)],
        [[false, false], [false, true]]
    );
}

#[test]
fn a_referee_s_map_has_a_box_per_folder_that_names_its_slots() {
    let w = full_window("files_refs", &[]);
    let map = map(&w, REFS);
    let upgraded = column(&map.upgraded);
    assert_eq!(upgraded[5], "Players/referee 6 | slot 06");
    assert_eq!(upgraded[6], "Players/arbiter | slots 07, 12");
    assert_eq!(upgraded[33], "Players/referee 35 | slot 35");
    assert_eq!(
        upgraded[34..],
        [
            "--",
            "players.txt",
            "Ref_Marker.dds",
            "Common",
            "--",
            "Not carried | left out, listed in the log",
        ]
    );
    let old = column(&map.old);
    assert_eq!(old[6], "Players/arbiter");
    assert_eq!(
        old[34..],
        [
            "--",
            "Refs.txt",
            "Ref_Marker.dds",
            "common",
            "--",
            "refs Note.txt",
        ]
    );
    let lines = lines(map);
    assert_eq!(lines.len(), 38, "one for each old box: {lines:?}");
    assert_eq!(lines[6], "Players/arbiter > Players/arbiter");
    assert_eq!(lines[34], "Refs.txt > players.txt");
    let row = grid_row(&w, REFS);
    assert_eq!(cells_of(row, &map.old, "Players/arbiter"), ["07", "12"]);
    assert_eq!(cells_of(row, &map.old, "Refs.txt"), ["List"]);
}

#[test]
fn a_slot_whose_folder_is_missing_stands_in_the_list_s_box() {
    let list = b"1 arbiter\n2 whistle\n30 offside\n";
    let files: [(&str, &[u8]); 2] = [("refs.txt", list), ("Players/arbiter/boots.fmdl", b"boots")];
    let w = referee_window("files_refs_missing", &files);
    let (row, map) = (grid_row(&w, REFS), map(&w, REFS));
    assert_eq!(cells_of(row, &map.old, "refs.txt"), ["List", "02", "30"]);
    assert_each_finding_has_a_box(row, map);
}

#[test]
fn an_export_with_no_cells_has_a_map_with_no_box() {
    // No save: the team's export is not read.
    let mut w = open("files_unread", PesVersion::Pes21);
    minimal_old_export(&w, "co Spring", "/co/");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let map = map(&w, "co Spring");
    assert_eq!(map.old_name, "old_exports/co Spring");
    assert!(map.old.is_empty() && map.upgraded.is_empty() && map.lines.is_empty());
}

#[test]
fn a_read_of_one_export_gives_that_export_s_map_again() {
    let mut w = open("files_one_read", PesVersion::Pes21);
    for name in ["co Spring", "co Winter"] {
        minimal_old_export(&w, name, "/co/");
    }
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let left = |w: &Window, name: &str| {
        let boxes = map(w, name).old.iter();
        boxes.filter(|shown| shown.kind == MapKind::LeftOut).count()
    };
    assert_eq!([left(&w, "co Spring"), left(&w, "co Winter")], [1, 1]);
    for name in ["co Spring", "co Winter"] {
        let more = w.root.join("old_exports").join(name).join("Other/more.txt");
        fs::write(more, b"x").unwrap();
    }
    pick(&mut w, 1, "Midcup");
    read_to_end(&mut w);
    assert_eq!([left(&w, "co Spring"), left(&w, "co Winter")], [1, 2]);
}

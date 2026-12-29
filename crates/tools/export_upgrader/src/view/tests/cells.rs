//! What a read export's cells hold: its players' lines, its kits and its team files, the
//! findings on each, and the space between two exports.

use std::fs;
use std::path::Path;

use export_grid::{CellState, Open, Outline, Position, RowBody, Width};
use pes_version::PesVersion;

use super::{
    KIT_NOTE, at, bad_note_window, button, draw_empty, dropped_at, findings_of, fixture_export,
    game_save, grid_row, minimal_old_export, old_export, open, painted_size, planned_outputs,
    read_directly, read_to_end, wear,
};

// The scenario's Grid half:
// EU-GUI-01
#[test]
fn a_read_export_s_face_line_holds_its_slots_and_portraits() {
    let mut w = open("view_read_face", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);

    let row = grid_row(&w, "co Spring");
    assert_eq!(row.label.text, "/co/");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines, not a message: {:?}", row.body)
    };
    assert_eq!(lines.len(), 3, "the Face, Boots and Gloves lines");
    assert_eq!(
        lines.iter().map(|line| line.name).collect::<Vec<_>>(),
        [Some("Face"), Some("Boots"), Some("Gloves")]
    );
    let line = &lines[0];
    assert_eq!(line.name, Some("Face"));
    assert_eq!(line.groups.len(), 3, "players, portraits, kits");
    let players = &line.groups[0];
    assert_eq!(players.len(), 23);
    let Position::Cell(slot) = &players[4] else {
        panic!("slot 5's position holds a cell: {players:?}")
    };
    assert_eq!(slot.text, "05", "the slot in two digits");
    assert_eq!(slot.state, CellState::FullOk);
    assert_eq!(slot.outline, None, "slot 5's folder read clean");
    for (index, position) in players.iter().enumerate() {
        if index != 4 {
            assert!(
                matches!(position, Position::Empty),
                "position {index} is empty: {position:?}"
            );
        }
    }
    let portraits = &line.groups[1];
    assert_eq!(portraits.len(), 1, "the portraits group holds one position");
    let Position::Cell(portraits) = &portraits[0] else {
        panic!("the portraits position holds a cell")
    };
    assert_eq!(portraits.width, Width::Wide);
    assert_eq!(
        portraits.text, "1/1",
        "one player folder, one portrait held"
    );
    let kits = &line.groups[2];
    assert_eq!(kits.len(), 10, "the kit group holds ten positions");
    for (index, position) in kits.iter().enumerate() {
        if index < 4 {
            let Position::Cell(cell) = position else {
                panic!("kit position {index} holds a cell: {position:?}")
            };
            assert_eq!(cell.text, ["GK", "K1", "K2", "K3"][index]);
            assert!(
                cell.messages
                    .iter()
                    .any(|message| message.code.code.as_ref() == "kit_without_config"),
                "kit position {index} holds its kit_without_config: {:?}",
                cell.messages
            );
        } else {
            assert!(
                matches!(position, Position::Empty),
                "kit position {index} is empty: {position:?}"
            );
        }
    }
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "a kit's finding is on its cell alone: {:?}",
        row.label.messages
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "a ready export enables Upgrade"
    );

    // A second window: `co Autumn`'s face folder holds no portrait but its
    // `Portraits/player_XXX05.dds` does — the planned `Portraits/05.dds` is
    // the portrait the cell counts.
    let mut w = open("view_read_portraits_dir", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Autumn");
    let faces = export.join("Faces/XXX05 - A");
    fs::create_dir_all(&faces).unwrap();
    fs::write(faces.join("face_diff.bin"), b"diff").unwrap();
    fs::create_dir_all(export.join("Portraits")).unwrap();
    fs::write(export.join("Portraits/player_XXX05.dds"), b"portrait").unwrap();
    crate::test_support::complete_old_with_a_face(&export);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // The premise: the read's planned writes hold `Portraits/05.dds`.
    let read = read_directly(&w, "co Autumn", &save);
    let planned = planned_outputs(&read);
    assert!(planned.contains(&"Portraits/05.dds"), "{planned:?}");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Autumn");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the portraits position holds a cell")
    };
    assert_eq!(portraits.text, "1/1", "the Portraits/ portrait counts once");
}

// The scenario's count cell:
// EU-GUI-02
#[test]
fn a_finding_lands_on_the_cell_whose_old_folder_holds_it() {
    let mut w = open("view_read_finding", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // Written after `old_export`'s completion: a stray file in slot 5's face
    // folder, a leftover Warning on that slot's cell, and the folder's archive
    // beside it, which is not in the folder though its path begins with it.
    let faces = w.root.join("old_exports/co Spring/Faces");
    fs::write(faces.join("XXX05 - A/old.bak"), b"bak").unwrap();
    fs::write(faces.join("XXX05 - A.7z"), b"archive").unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(slot) = &lines[0].groups[0][4] else {
        panic!("slot 5's position holds a cell")
    };
    assert_eq!(slot.outline, Some(Outline::Warning));
    assert!(
        dropped_at(&slot.messages, "Faces/XXX05 - A/old.bak"),
        "the face folder's leftover lands on its slot's cell: {:?}",
        slot.messages
    );
    for path in ["Other/readme.txt", "Faces/XXX05 - A.7z"] {
        assert!(
            !dropped_at(&slot.messages, path),
            "{path} is not the slot's"
        );
    }
    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "2 out");
    for path in ["Other/readme.txt", "Faces/XXX05 - A.7z"] {
        assert!(
            dropped_at(&left_out.messages, path),
            "{path} lands on the left-out cell: {:?}",
            left_out.messages
        );
    }
    assert!(
        !dropped_at(&row.label.messages, "Other/readme.txt"),
        "the Other folder's leftover is not on the label"
    );

    // A Note whose colour entry does not read: an Error on the Note cell,
    // and no export ready, so Upgrade stays disabled.
    let mut w = bad_note_window("view_read_note_error");
    let row = grid_row(&w, "co BadNote");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert_eq!(note.text, "Note");
    assert_eq!(note.outline, Some(Outline::Error));
    assert!(
        note.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "unmigrated_content"),
        "the Note's unreadable entry is on the Note cell: {:?}",
        note.messages
    );
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "unmigrated_content"),
        "the Note's unreadable entry is not on the label: {:?}",
        row.label.messages
    );
    assert_ne!(
        row.label.outline,
        Some(Outline::Error),
        "the label is not outlined Error"
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "no export is ready"
    );
}

// EU-GUI-13
#[test]
fn the_boots_and_gloves_lines_hold_each_wearer_s_folder_id() {
    let mut w = open("view_read_worn", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Boots/k0431/boots.fmdl", b"boots"),
            ("Boots/k0431/boots - Copy.fmdl", b"copy"),
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Gloves/g0432 - Mitts/glove_r.fmdl", b"glove_r"),
            ("Gloves/g0432 - Mitts/glove_l - Copy.fmdl", b"copy"),
            ("Boots/k0433/boots.fmdl", b"boots"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // `/co/`'s slot `n` is player `71400 + n`: slot 05 wears boots 430 and
    // gloves 432, slots 03 and 04 boots 431.
    wear(
        &save,
        &[(71405, 430, 432), (71403, 431, 0), (71404, 431, 0)],
    );
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    assert_eq!(
        lines.iter().map(|line| line.name).collect::<Vec<_>>(),
        [Some("Face"), Some("Boots"), Some("Gloves")]
    );

    let boots = &lines[1].groups[0];
    assert_eq!(boots.len(), 23);
    for (index, position) in boots.iter().enumerate() {
        match index {
            2 | 3 => {
                let Position::Cell(cell) = position else {
                    panic!("position {index} holds 0431's cell: {position:?}")
                };
                assert_eq!(cell.text, "0431", "the folder's own ID in four digits");
                assert_eq!(cell.outline, Some(Outline::Warning));
                assert!(
                    dropped_at(&cell.messages, "Boots/k0431/boots - Copy.fmdl"),
                    "the shared folder's stray lands on each wearer's cell: {:?}",
                    cell.messages
                );
            }
            4 => {
                let Position::Cell(cell) = position else {
                    panic!("position 4 holds 0430's cell: {position:?}")
                };
                assert_eq!(cell.text, "0430");
                assert_eq!(cell.outline, None, "0430 read clean: {:?}", cell.messages);
                assert!(cell.messages.is_empty(), "{:?}", cell.messages);
            }
            _ => assert!(
                matches!(position, Position::Empty),
                "position {index} is empty: {position:?}"
            ),
        }
    }

    let gloves = &lines[2].groups[0];
    assert_eq!(gloves.len(), 23);
    for (index, position) in gloves.iter().enumerate() {
        if index == 4 {
            let Position::Cell(cell) = position else {
                panic!("position 4 holds 0432's cell: {position:?}")
            };
            assert_eq!(cell.text, "0432");
            assert_eq!(cell.outline, Some(Outline::Warning));
            assert!(
                dropped_at(&cell.messages, "Gloves/g0432 - Mitts/glove_l - Copy.fmdl"),
                "the gloves' stray lands on their cell: {:?}",
                cell.messages
            );
        } else {
            assert!(
                matches!(position, Position::Empty),
                "gloves position {index} is empty: {position:?}"
            );
        }
    }

    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.width, Width::Wide);
    assert_eq!(left_out.text, "2 out");
    assert_eq!(left_out.outline, Some(Outline::Warning));
    for path in ["Other/readme.txt", "Boots/k0433/boots.fmdl"] {
        assert!(
            dropped_at(&left_out.messages, path),
            "{path} is left out: {:?}",
            left_out.messages
        );
    }
    assert_eq!(left_out.messages.len(), 2, "{:?}", left_out.messages);
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "leftover_dropped"),
        "no leftover_dropped lands on the label: {:?}",
        row.label.messages
    );

    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert_eq!(note.text, "Note");
    assert_eq!(note.width, Width::Wide);
    let kits = &lines[1].groups[2];
    // Three wide positions span six columns, then four empty ones: ten.
    assert_eq!(kits.len(), 7);
    let Position::Cell(logo) = &kits[0] else {
        panic!("the kit group's first position holds the Logo cell")
    };
    assert_eq!(logo.text, "Logo");
    assert_eq!(logo.width, Width::Wide);
    assert!(
        matches!(kits[1], Position::EmptyWide),
        "the export has no Common, whose place stays empty: {:?}",
        kits[1]
    );
    let Position::Cell(collar) = &kits[2] else {
        panic!("the kit group's third position holds the Collar cell")
    };
    assert_eq!(collar.text, "Collar");
    for (index, position) in kits.iter().enumerate().skip(3) {
        assert!(
            matches!(position, Position::Empty),
            "kit position {index} is empty: {position:?}"
        );
    }
    let kits = &lines[2].groups[2];
    assert_eq!(kits.len(), 10);
    assert!(
        kits.iter()
            .all(|position| matches!(position, Position::Empty)),
        "the Gloves line has no kit cell: {kits:?}"
    );
}

// Two players wear gloves that no folder is numbered for, and the one folder nobody wears has
// the name of the first's face folder: it is given to both, and each is told why he has it.
// EU-GUI-13
#[test]
fn a_finding_that_names_a_wearer_of_a_folder_stands_on_his_cell_alone() {
    let mut w = open("view_read_wearers", PesVersion::Pes21);
    let files: [(&str, &[u8]); 3] = [
        ("Faces/XXX05 - Mitts/face.fmdl", b"face"),
        ("Gloves/g2799 - Mitts/glove_l.fmdl", b"glove_l"),
        ("Gloves/g2799 - Mitts/glove_l - Copy.fmdl", b"copy"),
    ];
    fixture_export(&w, "co Spring", &files);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71405, 0, 2500), (71406, 0, 2500)]);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let gloves = &lines[2].groups[0];
    for (index, slot) in [(4, "05"), (5, "06")] {
        let Position::Cell(cell) = &gloves[index] else {
            panic!("slot {slot} wears the folder: {:?}", gloves[index])
        };
        let messages = cell.messages.iter();
        let named: Vec<_> = messages
            .filter(|message| message.code.code == "wearer_by_name")
            .flat_map(|message| &message.context)
            .filter(|(key, _)| key == "slot")
            .map(|(_, named)| named.as_str())
            .collect();
        assert_eq!(named, [slot], "his own alone");
        let stray = "Gloves/g2799 - Mitts/glove_l - Copy.fmdl";
        assert!(dropped_at(&cell.messages, stray), "{slot}: the folder's");
    }
    // Each one's line in the log acts for his own cell.
    let lines = w.tool.lines.iter().zip(&w.tool.read_cells);
    let of_wearers = lines.filter(|(line, _)| {
        let code = line.code.as_ref();
        code.is_some_and(|code| code.code == "wearer_by_name")
    });
    let places: Vec<_> = of_wearers.map(|(_, cell)| cell.place).collect();
    let gloves_of = |index| export_grid::Place::Position {
        line: 2,
        group: 0,
        index,
    };
    assert_eq!(places, [gloves_of(4), gloves_of(5)]);
}

// The save has nobody wear the folder's own ID, so no cell's window may say that it does.
// EU-GUI-13
#[test]
fn a_paired_folder_s_note_says_that_its_wearers_wear_another_id() {
    let one = "Paired with player 05, who wears another ID in the save:";
    let two = "Paired with players 05, 06, who wear another ID in the save:";
    let moved = "they move into his folder.";
    let linked = "the folder stays shared, a link in his folder.";
    let each = "the folder stays shared, a link in each player's folder.";
    for (test, wearers, clash, who, place) in [
        ("view_paired_moved", &[71405][..], false, one, moved),
        ("view_paired_linked", &[71405][..], true, one, linked),
        ("view_paired_shared", &[71405, 71406][..], false, two, each),
    ] {
        let mut w = open(test, PesVersion::Pes21);
        let mut files: Vec<(&str, &[u8])> = vec![("Gloves/g2799 - Mitts/glove_l.fmdl", b"glove_l")];
        if clash {
            // Another file where his folder would take the gloves': they stay shared.
            files.push(("Faces/XXX05 - A/glove_l.fmdl", b"face"));
        }
        fixture_export(&w, "co Spring", &files);
        let save = game_save(&w.documents, PesVersion::Pes21, None);
        let worn: Vec<_> = wearers.iter().map(|&player| (player, 0, 2500)).collect();
        wear(&save, &worn);
        draw_empty(&mut w);
        read_to_end(&mut w);

        let row = grid_row(&w, "co Spring");
        let RowBody::Lines(lines) = &row.body else {
            panic!("{test}: a read export is lines: {:?}", row.body)
        };
        let gloves = lines[2].groups[0].iter();
        let notes: Vec<_> = gloves
            .filter_map(|position| match position {
                Position::Cell(cell) => Some(&cell.notes),
                _ => None,
            })
            .collect();
        assert_eq!(notes.len(), wearers.len(), "{test}: a cell for each wearer");
        let note = format!("{who} {place}");
        for of_cell in notes {
            assert!(of_cell.contains(&note), "{test}: {of_cell:?}");
        }
    }
}

#[test]
fn the_ids_and_the_team_files_cells_take_the_drafts_text_sizes() {
    let mut w = open("view_read_text_sizes", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Gloves/g0432 - Mitts/glove_r.fmdl", b"glove_r"),
            ("Common/old.bak", b"bak"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71405, 430, 432)]);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);

    for (text, size) in [
        ("0430", 9.0),
        ("0432", 9.0),
        ("Note", 10.0),
        ("Logo", 10.0),
        ("Common", 10.0),
        ("Collar", 10.0),
        ("1 out", 10.0),
        ("05", 11.0),
        ("0/1", 11.0),
    ] {
        assert_eq!(painted_size(&w, text), size, "{text}'s font size");
    }
}

#[test]
fn the_kit_cells_show_each_kit_s_colours_and_icon() {
    let mut w = open("view_read_kit_cells", PesVersion::Pes21);
    let config = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin"),
    )
    .unwrap();
    // The fixture Note's `Kit Colours:` section alone, its 2nd player entry
    // numbered 7 and its 3rd player entry gone, CRLF line ends.
    fixture_export(
        &w,
        "co Spring",
        &[
            ("co Note.txt", KIT_NOTE.as_bytes()),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", config.as_slice()),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: `Kits/p2/icon_7` is planned; `kit_without_config` names
    // p2 and g1, never p1, whose config the export holds.
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        planned_outputs(&read).contains(&"Kits/p2/icon_7"),
        "the planned writes hold Kits/p2/icon_7: {:?}",
        planned_outputs(&read)
    );
    let findings = findings_of(&read);
    let without_config = |slot: &str| {
        findings.iter().any(|message| {
            message.code.code.as_ref() == "kit_without_config"
                && message
                    .context
                    .iter()
                    .any(|(key, value)| key == "slot" && value == slot)
        })
    };
    assert!(without_config("p2"), "p2 has no config");
    assert!(without_config("g1"), "g1 has no config");
    assert!(!without_config("p1"), "p1's config is in the export");
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let kits = &lines[0].groups[2];
    let kit_cell = |index: usize| {
        let Position::Cell(cell) = &kits[index] else {
            panic!("kit position {index} holds a cell: {:?}", kits[index])
        };
        cell
    };
    let gk = kit_cell(0);
    assert_eq!(gk.text, "GK");
    let icon = gk.kit_icon.as_ref().expect("GK's colors.txt is planned");
    assert_eq!(icon.number, 3, "no icon marker: the default icon");
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(0, 0, 0),
            egui::Color32::from_rgb(0, 0, 0)
        ]
    );
    assert_eq!(gk.outline, Some(Outline::Warning));
    assert!(
        gk.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "GK holds its kit_without_config: {:?}",
        gk.messages
    );

    let k1 = kit_cell(1);
    assert_eq!(k1.text, "K1");
    let icon = k1.kit_icon.as_ref().expect("K1's colors.txt is planned");
    assert_eq!(icon.number, 3);
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(35, 110, 61),
            egui::Color32::from_rgb(198, 198, 198)
        ]
    );
    assert!(
        !k1.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "K1's config is in the export: {:?}",
        k1.messages
    );

    let k2 = kit_cell(2);
    assert_eq!(k2.text, "K2");
    let icon = k2.kit_icon.as_ref().expect("K2's colors.txt is planned");
    assert_eq!(icon.number, 7, "the entry's ` - 7` is the icon marker");
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(35, 35, 35),
            egui::Color32::from_rgb(113, 147, 83)
        ]
    );
    assert!(
        k2.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "K2 holds its kit_without_config: {:?}",
        k2.messages
    );

    for (index, position) in kits.iter().enumerate().skip(3) {
        assert!(
            matches!(position, Position::Empty),
            "kit position {index} is empty: {position:?}"
        );
    }
    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert!(
        !note
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "no kit_without_config lands on the Note cell: {:?}",
        note.messages
    );
}

#[test]
fn a_finding_on_a_kit_or_a_team_file_lands_on_its_cell() {
    let mut w = open("view_read_file_cells", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Kit Configs/XXX/XXX_DEF_5th_realUni.bin", b"bad"),
            ("Kit Textures/u0XXXp2.ftex", b"bad"),
            ("Kit Textures/sub/u0XXXp2.dds", b"left"),
            ("Kit Textures/u0XXXp4.ftex", b"left"),
            ("Logo/old.bak", b"bak"),
            ("Common/old.bak", b"bak"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: an Error on the undecodable config and one on the
    // undecodable texture, a `leftover_dropped` on each `old.bak`, on the
    // texture in a side folder and on the texture of a kit the Note gives no
    // entry, and no write planned under `Kits/p5/`, which it gives none either.
    let read = read_directly(&w, "co Spring", &save);
    let findings = findings_of(&read);
    let scoped_error = |path: &str| {
        findings
            .iter()
            .copied()
            .any(|message| message.severity >= studio_core::Severity::Error && at(message, path))
    };
    assert!(
        scoped_error("Kit Configs/XXX/XXX_DEF_5th_realUni.bin"),
        "an Error at the config's path: {findings:?}"
    );
    assert!(
        scoped_error("Kit Textures/u0XXXp2.ftex"),
        "an Error at the texture's path: {findings:?}"
    );
    for path in [
        "Logo/old.bak",
        "Common/old.bak",
        "Collars/old.bak",
        "Kit Textures/sub/u0XXXp2.dds",
        "Kit Textures/u0XXXp4.ftex",
    ] {
        assert!(
            findings.iter().copied().any(|message| {
                message.code.code.as_ref() == "leftover_dropped" && at(message, path)
            }),
            "a leftover_dropped at {path}: {findings:?}"
        );
    }
    assert!(
        !planned_outputs(&read)
            .iter()
            .any(|output| output.starts_with("Kits/p5/")),
        "no write is planned under Kits/p5/: {:?}",
        planned_outputs(&read)
    );
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let kits = &lines[0].groups[2];
    let Position::Cell(k5) = &kits[5] else {
        panic!("K5 holds a cell for its config's finding: {:?}", kits[5])
    };
    assert_eq!(k5.text, "K5");
    assert_eq!(k5.outline, Some(Outline::Error));
    assert!(
        k5.messages.iter().any(|message| {
            message.severity >= studio_core::Severity::Error
                && at(message, "Kit Configs/XXX/XXX_DEF_5th_realUni.bin")
        }),
        "K5 holds the config's finding: {:?}",
        k5.messages
    );
    assert_eq!(k5.messages.len(), 1, "and no other: {:?}", k5.messages);
    assert_eq!(k5.from, ["Kit Configs/XXX/XXX_DEF_5th_realUni.bin"]);
    assert_eq!(k5.to, None, "nothing of it is written");
    let Position::Cell(k4) = &kits[4] else {
        panic!("K4 holds a cell for its texture's leftover: {:?}", kits[4])
    };
    assert!(
        dropped_at(&k4.messages, "Kit Textures/u0XXXp4.ftex"),
        "K4 holds its texture's leftover: {:?}",
        k4.messages
    );
    assert_eq!(k4.from, ["Kit Textures/u0XXXp4.ftex"]);
    assert_eq!(k4.to, None, "nothing of it is written");
    let texture = "old_exports/co Spring/Kit Textures/u0XXXp4.ftex";
    assert_eq!(k4.open, Some(Open::Select(w.root.join(texture))));
    let Position::Cell(k2) = &kits[2] else {
        panic!("K2 holds a cell for its texture's finding: {:?}", kits[2])
    };
    assert!(
        k2.messages
            .iter()
            .any(|message| at(message, "Kit Textures/u0XXXp2.ftex")),
        "K2 holds the texture's finding: {:?}",
        k2.messages
    );
    assert!(
        k2.from
            .iter()
            .any(|line| line == "Kit Textures/u0XXXp2.ftex"),
        "beside what is written for it: {:?}",
        k2.from
    );
    let left = "Kit Textures/sub/u0XXXp2.dds";
    assert!(
        dropped_at(&k2.messages, left),
        "K2 holds the side folder's leftover: {:?}",
        k2.messages
    );
    assert!(
        !k2.from.iter().any(|line| line == left),
        "but is not read from it: {:?}",
        k2.from
    );
    assert_eq!(k2.to.as_deref(), Some("Kits/p2"));

    let team = &lines[1].groups[2];
    for (index, label, path) in [
        (0, "Logo", "Logo/old.bak"),
        (1, "Common", "Common/old.bak"),
        (2, "Collar", "Collars/old.bak"),
    ] {
        let Position::Cell(cell) = &team[index] else {
            panic!("the kit group's position {index} holds the {label} cell")
        };
        assert_eq!(cell.text, label);
        assert_eq!(cell.width, Width::Wide);
        assert_eq!(
            cell.outline,
            Some(Outline::Warning),
            "{label}: {:?}",
            cell.messages
        );
        assert!(
            dropped_at(&cell.messages, path),
            "{label} holds its old.bak's leftover: {:?}",
            cell.messages
        );
        assert_eq!(cell.messages.len(), 1, "and no other: {:?}", cell.messages);
    }

    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "1 out", "Other/readme.txt alone");
    assert!(
        dropped_at(&left_out.messages, "Other/readme.txt"),
        "{:?}",
        left_out.messages
    );
    for path in [
        "Kit Configs/XXX/XXX_DEF_5th_realUni.bin",
        "Kit Textures/u0XXXp2.ftex",
        "Kit Textures/u0XXXp4.ftex",
        "Logo/old.bak",
        "Common/old.bak",
        "Collars/old.bak",
    ] {
        assert!(
            !row.label.messages.iter().any(|message| at(message, path)),
            "{path} is not on the label: {:?}",
            row.label.messages
        );
    }
}

#[test]
fn an_export_with_no_note_and_nothing_left_out_leaves_their_places_empty() {
    let mut w = open("view_read_no_note", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Summer");
    fs::create_dir_all(export.join("Kit Configs")).unwrap();
    fs::write(
        export.join("Kit Configs/XXX_DEF_1st_realUni.bin"),
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin"),
        )
        .unwrap(),
    )
    .unwrap();
    crate::test_support::complete_old_with_a_face(&export);
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: the export reads through; nothing is left out; the
    // config names a kit the absent Note gives no entry, so no
    // `Kits/p1/colors.txt` is planned.
    let read = read_directly(&w, "co Summer", &save);
    let findings = findings_of(&read);
    assert!(
        !findings
            .iter()
            .any(|message| { message.code.code.as_ref() == "leftover_dropped" }),
        "nothing is left out: {findings:?}"
    );
    assert!(
        findings.iter().copied().any(|message| {
            message.code.code.as_ref() == "config_without_kit_entry"
                && at(message, "Kit Configs/XXX_DEF_1st_realUni.bin")
        }),
        "a config_without_kit_entry at the config's path: {findings:?}"
    );
    assert!(
        !planned_outputs(&read).contains(&"Kits/p1/colors.txt"),
        "no Kits/p1/colors.txt is planned: {:?}",
        planned_outputs(&read)
    );
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Summer");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    assert!(
        matches!(lines[1].groups[1][0], Position::Empty),
        "no Note, no Note cell: {:?}",
        lines[1].groups[1][0]
    );
    assert!(
        matches!(lines[2].groups[1][0], Position::Empty),
        "nothing left out, no left-out cell: {:?}",
        lines[2].groups[1][0]
    );
    let Position::Cell(k1) = &lines[0].groups[2][1] else {
        panic!(
            "K1 holds a cell for its config's finding: {:?}",
            lines[0].groups[2][1]
        )
    };
    assert_eq!(k1.text, "K1");
    assert!(
        k1.kit_icon.is_none(),
        "no planned colors.txt, no swatch: {:?}",
        k1.kit_icon
    );
    assert!(
        k1.messages
            .iter()
            .any(|message| { message.code.code.as_ref() == "config_without_kit_entry" }),
        "K1 holds the config_without_kit_entry: {:?}",
        k1.messages
    );
}

#[test]
fn two_exports_stand_six_points_further_apart_than_an_export_s_lines() {
    let mut w = open("view_row_gap", PesVersion::Pes21);
    minimal_old_export(&w, "co Spring", "/co/");
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let [above, below] = ["/co/", "/trg/"].map(|label| {
        let cell = nodes.iter().find(|node| node.value() == Some(label));
        cell.expect("the export's label").bounds().unwrap()
    });
    assert_eq!(
        below.y0 - above.y1,
        2.0 + 6.0,
        "the space after every line, then the space between exports"
    );
}

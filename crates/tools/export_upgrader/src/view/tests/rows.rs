//! The grid rows' own checks: which rows are ready to upgrade, a referee
//! export's read, the portraits cell's count, and where a finding lands.

use std::fs;

use export_grid::{Cell, CellState, Open, Position, RowBody};
use pes_version::PesVersion;

use super::{
    Window, button, draw_empty, dropped_at, fixture_export, game_save, grid_row, open, read_to_end,
    replace_save, wear,
};
use crate::test_support::complete_old_with_a_face;

// EU-GUI-01
#[test]
fn a_row_that_stopped_is_not_ready() {
    let mut w = open("rows_stopped", PesVersion::Pes21);
    // A folder holding no old export: the read stops on `no_old_export`.
    fs::create_dir_all(w.root.join("old_exports/readme only")).unwrap();
    fs::write(w.root.join("old_exports/readme only/readme.md"), b"x").unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let expected = crate::messages::catalog()
        .iter()
        .find(|row| row.code == "no_old_export")
        .expect("the catalog holds no_old_export")
        .when
        .replace('`', "");
    let row = grid_row(&w, "readme only");
    let RowBody::Messages(messages) = &row.body else {
        panic!("the stopped read is one message line: {:?}", row.body)
    };
    assert_eq!(
        messages.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
        [expected.as_str()],
        "premise: the read stopped on no_old_export, not a refusal"
    );
    assert_eq!(row.label.from, ["old_exports/readme only"]);
    let folder = Open::Folder(w.root.join("old_exports/readme only"));
    assert_eq!(row.label.open, Some(folder), "what a double-click opens");
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "a stopped export is not ready to upgrade"
    );
}

// EU-GUI-07
#[test]
fn a_referee_export_reads_whatever_save_the_field_holds() {
    let mut w = open("rows_referee_save", PesVersion::Pes21);
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old_with_a_face(&refs);
    // A save path that does not load: a team export's read refuses on it;
    // the referee's reads no save at all.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    read_to_end(&mut w);

    let row = grid_row(&w, "refs 2026");
    assert!(
        matches!(row.body, RowBody::Lines(_)),
        "the referee export still reads: {:?}",
        row.body
    );
    // An unread row is lines too, none of them; its label is `Unchecked`.
    assert_eq!(
        row.label.state,
        CellState::FullOk,
        "the referee export was read"
    );
}

/// The Face line's portraits cell of `key`'s row.
fn portraits_cell<'a>(w: &'a Window, key: &str) -> &'a Cell {
    let row = grid_row(w, key);
    let RowBody::Lines(lines) = &row.body else {
        panic!("{key} is lines: {:?}", row.body)
    };
    let Position::Cell(cell) = &lines[0].groups[1][0] else {
        panic!("{key}'s portraits position holds a cell")
    };
    cell
}

// EU-GUI-01
#[test]
fn the_portraits_cell_counts_the_slots_a_portrait_lands_in() {
    // Slot 5's `Portrait.PNG` lands in the player folder as named: its stem
    // counts whatever its case. Slot 6 has the same portrait in its face folder
    // and in `Portraits/`, and counts once. Slot 7 has none, and neither has
    // slot 8, whose player folder comes from the boots it wears. Slot 9 has a
    // portrait and no player folder, so it is not counted.
    let mut w = open("rows_portraits", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Spring");
    fs::create_dir_all(&export).unwrap();
    fs::write(export.join("co Note.txt"), b"Team: /co/\r\n").unwrap();
    for (folder, portrait) in [
        ("XXX05 - A", Some("Portrait.PNG")),
        ("XXX06 - B", Some("portrait.dds")),
        ("XXX07 - C", None),
    ] {
        let face = export.join("Faces").join(folder);
        fs::create_dir_all(&face).unwrap();
        fs::write(face.join("face_diff.bin"), b"diff").unwrap();
        if let Some(portrait) = portrait {
            fs::write(face.join(portrait), b"portrait").unwrap();
        }
    }
    for (path, bytes) in [
        ("Portraits/player_XXX06.dds", b"portrait".as_slice()),
        ("Portraits/player_XXX09.dds", b"portrait"),
        ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
    ] {
        let path = export.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    complete_old_with_a_face(&export);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // `/co/`'s slot 8 is player 71408.
    wear(&save, &[(71408, 430, 0)]);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(
        portraits_cell(&w, "co Spring").text,
        "2/4",
        "two of the four slots hold a portrait"
    );
}

// EU-GUI-01
#[test]
fn a_finding_under_portraits_lands_on_the_portraits_cell() {
    let mut w = open("rows_portraits_finding", PesVersion::Pes21);
    fixture_export(&w, "co Spring", &[("Portraits/old.bak", b"bak")]);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the portraits position holds a cell")
    };
    assert!(
        dropped_at(&portraits.messages, "Portraits/old.bak"),
        "the Portraits/ leftover is on the portraits cell: {:?}",
        portraits.messages
    );
    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert!(
        !dropped_at(&left_out.messages, "Portraits/old.bak"),
        "it is not on the left-out cell: {:?}",
        left_out.messages
    );
}

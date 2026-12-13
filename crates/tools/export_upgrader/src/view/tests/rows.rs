//! The grid rows' own checks: which rows are ready to upgrade, a referee
//! export's read, the portraits cell's count, and where a finding lands.

use std::fs;

use export_grid::{Cell, Position, RowBody};
use pes_version::PesVersion;

use super::{
    Window, button, draw_empty, dropped_at, fixture_export, game_save, grid_row, open, read_to_end,
    replace_save,
};
use crate::test_support::complete_old;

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

    let row = grid_row(&w, "readme only");
    assert!(
        matches!(row.body, RowBody::Message { .. }),
        "the stopped read is one message line: {:?}",
        row.body
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "a stopped export is not ready to upgrade"
    );
}

// EU-GUI-01
#[test]
fn a_referee_export_reads_whatever_save_the_field_holds() {
    let mut w = open("rows_referee_save", PesVersion::Pes21);
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old(&refs);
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
    // No portrait anywhere: none of the one player folder holds one.
    let mut w = open("rows_portraits_none", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Spring");
    fs::create_dir_all(export.join("Faces/XXX05 - A")).unwrap();
    fs::write(export.join("co Note.txt"), b"Team: /co/\r\n").unwrap();
    fs::write(export.join("Faces/XXX05 - A/face_diff.bin"), b"diff").unwrap();
    complete_old(&export);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(
        portraits_cell(&w, "co Spring").text,
        "0/1",
        "no portrait held of one folder"
    );

    // A `Portrait.PNG` in the face folder lands in the player folder as
    // named: its stem counts whatever its case.
    let mut w = open("rows_portraits_case", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Spring");
    fs::create_dir_all(export.join("Faces/XXX05 - A")).unwrap();
    fs::write(export.join("co Note.txt"), b"Team: /co/\r\n").unwrap();
    fs::write(export.join("Faces/XXX05 - A/face_diff.bin"), b"diff").unwrap();
    fs::write(export.join("Faces/XXX05 - A/Portrait.PNG"), b"png").unwrap();
    complete_old(&export);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(
        portraits_cell(&w, "co Spring").text,
        "1/1",
        "the capital-P stem still counts"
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

//! A referee export's row: its two lines, what each cell's window reads and a
//! double-click on it opens, and the cell each finding lands on.

use std::fs;
use std::path::Path;

use export_grid::{Cell, Open, Position, RowBody};
use pes_version::PesVersion;
use studio_core::Message;

use super::detail::UNWRITTEN;
use super::outcome::colours;
use super::{
    Window, at, click_cell, collect, draw_empty, dropped_at, fills_over, grid_row, labeled, open,
    painted, read_to_end, strokes_over, upgrade_to_end, window_on, write_zip,
};
use crate::test_support::complete_old_with_a_face;

/// The export every test here reads: its folder's name in `old_exports`.
pub(super) const REFS: &str = "refs Spring";

/// `files` (path below the root, bytes) written into the folder `export`,
/// completed for a clean upgrade.
fn write_export(export: &Path, files: &[(&str, &[u8])]) {
    for (path, bytes) in files {
        let file = export.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    complete_old_with_a_face(export);
}

/// A window that has read `old_exports/refs Spring`, a folder holding `files`.
pub(super) fn read_window(test: &str, files: &[(&str, &[u8])]) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    write_export(&w.root.join("old_exports").join(REFS), files);
    draw_empty(&mut w);
    read_to_end(&mut w);
    w
}

/// `read_window` of an export whose `Refs.txt` lists all 35 slots, 07 and 12
/// sharing the folder `arbiter` and each other slot with a folder of its own,
/// with a marker, a `Common` folder, a Note and `more`.
pub(super) fn full_window(test: &str, more: &[(&str, &[u8])]) -> Window {
    let folder = |slot: u8| match slot {
        7 | 12 => "arbiter".to_owned(),
        _ => format!("referee {slot}"),
    };
    let text: String = (1..=35)
        .map(|slot| format!("{slot} {}\n", folder(slot)))
        .collect();
    let models: Vec<String> = (1..=35)
        .map(|slot| format!("Players/{}/boots.fmdl", folder(slot)))
        .collect();
    let mut files: Vec<(&str, &[u8])> = vec![
        ("Refs.txt", text.as_bytes()),
        ("Ref_Marker.dds", b"marker"),
        ("common/shared.dds", b"shared"),
        ("refs Note.txt", b"notes"),
    ];
    files.extend(models.iter().map(|path| (path.as_str(), &b"boots"[..])));
    files.extend(more);
    read_window(test, &files)
}

/// The text at each position of the row's lines, by line and group: a cell's
/// own, nothing for an empty place, `--` for an empty place two columns wide.
fn texts(w: &Window) -> Vec<Vec<Vec<String>>> {
    let RowBody::Lines(lines) = &grid_row(w, REFS).body else {
        panic!("a read export is lines")
    };
    let text = |position: &Position| match position {
        Position::Cell(cell) => cell.text.clone(),
        Position::Empty => String::new(),
        Position::EmptyWide => "--".to_owned(),
    };
    lines
        .iter()
        .map(|line| {
            line.groups
                .iter()
                .map(|group| group.iter().map(text).collect())
                .collect()
        })
        .collect()
}

/// The row's cells, left to right and line by line.
fn cells(w: &Window) -> Vec<&Cell> {
    let RowBody::Lines(lines) = &grid_row(w, REFS).body else {
        panic!("a read export is lines")
    };
    lines
        .iter()
        .flat_map(|line| line.groups.iter().flatten())
        .filter_map(|position| match position {
            Position::Cell(cell) => Some(cell.as_ref()),
            Position::Empty | Position::EmptyWide => None,
        })
        .collect()
}

/// The row's one cell reading `text`.
fn cell<'a>(w: &'a Window, text: &str) -> &'a Cell {
    let found: Vec<&Cell> = cells(w)
        .into_iter()
        .filter(|cell| cell.text == text)
        .collect();
    assert_eq!(found.len(), 1, "one cell reads {text:?}");
    found[0]
}

/// The texts of the cells, the label's among them, holding a finding `fits`.
fn holders(w: &Window, fits: impl Fn(&Message) -> bool) -> Vec<&str> {
    std::iter::once(&grid_row(w, REFS).label)
        .chain(cells(w))
        .filter(|cell| cell.messages.iter().any(&fits))
        .map(|cell| cell.text.as_str())
        .collect()
}

/// `cell`'s From lines, To and what a double-click on it opens.
fn paths(cell: &Cell) -> (Vec<&str>, Option<&str>, Option<Open>) {
    (
        cell.from.iter().map(String::as_str).collect(),
        cell.to.as_deref(),
        cell.open.clone(),
    )
}

// EU-GUI-17
#[test]
fn a_referee_row_has_a_cell_per_slot_and_file_on_two_lines() {
    let mut w = full_window("referee_lines", &[]);
    let numbers = |slots: std::ops::RangeInclusive<u8>| slots.map(|slot| format!("{slot:02}"));
    let first: Vec<String> = numbers(1..=23).collect();
    let mut second: Vec<String> = numbers(24..=35).collect();
    second.resize(23, String::new());
    let mut files = vec!["Marker".to_owned(), "Common".to_owned()];
    files.resize(8, String::new());
    assert_eq!(
        texts(&w),
        [
            [first, vec!["List".to_owned()], files],
            [second, vec!["1 out".to_owned()], vec![String::new(); 10]],
        ]
    );
    let row = grid_row(&w, REFS);
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines")
    };
    assert_eq!(
        lines.iter().map(|line| line.name).collect::<Vec<_>>(),
        [Some("Refs"), None]
    );
    assert!(row.label.messages.is_empty(), "{:?}", row.label.messages);
    assert_eq!(cell(&w, "1 out").from, ["refs Note.txt"]);

    let nodes = draw_empty(&mut w);
    let left = |text: &str| labeled(&nodes, text).bounds().unwrap().x0;
    for (above, below) in [("01", "24"), ("12", "35")] {
        assert_eq!(left(above), left(below), "{below} under {above}");
    }
}

// EU-GUI-17
#[test]
fn the_windows_of_a_shared_folder_s_slots_name_them_all() {
    let mut w = full_window("referee_shared", &[]);
    let shared = "Refs.txt gives this folder to slots 07, 12.";
    let noted: Vec<&str> = cells(&w)
        .into_iter()
        .filter(|cell| !cell.notes.is_empty())
        .map(|cell| cell.text.as_str())
        .collect();
    assert_eq!(noted, ["07", "12"]);
    for (slot, shows) in [("07", true), ("08", false), ("12", true)] {
        let nodes = click_cell(&mut w, slot);
        window_on(&nodes, &format!("/refs/ referee {slot}"));
        let texts = painted(&w);
        assert_eq!(texts.iter().any(|text| text == shared), shows, "{texts:?}");
        super::rest(&mut w);
    }
}

// EU-GUI-17
#[test]
fn each_cell_s_window_gives_where_it_comes_from_and_goes() {
    // Beside `Refs.txt` the older spelling is not read, so no cell gives it.
    let w = full_window("referee_paths", &[("Refs list.txt", b"1 arbiter\n")]);
    let export = w.root.join("old_exports").join(REFS);
    let folder = |path: &str| Some(Open::Folder(export.join(path)));
    let file = |path: &str| Some(Open::Select(export.join(path)));
    for (text, title, from, to, open) in [
        (
            "07",
            "/refs/ referee 07",
            "Players/arbiter",
            "Players/arbiter",
            folder("Players/arbiter"),
        ),
        (
            "35",
            "/refs/ referee 35",
            "Players/referee 35",
            "Players/referee 35",
            folder("Players/referee 35"),
        ),
        (
            "List",
            "/refs/ file List",
            "Refs.txt",
            "players.txt",
            file("Refs.txt"),
        ),
        (
            "Marker",
            "/refs/ file Marker",
            "Ref_Marker.dds",
            "Ref_Marker.dds",
            file("Ref_Marker.dds"),
        ),
        (
            "Common",
            "/refs/ file Common",
            "common",
            "Common",
            folder("common"),
        ),
        (
            "1 out",
            "/refs/ left",
            "refs Note.txt",
            "not carried: listed here and in the log",
            None,
        ),
    ] {
        let cell = cell(&w, text);
        assert_eq!(cell.title.as_deref(), Some(title));
        assert_eq!(paths(cell), (vec![from], Some(to), open), "{text}");
    }
    let (from, to) = ("old_exports/refs Spring", "exports/refs Spring upgraded");
    let label = &grid_row(&w, REFS).label;
    let opens = Some(Open::Folder(export));
    assert_eq!(paths(label), (vec![from], Some(to), opens), "the label");
}

// EU-GUI-17
#[test]
fn a_slot_the_list_leaves_out_is_an_empty_place() {
    let w = read_window(
        "referee_left_out",
        &[
            ("refs.txt", b"4 arbiter\n6 offside\n"),
            ("Players/arbiter/boots.fmdl", b"boots"),
            ("Players/offside/boots.fmdl", b"boots"),
        ],
    );
    let texts = texts(&w);
    let slots: Vec<&str> = texts[0][0].iter().map(String::as_str).take(7).collect();
    assert_eq!(slots, ["", "", "", "04", "", "06", ""]);
    assert!(texts[1].iter().flatten().all(String::is_empty), "{texts:?}");
    // No marker and no `Common`: a team's missing file takes the same place.
    assert_eq!(texts[0][2], ["--", "--", "", "", "", "", "", ""]);
}

// EU-GUI-17
#[test]
fn a_folder_the_list_does_not_name_counts_once_as_left_out() {
    let w = read_window(
        "referee_unlisted",
        &[
            ("refs.txt", b"1 arbiter\n"),
            ("Players/arbiter/boots.fmdl", b"boots"),
            ("Players/offside/boots.fmdl", b"boots"),
            ("Players/offside/portrait.dds", b"portrait"),
            ("Players/whistle/boots.fmdl", b"boots"),
        ],
    );
    let text = |text: &str| texts(&w).iter().flatten().flatten().any(|at| at == text);
    assert!(text("01") && text("2 out"), "{:?}", texts(&w));
    for path in ["Players/offside", "Players/whistle"] {
        let dropped = |message: &Message| dropped_at(std::slice::from_ref(message), path);
        assert_eq!(holders(&w, dropped), ["2 out"], "{path}");
    }
}

// EU-GUI-17
#[test]
fn a_finding_in_a_shared_folder_is_on_each_of_its_slots() {
    let w = read_window(
        "referee_shared_finding",
        &[
            ("refs.txt", b"7 arbiter\n8 arbiter two\n12 arbiter\n"),
            ("Players/arbiter/boots.fmdl", b"boots"),
            ("Players/arbiter/face/face.mtl.bak", b"bak"),
            ("Players/arbiter two/boots.fmdl", b"boots"),
            ("Players/arbiter two/face/face.mtl.bak", b"bak"),
            // Content no cell of the row stands for.
            ("Kit Configs/config.bin", b"config"),
        ],
    );
    let path = "Players/arbiter/face/face.mtl.bak";
    // The second folder's name begins with the first one's.
    for (path, slots) in [
        (path, vec!["07", "12"]),
        ("Players/arbiter two/face/face.mtl.bak", vec!["08"]),
    ] {
        let dropped = |message: &Message| dropped_at(std::slice::from_ref(message), path);
        assert_eq!(holders(&w, dropped), slots, "{path}");
    }
    assert_eq!(
        holders(&w, |message| at(message, "Kit Configs/config.bin")),
        ["/refs/"]
    );
    let lines = w.tool.lines.iter().map(|line| line.text());
    assert_eq!(lines.filter(|line| line.contains(path)).count(), 1);
}

// EU-GUI-17
#[test]
fn a_slot_finds_its_folder_as_the_compile_of_the_result_does() {
    let w = read_window(
        "referee_lines_read",
        &[
            (
                "refs.txt",
                b"1 Arbiter\n2 offside\n2 whistle\n36 whistle\n3\n",
            ),
            ("Players/arbiter/boots.fmdl", b"boots"),
            ("Players/offside/boots.fmdl", b"boots"),
            ("Players/whistle/boots.fmdl", b"boots"),
        ],
    );
    let export = w.root.join("old_exports").join(REFS);
    let slots: Vec<&Cell> = cells(&w)
        .into_iter()
        .filter(|cell| cell.text != "List")
        .collect();
    let found: Vec<_> = slots
        .iter()
        .map(|cell| (cell.text.as_str(), paths(cell)))
        .collect();
    let folder = |path: &'static str| {
        let open = Some(Open::Folder(export.join(path)));
        (vec![path], Some(path), open)
    };
    assert_eq!(
        found,
        [
            ("01", folder("Players/arbiter")),
            ("02", folder("Players/offside")),
        ]
    );
    let on = |code: &str| holders(&w, |message| message.code.code.as_ref() == code);
    assert_eq!(on("players_txt_slot_duplicate"), ["02"]);
    // The lines `36 whistle` and `3`, whose slots have no cell.
    assert_eq!(on("players_txt_slot_invalid"), ["List"]);
    assert_eq!(on("players_txt_line_invalid"), ["List"]);
}

// EU-GUI-17
#[test]
fn referee_folders_at_the_root_have_their_cells() {
    let w = read_window(
        "referee_root_layout",
        &[
            ("Refs list.txt", b"1 arbiter\n2 arbiter\n3 Common\n"),
            ("arbiter/boots.fmdl", b"boots"),
            ("arbiter/old.bak", b"bak"),
            ("arbiter/skin.dds", b"skin"),
            ("arbiter/skin.png", b"skin"),
            ("Common/shared.dds", b"shared"),
            ("Common/old.bak", b"bak"),
        ],
    );
    let export = w.root.join("old_exports").join(REFS);
    let one = cell(&w, "01");
    assert_eq!(
        paths(one),
        (
            vec!["arbiter"],
            Some("Players/arbiter"),
            Some(Open::Folder(export.join("arbiter")))
        )
    );
    let shared = "Refs list.txt gives this folder to slots 01, 02.";
    assert_eq!(one.notes, [shared, UNWRITTEN]);
    assert_eq!(cell(&w, "List").from, ["Refs list.txt"]);
    // `Common` is every referee's, so the list's third line names no folder.
    assert_eq!(paths(cell(&w, "03")), (vec![], None, None));
    assert_eq!(cell(&w, "Common").from, ["Common"]);
    assert_eq!(
        holders(&w, |message| at(message, "Common/old.bak")),
        ["Common"]
    );
    // The conflict of the two textures is found in the upgraded export, at its path there.
    for path in ["arbiter/old.bak", "Players/arbiter"] {
        assert_eq!(
            holders(&w, |message| at(message, path)),
            ["01", "02"],
            "{path}"
        );
    }
}

// EU-GUI-17
#[test]
fn a_list_that_is_not_utf_8_leaves_every_slot_empty() {
    let w = read_window(
        "referee_not_utf8",
        &[
            ("refs.txt", b"1 arb\xEEtre\n"),
            ("ref_marker.dds", b"marker"),
            ("refs Note.txt", b"notes"),
            ("Players/arbiter/boots.fmdl", b"boots"),
        ],
    );
    let found: Vec<&str> = cells(&w).iter().map(|cell| cell.text.as_str()).collect();
    assert_eq!(found, ["List", "Marker", "1 out"]);
    for line in texts(&w) {
        assert_eq!(line[0], [""; 23], "the slots' places");
    }
    assert_eq!(holders(&w, |message| at(message, "refs.txt")), ["List"]);
    let export = w.root.join("old_exports").join(REFS);
    assert_eq!(
        paths(cell(&w, "List")),
        (
            vec!["refs.txt"],
            None,
            Some(Open::Select(export.join("refs.txt")))
        )
    );
    for cell in cells(&w) {
        assert_eq!(cell.notes, [UNWRITTEN], "{}", cell.text);
    }
    assert!(grid_row(&w, REFS).label.notes.is_empty());
}

// EU-GUI-17
#[test]
fn a_slot_whose_folder_is_missing_has_a_cell_that_opens_nothing() {
    let w = read_window(
        "referee_no_folder",
        &[
            ("refs.txt", b"1 arbiter\n2 offside\n3 offside\n"),
            ("Players/arbiter/boots.fmdl", b"boots"),
        ],
    );
    let found: Vec<&str> = cells(&w).iter().map(|cell| cell.text.as_str()).collect();
    assert_eq!(found, ["01", "02", "03", "List"]);
    for slot in ["02", "03"] {
        assert_eq!(paths(cell(&w, slot)), (vec![], None, None), "{slot}");
        assert_eq!(cell(&w, slot).notes, [UNWRITTEN], "no folder to share");
    }
    // What the run would find in the list it writes: each line stops the export.
    let missing = |message: &Message| message.code.code.as_ref() == "players_txt_target_missing";
    assert_eq!(holders(&w, missing), ["02", "03"]);
    assert_eq!(w.tool.reads.ready(), [false]);
}

// EU-GUI-17
#[test]
fn an_archive_s_cells_select_the_archive() {
    let mut w = open("referee_archive", PesVersion::Pes21);
    let source = w.root.join("source").join(REFS);
    write_export(
        &source,
        &[
            ("refs.txt", b"1 arbiter\n"),
            ("ref_marker.dds", b"marker"),
            ("Players/arbiter/boots.fmdl", b"boots"),
            ("Common/shared.dds", b"shared"),
        ],
    );
    let mut files = Vec::new();
    collect(&source, &source, &mut files);
    // Two spellings of the marker, which only an archive can hold on Windows.
    files.push(("Ref_Marker.dds".to_owned(), b"other".to_vec()));
    let name = format!("{REFS}.zip");
    let archive = w.root.join("old_exports").join(&name);
    write_zip(&archive, files);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let RowBody::Lines(lines) = &grid_row(&w, &name).body else {
        panic!("a read archive is lines")
    };
    let cells = lines.iter().flat_map(|line| line.groups.iter().flatten());
    let mut found = Vec::new();
    for position in cells {
        if let Position::Cell(cell) = position {
            assert_eq!(
                cell.open,
                Some(Open::Select(archive.clone())),
                "{}",
                cell.text
            );
            let clash = |message: &Message| {
                message.code.code.as_ref() == "unmigrated_content"
                    && (at(message, "ref_marker.dds") || at(message, "Ref_Marker.dds"))
            };
            found.push((cell.text.as_str(), cell.messages.iter().any(clash)));
        }
    }
    assert_eq!(
        found,
        [
            ("01", false),
            ("List", false),
            ("Marker", true),
            ("Common", false)
        ]
    );
}

// EU-GUI-17
#[test]
fn a_written_referee_export_s_cells_are_upgraded_but_for_the_count() {
    let mut w = read_window(
        "referee_outcome",
        &[
            ("refs.txt", b"1 arbiter\n24 arbiter\n"),
            ("ref_marker.dds", b"marker"),
            ("refs Note.txt", b"notes"),
            ("Players/arbiter/boots.fmdl", b"boots"),
        ],
    );
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let (done, full_ok, warn, ..) = colours(&w);
    let bounds = |text: &str| labeled(&nodes, text).bounds().unwrap();
    for text in ["01", "24", "List", "Marker"] {
        assert!(fills_over(&w.window.shapes, bounds(text), done), "{text}");
    }
    let count = bounds("1 out");
    assert!(fills_over(&w.window.shapes, count, full_ok));
    let rings = strokes_over(&w.window.shapes, count);
    assert!(rings.iter().any(|ring| ring.color == warn));
}

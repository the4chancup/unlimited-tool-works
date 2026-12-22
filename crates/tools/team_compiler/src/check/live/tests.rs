use std::collections::BTreeSet as StdBTreeSet;

use aesthetics_export::test_exports::{Requirement, TestExport};
use aesthetics_export::{ValidationContext, parse_listing, team_name};
use crossbeam_channel::unbounded;
use export_grid::{Cell, CellState, RowBody};
use pes_version::PesVersion;
use studio_core::{ExportId, MessageCode};

use super::*;
use crate::reader::ExportSource;
use crate::testing::{poll_until_done, sandbox, tool_context};

/// A row the ended check's outcome holds.
fn stale_row() -> Row {
    Row {
        key: "co Midcup Map".to_owned(),
        label: Cell::new("/co/", CellState::FullOk),
        id: None,
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        off: false,
        log_lines: Vec::new(),
    }
}

// A check asked for while one ran starts once it ends, and the ended one's outcome is
// dropped: it may predate what made the caller ask (an upgrade run, whose own drained
// findings set the button's state from the newer list).
#[test]
fn a_check_ended_while_another_was_asked_for_drops_its_outcome() {
    let temp = sandbox("live_check_stale");
    let ctx = tool_context(temp.path(), "");
    let (release, until) = unbounded();
    let mut check = LiveCheck::in_flight(until, vec![stale_row()]);
    check.start(&ctx, Reach::Every);
    release.send(()).unwrap();
    poll_until_done(|| !check.has_ended());

    assert_eq!(check.poll(&ctx), Polled::Nothing);
    assert!(
        check.rows().is_empty(),
        "the ended check's rows are dropped"
    );
    assert!(check.is_running(), "the asked-for check is running");
}

/// The cell of `lines`' first line showing `text`, panicking when there is none.
fn cell_of<'a>(lines: &'a [Line], text: &str) -> &'a Cell {
    lines[0]
        .groups
        .iter()
        .flatten()
        .find_map(|position| match position {
            Position::Cell(cell) if cell.text == text => Some(cell.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no cell {text:?}"))
}

/// A VRAM map of the sizes tests' export that measures one file of each kind of folder a
/// cell sums.
fn sizes_vram() -> BTreeMap<ScopePath, u64> {
    [
        ("Players/01 - A/face.dds", 100),
        ("Boots/Crocs/boots.dds", 200),
        ("Kits/all/kit_nrm.dds", 50),
        ("Portraits/01.png", 300),
    ]
    .into_iter()
    .map(|(path, size)| (ScopePath::new(path).unwrap(), size))
    .collect()
}

/// The row of the sizes tests' export, checked with the deep pass's VRAM map `vram`.
fn sizes_row(vram: Option<BTreeMap<ScopePath, u64>>) -> Row {
    let (checked, teams) = sizes_checked(vram);
    export_row(checked, &teams).0
}

/// The sizes tests' export and its teams list, the export checked with the deep pass's
/// VRAM map `vram`: two players linking one Boots folder, the second through two link
/// files and with a portrait of his own, the first's portrait in `Portraits/`, and a kit
/// taking the `all/` textures.
fn sizes_checked(vram: Option<BTreeMap<ScopePath, u64>>) -> (CheckedSource, TeamsList) {
    let mb = 1_048_576;
    let export = TestExport::new("a Midcup Sizes", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .sized("Portraits/01.png", 1000)
        .sized("Portraits/02.png", 700)
        .sized("Players/01 - A/face.dds", 10 * mb)
        .sized("Players/01 - A/Crocs.boots", 10)
        .sized("Boots/Crocs/boots.dds", 15 * mb)
        .sized("Players/02 - B/face.dds", 5 * mb)
        .sized("Players/02 - B/portrait.png", 500)
        .sized("Players/02 - B/Crocs.boots", 10)
        .sized("Players/02 - B/inner/Crocs.boots", 10)
        .sized("Kits/p1/kit.dds", 2 * mb)
        .sized("Kits/p1/config.toml", 100)
        .sized("Kits/p1/kit_mask.dds", 4 * mb)
        .sized("Kits/all/kit_mask.dds", 3 * mb)
        .sized("Kits/all/kit_nrm.dds", mb)
        .sized("Kits/all/kit_spec.dds", mb)
        .sized("Kits/all/kit_srm.dds", mb)
        .sized("Kits/all/kit_back.dds", mb);
    checked_source(&export, vram, true)
}

/// `export` checked as the sizes tests' export is, the deep pass's VRAM map `vram`:
/// parsed, validated against Pes 21 and resolved against the tests' teams list, as far
/// as it gets — an export the grammar or the list refuses resolves to `None`, unless
/// `must_resolve`, which unwraps the validation and the identity resolution so a
/// fixture that stops resolving fails the test that built it.
fn checked_source(
    export: &TestExport,
    vram: Option<BTreeMap<ScopePath, u64>>,
    must_resolve: bool,
) -> (CheckedSource, TeamsList) {
    let (listing, metadata) = export.listing();
    let parsed = parse_listing(listing, metadata).unwrap();
    let (listing, metadata) = export.listing();
    let report = parse_listing(listing, metadata)
        .unwrap()
        .validate(&ValidationContext {
            version: PesVersion::Pes21,
            strict_file_type_check: true,
            pass_through: false,
            installed_common_textures: StdBTreeSet::new(),
            installed_portrait_slots: None,
        });
    let teams = TeamsList::parse("ID\tName\n702\t/a/\n").unwrap();
    let resolved = if must_resolve {
        Some(report.validated.unwrap().resolve_identity(&teams).unwrap())
    } else {
        report
            .validated
            .and_then(|validated| validated.resolve_identity(&teams).ok())
    };
    let checked = CheckedSource {
        source: ExportSource {
            export_id: ExportId(0),
            path: export.name().into(),
            kind: SourceKind::Folder,
            file_name: export.name().to_owned(),
            display_name: export.name().to_owned(),
            team_name: team_name(export.name()),
        },
        messages: Vec::new(),
        resolved,
        parsed: Some(parsed),
        team_colors: None,
        kit_menus: BTreeMap::new(),
        notes: None,
        hand_weighted: BTreeSet::new(),
        metal_models: BTreeSet::new(),
        settings: BTreeMap::new(),
        settings_refused: BTreeSet::new(),
        vram,
        revision: None,
        content: None,
    };
    (checked, teams)
}

// The sizes the check measures: a player's own folder files plus the shared folders
// his links name (each once, however many link files name it), a kit's own files plus
// the `all/` textures it takes, the label's every listed file.
#[test]
fn a_rows_cells_carry_their_disk_sizes() {
    let mb = 1_048_576;
    let row = sizes_row(None);
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    // 10 MB own plus the 15 MB Boots/Crocs his link names.
    assert_eq!(
        cell_of(lines, "01").size.map(|size| size.disk),
        Some(25 * mb + 10)
    );
    // Two link files naming Boots/Crocs still add it once: 5 MB own plus 15 MB.
    assert_eq!(
        cell_of(lines, "02").size.map(|size| size.disk),
        Some(20 * mb + 520)
    );
    // The kit's own files — kit.dds, config.toml, its own kit_mask.dds — plus
    // the all/ textures it takes as Shared: its own mask means all/'s is not.
    assert_eq!(
        cell_of(lines, "K1").size.map(|size| size.disk),
        Some(10 * mb + 100)
    );
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the row has a portraits cell")
    };
    // The file in `Portraits/` plus 02's own; `Portraits/02.png` is no cell's:
    // 02's own portrait takes its slot's tile.
    assert_eq!(portraits.size.map(|size| size.disk), Some(1500));
    // The label measures every file the listing holds, root folders' included.
    assert_eq!(row.label.size.map(|size| size.disk), Some(43 * mb + 2330));
    // Each size names its kind.
    for (size, kind) in [
        (cell_of(lines, "01").size, SizeKind::Player),
        (cell_of(lines, "K1").size, SizeKind::Kit),
        (portraits.size, SizeKind::Portraits),
        (row.label.size, SizeKind::Export),
    ] {
        assert_eq!(size.map(|size| size.kind), Some(kind));
    }
}

// An export the structure pass refused has no resolved links: each cell still has the size
// of its own folder's files.
#[test]
fn a_refused_exports_cells_carry_their_own_folders_sizes() {
    let mb = 1_048_576;
    let (mut checked, teams) = sizes_checked(None);
    checked.resolved = None;
    let row = export_row(checked, &teams).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    for (text, size) in [
        ("01", 10 * mb + 10),
        ("02", 5 * mb + 520),
        ("K1", 6 * mb + 100),
    ] {
        let cell = cell_of(lines, text);
        assert_eq!(cell.size.map(|size| size.disk), Some(size), "{text}");
    }
}

// Each cell's VRAM size sums the same files its disk size sums: a file the
// deep pass measured takes its map size, any other its size on disk; no map
// (the deep pass did not run) leaves every cell's VRAM size `None`.
#[test]
fn a_rows_cells_carry_their_vram_sizes() {
    let mb = 1_048_576;
    let row = sizes_row(Some(sizes_vram()));
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let vram_of = |lines: &[Line], text: &str| {
        cell_of(lines, text)
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram))
    };
    // 100 own texture + 200 linked Boots + the 10-byte link file on disk.
    assert_eq!(vram_of(lines, "01"), Some(310));
    // 02's own files on disk; the shared Boots folder his link names adds
    // its texture at the map's 200 once, the two link files on disk.
    assert_eq!(vram_of(lines, "02"), Some(5 * mb + 720));
    // The kit's own 6 MB and 100 bytes on disk, the measured all/ texture, and the three
    // of 1 MB it takes beside it on disk.
    assert_eq!(vram_of(lines, "K1"), Some(9 * mb + 150));
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the row has a portraits cell")
    };
    // The measured file in `Portraits/` plus 02's own on disk.
    assert_eq!(
        portraits
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(800)
    );
    // The label sums the map's sizes where it has them, disk for the rest.
    assert_eq!(
        row.label
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(17 * mb + 1980)
    );

    // The deep pass did not run: no cell and not the label has a VRAM size.
    let row = sizes_row(None);
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    for position in lines.iter().flat_map(|line| line.groups.iter().flatten()) {
        let Position::Cell(cell) = position else {
            continue;
        };
        if let Some(size) = cell.size {
            assert_eq!(size.vram, None, "{}", cell.text);
        }
    }
    assert_eq!(row.label.size.and_then(|size| size.vram), None);
}

// A kit folder the export lists but leaves empty — a placeholder kit — still draws its
// cell, and the cell opens that folder: a member double-clicking K1 lands in
// `Kits/p1`, not back at the export's root.
#[test]
fn an_empty_kit_folder_s_cell_opens_that_folder() {
    let export = TestExport::new("a Midcup Empty Kit", PesVersion::Pes21)
        .folder("Kits/p1")
        .sized("Players/03 - A/face.dds", 100);
    let (checked, teams) = checked_source(&export, None, false);
    let row = export_row(checked, &teams).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let cell = cell_of(lines, "K1");
    assert_eq!(
        cell.open,
        Some(Open::Folder(
            Path::new("a Midcup Empty Kit").join("Kits").join("p1")
        )),
        "K1 opens its own folder"
    );
}

// A finding about a file under `PORTRAITS/` — the folder named in capitals — lands on
// the portraits cell, as one under `Portraits/` does: a member reading the cell sees
// it either way.
#[test]
fn a_finding_in_a_portraits_folder_named_in_capitals_lands_on_the_portraits_cell() {
    let export = TestExport::new("a Midcup Portraits", PesVersion::Pes21)
        .sized("PORTRAITS/05.dds", 100)
        .sized("Players/05 - A/face.dds", 100);
    let (mut checked, teams) = checked_source(&export, None, true);
    checked.messages.push(Message {
        code: MessageCode {
            tool_id: crate::messages::TOOL_ID,
            code: std::borrow::Cow::Borrowed("portraits_capital_finding"),
        },
        severity: Severity::Warning,
        disposition: Disposition::Keep,
        scope: Scope::File {
            export_id: ExportId(0),
            path: ScopePath::new("PORTRAITS/05.dds").unwrap(),
        },
        context: Vec::new(),
    });
    let row = export_row(checked, &teams).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the row has a portraits cell")
    };
    let landed = |messages: &[Message]| {
        messages
            .iter()
            .any(|message| message.code.code == "portraits_capital_finding")
    };
    assert!(landed(&portraits.messages), "the portraits cell holds it");
    assert!(!landed(&row.label.messages), "the label does not");
}

// An export in the old layout shows its message and no cells, and its label's
// size still counts every file the listing holds, the root folders' included:
// `Kit Textures/` and `Faces/`'s files both.
#[test]
fn an_old_layout_exports_label_counts_its_root_folders_files() {
    let mb = 1_048_576;
    let export = TestExport::new("a Midcup Old", PesVersion::Pes21)
        .sized("Kit Textures/kit.dds", 2 * mb)
        .sized("Faces/03 - A/face.dds", 3 * mb);
    let (mut checked, teams) = checked_source(&export, None, false);
    checked.messages.push(Message {
        code: MessageCode {
            tool_id: crate::messages::TOOL_ID,
            code: std::borrow::Cow::Borrowed("export_layout_old"),
        },
        severity: Severity::Error,
        disposition: Disposition::DropExport,
        scope: Scope::Export {
            export_id: ExportId(0),
        },
        context: Vec::new(),
    });
    let row = export_row(checked, &teams).0;
    assert!(
        matches!(row.body, RowBody::Messages(_)),
        "the row shows its message in place of its cells"
    );
    // kit.dds under `Kit Textures/` plus face.dds under `Faces/`.
    assert_eq!(row.label.size.map(|size| size.disk), Some(5 * mb));
}

// An export kept whole with one player folder the structure pass drops — a
// file type it refuses under the strict check — keeps that cell, and the
// cell's VRAM size is its files' size on disk: the deep pass never read them.
#[test]
fn a_dropped_player_folders_cell_takes_its_files_size_on_disk() {
    let mb = 1_048_576;
    let export = TestExport::new("a Midcup Drop", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .sized("Players/01 - A/face.dds", 5 * mb)
        .sized("Players/02 - B/face.dds", 3 * mb)
        .sized("Players/02 - B/junk.xyz", 7);
    let mut vram = BTreeMap::new();
    vram.insert(ScopePath::new("Players/01 - A/face.dds").unwrap(), 50);
    let (checked, teams) = checked_source(&export, Some(vram), true);
    let row = export_row(checked, &teams).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let size = cell_of(lines, "02")
        .size
        .expect("the dropped folder's cell has a size");
    assert_eq!(size.disk, 3 * mb + 7);
    assert_eq!(
        size.bytes(export_grid::Unit::Vram),
        Some(3 * mb + 7),
        "no file of the dropped folder was read: its VRAM size is its disk size"
    );
    assert_eq!(
        cell_of(lines, "01")
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(50),
        "the kept folder's cell takes the map's size"
    );
}

// An export the deep pass's own finding drops has a VRAM map and no resolved
// export: its label still carries the VRAM size.
#[test]
fn a_dropped_exports_label_keeps_its_vram_size() {
    let mb = 1_048_576;
    let (mut checked, teams) = sizes_checked(Some(sizes_vram()));
    checked.resolved = None;
    let row = export_row(checked, &teams).0;
    assert_eq!(
        row.label
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(17 * mb + 1980),
        "the label's VRAM size does not wait on resolved"
    );
}

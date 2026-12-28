use std::collections::BTreeSet as StdBTreeSet;

use aesthetics_export::test_exports::{Requirement, TestExport};
use aesthetics_export::{ValidationContext, parse_listing, team_name};
use dds_convert::{SourceHash, VramSize};
use export_grid::{NamedSize, SizeKind};
use pes_version::PesVersion;
use studio_core::{Disposition, ExportId, MessageCode};

use super::*;
use crate::reader::ExportSource;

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
/// cell sums, the boots' texture and two of `Kits/all/` assumed to be DXT5.
fn sizes_vram() -> BTreeMap<ScopePath, VramSize> {
    [
        ("Players/01 - A/face.dds", 100, false),
        ("Boots/Crocs/boots.png", 200, true),
        ("Kits/all/kit_nrm.dds", 50, false),
        ("Kits/all/kit_back.png", 1_048_576, true),
        ("Kits/all/kit_spec.png", 1_048_576, true),
        ("Portraits/01.png", 300, false),
    ]
    .into_iter()
    .map(|(path, bytes, assumed_dxt5)| {
        let size = VramSize {
            bytes,
            assumed_dxt5: assumed_dxt5.then_some(SourceHash([0; 32])),
        };
        (ScopePath::new(path).unwrap(), size)
    })
    .collect()
}

/// The row of the sizes tests' export, checked with the deep pass's VRAM map `vram`.
fn sizes_row(vram: Option<BTreeMap<ScopePath, VramSize>>) -> Row {
    let (checked, teams) = sizes_checked(vram);
    export_row(checked, &teams, false).0
}

/// The sizes tests' export and its teams list, the export checked with the deep pass's
/// VRAM map `vram`: two players linking one Boots folder, the second through two link
/// files and with a portrait of his own, the first's portrait in `Portraits/`, and a kit
/// taking the `all/` textures.
fn sizes_checked(vram: Option<BTreeMap<ScopePath, VramSize>>) -> (CheckedSource, TeamsList) {
    let mb = 1_048_576;
    let export = TestExport::new("a Midcup Sizes", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .sized("Portraits/01.png", 1000)
        .sized("Portraits/02.png", 700)
        .sized("Players/01 - A/face.dds", 10 * mb)
        .sized("Players/01 - A/Crocs.boots", 10)
        .sized("Boots/Crocs/boots.png", 15 * mb)
        .sized("Players/02 - B/face.dds", 5 * mb)
        .sized("Players/02 - B/portrait.png", 500)
        .sized("Players/02 - B/Crocs.boots", 10)
        .sized("Players/02 - B/inner/Crocs.boots", 10)
        .sized("Kits/p1/kit.dds", 2 * mb)
        .sized("Kits/p1/config.toml", 100)
        .sized("Kits/p1/kit_mask.dds", 4 * mb)
        .sized("Kits/all/kit_mask.dds", 3 * mb)
        .sized("Kits/all/kit_nrm.dds", mb)
        .sized("Kits/all/kit_spec.png", mb)
        .sized("Kits/all/kit_srm.dds", mb)
        .sized("Kits/all/kit_back.png", mb);
    checked_source(&export, vram, true)
}

/// `export` checked as the sizes tests' export is, the deep pass's VRAM map `vram`:
/// parsed, validated against Pes 21 and resolved against the tests' teams list, as far
/// as it gets — an export the grammar or the list refuses resolves to `None`, unless
/// `must_resolve`, which unwraps the validation and the identity resolution so a
/// fixture that stops resolving fails the test that built it.
fn checked_source(
    export: &TestExport,
    vram: Option<BTreeMap<ScopePath, VramSize>>,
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
            team_id: None,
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
        xml_materials: BTreeMap::new(),
        shows_kit: BTreeSet::new(),
        collar: None,
        settings: BTreeMap::new(),
        settings_refused: BTreeSet::new(),
        vram,
        revision: None,
        content: None,
        pictures: None,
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

/// `sizes` as names and bytes on disk.
fn named(sizes: &[NamedSize]) -> Vec<(&str, u64)> {
    sizes
        .iter()
        .map(|size| (size.name.as_str(), size.disk))
        .collect()
}

/// Checks what `cell`'s window says of its size: how many textures are assumed to be DXT5, the
/// shared folders and the largest files.
fn says(cell: &Cell, assumed_dxt5: usize, shared: &[(&str, u64)], largest: &[(&str, u64)]) {
    let detail = &cell.size_detail;
    assert_eq!(named(&detail.largest), largest, "{}: largest", cell.text);
    assert_eq!(named(&detail.shared), shared, "{}: shared", cell.text);
    assert_eq!(detail.assumed_dxt5, assumed_dxt5, "{}: assumed", cell.text);
}

// What each window lists beside its cell's total: five files at most, equal ones in the order of
// their paths, one of the cell's own folder by its path in it and any other by its path in the
// export. Both players link Boots/Crocs, whose texture the label counts once, with the kit's two.
#[test]
fn a_rows_cells_say_what_weighs_most_in_them() {
    let mb = 1_048_576;
    let row = sizes_row(Some(sizes_vram()));
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let boots = ("Boots/Crocs", 15 * mb);
    let boots_file = ("Boots/Crocs/boots.png", 15 * mb);
    says(
        cell_of(lines, "01"),
        1,
        &[boots],
        &[boots_file, ("face.dds", 10 * mb), ("Crocs.boots", 10)],
    );
    // Two link files to one folder, which is named once.
    says(
        cell_of(lines, "02"),
        1,
        &[boots],
        &[
            boots_file,
            ("face.dds", 5 * mb),
            ("portrait.png", 500),
            ("Crocs.boots", 10),
            ("inner/Crocs.boots", 10),
        ],
    );
    // Seven files, four of them of 1 MB.
    says(
        cell_of(lines, "K1"),
        2,
        &[],
        &[
            ("kit_mask.dds", 4 * mb),
            ("kit.dds", 2 * mb),
            ("Kits/all/kit_back.png", mb),
            ("Kits/all/kit_nrm.dds", mb),
            ("Kits/all/kit_spec.png", mb),
        ],
    );
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the row has a portraits cell")
    };
    let own = ("Players/02 - B/portrait.png", 500);
    says(portraits, 0, &[], &[("01.png", 1000), own]);
    says(
        &row.label,
        3,
        &[],
        &[("01 - A", 25 * mb + 10), ("02 - B", 20 * mb + 520)],
    );
}

// Seven folders, the first backing referees 01 and 35: the label lists it once among the five
// largest, a tie in the order of the folders. The referees have no portraits cell.
#[test]
fn a_labels_largest_players_are_five_folders_each_once() {
    let mut export = TestExport::new("refs Cup", PesVersion::Pes21).file(
        "players.txt",
        "01 A\n02 B\n03 C\n04 D\n05 E\n06 F\n07 G\n35 A\n",
    );
    for (folder, size) in [
        ("A", 900),
        ("B", 100),
        ("C", 500),
        ("D", 700),
        ("E", 500),
        ("F", 200),
        ("G", 600),
    ] {
        export = export.sized(&format!("Players/{folder}/face.dds"), size);
    }
    let (checked, teams) = checked_source(&export, None, false);
    let row = export_row(checked, &teams, false).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let Position::Cell(last) = &lines[1].groups[0][11] else {
        panic!("premise: referee 35 has a cell")
    };
    assert_eq!(last.size, cell_of(lines, "01").size, "premise: one folder");
    let largest = [("A", 900), ("D", 700), ("G", 600), ("C", 500), ("E", 500)];
    says(&row.label, 0, &[], &largest);
}

// With no `Portraits/` folder the cell has none of its own: a portrait is named by its whole path.
#[test]
fn a_portraits_cell_with_no_folder_names_its_files_by_their_paths() {
    let export = TestExport::new("a Midcup Portraits", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .sized("Players/05 - A/face.dds", 100)
        .sized("Players/05 - A/portrait.png", 40);
    let (checked, teams) = checked_source(&export, None, true);
    let row = export_row(checked, &teams, false).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let portrait = ("Players/05 - A/portrait.png", 40);
    says(cell_of(lines, "1/1"), 0, &[], &[portrait]);
}

// A folder on two slots gives both its portrait, which is still one file.
#[test]
fn a_portrait_that_serves_two_slots_is_measured_once() {
    let export = TestExport::new("a Midcup Portraits", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .file("players.txt", "05 A\n07 A\n")
        .sized("Players/A/face.dds", 100)
        .sized("Players/A/portrait.png", 40);
    let (checked, teams) = checked_source(&export, None, true);
    let row = export_row(checked, &teams, false).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let portraits = cell_of(lines, "2/2");
    assert_eq!(portraits.size.map(|size| size.disk), Some(40));
    says(portraits, 0, &[], &[("Players/A/portrait.png", 40)]);
}

// Boots and gloves linked by one player: both folders are named, and both weigh in his cell.
#[test]
fn a_player_s_cell_measures_each_folder_he_links() {
    let export = TestExport::new("a Midcup Links", PesVersion::Pes21)
        .without(Requirement::Portraits)
        .sized("Players/05 - A/face.dds", 100)
        .sized("Players/05 - A/Crocs.boots", 0)
        .sized("Players/05 - A/Grip.gloves", 0)
        .sized("Boots/Crocs/boots.png", 70)
        .sized("Gloves/Grip/gloves.png", 30);
    let (checked, teams) = checked_source(&export, None, true);
    let row = export_row(checked, &teams, false).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    let player = cell_of(lines, "05");
    assert_eq!(player.size.map(|size| size.disk), Some(200));
    let shared = named(&player.size_detail.shared);
    assert_eq!(shared, [("Boots/Crocs", 70), ("Gloves/Grip", 30)]);
}

// An export the structure pass refused has no resolved links: each cell still has the size
// of its own folder's files, and its window names those alone and no shared folder.
#[test]
fn a_refused_exports_cells_carry_their_own_folders_sizes() {
    let mb = 1_048_576;
    let (mut checked, teams) = sizes_checked(Some(sizes_vram()));
    checked.resolved = None;
    let row = export_row(checked, &teams, false).0;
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
    let own = [("face.dds", 10 * mb), ("Crocs.boots", 10)];
    says(cell_of(lines, "01"), 0, &[], &own);
    let own = [
        ("kit_mask.dds", 4 * mb),
        ("kit.dds", 2 * mb),
        ("config.toml", 100),
    ];
    says(cell_of(lines, "K1"), 0, &[], &own);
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
    // The kit's own 6 MB and 100 bytes on disk, and the all/ textures it takes: one the map
    // measures at 50 bytes, two it measures at 1 MB, and one of 1 MB on disk.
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
        assert_eq!(cell.size_detail.assumed_dxt5, 0, "{}", cell.text);
    }
    assert_eq!(row.label.size.and_then(|size| size.vram), None);
    assert_eq!(row.label.size_detail.assumed_dxt5, 0);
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
    let row = export_row(checked, &teams, false).0;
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

// The validation drops a file of another kind, in `Portraits/` or in the player's folder, and one
// in a folder under `Portraits/`, whatever player their names give. The second export's team is
// not on the list, so its row is its listing's alone.
#[test]
fn a_file_the_validation_drops_is_no_portrait() {
    for (name, listed) in [("a Midcup Cup", true), ("v Midcup Cup", false)] {
        let mut export = TestExport::new(name, PesVersion::Pes21)
            .without(Requirement::Portraits)
            .sized("Portraits/05.pdn", 40)
            .sized("Portraits/old/06.dds", 50)
            .sized("Portraits/07.dds", 60)
            .sized("Players/08 - D/portrait.psd", 70);
        for player in ["05 - A", "06 - B", "07 - C", "08 - D"] {
            export = export.sized(&format!("Players/{player}/face.dds"), 10);
        }
        let (checked, teams) = checked_source(&export, None, listed);
        assert_eq!(checked.resolved.is_some(), listed, "premise");
        let row = export_row(checked, &teams, false).0;
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        let cell = cell_of(lines, "1/4");
        assert_eq!(cell.size.map(|size| size.disk), Some(60), "{name}");
        let TopBox::Portraits { portraits, .. } = &cell.top else {
            panic!("the portraits' box: {:?}", cell.top)
        };
        let tiles: Vec<&str> = portraits
            .iter()
            .flatten()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(tiles, ["Portraits/07.dds"], "{name}");
        let TopBox::Player { portrait, .. } = &cell_of(lines, "08").top else {
            panic!("a player's box")
        };
        assert_eq!(*portrait, None, "{name}: a .psd shows no picture");
    }
}

// The log and the window list a finding once for each time it is on the cell.
#[test]
fn a_player_listed_twice_at_one_slot_has_his_findings_once() {
    let export = TestExport::new("a Midcup Twice", PesVersion::Pes21)
        .sized("Players/Alice/face.dds", 10)
        .file("players.txt", b"01 Alice\n01 Alice\n");
    let (mut checked, teams) = checked_source(&export, None, false);
    checked.messages.push(Message {
        code: MessageCode {
            tool_id: crate::messages::TOOL_ID,
            code: std::borrow::Cow::Borrowed("folder_finding"),
        },
        severity: Severity::Warning,
        disposition: Disposition::Keep,
        scope: Scope::Folder {
            export_id: ExportId(0),
            path: ScopePath::new("Players/Alice").unwrap(),
        },
        context: Vec::new(),
    });
    let row = export_row(checked, &teams, false).0;
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    assert_eq!(cell_of(lines, "01").messages.len(), 1);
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
    let row = export_row(checked, &teams, false).0;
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
// size still counts every file the listing holds, at any depth: `Kit Textures/`'s,
// a root folder that is no content folder, and `Faces/`'s, the old players folder.
#[test]
fn an_old_layout_exports_label_counts_its_root_folders_files() {
    let mb = 1_048_576;
    let export = TestExport::new("a Midcup Old", PesVersion::Pes21)
        .sized("Kit Textures/714/kit.dds", 2 * mb)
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
    let (row, layout) = export_row(checked, &teams, false);
    assert!(
        matches!(row.body, RowBody::Messages(_)),
        "the row shows its message in place of its cells"
    );
    assert!(layout.is_none(), "no cell for a compile's results");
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
    let measured = VramSize {
        bytes: 50,
        assumed_dxt5: None,
    };
    vram.insert(ScopePath::new("Players/01 - A/face.dds").unwrap(), measured);
    let (checked, teams) = checked_source(&export, Some(vram), true);
    let row = export_row(checked, &teams, false).0;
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

// An export refused beside another of its team was checked first, so its kit's menu colours are
// there, for a kit that will not be compiled.
#[test]
fn a_refused_export_s_kit_cell_carries_no_menu_icon() {
    for refused in [false, true] {
        let (mut checked, teams) = sizes_checked(None);
        let menu = KitMenu {
            colors: [[255, 0, 0], [0, 0, 255]],
            icon: 11,
        };
        checked.kit_menus.insert(KitSlot::P1, menu);
        if refused {
            checked.resolved = None;
        }
        let row = export_row(checked, &teams, false).0;
        let RowBody::Lines(lines) = &row.body else {
            panic!("the row has cells")
        };
        let icon = cell_of(lines, "K1").kit_icon;
        assert_eq!(icon.is_none(), refused, "refused: {refused}");
    }
}

// The logo reaches no output, so no box of a referee export's row names it.
#[test]
fn a_referee_export_s_pictured_files_hold_its_marker_and_not_its_logo() {
    let export = TestExport::new("refs Cup", PesVersion::Pes21)
        .file("players.txt", "01 A\n")
        .sized("Players/A/face.dds", 100)
        .sized("logo.png", 100)
        .sized("ref_marker.dds", 100);
    let (checked, _) = checked_source(&export, None, false);
    let files = pictured_files(&checked);
    assert_eq!(files, BTreeSet::from(["ref_marker.dds".to_owned()]));
}

// An export the deep pass's own finding drops has a VRAM map and no resolved
// export: its label and its cells still carry their VRAM sizes.
#[test]
fn a_dropped_export_keeps_its_vram_sizes() {
    let mb = 1_048_576;
    let (mut checked, teams) = sizes_checked(Some(sizes_vram()));
    checked.resolved = None;
    let row = export_row(checked, &teams, false).0;
    assert_eq!(
        row.label
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(17 * mb + 1980),
        "the label's VRAM size does not wait on resolved"
    );
    let RowBody::Lines(lines) = &row.body else {
        panic!("the row has cells")
    };
    assert_eq!(
        cell_of(lines, "01")
            .size
            .and_then(|size| size.bytes(export_grid::Unit::Vram)),
        Some(110),
        "01's own texture and link file, without the Boots folder his link names"
    );
}

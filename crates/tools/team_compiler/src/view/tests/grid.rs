//! The grid's rows: the cells a finding colours, the folder a cell opens, a row's
//! log lines, and the message shown in place of a row's cells.

use egui::Color32;

use super::*;
use crate::bins::{KitColorEntry, UniColorBin};

/// The codes of `cell`'s findings.
pub(super) fn codes(cell: &Cell) -> Vec<&str> {
    cell.messages
        .iter()
        .map(|message| message.code.code.as_ref())
        .collect()
}

/// The texts of the painted cells on the line of the node reading `label`, left to right.
fn line_texts(nodes: &[accesskit::Node], label: &str) -> Vec<String> {
    let on = nodes
        .iter()
        .find(|node| node.value() == Some(label))
        .and_then(accesskit::Node::bounds)
        .unwrap_or_else(|| panic!("no node reads {label:?}"));
    let mut cells: Vec<(f64, String)> = nodes
        .iter()
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let text = node.value()?;
            let middle = (bounds.y0 + bounds.y1) / 2.0;
            (bounds.x0 > on.x1 && on.y0 < middle && middle < on.y1)
                .then(|| (bounds.x0, text.to_owned()))
        })
        .collect();
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    cells.into_iter().map(|(_, text)| text).collect()
}

// TC-GUI-04
#[test]
fn the_view_shows_a_row_per_export_once_its_check_has_returned() {
    let temp = sandbox("view_grid_rows");
    let root = temp.path();
    list_teams(root);
    for folder in ["01 - A", "03 - B"] {
        add_player(root, "a Midcup Grid", folder);
    }
    for folder in ["g1", "p1"] {
        add_kit(root, "a Midcup Grid", folder);
    }
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/egg Midcup Tracer.zip"),
        root.join("exports/co Midcup Tracer.zip"),
    )
    .unwrap();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        tool.live_check.is_running(),
        "the first frame starts the check"
    );
    assert!(
        !shows_text(&nodes, "/a/"),
        "no row before the check returns"
    );

    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert_eq!(
        line_texts(&nodes, "/a/"),
        ["702", "01", "03", "2/2", "GK", "K1"]
    );
    assert_eq!(line_texts(&nodes, "/co/"), ["714", "05", "1/1", "GK"]);
    let rows = tool.live_check.rows();
    let folder = row(rows, "/a/");
    let mut cells = vec![player(folder, 1), player(folder, 3), portraits(folder)];
    cells.extend([kit(folder, 0), kit(folder, 1)]);
    for cell in cells.into_iter().map(Option::unwrap) {
        assert_eq!(
            (cell.state, cell.outline),
            (CellState::FullOk, None),
            "{cell:?}"
        );
    }
    assert_eq!(player(folder, 2), None, "02 is an empty position");
    assert_eq!(portraits(folder).unwrap().width, Width::Wide);
    let archive = row(rows, "/co/");
    for cell in [player(archive, 5), kit(archive, 0)]
        .into_iter()
        .map(Option::unwrap)
    {
        assert_eq!(
            (cell.state, cell.outline),
            (CellState::FullOk, None),
            "{cell:?}"
        );
    }
}

// TC-GUI-20
#[test]
fn a_referee_folder_backing_two_slots_colours_both() {
    let temp = sandbox("view_grid_referees");
    let root = temp.path();
    add_file(root, "refs Cup/players.txt", b"01 A\n02 B\n35 A\n");
    add_player(root, "refs Cup", "A");
    add_player(root, "refs Cup", "B");
    add_file(root, "refs Cup/Players/A/notes.exe", b"");
    let rows = checked_rows(root);
    let referees = row(&rows, "/refs/");
    assert_eq!(
        referees.id,
        Some(IdCell::Blank {
            tooltip: Some("The referee export has no team ID")
        })
    );
    let drawn: Vec<usize> = (1..=46)
        .filter(|slot| player(referees, *slot).is_some())
        .collect();
    assert_eq!(drawn, [1, 2, 35], "35 on the second line, under 12");
    let (first, last) = (player(referees, 1).unwrap(), player(referees, 35).unwrap());
    assert_eq!(first.outline, Some(Outline::Error));
    assert_eq!(
        (first.outline, &first.messages),
        (last.outline, &last.messages)
    );
    assert_eq!(codes(first), ["file_type_disallowed"]);
    assert_eq!(player(referees, 2).unwrap().outline, None);
}

// A `/balls/` export is the Balls compiler's, skipped before it is read: like a referee
// export it has no team, so its ID cell stays blank rather than naming one.
#[test]
fn a_balls_export_s_id_cell_is_blank() {
    let temp = sandbox("view_grid_balls");
    let root = temp.path();
    list_teams(root);
    add_file(root, "balls Spring/Players/03 - B/portrait.dds", b"");
    let rows = checked_rows(root);
    assert_eq!(
        row(&rows, "/balls/").id,
        Some(IdCell::Blank { tooltip: None })
    );
}

// TC-GUI-21
#[test]
fn a_shared_folder_s_and_a_logo_s_findings_colour_the_label_alone() {
    let temp = sandbox("view_grid_label");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Label", "03 - A");
    add_kit(root, "co Midcup Label", "g1");
    add_file(root, "co Midcup Label/Boots/Solo/boots.fmdl", b"");
    let logo = fs::read(tracer().join("Kits/g1/kit.dds")).unwrap();
    add_file(root, "co Midcup Label/logo_small.dds", &logo);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(
        team.label.outline,
        Some(Outline::Error),
        "the worse of the two"
    );
    let label = codes(&team.label);
    for code in ["shared_folder_orphaned", "logo_small_without_main"] {
        assert!(label.contains(&code), "{code} in {label:?}");
    }
    for cell in [player(team, 3), kit(team, 0)]
        .into_iter()
        .map(Option::unwrap)
    {
        assert_eq!(cell.outline, None, "{cell:?}");
    }
}

// Two kit folders claiming one slot are both dropped by validation, one finding
// each, but the slot's cell is still theirs: both findings land on it.
#[test]
fn duplicate_kit_folders_share_the_slot_s_cell() {
    let temp = sandbox("view_grid_dup_kit");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_kit(root, "co Midcup Map", "p1 - A");
    add_kit(root, "co Midcup Map", "p1 - B");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let p1 = kit(team, 1).expect("the K1 cell");
    let duplicates = codes(p1)
        .into_iter()
        .filter(|code| *code == "kit_slot_duplicate")
        .count();
    assert_eq!(duplicates, 2, "one per folder: {:?}", codes(p1));
    assert!(
        !codes(&team.label).contains(&"kit_slot_duplicate"),
        "{:?}",
        codes(&team.label)
    );
}

// A finding about a player folder, or a file in one, is that player's: a dropped
// folder's included, which keeps its slot's cell.
#[test]
fn a_player_folder_s_finding_colours_its_player() {
    let temp = sandbox("view_grid_player");
    let root = temp.path();
    list_teams(root);
    for folder in ["01 - A", "03 - B", "07 - C"] {
        add_player(root, "co Midcup Map", folder);
    }
    add_file(root, "co Midcup Map/Players/03 - B/notes.exe", b"");
    add_file(root, "co Midcup Map/Players/07 - C/fpc_on", b"");
    add_file(root, "co Midcup Map/Players/07 - C/fpc_off", b"");
    complete(&root.join("exports/co Midcup Map"), PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(codes(player(team, 3).unwrap()), ["file_type_disallowed"]);
    assert_eq!(codes(player(team, 7).unwrap()), ["fpc_conflict"]);
    assert_eq!(player(team, 7).unwrap().outline, Some(Outline::Error));
    assert_eq!(player(team, 1).unwrap().outline, None);
    assert_eq!(team.label.outline, None, "{:?}", codes(&team.label));
}

// A player's portrait in his own folder is his cell's, not the portraits cell's.
#[test]
fn a_portrait_in_a_player_folder_colours_the_player() {
    let temp = sandbox("view_grid_own_portrait");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_file(
        root,
        "co Midcup Map/Players/03 - B/portrait.dds",
        b"not a texture",
    );
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let his = player(team, 3).unwrap();
    let unreadable = his
        .messages
        .iter()
        .find(|message| message.code.code == "texture_unreadable")
        .unwrap_or_else(|| panic!("{:?}", codes(his)));
    assert!(
        matches!(&unreadable.scope, studio_core::Scope::File { path, .. } if path.as_str() == "Players/03 - B/portrait.dds"),
        "{:?}",
        unreadable.scope
    );
    assert_eq!(his.outline, Some(Outline::Error));
    assert_eq!(portraits(team).unwrap().messages, Vec::new());
}

// A file of `Portraits/` is the portraits cell's.
#[test]
fn a_portraits_file_s_finding_colours_the_portraits_cell() {
    let temp = sandbox("view_grid_portraits");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    let portrait =
        fs::read(tracer().join("Players/05 - The Chad Stormworks Player/portrait.dds")).unwrap();
    add_file(root, "co Midcup Map/Portraits/player_03.dds", &portrait);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let cell = portraits(team).unwrap();
    assert_eq!(codes(cell), ["portrait_name_invalid"]);
    assert_eq!(cell.outline, Some(Outline::Error));
    assert_eq!(player(team, 3).unwrap().outline, None);
}

// A kit folder's finding is that kit's.
#[test]
fn a_kit_folder_s_finding_colours_its_kit() {
    let temp = sandbox("view_grid_kit");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_kit(root, "co Midcup Map", "g1");
    add_kit(root, "co Midcup Map", "p1 - Home");
    add_file(root, "co Midcup Map/Kits/p1 - Home/icon_99", b"");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let home = kit(team, 1).unwrap();
    assert!(
        codes(home).contains(&"kit_icon_invalid"),
        "{:?}",
        codes(home)
    );
    assert_eq!(home.outline, Some(Outline::Warning));
    assert_eq!(kit(team, 0).unwrap().outline, None, "GK");
}

// A kit folder validation drops keeps its cell: both layout markers in one kit
// (TC-KIT-06's input), in a Midcup export, which gets no empty kit in its place.
#[test]
fn a_dropped_kit_folder_keeps_its_cell() {
    let temp = sandbox("view_grid_dropped_kit");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_kit(root, "co Midcup Map", "g1");
    add_kit(root, "co Midcup Map", "p1");
    add_file(root, "co Midcup Map/Kits/p1/pre-fox", b"");
    add_file(root, "co Midcup Map/Kits/p1/fox", b"");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let home = kit(team, 1).expect("K1 drawn");
    assert_eq!(codes(home), ["kit_layout_conflict"]);
    assert_eq!(home.outline, Some(Outline::Error));
}

// A `Full` export is given an empty `Kits/p1` when no player kit survived, but the
// dropped folder keeps its cell: its finding is that kit's, not the label's.
#[test]
fn a_dropped_kit_folder_keeps_its_cell_past_the_synthetic_p1() {
    let temp = sandbox("view_grid_dropped_kit_full");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Full Spring", "03 - B");
    add_kit(root, "co Full Spring", "g1");
    add_kit(root, "co Full Spring", "p1 - Home");
    add_file(root, "co Full Spring/Kits/p1 - Home/pre-fox", b"");
    add_file(root, "co Full Spring/Kits/p1 - Home/fox", b"");
    complete(&root.join("exports/co Full Spring"), PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let home = kit(team, 1).expect("the K1 cell");
    assert_eq!(home.place, "Kits/p1 - Home");
    assert_eq!(codes(home), ["kit_layout_conflict"]);
    assert!(
        !codes(&team.label).contains(&"kit_layout_conflict"),
        "{:?}",
        codes(&team.label)
    );
}

// A `Full` export with no `g1` is given an empty `Kits/g1` to compile, which is no
// folder of the export: the GK column stays empty.
#[test]
fn a_full_export_without_a_keeper_kit_draws_no_gk_cell() {
    let temp = sandbox("view_grid_full_no_gk");
    let root = temp.path();
    list_teams(root);
    complete(&root.join("exports/co Full Spring"), PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    assert!(kit(row(&rows, "/co/"), 0).is_none(), "the GK column");
}

// A kept kit whose `colors.txt` gives two colors carries its menu icon and those
// colors; one without two listed colors carries none. With no installed game to look in, a dropped
// one carries the entry the bundled `UniColor.bin` holds for it.
// TC-GUI-10
#[test]
fn a_kit_cell_carries_its_menu_icon_and_menu_colours() {
    let temp = sandbox("view_grid_kit_menu");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Kits", "01 - A");
    for folder in ["g1", "p1", "p2", "p3"] {
        add_kit(root, "co Midcup Kits", folder);
    }
    add_file(root, "co Midcup Kits/Kits/p1/colors.txt", b"#c11200\n");
    fs::remove_file(root.join("exports/co Midcup Kits/Kits/p2/icon_11")).unwrap();
    add_file(root, "co Midcup Kits/Kits/p3/config.toml", b"not toml [");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let colors = [
        Color32::from_rgb(0xc1, 0x12, 0x00),
        Color32::from_rgb(0x41, 0x41, 0x41),
    ];
    assert_eq!(
        kit(team, 0).unwrap().kit_icon,
        Some(KitIcon { number: 11, colors }),
        "g1"
    );
    assert_eq!(kit(team, 1).unwrap().kit_icon, None, "p1");
    assert_eq!(
        kit(team, 2).unwrap().kit_icon,
        Some(KitIcon { number: 3, colors }),
        "p2"
    );
    let p3 = kit(team, 3).unwrap();
    assert_eq!(p3.outline, Some(Outline::Error), "p3");
    let bundled = kit_icon(3, [[19, 45, 63], [140, 9, 8]]);
    assert_eq!(p3.kit_icon, Some(bundled), "p3");
}

/// Installs a game under `root` whose `UniColor.bin` holds, in team 714's record, an entry for each
/// kit number of `kits` with icon 7 and a pair of its own, `[[kit, 1, 2], [kit, 3, 4]]`, which is
/// neither the one an `add_kit` kit lists nor the bundled record's.
fn install_kit_entries(root: &Path, kits: &[u8]) {
    install_pes(root);
    let bundled = crate::templates::Templates::embedded().uni_color().to_vec();
    let mut bin = UniColorBin::read(bundled).unwrap();
    for &kit in kits {
        let entry = KitColorEntry {
            kit,
            icon: 7,
            colors: [[kit, 1, 2], [kit, 3, 4]],
        };
        bin.set_kit(714, &entry).unwrap();
    }
    install_file(root, crate::paths::UNI_COLOR, &bin.into_bytes());
}

// The installed record holds p1 to p3 and no p9.
// TC-GUI-10
#[test]
fn a_dropped_kit_s_cell_alone_carries_its_installed_menu_icon_and_colours() {
    let temp = sandbox("view_grid_dropped_kit_menu");
    let root = temp.path();
    install_kit_entries(root, &[0, 1, 2]);
    list_teams(root);
    add_player(root, "co Midcup Kits", "01 - A");
    for folder in ["p1", "p2", "p3", "p9"] {
        add_kit(root, "co Midcup Kits", folder);
    }
    fs::remove_file(root.join("exports/co Midcup Kits/Kits/p2/colors.txt")).unwrap();
    // Each kit takes this texture, which is a finding on its folder that drops nothing.
    let texture = fs::read(tracer().join("Kits/g1/kit.dds")).unwrap();
    add_file(root, "co Midcup Kits/Kits/all/kit_back.dds", &texture);
    for folder in ["p3", "p9"] {
        let config = format!("co Midcup Kits/Kits/{folder}/config.toml");
        add_file(root, &config, b"not toml [");
    }

    let rows = checked_rows(root);
    let icon = |column| kit(row(&rows, "/co/"), column).unwrap().kit_icon;
    assert_eq!(icon(1), Some(tracer_icon()), "p1, kept, its colors listed");
    assert_eq!(icon(2), None, "p2, kept, none listed");
    let p2 = kit(row(&rows, "/co/"), 2).unwrap();
    assert_eq!(codes(p2), ["kit_textures_inherited"], "premise");
    let installed = kit_icon(7, [[2, 1, 2], [2, 3, 4]]);
    assert_eq!(icon(3), Some(installed), "p3, dropped");
    assert_eq!(icon(9), None, "p9, dropped, not in the installed record");
}

// A `Full` export whose only player kit and only goalkeeper kit are dropped is given an empty `p1`
// and `g1` to compile, which stand for no folder of the export: the dropped ones' cells still carry
// their installed entries.
// TC-GUI-10
#[test]
fn a_full_export_s_only_kit_of_a_kind_dropped_carries_its_installed_menu_icon() {
    let temp = sandbox("view_grid_full_dropped_kits");
    let root = temp.path();
    install_kit_entries(root, &[0, 0x10]);
    list_teams(root);
    for folder in ["g1", "p1"] {
        add_kit(root, "co Full Spring", folder);
        let config = format!("co Full Spring/Kits/{folder}/config.toml");
        add_file(root, &config, b"not toml [");
    }
    complete(&root.join("exports/co Full Spring"), PesVersion::Pes21, &[]);

    let rows = checked_rows(root);
    let icon = |column| kit(row(&rows, "/co/"), column).unwrap().kit_icon;
    assert_eq!(icon(0), Some(kit_icon(7, [[16, 1, 2], [16, 3, 4]])), "g1");
    assert_eq!(icon(1), Some(kit_icon(7, [[0, 1, 2], [0, 3, 4]])), "p1");
}

// A referee export has no team record, so its kits carry no menu icon however many
// colors their `colors.txt` gives.
#[test]
fn a_referee_export_s_kit_cell_carries_no_menu_icon() {
    let temp = sandbox("view_grid_refs_kit");
    let root = temp.path();
    add_file(root, "refs Cup/players.txt", b"01 A\n");
    add_player(root, "refs Cup", "A");
    add_kit(root, "refs Cup", "p1");
    let rows = checked_rows(root);
    let referees = row(&rows, "/refs/");
    assert_eq!(kit(referees, 1).expect("the K1 cell").kit_icon, None);
}

// An export dropped whole is drawn from its listing: here a team the teams list lacks,
// whose portraits count reads its `Portraits/` file. The copied player's own portrait is
// removed, so the count can come from that file alone.
#[test]
fn a_dropped_export_counts_its_portraits_from_its_listing() {
    let temp = sandbox("view_grid_dropped_export");
    let root = temp.path();
    list_teams(root);
    add_player(root, "v Midcup Map", "03 - B");
    let own = root.join("exports/v Midcup Map/Players/03 - B/portrait.dds");
    let portrait = fs::read(&own).unwrap();
    fs::remove_file(own).unwrap();
    add_file(root, "v Midcup Map/Portraits/03.dds", &portrait);
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    assert_eq!(
        team.id,
        Some(IdCell::Missing {
            tooltip: Some(
                "team_name_unknown: /v/ is not on the teams list. Type its ID (701-920) and \
                 press Enter to add it"
                    .to_owned()
            )
        })
    );
    assert!(codes(&team.label).contains(&"team_name_unknown"));
    assert_eq!(player(team, 3).unwrap().state, CellState::Blocked);
    assert_eq!(portraits(team).unwrap().text, "1/1");
}

// Two folders claiming one slot draw one cell, and the portraits count counts it once:
// `05 - A` and `05 - B`, each with a portrait, read `1/1`.
#[test]
fn two_folders_on_one_slot_count_the_slot_s_portrait_once() {
    let temp = sandbox("view_grid_portraits_one_slot");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "05 - A");
    add_player(root, "co Midcup Map", "05 - B");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(portraits(team).unwrap().text, "1/1");
}

// A dropped export's portraits count takes a `portrait.*` only directly in a player's
// folder: neither a folder holding other files and no portrait, nor one whose portrait
// sits a folder deeper, counts.
#[test]
fn a_dropped_export_counts_no_portrait_missing_from_a_player_s_own_folder() {
    let temp = sandbox("view_grid_dropped_no_portrait");
    let root = temp.path();
    list_teams(root);
    add_player(root, "v Midcup Map", "03 - B");
    add_player(root, "v Midcup Map", "05 - C");
    let players = root.join("exports/v Midcup Map/Players");
    fs::remove_file(players.join("03 - B/portrait.dds")).unwrap();
    assert!(
        fs::read_dir(players.join("03 - B"))
            .unwrap()
            .next()
            .is_some(),
        "premise: 03's folder holds other files"
    );
    fs::create_dir(players.join("05 - C/Old")).unwrap();
    fs::rename(
        players.join("05 - C/portrait.dds"),
        players.join("05 - C/Old/portrait.dds"),
    )
    .unwrap();
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    assert_eq!(player(team, 3).unwrap().state, CellState::Blocked);
    assert_eq!(portraits(team).unwrap().text, "0/2");
}

/// The canonical path of what `open` opens, so a test compares it with a path it built even
/// when the path it built is not the folder's real path.
pub(super) fn opened(open: Option<&Open>) -> Option<(&'static str, PathBuf)> {
    open.map(|open| match open {
        Open::Folder(path) => ("folder", fs::canonicalize(path).unwrap()),
        Open::Select(path) => ("select", fs::canonicalize(path).unwrap()),
    })
}

/// `opened`'s answer for a folder at `path`.
fn folder_at(path: &Path) -> Option<(&'static str, PathBuf)> {
    Some(("folder", fs::canonicalize(path).unwrap()))
}

// Each cell names its folder inside the export and opens it: the label the export's own,
// the portraits cell the export's `Portraits/` when it has one.
#[test]
fn each_cell_names_and_opens_its_folder() {
    let temp = sandbox("view_grid_folders");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_kit(root, "co Midcup Map", "g1");
    let portrait =
        fs::read(tracer().join("Players/05 - The Chad Stormworks Player/portrait.dds")).unwrap();
    add_file(root, "co Midcup Map/Portraits/03.dds", &portrait);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(team.key, "co Midcup Map");
    let export = root.join("exports/co Midcup Map");
    for (cell, place, folder) in [
        (&team.label, "co Midcup Map", export.clone()),
        (
            player(team, 3).unwrap(),
            "Players/03 - B",
            export.join("Players/03 - B"),
        ),
        (kit(team, 0).unwrap(), "Kits/g1", export.join("Kits/g1")),
        (
            portraits(team).unwrap(),
            "Portraits",
            export.join("Portraits"),
        ),
    ] {
        assert_eq!(cell.place, place);
        assert_eq!(opened(cell.open.as_ref()), folder_at(&folder), "{place}");
    }
}

// Under a layer the listing flattened (here a wrapper folder), a cell's folder is opened
// where it is on disk: the 03 cell opens `co Full Map/co Full Map/Players/03 - B`, the
// label still the export's own root.
#[test]
fn a_cell_under_a_flattened_wrapper_opens_the_folder_on_disk() {
    let temp = sandbox("view_grid_wrapper_open");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Full Map/co Full Map", "03 - B");
    complete(
        &root.join("exports/co Full Map/co Full Map"),
        PesVersion::Pes21,
        &[],
    );
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let export = root.join("exports/co Full Map");
    let Some(Open::Folder(on_disk)) = player(team, 3).unwrap().open.as_ref() else {
        panic!("the 03 cell opens a folder");
    };
    assert!(on_disk.is_dir(), "{on_disk:?} is a folder on disk");
    assert_eq!(
        opened(player(team, 3).unwrap().open.as_ref()),
        folder_at(&export.join("co Full Map/Players/03 - B"))
    );
    assert_eq!(
        opened(team.label.open.as_ref()),
        folder_at(&export),
        "the label's root"
    );
}

// With no `Portraits/` folder, the portraits are in the player folders: the cell has no one
// folder to open.
#[test]
fn a_portraits_cell_without_its_folder_opens_nothing() {
    let temp = sandbox("view_grid_no_portraits_folder");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    let rows = checked_rows(root);
    let cell = portraits(row(&rows, "/co/")).unwrap();
    assert_eq!(cell.messages, Vec::new(), "premise: no finding");
    assert_eq!(cell.place, "Portraits in the player folders");
    assert_eq!(cell.open, None);
}

// Every cell of an archive export opens the folder holding it, the archive selected.
#[test]
fn every_cell_of_an_archive_selects_the_archive() {
    let temp = sandbox("view_grid_archive_open");
    let root = temp.path();
    list_teams(root);
    let archive = root.join("exports/co Midcup Tracer.zip");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/egg Midcup Tracer.zip"),
        &archive,
    )
    .unwrap();
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(team.key, "co Midcup Tracer.zip");
    let selected = Some(("select", fs::canonicalize(&archive).unwrap()));
    for cell in [
        &team.label,
        player(team, 5).unwrap(),
        kit(team, 0).unwrap(),
        portraits(team).unwrap(),
    ] {
        assert_eq!(opened(cell.open.as_ref()), selected, "{}", cell.text);
    }
    assert_eq!(
        player(team, 5).unwrap().place,
        "Players/05 - The Chad Stormworks Player"
    );
}

// The window draws the legend's names itself: a name's node is its `interact`
// response's `widget_info`, which keeps the whole `entry.name` as the node's value, the
// two-line one's `\n` included.
#[test]
fn the_view_draws_the_legends_names() {
    let temp = sandbox("view_grid_legend");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    for name in [
        "Unchecked",
        "Checking",
        "Shallow check done\n(archive)",
        "Warning",
        "Error",
        "Done with warnings",
        "Done with errors",
        "Checked",
        "Done",
        "Blocked",
    ] {
        assert!(shows_text(&nodes, name), "the legend shows {name:?}");
    }
}

// The label's Copy messages copies the export's findings as the log prints them: the
// label's findings first, then the cells' left to right, Info included.
#[test]
fn a_row_s_log_lines_are_its_export_s_findings_as_the_log_prints_them() {
    let temp = sandbox("view_grid_log_lines");
    let root = temp.path();
    list_teams(root);
    for folder in ["03 - B", "07 - C"] {
        add_player(root, "co Midcup Map", folder);
    }
    add_file(root, "co Midcup Map/Players/03 - B/notes.exe", b"");
    add_file(root, "co Midcup Map/Players/07 - C/fpc_on", b"");
    add_file(root, "co Midcup Map/Players/07 - C/fpc_off", b"");
    add_file(root, "co Midcup Map/Boots/Solo/boots.fmdl", b"");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(
        team.log_lines,
        [
            "Warning - /co/ - shared_folder_orphaned at Boots/Solo: folder left out",
            "Info - /co/ - export_identified (team=/co/, id=714)",
            "Error - /co/ - file_type_disallowed at Players/03 - B (file=notes.exe, case=unknown): folder left out",
            "Error - /co/ - fpc_conflict at Players/07 - C: folder left out",
        ],
        "headed by the label, as the log shows them, not by the file name"
    );
}

// An export with no Warning and no Error has nothing to send its member, so its
// label offers no Copy messages, though the check's Info `export_identified` is in the log.
#[test]
fn a_clean_export_s_row_has_no_log_lines() {
    let temp = sandbox("view_grid_clean_log_lines");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(
        team.label.outline, None,
        "premise: no Warning or Error on the label"
    );
    assert_eq!(team.log_lines, Vec::<String>::new());
}

// An export with neither `Full` nor `Midcup` right after its team name shows a warning in
// place of its cells, with a button for each. The one further on in the name goes with both.
#[test]
fn an_export_without_its_coverage_tag_shows_its_message() {
    let temp = sandbox("view_grid_tag_missing");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Spring Full 2026", "03 - B");
    let rows = checked_rows(root);
    let button = |label, renamed: &str| export_grid::GridButton {
        label,
        tooltip: Some(format!("Renames the export: {renamed}")),
        waits: Some("Available once the check or compile ends"),
    };
    let message = RowBody::Messages(vec![export_grid::RowMessage {
        text: "Full or Midcup?".to_owned(),
        tone: Tone::Warning,
        buttons: vec![
            button("Full", "co Full Spring 2026"),
            button("Midcup", "co Midcup Spring 2026"),
        ],
    }]);
    assert_eq!(row(&rows, "/co/").body, message);
}

// An export in the old layout shows an error in place of its cells, and its remedy.
#[test]
fn an_old_layout_export_shows_its_message_and_upgrade() {
    let temp = sandbox("view_grid_layout_old");
    let root = temp.path();
    list_teams(root);
    for path in [
        "Faces/01 - A/face.model",
        "Kit Configs/co_DEF_1st_realUni.bin",
    ] {
        add_file(root, &format!("co Midcup Spring/{path}"), b"old");
    }
    let rows = checked_rows(root);
    let message = RowBody::Messages(vec![export_grid::RowMessage {
        text: "Old export format".to_owned(),
        tone: Tone::Error,
        buttons: vec![export_grid::GridButton {
            label: "Upgrade",
            tooltip: Some(
                "Moves the export to the old_exports folder and opens the Export upgrader"
                    .to_owned(),
            ),
            waits: Some("Available once the check or compile ends"),
        }],
    }]);
    assert_eq!(row(&rows, "/co/").body, message);
}

// A dropped player's portrait is still in the export, so the portraits cell counts him.
#[test]
fn a_dropped_player_s_portrait_still_counts() {
    let temp = sandbox("view_grid_dropped_portrait");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "01 - A");
    add_player(root, "co Midcup Map", "03 - B");
    add_file(root, "co Midcup Map/Players/03 - B/fpc_on", b"");
    add_file(root, "co Midcup Map/Players/03 - B/fpc_off", b"");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    assert_eq!(codes(player(team, 3).unwrap()), ["fpc_conflict"]);
    assert_ne!(player(team, 1).unwrap().state, CellState::Blocked);
    assert_eq!(portraits(team).unwrap().text, "2/2");
}

// Anything else is the label's: here a player folder whose name claims no slot.
#[test]
fn a_player_folder_at_no_slot_colours_the_label() {
    let temp = sandbox("view_grid_no_slot");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_player(root, "co Midcup Map", "15_Snuffy");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let label = codes(&team.label);
    assert!(label.contains(&"player_folder_number_invalid"), "{label:?}");
    assert_eq!(team.label.outline, Some(Outline::Error));
    assert_eq!(player(team, 15), None);
    assert_eq!(player(team, 3).unwrap().outline, None);
}

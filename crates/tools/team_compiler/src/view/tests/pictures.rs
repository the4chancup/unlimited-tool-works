//! The cells' top boxes: the pictures each names, and when the detail window's
//! picture cache reads a file again.

use super::*;

/// The folder that `cell` opens, which its export's pictures are read from.
fn export_folder(cell: &Cell) -> PathBuf {
    match &cell.open {
        Some(Open::Folder(folder)) => folder.clone(),
        other => panic!("{} opens {other:?}", cell.text),
    }
}

/// The picture `path` of the export in `export`.
fn picture(export: &Path, path: &str) -> PictureFile {
    PictureFile {
        export: export.to_owned(),
        path: path.to_owned(),
        kept: None,
    }
}

// A Full export with a logo, a kit whose main texture is `kit.dds`, and 22 of
// its 23 players with a portrait: 05's in his folder, 20 without, the others' in
// `Portraits/`.
// TC-GUI-31
#[test]
fn each_cell_s_box_names_the_pictures_the_compile_packs() {
    let temp = sandbox("view_grid_pictures");
    let root = temp.path();
    list_teams(root);
    let name = "co Full Pictures";
    for slot in 1..=23 {
        add_player(root, name, &format!("{slot:02} - P"));
    }
    let export = root.join("exports").join(name);
    let tracer_portrait =
        fs::read(tracer().join("Players/05 - The Chad Stormworks Player/portrait.dds")).unwrap();
    for slot in (1..=23).filter(|slot| *slot != 5) {
        fs::remove_file(export.join(format!("Players/{slot:02} - P/portrait.dds"))).unwrap();
        if slot != 20 {
            add_file(
                root,
                &format!("{name}/Portraits/{slot:02}.dds"),
                &tracer_portrait,
            );
        }
    }
    add_kit(root, name, "g1");
    complete(&export, PesVersion::Pes21, &[Requirement::Portraits]);
    assert!(export.join("logo.png").is_file(), "premise: the logo");
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let export = export_folder(&team.label);
    let logo = Some(picture(&export, "logo.png"));
    let portrait = |slot: u8| match slot {
        5 => Some(picture(&export, "Players/05 - P/portrait.dds")),
        20 => None,
        _ => Some(picture(&export, &format!("Portraits/{slot:02}.dds"))),
    };
    assert_eq!(team.label.top, TopBox::Logo(logo.clone()));
    assert_eq!(
        kit(team, 0).unwrap().top,
        TopBox::Picture(picture(&export, "Kits/g1/kit.dds"))
    );
    for slot in [5, 20, 1] {
        let expected = TopBox::Player {
            portrait: portrait(slot),
            logo: logo.clone(),
        };
        assert_eq!(player(team, slot.into()).unwrap().top, expected, "{slot}");
    }
    let expected = TopBox::Portraits {
        portraits: (1..=23).map(portrait).collect(),
        logo,
    };
    assert_eq!(portraits(team).unwrap().top, expected);
}

/// `root`'s `name` export holding the tracer's player as `05 - P` (his `portrait.dds`
/// inside) and the same texture as `Portraits/07.dds`, a portrait for a slot no folder
/// backs. Returns the export's folder.
fn orphan_portrait_export(root: &Path, name: &str) -> PathBuf {
    add_player(root, name, "05 - P");
    let export = root.join("exports").join(name);
    let portrait = fs::read(export.join("Players/05 - P/portrait.dds")).unwrap();
    add_file(root, &format!("{name}/Portraits/07.dds"), &portrait);
    export
}

/// The portraits box's tiles of the `orphan_portrait_export` export: 05's folder portrait
/// and 07's `Portraits/` file, no logo's tile (the export has none).
fn orphan_portrait_tiles() -> Vec<Option<&'static str>> {
    let portrait = |slot: u8| match slot {
        5 => Some("Players/05 - P/portrait.dds"),
        7 => Some("Portraits/07.dds"),
        _ => None,
    };
    (1..=23).map(portrait).chain([None]).collect()
}

// A `Portraits/` file for a slot with no player folder is packed all the same, so the
// box shows it; the count still counts players alone.
// TC-GUI-31
#[test]
fn the_portraits_box_shows_a_portrait_for_a_slot_with_no_folder() {
    let temp = sandbox("view_grid_orphan_portrait");
    let root = temp.path();
    list_teams(root);
    let export = orphan_portrait_export(root, "co Midcup Orphan");
    complete(&export, PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let cell = portraits(team).unwrap();
    assert_eq!(cell.text, "1/1");
    assert_eq!(top_paths(&cell.top), orphan_portrait_tiles());
}

// A slot with a folder portrait and a `Portraits/` file keeps the folder's in the box,
// as the compile keeps it.
// TC-GUI-31
#[test]
fn the_portraits_box_keeps_the_folder_s_portrait_over_the_slot_s_file() {
    let temp = sandbox("view_grid_portrait_order");
    let root = temp.path();
    list_teams(root);
    let name = "co Midcup Both";
    add_player(root, name, "05 - P");
    let export = root.join("exports").join(name);
    let portrait = fs::read(export.join("Players/05 - P/portrait.dds")).unwrap();
    add_file(root, &format!("{name}/Portraits/05.dds"), &portrait);
    complete(&export, PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    let team = row(&rows, "/co/");
    let mut expected: Vec<Option<&str>> = vec![None; 23];
    expected[4] = Some("Players/05 - P/portrait.dds");
    expected.push(None); // the logo's tile: the export has none
    assert_eq!(top_paths(&portraits(team).unwrap().top), expected);
}

/// The `/refs/` row and export folder of a referee export whose `players.txt` gives each
/// of `referees` its slot (each folder a copy of the tracer's player), holding the kit
/// folders `kits` and the root files `files`: `logo.png` gets a logo's bytes, any other
/// name the marker's.
fn referee_row(
    test: &str,
    referees: &[(u8, &str)],
    kits: &[&str],
    files: &[&str],
) -> (Row, PathBuf) {
    let temp = sandbox(test);
    let root = temp.path();
    let mut roster = String::new();
    for (slot, folder) in referees {
        roster.push_str(&format!("{slot:02} {folder}\n"));
        add_player(root, "refs Cup", folder);
    }
    add_file(root, "refs Cup/players.txt", roster.as_bytes());
    for folder in kits {
        add_kit(root, "refs Cup", folder);
    }
    let marker = fs::read(tracer().join("Kits/g1/kit.dds")).unwrap();
    let logo = dds_convert::encode_png(&[255; 16 * 16 * 4], 16, 16).unwrap();
    for file in files {
        let bytes = if *file == "logo.png" { &logo } else { &marker };
        add_file(root, &format!("refs Cup/{file}"), bytes);
    }
    complete(&root.join("exports/refs Cup"), PesVersion::Pes21, &[]);
    let rows = checked_rows(root);
    let referees = row(&rows, "/refs/").clone();
    let export = export_folder(&referees.label);
    (referees, export)
}

/// The label's box of a referee export holding `files` besides its referee, `A`.
fn referee_label_box(test: &str, files: &[&str]) -> (TopBox, PathBuf) {
    let (referees, export) = referee_row(test, &[(1, "A")], &[], files);
    (referees.label.top, export)
}

// TC-GUI-32
#[test]
fn a_referee_export_s_label_shows_its_marker_in_place_of_its_logo() {
    let (top, export) = referee_label_box("view_grid_ref_marker", &["ref_marker.dds", "logo.png"]);
    assert_eq!(top, TopBox::Logo(Some(picture(&export, "ref_marker.dds"))));
    let (top, _) = referee_label_box("view_grid_ref_logo_alone", &["logo.png"]);
    assert_eq!(top, TopBox::Logo(None));
    let (top, _) = referee_label_box("view_grid_ref_no_logo", &[]);
    assert_eq!(top, TopBox::Logo(None));
}

// A referee's portrait and a referee export's kit texture reach no output
// either, so no cell pictures them (each holds `portrait.dds`/`kit.dds` on disk).
// TC-GUI-32
#[test]
fn a_referee_export_s_cells_show_no_portrait_or_kit_texture() {
    let (referees, _) = referee_row("view_grid_ref_cells", &[(1, "A")], &["p1"], &["logo.png"]);
    assert_eq!(
        player(&referees, 1).expect("the 01 cell").top,
        TopBox::Player {
            portrait: None,
            logo: None
        },
        "A's folder holds portrait.dds"
    );
    assert_eq!(kit(&referees, 1).expect("the K1 cell").top, TopBox::Empty);
}

// An export dropped whole still shows its listing's pictures, but a
// dropped referee export's compile packs none of them (players_txt_slot_duplicate
// drops it while its roster still maps the folders to slots).
// TC-GUI-32
#[test]
fn a_dropped_referee_export_s_boxes_hold_no_unused_pictures() {
    let (referees, _) = referee_row(
        "view_grid_ref_dropped",
        &[(1, "A"), (1, "B")],
        &["p1"],
        &["logo.png"],
    );
    assert_eq!(
        player(&referees, 1).expect("the 01 cell").state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    assert_eq!(referees.label.top, TopBox::Logo(None));
    assert_eq!(
        player(&referees, 1).expect("the 01 cell").top,
        TopBox::Player {
            portrait: None,
            logo: None
        },
        "A and B each hold portrait.dds"
    );
    assert_eq!(kit(&referees, 1).expect("the K1 cell").top, TopBox::Empty);
}

// TC-GUI-32
#[test]
fn a_dropped_referee_export_s_label_shows_its_marker() {
    let (referees, export) = referee_row(
        "view_grid_ref_dropped_marker",
        &[(1, "A"), (1, "B")],
        &[],
        &["ref_marker.dds", "logo.png"],
    );
    assert_eq!(
        player(&referees, 1).expect("the 01 cell").state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    assert_eq!(
        referees.label.top,
        TopBox::Logo(Some(picture(&export, "ref_marker.dds")))
    );
}

// An export dropped whole (a team the teams list lacks) shows its pictures from its
// listing: its logo, its kit's texture, 03's portrait in his folder and 05's in
// `Portraits/`.
// TC-GUI-31
#[test]
fn a_dropped_export_s_boxes_name_the_pictures_of_its_listing() {
    let temp = sandbox("view_grid_dropped_pictures");
    let root = temp.path();
    list_teams(root);
    let name = "v Midcup Map";
    add_player(root, name, "03 - B");
    add_player(root, name, "05 - C");
    let export = root.join("exports").join(name);
    let own = export.join("Players/05 - C/portrait.dds");
    let portrait = fs::read(&own).unwrap();
    fs::remove_file(own).unwrap();
    add_file(root, &format!("{name}/Portraits/05.dds"), &portrait);
    add_kit(root, name, "g1");
    add_file(root, &format!("{name}/logo.png"), &portrait);
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    assert_eq!(
        player(team, 3).unwrap().state,
        CellState::Blocked,
        "premise"
    );
    let export = export_folder(&team.label);
    let logo = Some(picture(&export, "logo.png"));
    assert_eq!(team.label.top, TopBox::Logo(logo.clone()));
    assert_eq!(
        kit(team, 0).unwrap().top,
        TopBox::Picture(picture(&export, "Kits/g1/kit.dds"))
    );
    for (slot, file) in [(3, "Players/03 - B/portrait.dds"), (5, "Portraits/05.dds")] {
        let expected = TopBox::Player {
            portrait: Some(picture(&export, file)),
            logo: logo.clone(),
        };
        assert_eq!(player(team, slot).unwrap().top, expected, "{slot}");
    }
}

/// The checked rows of a sandbox named `sandbox_name` whose `/v/` export, "v Midcup
/// Caps", is made by `add` and then has its file `from` renamed `to`, both paths under
/// the export's folder.
fn rows_with_a_file_renamed(
    sandbox_name: &str,
    add: impl FnOnce(&Path, &str),
    from: &str,
    to: &str,
) -> Vec<Row> {
    let temp = sandbox(sandbox_name);
    let root = temp.path();
    list_teams(root);
    let name = "v Midcup Caps";
    add(root, name);
    let folder = root.join("exports").join(name);
    fs::rename(folder.join(from), folder.join(to)).unwrap();
    checked_rows(root)
}

// The grammar takes the kit texture's name in either case: `KIT.dds` is the kit's main
// texture as `kit.dds` is, so a dropped export's kit box pictures it.
// TC-GUI-31
#[test]
fn a_dropped_export_s_kit_texture_named_in_capitals_is_its_picture() {
    let rows = rows_with_a_file_renamed(
        "view_grid_dropped_kit_capitals",
        |root, name| add_kit(root, name, "g1"),
        "Kits/g1/kit.dds",
        "Kits/g1/KIT.dds",
    );
    let team = row(&rows, "/v/");
    assert_eq!(
        kit(team, 0).unwrap().state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    let export = export_folder(&team.label);
    assert_eq!(
        kit(team, 0).unwrap().top,
        TopBox::Picture(picture(&export, "Kits/g1/KIT.dds"))
    );
}

// The same for a player's portrait in his folder: `Portrait.dds` is the portrait's name
// in either case, so the box pictures it.
// TC-GUI-31
#[test]
fn a_dropped_export_s_portrait_named_in_capitals_is_its_picture() {
    let rows = rows_with_a_file_renamed(
        "view_grid_dropped_portrait_capitals",
        |root, name| add_player(root, name, "03 - B"),
        "Players/03 - B/portrait.dds",
        "Players/03 - B/Portrait.dds",
    );
    let team = row(&rows, "/v/");
    assert_eq!(
        player(team, 3).unwrap().state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    let export = export_folder(&team.label);
    assert_eq!(
        player(team, 3).unwrap().top,
        TopBox::Player {
            portrait: Some(picture(&export, "Players/03 - B/Portrait.dds")),
            logo: None,
        }
    );
}

// The same `Portraits/` file with no folder behind its slot, in an export the check
// dropped whole (a team the teams list lacks): the box shows the listing's pictures.
// TC-GUI-31
#[test]
fn a_dropped_export_s_portraits_box_shows_a_portrait_for_a_slot_with_no_folder() {
    let temp = sandbox("view_grid_dropped_orphan_portrait");
    let root = temp.path();
    list_teams(root);
    orphan_portrait_export(root, "v Midcup Orphan");
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    assert_eq!(
        player(team, 5).unwrap().state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    assert_eq!(
        top_paths(&portraits(team).unwrap().top),
        orphan_portrait_tiles()
    );
}

// A leftover `logo - Copy.png` is no logo by the grammar and sorts ahead of `logo.png`
// in the listing's fold order (a space ranks before the dot): the label's box names the
// main logo, not the first texture the listing holds.
// TC-GUI-31
#[test]
fn a_dropped_export_s_label_names_its_logo_not_another_root_texture() {
    let temp = sandbox("view_grid_dropped_logo_stray");
    let root = temp.path();
    list_teams(root);
    let name = "v Midcup Map";
    add_player(root, name, "03 - B");
    add_file(root, &format!("{name}/logo - Copy.png"), b"leftover");
    add_file(root, &format!("{name}/logo.png"), b"logo");
    assert!(
        vtree::fold_name("logo - Copy.png") < vtree::fold_name("logo.png"),
        "premise: the stray comes first in the listing's order"
    );
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    assert_eq!(
        player(team, 3).unwrap().state,
        CellState::Blocked,
        "premise: the check dropped the export"
    );
    let export = export_folder(&team.label);
    assert_eq!(
        team.label.top,
        TopBox::Logo(Some(picture(&export, "logo.png")))
    );
}

/// Extracts the archive at `archive` into `folder`, which it creates.
fn unzip(archive: &Path, folder: &Path) {
    let mut zip = archives::Archive::open(archive).unwrap();
    let entries: Vec<String> = zip
        .entries()
        .iter()
        .map(|entry| entry.path.clone())
        .collect();
    for entry in entries {
        let into = folder.join(&entry);
        fs::create_dir_all(into.parent().unwrap()).unwrap();
        fs::write(&into, zip.read(&entry).unwrap()).unwrap();
    }
}

/// The files `top` names, in the order the box draws them; `None` where a picture's spot is
/// empty.
fn top_files(top: &TopBox) -> Vec<Option<&PictureFile>> {
    match top {
        TopBox::Empty => Vec::new(),
        TopBox::Picture(file) => vec![Some(file)],
        TopBox::Logo(logo) => vec![logo.as_ref()],
        TopBox::Player { portrait, logo } => vec![portrait.as_ref(), logo.as_ref()],
        TopBox::Portraits { portraits, logo } => {
            portraits.iter().chain([logo]).map(Option::as_ref).collect()
        }
    }
}

/// The paths of `top_files`.
fn top_paths(top: &TopBox) -> Vec<Option<&str>> {
    let files = top_files(top).into_iter();
    files
        .map(|file| file.map(|file| file.path.as_str()))
        .collect()
}

/// Copies the tracer `.zip` fixture in as `root`'s `/co/` export, its archive spelled
/// `spelling`, and unzips it under another team's name, as `/a/`'s folder.
fn zip_and_folder(root: &Path, spelling: &str) {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/egg Midcup Tracer.zip");
    fs::copy(
        &fixture,
        root.join(format!("exports/co Midcup Tracer.{spelling}")),
    )
    .unwrap();
    unzip(&fixture, &root.join("exports/a Midcup Tracer"));
}

// A `.zip` gets the folder's deep check: its cells show the folder form's states.
// TC-GUI-04
#[test]
fn a_zip_export_s_cells_show_the_folder_form_s_states() {
    let temp = sandbox("view_grid_zip_states");
    let root = temp.path();
    list_teams(root);
    zip_and_folder(root, "zip");
    let rows = checked_rows(root);
    let (zipped, foldered) = (row(&rows, "/co/"), row(&rows, "/a/"));
    for (zip_cell, folder_cell) in [
        (&zipped.label, &foldered.label),
        (player(zipped, 5).unwrap(), player(foldered, 5).unwrap()),
        (kit(zipped, 0).unwrap(), kit(foldered, 0).unwrap()),
        (portraits(zipped).unwrap(), portraits(foldered).unwrap()),
    ] {
        assert_eq!(
            (zip_cell.state, zip_cell.outline),
            (folder_cell.state, folder_cell.outline),
            "{}",
            zip_cell.text
        );
    }
}

// A `.zip` export's boxes name the same pictures the folder form of the export gives,
// each a `PictureFile` of the archive itself, read from its own entry. The archive's
// own extension decides the read, in either case: `….ZIP` is the same zip as `….zip`.
// TC-GUI-31
#[test]
fn a_zip_export_s_boxes_name_the_pictures_the_folder_form_s_do() {
    for spelling in ["zip", "ZIP"] {
        let temp = sandbox(&format!("view_grid_zip_pictures_{spelling}"));
        let root = temp.path();
        list_teams(root);
        zip_and_folder(root, spelling);
        let archive = root.join(format!("exports/co Midcup Tracer.{spelling}"));
        let rows = checked_rows(root);
        let (zipped, foldered) = (row(&rows, "/co/"), row(&rows, "/a/"));
        for (zip_cell, folder_cell) in [
            (&zipped.label, &foldered.label),
            (player(zipped, 5).unwrap(), player(foldered, 5).unwrap()),
            (kit(zipped, 0).unwrap(), kit(foldered, 0).unwrap()),
            (portraits(zipped).unwrap(), portraits(foldered).unwrap()),
        ] {
            assert_eq!(
                top_paths(&zip_cell.top),
                top_paths(&folder_cell.top),
                "{}",
                zip_cell.text
            );
        }
        let TopBox::Logo(Some(logo)) = &zipped.label.top else {
            panic!("the label's box is {:?}", zipped.label.top);
        };
        assert_eq!(logo.export, archive, "the export is the zip itself");
        let mut tool = Tool::new();
        let egui_ctx = egui::Context::default();
        assert_eq!(read_size(&mut tool.detail, &egui_ctx, logo), [256, 256]);
    }
}

/// The cells of the row of an export holding the tracer's files whose boxes show its
/// pictures: the label, its player's, its kit's and the portraits'.
fn pictured_cells(row: &Row) -> [&Cell; 4] {
    [
        &row.label,
        player(row, 5).unwrap(),
        kit(row, 0).unwrap(),
        portraits(row).unwrap(),
    ]
}

/// `row`'s label's logo.
fn label_logo(row: &Row) -> &PictureFile {
    match &row.label.top {
        TopBox::Logo(Some(logo)) => logo,
        other => panic!("the label's box is {other:?}"),
    }
}

/// Asserts that every file the boxes of `row`'s `pictured_cells` name has its texture from
/// `pictures` at the first ask.
fn textures_at_once(pictures: &mut Pictures, ctx: &egui::Context, row: &Row, when: &str) {
    for cell in pictured_cells(row) {
        let files: Vec<&PictureFile> = top_files(&cell.top).into_iter().flatten().collect();
        assert!(!files.is_empty(), "{when}: {} names no picture", cell.text);
        for file in files {
            let texture = pictures.texture(ctx, file);
            assert!(texture.is_some(), "{when}: {}: {}", cell.text, file.path);
        }
    }
}

// The archive is gone once it is checked, so a texture can only come from what its row holds.
// TC-GUI-31
#[test]
fn a_7z_export_s_boxes_show_the_zip_form_s_pictures_without_the_archive() {
    let temp = sandbox("view_grid_7z_pictures");
    let root = temp.path();
    list_teams(root);
    add_archive(root, "egg Midcup Tracer.7z", "co Midcup Tracer.7z");
    add_archive(root, "egg Midcup Tracer.zip", "a Midcup Tracer.zip");
    let rows = checked_rows(root);
    fs::remove_file(root.join("exports/co Midcup Tracer.7z")).unwrap();
    let (packed, zipped) = (row(&rows, "/co/"), row(&rows, "/a/"));
    let mut detail = GridDetail::new();
    let egui_ctx = egui::Context::default();
    textures_at_once(&mut detail.pictures, &egui_ctx, packed, "checked");
    for (packed, zipped) in pictured_cells(packed)
        .into_iter()
        .zip(pictured_cells(zipped))
    {
        assert_eq!(top_paths(&packed.top), top_paths(&zipped.top));
        let files = top_files(&packed.top).into_iter().flatten();
        for (packed, zipped) in files.zip(top_files(&zipped.top).into_iter().flatten()) {
            let texture = detail.pictures.texture(&egui_ctx, packed).unwrap();
            let zip_size = read_size(&mut detail, &egui_ctx, zipped);
            assert_eq!(texture.size(), zip_size, "{}", packed.path);
        }
    }
}

// TC-GUI-31
#[test]
fn a_7z_export_s_boxes_are_empty_until_its_deep_check() {
    let temp = sandbox("view_grid_7z_pictures_steps");
    let root = temp.path();
    list_teams(root);
    add_archive(root, "egg Midcup Tracer.7z", "co Midcup Tracer.7z");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    next_step(&mut tool, &ctx);
    for step in ["the shallow check's", "the folder's"] {
        next_step(&mut tool, &ctx);
        for cell in pictured_cells(row(tool.rows(), "/co/")) {
            assert_eq!(cell.state, CellState::PartialOk, "premise: {step}");
            assert_eq!(cell.top, TopBox::Empty, "{step}: {}", cell.text);
        }
    }
    next_step(&mut tool, &ctx);
    let checked = row(tool.rows(), "/co/");
    for cell in pictured_cells(checked) {
        assert_eq!(cell.state, CellState::FullOk, "{}", cell.text);
    }
    let egui_ctx = egui::Context::default();
    textures_at_once(&mut Pictures::default(), &egui_ctx, checked, "its own step");
    finish_check(&mut tool, &ctx);
}

// A picture the window has let go of is given again from the row, whose archive the new check
// has not read yet.
#[test]
fn a_7z_export_checked_again_keeps_its_pictures_until_its_new_check() {
    let temp = sandbox("view_grid_7z_pictures_again");
    let root = temp.path();
    list_teams(root);
    add_archive(root, "egg Midcup Tracer.7z", "co Midcup Tracer.7z");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);

    tool.start_check(&ctx, Reach::Every);
    let egui_ctx = egui::Context::default();
    for step in ["first", "the shallow check's"] {
        next_step(&mut tool, &ctx);
        tool.detail.pictures.clear();
        let checked = row(tool.rows(), "/co/").clone();
        textures_at_once(&mut tool.detail.pictures, &egui_ctx, &checked, step);
    }
    finish_check(&mut tool, &ctx);
}

// Both logos are `logo.png` in an archive of one name.
#[test]
fn a_replaced_7z_export_s_box_shows_its_new_logo() {
    let temp = sandbox("view_grid_7z_pictures_replaced");
    let root = temp.path();
    list_teams(root);
    let archive = "co Midcup Map.7z";
    add_archive(root, "egg Midcup Tracer.7z", archive);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let old = label_logo(row(tool.rows(), "/co/")).clone();

    add_archive(root, "co Midcup Small Logo.7z", archive);
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    let new = label_logo(row(tool.rows(), "/co/")).clone();
    assert_eq!((&old.export, &old.path), (&new.export, &new.path));
    // The old one is asked for first, so its texture is there to be given for the new one.
    let egui_ctx = egui::Context::default();
    let mut size = |logo: &PictureFile| {
        let texture = tool.detail.pictures.texture(&egui_ctx, logo);
        texture.expect("held by the row").size()
    };
    assert_eq!(size(&old), [256, 256]);
    assert_eq!(size(&new), [4, 2]);
}

// The refusal comes once both archives are let go.
#[test]
fn two_7z_exports_of_one_team_each_show_their_pictures() {
    let temp = sandbox("view_grid_7z_pictures_refused");
    let root = temp.path();
    list_teams(root);
    let archives = ["co Midcup Map.7z", "co Midcup Tracer.7z"];
    for archive in archives {
        add_archive(root, "egg Midcup Tracer.7z", archive);
    }
    let rows = checked_rows(root);
    for archive in archives {
        let refused = keyed(&rows, archive);
        let state = player(refused, 5).unwrap().state;
        assert_eq!(state, CellState::Blocked, "premise: {archive}");
        let egui_ctx = egui::Context::default();
        textures_at_once(&mut Pictures::default(), &egui_ctx, refused, archive);
    }
}

// TC-GUI-31
#[test]
fn a_disabled_7z_export_s_boxes_stay_empty() {
    let temp = sandbox("view_grid_7z_pictures_disabled");
    let root = temp.path();
    list_teams(root);
    let archive = "co Midcup Disabled.7z";
    add_archive(root, archive, archive);
    let rows = checked_rows(root);
    let disabled = row(&rows, "/co/");
    assert!(disabled.off, "premise");
    for cell in [
        &disabled.label,
        player(disabled, 5).unwrap(),
        portraits(disabled).unwrap(),
    ] {
        assert_eq!(cell.top, TopBox::Empty, "{}", cell.text);
    }
}

// The team is not in the teams list, so the boxes show the listing's files, the broken logo
// among them: a kept export's would leave out the logo its check dropped.
#[test]
fn a_7z_export_s_broken_logo_leaves_its_other_pictures() {
    let temp = sandbox("view_grid_7z_pictures_broken");
    let root = temp.path();
    list_teams(root);
    add_archive(root, "co Midcup Broken Logo.7z", "v Midcup Broken.7z");
    let rows = checked_rows(root);
    let team = row(&rows, "/v/");
    let held: Vec<(&str, bool)> = [&team.label, player(team, 5).unwrap(), kit(team, 0).unwrap()]
        .into_iter()
        .flat_map(|cell| top_files(&cell.top).into_iter().flatten())
        .map(|file| (file.path.as_str(), file.kept.is_some()))
        .collect();
    let portrait = "Players/05 - The Chad Stormworks Player/portrait.dds";
    assert_eq!(
        held,
        [
            ("logo.png", false),
            (portrait, true),
            ("logo.png", false),
            ("Kits/g1/kit.dds", true),
        ]
    );
}

/// `file`'s texture size once the detail window's worker has read it: a hang guard of
/// 120 s, not a speed bound. A read that ended with no texture fails at once.
fn read_size(detail: &mut GridDetail, ctx: &egui::Context, file: &PictureFile) -> [usize; 2] {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        detail.pictures.receive(ctx);
        if let Some(texture) = detail.pictures.texture(ctx, file) {
            return texture.size();
        }
        assert!(
            detail.pictures.is_loading(file),
            "{file:?} ended with no texture"
        );
        assert!(Instant::now() < deadline, "{file:?} not read in 120 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

// Read again at every step of a check, the open window's picture would blink at each `.7z`.
#[test]
fn a_picture_is_read_again_once_a_check_reads_its_export_and_kept_until_then() {
    let temp = sandbox("view_pictures_new_rows");
    let root = temp.path();
    list_teams(root);
    let archive = "co Midcup Map.7z";
    add_archive(root, "egg Midcup Tracer.7z", archive);
    let ctx = tool_context(root, "");
    let egui_ctx = egui::Context::default();
    let mut tool = Tool::new();
    let png = |width, height| {
        let pixels = vec![255; 4 * width as usize * height as usize];
        dds_convert::encode_png(&pixels, width, height).unwrap()
    };
    let export = root.join("exports/egg Midcup Tracer");
    fs::write(export.join("logo.png"), png(4, 2)).unwrap();
    let file = picture(&export, "logo.png");
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert_eq!(read_size(&mut tool.detail, &egui_ctx, &file), [4, 2]);

    add_archive(root, "co Midcup Spring.7z", archive);
    tool.start_check(&ctx, Reach::Changed);
    for step in ["first", "the shallow check's"] {
        next_step(&mut tool, &ctx);
        let held = tool.detail.pictures.texture(&egui_ctx, &file);
        assert!(held.is_some(), "kept, step: {step}");
    }
    finish_check(&mut tool, &ctx);

    fs::write(export.join("logo.png"), png(2, 4)).unwrap();
    tool.start_check(&ctx, Reach::Changed);
    finish_check(&mut tool, &ctx);
    assert_eq!(read_size(&mut tool.detail, &egui_ctx, &file), [2, 4]);
}

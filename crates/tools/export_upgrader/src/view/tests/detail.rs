//! The detail window's tests: the upgrader's own state words, no top box,
//! the cells' From and To paths, Open the old folder, the double-click that
//! opens the old path, and the note an export with an Error carries.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use egui::accesskit;
use export_grid::{Cell, Open, Position, RowBody};
use pes_version::PesVersion;
use studio_core::{HelpTarget, ShellRequest};

use super::{
    KIT_NOTE, Window, bad_note_window, button, centre, click, click_cell, collect, copy_dir, draw,
    draw_empty, fixture_export, game_save, grid_row, labeled, old_export, open, painted,
    planned_outputs, press, read_directly, read_to_end, reads, release, rest, wear,
};

/// The note every cell but the label carries while the export holds an Error.
const UNWRITTEN: &str = "An export with an Error is not written: fix the red cell first";

/// How many widgets read `text`: a `ui.label` also leaves a TextRun node, so
/// only Labels count.
fn count(nodes: &[accesskit::Node], text: &str) -> usize {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && reads(node, text))
        .count()
}

/// A double-click on the cell `text` labels: two presses and releases.
fn double_click_cell(w: &mut Window, text: &str) {
    let at = centre(labeled(&draw_empty(w), text));
    for events in [press(at), release(at), press(at), release(at)] {
        draw(w, events);
    }
}

/// The file manager's record: every `Open` the view hands it from here on.
fn record_opens(w: &mut Window) -> Arc<Mutex<Vec<Open>>> {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let record = opened.clone();
    w.tool.file_manager = Box::new(move |open| record.lock().unwrap().push(open.clone()));
    opened
}

/// The top box's rectangles the last frame painted: 180 high and the detail
/// window's width, not the screen's.
fn top_boxes(w: &Window) -> usize {
    w.window
        .shapes
        .iter()
        .filter(|clipped| {
            matches!(
                &clipped.shape,
                egui::Shape::Rect(rect)
                    if rect.rect.height() == 180.0 && rect.rect.width() < 400.0
            )
        })
        .count()
}

/// Whether `text` was painted this frame.
fn paints(w: &Window, text: &str) -> bool {
    painted(w).iter().any(|run| run == text)
}

/// `name`'s fixture folder zipped as `old_exports/<name>.zip`, its one
/// wrapper folder `name/` inside as the archives on disk hold it, completed
/// for a clean upgrade first.
fn archive_export(w: &Window, name: &str) {
    archive_export_files(w, name, &[]);
}

/// A read folder export with its save discovered and its read done; the
/// save's path, for the tests' read-directly premises.
fn read_folder_export(w: &mut Window, name: &str) -> PathBuf {
    old_export(w, name);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(w);
    read_to_end(w);
    save
}

/// Each heading over its path, From's over To's, as the window draws them:
/// read from where each is drawn, since AccessKit's node order is not the
/// window's.
fn from_over_to(nodes: &[accesskit::Node], from: &str, to: &str) {
    let tops = ["From", from, "To", to].map(|text| {
        (
            text,
            labeled(nodes, text)
                .bounds()
                .expect("a drawn line has bounds")
                .y0,
        )
    });
    for pair in tops.windows(2) {
        assert!(
            pair[0].1 < pair[1].1,
            "{} over {}: {tops:?}",
            pair[0].0,
            pair[1].0
        );
    }
}

/// `co Spring` with `files` added and `wears` set on its save, the save
/// discovered and the read done; the window and the save's path, for the
/// tests' read-directly premises.
fn read_window(
    test: &str,
    files: &[(&str, &[u8])],
    wears: &[(u32, u32, u32)],
) -> (Window, PathBuf) {
    let mut w = open(test, PesVersion::Pes21);
    fixture_export(&w, "co Spring", files);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, wears);
    draw_empty(&mut w);
    read_to_end(&mut w);
    (w, save)
}

/// `name`'s fixture folder plus `files`, zipped as
/// `old_exports/<name>.zip` with the folder inside one wrapper folder, as
/// `archive_export` packs the fixture alone.
fn archive_export_files(w: &Window, name: &str, files: &[(&str, &[u8])]) {
    let src = w.root.join("archive_src").join(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy_dir(&from, &src);
    for (path, bytes) in files {
        let file = src.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    crate::test_support::complete_old(&src);
    let mut files = Vec::new();
    collect(&src, &src, &mut files);
    files.sort();
    let zip_path = w.root.join("old_exports").join(format!("{name}.zip"));
    fs::create_dir_all(zip_path.parent().unwrap()).unwrap();
    let file = fs::File::create(&zip_path).unwrap();
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (relative, bytes) in files {
        zip.start_file(format!("{name}/{relative}"), options)
            .unwrap();
        std::io::Write::write_all(&mut zip, &bytes).unwrap();
    }
    zip.finish().unwrap();
}

/// The Escape key went down: the pinned detail window closes.
fn escape(w: &mut Window) {
    draw(
        w,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }],
    );
}

/// The bytes of `name`'s kit config fixture.
fn kit_config_named(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/kit_configs/4CCG VGL26")
            .join(name),
    )
    .unwrap()
}

/// The p1 kit config's bytes, read from the fixture.
fn kit_config() -> Vec<u8> {
    kit_config_named("XXX_DEF_1st_realUni.bin")
}

/// The files the kit cell's tests add to `co Spring`: the kit Note, the p1
/// config and a p1 texture.
fn kit_files(config: &[u8]) -> [(&'static str, &[u8]); 3] {
    [
        ("co Note.txt", KIT_NOTE.as_bytes()),
        ("Kit Configs/XXX_DEF_1st_realUni.bin", config),
        ("Kit Textures/u0XXXp1.dds", b"texture"),
    ]
}

// EU-GUI-11
#[test]
fn a_face_cells_window_shows_its_paths_and_the_label_s_the_output() {
    let mut w = open("detail_face_paths", PesVersion::Pes21);
    let save = read_folder_export(&mut w, "co Spring");
    let ready_before = count(&draw_empty(&mut w), "Ready");

    // The face cell's window: its title, Ready, From its face folder, To its
    // player folder, and no top box.
    let nodes = click_cell(&mut w, "05");
    labeled(&nodes, "/co/ face 05");
    assert_eq!(
        count(&nodes, "Ready"),
        ready_before + 1,
        "the legend's and the window's Ready"
    );
    from_over_to(&nodes, "Faces/XXX05 - A", "Players/05 - A");
    assert_eq!(top_boxes(&w), 0, "no top box painted");

    // The label's window: From the old export, To the output folder's name.
    assert_eq!(
        read_directly(&w, "co Spring", &save).output_name,
        "co Full Spring",
        "premise: the read names the output"
    );
    let nodes = click_cell(&mut w, "/co/");
    from_over_to(&nodes, "old_exports/co Spring", "exports/co Full Spring");
}

// EU-GUI-11
#[test]
fn a_double_click_opens_the_old_path() {
    let mut w = open("detail_double_click", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let opened = record_opens(&mut w);
    let export = w.root.join("old_exports/co Spring");

    // The face cell opens its face folder inside the export.
    double_click_cell(&mut w, "05");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Folder(export.join("Faces/XXX05 - A"))],
        "the face cell's folder"
    );
    // The label opens the export's own folder. The rest first: so soon after
    // the face cell's double-click, egui counts the label's second click as a
    // triple click, not a double.
    rest(&mut w);
    double_click_cell(&mut w, "/co/");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![
            Open::Folder(export.join("Faces/XXX05 - A")),
            Open::Folder(export.clone()),
        ],
        "the label's folder"
    );

    // An archive export: the label and the face cell select the archive.
    let mut w = open("detail_double_click_archive", PesVersion::Pes21);
    archive_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let opened = record_opens(&mut w);
    let archive = w.root.join("old_exports/co Spring.zip");
    double_click_cell(&mut w, "05");
    rest(&mut w);
    double_click_cell(&mut w, "/co/");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Select(archive.clone()), Open::Select(archive),],
        "the archive selected for the face cell and the label"
    );
}

// EU-GUI-11
#[test]
fn a_player_cell_with_no_face_folder_opens_nothing() {
    // Slot 06 alone wears `Boots/k0430 - Crocs`, which moves into his folder:
    // he has a player folder and a cell, but no face folder to open, in a
    // folder export and in an archive alike.
    let boots: &[(&str, &[u8])] = &[("Boots/k0430 - Crocs/boots.fmdl", b"boots")];
    let wears = [(71406, 430, 0)];
    let (mut w, save) = read_window("detail_no_face_folder", boots, &wears);
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        read.folders.contains_key(&6) && !read.faces.contains_key(&6),
        "premise: slot 06 has a player folder and no face folder: {:?}, {:?}",
        read.folders,
        read.faces
    );
    drop(read);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, "06");
    assert_eq!(*opened.lock().unwrap(), vec![], "the folder export's cell");

    let mut w = open("detail_no_face_folder_archive", PesVersion::Pes21);
    archive_export_files(&w, "co Spring", boots);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &wears);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, "06");
    assert_eq!(*opened.lock().unwrap(), vec![], "the archive's cell");
}

// EU-GUI-11
#[test]
fn the_old_folder_button_hands_the_file_manager_the_export() {
    let mut w = open("detail_old_folder_button", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let opened = record_opens(&mut w);

    click_cell(&mut w, "05");
    // Past the pin's hold, the window takes the pointer again.
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    let at = centre(button(&nodes, "Open the old folder"));
    draw(&mut w, press(at));
    draw(&mut w, release(at));
    draw_empty(&mut w);
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Folder(w.root.join("old_exports/co Spring"))],
        "the export's folder, not the face cell's"
    );
}

// EU-GUI-11
#[test]
fn an_unread_export_s_label_says_not_read_yet() {
    let mut w = open("detail_unread", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // No save is discovered, so the team export stays unread.
    draw_empty(&mut w);
    read_to_end(&mut w);
    let unread_before = count(&draw_empty(&mut w), "Not read yet");
    let nodes = click_cell(&mut w, "/co/");
    assert_eq!(
        count(&nodes, "Not read yet"),
        unread_before + 1,
        "the legend's and the window's"
    );
    assert_eq!(count(&nodes, "Unchecked"), 0, "not the CHECK words");
}

// EU-GUI-11
#[test]
fn the_error_note_is_on_every_cell_but_the_label() {
    let mut w = bad_note_window("detail_error_note");
    let row = grid_row(&w, "co BadNote");
    let export_grid::RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    assert!(
        matches!(lines[0].groups[0][4], export_grid::Position::Cell(_)),
        "premise: slot 5's face cell: {:?}",
        lines[0].groups[0][4]
    );
    let nodes = click_cell(&mut w, "05");
    labeled(&nodes, "/co/ face 05");
    assert!(paints(&w, UNWRITTEN), "the face cell's window shows it");
    // The Note cell, on the Boots line, as well as the Face line's.
    let nodes = click_cell(&mut w, "Note");
    labeled(&nodes, "/co/ file Note");
    assert!(paints(&w, UNWRITTEN), "the Note cell's window shows it");
    let nodes = click_cell(&mut w, "/co/");
    labeled(&nodes, "old_exports/co BadNote");
    assert!(!paints(&w, UNWRITTEN), "the label's window does not");

    // A clean export's face cell does not either.
    let mut w = open("detail_error_note_clean", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let nodes = click_cell(&mut w, "05");
    labeled(&nodes, "/co/ face 05");
    assert!(!paints(&w, UNWRITTEN), "a clean export's face cell");
}

// EU-GUI-11
#[test]
fn a_folder_two_players_wear_shows_its_link_in_each_wearer_s_window() {
    let (mut w, save) = read_window(
        "detail_worn_shared",
        &[("Boots/k0431/boots.fmdl", b"boots")],
        &[(71403, 431, 0), (71404, 431, 0)],
    );
    // The premises: slots 03 and 04 wear 0431, so the folder stays shared
    // and a `.boots` link is planned in each wearer's player folder.
    let read = read_directly(&w, "co Spring", &save);
    assert_eq!(
        read.worn
            .iter()
            .map(|f| f.wearers.clone())
            .collect::<Vec<_>>(),
        [vec![3, 4]],
        "one worn folder, worn by slots 03 and 04"
    );
    let link_of = |slot: u8| {
        planned_outputs(&read)
            .iter()
            .find(|output| {
                output.starts_with(&format!("{}/", read.folders[&slot]))
                    && output.ends_with(".boots")
            })
            .unwrap_or_else(|| panic!("a .boots link planned in slot {slot:02}'s folder"))
            .to_string()
    };

    // Both wearers' cells read `0431`; the click opens whichever the grid
    // meets first, so the window's wearer is read off its title.
    let nodes = click_cell(&mut w, "0431");
    let title = nodes
        .iter()
        .filter_map(|node| node.value())
        .find(|value| value.starts_with("/co/ boots "))
        .expect("the worn cell's window title");
    assert!(
        title == "/co/ boots 03" || title == "/co/ boots 04",
        "{title}"
    );
    let wearer: u8 = title
        .rsplit(' ')
        .next()
        .and_then(|slot| slot.parse().ok())
        .expect("the title ends in the wearer's slot");
    let link = link_of(wearer);
    for text in ["From", "Boots/k0431", "To", link.as_str()] {
        labeled(&nodes, text);
    }
    assert!(
        paints(
            &w,
            "The save has players 03, 04 wear them: the folder stays shared, a link in each player's folder."
        ),
        "the shared sentence naming both wearers"
    );
}

// EU-GUI-11
#[test]
fn a_folder_one_player_wears_moves_into_his_folder_or_stays_shared() {
    // Moved: on the Fox engine the one wearer's folder merges into his.
    let (mut w, save) = read_window(
        "detail_worn_moved",
        &[("Boots/k0430 - Crocs/boots.fmdl", b"boots")],
        &[(71405, 430, 0)],
    );
    let read = read_directly(&w, "co Spring", &save);
    let player = read.folders[&5].clone();
    assert!(
        planned_outputs(&read).contains(&format!("{player}/boots.fmdl").as_str()),
        "the folder's file is copied into his player folder: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let nodes = click_cell(&mut w, "0430");
    labeled(&nodes, "/co/ boots 05");
    for text in ["From", "Boots/k0430 - Crocs", "To", player.as_str()] {
        labeled(&nodes, text);
    }
    assert!(
        paints(
            &w,
            "The save has player 05 alone wear them: they move into his folder."
        ),
        "the move sentence"
    );

    // Kept shared: a file his folder already holds with other bytes keeps
    // the folder shared on the Fox engine too (the face folder's
    // `boots.fmdl` against the worn folder's).
    let (mut w, save) = read_window(
        "detail_worn_kept_shared",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Faces/XXX05 - A/boots.fmdl", b"face"),
        ],
        &[(71405, 430, 0)],
    );
    let read = read_directly(&w, "co Spring", &save);
    let player = read.folders[&5].clone();
    let link = planned_outputs(&read)
        .iter()
        .find(|output| output.starts_with(&format!("{player}/")) && output.ends_with(".boots"))
        .expect("a .boots link planned in his player folder")
        .to_string();
    assert!(
        !read.planned.iter().any(|write| {
            matches!(
                write,
                crate::staging::PlannedWrite::Copy { input, output }
                    if input.starts_with("Boots/k0430 - Crocs/")
                        && output.starts_with(&format!("{player}/"))
            )
        }),
        "nothing of the worn folder is copied into his: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let nodes = click_cell(&mut w, "0430");
    labeled(&nodes, "/co/ boots 05");
    for text in ["From", "Boots/k0430 - Crocs", "To", link.as_str()] {
        labeled(&nodes, text);
    }
    assert!(
        paints(
            &w,
            "The save has player 05 alone wear them: the folder stays shared, a link in his folder."
        ),
        "the alone-and-shared sentence"
    );
}

// EU-GUI-11
#[test]
fn a_folder_with_no_model_has_no_to_though_its_wearer_s_files_are_copied() {
    // A boots folder holding no model hides the player's boots: nothing of
    // it is written, so its window shows no To, while the wearer's face
    // folder is still copied into his player folder.
    let (mut w, save) = read_window(
        "detail_worn_modelless",
        &[
            ("Boots/k0430/boots.skl", b"skl"),
            ("Faces/XXX05 - A/face.fmdl", b"face"),
        ],
        &[(71405, 430, 0)],
    );
    let read = read_directly(&w, "co Spring", &save);
    assert_eq!(
        read.worn
            .iter()
            .map(|f| (f.folder.as_str(), f.wearers.clone()))
            .collect::<Vec<_>>(),
        [("Boots/k0430", vec![5])],
        "premise: one worn folder, worn by slot 05"
    );
    let player = read.folders[&5].clone();
    let prefix = format!("{player}/");
    assert!(
        !planned_outputs(&read)
            .iter()
            .any(|output| output.starts_with(&prefix) && output.ends_with(".boots")),
        "premise: no link planned in his folder: {:?}",
        planned_outputs(&read)
    );
    assert!(
        !read.planned.iter().any(|write| matches!(
            write,
            crate::staging::PlannedWrite::Copy { input, .. } if input.starts_with("Boots/k0430/")
        )),
        "premise: nothing of the worn folder is copied"
    );
    assert!(
        read.planned.iter().any(|write| matches!(
            write,
            crate::staging::PlannedWrite::Copy { output, .. } if output.starts_with(&prefix)
        )),
        "premise: his face folder's files are copied into his folder: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let to_before = count(&draw_empty(&mut w), "To");
    let nodes = click_cell(&mut w, "0430");
    labeled(&nodes, "/co/ boots 05");
    labeled(&nodes, "Boots/k0430");
    assert_eq!(count(&nodes, "To"), to_before, "no To in the window");
    assert_eq!(count(&nodes, &player), 0, "his folder is no destination");
    assert!(
        !paints(
            &w,
            "The save has player 05 alone wear them: they move into his folder."
        ),
        "no move sentence"
    );
}

// EU-GUI-11
#[test]
fn a_folder_that_merges_with_no_file_copied_still_names_his_folder() {
    // A one-wearer folder whose one file his face folder already holds, byte
    // for byte, merges into his folder with nothing of it copied; its window
    // still names his folder and says the folder moves.
    let (mut w, save) = read_window(
        "detail_worn_merged_skipped",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Faces/XXX05 - A/boots.fmdl", b"boots"),
        ],
        &[(71405, 430, 0)],
    );
    let read = read_directly(&w, "co Spring", &save);
    let player = read.folders[&5].clone();
    assert!(
        !read.planned.iter().any(|write| matches!(
            write,
            crate::staging::PlannedWrite::Copy { input, .. } if input.starts_with("Boots/k0430 - Crocs/")
        )),
        "premise: nothing of the worn folder is copied: {:?}",
        planned_outputs(&read)
    );
    assert!(
        !planned_outputs(&read)
            .iter()
            .any(|output| output.ends_with(".boots")),
        "premise: no link planned: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let nodes = click_cell(&mut w, "0430");
    labeled(&nodes, "/co/ boots 05");
    for text in ["From", "Boots/k0430 - Crocs", "To", player.as_str()] {
        labeled(&nodes, text);
    }
    assert!(
        paints(
            &w,
            "The save has player 05 alone wear them: they move into his folder."
        ),
        "the move sentence"
    );
}

// EU-GUI-11
#[test]
fn a_kit_the_note_alone_gives_selects_the_note() {
    // `co Spring` has no kit config or texture: its K1 is the Note's line
    // alone, and a double-click selects the Note in its folder.
    let mut w = open("detail_kit_note_only", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let nodes = click_cell(&mut w, "K1");
    labeled(&nodes, "co Note.txt: the kit's colors");
    escape(&mut w);
    rest(&mut w);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, "K1");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Select(
            w.root.join("old_exports/co Spring").join("co Note.txt")
        )],
        "the Note selected in its folder"
    );
}

// EU-GUI-11
#[test]
fn an_archive_exports_label_says_it_was_extracted() {
    // An archive's label window names the zip and says it was extracted to
    // read it; a folder export's label names the folder alone.
    let mut w = open("detail_archive_label", PesVersion::Pes21);
    archive_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = click_cell(&mut w, "/co/");
    labeled(
        &nodes,
        "old_exports/co Spring.zip (an archive: extracted to read it)",
    );

    let mut w = open("detail_folder_label", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let nodes = click_cell(&mut w, "/co/");
    labeled(&nodes, "old_exports/co Spring");
    assert!(
        nodes.iter().all(|node| {
            [&node.value(), &node.label()]
                .into_iter()
                .flatten()
                .all(|text| !text.contains("an archive"))
        }),
        "a folder export's label never says it was an archive"
    );
}

// EU-GUI-11
#[test]
fn a_kit_cell_shows_its_inputs_and_opens_the_first() {
    let config = kit_config();
    let files = kit_files(&config);
    let (mut w, save) = read_window("detail_kit_paths", &files, &[]);
    // The premises: `Kits/p1/config.toml` is planned — the config decoded
    // and written, no copy of it — and the texture's copy is planned
    // under `Kits/p1/`.
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        planned_outputs(&read).contains(&"Kits/p1/config.toml"),
        "premise: Kits/p1/config.toml is planned: {:?}",
        planned_outputs(&read)
    );
    assert!(
        !read.planned.iter().any(|write| {
            matches!(
                write,
                crate::staging::PlannedWrite::Copy { input, .. }
                    if input == "Kit Configs/XXX_DEF_1st_realUni.bin"
            )
        }),
        "premise: the config is written, not copied"
    );
    let texture = read
        .planned
        .iter()
        .find_map(|write| match write {
            crate::staging::PlannedWrite::Copy { input, output }
                if output.starts_with("Kits/p1/") =>
            {
                Some(input.clone())
            }
            _ => None,
        })
        .expect("a copy planned under Kits/p1");
    drop(read);

    let nodes = click_cell(&mut w, "K1");
    labeled(&nodes, "/co/ kit K1");
    for text in [
        "From",
        "Kit Configs/XXX_DEF_1st_realUni.bin",
        texture.as_str(),
        "co Note.txt: the kit's colors",
        "To",
        "Kits/p1",
    ] {
        labeled(&nodes, text);
    }
    // The decoded config's input heads the list, above the copied
    // texture's: read from where each is drawn, since AccessKit's node
    // order is not the window's.
    let top = |text: &str| {
        labeled(&nodes, text)
            .bounds()
            .expect("a drawn From line has bounds")
            .y0
    };
    assert!(
        top("Kit Configs/XXX_DEF_1st_realUni.bin") < top(texture.as_str()),
        "the config's From line above the texture's"
    );

    // Past the pin's hold the cell takes the pointer again; the window
    // closes first so it does not cover the cell.
    escape(&mut w);
    rest(&mut w);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, "K1");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Select(
            w.root
                .join("old_exports/co Spring")
                .join("Kit Configs/XXX_DEF_1st_realUni.bin")
        )],
        "the first input's file selected in its folder"
    );
}

/// The cell at `index` of the Face line's `group` in `key`'s row: group 1 the
/// portraits cell, group 2 the kits (0 the goalkeeper's, 1 to 9 the players').
fn face_cell<'a>(w: &'a Window, key: &str, group: usize, index: usize) -> &'a Cell {
    let row = grid_row(w, key);
    let RowBody::Lines(lines) = &row.body else {
        panic!("{key} is lines: {:?}", row.body)
    };
    let Position::Cell(cell) = &lines[0].groups[group][index] else {
        panic!("{key}'s Face line holds a cell at {group}, {index}")
    };
    cell
}

// EU-GUI-11
#[test]
fn each_kit_cells_from_lists_only_its_own_inputs() {
    // `co Spring` with a second kit beside the first: K1's and K2's From each
    // name their own config and texture, never the other's.
    let p1 = kit_config_named("XXX_DEF_1st_realUni.bin");
    let p2 = kit_config_named("XXX_DEF_2nd_realUni.bin");
    let mut files = kit_files(&p1).to_vec();
    files.extend([
        ("Kit Configs/XXX_DEF_2nd_realUni.bin", p2.as_slice()),
        ("Kit Textures/u0XXXp2.dds", b"texture".as_slice()),
    ]);
    let (w, save) = read_window("detail_two_kits_from", &files, &[]);
    let read = read_directly(&w, "co Spring", &save);
    for output in ["Kits/p1/config.toml", "Kits/p2/config.toml"] {
        assert!(
            planned_outputs(&read).contains(&output),
            "premise: {output} is planned: {:?}",
            planned_outputs(&read)
        );
    }
    drop(read);

    let k1 = face_cell(&w, "co Spring", 2, 1);
    let k2 = face_cell(&w, "co Spring", 2, 2);
    for (cell, own, other) in [
        (
            k1,
            [
                "Kit Configs/XXX_DEF_1st_realUni.bin",
                "Kit Textures/u0XXXp1.dds",
            ],
            [
                "Kit Configs/XXX_DEF_2nd_realUni.bin",
                "Kit Textures/u0XXXp2.dds",
            ],
        ),
        (
            k2,
            [
                "Kit Configs/XXX_DEF_2nd_realUni.bin",
                "Kit Textures/u0XXXp2.dds",
            ],
            [
                "Kit Configs/XXX_DEF_1st_realUni.bin",
                "Kit Textures/u0XXXp1.dds",
            ],
        ),
    ] {
        for input in own {
            assert!(
                cell.from.iter().any(|from| from.as_str() == input),
                "the kit's From lists its own {input}: {:?}",
                cell.from
            );
        }
        for input in other {
            assert!(
                !cell.from.iter().any(|from| from.as_str() == input),
                "the kit's From leaves out the other kit's {input}: {:?}",
                cell.from
            );
        }
    }
}

// EU-GUI-11
#[test]
fn the_team_files_and_portraits_cells_show_their_paths() {
    let mut w = open("detail_files_paths", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Common/kit/sock.dds", b"sock"),
            ("Collars/collar.fmdl", b"collar"),
            ("Portraits/player_XXX05.dds", b"portrait"),
        ],
    );
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let export = w.root.join("old_exports/co Spring");

    // The Note cell: From the Note, To the root files it writes.
    let nodes = click_cell(&mut w, "Note");
    labeled(&nodes, "/co/ file Note");
    for text in ["From", "co Note.txt", "To", "colors.txt, notes.txt"] {
        labeled(&nodes, text);
    }

    // The Logo, Common and Collar cells: From the export's folder as it
    // spells it, To the outputs' first segments.
    for (cell, from, to) in [
        ("Logo", "Logo", "logo.png"),
        ("Common", "Common", "Common"),
        ("Collar", "Collars", "Collars"),
    ] {
        let nodes = click_cell(&mut w, cell);
        labeled(&nodes, &format!("/co/ file {cell}"));
        for text in ["From", from, "To", to] {
            labeled(&nodes, text);
        }
    }

    // The portraits cell: From the export's Portraits folder, To
    // `Portraits`, and a double-click opens the folder.
    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the Face line's portraits position holds the portraits cell")
    };
    let text = portraits.text.clone();
    let nodes = click_cell(&mut w, &text);
    labeled(&nodes, "/co/ portraits");
    for text in ["From", "Portraits", "To", "Portraits"] {
        labeled(&nodes, text);
    }
    escape(&mut w);
    rest(&mut w);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, &text);
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Folder(export.join("Portraits"))],
        "the Portraits folder"
    );
}

// EU-GUI-11
#[test]
fn the_left_out_cell_shows_each_path_and_opens_nothing() {
    let mut w = open("detail_left_out", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");

    // The premise: `Other/readme.txt` alone is left out.
    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "1 out");
    let text = left_out.text.clone();

    let nodes = click_cell(&mut w, &text);
    labeled(&nodes, "/co/ left");
    for text in [
        "From",
        "Other/readme.txt",
        "To",
        "not carried: listed here and in the log",
    ] {
        labeled(&nodes, text);
    }
    escape(&mut w);
    rest(&mut w);
    let opened = record_opens(&mut w);
    double_click_cell(&mut w, &text);
    assert!(
        opened.lock().unwrap().is_empty(),
        "the left-out count stands for no one path: {:?}",
        opened.lock().unwrap()
    );
}

// EU-GUI-11
#[test]
fn an_archive_export_s_kit_cell_selects_the_archive() {
    let mut w = open("detail_kit_archive", PesVersion::Pes21);
    let config = kit_config();
    archive_export_files(&w, "co Spring", &kit_files(&config));
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let opened = record_opens(&mut w);
    let archive = w.root.join("old_exports/co Spring.zip");

    double_click_cell(&mut w, "K1");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Select(archive)],
        "the archive selected, not a folder inside it"
    );
}

// EU-GUI-11
#[test]
fn a_finding_s_code_link_asks_the_help_at_its_message() {
    let mut w = bad_note_window("detail_help_link");
    // The Note cell's window lists its finding; the code is a link to the
    // help at that message. Past the pin's hold the window takes the
    // pointer again.
    click_cell(&mut w, "Note");
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    let link = nodes
        .iter()
        .find(|node| {
            node.role() == accesskit::Role::Link && node.label() == Some("unmigrated_content")
        })
        .expect("the finding's code link");
    click(&mut w, link);
    let row = grid_row(&w, "co BadNote");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let code = lines
        .iter()
        .flat_map(|line| line.groups.iter().flatten())
        .find_map(|position| match position {
            Position::Cell(cell) => cell
                .messages
                .iter()
                .find(|message| message.code.code.as_ref() == "unmigrated_content")
                .map(|message| message.code.clone()),
            _ => None,
        })
        .expect("the Note cell's unmigrated_content");
    assert_eq!(
        w.requests.try_recv(),
        Ok(ShellRequest::OpenHelp(HelpTarget::message(&code))),
        "the code link asks the shell for the help at its message"
    );
}

/// Whether a planned write's output lands under `Portraits/`.
fn plans_portraits(read: &crate::upgrade::ExportRead) -> bool {
    planned_outputs(read).iter().any(|output| {
        output
            .split('/')
            .next()
            .is_some_and(|first| first.eq_ignore_ascii_case("portraits"))
    })
}

// EU-GUI-11
#[test]
fn the_portraits_cell_s_window_has_no_to_until_a_portraits_write_is_planned() {
    // `co Spring`'s one portrait lands in the player folder, not under
    // `Portraits/`: the cell's window shows no To.
    let (mut w, save) = read_window("detail_portraits_no_to", &[], &[]);
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        !plans_portraits(&read),
        "premise: no write is planned under Portraits/: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let text = face_cell(&w, "co Spring", 1, 0).text.clone();
    let nodes = click_cell(&mut w, &text);
    labeled(&nodes, "/co/ portraits");
    assert_eq!(
        count(&nodes, "To"),
        0,
        "no To where nothing lands under Portraits/"
    );

    // A `Portraits/player_XXX05.dds` input plans `Portraits/05.dds`: the same
    // window then shows To `Portraits`.
    let (mut w, save) = read_window(
        "detail_portraits_to",
        &[("Portraits/player_XXX05.dds", b"portrait")],
        &[],
    );
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        plans_portraits(&read),
        "premise: a write is planned under Portraits/: {:?}",
        planned_outputs(&read)
    );
    drop(read);
    let text = face_cell(&w, "co Spring", 1, 0).text.clone();
    let nodes = click_cell(&mut w, &text);
    labeled(&nodes, "/co/ portraits");
    for text in ["To", "Portraits"] {
        labeled(&nodes, text);
    }
}

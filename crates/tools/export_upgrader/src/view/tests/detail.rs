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
    KIT_NOTE, Window, bad_note_export, bad_note_window, button, centre, click, click_cell, collect,
    copy_dir, draw, draw_empty, fixture_export, game_save, grid_row, labeled, old_export, open,
    painted, planned_outputs, press, read_directly, read_to_end, reads, release, rest, wear,
    write_zip,
};

/// The note every cell but the label carries while the export holds an Error.
pub(super) const UNWRITTEN: &str = "An export with an Error is not written: fix the red cell first";

/// How many widgets read `text`: a `ui.label` also leaves a TextRun node, so
/// only Labels count.
pub(super) fn count(nodes: &[accesskit::Node], text: &str) -> usize {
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
pub(super) fn record_opens(w: &mut Window) -> Arc<Mutex<Vec<Open>>> {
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
pub(super) fn archive_export(w: &Window, name: &str) {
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
/// read from where each is drawn inside the window, since AccessKit's node
/// order is not the window's and the grid's own cells can read the same
/// words.
fn from_over_to(nodes: &[accesskit::Node], from: &str, to: &str) {
    let tops = [
        ("From", labeled(nodes, "From")),
        (from, window_line(nodes, "From", from)),
        ("To", labeled(nodes, "To")),
        (to, window_line(nodes, "To", to)),
    ]
    .map(|(text, node)| (text, node.bounds().expect("a drawn line has bounds").y0));
    for pair in tops.windows(2) {
        assert!(
            pair[0].1 < pair[1].1,
            "{} over {}: {tops:?}",
            pair[0].0,
            pair[1].0
        );
    }
}

/// The node reading `text` inside the detail window's `section` — `From`
/// or `To`: below the section's heading, and for `From` above `To`'s,
/// in the heading's own column, since the grid's cells can read the same
/// words and stand between the headings on screen. `To` is the window's
/// last section, so there it is the first such line under the heading.
fn window_line<'a>(nodes: &'a [accesskit::Node], section: &str, text: &str) -> &'a accesskit::Node {
    let heading = labeled(nodes, section);
    let head = heading.bounds().expect("a drawn heading has bounds");
    let (top, left) = (head.y0, head.x0);
    let bottom = (section == "From").then(|| {
        labeled(nodes, "To")
            .bounds()
            .expect("a drawn heading has bounds")
            .y0
    });
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && reads(node, text))
        .filter(|node| {
            let bounds = node.bounds().expect("a drawn line has bounds");
            bounds.y0 > top
                && bottom.is_none_or(|bottom| bounds.y0 < bottom)
                && (bounds.x0 - left).abs() < 0.5
        })
        .min_by(|a, b| {
            a.bounds()
                .expect("a drawn line has bounds")
                .y0
                .total_cmp(&b.bounds().expect("a drawn line has bounds").y0)
        })
        .unwrap_or_else(|| panic!("no {section} line reads {text:?} in the window"))
}

/// The detail window's `heading` section's lines top to bottom, each one's
/// text: `From`'s paths between its heading and `next`'s, in the heading's
/// own column — the grid's cells can read the same words and stand
/// between the headings on screen.
pub(super) fn section_lines(nodes: &[accesskit::Node], heading: &str, next: &str) -> Vec<String> {
    let head = labeled(nodes, heading)
        .bounds()
        .expect("a drawn heading has bounds");
    let (top, left) = (head.y0, head.x0);
    let bottom = labeled(nodes, next)
        .bounds()
        .expect("a drawn heading has bounds")
        .y0;
    let mut lines: Vec<(f64, String)> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label)
        .filter_map(|node| {
            let bounds = node.bounds()?;
            if bounds.y0 <= top || bounds.y0 >= bottom || (bounds.x0 - left).abs() >= 0.5 {
                return None;
            }
            let text = node.value().or_else(|| node.label())?;
            Some((bounds.y0, text.to_owned()))
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, text)| text).collect()
}

/// The nodes reading `text`, top to bottom then left to right: a text two
/// cells share gives two; a TextRun's repeat of a line's text is not a
/// node of its own here.
fn readings<'a>(nodes: &'a [accesskit::Node], text: &str) -> Vec<&'a accesskit::Node> {
    let mut found: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() != accesskit::Role::TextRun && reads(node, text))
        .collect();
    found.sort_by(|a, b| {
        let (a, b) = (
            a.bounds().expect("a drawn node has bounds"),
            b.bounds().expect("a drawn node has bounds"),
        );
        a.y0.total_cmp(&b.y0).then_with(|| a.x0.total_cmp(&b.x0))
    });
    found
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
    crate::test_support::complete_old_with_a_face(&src);
    let mut files = Vec::new();
    collect(&src, &src, &mut files);
    files.sort();
    let zip_path = w.root.join("old_exports").join(format!("{name}.zip"));
    let files = files.into_iter();
    let wrapped = files.map(|(relative, bytes)| (format!("{name}/{relative}"), bytes));
    write_zip(&zip_path, wrapped.collect());
}

/// The link of the finding `code` in the open detail window. The log's line of
/// the same finding has the same link, drawn in the background layer, under
/// the window's.
pub(super) fn window_link<'a>(
    w: &Window,
    nodes: &'a [accesskit::Node],
    code: &str,
) -> &'a accesskit::Node {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Link && node.label() == Some(code))
        .find(|node| {
            let layer = w.window.ctx.layer_id_at(centre(node));
            layer.is_some_and(|layer| layer.order != egui::Order::Background)
        })
        .unwrap_or_else(|| panic!("no {code} link inside the window"))
}

/// The Escape key went down: the pinned detail window closes.
pub(super) fn escape(w: &mut Window) {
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

/// The bytes of `name`'s kit config fixture under `folder`
/// (`tests/fixtures/kit_configs/<folder>`).
fn kit_config_in(folder: &str, name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/kit_configs")
            .join(folder)
            .join(name),
    )
    .unwrap()
}

/// The bytes of `name`'s kit config fixture in `4CCG VGL26`.
fn kit_config_named(name: &str) -> Vec<u8> {
    kit_config_in("4CCG VGL26", name)
}

/// The p1 kit config's bytes, read from the fixture.
fn kit_config() -> Vec<u8> {
    kit_config_named("XXX_DEF_1st_realUni.bin")
}

/// `co Spring` with three kits whose `kit_back` textures are byte-identical, so its
/// upgrade writes the one texture in `Kits/all/`, and with the save's path. The
/// upgrade is a Full one, so the goalkeeper kit counts too.
pub(super) fn shared_back_window(test: &str) -> (Window, PathBuf) {
    let p1 = kit_config();
    let p2 = kit_config_named("XXX_DEF_2nd_realUni.bin");
    let g1 = kit_config_named("XXX_DEF_GK1st_realUni.bin");
    let files: [(&str, &[u8]); 8] = [
        // A Note with no kit colours. The fixture's own Note gives some to a
        // third player kit, which would be written without a `kit_back`, and
        // only a texture that every kit has is shared.
        ("co Note.txt", b"Team: /co/\r\n"),
        ("Kit Configs/XXX_DEF_1st_realUni.bin", &p1),
        ("Kit Configs/XXX_DEF_2nd_realUni.bin", &p2),
        ("Kit Configs/XXX_DEF_GK1st_realUni.bin", &g1),
        ("Kit Textures/u0XXXp1.dds", b"main"),
        ("Kit Textures/u0XXXp1_back.dds", b"back"),
        ("Kit Textures/u0XXXp2_back.dds", b"back"),
        ("Kit Textures/u0XXXg1_back.dds", b"back"),
    ];
    read_window(test, &files, &[])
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

// EU-GUI-14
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

// EU-GUI-11, EU-GUI-14
#[test]
fn an_empty_face_folder_s_window_says_so_and_a_double_click_opens_it() {
    let mut w = open("detail_empty_face", PesVersion::Pes21);
    let face: [(&str, &[u8]); 1] = [("Faces/XXX03 - Cat/face_high.fmdl", b"face")];
    fixture_export(&w, "co Spring", &face);
    let empty = w.root.join("old_exports/co Spring/Faces/XXX05 - Bob");
    fs::create_dir(&empty).unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let opened = record_opens(&mut w);

    let nodes = click_cell(&mut w, "05");
    from_over_to(&nodes, "Faces/XXX05 - Bob: empty", "Players/05 - Bob");
    rest(&mut w);
    double_click_cell(&mut w, "05");
    assert_eq!(*opened.lock().unwrap(), [Open::Folder(empty)]);
}

// EU-GUI-14
#[test]
fn each_kind_of_cell_opens_its_old_path_on_a_double_click() {
    // A worn cell opens its folder, the Note cell selects the Note, a
    // carried cell opens its folder.
    let (mut w, _) = read_window(
        "detail_double_click_kinds",
        &[
            ("Boots/k0430/boots.fmdl", b"boots"),
            ("Collars/collar.fmdl", b"collar"),
        ],
        &[(71405, 430, 0)],
    );
    let export = w.root.join("old_exports/co Spring");
    let opened = record_opens(&mut w);

    double_click_cell(&mut w, "0430");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![Open::Folder(export.join("Boots/k0430"))],
        "the worn folder"
    );

    escape(&mut w);
    rest(&mut w);
    double_click_cell(&mut w, "Note");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![
            Open::Folder(export.join("Boots/k0430")),
            Open::Select(export.join("co Note.txt")),
        ],
        "the Note selected in its folder"
    );

    escape(&mut w);
    rest(&mut w);
    double_click_cell(&mut w, "Collar");
    assert_eq!(
        *opened.lock().unwrap(),
        vec![
            Open::Folder(export.join("Boots/k0430")),
            Open::Select(export.join("co Note.txt")),
            Open::Folder(export.join("Collars")),
        ],
        "the carried folder"
    );
}

// EU-GUI-14
#[test]
fn a_cell_opens_its_path_where_the_export_s_folders_hold_it() {
    let mut w = open("detail_stored_paths", PesVersion::Pes21);
    let config = kit_config();
    let mut files = kit_files(&config).to_vec();
    files.extend([
        ("Boots/k0430/boots.fmdl", b"boots".as_slice()),
        ("Faces/XXX05 - A/face.fmdl", b"face"),
        ("Portraits/player_XXX05.dds", b"portrait"),
    ]);
    fixture_export(&w, "co Spring", &files);
    // The whole export is put inside one more folder, and its face folders too.
    let export = w.root.join("old_exports/co Spring");
    let moved = w.root.join("moved");
    fs::rename(&export, &moved).unwrap();
    let root = export.join("co Spring");
    fs::create_dir_all(&export).unwrap();
    fs::rename(&moved, &root).unwrap();
    fs::rename(root.join("Faces"), &moved).unwrap();
    fs::create_dir(root.join("Faces")).unwrap();
    fs::rename(&moved, root.join("Faces/faces")).unwrap();
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71405, 430, 0)]);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    assert_eq!(row.label.open, Some(Open::Folder(export)));
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let cells: Vec<&Cell> = lines
        .iter()
        .flat_map(|line| line.groups.iter().flatten())
        .filter_map(|position| match position {
            Position::Cell(cell) => Some(cell.as_ref()),
            Position::Empty | Position::EmptyWide => None,
        })
        .collect();
    let folder = |path: &str| Open::Folder(root.join(path));
    let file = |path: &str| Open::Select(root.join(path));
    for (title, expected) in [
        ("/co/ face 05", folder("Faces/faces/XXX05 - A")),
        ("/co/ portraits", folder("Portraits")),
        ("/co/ kit K1", file("Kit Configs/XXX_DEF_1st_realUni.bin")),
        // The Note alone gives this one.
        ("/co/ kit K2", file("co Note.txt")),
        ("/co/ boots 05", folder("Boots/k0430")),
        ("/co/ file Note", file("co Note.txt")),
        ("/co/ file Logo", folder("Logo")),
    ] {
        let cell = cells
            .iter()
            .find(|cell| cell.title.as_deref() == Some(title))
            .unwrap_or_else(|| panic!("no cell is titled {title}"));
        assert_eq!(cell.open, Some(expected), "{title}");
    }
}

// EU-GUI-14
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

// EU-GUI-14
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
    let nodes = draw_empty(&mut w);
    for word in [
        "Not read yet",
        "Reading",
        "Warning",
        "Error",
        "Ready",
        "Upgraded",
        "Upgraded with warnings",
        "Not written",
    ] {
        assert_eq!(count(&nodes, word), 1, "the legend's {word}");
    }
    let nodes = click_cell(&mut w, "/co/");
    let unread = count(&nodes, "Not read yet");
    assert_eq!(unread, 2, "the legend's and the window's");
    assert_eq!(count(&nodes, "Unchecked"), 0, "not the CHECK words");
    assert_eq!(count(&nodes, "old_exports/co Spring"), 1, "its From");
    let folder = Open::Folder(w.root.join("old_exports/co Spring"));
    let label = &grid_row(&w, "co Spring").label;
    assert_eq!(label.open, Some(folder), "what a double-click opens");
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

    // Under a note of the cell's own: who wears the boots.
    let mut w = open("detail_error_note_worn", PesVersion::Pes21);
    bad_note_export(&w);
    let boots = w.root.join("old_exports/co BadNote/Boots/k0430 - Crocs");
    fs::create_dir_all(&boots).unwrap();
    fs::write(boots.join("boots.fmdl"), b"boots").unwrap();
    wear(
        &game_save(&w.documents, PesVersion::Pes21, None),
        &[(71405, 430, 0)],
    );
    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co BadNote");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let worn = lines
        .iter()
        .flat_map(|line| line.groups.iter().flatten())
        .find_map(|position| match position {
            Position::Cell(cell) if cell.title.as_deref() == Some("/co/ boots 05") => Some(cell),
            _ => None,
        })
        .expect("the worn boots' cell");
    assert_eq!(
        worn.notes,
        [
            "The save has player 05 alone wear them: they move into his folder.",
            UNWRITTEN
        ]
    );

    // A clean export's face cell does not either.
    let mut w = open("detail_error_note_clean", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    let nodes = click_cell(&mut w, "05");
    labeled(&nodes, "/co/ face 05");
    assert!(!paints(&w, UNWRITTEN), "a clean export's face cell");
}

/// Two wearers sharing one worn folder: each wearer's cell reads the
/// folder's ID; opening each shows a window whose title names its wearer
/// and whose To is the link planned in that wearer's own player folder.
/// `title` the window title's start (`/co/ boots `, `/co/ gloves `),
/// `suffix` the link's (`.boots`, `.gloves`), `from` the folder's path.
fn shared_worn_folder(
    test: &str,
    files: &[(&str, &[u8])],
    wears: &[(u32, u32, u32)],
    text: &str,
    title: &str,
    suffix: &str,
    from: &str,
) {
    let (mut w, save) = read_window(test, files, wears);
    // The premises: one worn folder, worn by two slots, a link planned in
    // each wearer's player folder, the two links different paths.
    let read = read_directly(&w, "co Spring", &save);
    assert_eq!(read.worn.len(), 1, "one worn folder: {:?}", read.worn);
    let wearers = read.worn[0].wearers.clone();
    assert_eq!(wearers.len(), 2, "two wearers: {:?}", read.worn);
    let link_of = |slot: u8| {
        planned_outputs(&read)
            .iter()
            .find(|output| {
                output.starts_with(&format!("{}/", read.folders[&slot])) && output.ends_with(suffix)
            })
            .unwrap_or_else(|| panic!("a {suffix} link planned in slot {slot:02}'s folder"))
            .to_string()
    };
    let links: Vec<String> = wearers.iter().map(|&slot| link_of(slot)).collect();
    assert_ne!(links[0], links[1], "each wearer's own link");

    // Both wearers' cells read `text`; the window's wearer is read off its
    // title, its To asserted against that wearer's link.
    let nodes = draw_empty(&mut w);
    let cells = readings(&nodes, text);
    assert_eq!(cells.len(), 2, "premise: two cells read {text}");
    let wearers_text = wearers
        .iter()
        .map(|wearer| format!("{wearer:02}"))
        .collect::<Vec<_>>()
        .join(", ");
    for cell in cells {
        escape(&mut w);
        rest(&mut w);
        let nodes = click(&mut w, cell);
        let title_line = nodes
            .iter()
            .filter_map(|node| node.value())
            .find(|value| value.starts_with(title))
            .expect("the worn cell's window title");
        let wearer: u8 = title_line
            .rsplit(' ')
            .next()
            .and_then(|slot| slot.parse().ok())
            .expect("the title ends in the wearer's slot");
        let link = link_of(wearer);
        from_over_to(&nodes, from, &link);
        assert!(
            paints(
                &w,
                &format!(
                    "The save has players {wearers_text} wear them: the folder stays shared, a link in each player's folder."
                )
            ),
            "the shared sentence naming both wearers"
        );
    }
}

// EU-GUI-13
#[test]
fn a_folder_two_players_wear_shows_its_link_in_each_wearer_s_window() {
    shared_worn_folder(
        "detail_worn_shared",
        &[("Boots/k0431/boots.fmdl", b"boots")],
        &[(71403, 431, 0), (71404, 431, 0)],
        "0431",
        "/co/ boots ",
        ".boots",
        "Boots/k0431",
    );
}

// EU-GUI-13
#[test]
fn a_gloves_folder_two_players_wear_shows_its_link_in_each_wearer_s_window() {
    shared_worn_folder(
        "detail_gloves_shared",
        &[
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Gloves/g0432 - Mitts/glove_r.fmdl", b"glove_r"),
        ],
        &[(71403, 0, 432), (71404, 0, 432)],
        "0432",
        "/co/ gloves ",
        ".gloves",
        "Gloves/g0432 - Mitts",
    );
}

// EU-GUI-13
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

// EU-GUI-13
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

// EU-GUI-13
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

// EU-GUI-14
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

// EU-GUI-11, EU-GUI-14
#[test]
fn a_kit_cell_shows_its_inputs_and_opens_the_first() {
    let config = kit_config();
    // A third kit the Note has no entry for: its From shows no colors line.
    let p3 = kit_config_named("XXX_DEF_3rd_realUni.bin");
    let mut files = kit_files(&config).to_vec();
    files.extend([
        ("Kit Configs/XXX_DEF_3rd_realUni.bin", p3.as_slice()),
        ("Kit Textures/u0XXXp3.dds", b"p3 texture".as_slice()),
    ]);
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
    // The From as one ordered list: the decoded config, the copied
    // texture, then the Note's colors line.
    assert_eq!(
        section_lines(&nodes, "From", "To"),
        vec![
            "Kit Configs/XXX_DEF_1st_realUni.bin".to_owned(),
            texture,
            "co Note.txt: the kit's colors".to_owned(),
        ]
    );
    for text in ["To", "Kits/p1"] {
        labeled(&nodes, text);
    }

    // K3's slot has no Note entry: its From is its own two inputs alone.
    escape(&mut w);
    rest(&mut w);
    let nodes = click_cell(&mut w, "K3");
    labeled(&nodes, "/co/ kit K3");
    assert_eq!(
        section_lines(&nodes, "From", "To"),
        vec![
            "Kit Configs/XXX_DEF_3rd_realUni.bin".to_owned(),
            "Kit Textures/u0XXXp3.dds".to_owned(),
        ],
        "no Note line for a slot the Note does not name"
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

// EU-GUI-13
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

// EU-GUI-13
#[test]
fn a_hoisted_kit_texture_stays_in_each_kits_from() {
    let (mut w, save) = shared_back_window("detail_kit_hoisted");
    // The premise: the shared back texture is planned under `Kits/all/`.
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        planned_outputs(&read).contains(&"Kits/all/kit_back.dds"),
        "premise: Kits/all/kit_back.dds is planned: {:?}",
        planned_outputs(&read)
    );
    // The config, then the texture still copied, then the one hoisted.
    let kits: [(&str, &[&str], &str); 3] = [
        (
            "K1",
            &[
                "Kit Configs/XXX_DEF_1st_realUni.bin",
                "Kit Textures/u0XXXp1.dds",
                "Kit Textures/u0XXXp1_back.dds: shared",
            ],
            "Kits/p1, Kits/all",
        ),
        (
            "K2",
            &[
                "Kit Configs/XXX_DEF_2nd_realUni.bin",
                "Kit Textures/u0XXXp2_back.dds: shared",
            ],
            "Kits/p2, Kits/all",
        ),
        (
            "GK",
            &[
                "Kit Configs/XXX_DEF_GK1st_realUni.bin",
                "Kit Textures/u0XXXg1_back.dds: shared",
            ],
            "Kits/g1, Kits/all",
        ),
    ];
    for (cell, inputs, to) in kits {
        escape(&mut w);
        rest(&mut w);
        let nodes = click_cell(&mut w, cell);
        labeled(&nodes, &format!("/co/ kit {cell}"));
        assert_eq!(section_lines(&nodes, "From", "To"), inputs, "{cell}");
        labeled(&nodes, to);
    }
}

// EU-GUI-13
#[test]
fn a_kit_input_two_fields_name_shows_once_in_from() {
    // MGGG's 1st config: its leg field names its own back's texture, so
    // `u0XXXp1_back.dds` feeds both `kit_back.dds` and `kit_leg.dds` —
    // the From lists the input once.
    let mggg = kit_config_in("MGGG VGL26", "XXX_DEF_1st_realUni.bin");
    let (mut w, save) = read_window(
        "detail_kit_input_twice",
        &[
            ("Kit Configs/XXX_DEF_1st_realUni.bin", mggg.as_slice()),
            ("Kit Textures/u0XXXp1.dds", b"main".as_slice()),
            ("Kit Textures/u0XXXp1_back.dds", b"back".as_slice()),
        ],
        &[],
    );
    // The premise: the one input's two copies are planned under Kits/p1.
    let read = read_directly(&w, "co Spring", &save);
    let back_outputs: Vec<&str> = read
        .planned
        .iter()
        .filter_map(|write| match write {
            crate::staging::PlannedWrite::Copy { input, output }
                if input == "Kit Textures/u0XXXp1_back.dds" =>
            {
                Some(output.as_str())
            }
            _ => None,
        })
        .collect();
    assert!(
        back_outputs.len() > 1 && back_outputs.contains(&"Kits/p1/kit_leg.dds"),
        "premise: the input feeds more than one kit file: {back_outputs:?}"
    );
    let nodes = click_cell(&mut w, "K1");
    labeled(&nodes, "/co/ kit K1");
    let from = section_lines(&nodes, "From", "To");
    assert_eq!(
        from.iter()
            .filter(|line| line.as_str() == "Kit Textures/u0XXXp1_back.dds")
            .count(),
        1,
        "the input once in From: {from:?}"
    );
}

// EU-GUI-11
#[test]
fn the_team_files_and_portraits_cells_show_their_paths() {
    // Two `Common/` files: the Common cell's To names the segment once. A small logo
    // that is a drawing of its own: the Logo cell's To names both files. A collars folder
    // spelled in small letters: the Collar cell's From names it so.
    let small_logo = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/logos/VRG VGL26/emblem_0XXX_r.png"),
    )
    .unwrap();
    let (mut w, save) = read_window(
        "detail_files_paths",
        &[
            ("Logo/emblem_0XXX_r.png", small_logo.as_slice()),
            ("Common/kit/sock.dds", b"sock".as_slice()),
            ("Common/kit/other.dds", b"other".as_slice()),
            ("collars/collar.fmdl", b"collar".as_slice()),
            ("Portraits/player_XXX05.dds", b"portrait".as_slice()),
        ],
        &[],
    );
    // The premise: both Common files are carried.
    let read = read_directly(&w, "co Spring", &save);
    let common: Vec<&str> = read
        .planned
        .iter()
        .filter_map(|write| match write {
            crate::staging::PlannedWrite::Copy { input, .. } if input.starts_with("Common/") => {
                Some(input.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        common.len(),
        2,
        "premise: both Common files are carried: {common:?}"
    );
    let export = w.root.join("old_exports/co Spring");

    // The Note cell: From the Note, To the root files it writes.
    let nodes = click_cell(&mut w, "Note");
    labeled(&nodes, "/co/ file Note");
    from_over_to(&nodes, "co Note.txt", "colors.txt, notes.txt");

    // The Logo, Common and Collar cells: From the export's folder as it
    // spells it, To the outputs' first segments.
    for (cell, from, to) in [
        ("Logo", "Logo", "logo.png, logo_small.png"),
        ("Common", "Common", "Common"),
        ("Collar", "collars", "Collars"),
    ] {
        let nodes = click_cell(&mut w, cell);
        labeled(&nodes, &format!("/co/ file {cell}"));
        from_over_to(&nodes, from, to);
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
    from_over_to(&nodes, "Portraits", "Portraits");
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

// EU-GUI-13
#[test]
fn the_left_out_cell_shows_each_path_and_opens_nothing() {
    let (mut w, _) = read_window(
        "detail_left_out",
        &[("Other/second.txt", b"second".as_slice())],
        &[],
    );

    // The premise: `Other/readme.txt` and `Other/second.txt` are left out.
    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "2 out");
    let text = left_out.text.clone();

    let nodes = click_cell(&mut w, &text);
    labeled(&nodes, "/co/ left");
    assert_eq!(
        section_lines(&nodes, "From", "To"),
        vec!["Other/readme.txt".to_owned(), "Other/second.txt".to_owned()],
        "both left-out paths in From, in order"
    );
    for text in ["To", "not carried: listed here and in the log"] {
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

// EU-GUI-14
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
    let link = window_link(&w, &nodes, "unmigrated_content");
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

// EU-GUI-13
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

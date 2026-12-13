//! The detail window's tests: the upgrader's own state words, no top box,
//! the cells' From and To paths, Open the old folder, the double-click that
//! opens the old path, and the note an export with an Error carries.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use egui::accesskit;
use export_grid::Open;
use pes_version::PesVersion;

use super::{
    Window, bad_note_window, button, centre, collect, copy_dir, draw, draw_empty, game_save,
    grid_row, old_export, open, painted, press, read_directly, read_to_end, release,
};

/// The note every cell but the label carries while the export holds an Error.
const UNWRITTEN: &str = "An export with an Error is not written: fix the red cell first";

/// Whether the node reads `text`, as a cell's or a window's does.
fn reads(node: &accesskit::Node, text: &str) -> bool {
    node.value() == Some(text) || node.label() == Some(text)
}

/// The node reading `text`: a grid cell's or a window's.
fn labeled<'a>(nodes: &'a [accesskit::Node], text: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| reads(node, text))
        .unwrap_or_else(|| panic!("no node reading {text:?}"))
}

/// How many widgets read `text`: a `ui.label` also leaves a TextRun node, so
/// only Labels count.
fn count(nodes: &[accesskit::Node], text: &str) -> usize {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && reads(node, text))
        .count()
}

/// A click on the cell `text` labels — the press, the release and the frame
/// after, whose nodes it returns.
fn click_cell(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    let at = centre(labeled(&draw_empty(w), text));
    draw(w, press(at));
    draw(w, release(at));
    draw_empty(w)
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
    let src = w.root.join("archive_src").join(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy_dir(&from, &src);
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

/// A read folder export with its save discovered and its read done.
fn read_folder_export(w: &mut Window, name: &str) {
    old_export(w, name);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(w);
    read_to_end(w);
}

/// Idle frames past the pointer's double-click delay and the pinned window's
/// hold on it, so the next click counts as its own first click and the window
/// takes the pointer again: twenty of a 60th of a second.
fn rest(w: &mut Window) {
    for _ in 0..20 {
        draw_empty(w);
    }
}

// EU-GUI-11
#[test]
fn a_face_cells_window_shows_its_paths_and_the_label_s_the_output() {
    let mut w = open("detail_face_paths", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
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
    for text in ["From", "Faces/XXX05 - A", "To", "Players/05 - A"] {
        labeled(&nodes, text);
    }
    assert_eq!(top_boxes(&w), 0, "no top box painted");

    // The label's window: From the old export, To the output folder's name.
    let output = read_directly(&w, "co Spring", &save).output_name;
    let nodes = click_cell(&mut w, "/co/");
    labeled(&nodes, "From");
    labeled(&nodes, "old_exports/co Spring");
    labeled(&nodes, "To");
    labeled(&nodes, &format!("exports/{output}"));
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
    // The label opens the export's own folder.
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
    click_cell(&mut w, "/co/");
    assert!(!paints(&w, UNWRITTEN), "the label's window does not");

    // A clean export's face cell does not either.
    let mut w = open("detail_error_note_clean", PesVersion::Pes21);
    read_folder_export(&mut w, "co Spring");
    click_cell(&mut w, "05");
    assert!(!paints(&w, UNWRITTEN), "a clean export's face cell");
}

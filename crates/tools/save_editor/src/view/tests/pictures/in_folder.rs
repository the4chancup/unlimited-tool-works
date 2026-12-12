//! The picture dialog's File name box when `folder/file_name` is a file
//! already (SE-GUI-86): the warning tint and its hover looked up when the
//! dialog opens and when the folder or the name changes — never per
//! frame — and Save writing it again with no question.

use super::*;

/// The box's hover while the name is taken.
const TAKEN_TIP: &str = "Already in the folder: Save replaces it.";

/// The File name box's node.
fn name_box(nodes: &[accesskit::Node]) -> &accesskit::Node {
    field_right_of_label(nodes, "File name", Role::TextInput)
}

/// Whether the File name box is filled with `info_strip`'s warning tint
/// under the scene's theme: the fill of the last `Shape::Rect` painted
/// over the box's centre, the one a member sees (`fill_at`'s smallest
/// rect is a field of the view behind the modal's dimming); the box's
/// bounds, the nodes and the shapes are read off one frame.
fn tinted(scene: &mut Scene) -> bool {
    let Scene {
        tool, ctx, window, ..
    } = scene;
    let (tint, nodes, shapes) = window.frame(Vec::new(), |ui| {
        tool.view(ui, ctx);
        crate::view::info_strip::warning_tint(ui.visuals())
    });
    let bounds = name_box(&nodes).bounds().expect("bounds");
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let top = shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect.contains(centre) => Some(shape.fill),
            _ => None,
        });
    top == Some(tint)
}

// SE-GUI-86
#[test]
fn a_name_already_in_the_folder_shows_the_warning_before_save() {
    let mut scene = Scene::new("picture_dialog_in_folder");
    let folder = scene.ctx.paths().exe_dir.join("formations");
    scene.open_dialog();
    scene.press("Save");
    let picture = folder.join("f.png");
    assert!(picture.is_file(), "premise: written once");
    let first = std::fs::read(&picture).unwrap();

    // Opened again on the same name: the box tinted, its hover the
    // sentence.
    let nodes = scene.open_dialog();
    assert!(tinted(&mut scene), "the File name box's fill");
    let shown = tooltip_containing(
        &mut scene.window,
        &mut scene.tool.view,
        centre(name_box(&nodes)),
        TAKEN_TIP,
    );
    assert_eq!(shown.as_deref(), Some(TAKEN_TIP), "its hover");

    // A name not in the folder: the usual fill, the hover gone.
    let nodes = scene.draw();
    type_number(
        &mut scene.window,
        &mut scene.tool.view,
        name_box(&nodes),
        "g.png",
    );
    assert!(!tinted(&mut scene), "the fill");
    let nodes = scene.draw();
    let shown = tooltip_containing(
        &mut scene.window,
        &mut scene.tool.view,
        centre(name_box(&nodes)),
        TAKEN_TIP,
    );
    assert!(shown.is_none(), "no hover: {shown:?}");

    // Save under the typed name: g.png written, f.png left as it was.
    let nodes = scene.press("Save");
    assert!(!dialog_open(&nodes), "Save closes the dialog");
    assert_eq!(png_size(&folder.join("g.png")), ONE_COLUMN, "g.png written");
    assert_eq!(std::fs::read(&picture).unwrap(), first, "f.png untouched");

    // Opened again on the taken name, the file's bytes not a picture's,
    // Save: no question, and the file is written again.
    scene.open_dialog();
    std::fs::write(&picture, b"not the picture").unwrap();
    let nodes = scene.press("Save");
    assert!(!dialog_open(&nodes), "Save closes the dialog, no question");
    assert_eq!(png_size(&picture), ONE_COLUMN, "written again");
    assert_ne!(std::fs::read(&picture).unwrap(), b"not the picture");
}

// SE-GUI-86
#[test]
fn a_file_dropped_into_the_folder_after_the_dialog_opened_stays_untinted() {
    let mut scene = Scene::new("picture_dialog_late_file");
    let folder = scene.ctx.paths().exe_dir.join("formations");
    scene.open_dialog();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("f.png"), b"not the picture").unwrap();
    for _ in 0..3 {
        scene.draw();
    }
    assert!(
        !tinted(&mut scene),
        "the lookup is not per frame: the box stays untinted"
    );

    // After a change of name the lookup is not per frame either: g.png,
    // free when typed, dropped into the folder afterwards, leaves the box
    // untinted; back to f.png, the change looks again and tints it.
    let nodes = scene.draw();
    type_number(
        &mut scene.window,
        &mut scene.tool.view,
        name_box(&nodes),
        "g.png",
    );
    scene.draw();
    std::fs::write(folder.join("g.png"), b"not the picture").unwrap();
    for _ in 0..3 {
        scene.draw();
    }
    assert!(!tinted(&mut scene), "no lookup per frame after a change");
    let nodes = scene.draw();
    type_number(
        &mut scene.window,
        &mut scene.tool.view,
        name_box(&nodes),
        "f.png",
    );
    assert!(tinted(&mut scene), "the name's change looks again");

    // Nor while the box is tinted: f.png taken out of the folder, the
    // tint stays until the folder or the name changes.
    std::fs::remove_file(folder.join("f.png")).unwrap();
    for _ in 0..3 {
        scene.draw();
    }
    assert!(tinted(&mut scene), "no lookup per frame while tinted");

    // After a Browse pick too: a folder without f.png, which gets one
    // afterwards, leaves the box untinted.
    let empty = scene.dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    scene.browse(&empty);
    assert!(
        !tinted(&mut scene),
        "premise: the picked folder holds no f.png"
    );
    std::fs::write(empty.join("f.png"), b"not the picture").unwrap();
    for _ in 0..3 {
        scene.draw();
    }
    assert!(
        !tinted(&mut scene),
        "no lookup per frame after a Browse pick"
    );
}

// SE-GUI-86
#[test]
fn a_browse_pick_into_a_folder_holding_the_file_tints_the_box() {
    let mut scene = Scene::new("picture_dialog_browse_taken");
    let taken = scene.dir.join("taken");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("f.png"), b"not the picture").unwrap();
    scene.open_dialog();
    scene.browse(&taken);
    assert!(tinted(&mut scene), "the picked folder's file tints the box");
}

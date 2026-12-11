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

/// One frame of the scene's tool, its painted shapes.
fn shapes(scene: &mut Scene) -> Vec<egui::epaint::ClippedShape> {
    let Scene {
        tool, ctx, window, ..
    } = scene;
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).2
}

/// `info_strip`'s warning tint under the scene's theme.
fn tint(window: &mut Headless) -> egui::Color32 {
    window
        .frame(Vec::new(), |ui| {
            crate::view::info_strip::warning_tint(ui.visuals())
        })
        .0
}

/// Whether a shape painted `color`'s fill over the box `bounds` reports
/// (a point of slack for the border's own pixels).
fn painted(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
    color: egui::Color32,
) -> bool {
    let box_rect = egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32 - 1.0, bounds.y0 as f32 - 1.0),
        egui::pos2(bounds.x1 as f32 + 1.0, bounds.y1 as f32 + 1.0),
    );
    shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => shape.fill == color && shape.rect.intersects(box_rect),
        _ => false,
    })
}

/// The box `bounds`' fill is the warning tint.
fn tinted(scene: &mut Scene, bounds: accesskit::Rect) -> bool {
    let tint = tint(&mut scene.window);
    painted(&shapes(scene), bounds, tint)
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

    // Opened again on the same name: the box tinted, its hover the
    // sentence; Save writes it again with no question.
    let nodes = scene.open_dialog();
    let name = name_box(&nodes);
    let bounds = name.bounds().expect("bounds");
    assert!(tinted(&mut scene, bounds), "the File name box's fill");
    let shown = tooltip_containing(
        &mut scene.window,
        &mut scene.tool.view,
        centre(name),
        TAKEN_TIP,
    );
    assert_eq!(shown.as_deref(), Some(TAKEN_TIP), "its hover");

    // A name not in the folder: the usual fill, the hover gone.
    let nodes = scene.draw();
    let name = name_box(&nodes);
    type_number(&mut scene.window, &mut scene.tool.view, name, "g.png");
    let nodes = scene.draw();
    let name = name_box(&nodes);
    assert!(
        !tinted(&mut scene, name.bounds().expect("bounds")),
        "the fill"
    );
    let shown = tooltip_containing(
        &mut scene.window,
        &mut scene.tool.view,
        centre(name),
        TAKEN_TIP,
    );
    assert!(shown.is_none(), "no hover: {shown:?}");

    // Back to the taken name, the file's bytes not a picture's, Save:
    // no dialog opens and the file is written again.
    let nodes = scene.draw();
    type_number(
        &mut scene.window,
        &mut scene.tool.view,
        name_box(&nodes),
        "f.png",
    );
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
    let nodes = scene.draw();
    assert!(
        !tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
        "the lookup is not per frame: the box stays untinted"
    );

    // After a change of name the lookup is not per frame either: g.png,
    // free when typed, dropped into the folder afterwards, leaves the box
    // untinted; back to f.png, the change looks again and tints it.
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
    let nodes = scene.draw();
    assert!(
        !tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
        "no lookup per frame after a change"
    );
    type_number(
        &mut scene.window,
        &mut scene.tool.view,
        name_box(&nodes),
        "f.png",
    );
    let nodes = scene.draw();
    assert!(
        tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
        "the name's change looks again"
    );

    // After a Browse pick too: a folder without f.png, which gets one
    // afterwards, leaves the box untinted.
    let empty = scene.dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let nodes = scene.browse(&empty);
    assert!(
        !tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
        "premise: the picked folder holds no f.png"
    );
    std::fs::write(empty.join("f.png"), b"not the picture").unwrap();
    for _ in 0..3 {
        scene.draw();
    }
    let nodes = scene.draw();
    assert!(
        !tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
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
    let nodes = scene.browse(&taken);
    assert!(
        tinted(&mut scene, name_box(&nodes).bounds().expect("bounds")),
        "the picked folder's file tints the box"
    );
}

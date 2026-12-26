//! The list's own checks: the folder that cannot be listed, and where the
//! empty state sits under the arguments row.

use std::fs;

use pes_version::PesVersion;
use studio_core::StudioTool;

use super::{
    button, centre, dashed_frame, draw_empty, game_save, labeled, open, painted, read_to_end,
    tooltip_shows,
};

// EU-GUI-01
#[test]
fn a_folder_that_cannot_be_listed_is_named() {
    let mut w = open("list_unreadable", PesVersion::Pes21);
    // `old_exports` as a file: the listing fails with more than NotFound.
    fs::write(w.root.join("old_exports"), b"x").unwrap();
    let nodes = draw_empty(&mut w);
    assert!(
        painted(&w).iter().any(|text| text == "Old export"),
        "the error branch names Old export: {:?}",
        painted(&w)
    );
    assert!(
        painted(&w)
            .iter()
            .any(|text| text.contains("cannot be read")),
        "the listing's error is painted: {:?}",
        painted(&w)
    );
    let title = labeled(&nodes, "Old export").bounds().expect("drawn");
    assert_eq!(title.x0, 8.0, "the panel's margin");
}

// The arguments row ends in a line across the whole panel, 4 points under its widgets, and
// the empty state's frame stands 8 points inside the panel and under that line.
#[test]
fn the_empty_state_stands_eight_points_inside_the_panel_under_the_arguments() {
    let mut w = open("list_empty_gap", PesVersion::Pes21);
    let nodes = draw_empty(&mut w);
    let frame = dashed_frame(&w);
    // The arguments row's bottom: the lowest of its widgets' bounds.
    let mut bottom = f64::NEG_INFINITY;
    for node in &nodes {
        let Some(bounds) = node.bounds() else {
            continue;
        };
        if bounds.y1 <= f64::from(frame.top()) {
            bottom = bottom.max(bounds.y1);
        }
    }
    let gap = f64::from(frame.top()) - bottom;
    assert!(
        (gap - 12.0).abs() <= 1.0,
        "the frame's gap under the arguments: {gap}"
    );
    assert_eq!([frame.left(), frame.right()], [8.0, 1216.0]);
    let line = w
        .window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, .. } if points[0].y == points[1].y => Some(*points),
            _ => None,
        })
        .find(|points| points[1].x - points[0].x > 1000.0 && points[0].y < frame.top())
        .expect("the line under the arguments");
    assert_eq!([line[0].x, line[1].x], [0.0, 1224.0]);
    let under = f64::from(line[0].y) - bottom;
    assert!((under - 4.0).abs() <= 1.0, "the line's gap: {under}");
}

// The list shows `exports_in`'s order and says when there is none.
#[test]
fn the_list_shows_old_exports_in_order_and_says_when_none() {
    let mut w = open("view_list", PesVersion::Pes21);
    for name in ["b export", "A export"] {
        fs::create_dir_all(w.root.join("old_exports").join(name)).unwrap();
    }
    fs::create_dir_all(w.root.join("old_exports/x.upgrading")).unwrap();
    fs::write(w.root.join("old_exports/notes.txt"), b"notes").unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);
    assert!(
        painted(&w).iter().any(|text| text == "Export type"),
        "the grid keeps its last column's title"
    );
    // The grid's rows are `exports_in`'s order, labelled by the name's team
    // name: `A export` and `b export` hold no old export, so their rows are
    // messages.
    let labels: Vec<&str> = w
        .tool
        .reads
        .rows()
        .iter()
        .map(|row| row.label.text.as_str())
        .collect();
    assert_eq!(labels, ["/a/", "/b/"], "the rows are `exports_in`'s order");
    assert!(
        w.tool
            .reads
            .rows()
            .iter()
            .all(|row| matches!(row.body, export_grid::RowBody::Messages(_))),
        "an export holding no old export is one message line"
    );
    for skipped in ["x.upgrading", "notes.txt"] {
        assert!(
            !painted(&w).iter().any(|text| text.contains(skipped)),
            "{skipped} is no export and paints nothing"
        );
    }

    let mut w = open("view_list_none", PesVersion::Pes21);
    let nodes = draw_empty(&mut w);
    let path = w.root.join("old_exports").display().to_string();
    assert!(
        painted(&w)
            .iter()
            .any(|text| text == "No old exports found"),
        "the empty state is painted"
    );
    assert!(
        painted(&w).iter().any(|text| text == &path),
        "the old_exports path is painted"
    );
    assert!(
        !painted(&w).iter().any(|text| text == "Old export"),
        "the empty state has no column title"
    );
    assert!(button(&nodes, "Upgrade").is_disabled());
    // Idle, the disabled Upgrade's tip is the draft's: a rest shows it.
    assert!(
        tooltip_shows(&mut w, centre(button(&nodes, "Upgrade")), |text| {
            text == "No old export is ready to upgrade"
        }),
        "the disabled Upgrade's tip shows while no run goes"
    );

    let frame = dashed_frame(&w);
    let centre_x = |text: &str| {
        let node = nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .unwrap_or_else(|| panic!("no label with text {text:?}"));
        let bounds = node.bounds().expect("a drawn node has bounds");
        ((bounds.x0 + bounds.x1) / 2.0) as f32
    };
    let invitation = "Drop an old export here: a folder, a .zip or a .7z.";
    for text in ["No old exports found", path.as_str(), invitation] {
        assert!(
            (centre_x(text) - frame.center().x).abs() <= 1.0,
            "{text:?} is centred in the frame: {} vs {}",
            centre_x(text),
            frame.center().x
        );
    }
    // The draft's three paragraphs keep a browser's default margin, one em of
    // the body text, inside the frame's 24 points of padding.
    let em = egui::TextStyle::Body
        .resolve(&w.window.ctx.style_of(egui::Theme::Dark))
        .size;
    let rows = |text: &str| {
        let bounds = nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no bounds for {text:?}"));
        (bounds.y0 as f32, bounds.y1 as f32)
    };
    let (first_top, first_bottom) = rows("No old exports found");
    let (path_top, path_bottom) = rows(path.as_str());
    let (last_top, last_bottom) = rows(invitation);
    for (gap, want, what) in [
        (first_top - frame.top(), 24.0 + em, "above the first line"),
        (path_top - first_bottom, em, "above the path"),
        (last_top - path_bottom, em, "below the path"),
        (
            frame.bottom() - last_bottom,
            24.0 + em,
            "below the last line",
        ),
    ] {
        assert!(
            (gap - want).abs() <= 1.0,
            "{what}: {gap} points, the draft's {want}"
        );
    }
    // The frame is as wide as the list: the root ui's width, within a point.
    let mut list_width = 0.0f32;
    w.window.frame(Vec::new(), |ui| {
        list_width = ui.max_rect().width();
        w.tool.view(ui, &w.ctx)
    });
    assert!(
        (f64::from(frame.width()) - f64::from(list_width)).abs() <= 1.0,
        "the frame is {} wide, the list's {list_width}",
        frame.width()
    );

    // The bundle ships an empty `old_exports`: the same empty state paints.
    let mut w = open("view_list_empty", PesVersion::Pes21);
    fs::create_dir_all(w.root.join("old_exports")).unwrap();
    draw_empty(&mut w);
    assert!(
        painted(&w)
            .iter()
            .any(|text| text == "No old exports found"),
        "an empty old_exports paints the empty state"
    );
    assert!(
        !painted(&w).iter().any(|text| text == "Old export"),
        "an empty old_exports has no column title"
    );
}

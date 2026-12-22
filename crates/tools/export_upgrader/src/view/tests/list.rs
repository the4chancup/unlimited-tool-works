//! The list's own checks: the folder that cannot be listed, and where the
//! empty state sits under the arguments row.

use std::fs;

use pes_version::PesVersion;

use super::{dashed_frame, draw_empty, labeled, open, painted};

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
    assert_eq!([frame.left(), frame.right()], [8.0, 1272.0]);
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
    assert_eq!([line[0].x, line[1].x], [0.0, 1280.0]);
    let under = f64::from(line[0].y) - bottom;
    assert!((under - 4.0).abs() <= 1.0, "the line's gap: {under}");
}

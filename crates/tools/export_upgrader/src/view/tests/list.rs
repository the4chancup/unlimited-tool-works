//! The list's own checks: the folder that cannot be listed, and where the
//! empty state sits under the arguments row.

use std::fs;

use pes_version::PesVersion;

use super::{dashed_frame, draw_empty, open, painted};

// EU-GUI-01
#[test]
fn a_folder_that_cannot_be_listed_is_named() {
    let mut w = open("list_unreadable", PesVersion::Pes21);
    // `old_exports` as a file: the listing fails with more than NotFound.
    fs::write(w.root.join("old_exports"), b"x").unwrap();
    draw_empty(&mut w);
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
}

// EU-GUI-01
#[test]
fn the_empty_state_sits_the_item_spacing_and_eight_points_down() {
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
    let spacing = w
        .window
        .ctx
        .style_of(egui::Theme::Dark)
        .spacing
        .item_spacing
        .y;
    let gap = f64::from(frame.top()) - bottom;
    assert!(
        (gap - (f64::from(spacing) + 8.0)).abs() <= 1.0,
        "the empty state is the item spacing plus 8 points under the arguments row: gap {gap}, spacing {spacing}"
    );
}

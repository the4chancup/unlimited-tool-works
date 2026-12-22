//! A click on a row's checkbox: the row it reports, and the detail windows it leaves alone.

use egui::accesskit::Role;

use super::*;
use crate::testing::bounds;

/// The scene of /co/ and /a/ with the checkboxes' column, both rows' boxes ticked.
fn ticking() -> Scene {
    let mut scene = Scene::new();
    scene.columns.tick_tooltip = Some("Compile this export at the next Compile");
    for row in &mut scene.rows {
        row.tick = Some(true);
    }
    scene
}

/// The centre of the box on the line of the label `label`.
fn box_beside(drawn: &Drawn, label: Rect) -> Pos2 {
    let found = drawn.nodes.iter().find(|node| {
        node.role() == Role::CheckBox && label.y_range().contains(bounds(node).center().y)
    });
    bounds(found.expect("the row's box")).center()
}

#[test]
fn a_click_on_a_box_reports_its_row_and_neither_opens_a_window_nor_closes_the_pinned_one() {
    let mut scene = ticking();
    let drawn = scene.idle();
    let (co, a) = (drawn.one("/co/"), drawn.one("/a/"));
    let (co_box, a_box) = (box_beside(&drawn, co), box_beside(&drawn, a));
    for (at, key) in [(a_box, "a Midcup Grid"), (co_box, "co Midcup Map")] {
        let (response, _) = scene.click(at);
        let ticked = Some(key.to_owned());
        assert_eq!(
            response,
            GridResponse {
                ticked,
                ..GridResponse::default()
            }
        );
        scene.wait(HOVER_DELAY);
        assert!(!any_window(&scene.settled()), "{key}: none opens");
    }

    let (response, drawn) = scene.click(co.center());
    assert_eq!(response.ticked, None, "the label is no box");
    assert!(shows(&drawn, "co Midcup Map"), "premise: pinned");
    let (response, drawn) = scene.click(a_box);
    assert_eq!(response.ticked.as_deref(), Some("a Midcup Grid"));
    assert!(shows(&drawn, "co Midcup Map"), "the pinned window stays");
}

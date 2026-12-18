//! What assistive technology reads from the sidebar's nodes: the logo and
//! the tail buttons announce as enabled, and a planned entry offers no click
//! and no focus, since it does nothing when pressed.

use super::*;

/// A screen reader must not announce the logo or the tail buttons as
/// disabled: each is a live control a member can press.
#[test]
fn the_logo_and_the_tail_buttons_read_as_enabled() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    for label in ["4cc", SETTINGS_LABEL, HELP_LABEL, REPORT_LABEL] {
        assert!(
            !entry(&nodes, label).is_disabled(),
            "{label} reads as enabled"
        );
    }
}

/// A planned entry does nothing when pressed, so assistive tech must not
/// offer it a click or a focus: its node supports neither action.
#[test]
fn a_planned_entry_offers_assistive_tech_no_click() {
    const PLANNED: &[PlannedTool] = &[PlannedTool {
        id: "planned-one",
        label: "Planned one",
        icon: "p",
    }];
    let (a, calls_a) = stub("a", "A", None);
    let dir = TestDir::new("sidebar_planned_access");
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        PLANNED,
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let planned = nodes
        .iter()
        .find(|node| node.value() == Some("Planned one"))
        .expect("the planned entry is drawn");
    assert!(
        !planned.supports_action(accesskit::Action::Click),
        "the planned entry offers no click"
    );
    assert!(
        !planned.supports_action(accesskit::Action::Focus),
        "the planned entry offers no focus"
    );
}

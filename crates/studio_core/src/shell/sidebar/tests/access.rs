//! What assistive technology reads from the sidebar's nodes: the logo and
//! the tail buttons announce as enabled.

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

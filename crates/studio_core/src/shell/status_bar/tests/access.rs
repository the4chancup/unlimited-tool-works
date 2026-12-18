//! What assistive technology reads from the status bar: the notice's
//! dismiss button announces as the live control it is.

use super::*;

/// A screen reader must not announce the notice's dismiss button as
/// disabled: it is a live control a member can press to close the notice.
#[test]
fn the_notice_s_dismiss_button_reads_as_enabled() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    ctx.notify(Notice {
        text: "ready".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Go".to_owned(),
            effect: ActionEffect::SwitchTool("b".to_owned()),
        }),
    });

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        !entry(&nodes, "Dismiss").is_disabled(),
        "the dismiss button reads as enabled"
    );
}

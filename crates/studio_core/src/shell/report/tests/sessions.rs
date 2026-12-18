//! The "Include earlier sessions" block's lines: each kept session's line
//! carries the draft's bullet.

use super::*;

/// Each earlier session's line in the report dialog stands behind a `•` on
/// its row, as the "The file holds:" lines do: without it a member cannot
/// tell where one session's line ends and the next begins.
#[test]
fn each_earlier_session_line_has_its_bullet() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    let egui_ctx = test_context();
    let sessions_root = ctx.paths().data_dir.as_ref().unwrap().join("sessions");
    session_folder(
        &sessions_root,
        4242,
        30,
        15,
        vec![step("the first session's step")],
        Some(SessionEnd::Closed),
    );
    session_folder(
        &sessions_root,
        4243,
        31,
        15,
        vec![step("the second session's step")],
        Some(SessionEnd::Closed),
    );

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, REPORT_LABEL));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;

    let lines: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter(|node| {
            node.value()
                .is_some_and(|value| value.starts_with("21 Nov 09:3"))
        })
        .filter_map(|node| node.bounds())
        .collect();
    assert_eq!(lines.len(), 2, "both earlier sessions are listed");
    for line in &lines {
        let bulleted = nodes.iter().any(|node| {
            node.role() == Role::Label
                && node.value() == Some("•")
                && node.bounds().is_some_and(|bounds| {
                    bounds.y0 < line.y1 && bounds.y1 > line.y0 && bounds.x1 <= line.x0
                })
        });
        assert!(
            bulleted,
            "the session line at {line:?} has no bullet on its row"
        );
    }
}

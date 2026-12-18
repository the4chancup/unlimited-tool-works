//! What the logo paints: its square never wears the active tool's look.

use super::*;

/// The logo opens About; it is not a tool entry, so its square paints no
/// selection fill and never wears the active tool's look.
#[test]
fn the_logo_is_not_drawn_as_the_active_tool() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();

    let out = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(0.9));
    let logo = entry(&out.nodes, "4cc")
        .bounds()
        .expect("the logo has bounds");
    assert!(
        !filled_at(&out, logo),
        "the logo's square paints no selection fill: {logo:?}"
    );
}

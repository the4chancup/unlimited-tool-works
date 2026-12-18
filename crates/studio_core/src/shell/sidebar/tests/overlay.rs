//! The overlay's opening: nothing opens before the hover delay has run.

use super::*;

/// A member whose pointer already rests on the rail when the shell's first
/// frame draws still waits out the hover delay: on that frame and the next,
/// inside the delay, the overlay's labels are not drawn and the entries keep
/// the rail's icon-cell width.
#[test]
fn a_pointer_on_the_rail_at_the_first_frame_opens_nothing_before_the_delay() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();

    // The pointer arrives on the rail with the very first frame, and rests
    // there through the next one, still inside the delay.
    let rail_pos = egui::pos2(28.0, 100.0);
    let first = frame_at(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(rail_pos)],
        true,
        Some(0.9),
    );
    let second = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(0.95));

    for (which, out) in [("first", &first), ("second", &second)] {
        assert_eq!(
            painted_text_count(out, "A"),
            0,
            "{which} frame: the overlay's labels are not drawn"
        );
        assert!(
            entry(&out.nodes, "A").bounds().unwrap().width() < f64::from(RAIL_WIDTH),
            "{which} frame: the entries keep the rail's icon cell"
        );
    }
}

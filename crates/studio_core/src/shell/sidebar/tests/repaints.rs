//! The repaint request the sidebar's timed work makes: a rest on the
//! rail asks for the hover delay's end, so the overlay opens while no
//! input arrives.

use super::*;

/// While the pointer rests on the rail inside the hover delay, the frame
/// asks for a repaint when the delay ends, so the overlay opens on time
/// without waiting for more input.
#[test]
fn a_rest_on_the_rail_asks_a_repaint_for_when_the_delay_ends() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();

    let nodes = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(0.9)).nodes;
    let rail_pos = centre(entry(&nodes, "A"));
    frame_at(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(rail_pos)],
        true,
        Some(1.0),
    );
    // 40 ms into the 100 ms delay, the pointer still resting: the frame asks
    // for a repaint for the rest of the delay, not later. The frame at
    // t = 1.02 is not read: the hover frame's own input already scheduled an
    // immediate repaint, which that frame consumes.
    frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(1.02));
    let out = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(1.04));
    let delay = out.repaint_delay.as_secs_f64();
    assert!(
        (0.01..=0.07).contains(&delay),
        "the rest asks for a repaint when the delay ends, got {delay} s"
    );
}

//! The repaint requests the sidebar's timed work makes: a rest on the rail
//! asks for the hover delay's end, and each running-game poll asks for the
//! next one — so both run while no input arrives.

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

/// Each running-game poll asks for a repaint `PES_POLL_SECONDS` later, so
/// the auto-switch keeps polling while the window is idle.
#[test]
fn a_poll_for_a_running_game_asks_a_repaint_for_the_next_poll() {
    static PROBE_CALLS: AtomicUsize = AtomicUsize::new(0);
    // The probe reports the selected version itself (the default), so
    // nothing switches and the polling goes on.
    fn probe() -> Vec<RunningPes> {
        PROBE_CALLS.fetch_add(1, Ordering::SeqCst);
        vec![RunningPes {
            version: PesVersion::Pes19,
            exe: None,
        }]
    }

    let (a, calls_a) = stub("a", "A", None);
    let dir = TestDir::new("sidebar_repaints_poll");
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.sidebar.probe = probe;
    let egui_ctx = test_context();

    // The t = 0 frame arms the first poll for t = 5 s; the t = 1 s frame is
    // not read: the first frame's own request is still settling there.
    frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(0.0));
    frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(1.0));
    // The poll's own frame: its time is at the next poll's.
    let out = frame_at(&egui_ctx, &mut app, Vec::new(), true, Some(5.0));
    assert_eq!(
        PROBE_CALLS.load(Ordering::SeqCst),
        1,
        "the poll ran on this frame"
    );
    let delay = out.repaint_delay.as_secs_f64();
    assert!(
        (4.8..=5.0).contains(&delay),
        "the poll asks for a repaint at the next poll, got {delay} s"
    );
}

use super::*;

// A member opening a cell with many findings sees the window grow over the frames
// that follow and end flush with the screen's bottom edge.
#[test]
fn a_window_of_many_findings_ends_at_the_screen_s_bottom() {
    let mut scene = Scene::new();
    scene.window.screen = vec2(1280.0, 780.0);
    scene.rows[0].label.messages = (1..=30)
        .map(|slot| {
            finding(
                "shared_folder_orphaned",
                Severity::Warning,
                folder("Boots/Solo"),
                &[("slot", &format!("{slot:02}"))],
            )
        })
        .collect();
    let at = spots(&scene.idle());
    scene.click(at.label);

    // The window grows into its findings' height a frame at a time: draw until its
    // rect stops changing, bounded so a window that never settles fails.
    let mut previous = None;
    let mut window = None;
    for _ in 0..30 {
        let drawn = scene.idle();
        let rect = window_rect(&drawn);
        if previous == Some(rect) {
            window = Some(rect);
            break;
        }
        previous = Some(rect);
    }
    let window = window.expect("the window's rect still changing after 30 frames");
    assert_eq!(
        window.bottom(),
        scene.window.screen.y,
        "the window ends at the screen's bottom: {window:?}"
    );
}

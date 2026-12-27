//! `monitor_under`'s pick of the monitor a window stands on, on a desk of
//! mixed scales.

use super::*;

/// A window on the 200% monitor must be found there: its outer rectangle's
/// centre in the screen's pixels lands inside the second monitor, so a
/// reset fits it there rather than on the primary.
#[test]
fn a_window_centred_on_the_200_percent_monitor_stands_on_it() {
    // Its outer rectangle's centre at points (3000, 600), pixels (4500,
    // 900) at the window's 1.5 pixels per point (200% at 0.75 zoom):
    // inside the second monitor. The native scale alone would give
    // (6000, 1200), on no monitor.
    let viewport = egui::ViewportInfo {
        native_pixels_per_point: Some(2.0),
        outer_rect: Some(egui::Rect::from_center_size(
            egui::pos2(3000.0, 600.0),
            egui::vec2(1000.0, 600.0),
        )),
        ..Default::default()
    };
    let desk = mixed_desk(&eframe::Frame::_new_kittest());
    assert_eq!(
        monitor_under(&viewport, 0.75, &desk),
        Some(FitMonitor {
            points: egui::Rect::from_min_size(
                egui::pos2(960.0, -163.5),
                egui::vec2(1920.0, 1080.0)
            ),
            scale_ratio: 1.0,
        }),
        "the second monitor's pixels over its 200%"
    );
    assert_eq!(
        monitor_under(&viewport, 0.75, &[]),
        None,
        "no window to ask"
    );
}

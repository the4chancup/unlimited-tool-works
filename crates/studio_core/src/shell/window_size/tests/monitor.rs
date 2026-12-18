//! `monitor_under`'s pick of the monitor a window stands on, on a desk of
//! mixed scales.

use super::*;

/// A window on the 200% monitor must be found there: its outer rectangle's
/// centre in the screen's pixels lands inside the second monitor, so a
/// reset fits it there rather than on the primary.
#[test]
fn a_window_centred_on_the_200_percent_monitor_stands_on_it() {
    // Its outer rectangle's centre at points (1500, 400), pixels (3000, 800)
    // at the window's 200% scale: inside the second monitor.
    let viewport = egui::ViewportInfo {
        native_pixels_per_point: Some(2.0),
        outer_rect: Some(egui::Rect::from_center_size(
            egui::pos2(1500.0, 400.0),
            egui::vec2(1000.0, 600.0),
        )),
        ..Default::default()
    };
    let desk = mixed_desk(&eframe::Frame::_new_kittest());
    assert_eq!(
        monitor_under(&viewport, 1.0, &desk),
        Some(egui::Rect::from_min_size(
            egui::pos2(960.0, -163.5),
            egui::vec2(1920.0, 1080.0)
        )),
        "the second monitor's rectangle in the window's points at 200%"
    );
}

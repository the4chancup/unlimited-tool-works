//! A tool's view reaching the edges of the shell's central panel, for a view whose own
//! panels and lines span it and bring their own margins.

/// The `Ui` of a view that takes the shell's central panel edge to edge: `ui`, which the
/// shell gives a tool inside that panel's margins, widened over the left, the right and the
/// top ones. The bottom one stays, under the log a tool docks there.
pub fn edge_to_edge(ui: &mut egui::Ui) -> egui::Ui {
    let margin = egui::Margin {
        bottom: 0,
        ..egui::Frame::central_panel(ui.style()).inner_margin
    };
    ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect() + margin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{context, frame};

    // The panel is the whole 400 by 200 screen, its margins 8 on every side. What the view
    // draws in the margins it took is painted: the panel clips at its own edges, not at them.
    #[test]
    fn the_view_reaches_the_panels_sides_and_top_and_keeps_its_bottom_margin() {
        let ctx = context(egui::Theme::Dark);
        let ((given, taken, clip), _) = {
            let (shapes, rects) = frame(&ctx, Vec::new(), &mut |ui| {
                egui::CentralPanel::default()
                    .show(ui, |ui| {
                        let given = ui.max_rect();
                        let view = edge_to_edge(ui);
                        (given, view.max_rect(), view.clip_rect())
                    })
                    .inner
            });
            (rects, shapes)
        };
        let rect = |left: f32, top: f32, right: f32, bottom: f32| {
            egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
        };
        assert_eq!(given, rect(8.0, 8.0, 392.0, 192.0), "premise: the margins");
        assert_eq!(taken, rect(0.0, 0.0, 400.0, 192.0));
        assert!(clip.contains_rect(taken), "{taken} is clipped to {clip}");
    }
}

//! A tool's view reaching the edges of the shell's central panel, for a view whose own
//! panels and lines span it and bring their own margins: its bars' frame, and the column it
//! keeps to in a window larger than the default.

use crate::shell::DEFAULT_PANE_WIDTH;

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

/// The `Ui` of what keeps its default size in a larger window: the room `ui` has left, no wider
/// than the default window's pane and centred across a wider one. What spans the pane at every
/// width, a tool's log, is drawn in `ui` first.
pub fn default_width(ui: &mut egui::Ui) -> egui::Ui {
    let room = ui.available_rect_before_wrap();
    let width = DEFAULT_PANE_WIDTH.min(room.width());
    let column = egui::Rect::from_center_size(room.center(), egui::vec2(width, room.height()));
    ui.new_child(egui::UiBuilder::new().max_rect(column))
}

/// The frame of such a view's bar, a toolbar or a row of fields: its widgets stand 8 points
/// inside the view's sides, where the shell's margin would have put them.
pub fn bar_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 4))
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

    // The pane is 1424 points wide, 200 more than the default window's, then the default's, then
    // narrower, each beside a sidebar. A panel already drawn at its bottom keeps its place under
    // the column.
    #[test]
    fn the_default_width_is_centred_in_a_wider_pane_over_what_is_drawn_in_it() {
        let ctx = context(egui::Theme::Dark);
        for (pane, left, right) in [
            (1424.0, 156.0, 1380.0),
            (1224.0, 56.0, 1280.0),
            (300.0, 56.0, 356.0),
        ] {
            let (_, column) = frame(&ctx, Vec::new(), &mut |ui| {
                let size = egui::vec2(pane, 200.0);
                let rect = egui::Rect::from_min_size(egui::pos2(56.0, 0.0), size);
                let mut view = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                egui::Panel::bottom("log")
                    .exact_size(50.0)
                    .show(&mut view, |_| {});
                default_width(&mut view).max_rect()
            });
            assert_eq!([column.left(), column.right()], [left, right], "{pane}");
            assert_eq!([column.top(), column.bottom()], [0.0, 150.0], "{pane}");
        }
    }

    #[test]
    fn what_a_bar_holds_stands_inside_its_edges() {
        let ctx = context(egui::Theme::Dark);
        let (_, (bar, held)) = frame(&ctx, Vec::new(), &mut |ui| {
            let shown = bar_frame(ui).show(ui, |ui| {
                ui.allocate_response(egui::vec2(50.0, 20.0), egui::Sense::hover())
                    .rect
            });
            (shown.response.rect, shown.inner)
        });
        let sides = [held.left() - bar.left(), bar.right() - held.right()];
        assert_eq!(sides, [8.0, 8.0], "{held} in {bar}");
        let ends = [held.top() - bar.top(), bar.bottom() - held.bottom()];
        assert_eq!(ends, [4.0, 4.0], "{held} in {bar}");
    }
}

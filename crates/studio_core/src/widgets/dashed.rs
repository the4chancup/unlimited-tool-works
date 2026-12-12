//! A rectangle's edge drawn as dashes and gaps: the blocked cell's edge and
//! an empty state's frame share the one drawing.

/// The length of a dash and of the gap after it, in points.
const DASH: f32 = 3.0;

/// `rect`'s edge drawn inside it as dashes and gaps of `DASH` points, in
/// `stroke`'s width and colour.
pub fn dashed_rect(painter: &egui::Painter, rect: egui::Rect, stroke: egui::Stroke) {
    let edge = rect.shrink(0.5);
    let path = [
        edge.left_top(),
        edge.right_top(),
        edge.right_bottom(),
        edge.left_bottom(),
        edge.left_top(),
    ];
    painter.extend(egui::Shape::dashed_line(&path, stroke, DASH, DASH));
}

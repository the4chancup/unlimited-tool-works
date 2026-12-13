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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{context, frame};

    // `dashed_rect` strokes `rect`'s edge as dashes `DASH` long `DASH` apart,
    // the segments lying on the rect shrunk by half a point.
    #[test]
    fn a_dashed_rect_strokes_the_edge_in_dashes() {
        let ctx = context(egui::Theme::Dark);
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(100.0, 40.0));
        let stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        let mut draw = |ui: &mut egui::Ui| {
            dashed_rect(ui.painter(), rect, stroke);
        };
        let (shapes, ()) = frame(&ctx, Vec::new(), &mut draw);
        let edge = rect.shrink(0.5);
        let mut segments = Vec::new();
        for shape in &shapes {
            if let egui::Shape::LineSegment { points, stroke: s } = shape
                && *s == stroke
            {
                segments.push(*points);
            }
        }
        assert!(
            segments.len() > 4,
            "the edge is dashes, not one line: {} segments",
            segments.len()
        );
        let mut bounds = egui::Rect::NOTHING;
        for points in &segments {
            for point in points {
                assert!(
                    edge.expand(0.01).contains(*point),
                    "a dash end {point:?} lies off the shrunk edge {edge:?}"
                );
                bounds = bounds.union(egui::Rect::from_min_max(*point, *point));
            }
            assert!(
                points[0].distance(points[1]) <= DASH + 0.01,
                "a dash longer than {DASH}: {:?}",
                points
            );
        }
        assert!(
            (bounds.min.x - edge.left()).abs() <= 0.01
                && (bounds.max.x - edge.right()).abs() <= 0.01
                && (bounds.min.y - edge.top()).abs() <= 0.01
                && (bounds.max.y - edge.bottom()).abs() <= 0.01,
            "the dashes' bounds {bounds:?} are the shrunk edge {edge:?}"
        );
        // Along the top edge the dashes are DASH long DASH apart.
        let mut top: Vec<_> = segments
            .iter()
            .map(|points| points.to_vec())
            .filter(|points| {
                points[0].distance(points[1]) > 0.01
                    && (points[0].y - edge.top()).abs() <= 0.01
                    && (points[1].y - edge.top()).abs() <= 0.01
            })
            .collect();
        top.sort_by(|a, b| a[0].x.partial_cmp(&b[0].x).unwrap());
        assert!(top.len() > 2, "the top edge holds dashes: {top:?}");
        for pair in top.windows(2) {
            let gap = pair[1][0].x - pair[0][1].x;
            assert!(
                (gap - DASH).abs() <= 0.01,
                "consecutive top dashes {gap} apart, not {DASH}"
            );
        }
    }
}

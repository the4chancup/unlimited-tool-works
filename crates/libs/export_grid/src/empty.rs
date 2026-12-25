//! What stands in the grid's place when its folder holds nothing to list.

use std::path::Path;

/// `title`, then `folder`'s path, then what `under` adds, each centred in a frame as wide as `ui`
/// with a dashed edge, `below` points under the last. The lines are spaced as the draft's
/// paragraphs: 24 points of padding and the body size's 12.5 points above them, 12.5 between them.
pub fn empty_state(
    ui: &mut egui::Ui,
    title: &str,
    folder: &Path,
    below: i8,
    under: impl FnOnce(&mut egui::Ui),
) {
    let response = egui::Frame::new()
        // 24 + 12.5, rounded to the whole points a margin takes.
        .inner_margin(egui::Margin {
            left: 24,
            right: 24,
            top: 37,
            bottom: below,
        })
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 12.5;
                ui.strong(title);
                path_label(ui, folder);
                under(ui);
            });
        });
    studio_core::widgets::dashed_rect(
        ui.painter(),
        response.response.rect,
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
}

/// `path`'s text, monospace: the folder's path in [`empty_state`], or under the error of a
/// folder that cannot be listed.
pub fn path_label(ui: &mut egui::Ui, path: &Path) {
    ui.add(egui::Label::new(
        egui::RichText::new(path.display().to_string()).monospace(),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Headless, dark, lines};

    #[test]
    fn the_lines_stand_centred_one_under_another_inside_the_dashed_edge() {
        let mut window = Headless::new();
        for (under, below) in [(None, 37), (Some("under the path"), 24)] {
            let mut room = egui::Rect::NOTHING;
            let drawn = window.frame(Vec::new(), |ui| {
                room = ui.available_rect_before_wrap();
                empty_state(ui, "No exports found", Path::new("exports"), below, |ui| {
                    if let Some(text) = under {
                        ui.label(text);
                    }
                });
            });
            let mut edge = egui::Rect::NOTHING;
            for [from, to] in lines(&drawn, dark().widgets.noninteractive.bg_stroke) {
                edge = edge.union(egui::Rect::from_two_pos(from, to));
            }
            // `dashed_rect` draws the edge half a point inside the frame.
            let edge = edge.expand(0.5);
            assert_eq!([edge.left(), edge.right()], [room.left(), room.right()]);
            let mut above = edge.top();
            for text in ["No exports found", "exports"].into_iter().chain(under) {
                let line = drawn.one(text);
                assert!(line.top() >= above + 12.0, "{text}: {line:?}, {above}");
                let off = line.center().x - room.center().x;
                assert!(off.abs() <= 1.0, "{text}: {off} off the centre");
                above = line.bottom();
            }
            let left = edge.bottom() - above;
            assert!(
                (left - f32::from(below)).abs() <= 1.0,
                "{under:?}: {left} below"
            );
        }
    }
}

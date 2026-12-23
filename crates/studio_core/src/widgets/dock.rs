//! A bottom dock's frame: a resizable `Panel` docked at the bottom of the `Ui` it is
//! given, its header row carrying a collapse chevron and the title ahead of whatever the
//! caller draws in it. The frame holds no log-specific state: the Save editor's Live AATF
//! list docks in it too.

/// The open dock's smallest height in points, as the draft's divider drag floors at.
const MIN_HEIGHT: f32 = 60.0;

/// The divider's grip, the draft's `.log-divider::after`: a line this wide and high.
const GRIP_SIZE: egui::Vec2 = egui::vec2(24.0, 2.0);

/// Paints the grip centred across `panel`'s top edge, where egui's resize edge is:
/// egui shows that edge only under the pointer, so an open dock gave no sign it
/// could be resized. It lies just inside the panel, its top on the top edge,
/// because it is painted by the parent `Ui` once the panel's rect is known, and a
/// panel shown after the dock (the view above it) fills its own rect over
/// anything drawn above that edge; egui's own separator line stays inside its
/// panel for the same reason.
fn paint_grip(ui: &egui::Ui, panel: egui::Rect) {
    let grip = egui::Rect::from_min_size(
        egui::pos2(panel.center().x - GRIP_SIZE.x / 2.0, panel.top()),
        GRIP_SIZE,
    );
    // The drafts' `--text`, the plain text grey.
    let color = ui.visuals().widgets.noninteractive.fg_stroke.color;
    ui.painter().rect_filled(grip, GRIP_SIZE.y / 2.0, color);
}

/// A bottom dock's frame: a bottom `Panel` whose header row holds the collapse
/// chevron and the title, resizable by its divider while open. Collapsed, it is a
/// non-resizable panel holding the header alone, under a second panel id so the open
/// panel's stored height survives the collapse (ST-LOG-04).
pub struct BottomDock {
    /// The open panel's egui id; the collapsed one's derives from it.
    id: egui::Id,
    /// The strong text after the chevron (`Log`).
    title: &'static str,
    /// The chevron tooltips' noun phrase (`the log`, `Live AATF`):
    /// `Collapse {noun}` / `Expand {noun}`.
    noun: &'static str,
    /// Whether the body is shown; the chevron flips it.
    expanded: bool,
    /// The open body's height in points when the dock first opens; egui keeps the
    /// resized one across frames for the session, never in settings.
    body_height: f32,
}

impl BottomDock {
    /// A dock titled `title`, open, its chevron tooltips naming `noun`. It first
    /// opens with a body `body_height` points high, the panel sized to hold it under
    /// the header row; the member's resize replaces it afterwards.
    pub fn new(
        id_salt: impl Into<egui::Id>,
        title: &'static str,
        noun: &'static str,
        body_height: f32,
    ) -> BottomDock {
        BottomDock {
            id: id_salt.into(),
            title,
            noun,
            expanded: true,
            body_height,
        }
    }

    /// Draws the dock: `header` fills the header row after the title and runs in both
    /// states; `body` runs only while open.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        header: impl FnOnce(&mut egui::Ui),
        body: impl FnOnce(&mut egui::Ui),
    ) {
        // Read before the closure borrows the field it flips.
        let expanded = self.expanded;
        let default_size = self.default_size(ui.style());
        let header_row = |ui: &mut egui::Ui| {
            ui.horizontal(|ui| {
                let (chevron, tooltip) = if self.expanded {
                    ("▾", format!("Collapse {}", self.noun))
                } else {
                    ("▸", format!("Expand {}", self.noun))
                };
                if ui
                    .add(super::frameless(egui::Button::new(chevron)))
                    .on_hover_text(tooltip)
                    .clicked()
                {
                    self.expanded = !self.expanded;
                }
                ui.strong(self.title);
                header(ui);
            });
        };
        if expanded {
            let panel = egui::Panel::bottom(self.id)
                .resizable(true)
                .default_size(default_size)
                .min_size(MIN_HEIGHT)
                .show(ui, |ui| {
                    header_row(ui);
                    body(ui);
                })
                .response
                .rect;
            paint_grip(ui, panel);
        } else {
            // The second id is what keeps the open panel's `PanelState` (its height)
            // for the return.
            egui::Panel::bottom(self.id.with("collapsed")).show(ui, header_row);
        }
    }

    /// Opens the dock, or collapses it to its header row, from outside it: the
    /// chevron does the same from inside.
    pub(crate) fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }

    /// Whether the body is shown: `false` while the dock is collapsed to its header row.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// The open panel's first height: the asked body height plus what the panel
    /// draws around it. A bottom `Panel`'s size is its outer one: the
    /// default panel frame's margins, the separator line egui reserves on its top
    /// edge, the header row (a horizontal row is at least `interact_size` high) and
    /// the spacing below it.
    fn default_size(&self, style: &egui::Style) -> f32 {
        let frame = egui::Frame::side_top_panel(style).total_margin().sum().y;
        let separator = style.visuals.widgets.noninteractive.bg_stroke.width.round();
        frame
            + separator
            + style.spacing.interact_size.y
            + style.spacing.item_spacing.y
            + self.body_height
    }

    /// The open and collapsed panels' egui ids, in that order — since egui 0.37 the
    /// salts a `Panel` resolves its persisted `PanelState` key and child scope from,
    /// against the parent `Ui`'s scope id; the widgets' tests measure them.
    #[cfg(test)]
    pub(crate) fn panel_ids(&self) -> (egui::Id, egui::Id) {
        (self.id, self.id.with("collapsed"))
    }
}

#[cfg(test)]
mod tests {
    use egui::epaint::Shape;

    use super::*;
    use crate::widgets::test_support::{context, frame};

    /// Every shape in `shapes`, the `Shape::Vec`s flattened.
    fn flatten<'a>(shapes: &'a [Shape], flat: &mut Vec<&'a Shape>) {
        for shape in shapes {
            match shape {
                Shape::Vec(children) => flatten(children, flat),
                _ => flat.push(shape),
            }
        }
    }

    /// The rect `text`'s painted galley covers in `shapes`, `None` when no
    /// text shape reads it.
    fn text_rect(shapes: &[Shape], text: &str) -> Option<egui::Rect> {
        let mut flat = Vec::new();
        flatten(shapes, &mut flat);
        flat.iter().find_map(|shape| match shape {
            Shape::Text(text_shape) if text_shape.galley.text() == text => {
                Some(text_shape.visual_bounding_rect())
            }
            _ => None,
        })
    }

    /// A `BottomDock` titled `Log` drawn in one 400 by 200 frame.
    fn drawn() -> Vec<Shape> {
        let ctx = context(egui::Theme::Dark);
        let mut dock = BottomDock::new(egui::Id::unique("dock_test"), "Log", "the log", 40.0);
        frame(&ctx, Vec::new(), &mut |ui| {
            dock.show(ui, |_| {}, |_| {});
        })
        .0
    }

    // The chevron is a bare glyph in the header: boxed in a button frame
    // it would read as a button among the header's plain marks, where the
    // dock's own frame is the only rect allowed to hold it.
    #[test]
    fn the_chevron_is_drawn_without_a_button_frame() {
        let shapes = drawn();
        let chevron = text_rect(&shapes, "▾").expect("the chevron is drawn");
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        // A bare glyph's button still emits its frame shape, painted with
        // nothing: only a rect that paints may not hold the chevron but the
        // panel's own.
        let holding: Vec<_> = flat
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect)
                    if rect.rect.contains_rect(chevron)
                        && (rect.fill != egui::Color32::TRANSPARENT || !rect.stroke.is_empty()) =>
                {
                    Some((rect.rect, rect.fill, rect.stroke))
                }
                _ => None,
            })
            .collect();
        assert!(
            !holding.is_empty(),
            "premise: the panel's own frame holds the chevron"
        );
        assert!(
            holding.iter().all(|(rect, ..)| rect.width() >= 399.0),
            "only a frame spanning the window's width may hold the chevron: {holding:?}"
        );
    }

    // Under the pointer the chevron lights up as the drafts' frameless
    // buttons do: the hover fill 4 points past the glyph on each side, with
    // no edge.
    #[test]
    fn the_chevron_lights_up_under_the_pointer() {
        let ctx = context(egui::Theme::Dark);
        let mut dock = BottomDock::new(egui::Id::unique("dock_test"), "Log", "the log", 40.0);
        let mut draw = |ui: &mut egui::Ui| dock.show(ui, |_| {}, |_| {});
        let (shapes, ()) = frame(&ctx, Vec::new(), &mut draw);
        let at = text_rect(&shapes, "▾")
            .expect("the chevron is drawn")
            .center();
        for _ in 0..2 {
            frame(&ctx, vec![egui::Event::PointerMoved(at)], &mut draw);
        }
        let (shapes, ()) = frame(&ctx, Vec::new(), &mut draw);
        let hover = ctx.global_style().visuals.widgets.hovered.weak_bg_fill;
        let mut flat = Vec::new();
        flatten(&shapes, &mut flat);
        let lit: Vec<_> = flat
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) if rect.fill == hover => Some((rect.rect, rect.stroke)),
                _ => None,
            })
            .collect();
        let [(rect, stroke)] = lit[..] else {
            panic!("one hover fill: {lit:?}");
        };
        assert!(rect.contains(at), "over the chevron: {rect:?}");
        assert!(stroke.is_empty(), "no edge: {stroke:?}");
        let glyph = flat
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(text) if text.galley.text() == "▾" => Some(text),
                _ => None,
            })
            .expect("the chevron is drawn");
        assert_eq!(
            (
                glyph.pos.x - rect.left(),
                rect.width() - glyph.galley.size().x
            ),
            (4.0, 8.0),
            "the padding on each side"
        );
    }

    // The header names the dock beside its chevron: without the title the
    // member cannot tell which dock's chevron they are looking at.
    #[test]
    fn the_header_shows_the_dock_s_title() {
        let shapes = drawn();
        assert!(
            text_rect(&shapes, "Log").is_some(),
            "the header draws the dock's title"
        );
    }
}

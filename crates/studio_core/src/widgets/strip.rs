//! The run strip a tool's toolbar draws left of its buttons: a run of text
//! parts on one line, each count optionally a link that picks a log filter on
//! a click. The tools build the parts; the strip draws them the same way for
//! all of them.

use super::log_panel::{LogFilter, LogPanel};

/// A run of the strip's text. A count that is a link carries the log filter a
/// click on it picks, and its tooltip.
#[derive(Debug, PartialEq, Eq)]
pub struct StripPart {
    /// The part's text.
    pub text: String,
    /// The log filter a click picks, with the click's tooltip, for a count
    /// that names a kind of log line; `None` for plain text.
    pub link: Option<(LogFilter, &'static str)>,
}

impl StripPart {
    /// A part that is no link.
    pub fn plain(text: impl Into<String>) -> StripPart {
        StripPart {
            text: text.into(),
            link: None,
        }
    }
}

/// A count the strip shows: `count` of `one` or `many`, a count of zero left
/// out. `link` is the log filter a click on the count picks, with its tooltip,
/// when the count names a kind of log line.
#[derive(Debug, PartialEq, Eq)]
pub struct StripCount {
    /// How many; a count of zero is left out of the strip.
    pub count: usize,
    /// The noun of one (`export`).
    pub one: &'static str,
    /// The noun of many (`exports`).
    pub many: &'static str,
    /// The log filter a click picks, with its tooltip.
    pub link: Option<(LogFilter, &'static str)>,
}

/// `counts` as strip parts, left to right with ` · ` between them: a count of
/// zero is left out, and `{count} {one|many}` the rest, so no counts at all
/// gives no parts.
pub fn counts(counts: &[StripCount]) -> Vec<StripPart> {
    let mut parts = Vec::new();
    for count in counts {
        if count.count == 0 {
            continue;
        }
        if !parts.is_empty() {
            parts.push(StripPart::plain(" · "));
        }
        let noun = if count.count == 1 {
            count.one
        } else {
            count.many
        };
        parts.push(StripPart {
            text: format!("{} {noun}", count.count),
            link: count.link,
        });
    }
    parts
}

/// Draws `parts` left to right on one line, each cut short with an ellipsis
/// where the room runs out; drawing stops after a part the ellipsis cut, since
/// the parts after it would only add stray scraps past the cut. A count that
/// is a link is in the link blue while the log is collapsed and in the strip's
/// own colour while it is open (the log's filter chips then sit right below
/// it), never underlined; a click on it shows only its lines in `panel`, which
/// opens if it is collapsed.
pub fn show_strip(ui: &mut egui::Ui, parts: &[StripPart], panel: &mut LogPanel) {
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for part in parts {
            let (response, filter) = show_part(ui, part, panel.is_expanded());
            if let Some(filter) = filter {
                panel.show_only(filter);
            }
            if response
                .intrinsic_size()
                .is_some_and(|size| size.x > response.rect.width())
            {
                break;
            }
        }
    });
}

/// Draws `part` monospace on one line, cut short with an ellipsis where the
/// room runs out. A count that is a link is in the link blue while the log is
/// collapsed and in the strip's own colour while it is open (the log's filter
/// chips then sit right below it), never underlined. Returns the part's
/// response and, when it was clicked, the filter it picks.
fn show_part(
    ui: &mut egui::Ui,
    part: &StripPart,
    log_open: bool,
) -> (egui::Response, Option<LogFilter>) {
    let text = egui::RichText::new(&part.text).monospace();
    let Some((filter, tooltip)) = part.link else {
        return (ui.add(egui::Label::new(text).truncate()), None);
    };
    let colour = if log_open {
        ui.visuals().text_color()
    } else {
        ui.visuals().hyperlink_color
    };
    let response = ui
        .add(
            egui::Label::new(text.color(colour))
                .sense(egui::Sense::click())
                .truncate(),
        )
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let clicked = response.clicked().then_some(filter);
    (response, clicked)
}

#[cfg(test)]
mod tests {
    use egui::accesskit;

    use super::super::log_panel::LogLine;
    use super::*;
    use crate::events::Severity;

    /// A headless window's context: AccessKit on, the app's fonts and style.
    fn window() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        ctx
    }

    /// One frame over a `width` by 600 screen with `events` as its input: the
    /// frame's AccessKit nodes.
    fn frame(
        ctx: &egui::Context,
        width: f32,
        events: Vec<egui::Event>,
        contents: impl FnMut(&mut egui::Ui),
    ) -> Vec<accesskit::Node> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, contents);
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        // Nothing renders here, so the frame's texture deltas are dropped on purpose.
        output.drop_without_applying_deltas();
        update.nodes.into_iter().map(|(_, node)| node).collect()
    }

    /// The bounds of the node carrying exactly `text`, if one is drawn.
    fn bounds(nodes: &[accesskit::Node], text: &str) -> Option<accesskit::Rect> {
        nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .and_then(accesskit::Node::bounds)
    }

    /// The primary button pressed (or released) at `pos`, the pointer moved
    /// there first.
    fn pointer_at(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    /// The four counts a grid summary gives, as `counts` takes them.
    fn summary_counts(
        exports: usize,
        skipped: usize,
        with_errors: usize,
        with_warnings: usize,
    ) -> [StripCount; 4] {
        [
            StripCount {
                count: exports,
                one: "export",
                many: "exports",
                link: None,
            },
            StripCount {
                count: skipped,
                one: "skipped",
                many: "skipped",
                link: None,
            },
            StripCount {
                count: with_errors,
                one: "with errors",
                many: "with errors",
                link: Some((LogFilter::Errors, "Show only the errors in the log")),
            },
            StripCount {
                count: with_warnings,
                one: "with warnings",
                many: "with warnings",
                link: Some((
                    LogFilter::Warnings,
                    "Show only the warnings and errors in the log",
                )),
            },
        ]
    }

    #[test]
    fn the_strip_leaves_out_a_count_of_zero() {
        let texts = |exports, skipped, with_errors, with_warnings| -> Vec<String> {
            counts(&summary_counts(
                exports,
                skipped,
                with_errors,
                with_warnings,
            ))
            .into_iter()
            .map(|part| part.text)
            .collect()
        };
        assert_eq!(texts(1, 0, 0, 0), ["1 export"]);
        assert_eq!(texts(14, 0, 0, 1), ["14 exports", " · ", "1 with warnings"]);
        assert_eq!(
            texts(14, 6, 3, 1),
            [
                "14 exports",
                " · ",
                "6 skipped",
                " · ",
                "3 with errors",
                " · ",
                "1 with warnings"
            ]
        );
        assert_eq!(texts(0, 0, 0, 0), Vec::<String>::new());
        let parts = counts(&summary_counts(2, 0, 1, 0));
        assert_eq!(
            parts.last(),
            Some(&StripPart {
                text: "1 with errors".to_owned(),
                link: Some((LogFilter::Errors, "Show only the errors in the log")),
            })
        );
    }

    #[test]
    fn the_strip_draws_its_parts_left_to_right_on_one_line() {
        let ctx = window();
        let parts = counts(&summary_counts(14, 6, 3, 1));
        let mut panel = LogPanel::new("strip-test-log");
        let nodes = frame(&ctx, 800.0, Vec::new(), |ui| {
            show_strip(ui, &parts, &mut panel);
        });
        let drawn: Vec<_> = [
            "14 exports",
            "6 skipped",
            "3 with errors",
            "1 with warnings",
        ]
        .into_iter()
        .map(|text| bounds(&nodes, text).unwrap_or_else(|| panic!("{text:?} is drawn")))
        .collect();
        for pair in drawn.windows(2) {
            assert!(pair[0].x1 <= pair[1].x0, "left to right: {pair:?}");
            assert_eq!(pair[0].y0, pair[1].y0, "on one line: {pair:?}");
        }
    }

    #[test]
    fn a_part_cut_short_is_the_last_one_drawn() {
        let ctx = window();
        let parts = counts(&summary_counts(14, 6, 3, 1));
        let mut panel = LogPanel::new("strip-test-log");
        let wide = frame(&ctx, 800.0, Vec::new(), |ui| {
            show_strip(ui, &parts, &mut panel);
        });
        let skipped = bounds(&wide, "6 skipped").expect("drawn at full width");
        // The screen ends halfway through `6 skipped`.
        let width = f64::midpoint(skipped.x0, skipped.x1) as f32;
        let nodes = frame(&ctx, width, Vec::new(), |ui| {
            show_strip(ui, &parts, &mut panel);
        });
        assert!(
            bounds(&nodes, "6 skipped").is_some(),
            "the part cut short is drawn"
        );
        assert!(
            bounds(&nodes, "3 with errors").is_none(),
            "no part after it is"
        );
    }

    #[test]
    fn a_click_on_a_count_opens_the_log_on_its_lines() {
        let ctx = window();
        let parts = counts(&summary_counts(14, 0, 3, 0));
        let mut panel = LogPanel::new("strip-test-log");
        panel.collapse();
        let nodes = frame(&ctx, 800.0, Vec::new(), |ui| {
            show_strip(ui, &parts, &mut panel);
        });
        let link = bounds(&nodes, "3 with errors").expect("the count is drawn");
        let pos = egui::pos2(
            f64::midpoint(link.x0, link.x1) as f32,
            f64::midpoint(link.y0, link.y1) as f32,
        );
        for pressed in [true, false] {
            frame(&ctx, 800.0, pointer_at(pos, pressed), |ui| {
                show_strip(ui, &parts, &mut panel);
            });
        }
        assert!(panel.is_expanded(), "the click opens the log");
        let lines = [
            LogLine::plain(Severity::Info, "an info line"),
            LogLine::plain(Severity::Error, "an error line"),
        ];
        let nodes = frame(&ctx, 800.0, Vec::new(), |ui| {
            panel.show(ui, &lines);
        });
        let shows = |text| nodes.iter().any(|node| node.value() == Some(text));
        assert!(shows("an error line"), "the log shows the errors");
        assert!(!shows("an info line"), "and no other line");
    }
}

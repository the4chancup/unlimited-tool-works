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
    use super::*;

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
}

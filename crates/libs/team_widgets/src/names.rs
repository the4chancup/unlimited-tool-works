//! How the save editor and the widgets draw a savefile name: its colour
//! codes applied as text colours, the in-game look. `append_name` is the
//! draw, `plain_format` the run the codes leave plain, `fill_plain` that
//! run's colour where the widget's own is not the one wanted.

use pes_savefile::model::names::name_spans;

/// The format of a plain run (no code, after a reset or a non-hex code)
/// at `font`: `PLACEHOLDER`, which the widget replaces with its own text
/// color — `TextFormat::default()`'s gray is not it.
pub fn plain_format(font: egui::FontId) -> egui::TextFormat {
    egui::TextFormat::simple(font, egui::Color32::PLACEHOLDER)
}

/// Appends `name`'s runs to `job` at `font`, each colored as `name_spans`
/// gives it (`None` runs the normal text color): every code draws as it
/// is, the in-game look, on both themes. Sections' byte ranges are
/// relative to `job`'s own text, so the spans append, never merge
/// another job's.
pub fn append_name(job: &mut egui::text::LayoutJob, name: &str, font: &egui::FontId) {
    for (color, text) in name_spans(name) {
        let format = match color {
            Some([red, green, blue]) => {
                egui::TextFormat::simple(font.clone(), egui::Color32::from_rgb(red, green, blue))
            }
            None => plain_format(font.clone()),
        };
        job.append(text, 0.0, format);
    }
}

/// Recolours the plain runs `append_name` left in `job` (its
/// `PLACEHOLDER` sections) `color`, for a job drawn in another colour
/// than the widget's own text colour.
pub fn fill_plain(job: &mut egui::text::LayoutJob, color: egui::Color32) {
    for section in &mut job.sections {
        if section.format.color == egui::Color32::PLACEHOLDER {
            section.format.color = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A coded run takes its code's color; a plain run, before a code or
    // after a reset, takes `PLACEHOLDER`, so the widget's own text color
    // replaces it.
    #[test]
    fn a_names_runs_carry_their_code_or_the_placeholder() {
        let mut job = egui::text::LayoutJob::default();
        append_name(
            &mut job,
            "WHEN THE \x11cb7bec5ffWORK RESULT\x11d WAS GOOD",
            &egui::FontId::proportional(12.5),
        );
        let runs: Vec<(&str, egui::Color32)> = job
            .sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                (&job.text[range], section.format.color)
            })
            .collect();
        assert_eq!(
            runs,
            [
                ("WHEN THE ", egui::Color32::PLACEHOLDER),
                ("WORK RESULT", egui::Color32::from_rgb(0xb7, 0xbe, 0xc5)),
                (" WAS GOOD", egui::Color32::PLACEHOLDER),
            ]
        );
    }

    // Every code draws as `name_spans` gives it in the light theme too,
    // the in-game look: SI's white, under 4.5 on the light panel, keeps
    // its colour. A plain run stays `PLACEHOLDER`.
    #[test]
    fn a_code_keeps_its_colour_in_the_light_theme() {
        let panel = crate::test_support::Headless::new()
            .ctx
            .style_of(egui::Theme::Light)
            .visuals
            .panel_fill;
        assert_eq!(
            panel,
            egui::Color32::from_gray(240),
            "premise: the light panel"
        );
        let pep = egui::Color32::from_rgb(0xc9, 0x00, 0x2b);
        assert!(
            studio_core::theme::contrast(pep, panel) >= 4.5,
            "premise: PEP's code reads on the light panel"
        );
        assert!(
            studio_core::theme::contrast(egui::Color32::WHITE, panel) < 4.5,
            "premise: SI's white reads under 4.5 on the light panel"
        );
        let name = "\x11cc9002bffPEP\x11cffffffffSI \x11c004b93ffMAN";
        let font = egui::FontId::proportional(12.5);
        let mut job = egui::text::LayoutJob::default();
        append_name(&mut job, name, &font);
        let runs: Vec<(&str, egui::Color32)> = job
            .sections
            .iter()
            .map(|section| {
                let range = section.byte_range.start.0..section.byte_range.end.0;
                (&job.text[range], section.format.color)
            })
            .collect();
        assert_eq!(
            runs,
            [
                ("PEP", pep),
                ("SI ", egui::Color32::WHITE),
                ("MAN", egui::Color32::from_rgb(0x00, 0x4b, 0x93)),
            ],
            "every code as it is"
        );
        let mut plain = egui::text::LayoutJob::default();
        append_name(&mut plain, "A \x11cffffffffB", &font);
        assert_eq!(
            plain.sections.first().map(|section| section.format.color),
            Some(egui::Color32::PLACEHOLDER),
            "a plain run stays PLACEHOLDER"
        );
    }

    // Every run, coded or plain, takes the font the caller passes: the
    // body style, 12.5, for a name the views draw at the body size.
    #[test]
    fn every_run_takes_the_callers_font() {
        let window = crate::test_support::Headless::new();
        let body = egui::TextStyle::Body.resolve(&window.ctx.style_of(window.ctx.theme()));
        assert_eq!(
            body,
            egui::FontId::proportional(12.5),
            "premise: body is 12.5"
        );
        let mut job = egui::text::LayoutJob::default();
        append_name(
            &mut job,
            "WHEN THE \x11cb7bec5ffWORK RESULT\x11d WAS GOOD",
            &body,
        );
        assert_eq!(
            job.sections.len(),
            3,
            "premise: a coded run between two plain"
        );
        for section in &job.sections {
            assert_eq!(section.format.font_id, body, "every run at 12.5");
        }
    }
}

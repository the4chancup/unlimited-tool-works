//! The strip's tests: the counts the read's rows give, the run's line after
//! a run and the live line during one, and the counts filtering the log.

use std::fs;
use std::time::Instant;

use egui::accesskit;
use export_grid::{Outline, cell_places};
use pes_version::PesVersion;
use studio_core::{PipelineEvent, Severity, StudioTool};

use super::{
    Window, at_export, bad_note_export, button, clean_old_export, click, draw, draw_empty,
    game_save, grid_row, labeled, minimal_old_export, not_written, old_export, open, press,
    read_to_end, release, replace_save, scripted_run, tick_until_done, upgrade_to_end, verdict,
    widget_bounds, written,
};
use crate::messages::{Code, INPUT};

/// The strip's parts as the member reads them: the text runs painted on the
/// run button's row left of it, left to right — read off the frame's
/// shapes, since the accesskit tree reports a scrolled log's lines in its
/// content's space, bounds that can reach the strip's row.
pub(super) fn strip_parts(w: &Window, nodes: &[accesskit::Node]) -> Vec<String> {
    let run_button = if nodes.iter().any(|node| node.label() == Some("Cancel")) {
        button(nodes, "Cancel")
    } else {
        button(nodes, "Upgrade")
    };
    let run_bounds = run_button.bounds().expect("a widget has bounds");
    let compiler = button(nodes, "Switch to the Compiler")
        .bounds()
        .expect("a widget has bounds");
    let (rx0, ry0, ry1) = (
        run_bounds.x0 as f32,
        run_bounds.y0 as f32,
        run_bounds.y1 as f32,
    );
    let (cx0, cy0, cx1, cy1) = (
        compiler.x0 as f32,
        compiler.y0 as f32,
        compiler.x1 as f32,
        compiler.y1 as f32,
    );
    let mut parts: Vec<(f32, String)> = w
        .window
        .shapes
        .iter()
        .filter_map(|clipped| {
            let egui::Shape::Text(shape) = &clipped.shape else {
                return None;
            };
            let rect = egui::Rect::from_min_size(shape.pos, shape.galley.rect.size());
            let middle = (rect.min.y + rect.max.y) / 2.0;
            let on_row = ry0 < middle && middle < ry1;
            let left_of_run_button = rect.max.x <= rx0;
            let in_compiler =
                cy0 < middle && middle < cy1 && cx0 <= rect.min.x && rect.max.x <= cx1;
            (on_row && left_of_run_button && !in_compiler)
                .then(|| (rect.min.x, shape.galley.text().to_owned()))
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    parts.into_iter().map(|(_, text)| text).collect()
}

/// The colour the last frame painted the text run `text` in.
fn colour_of(w: &Window, text: &str) -> egui::Color32 {
    w.window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let colour = shape.galley.job.sections[0].format.color;
                Some(if colour == egui::Color32::PLACEHOLDER {
                    shape.fallback_color
                } else {
                    colour
                })
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text run of {text:?}"))
}

/// The heads of the log lines the last frame drew, `<Severity> - <source> - `.
fn drawn_heads(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut heads: Vec<String> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label)
        .filter_map(accesskit::Node::value)
        .filter(|text| {
            let severity = text.split(" - ").next().unwrap_or_default();
            ["Info", "Warning", "Error", "Fatal"].contains(&severity) && text.ends_with(" - ")
        })
        .map(str::to_owned)
        .collect();
    heads.sort();
    heads
}

/// The heads of `w.tool.lines`' lines at `severity` or worse, sorted: what the
/// log draws under the matching filter.
fn line_heads(w: &Window, severity: Severity) -> Vec<String> {
    let mut heads: Vec<String> = w
        .tool
        .lines
        .iter()
        .filter(|line| line.severity >= severity)
        .map(|line| line.head.clone())
        .collect();
    heads.sort();
    heads
}

/// The log's open chevron, on the row of its `Log` title.
fn log_chevron(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let title = labeled(nodes, "Log").bounds().expect("a label has bounds");
    nodes
        .iter()
        .find(|node| {
            node.label() == Some("▾")
                && node.bounds().is_some_and(|bounds| {
                    let middle = (bounds.y0 + bounds.y1) / 2.0;
                    title.y0 < middle && middle < title.y1
                })
        })
        .expect("the open log's chevron")
}

/// `co BadNote` (an Error on its Note, the kit Warnings it copies from `co
/// Spring`), `co Spring` (Warnings on its kits), `co Summer` (clean) and
/// `co Junk` (a folder holding nothing an old export holds: its read stops on
/// a finding) listed and read to the end.
fn four_exports(w: &mut Window) {
    bad_note_export(w);
    old_export(w, "co Spring");
    clean_old_export(w, "co Summer");
    let junk = w.root.join("old_exports").join("co Junk");
    fs::create_dir_all(&junk).unwrap();
    fs::write(junk.join("readme.txt"), b"x").unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(w);
    read_to_end(w);
}

#[test]
fn before_a_run_the_strip_counts_the_old_exports_by_what_their_read_found() {
    let mut w = open("strip_before_run", PesVersion::Pes21);
    four_exports(&mut w);
    let nodes = draw_empty(&mut w);
    // The premises the wrong versions need: `co BadNote` shows a Warning (so a
    // warnings count that ignores readiness fails), and `co Junk`'s label
    // carries an Error finding (so an errors count that takes the Messages row
    // fails).
    let bad = grid_row(&w, "co BadNote");
    assert!(
        cell_places(bad).any(|(_, cell)| cell.outline == Some(Outline::Warning)),
        "premise: co BadNote shows a Warning"
    );
    let junk = grid_row(&w, "co Junk");
    assert!(
        junk.label
            .messages
            .iter()
            .any(|message| message.severity >= Severity::Error),
        "premise: co Junk's label carries an Error finding"
    );
    assert_eq!(
        strip_parts(&w, &nodes).concat(),
        "4 old exports · 2 ready · 1 with errors · 1 cannot be read · 1 with warnings"
    );

    // A Save field that reads no team export leaves every row unread: the
    // counts all go, `old exports` stays.
    replace_save(&mut w, "");
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(strip_parts(&w, &nodes).concat(), "4 old exports");
}

#[test]
fn a_warning_on_an_export_s_label_alone_counts_in_with_warnings() {
    let mut w = open("strip_label_warning", PesVersion::Pes21);
    // A Full export with no kit: a Warning about no file, so no cell carries it.
    minimal_old_export(&w, "co Summer", "/co/");
    fs::remove_dir_all(w.root.join("old_exports/co Summer/Other")).unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let warned: Vec<_> = cell_places(grid_row(&w, "co Summer"))
        .filter(|(_, cell)| !cell.messages.is_empty())
        .map(|(place, _)| place)
        .collect();
    assert_eq!(
        warned,
        [export_grid::Place::Label],
        "premise: the label alone carries a finding"
    );
    assert_eq!(
        strip_parts(&w, &nodes).concat(),
        "1 old export · 1 ready · 1 with warnings"
    );
}

#[test]
fn after_a_run_the_strip_gives_its_line_then_the_counts_it_leaves_out_until_the_next_read() {
    let mut w = open("strip_after_run", PesVersion::Pes21);
    four_exports(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let parts = strip_parts(&w, &nodes);
    let [line, rest @ ..] = parts.as_slice() else {
        panic!("the run's line and the counts: {parts:?}");
    };
    assert!(
        line.starts_with("Upgrade finished in ") && line.ends_with(" · 2 written to exports"),
        "{line}"
    );
    assert_eq!(
        rest.concat(),
        " · 1 with errors · 1 cannot be read · 1 with warnings"
    );

    // The next read brings the whole count back.
    replace_save(&mut w, "");
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(strip_parts(&w, &nodes).concat(), "4 old exports");
}

// EU-GUI-15
#[test]
fn a_run_counts_the_exports_it_is_done_with_written_or_not() {
    let mut w = open("strip_run_count", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    // A row that is a message, and so in no run.
    fs::create_dir_all(w.root.join("old_exports/co Junk")).unwrap();
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.reads.ready(), [true, false, true], "premise");
    for (last, done) in [(None, 0), (Some(written()), 1), (Some(not_written()), 1)] {
        // A finding that is no verdict comes first, as one does in a real export.
        let events = [
            verdict(Code::LeftoverDropped),
            PipelineEvent::ExportProcessed { export_id: INPUT },
        ];
        let events = events.into_iter().chain(last);
        let events = events.map(|event| at_export(0, event)).collect();
        let keys = ["co Autumn", "co Summer"];
        let (release, _cancel) = scripted_run(&mut w, &keys, events, Vec::new());
        let nodes = draw_empty(&mut w);
        let live = strip_parts(&w, &nodes).concat();
        assert!(live.ends_with(&format!(" · {done} of 2 exports")), "{live}");
        let activity = w.tool.activity().expect("a run in flight");
        assert_eq!(activity.progress, Some((done, 2)));
        release.send(()).unwrap();
        tick_until_done(&mut w);
    }
}

// EU-GUI-15
#[test]
fn during_a_run_the_strip_shows_the_live_line_alone_and_the_shell_is_told_of_it() {
    let mut w = open("strip_during_run", PesVersion::Pes21);
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.activity(), None, "premise: no run yet");

    let before_the_run = Instant::now();
    let (release, _cancel) = scripted_run(&mut w, &["co Summer"], Vec::new(), Vec::new());
    assert!(
        w.tool.run_started >= before_the_run,
        "the run's time counts from its own start"
    );
    let nodes = draw_empty(&mut w);
    let parts = strip_parts(&w, &nodes);
    let [live] = parts.as_slice() else {
        panic!("one part: {parts:?}");
    };
    assert!(live.starts_with("Upgrading · "), "{live}");
    assert!(live.ends_with(" · 0 of 1 export"), "{live}");
    let activity = w.tool.activity().expect("a run in flight");
    assert_eq!(
        (activity.tool_label, activity.progress, activity.waiting),
        ("Export upgrader", Some((0, 1)), false),
        "the run counts its export and asks nothing"
    );

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(w.tool.activity(), None, "the run ended");
    // The export is clean, so no count is left to follow the run's line.
    let parts = strip_parts(&w, &nodes);
    let [line] = parts.as_slice() else {
        panic!("the run's line alone: {parts:?}");
    };
    assert!(line.starts_with("Upgrade finished in "), "{line}");
}

// EU-GUI-12
#[test]
fn the_strip_s_counts_filter_the_log_and_are_links_only_while_it_is_collapsed() {
    let mut w = open("strip_counts_filter_the_log", PesVersion::Pes21);
    four_exports(&mut w);
    let nodes = draw_empty(&mut w);

    // The log is open on All: the counts are in the strip's own colour.
    assert!(w.tool.log_panel.is_expanded(), "premise: the log is open");
    let all = drawn_heads(&nodes);
    assert!(
        all.iter().any(|head| head.starts_with("Warning - ")),
        "premise: a Warning line is drawn"
    );
    assert!(
        all.iter().any(|head| head.starts_with("Error - ")),
        "premise: an Error line is drawn"
    );
    let strip_colour = colour_of(&w, "4 old exports");
    for count in ["1 cannot be read", "1 with warnings"] {
        assert_eq!(colour_of(&w, count), strip_colour, "{count}, the log open");
    }

    // A click on `with errors` leaves the log open on its Error lines alone, and
    // one on `with warnings` on its Warning and Error lines.
    let nodes = click(&mut w, labeled(&nodes, "1 with errors"));
    assert_eq!(drawn_heads(&nodes), line_heads(&w, Severity::Error));
    let nodes = click(&mut w, labeled(&nodes, "1 with warnings"));
    assert_eq!(drawn_heads(&nodes), line_heads(&w, Severity::Warning));

    // Collapsed, the counts are in the link blue, and a click on `cannot be
    // read` opens the log on its Error lines.
    let nodes = click(&mut w, log_chevron(&nodes));
    assert!(!w.tool.log_panel.is_expanded(), "premise: collapsed");
    let link = w.window.ctx.global_style().visuals.hyperlink_color;
    assert_ne!(link, strip_colour, "premise: the two colours differ");
    for count in ["1 cannot be read", "1 with warnings"] {
        assert_eq!(colour_of(&w, count), link, "{count}, the log collapsed");
    }
    let nodes = click(&mut w, labeled(&nodes, "1 cannot be read"));
    assert_eq!(drawn_heads(&nodes), line_heads(&w, Severity::Error));
}

// The strip's panel does not resize: a member who brushes its top edge while reaching for
// the grid would otherwise grow it and move its buttons.
#[test]
fn the_strip_keeps_its_height_when_its_top_edge_is_dragged() {
    let mut w = open("strip_top_edge", PesVersion::Pes21);
    draw_empty(&mut w);
    let upgrade = widget_bounds(&mut w, "Upgrade");
    // The panel's top edge runs 5 points above the button's; a panel that resizes takes a
    // press up to 3 points from it.
    let edge = egui::pos2(640.0, upgrade.y0 as f32 - 4.0);
    let dragged = edge - egui::vec2(0.0, 60.0);
    draw(&mut w, press(edge));
    draw(&mut w, vec![egui::Event::PointerMoved(dragged)]);
    draw(&mut w, release(dragged));
    draw_empty(&mut w);
    assert_eq!(widget_bounds(&mut w, "Upgrade"), upgrade);
}

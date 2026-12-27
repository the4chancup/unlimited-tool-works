//! The cells' outcome tests: what the run did with each export, read off the
//! painted grid, never the rows or the outcome list.

use egui::accesskit;
use pes_version::PesVersion;
use studio_core::PipelineEvent;

use super::detail::{UNWRITTEN, count};
use super::{
    Window, at_export, bad_note_export, clean_old_export, click_cell, draw, draw_empty, fills_over,
    game_save, minimal_old_export, not_written, old_export, open, painted, press, read_to_end,
    reads, release, released_run, replace_save, scripted_run, strokes_over, tick_until_done,
    upgrade_to_end, verdict, written,
};
use crate::messages::{Code, INPUT};

/// The bounds of every non-TextRun node reading `text`, top to bottom.
fn text_rects(nodes: &[accesskit::Node], text: &str) -> Vec<accesskit::Rect> {
    let mut rects: Vec<_> = nodes
        .iter()
        .filter(|node| node.role() != accesskit::Role::TextRun && reads(node, text))
        .filter_map(|node| node.bounds())
        .collect();
    rects.sort_by(|a, b| {
        a.y0.partial_cmp(&b.y0)
            .unwrap()
            .then(a.x0.partial_cmp(&b.x0).unwrap())
    });
    rects
}

/// The bounds of the label nodes reading `text`: the grid label's 52-point
/// column, so a log line reading the same words does not count.
pub(super) fn label_rects(nodes: &[accesskit::Node], text: &str) -> Vec<accesskit::Rect> {
    text_rects(nodes, text)
        .into_iter()
        .filter(|rect| (rect.x1 - rect.x0 - 52.0).abs() <= 1.0)
        .collect()
}

/// The bounds of the cell reading `text` inside the row `row` labels.
fn cell_rect(nodes: &[accesskit::Node], row: accesskit::Rect, text: &str) -> accesskit::Rect {
    text_rects(nodes, text)
        .into_iter()
        .find(|rect| {
            let y = (rect.y0 + rect.y1) / 2.0;
            y >= row.y0 && y <= row.y1
        })
        .unwrap_or_else(|| panic!("no {text:?} cell in the row"))
}

/// Whether `point` lies on `edge`'s border, within the dash tolerance.
fn on_edge(point: egui::Pos2, edge: egui::Rect) -> bool {
    (point.x - edge.left()).abs() <= 0.75
        || (point.x - edge.right()).abs() <= 0.75
        || (point.y - edge.top()).abs() <= 0.75
        || (point.y - edge.bottom()).abs() <= 0.75
}

/// Whether `bounds`' cell is painted as `Blocked`: dashes in `colour` on its
/// shrunk edge, as `dashed_rect` draws them.
fn dashed_over(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
    colour: egui::Color32,
) -> bool {
    let rect = egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    );
    let edge = rect.shrink(0.5);
    let mut dashes = 0;
    for clipped in shapes {
        if let egui::Shape::LineSegment { points, stroke } = &clipped.shape
            && stroke.color == colour
            && points
                .iter()
                .all(|point| edge.expand(0.75).contains(*point))
            && points.iter().any(|point| on_edge(*point, edge))
        {
            dashes += 1;
        }
    }
    dashes >= 4
}

/// The palette and visual colours the outcomes paint with.
pub(super) fn colours(
    w: &Window,
) -> (
    egui::Color32,
    egui::Color32,
    egui::Color32,
    egui::Color32,
    egui::Color32,
) {
    let visuals = w.window.ctx.style_of(egui::Theme::Dark).visuals.clone();
    let palette = studio_core::theme::palette(&visuals);
    (
        palette.grid_done,
        palette.grid_full_ok,
        visuals.warn_fg_color,
        visuals.error_fg_color,
        palette.grid_blocked,
    )
}

// EU-GUI-15
#[test]
fn a_run_shows_an_export_s_outcome_at_that_export_s_end() {
    let mut w = open("outcome_own_end", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let name = || "co Autumn".to_owned();
    let refused = PipelineEvent::ExportRefused {
        name: name(),
        reason: "the output folder already exists".to_owned(),
    };
    let (done, full_ok, _, error, _) = colours(&w);
    for (end, outcome) in [(written(), done), (not_written(), error), (refused, error)] {
        // The first export's events alone, in the upgrade's order: the second is still being
        // read. A finding ends nothing, nor does `ExportProcessed`, which comes before the
        // folder is renamed.
        let events = [
            PipelineEvent::Output(format!("Upgrading {}", name())),
            PipelineEvent::ExportStarted {
                export_id: INPUT,
                display_name: name(),
            },
            verdict(Code::LeftoverDropped),
            PipelineEvent::ExportProcessed { export_id: INPUT },
            end.clone(),
        ];
        for (sent, colour) in [(events.len() - 1, full_ok), (events.len(), outcome)] {
            let own = events[..sent].iter().cloned();
            let own = own.map(|event| at_export(0, event)).collect();
            let keys = ["co Autumn", "co Summer"];
            let (release, _cancel) = scripted_run(&mut w, &keys, own, Vec::new());
            let nodes = draw_empty(&mut w);
            let labels = label_rects(&nodes, "/co/");
            assert_eq!(labels.len(), 2, "the two /co/ rows");
            assert!(
                fills_over(&w.window.shapes, labels[0], colour),
                "co Autumn's label after {sent} events, the last {end:?}"
            );
            assert!(
                fills_over(&w.window.shapes, labels[1], full_ok),
                "co Summer's label stays Ready after {sent} events, the last {end:?}"
            );
            release.send(()).unwrap();
            tick_until_done(&mut w);
        }
    }
}

// An export that changed after the window read it: the run's read of it stopped on a finding.
#[test]
fn an_export_with_no_verdict_shows_its_outcome_once_the_run_moves_past_it_or_ends() {
    let mut w = open("outcome_no_verdict", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let events = vec![
        at_export(0, PipelineEvent::ExportProcessed { export_id: INPUT }),
        at_export(1, PipelineEvent::Output("Upgrading co Summer".to_owned())),
    ];
    let keys = ["co Autumn", "co Summer"];
    let (release, _cancel) = scripted_run(&mut w, &keys, events, Vec::new());
    let nodes = draw_empty(&mut w);
    let (_, full_ok, _, error, _) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    let fills = |at: usize, colour| fills_over(&w.window.shapes, labels[at], colour);
    assert_eq!([fills(0, error), fills(1, full_ok)], [true, true]);
    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let label = label_rects(&nodes, "/co/")[1];
    assert!(fills_over(&w.window.shapes, label, error), "the last one");
}

// EU-GUI-03
#[test]
fn after_a_run_each_export_s_cells_show_what_the_run_did() {
    let mut w = open("outcome_run", PesVersion::Pes21);
    minimal_old_export(&w, "co - Autumn", "/co/");
    bad_note_export(&w);
    old_export(&w, "co Spring");
    // Without its leftover, no Warning stands on `co Summer`: the export
    // whose label turns plain Done.
    clean_old_export(&w, "co Summer");
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let (done, full_ok, warn, error, blocked) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 4, "the four /co/ rows");
    for label in &labels {
        assert!(
            fills_over(&w.window.shapes, *label, full_ok),
            "premise: a read label paints FullOk"
        );
    }
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 4);
    let autumn = labels[0];
    let bad = labels[1];
    let spring = labels[2];
    let summer = labels[3];
    let trg = label_rects(&nodes, "/trg/");
    assert_eq!(trg.len(), 1, "the /trg/ row");
    let trg = trg[0];

    assert!(
        fills_over(&w.window.shapes, summer, done),
        "co Summer's label paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, spring, warn),
        "co Spring's label paints DoneWithWarnings: its kits have no config"
    );
    let spring_slot = cell_rect(&nodes, spring, "05");
    assert!(
        fills_over(&w.window.shapes, spring_slot, done),
        "co Spring's slot cell paints Done"
    );
    let spring_kit = cell_rect(&nodes, spring, "K1");
    assert!(
        fills_over(&w.window.shapes, spring_kit, warn),
        "co Spring's kit cell, with no config, paints DoneWithWarnings"
    );
    // Its one Warning is on the left-out cell: the label turns
    // DoneWithWarnings, while the cell, whose files nothing writes, keeps the
    // read's fill and ring.
    assert!(
        fills_over(&w.window.shapes, autumn, warn),
        "co - Autumn's label paints DoneWithWarnings"
    );
    let left_out = cell_rect(&nodes, autumn, "1 out");
    assert!(
        fills_over(&w.window.shapes, left_out, full_ok),
        "co - Autumn's left-out cell keeps its read fill"
    );
    assert!(
        strokes_over(&w.window.shapes, left_out)
            .iter()
            .any(|stroke| stroke.color == warn),
        "co - Autumn's left-out cell keeps its warning ring"
    );
    let autumn_note = cell_rect(&nodes, autumn, "Note");
    assert!(
        fills_over(&w.window.shapes, autumn_note, done),
        "co - Autumn's Note cell paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, bad, error),
        "co BadNote's label paints DoneWithErrors"
    );
    let bad_note = cell_rect(&nodes, bad, "Note");
    assert!(
        fills_over(&w.window.shapes, bad_note, full_ok),
        "co BadNote's Note cell keeps its read fill"
    );
    assert!(
        strokes_over(&w.window.shapes, bad_note)
            .iter()
            .any(|stroke| stroke.color == error),
        "co BadNote's Note cell keeps its error ring"
    );
    let bad_slot = cell_rect(&nodes, bad, "05");
    assert!(
        dashed_over(&w.window.shapes, bad_slot, blocked),
        "co BadNote's slot cell is dashed Blocked"
    );
    assert!(
        !fills_over(&w.window.shapes, bad_slot, done)
            && !fills_over(&w.window.shapes, bad_slot, full_ok),
        "co BadNote's slot cell is neither Done nor FullOk"
    );
    let bad_left_out = cell_rect(&nodes, bad, "1 out");
    assert!(
        dashed_over(&w.window.shapes, bad_left_out, blocked),
        "co BadNote's left-out cell is dashed Blocked"
    );
    assert!(
        fills_over(&w.window.shapes, trg, full_ok),
        "trg Spring's label keeps its read fill"
    );
    assert!(
        !fills_over(&w.window.shapes, trg, done),
        "trg Spring's label is not Done"
    );

    // The window of a cell of the export not written: its state, then why.
    let at = egui::pos2(
        ((bad_slot.x0 + bad_slot.x1) / 2.0) as f32,
        ((bad_slot.y0 + bad_slot.y1) / 2.0) as f32,
    );
    draw(&mut w, press(at));
    draw(&mut w, release(at));
    draw_empty(&mut w);
    let texts = painted(&w);
    let state = texts.iter().rposition(|text| text == "Not written");
    let state = state.expect("the window's state line");
    let note = texts.iter().position(|text| text == UNWRITTEN);
    assert!(note.is_some_and(|note| note > state), "{texts:?}");
    assert!(
        texts
            .iter()
            .all(|text| !text.contains("this export is skipped")),
        "the note alone says it: {texts:?}"
    );
}

/// The window of the test `name` after its run has upgraded `co Spring` with
/// warnings, its row's label showing so.
fn spring_upgraded(name: &str) -> Window {
    let mut w = open(name, PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let (_, _, warn, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1, "the /co/ row");
    assert!(
        fills_over(&w.window.shapes, labels[0], warn),
        "premise: the run left the label DoneWithWarnings"
    );
    w
}

// EU-GUI-11
#[test]
fn the_label_of_an_export_upgraded_with_warnings_says_so() {
    let mut w = spring_upgraded("outcome_warnings_word");
    let nodes = click_cell(&mut w, "/co/");
    let said = count(&nodes, "Upgraded with warnings");
    assert_eq!(said, 2, "the legend's and the window's");
}

#[test]
fn a_new_run_shows_the_read_s_states_until_it_passes_an_export() {
    let mut w = spring_upgraded("outcome_new_run");
    let (_, full_ok, warn, ..) = colours(&w);
    let release_tx = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1);
    assert!(
        fills_over(&w.window.shapes, labels[0], full_ok),
        "a new run shows the read's FullOk again"
    );
    assert!(
        !fills_over(&w.window.shapes, labels[0], warn),
        "a new run does not keep the last run's DoneWithWarnings"
    );

    release_tx.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1);
    assert!(
        fills_over(&w.window.shapes, labels[0], full_ok),
        "the released run leaves the read's fill"
    );
}

#[test]
fn an_export_s_cells_keep_what_the_run_left_until_the_read_after_it_ends() {
    let mut w = open("outcome_kept", PesVersion::Pes21);
    minimal_old_export(&w, "co - Autumn", "/co/");
    bad_note_export(&w);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    replace_save(&mut w, "");
    // Only a tick polls the read, so it still runs in this frame.
    let nodes = draw_empty(&mut w);
    assert!(w.tool.reads.is_running(), "premise: the next read runs");

    let (_, full_ok, _, error, blocked) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    let [autumn, bad] = labels[..] else {
        panic!("two /co/ rows, not {labels:?}")
    };
    let shapes = &w.window.shapes;
    let slot = cell_rect(&nodes, bad, "05");
    assert!(dashed_over(shapes, slot, blocked), "Not written");
    let note = cell_rect(&nodes, bad, "Note");
    assert!(fills_over(shapes, note, full_ok), "the Error's cell");
    let rings = strokes_over(shapes, note);
    assert!(rings.iter().any(|ring| ring.color == error), "its ring");
    let left_out = cell_rect(&nodes, autumn, "1 out");
    assert!(fills_over(shapes, left_out, full_ok), "the left-out count");
}

#[test]
fn a_read_after_a_run_shows_its_own_states() {
    let mut w = spring_upgraded("outcome_read_after");
    let (_, _, warn, ..) = colours(&w);
    replace_save(&mut w, "");
    // A frame drawn while that read runs: only a tick polls it, so it is still running.
    let nodes = draw_empty(&mut w);
    assert!(
        w.tool.reads.is_running(),
        "premise: the read after the run runs"
    );
    let labels = label_rects(&nodes, "/co/");
    assert!(
        fills_over(&w.window.shapes, labels[0], warn),
        "the run's outcome stays while the read after it runs"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1, "the unread /co/ row");
    let extreme = w
        .window
        .ctx
        .style_of(egui::Theme::Dark)
        .visuals
        .extreme_bg_color;
    assert!(
        fills_over(&w.window.shapes, labels[0], extreme),
        "a read after the run shows the read's own Unchecked state"
    );
}

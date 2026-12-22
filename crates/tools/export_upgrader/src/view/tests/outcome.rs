//! The cells' outcome tests: what the run did with each export, read off the
//! painted grid, never the rows or the outcome list.

use egui::accesskit;
use pes_version::PesVersion;
use studio_core::PipelineEvent;

use super::detail::UNWRITTEN;
use super::{
    Window, at_export, bad_note_export, clean_old_export, draw, draw_empty, fills_over, game_save,
    minimal_old_export, old_export, open, painted, press, read_to_end, reads, release,
    released_run, replace_save, scripted_run, strokes_over, tick_until_done, upgrade_to_end,
    written,
};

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
fn a_run_shows_an_export_s_outcome_once_it_moves_past_it() {
    let mut w = open("outcome_passed", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let (release, _cancel) = scripted_run(
        &mut w,
        &["co Autumn", "co Summer"],
        vec![
            at_export(0, written()),
            at_export(1, PipelineEvent::Output("Upgrading co Summer".to_owned())),
        ],
        Vec::new(),
    );
    let nodes = draw_empty(&mut w);
    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 2, "the two /co/ rows");
    assert!(
        fills_over(&w.window.shapes, labels[0], done),
        "co Autumn, which the run has moved past, paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, labels[1], full_ok),
        "co Summer, which the run is upgrading, keeps the read's FullOk"
    );
    release.send(()).unwrap();
    tick_until_done(&mut w);
}

// A read that ends during a run (the PES version switched while it goes)
// takes the grid: the run's later events mark none of its rows.
#[test]
fn a_read_that_ends_during_a_run_keeps_its_rows_from_the_run_s_later_events() {
    let mut w = open("outcome_read_in_run", PesVersion::Pes21);
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    game_save(&w.documents, PesVersion::Pes20, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let (release, _cancel) = scripted_run(
        &mut w,
        &["co Summer"],
        Vec::new(),
        vec![at_export(0, written())],
    );
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes20;
    draw_empty(&mut w);
    assert!(
        w.tool.reads.is_running(),
        "premise: the switch started a read of the PES 20 save"
    );
    read_to_end(&mut w);
    assert!(
        w.tool.run.is_some(),
        "premise: the read ended during the run"
    );

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1, "the /co/ row");
    assert!(
        fills_over(&w.window.shapes, labels[0], full_ok),
        "the new read's row keeps its FullOk"
    );
    assert!(
        !fills_over(&w.window.shapes, labels[0], done),
        "the export the run wrote does not turn the new read's row Done"
    );
}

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

#[test]
fn a_new_run_shows_the_read_s_states_until_it_passes_an_export() {
    let mut w = open("outcome_new_run", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let nodes = draw_empty(&mut w);
    let (_, full_ok, warn, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 1, "the /co/ row");
    assert!(
        fills_over(&w.window.shapes, labels[0], warn),
        "premise: the run left the label DoneWithWarnings"
    );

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
fn a_read_after_a_run_shows_its_own_states() {
    let mut w = open("outcome_read_after", PesVersion::Pes21);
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

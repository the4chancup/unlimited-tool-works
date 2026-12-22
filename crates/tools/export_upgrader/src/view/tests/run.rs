//! The run's own checks: an Upgrade click the argument parser refuses
//! still reaches the log, and after a cancel the grid, the strip's line and
//! Switch to the Compiler show what the run wrote before it stopped.

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pes_version::PesVersion;
use studio_core::{PipelineEvent, Severity, ShellRequest};

use super::outcome::{colours, label_rects};
use super::{
    at_export, button, centre, clean_old_export, click, draw, draw_empty, fills_over, game_save,
    open, painted, press, read_to_end, release, released_run, replace_save, save_field,
    scripted_run, tick, tick_until_done, toggled, written,
};
use crate::messages::INPUT;
use crate::test_support::complete_old_with_a_face;

// EU-GUI-01
#[test]
fn an_upgrade_the_parser_refuses_is_an_error_line_in_the_log() {
    let mut w = open("run_parse_error", PesVersion::Pes21);
    // A referee export reads no save, so it stays ready whatever the Save
    // field holds and the member can click Upgrade.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old_with_a_face(&refs);
    draw_empty(&mut w);
    // `--savefile` followed by another flag: the parse fails before the
    // run starts, and the member reads why in the log.
    replace_save(&mut w, "--loose");
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(
        !upgrade.is_disabled(),
        "premise: the referee export is ready"
    );
    click(&mut w, upgrade);
    assert!(w.tool.run.is_none(), "the refused parse starts no run");
    // The log paints a line's head and its body apart.
    let texts = painted(&w);
    assert!(
        texts.iter().any(|text| text == "Error - ")
            && texts.iter().any(|text| text.contains("'--savefile")),
        "the log paints the parse error: {texts:?}"
    );
}

// EU-GUI-08
#[test]
fn cancel_stops_the_run_and_the_window_shows_what_it_wrote() {
    let mut w = open("run_cancel", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let (release, cancel) = scripted_run(
        &mut w,
        &["co Autumn", "co Summer"],
        vec![
            at_export(0, PipelineEvent::ExportProcessed { export_id: INPUT }),
            at_export(0, written()),
            at_export(1, PipelineEvent::Output("Upgrading co Summer".to_owned())),
        ],
        Vec::new(),
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Cancel").is_disabled(),
        "premise: Cancel is enabled while the run goes"
    );
    assert!(
        !nodes.iter().any(|node| node.label() == Some("Upgrade")),
        "premise: the run's button reads Cancel"
    );
    let cancel_button = button(&nodes, "Cancel");
    click(&mut w, cancel_button);
    assert!(w.tool.run.is_some(), "premise: the run has not ended");
    assert!(cancel.is_cancelled(), "the click reached the run's cancel");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Cancelled after ") && line.ends_with(" · 1 written to exports"),
        "{line}"
    );
    let last = w.tool.lines.last().expect("the log's last line");
    assert_eq!(last.severity, Severity::Warning);
    assert_eq!(last.body, "The run was cancelled");
    assert!(
        w.requests.try_recv().is_err(),
        "a cancelled run publishes no notice"
    );

    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 2, "the two co exports' labels");
    assert!(
        fills_over(&w.window.shapes, labels[0], done),
        "co Autumn's label paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, labels[1], full_ok),
        "co Summer's label keeps the read's FullOk"
    );
    assert!(
        toggled(button(&nodes, "Switch to the Compiler")),
        "one export written gives Switch to the Compiler the accent"
    );
}

// EU-GUI-08
#[test]
fn a_cancel_after_the_first_export_gives_it_its_outcome() {
    let mut w = open("run_cancel_passed", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    // The events end with the first export's, in the upgrade's order (its
    // ExportProcessed, then its verdict): no event of the second has passed
    // it, so only the cancel's own pass can give the first export its outcome.
    let (release, cancel) = scripted_run(
        &mut w,
        &["co Autumn", "co Summer"],
        vec![
            at_export(0, PipelineEvent::ExportProcessed { export_id: INPUT }),
            at_export(0, written()),
        ],
        Vec::new(),
    );
    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    assert!(w.tool.run.is_some(), "premise: the run has not ended");
    assert!(cancel.is_cancelled(), "the click reached the run's cancel");

    release.send(()).unwrap();
    tick_until_done(&mut w);

    let nodes = draw_empty(&mut w);
    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 2, "the two co exports' labels");
    assert!(
        fills_over(&w.window.shapes, labels[0], done),
        "co Autumn's label paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, labels[1], full_ok),
        "co Summer's label keeps the read's FullOk"
    );
}

// EU-GUI-08
#[test]
fn a_cancelled_run_that_wrote_nothing_gives_switch_no_accent() {
    let mut w = open("run_cancel_unwritten", PesVersion::Pes21);
    let (release, cancel) = scripted_run(&mut w, &[], vec![], vec![]);

    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    assert!(cancel.is_cancelled(), "the click reached the run's cancel");

    release.send(()).unwrap();
    tick_until_done(&mut w);

    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Cancelled after ") && line.ends_with(" · 0 written to exports"),
        "{line}"
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !toggled(button(&nodes, "Switch to the Compiler")),
        "nothing written gives Switch to the Compiler no accent"
    );
}

// EU-GUI-08
#[test]
fn a_cancel_the_run_never_checked_ends_as_a_finished_run() {
    let mut w = open("run_cancel_unchecked", PesVersion::Pes21);
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release = released_run(&mut w);

    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    release.send(()).unwrap();
    tick_until_done(&mut w);

    draw_empty(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Upgrade finished in "),
        "a cancel past the last check ends as usual: {line}"
    );
    assert!(
        !w.tool
            .lines
            .iter()
            .any(|line| line.body == "The run was cancelled"),
        "the log has no cancelled line"
    );
    let notice = w
        .requests
        .try_recv()
        .expect("a finished run's notice was sent");
    assert!(
        matches!(notice, ShellRequest::Notify(_)),
        "the finished run's notice: {notice:?}"
    );
}

// EU-GUI-08
#[test]
fn a_press_on_cancel_released_after_the_run_ends_starts_nothing() {
    let mut w = open("run_cancel_release", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release_run = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    let at = centre(button(&nodes, "Cancel"));
    draw(&mut w, press(at));
    // The run ends while the press is held: the release lands on the button
    // as it then reads, Upgrade.
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(
        !upgrade.is_disabled(),
        "premise: the button reads Upgrade, enabled"
    );
    draw(&mut w, release(at));
    assert!(w.tool.run.is_none(), "the release started a run");
}

// EU-GUI-15
#[test]
fn a_run_asks_for_a_frame_at_each_second_of_its_time() {
    let mut w = open("run_clock", PesVersion::Pes21);
    let asked: Arc<Mutex<Vec<Duration>>> = Arc::default();
    w.ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
    tick(&mut w);
    assert!(asked.lock().unwrap().is_empty(), "idle");

    // The tick alone: with another tool in view, this one is not drawn.
    let release_run = released_run(&mut w);
    w.tool.run_started -= Duration::from_millis(400);
    let before = w.tool.run_started.elapsed();
    tick(&mut w);
    let after = w.tool.run_started.elapsed();
    let delays = asked.lock().unwrap().clone();
    let [delay] = delays[..] else {
        panic!("one frame asked for: {delays:?}")
    };
    // The tick read the time somewhere between the two, so the frame falls between these.
    let last_second = Duration::from_secs((after + delay).as_secs());
    assert!(
        before + delay <= last_second,
        "no whole second from {:?} to {:?}",
        before + delay,
        after + delay
    );
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
}

// EU-GUI-16
#[test]
fn a_version_selected_during_a_run_waits_for_its_end() {
    let mut w = open("run_version_change", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    let pes21 = game_save(&w.documents, PesVersion::Pes21, None);
    let pes20 = game_save(&w.documents, PesVersion::Pes20, None);
    let shown = |nodes: &[egui::accesskit::Node]| save_field(nodes).value().unwrap().to_owned();
    draw_empty(&mut w);
    read_to_end(&mut w);

    let release_run = released_run(&mut w);
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes20;
    let nodes = draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "a read beside the run");
    assert_eq!(shown(&nodes), pes21.display().to_string(), "the run's save");

    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), pes20.display().to_string());
    assert!(w.tool.reads.is_running(), "read again with the new save");
}

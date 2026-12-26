//! The window's close during a run: the prompt a run in flight raises, the
//! close the tool asks for once the run has ended, the silent wait for a
//! cancelled run, and the prompt an unanswered run's end closes. A run is
//! `released_run`'s or `scripted_run`'s, released by the sender it returns, so a
//! cancelled test run still ends only when released.

use crossbeam_channel::Receiver;
use egui::accesskit;
use pes_version::PesVersion;
use studio_core::widgets::RunClose;
use studio_core::{ShellRequest, StudioTool};

use super::{
    Window, button, click, draw, draw_empty, open, reads, released_run, scripted_run, tick,
    tick_until_done,
};

/// The nodes of `w`'s view after `count` empty frames: a fresh modal's first
/// is a sizing pass, so a dialog's widgets show from a later one.
fn frames(w: &mut Window, count: usize) -> Vec<accesskit::Node> {
    let mut nodes = Vec::new();
    for _ in 0..count {
        nodes = draw_empty(w);
    }
    nodes
}

/// How many label nodes read the prompt's title: a label's text rows have
/// nodes of their own carrying its value, so the title's label is told apart
/// by its role.
fn prompt_titles(nodes: &[accesskit::Node]) -> usize {
    nodes
        .iter()
        .filter(|node| {
            reads(node, "An upgrade is running") && node.role() == accesskit::Role::Label
        })
        .count()
}

/// How many `ShellRequest::Close` `requests` received so far, draining them.
fn close_requests(requests: &Receiver<ShellRequest>) -> usize {
    requests
        .try_iter()
        .filter(|request| *request == ShellRequest::Close)
        .count()
}

// EU-GUI-08
#[test]
fn a_run_holds_the_close_with_its_prompt() {
    let mut w = open("close_hold", PesVersion::Pes21);
    assert!(
        !StudioTool::holds_close(&w.tool),
        "no run in flight would hold nothing"
    );
    assert!(
        !StudioTool::hold_close(&mut w.tool),
        "no run in flight holds nothing"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 0, "no prompt with no run in flight");

    let release = released_run(&mut w);
    assert!(
        StudioTool::holds_close(&w.tool),
        "a run in flight would hold a close"
    );
    assert_eq!(
        w.tool.run_close,
        RunClose::Unasked,
        "asking that opens no prompt"
    );
    assert!(
        StudioTool::hold_close(&mut w.tool),
        "premise: a run in flight holds the close"
    );
    assert!(
        StudioTool::hold_close(&mut w.tool),
        "a second ask while the prompt is open still holds"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "one prompt, its title");
    button(&nodes, "Cancel and close");
    button(&nodes, "Keep upgrading");
    assert_eq!(
        close_requests(&w.requests),
        0,
        "the prompt asks nothing of the shell"
    );

    release.send(()).unwrap();
    tick_until_done(&mut w);
}

// EU-GUI-08
#[test]
fn keep_upgrading_closes_the_prompt_and_the_run_ends_as_it_would_have() {
    let mut w = open("close_keep", PesVersion::Pes21);
    let release = released_run(&mut w);
    StudioTool::hold_close(&mut w.tool);
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "premise: the prompt is up");

    let nodes = click(&mut w, button(&nodes, "Keep upgrading"));
    assert_eq!(prompt_titles(&nodes), 0, "the prompt is gone");
    assert!(
        !w.tool.cancel.is_cancelled(),
        "Keep upgrading cancelled nothing"
    );

    assert!(
        StudioTool::hold_close(&mut w.tool),
        "the next close ask holds again"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "the prompt is asked again");

    let escape = |pressed| egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    draw(&mut w, vec![escape(true)]);
    let nodes = draw(&mut w, vec![escape(false)]);
    assert_eq!(prompt_titles(&nodes), 0, "Escape closed the prompt");
    assert!(!w.tool.cancel.is_cancelled(), "Escape cancelled nothing");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Upgrade finished in "),
        "the run ended as it would have: {line}"
    );
    assert_eq!(close_requests(&w.requests), 0, "no close was ever asked");
}

// EU-GUI-08
#[test]
fn cancel_and_close_cancels_the_run_and_asks_the_close_once_it_ends() {
    let mut w = open("close_cancel", PesVersion::Pes21);
    let (release, _) = scripted_run(&mut w, &[], vec![], vec![]);
    assert!(
        StudioTool::hold_close(&mut w.tool),
        "premise: the run holds the close"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "premise: the prompt is up");

    let nodes = click(&mut w, button(&nodes, "Cancel and close"));
    assert!(w.tool.cancel.is_cancelled(), "the click cancelled the run");
    assert_eq!(prompt_titles(&nodes), 0, "the prompt closed on the answer");
    assert_eq!(
        close_requests(&w.requests),
        0,
        "no close request at the click"
    );

    assert!(StudioTool::hold_close(&mut w.tool), "the close still holds");
    let nodes = frames(&mut w, 3);
    assert_eq!(
        prompt_titles(&nodes),
        0,
        "a close already chosen is not asked again"
    );

    tick(&mut w);
    tick(&mut w);
    assert!(w.tool.run.is_some(), "premise: the run has not ended");
    assert_eq!(close_requests(&w.requests), 0, "nor while the run ends");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    assert_eq!(
        close_requests(&w.requests),
        1,
        "the run's end asked the shell to close, once"
    );
    let last = w.tool.lines.last().expect("the log's last line");
    assert_eq!(last.body, "The run was cancelled");

    // A second run is not cancelled by the first's Cancel, and its end asks nothing
    // more: the remembered close was used once.
    let release_second = released_run(&mut w);
    assert!(!w.tool.cancel.is_cancelled(), "the second run's own Cancel");
    release_second.send(()).unwrap();
    tick_until_done(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(line.starts_with("Upgrade finished in "), "{line}");
    assert_eq!(close_requests(&w.requests), 0, "no second close request");
}

// EU-GUI-08
#[test]
fn cancel_and_close_after_the_run_s_last_check_still_closes_once_it_ends() {
    let mut w = open("close_late_cancel", PesVersion::Pes21);
    let release = released_run(&mut w);
    assert!(
        StudioTool::hold_close(&mut w.tool),
        "premise: the run holds the close"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "premise: the prompt is up");

    let nodes = click(&mut w, button(&nodes, "Cancel and close"));
    assert_eq!(prompt_titles(&nodes), 0, "the prompt closed on the answer");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Upgrade finished in "),
        "premise: the run ended as a finished one, not cancelled: {line}"
    );
    assert_eq!(
        close_requests(&w.requests),
        1,
        "the run's end asked the shell to close, once"
    );
}

// EU-GUI-08
#[test]
fn a_close_after_cancel_waits_for_the_run_s_end_asking_nothing() {
    let mut w = open("close_after_cancel", PesVersion::Pes21);
    let release = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    assert!(w.tool.cancel.is_cancelled(), "premise: Cancel was clicked");

    assert!(
        StudioTool::hold_close(&mut w.tool),
        "the run still holds the close"
    );
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 0, "no prompt: nothing left to keep");
    tick(&mut w);
    assert_eq!(
        close_requests(&w.requests),
        0,
        "nothing asked while it runs"
    );

    release.send(()).unwrap();
    tick_until_done(&mut w);
    assert_eq!(
        close_requests(&w.requests),
        1,
        "the run's end asked the shell to close, once"
    );
}

// EU-GUI-08
#[test]
fn a_run_alone_draws_no_close_prompt() {
    let mut w = open("close_unasked", PesVersion::Pes21);
    let release = released_run(&mut w);
    let nodes = frames(&mut w, 3);
    assert!(w.tool.run.is_some(), "premise: the run is in flight");
    assert_eq!(
        prompt_titles(&nodes),
        0,
        "a run in flight alone draws no prompt: the shell's close ask raises it"
    );

    release.send(()).unwrap();
    tick_until_done(&mut w);
}

// EU-GUI-08
#[test]
fn a_run_ending_with_the_prompt_unanswered_closes_it_and_asks_nothing() {
    let mut w = open("close_unanswered", PesVersion::Pes21);
    let release = released_run(&mut w);
    StudioTool::hold_close(&mut w.tool);
    let nodes = frames(&mut w, 3);
    assert_eq!(prompt_titles(&nodes), 1, "premise: the prompt is up");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(prompt_titles(&nodes), 0, "the prompt closed with the run");
    assert!(
        !nodes.iter().any(|node| reads(node, "Keep upgrading")),
        "no Keep upgrading button"
    );
    assert_eq!(close_requests(&w.requests), 0, "the window stays");
    assert!(
        !StudioTool::hold_close(&mut w.tool),
        "no run in flight holds nothing"
    );

    let release_second = released_run(&mut w);
    let nodes = frames(&mut w, 3);
    assert!(w.tool.run.is_some(), "premise: a second run goes");
    assert_eq!(prompt_titles(&nodes), 0, "the prompt does not come back");
    release_second.send(()).unwrap();
    tick_until_done(&mut w);
}

//! The window's close during a run: the prompt a compile in flight raises, the
//! close the tool asks for once the run has ended, and the silent wait for a run
//! that cannot be kept. A run is held with `RunLog::in_flight`/`in_flight_dpfl` and
//! released by sending on its channel, its cancel handle unread by the run, so a
//! cancelled test run still ends only when released.

use super::*;
use crate::testing::tool_context_with_requests;

/// The nodes of `tool`'s view after `frames` empty frames: a fresh modal's first
/// is a sizing pass, so a dialog's widgets show from a later one.
fn view_nodes(
    tool: &mut Tool,
    ctx: &ToolContext,
    window: &mut Headless,
    frames: usize,
) -> Vec<accesskit::Node> {
    let mut nodes = Vec::new();
    for _ in 0..frames {
        nodes = window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1;
    }
    nodes
}

/// How many `ShellRequest::Close` `requests` received so far, draining them.
fn close_requests(requests: &Receiver<ShellRequest>) -> usize {
    requests
        .try_iter()
        .filter(|request| *request == ShellRequest::Close)
        .count()
}

/// Whether the prompt's title shows in `nodes`.
fn prompt_drawn(nodes: &[accesskit::Node]) -> bool {
    shows_text(nodes, "A compile is running")
}

// TC-GUI-23
#[test]
fn no_run_in_flight_holds_no_close_and_draws_no_prompt() {
    let temp = crate::testing::scratch("view_close_idle");
    let (ctx, _requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    assert!(!tool.holds_close(), "no run in flight would hold nothing");
    assert!(!tool.hold_close(), "no run in flight holds nothing");
    let mut window = Headless::new();
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(!prompt_drawn(&nodes), "no prompt with no run in flight");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-23
#[test]
fn a_compile_in_flight_holds_the_close_with_its_prompt() {
    let temp = crate::testing::scratch("view_close_compile");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    assert!(tool.holds_close(), "a compile in flight would hold a close");
    let mut window = Headless::new();
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(!prompt_drawn(&nodes), "no prompt until a close is asked");
    assert!(
        tool.hold_close(),
        "premise: a compile in flight holds the close"
    );
    // A second ask while the prompt is open keeps the one prompt.
    assert!(tool.hold_close(), "and still holds");
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    let titles = nodes
        .iter()
        .filter(|node| {
            node.role() == accesskit::Role::Label && node.value() == Some("A compile is running")
        })
        .count();
    assert_eq!(titles, 1, "one prompt, its title");
    assert!(labeled(&nodes, "Cancel and close"));
    assert!(labeled(&nodes, "Keep compiling"));
    assert!(
        !asked_to_close(&requests),
        "the prompt asks nothing of the shell"
    );
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

// TC-GUI-23
#[test]
fn keep_compiling_closes_the_prompt_and_the_run_ends_as_it_would_have() {
    let temp = crate::testing::scratch("view_close_keep");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    tool.hold_close();
    let mut window = Headless::new();
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(prompt_drawn(&nodes), "premise: the prompt is up");
    let nodes = click_labeled(&mut window, &nodes, "Keep compiling", &mut tool, &ctx);
    assert!(!prompt_drawn(&nodes), "the prompt is gone");
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0")
    );
    assert!(
        !tool.run_log.cancelled(),
        "Keep compiling cancelled nothing"
    );
    assert!(!asked_to_close(&requests), "no close was ever asked");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-23
#[test]
fn cancel_and_close_cancels_the_compile_and_asks_the_close_once_the_run_ends() {
    let temp = crate::testing::scratch("view_close_cancel");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    tool.hold_close();
    let mut window = Headless::new();
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    let nodes = click_labeled(&mut window, &nodes, "Cancel and close", &mut tool, &ctx);
    assert!(tool.run_log.cancelled(), "the click cancelled the compile");
    assert!(!prompt_drawn(&nodes), "the prompt closed on the answer");
    assert!(!asked_to_close(&requests), "no close request at the click");
    assert!(tool.hold_close(), "a second close is held too");
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(!prompt_drawn(&nodes), "and not asked again");
    tool.tick(&ctx);
    tool.tick(&ctx);
    assert!(!asked_to_close(&requests), "nor while the run ends");
    // The sender gone ends the run with exit code 1: the close needs no success.
    drop(release_run);
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert_eq!(
        close_requests(&requests),
        1,
        "the tick that saw the run end asked the shell to close, once"
    );
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 1"),
        "the run's last line is in the log first"
    );
    finish_check(&mut tool, &ctx);

    // A second run's end asks nothing more: the remembered close was used once.
    let (release_second, until_second) = unbounded();
    tool.run_log = RunLog::in_flight(until_second);
    release_second.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert_eq!(close_requests(&requests), 0, "no second close request");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-23
#[test]
fn a_run_that_cannot_be_kept_holds_the_close_asking_nothing() {
    type InFlight = fn(Receiver<()>) -> RunLog;
    // The upgrade has no Cancel; the compile's is clicked before the close.
    for (run, in_flight, cancelled) in [
        ("upgrade", RunLog::in_flight_dpfl as InFlight, false),
        ("cancelled compile", RunLog::in_flight, true),
    ] {
        let temp = crate::testing::scratch("view_close_not_kept");
        let (ctx, requests) = tool_context_with_requests(temp.path(), "");
        let mut tool = Tool::new();
        let (release_run, until) = unbounded();
        tool.run_log = in_flight(until);
        let mut window = Headless::new();
        if cancelled {
            let nodes = view_nodes(&mut tool, &ctx, &mut window, 1);
            click_labeled(&mut window, &nodes, "Cancel", &mut tool, &ctx);
            assert!(tool.run_log.cancelled(), "premise: Cancel was clicked");
        }
        assert!(tool.holds_close(), "{run}: it would hold a close");
        assert!(tool.hold_close(), "{run}: it holds the close");
        let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
        assert!(
            !prompt_drawn(&nodes) && !labeled(&nodes, "Cancel and close"),
            "{run}: no prompt"
        );
        tool.tick(&ctx);
        assert!(
            !asked_to_close(&requests),
            "{run}: nothing asked while it runs"
        );
        release_run.send(()).unwrap();
        poll_until_done(|| {
            tool.tick(&ctx);
            tool.run_log.is_running()
        });
        assert_eq!(
            close_requests(&requests),
            1,
            "{run}: its end asks the shell to close, once"
        );
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-23
#[test]
fn a_run_ending_with_the_prompt_unanswered_closes_it_and_asks_nothing() {
    let temp = crate::testing::scratch("view_close_unanswered");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    tool.hold_close();
    let mut window = Headless::new();
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(prompt_drawn(&nodes), "premise: the prompt is up");
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 1);
    assert!(
        !prompt_drawn(&nodes) && !labeled(&nodes, "Keep compiling"),
        "the prompt closed with the run"
    );
    assert!(!asked_to_close(&requests), "the window stays");

    let (release_second, until_second) = unbounded();
    tool.run_log = RunLog::in_flight(until_second);
    let nodes = view_nodes(&mut tool, &ctx, &mut window, 3);
    assert!(tool.run_log.is_running(), "premise: a second run goes");
    assert!(!prompt_drawn(&nodes), "the prompt does not come back");
    release_second.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}

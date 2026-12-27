use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::{TryRecvError, bounded, unbounded};
use eframe::App;
use pes_version::PesVersion;

use super::test_harness::*;
use super::*;
use crate::settings::Settings;
use crate::shell::sidebar::SETTINGS_LABEL;
use crate::status::{Notice, NoticeKind};

mod version;

/// A hang bound on a worker's reply, never a speed bound: a passing
/// wait returns as soon as the reply lands, and a tighter one fails a
/// starved worker.
const GUARD: Duration = Duration::from_secs(120);

/// `apply_requests` outside a frame: a default egui context.
fn apply_requests(app: &mut StudioApp) {
    app.apply_requests(&egui::Context::default());
}

#[test]
fn the_version_label_carries_the_release_stage_and_the_debug_mark() {
    assert_eq!(version_label_of("0.0.1", false), "v0.0.1 pre-alpha");
    assert_eq!(version_label_of("0.0.12", false), "v0.0.12 pre-alpha");
    assert_eq!(version_label_of("0.1.0", false), "v0.1.0 alpha");
    assert_eq!(version_label_of("0.12.3", false), "v0.12.3 alpha");
    assert_eq!(version_label_of("1.0.0", false), "v1.0.0");
    assert_eq!(version_label_of("2.3.4", false), "v2.3.4");
    assert_eq!(version_label_of("4294967296.0.0", false), "v4294967296.0.0");
    assert_eq!(version_label_of("0.0.1", true), "v0.0.1 pre-alpha (debug)");
}

// The pane's width at the default window: 1280 less the rail's 56. The
// draft (`docs/prototypes/index.html`, the comment starting "A tool view's
// width at the default window") takes the centre's two 8-point margins
// off too for the view's 1208; the pane is the width before them, which a
// tool's view (`save_editor`) subtracts its own margins from.
#[test]
fn the_default_pane_width_is_the_default_window_less_the_rail() {
    assert_eq!(DEFAULT_PANE_WIDTH, 1224.0);
}

#[test]
fn a_switch_request_makes_the_named_tool_active() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    assert_eq!(app.active, 0);
    ctx.switch_to_tool("b");
    apply_requests(&mut app);
    assert_eq!(app.active, 1);
}

#[test]
fn a_switch_to_an_unknown_tool_changes_nothing() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    ctx.switch_to_tool("b");
    ctx.switch_to_tool("zz");
    apply_requests(&mut app);
    assert_eq!(app.active, 1);
}

#[test]
fn a_file_opened_in_a_tool_shows_that_tool_and_reaches_it_alone() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    assert_eq!(app.active, 0, "premise: the first tool is shown");
    ctx.open_in_tool("b", Path::new("out/patch.toml"));
    apply_requests(&mut app);
    assert_eq!(app.active, 1);
    assert_eq!(calls[1].opened(), [PathBuf::from("out/patch.toml")]);

    // The tool already shown gets the next file too, and an unknown one gets none.
    ctx.open_in_tool("b", Path::new("out/second.toml"));
    ctx.open_in_tool("zz", Path::new("out/third.toml"));
    apply_requests(&mut app);
    assert_eq!(app.active, 1);
    assert_eq!(
        calls[1].opened(),
        ["out/patch.toml", "out/second.toml"].map(PathBuf::from)
    );
    assert!(calls[0].opened().is_empty());
}

/// A shell over `a` and `b`, the second marked CLI-only, with `data_dir` under `dir`.
fn shell_with_b_cli_only(dir: &Path) -> Shell {
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    shell_in(
        test_settings(dir),
        vec![a, b],
        &[],
        &["b"],
        crate::tool::AppPaths {
            exe_dir: "exe".into(),
            data_dir: Some(dir.to_path_buf()),
        },
        None,
        vec![calls_a, calls_b],
    )
}

// ST-SIDE-12
#[test]
fn a_file_for_a_cli_only_tool_reaches_no_tool() {
    let dir = TestDir::new("shell_file_cli_only");
    let Shell {
        mut app,
        ctx,
        calls,
        ..
    } = shell_with_b_cli_only(dir.path());
    ctx.open_in_tool("b", Path::new("out/patch.toml"));
    apply_requests(&mut app);
    assert_eq!(app.active, 0, "the tool on screen stays");
    assert!(calls[1].opened().is_empty(), "B gets no file");
    assert!(calls[0].opened().is_empty(), "nor does A in its place");
}

#[test]
fn notices_and_settings_changes_are_drained() {
    let Shell {
        mut app, ctx, _dir, ..
    } = shell();
    ctx.notify(Notice {
        text: "hello".to_owned(),
        kind: NoticeKind::Info,
        action: None,
    });
    ctx.set_tool_settings("a", toml::Table::new());
    apply_requests(&mut app);
    assert_eq!(app.requests.try_recv(), Err(TryRecvError::Empty));
    assert_eq!(app.active, 0);
}

#[test]
fn logic_ticks_every_tool_then_applies_the_queued_requests() {
    let Shell {
        mut app,
        ctx,
        calls,
        _dir,
        ..
    } = shell();
    ctx.switch_to_tool("b");
    // eframe's own constructor of a `Frame` for testing an `App` without a window.
    app.logic(
        &egui::Context::default(),
        &mut eframe::Frame::_new_kittest(),
    );
    assert_eq!((calls[0].ticks(), calls[1].ticks()), (1, 1));
    assert_eq!(app.active, 1);
}

// ST-RUN-02
#[test]
fn the_gui_reopens_on_the_tool_active_when_it_closed_on() {
    let dir = test_dir("sidebar_last_tool");
    let egui_ctx = test_context();

    {
        let (a, calls_a) = stub("a", "A", None);
        let (b, calls_b) = stub("b", "B", None);
        let Shell { mut app, .. } = shell_with(
            test_settings(&dir),
            vec![a, b],
            &[],
            Some(dir.clone()),
            vec![calls_a, calls_b],
        );
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "B"));
        assert_eq!(app.active, 1);
        frame(&egui_ctx, &mut app, Vec::new(), true);
    }

    let written = Settings::load(&dir.join(crate::settings::SETTINGS_FILE_NAME)).unwrap();
    assert_eq!(
        written.common.last_tool.as_deref(),
        Some("b"),
        "the switch wrote last_tool"
    );

    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    let Shell { mut app, calls, .. } = shell_with(
        written,
        vec![a, b],
        &[],
        Some(dir.clone()),
        vec![calls_a, calls_b],
    );
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(app.active, 1, "the GUI reopens on the second tool");
    assert_eq!(calls[1].views(), 1);
}

// ST-RUN-03
#[test]
fn a_gui_launch_opens_on_its_tool_whatever_last_tool_names() {
    let dir = TestDir::new("shell_opened_on_tool");
    let mut settings = test_settings(dir.path());
    settings.common.last_tool = Some("a".to_owned());
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    let Shell { app, calls, .. } = shell_with(
        settings,
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    let mut app = app.with_active_tool(Some("b"));
    frame(&test_context(), &mut app, Vec::new(), true);
    assert_eq!(app.active, 1);
    assert_eq!(
        (calls[0].views(), calls[1].views()),
        (0, 1),
        "the first frame draws the named tool's view alone"
    );
}

// The context's per-version exe checks re-list on the window's regained
// focus, the sidebar's own rule: a folder that gains its exe between two
// asks reads Found only after the focused frame. A focused frame comes
// first, so the flag the drop reads has already been set once: a version
// that sets it on focus and never clears it keeps the stale check.
#[test]
fn the_contexts_exe_checks_are_dropped_on_the_windows_regained_focus() {
    let egui_ctx = test_context();
    let dir = TestDir::new("shell_exe_focus");
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = Settings::default();
    settings.common.pes_version = PesVersion::Pes21;
    settings.common.pes_folder_path = dir.path().display().to_string();
    let Shell { mut app, ctx, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(
        ctx.pes_exe_check_for(PesVersion::Pes21),
        crate::ExeCheck::NoExe,
        "an empty folder"
    );
    fs::write(dir.path().join("PES2021.exe"), b"").unwrap();
    frame(&egui_ctx, &mut app, Vec::new(), false);
    assert_eq!(
        ctx.pes_exe_check_for(PesVersion::Pes21),
        crate::ExeCheck::NoExe,
        "cached: an unfocused frame does not re-list"
    );
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(
        ctx.pes_exe_check_for(PesVersion::Pes21),
        crate::ExeCheck::Found,
        "the regained focus re-lists"
    );
    fs::remove_file(dir.path().join("PES2021.exe")).unwrap();
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(
        ctx.pes_exe_check_for(PesVersion::Pes21),
        crate::ExeCheck::Found,
        "a focused frame that regained nothing does not re-list"
    );
}

/// A shell over `a`, `b`, `c` with `data_dir` under `dir`: the close scenarios need
/// the first-run dialog out of the way, or it would hide the prompts' views.
fn close_shell(dir: &std::path::Path) -> Shell {
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    let (c, calls_c) = stub("c", "C", None);
    shell_with(
        test_settings(dir),
        vec![a, b, c],
        &[],
        Some(dir.to_path_buf()),
        vec![calls_a, calls_b, calls_c],
    )
}

/// A Ctrl+Q key press: the shell's close key, Ctrl alone.
fn ctrl_q() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Q,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::CTRL,
    }
}

// ST-RUN-05
#[test]
fn ctrl_q_requests_the_close_as_the_close_button_does() {
    let dir = TestDir::new("close_ctrl_q");
    let egui_ctx = test_context();
    let Shell { mut app, calls, .. } = close_shell(dir.path());
    *calls[0].unsaved.lock().unwrap() = true;
    app.set_active(2);

    // Ctrl+Q sends the window's close command; the close event it
    // becomes then takes the button's own path: the first tool that
    // reports work holds it, its prompt the active view.
    let out = frame(&egui_ctx, &mut app, vec![ctrl_q()], true);
    assert!(
        out.commands.contains(&egui::ViewportCommand::Close),
        "Ctrl+Q requests the window's close"
    );
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.active, 0, "A's prompt is the active view");
    entry(&out.nodes, "Discard");
    entry(&out.nodes, "Cancel");

    click(&egui_ctx, &mut app, entry(&out.nodes, "Cancel"));
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        !out.commands.contains(&egui::ViewportCommand::Close),
        "the cancelled prompt sends no close"
    );

    // The same while a text field holds the keyboard: the settings
    // menu's Threads box focused, Ctrl+Q still asks for the close.
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(has_text(&nodes, "Threads"), "the settings menu is open");
    click(
        &egui_ctx,
        &mut app,
        widget_on_row(&nodes, "Threads", egui::accesskit::Role::SpinButton),
    );
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        egui_ctx.egui_wants_keyboard_input(),
        "premise: the Threads box holds the keyboard"
    );
    let out = frame(&egui_ctx, &mut app, vec![ctrl_q()], true);
    assert!(
        out.commands.contains(&egui::ViewportCommand::Close),
        "Ctrl+Q asks for the close with a field holding the keyboard"
    );
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.active, 0, "A's prompt is the active view");
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(
        !has_text(&nodes, "Threads"),
        "the settings menu is gone once the close is held"
    );
}

// ST-RUN-05, ST-RUN-15
#[test]
fn a_close_is_held_by_the_first_tool_with_unsaved_work_then_the_next() {
    let dir = TestDir::new("close_unsaved");
    let egui_ctx = test_context();
    let Shell { mut app, calls, .. } = close_shell(dir.path());
    *calls[0].unsaved.lock().unwrap() = true;
    *calls[1].unsaved.lock().unwrap() = true;
    app.set_active(2);

    // The window's close is held by the first tool that reports work, in sidebar
    // order: the tools after it are never asked.
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        out.commands.contains(&egui::ViewportCommand::CancelClose),
        "the window stays while a tool holds the close"
    );
    assert!(
        !out.commands
            .contains(&egui::ViewportCommand::Visible(false)),
        "a held close leaves the window shown"
    );
    assert_eq!(app.active, 0, "A's prompt is the active view");
    assert_eq!(
        (calls[0].holds(), calls[1].holds(), calls[2].holds()),
        (1, 0, 0),
        "the asks stop at the first tool that holds"
    );
    entry(&out.nodes, "Discard");
    entry(&out.nodes, "Cancel");

    // A's Discard answers the prompt with a close request; the shell sends it
    // back through the window's own close path.
    click(&egui_ctx, &mut app, entry(&out.nodes, "Discard"));
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        out.commands.contains(&egui::ViewportCommand::Close),
        "the answered prompt sends the close on"
    );

    // The close comes back and asks again: B still holds, its prompt is active.
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.active, 1, "B's prompt is the active view");
    entry(&out.nodes, "Discard");

    click(&egui_ctx, &mut app, entry(&out.nodes, "Discard"));
    frame(&egui_ctx, &mut app, Vec::new(), true);
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        !out.commands.contains(&egui::ViewportCommand::CancelClose),
        "nothing left to hold: the window closes"
    );
}

// ST-RUN-05
#[test]
fn a_cancelled_prompt_keeps_the_window_and_asks_no_other_tool() {
    let dir = TestDir::new("close_cancel");
    let egui_ctx = test_context();
    let Shell { mut app, calls, .. } = close_shell(dir.path());
    *calls[0].unsaved.lock().unwrap() = true;
    *calls[1].unsaved.lock().unwrap() = true;
    app.set_active(2);

    let out = frame_closing(&egui_ctx, &mut app);
    assert_eq!(app.active, 0);
    click(&egui_ctx, &mut app, entry(&out.nodes, "Cancel"));

    // A cancel sends nothing: the window stays, no other tool's prompt shows.
    for _ in 0..3 {
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        assert!(
            !out.commands.contains(&egui::ViewportCommand::Close),
            "a cancel sends no close"
        );
        for label in ["Discard", "Cancel", "Close when it ends", "Keep the window"] {
            assert!(
                !has_label(&out.nodes, label),
                "no prompt is drawn anymore, B's included: {label}"
            );
        }
    }
    assert_eq!(calls[1].holds(), 0, "B was never asked");
}

// ST-RUN-05
#[test]
fn a_held_close_closes_the_settings_menu_over_the_prompt() {
    let dir = TestDir::new("close_menu");
    let egui_ctx = test_context();
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    let Shell { mut app, calls, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    *calls[0].unsaved.lock().unwrap() = true;
    app.set_active(1);

    // The settings menu open over B's view when the close is asked.
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(has_text(&nodes, "Threads"), "the menu is open");

    // The close is held: A's prompt becomes the view, and the menu's modal no
    // longer covers it.
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.active, 0);
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(
        !has_text(&nodes, "Threads"),
        "the settings menu is gone once the close is held"
    );

    // A's prompt answers: Discard sends the close on. The pointer rested on
    // the rail while the menu closed, so the sidebar's overlay is open over
    // the view's left edge: it leaves first, as a member's would.
    let middle = calls[0].view_rect().unwrap().center();
    frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(middle)],
        true,
    );
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Discard"));
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        out.commands.contains(&egui::ViewportCommand::Close),
        "the answered prompt sends the close on"
    );
}

// ST-RUN-05
#[test]
fn a_held_close_closes_the_about_popup_and_the_report_dialog_over_the_prompt() {
    // Each modal is seen by its own button: the About popup's Copy, the
    // report dialog's Save….
    for (button, report) in [("Copy", false), ("Save…", true)] {
        let dir = TestDir::new(&format!("close_modal_report_{report}"));
        let egui_ctx = test_context();
        let Shell { mut app, calls, .. } = close_shell(dir.path());
        *calls[0].unsaved.lock().unwrap() = true;
        app.set_active(1);

        // The modal open over B's view when the close is asked.
        if report {
            let nodes = idle(&egui_ctx, &mut app, 2).nodes;
            click(&egui_ctx, &mut app, entry(&nodes, sidebar::REPORT_LABEL));
        } else {
            app.sidebar.about_open = true;
        }
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(has_label(&nodes, button), "the {button} modal is open");

        let out = frame_closing(&egui_ctx, &mut app);
        assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
        assert_eq!(app.active, 0);
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(
            !has_label(&nodes, button),
            "the {button} modal is gone once the close is held"
        );
        // A pointer left on the rail (the report's entry) keeps the
        // sidebar's overlay open over the prompt: it leaves first, as a
        // member's would.
        let middle = calls[0].view_rect().unwrap().center();
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(middle)],
            true,
        );
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Discard"));
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        assert!(
            out.commands.contains(&egui::ViewportCommand::Close),
            "the prompt is uncovered and answers"
        );
    }
}

// ST-RUN-05
#[test]
fn a_held_close_closes_an_open_popup_over_the_prompt() {
    let dir = TestDir::new("close_popup");
    let egui_ctx = test_context();
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    let Shell { mut app, calls, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    *calls[0].unsaved.lock().unwrap() = true;
    app.set_active(1);

    // A popup (a menu, a dropdown) open over B's view when the close is asked.
    idle(&egui_ctx, &mut app, 2);
    egui::Popup::open_id(&egui_ctx, egui::Id::unique("the menu"));
    assert!(
        egui::Popup::is_any_open(&egui_ctx),
        "premise: a popup is open"
    );

    // The close is held: the popup would paint over A's prompt, so it goes
    // with the shell's own modals on that same frame.
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(out.commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(app.active, 0);
    assert!(
        !egui::Popup::is_any_open(&egui_ctx),
        "the popup is closed on the frame the close is held"
    );
}

// ST-RUN-06
#[test]
fn a_run_in_flight_holds_the_close_until_the_run_ends() {
    let dir = TestDir::new("close_run");
    let egui_ctx = test_context();
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    calls_a.set_activity("A", Some((12, 48)), Duration::from_secs(72));
    let (run_tx, run_rx) = unbounded();
    *calls_a.events.lock().unwrap() = Some(run_rx);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    app.set_active(1);

    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        out.commands.contains(&egui::ViewportCommand::CancelClose),
        "the window stays while the run goes"
    );
    assert_eq!(
        app.active, 0,
        "the running tool's prompt is the active view"
    );
    entry(&out.nodes, "Close when it ends");
    entry(&out.nodes, "Keep the window");

    click(&egui_ctx, &mut app, entry(&out.nodes, "Close when it ends"));
    // While the run goes on, no close is sent.
    for _ in 0..3 {
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        assert!(
            !out.commands.contains(&egui::ViewportCommand::Close),
            "the run still goes: no close"
        );
    }

    // The run's last event lands: the tool's tick sees it and sends the close on.
    run_tx.send(envelope()).unwrap();
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        out.commands.contains(&egui::ViewportCommand::Close),
        "the run ended: the held close goes through"
    );
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        !out.commands.contains(&egui::ViewportCommand::CancelClose),
        "nothing holds it anymore"
    );
}

// ST-RUN-06
#[test]
fn keeping_the_window_lets_the_run_go_on() {
    let dir = TestDir::new("close_keep");
    let egui_ctx = test_context();
    let (a, calls_a) = stub("a", "A", None);
    let (b, calls_b) = stub("b", "B", None);
    calls_a.set_activity("A", Some((12, 48)), Duration::from_secs(72));
    let Shell { mut app, calls, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    app.set_active(1);

    let out = frame_closing(&egui_ctx, &mut app);
    assert_eq!(app.active, 0);
    click(&egui_ctx, &mut app, entry(&out.nodes, "Keep the window"));

    for _ in 0..3 {
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        assert!(
            !out.commands.contains(&egui::ViewportCommand::Close),
            "keeping the window sends no close"
        );
    }
    assert!(
        calls[0].activity.lock().unwrap().is_some(),
        "the run is still reported"
    );
}

// ST-RUN-15
#[test]
fn a_close_no_tool_holds_goes_through() {
    let egui_ctx = test_context();
    let Shell {
        mut app,
        calls,
        _dir,
        ..
    } = shell();

    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        !out.commands
            .contains(&egui::ViewportCommand::Visible(false)),
        "no close asked: the window stays shown"
    );
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        !out.commands.contains(&egui::ViewportCommand::CancelClose),
        "nothing held: no cancel"
    );
    assert!(
        out.commands
            .contains(&egui::ViewportCommand::Visible(false)),
        "the window hidden before eframe drops its surface"
    );
    assert_eq!(
        (calls[0].holds(), calls[1].holds()),
        (1, 1),
        "every tool was asked, none held"
    );
}

/// How many commands closing the window the frame sent.
fn closes(output: &FrameOutput) -> usize {
    output
        .commands
        .iter()
        .filter(|command| **command == egui::ViewportCommand::Close)
        .count()
}

// ST-RUN-16
#[test]
fn a_restart_starts_the_program_on_the_tools_command_then_closes_the_window() {
    let dir = TestDir::new("restart_goes_through");
    let egui_ctx = test_context();
    let Shell {
        mut app,
        ctx,
        calls,
        ..
    } = close_shell(dir.path());
    app.set_active(1);
    // Each start's arguments, with the window's place the settings file held at that moment.
    let starts = Arc::new(Mutex::new(Vec::new()));
    app.start_elevated = Box::new({
        let starts = Arc::clone(&starts);
        let settings_file = dir.path().join(crate::settings::SETTINGS_FILE_NAME);
        move |args| {
            let saved = Settings::load(&settings_file).unwrap();
            starts
                .lock()
                .unwrap()
                .push((args.to_vec(), saved.common.window_main));
            Ok(())
        }
    });

    ctx.restart_elevated("a", vec!["go".into(), "a folder/file".into()]);
    let outer = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(1296.0, 819.0));
    let mut input = window_input(&egui_ctx, egui::vec2(1280.0, 780.0), 1.0);
    input
        .viewports
        .get_mut(&egui::ViewportId::ROOT)
        .expect("`window_input` fills the root viewport")
        .outer_rect = Some(outer);
    let out = run_frame(&egui_ctx, &mut app, input);

    let place = WindowPlace {
        x: 100.0,
        y: 50.0,
        width: 1280.0,
        height: 780.0,
        scale: 1.0,
        maximized: false,
    };
    let command = ["--gui", "a", "go", "a folder/file"].map(OsString::from);
    assert_eq!(
        *starts.lock().unwrap(),
        [(command.to_vec(), Some(place))],
        "one start, on the tool's command, the window's place already saved"
    );
    assert_eq!(closes(&out), 1, "the window is asked to close, once");
    assert_eq!(calls[0].refusals(), [], "nothing was refused");
}

// ST-RUN-16
#[test]
fn a_refused_restart_leaves_the_window_and_tells_the_asker_why() {
    for (error, refusal) in [
        (ElevationError::Declined, RestartRefusal::Declined),
        (
            ElevationError::Unsupported,
            RestartRefusal::Failed("this platform has no elevation prompt".to_owned()),
        ),
        (
            ElevationError::Failed("no such file".to_owned()),
            RestartRefusal::Failed("elevation failed: no such file".to_owned()),
        ),
    ] {
        let dir = TestDir::new("restart_refused");
        let egui_ctx = test_context();
        let Shell {
            mut app,
            ctx,
            calls,
            ..
        } = close_shell(dir.path());
        app.set_active(1);
        let mut answer = Some(error);
        app.start_elevated = Box::new(move |_| Err(answer.take().expect("one start")));

        ctx.restart_elevated("a", Vec::new());
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);

        assert_eq!(closes(&out), 0, "{refusal:?}: the window stays");
        assert_eq!(calls[0].refusals(), [refusal], "the asker is told why");
        assert_eq!(calls[1].refusals(), [], "the active tool is told nothing");
        assert_eq!(calls[2].refusals(), [], "nor is the third");
    }
}

// ST-RUN-16
#[test]
fn a_tool_that_would_hold_the_close_keeps_the_app_from_restarting() {
    let dir = TestDir::new("restart_held");
    let egui_ctx = test_context();
    // The harness's own `start_elevated` stays: it panics if the program is started.
    let Shell {
        mut app,
        ctx,
        calls,
        ..
    } = close_shell(dir.path());
    // The holder is B, behind the tool on screen that asks, then that tool itself.
    app.set_active(0);
    for (holder, label) in [(1, "B"), (0, "A")] {
        *calls[holder].unsaved.lock().unwrap() = true;
        ctx.restart_elevated("a", Vec::new());
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        *calls[holder].unsaved.lock().unwrap() = false;
        assert_eq!(closes(&out), 0, "{label}: the window stays");
        assert_eq!(
            calls[0].refusals().last(),
            Some(&RestartRefusal::Held(label))
        );
        assert_eq!(
            calls[holder].holds(),
            0,
            "{label}: not asked to hold a close"
        );
        assert_eq!(app.active, 0, "{label}: the asker stays on screen");
        assert!(
            !has_label(&out.nodes, "Discard"),
            "{label}: no prompt is drawn"
        );
    }

    // The same with B a CLI-only tool: the window's close never asks one, so it holds no
    // restart either.
    let dir = TestDir::new("restart_held_cli_only");
    let Shell {
        mut app,
        ctx,
        calls,
        ..
    } = shell_with_b_cli_only(dir.path());
    *calls[1].unsaved.lock().unwrap() = true;
    app.start_elevated = Box::new(|_| Ok(()));
    ctx.restart_elevated("a", Vec::new());
    let egui_ctx = test_context();
    let out = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(calls[0].refusals(), [], "a CLI-only tool holds nothing");
    assert_eq!(closes(&out), 1, "the restart goes through");
    let out = frame_closing(&egui_ctx, &mut app);
    assert!(
        !out.commands.contains(&egui::ViewportCommand::CancelClose),
        "and so does the close it asks for"
    );
    assert_eq!(calls[1].holds(), 0, "which never asks it");
}

/// Frames until a started check's reply is drained: the poll was seen
/// `Running` (already so at the call, or made so by a frame) and is
/// `Idle` again, returning that frame. The bound fails a reply that never
/// lands instead of hanging on it.
#[cfg(not(target_arch = "wasm32"))]
fn frame_until_drained(egui_ctx: &egui::Context, app: &mut StudioApp) -> FrameOutput {
    let deadline = std::time::Instant::now() + GUARD;
    let mut running_seen = matches!(app.update_poll, UpdatePoll::Running(_));
    loop {
        let out = frame(egui_ctx, app, Vec::new(), true);
        running_seen |= matches!(app.update_poll, UpdatePoll::Running(_));
        if running_seen && matches!(app.update_poll, UpdatePoll::Idle { .. }) {
            return out;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the update check's reply never landed"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_due_check_offers_the_newest_release() {
    let dir = TestDir::new("update_offer");
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let (gate_tx, gate_rx) = unbounded::<()>();
    let Shell { mut app, .. } =
        shell_with(settings, vec![a], &[], Some(data.clone()), vec![calls_a]);
    app.version = "0.0.1";
    // The fake fetch waits for the gate, so the worker is still fetching
    // when the first frame ends: a fetch on the UI thread would sit the
    // whole timeout out inside `frame` and come back a failed check the
    // asserts below refuse; the bound keeps that a failure, not a hang.
    app.update_fetch = std::sync::Arc::new(move || {
        if gate_rx.recv_timeout(GUARD).is_err() {
            return Err(crate::updater::UpdateError::Fetch(ureq::Error::StatusCode(
                503,
            )));
        }
        Ok(crate::updater::releases_fixture())
    });
    let egui_ctx = test_context();
    let requested = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let delays = std::sync::Arc::clone(&requested);
    egui_ctx.set_repaint_observer(move |info| {
        delays.lock().unwrap().push(info.delay);
    });

    frame(&egui_ctx, &mut app, Vec::new(), true);
    // The frame's own requests must not stand in for the worker's: the
    // recorder reads only what is asked from here on.
    requested.lock().unwrap().clear();
    gate_tx.send(()).unwrap();
    // The send is followed by the worker's request for an immediate
    // repaint, the wake an idle window needs to drain the reply: the wait
    // is on that request, so no frame the test pumps can stand in for it.
    let deadline = std::time::Instant::now() + GUARD;
    loop {
        if requested.lock().unwrap().iter().any(Duration::is_zero) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the check's worker sent its reply without waking the window"
        );
        std::thread::yield_now();
    }
    // The offer lands with the drained reply.
    let nodes = frame_until_drained(&egui_ctx, &mut app).nodes;
    assert!(
        has_text(&nodes, "Update available: v0.0.2"),
        "the status bar offers the list's newest release"
    );
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_due_check_finding_no_newer_release_offers_nothing() {
    for (version, skipped, why) in [
        (
            "0.0.2",
            None,
            "a release no newer than the build is not offered",
        ),
        ("0.0.1", Some("0.0.2"), "the skipped release is not offered"),
    ] {
        let dir = TestDir::new(&format!("update_not_newer_{version}"));
        let data = dir.path().join("data");
        fs::create_dir_all(&data).unwrap();
        let (a, calls_a) = stub("a", "A", None);
        let mut settings = test_settings(dir.path());
        settings.common.check_for_updates = true;
        settings.common.skipped_version = skipped.map(str::to_owned);
        let Shell { mut app, .. } =
            shell_with(settings, vec![a], &[], Some(data.clone()), vec![calls_a]);
        // The 0.0.2 case's list newest is the version the window is told
        // it runs, which is not the build's: an offer there means the
        // build's was read. The 0.0.1 case's is newer but skipped.
        app.version = version;
        app.update_fetch = std::sync::Arc::new(|| Ok(crate::updater::releases_fixture()));
        let egui_ctx = test_context();

        // Wait on the drain: before it, "no offer" holds of a check still
        // in flight.
        let nodes = frame_until_drained(&egui_ctx, &mut app).nodes;
        assert!(!has_text(&nodes, "Update available"), "{why}");
        assert!(
            app.update_release.is_none(),
            "no release is kept for the dialog ({why})"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn no_check_runs_while_checks_are_off() {
    let egui_ctx = test_context();
    let dir = TestDir::new("update_not_due");
    let (a, calls_a) = stub("a", "A", None);
    let settings = test_settings(dir.path());
    assert!(
        !settings.common.check_for_updates,
        "the premise: checks are off"
    );
    let (started_tx, started_rx) = unbounded::<()>();
    let Shell { mut app, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.update_fetch = std::sync::Arc::new(move || {
        started_tx.send(()).expect("the test listens");
        Ok(crate::updater::releases_fixture())
    });
    clock_settled(&egui_ctx, &mut app, 0.3);
    // A started check shows in the state the frame sets itself,
    // which a starved worker cannot delay.
    assert!(
        matches!(app.update_poll, UpdatePoll::Idle { .. }),
        "no check in flight"
    );
    assert!(started_rx.try_recv().is_err(), "no check starts");
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_failed_check_shows_no_offer() {
    let dir = TestDir::new("update_failed");
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let Shell { mut app, .. } =
        shell_with(settings, vec![a], &[], Some(data.clone()), vec![calls_a]);
    app.update_fetch = std::sync::Arc::new(|| {
        Err(crate::updater::UpdateError::Fetch(ureq::Error::StatusCode(
            503,
        )))
    });
    let egui_ctx = test_context();

    // The asserts below would hold for a check still in flight, so wait
    // on the drain.
    let nodes = frame_until_drained(&egui_ctx, &mut app).nodes;
    assert!(
        !has_text(&nodes, "Update available"),
        "a failed check shows nothing"
    );
    assert!(
        app.update_release.is_none(),
        "a failed check keeps no release"
    );
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_window_left_open_checks_again_once_the_period_passes() {
    let dir = TestDir::new("update_again");
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let fetches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = std::sync::Arc::clone(&fetches);
    let Shell { mut app, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.version = "0.0.1";
    app.update_fetch = std::sync::Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(crate::updater::releases_fixture())
    });
    // The sidebar's poll asks for its own repaint to a nearer deadline;
    // spending the once-per-life auto-switch leaves the check's the only
    // requester.
    app.sidebar.auto_switch_used = true;
    let egui_ctx = test_context();
    let requested = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let delays = std::sync::Arc::clone(&requested);
    egui_ctx.set_repaint_observer(move |info| {
        delays.lock().unwrap().push(info.delay);
    });

    // The first check runs and drains; the drain frame asks for the next
    // one's wake, about `CHECK_PERIOD` out. The five minutes are spelled
    // out so a moved `CHECK_PERIOD` moves nothing here.
    frame_until_drained(&egui_ctx, &mut app);
    let offered = app
        .update_release
        .clone()
        .expect("the first check offered v0.0.2 over the 0.0.1 build");
    let period = Duration::from_secs(5 * 60).as_secs_f64();
    assert!(
        requested
            .lock()
            .unwrap()
            .iter()
            .any(|delay| (period - 10.0..=period).contains(&delay.as_secs_f64())),
        "the drain frame wakes for the next check"
    );

    // The period passed: the next frame starts a second check, whose list
    // names the release the offer already stands on — kept, not replaced.
    app.update_poll = UpdatePoll::Idle {
        next_at: std::time::Instant::now(),
    };
    frame_until_drained(&egui_ctx, &mut app);
    assert_eq!(
        fetches.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "the second check fetched"
    );
    assert!(
        std::sync::Arc::ptr_eq(
            &offered,
            app.update_release.as_ref().expect("the offer still stands"),
        ),
        "a second offer of the same release keeps the standing one"
    );
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_failed_check_retries_only_once_the_period_passes() {
    let dir = TestDir::new("update_backoff");
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let fetches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = std::sync::Arc::clone(&fetches);
    let Shell { mut app, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.update_fetch = std::sync::Arc::new(move || {
        count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(crate::updater::UpdateError::Fetch(ureq::Error::StatusCode(
            503,
        )))
    });
    let egui_ctx = test_context();

    // `before`/`after` bound the frame that drains the failure: the next
    // check is due one period after it.
    let deadline = std::time::Instant::now() + GUARD;
    let mut running_seen = false;
    let (before, after) = loop {
        running_seen |= matches!(app.update_poll, UpdatePoll::Running(_));
        let before = std::time::Instant::now();
        frame(&egui_ctx, &mut app, Vec::new(), true);
        let after = std::time::Instant::now();
        if running_seen && matches!(app.update_poll, UpdatePoll::Idle { .. }) {
            break (before, after);
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the failing check never drained"
        );
    };
    // The five minutes ST-UPD-01 pins, spelled out: `CHECK_PERIOD` itself
    // would move the bounds with the value under test.
    assert!(
        matches!(
            app.update_poll,
            UpdatePoll::Idle { next_at }
                if (before + Duration::from_secs(5 * 60)
                    ..=after + Duration::from_secs(5 * 60))
                    .contains(&next_at)
        ),
        "the next check is one period out"
    );
    // Frames well past the drained failure: the period leaves the fetch
    // at one call rather than retrying every frame.
    for _ in 0..30 {
        frame(&egui_ctx, &mut app, Vec::new(), true);
    }
    assert_eq!(
        fetches.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "a failed check waits its period, it does not retry each frame"
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_idle_window_wakes_for_the_moment_a_check_falls_due() {
    for check_on in [true, false] {
        let dir = TestDir::new(&format!("update_repaint_{check_on}"));
        let (a, calls_a) = stub("a", "A", None);
        let mut settings = test_settings(dir.path());
        settings.common.check_for_updates = check_on;
        let Shell { mut app, .. } = shell_with(
            settings,
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        // A list holding no release, so no offer's first draw asks for
        // its own repaint: the check's wake is the only requester.
        app.update_fetch = std::sync::Arc::new(|| Ok("[]".to_owned()));
        // The sidebar's poll asks for its own repaint to a nearer
        // deadline; spending the once-per-life auto-switch leaves the
        // check's the only requester.
        app.sidebar.auto_switch_used = true;
        let egui_ctx = test_context();
        // Each request is read on its own, not the frames' merged
        // `repaint_delay`: the check's worker wakes the window right after
        // sending its reply (`updater::start_check`), and on a loaded
        // machine that wake lands during the frames below, merging them to
        // 0 s. The test sends such a wake itself, so the race runs every
        // time.
        let requested = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let delays = std::sync::Arc::clone(&requested);
        egui_ctx.set_repaint_observer(move |info| {
            delays.lock().unwrap().push(info.delay);
        });

        // A drained check leaves the poll Idle with the next one a period
        // out; the frames after it keep waking for that moment.
        if check_on {
            frame_until_drained(&egui_ctx, &mut app);
        }
        requested.lock().unwrap().clear();
        idle(&egui_ctx, &mut app, 2);
        egui_ctx.request_repaint();
        idle(&egui_ctx, &mut app, 1);
        let delays = requested.lock().unwrap();
        // The five minutes ST-UPD-01 pins, spelled out so a moved
        // `CHECK_PERIOD` moves nothing here.
        let period = Duration::from_secs(5 * 60).as_secs_f64();
        let wakes_for_the_check = delays
            .iter()
            .any(|delay| (period - 10.0..=period).contains(&delay.as_secs_f64()));
        if check_on {
            assert!(
                wakes_for_the_check,
                "the repaint is asked for the check's due moment, asked for {delays:?}"
            );
        } else {
            assert!(
                !wakes_for_the_check,
                "checks off: no due moment to wake for, asked for {delays:?}"
            );
        }
    }
}

// The drain frame must ask for the next check's wake-up itself: the
// frame's merged `repaint_delay` cannot tell its request from a new
// widget's immediate one (a found release draws the offer for the first
// time, and egui asks for a repaint to style it), so the observer reads
// each request's own delay.
#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn the_frame_that_drains_a_check_schedules_the_next_one() {
    for succeeds in [true, false] {
        let dir = TestDir::new(&format!("update_drain_wake_{succeeds}"));
        let (a, calls_a) = stub("a", "A", None);
        let mut settings = test_settings(dir.path());
        settings.common.check_for_updates = true;
        let Shell { mut app, .. } = shell_with(
            settings,
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        app.version = "0.0.1";
        // The sidebar's poll asks for its own repaint to a nearer
        // deadline; spending the once-per-life auto-switch leaves the
        // check's the only requester.
        app.sidebar.auto_switch_used = true;
        let egui_ctx = test_context();
        let requested = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let delays = std::sync::Arc::clone(&requested);
        egui_ctx.set_repaint_observer(move |info| {
            delays.lock().unwrap().push(info.delay);
        });

        // A reply already on the channel, with no worker behind it: the
        // frame that drains it gets no `request_repaint` of the worker's
        // own, so what the frame asks for is all an idle window gets.
        let (tx, rx) = bounded(1);
        let reply: crate::updater::CheckReply = if succeeds {
            Ok(crate::updater::newest_release(&crate::updater::releases_fixture()).unwrap())
        } else {
            Err(crate::updater::UpdateError::Fetch(ureq::Error::StatusCode(
                503,
            )))
        };
        tx.send(reply).expect("the test holds the receiver");
        app.update_poll = UpdatePoll::Running(rx);
        frame(&egui_ctx, &mut app, Vec::new(), true);

        if succeeds {
            assert!(
                app.update_release.is_some(),
                "the completed check offered v0.0.2"
            );
        } else {
            assert!(
                matches!(app.update_poll, UpdatePoll::Idle { next_at }
                        if next_at > std::time::Instant::now()),
                "the failed check's retry is a period out"
            );
        }
        let delays = requested.lock().unwrap();
        // The five minutes ST-UPD-01 pins, spelled out so a moved
        // `CHECK_PERIOD` moves nothing here.
        let period = Duration::from_secs(5 * 60).as_secs_f64();
        assert!(
            delays
                .iter()
                .any(|delay| (period - 10.0..=period).contains(&delay.as_secs_f64())),
            "the drain frame wakes for the next check ({succeeds}), asked for {delays:?}"
        );
    }
}

/// A releases list whose newest is the `0.0.3` release (its tag
/// `TAG_PREFIX` and the semver, `v0.0.3` on main), the same shape as
/// `updater::releases_fixture()`'s.
#[cfg(not(target_arch = "wasm32"))]
fn newer_fixture() -> String {
    format!(
        r#"[
            {{
                "tag_name": "{TAG_PREFIX}0.0.3",
                "body": "Newer still.\n",
                "html_url": "https://github.com/the4chancup/unlimited-tool-works/releases/tag/v0.0.3",
                "assets": []
            }}
        ]"#,
        TAG_PREFIX = crate::updater::TAG_PREFIX
    )
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_later_checks_newer_release_replaces_the_offer() {
    let dir = TestDir::new("update_newer");
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let fetches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = std::sync::Arc::clone(&fetches);
    let Shell { mut app, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.version = "0.0.1";
    app.update_fetch = std::sync::Arc::new(move || {
        if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Ok(crate::updater::releases_fixture())
        } else {
            Ok(newer_fixture())
        }
    });
    let egui_ctx = test_context();

    // The first check's reply offers v0.0.2.
    let deadline = std::time::Instant::now() + GUARD;
    loop {
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        if has_text(&out.nodes, "Update available: v0.0.2") {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the first offer never landed"
        );
    }
    // The period's end moves into the past, so the next frames run a
    // second check, whose list's newest is v0.0.3.
    app.update_poll = UpdatePoll::Idle {
        next_at: std::time::Instant::now(),
    };
    let deadline = std::time::Instant::now() + GUARD;
    let nodes = loop {
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        if has_text(&out.nodes, "Update available: v0.0.3") {
            break out.nodes;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the newer offer never landed"
        );
    };
    assert!(
        !has_text(&nodes, "Update available: v0.0.2"),
        "the older offer is replaced"
    );
    assert_eq!(
        app.update_release
            .as_ref()
            .map(|release| release.version.to_string())
            .as_deref(),
        Some("0.0.3"),
        "the release the offer keeps is the newer one"
    );
}

// A check stores nothing, so a window opened right after another's check
// owes a check of its own: the offer the command line's notice points at
// must be there to click.
#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-01
#[test]
fn a_shell_reopened_right_after_its_check_checks_again() {
    let dir = TestDir::new("update_reopened");
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.check_for_updates = true;
    let fetches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&fetches);
    let fetch: std::sync::Arc<crate::updater::Fetch> = std::sync::Arc::new(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(crate::updater::releases_fixture())
    });
    let Shell { mut app, ctx, .. } =
        shell_with(settings, vec![a], &[], Some(data.clone()), vec![calls_a]);
    app.update_fetch = std::sync::Arc::clone(&fetch);
    let egui_ctx = test_context();

    // The first window runs its start check, then closes.
    frame_until_drained(&egui_ctx, &mut app);
    assert_eq!(fetches.load(std::sync::atomic::Ordering::SeqCst), 1);
    let again = ctx.settings().lock().unwrap().clone();
    drop(app);

    let (a, calls_a) = stub("a", "A", None);
    let Shell { mut app, .. } = shell_with(again, vec![a], &[], Some(data), vec![calls_a]);
    app.update_fetch = fetch;
    frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        matches!(app.update_poll, UpdatePoll::Running(_)),
        "the reopened window's first frame starts a check"
    );
    frame_until_drained(&egui_ctx, &mut app);
    assert_eq!(
        fetches.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "the reopened window fetched again"
    );
}

/// Writes `dir`'s settings file as a window of version `stored` left it, or one
/// that stored no version, and returns the file's path.
#[cfg(not(target_arch = "wasm32"))]
fn settings_last_run_by(dir: &TestDir, stored: Option<&str>) -> PathBuf {
    let mut settings = test_settings(dir.path());
    settings.common.last_run_version = stored.map(str::to_owned);
    let file = dir.path().join(crate::settings::SETTINGS_FILE_NAME);
    settings.save(&file).unwrap();
    file
}

/// A shell starting as version 0.0.2 over the settings `file` of `dir`, after its
/// first frame: the app, its context and that frame's nodes.
#[cfg(not(target_arch = "wasm32"))]
fn started_as_0_0_2(
    dir: &TestDir,
    file: &Path,
) -> (StudioApp, egui::Context, Vec<egui::accesskit::Node>) {
    let (a, calls_a) = stub("a", "A", None);
    let settings = Settings::load(file).unwrap();
    let Shell { mut app, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.version = "0.0.2";
    let egui_ctx = test_context();
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    (app, egui_ctx, nodes)
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-06
#[test]
fn a_newer_versions_first_start_shows_updated_to_and_records_its_version() {
    for (stored, notice) in [
        (Some("0.0.1"), true),
        (None, false),
        (Some("0.0.2"), false),
        (Some("0.0.3"), false),
        (Some("0.0.10"), false),
        (Some("not a version"), false),
    ] {
        let dir = TestDir::new(&format!("updated_to_{}", stored.unwrap_or("none")));
        let file = settings_last_run_by(&dir, stored);
        let (_app, _egui_ctx, nodes) = started_as_0_0_2(&dir, &file);
        assert_eq!(
            has_text(&nodes, "Updated to v0.0.2 pre-alpha"),
            notice,
            "the notice, stored {stored:?}"
        );
        assert_eq!(
            has_text(&nodes, "Updated to"),
            notice,
            "no other version's notice, stored {stored:?}"
        );
        assert_eq!(
            Settings::load(&file)
                .unwrap()
                .common
                .last_run_version
                .as_deref(),
            Some("0.0.2"),
            "the file records the version, stored {stored:?}"
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_second_start_of_the_same_version_leaves_the_settings_file_as_it_was() {
    let dir = TestDir::new("second_start");
    let file = settings_last_run_by(&dir, Some("0.0.2"));
    let written = fs::read(&file).unwrap();
    // Set back, since a write of the same bytes shows in the time alone.
    let set_back = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(set_back)
        .unwrap();

    started_as_0_0_2(&dir, &file);
    assert_eq!(
        fs::metadata(&file).unwrap().modified().unwrap(),
        set_back,
        "the file was not written"
    );
    assert_eq!(fs::read(&file).unwrap(), written);
}

#[cfg(not(target_arch = "wasm32"))]
// ST-UPD-06
#[test]
fn the_updated_to_notices_whats_new_opens_the_help_on_the_changelog() {
    let dir = TestDir::new("updated_whats_new");
    let file = settings_last_run_by(&dir, Some("0.0.1"));
    let (mut app, egui_ctx, nodes) = started_as_0_0_2(&dir, &file);
    assert_eq!(app.help_window.showing(), None, "the help window is closed");
    click(&egui_ctx, &mut app, entry(&nodes, "What's new"));
    idle(&egui_ctx, &mut app, 2);
    assert_eq!(app.help_window.showing(), Some(("whats-new", "changelog")));
}

//! The Compile button: a click reported on release, Cancel while a compile
//! runs, disabled while the DpFileList upgrade runs, and the run a click
//! starts.

use super::*;

// TC-GUI-03
#[test]
fn without_a_click_nothing_is_reported_and_compile_is_enabled() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let (clicked, nodes) = Headless::new().frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert!(clicked.is_none());
    assert!(!button(&nodes, "Compile").is_disabled());
}

#[test]
fn a_click_on_compile_is_reported_on_the_frame_of_the_release() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    // The first frame lays the button out; egui hit-tests a click against the previous
    // frame's widgets, so the press comes on the second frame and the release on the third.
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    let target = centre(button(&nodes, "Compile"));
    let (clicked, _) = window.frame(press(target), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert!(clicked.is_none(), "not before the release");
    let (clicked, _) = window.frame(release(target), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert!(matches!(
        clicked,
        Some(Intent::Compile(Mode::Normal, exports)) if exports.is_empty()
    ));
}

// TC-GUI-03
// TC-GUI-13
#[test]
fn the_main_part_cancels_a_compile_and_is_disabled_while_the_upgrade_runs() {
    // A folder of the test's own: a click that started a compile would run it there.
    let temp = crate::testing::scratch("view_cancel_click");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(!labeled(&nodes, "Compile"), "the mode's label gives way");
    let cancel = button(&nodes, "Cancel");
    assert!(!cancel.is_disabled());
    let target = centre(cancel);
    window.frame(press(target), |ui| tool.view(ui, &ctx));
    window.frame(release(target), |ui| tool.view(ui, &ctx));
    assert!(
        tool.run_log.cancelled(),
        "the click reached the compile's Cancel"
    );
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.run_log.poll(Instant::now());
        tool.run_log.is_running()
    });

    let (release_upgrade, until) = unbounded();
    let mut log = RunLog::in_flight_dpfl(until);
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let (_, nodes) = Headless::new().frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert!(!labeled(&nodes, "Cancel"), "the upgrade has no Cancel");
    assert!(button(&nodes, "Compile").is_disabled());
    release_upgrade.send(()).unwrap();
    poll_until_done(|| {
        log.poll(Instant::now());
        log.is_running()
    });
    assert_eq!(log.texts(), ["Info - Run finished with exit code 0"]);
}

// TC-GUI-02
#[test]
fn a_compile_click_through_the_tool_starts_a_run() {
    let temp = sandbox("view_compile_click");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let target = centre(button(&nodes, "Compile"));
    window.frame(press(target), |ui| tool.view(ui, &ctx));
    window.frame(release(target), |ui| tool.view(ui, &ctx));
    answer_click(&mut tool, &ctx);
    assert!(tool.run_log.is_running());
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    // The view started the grid's check on its first frame, and the run's end another: the
    // log opens with the last one's findings once both have ended. The first check's rows
    // reach the log only at a tick with no run in flight, so no row named the export while
    // the run logged: its lines are headed by the export's file name.
    finish_check(&mut tool, &ctx);
    assert_eq!(
        tool.run_log.texts(),
        tracer_compile_log(root, "egg Midcup Tracer")
    );
}

// TC-GUI-13
#[test]
fn a_press_on_cancel_released_after_the_run_ends_starts_nothing() {
    // A folder of the test's own: a release that started a compile would run it there.
    let temp = sandbox("view_cancel_release");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let target = centre(button(&nodes, "Cancel"));
    window.frame(press(target), |ui| tool.view(ui, &ctx));
    // The run ends while the press is held: the release lands on the button
    // as it then reads, Compile.
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        labeled(&nodes, "Compile"),
        "premise: the button reads Compile"
    );
    window.frame(release(target), |ui| tool.view(ui, &ctx));
    answer_click(&mut tool, &ctx);
    assert!(
        !tool.run_log.is_running(),
        "a press on Cancel released on Compile started a run"
    );
}

// TC-GUI-13
#[test]
fn a_cancel_through_the_tool_stops_its_compile() {
    let temp = sandbox("view_cancel_compile");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    // Every thread but the test's stops at its first wake until `release_run` is dropped, so
    // the compile, which wakes the window at its first event, cannot end before the click.
    let (release_run, held) = unbounded::<()>();
    let window_thread = std::thread::current().id();
    ctx.set_wake(move |_| {
        if std::thread::current().id() != window_thread {
            held.recv().unwrap_err();
        }
    });
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let target = centre(button(&nodes, "Compile"));
    window.frame(press(target), |ui| tool.view(ui, &ctx));
    window.frame(release(target), |ui| tool.view(ui, &ctx));
    answer_click(&mut tool, &ctx);
    assert!(
        tool.run_log.is_running(),
        "premise: the click started a compile"
    );
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let at = centre(button(&nodes, "Cancel"));
    window.frame(press(at), |ui| tool.view(ui, &ctx));
    window.frame(release(at), |ui| tool.view(ui, &ctx));
    assert!(
        tool.run_log.cancelled(),
        "the click reached the compile's Cancel"
    );
    drop(release_run);
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    let lines = tool.run_log.texts();
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Warning - The run was cancelled")
    );
    assert!(
        lines.iter().all(|line| !line.contains("Run finished")),
        "{lines:#?}"
    );
    assert!(
        !holds_cpk(&root.join("output")),
        "the output folder holds a CPK"
    );
    assert!(
        !root.join("PES/download/4cc_99_test.cpk").exists(),
        "the run's CPK was installed"
    );
}

/// Whether `folder` holds a `.cpk` file anywhere below it.
fn holds_cpk(folder: &Path) -> bool {
    fs::read_dir(folder)
        .map(|entries| {
            entries.filter_map(|entry| entry.ok()).any(|entry| {
                let path = entry.path();
                (path.is_dir() && holds_cpk(&path))
                    || path.extension().is_some_and(|ext| ext == "cpk")
            })
        })
        .unwrap_or(false)
}

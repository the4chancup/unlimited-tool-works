//! The Compile button's split: its arrow's menu of output modes, a pick relabelling
//! the main part for the session, the compile column shown and hidden, Open output folder
//! and Copy report (TC-GUI-11).

use super::*;

/// The Compile button's arrow, labelled by the arrow alone (the mode entries and the
/// menu buttons carry their text first).
pub(super) const ARROW: &str = "\u{23f7}";

/// The sideload entry's hover text while no sideloading runtime serves the selected
/// PES version.
const UNSERVED_TIP: &str = "No runtime serves sideloaded files on PES 2015 and 2016";
/// Its hover text while one does: where the sideloaded files are unpacked.
const SERVED_TIP: &str = "Unpacked into the game folder's livecpk";

/// The arrow clicked once: the nodes of the frame the click leaves, the mode list
/// drawn open over the toolbar.
fn open_mode_menu(
    window: &mut Headless,
    ctx: &ToolContext,
    log: &RunLog,
    panel: &mut LogPanel,
    detail: &mut GridDetail,
) -> Vec<accesskit::Node> {
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
    });
    click_on(
        window,
        button(&nodes, ARROW),
        view_frame(ctx, log, panel, detail),
    )
}

/// A click on the main part labelled `label`: the press frame asserting nothing comes
/// before the release, which is where the click lands. Returns that frame's `Intent`
/// and nodes.
fn main_part_click(
    window: &mut Headless,
    ctx: &ToolContext,
    log: &RunLog,
    panel: &mut LogPanel,
    detail: &mut GridDetail,
    label: &str,
) -> (Option<Intent>, Vec<accesskit::Node>) {
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
    });
    let at = centre(button(&nodes, label));
    let (clicked, _) = window.frame(press(at), |ui| {
        show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
    });
    assert!(clicked.is_none(), "not before the release");
    window.frame(release(at), |ui| {
        show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
    })
}

// TC-GUI-11
#[test]
fn a_mode_pick_relabels_the_main_part_and_its_click_runs_that_mode() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut nodes = open_mode_menu(&mut window, &ctx, &log, &mut panel, &mut detail);
    // Normal to Test output to Compile for sideloading to Compile: each pick is
    // looked up while the main part reads another mode, so its label is the menu
    // entry's alone, and the main part relabels to it for the rest of the session.
    for (pick, mode) in [
        ("Test output", Mode::Test),
        ("Compile for sideloading", Mode::Sideload),
        ("Compile", Mode::Normal),
    ] {
        nodes = click_on(
            &mut window,
            button(&nodes, pick),
            view_frame(&ctx, &log, &mut panel, &mut detail),
        );
        assert!(
            !labeled(&nodes, "Open output folder"),
            "the pick closed the menu"
        );
        assert!(labeled(&nodes, pick), "the main part reads {pick}");
        let (clicked, _) = main_part_click(&mut window, &ctx, &log, &mut panel, &mut detail, pick);
        assert!(
            matches!(clicked, Some(Intent::Compile(ran, _)) if ran == mode),
            "the main part runs the picked mode"
        );
        // Reopened for the next pick.
        nodes = open_mode_menu(&mut window, &ctx, &log, &mut panel, &mut detail);
    }
}

/// The labels of the open menu's entries in `nodes`, from the top one down: the buttons that
/// start where Copy report does.
fn menu_entries(nodes: &[accesskit::Node]) -> Vec<&str> {
    let last = node_rect(button(nodes, "Copy report")).expect("an entry has bounds");
    let mut entries: Vec<(f32, &str)> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Button)
        .filter_map(|node| Some((node_rect(node)?, node.label()?)))
        .filter(|(rect, _)| rect.left() == last.left())
        .map(|(rect, label)| (rect.top(), label))
        .collect();
    entries.sort_by(|a, b| a.0.total_cmp(&b.0));
    entries.into_iter().map(|(_, label)| label).collect()
}

// The menu holds more than the output modes, and is the only way to the compile column.
// TC-GUI-11
#[test]
fn the_arrow_s_tooltip_covers_every_entry_of_its_menu() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    let nodes = frame(&mut window, Vec::new());
    let arrow = button(&nodes, ARROW);
    tooltip_is(&mut window, arrow, "Compile options", frame);
}

// TC-GUI-11
#[test]
fn the_menu_lists_its_entries_in_order_and_the_column_s_names_what_it_does_next() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    for column in ["Show", "Hide", "Show"].map(|does| format!("{does} the compile column")) {
        let nodes = open_mode_menu(&mut window, &ctx, &log, &mut panel, &mut detail);
        assert_eq!(
            menu_entries(&nodes),
            [
                "Compile",
                "Compile for sideloading",
                "Test output",
                &column,
                "Open output folder",
                "Copy report",
            ]
        );
        let nodes = click_on(
            &mut window,
            button(&nodes, &column),
            view_frame(&ctx, &log, &mut panel, &mut detail),
        );
        assert!(!labeled(&nodes, "Copy report"), "{column}: menu closed");
    }
}

// TC-GUI-11
#[test]
fn the_mode_menu_opens_above_the_arrow_right_aligned() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    open_mode_menu(&mut window, &ctx, &log, &mut panel, &mut detail);
    // A popup's first pass only measures; the next frame holds its aligned place.
    let margin = std::cell::Cell::new(0.0_f32);
    let stroke = std::cell::Cell::new(0.0_f32);
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        margin.set(ui.spacing().menu_margin.right as f32);
        stroke.set(ui.visuals().window_stroke().width);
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
    let arrow = node_rect(button(&nodes, ARROW)).expect("the arrow has bounds");
    // "Compile" is left out: the main part reads the same while the mode is
    // Normal. The measured entries span the menu's width and bottom edge.
    let rects: Vec<egui::Rect> = [
        "Compile for sideloading",
        "Test output",
        "Show the compile column",
        "Open output folder",
        "Copy report",
    ]
    .into_iter()
    .map(|label| node_rect(button(&nodes, label)).expect("an open menu entry has bounds"))
    .collect();
    let bottom = rects
        .iter()
        .map(|rect| rect.max.y)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        bottom <= arrow.min.y,
        "the lowest entry's bottom edge {bottom} sits at or above the arrow's top {}",
        arrow.min.y
    );
    // The entries' nodes carry their own rects, not the popup's: the menu's right
    // edge is their shared right edge plus the popup's margin and frame stroke,
    // and it is that edge that meets the arrow's right edge.
    let right = rects
        .iter()
        .map(|rect| rect.max.x)
        .fold(f32::NEG_INFINITY, f32::max);
    let inset = arrow.max.x - right;
    assert!(
        0.0 < inset && inset <= margin.get() + stroke.get() + 1.0,
        "the widest entry's right edge {right} sits the popup's margin {} and stroke {} \
         inside the arrow's right edge {}",
        margin.get(),
        stroke.get(),
        arrow.max.x
    );
}

// TC-GUI-11
#[test]
fn a_picked_mode_reaches_the_run_through_the_tool() {
    let temp = sandbox("view_compile_menu_test_mode");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
    let nodes = click_labeled(&mut window, &nodes, "Test output", &mut tool, &ctx);
    click_labeled(&mut window, &nodes, "Test output", &mut tool, &ctx);
    assert!(tool.run_log.is_running());
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    assert!(
        root.join("output/test_output").is_dir(),
        "the run wrote the test mode's loose files"
    );
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0")
    );

    // The run's end started the grid's check again, whose rows replace the last
    // check's; the picked mode survives it.
    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        labeled(&nodes, "Test output") && !labeled(&nodes, "Compile"),
        "the run's closing check left the main part on the picked mode"
    );

    // The mode lasted the session alone: a fresh tool over the same context draws the
    // main part as "Compile", the mode not a saved one.
    let mut fresh = Tool::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| fresh.view(ui, &ctx));
    assert!(
        labeled(&nodes, "Compile") && !labeled(&nodes, "Test output"),
        "a fresh tool's main part reads Compile"
    );
    finish_check(&mut fresh, &ctx);
}

// TC-GUI-11
#[test]
fn sideloading_is_off_on_pes_2015_and_2016_and_on_later_ones() {
    for (version, disabled) in [
        (PesVersion::Pes15, true),
        (PesVersion::Pes16, true),
        (PesVersion::Pes17, false),
        (PesVersion::Pes21, false),
    ] {
        let temp = sandbox("view_compile_menu_sideload_version");
        let ctx = tool_context_at(temp.path(), version);
        let mut tool = Tool::new();
        let mut window = Headless::new();
        let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
        let entry = button(&nodes, "Compile for sideloading");
        assert_eq!(entry.is_disabled(), disabled, "{version}");
        // The entry's hover text is the member's only why on a greyed-out version;
        // the pointer resting on the entry holds the menu open while it shows.
        let (tip, other) = if disabled {
            (UNSERVED_TIP, SERVED_TIP)
        } else {
            (SERVED_TIP, UNSERVED_TIP)
        };
        tooltip_is(&mut window, entry, tip, |window, events| {
            window.frame(events, |ui| tool.view(ui, &ctx)).1
        });
        let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        assert!(
            !shows_text(&nodes, other),
            "{version}: no {other:?} shows beside {tip:?}"
        );
        // The first frame started the grid's check on a worker reading the sandbox:
        // join it before the next iteration's `sandbox` empties the folder under it.
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-11
#[test]
fn a_sideload_pick_disables_the_main_part_on_an_unserved_version() {
    let temp = sandbox("view_compile_menu_sideload_pick");
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes17);
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let nodes = open_mode_menu(&mut window, &ctx, &log, &mut panel, &mut detail);
    let nodes = click_on(
        &mut window,
        button(&nodes, "Compile for sideloading"),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    assert!(
        !button(&nodes, "Compile for sideloading").is_disabled(),
        "premise: the pick sticks and the main part stays enabled on PES 2017"
    );
    settings.lock().unwrap().common.pes_version = PesVersion::Pes16;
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
    let main = button(&nodes, "Compile for sideloading");
    assert!(
        main.is_disabled(),
        "the pick stays but PES 2016 cannot serve it: the main part is disabled"
    );
    tooltip_is(
        &mut window,
        main,
        UNSERVED_TIP,
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    settings.lock().unwrap().common.pes_version = PesVersion::Pes17;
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
    assert!(
        !button(&nodes, "Compile for sideloading").is_disabled(),
        "a switch back to PES 2017 enables the main part again"
    );
}

// An outdated list stops the mode that installs the CPKs alone.
// TC-GUI-33
#[test]
fn an_outdated_list_blocks_the_normal_mode_alone() {
    let temp = sandbox("view_compile_menu_outdated");
    let root = temp.path();
    install(root, 2017, &pes17_list(), None);
    let ctx = tool_context_at(root, PesVersion::Pes17);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(
        button(&nodes, "Compile").is_disabled(),
        "premise: the outdated list disabled Compile"
    );
    let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
    let nodes = click_labeled(
        &mut window,
        &nodes,
        "Compile for sideloading",
        &mut tool,
        &ctx,
    );
    assert!(
        !labeled(&nodes, "Open output folder"),
        "the pick closed the menu"
    );
    assert!(
        !button(&nodes, "Compile for sideloading").is_disabled(),
        "the sideload mode installs no CPK, so it stays enabled"
    );

    let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
    let nodes = click_labeled(&mut window, &nodes, "Test output", &mut tool, &ctx);
    assert!(
        !labeled(&nodes, "Open output folder"),
        "the pick closed the menu"
    );
    assert!(
        !button(&nodes, "Test output").is_disabled(),
        "the test mode installs no CPK, so it stays enabled"
    );
}

#[test]
fn the_arrow_is_disabled_while_a_run_is_in_flight() {
    let ctx = settings_only_context();
    let (release_run, until) = unbounded();
    let mut log = RunLog::in_flight(until);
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
    assert!(button(&nodes, ARROW).is_disabled());
    release_run.send(()).unwrap();
    poll_until_done(|| {
        log.poll(Instant::now());
        log.is_running()
    });
    assert_eq!(log.texts(), ["Info - Run finished with exit code 0"]);
}

// TC-GUI-11
#[test]
fn copy_report_puts_every_line_on_the_clipboard_whatever_the_filter() {
    let ctx = settings_only_context();
    let mut log = RunLog::default();
    log.set_check(&[], &[finding("export_identified", Severity::Info)]);
    log.append_test_line(Severity::Error, "the run's error line");
    let mut panel = LogPanel::new(TOOL_ID);
    // Errors alone are drawn under this filter; the report is the whole log anyway.
    panel.show_only(studio_core::LogFilter::Errors);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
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
    let nodes = click_on(
        &mut window,
        button(&nodes, ARROW),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    click_on(
        &mut window,
        button(&nodes, "Copy report"),
        view_frame(&ctx, &log, &mut panel, &mut detail),
    );
    assert_eq!(
        window.copied.as_deref(),
        Some("Info - export_identified\nError - the run's error line")
    );
}

// TC-GUI-11
#[test]
fn an_output_folder_that_cannot_be_created_is_a_log_line() {
    let temp = sandbox("view_compile_menu_output_blocked");
    let root = temp.path();
    fs::write(root.join("blocker"), b"").unwrap();
    let folder = root.join("blocker/out");
    let ctx = tool_context(
        root,
        &format!("[compiler]\noutput_folder_path = '{}'\n", folder.display()),
    );
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = click_labeled(&mut window, &nodes, ARROW, &mut tool, &ctx);
    click_labeled(&mut window, &nodes, "Open output folder", &mut tool, &ctx);
    let texts = tool.run_log.texts();
    let last = texts.last().map_or("", String::as_str);
    assert!(
        last.starts_with("Error - cannot create the output folder ")
            && last.contains(&folder.display().to_string()),
        "{last}"
    );
    assert!(root.join("blocker").is_file());
}

/// The entry `downs` places below the menu's top picked by the keyboard: the menu opened,
/// `downs` ArrowDowns moving focus onto it, Enter clicking it without the pointer. Returns
/// the Enter frame's `Intent` and the frame after's nodes, the menu's state then.
fn pick_by_keyboard(
    window: &mut Headless,
    ctx: &ToolContext,
    log: &RunLog,
    panel: &mut LogPanel,
    detail: &mut GridDetail,
    downs: usize,
) -> (Option<Intent>, Vec<accesskit::Node>) {
    let nodes = open_mode_menu(window, ctx, log, panel, detail);
    assert!(
        labeled(&nodes, "Open output folder"),
        "premise: the menu is open"
    );
    for _ in 0..downs {
        window.frame(vec![key(egui::Key::ArrowDown)], |ui| {
            show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
        });
    }
    let (intent, _) = window.frame(vec![key(egui::Key::Enter)], |ui| {
        show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
    });
    let nodes = window
        .frame(Vec::new(), |ui| {
            show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
        })
        .1;
    (intent, nodes)
}

// A pointer click closes a menu by itself; an entry picked by the keyboard is clicked
// without one, and only the entry's own close ends the menu then — a member arrowing to
// Copy report and pressing Enter would otherwise leave the list standing over the toolbar.
// TC-GUI-11
#[test]
fn a_menu_entry_picked_without_the_pointer_closes_its_menu() {
    let ctx = settings_only_context();
    let mut log = RunLog::default();
    log.append_test_line(Severity::Warning, "a line of the run's");
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();

    // Each pick's effect, the mode picks in an order that shows each relabel: Test output,
    // then Compile (the main part was reading Test output), then Compile for sideloading.
    for (pick, downs, mode) in [
        ("Test output", 3, Mode::Test),
        ("Compile", 1, Mode::Normal),
        ("Compile for sideloading", 2, Mode::Sideload),
    ] {
        let (_, nodes) = pick_by_keyboard(&mut window, &ctx, &log, &mut panel, &mut detail, downs);
        assert!(
            !labeled(&nodes, "Open output folder"),
            "{pick}: menu closed"
        );
        assert!(labeled(&nodes, pick), "{pick}: the main part reads it");
        assert_eq!(detail.mode, mode, "{pick}: the picked mode");
    }

    let (intent, nodes) = pick_by_keyboard(&mut window, &ctx, &log, &mut panel, &mut detail, 4);
    assert!(intent.is_none(), "the column asks for no intent");
    assert!(detail.picks.shown(), "the column shows");
    assert!(!labeled(&nodes, "Open output folder"), "menu closed");

    let (intent, nodes) = pick_by_keyboard(&mut window, &ctx, &log, &mut panel, &mut detail, 5);
    assert!(
        matches!(intent, Some(Intent::OpenOutputFolder)),
        "Open output folder's intent"
    );
    assert!(!labeled(&nodes, "Open output folder"), "menu closed");

    let (intent, nodes) = pick_by_keyboard(&mut window, &ctx, &log, &mut panel, &mut detail, 6);
    assert!(intent.is_none(), "Copy report asks for no intent");
    assert_eq!(
        window.copied.as_deref(),
        Some(log.report().as_str()),
        "the report is on the clipboard"
    );
    assert!(!labeled(&nodes, "Open output folder"), "menu closed");
}

#[test]
fn the_output_folder_is_resolved_and_created() {
    let temp = sandbox("view_compile_menu_output_folder");
    let root = temp.path();
    assert!(!root.join("output").exists(), "premise: no output/ yet");
    let ctx = tool_context(root, "");
    assert_eq!(
        crate::create_output_folder(&ctx).unwrap(),
        root.join("output")
    );
    assert!(root.join("output").is_dir(), "the folder was created");

    // An absolute `output_folder_path` stands alone.
    let elsewhere = root.join("elsewhere/custom");
    let ctx = tool_context(
        root,
        &format!(
            "[compiler]\noutput_folder_path = '{}'\n",
            elsewhere.display()
        ),
    );
    assert_eq!(crate::create_output_folder(&ctx).unwrap(), elsewhere);
    assert!(elsewhere.is_dir());
}

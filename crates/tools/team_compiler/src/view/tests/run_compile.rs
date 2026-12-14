//! The run cells' outcomes through a real compile: the window's Compile click, the
//! run's events placed on the grid's cells once the check after the run delivers
//! its rows.

use super::run_cells::{label_look, look};
use super::*;

/// `test`'s sandbox with `build`'s exports added, its PES installed, the window's first
/// check ended and the frame after it drawn: the state a Compile click starts from.
fn checked_window(
    test: &str,
    build: impl FnOnce(&Path),
) -> (
    ScratchFolder,
    ToolContext,
    Tool,
    Headless,
    Vec<egui::accesskit::Node>,
) {
    let temp = sandbox(test);
    let root = temp.path();
    install_pes(root);
    build(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    (temp, ctx, tool, window, nodes)
}

/// The Compile click on `nodes`, its run polled to its end and the check that end starts
/// finished: the state the run's outcomes are read from.
fn compile(
    window: &mut Headless,
    nodes: &[egui::accesskit::Node],
    tool: &mut Tool,
    ctx: &ToolContext,
) {
    click_labeled(window, nodes, "Compile", tool, ctx);
    assert!(tool.run_log.is_running(), "the Compile click started a run");
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
}

// TC-GUI-12
#[test]
fn a_compile_clicked_before_the_first_check_ends_keeps_its_outcomes() {
    let temp = sandbox("run_compile_before_check");
    let root = temp.path();
    install_pes(root);
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    // The window's first check held until the test releases it: the Compile click lands
    // while it runs, and the run's end asks for the check after it.
    let (release_check, until_check) = unbounded();
    tool.live_check = LiveCheck::in_flight(until_check, Vec::new());
    let mut window = Headless::new();
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));

    click_labeled(&mut window, &nodes, "Compile", &mut tool, &ctx);
    assert!(tool.run_log.is_running(), "the Compile click started a run");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    release_check.send(()).unwrap();
    finish_check(&mut tool, &ctx);
    // The layouts the check delivered are placed on the tick after they arrive.
    tool.tick(&ctx);

    let rows = tool.rows();
    assert_eq!(
        look(player(row(rows, "/egg/"), 5).unwrap()),
        (CellState::Done, None),
        "the outcomes the run's events queued land once the check after it delivers rows"
    );
}

// TC-GUI-12
#[test]
fn a_packed_exports_deep_finding_is_listed_once_after_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_deep_finding", |root| {
            list_teams(root);
            fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/deep/co Midcup Far.7z"),
                root.join("exports/co Midcup Far.7z"),
            )
            .unwrap();
        });
    let before = {
        let rows = tool.rows();
        look(player(row(rows, "/co/"), 5).unwrap())
    };
    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let cell = player(row(rows, "/co/"), 5).unwrap();
    let far = cell
        .messages
        .iter()
        .filter(|message| message.code.code.as_ref() == "vertex_too_far_from_origin")
        .count();
    assert_eq!(
        far,
        1,
        "the check's and the compile's same deep finding are listed once: {:?}",
        cell.messages
            .iter()
            .map(|message| message.code.code.as_ref())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        look(cell),
        (before.0, Some(Outline::Error)),
        "the cell keeps its check state under an Error ring"
    );
}

// TC-GUI-14
#[test]
fn a_dropped_export_stays_blocked_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_cells_dropped_export", |root| {
            add_player(root, "v Midcup Map", "03 - B");
        });
    let (v_player, v_label, egg_player) = {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        (
            look(player(v, 3).unwrap()),
            label_look(v),
            look(player(egg, 5).unwrap()),
        )
    };
    assert_eq!(
        v_player,
        (CellState::Blocked, None),
        "premise: /v/ is dropped"
    );
    assert_ne!(
        egg_player,
        (CellState::Done, None),
        "premise: 05 has no compile outcome yet"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        assert_eq!(look(player(egg, 5).unwrap()), (CellState::Done, None));
        assert_eq!(look(player(v, 3).unwrap()), v_player, "/v/ stays blocked");
        assert_eq!(label_look(v), v_label, "/v/'s label keeps its look");
    }

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let cell = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("03"))
        .expect("/v/'s player 03 cell");
    click_on(&mut window, cell, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(
        shows_text(
            &nodes,
            "Blocked: this export is skipped (team_name_unknown)"
        ),
        "the detail window names the export-level cause"
    );
}

// TC-GUI-14
#[test]
fn a_folder_with_a_drop_file_finding_ends_done_with_errors_through_a_compile() {
    let (_temp, ctx, mut tool, mut window, nodes) = checked_window("run_cells_drop_file", |root| {
        add_player(root, "egg Midcup Tracer", "07 - B");
        add_file(
            root,
            "egg Midcup Tracer/Players/05 - The Chad Stormworks Player/settings.toml",
            b"name = 5\n",
        );
    });
    let (player05, player07, label) = {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        (
            look(player(egg, 5).unwrap()),
            look(player(egg, 7).unwrap()),
            label_look(egg),
        )
    };
    assert_ne!(
        player05,
        (CellState::DoneWithErrors, None),
        "premise: 05 has no compile outcome yet"
    );
    assert_ne!(
        player07,
        (CellState::Done, None),
        "premise: 07 has no compile outcome yet"
    );
    assert_ne!(
        label,
        (CellState::DoneWithErrors, None),
        "premise: the label has no compile outcome yet"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        assert_eq!(
            look(player(egg, 5).unwrap()),
            (CellState::DoneWithErrors, None)
        );
        assert_eq!(look(player(egg, 7).unwrap()), (CellState::Done, None));
        assert_eq!(label_look(egg), (CellState::DoneWithErrors, None));
    }

    // The check's and the run's same finding are listed once on the cell.
    let rows = tool.rows();
    let cell = player(row(rows, "/egg/"), 5).unwrap();
    let dropped: Vec<&Message> = cell
        .messages
        .iter()
        .filter(|message| message.disposition == Disposition::DropFile)
        .collect();
    assert_eq!(
        dropped.len(),
        1,
        "the drop-file finding is listed once, not once per check and run: {:?}",
        cell.messages
            .iter()
            .map(|message| message.code.code.as_ref())
            .collect::<Vec<_>>()
    );
    let code = dropped[0].code.code.clone();

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let cell_node = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("05"))
        .expect("player 05's cell");
    click_on(&mut window, cell_node, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    // The window's text shows the finding, as the dropped-export test reads its
    // window: the cell's own list above already counts it once.
    assert!(
        nodes
            .iter()
            .filter_map(|node| node.value())
            .any(|text| text.contains(code.as_ref())),
        "the detail window shows the finding"
    );
}

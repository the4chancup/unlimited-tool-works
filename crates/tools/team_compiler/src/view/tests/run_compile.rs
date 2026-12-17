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
    let nodes = first_check(&mut tool, &ctx, &mut window);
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
        let cell = player(row(rows, "/co/"), 5).unwrap();
        assert_eq!(
            cell.messages
                .iter()
                .filter(|message| { message.code.code.as_ref() == "vertex_too_far_from_origin" })
                .count(),
            1,
            "premise: the check listed the deep finding once"
        );
        look(cell)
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
            add_kit(root, "v Midcup Map", "g1");
        });
    let (v_cells, v_label) = {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        (
            [player(v, 3), portraits(v), kit(v, 0)].map(|cell| look(cell.unwrap())),
            label_look(v),
        )
    };
    assert_eq!(
        v_cells,
        [(CellState::Blocked, None); 3],
        "premise: /v/ is dropped, its player, portraits and kit cells blocked"
    );

    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let v = row(rows, "/v/");
        let egg = row(rows, "/egg/");
        assert_eq!(look(player(egg, 5).unwrap()), (CellState::Done, None));
        assert_eq!(look(kit(egg, 0).unwrap()), (CellState::Done, None));
        assert_eq!(
            [player(v, 3), portraits(v), kit(v, 0)].map(|cell| look(cell.unwrap())),
            v_cells,
            "/v/ stays blocked: no task of it ran"
        );
        assert_eq!(label_look(v), v_label, "/v/'s label keeps its look");
    }

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let cell = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("03"))
        .expect("/v/'s player 03 cell");
    let nodes = click_on(&mut window, cell, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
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
    let code = {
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
            "premise: the check listed the drop-file finding once: {:?}",
            cell.messages
                .iter()
                .map(|message| message.code.code.as_ref())
                .collect::<Vec<_>>()
        );
        dropped[0].code.code.clone()
    };
    compile(&mut window, &nodes, &mut tool, &ctx);
    {
        let rows = tool.rows();
        let egg = row(rows, "/egg/");
        assert_eq!(
            look(player(egg, 5).unwrap()),
            (CellState::DoneWithErrors, None)
        );
        assert_eq!(look(player(egg, 7).unwrap()), (CellState::Done, None));
        assert_eq!(look(kit(egg, 0).unwrap()), (CellState::Done, None));
        assert_eq!(label_look(egg), (CellState::DoneWithErrors, None));
    }

    // The check's and the run's same finding are listed once on the cell.
    let rows = tool.rows();
    let cell = player(row(rows, "/egg/"), 5).unwrap();
    let listed = cell
        .messages
        .iter()
        .filter(|message| message.code.code.as_ref() == code.as_ref())
        .count();
    assert_eq!(
        listed,
        1,
        "the drop-file finding is listed once, not once per check and run: {:?}",
        cell.messages
            .iter()
            .map(|message| message.code.code.as_ref())
            .collect::<Vec<_>>()
    );

    let occurrences = |nodes: &[accesskit::Node]| {
        nodes
            .iter()
            .filter(|node| {
                node.value()
                    .is_some_and(|text| text.contains(code.as_ref()))
            })
            .count()
    };
    // The log reaches its end on the frame after its lines arrive, and the text of a line scrolled
    // out of view is in no node: counted on the first frame, the finding's line may be gone by the
    // click.
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let before_click = occurrences(&nodes);
    let cell_node = nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("05"))
        .expect("player 05's cell");
    let nodes = click_on(&mut window, cell_node, |window, events| {
        window.frame(events, |ui| tool.view(ui, &ctx)).1
    });
    // The log holds the code too, so only a window opened by the click raises the count.
    assert!(
        occurrences(&nodes) > before_click,
        "the detail window shows the finding"
    );
}

// TC-GUI-12
#[test]
fn an_export_copied_in_after_the_last_check_keeps_its_outcomes() {
    let (temp, ctx, mut tool, mut window, nodes) =
        checked_window("run_compile_late_export", list_teams);
    let root = temp.path();
    {
        let rows = tool.rows();
        assert!(
            !rows.iter().any(|row| row.label.text == "/co/"),
            "premise: the check has no /co/ row before the late export"
        );
    }
    add_player(root, "co Midcup Late", "05 - A");
    add_kit(root, "co Midcup Late", "g1");
    complete(&root.join("exports/co Midcup Late"), PesVersion::Pes21, &[]);

    compile(&mut window, &nodes, &mut tool, &ctx);

    let rows = tool.rows();
    let co = row(rows, "/co/");
    assert_eq!(
        look(player(co, 5).unwrap()),
        (CellState::Done, None),
        "the late export's player cell shows its compile's outcome"
    );
    assert_eq!(
        look(kit(co, 0).unwrap()),
        (CellState::Done, None),
        "the late export's kit cell shows its compile's outcome"
    );
}

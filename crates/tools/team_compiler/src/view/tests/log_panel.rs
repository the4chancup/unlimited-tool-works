//! The log panel: a line arriving while it is scrolled to the bottom keeps the
//! last line in view; the check's findings come first, each line acting for its cell.

use crate::testing::ScratchFolder;

use super::grid::opened;
use super::*;

/// The log body's scroll offset: its `scroll_area::State` under the id the
/// panel's `id_salt` chain builds — the view's own id, the open dock panel's
/// resolved id (egui 0.37 salts the panel's child scope with it: the parent
/// scope salted by the tool's own id), the panel frame's `child` content salt,
/// the body frame's, then the dock id's `body` child salt (`studio_core`'s
/// `widgets/log_panel.rs`).
fn scroll_offset(ctx: &egui::Context) -> f32 {
    let top = view_id();
    let id = top
        .with(egui::IdSalt::new(top.with(egui::Id::unique(TOOL_ID))))
        .with(egui::IdSalt::new("child"))
        .with(egui::IdSalt::new("child"))
        .with(egui::IdSalt::new(egui::Id::unique(TOOL_ID).with("body")));
    egui::scroll_area::State::load(ctx, id)
        .map(|state| state.clamped_offset().y)
        .expect("the log body's scroll area")
}

// TC-GUI-03
#[test]
fn a_log_line_arriving_keeps_the_scroll_area_at_the_bottom() {
    let ctx = settings_only_context();
    let mut log = RunLog::default();
    let lines: Vec<String> = (1..=40).map(|line| format!("log line {line}")).collect();
    log.append_test_lines(&lines.iter().map(String::as_str).collect::<Vec<_>>());
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    // The log overflows the panel's body: stuck to the end, the offset is off the top.
    window.frame(Vec::new(), |ui| {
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
    let before = scroll_offset(&window.ctx);
    assert!(before > 0.0, "stuck to the bottom of a log that overflows");
    // A line arrives: the offset grows with the content, the last line still shown.
    log.append_test_lines(&["log line 41"]);
    window.frame(Vec::new(), |ui| {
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
    let after = scroll_offset(&window.ctx);
    assert!(
        after > before,
        "the bottom follows new lines: {after} vs {before}"
    );
}

/// /co/'s export with a disallowed file in player 03's folder and an orphaned shared boots
/// folder, the sandbox's /egg/, and a referee export whose folder backing slots 01 and 35
/// holds a disallowed file.
fn check_sandbox(name: &str) -> ScratchFolder {
    let temp = sandbox(name);
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_file(root, "co Midcup Map/Players/03 - B/notes.exe", b"");
    add_file(root, "co Midcup Map/Boots/Solo/boots.fmdl", b"");
    add_file(root, "refs Cup/players.txt", b"01 A\n02 B\n35 A\n");
    add_player(root, "refs Cup", "A");
    add_player(root, "refs Cup", "B");
    add_file(root, "refs Cup/Players/A/notes.exe", b"");
    temp
}

#[test]
fn the_log_holds_the_check_s_findings_ahead_of_a_compile_s_lines() {
    let temp = check_sandbox("view_log_check_lines");
    let root = temp.path();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    // Row by row, each row's label, then its cells left to right; the referee folder's
    // finding once, for slot 01.
    let weights = |at: &str, file: &str, count: u16| {
        format!("fmdl_weights_not_normalized at {at} (file={file}, count={count})")
    };
    let player = "Players/05 - The Chad Stormworks Player";
    let check = [
        "Warning - /co/ - shared_folder_orphaned at Boots/Solo: folder left out".to_owned(),
        "Info - /co/ - export_identified (team=/co/, id=714)".to_owned(),
        "Error - /co/ - file_type_disallowed at Players/03 - B (file=notes.exe, case=unknown): folder left out"
            .to_owned(),
        "Info - /egg/ - export_identified (team=/egg/, id=792)".to_owned(),
        format!("Info - /egg/ - {}", weights(player, "boots.fmdl", 1662)),
        format!("Info - /egg/ - {}", weights(player, "fcl_hair.fmdl", 1662)),
        format!("Info - /egg/ - {}", weights(player, "glove_l.fmdl", 2)),
        "Info - /refs/ - export_identified (team=referees)".to_owned(),
        "Warning - /refs/ - file_not_used (file=Players/B/portrait.dds)".to_owned(),
        "Error - /refs/ - file_type_disallowed at Players/A (file=notes.exe, case=unknown): folder left out"
            .to_owned(),
        format!(
            "Info - /refs/ - {}",
            weights("Players/B", "boots.fmdl", 1662)
        ),
        format!(
            "Info - /refs/ - {}",
            weights("Players/B", "fcl_hair.fmdl", 1662)
        ),
        format!(
            "Info - /refs/ - {}",
            weights("Players/B", "glove_l.fmdl", 2)
        ),
    ];
    assert_eq!(tool.run_log.texts(), check);

    tool.run_log
        .start_compile(&ctx, crate::cli::Mode::Normal, Vec::new, &Arc::default());
    assert_eq!(tool.run_log.texts(), check, "a Compile keeps them");
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    let texts = tool.run_log.texts();
    assert!(texts.len() > check.len(), "premise: the run logged lines");
    assert_eq!(texts[..check.len()], check, "the check's lines first");
    let run = texts[check.len()..].to_vec();

    // A later check's lines replace them, ahead of the run's.
    finish_check(&mut tool, &ctx);
    add_file(root, "co Midcup Map/Players/03 - B/setup.exe", b"");
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let mut later = check.to_vec();
    later.insert(
        3,
        "Error - /co/ - file_type_disallowed at Players/03 - B (file=setup.exe, case=unknown): folder left out"
            .to_owned(),
    );
    later.extend(run);
    assert_eq!(tool.run_log.texts(), later);
}

// A check's finding is headed by its row's label; a run's lines by their export's file
// name when the check had no row for it (the export arrived after the check).
// TC-GUI-34
#[test]
fn the_log_heads_a_check_s_lines_with_the_label_and_a_run_s_with_the_file_name() {
    let temp = sandbox("view_log_tc_gui_34");
    let root = temp.path();
    list_teams(root);
    // A `Full` export's player with no portrait: `portrait_missing`, a Warning on the
    // player's folder.
    complete(
        &root.join("exports/co Full Spring"),
        PesVersion::Pes21,
        &[Requirement::Portraits],
    );
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(
        drawn_line(&nodes, "Warning - /co/ - ", " at Players/03 - A (slot=03)"),
        "the check's line drawn, headed by the row's label"
    );
    let texts = tool.run_log.texts();
    assert!(
        texts.contains(&"Warning - /co/ - portrait_missing at Players/03 - A (slot=03)".to_owned()),
        "{texts:?}"
    );

    // Added after the check: the grid has no row for `a Midcup Grid`, so its run lines
    // are headed by its file name, not a label.
    add_player(root, "a Midcup Grid", "03 - B");
    tool.run_log
        .start_compile(&ctx, crate::cli::Mode::Normal, Vec::new, &Arc::default());
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(
        drawn_line(&nodes, "Info - a Midcup Grid - ", " (team=/a/, id=702)"),
        "an unrowed export's run line drawn, headed by its file name"
    );
    let texts = tool.run_log.texts();
    assert!(
        texts.contains(&"Info - a Midcup Grid - export_identified (team=/a/, id=702)".to_owned()),
        "an unrowed export's run lines take its file name: {texts:?}"
    );
}

// The staging folder an interrupted upgrade leaves is no export, but the check reports it
// as `check` does, after the exports' lines.
#[test]
fn a_check_reports_an_interrupted_upgrade_s_staging_folder() {
    let temp = sandbox("view_log_upgrade_unfinished");
    let root = temp.path();
    let staging = root.join("exports").join("co Full Spring.upgrading");
    fs::create_dir(&staging).unwrap();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let texts = tool.run_log.texts();
    assert_eq!(
        texts.last(),
        Some(&format!(
            "Warning - export_upgrade_unfinished (path={})",
            staging.display()
        ))
    );
}

// An exports folder with no export is the run's own warning, `no_exports_found`.
#[test]
fn a_check_of_an_empty_exports_folder_reports_no_exports_found() {
    let temp = sandbox("view_log_no_exports");
    let root = temp.path();
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    assert_eq!(
        tool.run_log.texts(),
        [format!(
            "Warning - no_exports_found (folder={})",
            root.join("exports").display()
        )]
    );
}

/// The view over a check's `rows`, its log holding their lines, drawn a frame at a time.
struct Scene {
    window: Headless,
    ctx: ToolContext,
    /// The receiving end of `ctx`'s shell requests, for a click's ask of the shell.
    requests: Receiver<ShellRequest>,
    log: RunLog,
    panel: LogPanel,
    detail: GridDetail,
    rows: Vec<Row>,
}

impl Scene {
    fn new(rows: Vec<Row>) -> Scene {
        let mut log = RunLog::default();
        log.set_check(&rows, &[]);
        let (ctx, _settings, requests) =
            tool_context_with_settings(Path::new("exe"), PesVersion::Pes21);
        Scene {
            window: Headless::new(),
            ctx,
            requests,
            log,
            panel: LogPanel::new(TOOL_ID),
            detail: GridDetail::new(),
            rows,
        }
    }

    /// One frame with `events`; its nodes.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<accesskit::Node> {
        let Scene {
            window,
            ctx,
            log,
            panel,
            detail,
            rows,
            ..
        } = self;
        window
            .frame(events, |ui| {
                show(ui, ctx, log, panel, rows, Checking::NoRow, detail)
            })
            .1
    }

    /// Idle frames past the detail window's hover delay, 0.15 s: twelve of a 60th of a
    /// second, egui's default frame time. The last one's nodes.
    fn rest(&mut self) -> Vec<accesskit::Node> {
        for _ in 0..11 {
            self.frame(Vec::new());
        }
        self.frame(Vec::new())
    }

    /// A click at `at`; the nodes of the frame after the release.
    fn click(&mut self, at: egui::Pos2) -> Vec<accesskit::Node> {
        self.frame(press(at));
        self.frame(release(at));
        self.frame(Vec::new())
    }

    /// The rectangles the last frame stroked in the selection colour, 2 points wide: the
    /// outline a line's click draws.
    fn outlines(&self) -> Vec<egui::Rect> {
        let colour = self
            .window
            .ctx
            .global_style()
            .visuals
            .selection
            .stroke
            .color;
        self.window
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(rect)
                    if rect.stroke.color == colour && rect.stroke.width == 2.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect()
    }
}

/// Where a click lands on the log line whose text after its code starts with `rest`.
fn on_line(nodes: &[accesskit::Node], rest: &str) -> egui::Pos2 {
    centre(
        nodes
            .iter()
            .find(|node| node.value().is_some_and(|text| text.starts_with(rest)))
            .unwrap_or_else(|| panic!("no log line goes on {rest:?}")),
    )
}

/// Where a click lands on the drawn log line whose head reads `head` and whose text after
/// the code reads `rest`, on one row: a line is drawn as its head's label, its code's link,
/// then the rest's label, so one line's nodes share a row's height. An export's run
/// lines all carry the same head, which a bare text match cannot place on the line the
/// `rest` is on. `None` when no such line is drawn.
fn line_at(nodes: &[accesskit::Node], head: &str, rest: &str) -> Option<egui::Pos2> {
    let rects = |text: &str| -> Vec<egui::Rect> {
        nodes
            .iter()
            .filter(|node| node.value() == Some(text))
            .filter_map(node_rect)
            .collect()
    };
    rects(head).iter().find_map(|head| {
        rects(rest)
            .into_iter()
            .find(|rest| (head.center().y - rest.center().y).abs() < 4.0)
            .map(|rest| rest.center())
    })
}

/// Whether the drawn log holds the line `line_at` finds.
fn drawn_line(nodes: &[accesskit::Node], head: &str, rest: &str) -> bool {
    line_at(nodes, head, rest).is_some()
}

// TC-GUI-15
#[test]
fn a_warning_line_opens_its_cell_s_window_on_hover_and_a_click_outlines_and_pins_it() {
    let temp = sandbox("view_log_line_cells");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_kit(root, "co Midcup Map", "p1 - Home");
    add_file(root, "co Midcup Map/Kits/p1 - Home/icon_99", b"");
    let mut scene = Scene::new(checked_rows(root));
    scene.frame(Vec::new());
    let nodes = scene.frame(Vec::new());
    assert!(!shows_text(&nodes, "/co/ K1"), "premise: no window open");
    let kit_line = on_line(&nodes, " at Kits/p1 - Home");

    // The pointer rests on the line, away from the grid.
    let nodes = scene.frame(vec![egui::Event::PointerMoved(kit_line)]);
    assert!(!shows_text(&nodes, "/co/ K1"), "not before the delay");
    assert!(shows_text(&scene.rest(), "/co/ K1"), "open on its kit");
    assert!(scene.outlines().is_empty(), "no outline from a hover");

    // A click outlines the kit and pins its window.
    let nodes = scene.click(kit_line);
    assert!(shows_text(&nodes, "/co/ K1"));
    button(&nodes, "📌");
    assert_eq!(scene.outlines(), [cell_rect(&nodes, "K1")]);

    // A second click closes the window, and the outline stays.
    let nodes = scene.click(kit_line);
    assert!(!shows_text(&nodes, "/co/ K1"), "closed");
    assert_eq!(scene.outlines(), [cell_rect(&nodes, "K1")]);

    // A line about the export as a whole opens the team label's window.
    let identified = on_line(&nodes, " (team=/co/, id=714)");
    scene.frame(vec![egui::Event::PointerMoved(identified)]);
    assert!(
        shows_text(&scene.rest(), "co Midcup Map"),
        "the label's window"
    );

    // That line is an Info, which takes no click: the outline stays on the kit.
    let nodes = scene.click(identified);
    assert_eq!(scene.outlines(), [cell_rect(&nodes, "K1")]);
    assert!(
        nodes.iter().all(|node| node.label() != Some("📌")),
        "no pin"
    );
}

// TC-GUI-15
#[test]
fn an_error_line_s_click_outlines_its_cell_and_pins_its_window() {
    let temp = sandbox("view_log_error_line");
    let root = temp.path();
    list_teams(root);
    add_player(root, "co Midcup Map", "03 - B");
    add_file(root, "co Midcup Map/Players/03 - B/notes.exe", b"");
    let mut scene = Scene::new(checked_rows(root));
    scene.frame(Vec::new());
    let nodes = scene.frame(Vec::new());
    assert!(!shows_text(&nodes, "/co/ 03"), "premise: no window open");
    let error_line = on_line(&nodes, " at Players/03 - B");

    let nodes = scene.click(error_line);
    assert!(shows_text(&nodes, "/co/ 03"), "the player's window");
    button(&nodes, "📌");
    assert_eq!(scene.outlines(), [cell_rect(&nodes, "03")]);
}

/// The Compiler's whole view over a sandbox, drawn a frame at a time, its file manager
/// replaced by a recorder.
struct ToolScene {
    temp: ScratchFolder,
    ctx: ToolContext,
    tool: Tool,
    window: Headless,
    /// What the view handed the file manager, in order.
    opened: Arc<Mutex<Vec<Open>>>,
}

impl ToolScene {
    /// The view over the sandbox `name`, once `exports` has added its exports to the
    /// sandbox's folder and the first check has ended: the scene and that frame's nodes.
    fn new(name: &str, exports: impl FnOnce(&Path)) -> (ToolScene, Vec<accesskit::Node>) {
        let temp = sandbox(name);
        list_teams(temp.path());
        exports(temp.path());
        let ctx = tool_context(temp.path(), "");
        let mut tool = Tool::new();
        let opened = Arc::new(Mutex::new(Vec::new()));
        let record = opened.clone();
        tool.detail.file_manager =
            Box::new(move |open: &Open| record.lock().unwrap().push(open.clone()));
        let mut window = Headless::new();
        let nodes = first_check(&mut tool, &ctx, &mut window);
        let scene = ToolScene {
            temp,
            ctx,
            tool,
            window,
            opened,
        };
        (scene, nodes)
    }

    /// One frame with `events`; its nodes.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<accesskit::Node> {
        let ToolScene {
            window, tool, ctx, ..
        } = self;
        window.frame(events, |ui| tool.view(ui, ctx)).1
    }

    /// A right-click at `at`: the secondary button pressed and released there, then the
    /// frame after, whose nodes it returns.
    fn right_click(&mut self, at: egui::Pos2) -> Vec<accesskit::Node> {
        let secondary = egui::PointerButton::Secondary;
        self.frame(vec![
            egui::Event::PointerMoved(at),
            pointer_button(at, secondary, true),
        ]);
        self.frame(vec![pointer_button(at, secondary, false)]);
        self.frame(Vec::new())
    }

    /// A click on the widget `nodes` holds labelled `label`; the frame after's nodes.
    fn click_labeled(&mut self, nodes: &[accesskit::Node], label: &str) -> Vec<accesskit::Node> {
        let ToolScene {
            window, tool, ctx, ..
        } = self;
        click_labeled(window, nodes, label, tool, ctx)
    }

    /// What the file manager was handed, each as `opened` gives it.
    fn opened(&self) -> Vec<Option<(&'static str, PathBuf)>> {
        let opened_all = self.opened.lock().unwrap();
        opened_all.iter().map(|open| opened(Some(open))).collect()
    }
}

/// A `Full` export, `co Full Spring`, whose player 03 - A has no portrait:
/// `portrait_missing`, a Warning on his folder.
fn player_without_portrait(root: &Path) {
    complete(
        &root.join("exports/co Full Spring"),
        PesVersion::Pes21,
        &[Requirement::Portraits],
    );
}

/// The player-warning line's right-click menu over `scene`, its `Open folder` entry
/// asserted drawn: the scene both Open-folder picks start from.
fn open_folder_menu(scene: &mut ToolScene, nodes: &[accesskit::Node]) {
    let nodes = scene.right_click(on_line(nodes, " at Players/03 - A"));
    assert!(labeled(&nodes, "Open folder"), "the line's menu");
}

/// Asserts the file manager was handed player 03 - A's folder alone, once: what the
/// line's Open folder asks for.
fn opened_player_folder(scene: &ToolScene) {
    let folder = scene
        .temp
        .path()
        .join("exports/co Full Spring/Players/03 - A");
    assert_eq!(scene.opened(), [opened(Some(&Open::Folder(folder)))]);
}

// TC-GUI-35
#[test]
fn a_player_s_warning_line_opens_his_folder_from_its_menu_and_no_window_while_it_is_up() {
    let (mut scene, nodes) = ToolScene::new("view_log_menu_folder", player_without_portrait);
    open_folder_menu(&mut scene, &nodes);
    // Past the delay after which a line the pointer rests on opens its cell's window:
    // twelve frames of a 60th of a second, egui's default frame time.
    let mut nodes = scene.frame(Vec::new());
    for _ in 0..11 {
        nodes = scene.frame(Vec::new());
    }
    assert!(
        !shows_text(&nodes, "/co/ 03"),
        "no window while the menu is up"
    );
    let nodes = scene.click_labeled(&nodes, "Open folder");
    opened_player_folder(&scene);
    assert!(!labeled(&nodes, "Open folder"), "the menu closed");
}

// The same pick by the keyboard: a right-click's menu has one entry, so one ArrowDown
// focuses it and Enter clicks it without the pointer — a member doing so would otherwise
// leave the menu standing, its Open folder still offering the folder it already opened.
// TC-GUI-35
#[test]
fn the_log_line_s_open_folder_picked_without_the_pointer_closes_its_menu() {
    let (mut scene, nodes) = ToolScene::new("view_log_menu_kb_folder", player_without_portrait);
    open_folder_menu(&mut scene, &nodes);
    scene.frame(vec![key(egui::Key::ArrowDown)]);
    scene.frame(vec![key(egui::Key::Enter)]);
    let nodes = scene.frame(Vec::new());
    opened_player_folder(&scene);
    assert!(!labeled(&nodes, "Open folder"), "the menu closed");
}

// TC-GUI-35
#[test]
fn an_archive_s_line_opens_the_folder_holding_it_with_the_archive_selected() {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources/egg Midcup Tracer.zip");
    let (mut scene, nodes) = ToolScene::new("view_log_menu_archive", |root| {
        fs::copy(&fixture, root.join("exports/co Midcup Tracer.zip")).unwrap();
    });
    let line = line_at(&nodes, "Info - /co/ - ", " (team=/co/, id=714)")
        .expect("the archive's export_identified line");
    let nodes = scene.right_click(line);
    let ToolScene {
        window, tool, ctx, ..
    } = &mut scene;
    tooltip_is(
        window,
        button(&nodes, "Open folder"),
        "Opens the folder holding this archive",
        |window, events| window.frame(events, |ui| tool.view(ui, ctx)).1,
    );
    scene.click_labeled(&nodes, "Open folder");
    let archive = scene.temp.path().join("exports/co Midcup Tracer.zip");
    assert_eq!(scene.opened(), [opened(Some(&Open::Select(archive)))]);
}

/// The link `nodes` draw for a log line's message code `code`.
fn code_link<'a>(nodes: &'a [accesskit::Node], code: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Link)
        .find(|node| node.label() == Some(code))
        .unwrap_or_else(|| panic!("the code {code:?}'s link in the log"))
}

// TC-GUI-35
#[test]
fn a_right_click_on_a_player_s_warning_line_s_code_opens_its_menu() {
    let (mut scene, nodes) = ToolScene::new("view_log_menu_code", player_without_portrait);
    let nodes = scene.right_click(centre(code_link(&nodes, "portrait_missing")));
    assert!(labeled(&nodes, "Open folder"), "the line's menu");
}

// TC-GUI-35
#[test]
fn a_run_s_finding_line_on_a_player_s_folder_opens_no_menu() {
    let (mut scene, _) = ToolScene::new("view_log_menu_run", |_| {});
    // Added after the first check, so the run's lines are headed by the export's file
    // name, and the check the run ends with heads its own by the row's label.
    player_without_portrait(scene.temp.path());
    let ToolScene { ctx, tool, .. } = &mut scene;
    tool.run_log
        .start_compile(ctx, crate::cli::Mode::Normal, Vec::new, &Arc::default());
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    finish_check(tool, ctx);
    let finding = "portrait_missing at Players/03 - A (slot=03)";
    let texts = tool.run_log.texts();
    assert!(
        texts.contains(&format!("Warning - /co/ - {finding}")),
        "premise: the check's line on the same folder, which acts for its cell: {texts:?}"
    );
    // The run's line stands too far above the log's last line to be in view: the
    // Warnings chip leaves few enough lines for all of them to show.
    let nodes = scene.frame(Vec::new());
    let nodes = scene.click_labeled(&nodes, "Warnings");
    let line = line_at(
        &nodes,
        "Warning - co Full Spring - ",
        " at Players/03 - A (slot=03)",
    )
    .unwrap_or_else(|| panic!("the run's finding line drawn: {texts:?}"));
    let nodes = scene.right_click(line);
    assert!(!labeled(&nodes, "Open folder"), "no menu");
}

// TC-GUI-24
#[test]
fn a_double_click_on_a_player_cell_hands_the_file_manager_his_folder() {
    let (mut scene, nodes) = ToolScene::new("view_log_double_click", player_without_portrait);
    let at = cell_rect(&nodes, "03").center();
    for events in [press(at), release(at), press(at), release(at)] {
        scene.frame(events);
    }
    let folder = scene
        .temp
        .path()
        .join("exports/co Full Spring/Players/03 - A");
    assert_eq!(scene.opened(), [opened(Some(&Open::Folder(folder)))]);
}

// A finding line's code is a link: the click reaches the shell as a request to open
// the help at that message.
#[test]
fn a_log_line_s_code_link_asks_the_shell_for_the_help() {
    let temp = check_sandbox("view_log_code_link");
    let root = temp.path();
    let mut scene = Scene::new(checked_rows(root));
    let nodes = scene.frame(Vec::new());
    let at = centre(code_link(&nodes, "shared_folder_orphaned"));
    scene.click(at);
    assert_eq!(
        scene.requests.try_recv(),
        Ok(ShellRequest::OpenHelp(HelpTarget::message(
            &finding("shared_folder_orphaned", Severity::Warning).code
        )))
    );
}

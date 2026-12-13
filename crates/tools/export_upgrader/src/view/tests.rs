//! The window's headless tests: one egui context with AccessKit on and
//! `studio_core::theme` installed, run a frame at a time — the Compiler's
//! `view/tests.rs` harness modelled small, sharing it across crates being
//! outside this slice. A `ToolContext` whose `Settings` the test keeps, so it
//! can change the version or `exports_folder_path`; `exe_dir` the test's
//! scratch root; its requests receiver kept, so a test reads what a click
//! asked of the shell.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use egui::accesskit;
use pes_version::PesVersion;
use studio_core::{
    ActionEffect, AppPaths, NoticeKind, Settings, ShellRequest, StudioTool, ToolContext,
};

use crate::Tool;
use crate::test_support::scratch;

/// A headless window: one egui context with AccessKit on and animations off,
/// run a frame at a time; the last frame's repaint ask and painted shapes.
struct Headless {
    ctx: egui::Context,
    /// The last frame's ask for the next repaint: `Duration::MAX` when nothing asked.
    repaint_delay: Duration,
    /// The last frame's painted shapes.
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Headless {
    fn new() -> Headless {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // The window draws with these fonts and style; the test measures
        // what a member sees, whichever crates the build unifies.
        studio_core::theme::install(&ctx);
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        Headless {
            ctx,
            repaint_delay: Duration::MAX,
            shapes: Vec::new(),
        }
    }

    /// Runs one frame of `contents` on a 1280 by 780 screen with `events` as
    /// its input; returns what `contents` returned and the frame's AccessKit
    /// nodes, and keeps its shapes and repaint ask.
    fn frame<R>(
        &mut self,
        events: Vec<egui::Event>,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, Vec<accesskit::Node>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 780.0),
            )),
            events,
            ..Default::default()
        };
        let mut result = None;
        let mut output = self.ctx.run_ui(input, |ui| result = Some(contents(ui)));
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        self.repaint_delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .expect("every frame produces the root viewport")
            .repaint_delay;
        self.shapes = std::mem::take(&mut output.shapes);
        // Nothing renders here, so the frame's texture deltas are dropped on purpose.
        output.drop_without_applying_deltas();
        let nodes = update.nodes.into_iter().map(|(_, node)| node).collect();
        (result.expect("run_ui calls the closure"), nodes)
    }
}

/// The window under test and what it stands on: the scratch root that is the
/// executable's folder, the Documents folder discovery walks, the context
/// whose settings the test keeps, the requests receiver, the tool and the
/// headless window.
struct Window {
    root: PathBuf,
    documents: PathBuf,
    ctx: ToolContext,
    settings: Arc<Mutex<Settings>>,
    requests: Receiver<ShellRequest>,
    tool: Tool,
    window: Headless,
}

/// A window whose `exe_dir` is `test`'s scratch root and whose save discovery
/// walks its `Documents` folder, `version` selected.
fn open(test: &str, version: PesVersion) -> Window {
    let root = scratch(test);
    let documents = root.join("Documents");
    let mut settings = Settings::parse("").unwrap();
    settings.common.pes_version = version;
    let (events_tx, _events_rx) = unbounded();
    let (requests_tx, requests_rx) = unbounded();
    let settings = Arc::new(Mutex::new(settings));
    let ctx = ToolContext::new(
        settings.clone(),
        AppPaths {
            exe_dir: root.clone(),
            data_dir: Some(root.join("data")),
        },
        events_tx,
        requests_tx,
    );
    Window {
        root,
        documents: documents.clone(),
        ctx,
        settings,
        requests: requests_rx,
        tool: Tool::with_documents(documents),
        window: Headless::new(),
    }
}

/// One frame of the window's view with `events`; its AccessKit nodes.
fn draw(w: &mut Window, events: Vec<egui::Event>) -> Vec<accesskit::Node> {
    w.window.frame(events, |ui| w.tool.view(ui, &w.ctx)).1
}

/// One empty frame of the window's view.
fn draw_empty(w: &mut Window) -> Vec<accesskit::Node> {
    draw(w, Vec::new())
}

/// `tool.tick` alone, the run's poll a frame of the real window would give it.
fn tick(w: &mut Window) {
    w.tool.tick(&w.ctx);
}

/// `tick` until the run has ended, bounded: a test fails, it never hangs.
fn tick_until_done(w: &mut Window) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while w.tool.run.is_some() {
        assert!(Instant::now() < deadline, "the run did not end in 120 s");
        tick(w);
    }
}

/// `name`'s fixture folder (`tests/fixtures/<name>`) copied into `old_exports`,
/// then completed for a clean upgrade (`test_support::complete_old`).
fn old_export(w: &Window, name: &str) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy_dir(&from, &w.root.join("old_exports").join(name));
    crate::test_support::complete_old(&w.root.join("old_exports").join(name));
}

/// A minimal old export of `team` at `old_exports/<name>`, as `tests/cli`'s
/// `old_export` makes one, completed for a clean upgrade but for what the
/// team check refuses.
fn minimal_old_export(w: &Window, name: &str, team: &str) {
    let folder = w.root.join("old_exports").join(name);
    fs::create_dir_all(folder.join("Other")).unwrap();
    fs::write(folder.join("Other/readme.txt"), b"x").unwrap();
    fs::write(folder.join("co Note.txt"), crate::test_exports::note(team)).unwrap();
    crate::test_support::complete_old(&folder);
}

/// `version`'s fixture save at the game's own layout under `documents`
/// (`<documents>/KONAMI/<game folder>[/<account>]/save/<file>`), as
/// `save_editor`'s `game_save_at` places it; `account` the account folder's
/// name where the version keeps them, `None` the tests' `444444444444444444`.
fn game_save(documents: &Path, version: PesVersion, account: Option<&str>) -> PathBuf {
    let layout = pes_savefile::discovery::save_layout(version);
    let mut path = documents.join("KONAMI").join(layout.game_folder);
    if layout.account_folders {
        path.push(account.unwrap_or("444444444444444444"));
    }
    path.push("save");
    path.push(layout.file_name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, pes_savefile::fixture_save(version)).unwrap();
    path
}

/// Copies the folder `from` to `to`, recursively.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Every file below `folder` as `(relative path, bytes)`, sorted: two output
/// folders compare equal only when every file matches.
fn tree(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    if folder.is_dir() {
        collect(folder, folder, &mut out);
    }
    out.sort();
    out
}

/// `tree`'s walk: each file below `folder` named from `root`.
fn collect(root: &Path, folder: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(root, &path, out);
        } else {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, fs::read(&path).unwrap()));
        }
    }
}

/// The node of the button labeled `label`.
fn button<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| node.label() == Some(label))
        .unwrap_or_else(|| panic!("no widget labeled {label:?}"))
}

/// Whether `node`'s button is drawn selected: egui's `Button::selected`
/// reaches AccessKit as `toggled`.
fn toggled(node: &accesskit::Node) -> bool {
    node.toggled() == Some(accesskit::Toggled::True)
}

/// The window's one text field: the Save field's node.
fn save_field(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let fields: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::TextInput)
        .collect();
    assert_eq!(fields.len(), 1, "the window has one text field");
    fields[0]
}

/// The centre of a node's bounds, where a click lands.
fn centre(node: &accesskit::Node) -> egui::Pos2 {
    let bounds = node.bounds().expect("a widget has bounds");
    egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    )
}

/// `button` went down (or came up) at `pos`.
fn pointer_button(pos: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: egui::Modifiers::default(),
    }
}

/// The pointer moved to `pos` and the primary button went down there.
fn press(pos: egui::Pos2) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        pointer_button(pos, egui::PointerButton::Primary, true),
    ]
}

/// The primary button came up at `pos`: egui reports the click on this frame.
fn release(pos: egui::Pos2) -> Vec<egui::Event> {
    vec![pointer_button(pos, egui::PointerButton::Primary, false)]
}

/// A click on `node`: the press frame, the release frame, and the frame after,
/// which shows what the click changed; that frame's nodes it returns.
fn click(w: &mut Window, node: &accesskit::Node) -> Vec<accesskit::Node> {
    let at = centre(node);
    draw(w, press(at));
    draw(w, release(at));
    draw_empty(w)
}

/// `text` typed into the Save field: the field clicked to focus it, then the
/// text event; the frame after's nodes.
fn type_into_save(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    let nodes = draw_empty(w);
    let at = centre(save_field(&nodes));
    draw(w, press(at));
    draw(w, release(at));
    draw(w, vec![egui::Event::Text(text.to_owned())]);
    draw_empty(w)
}

/// The text of every shape the last frame painted, in paint order.
fn painted(w: &Window) -> Vec<String> {
    w.window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
            _ => None,
        })
        .collect()
}

/// The painted texts that start with `prefix`, in paint order.
fn painted_with(w: &Window, prefix: &str) -> Vec<String> {
    painted(w)
        .into_iter()
        .filter(|text| text.starts_with(prefix))
        .collect()
}

/// The reference a window run's output compares against: a second copy of
/// `co Spring`, completed as `old_export` completes it, upgraded by `cli::run`
/// (`upgrade <copy> --savefile <save> -o <root>/reference`) in `w`'s context.
/// Returns that output folder.
fn reference_upgrade(w: &Window, save: &Path) -> PathBuf {
    let input = w.root.join("second/co Spring");
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring"),
        &input,
    );
    crate::test_support::complete_old(&input);
    let out = w.root.join("reference");
    let args = [
        std::ffi::OsString::from("export-upgrader"),
        std::ffi::OsString::from("upgrade"),
        input.into_os_string(),
        std::ffi::OsString::from("--savefile"),
        save.as_os_str().to_owned(),
        std::ffi::OsString::from("-o"),
        out.as_os_str().to_owned(),
    ];
    let matches = crate::cli::command().try_get_matches_from(args).unwrap();
    assert_eq!(
        crate::cli::run(&matches, &w.ctx).unwrap(),
        0,
        "the reference run"
    );
    out
}

/// Upgrade clicked in the frame whose `nodes` are given (its press and release
/// frames), then the run ticked to its end.
fn upgrade_to_end(w: &mut Window, nodes: &[accesskit::Node]) {
    let at = centre(button(nodes, "Upgrade"));
    draw(w, press(at));
    draw(w, release(at));
    assert!(w.tool.run.is_some(), "the click started the run");
    tick_until_done(w);
}

// EU-GUI-01, its Save half
#[test]
fn the_save_field_holds_the_discovered_save_and_upgrade_is_enabled() {
    let mut w = open("view_save_found", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(save.display().to_string().as_str()),
        "the field holds the discovered save's path"
    );
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "an export listed and a save found enable Upgrade"
    );
}

// EU-GUI-01, its Save half
#[test]
fn with_no_save_the_field_is_empty_until_text_is_typed() {
    let mut w = open("view_save_none", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let nodes = draw_empty(&mut w);
    assert!(
        save_field(&nodes).value().unwrap_or_default().is_empty(),
        "no save found leaves the field empty"
    );
    assert!(button(&nodes, "Upgrade").is_disabled());
    let nodes = type_into_save(&mut w, "C:/saves/EDIT00000000");
    assert_eq!(save_field(&nodes).value(), Some("C:/saves/EDIT00000000"));
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "text typed into the field enables Upgrade"
    );
}

// The discovery runs once per version and never over an edit.
#[test]
fn discovery_runs_once_per_version_and_never_over_an_edit() {
    let mut w = open("view_discovery", PesVersion::Pes21);
    let first = game_save(&w.documents, PesVersion::Pes21, Some("111111111111111111"));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(first.display().to_string().as_str())
    );
    // A newer save under Documents does not move the field: discovery ran once.
    game_save(&w.documents, PesVersion::Pes21, Some("222222222222222222"));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(first.display().to_string().as_str()),
        "the field keeps the first save found"
    );
    // A version switch runs discovery for the new version.
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes20;
    let pes20 = game_save(&w.documents, PesVersion::Pes20, Some("333333333333333333"));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(pes20.display().to_string().as_str()),
        "the field holds the PES 20 save"
    );
    // An edit stands: switching back does not overwrite it.
    let nodes = type_into_save(&mut w, "edited");
    let edited = save_field(&nodes).value().unwrap().to_owned();
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes21;
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(edited.as_str()),
        "the member's edit stays"
    );
}

// The list shows `exports_in`'s order and says when there is none.
#[test]
fn the_list_shows_old_exports_in_order_and_says_when_none() {
    let mut w = open("view_list", PesVersion::Pes21);
    for name in ["b export", "A export"] {
        fs::create_dir_all(w.root.join("old_exports").join(name)).unwrap();
    }
    fs::create_dir_all(w.root.join("old_exports/x.upgrading")).unwrap();
    fs::write(w.root.join("old_exports/notes.txt"), b"notes").unwrap();
    draw_empty(&mut w);
    assert!(
        painted(&w).iter().any(|text| text == "Old export"),
        "the list keeps its column title"
    );
    let expected = ["A export", "b export"]
        .map(|name| Path::new("old_exports").join(name).display().to_string());
    assert_eq!(
        painted_with(&w, "old_exports"),
        expected,
        "the rows paint `exports_in`'s order"
    );
    for skipped in ["x.upgrading", "notes.txt"] {
        assert!(
            !painted(&w).iter().any(|text| text.contains(skipped)),
            "{skipped} is no export and paints nothing"
        );
    }

    let mut w = open("view_list_none", PesVersion::Pes21);
    let nodes = draw_empty(&mut w);
    let path = w.root.join("old_exports").display().to_string();
    assert!(
        painted(&w)
            .iter()
            .any(|text| text == "No old exports found"),
        "the empty state is painted"
    );
    assert!(
        painted(&w).iter().any(|text| text == &path),
        "the old_exports path is painted"
    );
    assert!(
        !painted(&w).iter().any(|text| text == "Old export"),
        "the empty state has no column title"
    );
    assert!(button(&nodes, "Upgrade").is_disabled());

    // The frame's rectangle is read off its painted dashes, never the code's
    // constants: every dash is a line segment in the resting stroke's colour,
    // its ends on the frame's edge.
    let stroke = w
        .window
        .ctx
        .style_of(egui::Theme::Dark)
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let mut dashes = Vec::new();
    for clipped in &w.window.shapes {
        // A panel's separator shares the stroke, but is no dash's length.
        if let egui::Shape::LineSegment { points, stroke: s } = &clipped.shape
            && *s == stroke
            && points[0].distance(points[1]) <= 4.0
        {
            dashes.push(*points);
        }
    }
    assert!(
        dashes.len() > 8,
        "the frame's edge is dashes, not one solid stroke: {} segments",
        dashes.len()
    );
    let mut edge = egui::Rect::NOTHING;
    for points in &dashes {
        for point in points {
            edge = edge.union(egui::Rect::from_min_max(*point, *point));
        }
    }
    // `dashed_rect` draws the edge 0.5 points inside the frame.
    let frame = edge.expand(0.5);
    let centre_x = |text: &str| {
        let node = nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .unwrap_or_else(|| panic!("no label with text {text:?}"));
        let bounds = node.bounds().expect("a drawn node has bounds");
        ((bounds.x0 + bounds.x1) / 2.0) as f32
    };
    for text in ["No old exports found", path.as_str()] {
        assert!(
            (centre_x(text) - frame.center().x).abs() <= 1.0,
            "{text:?} is centred in the frame: {} vs {}",
            centre_x(text),
            frame.center().x
        );
    }
    // The draft's two paragraphs keep a browser's default margin, one em of
    // the body text, inside the frame's 24 points of padding.
    let em = egui::TextStyle::Body
        .resolve(&w.window.ctx.style_of(egui::Theme::Dark))
        .size;
    let rows = |text: &str| {
        let bounds = nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no bounds for {text:?}"));
        (bounds.y0 as f32, bounds.y1 as f32)
    };
    let (first_top, first_bottom) = rows("No old exports found");
    let (path_top, path_bottom) = rows(path.as_str());
    for (gap, want, what) in [
        (first_top - frame.top(), 24.0 + em, "above the first line"),
        (path_top - first_bottom, em, "between the lines"),
        (frame.bottom() - path_bottom, 24.0 + em, "below the path"),
    ] {
        assert!(
            (gap - want).abs() <= 1.0,
            "{what}: {gap} points, the draft's {want}"
        );
    }
}

// EU-GUI-02, but its count cell
#[test]
fn a_run_upgrades_and_ends_with_the_notice_and_the_accent() {
    let mut w = open("view_run", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let reference = reference_upgrade(&w, &save);

    let nodes = draw_empty(&mut w);
    assert!(
        !toggled(button(&nodes, "Switch to the Compiler")),
        "no accent before the run"
    );
    upgrade_to_end(&mut w, &nodes);

    let window_out = tree(&w.root.join("exports"));
    let reference_out = tree(&reference);
    assert_eq!(
        window_out, reference_out,
        "the window's run writes what `cli::run` writes"
    );
    let log = w
        .tool
        .lines
        .iter()
        .map(|line| line.text())
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "Upgrading co Spring",
        "migration_clean",
        "Upgraded: 1. Not upgraded: 0.",
        "Run finished with exit code 0",
    ] {
        assert!(log.contains(expected), "the log lacks {expected:?}:\n{log}");
    }
    let nodes = draw_empty(&mut w);
    assert!(
        painted(&w)
            .iter()
            .any(|text| text.contains("Run finished with exit code 0")),
        "a closing line is painted after the end"
    );
    let notice = w
        .requests
        .try_recv()
        .expect("the run's end sends one notice");
    let ShellRequest::Notify(notice) = notice else {
        panic!("the run's end sends a notice, not {notice:?}")
    };
    assert_eq!(notice.text, "Upgraded 1 export");
    assert_eq!(notice.kind, NoticeKind::Success);
    let action = notice.action.expect("the notice carries its action");
    assert_eq!(action.label, "Open exports folder");
    assert_eq!(
        action.effect,
        ActionEffect::OpenFolder(w.root.join("exports")),
        "the action opens the configured exports folder"
    );
    assert!(
        w.requests.try_recv().is_err(),
        "the run's end sends exactly one request"
    );
    assert!(
        toggled(button(&nodes, "Switch to the Compiler")),
        "a run that wrote an export accents Switch to the Compiler"
    );
    click(&mut w, button(&nodes, "Switch to the Compiler"));
    match w.requests.try_recv() {
        Ok(ShellRequest::SwitchTool(tool)) => assert_eq!(tool, "compiler"),
        other => panic!("the click asks the shell to switch, not {other:?}"),
    }
}

// What the notice counts: the exports written, not the ones processed.
#[test]
fn the_notice_counts_only_the_exports_written() {
    let mut w = open("view_run_count", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // /trg/ (822) is absent from the PES 21 fixture save, so its upgrade is
    // refused: processed, never written.
    minimal_old_export(&w, "trg Spring", "/trg/");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    assert_eq!(
        notice.text, "Upgraded 1 export",
        "one written export, not two processed"
    );

    // The refused export is one Error line naming it and giving the reason;
    // the run's empty separator lines show nothing, and the naming lines and
    // tally are Info lines.
    let reason = format!(
        "--savefile {} does not hold the export's team /trg/",
        save.display()
    );
    let errors: Vec<&studio_core::LogLine> = w
        .tool
        .lines
        .iter()
        .filter(|line| line.severity == studio_core::Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "one Error line: {:?}", w.tool.lines);
    assert_eq!(errors[0].head, "Error - trg Spring - ");
    assert_eq!(errors[0].body, reason);
    assert!(errors[0].code.is_none());
    assert!(
        w.tool.lines.iter().all(|line| !line.body.is_empty()),
        "no line with an empty body: {:?}",
        w.tool.lines
    );
    for text in [
        "Upgrading co Spring",
        "Upgrading trg Spring",
        "Upgraded: 1. Not upgraded: 1.",
    ] {
        assert!(
            w.tool
                .lines
                .iter()
                .any(|line| line.severity == studio_core::Severity::Info && line.body == text),
            "no Info line of {text:?}: {:?}",
            w.tool.lines
        );
    }

    let mut w = open("view_run_none", PesVersion::Pes21);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    assert_eq!(notice.text, "No export upgraded: check the log");
    assert_eq!(notice.kind, NoticeKind::Error);
    assert!(notice.action.is_none(), "the error notice has no action");
    let nodes = draw_empty(&mut w);
    assert!(
        !toggled(button(&nodes, "Switch to the Compiler")),
        "no accent when nothing was written"
    );
}

// The exports folder is the setting's, never a fixed `exports`.
#[test]
fn the_exports_folder_follows_the_setting() {
    let mut w = open("view_exports_folder", PesVersion::Pes21);
    w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("cup exports");
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = draw_empty(&mut w);
    let into = w.root.join("cup exports").display().to_string();
    assert!(
        painted(&w).iter().any(|text| text == &into),
        "the `into` path is the configured exports folder"
    );
    upgrade_to_end(&mut w, &nodes);
    let reference = reference_upgrade(&w, &save);
    assert_eq!(
        tree(&w.root.join("cup exports")),
        tree(&reference),
        "the run writes into the configured exports folder"
    );
}

// During a run the controls are disabled and the window asks for repaints.
#[test]
fn during_a_run_the_controls_are_disabled_and_the_window_repaints() {
    let mut w = open("view_run_controls", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    // A new window's first frames ask for an immediate repaint of their own:
    // settle past them, so the run's ask is the only one left to read.
    draw_empty(&mut w);
    draw_empty(&mut w);
    draw_empty(&mut w);
    assert_eq!(
        w.window.repaint_delay,
        Duration::MAX,
        "premise: an idle frame asks for no repaint"
    );
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    w.tool.start_run(&w.ctx, move |_ctx| {
        release_rx.recv().expect("the test releases the run");
        Ok(0)
    });
    let nodes = draw_empty(&mut w);
    for label in ["Upgrade", "Switch to the Compiler"] {
        assert!(
            button(&nodes, label).is_disabled(),
            "{label} is disabled while a run goes"
        );
    }
    assert!(
        save_field(&nodes).is_disabled(),
        "the Save field is disabled while a run goes"
    );
    assert!(
        w.window.repaint_delay <= Duration::from_millis(100),
        "the frame asks for a repaint within 100 ms, not {:?}",
        w.window.repaint_delay
    );
    release_tx.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "Upgrade is enabled again once the run has ended"
    );
}

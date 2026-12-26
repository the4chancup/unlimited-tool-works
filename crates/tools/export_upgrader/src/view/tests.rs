//! The window's headless tests: one egui context with AccessKit on and
//! `studio_core::theme` installed, run a frame at a time — the Compiler's
//! `view/tests.rs` harness modelled small. A `ToolContext` whose `Settings`
//! the test keeps, so it can change the version or `exports_folder_path`;
//! `exe_dir` the test's scratch root; its requests receiver kept, so a test
//! reads what a click asked of the shell.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use egui::accesskit;
use export_grid::{CellState, Outline, Position, RowBody, Tone, Width};
use pes_version::PesVersion;
use studio_core::shell::DEFAULT_PANE_WIDTH;
use studio_core::{
    ActionEffect, AppPaths, Disposition, HelpTarget, NoticeKind, PipelineEvent,
    PipelineEventEnvelope, RunId, Scope, Settings, ShellRequest, StudioTool, ToolContext,
};

use crate::Tool;
use crate::cancel::RunCancel;
use crate::cli::{Coverage, UpgradeArgs};
use crate::messages::{Code, tool_message};
use crate::test_support::{scratch, test_ctx};
use crate::upgrade::FIRST_RUN;
use crate::view::Look;

mod close;
mod coverage;
mod detail;
mod exports_drop;
mod files;
mod list;
mod log;
mod look;
mod more_menu;
mod outcome;
mod referee;
mod refused;
mod rows;
mod run;
mod save_args;
mod stretch;
mod strip;
mod watch;

/// The Note the kit cells' tests write as `co Note.txt`: `/co/` with kit
/// colour entries for the first and second player kits and the goalkeeper.
const KIT_NOTE: &str = "Team: /co/\r\n\r\nKit Colours:\r\n- 1st player: 035 110 061 - 198 198 198\r\n- 2nd player: 035 035 035 - 113 147 083 - 7\r\n- 1st GK: 000 000 000 - 000 000 000\r\n";

/// A headless window: one egui context with AccessKit on and animations off,
/// run a frame at a time; the last frame's repaint ask and painted shapes.
struct Headless {
    ctx: egui::Context,
    /// The size of the pane a frame is drawn in: the default window's width,
    /// until a test changes it.
    screen: egui::Vec2,
    /// The last frame's ask for the next repaint: `Duration::MAX` when nothing asked.
    repaint_delay: Duration,
    /// The last frame's painted shapes.
    shapes: Vec<egui::epaint::ClippedShape>,
    /// The clipboard: the text the latest `CopyText` command put on it, kept until
    /// another copy replaces it, as a real clipboard's contents are.
    copied: Option<String>,
    /// The time the next frame runs at, in seconds. Each frame moves it on by a
    /// 60th of a second, as a running window would; `rest` moves it past a delay
    /// in one step.
    time: f64,
    /// What the next frame's input drops on the window.
    dropped: Vec<egui::DroppedFileHandle>,
    /// What each frame's input holds dragged over the window.
    hovered: Vec<egui::HoveredFile>,
}

/// A frame's length at 60 frames a second.
const FRAME: f64 = 1.0 / 60.0;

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
            screen: egui::vec2(DEFAULT_PANE_WIDTH, 780.0),
            repaint_delay: Duration::MAX,
            shapes: Vec::new(),
            copied: None,
            time: 0.0,
            dropped: Vec::new(),
            hovered: Vec::new(),
        }
    }

    /// Runs one frame of `contents` in a pane of `screen`'s size at the
    /// window's `time` with `events` as its input; returns what `contents`
    /// returned and the frame's AccessKit nodes, and keeps its shapes and
    /// repaint ask.
    fn frame<R>(
        &mut self,
        events: Vec<egui::Event>,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, Vec<accesskit::Node>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
            time: Some(self.time),
            events,
            dropped_files: std::mem::take(&mut self.dropped),
            hovered_files: self.hovered.clone(),
            ..Default::default()
        };
        let mut result = None;
        // The shell draws a tool's view in a `CentralPanel`, whose margins the view
        // takes back.
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| result = Some(contents(ui)));
        });
        self.time += FRAME;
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
        for command in &output.platform_output.commands {
            if let egui::OutputCommand::CopyText(text) = command {
                self.copied = Some(text.clone());
            }
        }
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
/// walks its `Documents` folder, `version` selected. The Grid is picked, whatever
/// the count of exports: the tests of the Files look take the pick away.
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
    let mut tool = Tool::with_documents(documents.clone());
    tool.look = Some(Look::Grid);
    Window {
        root,
        documents,
        ctx,
        settings,
        requests: requests_rx,
        tool,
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
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `name`'s fixture folder (`tests/fixtures/<name>`) copied into `old_exports`,
/// then completed for a clean upgrade (`test_support::complete_old_with_a_face`).
fn old_export(w: &Window, name: &str) {
    fixture_export(w, name, &[]);
}

/// `name`'s fixture folder copied into `old_exports/<name>`, each of `files`
/// (its path from the export's root, `/`-separated, and its bytes) written
/// into it, then completed for a clean upgrade.
fn fixture_export(w: &Window, name: &str, files: &[(&str, &[u8])]) {
    let folder = w.root.join("old_exports").join(name);
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    copy_dir(&from, &folder);
    for (path, bytes) in files {
        let file = folder.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    crate::test_support::complete_old_with_a_face(&folder);
}

/// The export `old_exports/<name>` read directly with `save`, as the
/// window reads a team export: panics unless the read ends `Read`.
fn read_directly(w: &Window, name: &str, save: &Path) -> Box<crate::upgrade::ExportRead> {
    let export = w.root.join("old_exports").join(name);
    let args = crate::cli::UpgradeArgs {
        exports: Vec::new(),
        all: None,
        savefile: Some(save.to_path_buf()),
        loose: false,
        coverage: None,
        output: Some(w.root.join("exports")),
    };
    let invocation = crate::upgrade::check_export(&export, &args).unwrap();
    let loaded = crate::upgrade::load_save(&args).unwrap();
    let outcome = crate::upgrade::read_export(&invocation, &args, loaded.as_ref()).unwrap();
    let crate::upgrade::ReadOutcome::Read(read) = outcome else {
        panic!("{name} reads through")
    };
    read
}

/// Every finding of `read`: its heading, root, steps and fallback.
fn findings_of(read: &crate::upgrade::ExportRead) -> Vec<&studio_core::Message> {
    read.heading
        .iter()
        .chain(&read.root)
        .chain(&read.steps)
        .chain(&read.fallback)
        .collect()
}

/// Every planned write's output path.
fn planned_outputs(read: &crate::upgrade::ExportRead) -> Vec<&str> {
    read.planned.iter().map(|write| write.output()).collect()
}

/// A minimal old export of `team` at `old_exports/<name>`, as `tests/cli`'s
/// `old_export` makes one, completed for a clean upgrade but for what the
/// team check refuses.
fn minimal_old_export(w: &Window, name: &str, team: &str) {
    let folder = w.root.join("old_exports").join(name);
    fs::create_dir_all(folder.join("Other")).unwrap();
    fs::write(folder.join("Other/readme.txt"), b"x").unwrap();
    fs::write(folder.join("co Note.txt"), crate::test_exports::note(team)).unwrap();
    crate::test_support::complete_old_with_a_face(&folder);
}

/// `minimal_old_export` of `/co/` at `old_exports/<name>` with its `Other`
/// folder removed and a kit, so no Warning stands on it: a clean read.
fn clean_old_export(w: &Window, name: &str) {
    minimal_old_export(w, name, "/co/");
    let folder = w.root.join("old_exports").join(name);
    fs::remove_dir_all(folder.join("Other")).unwrap();
    give_a_kit(&folder);
}

/// Gives the old export of `/co/` at `folder` a kit, its colours in the Note:
/// a team's `Full` export with none, or one whose kit the Note does not name,
/// has a Warning.
fn give_a_kit(folder: &Path) {
    let colours = "\r\nKit Colours:\r\n- 1st player: 035 110 061 - 198 198 198\r\n";
    let note = crate::test_exports::note("/co/") + colours;
    fs::write(folder.join("co Note.txt"), note).unwrap();
    crate::test_support::complete_old(folder);
}

/// `version`'s fixture save at the game's own layout under `documents`
/// (`<documents>/KONAMI/<game folder>[/<account>]/save/<file>`), as
/// `save_editor`'s `game_save_at` places it; `account` the account folder's
/// name where the version keeps them, `None` the tests' `444444444444444444`.
/// Its players copy no one's face.
fn game_save(documents: &Path, version: PesVersion, account: Option<&str>) -> PathBuf {
    let layout = pes_savefile::discovery::save_layout(version);
    let mut path = documents.join("KONAMI").join(layout.game_folder);
    if layout.account_folders {
        path.push(account.unwrap_or("444444444444444444"));
    }
    path.push("save");
    path.push(layout.file_name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, own_faces_save(version)).unwrap();
    path
}

/// The bytes of `version`'s fixture save with its players copying no one's face,
/// encoded once for all the tests of a run.
fn own_faces_save(version: PesVersion) -> Vec<u8> {
    static SAVES: Mutex<BTreeMap<PesVersion, Vec<u8>>> = Mutex::new(BTreeMap::new());
    let encode = || {
        let bytes = pes_savefile::fixture_save(version);
        let mut save = pes_savefile::EditFile::from_bytes(&bytes).unwrap();
        crate::test_exports::clear_copied_faces(&mut save);
        save.to_bytes(&[7; 320]).unwrap()
    };
    let mut saves = SAVES.lock().unwrap();
    saves.entry(version).or_insert_with(encode).clone()
}

/// The save at `path` edited as `tests/cli`'s `wears` does: each
/// `(player id, boots id, gloves id)` sets the player's worn IDs, the file
/// written back as `save_edited` writes it.
fn wear(path: &Path, wears: &[(u32, u32, u32)]) {
    let mut file = pes_savefile::EditFile::from_bytes(&fs::read(path).unwrap()).unwrap();
    for &(id, boots_id, gloves_id) in wears {
        let player = file.player_mut(id).unwrap();
        player.appearance.boots_id = boots_id;
        player.appearance.gloves_id = gloves_id;
    }
    fs::write(path, file.to_bytes(&[7; 320]).unwrap()).unwrap();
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

/// The files the `upgrade` command writes for `old_exports/<name>` alone,
/// given `save` as its `--savefile`, or `--loose` for a team export without one,
/// and `coverage` as its `--coverage`.
fn written_alone(
    w: &Window,
    name: &str,
    save: Option<&Path>,
    coverage: Option<Coverage>,
) -> Vec<(String, Vec<u8>)> {
    let output = w.root.join(format!("alone/{name} {coverage:?}"));
    let args = UpgradeArgs {
        exports: vec![w.root.join("old_exports").join(name)],
        all: None,
        savefile: save.map(Path::to_path_buf),
        loose: save.is_none() && !crate::upgrade::is_referee_export(name),
        coverage,
        output: Some(output.clone()),
    };
    let (ctx, _events) = test_ctx();
    let exit = crate::upgrade::run(&args, &ctx, &Arc::default()).unwrap();
    assert_eq!(exit, 0, "premise: {name} alone is written");
    tree(&output)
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

/// Writes `files`, each a path in the archive and its bytes, as the `.zip` at `archive`.
fn write_zip(archive: &Path, files: Vec<(String, Vec<u8>)>) {
    fs::create_dir_all(archive.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(fs::File::create(archive).unwrap());
    for (path, bytes) in files {
        zip.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, &bytes).unwrap();
    }
    zip.finish().unwrap();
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

/// Whether the node reads `text`, as a cell's or a window's does.
fn reads(node: &accesskit::Node, text: &str) -> bool {
    node.value() == Some(text) || node.label() == Some(text)
}

/// The nodes that read `text`, from the left.
fn all<'a>(nodes: &'a [accesskit::Node], text: &str) -> Vec<&'a accesskit::Node> {
    let mut found: Vec<_> = nodes.iter().filter(|node| reads(node, text)).collect();
    found.sort_by(|a, b| centre(a).x.total_cmp(&centre(b).x));
    found
}

/// The node reading `text`: a grid cell's or a window's.
fn labeled<'a>(nodes: &'a [accesskit::Node], text: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| reads(node, text))
        .unwrap_or_else(|| panic!("no node reading {text:?}"))
}

/// The open detail window titled `title`: its pin button is asserted too,
/// since a label's window is titled with the label cell's own text, which
/// reads the same with no window open.
fn window_on<'a>(nodes: &'a [accesskit::Node], title: &str) -> &'a accesskit::Node {
    button(nodes, "📌");
    labeled(nodes, title)
}

/// A click on the cell `text` labels — the press, the release and the frame
/// after, whose nodes it returns.
fn click_cell(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    let at = centre(labeled(&draw_empty(w), text));
    draw(w, press(at));
    draw(w, release(at));
    draw_empty(w)
}

/// The clock moved past the pointer's double-click delay, which is also the
/// pinned window's hold on it, then an idle frame: the next click counts as its
/// own first click and the window takes the pointer again.
fn rest(w: &mut Window) {
    let delay = w
        .window
        .ctx
        .options(|options| options.input_options.max_double_click_delay);
    w.window.time += delay + 0.1;
    draw_empty(w);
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

/// The font size of the first text run painted as `text`.
fn painted_size(w: &Window, text: &str) -> f32 {
    w.window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => shape
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.font_id.size),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text run of {text:?}"))
}

/// `label`'s widget bounds from a fresh frame of the window.
fn widget_bounds(w: &mut Window, label: &str) -> accesskit::Rect {
    button(&draw_empty(w), label)
        .bounds()
        .expect("a widget has bounds")
}

/// Whether a tooltip whose text `fits` shows with the pointer resting at `at`
/// within 30 frames, the tooltip delay turned off — the Compiler's
/// `tooltip_where` answering whether it showed instead of panicking.
fn tooltip_shows(w: &mut Window, at: egui::Pos2, fits: impl Fn(&str) -> bool) -> bool {
    w.window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    draw(w, vec![egui::Event::PointerMoved(at)]);
    for _ in 0..30 {
        if draw_empty(w)
            .iter()
            .any(|node| node.value().is_some_and(&fits))
        {
            return true;
        }
    }
    false
}

/// The non-empty strokes of the rect shapes painted exactly over `bounds`
/// (within half a point), in paint order: a widget's own frame and any edge
/// painted over it.
fn strokes_over(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> Vec<egui::Stroke> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if !shape.stroke.is_empty()
                    && (f64::from(shape.rect.min.x) - bounds.x0).abs() <= 0.5
                    && (f64::from(shape.rect.min.y) - bounds.y0).abs() <= 0.5
                    && (f64::from(shape.rect.max.x) - bounds.x1).abs() <= 0.5
                    && (f64::from(shape.rect.max.y) - bounds.y1).abs() <= 0.5 =>
            {
                Some(shape.stroke)
            }
            _ => None,
        })
        .collect()
}

/// Whether a rect of `fill` is painted over the centre of `bounds`.
fn fills_over(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
    fill: egui::Color32,
) -> bool {
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(shape) => shape.fill == fill && shape.rect.contains(centre),
        _ => false,
    })
}

/// The empty state's frame rectangle, read off its painted dashes, never
/// the code's constants: every dash is a line segment in the resting
/// stroke's colour, its ends on the frame's edge, and `dashed_rect` draws
/// the edge 0.5 points inside the frame.
fn dashed_frame(w: &Window) -> egui::Rect {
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
    edge.expand(0.5)
}

/// `path`'s modification time set to `time`, as `discovery`'s tests set theirs.
fn set_modified(path: &Path, time: std::time::SystemTime) {
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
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

/// `event` under the run ID the upgrade gives its export at `index`. The
/// window reads no other address, so `export_id` stays empty.
fn at_export(index: u64, event: PipelineEvent) -> PipelineEventEnvelope {
    PipelineEventEnvelope {
        run_id: RunId(FIRST_RUN.0 + index),
        export_id: None,
        export_revision: None,
        made_at: None,
        event,
    }
}

/// The `migration_clean` finding the upgrade sends for an export it wrote,
/// after that export's `ExportProcessed`.
fn written() -> PipelineEvent {
    PipelineEvent::Message(tool_message(
        Code::MigrationClean,
        Scope::Run,
        Disposition::Keep,
        vec![],
    ))
}

/// `tool.start_run` over `keys` with a command that sends `before`, waits for
/// the test's release, sends `after`, then makes the upgrade's cancel check
/// before its next export. Returns once `before` has reached the tool, with
/// the release's sender and the run's cancel.
fn scripted_run(
    w: &mut Window,
    keys: &[&str],
    before: Vec<PipelineEventEnvelope>,
    after: Vec<PipelineEventEnvelope>,
) -> (std::sync::mpsc::Sender<()>, Arc<RunCancel>) {
    let (sent_tx, sent_rx) = std::sync::mpsc::channel::<()>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    let keys = keys.iter().map(|key| (*key).to_owned()).collect();
    w.tool.start_run(&w.ctx, keys, move |ctx, cancel| {
        for envelope in before {
            ctx.emit(envelope);
        }
        sent_tx
            .send(())
            .expect("the test waits for the first events");
        release_rx.recv().expect("the test releases the run");
        for envelope in after {
            ctx.emit(envelope);
        }
        cancel.stop_here();
        Ok(0)
    });
    let cancel = Arc::clone(&w.tool.cancel);
    sent_rx
        .recv_timeout(Duration::from_secs(120))
        .expect("the run sent its first events in 120 s");
    tick(w);
    (release_tx, cancel)
}

/// `tool.start_run` with a command the test releases through the sender it
/// returns.
fn released_run(w: &mut Window) -> std::sync::mpsc::Sender<()> {
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    w.tool.start_run(&w.ctx, Vec::new(), move |_ctx, _cancel| {
        release_rx.recv().expect("the test releases the run");
        Ok(0)
    });
    release_tx
}

/// Calls `done` until it answers true, bounded: a test fails, it never hangs. `never` says
/// what did not happen.
fn wait_until(never: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !done() {
        assert!(Instant::now() < deadline, "{never} in 120 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `tick` until no read runs, bounded: a test fails, it never hangs.
fn read_to_end(w: &mut Window) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while w.tool.reads.is_running() {
        assert!(Instant::now() < deadline, "the read did not end in 120 s");
        tick(w);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The exports `w` holds read with a save that holds `/co/`.
fn read_with_a_save(w: &mut Window) {
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(w);
    read_to_end(w);
}

/// The keys of the grid's rows, in its order: each export's file name.
fn shown_exports(w: &Window) -> Vec<&str> {
    let rows = w.tool.reads.rows().iter();
    rows.map(|row| row.key.as_str()).collect()
}

/// `text` replacing the Save field's whole content: the field clicked to
/// focus it, all selected and deleted (an empty text event deletes
/// nothing), then the text event; the frame after's nodes.
fn replace_save(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    let nodes = draw_empty(w);
    let at = centre(save_field(&nodes));
    draw(w, press(at));
    draw(w, release(at));
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    draw(
        w,
        vec![
            key(egui::Key::A, egui::Modifiers::COMMAND),
            key(egui::Key::Backspace, egui::Modifiers::NONE),
            egui::Event::Text(text.to_owned()),
        ],
    );
    draw_empty(w)
}

/// The grid row of the export whose folder or archive file is `key`.
fn grid_row<'a>(w: &'a Window, key: &str) -> &'a export_grid::Row {
    w.tool
        .reads
        .rows()
        .iter()
        .find(|row| row.key == key)
        .unwrap_or_else(|| panic!("no grid row for {key:?}"))
}

/// `old_exports/co BadNote`: `co Spring`'s files but a Note whose colour
/// entry does not read, an Error on its Note cell.
fn bad_note_export(w: &Window) {
    let export = w.root.join("old_exports/co BadNote");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring");
    copy_dir(&from, &export);
    fs::write(
        export.join("co Note.txt"),
        "Team: /co/\r\n\r\nTeam Colours:\r\n- 1st: 048 146 082\r\n- 2nd: blue\r\n- 3rd: 000 000 000\r\n",
    )
    .unwrap();
    crate::test_support::complete_old_with_a_face(&export);
}

/// A window whose old exports are `bad_note_export`'s alone, its save
/// discovered and its read done.
fn bad_note_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    bad_note_export(&w);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    w
}

/// Whether `message`'s scope is a `File` or `Folder` on `path`.
fn at(message: &studio_core::Message, path: &str) -> bool {
    matches!(
        &message.scope,
        studio_core::Scope::File { path: at, .. }
            | studio_core::Scope::Folder { path: at, .. }
            if at.as_str() == path
    )
}

/// Whether `messages` holds a `leftover_dropped` finding on `path`.
fn dropped_at(messages: &[studio_core::Message], path: &str) -> bool {
    messages
        .iter()
        .any(|message| message.code.code.as_ref() == "leftover_dropped" && at(message, path))
}

// The scenario's Save half:
// EU-GUI-01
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
    labeled(&nodes, "Save");
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the read is in flight on the first frame"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the read left the export ready"
    );
}

// The scenario's Save half:
// EU-GUI-01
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
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    let nodes = type_into_save(&mut w, &save.display().to_string());
    assert_eq!(
        save_field(&nodes).value(),
        Some(save.display().to_string().as_str())
    );
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the read the typed save started is in flight"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the read left the export ready"
    );
}

// The Save field takes the row's free width, the draft's `flex: 1` with a
// 120-point floor.
#[test]
fn the_save_field_takes_the_row_s_free_width() {
    let mut w = open("view_field_width", PesVersion::Pes21);
    // A short absolute path: the test folder's own path, under a mutation run's
    // copy of the tree, is long enough to leave the field at its floor.
    let short = w.root.ancestors().last().unwrap().join("exports");
    w.settings.lock().unwrap().common.exports_folder_path = short.clone();
    let mut right_edge = 0.0f32;
    let nodes = w
        .window
        .frame(Vec::new(), |ui| {
            right_edge = ui.max_rect().right();
            w.tool.view(ui, &w.ctx)
        })
        .1;
    let path_text = short.display().to_string();
    let path = nodes
        .iter()
        .find(|node| node.value() == Some(path_text.as_str()))
        .expect("the exports path label");
    let bounds = path.bounds().expect("a widget has bounds");
    let toggle = |name: &str| button(&nodes, name).bounds().expect("drawn");
    let ends = toggle("Grid").x1 as f32;
    assert!(
        (ends - right_edge).abs() <= 1.0,
        "the toggle's right edge {ends} is the row's {right_edge}"
    );
    // The space from the end of `into` to the path is the row's own when the field took
    // the free width; the bound below only keeps this case off the field's floor.
    let into = labeled(&nodes, "into").bounds().expect("drawn").x1;
    let gap = bounds.x0 - into;
    let spacing = f64::from(w.window.ctx.global_style().spacing.item_spacing.x);
    assert!((gap - spacing).abs() <= 1.0, "{gap}, not {spacing}");
    assert!((toggle("Files").x0 - bounds.x1 - 16.0).abs() <= 1.0);
    let field = save_field(&nodes).bounds().expect("a widget has bounds");
    assert!(
        field.x1 - field.x0 > 140.0,
        "the field is wider than the 120-point floor: {field:?}"
    );
    // Between the field and `into`: Browse, then the switch.
    let left = |label: &str| labeled(&nodes, label).bounds().expect("drawn").x0;
    let lefts = [
        left("Save"),
        field.x0,
        left("Browse…"),
        left("Upgrade without the save"),
        left("into"),
        bounds.x0,
        toggle("Files").x0,
        toggle("Grid").x0,
    ];
    assert!(lefts.is_sorted(), "the row's order: {lefts:?}");

    // Whatever width the path takes, the field leaves it whole.
    for length in 1..60 {
        let folder = short.with_file_name("d".repeat(length));
        w.settings.lock().unwrap().common.exports_folder_path = folder.clone();
        draw_empty(&mut w);
        assert!(!is_cut(&w, &folder.display().to_string()), "{length}");
    }
}

// A path too long for the row leaves the field at its floor and is cut where the toggle
// begins, whole in its tooltip.
#[test]
fn an_exports_path_too_long_for_the_row_is_cut_before_the_toggle() {
    let mut w = open("view_exports_path_cut", PesVersion::Pes21);
    let long = w.root.ancestors().last().unwrap().join("d".repeat(300));
    w.settings.lock().unwrap().common.exports_folder_path = long.clone();
    let nodes = draw_empty(&mut w);
    let field = save_field(&nodes).bounds().expect("a widget has bounds");
    assert!(
        (field.x1 - field.x0 - 120.0).abs() <= 1.0,
        "the field is the 120-point floor: {field:?}"
    );
    let long = long.display().to_string();
    assert!(is_cut(&w, &long));
    let path = labeled(&nodes, &long);
    let bounds = |node: &accesskit::Node| node.bounds().expect("drawn");
    let right = bounds(button(&nodes, "Grid")).x1;
    assert!((right - 1216.0).abs() <= 1.0, "the panel's margin: {right}");
    let room = bounds(button(&nodes, "Files")).x0 - 16.0 - bounds(path).x1;
    assert!((-1.0..=10.0).contains(&room), "less than a letter: {room}");
    let into = bounds(labeled(&nodes, "into")).x1;
    assert!(bounds(path).x0 > into, "after `into`, not under it");
    let at = centre(path);
    // The label itself is one node of that text, its tooltip the other.
    assert!(tooltip_shows(&mut w, at, |text| text.starts_with("Each upgraded export")));
    let whole = draw_empty(&mut w);
    let named = |node: &&accesskit::Node| node.value() == Some(long.as_str());
    assert_eq!(
        whole.iter().filter(named).count(),
        2,
        "the whole path on hover"
    );
}

/// Whether `text`, painted this frame, is cut short.
fn is_cut(w: &Window, text: &str) -> bool {
    let cut = w
        .window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(shape.galley.elided),
            _ => None,
        });
    cut.unwrap_or_else(|| panic!("no text run of {text:?}"))
}

// The discovery runs once per version and never over an edit.
#[test]
fn discovery_runs_once_per_version_and_never_over_an_edit() {
    let mut w = open("view_discovery", PesVersion::Pes21);
    // Two PES 21 saves, the 222... one an hour newer: discovery takes the
    // newest. The newer one's time is set, as discovery's own tests set theirs:
    // two quick writes can share a timestamp.
    let older = game_save(&w.documents, PesVersion::Pes21, Some("111111111111111111"));
    let newer = game_save(&w.documents, PesVersion::Pes21, Some("222222222222222222"));
    let base = older.metadata().unwrap().modified().unwrap();
    set_modified(&newer, base + Duration::from_secs(3600));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(newer.display().to_string().as_str()),
        "the field holds the newest save found"
    );
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "a save found but no export listed keeps Upgrade disabled"
    );
    // A newer save under Documents does not move the field: discovery ran once.
    let later = game_save(&w.documents, PesVersion::Pes21, Some("333333333333333333"));
    set_modified(&later, base + Duration::from_secs(7200));
    let nodes = draw_empty(&mut w);
    assert_eq!(
        save_field(&nodes).value(),
        Some(newer.display().to_string().as_str()),
        "the field keeps the save discovery first found"
    );
    // A version with no save leaves the field empty.
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes19;
    let nodes = draw_empty(&mut w);
    assert!(
        save_field(&nodes).value().unwrap_or_default().is_empty(),
        "no PES 19 save leaves the field empty"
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
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);
    assert!(
        painted(&w).iter().any(|text| text == "Export type"),
        "the grid keeps its last column's title"
    );
    // The grid's rows are `exports_in`'s order, labelled by the name's team
    // name: `A export` and `b export` hold no old export, so their rows are
    // messages.
    let labels: Vec<&str> = w
        .tool
        .reads
        .rows()
        .iter()
        .map(|row| row.label.text.as_str())
        .collect();
    assert_eq!(labels, ["/a/", "/b/"], "the rows are `exports_in`'s order");
    assert!(
        w.tool
            .reads
            .rows()
            .iter()
            .all(|row| matches!(row.body, export_grid::RowBody::Messages(_))),
        "an export holding no old export is one message line"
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
    // Idle, the disabled Upgrade's tip is the draft's: a rest shows it.
    assert!(
        tooltip_shows(&mut w, centre(button(&nodes, "Upgrade")), |text| {
            text == "No old export is ready to upgrade"
        }),
        "the disabled Upgrade's tip shows while no run goes"
    );

    let frame = dashed_frame(&w);
    let centre_x = |text: &str| {
        let node = nodes
            .iter()
            .find(|node| node.value() == Some(text))
            .unwrap_or_else(|| panic!("no label with text {text:?}"));
        let bounds = node.bounds().expect("a drawn node has bounds");
        ((bounds.x0 + bounds.x1) / 2.0) as f32
    };
    let invitation = "Drop an old export here: a folder, a .zip or a .7z.";
    for text in ["No old exports found", path.as_str(), invitation] {
        assert!(
            (centre_x(text) - frame.center().x).abs() <= 1.0,
            "{text:?} is centred in the frame: {} vs {}",
            centre_x(text),
            frame.center().x
        );
    }
    // The draft's three paragraphs keep a browser's default margin, one em of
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
    let (last_top, last_bottom) = rows(invitation);
    for (gap, want, what) in [
        (first_top - frame.top(), 24.0 + em, "above the first line"),
        (path_top - first_bottom, em, "above the path"),
        (last_top - path_bottom, em, "below the path"),
        (
            frame.bottom() - last_bottom,
            24.0 + em,
            "below the last line",
        ),
    ] {
        assert!(
            (gap - want).abs() <= 1.0,
            "{what}: {gap} points, the draft's {want}"
        );
    }
    // The frame is as wide as the list: the root ui's width, within a point.
    let mut list_width = 0.0f32;
    w.window.frame(Vec::new(), |ui| {
        list_width = ui.max_rect().width();
        w.tool.view(ui, &w.ctx)
    });
    assert!(
        (f64::from(frame.width()) - f64::from(list_width)).abs() <= 1.0,
        "the frame is {} wide, the list's {list_width}",
        frame.width()
    );

    // The bundle ships an empty `old_exports`: the same empty state paints.
    let mut w = open("view_list_empty", PesVersion::Pes21);
    fs::create_dir_all(w.root.join("old_exports")).unwrap();
    draw_empty(&mut w);
    assert!(
        painted(&w)
            .iter()
            .any(|text| text == "No old exports found"),
        "an empty old_exports paints the empty state"
    );
    assert!(
        !painted(&w).iter().any(|text| text == "Old export"),
        "an empty old_exports has no column title"
    );
}

// The scenario's Grid half:
// EU-GUI-01
#[test]
fn a_read_export_s_face_line_holds_its_slots_and_portraits() {
    let mut w = open("view_read_face", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);

    let row = grid_row(&w, "co Spring");
    assert_eq!(row.label.text, "/co/");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines, not a message: {:?}", row.body)
    };
    assert_eq!(lines.len(), 3, "the Face, Boots and Gloves lines");
    assert_eq!(
        lines.iter().map(|line| line.name).collect::<Vec<_>>(),
        [Some("Face"), Some("Boots"), Some("Gloves")]
    );
    let line = &lines[0];
    assert_eq!(line.name, Some("Face"));
    assert_eq!(line.groups.len(), 3, "players, portraits, kits");
    let players = &line.groups[0];
    assert_eq!(players.len(), 23);
    let Position::Cell(slot) = &players[4] else {
        panic!("slot 5's position holds a cell: {players:?}")
    };
    assert_eq!(slot.text, "05", "the slot in two digits");
    assert_eq!(slot.state, CellState::FullOk);
    assert_eq!(slot.outline, None, "slot 5's folder read clean");
    for (index, position) in players.iter().enumerate() {
        if index != 4 {
            assert!(
                matches!(position, Position::Empty),
                "position {index} is empty: {position:?}"
            );
        }
    }
    let portraits = &line.groups[1];
    assert_eq!(portraits.len(), 1, "the portraits group holds one position");
    let Position::Cell(portraits) = &portraits[0] else {
        panic!("the portraits position holds a cell")
    };
    assert_eq!(portraits.width, Width::Wide);
    assert_eq!(
        portraits.text, "1/1",
        "one player folder, one portrait held"
    );
    let kits = &line.groups[2];
    assert_eq!(kits.len(), 10, "the kit group holds ten positions");
    for (index, position) in kits.iter().enumerate() {
        if index < 4 {
            let Position::Cell(cell) = position else {
                panic!("kit position {index} holds a cell: {position:?}")
            };
            assert_eq!(cell.text, ["GK", "K1", "K2", "K3"][index]);
            assert!(
                cell.messages
                    .iter()
                    .any(|message| message.code.code.as_ref() == "kit_without_config"),
                "kit position {index} holds its kit_without_config: {:?}",
                cell.messages
            );
        } else {
            assert!(
                matches!(position, Position::Empty),
                "kit position {index} is empty: {position:?}"
            );
        }
    }
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "a kit's finding is on its cell alone: {:?}",
        row.label.messages
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "a ready export enables Upgrade"
    );

    // A second window: `co Autumn`'s face folder holds no portrait but its
    // `Portraits/player_XXX05.dds` does — the planned `Portraits/05.dds` is
    // the portrait the cell counts.
    let mut w = open("view_read_portraits_dir", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Autumn");
    let faces = export.join("Faces/XXX05 - A");
    fs::create_dir_all(&faces).unwrap();
    fs::write(faces.join("face_diff.bin"), b"diff").unwrap();
    fs::create_dir_all(export.join("Portraits")).unwrap();
    fs::write(export.join("Portraits/player_XXX05.dds"), b"portrait").unwrap();
    crate::test_support::complete_old_with_a_face(&export);
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // The premise: the read's planned writes hold `Portraits/05.dds`.
    let read = read_directly(&w, "co Autumn", &save);
    let planned = planned_outputs(&read);
    assert!(planned.contains(&"Portraits/05.dds"), "{planned:?}");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Autumn");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(portraits) = &lines[0].groups[1][0] else {
        panic!("the portraits position holds a cell")
    };
    assert_eq!(portraits.text, "1/1", "the Portraits/ portrait counts once");
}

// The scenario's count cell:
// EU-GUI-02
#[test]
fn a_finding_lands_on_the_cell_whose_old_folder_holds_it() {
    let mut w = open("view_read_finding", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // Written after `old_export`'s completion: a stray file in slot 5's face
    // folder, a leftover Warning on that slot's cell, and the folder's archive
    // beside it, which is not in the folder though its path begins with it.
    let faces = w.root.join("old_exports/co Spring/Faces");
    fs::write(faces.join("XXX05 - A/old.bak"), b"bak").unwrap();
    fs::write(faces.join("XXX05 - A.7z"), b"archive").unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(slot) = &lines[0].groups[0][4] else {
        panic!("slot 5's position holds a cell")
    };
    assert_eq!(slot.outline, Some(Outline::Warning));
    assert!(
        dropped_at(&slot.messages, "Faces/XXX05 - A/old.bak"),
        "the face folder's leftover lands on its slot's cell: {:?}",
        slot.messages
    );
    for path in ["Other/readme.txt", "Faces/XXX05 - A.7z"] {
        assert!(
            !dropped_at(&slot.messages, path),
            "{path} is not the slot's"
        );
    }
    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "2 out");
    for path in ["Other/readme.txt", "Faces/XXX05 - A.7z"] {
        assert!(
            dropped_at(&left_out.messages, path),
            "{path} lands on the left-out cell: {:?}",
            left_out.messages
        );
    }
    assert!(
        !dropped_at(&row.label.messages, "Other/readme.txt"),
        "the Other folder's leftover is not on the label"
    );

    // A Note whose colour entry does not read: an Error on the Note cell,
    // and no export ready, so Upgrade stays disabled.
    let mut w = bad_note_window("view_read_note_error");
    let row = grid_row(&w, "co BadNote");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert_eq!(note.text, "Note");
    assert_eq!(note.outline, Some(Outline::Error));
    assert!(
        note.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "unmigrated_content"),
        "the Note's unreadable entry is on the Note cell: {:?}",
        note.messages
    );
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "unmigrated_content"),
        "the Note's unreadable entry is not on the label: {:?}",
        row.label.messages
    );
    assert_ne!(
        row.label.outline,
        Some(Outline::Error),
        "the label is not outlined Error"
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "no export is ready"
    );
}

// EU-GUI-13
#[test]
fn the_boots_and_gloves_lines_hold_each_wearer_s_folder_id() {
    let mut w = open("view_read_worn", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Boots/k0431/boots.fmdl", b"boots"),
            ("Boots/k0431/boots - Copy.fmdl", b"copy"),
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Gloves/g0432 - Mitts/glove_r.fmdl", b"glove_r"),
            ("Gloves/g0432 - Mitts/glove_l - Copy.fmdl", b"copy"),
            ("Boots/k0433/boots.fmdl", b"boots"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // `/co/`'s slot `n` is player `71400 + n`: slot 05 wears boots 430 and
    // gloves 432, slots 03 and 04 boots 431.
    wear(
        &save,
        &[(71405, 430, 432), (71403, 431, 0), (71404, 431, 0)],
    );
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    assert_eq!(
        lines.iter().map(|line| line.name).collect::<Vec<_>>(),
        [Some("Face"), Some("Boots"), Some("Gloves")]
    );

    let boots = &lines[1].groups[0];
    assert_eq!(boots.len(), 23);
    for (index, position) in boots.iter().enumerate() {
        match index {
            2 | 3 => {
                let Position::Cell(cell) = position else {
                    panic!("position {index} holds 0431's cell: {position:?}")
                };
                assert_eq!(cell.text, "0431", "the folder's own ID in four digits");
                assert_eq!(cell.outline, Some(Outline::Warning));
                assert!(
                    dropped_at(&cell.messages, "Boots/k0431/boots - Copy.fmdl"),
                    "the shared folder's stray lands on each wearer's cell: {:?}",
                    cell.messages
                );
            }
            4 => {
                let Position::Cell(cell) = position else {
                    panic!("position 4 holds 0430's cell: {position:?}")
                };
                assert_eq!(cell.text, "0430");
                assert_eq!(cell.outline, None, "0430 read clean: {:?}", cell.messages);
                assert!(cell.messages.is_empty(), "{:?}", cell.messages);
            }
            _ => assert!(
                matches!(position, Position::Empty),
                "position {index} is empty: {position:?}"
            ),
        }
    }

    let gloves = &lines[2].groups[0];
    assert_eq!(gloves.len(), 23);
    for (index, position) in gloves.iter().enumerate() {
        if index == 4 {
            let Position::Cell(cell) = position else {
                panic!("position 4 holds 0432's cell: {position:?}")
            };
            assert_eq!(cell.text, "0432");
            assert_eq!(cell.outline, Some(Outline::Warning));
            assert!(
                dropped_at(&cell.messages, "Gloves/g0432 - Mitts/glove_l - Copy.fmdl"),
                "the gloves' stray lands on their cell: {:?}",
                cell.messages
            );
        } else {
            assert!(
                matches!(position, Position::Empty),
                "gloves position {index} is empty: {position:?}"
            );
        }
    }

    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.width, Width::Wide);
    assert_eq!(left_out.text, "2 out");
    assert_eq!(left_out.outline, Some(Outline::Warning));
    for path in ["Other/readme.txt", "Boots/k0433/boots.fmdl"] {
        assert!(
            dropped_at(&left_out.messages, path),
            "{path} is left out: {:?}",
            left_out.messages
        );
    }
    assert_eq!(left_out.messages.len(), 2, "{:?}", left_out.messages);
    assert!(
        !row.label
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "leftover_dropped"),
        "no leftover_dropped lands on the label: {:?}",
        row.label.messages
    );

    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert_eq!(note.text, "Note");
    assert_eq!(note.width, Width::Wide);
    let kits = &lines[1].groups[2];
    // Three wide positions span six columns, then four empty ones: ten.
    assert_eq!(kits.len(), 7);
    let Position::Cell(logo) = &kits[0] else {
        panic!("the kit group's first position holds the Logo cell")
    };
    assert_eq!(logo.text, "Logo");
    assert_eq!(logo.width, Width::Wide);
    assert!(
        matches!(kits[1], Position::EmptyWide),
        "the export has no Common, whose place stays empty: {:?}",
        kits[1]
    );
    let Position::Cell(collar) = &kits[2] else {
        panic!("the kit group's third position holds the Collar cell")
    };
    assert_eq!(collar.text, "Collar");
    for (index, position) in kits.iter().enumerate().skip(3) {
        assert!(
            matches!(position, Position::Empty),
            "kit position {index} is empty: {position:?}"
        );
    }
    let kits = &lines[2].groups[2];
    assert_eq!(kits.len(), 10);
    assert!(
        kits.iter()
            .all(|position| matches!(position, Position::Empty)),
        "the Gloves line has no kit cell: {kits:?}"
    );
}

#[test]
fn the_ids_and_the_team_files_cells_take_the_drafts_text_sizes() {
    let mut w = open("view_read_text_sizes", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Boots/k0430 - Crocs/boots.fmdl", b"boots"),
            ("Gloves/g0432 - Mitts/glove_l.fmdl", b"glove_l"),
            ("Gloves/g0432 - Mitts/glove_r.fmdl", b"glove_r"),
            ("Common/old.bak", b"bak"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71405, 430, 432)]);
    draw_empty(&mut w);
    read_to_end(&mut w);
    draw_empty(&mut w);

    for (text, size) in [
        ("0430", 9.0),
        ("0432", 9.0),
        ("Note", 10.0),
        ("Logo", 10.0),
        ("Common", 10.0),
        ("Collar", 10.0),
        ("1 out", 10.0),
        ("05", 11.0),
        ("0/1", 11.0),
    ] {
        assert_eq!(painted_size(&w, text), size, "{text}'s font size");
    }
}

#[test]
fn the_kit_cells_show_each_kit_s_colours_and_icon() {
    let mut w = open("view_read_kit_cells", PesVersion::Pes21);
    let config = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin"),
    )
    .unwrap();
    // The fixture Note's `Kit Colours:` section alone, its 2nd player entry
    // numbered 7 and its 3rd player entry gone, CRLF line ends.
    fixture_export(
        &w,
        "co Spring",
        &[
            ("co Note.txt", KIT_NOTE.as_bytes()),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", config.as_slice()),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: `Kits/p2/icon_7` is planned; `kit_without_config` names
    // p2 and g1, never p1, whose config the export holds.
    let read = read_directly(&w, "co Spring", &save);
    assert!(
        planned_outputs(&read).contains(&"Kits/p2/icon_7"),
        "the planned writes hold Kits/p2/icon_7: {:?}",
        planned_outputs(&read)
    );
    let findings = findings_of(&read);
    let without_config = |slot: &str| {
        findings.iter().any(|message| {
            message.code.code.as_ref() == "kit_without_config"
                && message
                    .context
                    .iter()
                    .any(|(key, value)| key == "slot" && value == slot)
        })
    };
    assert!(without_config("p2"), "p2 has no config");
    assert!(without_config("g1"), "g1 has no config");
    assert!(!without_config("p1"), "p1's config is in the export");
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let kits = &lines[0].groups[2];
    let kit_cell = |index: usize| {
        let Position::Cell(cell) = &kits[index] else {
            panic!("kit position {index} holds a cell: {:?}", kits[index])
        };
        cell
    };
    let gk = kit_cell(0);
    assert_eq!(gk.text, "GK");
    let icon = gk.kit_icon.as_ref().expect("GK's colors.txt is planned");
    assert_eq!(icon.number, 3, "no icon marker: the default icon");
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(0, 0, 0),
            egui::Color32::from_rgb(0, 0, 0)
        ]
    );
    assert_eq!(gk.outline, Some(Outline::Warning));
    assert!(
        gk.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "GK holds its kit_without_config: {:?}",
        gk.messages
    );

    let k1 = kit_cell(1);
    assert_eq!(k1.text, "K1");
    let icon = k1.kit_icon.as_ref().expect("K1's colors.txt is planned");
    assert_eq!(icon.number, 3);
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(35, 110, 61),
            egui::Color32::from_rgb(198, 198, 198)
        ]
    );
    assert!(
        !k1.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "K1's config is in the export: {:?}",
        k1.messages
    );

    let k2 = kit_cell(2);
    assert_eq!(k2.text, "K2");
    let icon = k2.kit_icon.as_ref().expect("K2's colors.txt is planned");
    assert_eq!(icon.number, 7, "the entry's ` - 7` is the icon marker");
    assert_eq!(
        icon.colors,
        [
            egui::Color32::from_rgb(35, 35, 35),
            egui::Color32::from_rgb(113, 147, 83)
        ]
    );
    assert!(
        k2.messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "K2 holds its kit_without_config: {:?}",
        k2.messages
    );

    for (index, position) in kits.iter().enumerate().skip(3) {
        assert!(
            matches!(position, Position::Empty),
            "kit position {index} is empty: {position:?}"
        );
    }
    let Position::Cell(note) = &lines[1].groups[1][0] else {
        panic!("the Boots line's portraits position holds the Note cell")
    };
    assert!(
        !note
            .messages
            .iter()
            .any(|message| message.code.code.as_ref() == "kit_without_config"),
        "no kit_without_config lands on the Note cell: {:?}",
        note.messages
    );
}

#[test]
fn a_finding_on_a_kit_or_a_team_file_lands_on_its_cell() {
    let mut w = open("view_read_file_cells", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Kit Configs/XXX/XXX_DEF_5th_realUni.bin", b"bad"),
            ("Kit Textures/u0XXXp2.ftex", b"bad"),
            ("Kit Textures/u0XXXp4.ftex", b"left"),
            ("Logo/old.bak", b"bak"),
            ("Common/old.bak", b"bak"),
            ("Collars/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: an Error on the undecodable config and one on the
    // undecodable texture, a `leftover_dropped` on each `old.bak` and on the
    // texture of a kit the Note gives no entry, and no write planned under
    // `Kits/p5/`, which it gives none either.
    let read = read_directly(&w, "co Spring", &save);
    let findings = findings_of(&read);
    let scoped_error = |path: &str| {
        findings
            .iter()
            .copied()
            .any(|message| message.severity >= studio_core::Severity::Error && at(message, path))
    };
    assert!(
        scoped_error("Kit Configs/XXX/XXX_DEF_5th_realUni.bin"),
        "an Error at the config's path: {findings:?}"
    );
    assert!(
        scoped_error("Kit Textures/u0XXXp2.ftex"),
        "an Error at the texture's path: {findings:?}"
    );
    for path in [
        "Logo/old.bak",
        "Common/old.bak",
        "Collars/old.bak",
        "Kit Textures/u0XXXp4.ftex",
    ] {
        assert!(
            findings.iter().copied().any(|message| {
                message.code.code.as_ref() == "leftover_dropped" && at(message, path)
            }),
            "a leftover_dropped at {path}: {findings:?}"
        );
    }
    assert!(
        !planned_outputs(&read)
            .iter()
            .any(|output| output.starts_with("Kits/p5/")),
        "no write is planned under Kits/p5/: {:?}",
        planned_outputs(&read)
    );
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    let kits = &lines[0].groups[2];
    let Position::Cell(k5) = &kits[5] else {
        panic!("K5 holds a cell for its config's finding: {:?}", kits[5])
    };
    assert_eq!(k5.text, "K5");
    assert_eq!(k5.outline, Some(Outline::Error));
    assert!(
        k5.messages.iter().any(|message| {
            message.severity >= studio_core::Severity::Error
                && at(message, "Kit Configs/XXX/XXX_DEF_5th_realUni.bin")
        }),
        "K5 holds the config's finding: {:?}",
        k5.messages
    );
    assert_eq!(k5.messages.len(), 1, "and no other: {:?}", k5.messages);
    assert_eq!(k5.from, ["Kit Configs/XXX/XXX_DEF_5th_realUni.bin"]);
    assert_eq!(k5.to, None, "nothing of it is written");
    let Position::Cell(k4) = &kits[4] else {
        panic!("K4 holds a cell for its texture's leftover: {:?}", kits[4])
    };
    assert!(
        dropped_at(&k4.messages, "Kit Textures/u0XXXp4.ftex"),
        "K4 holds its texture's leftover: {:?}",
        k4.messages
    );
    assert_eq!(k4.from, ["Kit Textures/u0XXXp4.ftex"]);
    assert_eq!(k4.to, None, "nothing of it is written");
    let Position::Cell(k2) = &kits[2] else {
        panic!("K2 holds a cell for its texture's finding: {:?}", kits[2])
    };
    assert!(
        k2.messages
            .iter()
            .any(|message| at(message, "Kit Textures/u0XXXp2.ftex")),
        "K2 holds the texture's finding: {:?}",
        k2.messages
    );
    assert!(
        k2.from
            .iter()
            .any(|line| line == "Kit Textures/u0XXXp2.ftex"),
        "beside what is written for it: {:?}",
        k2.from
    );
    assert_eq!(k2.to.as_deref(), Some("Kits/p2"));

    let team = &lines[1].groups[2];
    for (index, label, path) in [
        (0, "Logo", "Logo/old.bak"),
        (1, "Common", "Common/old.bak"),
        (2, "Collar", "Collars/old.bak"),
    ] {
        let Position::Cell(cell) = &team[index] else {
            panic!("the kit group's position {index} holds the {label} cell")
        };
        assert_eq!(cell.text, label);
        assert_eq!(cell.width, Width::Wide);
        assert_eq!(
            cell.outline,
            Some(Outline::Warning),
            "{label}: {:?}",
            cell.messages
        );
        assert!(
            dropped_at(&cell.messages, path),
            "{label} holds its old.bak's leftover: {:?}",
            cell.messages
        );
        assert_eq!(cell.messages.len(), 1, "and no other: {:?}", cell.messages);
    }

    let Position::Cell(left_out) = &lines[2].groups[1][0] else {
        panic!("the Gloves line's portraits position holds the left-out cell")
    };
    assert_eq!(left_out.text, "1 out", "Other/readme.txt alone");
    assert!(
        dropped_at(&left_out.messages, "Other/readme.txt"),
        "{:?}",
        left_out.messages
    );
    for path in [
        "Kit Configs/XXX/XXX_DEF_5th_realUni.bin",
        "Kit Textures/u0XXXp2.ftex",
        "Kit Textures/u0XXXp4.ftex",
        "Logo/old.bak",
        "Common/old.bak",
        "Collars/old.bak",
    ] {
        assert!(
            !row.label.messages.iter().any(|message| at(message, path)),
            "{path} is not on the label: {:?}",
            row.label.messages
        );
    }
}

#[test]
fn an_export_with_no_note_and_nothing_left_out_leaves_their_places_empty() {
    let mut w = open("view_read_no_note", PesVersion::Pes21);
    let export = w.root.join("old_exports/co Summer");
    fs::create_dir_all(export.join("Kit Configs")).unwrap();
    fs::write(
        export.join("Kit Configs/XXX_DEF_1st_realUni.bin"),
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/kit_configs/4CCG VGL26/XXX_DEF_1st_realUni.bin"),
        )
        .unwrap(),
    )
    .unwrap();
    crate::test_support::complete_old_with_a_face(&export);
    let save = game_save(&w.documents, PesVersion::Pes21, None);

    // The premises: the export reads through; nothing is left out; the
    // config names a kit the absent Note gives no entry, so no
    // `Kits/p1/colors.txt` is planned.
    let read = read_directly(&w, "co Summer", &save);
    let findings = findings_of(&read);
    assert!(
        !findings
            .iter()
            .any(|message| { message.code.code.as_ref() == "leftover_dropped" }),
        "nothing is left out: {findings:?}"
    );
    assert!(
        findings.iter().copied().any(|message| {
            message.code.code.as_ref() == "config_without_kit_entry"
                && at(message, "Kit Configs/XXX_DEF_1st_realUni.bin")
        }),
        "a config_without_kit_entry at the config's path: {findings:?}"
    );
    assert!(
        !planned_outputs(&read).contains(&"Kits/p1/colors.txt"),
        "no Kits/p1/colors.txt is planned: {:?}",
        planned_outputs(&read)
    );
    drop(read);

    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Summer");
    let RowBody::Lines(lines) = &row.body else {
        panic!("a read export is lines: {:?}", row.body)
    };
    assert!(
        matches!(lines[1].groups[1][0], Position::Empty),
        "no Note, no Note cell: {:?}",
        lines[1].groups[1][0]
    );
    assert!(
        matches!(lines[2].groups[1][0], Position::Empty),
        "nothing left out, no left-out cell: {:?}",
        lines[2].groups[1][0]
    );
    let Position::Cell(k1) = &lines[0].groups[2][1] else {
        panic!(
            "K1 holds a cell for its config's finding: {:?}",
            lines[0].groups[2][1]
        )
    };
    assert_eq!(k1.text, "K1");
    assert!(
        k1.kit_icon.is_none(),
        "no planned colors.txt, no swatch: {:?}",
        k1.kit_icon
    );
    assert!(
        k1.messages
            .iter()
            .any(|message| { message.code.code.as_ref() == "config_without_kit_entry" }),
        "K1 holds the config_without_kit_entry: {:?}",
        k1.messages
    );
}

#[test]
fn two_exports_stand_six_points_further_apart_than_an_export_s_lines() {
    let mut w = open("view_row_gap", PesVersion::Pes21);
    minimal_old_export(&w, "co Spring", "/co/");
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    let [above, below] = ["/co/", "/trg/"].map(|label| {
        let cell = nodes.iter().find(|node| node.value() == Some(label));
        cell.expect("the export's label").bounds().unwrap()
    });
    assert_eq!(
        below.y0 - above.y1,
        2.0 + 6.0,
        "the space after every line, then the space between exports"
    );
}

#[test]
fn an_export_that_cannot_be_read_is_one_message_line() {
    let mut w = open("view_read_unreadable", PesVersion::Pes21);
    // A folder holding no old export, a team the save does not hold, and a
    // clean export: the first two are one message line each.
    fs::create_dir_all(w.root.join("old_exports/readme only")).unwrap();
    fs::write(w.root.join("old_exports/readme only/readme.md"), b"x").unwrap();
    minimal_old_export(&w, "trg Spring", "/trg/");
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let expected = crate::messages::catalog()
        .iter()
        .find(|row| row.code == "no_old_export")
        .expect("the catalog holds no_old_export")
        .when
        .replace('`', "");
    let no_export = grid_row(&w, "readme only");
    let export_grid::RowBody::Messages(messages) = &no_export.body else {
        panic!(
            "an unreadable export is one message line: {:?}",
            no_export.body
        )
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(
        &message.text, &expected,
        "the catalog's `when`, backticks removed"
    );
    assert_eq!(message.tone, Tone::Error);
    assert!(message.buttons.is_empty());
    assert_eq!(no_export.label.outline, Some(Outline::Error));
    assert!(!no_export.off, "stopped, and not drawn as left out");

    let refused = grid_row(&w, "trg Spring");
    let export_grid::RowBody::Messages(messages) = &refused.body else {
        panic!("a refused export is one message line: {:?}", refused.body)
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(message.tone, Tone::Error);
    assert_eq!(message.text, "The save holds no team named /trg/");
    assert_eq!(refused.label.outline, Some(Outline::Error));
    assert!(!refused.off, "refused, and not drawn as left out");

    let clean = grid_row(&w, "co Spring");
    assert!(
        matches!(clean.body, RowBody::Lines(_)),
        "the clean export is lines"
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the clean export is ready"
    );

    // A Save text that names no save: every team export's read refuses with
    // the load's error, and nothing is ready.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    read_to_end(&mut w);
    let clean = grid_row(&w, "co Spring");
    let export_grid::RowBody::Messages(messages) = &clean.body else {
        panic!(
            "a save that fails to load leaves a message row: {:?}",
            clean.body
        )
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert!(
        message.text.contains("cannot read the savefile"),
        "the row holds the save's load error: {}",
        message.text
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "no export is ready"
    );
}

#[test]
fn with_no_save_a_team_export_is_not_read() {
    let mut w = open("view_read_no_save", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // A referee export, completed: `refs.txt` and a referee folder, read
    // with no save.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    crate::test_support::complete_old_with_a_face(&refs);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let team = grid_row(&w, "co Spring");
    assert_eq!(team.label.state, CellState::Unchecked);
    assert!(
        matches!(&team.body, RowBody::Lines(lines) if lines.is_empty()),
        "a team export with no save is its label alone: {:?}",
        team.body
    );
    let referee = grid_row(&w, "refs 2026");
    assert_eq!(
        referee.label.state,
        CellState::FullOk,
        "the referee export is read with no save"
    );
    assert!(!referee.off, "read, and not drawn as left out");
    // A refused read's label is `FullOk` too: the read went through.
    assert!(
        matches!(referee.body, RowBody::Lines(_)) && referee.label.outline != Some(Outline::Error),
        "the referee export's read was not refused: {:?} {:?}",
        referee.label.outline,
        referee.body
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the team export is unread and the Save field empty"
    );
}

/// Asserts that the pointer resting on the disabled Upgrade shows `tip`.
fn assert_upgrade_tip(w: &mut Window, tip: &str) {
    let nodes = draw_empty(w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(upgrade.is_disabled(), "{tip}");
    assert!(
        tooltip_shows(w, centre(upgrade), |text| text == tip),
        "{tip}"
    );
}

// EU-GUI-01, EU-GUI-07
#[test]
fn upgrade_s_tip_gives_what_holds_it_back() {
    let mut w = open("view_upgrade_off", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // A referee export is ready whatever the Save field holds.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    crate::test_support::complete_old(&refs);
    draw_empty(&mut w);
    assert!(w.tool.reads.is_running(), "premise");
    assert_upgrade_tip(&mut w, "Waiting for the old exports to be read");

    read_to_end(&mut w);
    assert!(w.tool.reads.any_ready(), "premise: the referee export");
    assert_upgrade_tip(&mut w, "Fill in the Save field first");

    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    read_to_end(&mut w);
    assert_eq!(w.tool.upgrade_off(), None);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled());

    // A team export alone is not ready without a save, and the field is what to fix.
    let mut w = open("view_upgrade_no_save", PesVersion::Pes21);
    minimal_old_export(&w, "co Spring", "/co/");
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert!(!w.tool.reads.any_ready(), "premise");
    assert_upgrade_tip(&mut w, "Fill in the Save field first");

    let mut w = open("view_upgrade_none_ready", PesVersion::Pes21);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_upgrade_tip(&mut w, "No old export is ready to upgrade");

    // A referee export with no `refs.txt` is not ready, and no save would help it.
    let mut w = open("view_upgrade_refs_not_ready", PesVersion::Pes21);
    let folder = w.root.join("old_exports/refs 2026/Players/arbiter");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("boots.fmdl"), b"boots").unwrap();
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.save_text, "", "premise: no save found");
    assert_upgrade_tip(&mut w, "No old export is ready to upgrade");
}

// EU-GUI-16
#[test]
fn another_exports_folder_reads_the_exports_again() {
    let mut w = open("view_exports_folder_changed", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let to = |w: &Window| grid_row(w, "co Spring").label.to.clone();
    assert_eq!(to(&w).as_deref(), Some("exports/co Full Spring"));

    w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("cup exports");
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(to(&w).as_deref(), Some("cup exports/co Full Spring"));
    draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "one read of one change");
}

#[test]
fn an_edit_while_a_read_runs_reads_again() {
    let mut w = open("view_read_again", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // The first frame starts a read with the empty Save text, and no tick
    // polls it below: each later start finds it running.
    draw_empty(&mut w);
    // A save path that does not exist: a start that only asks to run again.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    // With no tick between, the field takes a real save's path: the read
    // asked to run again once the running one ends is this text's.
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!(
            "the second read's row is lines, not the first's message: {:?}",
            row.body
        )
    };
    assert_eq!(lines[0].name, Some("Face"));
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the second read left the export ready"
    );
}

#[test]
fn a_read_that_another_follows_leaves_the_rows_as_they_were() {
    let mut w = open("view_read_superseded", PesVersion::Pes21);
    old_export(&w, "co Spring");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let before = grid_row(&w, "co Spring").clone();

    // This read's row says that the save cannot be read.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    wait_until("the first read did not end", || {
        w.tool.reads.ended_unpolled()
    });
    tick(&mut w);
    assert!(w.tool.reads.is_running(), "premise: the other has started");
    assert_eq!(*grid_row(&w, "co Spring"), before);
}

#[test]
fn while_a_read_runs_the_grid_paints_reading() {
    let mut w = open("view_read_checking", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    // The fills are read the way `export_grid`'s own tests read them: the
    // Checking state's is the strong text colour, the read's `FullOk` the
    // palette's.
    let visuals = w.window.ctx.style_of(egui::Theme::Dark).visuals.clone();
    let checking = visuals.strong_text_color();
    let full_ok = studio_core::theme::palette(&visuals).grid_full_ok;
    let label = |nodes: &[accesskit::Node]| {
        nodes
            .iter()
            .find(|node| node.value() == Some("/co/") || node.label() == Some("/co/"))
            .expect("the row's label")
            .bounds()
            .expect("a widget has bounds")
    };
    let nodes = draw_empty(&mut w);
    assert!(
        fills_over(&w.window.shapes, label(&nodes), checking),
        "the label paints the Checking fill while the read runs"
    );
    // A new window's first frames ask for an immediate repaint of their own;
    // past them the read's ask is the only one left.
    for _ in 0..3 {
        draw_empty(&mut w);
    }
    assert_eq!(
        w.window.repaint_delay,
        Duration::from_millis(100),
        "a frame is asked for to look at the read again"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        w.window.repaint_delay,
        Duration::MAX,
        "an idle frame asks for no repaint"
    );
    let bounds = label(&nodes);
    assert!(
        !fills_over(&w.window.shapes, bounds, checking),
        "after the read the label is not Checking"
    );
    assert!(
        fills_over(&w.window.shapes, bounds, full_ok),
        "the label paints its read's FullOk fill"
    );
}

// EU-GUI-02
#[test]
fn a_run_upgrades_and_ends_with_the_notice_and_the_accent() {
    let mut w = open("view_run", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // The reference the window's output compares against: a second copy of
    // `co Spring`, completed as `old_export` completes it, upgraded by
    // `cli::run` in `w`'s context.
    let input = w.root.join("second/co Spring");
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring"),
        &input,
    );
    crate::test_support::complete_old_with_a_face(&input);
    let reference = w.root.join("reference");
    let args = [
        std::ffi::OsString::from("export-upgrader"),
        std::ffi::OsString::from("upgrade"),
        input.into_os_string(),
        std::ffi::OsString::from("--savefile"),
        save.as_os_str().to_owned(),
        std::ffi::OsString::from("-o"),
        reference.as_os_str().to_owned(),
    ];
    let matches = crate::cli::command().try_get_matches_from(args).unwrap();
    assert_eq!(
        crate::cli::run(&matches, &w.ctx, &Arc::default()).unwrap(),
        0,
        "the reference run"
    );

    let visuals = w.window.ctx.style_of(egui::Theme::Dark).visuals.clone();
    let blue = visuals.selection.bg_fill;
    let edge = studio_core::theme::edge_color(&visuals, blue);
    draw_empty(&mut w);
    let before = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        !fills_over(&w.window.shapes, before, blue),
        "no accent before the run"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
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
    // The log keeps to its end: the first frame asks for the scroll, the
    // second draws there.
    draw_empty(&mut w);
    draw_empty(&mut w);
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
    // The accent is read off the paint, not the flag: the selection blue's
    // fill and its edge at rest, as the Compiler's upgrade button is read.
    let after = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        fills_over(&w.window.shapes, after, blue),
        "a run that wrote an export fills Switch to the Compiler blue"
    );
    assert_eq!(
        strokes_over(&w.window.shapes, after).last(),
        Some(&egui::Stroke::new(1.0, edge)),
        "the accent's edge is the selection blue's own at rest"
    );
    // The count cell still lists what the run left out.
    click_cell(&mut w, "1 out");
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        detail::section_lines(&nodes, "From", "To"),
        ["Other/readme.txt"]
    );
    detail::window_link(&w, &nodes, "leftover_dropped");
    detail::escape(&mut w);
    // A log line's code is a link: the click asks the shell for the help at
    // that message.
    let nodes = draw_empty(&mut w);
    let link = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Link)
        .find(|node| node.label() == Some("migration_clean"))
        .expect("the migration_clean code's link in the log");
    click(&mut w, link);
    let code = w
        .tool
        .lines
        .iter()
        .filter_map(|line| line.code.as_ref())
        .find(|code| code.code.as_ref() == "migration_clean")
        .expect("the log holds the migration_clean line")
        .clone();
    assert_eq!(
        w.requests.try_recv(),
        Ok(ShellRequest::OpenHelp(HelpTarget::message(&code))),
        "the code link asks the shell for the help"
    );
    click(&mut w, button(&nodes, "Switch to the Compiler"));
    match w.requests.try_recv() {
        Ok(ShellRequest::SwitchTool(tool)) => assert_eq!(tool, "compiler"),
        other => panic!("the click asks the shell to switch, not {other:?}"),
    }

    // A second run on the same window: `co Spring`'s output now exists and
    // `/trg/` is not in the save, so nothing is written; the log holds the
    // read's lines and only the second run's.
    minimal_old_export(&w, "trg Spring", "/trg/");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the second run's end sends a notice")
    };
    assert_eq!(notice.text, "No export upgraded: check the log");
    assert_eq!(notice.kind, NoticeKind::Error);
    assert!(notice.action.is_none());
    let after = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        !fills_over(&w.window.shapes, after, blue),
        "no accent: the second run wrote nothing"
    );
    let log = w
        .tool
        .lines
        .iter()
        .map(|line| line.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        log.contains("Upgraded: 0. Not upgraded: 2."),
        "the second run's tally:\n{log}"
    );
    assert!(
        !log.contains("Upgraded: 1. Not upgraded: 0."),
        "the first run's tally is gone:\n{log}"
    );
}

// What the notice counts: the exports written, not the ones processed.
#[test]
fn the_notice_counts_only_the_exports_written() {
    let mut w = open("view_run_count", PesVersion::Pes21);
    old_export(&w, "co Spring");
    minimal_old_export(&w, "co - Autumn", "/co/");
    // /trg/ (822) is absent from the PES 21 fixture save, so its upgrade is
    // refused: processed, never written.
    minimal_old_export(&w, "trg Spring", "/trg/");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    assert_eq!(
        notice.text, "Upgraded 2 exports",
        "two written exports, not three processed"
    );

    // In the run's lines, after the read's, the refused export is one Error
    // line naming it and giving the reason; the run's empty separator lines
    // show nothing, and the naming lines and tally are Info lines.
    let reason = format!(
        "--savefile {} does not hold the export's team /trg/",
        save.display()
    );
    let errors: Vec<&studio_core::LogLine> = w.tool.lines[w.tool.read_len..]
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
        "Upgrading co - Autumn",
        "Upgrading trg Spring",
        "Upgraded: 2. Not upgraded: 1.",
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
    // `co Spring` reads ready, so Upgrade is enabled; its output appears after
    // the read and `/trg/` is not in the save, so the run writes nothing.
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    fs::create_dir_all(w.root.join("exports/co Full Spring")).unwrap();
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
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    let into = w.root.join("cup exports").display().to_string();
    assert!(
        painted(&w).iter().any(|text| text == &into),
        "the `into` path is the configured exports folder"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    // The run wrote the one upgraded export's folder under `cup exports`,
    // and no `exports` folder exists beside the app.
    let entries = fs::read_dir(w.root.join("cup exports"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(
        entries.len(),
        1,
        "`cup exports` holds the one upgraded export's folder"
    );
    assert!(
        entries[0].path().is_dir(),
        "the upgraded export's folder is a folder"
    );
    assert!(
        !w.root.join("exports").exists(),
        "no `exports` folder: the setting names `cup exports`"
    );
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    let action = notice.action.expect("the notice carries its action");
    assert_eq!(
        action.effect,
        ActionEffect::OpenFolder(w.root.join("cup exports")),
        "the action opens the configured exports folder"
    );
}

#[test]
fn during_a_run_the_controls_but_cancel_are_disabled() {
    let mut w = open("view_run_controls", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release_tx = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Cancel").is_disabled(),
        "Cancel is enabled while a run goes"
    );
    assert!(
        !nodes.iter().any(|node| node.label() == Some("Upgrade")),
        "the run's button reads Cancel, not Upgrade"
    );
    assert!(
        button(&nodes, "Switch to the Compiler").is_disabled(),
        "Switch to the Compiler is disabled while a run goes"
    );
    assert!(
        save_field(&nodes).is_disabled(),
        "the Save field is disabled while a run goes"
    );
    // The enabled Cancel shows no tip.
    let at = centre(button(&nodes, "Cancel"));
    w.window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    draw(&mut w, vec![egui::Event::PointerMoved(at)]);
    let mut tip = false;
    for _ in 0..30 {
        if draw_empty(&mut w)
            .iter()
            .any(|node| node.role() == accesskit::Role::Tooltip)
        {
            tip = true;
            break;
        }
    }
    assert!(!tip, "no tip on Cancel while a run goes");
    release_tx.send(()).unwrap();
    tick_until_done(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "Upgrade is enabled again once the run has ended"
    );
    // The stub run wrote nothing: idle again, Switch and the Save field are
    // enabled and Switch is not toggled.
    let switch = button(&nodes, "Switch to the Compiler");
    assert!(!switch.is_disabled(), "Switch is enabled once idle");
    assert!(!toggled(switch), "no accent: the run wrote nothing");
    assert!(
        !save_field(&nodes).is_disabled(),
        "the Save field is enabled once idle"
    );
}

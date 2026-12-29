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
use export_grid::CellState;
use pes_version::PesVersion;
use studio_core::shell::DEFAULT_PANE_WIDTH;
use studio_core::{
    AppPaths, Disposition, PipelineEvent, PipelineEventEnvelope, RunId, Scope, Settings,
    ShellRequest, StudioTool, ToolContext,
};

use crate::Tool;
use crate::cancel::RunCancel;
use crate::cli::{Coverage, UpgradeArgs};
use crate::messages::{Code, tool_message};
use crate::test_support::{scratch, test_ctx};
use crate::upgrade::FIRST_RUN;
use crate::view::Look;

mod args;
mod cells;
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
mod reads;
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
    /// Whether the app's window is the one the system gives the keyboard to.
    focused: bool,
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
            focused: true,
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
            focused: self.focused,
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

/// The delays of the frames that `w`'s tool asks for from now on, in order.
fn asked_frames(w: &Window) -> Arc<Mutex<Vec<Duration>>> {
    let asked: Arc<Mutex<Vec<Duration>>> = Arc::default();
    w.ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
    asked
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

/// `key` pressed with `modifiers` held.
fn key_down(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// `key` pressed alone.
fn plain_key(key: egui::Key) -> egui::Event {
    key_down(key, egui::Modifiers::NONE)
}

/// The Save field clicked, which gives it the keyboard.
fn focus_save(w: &mut Window) {
    let nodes = draw_empty(w);
    let at = centre(save_field(&nodes));
    draw(w, press(at));
    draw(w, release(at));
}

/// `text` typed into the Save field, then Enter; the frame after's nodes.
fn type_into_save(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    focus_save(w);
    draw(w, vec![egui::Event::Text(text.to_owned())]);
    draw(w, vec![plain_key(egui::Key::Enter)]);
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

/// The verdict the upgrade sends for an export it wrote, after that export's
/// `ExportProcessed`.
fn written() -> PipelineEvent {
    verdict(Code::MigrationClean)
}

/// The verdict the upgrade sends for an export its findings kept from being
/// written, after that export's `ExportProcessed`.
fn not_written() -> PipelineEvent {
    verdict(Code::MigrationNotClean)
}

/// The finding `code` as the upgrade sends an export's verdict.
fn verdict(code: Code) -> PipelineEvent {
    PipelineEvent::Message(tool_message(code, Scope::Run, Disposition::Keep, vec![]))
}

/// `tool.start_run` over `keys` with a command that sends `before`, waits for
/// the test's release, sends `after`, then makes the upgrade's cancel check
/// before its next export, and ends with the upgrade's exit code: 1 once an
/// export was not clean. Returns once `before` has reached the tool, with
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
    let mut sent = before.iter().chain(&after);
    let exit_code = u8::from(sent.any(|envelope| envelope.event == not_written()));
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
        Ok(exit_code)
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

/// `text` replacing the Save field's whole content, then Enter: all is selected
/// and deleted first, since an empty text event deletes nothing. The frame
/// after's nodes.
fn replace_save(w: &mut Window, text: &str) -> Vec<accesskit::Node> {
    focus_save(w);
    draw(
        w,
        vec![
            key_down(egui::Key::A, egui::Modifiers::COMMAND),
            plain_key(egui::Key::Backspace),
            egui::Event::Text(text.to_owned()),
        ],
    );
    draw(w, vec![plain_key(egui::Key::Enter)]);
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

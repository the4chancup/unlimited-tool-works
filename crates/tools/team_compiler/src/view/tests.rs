//! The view's headless-window tests: one egui context with AccessKit on, run a frame
//! at a time. The tests are `tests/`'s files, one per concern; the helpers they
//! share live here.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use aesthetics_export::test_exports::Requirement;
use crossbeam_channel::{Receiver, unbounded};
use egui::accesskit;
use export_grid::{Cell, IdCell, KitIcon, Position, RowBody, Tone, TopBox};
use pes_version::PesVersion;
use studio_core::shell::DEFAULT_PANE_WIDTH;
use studio_core::{
    AppPaths, Disposition, ExportId, Message, MessageCode, Scope, Settings, ShellRequest,
    StudioTool,
};

use super::*;
use crate::Tool;
use crate::check::live::{LiveCheck, Reach};
use crate::pes_edits::EditSearch;
use crate::settings::default_table;
use crate::test_files::complete;
use crate::testing::{
    ScratchFolder, copy_tree, install_file, install_pes, names_in, poll_until_done, sandbox,
    tool_context,
};

/// A headless window: one egui context with AccessKit on and animations off (so a
/// collapsing header is fully open on the frame after its click), run a frame at a time.
struct Headless {
    ctx: egui::Context,
    /// The size of the pane a frame is drawn in: the default window's width, until a test
    /// changes it.
    screen: egui::Vec2,
    /// The last frame's ask for the next repaint: `Duration::MAX` when nothing asked.
    repaint_delay: Duration,
    /// The last frame's painted shapes.
    shapes: Vec<egui::epaint::ClippedShape>,
    /// The clipboard: the text the latest `CopyText` command put on it, kept until
    /// another copy replaces it, as a real clipboard's contents are.
    copied: Option<String>,
    /// What the next frame's input drops on the window.
    dropped: Vec<egui::DroppedFileHandle>,
    /// What each frame's input holds dragged over the window.
    hovered: Vec<egui::HoveredFile>,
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
            screen: egui::vec2(DEFAULT_PANE_WIDTH, 780.0),
            repaint_delay: Duration::MAX,
            shapes: Vec::new(),
            copied: None,
            dropped: Vec::new(),
            hovered: Vec::new(),
        }
    }

    /// Runs one frame of `contents` in a pane of `screen`'s size with `events` as its input;
    /// returns what `contents` returned and the frame's AccessKit nodes, and keeps its shapes
    /// in `shapes`.
    fn frame<R>(
        &mut self,
        events: Vec<egui::Event>,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, Vec<accesskit::Node>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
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

/// A context with no sandbox behind it, for frames that start no run.
fn settings_only_context() -> ToolContext {
    tool_context(Path::new("exe"), "")
}

/// `tool_context` for a `version` install (`tool_context` itself is always PES 21's):
/// the same settings built by hand, `pes_version` aside.
fn tool_context_at(root: &Path, version: PesVersion) -> ToolContext {
    tool_context_with_settings(root, version).0
}

/// `tool_context_at`'s context, the shared settings it is built on, so a test writes
/// them through the lock as the sidebar does, and the receiving end of its shell
/// requests, so a test reads what a click asked of the shell.
fn tool_context_with_settings(
    root: &Path,
    version: PesVersion,
) -> (ToolContext, Arc<Mutex<Settings>>, Receiver<ShellRequest>) {
    let mut settings = Settings::parse("").unwrap();
    settings.common.pes_version = version;
    settings.common.pes_folder_path = root.join("PES").display().to_string();
    // Before `merge_defaults` fills `savefile_path` with `auto`: an existing key is kept.
    let mut tool = settings.tool(TOOL_ID).cloned().unwrap_or_default();
    tool.entry("savefile_path").or_insert_with(|| {
        toml::Value::String(root.join("save").join("EDIT00000000").display().to_string())
    });
    settings.set_tool(TOOL_ID, tool);
    settings.merge_defaults(TOOL_ID, &default_table());
    let (events_tx, _events_rx) = unbounded();
    let (requests_tx, requests_rx) = unbounded();
    let settings = Arc::new(Mutex::new(settings));
    let ctx = ToolContext::new(
        settings.clone(),
        AppPaths {
            exe_dir: root.to_path_buf(),
            data_dir: Some(root.join("data")),
        },
        events_tx,
        requests_tx,
    );
    (ctx, settings, requests_rx)
}

/// Makes `path` the teams list that the settings of `ctx` name.
fn name_teams_list(ctx: &ToolContext, path: &str) {
    let mut table = ctx.tool_settings(TOOL_ID);
    let path = toml::Value::String(path.to_owned());
    table.insert("teams_list_path".to_owned(), path);
    ctx.set_tool_settings(TOOL_ID, table);
}

/// The shared settings' PES folder made `folder`, as the sidebar's pick writes it.
fn set_pes_folder(settings: &Arc<Mutex<Settings>>, folder: &Path) {
    settings.lock().unwrap().common.pes_folder_path = folder.display().to_string();
}

/// The scene of a PES-folder switch: `root`'s install holds `first` as its `DpFileList.bin`
/// and `other`'s `second` (each a PES 2017 install with every listed CPK in `download/`),
/// the context and its shared settings pointing at `root`'s.
fn two_installs(
    test: &str,
    first: &[u8],
    second: &[u8],
) -> (
    ScratchFolder,
    ScratchFolder,
    ToolContext,
    Arc<Mutex<Settings>>,
) {
    let temp = sandbox(test);
    install(temp.path(), 2017, first, None);
    let other = crate::testing::scratch(&format!("{test}_other"));
    install(other.path(), 2017, second, None);
    let (ctx, settings, _requests) = tool_context_with_settings(temp.path(), PesVersion::Pes17);
    (temp, other, ctx, settings)
}

/// `root`'s exports folder setting made another folder, and its teams list one that cannot be read:
/// the check this starts is refused, so the grid keeps the rows of the folder before.
fn name_another_folder_unchecked(root: &Path, settings: &Arc<Mutex<Settings>>) {
    let elsewhere = root.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(root.join("data/teams_list.txt"), "no team\n").unwrap();
    settings.lock().unwrap().common.exports_folder_path = elsewhere;
}

/// The tracer export, whose player and goalkeeper kit the grid's exports are built from.
fn tracer() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tracer/studio/egg Midcup Tracer")
}

/// A test CPK's bytes: `name`'s own bytes cycled to the placeholder's 6,272 (`size_text`'s
/// "6.1 KiB"), so a renamed file is told from the file that took its name.
fn cpk_bytes(name: &str) -> Vec<u8> {
    name.bytes().cycle().take(6272).collect()
}

/// The PES 2017 install's `DpFileList.bin` (`examples/DpFileList.bin`), the old
/// faces/uniform list.
fn pes17_list() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/DpFileList.bin"))
        .unwrap()
}

/// A `PES<year>.exe` install under `root`: `download/` holding `list` as its
/// `DpFileList.bin` and `cpk_bytes` for every CPK it names but `missing` (`None` for none).
fn install(root: &Path, year: u16, list: &[u8], missing: Option<&str>) {
    let download = root.join("PES/download");
    fs::create_dir_all(&download).unwrap();
    fs::write(root.join(format!("PES/PES{year}.exe")), "the game").unwrap();
    fs::write(download.join("DpFileList.bin"), list).unwrap();
    for name in cpk::dp_file_list::read(list).unwrap() {
        if Some(name.as_str()) != missing {
            fs::write(download.join(&name), cpk_bytes(&name)).unwrap();
        }
    }
}

/// `root`'s teams list: `702 /a/`, `714 /co/` and the sandbox's `792 /egg/`.
fn list_teams(root: &Path) {
    write_teams_list(root, "792\t/egg/\n");
}

/// `root`'s teams list without the tracer's team: `702 /a/` and `714 /co/`.
fn list_teams_but_egg(root: &Path) {
    write_teams_list(root, "");
}

/// `root`'s teams list: `702 /a/` and `714 /co/`, then the rows `more` holds.
fn write_teams_list(root: &Path, more: &str) {
    fs::write(
        root.join("data/teams_list.txt"),
        format!("ID\tName\n702\t/a/\n714\t/co/\n{more}"),
    )
    .unwrap();
}

/// The player folder `folder` of `root`'s export `export`, a copy of the tracer's player,
/// which checks clean.
fn add_player(root: &Path, export: &str, folder: &str) {
    let player = tracer().join("Players/05 - The Chad Stormworks Player");
    copy_tree(
        &player,
        &root
            .join("exports")
            .join(export)
            .join("Players")
            .join(folder),
    );
}

/// The kit folder `folder` of `root`'s export `export`, a copy of the tracer's
/// goalkeeper kit.
fn add_kit(root: &Path, export: &str, folder: &str) {
    copy_tree(
        &tracer().join("Kits/g1"),
        &root.join("exports").join(export).join("Kits").join(folder),
    );
}

/// The menu icon `number` in `colors`, as a kit cell carries it.
fn kit_icon(number: u8, colors: [[u8; 3]; 2]) -> KitIcon {
    KitIcon {
        number,
        colors: colors.map(|[r, g, b]| egui::Color32::from_rgb(r, g, b)),
    }
}

/// The menu icon and colours an `add_kit` kit lists.
fn tracer_icon() -> KitIcon {
    kit_icon(11, [[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]])
}

/// Writes `bytes` to `path` under `root`'s exports, its folders created.
fn add_file(root: &Path, path: &str, bytes: &[u8]) {
    let path = root.join("exports").join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// `root`'s export `name`, with a roster of one player.
fn add_rostered(root: &Path, name: &str) {
    add_file(root, &format!("{name}/players.txt"), b"01 Hibiki\n");
    add_player(root, name, "Hibiki");
}

/// The archive `fixture` in `root`'s exports, named `name`.
fn add_archive(root: &Path, fixture: &str, name: &str) {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources");
    fs::copy(sources.join(fixture), root.join("exports").join(name)).unwrap();
}

/// The finding a line of `players.txt` that cannot be read leaves on its export's label.
const UNREADABLE_LINE: &str = "players_txt_line_invalid";

/// Makes the roster of `root`'s export `name`, an `add_rostered` one, unreadable, its size and
/// modified time as they were: a check that reads the export finds [`UNREADABLE_LINE`], and one
/// that compares it with the last check sees no change.
fn break_unseen(root: &Path, name: &str) {
    let path = root.join("exports").join(name).join("players.txt");
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path, b"xx Hibiki\n").unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
}

/// Whether the grid shows `UNREADABLE_LINE` on the label of `team`'s row.
fn line_unreadable(tool: &mut Tool, team: &str) -> bool {
    grid::codes(&row(tool.rows(), team).label).contains(&UNREADABLE_LINE)
}

/// Ticks `tool` until its grid's rows have been replaced `version` times since it was made, and
/// no further: a tick takes one step of a check at most.
fn steps_up_to(tool: &mut Tool, ctx: &ToolContext, version: u64) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.live_check.rows_version() < version
    });
}

/// Ticks `tool` until its grid's check has handed over one more step.
fn next_step(tool: &mut Tool, ctx: &ToolContext) {
    let version = tool.live_check.rows_version() + 1;
    steps_up_to(tool, ctx, version);
}

/// The next frame once the first step of the check just started is taken: the frame knows which
/// rows the check reads, and shows none of its results yet.
fn compared_frame(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
) -> Vec<accesskit::Node> {
    next_step(tool, ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1
}

/// Whether the last frame, whose nodes are `nodes`, drew the row labelled `label` as being
/// checked.
fn drawn_as_checked(window: &Headless, nodes: &[accesskit::Node], label: &str) -> bool {
    let checking = window.ctx.global_style().visuals.strong_text_color();
    painted_fill(window, cell_rect(nodes, label)) == checking
}

/// The file `path` in `root`'s exports, `megabytes` long and sparse. Under a name of no
/// format the check reads, such as `big.bin`, it is listed and never opened.
fn add_sparse_file(root: &Path, path: &str, megabytes: u64) {
    let file = fs::File::create(root.join("exports").join(path)).unwrap();
    file.set_len(megabytes * 1_048_576).unwrap();
}

/// The rows the tool's grid check makes of `root`'s exports.
fn checked_rows(root: &Path) -> Vec<Row> {
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    tool.live_check.rows().to_vec()
}

/// The row labelled `name`.
fn row<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|row| row.label.text == name)
        .unwrap_or_else(|| panic!("no row {name:?}"))
}

/// The row of the export whose folder or archive is named `name`.
fn keyed<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|row| row.key == name)
        .unwrap_or_else(|| panic!("no row {name:?}"))
}

/// Whether `row` has cells: an export no check has read yet has its label and its ID alone.
fn has_cells(row: &Row) -> bool {
    matches!(&row.body, RowBody::Lines(lines) if !lines.is_empty())
}

/// Whether `row` shows a deep check: a `.7z`'s cells come from its entry table before that.
fn deep_checked(row: &Row) -> bool {
    row.label.state == CellState::FullOk
}

/// The cell at `position` of `row`'s line `line`, column group `group`.
fn position(row: &Row, line: usize, group: usize, position: usize) -> Option<&Cell> {
    let RowBody::Lines(lines) = &row.body else {
        panic!("{} has a message in place of its cells", row.label.text);
    };
    match &lines[line].groups[group][position] {
        Position::Cell(cell) => Some(cell),
        Position::Empty | Position::EmptyWide => None,
    }
}

/// Player `slot`'s cell: 01 to 23 on the first line, a referee's 24 to 35 on the second.
fn player(row: &Row, slot: usize) -> Option<&Cell> {
    position(row, (slot - 1) / 23, 0, (slot - 1) % 23)
}

/// The portraits' cell.
fn portraits(row: &Row) -> Option<&Cell> {
    position(row, 0, 1, 0)
}

/// The kit cell of column `column`: 0 is GK, then K1 to K9.
fn kit(row: &Row, column: usize) -> Option<&Cell> {
    position(row, 0, 2, column)
}

/// Ticks `tool` until its grid check has ended and its rows are in.
fn finish_check(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.live_check.is_running()
    });
}

/// Whether the tool asked the shell to close the window, among the requests `requests`
/// received so far.
pub(super) fn asked_to_close(requests: &Receiver<ShellRequest>) -> bool {
    requests
        .try_iter()
        .any(|request| request == ShellRequest::Close)
}

/// The node of the button (or collapsing header) labeled `label`.
fn button<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| node.label() == Some(label))
        .unwrap_or_else(|| panic!("no widget labeled {label:?}"))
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

/// The pointer at `at`, then the wheel turned there by `notches`, up when it is positive.
fn wheel_notches(at: egui::Pos2, notches: f32) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(at),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, notches),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        },
    ]
}

/// `key` went down, with no modifier.
fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Whether some label widget shows exactly `text`. egui puts a label's text in its
/// AccessKit node's value, not its label.
fn shows_text(nodes: &[accesskit::Node], text: &str) -> bool {
    nodes.iter().any(|node| node.value() == Some(text))
}

/// Whether some widget's node is labelled `label` (a button's or a check box's).
fn labeled(nodes: &[accesskit::Node], label: &str) -> bool {
    nodes.iter().any(|node| node.label() == Some(label))
}

/// A node's bounds as an `egui::Rect`, when it has them.
fn node_rect(node: &accesskit::Node) -> Option<egui::Rect> {
    node.bounds().map(|bounds| {
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    })
}

/// The id egui gives the view's own `Ui` in `Headless`'s frame, from which every id a view
/// widget keeps its state under is built: the central panel's child, its frame's, then the one
/// `edge_to_edge` makes.
fn view_id() -> egui::Id {
    let child = egui::IdSalt::new("child");
    egui::ViewportId::ROOT
        .root_ui_id()
        .with(child)
        .with(child)
        .with(child)
}

/// The lines `window`'s last frame painted in the panels' stroke, each its two ends.
fn panel_lines(window: &Headless) -> Vec<[egui::Pos2; 2]> {
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s } if *s == stroke => Some(*points),
            _ => None,
        })
        .collect()
}

/// The fill painted over `cell` in `window`'s last frame.
fn painted_fill(window: &Headless, cell: egui::Rect) -> egui::Color32 {
    window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.rect == cell => Some(rect.fill),
            _ => None,
        })
        .expect("the cell's fill is painted")
}

/// The rectangle of the painted grid cell reading `text`.
fn cell_rect(nodes: &[accesskit::Node], text: &str) -> egui::Rect {
    let found: Vec<egui::Rect> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some(text))
        .filter_map(node_rect)
        .collect();
    assert_eq!(found.len(), 1, "one cell reads {text:?}");
    found[0]
}

/// A click on `node`: the press frame, the release frame, and the frame after, which shows
/// what the click changed. Returns that frame's nodes.
fn click_on(
    window: &mut Headless,
    node: &accesskit::Node,
    mut frame: impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node>,
) -> Vec<accesskit::Node> {
    let at = centre(node);
    frame(window, press(at));
    frame(window, release(at));
    frame(window, Vec::new())
}

/// A right-click at `at`: the secondary button pressed and released there, then the frame after,
/// whose nodes it returns. `frame` runs each as `click_on`'s does.
fn right_click_at(
    window: &mut Headless,
    at: egui::Pos2,
    mut frame: impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node>,
) -> Vec<accesskit::Node> {
    let secondary = egui::PointerButton::Secondary;
    let down = pointer_button(at, secondary, true);
    frame(window, vec![egui::Event::PointerMoved(at), down]);
    frame(window, vec![pointer_button(at, secondary, false)]);
    frame(window, Vec::new())
}

/// One frame of the bare view over `log` and `detail` — no rows, no check running —
/// for `click_on` and the tests that draw the toolbar alone: the events it is given,
/// its nodes returned.
fn view_frame<'a>(
    ctx: &'a ToolContext,
    log: &'a RunLog,
    panel: &'a mut LogPanel,
    detail: &'a mut GridDetail,
) -> impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node> + 'a {
    move |window, events| {
        window
            .frame(events, |ui| {
                show(ui, ctx, log, panel, &[], Checking::NoRow, detail)
            })
            .1
    }
}

/// A click on the node `nodes` holds labelled `label`, on `tool`'s view: press, release,
/// then the frame after, whose nodes it returns.
fn click_labeled(
    window: &mut Headless,
    nodes: &[accesskit::Node],
    label: &str,
    tool: &mut Tool,
    ctx: &ToolContext,
) -> Vec<accesskit::Node> {
    click_on(window, button(nodes, label), |window, events| {
        window.frame(events, |ui| tool.view(ui, ctx)).1
    })
}

/// Asserts the widget `node` shows the hover text `expected`, its enabled state aside,
/// `frame` running the frames that draw it (as `click_on`'s does): the pointer rests on
/// it until the tooltip shows, failing rather than hanging. The wait needs no real time
/// with `tooltip_delay` turned off, only the frames the pointer needs to read as still.
fn tooltip_is(
    window: &mut Headless,
    node: &accesskit::Node,
    expected: &str,
    frame: impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node>,
) {
    tooltip_at(window, centre(node), expected, frame);
}

/// `tooltip_is` for the pointer resting at `at`: for a painted cell with no text of its own
/// to find its node by.
fn tooltip_at(
    window: &mut Headless,
    at: egui::Pos2,
    expected: &str,
    frame: impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node>,
) {
    tooltip_where(window, at, |text| text == expected, expected, frame);
}

/// The pointer resting at `at` shows a tooltip whose text `fits` within 30 frames, with no
/// tooltip delay; `what` names the text it waits for in the failure.
fn tooltip_where(
    window: &mut Headless,
    at: egui::Pos2,
    fits: impl Fn(&str) -> bool,
    what: &str,
    mut frame: impl FnMut(&mut Headless, Vec<egui::Event>) -> Vec<accesskit::Node>,
) {
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    frame(window, vec![egui::Event::PointerMoved(at)]);
    for _ in 0..30 {
        if frame(window, Vec::new())
            .iter()
            .any(|node| node.value().is_some_and(&fits))
        {
            return;
        }
    }
    panic!("no tooltip {what:?} showed over the widget");
}

/// A tool whose search for players changed in PES never ends, for tests that count or wait for the
/// frames asked for: a search asks for one at its end, whenever that comes.
fn tool_without_edit_search() -> Tool {
    let mut tool = Tool::new();
    tool.edit_search = EditSearch::never_ending();
    tool
}

/// Lets the search for players changed in PES end, so that a click on Compile is answered at once
/// and not held. The grid's check stays where it is, since no tick runs. For a
/// [`tool_without_edit_search`] it would never end.
fn finish_search(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.follow_edits(ctx, Instant::now());
        tool.edit_search.is_running()
    });
}

/// Answers the click on Compile that `tool` holds, if any, once the search it started has ended.
fn answer_click(tool: &mut Tool, ctx: &ToolContext) {
    if tool.held_click.is_some() {
        finish_search(tool, ctx);
        tool.answer_held_click(ctx);
    }
}

/// The view's first frames: the check the window opens with ended and its search for players
/// changed in PES too, and the frame after's nodes, the state the check left (the log's lines, the
/// toolbar's buttons).
fn first_check(tool: &mut Tool, ctx: &ToolContext, window: &mut Headless) -> Vec<accesskit::Node> {
    window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    finish_search(tool, ctx);
    first_check_alone(tool, ctx, window)
}

/// `first_check` for a [`tool_without_edit_search`]: the search still goes.
fn first_check_alone(
    tool: &mut Tool,
    ctx: &ToolContext,
    window: &mut Headless,
) -> Vec<accesskit::Node> {
    // The first frame starts the grid's check.
    window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    finish_check(tool, ctx);
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1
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

    /// A right-click at `at`; the frame after's nodes.
    fn right_click(&mut self, at: egui::Pos2) -> Vec<accesskit::Node> {
        let ToolScene {
            window, tool, ctx, ..
        } = self;
        right_click_at(window, at, |window, events| {
            window.frame(events, |ui| tool.view(ui, ctx)).1
        })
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
        opened_all
            .iter()
            .map(|open| grid::opened(Some(open)))
            .collect()
    }
}

/// The log after a normal compile of `root`'s sandbox, deployed into `install_pes`'s
/// install, and the check that follows the run: the check's lines, then the run's, each of
/// the export's run lines headed by `run_head` (the row's label `/egg/` when the check had
/// listed the row before the run started, else the export's file name).
fn tracer_compile_log(root: &Path, run_head: &str) -> Vec<String> {
    let weights = |file: &str, count: u16| {
        format!(
            "fmdl_weights_not_normalized at Players/05 - The Chad Stormworks Player \
             (file={file}, count={count})"
        )
    };
    vec![
        "Info - /egg/ - export_identified (team=/egg/, id=792)".to_owned(),
        format!("Info - /egg/ - {}", weights("boots.fmdl", 1662)),
        format!("Info - /egg/ - {}", weights("fcl_hair.fmdl", 1662)),
        format!("Info - /egg/ - {}", weights("glove_l.fmdl", 2)),
        "Info - bin_source (bin=TeamColor.bin, cpk=bundled)".to_owned(),
        "Info - bin_source (bin=UniColor.bin, cpk=bundled)".to_owned(),
        "Info - bin_source (bin=UniformParameter.bin, cpk=bundled)".to_owned(),
        format!("Info - {run_head} - {}", weights("boots.fmdl", 1662)),
        format!("Info - {run_head} - {}", weights("fcl_hair.fmdl", 1662)),
        format!("Info - {run_head} - {}", weights("glove_l.fmdl", 2)),
        format!("Info - {run_head} - export_identified (team=/egg/, id=792)"),
        format!(
            "Info - patch_written (path={}, teams=792)",
            root.join("output").join("aesthetics_patch.toml").display()
        ),
        format!(
            "Warning - savefile_missing (patch={}, path={}, command={})",
            root.join("output").join("aesthetics_patch.toml").display(),
            root.join("save").join("EDIT00000000").display(),
            crate::output::savefile::APPLY_COMMAND
        ),
        "Info - Run finished with exit code 0".to_owned(),
    ]
}

/// A finding of the Compiler's `code` at `severity`, about the whole export.
fn finding(code: &'static str, severity: Severity) -> Message {
    Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code),
        },
        severity,
        disposition: Disposition::Keep,
        scope: Scope::Export {
            export_id: ExportId(1),
        },
        context: Vec::new(),
    }
}

/// A row a test check hands back: /egg/'s label alone.
fn label_only_row() -> Row {
    Row {
        key: "egg Midcup Tracer".to_owned(),
        label: Cell::new("/egg/", CellState::FullOk),
        id: Some(IdCell::Known("792".to_owned())),
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    }
}

/// The flat-colour 2048x2048 RGBA PNG the sizes and sort tests share, encoded once
/// for the whole run: a few KB on disk, 5,592,432 bytes in VRAM as the DXT5 the
/// compile makes of it.
fn flat_png() -> &'static [u8] {
    static PNG: OnceLock<Vec<u8>> = OnceLock::new();
    PNG.get_or_init(|| {
        let pixel = [200u8, 30, 40, 128];
        let mut pixels = Vec::with_capacity(2048 * 2048 * 4);
        pixels.extend(std::iter::repeat_n(pixel, 2048 * 2048).flatten());
        dds_convert::encode_png(&pixels, 2048, 2048).unwrap()
    })
}

/// `root`'s export `export`'s player `folder` holding `copies` of [`flat_png`], named
/// `prefix01.png` on.
fn add_png_copies(root: &Path, export: &str, folder: &str, prefix: &str, copies: usize) {
    for index in 1..=copies {
        add_file(
            root,
            &format!("{export}/Players/{folder}/{prefix}{index:02}.png"),
            flat_png(),
        );
    }
}

/// The colour the last frame painted the text run `text` in.
fn colour_of(window: &Headless, text: &str) -> egui::Color32 {
    window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => {
                let colour = shape.galley.job.sections[0].format.color;
                Some(if colour == egui::Color32::PLACEHOLDER {
                    shape.fallback_color
                } else {
                    colour
                })
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no text run of {text:?}"))
}

mod autorun;
mod close;
mod compile;
mod compile_menu;
mod detail;
mod end_notice;
mod exports_drop;
mod fixes;
mod grid;
mod id_cell;
mod launch_pes;
mod live_check;
mod log_panel;
mod pes_edits;
mod pick;
mod pictures;
mod refusals;
mod rights;
mod row_actions;
mod run_cells;
mod run_compile;
mod save_question;
mod settings_form;
mod sizes;
mod sort;
mod stretch;
mod toolbar;
mod upgrade_dpfl;
mod writability;

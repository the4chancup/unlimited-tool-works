//! What stands in the grid's place while the exports folder is empty, and the exports dropped on
//! the window: what is copied, what is refused, and what the strip and the notices say of it.

use std::collections::BTreeMap;

use studio_core::NoticeKind;

use super::save_question::notices;
use super::*;

/// The folder export of /co/ dropped in these tests, and two archives of /egg/'s.
const CO: &str = "co Midcup Map";
const SEVEN_Z: &str = "egg Midcup Tracer.7Z";
const ZIP: &str = "egg Midcup Tracer.zip";
/// The export every sandbox starts with.
const EGG: &str = "egg Midcup Tracer";

const EMPTY: &str = "No exports found";
const OPEN: &str = "Open exports folder";

/// A file or a folder dropped on the window.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        panic!("a dropped export is copied from its path")
    }
}

/// The Compiler's view after its first check, and beside its sandbox's exports folder a `desk`
/// with the exports to drop.
struct DropScene {
    scene: ToolScene,
    settings: Arc<Mutex<Settings>>,
    requests: Receiver<ShellRequest>,
    desk: PathBuf,
    exports: PathBuf,
}

impl DropScene {
    /// The scene over the sandbox `name`, whose exports folder is empty, or holds `EGG` when
    /// `filled`; and the first check's frame.
    fn new(name: &str, filled: bool) -> (DropScene, Vec<accesskit::Node>) {
        let (mut scene, nodes) = ToolScene::new(name, |root| {
            if !filled {
                fs::remove_dir_all(root.join("exports").join(EGG)).unwrap();
            }
            let beside = root.join("desk");
            add_player(&beside, CO, "03 - B");
            add_file(&beside, &format!("{CO}/colors.txt"), b"#c11200\n");
            add_archive(&beside, "egg Midcup Tracer.7z", SEVEN_Z);
            add_archive(&beside, ZIP, ZIP);
        });
        let root = scene.temp.path().to_owned();
        let (ctx, settings, requests) = tool_context_with_settings(&root, PesVersion::Pes21);
        scene.ctx = ctx;
        let scene = DropScene {
            scene,
            settings,
            requests,
            desk: root.join("desk/exports"),
            exports: root.join("exports"),
        };
        (scene, nodes)
    }

    /// The frame `paths` are dropped in.
    fn drop(&mut self, paths: &[PathBuf]) -> Vec<accesskit::Node> {
        self.scene.window.dropped = paths
            .iter()
            .map(|path| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle)
            .collect();
        self.scene.frame(Vec::new())
    }

    /// `drop` for the desk's `names`.
    fn drop_from_desk(&mut self, names: &[&str]) -> Vec<accesskit::Node> {
        let paths: Vec<PathBuf> = names.iter().map(|name| self.desk.join(name)).collect();
        self.drop(&paths)
    }

    /// Ticks the tool until the shell has been asked for one more notice: its kind and its text.
    fn notice(&mut self) -> (NoticeKind, String) {
        let mut shown = None;
        poll_until_done(|| {
            self.scene.tool.tick(&self.scene.ctx);
            shown = self.requests.try_iter().find_map(|request| match request {
                ShellRequest::Notify(notice) => Some(notice),
                _ => None,
            });
            shown.is_none()
        });
        let notice = shown.expect("the wait ends on a notice");
        assert_eq!(notice.action, None, "{}", notice.text);
        (notice.kind, notice.text)
    }

    /// The log's lines that say what became of something dropped, without their `Error - `.
    fn logged(&self) -> Vec<String> {
        let lines = self.scene.tool.run_log.texts();
        lines
            .iter()
            .filter_map(|line| line.strip_prefix("Error - "))
            .filter(|line| line.contains("copied"))
            .map(str::to_owned)
            .collect()
    }
}

/// Every file under `folder`, its path from there with its bytes; for a file, its own bytes.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    if folder.is_file() {
        return BTreeMap::from([(PathBuf::new(), fs::read(folder).unwrap())]);
    }
    let mut found = BTreeMap::new();
    for name in names_in(folder) {
        for (path, bytes) in files(&folder.join(&name)) {
            found.insert(Path::new(&name).join(path), bytes);
        }
    }
    found
}

fn copied(name: &str) -> (NoticeKind, String) {
    let text = format!("{name} copied into the exports folder");
    (NoticeKind::Success, text)
}

fn warning(text: String) -> (NoticeKind, String) {
    (NoticeKind::Warning, text)
}

// TC-GUI-47
#[test]
fn an_empty_exports_folder_is_named_and_opened_in_the_grids_place() {
    let (mut scene, nodes) = DropScene::new("view_drop_empty", false);
    let path = scene.exports.display().to_string();
    let invitation = "Drop an export here: a folder, a .zip or a .7z.";
    for text in [EMPTY, path.as_str(), invitation] {
        assert!(shows_text(&nodes, text), "{text}");
    }
    assert!(!shows_text(&nodes, WORDS.full_ok), "the legend is gone");
    let under = node_rect(button(&nodes, OPEN)).unwrap().bottom();
    let edge = scene
        .scene
        .window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            // The box's sides are dashed too: only a level dash is of its bottom.
            egui::Shape::LineSegment { points: [a, b], .. } if a.y == b.y => Some(a.y),
            _ => None,
        })
        .filter(|y| *y > under)
        .fold(f32::INFINITY, f32::min);
    assert!(
        (edge - under - 24.0).abs() <= 1.0,
        "the edge {edge}, under the button's {under}"
    );

    // The settings name another folder by the click: the one opened is the one shown, and an
    // export dropped then goes where the next check looks.
    let other = scene.scene.temp.path().join("other");
    fs::create_dir(&other).unwrap();
    scene.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("other");
    scene.scene.click_labeled(&nodes, OPEN);
    let shown = fs::canonicalize(&scene.exports).unwrap();
    assert_eq!(scene.scene.opened(), [Some(("folder", shown))]);
    scene.drop_from_desk(&[CO]);
    assert_eq!(scene.notice(), copied(CO));
    assert_eq!(names_in(&other), [CO]);
    assert_eq!(names_in(&scene.exports), Vec::<String>::new());
}

// TC-GUI-47
#[test]
fn a_folder_not_listed_yet_or_with_an_export_shows_no_empty_state() {
    let (mut scene, nodes) = DropScene::new("view_drop_not_empty", true);
    assert!(!shows_text(&nodes, EMPTY), "one export");
    assert!(shows_text(&nodes, WORDS.full_ok), "the legend");

    fs::remove_dir_all(scene.exports.join(EGG)).unwrap();
    scene.scene.tool = Tool::new();
    let nodes = scene.scene.frame(Vec::new());
    assert!(!shows_text(&nodes, EMPTY), "before the first step");

    finish_check(&mut scene.scene.tool, &scene.scene.ctx);
    let nodes = scene.scene.frame(Vec::new());
    assert!(shows_text(&nodes, EMPTY), "premise: the folder is empty");

    let missing = scene.scene.temp.path().join("missing");
    scene.settings.lock().unwrap().common.exports_folder_path = missing;
    finish_check(&mut scene.scene.tool, &scene.scene.ctx);
    let nodes = scene.scene.frame(Vec::new());
    assert!(!shows_text(&nodes, EMPTY), "a refused check");
}

// TC-GUI-47
#[test]
fn exports_dropped_on_the_window_are_copied_one_after_another() {
    for (name, filled) in [("view_drop_on_empty", false), ("view_drop_on_grid", true)] {
        let (mut scene, _) = DropScene::new(name, filled);
        let before = files(&scene.desk);
        let there = names_in(&scene.exports);

        let nodes = scene.drop_from_desk(&[CO, SEVEN_Z]);
        assert!(shows_text(&nodes, "Copying co Midcup Map…"), "{name}");
        // Dropped before the window has heard of the first copy's end.
        scene.drop_from_desk(&[ZIP]);
        for dropped in [CO, SEVEN_Z, ZIP] {
            let nodes = scene.scene.frame(Vec::new());
            let line = format!("Copying {dropped}…");
            assert!(shows_text(&nodes, &line), "{name}: {line}");
            assert_eq!(scene.notice(), copied(dropped), "{name}");
        }
        let nodes = scene.scene.frame(Vec::new());
        let copying = |node: &accesskit::Node| {
            let text = node.value();
            text.is_some_and(|text| text.starts_with("Copying"))
        };
        assert!(!nodes.iter().any(copying), "{name}: the strip after");

        assert_eq!(files(&scene.desk), before, "{name}: the originals");
        for dropped in [CO, SEVEN_Z, ZIP] {
            let copy = files(&scene.exports.join(dropped));
            assert_eq!(copy, files(&scene.desk.join(dropped)), "{name}: {dropped}");
        }
        let mut wanted = [there, [CO, SEVEN_Z, ZIP].map(str::to_owned).to_vec()].concat();
        wanted.sort();
        assert_eq!(names_in(&scene.exports), wanted, "{name}");

        let ToolScene { tool, ctx, .. } = &mut scene.scene;
        tool.start_check(ctx, Reach::Changed);
        finish_check(tool, ctx);
        let mut rows: Vec<String> = tool.rows().iter().map(|row| row.key.clone()).collect();
        rows.sort();
        assert_eq!(rows, wanted, "{name}: a row each");
        let nodes = scene.scene.frame(Vec::new());
        assert!(!shows_text(&nodes, EMPTY), "{name}: the grid is back");
        assert!(shows_text(&nodes, WORDS.full_ok), "{name}: its legend");
    }
}

// TC-GUI-47
#[test]
fn a_name_the_exports_folder_holds_is_refused() {
    let (mut scene, _) = DropScene::new("view_drop_taken", false);
    add_file(scene.scene.temp.path(), &format!("{CO}/notes.txt"), b"ours");
    add_file(scene.scene.temp.path(), SEVEN_Z, b"ours");
    let before = files(&scene.exports);
    scene.drop_from_desk(&[CO, SEVEN_Z]);
    let refusal = |name| format!("{name} is already in the exports folder: nothing copied");
    for name in [CO, SEVEN_Z] {
        assert_eq!(scene.notice(), warning(refusal(name)));
    }
    assert_eq!(files(&scene.exports), before);

    // The next copy's notice takes the refusals' place, and a check follows it.
    scene.drop_from_desk(&[ZIP]);
    assert_eq!(scene.notice(), copied(ZIP));
    let ToolScene { tool, ctx, .. } = &mut scene.scene;
    tool.start_check(ctx, Reach::Changed);
    finish_check(tool, ctx);
    assert_eq!(
        scene.logged(),
        [CO, SEVEN_Z].map(refusal),
        "the refusals alone"
    );
    assert_eq!(notices(&scene.requests), [], "one notice each");
}

// TC-GUI-47
#[test]
fn what_is_no_export_or_holds_the_exports_folder_is_refused() {
    let (mut scene, _) = DropScene::new("view_drop_refused", false);
    let root = scene.scene.temp.path().to_owned();
    let notes = scene.desk.join("notes.txt");
    fs::write(&notes, "a note").unwrap();
    scene.drop(&[notes, root.clone(), root.join("desk/../exports")]);
    let no_export = "notes.txt not copied: an export is a folder, a .zip or a .7z";
    assert_eq!(scene.notice(), warning(no_export.to_owned()));
    for name in ["view_drop_refused", "exports"] {
        let text = format!("{name} not copied: the exports folder is inside it");
        assert_eq!(scene.notice(), warning(text));
    }
    assert_eq!(scene.logged().len(), 3, "a line each");
    assert_eq!(scene.logged()[0], no_export);
    assert_eq!(names_in(&scene.exports), Vec::<String>::new());
}

// TC-GUI-47
#[test]
fn a_copy_that_fails_says_why_and_leaves_nothing() {
    let (mut scene, _) = DropScene::new("view_drop_fails", false);
    let gone = scene.desk.join("co Midcup Gone.zip");
    let reason = fs::File::open(&gone).unwrap_err();
    scene.drop(&[gone]);
    let text = format!("co Midcup Gone.zip not copied: {reason}");
    assert_eq!(scene.notice(), (NoticeKind::Error, text.clone()));
    assert_eq!(scene.logged(), [text]);
    assert_eq!(names_in(&scene.exports), Vec::<String>::new());
}

// TC-GUI-47
#[test]
fn an_export_is_copied_during_a_run_whose_own_line_keeps_the_strip() {
    let (mut scene, _) = DropScene::new("view_drop_during_run", false);
    let (_running, until) = unbounded();
    let finished = RunLog::compiled(Mode::Normal, Duration::from_secs(5), 3, 1_048_576);
    let copying = "Copying co Midcup Map…";
    for (log, line_shown) in [
        (RunLog::in_flight(until.clone()), false),
        (RunLog::in_flight_dpfl(until), true),
        (finished, true),
    ] {
        scene.scene.tool.run_log = log;
        let nodes = scene.drop_from_desk(&[CO]);
        assert_eq!(shows_text(&nodes, copying), line_shown);
        let last_run = |node: &accesskit::Node| {
            let text = node.value();
            text.is_some_and(|text| text.starts_with("Compile finished"))
        };
        assert!(!nodes.iter().any(last_run), "the last run's line");
        assert_eq!(scene.notice(), copied(CO), "at once, whatever runs");
        fs::remove_dir_all(scene.exports.join(CO)).unwrap();
    }
}

// A window at rest draws no frame by itself, so it would show the copy as going on.
#[test]
fn the_end_of_a_copy_asks_for_a_frame() {
    let (mut scene, _) = DropScene::new("view_drop_wakes", false);
    scene.scene.tool.edit_search = EditSearch::never_ending();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let wakes = Arc::clone(&asked);
    scene
        .scene
        .ctx
        .set_wake(move |delay| wakes.lock().unwrap().push(delay));
    scene.drop_from_desk(&[SEVEN_Z]);
    poll_until_done(|| asked.lock().unwrap().is_empty());
    assert_eq!(asked.lock().unwrap()[0], Duration::ZERO);
}

/// The edge of what is outlined for a drop: the lines `window` last drew in the outline's stroke.
pub(super) fn outline(window: &Headless) -> Option<egui::Rect> {
    let visuals = window.ctx.global_style().visuals.clone();
    let stroke = egui::Stroke::new(2.0, visuals.selection.stroke.color);
    let ends = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s } if *s == stroke => Some(*points),
            _ => None,
        });
    ends.map(|[from, to]| egui::Rect::from_two_pos(from, to))
        .reduce(egui::Rect::union)
}

// TC-GUI-47
#[test]
fn the_grids_area_is_outlined_while_files_are_dragged_over_the_window() {
    for (name, filled) in [
        ("view_drop_hover_empty", false),
        ("view_drop_hover_grid", true),
    ] {
        let (mut scene, _) = DropScene::new(name, filled);
        assert_eq!(outline(&scene.scene.window), None, "{name}: premise");
        scene.scene.window.hovered = vec![egui::HoveredFile::default()];
        let nodes = scene.scene.frame(Vec::new());
        let edge = outline(&scene.scene.window).expect("an outline");
        // 4 points inside the area, and `dashed_rect` draws half a point further in.
        assert_eq!([edge.left(), edge.right()], [4.5, 1219.5], "{name}");
        let toolbar = node_rect(button(&nodes, "Compile")).unwrap();
        assert!(edge.bottom() < toolbar.top(), "{name}: over the toolbar");
        if filled {
            let row = cell_rect(&nodes, "/egg/");
            assert!(edge.contains_rect(row), "{name}: around the rows");
            let status = node_rect(button(&nodes, "Status")).unwrap();
            assert!(edge.top() > status.bottom(), "{name}: under the legend");
        } else {
            assert_eq!(edge.top(), 4.5, "{name}: from the top");
        }
        scene.scene.window.hovered.clear();
        scene.scene.frame(Vec::new());
        assert_eq!(outline(&scene.scene.window), None, "{name}: gone after");
    }
}

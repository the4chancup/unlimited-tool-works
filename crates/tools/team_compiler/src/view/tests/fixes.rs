//! The button under a finding that one rename fixes: which findings have it, what a click does
//! on disk, what is refused, and when it waits.

use super::detail::pin_cell;
use super::grid::codes;
use super::*;

/// The folder export of /co/ the scenes check.
const EXPORT: &str = "co Midcup Map";
/// The button of each finding `add_fixable` makes.
const PLAYER: &str = "Rename 15_Snuffy to 15 - Snuffy";
const PORTRAIT: &str = "Rename player_05.dds to 05.dds";
const SETTINGS: &str = "Rename settings.toml.txt to settings.toml";
/// The codes of those findings.
const CODES: [&str; 3] = [
    "player_folder_number_invalid",
    "portrait_name_invalid",
    "file_type_disallowed",
];
const TAKEN: &str = "because that name is already taken";

/// `root`'s only export, `EXPORT`: the player folder `15_Snuffy`, `Portraits/player_05.dds` and
/// player 03's `settings.toml.txt`, each beside something of the same code no rename fixes. Its
/// content is below `layer` ("" or "co Spring/"), its player folders in `Players/`
/// below `doubled` ("" or "Players/").
fn add_fixable(root: &Path, layer: &str, doubled: &str) {
    fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
    let content = format!("{EXPORT}/{layer}");
    for player in ["15_Snuffy", "Snuffy", "03 - B"] {
        add_player(root, &content, &format!("{doubled}{player}"));
    }
    for (path, bytes) in [
        ("Portraits/player_05.dds".to_owned(), "a portrait"),
        ("Portraits/player_70105.dds".to_owned(), "another"),
        (
            format!("Players/{doubled}03 - B/settings.toml.txt"),
            "# Bob's\n",
        ),
        (format!("Players/{doubled}03 - B/setup.exe"), ""),
    ] {
        add_file(root, &format!("{content}/{path}"), bytes.as_bytes());
    }
}

/// `add_fixable`'s export with no folder layer.
fn fixable(root: &Path) {
    add_fixable(root, "", "");
}

impl ToolScene {
    /// Pins the window of the cell reading `cell`, and moves the pointer off the cell: until it
    /// moves, the window lets the pointer through.
    fn pin(&mut self, nodes: &[accesskit::Node], cell: &str) -> Vec<accesskit::Node> {
        pin_cell(&mut self.window, nodes, cell, &mut self.tool, &self.ctx);
        self.frame(vec![egui::Event::PointerMoved(egui::pos2(640.0, 400.0))]);
        self.frame(Vec::new())
    }

    /// The end of the check a click started: the next frame's nodes.
    fn checked(&mut self) -> Vec<accesskit::Node> {
        assert!(self.tool.live_check.is_running(), "a check started");
        finish_check(&mut self.tool, &self.ctx);
        self.frame(Vec::new());
        self.frame(Vec::new())
    }

    /// `path` in `EXPORT`.
    fn at(&self, path: &str) -> PathBuf {
        let export = self.temp.path().join("exports").join(EXPORT);
        path.split('/').fold(export, |at, part| at.join(part))
    }

    /// The text of /co/'s portraits cell.
    fn portraits_text(&mut self) -> String {
        portraits(row(self.tool.rows(), "/co/"))
            .unwrap()
            .text
            .clone()
    }
}

/// The labels of the fix buttons `nodes` holds.
fn fixes_shown(nodes: &[accesskit::Node]) -> Vec<&str> {
    let buttons = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Button);
    buttons
        .filter_map(|node| node.label())
        .filter(|label| label.starts_with("Rename "))
        .collect()
}

/// How many findings of `CODES` the cells of `row` hold.
fn findings(row: &Row) -> usize {
    export_grid::cell_places(row)
        .flat_map(|(_, cell)| codes(cell))
        .filter(|code| CODES.contains(code))
        .count()
}

/// The content of the file at `path`, or the names of a folder's entries.
fn content(path: &Path) -> Vec<u8> {
    if path.is_dir() {
        names_in(path).join("\n").into_bytes()
    } else {
        fs::read(path).unwrap()
    }
}

// TC-GUI-48
#[test]
fn each_finding_with_an_obvious_rename_has_its_button_and_the_one_beside_it_has_none() {
    let (mut scene, nodes) = ToolScene::new("view_fix_buttons", fixable);
    assert_eq!(findings(row(scene.tool.rows(), "/co/")), 6, "premise");
    let portraits = scene.portraits_text();
    for (cell, label) in [("/co/", PLAYER), (&portraits, PORTRAIT), ("03", SETTINGS)] {
        let nodes = scene.pin(&nodes, cell);
        assert_eq!(fixes_shown(&nodes), [label], "{cell}");
        let ToolScene {
            window, tool, ctx, ..
        } = &mut scene;
        let tooltip = "A rename; refused when that name exists";
        tooltip_is(window, button(&nodes, label), tooltip, |window, events| {
            window.frame(events, |ui| tool.view(ui, ctx)).1
        });
    }
}

// The check looks through a folder that holds the whole export, and through a content folder
// doubled inside itself: the findings then name paths the disk does not have.
// TC-GUI-48
#[test]
fn a_click_renames_the_entry_and_the_row_comes_back_without_the_finding() {
    for (test, layer, doubled) in [
        ("view_fix_click", "", ""),
        ("view_fix_click_wrapped", "co Spring/", ""),
        ("view_fix_click_doubled", "", "Players/"),
        ("view_fix_click_both", "co Spring/", "Players/"),
    ] {
        let (mut scene, mut nodes) = ToolScene::new(test, |root| {
            add_fixable(root, layer, doubled);
            add_player(root, "a Midcup Map", "15_Snuffy");
        });
        let player = |name: &str| format!("{layer}Players/{doubled}{name}");
        let portrait = |name: &str| format!("{layer}Portraits/{name}");
        for (label, old, new) in [
            (PLAYER, player("15_Snuffy"), player("15 - Snuffy")),
            (PORTRAIT, portrait("player_05.dds"), portrait("05.dds")),
            (
                SETTINGS,
                player("03 - B/settings.toml.txt"),
                player("03 - B/settings.toml"),
            ),
        ] {
            let case = format!("{test}: {label}");
            let cell = match label {
                PLAYER => "/co/".to_owned(),
                PORTRAIT => scene.portraits_text(),
                _ => "03".to_owned(),
            };
            let (old, new) = (scene.at(&old), scene.at(&new));
            let before = content(&old);
            nodes = scene.pin(&nodes, &cell);
            scene.click_labeled(&nodes, label);
            assert!(!old.exists(), "{case}: {:?}", scene.tool.run_log.texts());
            assert_eq!(content(&new), before, "{case}");
            nodes = scene.checked();
            assert_eq!(fixes_shown(&nodes), Vec::<&str>::new(), "{case}");
            assert!(labeled(&nodes, "Open folder"), "{case}: the window stays");
            nodes = scene.frame(vec![key(egui::Key::Escape)]);
        }
        let co = row(scene.tool.rows(), "/co/");
        assert!(super::player(co, 15).is_some(), "{test}: Snuffy's cell");
        assert_eq!(findings(co), 3, "{test}: those no rename fixes");
        let other = scene.temp.path().join("exports/a Midcup Map/Players");
        assert_eq!(names_in(&other), ["15_Snuffy"], "{test}: /a/'s own");
    }
}

// While Windows hides extensions, a text document renamed to `players.txt` keeps its own `.txt`.
// TC-GUI-48
#[test]
fn a_hidden_txt_beside_the_players_folder_has_its_button() {
    let (mut scene, nodes) = ToolScene::new("view_fix_root", |root| {
        fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
        add_player(root, EXPORT, "03 - B");
        add_file(root, &format!("{EXPORT}/players.txt.txt"), b"03 03 - B\n");
    });
    let label = "Rename players.txt.txt to players.txt";
    let nodes = scene.pin(&nodes, "/co/");
    assert_eq!(fixes_shown(&nodes), [label]);
    scene.click_labeled(&nodes, label);
    assert_eq!(content(&scene.at("players.txt")), b"03 03 - B\n");
    assert!(!scene.at("players.txt.txt").exists());
    let nodes = scene.checked();
    assert_eq!(fixes_shown(&nodes), Vec::<&str>::new());
}

// The exports folder setting now names a folder that is not there, so the check it started was
// refused and the grid kept its rows.
// TC-GUI-48
#[test]
fn a_fix_renames_in_the_export_the_row_was_read_from_whatever_the_setting_names_now() {
    let temp = sandbox("view_fix_path");
    let root = temp.path();
    list_teams(root);
    fixable(root);
    let (ctx, settings, _requests) = tool_context_with_settings(root, PesVersion::Pes21);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    settings.lock().unwrap().common.exports_folder_path = root.join("missing");
    let nodes = first_check(&mut tool, &ctx, &mut window);
    pin_cell(&mut window, &nodes, "/co/", &mut tool, &ctx);
    let off = vec![egui::Event::PointerMoved(egui::pos2(640.0, 400.0))];
    window.frame(off, |ui| tool.view(ui, &ctx));
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    click_labeled(&mut window, &nodes, PLAYER, &mut tool, &ctx);
    assert_eq!(
        names_in(&root.join("exports").join(EXPORT).join("Players")),
        ["03 - B", "15 - Snuffy", "Snuffy"]
    );
    finish_check(&mut tool, &ctx);
}

// TC-GUI-48
#[test]
fn of_two_hidden_txt_in_one_player_s_folder_the_clicked_one_is_renamed() {
    let skin = "Players/03 - B/jessie/skin.dds";
    let (mut scene, nodes) = ToolScene::new("view_fix_two", |root| {
        fixable(root);
        add_file(root, &format!("{EXPORT}/{skin}.txt"), b"a skin");
    });
    let first = "Rename skin.dds.txt to skin.dds";
    let nodes = scene.pin(&nodes, "03");
    let mut shown = fixes_shown(&nodes);
    shown.sort_unstable();
    assert_eq!(shown, [SETTINGS, first]);
    let top = |label: &str| centre(button(&nodes, label));
    assert!(top(first).y < top(SETTINGS).y, "premise: listed first");
    // The second finding's button is below the findings in view until they are scrolled.
    let on_findings = top(first);
    scene.frame(vec![
        egui::Event::PointerMoved(on_findings),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, top(first).y - top(SETTINGS).y),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    scene.frame(Vec::new());
    let nodes = scene.frame(Vec::new());
    scene.click_labeled(&nodes, SETTINGS);
    assert!(scene.at("Players/03 - B/settings.toml").exists());
    assert!(!scene.at("Players/03 - B/settings.toml.txt").exists());
    assert_eq!(content(&scene.at(&format!("{skin}.txt"))), b"a skin");
    let nodes = scene.checked();
    assert_eq!(fixes_shown(&nodes), [first]);
}

// TC-GUI-48
#[test]
fn a_fix_whose_new_name_is_taken_renames_nothing_and_the_log_names_it() {
    for (test, cell, label, old, taken, inside) in [
        (
            "view_fix_taken_file",
            "03",
            SETTINGS,
            "Players/03 - B/settings.toml.txt",
            "Players/03 - B/settings.toml",
            "",
        ),
        (
            "view_fix_taken_folder",
            "/co/",
            PLAYER,
            "Players/15_Snuffy",
            "Players/15 - Snuffy",
            "/boots.fmdl",
        ),
    ] {
        let (mut scene, nodes) = ToolScene::new(test, |root| {
            fixable(root);
            add_file(root, &format!("{EXPORT}/{taken}{inside}"), b"# its own\n");
        });
        let twin = scene.at(&format!("{taken}{inside}"));
        let (old, taken) = (scene.at(old), scene.at(taken));
        let before = (content(&old), content(&taken));
        let nodes = scene.pin(&nodes, cell);
        scene.click_labeled(&nodes, label);
        assert_eq!((content(&old), content(&taken)), before, "{test}");
        assert_eq!(fs::read(&twin).unwrap(), b"# its own\n", "{test}");
        let line = scene.tool.run_log.texts().pop().unwrap();
        let (from, _) = label["Rename ".len()..].split_once(" to ").unwrap();
        let expected = format!(
            "Error - cannot rename {from} to {}, {TAKEN}",
            taken.display()
        );
        assert_eq!(line, expected);
        assert!(!scene.tool.live_check.is_running(), "{test}: no check");
    }
}

// TC-GUI-48
#[test]
fn a_fix_of_an_entry_gone_since_the_check_gives_the_reason_in_the_log() {
    let (mut scene, nodes) = ToolScene::new("view_fix_gone", fixable);
    let nodes = scene.pin(&nodes, "03");
    let gone = scene.at("Players/03 - B/settings.toml.txt");
    fs::remove_file(&gone).unwrap();
    scene.click_labeled(&nodes, SETTINGS);
    let line = scene.tool.run_log.texts().pop().unwrap();
    let start = format!("Error - cannot rename {} to ", gone.display());
    assert!(line.starts_with(&start), "{line}");
    assert!(
        line.ends_with("(os error 2)"),
        "the system's reason: {line}"
    );
    assert!(!scene.tool.live_check.is_running(), "no check started");
}

// TC-GUI-48
#[test]
fn a_fix_waits_for_a_check_and_for_a_compile() {
    let (mut scene, nodes) = ToolScene::new("view_fix_waits", fixable);
    scene.pin(&nodes, "/co/");
    let waits = |scene: &mut ToolScene, when: &str| {
        let lines = scene.tool.run_log.texts();
        // Off the button: no tooltip shows where the pointer has just clicked.
        let nodes = scene.frame(vec![egui::Event::PointerMoved(egui::pos2(640.0, 400.0))]);
        assert!(button(&nodes, PLAYER).is_disabled(), "{when}");
        let ToolScene {
            window, tool, ctx, ..
        } = scene;
        let tooltip = "Available once the check or compile ends";
        tooltip_is(window, button(&nodes, PLAYER), tooltip, |window, events| {
            window.frame(events, |ui| tool.view(ui, ctx)).1
        });
        scene.click_labeled(&nodes, PLAYER);
        assert!(scene.at("Players/15_Snuffy").exists(), "{when}");
        assert_eq!(scene.tool.run_log.texts(), lines, "{when}: nothing logged");
    };
    // In flight until the next `tick`.
    scene.tool.start_check(&scene.ctx, Reach::Every);
    waits(&mut scene, "checking");
    finish_check(&mut scene.tool, &scene.ctx);

    let (release_run, until) = unbounded();
    scene.tool.run_log = RunLog::in_flight(until);
    waits(&mut scene, "compiling");
    assert!(!scene.tool.live_check.is_running(), "no check started");
    release_run.send(()).unwrap();
    poll_until_done(|| {
        scene.tool.run_log.poll(Instant::now());
        scene.tool.run_log.is_running()
    });
    let nodes = scene.frame(Vec::new());
    assert!(!button(&nodes, PLAYER).is_disabled(), "both ended");
}

/// The tracer's `.zip` as `root`'s export `name`, its player folder named `05_A The Chad …` and
/// its kit's `config.toml` `kit.dds.txt`: names as long as those they replace, so the archive's
/// offsets stay right.
fn add_fixable_zip(root: &Path, name: &str) {
    add_archive(root, "egg Midcup Tracer.zip", name);
    let path = root.join("exports").join(name);
    let mut bytes = fs::read(&path).unwrap();
    for (old, new) in [
        ("Players/05 - The", "Players/05_A The"),
        ("Kits/g1/config.toml", "Kits/g1/kit.dds.txt"),
    ] {
        assert_eq!(old.len(), new.len());
        let found = |bytes: &[u8]| bytes.windows(old.len()).position(|at| at == old.as_bytes());
        while let Some(at) = found(&bytes) {
            bytes[at..at + new.len()].copy_from_slice(new.as_bytes());
        }
    }
    fs::write(path, bytes).unwrap();
}

// TC-GUI-48
#[test]
fn an_archive_s_findings_have_no_button_where_the_folder_s_have() {
    let player = "05_A The Chad Stormworks Player";
    let (mut scene, nodes) = ToolScene::new("view_fix_zip", |root| {
        fs::remove_dir_all(root.join("exports/egg Midcup Tracer")).unwrap();
        add_fixable_zip(root, "co Midcup Map.zip");
        add_player(root, "a Midcup Map", player);
        add_file(root, "a Midcup Map/Kits/g1/kit.dds.txt", b"a kit");
    });
    let rename = format!("Rename {player} to 05 - A The Chad Stormworks Player");
    for (team, buttons) in [("/a/", vec![rename.as_str()]), ("/co/", Vec::new())] {
        let row = row(scene.tool.rows(), team);
        let label = codes(&row.label);
        assert!(label.contains(&CODES[0]), "{team}: premise: {label:?}");
        let kit = codes(kit(row, 0).unwrap());
        assert!(kit.contains(&CODES[2]), "{team}: premise: {kit:?}");
        let nodes = scene.pin(&nodes, team);
        assert_eq!(fixes_shown(&nodes), buttons, "{team}");
    }
}

//! The boxes of the table of the players changed in PES, and Bring into the exports. What is
//! written, case by case, is in the crate's `pes_edits/tests/bring.rs`.

use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_savefile::settings_toml::SettingKey;

use super::super::compile_menu::ARROW;
use super::super::pick::{HIDE, SHOW, tick_box};
use super::*;
use crate::pes_edits::NoBox;
use crate::view::pes_edits::{COLUMN_GAP, END_X, column_widths};

/// The titles over the table's columns, which every table starts with.
const TITLES: [&str; 3] = ["Setting", "Export", "PES"];

/// A tool over a scene, and its window.
pub(super) struct Bench<'a> {
    pub(super) scene: &'a Scene,
    pub(super) tool: Tool,
    pub(super) window: Headless,
}

impl<'a> Bench<'a> {
    /// The tool started over `scene`, its first check and search ended and the notices read.
    pub(super) fn started(scene: &'a Scene) -> Bench<'a> {
        let mut bench = Bench {
            scene,
            tool: Tool::new(),
            window: Headless::new(),
        };
        bench.frame();
        bench.search();
        bench
    }

    /// The nodes of a frame, a dialog just opened being drawn by then.
    pub(super) fn frame(&mut self) -> Vec<accesskit::Node> {
        settled_frame(&mut self.window, &mut self.tool, &self.scene.ctx)
    }

    /// Lets the check and the search end, and returns the texts of the notices since the last call.
    pub(super) fn search(&mut self) -> Vec<String> {
        searched(&mut self.tool, &self.scene.ctx);
        let notices = notices(&self.scene.requests);
        notices.into_iter().map(|notice| notice.text).collect()
    }

    /// Searches again, as after a change of the save.
    pub(super) fn search_again(&mut self) -> Vec<String> {
        self.tool.start_edit_search(&self.scene.ctx);
        self.search()
    }

    /// Opens the table from the button beside Compile, and returns its cells but the titles.
    pub(super) fn open(&mut self) -> Vec<String> {
        self.click(BUTTON);
        self.table()
    }

    /// The table's cells but the titles.
    pub(super) fn table(&mut self) -> Vec<String> {
        let mut texts = table(&self.frame());
        let lines = texts.split_off(TITLES.len());
        assert_eq!(texts, TITLES);
        lines
    }

    /// Clicks the button or the box labelled `label`.
    pub(super) fn click(&mut self, label: &str) {
        self.click_unanswered(label);
        answer_click(&mut self.tool, &self.scene.ctx);
    }

    /// `click`, with `meanwhile` done between the end of the search that the click waited for and
    /// what the click then does.
    pub(super) fn click_and(&mut self, label: &str, meanwhile: impl FnOnce()) {
        self.click_unanswered(label);
        finish_search(&mut self.tool, &self.scene.ctx);
        meanwhile();
        self.tool.answer_held_click(&self.scene.ctx);
    }

    /// `click`, which leaves the click waiting for the search it started.
    pub(super) fn click_unanswered(&mut self, label: &str) {
        let nodes = self.frame();
        let ctx = &self.scene.ctx;
        click_labeled(&mut self.window, &nodes, label, &mut self.tool, ctx);
    }

    /// Clicks the box labelled `label` that is the `nth` from the top.
    pub(super) fn click_box(&mut self, label: &str, nth: usize) {
        let nodes = self.frame();
        let mut boxes: Vec<_> = nodes
            .iter()
            .filter(|node| node.label() == Some(label))
            .collect();
        boxes.sort_by_key(|node| node_rect(node).unwrap().top() as i32);
        self.click_node(boxes[nth]);
    }

    /// Clicks the compile column's box of the export labelled `label`.
    pub(super) fn click_export(&mut self, label: &str) {
        let nodes = self.frame();
        self.click_node(tick_box(&nodes, label).expect("the export has a box"));
    }

    /// Draws a frame that takes `events`.
    pub(super) fn input(&mut self, events: Vec<egui::Event>) {
        let (tool, ctx) = (&mut self.tool, &self.scene.ctx);
        self.window.frame(events, |ui| tool.view(ui, ctx));
    }

    /// Presses the mouse on the button labelled `label` and lets go of it at the same place, once
    /// `meanwhile` has put the button labelled `other` there.
    pub(super) fn press_while(
        &mut self,
        label: &str,
        other: &str,
        meanwhile: impl FnOnce(&mut Self),
    ) {
        let nodes = self.frame();
        let at = node_rect(button(&nodes, label)).unwrap().center();
        self.input(press(at));
        meanwhile(self);
        let nodes = self.frame();
        let other = button(&nodes, other);
        assert!(!other.is_disabled() && node_rect(other).unwrap().contains(at));
        self.input(release(at));
    }

    fn click_node(&mut self, node: &accesskit::Node) {
        let (tool, ctx) = (&mut self.tool, &self.scene.ctx);
        click_on(&mut self.window, node, |window, events| {
            window.frame(events, |ui| tool.view(ui, ctx)).1
        });
    }

    /// Whether Bring into the exports can be clicked.
    pub(super) fn can_bring(&mut self) -> bool {
        !button(&self.frame(), BRING_INTO).is_disabled()
    }

    pub(super) fn shows(&mut self, text: &str) -> bool {
        shows_text(&self.frame(), text)
    }

    /// Whether the button beside Compile is there.
    pub(super) fn has_button(&mut self) -> bool {
        labeled(&self.frame(), BUTTON)
    }
}

/// A scene of `two_exports`, Snuffy's export packed into a `.zip` and his free kick then changed
/// from 2 to 5.
pub(super) fn archived_change(name: &str) -> Scene {
    let scene = two_exports(name);
    let folder = scene.exports().join("co Midcup Spring");
    zip_folder(&folder, &scene.exports().join("co Midcup Spring.zip"));
    fs::rename(folder, scene.temp.path().join("unpacked")).unwrap();
    scene.edit(71405, kicks(5));
    scene
}

/// Puts the folder of `archived_change`'s archive in its place, which gives the change its box.
pub(super) fn unpack(scene: &Scene) {
    fs::remove_file(scene.exports().join("co Midcup Spring.zip")).unwrap();
    let folder = scene.exports().join("co Midcup Spring");
    fs::rename(scene.temp.path().join("unpacked"), folder).unwrap();
}

/// Sets the jawline of a player to `number`, as the game shows it.
fn jawline(number: i8) -> impl FnOnce(&mut pes_savefile::model::player::PlayerEntry) {
    move |player| {
        let face = &mut player.appearance.ingame_face;
        let stored = u8::try_from(number + 7).unwrap();
        face.set(IngameFaceField::Jawline, stored).unwrap();
    }
}

// TC-GUI-52
#[test]
fn a_change_is_brought_into_its_settings_file_and_the_button_goes() {
    let settings = format!("{SNUFFY}/settings.toml");
    let text = |kick: u8| {
        format!(
            "# Snuffy's own\n[appearance.motion]\ncorner_kick = 2\nfree_kick = {kick}  # curls it\n"
        )
    };
    let scene = Scene::compiled("view_bring_whole", &[(&settings, &text(2))]);
    scene.edit(71405, kicks(5));
    let mut tool = Tool::new();
    searched(&mut tool, &scene.ctx);
    assert_eq!(notices(&scene.requests), [notice(ONE_PLAYER)]);
    let mut bench = Bench {
        scene: &scene,
        tool,
        window: Headless::new(),
    };
    let listed = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "5"];
    bench.tool.notice_followed();
    assert_eq!(bench.table(), listed);
    assert!(bench.shows(TICK));
    bench.click("Cancel");
    assert!(!bench.shows(TITLE));
    assert_eq!(scene.read(&settings), text(2), "Cancel writes nothing");
    assert_eq!(bench.open(), listed);

    bench.click(BRING_INTO);
    assert!(!bench.shows(TITLE), "the table closes");
    assert_eq!(scene.read(&settings), text(5));
    assert_eq!(
        bench.search(),
        ["PES edits of 1 player brought into the exports"]
    );
    assert!(!bench.has_button());
}

// TC-GUI-53
#[test]
fn a_face_needs_its_file_and_a_change_made_in_both_starts_unticked() {
    let settings = format!("{SNUFFY}/settings.toml");
    let face = "a Midcup Spring/Players/07 - Goku/ingame_face.toml";
    let scene = Scene::compiled(
        "view_bring_face",
        &[
            (&settings, &free_kick(2)),
            ("a Midcup Spring/Players/07 - Goku/settings.toml", ""),
        ],
    );
    scene.edit(70207, jawline(3));
    scene.edit(71405, kicks(5));
    scene.write(&settings, &free_kick(4));
    let mut bench = Bench::started(&scene);
    let kick = |tick: &str| {
        let kick = format!("[{tick}] Free kick motion");
        ["/co/ 05 - Snuffy", &kick, "4", "5", "changed in both"].map(str::to_owned)
    };
    let without_file = ["/a/ 07 - Goku", "Jawline", "0", "3", "no ingame_face.toml"];
    let lines = bench.open();
    assert_eq!(lines[..5], without_file);
    assert_eq!(lines[5..], kick(" "));
    assert!(!bench.can_bring(), "nothing is ticked");
    bench.click("Free kick motion");
    assert_eq!(bench.table()[5..], kick("x"));
    assert!(bench.can_bring());
    // The ticks stay while the list does.
    assert_eq!(bench.search_again(), Vec::<String>::new());
    assert_eq!(
        bench.table()[5..],
        kick("x"),
        "the same changes found again"
    );
    bench.click("Cancel");
    assert_eq!(bench.open()[5..], kick("x"));
    bench.click(BRING_INTO);
    assert_eq!(scene.read(&settings), free_kick(5));
    assert!(!scene.exports().join(face).exists(), "never created");

    let file = |iris: &str, jawline: i8| {
        format!(
            "# drawn by hand\niris_color = \"{iris}\"  # as in the art\n[face]\n\
             jawline = {jawline}  # wide\nchin_width = 2\n"
        )
    };
    scene.write(face, &file("green", 1));
    scene.edit(70207, |player| {
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::IrisColor, 10).unwrap();
    });
    // A face alone is brought into its own file, and no settings.toml is made beside it.
    let no_settings = scene
        .exports()
        .join("a Midcup Spring/Players/07 - Goku/settings.toml");
    fs::remove_file(&no_settings).unwrap();
    // The compile has not read the file yet, so its values count as changed in the export too.
    scene.compile();
    scene.edit(70207, |player| {
        jawline(3)(player);
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::IrisColor, 10).unwrap();
    });
    bench.search_again();
    assert_eq!(
        bench.open(),
        [
            "/a/ 07 - Goku",
            "[x] Iris",
            "Green",
            "Violet",
            "[x] Jawline",
            "1",
            "3"
        ]
    );
    bench.click(BRING_INTO);
    assert_eq!(scene.read(face), file("violet", 3));
    assert!(!no_settings.exists());
    assert_eq!(
        bench.search(),
        ["PES edits of 1 player brought into the exports"],
        "two changes of one player"
    );
}

// TC-GUI-55
#[test]
fn a_table_with_no_box_says_so_and_has_close_alone() {
    let scene = Scene::compiled(
        "view_bring_none",
        &[
            (&format!("{SNUFFY}/settings.toml"), ""),
            (&format!("{SNUFFY}/fpc_on"), ""),
            (
                "a Midcup Spring/Players/07 - Goku/settings.toml",
                &free_kick(2),
            ),
        ],
    );
    let folder = scene.exports().join("a Midcup Spring");
    zip_folder(&folder, &scene.exports().join("a Midcup Spring.zip"));
    fs::remove_dir_all(folder).unwrap();
    scene.edit(71405, |player| player.appearance.sleeves = 1);
    scene.edit(70207, kicks(5));
    let mut bench = Bench::started(&scene);
    assert_eq!(
        bench.open(),
        [
            "/a/ 07 - Goku  In an archive: unpack it first",
            "Free kick motion",
            "2",
            "5",
            "/co/ 05 - Snuffy",
            "Sleeves",
            "Long",
            "Short",
            "set by his fpc_on",
        ]
    );
    assert!(bench.shows(NONE));
    assert!(!bench.shows(TICK));
    let nodes = bench.frame();
    assert!(!labeled(&nodes, BRING_INTO) && !labeled(&nodes, "Cancel"));
    bench.click("Close");
    assert!(!bench.shows(TITLE));

    // With the archive's gone, nothing is left that the member could keep.
    scene.edit(70207, kicks(2));
    bench.search_again();
    assert!(!bench.has_button());
    // The notice is then the one way in, at the next start too.
    let mut tool = Tool::new();
    searched(&mut tool, &scene.ctx);
    assert_eq!(notices(&scene.requests), [notice(ONE_PLAYER)]);
    bench.tool = tool;
    bench.tool.notice_followed();
    let sleeves = [
        "/co/ 05 - Snuffy",
        "Sleeves",
        "Long",
        "Short",
        "set by his fpc_on",
    ];
    assert_eq!(bench.table(), sleeves);
}

#[test]
fn close_let_go_of_over_a_new_list_brings_nothing() {
    let scene = archived_change("view_bring_press");
    let mut bench = Bench::started(&scene);
    bench.open();
    scene.edit(71405, kicks(6));
    bench.search_again();
    assert!(bench.shows(CHANGED_ALONE), "premise: as after the press");
    bench.press_while("Close", BRING_INTO, |bench| {
        unpack(&scene);
        bench.search_again();
    });
    assert!(bench.tool.detail.held_click.is_none() && bench.shows(TICK));
}

// TC-GUI-55
#[test]
fn an_archive_is_the_reason_only_where_unpacking_it_gives_a_box() {
    let scene = Scene::compiled(
        "view_bring_archive",
        &[
            (&format!("{SNUFFY}/settings.toml"), &free_kick(2)),
            (&format!("{SNUFFY}/fpc_on"), ""),
        ],
    );
    let folder = scene.exports().join("co Midcup Spring");
    zip_folder(&folder, &scene.exports().join("co Midcup Spring.zip"));
    fs::remove_dir_all(folder).unwrap();
    scene.edit(71405, |player| {
        kicks(5)(player);
        player.appearance.sleeves = 1;
    });
    let mut bench = Bench::started(&scene);
    let sleeves = ["Sleeves", "Long", "Short", "set by his fpc_on"];
    let lines = bench.open();
    assert_eq!(lines[0], "/co/ 05 - Snuffy  In an archive: unpack it first");
    assert_eq!(lines[1..5], sleeves);
    assert_eq!(lines[5..], ["Free kick motion", "2", "5"]);
    bench.click("Close");

    scene.edit(71405, kicks(2));
    bench.search_again();
    assert!(!bench.has_button(), "unpacking gives nothing");
    bench.tool.notice_followed();
    let lines = bench.table();
    assert_eq!(lines[0], "/co/ 05 - Snuffy");
    assert_eq!(lines[1..], sleeves);
}

// Nothing tells the tool of either change: the test's searches watch no file, and no check runs.
// TC-GUI-53
#[test]
fn a_change_made_just_before_the_click_is_shown_and_nothing_is_written() {
    let settings = format!("{SNUFFY}/settings.toml");
    let scene = Scene::compiled("view_bring_just_before", &[(&settings, &free_kick(2))]);
    scene.edit(71405, kicks(5));
    let mut bench = Bench::started(&scene);
    bench.open();
    scene.write(&settings, &free_kick(4));
    bench.click_unanswered(BRING_INTO);
    assert!(bench.shows(TITLE), "the table stays while the click waits");
    assert!(!bench.shows(CHANGED), "not known yet");
    assert!(!bench.can_bring(), "the click is taken");
    assert_eq!(scene.read(&settings), free_kick(4));
    answer_click(&mut bench.tool, &scene.ctx);
    let both = [
        "/co/ 05 - Snuffy",
        "[ ] Free kick motion",
        "4",
        "5",
        "changed in both",
    ];
    assert_eq!(bench.table(), both, "in the export");
    assert!(bench.shows(CHANGED));
    assert_eq!(scene.read(&settings), free_kick(4));
    assert_eq!(bench.search(), Vec::<String>::new(), "no notice");

    // Cancel takes the click back, whether the changes are the same by then or not.
    bench.click("Free kick motion");
    let taken_back = |bench: &mut Bench, what: &str| {
        bench.click_unanswered(BRING_INTO);
        bench.click_unanswered("Cancel");
        answer_click(&mut bench.tool, &scene.ctx);
        assert!(!bench.shows(TITLE), "{what}");
        assert_eq!(scene.read(&settings), free_kick(4), "{what}");
    };
    taken_back(&mut bench, "the same");
    assert_eq!(bench.open()[1], "[x] Free kick motion", "premise");
    assert!(!bench.shows(CHANGED), "opened from the button");
    scene.edit(71405, kicks(6));
    taken_back(&mut bench, "others");

    bench.open();
    bench.click("Free kick motion");
    scene.edit(71405, kicks(2));
    scene.write(&settings, &free_kick(2));
    bench.search();
    bench.click(BRING_INTO);
    assert!(!bench.shows(TITLE), "nobody is changed any more");
    assert_eq!(bench.search(), [GONE]);
    assert_eq!(scene.read(&settings), free_kick(2));
}

// The value listed is still the file's, so nothing but the folder's players tells the difference.
// TC-GUI-53
#[test]
fn a_folder_given_to_another_player_before_the_click_is_not_written() {
    let shared = "co Midcup Spring/Players/Saiyan/settings.toml";
    let players = "co Midcup Spring/players.txt";
    let scene = Scene::compiled(
        "view_bring_shared_since",
        &[(players, "06 Saiyan\n"), (shared, &free_kick(1))],
    );
    scene.edit(71406, kicks(3));
    let mut bench = Bench::started(&scene);
    let alone = ["/co/ 06 - Saiyan", "[x] Free kick motion", "1", "3"];
    assert_eq!(bench.open(), alone);
    scene.write(players, "06 Saiyan\n08 Saiyan\n");
    bench.click(BRING_INTO);
    let both = [
        "/co/ 06 - Saiyan  Shares his folder with 08, who gets this too",
        "[ ] Free kick motion",
        "1",
        "3",
    ];
    assert_eq!(bench.table(), both);
    assert!(bench.shows(CHANGED));
    assert_eq!(scene.read(shared), free_kick(1));
}

/// Writes the files of `folder` into the archive `zip`, at their paths in it.
pub(super) fn zip_folder(folder: &Path, zip: &Path) {
    use std::io::Write;
    let mut archive = zip::ZipWriter::new(fs::File::create(zip).unwrap());
    let mut folders = vec![folder.to_owned()];
    while let Some(inside) = folders.pop() {
        for entry in fs::read_dir(inside).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(folder).unwrap().to_str().unwrap();
            let options = zip::write::SimpleFileOptions::default();
            archive
                .start_file(name.replace('\\', "/"), options)
                .unwrap();
            archive.write_all(&fs::read(&path).unwrap()).unwrap();
        }
    }
    archive.finish().unwrap();
}

// TC-GUI-56
#[test]
fn ticking_one_player_of_a_folder_unticks_another_value_of_the_same_setting() {
    let shared = "co Midcup Spring/Players/Saiyan/settings.toml";
    let scene = Scene::compiled(
        "view_bring_shared",
        &[
            ("co Midcup Spring/players.txt", "06 Saiyan\n08 Saiyan\n"),
            (shared, &free_kick(1)),
        ],
    );
    scene.edit(71406, kicks(3));
    scene.edit(71408, kicks(5));
    let lines = |ticks: [&str; 2], kicks: [&str; 2]| {
        let [six, eight] = ticks.map(|tick| format!("[{tick}] Free kick motion"));
        [
            "/co/ 06 - Saiyan  Shares his folder with 08, who gets this too",
            &six,
            "1",
            kicks[0],
            "/co/ 08 - Saiyan  Shares his folder with 06, who gets this too",
            &eight,
            "1",
            kicks[1],
        ]
        .map(str::to_owned)
    };
    let mut bench = Bench::started(&scene);
    assert_eq!(bench.open(), lines([" ", " "], ["3", "5"]));
    bench.click_box("Free kick motion", 0);
    assert_eq!(bench.table(), lines(["x", " "], ["3", "5"]));
    bench.click_box("Free kick motion", 1);
    assert_eq!(bench.table(), lines([" ", "x"], ["3", "5"]));
    bench.click("Cancel");

    // Two players with one value keep both ticks.
    scene.edit(71406, kicks(5));
    bench.search_again();
    assert_eq!(bench.open(), lines([" ", " "], ["5", "5"]));
    bench.click_box("Free kick motion", 0);
    bench.click_box("Free kick motion", 1);
    assert_eq!(bench.table(), lines(["x", "x"], ["5", "5"]));
    bench.click_box("Free kick motion", 0);
    assert_eq!(bench.table(), lines([" ", "x"], ["5", "5"]), "unticked");
    bench.click(BRING_INTO);
    assert_eq!(scene.read(shared), free_kick(5));
    assert_eq!(
        bench.search(),
        ["PES edits of 1 player brought into the exports"]
    );
    assert!(!bench.has_button(), "the other player's is the same value");

    // Another setting of the folder keeps its tick.
    scene.edit(71406, kicks(3));
    scene.edit(71408, |player| player.motion.corner_kick = 3);
    bench.search_again();
    bench.open();
    bench.click_box("Free kick motion", 0);
    bench.click("Corner kick motion");
    let mut boxes = bench.table();
    boxes.retain(|text| text.starts_with('['));
    assert_eq!(boxes, ["[x] Free kick motion", "[x] Corner kick motion"]);
}

// TC-GUI-57
#[test]
fn a_renamed_folder_s_file_is_the_one_written() {
    let scene = two_exports("view_bring_renamed");
    scene.edit(71405, kicks(5));
    scene.edit(70207, kicks(6));
    let players = scene.exports().join("co Midcup Spring/Players");
    fs::rename(players.join("05 - Snuffy"), players.join("05 - Hibiki")).unwrap();
    scene.write("a Midcup Spring/NO_USE", "");
    let mut bench = Bench::started(&scene);
    assert_eq!(
        bench.open(),
        ["/co/ 05 - Hibiki", "[x] Free kick motion", "2", "5"]
    );
    bench.click(BRING_INTO);
    let hibiki = "co Midcup Spring/Players/05 - Hibiki/settings.toml";
    assert_eq!(scene.read(hibiki), free_kick(5));
    assert!(!players.join("05 - Snuffy").exists());
    let other = "a Midcup Spring/Players/07 - Goku/settings.toml";
    assert_eq!(scene.read(other), free_kick(2));
}

// TC-GUI-57
#[test]
fn the_players_of_an_export_unticked_in_the_compile_column_are_not_listed() {
    let scene = two_exports("view_bring_unticked");
    for id in [71405, 70207] {
        scene.edit(id, kicks(5));
    }
    let mut bench = Bench::started(&scene);
    let goku = ["/a/ 07 - Goku", "[x] Free kick motion", "2", "5"];
    let snuffy = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "5"];
    let tip = |bench: &Bench| bench.tool.detail.pes_edits.button_tip();
    let toggle_column = |bench: &mut Bench, entry| {
        bench.click(ARROW);
        bench.click(entry);
    };
    toggle_column(&mut bench, SHOW);
    assert_eq!(bench.open(), [goku, snuffy].concat());
    bench.click("Cancel");

    bench.click_export("/a/");
    assert_eq!(bench.open(), snuffy);
    assert_eq!(tip(&bench).as_deref(), Some(ONE_PLAYER));
    bench.click("Cancel");
    // A search that ends meanwhile leaves them out too.
    scene.edit(71405, kicks(6));
    bench.search_again();
    assert_eq!(bench.open()[..2], snuffy[..2]);
    bench.click("Cancel");

    bench.click_export("/co/");
    assert!(!bench.has_button(), "no export is ticked");
    toggle_column(&mut bench, HIDE);
    assert_eq!(bench.open()[..4], goku);
    bench.click(BRING_INTO);
    let kicks = ["a Midcup Spring/Players/07 - Goku", SNUFFY]
        .map(|folder| scene.read(&format!("{folder}/settings.toml")));
    assert_eq!(kicks, [free_kick(5), free_kick(6)]);
}

#[test]
fn what_was_not_brought_stays_listed_and_only_a_new_change_gives_a_notice() {
    let scene = two_exports("view_bring_some");
    for id in [71405, 70207] {
        scene.edit(id, kicks(5));
    }
    let mut bench = Bench::started(&scene);
    bench.open();
    bench.click_box("Free kick motion", 0);
    bench.click(BRING_INTO);
    assert_eq!(
        bench.search(),
        ["PES edits of 1 player brought into the exports"],
        "no second notice for the one that was left"
    );
    assert_eq!(
        bench.open(),
        ["/a/ 07 - Goku", "[x] Free kick motion", "2", "5"]
    );
    scene.edit(70207, |player| player.motion.corner_kick = 3);
    assert_eq!(bench.search_again(), [ONE_PLAYER]);
    assert!(bench.shows(CHANGED_ALONE) && !bench.shows(CHANGED));

    // One of a player's two changes.
    bench.click("Free kick motion");
    bench.click(BRING_INTO);
    let goku = "a Midcup Spring/Players/07 - Goku/settings.toml";
    let corner_alone = format!("{}corner_kick = 4\n", free_kick(2));
    assert_eq!(scene.read(goku), corner_alone);
    bench.search();
    assert_eq!(
        bench.open(),
        ["/a/ 07 - Goku", "[x] Free kick motion", "2", "5"]
    );
}

#[test]
fn several_players_are_told_as_such_and_their_rows_are_checked_again() {
    let scene = two_exports("view_bring_two");
    scene.edit(71405, kicks(5));
    scene.edit(70207, kicks(6));
    let mut bench = Bench::started(&scene);
    bench.open();
    // Ticked again, a box leaves that of the other folder's player as it is.
    for _ in 0..2 {
        bench.click_box("Free kick motion", 0);
    }
    bench.click(BRING_INTO);
    let checking = bench.tool.live_check.checking(false);
    let Checking::Rows(rows) = checking else {
        panic!("no row is being checked");
    };
    assert_eq!(rows.len(), 2);
    assert_eq!(
        bench.search(),
        ["PES edits of 2 players brought into the exports"]
    );
    assert!(!bench.has_button());
}

#[test]
fn a_file_that_cannot_be_written_is_refused_by_name_and_no_success_is_told() {
    let hibiki = "co Midcup Spring/Players/06 - Hibiki/settings.toml";
    let jake = "co Midcup Spring/Players/08 - Jake/settings.toml";
    let settings = format!("{SNUFFY}/settings.toml");
    let files = [&settings, hibiki, jake];
    let scene = Scene::compiled(
        "view_bring_refused",
        &files.map(|path| (path, "[appearance.motion]\nfree_kick = 2\n")),
    );
    for id in [71405, 71406, 71408] {
        scene.edit(id, kicks(5));
    }
    let broken = "[appearance.motion]\nfree_kick = \n";
    let reason = "/co/ 05 - Snuffy: settings.toml not changed because it has an error: \
                  TOML parse error at line 2, column 13";
    for (number, more) in [
        (1, ""),
        (2, " (1 more file not changed)"),
        (3, " (2 more files not changed)"),
    ] {
        for path in files {
            scene.write(path, &free_kick(2));
        }
        let mut bench = Bench::started(&scene);
        bench.open();
        bench.click_and(BRING_INTO, || {
            for path in &files[..number] {
                scene.write(path, broken);
            }
        });
        let refusal = format!("{reason}{more}");
        let nodes = bench.frame();
        assert!(!shows_text(&nodes, TITLE));
        assert_eq!(bench.search(), [refusal.as_str()]);
        for (at, path) in files.iter().enumerate() {
            let expected = if at < number { broken } else { &free_kick(5) };
            assert_eq!(scene.read(path), expected, "{number} broken: {path}");
        }
    }
}

/// `player` with one edit whose name is `setting` and whose values are `value`.
fn one_edit(id: u32, setting: &str, value: &str) -> PlayerEdits {
    let mut player = player(id, 1);
    let edit = &mut player.edits[0];
    edit.setting = setting.to_owned();
    edit.export = value.to_owned();
    edit.save = value.to_owned();
    player
}

/// The texts cut short in the frame of the table over `players`, and from where to where each text
/// is painted.
fn drawn(players: Vec<PlayerEdits>) -> (Vec<String>, Vec<(String, egui::Rangef)>) {
    let ctx = settings_only_context();
    let (log, mut panel, mut detail) =
        (RunLog::default(), LogPanel::new(TOOL_ID), GridDetail::new());
    detail.pes_edits.replace(players);
    detail.pes_edits.open();
    let mut window = Headless::new();
    for _ in 0..3 {
        view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, Vec::new());
    }
    let texts: Vec<&egui::epaint::TextShape> = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text),
            _ => None,
        })
        .collect();
    let text_of = |text: &egui::epaint::TextShape| text.galley.text().to_owned();
    let cut = texts.iter().filter(|text| text.galley.elided);
    (
        cut.map(|text| text_of(text)).collect(),
        texts
            .iter()
            .map(|text| {
                let end = text.pos.x + text.galley.size().x;
                (text_of(text), egui::Rangef::new(text.pos.x, end))
            })
            .collect(),
    )
}

#[test]
fn a_player_s_line_names_every_other_slot_of_his_folder() {
    for (slots, note) in [
        (&[8][..], "with 08, who gets this too"),
        (&[6, 8], "with 06 and 08, who get this too"),
        (&[6, 8, 11], "with 06, 08 and 11, who get this too"),
    ] {
        let mut player = player(71405, 1);
        player.shared_with = slots.to_vec();
        let (_, texts) = drawn(vec![player]);
        let line = format!("/co/ 05 - Snuffy  Shares his folder {note}");
        assert!(texts.iter().any(|(text, _)| *text == line), "{texts:?}");
    }
    // Nobody gets what has no box.
    let mut unkept = player(71405, 1);
    unkept.shared_with = vec![8];
    unkept.edits[0].value = Err(NoBox::OutOfRange);
    let (_, texts) = drawn(vec![unkept]);
    let line = "/co/ 05 - Snuffy";
    assert!(texts.iter().any(|(text, _)| text == line), "{texts:?}");
}

#[test]
fn the_columns_share_the_room_by_what_each_needs() {
    // The setting, the value in the export, the one in PES and the note; the four have 412.
    for (case, needed, widths) in [
        (
            "room to spare",
            [100.0, 40.0, 30.0, 36.0],
            [200.0, 80.0, 60.0, 72.0],
        ),
        (
            "two long values",
            [200.0, 100.0, 100.0, 150.0],
            [200.0, 64.0, 64.0, 84.0],
        ),
        (
            "a short one in PES",
            [200.0, 150.0, 20.0, 100.0],
            [200.0, 92.0, 20.0, 100.0],
        ),
        (
            "a short one in the export",
            [200.0, 20.0, 150.0, 100.0],
            [200.0, 20.0, 92.0, 100.0],
        ),
    ] {
        let [setting, export, pes, note] = needed;
        assert_eq!(column_widths(setting, export, pes, note), widths, "{case}");
    }
}

#[test]
fn the_columns_are_as_wide_as_their_texts_need() {
    let name = "Wwwwwww Mmmmmmm";
    assert_eq!(name.len(), 15);
    let longest = "Arm movement (dribbling) motion";
    let mut both = one_edit(71405, "Shirt name", name);
    both.edits[0].changed_in_both = true;
    let (cut, texts) = drawn(vec![both]);
    assert_eq!(cut, Vec::<String>::new(), "names beside a note");
    // Room to spare: each column has the same share over what its own text needs.
    let place = |text: &str| texts.iter().find(|(shown, _)| shown == text).unwrap().1;
    let [setting, export, pes] = TITLES.map(|title| place(title).min);
    let note = place("changed in both");
    let share = |start: f32, end: f32, text: egui::Rangef| (end - start) / text.span();
    let in_export = share(export, pes - COLUMN_GAP, place(name));
    let in_pes = share(pes, note.min - COLUMN_GAP, place(name));
    let in_note = share(note.min, setting + END_X, note);
    for (column, share) in [("PES", in_pes), ("the note", in_note)] {
        assert!(
            (in_export - share).abs() < 0.02,
            "{column}: {in_export}, {share}"
        );
    }

    let (cut, _) = drawn(vec![
        one_edit(71405, "Name", name),
        one_edit(71406, "Hunching (dribbling) motion", "7"),
    ]);
    assert_eq!(
        cut,
        Vec::<String>::new(),
        "names and a motion, with no note"
    );

    // Beside the longest name and the longest note, a value is cut before the setting is.
    let mut face = one_edit(71406, longest, "7");
    face.edits[0].value = Err(NoBox::RefusedFile);
    let (cut, texts) = drawn(vec![one_edit(71405, "Name", name), face]);
    assert!(!cut.iter().any(|text| text == longest), "{cut:?}");
    assert!(cut.iter().any(|text| text == name), "{cut:?}");
    let place = |text: &str| texts.iter().find(|(shown, _)| shown == text).unwrap().1;
    let left = |text: &str| place(text).min;
    assert_eq!(left(longest), left("Name"), "with and without a box");
    let gap = place("Export").min - place(longest).max;
    assert_eq!(gap.round(), 8.0, "between two columns");

    // Every setting there is keeps its whole name.
    for key in SettingKey::ALL {
        let setting = key.name_alone().into_owned();
        let mut noted = one_edit(71405, &setting, name);
        noted.edits[0].value = Err(NoBox::RefusedFile);
        let (cut, _) = drawn(vec![noted]);
        assert!(!cut.contains(&setting), "{setting}: {cut:?}");
    }
}

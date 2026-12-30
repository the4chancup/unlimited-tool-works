//! What a click on Compile does about the players changed in PES: the question it opens over the
//! changes that its compile would write over, what each answer does, the click held while a search
//! goes, and what drops the one and closes the other.

use std::ffi::OsStr;

use super::super::autorun::gui_matches;
use super::super::compile_menu::ARROW;
use super::super::live_check::change_a_setting;
use super::super::pick::{COMPILE_ONLY, SHOW, label_at};
use super::super::rights::{run_to_end, shell_asks};
use super::bring::{Bench, archived_change, unpack};
use super::*;

const COMPILE: &str = "Compile";
const SIDELOAD: &str = "Compile for sideloading";
const TEST_OUTPUT: &str = "Test output";
const CANCEL: &str = "Cancel";
/// Player 07 of the tests' `/a/` export.
const GOKU: &str = "a Midcup Spring/Players/07 - Goku";
/// A `settings.toml` with an error.
const BROKEN: &str = "[appearance.motion]\nfree_kick = \n";
/// The table's lines for Snuffy's free kick changed from 2 to 5.
const SNUFFY_S_KICK: [&str; 4] = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "5"];

impl Bench<'_> {
    fn runs(&self) -> bool {
        self.tool.run_log.is_running()
    }

    /// Whether the question or the button's table is on screen.
    fn shows_table(&mut self) -> bool {
        self.shows(TITLE)
    }

    /// The buttons of the table on screen, from left to right.
    fn buttons(&mut self) -> Vec<&'static str> {
        let nodes = self.frame();
        let labels = ["Close", BRING_INTO, CANCEL, WITHOUT, BRING_AND];
        let mut shown: Vec<&str> = labels
            .into_iter()
            .filter(|label| labeled(&nodes, label))
            .collect();
        shown.sort_by_key(|label| node_rect(button(&nodes, label)).unwrap().left() as i32);
        shown
    }

    /// Lets the run in flight end, and the check after it.
    fn end_run(&mut self) {
        run_to_end(&mut self.tool, &self.scene.ctx);
    }

    /// Whether the log holds the finding that names the players whose changes a run wrote over.
    fn reports_changes_lost(&self) -> bool {
        let texts = self.tool.run_log.texts();
        let lost = |text: &String| text.contains("savefile_edits_overwritten");
        texts.iter().any(lost)
    }

    /// Opens the menu of the row labelled `label`.
    fn open_row_menu(&mut self, label: &str) {
        let nodes = self.frame();
        let (tool, ctx) = (&mut self.tool, &self.scene.ctx);
        right_click_at(
            &mut self.window,
            label_at(&nodes, label),
            |window, events| window.frame(events, |ui| tool.view(ui, ctx)).1,
        );
    }

    /// Clicks Compile only this export in the menu of the row labelled `label`.
    fn compile_only(&mut self, label: &str) {
        self.open_row_menu(label);
        self.click(COMPILE_ONLY);
    }

    /// Clicks `label`, which asks for a compile, and leaves it waiting: the search that the click
    /// started ends once what this returns is called, with the players it is given.
    fn hold(&mut self, label: &str) -> impl FnOnce(Vec<PlayerEdits>) + use<> {
        self.click_unanswered(label);
        assert!(self.tool.edit_search.is_running(), "{label} searches");
        assert!(!self.runs() && !self.shows_table(), "{label} waits");
        self.hold_search()
    }

    /// Whether each of the question's buttons can be clicked: Cancel, Compile without them, Bring
    /// in and compile.
    fn takes_answers(&mut self) -> [bool; 3] {
        let nodes = self.frame();
        [CANCEL, WITHOUT, BRING_AND].map(|label| !button(&nodes, label).is_disabled())
    }

    /// Puts in flight a search that ends once what this returns is called, with the players it is
    /// given.
    fn hold_search(&mut self) -> impl FnOnce(Vec<PlayerEdits>) + use<> {
        let (search, end) = EditSearch::in_flight();
        self.tool.edit_search = search;
        end
    }

    /// The players that the last search found.
    fn found(&self) -> Vec<PlayerEdits> {
        self.tool.detail.pes_edits.found().to_vec()
    }

    /// Makes the last check's answer that the game folder needs administrator rights, so that a
    /// compile that would start asks for a restart, whose arguments say what it compiles.
    fn need_rights(&mut self) {
        self.tool.detail.elevation_needed = true;
    }

    /// The arguments of each restart asked for since the last call, the other requests dropped.
    fn restarts(&self) -> Vec<String> {
        shell_asks(&self.scene.requests).0
    }

    /// Lets the run in flight end and the searches after it, and checks that no other run or
    /// question came: `end` is the notice of that one run.
    fn runs_once(&mut self, end: &str) {
        self.end_run();
        let notices = self.search();
        let ends: Vec<&String> = notices
            .iter()
            .filter(|text| text.starts_with("Compiled"))
            .collect();
        assert_eq!(ends, [end]);
        assert!(!self.runs() && !self.shows_table(), "nothing after it");
    }

    /// Puts the cup's old list in the game, on which Compile is disabled, and lets the check find it.
    fn outdate_the_list(&mut self) {
        let list = self.scene.temp.path().join("PES/download/DpFileList.bin");
        fs::write(list, pes17_list()).unwrap();
        self.tool.start_check(&self.scene.ctx, Reach::Changed);
        finish_check(&mut self.tool, &self.scene.ctx);
        let nodes = self.frame();
        assert!(button(&nodes, COMPILE).is_disabled(), "premise: outdated");
    }
}

/// A scene of `two_exports`, Snuffy's free kick changed from 2 to 5.
fn one_change(name: &str) -> Scene {
    let scene = two_exports(name);
    scene.edit(71405, kicks(5));
    scene
}

/// The arguments of the restart that goes on with Compile only this export on `/co/`.
fn compile_of_co(scene: &Scene) -> String {
    let co = scene.exports().join("co Midcup Spring");
    format!("resume compile --export {}", co.display())
}

/// The free kick that the `settings.toml` of the player folder `player` holds, as its whole text.
fn settings_of(scene: &Scene, player: &str) -> String {
    scene.read(&format!("{player}/settings.toml"))
}

// TC-GUI-54
#[test]
fn a_compile_over_a_change_asks_first_and_without_them_its_run_names_the_players() {
    let scene = one_change("view_asks_without");
    let mut bench = Bench::started(&scene);
    bench.click(COMPILE);
    assert!(!bench.runs());
    assert!(bench.shows(TITLE) && bench.shows(KEEP));
    assert_eq!(bench.table(), SNUFFY_S_KICK);
    assert_eq!(bench.buttons(), [CANCEL, WITHOUT, BRING_AND]);
    assert!(!bench.reports_changes_lost(), "no run has said so yet");

    bench.click(WITHOUT);
    assert!(bench.runs() && !bench.shows_table());
    bench.end_run();
    assert!(bench.reports_changes_lost());
    assert_eq!(settings_of(&scene, SNUFFY), free_kick(2));
}

// TC-GUI-54
#[test]
fn bring_in_and_compile_writes_the_ticked_change_and_its_run_is_the_only_answer() {
    let scene = one_change("view_asks_bring");
    let mut bench = Bench::started(&scene);
    bench.click(COMPILE);
    bench.click("Free kick motion");
    let nodes = bench.frame();
    assert!(button(&nodes, BRING_AND).is_disabled(), "nothing is ticked");
    bench.click("Free kick motion");
    bench.click(BRING_AND);
    assert!(bench.runs() && !bench.shows_table());
    assert!(!bench.tool.live_check.is_running(), "the run's end checks");
    assert_eq!(settings_of(&scene, SNUFFY), free_kick(5));
    bench.end_run();
    assert!(!bench.reports_changes_lost());
    assert_eq!(bench.search(), ["Compiled 2 exports"]);
}

// The button's table has the opposite boxes ticked.
// TC-GUI-54
#[test]
fn bring_in_and_compile_writes_what_its_own_table_has_ticked() {
    let scene = one_change("view_asks_own_ticks");
    scene.edit(70207, kicks(6));
    let mut bench = Bench::started(&scene);
    bench.open();
    bench.click_box("Free kick motion", 0);
    bench.click(CANCEL);
    bench.click(COMPILE);
    bench.click_box("Free kick motion", 1);
    bench.click(BRING_AND);
    assert_eq!(settings_of(&scene, GOKU), free_kick(6));
    assert_eq!(settings_of(&scene, SNUFFY), free_kick(2));
    bench.end_run();
    let texts = bench.tool.run_log.texts();
    let lost: Vec<&String> = texts
        .iter()
        .filter(|text| text.contains("savefile_edits_overwritten"))
        .collect();
    let [lost] = lost[..] else {
        panic!("{texts:?}");
    };
    assert!(lost.contains("71405") && !lost.contains("70207"), "{lost}");
}

#[test]
fn both_answers_compile_the_exports_that_were_clicked_in_the_clicked_mode() {
    let kick = free_kick(2);
    let snuffy = format!("{SNUFFY}/settings.toml");
    let goku = format!("{GOKU}/settings.toml");
    let egg = "egg Midcup Spring/Players/03 - Hopper/settings.toml";
    let files = [snuffy.as_str(), &goku, egg].map(|path| (path, kick.as_str()));
    let scene = Scene::compiled("view_asks_picked", &files);
    scene.edit(71405, kicks(5));
    let mut bench = Bench::started(&scene);
    bench.click(ARROW);
    bench.click(SHOW);
    bench.click_export("/egg/");
    let given = ["a Midcup Spring", "co Midcup Spring"]
        .map(|name| format!(" --export {}", scene.exports().join(name).display()));
    let expected = format!("resume sideload{}", given.concat());
    for answer in [WITHOUT, BRING_AND] {
        bench.tool.detail.mode = Mode::Sideload;
        bench.need_rights();
        bench.click(SIDELOAD);
        assert!(bench.shows_table(), "{answer}");
        bench.click(answer);
        assert_eq!(bench.restarts(), [expected.as_str()], "{answer}");
    }
}

// The menu of a row unticked in the compile column has its entry greyed, so only a click held while
// its row is unticked compiles such an export.
// TC-GUI-54
#[test]
fn one_export_s_compile_asks_about_its_own_players_alone() {
    let scene = one_change("view_asks_one_export");
    let mut bench = Bench::started(&scene);
    bench.need_rights();
    bench.compile_only("/a/");
    assert!(!bench.shows_table(), "the other export's change is safe");
    let a = scene.exports().join("a Midcup Spring");
    let expected = format!("resume compile --export {}", a.display());
    assert_eq!(bench.restarts(), [expected]);

    bench.click(ARROW);
    bench.click(SHOW);
    let found = bench.found();
    bench.open_row_menu("/co/");
    let end = bench.hold(COMPILE_ONLY);
    bench.click_export("/co/");
    assert!(!bench.has_button(), "premise: the button's list is empty");
    end(found);
    bench.search();
    assert_eq!(bench.table(), SNUFFY_S_KICK);
    assert!(bench.shows(KEEP));
    assert_eq!(bench.restarts(), Vec::<String>::new());
}

// TC-GUI-54
#[test]
fn a_test_output_and_an_autorun_ask_nothing() {
    let scene = one_change("view_asks_nobody");
    let mut bench = Bench::started(&scene);
    bench.tool.detail.mode = Mode::Test;
    bench.click(TEST_OUTPUT);
    assert!(bench.runs() && !bench.shows_table(), "a test output");
    bench.end_run();
    bench.search();
    assert_eq!(bench.found().len(), 1, "premise: the change is still there");

    let args = gui_matches(&["compile"]);
    bench.tool.gui_run(&args, &scene.ctx).unwrap();
    bench.tool.start_check(&scene.ctx, Reach::Changed);
    finish_check(&mut bench.tool, &scene.ctx);
    assert!(bench.runs() && !bench.shows_table(), "an autorun");
    bench.end_run();
    assert!(bench.reports_changes_lost());
}

/// The window that `UTW --gui compiler` with `args` opened over `scene`, its table open and its
/// first check ended.
fn autorun_under_the_table<'a>(scene: &'a Scene, args: &[&str]) -> Bench<'a> {
    let mut bench = Bench::started(scene);
    bench.open();
    bench.tool.gui_run(&gui_matches(args), &scene.ctx).unwrap();
    bench.tool.start_check(&scene.ctx, Reach::Changed);
    finish_check(&mut bench.tool, &scene.ctx);
    bench
}

/// `autorun_under_the_table` for a quick compile, which waits.
fn quick_compile_waiting(scene: &Scene) -> Bench<'_> {
    compile_waiting(scene, &["compile"])
}

/// `autorun_under_the_table` for a compile that writes the save, which waits.
fn compile_waiting<'a>(scene: &'a Scene, args: &[&str]) -> Bench<'a> {
    let mut bench = autorun_under_the_table(scene, args);
    finish_search(&mut bench.tool, &scene.ctx);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs() && bench.shows(TICK_WAITING), "it waits");
    bench
}

// TC-GUI-60
#[test]
fn a_test_output_s_autorun_waits_for_no_table() {
    let scene = one_change("view_quick_test_output");
    let mut bench = autorun_under_the_table(&scene, &["compile", "--mode", "test"]);
    assert!(bench.runs());
    bench.end_run();
}

// TC-GUI-60
#[test]
fn a_table_whose_list_changes_stays_open_and_the_quick_compile_goes_on_waiting() {
    let scene = one_change("view_quick_waits_changed");
    let mut bench = quick_compile_waiting(&scene);
    scene.edit(71405, kicks(6));
    bench.search_again();
    assert!(!bench.runs());
    let changed = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "6"];
    assert_eq!(bench.table(), changed);
    assert!(bench.shows(CHANGED_ALONE) && !bench.shows(CHANGED));

    // So does one that a click on Bring into the exports finds.
    scene.edit(71405, kicks(7));
    bench.click(BRING_INTO);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs() && bench.shows(CHANGED) && bench.shows(TICK_WAITING));
    let seven = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "7"];
    assert_eq!(bench.table(), seven);
    assert_eq!(settings_of(&scene, SNUFFY), free_kick(2), "nothing written");

    // With nothing left to list, it has nothing to wait for.
    scene.edit(71405, kicks(2));
    bench.search_again();
    assert!(bench.runs() && !bench.shows_table());
    bench.end_run();
}

// TC-GUI-60
#[test]
fn a_table_with_nothing_to_tick_says_too_that_a_compile_waits() {
    let scene = two_exports("view_quick_waits_no_box");
    scene.edit(71405, |player| player.appearance.sleeves = 0);
    let mut bench = quick_compile_waiting(&scene);
    scene.write(&format!("{SNUFFY}/fpc_on"), "");
    bench.search_again();
    assert!(!bench.runs() && bench.shows(NONE_WAITING));
}

// TC-GUI-60
#[test]
fn a_compile_that_the_button_would_refuse_is_not_said_to_wait() {
    let scene = one_change("view_quick_waits_outdated");
    let list = scene.temp.path().join("PES/download/DpFileList.bin");
    let official = fs::read(&list).unwrap();
    let mut bench = quick_compile_waiting(&scene);
    bench.outdate_the_list();
    assert!(bench.shows(TICK) && !bench.shows(TICK_WAITING));
    bench.click(CANCEL);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs() && !bench.shows_table());

    // Nor does it start once the button takes clicks again. One that did could end within the wait
    // for the search, and the log then tells of it.
    fs::write(&list, &official).unwrap();
    bench.tool.start_check(&scene.ctx, Reach::Changed);
    bench.search();
    bench.tool.tick(&scene.ctx);
    assert!(!button(&bench.frame(), COMPILE).is_disabled(), "premise");
    assert!(!bench.runs() && !bench.reports_changes_lost());
}

// The file is broken before the click, so the search no longer finds his change.
// TC-GUI-60
#[test]
fn a_quick_compile_that_waits_never_starts_once_the_changes_to_bring_are_gone() {
    let scene = one_change("view_quick_waits_gone");
    let mut bench = quick_compile_waiting(&scene);
    bench.search();
    scene.write(&format!("{SNUFFY}/settings.toml"), BROKEN);
    bench.click(BRING_INTO);
    assert_eq!(bench.search(), [GONE]);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs() && !bench.shows_table());
}

// TC-GUI-60
#[test]
fn a_compile_that_starts_by_itself_waits_while_the_table_is_open() {
    let (quick, resumed) = (["compile"].as_slice(), ["resume", "sideload"].as_slice());
    for (args, answer, name, kept, sideload) in [
        (quick, BRING_INTO, "view_quick_waits_bring", true, false),
        (quick, CANCEL, "view_quick_waits_cancel", false, false),
        (resumed, CANCEL, "view_quick_waits_sideload", false, true),
    ] {
        let scene = one_change(name);
        let mut bench = compile_waiting(&scene, args);
        bench.click_unanswered(answer);
        assert!(!bench.runs(), "{answer}: not started by the click itself");
        poll_until_done(|| {
            bench.tool.tick(&scene.ctx);
            !bench.runs()
        });
        let checks = bench.tool.live_check.is_running();
        assert!(!checks, "{answer}: what was written is checked first");
        assert!(!bench.shows_table(), "{answer}");
        let kick = if kept { 5 } else { 2 };
        assert_eq!(settings_of(&scene, SNUFFY), free_kick(kick), "{answer}");
        bench.end_run();
        assert_eq!(bench.reports_changes_lost(), !kept, "{answer}");
        // Only a sideload compile writes into the game's `livecpk` folder.
        let livecpk = scene.temp.path().join("PES/livecpk");
        assert_eq!(livecpk.is_dir(), sideload, "{name}");
    }
}

// TC-GUI-60
#[test]
fn a_quick_compile_that_waits_never_starts_once_a_file_is_refused() {
    let scene = one_change("view_quick_waits_refused");
    scene.edit(70207, kicks(6));
    let mut bench = quick_compile_waiting(&scene);
    bench.click_and(BRING_INTO, || {
        scene.write(&format!("{SNUFFY}/settings.toml"), BROKEN);
    });
    assert_eq!(settings_of(&scene, GOKU), free_kick(6), "premise: written");
    finish_check(&mut bench.tool, &scene.ctx);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs() && !bench.shows_table());
}

// TC-GUI-18, TC-GUI-54
#[test]
fn a_click_during_a_quick_compile_s_first_check_takes_its_place_and_asks() {
    let scene = one_change("view_asks_quick");
    let found = Bench::started(&scene).found();
    for asked_first in [true, false] {
        let mut bench = Bench {
            scene: &scene,
            tool: Tool::new(),
            window: Headless::new(),
        };
        let args = gui_matches(&["compile"]);
        bench.tool.gui_run(&args, &scene.ctx).unwrap();
        let (release_check, until_check) = unbounded();
        bench.tool.live_check = LiveCheck::in_flight(until_check, Vec::new());
        let end = bench.hold(COMPILE);
        if asked_first {
            end(found.clone());
            answer_click(&mut bench.tool, &scene.ctx);
            assert_eq!(bench.table(), SNUFFY_S_KICK);
            release_check.send(()).unwrap();
            finish_check(&mut bench.tool, &scene.ctx);
        } else {
            release_check.send(()).unwrap();
            finish_check(&mut bench.tool, &scene.ctx);
            assert!(!bench.runs() && !bench.shows_table(), "it still waits");
            end(found.clone());
            answer_click(&mut bench.tool, &scene.ctx);
        }
        assert!(!bench.runs(), "the check's end starts no compile");
        assert_eq!(bench.table(), SNUFFY_S_KICK, "asked first: {asked_first}");
    }
}

// TC-GUI-54
#[test]
fn a_change_that_cannot_be_kept_is_no_reason_to_ask() {
    let settings = format!("{SNUFFY}/settings.toml");
    let marker = format!("{SNUFFY}/fpc_on");
    let scene = Scene::compiled("view_asks_sleeves", &[(&settings, ""), (&marker, "")]);
    scene.edit(71405, |player| player.appearance.sleeves = 1);
    let mut bench = Bench::started(&scene);
    assert_eq!(bench.found().len(), 1, "premise: the sleeves are found");
    bench.click(COMPILE);
    assert!(bench.runs() && !bench.shows_table());
    bench.end_run();
    assert!(bench.reports_changes_lost());
}

// TC-GUI-54
#[test]
fn a_refused_file_starts_no_run_and_the_others_are_written_and_checked() {
    let scene = one_change("view_asks_refused");
    scene.edit(70207, kicks(6));
    let mut bench = Bench::started(&scene);
    bench.click(COMPILE);
    bench.click_and(BRING_AND, || {
        scene.write(&format!("{SNUFFY}/settings.toml"), BROKEN);
    });
    assert!(!bench.runs() && !bench.shows_table());
    assert_eq!(settings_of(&scene, SNUFFY), BROKEN);
    assert_eq!(settings_of(&scene, GOKU), free_kick(6));
    let Checking::Rows(rows) = bench.tool.live_check.checking(false) else {
        panic!("the export written is not checked");
    };
    assert_eq!(Vec::from_iter(rows), ["a Midcup Spring"]);
    let refusal = "/co/ 05 - Snuffy: settings.toml not changed because it has an error: \
                   TOML parse error at line 2, column 13";
    assert_eq!(bench.search(), [refusal]);
    assert!(!bench.runs());
}

// TC-GUI-54
#[test]
fn an_archive_s_change_asks_with_nothing_to_tick() {
    let scene = archived_change("view_asks_archive");
    let mut bench = Bench::started(&scene);
    bench.click(COMPILE);
    assert!(!bench.runs());
    assert!(bench.shows(LOSE) && !bench.shows(KEEP));
    let note = "/co/ 05 - Snuffy  In an archive: unpack it first";
    assert_eq!(bench.table(), [note, "Free kick motion", "2", "5"]);
    assert_eq!(bench.buttons(), [CANCEL, WITHOUT]);
}

#[test]
fn cancel_let_go_of_over_a_new_question_answers_nothing() {
    let scene = archived_change("view_asks_press");
    let mut bench = Bench::started(&scene);
    bench.click(COMPILE);
    scene.edit(71405, kicks(6));
    bench.click(WITHOUT);
    assert!(bench.shows(CHANGED), "premise: as after the press");
    // Unpacked before the click, so that the search it starts finds the change with a box.
    unpack(&scene);
    bench.click_unanswered(WITHOUT);
    bench.press_while(CANCEL, WITHOUT, |bench| {
        answer_click(&mut bench.tool, &scene.ctx);
    });
    assert!(bench.tool.detail.held_click.is_none() && bench.shows(KEEP));
}

#[test]
fn a_cancelled_question_changes_nothing_and_leaves_the_button_s_ticks() {
    let scene = one_change("view_asks_cancel");
    scene.edit(70207, kicks(6));
    let mut bench = Bench::started(&scene);
    let ticks = |[goku, snuffy]: [&str; 2]| {
        let goku = format!("[{goku}] Free kick motion");
        let snuffy = format!("[{snuffy}] Free kick motion");
        ["/a/ 07 - Goku", &goku, "2", "6"]
            .into_iter()
            .chain(["/co/ 05 - Snuffy", &snuffy, "2", "5"])
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    bench.open();
    bench.click_box("Free kick motion", 0);
    assert_eq!(bench.table(), ticks([" ", "x"]));
    bench.click(CANCEL);

    let outside = egui::pos2(5.0, 5.0);
    for (how, events) in [
        ("Cancel", None),
        ("Esc", Some(vec![vec![key(egui::Key::Escape)]])),
        ("outside", Some(vec![press(outside), release(outside)])),
    ] {
        bench.click(COMPILE);
        assert_eq!(bench.table(), ticks(["x", "x"]), "{how}: as it starts");
        bench.click_box("Free kick motion", 1);
        assert_eq!(bench.table(), ticks(["x", " "]), "{how}");
        match events {
            None => bench.click(CANCEL),
            Some(frames) => {
                for events in frames {
                    bench.input(events);
                }
            }
        }
        assert!(!bench.runs() && !bench.shows_table(), "{how}");
        for player in [SNUFFY, GOKU] {
            assert_eq!(settings_of(&scene, player), free_kick(2), "{how}");
        }
        assert_eq!(bench.open(), ticks([" ", "x"]), "{how}: the button's");
        bench.click(CANCEL);
    }
}

// Nothing tells the tool of either change: the test's searches watch no file, and no check runs.
// TC-GUI-58
#[test]
fn a_change_made_just_before_the_click_is_asked_about() {
    let scene = two_exports("view_asks_just_before");
    let mut bench = Bench::started(&scene);
    let asked = |bench: &mut Bench, what: &str| {
        assert_eq!(bench.found(), [], "{what}: premise, not looked for yet");
        bench.click_unanswered(COMPILE);
        assert!(!bench.runs() && !bench.shows_table(), "{what}: held");
        answer_click(&mut bench.tool, &scene.ctx);
        assert_eq!(bench.table(), SNUFFY_S_KICK, "{what}");
        assert!(bench.shows(KEEP) && !bench.shows(CHANGED), "{what}");
        bench.click(CANCEL);
    };
    scene.edit(71405, kicks(5));
    asked(&mut bench, "in the save");

    let settings = format!("{SNUFFY}/settings.toml");
    scene.write(&settings, &free_kick(5));
    bench.search_again();
    scene.write(&settings, &free_kick(2));
    asked(&mut bench, "in the export, which held the save's value too");
}

// TC-GUI-58
#[test]
fn an_answer_over_changes_that_are_others_by_then_asks_again() {
    let settings = format!("{SNUFFY}/settings.toml");
    for (answer, name) in [
        (WITHOUT, "view_asks_again_without"),
        (BRING_AND, "view_asks_again_bring"),
    ] {
        let scene = one_change(name);
        let mut bench = Bench::started(&scene);
        bench.compile_only("/co/");
        scene.write(&settings, &free_kick(4));
        bench.click_unanswered(answer);
        assert!(!bench.runs() && bench.shows(KEEP), "{answer}: held");
        let taken = bench.takes_answers();
        assert_eq!(taken, [true, false, false], "{answer}: Cancel alone");
        answer_click(&mut bench.tool, &scene.ctx);
        assert_eq!(bench.takes_answers(), [true, true, false], "{answer}");
        assert!(!bench.runs(), "{answer}");
        assert!(bench.shows(KEEP), "{answer}: asked again");
        assert!(bench.shows(CHANGED), "{answer}");
        let both = [
            "/co/ 05 - Snuffy",
            "[ ] Free kick motion",
            "4",
            "5",
            "changed in both",
        ];
        assert_eq!(bench.table(), both, "{answer}");
        assert_eq!(scene.read(&settings), free_kick(4), "{answer}");

        // Cancel takes the answer back.
        bench.click_unanswered(WITHOUT);
        bench.click_unanswered(CANCEL);
        answer_click(&mut bench.tool, &scene.ctx);
        assert!(!bench.runs() && !bench.shows_table(), "{answer}: cancelled");

        bench.compile_only("/co/");
        assert!(bench.shows(KEEP), "{answer}: premise");
        assert!(!bench.shows(CHANGED), "{answer}: a new click");

        // The question asked again is still about the click's own export.
        scene.write(&settings, &free_kick(3));
        bench.click(WITHOUT);
        assert!(bench.shows(CHANGED), "{answer}: premise");
        bench.click("Free kick motion");
        bench.need_rights();
        bench.click(answer);
        assert_eq!(bench.restarts(), [compile_of_co(&scene)], "{answer}");
        let kick = if answer == BRING_AND { 5 } else { 3 };
        assert_eq!(scene.read(&settings), free_kick(kick), "{answer}");
    }
}

// Whether the change is gone from the list (the export holds it by now, or his file can't be read) or
// is there with no box, the compile starts only for a member who asked to keep nothing.
// TC-GUI-54, TC-GUI-58
#[test]
fn an_answer_with_nothing_left_to_keep_compiles_unless_it_was_to_bring_changes_in() {
    let settings = format!("{SNUFFY}/settings.toml");
    let marker = format!("{SNUFFY}/fpc_on");
    let since: [(&str, &str, String); 3] = [
        ("held", &settings, free_kick(5)),
        ("broken", &settings, BROKEN.to_owned()),
        ("no box", &marker, String::new()),
    ];
    for (at, (what, file, text)) in since.iter().enumerate() {
        for (answer, compiles) in [(WITHOUT, true), (BRING_AND, false)] {
            let scene = two_exports(&format!("view_asks_gone_{at}_{compiles}"));
            scene.edit(71405, |player| match *what {
                "no box" => player.appearance.sleeves = 0,
                _ => kicks(5)(player),
            });
            let mut bench = Bench::started(&scene);
            bench.compile_only("/co/");
            assert!(bench.shows(KEEP), "{what}, {answer}: premise");
            scene.write(file, text);
            let left = scene.read(&settings);
            bench.need_rights();
            bench.click(answer);
            assert!(!bench.runs() && !bench.shows_table(), "{what}, {answer}");
            let (mut restarts, mut says_gone) = (Vec::new(), false);
            for request in scene.requests.try_iter() {
                match request {
                    ShellRequest::RestartElevated { args, .. } => {
                        restarts.push(args.join(OsStr::new(" ")).into_string().unwrap());
                    }
                    ShellRequest::Notify(notice) => says_gone |= notice.text == GONE,
                    _ => {}
                }
            }
            let expected = if compiles {
                vec![compile_of_co(&scene)]
            } else {
                Vec::new()
            };
            let done = (restarts, says_gone);
            assert_eq!(done, (expected, !compiles), "{what}, {answer}");
            assert_eq!(scene.read(&settings), left, "{what}, {answer}");
        }
    }
}

#[test]
fn a_click_waits_for_its_own_search_and_is_answered_by_what_that_one_finds() {
    let scene = one_change("view_asks_held");
    let mut bench = Bench::started(&scene);
    let found = bench.found();

    // One that was in flight may have read the save before the change.
    let end = bench.hold_search();
    bench.click_unanswered(COMPILE);
    end(Vec::new());
    answer_click(&mut bench.tool, &scene.ctx);
    assert!(!bench.runs());
    assert_eq!(bench.table(), SNUFFY_S_KICK);
    bench.click(CANCEL);

    let held = |bench: &mut Bench| {
        let end = bench.hold(COMPILE);
        bench.tool.tick(&scene.ctx);
        assert!(!bench.runs() && !bench.shows_table(), "held");
        end
    };
    let end = held(&mut bench);
    bench.click_unanswered(BUTTON);
    assert!(bench.shows(TICK), "premise: the button's table is open");
    assert!(!bench.can_bring(), "it would take the held click's place");
    end(found);
    bench.tool.tick(&scene.ctx);
    assert!(!bench.runs());
    let alone = bench.shows(KEEP) && !bench.shows(TICK);
    assert!(alone, "the button's table gives way");
    assert_eq!(bench.table(), SNUFFY_S_KICK);
    bench.click(CANCEL);

    held(&mut bench)(Vec::new());
    bench.tool.tick(&scene.ctx);
    assert!(bench.runs() && !bench.shows_table(), "nobody was changed");
    bench.runs_once("Compiled 2 exports");

    // A search that crashed.
    drop(held(&mut bench));
    bench.tool.tick(&scene.ctx);
    assert!(bench.runs());
    bench.runs_once("Compiled 2 exports");
}

// TC-GUI-58
#[test]
fn an_answer_is_not_asked_again_over_a_change_in_another_export() {
    let scene = one_change("view_asks_other_export");
    let mut bench = Bench::started(&scene);
    bench.compile_only("/co/");
    assert_eq!(bench.table(), SNUFFY_S_KICK);
    scene.edit(70207, kicks(6));
    bench.need_rights();
    bench.click(WITHOUT);
    assert_eq!(
        bench.found().len(),
        2,
        "premise: the answer's search found it"
    );
    assert_eq!(bench.restarts(), [compile_of_co(&scene)]);
    assert!(!bench.shows_table());
}

#[test]
fn a_held_click_takes_no_other_and_keeps_its_mode() {
    let scene = one_change("view_asks_one_click");
    let mut bench = Bench::started(&scene);
    bench.need_rights();
    let found = bench.found();
    let waiting = "Looking for changes made in PES first";
    let greyed = |bench: &mut Bench, label: &str| {
        let nodes = bench.frame();
        let main = button(&nodes, label);
        assert!(main.is_disabled(), "{label}");
        let (tool, ctx) = (&mut bench.tool, &scene.ctx);
        tooltip_is(&mut bench.window, main, waiting, |window, events| {
            window.frame(events, |ui| tool.view(ui, ctx)).1
        });
    };
    for answer in [None, Some(WITHOUT)] {
        bench.tool.detail.mode = Mode::Sideload;
        let end = bench.hold(SIDELOAD);
        greyed(&mut bench, SIDELOAD);
        // The arrow's menu picks a mode for the next click.
        bench.tool.detail.mode = Mode::Normal;
        greyed(&mut bench, COMPILE);
        bench.open_row_menu("/co/");
        let nodes = bench.frame();
        assert!(button(&nodes, COMPILE_ONLY).is_disabled());
        end(if answer.is_some() {
            found.clone()
        } else {
            Vec::new()
        });
        answer_click(&mut bench.tool, &scene.ctx);
        if let Some(answer) = answer {
            assert_eq!(bench.table(), SNUFFY_S_KICK);
            bench.click(answer);
        }
        assert_eq!(bench.restarts(), ["resume sideload"], "{answer:?}");
        bench.search_again();
    }
}

#[test]
fn a_held_click_gives_way_to_a_changed_setting_and_a_run() {
    let scene = one_change("view_asks_dropped");
    let mut bench = Bench::started(&scene);

    // A changed setting.
    let end = bench.hold(COMPILE);
    change_a_setting(&scene.ctx);
    bench.tool.tick(&scene.ctx);
    end(Vec::new());
    bench.search();
    assert_eq!(bench.found().len(), 1, "premise: a new search ended");
    assert!(!bench.runs() && !bench.shows_table(), "nothing starts");

    // An autorun's run.
    let end = bench.hold(COMPILE);
    let args = gui_matches(&["compile"]);
    bench.tool.gui_run(&args, &scene.ctx).unwrap();
    bench.tool.start_check(&scene.ctx, Reach::Changed);
    finish_check(&mut bench.tool, &scene.ctx);
    assert!(bench.runs());
    end(Vec::new());
    bench.runs_once("Compiled 2 exports");
}

#[test]
fn the_question_opens_at_the_top_of_its_list_each_time() {
    let scene = one_change("view_asks_top");
    let mut bench = Bench::started(&scene);
    for time in ["first", "second"] {
        bench.hold(COMPILE)(vec![player(71405, 40)]);
        answer_click(&mut bench.tool, &scene.ctx);
        assert_eq!(bench.table()[0], "/co/ 05 - Snuffy", "{time}");
        let nodes = bench.frame();
        let at = node_rect(button(&nodes, CANCEL)).unwrap().center() - egui::vec2(0.0, 100.0);
        for _ in 0..10 {
            bench.input(wheel_notches(at, -3.0));
        }
        assert_ne!(bench.table()[0], "/co/ 05 - Snuffy", "premise: scrolled");
        bench.click(CANCEL);
    }
}

#[test]
fn a_search_leaves_the_question_as_the_member_reads_it() {
    let scene = one_change("view_asks_closes");
    let mut bench = Bench::started(&scene);
    let unticked = ["/co/ 05 - Snuffy", "[ ] Free kick motion", "2", "5"];
    bench.compile_only("/co/");
    bench.click("Free kick motion");
    assert_eq!(bench.table(), unticked);
    bench.search_again();
    assert_eq!(bench.table(), unticked, "the same changes");
    let settings = format!("{SNUFFY}/settings.toml");
    scene.write(&settings, &free_kick(5));
    bench.search_again();
    assert_eq!(bench.found(), [], "premise: copied into the export by hand");
    assert_eq!(bench.table(), unticked, "no change left");
    scene.write(&settings, &free_kick(2));
    scene.edit(70207, kicks(6));
    bench.search_again();
    assert_eq!(bench.table(), unticked, "another export's change");

    bench.tool.notice_followed();
    let alone = bench.shows(KEEP) && !bench.shows(TICK);
    assert!(alone, "the notice's Show opens nothing");
    bench.click(CANCEL);
    assert!(!bench.shows_table(), "nor once the question is closed");

    let closed = |bench: &mut Bench, what: &str| {
        assert!(!bench.shows_table(), "{what}");
        assert!(!bench.runs(), "{what}: no run");
    };
    bench.compile_only("/co/");
    bench.click("Free kick motion");
    scene.edit(71405, kicks(7));
    bench.search_again();
    assert_eq!(bench.table(), unticked, "another change of the same player");
    bench.click(WITHOUT);
    let seven = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "7"];
    assert_eq!(bench.table(), seven, "the answer looks again");
    assert!(bench.shows(CHANGED));
    bench.click(CANCEL);

    bench.compile_only("/co/");
    assert!(bench.shows_table(), "premise");
    change_a_setting(&scene.ctx);
    bench.tool.tick(&scene.ctx);
    closed(&mut bench, "a changed setting");
    bench.search();

    bench.compile_only("/co/");
    assert!(bench.shows_table(), "premise");
    let args = gui_matches(&["compile"]);
    bench.tool.gui_run(&args, &scene.ctx).unwrap();
    bench.tool.start_check(&scene.ctx, Reach::Changed);
    finish_check(&mut bench.tool, &scene.ctx);
    assert!(bench.runs() && !bench.shows_table(), "a run");
    bench.runs_once("Compiled 2 exports");
}

// TC-GUI-59
#[test]
fn the_question_comes_before_the_rights_and_the_files_are_written_before_they_are_asked_for() {
    let scene = one_change("view_asks_rights");
    let mut bench = Bench::started(&scene);
    bench.need_rights();
    bench.click(COMPILE);
    assert!(bench.shows_table());
    assert_eq!(bench.restarts(), Vec::<String>::new());
    bench.click(WITHOUT);
    assert_eq!(bench.restarts(), ["resume compile"]);
    assert!(!bench.runs() && !bench.shows_table());

    bench.click(COMPILE);
    // A request to the shell wakes the window before the call that sends it returns. The search's
    // thread wakes it too, whenever it gets there.
    let since_the_request = Arc::new(Mutex::new(Vec::new()));
    let (texts, settings) = (Arc::clone(&since_the_request), scene.exports().join(SNUFFY));
    let requests = scene.requests.clone();
    bench.click_and(BRING_AND, || {
        assert!(requests.is_empty(), "premise: nothing asked yet");
        scene.ctx.set_wake(move |_| {
            if !requests.is_empty() {
                let text = fs::read_to_string(settings.join("settings.toml")).unwrap();
                texts.lock().unwrap().push(text);
            }
        });
    });
    let at_the_request = since_the_request.lock().unwrap()[0].clone();
    assert_eq!(at_the_request, free_kick(5));
    assert_eq!(bench.restarts(), ["resume compile"]);
    assert!(!bench.runs());
    let Checking::Rows(rows) = bench.tool.live_check.checking(false) else {
        panic!("the export written is not checked");
    };
    assert_eq!(Vec::from_iter(rows), ["co Midcup Spring"]);
    bench.search();
}

#[test]
fn a_compile_button_disabled_meanwhile_starts_and_writes_nothing() {
    let scene = one_change("view_asks_disabled");
    let list = scene.temp.path().join("PES/download/DpFileList.bin");
    let official = fs::read(&list).unwrap();
    let mut bench = Bench::started(&scene);
    let nothing_done = |bench: &mut Bench, what: &str| {
        assert!(!bench.runs() && !bench.shows_table(), "{what}");
        assert_eq!(settings_of(&scene, SNUFFY), free_kick(2), "{what}");
        fs::write(&list, &official).unwrap();
        bench.tool.start_check(&scene.ctx, Reach::Changed);
        bench.search();
    };
    for answer in [WITHOUT, BRING_AND] {
        bench.click(COMPILE);
        bench.outdate_the_list();
        assert!(bench.shows_table(), "premise: {answer}");
        bench.click(answer);
        nothing_done(&mut bench, answer);
    }

    let end = bench.hold(COMPILE);
    bench.outdate_the_list();
    end(Vec::new());
    bench.search();
    nothing_done(&mut bench, "a held click");
}

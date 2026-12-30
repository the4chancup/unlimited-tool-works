//! The exports a compile takes, picked from the grid. The menu a right-click on a row's label
//! opens: the export its compile takes, when that entry is greyed, what Open folder opens, and
//! the export kept through a restart as administrator. The compile column: its boxes, what an
//! unticked one leaves out, and when they are ticked again.

use studio_core::RestartRefusal;

use super::autorun::{autorun_through, gui_matches};
use super::compile_menu::ARROW;
use super::grid::opened;
use super::launch_pes::no_pes;
use super::rights::{run_to_end, shell_asks};
use super::run_cells::look;
use super::*;
use crate::testing::tool_context_with_requests;
use crate::view::picks::picked_exports;

pub(super) const COMPILE_ONLY: &str = "Compile only this export";

/// The folder export of /co/ beside the sandbox's /egg/, `EGG`.
pub(super) const CO: &str = "co Midcup Map";
const EGG: &str = "egg Midcup Tracer";

/// Adds `CO`, with player 03.
pub(super) fn add_co(root: &Path) {
    add_player(root, CO, "03 - B");
}

/// The centre of a row's label reading `label`. It is the leftmost node with that text: the title
/// of an open detail window can read the same.
pub(super) fn label_at(nodes: &[accesskit::Node], label: &str) -> egui::Pos2 {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some(label))
        .map(centre)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap_or_else(|| panic!("no label {label:?}"))
}

/// The frame after a right-click on a row's label reading `label`, its menu open.
fn label_menu(scene: &mut ToolScene, label: &str) -> Vec<accesskit::Node> {
    let nodes = scene.frame(Vec::new());
    let nodes = scene.right_click(label_at(&nodes, label));
    assert!(labeled(&nodes, COMPILE_ONLY), "{label}: its menu");
    nodes
}

/// The frame once the pointer has rested at `at` past the hover delay, 0.15 s: twelve frames of
/// a 60th of a second.
fn rested_at(scene: &mut ToolScene, at: egui::Pos2) -> Vec<accesskit::Node> {
    scene.frame(vec![egui::Event::PointerMoved(at)]);
    for _ in 0..11 {
        scene.frame(Vec::new());
    }
    scene.frame(Vec::new())
}

/// The states and rings of the row of the export `name`: its label's, then its cells'.
fn looks(tool: &mut Tool, name: &str) -> Vec<(CellState, Option<Outline>)> {
    export_grid::cell_places(keyed(tool.rows(), name))
        .map(|(_, cell)| look(cell))
        .collect()
}

// TC-GUI-44
#[test]
fn a_row_s_compile_takes_that_export_alone_and_the_others_keep_their_check() {
    for (test, label, compiled, other) in [
        ("view_pick_co", "/co/", CO, EGG),
        ("view_pick_egg", "/egg/", EGG, CO),
    ] {
        let (mut scene, _) = ToolScene::new(test, add_co);
        scene.tool.detail.mode = Mode::Test;
        let checked = looks(&mut scene.tool, other);
        let own = looks(&mut scene.tool, compiled);
        let nodes = label_menu(&mut scene, label);
        let nodes = scene.click_labeled(&nodes, COMPILE_ONLY);
        assert!(scene.tool.run_log.is_running(), "{label}: the click starts");
        assert!(!labeled(&nodes, COMPILE_ONLY), "{label}: the menu closed");
        run_to_end(&mut scene.tool, &scene.ctx);
        let output = scene.temp.path().join("output/test_output");
        // `_bins` holds the tables every team shares, whichever exports are compiled.
        assert_eq!(names_in(&output), ["_bins", compiled], "{label}");
        assert_eq!(looks(&mut scene.tool, other), checked, "{label}: {other}");
        assert_ne!(
            looks(&mut scene.tool, compiled),
            own,
            "{label}: its outcomes"
        );
    }
}

// TC-GUI-44
#[test]
fn the_label_menu_s_open_folder_opens_the_export_and_no_window_shows_under_the_menu() {
    let archive = "co Midcup Tracer.zip";
    for (test, label, name) in [
        ("view_pick_open_folder", "/egg/", EGG),
        ("view_pick_open_archive", "/co/", archive),
    ] {
        let (mut scene, nodes) = ToolScene::new(test, |root| {
            add_archive(root, "egg Midcup Tracer.zip", archive);
        });
        let path = scene.temp.path().join("exports").join(name);
        let open = if name == archive {
            Open::Select(path)
        } else {
            Open::Folder(path)
        };
        let label_at = cell_rect(&nodes, label).center();
        let nodes = rested_at(&mut scene, label_at);
        assert!(shows_text(&nodes, name), "premise: its window");
        scene.right_click(label_at);
        // The menu opens right and down of the pointer: here the label is under it again.
        let beside_menu = label_at - egui::vec2(10.0, 5.0);
        let nodes = rested_at(&mut scene, beside_menu);
        assert!(!shows_text(&nodes, name), "{label}: no window");
        let nodes = scene.click_labeled(&nodes, "Open folder");
        assert_eq!(scene.opened(), [opened(Some(&open))], "{label}");
        assert!(!labeled(&nodes, "Open folder"), "{label}: the menu closed");
        assert!(!scene.tool.run_log.is_running(), "{label}: no compile");
    }
}

// A pointer's click closes any menu it lands in; one made with Enter closes it only through the
// entry's own code.
// TC-GUI-44
#[test]
fn the_label_menu_s_entries_picked_without_the_pointer_close_it() {
    let (mut scene, _) = ToolScene::new("view_pick_keyboard", |_| {});
    scene.tool.detail.mode = Mode::Test;
    let mut pick = |downs: usize| {
        label_menu(&mut scene, "/egg/");
        for _ in 0..downs {
            scene.frame(vec![key(egui::Key::ArrowDown)]);
        }
        scene.frame(vec![key(egui::Key::Enter)]);
        let nodes = scene.frame(Vec::new());
        assert!(!labeled(&nodes, COMPILE_ONLY), "{downs}: the menu closed");
        (scene.opened().len(), scene.tool.run_log.is_running())
    };
    assert_eq!(pick(2), (1, false), "Open folder");
    assert_eq!(pick(1), (1, true), "Compile only this export");
    run_to_end(&mut scene.tool, &scene.ctx);
}

/// Checks the entry of the open menu `nodes` draw: greyed unless `enabled`, a click on it then
/// starting nothing, and with `tip` its tooltip, or with none of the button's.
fn check_entry(
    scene: &mut ToolScene,
    nodes: &[accesskit::Node],
    enabled: bool,
    tip: Option<&str>,
    what: &str,
) {
    let entry = button(nodes, COMPILE_ONLY);
    assert_eq!(!entry.is_disabled(), enabled, "{what}");
    scene
        .window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    let nodes = rested_at(scene, centre(entry));
    for text in [OUTDATED_TIP, UNSERVED_TIP, NONE_TICKED] {
        assert_eq!(shows_text(&nodes, text), tip == Some(text), "{what}");
    }
    let ran = scene.tool.run_log.is_running();
    if !enabled {
        scene.click_labeled(&nodes, COMPILE_ONLY);
        answer_click(&mut scene.tool, &scene.ctx);
        assert_eq!(scene.tool.run_log.is_running(), ran, "{what}: no compile");
    }
    scene.frame(vec![key(egui::Key::Escape)]);
    assert!(!labeled(&scene.frame(Vec::new()), COMPILE_ONLY), "{what}");
}

const OUTDATED_TIP: &str = "The game's DpFileList.bin does not list this compile's CPK, so the \
                            game would not load it. Upgrade DpFileList first";
const UNSERVED_TIP: &str = "No runtime serves sideloaded files on PES 2015 and 2016";

// TC-GUI-44
#[test]
fn a_row_s_compile_is_greyed_where_a_compile_skips_the_export_or_the_button_starts_none() {
    let (mut scene, _) = ToolScene::new("view_pick_greyed", |root| {
        write_teams_list(root, "701\t/3/\n706\t/asp/\n792\t/egg/\n");
        add_player(root, "asp Aesthetics", "05 - B");
        for old in [
            "Faces/01 - A/face.model",
            "Kit Configs/3_DEF_1st_realUni.bin",
        ] {
            add_file(root, &format!("3 Midcup Spring/{old}"), b"old");
        }
        add_player(root, "a Midcup Off", "05 - B");
        add_file(root, "a Midcup Off/NO_USE", b"");
        add_co(root);
        add_player(root, "co Midcup Other", "05 - B");
        install(root, 2017, &pes17_list(), None);
    });
    let root = scene.temp.path().to_owned();
    let (normal, test, sideload) = (Mode::Normal, Mode::Test, Mode::Sideload);
    let (pes16, pes17) = (PesVersion::Pes16, PesVersion::Pes17);
    // The outdated list stands in every PES 2017 case: the test mode installs nothing, so it
    // stays enabled there.
    for (what, label, mode, version, enabled, tip) in [
        ("plain", "/egg/", test, pes17, true, None),
        ("untagged", "/asp/", test, pes17, false, None),
        ("old format", "/3/", test, pes17, false, None),
        ("disabled", "/a/", test, pes17, false, None),
        ("clashing", "/co/", test, pes17, false, None),
        (
            "outdated",
            "/egg/",
            normal,
            pes17,
            false,
            Some(OUTDATED_TIP),
        ),
        ("PES 2017", "/egg/", sideload, pes17, true, None),
        (
            "unserved",
            "/egg/",
            sideload,
            pes16,
            false,
            Some(UNSERVED_TIP),
        ),
    ] {
        if scene.ctx.common().pes_version != version {
            scene.ctx = tool_context_at(&root, version);
            first_check(&mut scene.tool, &scene.ctx, &mut scene.window);
        }
        scene.tool.detail.mode = mode;
        let nodes = label_menu(&mut scene, label);
        check_entry(&mut scene, &nodes, enabled, tip, what);
    }

    scene.tool.detail.mode = Mode::Test;
    for (what, in_flight) in [
        (
            "a compile in flight",
            RunLog::in_flight as fn(Receiver<()>) -> RunLog,
        ),
        ("the upgrade in flight", RunLog::in_flight_upgrade),
    ] {
        let (release_run, until) = unbounded();
        scene.tool.run_log = in_flight(until);
        let nodes = label_menu(&mut scene, "/egg/");
        check_entry(&mut scene, &nodes, false, None, what);
        release_run.send(()).unwrap();
        run_to_end(&mut scene.tool, &scene.ctx);
    }
}

/// The log lines of the patch `tool`'s compile wrote: each names the teams it compiled.
fn patch_lines(tool: &Tool) -> Vec<String> {
    let mut lines = tool.run_log.texts();
    lines.retain(|line| line.contains("patch_written"));
    lines
}

// TC-GUI-44
#[test]
fn the_picked_export_is_kept_by_the_restart_and_by_its_refusal() {
    let (mut scene, _) = ToolScene::new("view_pick_restart", |root| {
        add_co(root);
        install_pes(root);
    });
    let root = scene.temp.path().to_owned();
    let (ctx, requests) = tool_context_with_requests(&root, "");
    scene.ctx = ctx;
    scene.tool.detail.elevation_needed = true;
    let nodes = label_menu(&mut scene, "/co/");
    scene.click_labeled(&nodes, COMPILE_ONLY);
    answer_click(&mut scene.tool, &scene.ctx);
    let export = root.join("exports").join(CO).display().to_string();
    assert_eq!(
        shell_asks(&requests),
        (vec![format!("resume compile --export {export}")], false)
    );
    assert!(!scene.tool.run_log.is_running(), "only asked");

    let patch = root.join("output/aesthetics_patch.toml");
    let co_alone = [format!(
        "Info - patch_written (path={}, teams=714)",
        root.join("output").join("aesthetics_patch.toml").display()
    )];
    scene
        .tool
        .restart_refused(RestartRefusal::Declined, &scene.ctx);
    run_to_end(&mut scene.tool, &scene.ctx);
    assert_eq!(patch_lines(&scene.tool), co_alone, "this window, declined");

    fs::remove_file(&patch).unwrap();
    let mut restarted = Tool::with_running_probe(no_pes);
    let args = gui_matches(&["resume", "compile", "--export", &export]);
    restarted.gui_run(&args, &scene.ctx).unwrap();
    autorun_through(&mut restarted, &scene.ctx, &mut Headless::new());
    assert_eq!(patch_lines(&restarted), co_alone, "the window restarted");
    assert!(patch.is_file(), "written again");
}

/// The Compile button's menu entries that show and hide the compile column.
pub(super) const SHOW: &str = "Show the compile column";
pub(super) const HIDE: &str = "Hide the compile column";
const NONE_TICKED: &str = "No export is ticked";

/// The disabled folder export of /a/.
const OFF: &str = "a Midcup Off";

/// Adds `OFF`, with player 05.
fn add_off(root: &Path) {
    add_player(root, OFF, "05 - B");
    add_file(root, &format!("{OFF}/NO_USE"), b"");
}

/// The compile column's box on the row labelled `label`, if it has one.
pub(super) fn tick_box<'a>(
    nodes: &'a [accesskit::Node],
    label: &str,
) -> Option<&'a accesskit::Node> {
    let line = cell_rect(nodes, label).y_range();
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::CheckBox && line.contains(centre(node).y))
}

/// Whether the box on the row labelled `label` is ticked; `None` for a row with no box.
fn ticked(nodes: &[accesskit::Node], label: &str) -> Option<bool> {
    tick_box(nodes, label).map(|node| node.toggled() == Some(accesskit::Toggled::True))
}

/// The frame after a click on `entry` in the Compile button's menu.
fn pick_entry(scene: &mut ToolScene, entry: &str) -> Vec<accesskit::Node> {
    let nodes = scene.frame(Vec::new());
    let nodes = scene.click_labeled(&nodes, ARROW);
    scene.click_labeled(&nodes, entry)
}

/// The frame after a click on the box of the row labelled `label`.
fn click_box(scene: &mut ToolScene, label: &str) -> Vec<accesskit::Node> {
    let nodes = scene.frame(Vec::new());
    let node = tick_box(&nodes, label).unwrap_or_else(|| panic!("{label} has a box"));
    let ToolScene {
        window, tool, ctx, ..
    } = scene;
    click_on(window, node, |window, events| {
        window.frame(events, |ui| tool.view(ui, ctx)).1
    })
}

/// `tool`'s first frames, its first check still running: the column is shown and the box of the
/// row labelled `label` clicked. No frame follows the click, so a check that ends now ends
/// before the grid is drawn again.
pub(super) fn click_box_during_the_first_check(tool: &mut Tool, ctx: &ToolContext, label: &str) {
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    let nodes = compared_frame(&mut window, tool, ctx);
    let nodes = click_labeled(&mut window, &nodes, ARROW, tool, ctx);
    let nodes = click_labeled(&mut window, &nodes, SHOW, tool, ctx);
    let at = centre(tick_box(&nodes, label).expect("a row not read yet has a box"));
    window.frame(press(at), |ui| tool.view(ui, ctx));
    window.frame(release(at), |ui| tool.view(ui, ctx));
    assert!(
        tool.live_check.is_running(),
        "premise: the first check runs"
    );
}

/// The teams each `patch_written` line of `tool`'s log names.
pub(super) fn patch_teams(tool: &Tool) -> Vec<String> {
    let teams = |line: &String| {
        let (_, teams) = line.split_once("teams=").expect("the line names its teams");
        teams.trim_end_matches(')').to_owned()
    };
    patch_lines(tool).iter().map(teams).collect()
}

/// The names in the test output of the compile a click on Test output starts, `_bins`, which
/// holds the tables every team shares, aside. The last compile's output is removed first.
fn compiled(scene: &mut ToolScene) -> Vec<String> {
    let output = scene.temp.path().join("output/test_output");
    if output.exists() {
        fs::remove_dir_all(&output).unwrap();
    }
    let nodes = scene.frame(Vec::new());
    scene.click_labeled(&nodes, "Test output");
    assert!(scene.tool.run_log.is_running(), "the click starts");
    run_to_end(&mut scene.tool, &scene.ctx);
    let mut names = names_in(&output);
    names.retain(|name| name != "_bins");
    names
}

// TC-GUI-45
#[test]
fn an_unticked_export_is_left_out_until_the_column_is_hidden() {
    let (mut scene, nodes) = ToolScene::new("view_pick_column", |root| {
        add_co(root);
        add_off(root);
    });
    scene.tool.detail.mode = Mode::Test;
    assert!(tick_box(&nodes, "/egg/").is_none(), "hidden by default");
    let nodes = pick_entry(&mut scene, SHOW);
    let boxes = |nodes: &[accesskit::Node]| ["/egg/", "/co/", "/a/"].map(|row| ticked(nodes, row));
    assert_eq!(boxes(&nodes), [Some(true), Some(true), None]);
    assert!(shows_text(&nodes, "1 skipped"), "the disabled one");

    let fill = |scene: &ToolScene, nodes: &[accesskit::Node], label: &str| {
        painted_fill(&scene.window, cell_rect(nodes, label))
    };
    let grey = fill(&scene, &nodes, "/a/");
    assert_ne!(fill(&scene, &nodes, "/co/"), grey, "premise: ticked");
    let nodes = click_box(&mut scene, "/co/");
    assert_eq!(boxes(&nodes), [Some(true), Some(false), None]);
    assert_eq!(fill(&scene, &nodes, "/co/"), grey);
    assert_ne!(fill(&scene, &nodes, "/egg/"), grey);
    assert!(shows_text(&nodes, "2 skipped"), "the unticked one too");
    let nodes = label_menu(&mut scene, "/co/");
    check_entry(&mut scene, &nodes, false, None, "unticked");
    assert_eq!(compiled(&mut scene), [EGG]);

    let nodes = click_box(&mut scene, "/egg/");
    assert_eq!(boxes(&nodes), [Some(false), Some(false), None]);
    let main = button(&nodes, "Test output");
    assert!(main.is_disabled(), "none ticked");
    tooltip_is(&mut scene.window, main, NONE_TICKED, |window, events| {
        window.frame(events, |ui| scene.tool.view(ui, &scene.ctx)).1
    });

    let nodes = label_menu(&mut scene, "/co/");
    let entry = button(&nodes, COMPILE_ONLY);
    tooltip_is(&mut scene.window, entry, NONE_TICKED, |window, events| {
        window.frame(events, |ui| scene.tool.view(ui, &scene.ctx)).1
    });
    scene.frame(vec![key(egui::Key::Escape)]);

    let nodes = pick_entry(&mut scene, HIDE);
    assert!(tick_box(&nodes, "/egg/").is_none(), "hidden");
    assert!(shows_text(&nodes, "1 skipped"), "the disabled one alone");
    assert_ne!(fill(&scene, &nodes, "/co/"), grey);
    assert_eq!(compiled(&mut scene), [CO, EGG]);
    let nodes = pick_entry(&mut scene, SHOW);
    assert_eq!(boxes(&nodes), [Some(true), Some(true), None]);
}

// The arguments of the restart as administrator show what the compile was given: with no box
// unticked, no path, so that the run takes an export the grid does not show yet too.
// TC-GUI-45
#[test]
fn a_compile_names_its_exports_only_while_one_is_unticked_and_then_those_with_no_box_too() {
    let (mut scene, _) = ToolScene::new("view_pick_given", |root| {
        add_co(root);
        add_off(root);
        install_pes(root);
    });
    let exports = scene.temp.path().join("exports");
    let (ctx, requests) = tool_context_with_requests(scene.temp.path(), "");
    scene.ctx = ctx;
    pick_entry(&mut scene, SHOW);
    let path = |name: &str| format!(" --export {}", exports.join(name).display());
    let asked = |scene: &mut ToolScene, what: &str| {
        scene.tool.detail.elevation_needed = true;
        let nodes = scene.frame(Vec::new());
        scene.click_labeled(&nodes, "Compile");
        answer_click(&mut scene.tool, &scene.ctx);
        assert!(!scene.tool.run_log.is_running(), "{what}: only asked");
        shell_asks(&requests).0
    };
    assert_eq!(asked(&mut scene, "ticked"), ["resume compile"]);
    click_box(&mut scene, "/egg/");
    let left = format!("resume compile{}{}", path(OFF), path(CO));
    assert_eq!(asked(&mut scene, "one unticked"), [left]);
    click_box(&mut scene, "/egg/");
    assert_eq!(asked(&mut scene, "ticked again"), ["resume compile"]);
}

// TC-GUI-45
#[test]
fn the_rows_a_compile_skips_whole_have_no_box() {
    let archive = "v Midcup Map.7z";
    let (mut scene, _) = ToolScene::new("view_pick_boxes", |root| {
        write_teams_list(root, "701\t/3/\n706\t/asp/\n792\t/egg/\n");
        add_player(root, "asp Aesthetics", "05 - B");
        for old in [
            "Faces/01 - A/face.model",
            "Kit Configs/3_DEF_1st_realUni.bin",
        ] {
            add_file(root, &format!("3 Midcup Spring/{old}"), b"old");
        }
        add_off(root);
        add_co(root);
        add_player(root, "co Midcup Other", "05 - B");
        add_player(root, "vg Midcup Map", "05 - B");
        add_file(root, "sp Midcup Map.zip", b"no archive");
    });
    pick_entry(&mut scene, SHOW);
    // Copied in since the check: the next one lists it, and has not read it yet.
    add_archive(scene.temp.path(), "egg Midcup Tracer.7z", archive);
    scene.tool.start_check(&scene.ctx, Reach::Changed);
    next_step(&mut scene.tool, &scene.ctx);
    let boxes: Vec<(String, Option<bool>)> = scene
        .tool
        .rows()
        .iter()
        .map(|row| (row.key.clone(), row.tick))
        .collect();
    let unread = keyed(scene.tool.rows(), archive);
    assert_eq!(unread.label.state, CellState::Unchecked, "premise");
    for (what, name, ticked) in [
        ("untagged", "asp Aesthetics", None),
        ("old format", "3 Midcup Spring", None),
        ("disabled", OFF, None),
        ("clashing", CO, None),
        ("clashing", "co Midcup Other", None),
        ("unknown team", "vg Midcup Map", None),
        ("unreadable", "sp Midcup Map.zip", None),
        ("not read yet", archive, Some(true)),
        ("plain", EGG, Some(true)),
    ] {
        assert!(
            boxes.contains(&(name.to_owned(), ticked)),
            "{what}: {boxes:?}"
        );
    }
    finish_check(&mut scene.tool, &scene.ctx);
}

// TC-GUI-45
#[test]
fn a_tick_counts_for_nothing_while_its_row_has_no_box_and_comes_back_with_it() {
    let (mut scene, _) = ToolScene::new("view_pick_kept", add_co);
    pick_entry(&mut scene, SHOW);
    click_box(&mut scene, "/co/");
    let root = scene.temp.path().to_owned();
    let (other, aside) = ("co Midcup Other", root.join("aside"));
    add_player(&root, other, "05 - B");
    let check = |scene: &mut ToolScene| {
        scene.tool.start_check(&scene.ctx, Reach::Changed);
        finish_check(&mut scene.tool, &scene.ctx);
    };
    check(&mut scene);
    for name in [CO, other] {
        let row = keyed(scene.tool.rows(), name);
        assert_eq!((row.tick, row.off), (None, false), "{name}, clashing");
    }
    assert!(picked_exports(scene.tool.rows()).is_empty());

    fs::rename(root.join("exports").join(other), &aside).unwrap();
    check(&mut scene);
    let row = keyed(scene.tool.rows(), CO);
    assert_eq!((row.tick, row.off), (Some(false), true), "alone again");

    let co = root.join("exports").join(CO);
    fs::rename(&co, root.join("co aside")).unwrap();
    check(&mut scene);
    assert!(picked_exports(scene.tool.rows()).is_empty(), "/co/ gone");
    fs::rename(root.join("co aside"), &co).unwrap();
    check(&mut scene);
    assert_eq!(keyed(scene.tool.rows(), CO).tick, Some(false), "back");
}

// A `.7z` is read last, and may take a while: a compile clicked meanwhile takes it as well.
// TC-GUI-45
#[test]
fn a_compile_that_leaves_an_export_out_takes_the_ones_not_read_yet() {
    let archive = "co Midcup Map.7z";
    let (mut scene, _) = ToolScene::new("view_pick_unread", |_| {});
    scene.tool.detail.mode = Mode::Test;
    pick_entry(&mut scene, SHOW);
    add_archive(scene.temp.path(), "egg Midcup Tracer.7z", archive);
    scene.tool.start_check(&scene.ctx, Reach::Changed);
    next_step(&mut scene.tool, &scene.ctx);
    let unread = keyed(scene.tool.rows(), archive);
    assert_eq!(unread.label.state, CellState::Unchecked, "premise");
    click_box(&mut scene, "/egg/");
    let left = [scene.temp.path().join("exports").join(archive)];
    assert_eq!(picked_exports(scene.tool.rows()), left);
    assert_eq!(compiled(&mut scene), [archive]);
}

// The mode's own reason comes first: a tick would not enable the button. A compile in flight
// keeps its Cancel, since the boxes are then for the next one.
#[test]
fn no_box_ticked_disables_the_button_after_the_mode_s_own_reasons() {
    let row = |tick| Row {
        tick,
        ..label_only_row()
    };
    let (none, off, on) = (row(None), row(Some(false)), row(Some(true)));
    let log = RunLog::default();
    for (rows, served, expected) in [
        (vec![], true, CompileState::Enabled),
        (vec![none.clone()], true, CompileState::Enabled),
        (
            vec![none, off.clone()],
            true,
            CompileState::Off(NONE_TICKED),
        ),
        (vec![off.clone(), on], true, CompileState::Enabled),
        (vec![off], false, CompileState::Off(UNSERVED_TIP)),
    ] {
        let ticks: Vec<Option<bool>> = rows.iter().map(|row| row.tick).collect();
        let state = compile_state(&log, Mode::Sideload, served, &rows, false);
        assert_eq!(state, expected, "{ticks:?}, served: {served}");
    }
    let (_release, until) = unbounded();
    let compiling = RunLog::in_flight(until);
    let state = compile_state(&compiling, Mode::Sideload, true, &[row(Some(false))], false);
    assert_eq!(state, CompileState::Cancel, "none ticked, compiling");
}

// The panel is the shell's in the default window: what the sidebar and the status bar leave.
// A clashing archive's Move to unused, the widest button, ends past it beside the boxes, and the
// grid scrolls sideways to it. Its clash is what draws the folder's Disable.
#[test]
fn the_default_window_shows_a_folder_s_button_whole_beside_the_boxes() {
    let (mut scene, _) = ToolScene::new("view_pick_default_window", |root| {
        add_co(root);
        add_archive(root, "egg Midcup Tracer.zip", "co Midcup Tracer.zip");
    });
    pick_entry(&mut scene, SHOW);
    let panel = egui::Rect::from_min_max(egui::pos2(56.0, 0.0), egui::pos2(1280.0, 756.0));
    let ToolScene {
        window, tool, ctx, ..
    } = &mut scene;
    let nodes = window
        .frame(Vec::new(), |ui| {
            let margins = egui::UiBuilder::new().max_rect(panel.shrink(8.0));
            tool.view(&mut ui.new_child(margins), ctx);
        })
        .1;
    assert_eq!(ticked(&nodes, "/egg/"), Some(true), "premise: the boxes");
    let button = node_rect(button(&nodes, "Disable")).expect("drawn");
    assert!(
        button.right() <= panel.right() - 8.0,
        "{button} in {panel}, a margin before its edge"
    );
}

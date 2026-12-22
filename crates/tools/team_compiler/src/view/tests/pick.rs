//! The menu a right-click on a row's label opens: the export its compile takes, when that
//! entry is greyed, what Open folder opens, and the export kept through a restart as
//! administrator.

use studio_core::RestartRefusal;

use super::autorun::{autorun_through, gui_matches};
use super::grid::opened;
use super::launch_pes::no_pes;
use super::rights::{run_to_end, shell_asks};
use super::row_actions::names_in;
use super::run_cells::look;
use super::*;
use crate::testing::tool_context_with_requests;

const COMPILE_ONLY: &str = "Compile only this export";

/// The folder export of /co/ beside the sandbox's /egg/, `EGG`.
const CO: &str = "co Midcup Map";
const EGG: &str = "egg Midcup Tracer";

/// Adds `CO`, with player 03.
fn add_co(root: &Path) {
    add_player(root, CO, "03 - B");
}

/// The frame after a right-click on a row's label reading `label`, its menu open. The label is
/// the leftmost node with that text: the title of an open detail window can read the same.
fn label_menu(scene: &mut ToolScene, label: &str) -> Vec<accesskit::Node> {
    let nodes = scene.frame(Vec::new());
    let at = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some(label))
        .map(centre)
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .unwrap_or_else(|| panic!("no label {label:?}"));
    let nodes = scene.right_click(at);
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
    for text in [OUTDATED_TIP, UNSERVED_TIP] {
        assert_eq!(shows_text(&nodes, text), tip == Some(text), "{what}");
    }
    let ran = scene.tool.run_log.is_running();
    if !enabled {
        scene.click_labeled(&nodes, COMPILE_ONLY);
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

//! The Compile button's writability badge: the selected version's game running, and the
//! game's `download/` folder refusing writes without administrator rights (TC-GUI-16).

use std::fs;

use super::launch_pes::{no_pes, pes19_running, pes21_running};
use super::*;
use crate::testing::ScratchFolder;
use crate::view::toolbar::badge;

const RUNNING: &str = "PES is running: the compile cannot replace the installed CPKs. Close the game, or the run writes to the output folder only";
#[cfg(windows)]
const ELEVATION: &str = "Writing to the game folder needs administrator rights. When you compile, Windows asks for them and the app restarts with them";
#[cfg(not(windows))]
const ELEVATION: &str =
    "The game folder needs administrator rights to write to. Restart the app as administrator";
const WARNING: &str = "\u{26a0}";

/// The badge's node: the only `⚠` label the toolbar draws.
fn badge_node(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some(WARNING))
        .unwrap_or_else(|| panic!("no {WARNING:?} badge"))
}

/// `temp`'s `PES/download/4cc_99_test.cpk`, the run's own CPK, made read-only.
pub(super) fn readonly_test_cpk(temp: &ScratchFolder) {
    readonly_cpk(temp, "4cc_99_test.cpk");
}

// Assumes a user that is not root, as CI's runner and the remote mutation unit are: root
// opens a read-only file for writing.
/// `temp`'s `PES/download/<name>`, written and made read-only.
fn readonly_cpk(temp: &ScratchFolder, name: &str) {
    let old = temp.path().join("PES/download").join(name);
    fs::write(&old, b"the old CPK").unwrap();
    let mut permissions = fs::metadata(&old).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&old, permissions).unwrap();
}

#[test]
fn the_running_game_badges_the_normal_mode_and_the_missing_rights_both_installing_ones() {
    for mode in [Mode::Normal, Mode::Sideload, Mode::Test] {
        for running in [false, true] {
            for elevation_needed in [false, true] {
                let expected = match (mode, running, elevation_needed) {
                    (Mode::Normal, true, _) => Some(RUNNING),
                    (Mode::Normal, false, true) => Some(ELEVATION),
                    (Mode::Sideload, _, true) => Some(ELEVATION),
                    _ => None,
                };
                assert_eq!(
                    badge(mode, running, elevation_needed),
                    expected,
                    "{mode:?} running={running} elevation_needed={elevation_needed}"
                );
            }
        }
    }
}

// TC-GUI-16
#[test]
fn the_compile_button_warns_while_the_selected_pes_runs() {
    let temp = sandbox("view_badge_running");
    install_pes(temp.path());
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::with_running_probe(pes21_running);
    tool.elevated = false;
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    tool.tick(&ctx);
    let (warning, nodes) = window.frame(Vec::new(), |ui| {
        tool.view(ui, &ctx);
        ui.visuals().warn_fg_color
    });
    assert!(
        shows_text(&nodes, WARNING),
        "premise: PES 2021 running shows the badge"
    );
    assert_eq!(colour_of(&window, WARNING), warning);
    let badge = node_rect(badge_node(&nodes)).unwrap();
    let compile = node_rect(button(&nodes, "Compile")).unwrap();
    let gap = compile.left() - badge.right();
    assert!(
        (0.0..badge.width()).contains(&gap) && compile.y_range().contains(badge.center().y),
        "the badge {badge:?} is not just left of Compile {compile:?}"
    );
    tooltip_is(
        &mut window,
        badge_node(&nodes),
        RUNNING,
        |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
    );
    assert!(
        !button(&nodes, "Compile").is_disabled(),
        "the badge does not disable Compile"
    );

    let mut other = Tool::with_running_probe(pes19_running);
    other.elevated = false;
    let mut window = Headless::new();
    first_check(&mut other, &ctx, &mut window);
    other.tick(&ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| other.view(ui, &ctx));
    assert!(
        !shows_text(&nodes, WARNING),
        "PES 2019 running does not badge a PES 2021 compile"
    );
}

// TC-GUI-16
#[test]
fn the_elevation_badge_follows_the_check_and_the_process_rights() {
    let temp = sandbox("view_badge_elevation");
    install_pes(temp.path());
    readonly_test_cpk(&temp);
    let ctx = tool_context(temp.path(), "");

    let mut tool = Tool::with_running_probe(no_pes);
    tool.elevated = false;
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    for mode in [Mode::Normal, Mode::Sideload] {
        tool.detail.mode = mode;
        let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        assert!(
            shows_text(&nodes, WARNING),
            "premise: the refused download shows the badge in {mode:?}"
        );
        tooltip_is(
            &mut window,
            badge_node(&nodes),
            ELEVATION,
            |window, events| window.frame(events, |ui| tool.view(ui, &ctx)).1,
        );
        // Off the badge, so the next mode's tooltip is its own.
        window.frame(vec![egui::Event::PointerGone], |ui| tool.view(ui, &ctx));
    }

    // A check refused before it reaches the folder leaves the last one's answer.
    write_teams_list(temp.path(), "714\t/egg/\n");
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let refused = tool.run_log.texts();
    assert!(
        refused[0].contains("is not a valid teams list"),
        "premise: {refused:?}"
    );
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        shows_text(&nodes, WARNING),
        "the refused check says nothing"
    );
    write_teams_list(temp.path(), "");
    let old = temp.path().join("PES/download/4cc_99_test.cpk");
    fs::rename(&old, temp.path().join("moved.cpk")).unwrap();
    tool.start_check(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        !shows_text(&nodes, WARNING),
        "the read-only CPK moved away, the next check takes the badge off"
    );
    readonly_test_cpk(&temp);

    let mut elevated = Tool::with_running_probe(no_pes);
    elevated.elevated = true;
    let mut window = Headless::new();
    first_check(&mut elevated, &ctx, &mut window);
    let (_, nodes) = window.frame(Vec::new(), |ui| elevated.view(ui, &ctx));
    assert!(
        !shows_text(&nodes, WARNING),
        "an elevated app draws no elevation badge"
    );
}

#[test]
fn compile_list_findings_reports_a_refused_download_write() {
    let list = |ctx: &ToolContext| {
        let inputs = crate::cli::check_inputs(ctx).unwrap();
        crate::compile::list_findings(&inputs, false, ctx.paths().data_dir.as_deref())
    };
    let temp = sandbox("compile_list_download_refused");
    install_pes(temp.path());
    let ctx = tool_context(temp.path(), "");
    let (findings, refused) = list(&ctx);
    assert!(!refused, "an install_pes download accepts writes");

    readonly_test_cpk(&temp);
    let (after, refused) = list(&ctx);
    assert_eq!(after, findings, "the refusal adds no finding");
    assert!(refused, "the read-only CPK refuses the write probe");

    let renamed = tool_context(temp.path(), "[compiler]\ncpk_name = \"4cc_98_mine\"\n");
    let (_, refused) = list(&renamed);
    assert!(!refused, "the read-only CPK is not the one this run writes");
    readonly_cpk(&temp, "4cc_98_mine.cpk");
    let (_, refused) = list(&renamed);
    assert!(refused, "the run's own CPK under its set name");

    fs::remove_file(temp.path().join("PES/download/DpFileList.bin")).unwrap();
    assert_eq!(
        list(&ctx),
        (Vec::new(), false),
        "with the game's list missing, the run itself reports it"
    );
}

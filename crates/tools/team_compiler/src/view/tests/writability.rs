//! The Compile button's writability badge: the selected version's game running, and the
//! game's `download/` folder refusing writes without administrator rights (TC-GUI-16).

use std::fs;

use studio_core::RunningPes;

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

/// The probe reporting no game.
fn no_pes() -> Vec<RunningPes> {
    Vec::new()
}

/// The probe reporting PES 2021 running.
fn pes21_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes21,
        exe: None,
    }]
}

/// The probe reporting PES 2019 running.
fn pes19_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes19,
        exe: None,
    }]
}

/// The badge's node: the only `⚠` label the toolbar draws.
fn badge_node(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some(WARNING))
        .unwrap_or_else(|| panic!("no {WARNING:?} badge"))
}

// Assumes a user that is not root, as CI's runner and the remote mutation unit are: root
// opens a read-only file for writing.
/// `temp`'s `PES/download/4cc_99_test.cpk`, the run's own CPK, made read-only.
pub(super) fn readonly_test_cpk(temp: &ScratchFolder) {
    let old = temp.path().join("PES/download/4cc_99_test.cpk");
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
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        shows_text(&nodes, WARNING),
        "premise: PES 2021 running shows the badge"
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
    let temp = sandbox("compile_list_download_refused");
    install_pes(temp.path());
    let ctx = tool_context(temp.path(), "");
    let inputs = crate::cli::check_inputs(&ctx).unwrap();
    let data_dir = ctx.paths().data_dir.as_deref();

    let (findings, refused) = crate::compile::list_findings(&inputs, false, data_dir);
    assert!(!refused, "an install_pes download accepts writes");

    readonly_test_cpk(&temp);
    let (after, refused) = crate::compile::list_findings(&inputs, false, data_dir);
    assert_eq!(after, findings, "the refusal adds no finding");
    assert!(refused, "the read-only CPK refuses the write probe");
}

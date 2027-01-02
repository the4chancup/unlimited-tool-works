//! The two looks and their toggle: which one the count of exports gives and what a pick holds,
//! what the Files look shows and does through its boxes, and the log collapsed at the start when
//! it would hide some of the exports.

use std::fs;

use egui::accesskit::Node;
use pes_version::PesVersion;

use super::coverage::pick;
use super::referee::full_window;
use super::{
    Window, all, bad_note_export, button, centre, clean_old_export, click, draw, draw_empty,
    game_save, grid_row, labeled, minimal_old_export, open, painted, read_to_end, replace_save,
    rest, toggled, tooltip_shows, tree, upgrade_to_end, window_on,
};
use crate::cli::Coverage;

/// `open`'s window with no look picked.
fn open_unpicked(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    w.tool.look = None;
    w
}

/// The exports `w` holds read with a save that holds `/co/`; the nodes of the frame after.
fn read(w: &mut Window) -> Vec<Node> {
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(w);
    read_to_end(w);
    draw_empty(w);
    draw_empty(w)
}

/// Whether each of the toggle's names is drawn picked, Files first.
fn toggle(nodes: &[Node]) -> [bool; 2] {
    ["Files", "Grid"].map(|name| toggled(button(nodes, name)))
}

// EU-GUI-01
#[test]
fn one_export_is_shown_in_files_with_its_two_names_and_every_box_ready() {
    let mut w = open_unpicked("look_one");
    clean_old_export(&w, "co Spring");
    let nodes = read(&mut w);
    assert_eq!(toggle(&nodes), [true, false]);
    let shown = painted(&w);
    assert!(
        shown.iter().any(|text| text == "boots and gloves"),
        "the maps' legend"
    );
    for [left, right] in [
        ["Files", "Grid"],
        ["Old export", "Upgraded export"],
        ["old_exports/co Spring", "exports/co Full Spring"],
    ] {
        let [left, right] = [left, right].map(|text| centre(all(&nodes, text)[0]).x);
        assert!(left < right, "{left}, {right}");
    }
    assert!(!button(&nodes, "Upgrade").is_disabled());

    let map = w.tool.reads.maps()[0].clone();
    assert!(!map.old.is_empty() && !map.upgraded.is_empty(), "premise");
    for shown in map.old.iter().chain(&map.upgraded) {
        for place in &shown.cells {
            let row = grid_row(&w, "co Spring");
            let (_, cell) = export_grid::cell_places(row)
                .find(|(at, _)| at == place)
                .unwrap();
            assert_eq!(
                (cell.state, cell.outline),
                (super::CellState::FullOk, None),
                "{}",
                shown.text
            );
        }
        assert!(!all(&nodes, &shown.text).is_empty(), "{}", shown.text);
    }
}

// EU-GUI-03
#[test]
fn the_count_of_exports_picks_the_look_until_the_member_does() {
    let mut w = open_unpicked("look_count");
    let add = |w: &Window, number: u8| {
        minimal_old_export(w, &format!("co Midcup {number}"), "/co/");
    };
    for number in 1..=4 {
        add(&w, number);
    }
    assert_eq!(toggle(&draw_empty(&mut w)), [true, false], "four");
    let list_again = |w: &mut Window| {
        w.tool.exports = None;
        draw_empty(w)
    };
    add(&w, 5);
    let nodes = list_again(&mut w);
    assert_eq!(toggle(&nodes), [false, true], "five");

    let nodes = click(&mut w, button(&nodes, "Files"));
    assert_eq!(toggle(&nodes), [true, false], "picked");
    assert!(painted(&w).iter().any(|text| text == "Upgraded export"));
    add(&w, 6);
    let nodes = list_again(&mut w);
    assert_eq!(w.tool.listed().len(), 6, "premise");
    assert_eq!(toggle(&nodes), [true, false], "six, the pick kept");
    let nodes = click(&mut w, button(&nodes, "Grid"));
    assert_eq!(toggle(&nodes), [false, true]);
    assert!(!painted(&w).iter().any(|text| text == "Upgraded export"));
    read_to_end(&mut w);
}

#[test]
fn each_look_s_tooltip_says_what_it_is_for() {
    let mut w = open_unpicked("look_tooltips");
    for (name, tooltip) in [
        (
            "Files",
            "Each export's old files beside where they go: the look for a few exports",
        ),
        (
            "Grid",
            "One row of cells per export: the look for many exports",
        ),
    ] {
        let at = centre(button(&draw_empty(&mut w), name));
        assert!(tooltip_shows(&mut w, at, |text| text == tooltip), "{name}");
    }
}

// EU-GUI-03
#[test]
fn an_export_with_an_error_keeps_it_on_its_box_after_the_run() {
    let mut w = open_unpicked("look_error");
    bad_note_export(&w);
    clean_old_export(&w, "co Spring");
    let nodes = read(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert!(w.root.join("exports/co Full Spring").is_dir());
    // Each export's own, `co BadNote`'s first.
    let nodes = draw_empty(&mut w);
    let mut notes: Vec<_> = all(&nodes, "co Note.txt").into_iter().map(centre).collect();
    notes.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(notes.len(), 2, "premise");
    for (at, state) in notes.into_iter().zip(["Error", "Upgraded"]) {
        draw(&mut w, vec![egui::Event::PointerMoved(at)]);
        let nodes = settle(&mut w);
        labeled(&nodes, "/co/ file Note");
        assert!(!all(&nodes, state).is_empty(), "{state}");
        draw(&mut w, vec![egui::Event::PointerGone]);
        settle(&mut w);
    }
}

/// The nodes once the detail window's opening and closing delays are over.
fn settle(w: &mut Window) -> Vec<Node> {
    rest(w);
    draw_empty(w)
}

// EU-GUI-11
#[test]
fn a_box_opens_its_cell_s_window_and_a_click_pins_it() {
    let mut w = open_unpicked("look_box");
    clean_old_export(&w, "co Spring");
    let nodes = read(&mut w);
    let at = centre(all(&nodes, "Kit Configs/")[0]);
    draw(&mut w, vec![egui::Event::PointerMoved(at)]);
    let nodes = settle(&mut w);
    labeled(&nodes, "/co/ kit K1");
    let nodes = click(&mut w, all(&nodes, "Kit Configs/")[0]);
    window_on(&nodes, "/co/ kit K1");
    draw(&mut w, vec![egui::Event::PointerGone]);
    window_on(&settle(&mut w), "/co/ kit K1");
}

// EU-GUI-19
#[test]
fn a_referee_folder_is_one_box_on_each_side_naming_its_slots() {
    let mut w = full_window(
        "look_referees",
        &[
            ("Players/offside/boots.fmdl", b"boots"),
            ("Players/whistle/boots.fmdl", b"boots"),
        ],
    );
    w.tool.look = None;
    // Tall enough for every box: boxes out of view are not drawn, and the left-out ones
    // come last.
    w.window.screen.y = 1600.0;
    let nodes = draw_empty(&mut w);
    let nodes = click(&mut w, button(&nodes, "Files"));
    for folder in ["Players/arbiter", "Players/referee 6"] {
        let boxes = all(&nodes, folder);
        assert_eq!(boxes.len(), 2, "{folder}");
        assert!(centre(boxes[0]).x < centre(boxes[1]).x, "{folder}");
    }
    assert!(painted(&w).iter().any(|text| text == "slots 07, 12"));

    // A folder that the list does not name has one box, on the old side, and its line
    // goes to the one `Not carried`.
    let not_carried = all(&nodes, "Not carried");
    assert_eq!(not_carried.len(), 1);
    let map = w.tool.reads.maps()[0].clone();
    let out = map.upgraded.iter().position(|at| at.text == "Not carried");
    for folder in ["Players/offside", "Players/whistle"] {
        let boxes = all(&nodes, folder);
        assert_eq!(boxes.len(), 1, "{folder}");
        assert!(centre(boxes[0]).x < centre(not_carried[0]).x, "{folder}");
        let old = map.old.iter().position(|at| at.text == folder);
        let led_to: Vec<usize> = map
            .lines
            .iter()
            .filter(|line| Some(line.from) == old)
            .map(|line| line.to)
            .collect();
        assert_eq!(led_to, [out.expect("a `Not carried` box")], "{folder}");
    }
}

// EU-GUI-06
#[test]
fn a_pick_in_a_block_s_head_reads_the_export_as_that_type() {
    let mut w = open_unpicked("look_pick");
    clean_old_export(&w, "co Spring");
    read(&mut w);
    // A file that comes between the two reads: the block's boxes are the second read's.
    fs::write(w.root.join("old_exports/co Spring/Readme.txt"), b"x").unwrap();
    pick(&mut w, 0, "Midcup export");
    read_to_end(&mut w);
    assert_eq!(w.tool.picks.get("co Spring"), Some(&Coverage::Midcup));
    draw_empty(&mut w);
    let texts = painted(&w);
    for text in ["exports/co Midcup Spring", "Readme.txt"] {
        assert!(
            texts.iter().any(|painted| painted == text),
            "{text}: {texts:?}"
        );
    }
}

// EU-GUI-18
#[test]
fn a_block_s_button_acts_for_its_export() {
    let mut w = open_unpicked("look_move");
    w.tool.look = Some(super::Look::Files);
    let old_exports = w.root.join("old_exports");
    let [above, clicked] = ["co Full Autumn", "co Full Spring"].map(|name| {
        let player = old_exports.join(name).join("Players/05 - A");
        fs::create_dir_all(&player).unwrap();
        fs::write(player.join("settings.toml"), format!("# {name}")).unwrap();
        tree(&old_exports.join(name))
    });
    let nodes = read(&mut w);
    assert!(all(&nodes, "Old export").len() <= 1, "no message as a box");
    let mut buttons = all(&nodes, "Move to exports");
    assert_eq!(buttons.len(), 2, "premise: each block has the button");
    buttons.sort_by(|a, b| centre(a).y.total_cmp(&centre(b).y));
    click(&mut w, buttons[1]);
    assert_eq!(tree(&w.root.join("exports/co Full Spring")), clicked);
    assert!(!w.root.join("exports/co Full Autumn").exists());
    assert_eq!(tree(&old_exports.join("co Full Autumn")), above);
}

// A referee export needs no save, so it is read while the teams' exports are not.
// EU-GUI-22
#[test]
fn the_log_waits_open_until_every_export_has_been_read() {
    for (test, count, picked) in [
        ("look_log_waits_files", 1, super::Look::Files),
        ("look_log_waits_grid", 4, super::Look::Grid),
    ] {
        let mut w = open_unpicked(test);
        w.tool.look = Some(picked);
        w.window.screen.y = 500.0;
        for number in 1..=count {
            clean_old_export(&w, &format!("co Spring {number}"));
        }
        let refs = w.root.join("old_exports/refs 2026");
        fs::create_dir_all(&refs).unwrap();
        crate::test_support::complete_old(&refs);
        // Its row is a message once a save is picked, which leaves nothing to wait for.
        minimal_old_export(&w, "trg Spring", "/trg/");
        draw_empty(&mut w);
        read_to_end(&mut w);
        assert!(w.tool.reads.any_ready(), "premise: the referees' was read");
        for _ in 0..3 {
            draw_empty(&mut w);
        }
        assert!(w.tool.log_panel.is_expanded(), "{test}: teams unread");

        let save = game_save(&w.documents, PesVersion::Pes21, None);
        replace_save(&mut w, &save.display().to_string());
        read_to_end(&mut w);
        for _ in 0..3 {
            draw_empty(&mut w);
        }
        assert!(!w.tool.log_panel.is_expanded(), "{test}: every one read");
    }
}

// The log is drawn before the exports, so the frame that settles its start still has it open.
// EU-GUI-22
#[test]
fn the_log_starts_collapsed_when_open_it_would_hide_exports_in_either_look() {
    for (test, count, picked, open) in [
        ("look_log_few", 1, None, true),
        ("look_log_files", 30, Some(super::Look::Files), false),
        ("look_log_grid", 30, None, false),
    ] {
        let mut w = open_unpicked(test);
        w.tool.look = picked;
        for number in 0..count {
            let export = w.root.join(format!("old_exports/co Midcup {number}"));
            fs::create_dir_all(export).unwrap();
        }
        // Each folder holds no old export, so its row is a message, which counts as read.
        game_save(&w.documents, PesVersion::Pes21, None);
        draw_empty(&mut w);
        assert!(
            w.tool.log_panel.is_expanded(),
            "{test}: while they are read"
        );
        read_to_end(&mut w);
        draw_empty(&mut w);
        assert_eq!(w.tool.log_panel.is_expanded(), open, "{test}");

        // Once settled, only the member opens and closes it.
        w.tool.log_panel = studio_core::widgets::LogPanel::new(crate::messages::TOOL_ID);
        for _ in 0..5 {
            draw_empty(&mut w);
        }
        assert!(w.tool.log_panel.is_expanded(), "{test}: opened again");

        // The same, now that nothing else asks for a frame.
        assert!(!w.window.repaint_delay.is_zero(), "{test}: premise");
        w.tool.log_start_decided = false;
        draw_empty(&mut w);
        let asked = w.window.repaint_delay.is_zero();
        assert_eq!(asked, !open, "{test}: a frame that draws it collapsed");
    }
}

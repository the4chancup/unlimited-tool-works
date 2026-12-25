//! The menu of the Upgrade button's arrow: the two folders and Copy report.

use std::fs;

use egui::accesskit;
use export_grid::Open;
use pes_version::PesVersion;
use studio_core::{LogFilter, LogLine, Severity};

use super::detail::record_opens;
use super::{
    Window, button, centre, click, draw, draw_empty, open, released_run, tick_until_done,
    tooltip_shows,
};

/// The Upgrade button's arrow.
const ARROW: &str = "\u{23f7}";

/// Its tooltip.
const ARROW_TIP: &str = "Open a folder, or copy the report";

/// The menu's entries, from the top one down.
const ENTRIES: [&str; 3] = [
    "Open old_exports folder",
    "Open exports folder",
    "Copy report",
];

/// The arrow clicked: the nodes of the window with the menu open.
fn open_menu(w: &mut Window) -> Vec<accesskit::Node> {
    let nodes = draw_empty(w);
    click(w, button(&nodes, ARROW));
    // A popup's first pass only measures; the next frame holds its place.
    draw_empty(w)
}

/// `entry` clicked in the menu; the nodes of the frame after.
fn pick(w: &mut Window, entry: &str) -> Vec<accesskit::Node> {
    let nodes = open_menu(w);
    click(w, button(&nodes, entry))
}

/// Which of the menu's entries `nodes` hold.
fn shown(nodes: &[accesskit::Node]) -> Vec<&str> {
    let holds = |entry: &&str| nodes.iter().any(|node| node.label() == Some(*entry));
    ENTRIES.into_iter().filter(holds).collect()
}

/// The top and the bottom of the button labelled `label`.
fn edges(nodes: &[accesskit::Node], label: &str) -> (f64, f64) {
    let bounds = button(nodes, label).bounds().expect("a widget has bounds");
    (bounds.y0, bounds.y1)
}

// EU-GUI-20
#[test]
fn the_arrow_opens_its_menu_above_itself() {
    let mut w = open("more_menu", PesVersion::Pes21);
    let nodes = draw_empty(&mut w);
    assert!(shown(&nodes).is_empty(), "no menu before the click");
    let arrow = centre(button(&nodes, ARROW));
    assert!(tooltip_shows(&mut w, arrow, |text| text == ARROW_TIP));

    let nodes = open_menu(&mut w);
    assert_eq!(shown(&nodes), ENTRIES);
    let places = [ENTRIES[0], ENTRIES[1], ENTRIES[2], ARROW].map(|label| edges(&nodes, label));
    for pair in places.windows(2) {
        assert!(pair[0].1 <= pair[1].0, "one above the other: {places:?}");
    }
}

// EU-GUI-20
#[test]
fn the_arrow_is_disabled_while_an_upgrade_runs() {
    let mut w = open("more_menu_run", PesVersion::Pes21);
    let release = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    let arrow = button(&nodes, ARROW);
    assert!(arrow.is_disabled());
    // Before the click: after one, egui shows no tooltip until the pointer moves.
    assert!(tooltip_shows(&mut w, centre(arrow), |text| text == ARROW_TIP));
    assert!(shown(&open_menu(&mut w)).is_empty());
    release.send(()).expect("the run waits");
    tick_until_done(&mut w);
    assert_eq!(shown(&open_menu(&mut w)), ENTRIES, "once it has ended");
}

// EU-GUI-20
#[test]
fn each_folder_is_created_when_missing_and_opened() {
    let mut w = open("more_menu_folders", PesVersion::Pes21);
    w.settings.lock().unwrap().common.exports_folder_path = "cup exports".into();
    let opened = record_opens(&mut w);
    for (entry, name) in [(ENTRIES[0], "old_exports"), (ENTRIES[1], "cup exports")] {
        let folder = w.root.join(name);
        assert!(!folder.exists(), "premise: no {name}");
        let kept = folder.join("kept.txt");
        for time in ["missing", "there already"] {
            let nodes = pick(&mut w, entry);
            assert!(shown(&nodes).is_empty(), "{entry}: the menu closed");
            let asked = std::mem::take(&mut *opened.lock().unwrap());
            assert_eq!(asked, [Open::Folder(folder.clone())], "{name} {time}");
            assert!(folder.is_dir(), "{name} {time}");
            assert_eq!(kept.exists(), time == "there already");
            fs::write(&kept, "kept").unwrap();
        }
    }
    let listed = w.tool.exports.as_ref().expect("the window listed them");
    assert!(
        listed.as_ref().is_ok_and(Vec::is_empty),
        "the new old_exports was listed: {listed:?}"
    );
    assert!(w.tool.lines.is_empty(), "nothing to say in the log");
}

// EU-GUI-20
#[test]
fn a_folder_that_cannot_be_created_is_a_line_in_the_log_and_opens_nothing() {
    let mut w = open("more_menu_refused", PesVersion::Pes21);
    fs::write(w.root.join("blocker"), "a file").unwrap();
    let folder = w.root.join("blocker/exports");
    w.settings.lock().unwrap().common.exports_folder_path = folder.clone();
    let opened = record_opens(&mut w);
    pick(&mut w, ENTRIES[1]);
    let reason = fs::create_dir_all(&folder).unwrap_err();
    let lines: Vec<String> = w.tool.lines.iter().map(LogLine::text).collect();
    let expected = format!(
        "Error - cannot create the folder {}: {reason}",
        folder.display()
    );
    assert_eq!(lines, [expected]);
    assert!(opened.lock().unwrap().is_empty());
}

// EU-GUI-20
#[test]
fn copy_report_copies_every_line_whatever_the_filter_hides() {
    let mut w = open("more_menu_report", PesVersion::Pes21);
    draw_empty(&mut w);
    w.tool.lines = vec![
        LogLine::plain(Severity::Warning, "a line of the read's"),
        LogLine::plain(Severity::Error, "a line of the run's"),
    ];
    w.tool.read_len = 1;
    w.tool.log_panel.show_only(LogFilter::Errors);
    let nodes = pick(&mut w, ENTRIES[2]);
    assert_eq!(
        w.window.copied.as_deref(),
        Some("Warning - a line of the read's\nError - a line of the run's")
    );
    assert!(shown(&nodes).is_empty(), "the menu closed");
}

// A pointer's click closes a menu by itself; an entry picked with the keyboard closes it alone.
// EU-GUI-20
#[test]
fn an_entry_picked_with_the_keyboard_closes_the_menu() {
    let mut w = open("more_menu_keyboard", PesVersion::Pes21);
    let _opened = record_opens(&mut w);
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for (downs, entry) in (1..).zip(ENTRIES) {
        assert_eq!(shown(&open_menu(&mut w)), ENTRIES, "premise: open");
        for _ in 0..downs {
            draw(&mut w, vec![key(egui::Key::ArrowDown)]);
        }
        draw(&mut w, vec![key(egui::Key::Enter)]);
        assert!(shown(&draw_empty(&mut w)).is_empty(), "{entry}");
    }
    assert!(w.window.copied.is_some(), "the last one was Copy report");
}

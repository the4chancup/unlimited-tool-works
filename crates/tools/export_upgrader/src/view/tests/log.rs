//! The log's tests: the read's findings as lines that act for their cells —
//! a hover opens the cell's detail window, a click on a Warning or Error
//! line outlines the cell and pins the window — and the label's Copy
//! messages.

use std::fs;
use std::path::Path;

use egui::accesskit;
use pes_version::PesVersion;

use super::{
    Window, bad_note_export, bad_note_window, button, centre, click_cell, copy_dir, draw,
    draw_empty, fixture_export, game_save, grid_row, labeled, minimal_old_export, old_export, open,
    press, read_directly, read_to_end, reads, release, released_run, replace_save, rest,
    tick_until_done, wear, window_on,
};
use crate::test_support::complete_old_with_a_face;

/// A node's bounds as an `egui::Rect`, when it has them.
fn node_rect(node: &accesskit::Node) -> Option<egui::Rect> {
    node.bounds().map(|bounds| {
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    })
}

/// Where a click on the drawn log line lands: the centre of the `rest` text
/// drawn on `code`'s row — a line is drawn as its head's label, its code's
/// link, then the rest's label, the nodes of one line sharing a row's height.
fn line_pos(nodes: &[accesskit::Node], code: &str, rest: &str) -> egui::Pos2 {
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Link && node.label() == Some(code))
        .filter_map(node_rect)
        .find_map(|link_rect| {
            nodes
                .iter()
                .filter(|node| node.value().is_some_and(|text| text.starts_with(rest)))
                .filter_map(node_rect)
                .find(|rect| (link_rect.center().y - rect.center().y).abs() < 4.0)
                .map(|rect| rect.center())
        })
        .unwrap_or_else(|| panic!("no log line of {code} goes on {rest:?}"))
}

/// Where a click on the drawn log line with `head` lands: a line with no
/// code is drawn as its head's label then its text's.
fn head_pos(nodes: &[accesskit::Node], head: &str) -> egui::Pos2 {
    centre(
        nodes
            .iter()
            .find(|node| node.value() == Some(head))
            .unwrap_or_else(|| panic!("no log line headed {head:?}")),
    )
}

/// A click at `at`; the nodes of the frame after the release.
fn click_at(w: &mut Window, at: egui::Pos2) -> Vec<accesskit::Node> {
    draw(w, press(at));
    draw(w, release(at));
    draw_empty(w)
}

/// Whether some widget reads `text`.
fn shows(nodes: &[accesskit::Node], text: &str) -> bool {
    nodes.iter().any(|node| reads(node, text))
}

/// The rectangles the last frame stroked in the selection colour, 2 points
/// wide: the outline a line's click draws.
fn outlines(w: &Window) -> Vec<egui::Rect> {
    let colour = w.window.ctx.global_style().visuals.selection.stroke.color;
    w.window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.stroke.color == colour && rect.stroke.width == 2.0 => {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect()
}

/// The rectangle of the painted grid cell reading `text`.
fn cell_rect(nodes: &[accesskit::Node], text: &str) -> egui::Rect {
    let found: Vec<egui::Rect> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some(text))
        .filter_map(node_rect)
        .collect();
    assert_eq!(found.len(), 1, "one cell reads {text:?}");
    found[0]
}

/// `co Spring` with a stray file in slot 5's face folder and `Other/readme.txt`,
/// its save discovered and its read done.
fn stray_window(test: &str) -> Window {
    let mut w = open(test, PesVersion::Pes21);
    old_export(&w, "co Spring");
    fs::write(
        w.root.join("old_exports/co Spring/Faces/XXX05 - A/old.bak"),
        b"bak",
    )
    .unwrap();
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    w
}

// The read's findings are the log's lines, in the grid's order.
#[test]
fn the_read_s_findings_are_log_lines_in_the_grid_s_order() {
    let w = stray_window("log_read_lines_order");
    let texts: Vec<String> = w.tool.lines.iter().map(|line| line.text()).collect();
    let face = texts
        .iter()
        .position(|text| {
            text.starts_with("Warning - /co/ - leftover_dropped at Faces/XXX05 - A/old.bak")
        })
        .expect("the face folder's leftover is a log line");
    let other = texts
        .iter()
        .position(|text| text.starts_with("Warning - /co/ - leftover_dropped at Other/readme.txt"))
        .expect("the Other folder's leftover is a log line");
    assert!(
        face < other,
        "the face cell's line stands before the left-out cell's:\n{}",
        texts.join("\n")
    );
}

// A log line acts for its cell: a hover opens the cell's window, a click
// outlines the cell and pins its window.
#[test]
fn a_line_s_hover_opens_its_cell_s_window_and_a_click_outlines_and_pins_it() {
    let mut w = stray_window("log_line_cell");
    let nodes = draw_empty(&mut w);
    assert!(
        !shows(&nodes, "Open the old folder"),
        "premise: no window open"
    );
    let at = line_pos(&nodes, "leftover_dropped", " at Faces/XXX05 - A/old.bak");

    draw(&mut w, vec![egui::Event::PointerMoved(at)]);
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    labeled(&nodes, "/co/ face 05");
    assert!(outlines(&w).is_empty(), "a hover outlines nothing");

    let nodes = click_at(&mut w, at);
    labeled(&nodes, "/co/ face 05");
    button(&nodes, "📌");
    assert_eq!(outlines(&w), [cell_rect(&nodes, "05")]);

    // The pin holds once the pointer leaves the line.
    draw(
        &mut w,
        vec![egui::Event::PointerMoved(egui::pos2(640.0, 300.0))],
    );
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    labeled(&nodes, "/co/ face 05");
}

// An Error line's click outlines its cell and pins its window; an Info line
// opens its cell's window on a hover and takes no click.
// EU-GUI-11
#[test]
fn an_error_line_s_click_outlines_the_note_cell_and_an_info_line_takes_no_click() {
    let mut w = bad_note_window("log_error_line");
    let nodes = draw_empty(&mut w);
    let error = line_pos(&nodes, "unmigrated_content", " at co Note.txt");
    let info = line_pos(&nodes, "coverage_tag_chosen", " (");

    // Resting on the Info line opens its cell's window, the label's.
    draw(&mut w, vec![egui::Event::PointerMoved(info)]);
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    labeled(&nodes, "old_exports/co BadNote");

    let nodes = click_at(&mut w, error);
    labeled(&nodes, "/co/ file Note");
    button(&nodes, "📌");
    assert_eq!(outlines(&w), [cell_rect(&nodes, "Note")]);

    // The Info line takes no click: the pin and the outline stay on the Note.
    let nodes = click_at(&mut w, info);
    labeled(&nodes, "/co/ file Note");
    assert_eq!(
        outlines(&w),
        [cell_rect(&nodes, "Note")],
        "the Info line moved nothing"
    );
}

// A boots folder two players wear is one line, acting for the first wearer.
#[test]
fn a_folder_two_players_wear_is_one_log_line_for_the_first_wearer() {
    let mut w = open("log_shared_worn", PesVersion::Pes21);
    fixture_export(
        &w,
        "co Spring",
        &[
            ("Boots/k0431/boots.fmdl", b"boots"),
            ("Boots/k0431/old.bak", b"bak"),
        ],
    );
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    wear(&save, &[(71403, 431, 0), (71404, 431, 0)]);
    draw_empty(&mut w);
    read_to_end(&mut w);

    // The premise: one worn folder, worn by slots 03 and 04.
    let read = read_directly(&w, "co Spring", &save);
    assert_eq!(
        read.worn
            .iter()
            .map(|folder| folder.wearers.clone())
            .collect::<Vec<_>>(),
        [vec![3, 4]],
        "one worn folder, worn by slots 03 and 04"
    );

    let texts: Vec<String> = w.tool.lines.iter().map(|line| line.text()).collect();
    let shared = texts
        .iter()
        .filter(|text| text.contains("leftover_dropped at Boots/k0431"))
        .count();
    assert_eq!(
        shared,
        1,
        "the shared folder's finding is one line:\n{}",
        texts.join("\n")
    );

    // Its click outlines the first wearer's cell and pins its window.
    let nodes = draw_empty(&mut w);
    let at = line_pos(&nodes, "leftover_dropped", " at Boots/k0431");
    let nodes = click_at(&mut w, at);
    labeled(&nodes, "/co/ boots 03");
    let wearers: Vec<egui::Rect> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some("0431"))
        .filter_map(node_rect)
        .collect();
    assert_eq!(wearers.len(), 2, "both wearers' cells read 0431");
    let first = wearers
        .iter()
        .min_by(|a, b| a.min.x.total_cmp(&b.min.x))
        .expect("two wearer cells");
    assert_eq!(outlines(&w), [*first], "the first wearer's cell");
}

// An export that cannot be read is one `Error - ` line for its label.
#[test]
fn an_export_that_cannot_be_read_is_an_error_line_for_its_label() {
    let mut w = open("log_refused", PesVersion::Pes21);
    old_export(&w, "co Spring");
    minimal_old_export(&w, "trg Spring", "/trg/");
    // A save field naming a file that is no save: every team export is
    // refused, one Error line each.
    let not_a_save = w.root.join("not-a-save.txt");
    fs::write(&not_a_save, b"not a save").unwrap();
    replace_save(&mut w, &not_a_save.display().to_string());
    read_to_end(&mut w);

    let heads = [
        ("Error - /co/ - ", "old_exports/co Spring"),
        ("Error - /trg/ - ", "old_exports/trg Spring"),
    ];
    for (head, _) in heads {
        let refused: Vec<_> = w
            .tool
            .lines
            .iter()
            .filter(|line| line.head == head)
            .collect();
        assert_eq!(
            refused.len(),
            1,
            "one line headed {head:?}: {:?}",
            w.tool.lines
        );
        assert!(
            refused[0].body.contains("not-a-save.txt"),
            "it names the save it could not read: {:?}",
            refused[0].body
        );
    }
    let nodes = draw_empty(&mut w);
    assert!(
        !shows(&nodes, "Open the old folder"),
        "premise: no window open"
    );
    // Resting on each line opens its own export's label window.
    for (head, from) in heads {
        let at = head_pos(&draw_empty(&mut w), head);
        draw(&mut w, vec![egui::Event::PointerMoved(at)]);
        rest(&mut w);
        labeled(&draw_empty(&mut w), from);
    }
}

/// A window whose read left `co Spring` with a Warning, its save discovered
/// and its read done; the read's line texts.
fn warned_window(test: &str) -> (Window, Vec<String>) {
    let w = stray_window(test);
    let texts = w.tool.lines.iter().map(|line| line.text()).collect();
    (w, texts)
}

// A run keeps the read's lines ahead of its own; a second run drops the
// first's.
#[test]
fn a_run_keeps_the_read_s_lines_ahead_of_its_own() {
    let (mut w, read_texts) = warned_window("log_run_keeps_read");
    let release = released_run(&mut w);
    draw_empty(&mut w);
    assert_eq!(
        w.tool
            .lines
            .iter()
            .map(|line| line.text())
            .take(read_texts.len())
            .collect::<Vec<_>>(),
        read_texts,
        "during the run the read's lines still stand first"
    );
    release.send(()).unwrap();
    tick_until_done(&mut w);
    let after: Vec<String> = w.tool.lines.iter().map(|line| line.text()).collect();
    assert_eq!(
        after[..read_texts.len()],
        read_texts[..],
        "after the run the read's lines still stand first"
    );
    assert!(after.len() > read_texts.len(), "the run's lines follow");
    let run_lines = after[read_texts.len()..].to_vec();

    let release = released_run(&mut w);
    release.send(()).unwrap();
    tick_until_done(&mut w);
    let again: Vec<String> = w.tool.lines.iter().map(|line| line.text()).collect();
    assert_eq!(
        again[..read_texts.len()],
        read_texts[..],
        "the second run keeps the read's lines"
    );
    assert_eq!(
        again[read_texts.len()..],
        run_lines[..],
        "the second run drops the first run's lines"
    );
}

// A new read after a run replaces the read's lines at the head, its lines
// acting for its own cells, and keeps the run's lines after them; the next
// run drops the first run's.
#[test]
fn a_new_read_replaces_the_read_s_lines_and_keeps_the_run_s() {
    let (mut w, read_texts) = warned_window("log_reread_keeps_run");
    let release = released_run(&mut w);
    release.send(()).unwrap();
    tick_until_done(&mut w);
    let run_texts: Vec<String> = w
        .tool
        .lines
        .iter()
        .map(|line| line.text())
        .skip(read_texts.len())
        .collect();
    assert!(!run_texts.is_empty(), "the run left lines");

    let not_a_save = w.root.join("not-a-save.txt");
    fs::write(&not_a_save, b"not a save").unwrap();
    replace_save(&mut w, &not_a_save.display().to_string());
    read_to_end(&mut w);

    // The new read is one refused line, in the old read's place.
    let texts: Vec<String> = w.tool.lines.iter().map(|line| line.text()).collect();
    assert!(
        texts[0].starts_with("Error - /co/ - ") && texts.len() == run_texts.len() + 1,
        "the new read's one line replaces the old read's {} lines:\n{}",
        read_texts.len(),
        texts.join("\n")
    );
    assert_eq!(
        texts[1..],
        run_texts[..],
        "the run's lines still stand after the new read's"
    );

    // The new line acts for its own cell, the label's.
    let at = head_pos(&draw_empty(&mut w), "Error - /co/ - ");
    draw(&mut w, vec![egui::Event::PointerMoved(at)]);
    rest(&mut w);
    labeled(&draw_empty(&mut w), "old_exports/co Spring");

    // The next run keeps the new read's line alone ahead of its own.
    let release = released_run(&mut w);
    draw_empty(&mut w);
    assert_eq!(
        w.tool
            .lines
            .iter()
            .map(|line| line.text())
            .collect::<Vec<_>>(),
        texts[..1],
        "the next run drops the first run's lines"
    );
    release.send(()).unwrap();
    tick_until_done(&mut w);
}

// The label's Copy messages puts the export's lines on the clipboard; a
// clean export's label window has none to offer.
// EU-GUI-11
#[test]
fn copy_messages_puts_the_export_s_lines_on_the_clipboard() {
    let mut w = open("log_copy", PesVersion::Pes21);
    // `co BadNote`, and `trg Spring`, which the save does not hold: its
    // refused line is another export's.
    bad_note_export(&w);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let row = grid_row(&w, "co BadNote");
    assert!(
        !row.log_lines.is_empty(),
        "premise: the Error export's log_lines are filled"
    );
    let nodes = click_cell(&mut w, "/co/");
    window_on(&nodes, "/co/");
    let copy = button(&nodes, "Copy messages");
    // The pointer moved onto the button first, off the pinning click's spot:
    // while it rests there the window lets the pointer through, and a press
    // lands only on a widget a drawn frame already showed as taking it.
    draw(&mut w, vec![egui::Event::PointerMoved(centre(copy))]);
    click_at(&mut w, centre(copy));
    let copied = w.window.copied.clone().expect("Copy messages copied");
    // The export's lines as the log shows them, in its order, and no other
    // export's (`trg Spring`'s refused line among them).
    let own: Vec<String> = w
        .tool
        .lines
        .iter()
        .filter(|line| line.head.ends_with(" - /co/ - "))
        .map(|line| line.text())
        .collect();
    assert!(
        own.iter()
            .any(|text| text.contains("unmigrated_content") && text.ends_with(": export skipped")),
        "the Note's Error, one of the export's lines, says what the run's own will: {own:?}"
    );
    assert_eq!(copied, own.join("\n"), "the export's log lines");

    // A clean export's label window offers no Copy messages: `co Spring`'s
    // fixture minus its leftovers and its note's kit colours reads with an
    // Info alone, so its `log_lines` stay empty.
    let mut w = open("log_copy_clean", PesVersion::Pes21);
    let clean = w.root.join("old_exports/co Clean");
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring"),
        &clean,
    );
    fs::remove_dir_all(clean.join("Other")).unwrap();
    fs::write(clean.join("co Note.txt"), "Team: /co/\r\n").unwrap();
    complete_old_with_a_face(&clean);
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let row = grid_row(&w, "co Clean");
    assert!(
        row.log_lines.is_empty(),
        "premise: the clean export's log_lines are empty: {:?}",
        row.log_lines
    );
    let nodes = click_cell(&mut w, "/co/");
    window_on(&nodes, "/co/");
    assert!(
        !shows(&nodes, "Copy messages"),
        "a clean export's label window has none"
    );
}

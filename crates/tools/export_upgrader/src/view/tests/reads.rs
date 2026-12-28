//! When the exports are read again, what the rows show meanwhile, and the exports a read
//! leaves as one message.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use egui::accesskit;
use export_grid::{CellState, Outline, RowBody, Tone};
use pes_version::PesVersion;
use studio_core::{LogFilter, StudioTool};

use super::{
    Window, button, draw, draw_empty, fills_over, game_save, grid_row, minimal_old_export,
    old_export, open, read_to_end, read_with_a_save, replace_save, tick, wait_until,
};
use crate::view::Look;

#[test]
fn an_export_that_cannot_be_read_is_one_message_line() {
    let mut w = open("view_read_unreadable", PesVersion::Pes21);
    // A folder holding no old export, a team the save does not hold, and a
    // clean export: the first two are one message line each.
    fs::create_dir_all(w.root.join("old_exports/readme only")).unwrap();
    fs::write(w.root.join("old_exports/readme only/readme.md"), b"x").unwrap();
    minimal_old_export(&w, "trg Spring", "/trg/");
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let expected = crate::messages::catalog()
        .iter()
        .find(|row| row.code == "no_old_export")
        .expect("the catalog holds no_old_export")
        .when
        .replace('`', "");
    let no_export = grid_row(&w, "readme only");
    let export_grid::RowBody::Messages(messages) = &no_export.body else {
        panic!(
            "an unreadable export is one message line: {:?}",
            no_export.body
        )
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(
        &message.text, &expected,
        "the catalog's `when`, backticks removed"
    );
    assert_eq!(message.tone, Tone::Error);
    assert!(message.buttons.is_empty());
    assert_eq!(no_export.label.outline, Some(Outline::Error));
    assert!(!no_export.off, "stopped, and not drawn as left out");

    let refused = grid_row(&w, "trg Spring");
    let export_grid::RowBody::Messages(messages) = &refused.body else {
        panic!("a refused export is one message line: {:?}", refused.body)
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(message.tone, Tone::Error);
    assert_eq!(message.text, "The save holds no team named /trg/");
    assert_eq!(refused.label.outline, Some(Outline::Error));
    assert!(!refused.off, "refused, and not drawn as left out");

    let clean = grid_row(&w, "co Spring");
    assert!(
        matches!(clean.body, RowBody::Lines(_)),
        "the clean export is lines"
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the clean export is ready"
    );

    // A Save text that names no save: every team export's read refuses with
    // the load's error, and nothing is ready.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    read_to_end(&mut w);
    let clean = grid_row(&w, "co Spring");
    let export_grid::RowBody::Messages(messages) = &clean.body else {
        panic!(
            "a save that fails to load leaves a message row: {:?}",
            clean.body
        )
    };
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert!(
        message.text.contains("cannot read the savefile"),
        "the row holds the save's load error: {}",
        message.text
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "no export is ready"
    );
}

#[test]
fn with_no_save_a_team_export_is_not_read() {
    let mut w = open("view_read_no_save", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // A referee export, completed: `refs.txt` and a referee folder, read
    // with no save.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    crate::test_support::complete_old_with_a_face(&refs);
    draw_empty(&mut w);
    read_to_end(&mut w);

    assert_eq!(w.tool.reads.ready(), [false, true]);
    let team = grid_row(&w, "co Spring");
    assert_eq!(team.label.state, CellState::Unchecked);
    assert!(
        matches!(&team.body, RowBody::Lines(lines) if lines.is_empty()),
        "a team export with no save is its label alone: {:?}",
        team.body
    );
    let referee = grid_row(&w, "refs 2026");
    assert_eq!(
        referee.label.state,
        CellState::FullOk,
        "the referee export is read with no save"
    );
    assert!(!referee.off, "read, and not drawn as left out");
    // A refused read's label is `FullOk` too: the read went through.
    assert!(
        matches!(referee.body, RowBody::Lines(_)) && referee.label.outline != Some(Outline::Error),
        "the referee export's read was not refused: {:?} {:?}",
        referee.label.outline,
        referee.body
    );
    let nodes = draw_empty(&mut w);
    assert!(
        button(&nodes, "Upgrade").is_disabled(),
        "the team export is unread and the Save field empty"
    );
}

// EU-GUI-16
#[test]
fn another_exports_folder_reads_the_exports_again() {
    let mut w = open("view_exports_folder_changed", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let to = |w: &Window| grid_row(w, "co Spring").label.to.clone();
    assert_eq!(to(&w).as_deref(), Some("exports/co Full Spring"));

    w.settings.lock().unwrap().common.exports_folder_path = PathBuf::from("cup exports");
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(to(&w).as_deref(), Some("cup exports/co Full Spring"));
    draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "one read of one change");
}

#[test]
fn an_edit_while_a_read_runs_reads_again() {
    let mut w = open("view_read_again", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // The first frame starts a read with the empty Save text, and no tick
    // polls it below: each later start finds it running.
    draw_empty(&mut w);
    // A save path that does not exist: a start that only asks to run again.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    // With no tick between, the field takes a real save's path: the read
    // asked to run again once the running one ends is this text's.
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    read_to_end(&mut w);

    let row = grid_row(&w, "co Spring");
    let RowBody::Lines(lines) = &row.body else {
        panic!(
            "the second read's row is lines, not the first's message: {:?}",
            row.body
        )
    };
    assert_eq!(lines[0].name, Some("Face"));
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "the second read left the export ready"
    );
}

#[test]
fn a_read_that_another_follows_leaves_the_rows_as_they_were() {
    let mut w = open("view_read_superseded", PesVersion::Pes21);
    old_export(&w, "co Spring");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let before = grid_row(&w, "co Spring").clone();

    // This read's row says that the save cannot be read.
    replace_save(&mut w, "C:/saves/NOPE00000000");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    wait_until("the first read did not end", || {
        w.tool.reads.ended_unpolled()
    });
    tick(&mut w);
    assert!(w.tool.reads.is_running(), "premise: the other has started");
    assert_eq!(*grid_row(&w, "co Spring"), before);
}

#[test]
fn while_a_read_runs_the_grid_paints_reading() {
    let mut w = open("view_read_checking", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    // The fills are read the way `export_grid`'s own tests read them: the
    // Checking state's is the strong text colour, the read's `FullOk` the
    // palette's.
    let visuals = w.window.ctx.style_of(egui::Theme::Dark).visuals.clone();
    let checking = visuals.strong_text_color();
    let full_ok = studio_core::theme::palette(&visuals).grid_full_ok;
    let label = |nodes: &[accesskit::Node]| {
        nodes
            .iter()
            .find(|node| node.value() == Some("/co/") || node.label() == Some("/co/"))
            .expect("the row's label")
            .bounds()
            .expect("a widget has bounds")
    };
    let nodes = draw_empty(&mut w);
    assert!(
        fills_over(&w.window.shapes, label(&nodes), checking),
        "the label paints the Checking fill while the read runs"
    );
    // A new window's first frames ask for an immediate repaint of their own;
    // past them the read's ask is the only one left.
    for _ in 0..3 {
        draw_empty(&mut w);
    }
    assert_eq!(
        w.window.repaint_delay,
        Duration::from_millis(100),
        "a frame is asked for to look at the read again"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        w.window.repaint_delay,
        Duration::MAX,
        "an idle frame asks for no repaint"
    );
    let bounds = label(&nodes);
    assert!(
        !fills_over(&w.window.shapes, bounds, checking),
        "after the read the label is not Checking"
    );
    assert!(
        fills_over(&w.window.shapes, bounds, full_ok),
        "the label paints its read's FullOk fill"
    );
}

/// How many of the last frame's texts holding `text` are painted in view, not clipped away.
fn in_view(w: &Window, text: &str) -> usize {
    let shapes = w.window.shapes.iter();
    let shown = shapes.filter(|clipped| match &clipped.shape {
        egui::Shape::Text(shape) => {
            shape.galley.text().contains(text)
                && clipped.clip_rect.intersects(shape.visual_bounding_rect())
        }
        _ => false,
    });
    shown.count()
}

/// Draws as the program's window does with no input: a frame, which ticks the tool first, then
/// each one asked for at once.
fn draw_while_asked(w: &mut Window) {
    for _ in 0..20 {
        w.window.frame(Vec::new(), |ui| {
            w.tool.tick(&w.ctx);
            w.tool.view(ui, &w.ctx)
        });
        if w.window.repaint_delay > Duration::ZERO {
            return;
        }
    }
    panic!("the window at rest asks for frames without end");
}

// egui brings a scroll position back inside a content that became shorter only once it has drawn
// it, so the read's frame alone leaves both the list and the log blank.
#[test]
fn a_shorter_read_is_drawn_with_the_list_and_the_log_scrolled_to_their_end() {
    let mut w = open("view_read_shorter", PesVersion::Pes21);
    let window = w.window.ctx.clone();
    w.ctx
        .set_wake(move |delay| window.request_repaint_after(delay));
    w.window.screen.y = 500.0;
    w.tool.look = Some(Look::Files);
    // Enough for one line of each to overflow the log as well: a scroll bar that goes away
    // asks for a frame by itself.
    for number in 10..34 {
        minimal_old_export(&w, &format!("co Spring {number}"), "/co/");
    }
    read_with_a_save(&mut w);
    draw_while_asked(&mut w);
    // The first read collapsed it, since the list does not fit the window.
    w.tool.log_panel.show_only(LogFilter::All);
    draw_while_asked(&mut w);
    let list = egui::pos2(300.0, 120.0);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -100_000.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    };
    draw(&mut w, vec![egui::Event::PointerMoved(list), wheel]);
    for _ in 0..20 {
        w.window.time += 0.1;
        draw_empty(&mut w);
    }
    draw(&mut w, vec![egui::Event::PointerGone]);
    draw_while_asked(&mut w);

    // Every export is now one line in the list and one in the log.
    w.tool.set_save(Some("C:/saves/NOPE00000000".to_owned()));
    draw_empty(&mut w);
    wait_until("the read did not end", || w.tool.reads.ended_unpolled());
    draw_while_asked(&mut w);
    assert!(!w.tool.reads.is_running(), "premise: its rows are taken");
    assert!(in_view(&w, "Error - ") > 0, "the log's lines");
    assert!(in_view(&w, "old_exports/co Spring") > 0, "the list's rows");
}

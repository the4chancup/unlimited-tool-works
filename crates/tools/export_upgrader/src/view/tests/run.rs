//! The run's own checks: an Upgrade click the argument parser refuses
//! still reaches the log, a referee export is upgraded without the save its
//! team exports take, and after a cancel the grid, the strip's line and
//! Switch to the Compiler show what the run wrote before it stopped.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::accesskit;
use pes_version::PesVersion;
use studio_core::{ActionEffect, HelpTarget, NoticeKind, PipelineEvent, Severity, ShellRequest};

use super::detail;
use super::outcome::{colours, label_rects};
use super::refused::{OPEN, message};
use super::strip::strip_parts;
use super::{
    Window, assert_upgrade_tip, at_export, bad_note_export, button, centre, clean_old_export,
    click, click_cell, copy_dir, draw, draw_empty, fills_over, game_save, grid_row,
    minimal_old_export, not_written, old_export, open, painted, press, read_to_end,
    read_with_a_save, release, released_run, replace_save, rest, save_field, scripted_run,
    strokes_over, tick, tick_until_done, toggled, tree, upgrade_to_end, wear, widget_bounds,
    written, written_alone,
};
use crate::messages::INPUT;
use crate::test_support::complete_old_with_a_face;

// EU-GUI-01
#[test]
fn an_upgrade_the_parser_refuses_is_an_error_line_in_the_log() {
    let mut w = open("run_parse_error", PesVersion::Pes21);
    // A referee export reads no save, so it stays ready whatever the Save
    // field holds and the member can click Upgrade.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    complete_old_with_a_face(&refs);
    draw_empty(&mut w);
    // `--savefile` followed by another flag: the parse fails before the
    // run starts, and the member reads why in the log.
    replace_save(&mut w, "--loose");
    read_to_end(&mut w);
    // The team export is the one whose command takes the field's text. Listed
    // when the read began, it would have a message for a row, and no command.
    clean_old_export(&w, "co Spring");
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(
        !upgrade.is_disabled(),
        "premise: the referee export is ready"
    );
    click(&mut w, upgrade);
    assert!(w.tool.run.is_none(), "the refused parse starts no run");
    // The log paints a line's head and its body apart.
    let texts = painted(&w);
    assert!(
        texts.iter().any(|text| text == "Error - ")
            && texts.iter().any(|text| text.contains("'--savefile")),
        "the log paints the parse error: {texts:?}"
    );
}

/// A clean referee export at `old_exports/<name>`, its `refs.txt` holding a
/// number as `1`, which the upgraded `players.txt` writes as `01`.
fn referee_export(w: &Window, name: &str) {
    let folder = w.root.join("old_exports").join(name);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("refs.txt"), b"1 arbiter\n").unwrap();
    complete_old_with_a_face(&folder);
}

/// The window's old exports read to the end, then Upgrade clicked and its
/// run ticked to the end.
fn read_and_upgrade(w: &mut Window) {
    draw_empty(w);
    read_to_end(w);
    let nodes = draw_empty(w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "Upgrade is enabled"
    );
    upgrade_to_end(w, &nodes);
}

/// Asserts that the one row labelled `label` is painted in `colour`.
fn assert_row(w: &mut Window, label: &str, colour: egui::Color32) {
    let nodes = draw_empty(w);
    let labels = label_rects(&nodes, label);
    assert_eq!(labels.len(), 1, "the {label} row");
    assert!(
        fills_over(&w.window.shapes, labels[0], colour),
        "the {label} row's outcome"
    );
}

/// The run's lines in the log, those after the read's.
fn run_lines(w: &Window) -> Vec<String> {
    let lines = w.tool.lines[w.tool.read_len..].iter();
    lines.map(|line| line.text()).collect()
}

/// Asserts that the run's end published the notice `text`, and no other.
fn assert_notice(w: &Window, text: &str) {
    match w.requests.try_recv() {
        Ok(ShellRequest::Notify(notice)) => assert_eq!(notice.text, text),
        other => panic!("the run's end sends a notice, not {other:?}"),
    }
    assert_eq!(w.requests.try_recv().ok(), None, "one notice alone");
}

// EU-GUI-07
#[test]
fn a_referee_export_alone_is_upgraded_with_no_save() {
    let mut w = open("run_refs_alone", PesVersion::Pes21);
    referee_export(&w, "refs 2026");
    let alone = written_alone(&w, "refs 2026", None, None);
    read_and_upgrade(&mut w);

    assert_eq!(w.tool.save_text, "", "premise: no save found");
    let out = tree(&w.root.join("exports"));
    assert_eq!(out, alone, "{:?}", w.tool.lines);
    let players = (
        "refs 2026 upgraded/players.txt".to_owned(),
        b"01 arbiter\n".to_vec(),
    );
    assert!(out.contains(&players), "players.txt from refs.txt: {out:?}");
    assert_notice(&w, "Upgraded 1 export");
}

// EU-GUI-07
#[test]
fn a_team_and_a_referee_export_are_each_written_as_alone() {
    // The second name sorts after the referees', so a referee export's command
    // is the run's first; its Note names `/co/`.
    for (test, team, label) in [
        ("run_team_and_refs", "co Spring", "/co/"),
        ("run_refs_and_team", "spring co", "/spring/"),
    ] {
        let mut w = open(test, PesVersion::Pes21);
        // An export with a logo is completed with player 05's folder, whose
        // settings hold the boots the save has him wear.
        let logo = "Logo/emblem_0XXX_r_ll.png";
        let old = w.root.join("old_exports").join(team);
        fs::create_dir_all(old.join("Logo")).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring");
        fs::copy(fixture.join(logo), old.join(logo)).unwrap();
        clean_old_export(&w, team);
        referee_export(&w, "refs 2026");
        let save = game_save(&w.documents, PesVersion::Pes21, None);
        wear(&save, &[(71405, 5, 0)]);
        let mut alone = written_alone(&w, team, Some(&save), None);
        let from_the_save = alone.iter().any(|(path, bytes)| {
            path.ends_with("settings.toml")
                && String::from_utf8_lossy(bytes).contains("\nboots_id = 5")
        });
        assert!(from_the_save, "premise: {alone:?}");
        alone.extend(written_alone(&w, "refs 2026", None, None));
        read_and_upgrade(&mut w);

        let out = tree(&w.root.join("exports"));
        assert_eq!(out, alone, "{:?}", w.tool.lines);
        let (done, ..) = colours(&w);
        assert_row(&mut w, label, done);
        assert_row(&mut w, "/refs/", done);
        assert_notice(&w, "Upgraded 2 exports");
    }
}

// EU-GUI-07
#[test]
fn a_save_that_does_not_load_leaves_out_the_team_exports_alone() {
    let mut w = open("run_refs_bad_save", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    referee_export(&w, "refs 2026");
    let alone = written_alone(&w, "refs 2026", None, None);
    let not_a_save = w.root.join("EDIT00000000");
    fs::write(&not_a_save, b"no save").unwrap();
    replace_save(&mut w, &not_a_save.display().to_string());
    read_and_upgrade(&mut w);

    let out = tree(&w.root.join("exports"));
    assert_eq!(out, alone, "{:?}", w.tool.lines);
    let lines = w.tool.lines.iter();
    let refusals: Vec<_> = lines
        .filter(|line| line.severity == Severity::Error)
        .collect();
    let [refusal] = refusals[..] else {
        panic!("the read's line on the team export alone: {refusals:?}")
    };
    assert_eq!(refusal.head, "Error - /co/ - ");
    let reason = format!("cannot read the savefile {}: ", not_a_save.display());
    assert!(refusal.body.starts_with(&reason), "{}", refusal.body);
    // An export the read could not open keeps the read's look.
    let (done, full_ok, ..) = colours(&w);
    assert_row(&mut w, "/co/", full_ok);
    assert_row(&mut w, "/refs/", done);
    assert_notice(&w, "Upgraded 1 export");
}

// EU-GUI-07
#[test]
fn a_save_gone_at_the_click_leaves_out_the_team_exports_alone() {
    let mut w = open("run_refs_save_gone", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    referee_export(&w, "refs 2026");
    let alone = written_alone(&w, "refs 2026", None, None);
    read_with_a_save(&mut w);
    assert_eq!(w.tool.reads.ready(), [true, true], "premise");
    let save = w.tool.save_text.clone();
    fs::remove_file(&save).unwrap();
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);

    let out = tree(&w.root.join("exports"));
    assert_eq!(out, alone, "{:?}", w.tool.lines);
    let refusal = format!("Error - co Spring - cannot read the savefile {save}: ");
    let lines = run_lines(&w);
    let refusals = lines.iter().filter(|line| line.starts_with(&refusal));
    assert_eq!(refusals.count(), 1, "{lines:?}");
    let (done, _, _, error, _) = colours(&w);
    assert_row(&mut w, "/co/", error);
    assert_row(&mut w, "/refs/", done);
    assert_notice(&w, "Upgraded 1 export");
}

// EU-GUI-24
#[test]
fn a_second_click_starts_no_run_over_what_the_first_wrote() {
    let mut w = open("run_second_click", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    read_with_a_save(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert_notice(&w, "Upgraded 2 exports");
    let of_the_run = run_lines(&w);

    let nodes = draw_empty(&mut w);
    let nodes = click(&mut w, button(&nodes, "Upgrade"));
    assert!(w.tool.run.is_none(), "the second click started a run");
    for (at, name) in ["co Autumn", "co Summer"].into_iter().enumerate() {
        let folder = name.replace("co", "exports/co Full");
        let text = format!("{folder} already exists");
        assert_eq!(message(&w, name), Some((text.as_str(), vec![OPEN])));
        let shown = &w.tool.outcome_rows.as_ref().expect("the outcomes")[at];
        assert_eq!(shown, grid_row(&w, name), "what the grid shows");
    }
    assert_eq!(run_lines(&w), of_the_run, "the first run's lines alone");
    let counts = strip_parts(&w, &nodes).concat();
    assert_eq!(counts, "2 old exports · 2 cannot be read", "each once");
    assert!(w.requests.try_recv().is_err(), "no notice");
    assert!(toggled(button(&nodes, "Switch to the Compiler")));
    // egui shows no tooltip where the pointer has clicked until it has moved.
    draw(&mut w, vec![egui::Event::PointerGone]);
    rest(&mut w);
    assert_upgrade_tip(&mut w, "No old export is ready to upgrade");
}

// EU-GUI-24
#[test]
fn a_click_that_starts_no_run_leaves_an_export_not_written_its_outcome() {
    let mut w = open("run_second_click_error", PesVersion::Pes21);
    bad_note_export(&w);
    referee_export(&w, "refs 2026");
    read_with_a_save(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let (_, full_ok, _, error, _) = colours(&w);
    assert_row(&mut w, "/co/", error);

    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Upgrade"));
    assert!(w.tool.run.is_none(), "the second click started a run");
    assert_row(&mut w, "/co/", error);
    assert_row(&mut w, "/refs/", full_ok);
    let text = "exports/refs 2026 upgraded already exists";
    assert_eq!(message(&w, "refs 2026"), Some((text, vec![OPEN])));
}

// EU-GUI-24
#[test]
fn a_click_after_a_cancel_upgrades_the_rest_alone() {
    let mut w = open("run_click_after_cancel", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    read_with_a_save(&mut w);
    // The first run writes `co Autumn`, then stops for its Cancel.
    let save = w.tool.save_text.clone();
    written_alone(&w, "co Autumn", Some(Path::new(&save)), None);
    let events = [
        PipelineEvent::ExportProcessed { export_id: INPUT },
        written(),
    ];
    let events = events.map(|event| at_export(0, event)).into();
    let keys = ["co Autumn", "co Summer"];
    let (release, cancel) = scripted_run(&mut w, &keys, events, Vec::new());
    copy_dir(
        &w.root.join("alone/co Autumn None"),
        &w.root.join("exports"),
    );
    cancel.cancel();
    release.send(()).unwrap();
    tick_until_done(&mut w);
    assert!(cancel.stopped_run(), "premise");

    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert!(w.root.join("exports/co Full Summer").is_dir());
    let lines = run_lines(&w);
    let of_the_first = lines.iter().any(|line| line.contains("Autumn"));
    assert!(!of_the_first, "the run took the first too: {lines:?}");
    let tally = "Info - Upgraded: 1. Not upgraded: 0.".to_owned();
    assert!(lines.contains(&tally), "{lines:?}");
    let text = "exports/co Full Autumn already exists";
    assert_eq!(message(&w, "co Autumn"), Some((text, vec![OPEN])));
    let nodes = draw_empty(&mut w);
    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    let fills = |at: usize, colour| fills_over(&w.window.shapes, labels[at], colour);
    assert_eq!([fills(0, full_ok), fills(1, done)], [true, true]);
}

// The export added since the read has no row, and comes before the one that has.
// EU-GUI-16
#[test]
fn an_export_with_no_row_yet_leaves_the_next_one_its_own_outcome() {
    let mut w = open("run_rowless_first", PesVersion::Pes21);
    clean_old_export(&w, "co Spring");
    read_with_a_save(&mut w);
    bad_note_export(&w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    assert!(w.root.join("exports/co Full Spring").is_dir());
    let mut codes = w.tool.lines[w.tool.read_len..]
        .iter()
        .filter_map(|line| line.code.as_ref());
    assert!(
        codes.any(|code| code.code.as_ref() == "migration_not_clean"),
        "premise: the export with no row was read with the save, not refused"
    );
    assert_eq!(w.tool.run_progress(), (2, 2), "both are counted");
    let (done, ..) = colours(&w);
    assert_row(&mut w, "/co/", done);
}

// EU-GUI-16
#[test]
fn a_click_that_cannot_make_its_commands_starts_no_run() {
    // `old_exports` changed since its read: gone, or holding a team export
    // that the empty Save field gives no save. It sorts after the referee
    // export, whose command is made before its own is refused.
    let remove: fn(&Window) = |w| fs::remove_dir_all(w.root.join("old_exports")).unwrap();
    let add_a_team: fn(&Window) = |w| clean_old_export(w, "spring co");
    for (test, change, reason) in [
        ("run_folder_gone", remove, "does not exist"),
        ("run_team_unread", add_a_team, "'--savefile"),
    ] {
        let mut w = open(test, PesVersion::Pes21);
        referee_export(&w, "refs 2026");
        draw_empty(&mut w);
        read_to_end(&mut w);
        change(&w);
        let nodes = draw_empty(&mut w);
        let upgrade = button(&nodes, "Upgrade");
        assert!(!upgrade.is_disabled(), "premise: enabled by the read");
        click(&mut w, upgrade);

        assert!(w.tool.run.is_none(), "{test}: no run");
        let last = w.tool.lines.last().expect("the log's last line");
        assert_eq!(last.severity, Severity::Error);
        assert!(last.body.contains(reason), "{test}: {}", last.body);
        assert!(!w.root.join("exports").exists(), "{test}: nothing written");
    }
}

// EU-GUI-07
#[test]
fn an_export_not_written_leaves_the_referee_export_its_own_outcome() {
    let mut w = open("run_refs_after_error", PesVersion::Pes21);
    bad_note_export(&w);
    referee_export(&w, "refs 2026");
    game_save(&w.documents, PesVersion::Pes21, None);
    read_and_upgrade(&mut w);

    let (done, _, _, error, _) = colours(&w);
    assert_row(&mut w, "/co/", error);
    assert_row(&mut w, "/refs/", done);
}

// EU-GUI-08
#[test]
fn cancel_stops_the_run_and_the_window_shows_what_it_wrote() {
    let mut w = open("run_cancel", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);

    let (release, cancel) = scripted_run(
        &mut w,
        &["co Autumn", "co Summer"],
        vec![
            at_export(0, PipelineEvent::ExportProcessed { export_id: INPUT }),
            at_export(0, written()),
            at_export(1, PipelineEvent::Output("Upgrading co Summer".to_owned())),
        ],
        Vec::new(),
    );
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Cancel").is_disabled(),
        "premise: Cancel is enabled while the run goes"
    );
    assert!(
        !nodes.iter().any(|node| node.label() == Some("Upgrade")),
        "premise: the run's button reads Cancel"
    );
    let cancel_button = button(&nodes, "Cancel");
    click(&mut w, cancel_button);
    assert!(w.tool.run.is_some(), "premise: the run has not ended");
    assert!(cancel.is_cancelled(), "the click reached the run's cancel");

    release.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Cancelled after ") && line.ends_with(" · 1 written to exports"),
        "{line}"
    );
    assert_eq!(
        run_lines(&w),
        [
            "Info - migration_clean",
            "Info - Upgrading co Summer",
            "Warning - The run was cancelled"
        ],
        "what the run sent, then the Cancel"
    );
    assert!(
        w.requests.try_recv().is_err(),
        "a cancelled run publishes no notice"
    );

    let (done, full_ok, ..) = colours(&w);
    let labels = label_rects(&nodes, "/co/");
    assert_eq!(labels.len(), 2, "the two co exports' labels");
    assert!(
        fills_over(&w.window.shapes, labels[0], done),
        "co Autumn's label paints Done"
    );
    assert!(
        fills_over(&w.window.shapes, labels[1], full_ok),
        "co Summer's label keeps the read's FullOk"
    );
    assert!(
        toggled(button(&nodes, "Switch to the Compiler")),
        "one export written gives Switch to the Compiler the accent"
    );
}

// EU-GUI-08
#[test]
fn a_cancel_after_the_first_export_gives_it_its_outcome() {
    // The third's read stopped on a finding: the export changed after the window read it.
    for (test, verdict) in [
        ("run_cancel_passed", Some(written())),
        ("run_cancel_lost", Some(not_written())),
        ("run_cancel_stopped", None),
    ] {
        let is_written = verdict == Some(written());
        let mut w = open(test, PesVersion::Pes21);
        clean_old_export(&w, "co Autumn");
        clean_old_export(&w, "co Summer");
        game_save(&w.documents, PesVersion::Pes21, None);
        draw_empty(&mut w);
        read_to_end(&mut w);

        // The first export ends after the click and before the run's next check, as a
        // small one often does. Its events are the last, in the upgrade's order (its
        // ExportProcessed, then its verdict when it has one): no event of the second
        // has passed it, so only they can give the first export its outcome.
        let processed = PipelineEvent::ExportProcessed { export_id: INPUT };
        let events = std::iter::once(processed).chain(verdict);
        let events = events.map(|event| at_export(0, event)).collect();
        let (release, cancel) =
            scripted_run(&mut w, &["co Autumn", "co Summer"], Vec::new(), events);
        let nodes = draw_empty(&mut w);
        click(&mut w, button(&nodes, "Cancel"));
        assert!(w.tool.run.is_some(), "premise: the run has not ended");
        assert!(cancel.is_cancelled(), "the click reached the run's cancel");

        release.send(()).unwrap();
        tick_until_done(&mut w);

        let nodes = draw_empty(&mut w);
        let (done, full_ok, _, error, _) = colours(&w);
        let labels = label_rects(&nodes, "/co/");
        assert_eq!(labels.len(), 2, "the two co exports' labels");
        let outcome = if is_written { done } else { error };
        assert!(
            fills_over(&w.window.shapes, labels[0], outcome),
            "{test}: co Autumn's label paints what the run did with it"
        );
        assert!(
            fills_over(&w.window.shapes, labels[1], full_ok),
            "{test}: co Summer's label keeps the read's FullOk"
        );
        let line = w.tool.run_line.as_deref().expect("the run's line");
        let count = format!(" · {} written to exports", u8::from(is_written));
        assert!(
            line.starts_with("Cancelled after ") && line.ends_with(&count),
            "{test}: {line}"
        );
        let lines = run_lines(&w);
        let finished = lines.iter().any(|line| line.contains("Run finished"));
        assert!(!finished, "{test}: {lines:?}");
        assert!(
            w.requests.try_recv().is_err(),
            "{test}: a cancelled run publishes no notice"
        );
        assert_eq!(
            toggled(button(&nodes, "Switch to the Compiler")),
            is_written,
            "{test}: Switch to the Compiler has the accent once an export was written"
        );
    }
}

// EU-GUI-26
#[test]
fn a_run_that_crashes_says_so_and_keeps_what_it_wrote() {
    // The third's read stopped on a finding: no verdict passes the first export.
    for (test, verdict) in [
        ("run_crash", Some(written())),
        ("run_crash_none_written", Some(not_written())),
        ("run_crash_stopped", None),
    ] {
        let is_written = verdict == Some(written());
        let mut w = open(test, PesVersion::Pes21);
        clean_old_export(&w, "co Autumn");
        clean_old_export(&w, "co Summer");
        read_with_a_save(&mut w);
        let processed = PipelineEvent::ExportProcessed { export_id: INPUT };
        let events = std::iter::once(processed).chain(verdict);
        let keys = ["co Autumn", "co Summer"].map(str::to_owned).into();
        w.tool.start_run(&w.ctx, keys, move |ctx, _cancel| {
            for event in events {
                ctx.emit(at_export(0, event));
            }
            panic!("the run crashes in its second export")
        });
        tick_until_done(&mut w);

        match w.requests.try_recv() {
            Ok(ShellRequest::Notify(notice)) => {
                assert_eq!(notice.text, "The upgrade crashed: check the log");
                assert_eq!(notice.kind, NoticeKind::Error, "{test}");
                assert!(notice.action.is_none(), "{test}");
            }
            other => panic!("{test}: the run's end sends a notice, not {other:?}"),
        }
        assert_eq!(w.requests.try_recv().ok(), None, "{test}: one notice alone");
        let line = w.tool.run_line.as_deref().expect("the run's line");
        let count = format!(" · {} written to exports", u8::from(is_written));
        assert!(
            line.starts_with("Stopped after ") && line.ends_with(&count),
            "{test}: {line}"
        );
        let last = run_lines(&w).pop();
        let crash = "Error - Run stopped because it crashed";
        assert_eq!(last.as_deref(), Some(crash), "{test}");

        let nodes = draw_empty(&mut w);
        let (done, full_ok, _, error, _) = colours(&w);
        let labels = label_rects(&nodes, "/co/");
        let outcome = if is_written { done } else { error };
        let fills = |at: usize, colour| fills_over(&w.window.shapes, labels[at], colour);
        assert!(fills(0, outcome), "{test}: the first's outcome");
        assert!(fills(1, full_ok), "{test}: the second as read");
        let accent = toggled(button(&nodes, "Switch to the Compiler"));
        assert_eq!(accent, is_written, "{test}");
    }
}

#[test]
fn a_crash_after_a_cancel_keeps_its_line() {
    let mut w = open("run_cancel_crash", PesVersion::Pes21);
    let (release, released) = std::sync::mpsc::channel::<()>();
    w.tool.start_run(&w.ctx, Vec::new(), move |_ctx, cancel| {
        released.recv().expect("the test releases the run");
        assert!(!cancel.stop_here(), "the run crashes at its check");
        Ok(0)
    });
    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    release.send(()).unwrap();
    tick_until_done(&mut w);
    assert!(w.tool.cancel.stopped_run(), "premise");
    assert_eq!(
        run_lines(&w),
        [
            "Error - Run stopped because it crashed",
            "Warning - The run was cancelled"
        ]
    );
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(line.starts_with("Cancelled after "), "{line}");
    assert_eq!(w.requests.try_recv().ok(), None, "no notice");
}

// EU-GUI-08
#[test]
fn a_cancel_the_run_never_checked_ends_as_a_finished_run() {
    let mut w = open("run_cancel_unchecked", PesVersion::Pes21);
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release = released_run(&mut w);

    let nodes = draw_empty(&mut w);
    click(&mut w, button(&nodes, "Cancel"));
    assert!(
        w.tool.cancel.is_cancelled(),
        "premise: the click reached the run's cancel"
    );
    release.send(()).unwrap();
    tick_until_done(&mut w);

    draw_empty(&mut w);
    let line = w.tool.run_line.as_deref().expect("the run's line");
    assert!(
        line.starts_with("Upgrade finished in "),
        "a cancel past the last check ends as usual: {line}"
    );
    assert_eq!(run_lines(&w), ["Info - Run finished with exit code 0"]);
    let notice = w
        .requests
        .try_recv()
        .expect("a finished run's notice was sent");
    assert!(
        matches!(notice, ShellRequest::Notify(_)),
        "the finished run's notice: {notice:?}"
    );
}

// EU-GUI-08
#[test]
fn a_press_on_cancel_released_after_the_run_ends_starts_nothing() {
    let mut w = open("run_cancel_release", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release_run = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    let at = centre(button(&nodes, "Cancel"));
    draw(&mut w, press(at));
    // The run ends while the press is held: the release lands on the button
    // as it then reads, Upgrade.
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    let upgrade = button(&nodes, "Upgrade");
    assert!(
        !upgrade.is_disabled(),
        "premise: the button reads Upgrade, enabled"
    );
    draw(&mut w, release(at));
    assert!(w.tool.run.is_none(), "the release started a run");
}

// EU-GUI-15
#[test]
fn a_run_asks_for_a_frame_at_each_second_of_its_time() {
    let mut w = open("run_clock", PesVersion::Pes21);
    let asked: Arc<Mutex<Vec<Duration>>> = Arc::default();
    w.ctx.set_wake({
        let asked = Arc::clone(&asked);
        move |delay| asked.lock().unwrap().push(delay)
    });
    tick(&mut w);
    assert!(asked.lock().unwrap().is_empty(), "idle");

    // The tick alone: with another tool in view, this one is not drawn.
    let release_run = released_run(&mut w);
    w.tool.run_started -= Duration::from_millis(400);
    let before = w.tool.run_started.elapsed();
    tick(&mut w);
    let after = w.tool.run_started.elapsed();
    let delays = asked.lock().unwrap().clone();
    let [delay] = delays[..] else {
        panic!("one frame asked for: {delays:?}")
    };
    // The tick read the time somewhere between the two, so the frame falls between these.
    let last_second = Duration::from_secs((after + delay).as_secs());
    assert!(
        before + delay <= last_second,
        "no whole second from {:?} to {:?}",
        before + delay,
        after + delay
    );
    release_run.send(()).unwrap();
    tick_until_done(&mut w);
}

// EU-GUI-16
#[test]
fn a_version_selected_during_a_run_waits_for_its_end() {
    let mut w = open("run_version_change", PesVersion::Pes21);
    clean_old_export(&w, "co Autumn");
    let pes21 = game_save(&w.documents, PesVersion::Pes21, None);
    let pes20 = game_save(&w.documents, PesVersion::Pes20, None);
    let shown = |nodes: &[egui::accesskit::Node]| save_field(nodes).value().unwrap().to_owned();
    draw_empty(&mut w);
    read_to_end(&mut w);

    let release_run = released_run(&mut w);
    w.settings.lock().unwrap().common.pes_version = PesVersion::Pes20;
    let nodes = draw_empty(&mut w);
    assert!(!w.tool.reads.is_running(), "a read beside the run");
    assert_eq!(shown(&nodes), pes21.display().to_string(), "the run's save");

    release_run.send(()).unwrap();
    tick_until_done(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(shown(&nodes), pes20.display().to_string());
    assert!(w.tool.reads.is_running(), "read again with the new save");
}

// EU-GUI-01, EU-GUI-07
#[test]
fn upgrade_s_tip_gives_what_holds_it_back() {
    let mut w = open("view_upgrade_off", PesVersion::Pes21);
    old_export(&w, "co Spring");
    // A referee export is ready whatever the Save field holds.
    let refs = w.root.join("old_exports/refs 2026");
    fs::create_dir_all(&refs).unwrap();
    crate::test_support::complete_old(&refs);
    draw_empty(&mut w);
    assert!(w.tool.reads.is_running(), "premise");
    assert_upgrade_tip(&mut w, "Waiting for the old exports to be read");

    read_to_end(&mut w);
    assert!(w.tool.reads.any_ready(), "premise: the referee export");
    assert_upgrade_tip(&mut w, "Fill in the Save field first");

    let save = game_save(&w.documents, PesVersion::Pes21, None);
    replace_save(&mut w, &save.display().to_string());
    read_to_end(&mut w);
    assert_eq!(w.tool.upgrade_off(), None);
    let nodes = draw_empty(&mut w);
    assert!(!button(&nodes, "Upgrade").is_disabled());

    // A team export alone is not ready without a save, and the field is what to fix.
    let mut w = open("view_upgrade_no_save", PesVersion::Pes21);
    minimal_old_export(&w, "co Spring", "/co/");
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert!(!w.tool.reads.any_ready(), "premise");
    assert_upgrade_tip(&mut w, "Fill in the Save field first");

    let mut w = open("view_upgrade_none_ready", PesVersion::Pes21);
    minimal_old_export(&w, "trg Spring", "/trg/");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_upgrade_tip(&mut w, "No old export is ready to upgrade");

    // A referee export with no `refs.txt` is not ready, and no save would help it.
    let mut w = open("view_upgrade_refs_not_ready", PesVersion::Pes21);
    let folder = w.root.join("old_exports/refs 2026/Players/arbiter");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("boots.fmdl"), b"boots").unwrap();
    draw_empty(&mut w);
    read_to_end(&mut w);
    assert_eq!(w.tool.save_text, "", "premise: no save found");
    assert_upgrade_tip(&mut w, "No old export is ready to upgrade");
}

// EU-GUI-02
#[test]
fn a_run_upgrades_and_ends_with_the_notice_and_the_accent() {
    let mut w = open("view_run", PesVersion::Pes21);
    old_export(&w, "co Spring");
    let save = game_save(&w.documents, PesVersion::Pes21, None);
    // The reference the window's output compares against: a second copy of
    // `co Spring`, completed as `old_export` completes it, upgraded by
    // `cli::run` in `w`'s context.
    let input = w.root.join("second/co Spring");
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/co Spring"),
        &input,
    );
    crate::test_support::complete_old_with_a_face(&input);
    let reference = w.root.join("reference");
    let args = [
        std::ffi::OsString::from("export-upgrader"),
        std::ffi::OsString::from("upgrade"),
        input.into_os_string(),
        std::ffi::OsString::from("--savefile"),
        save.as_os_str().to_owned(),
        std::ffi::OsString::from("-o"),
        reference.as_os_str().to_owned(),
    ];
    let matches = crate::cli::command().try_get_matches_from(args).unwrap();
    assert_eq!(
        crate::cli::run(&matches, &w.ctx, &Arc::default()).unwrap(),
        0,
        "the reference run"
    );

    let visuals = w.window.ctx.style_of(egui::Theme::Dark).visuals.clone();
    let blue = visuals.selection.bg_fill;
    let edge = studio_core::theme::edge_color(&visuals, blue);
    draw_empty(&mut w);
    let before = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        !fills_over(&w.window.shapes, before, blue),
        "no accent before the run"
    );
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);

    let window_out = tree(&w.root.join("exports"));
    let reference_out = tree(&reference);
    assert_eq!(
        window_out, reference_out,
        "the window's run writes what `cli::run` writes"
    );
    let log = w
        .tool
        .lines
        .iter()
        .map(|line| line.text())
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "Upgrading co Spring",
        "migration_clean",
        "Upgraded: 1. Not upgraded: 0.",
        "Run finished with exit code 0",
    ] {
        assert!(log.contains(expected), "the log lacks {expected:?}:\n{log}");
    }
    // The log keeps to its end: the first frame asks for the scroll, the
    // second draws there.
    draw_empty(&mut w);
    draw_empty(&mut w);
    assert!(
        painted(&w)
            .iter()
            .any(|text| text.contains("Run finished with exit code 0")),
        "a closing line is painted after the end"
    );
    let notice = w
        .requests
        .try_recv()
        .expect("the run's end sends one notice");
    let ShellRequest::Notify(notice) = notice else {
        panic!("the run's end sends a notice, not {notice:?}")
    };
    assert_eq!(notice.text, "Upgraded 1 export");
    assert_eq!(notice.kind, NoticeKind::Success);
    let action = notice.action.expect("the notice carries its action");
    assert_eq!(action.label, "Open exports folder");
    assert_eq!(
        action.effect,
        ActionEffect::OpenFolder(w.root.join("exports")),
        "the action opens the configured exports folder"
    );
    assert!(
        w.requests.try_recv().is_err(),
        "the run's end sends exactly one request"
    );
    // The accent is read off the paint, not the flag: the selection blue's
    // fill and its edge at rest, as the Compiler's upgrade button is read.
    let after = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        fills_over(&w.window.shapes, after, blue),
        "a run that wrote an export fills Switch to the Compiler blue"
    );
    assert_eq!(
        strokes_over(&w.window.shapes, after).last(),
        Some(&egui::Stroke::new(1.0, edge)),
        "the accent's edge is the selection blue's own at rest"
    );
    // The count cell still lists what the run left out.
    click_cell(&mut w, "1 out");
    rest(&mut w);
    let nodes = draw_empty(&mut w);
    assert_eq!(
        detail::section_lines(&nodes, "From", "To"),
        ["Other/readme.txt"]
    );
    detail::window_link(&w, &nodes, "leftover_dropped");
    detail::escape(&mut w);
    // A log line's code is a link: the click asks the shell for the help at
    // that message.
    let nodes = draw_empty(&mut w);
    let link = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Link)
        .find(|node| node.label() == Some("migration_clean"))
        .expect("the migration_clean code's link in the log");
    click(&mut w, link);
    let code = w
        .tool
        .lines
        .iter()
        .filter_map(|line| line.code.as_ref())
        .find(|code| code.code.as_ref() == "migration_clean")
        .expect("the log holds the migration_clean line")
        .clone();
    assert_eq!(
        w.requests.try_recv(),
        Ok(ShellRequest::OpenHelp(HelpTarget::message(&code))),
        "the code link asks the shell for the help"
    );
    click(&mut w, button(&nodes, "Switch to the Compiler"));
    match w.requests.try_recv() {
        Ok(ShellRequest::SwitchTool(tool)) => assert_eq!(tool, "compiler"),
        other => panic!("the click asks the shell to switch, not {other:?}"),
    }

    // A second run on the same window, which writes nothing; the log holds the
    // read's lines and only the second run's.
    fs::remove_dir_all(w.root.join("exports")).unwrap();
    give_to_trg(&w, "co Spring");
    minimal_old_export(&w, "trg Spring", "/trg/");
    draw_empty(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the second run's end sends a notice")
    };
    assert_eq!(notice.text, "No export upgraded: check the log");
    assert_eq!(notice.kind, NoticeKind::Error);
    assert!(notice.action.is_none());
    assert_eq!(w.requests.try_recv().ok(), None, "one notice alone");
    let after = widget_bounds(&mut w, "Switch to the Compiler");
    assert!(
        !fills_over(&w.window.shapes, after, blue),
        "no accent: the second run wrote nothing"
    );
    let log = w
        .tool
        .lines
        .iter()
        .map(|line| line.text())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        log.contains("Upgraded: 0. Not upgraded: 2."),
        "the second run's tally:\n{log}"
    );
    assert!(
        !log.contains("Upgraded: 1. Not upgraded: 0."),
        "the first run's tally is gone:\n{log}"
    );
}

/// Gives the old export `name` to `/trg/` in its Note, a team that the fixture save does not
/// hold. Done after the export was read as ready, it has the run refuse it.
fn give_to_trg(w: &Window, name: &str) {
    let note = w.root.join("old_exports").join(name).join("co Note.txt");
    assert!(note.is_file(), "premise: {name} has a Note");
    fs::write(note, crate::test_exports::note("/trg/")).unwrap();
}

// What the notice counts: the exports written, not the ones processed.
#[test]
fn the_notice_counts_only_the_exports_written() {
    let mut w = open("view_run_count", PesVersion::Pes21);
    old_export(&w, "co Spring");
    minimal_old_export(&w, "co - Autumn", "/co/");
    clean_old_export(&w, "co Summer");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    // The upgrade of `co Summer` is refused: processed, never written.
    give_to_trg(&w, "co Summer");
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    assert_eq!(
        notice.text, "Upgraded 2 exports",
        "two written exports, not three processed"
    );

    // In the run's lines, after the read's, the refused export is one Error
    // line naming it and giving the reason; the run's empty separator lines
    // show nothing, and the naming lines and tally are Info lines.
    let save = &w.tool.save_text;
    let reason = format!("--savefile {save} does not hold the export's team /trg/");
    let errors: Vec<&studio_core::LogLine> = w.tool.lines[w.tool.read_len..]
        .iter()
        .filter(|line| line.severity == studio_core::Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "one Error line: {:?}", w.tool.lines);
    assert_eq!(errors[0].head, "Error - co Summer - ");
    assert_eq!(errors[0].body, reason);
    assert!(errors[0].code.is_none());
    assert!(
        w.tool.lines.iter().all(|line| !line.body.is_empty()),
        "no line with an empty body: {:?}",
        w.tool.lines
    );
    for text in [
        "Upgrading co Spring",
        "Upgrading co - Autumn",
        "Upgrading co Summer",
        "Upgraded: 2. Not upgraded: 1.",
    ] {
        assert!(
            w.tool
                .lines
                .iter()
                .any(|line| line.severity == studio_core::Severity::Info && line.body == text),
            "no Info line of {text:?}: {:?}",
            w.tool.lines
        );
    }

    let mut w = open("view_run_none", PesVersion::Pes21);
    // `co Spring` reads ready, so Upgrade is enabled, yet the run writes nothing.
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    give_to_trg(&w, "co Spring");
    let nodes = draw_empty(&mut w);
    upgrade_to_end(&mut w, &nodes);
    let ShellRequest::Notify(notice) = w.requests.try_recv().unwrap() else {
        panic!("the run's end sends a notice")
    };
    assert_eq!(notice.text, "No export upgraded: check the log");
    assert_eq!(notice.kind, NoticeKind::Error);
    assert!(notice.action.is_none(), "the error notice has no action");
    assert_eq!(w.requests.try_recv().ok(), None, "one notice alone");
    let nodes = draw_empty(&mut w);
    assert!(
        !toggled(button(&nodes, "Switch to the Compiler")),
        "no accent when nothing was written"
    );
}

#[test]
fn during_a_run_the_controls_but_cancel_are_disabled() {
    let mut w = open("view_run_controls", PesVersion::Pes21);
    old_export(&w, "co Spring");
    game_save(&w.documents, PesVersion::Pes21, None);
    draw_empty(&mut w);
    read_to_end(&mut w);
    let release_tx = released_run(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Cancel").is_disabled(),
        "Cancel is enabled while a run goes"
    );
    assert!(
        !nodes.iter().any(|node| node.label() == Some("Upgrade")),
        "the run's button reads Cancel, not Upgrade"
    );
    assert!(
        button(&nodes, "Switch to the Compiler").is_disabled(),
        "Switch to the Compiler is disabled while a run goes"
    );
    assert!(
        save_field(&nodes).is_disabled(),
        "the Save field is disabled while a run goes"
    );
    // The enabled Cancel shows no tip.
    let at = centre(button(&nodes, "Cancel"));
    w.window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    draw(&mut w, vec![egui::Event::PointerMoved(at)]);
    let mut tip = false;
    for _ in 0..30 {
        if draw_empty(&mut w)
            .iter()
            .any(|node| node.role() == accesskit::Role::Tooltip)
        {
            tip = true;
            break;
        }
    }
    assert!(!tip, "no tip on Cancel while a run goes");
    release_tx.send(()).unwrap();
    tick_until_done(&mut w);
    read_to_end(&mut w);
    let nodes = draw_empty(&mut w);
    assert!(
        !button(&nodes, "Upgrade").is_disabled(),
        "Upgrade is enabled again once the run has ended"
    );
    // The stub run wrote nothing: idle again, Switch and the Save field are
    // enabled and Switch is not toggled.
    let switch = button(&nodes, "Switch to the Compiler");
    assert!(!switch.is_disabled(), "Switch is enabled once idle");
    assert!(!toggled(switch), "no accent: the run wrote nothing");
    assert!(
        !save_field(&nodes).is_disabled(),
        "the Save field is enabled once idle"
    );
}

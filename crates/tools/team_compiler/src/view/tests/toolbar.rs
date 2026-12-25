//! The toolbar: the strip summing up the grid, its counts showing only their lines in the
//! log, and the log starting collapsed when, open, it would hide some of the grid's rows.

use export_grid::{CellSize, Line, SizeKind};
use studio_core::{Message, PipelineEvent, Severity};
use teams_list::TeamsList;

use crate::testing::ScratchFolder;

use super::*;
use crate::view::toolbar::{Summary, summary};

/// The first `count` teams of the bundled teams list, each a clean row holding only the
/// portraits cell every team export draws.
pub(super) fn listed_rows(count: usize) -> Vec<Row> {
    TeamsList::UPSTREAM
        .lines()
        .skip(1)
        .take(count)
        .map(|line| {
            let (id, name) = line
                .split_once('\t')
                .expect("a teams list line is ID, tab, name");
            let portraits = Cell {
                width: Width::Wide,
                ..Cell::new("0/1", CellState::FullOk)
            };
            Row {
                key: format!("{name} Midcup"),
                label: Cell::new(name, CellState::FullOk),
                id: Some(IdCell::Known(id.to_owned())),
                body: RowBody::Lines(vec![Line {
                    name: None,
                    groups: vec![
                        vec![Position::Empty; 23],
                        vec![Position::Cell(Box::new(portraits))],
                        vec![Position::Empty; 10],
                    ],
                }]),
                actions: Vec::new(),
                choice: None,
                tick: None,
                off: false,
                log_lines: Vec::new(),
            }
        })
        .collect()
}

/// `row` with one line of the Compiler's columns, whose player 01 alone has a cell, holding
/// `messages`.
fn with_player_findings(mut row: Row, messages: Vec<Message>) -> Row {
    let player = Cell {
        messages,
        ..Cell::new("01", CellState::FullOk)
    };
    let mut players = vec![Position::Cell(Box::new(player))];
    players.extend(vec![Position::Empty; 22]);
    row.body = RowBody::Lines(vec![Line {
        name: None,
        groups: vec![players, vec![Position::Empty], vec![Position::Empty; 10]],
    }]);
    row
}

/// `row` as the check leaves an export it drops whole: its player 01 blocked, and the cause, an
/// Error, on its label.
fn dropped(row: Row) -> Row {
    let mut row = with_player_findings(row, Vec::new());
    let RowBody::Lines(lines) = &mut row.body else {
        unreachable!("with_player_findings gives the row lines")
    };
    let Position::Cell(cell) = &mut lines[0].groups[0][0] else {
        unreachable!("player 01 has a cell")
    };
    cell.state = CellState::Blocked;
    row.label.messages = vec![finding("team_name_unknown", Severity::Error)];
    row
}

#[test]
fn the_summary_counts_rows_by_the_findings_of_their_labels_and_cells() {
    let mut rows = listed_rows(7);
    // /3/: an error on its label. /a/: a warning on a player. /aco/: an error on its label and
    // a warning on a player, counted in both. /adv/: a message in place of its cells, its
    // finding on the label, so skipped, and not with errors. /an/: only an Info. The sixth:
    // one player cell holding an error and a warning, which shows the error alone, so it
    // counts only with errors. The seventh: dropped whole, its one cell blocked, so skipped.
    // The eighth: dropped before its files were listed, its label alone drawn, so skipped too.
    // The last: not read yet, so an export and nothing else, though its label is alone too.
    rows[0].label.messages = vec![finding("player_folder_number_invalid", Severity::Error)];
    rows[1] = with_player_findings(
        rows[1].clone(),
        vec![finding("player_unlisted", Severity::Warning)],
    );
    rows[2] = with_player_findings(
        rows[2].clone(),
        vec![finding("player_unlisted", Severity::Warning)],
    );
    rows[2].label.messages = vec![finding("player_folder_number_invalid", Severity::Error)];
    rows[3].body = RowBody::Messages(vec![export_grid::RowMessage {
        text: "Old export format".to_owned(),
        tone: Tone::Error,
        buttons: Vec::new(),
    }]);
    rows[3].label.messages = vec![finding("export_layout_old", Severity::Error)];
    rows[4].label.messages = vec![finding("export_identified", Severity::Info)];
    rows[5] = with_player_findings(
        rows[5].clone(),
        vec![
            finding("fpc_conflict", Severity::Error),
            finding("player_unlisted", Severity::Warning),
        ],
    );
    rows[6] = dropped(rows[6].clone());
    rows.push(Row {
        key: "v Midcup Map".to_owned(),
        label: Cell {
            messages: vec![finding("team_name_unknown", Severity::Error)],
            ..Cell::new("/v/", CellState::FullOk)
        },
        id: Some(IdCell::Missing { tooltip: None }),
        body: RowBody::Lines(Vec::new()),
        actions: Vec::new(),
        choice: None,
        tick: None,
        off: false,
        log_lines: Vec::new(),
    });
    rows.push(Row {
        key: "vg Midcup Map".to_owned(),
        label: Cell::new("/vg/", CellState::Unchecked),
        ..rows[7].clone()
    });
    assert_eq!(
        summary(&rows),
        Summary {
            exports: 9,
            skipped: 3,
            with_errors: 3,
            with_warnings: 2,
        }
    );
}

/// The strip's parts as the member reads them: the labels left of the Compile button on its
/// row, left to right. A label's text run is a node of its own, with the same text: it is
/// skipped.
fn strip_parts(nodes: &[accesskit::Node]) -> Vec<&str> {
    strip_parts_beside(nodes, "Compile")
}

/// `strip_parts`, the button's main part reading `label` (`Cancel` during a compile).
fn strip_parts_beside<'a>(nodes: &'a [accesskit::Node], label: &str) -> Vec<&'a str> {
    let compile = button(nodes, label).bounds().expect("a widget has bounds");
    let mut parts: Vec<(f64, &str)> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label)
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let text = node.value()?;
            let middle = (bounds.y0 + bounds.y1) / 2.0;
            (bounds.x1 <= compile.x0 && compile.y0 < middle && middle < compile.y1)
                .then_some((bounds.x0, text))
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    parts.into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_strip_too_long_for_its_room_is_cut_short_with_an_ellipsis() {
    let mut rows = listed_rows(4);
    for row in &mut rows[..2] {
        row.label.messages = vec![finding("player_folder_number_invalid", Severity::Error)];
    }
    rows[2] = with_player_findings(
        rows[2].clone(),
        vec![finding("player_unlisted", Severity::Warning)],
    );
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    // A view this narrow leaves the strip room for `4 exports · ` and part of the count
    // after it.
    let narrow = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(290.0, 780.0));
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(narrow), |ui| {
            show(
                ui,
                &ctx,
                &log,
                &mut panel,
                &rows,
                Checking::NoRow,
                &mut detail,
            )
        })
    });
    assert_eq!(strip_parts(&nodes), ["4 exports", " · ", "2 with errors"]);
    let cut = window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "2 with errors" => {
                Some(shape.galley.elided)
            }
            _ => None,
        });
    assert_eq!(cut, Some(true), "the errors count ends in an ellipsis");
}

// TC-GUI-12
#[test]
fn the_strip_follows_a_compile_then_gives_its_line_before_the_counts() {
    let mut rows = listed_rows(2);
    rows[0].label.messages = vec![finding("player_folder_number_invalid", Severity::Error)];
    // In the Sizes colouring the counts end with the total of the first row alone: the second
    // is off, so it is no export left to measure.
    rows[0].label.size = Some(CellSize {
        kind: SizeKind::Export,
        disk: 5 * 1_048_576,
        vram: None,
    });
    rows[1].off = true;
    let ctx = settings_only_context();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    detail.colouring = Colouring::Sizes;
    let mut window = Headless::new();

    // During a compile: its live line alone, none of the grid's counts.
    let (release, until) = unbounded();
    let mut log = RunLog::in_flight(until);
    log.append_test_events([
        PipelineEvent::StageChanged {
            stage: "Processing".to_owned(),
        },
        PipelineEvent::MetricsUpdated {
            files_written: 3,
            bytes_written: 1_048_576,
            memory_in_use: 2 * 1_048_576,
        },
    ]);
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &rows,
            Checking::NoRow,
            &mut detail,
        )
    });
    let parts = strip_parts_beside(&nodes, "Cancel");
    let [live] = parts.as_slice() else {
        panic!("one part: {parts:?}");
    };
    assert!(
        live.starts_with("Processing · ")
            && live.ends_with(" · 3 files written (1 MB) · 2 MB of system memory in use"),
        "{live}"
    );
    drop(release);
    poll_until_done(|| {
        log.poll(Instant::now());
        log.is_running()
    });

    // While the DpFileList upgrade runs after a compile: nothing.
    let (release, until) = unbounded();
    let mut log = RunLog::in_flight_upgrade(until);
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &rows,
            Checking::NoRow,
            &mut detail,
        )
    });
    assert_eq!(strip_parts(&nodes), Vec::<&str>::new());
    drop(release);
    poll_until_done(|| {
        log.poll(Instant::now());
        log.is_running()
    });

    // Once a compile has ended: its line, then the counts.
    let log = RunLog::compiled(Mode::Normal, Duration::from_secs(42), 1184, 641_728_512);
    let line = "Compile finished in 00:42 · 1184 files written (612 MB)";
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &rows,
            Checking::NoRow,
            &mut detail,
        )
    });
    assert_eq!(
        strip_parts(&nodes),
        [
            line,
            " — ",
            "2 exports",
            " · ",
            "1 skipped",
            " · ",
            "1 with errors",
            " · ",
            "5.0 MB on disk"
        ]
    );
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &[],
            Checking::NoRow,
            &mut detail,
        )
    });
    assert_eq!(strip_parts(&nodes), [line], "no row to sum up");

    // The line names the mode the compile ran in, whatever is picked since.
    detail.mode = Mode::Test;
    let (_, nodes) = window.frame(Vec::new(), |ui| {
        show(
            ui,
            &ctx,
            &log,
            &mut panel,
            &rows,
            Checking::NoRow,
            &mut detail,
        )
    });
    assert_eq!(strip_parts_beside(&nodes, "Test output")[0], line);
}

// /egg/ weighs 120 MB with its files, /a/ 480 and /co/, which is off, 300. /a/'s name says neither
// `Full` nor `Midcup`, so it is blocked before the check reads its files: it has no size in VRAM.
// TC-GUI-43
#[test]
fn the_strip_ends_with_the_exports_total_in_the_sizes_colouring() {
    let temp = sandbox("view_toolbar_total");
    let root = temp.path();
    list_teams(root);
    for (player, megabytes) in [
        ("egg Midcup Tracer/Players/06 - B", 120),
        ("a Spring 2026/Players/01 - A", 480),
        ("co Midcup Off/Players/01 - A", 300),
    ] {
        fs::create_dir_all(root.join("exports").join(player)).unwrap();
        add_sparse_file(root, &format!("{player}/big.bin"), megabytes);
    }
    add_file(root, "co Midcup Off/NO_USE", b"");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));

    // The exports are listed and none is read yet.
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    assert_eq!(strip_parts(&nodes), ["3 exports"], "none measured");

    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let ends_with = |nodes: &[accesskit::Node], total: &str| {
        let strip = strip_parts(nodes);
        assert_eq!(strip[..3], ["3 exports", " · ", "2 skipped"], "{strip:?}");
        assert_eq!(strip[strip.len() - 2..], [" · ", total], "{strip:?}");
    };
    ends_with(&nodes, "600 MB on disk");
    let nodes = click_labeled(&mut window, &nodes, "VRAM", &mut tool, &ctx);
    ends_with(&nodes, "at least 120 MB in VRAM");
    let nodes = click_labeled(&mut window, &nodes, "Status", &mut tool, &ctx);
    let strip = strip_parts(&nodes).concat();
    assert!(!strip.contains("MB"), "{strip}");

    // An archive that cannot be read has no size at all, on disk either.
    add_file(root, "tv Midcup Broken.7z", b"no archive");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_check(&mut tool, &ctx);
    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    let nodes = click_labeled(&mut window, &nodes, "Sizes", &mut tool, &ctx);
    let strip = strip_parts(&nodes);
    assert_eq!(strip[strip.len() - 1], "at least 600 MB on disk");
}

/// The label reading `text`.
fn reading<'a>(nodes: &'a [accesskit::Node], text: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some(text))
        .unwrap_or_else(|| panic!("no label reads {text:?}"))
}

/// The log's open chevron, on the row of its `Log` title: the legend has a `▾` of its own.
fn log_chevron(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let title = reading(nodes, "Log").bounds().expect("a label has bounds");
    nodes
        .iter()
        .find(|node| {
            node.label() == Some("▾")
                && node.bounds().is_some_and(|bounds| {
                    let middle = (bounds.y0 + bounds.y1) / 2.0;
                    title.y0 < middle && middle < title.y1
                })
        })
        .expect("the open log's chevron")
}

/// Exports with errors on two of them and a warning on a third: /co/'s player folder turns
/// FPC both on and off, /a/'s is at no slot, and /3/'s players.txt leaves a folder unlisted.
/// /co/'s second export's name says neither `Full` nor `Midcup`, so it is skipped. The
/// sandbox's /egg/ checks clean.
fn strip_sandbox(name: &str) -> ScratchFolder {
    let temp = sandbox(name);
    let root = temp.path();
    fs::write(
        root.join("data/teams_list.txt"),
        "ID\tName\n701\t/3/\n702\t/a/\n714\t/co/\n792\t/egg/\n",
    )
    .unwrap();
    add_player(root, "co Midcup Map", "01 - A");
    add_player(root, "co Midcup Map", "03 - B");
    add_file(root, "co Midcup Map/Players/03 - B/fpc_on", b"");
    add_file(root, "co Midcup Map/Players/03 - B/fpc_off", b"");
    add_player(root, "a Midcup Map", "03 - B");
    add_player(root, "a Midcup Map", "15_Snuffy");
    add_player(root, "3 Midcup Roster", "Snuffy");
    add_player(root, "3 Midcup Roster", "15 - B");
    add_file(root, "3 Midcup Roster/players.txt", b"03 snuffy\n");
    add_player(root, "co Spring 2026", "03 - B");
    for export in ["co Midcup Map", "a Midcup Map", "3 Midcup Roster"] {
        complete(&root.join("exports").join(export), PesVersion::Pes21, &[]);
    }
    temp
}

// TC-GUI-26
#[test]
fn the_strip_counts_the_rows_with_errors_and_warnings_and_its_counts_filter_the_log() {
    let temp = strip_sandbox("view_toolbar_strip");
    let rows = checked_rows(temp.path());
    let ctx = settings_only_context();
    let mut log = RunLog::default();
    // The texts after the lines' heads, which the log draws as labels of their own.
    let texts = [
        "export_identified (team=/egg/, id=792)",
        "player_unlisted at Players/15 - B",
        "fpc_conflict at Players/03 - B",
    ];
    log.append_test_lines(&texts[..1]);
    log.append_test_line(Severity::Warning, texts[1]);
    log.append_test_line(Severity::Error, texts[2]);
    // Which of the info, the warning and the error line the log draws.
    let log_shows = |nodes: &[accesskit::Node]| -> Vec<bool> {
        texts.iter().map(|line| shows_text(nodes, line)).collect()
    };
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = |window: &mut Headless, events| {
        window
            .frame(events, |ui| {
                show(
                    ui,
                    &ctx,
                    &log,
                    &mut panel,
                    &rows,
                    Checking::NoRow,
                    &mut detail,
                )
            })
            .1
    };

    let nodes = frame(&mut window, Vec::new());
    assert_eq!(
        strip_parts(&nodes).concat(),
        "5 exports · 1 skipped · 2 with errors · 1 with warnings"
    );
    // The log is open on All: the counts are in the strip's own colour.
    assert_eq!(log_shows(&nodes), [true, true, true]);
    let strip_colour = colour_of(&window, "5 exports");
    for count in ["2 with errors", "1 with warnings"] {
        assert_eq!(
            colour_of(&window, count),
            strip_colour,
            "{count}, the log open"
        );
    }

    // A click on the errors leaves the log open, on its Error line alone.
    let nodes = click_on(&mut window, reading(&nodes, "2 with errors"), &mut frame);
    assert_eq!(log_shows(&nodes), [false, false, true]);

    // Collapsed, the counts are in the link blue, and a click on the warnings opens the log
    // on its Warning and Error lines.
    let nodes = click_on(&mut window, log_chevron(&nodes), &mut frame);
    assert_eq!(
        log_shows(&nodes),
        [false, false, false],
        "premise: collapsed"
    );
    let link = window.ctx.global_style().visuals.hyperlink_color;
    assert_ne!(link, strip_colour, "premise: the two colours differ");
    for count in ["2 with errors", "1 with warnings"] {
        assert_eq!(
            colour_of(&window, count),
            link,
            "{count}, the log collapsed"
        );
    }
    let nodes = click_on(&mut window, reading(&nodes, "1 with warnings"), &mut frame);
    assert_eq!(log_shows(&nodes), [false, true, true]);
}

/// The heads of the log lines drawn, `<Severity> - <label> - `.
fn line_heads(nodes: &[accesskit::Node]) -> Vec<&str> {
    nodes
        .iter()
        .filter_map(accesskit::Node::value)
        .filter(|text| {
            let severity = text.split(" - ").next().unwrap_or_default();
            ["Info", "Warning", "Error", "Fatal"].contains(&severity) && text.ends_with(" - ")
        })
        .collect()
}

// The strip's count filters the check's own lines, which the log opens with.
// TC-GUI-26
#[test]
fn the_errors_count_shows_the_check_s_error_lines() {
    let temp = strip_sandbox("view_toolbar_check_lines");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.live_check.start(&ctx, Reach::Every);
    finish_check(&mut tool, &ctx);
    let mut window = Headless::new();
    let mut frame =
        |window: &mut Headless, events| window.frame(events, |ui| tool.view(ui, &ctx)).1;
    let nodes = frame(&mut window, Vec::new());
    assert!(
        line_heads(&nodes).contains(&"Warning - /3/ - "),
        "premise: the log shows All, {:?}",
        line_heads(&nodes)
    );
    let nodes = click_on(&mut window, reading(&nodes, "2 with errors"), &mut frame);
    // `co Midcup Map` and `co Spring 2026` are both /co/.
    let mut heads = line_heads(&nodes);
    heads.sort_unstable();
    heads.dedup();
    assert_eq!(heads, ["Error - /a/ - ", "Error - /co/ - "]);
}

/// Frames of the view over `rows` with an empty log, `frames` of them.
fn draw_frames(
    window: &mut Headless,
    panel: &mut LogPanel,
    detail: &mut GridDetail,
    rows: &[Row],
    frames: usize,
) {
    let ctx = settings_only_context();
    let log = RunLog::default();
    for _ in 0..frames {
        window.frame(Vec::new(), |ui| {
            show(ui, &ctx, &log, panel, rows, Checking::NoRow, detail)
        });
    }
}

// TC-GUI-27
#[test]
fn the_log_starts_collapsed_when_open_it_would_hide_rows() {
    // The open log leaves the grid room for about 15 rows.
    for (count, open) in [(30, false), (2, true)] {
        let rows = listed_rows(count);
        let mut panel = LogPanel::new(TOOL_ID);
        let mut detail = GridDetail::new();
        let mut window = Headless::new();
        // The check has not returned yet: the first frames have no rows.
        draw_frames(&mut window, &mut panel, &mut detail, &[], 2);
        assert!(panel.is_expanded(), "premise: open before the rows");
        // The first frame with rows is drawn with the log still open, the collapse
        // decided after the log and the toolbar were drawn, so that frame asks for the
        // next one. The grid's scroll bar appearing asks on the same frame, so the
        // collapse's own ask is told apart by its cause.
        draw_frames(&mut window, &mut panel, &mut detail, &rows, 1);
        let asked = if open { Duration::MAX } else { Duration::ZERO };
        assert_eq!(window.repaint_delay, asked, "{count} rows, the first frame");
        // The frame after, whose own draw makes the first one's causes readable.
        draw_frames(&mut window, &mut panel, &mut detail, &rows, 1);
        assert_eq!(panel.is_expanded(), open, "{count} rows");
        let causes: Vec<String> = window
            .ctx
            .repaint_causes()
            .iter()
            .map(|cause| cause.file.replace('\\', "/"))
            .collect();
        assert_eq!(
            causes.iter().any(|file| file.ends_with("view/mod.rs")),
            !open,
            "{count} rows, the first frame's ask is the collapse's: {causes:?}"
        );
    }
}

// TC-GUI-27
#[test]
fn a_later_check_adding_rows_leaves_the_log_open() {
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    draw_frames(&mut window, &mut panel, &mut detail, &listed_rows(2), 2);
    assert!(panel.is_expanded(), "premise: two rows leave the log open");
    // Thirty rows collapse the log at the start (the test above); here they come later.
    draw_frames(&mut window, &mut panel, &mut detail, &listed_rows(30), 2);
    assert!(panel.is_expanded());
}

/// The corner radii of the painted rect drawn exactly over `node`'s bounds (within half a
/// point): the button's own frame, first in paint order.
fn painted_corners(window: &Headless, node: &accesskit::Node) -> egui::CornerRadius {
    let bounds = node.bounds().expect("a widget has bounds");
    window
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (f64::from(shape.rect.min.x) - bounds.x0).abs() <= 0.5
                    && (f64::from(shape.rect.min.y) - bounds.y0).abs() <= 0.5
                    && (f64::from(shape.rect.max.x) - bounds.x1).abs() <= 0.5
                    && (f64::from(shape.rect.max.y) - bounds.y1).abs() <= 0.5 =>
            {
                Some(shape.corner_radius)
            }
            _ => None,
        })
        .expect("the button's painted rect")
}

// The split button's shared edge is square — the arrow's left corners and the main
// part's right ones — so the two read as one control; rounding them would open a notch
// in the seam a member sees between the arrow and Compile.
#[test]
fn the_split_button_s_shared_corners_are_square() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    // A widget is styled from its state on the frame before, so a second frame paints it.
    frame(&mut window, Vec::new());
    let nodes = frame(&mut window, Vec::new());
    let radius = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .widgets
        .inactive
        .corner_radius;
    assert!(radius.nw > 0, "premise: the theme rounds its widgets");
    let arrow = painted_corners(&window, button(&nodes, "\u{23f7}"));
    assert_eq!((arrow.nw, arrow.sw), (0, 0), "the arrow's shared corners");
    assert_eq!((arrow.ne, arrow.se), (radius.ne, radius.se));
    let compile = painted_corners(&window, button(&nodes, "Compile"));
    assert_eq!(
        (compile.ne, compile.se),
        (0, 0),
        "the main part's shared corners"
    );
    assert_eq!((compile.nw, compile.sw), (radius.nw, radius.sw));
}

// The toolbar's panel does not resize: a press on its top edge, a drag upward and a
// release leave the Compile button where it was — a member brushing the edge while
// reaching for the grid would otherwise grow the strip and shift its controls.
#[test]
fn the_toolbar_keeps_its_height_when_its_top_edge_is_dragged() {
    let ctx = settings_only_context();
    let log = RunLog::default();
    let mut panel = LogPanel::new(TOOL_ID);
    let mut detail = GridDetail::new();
    let mut window = Headless::new();
    let mut frame = view_frame(&ctx, &log, &mut panel, &mut detail);
    frame(&mut window, Vec::new());
    let nodes = frame(&mut window, Vec::new());
    let compile = node_rect(button(&nodes, "Compile")).expect("the Compile button");
    // The panel's top edge runs just above the button's top, inside the frame's margin.
    let edge = egui::pos2(640.0, compile.min.y - 2.0);
    let dragged = egui::pos2(640.0, compile.min.y - 62.0);
    frame(&mut window, press(edge));
    frame(&mut window, vec![egui::Event::PointerMoved(dragged)]);
    frame(&mut window, release(dragged));
    let nodes = frame(&mut window, Vec::new());
    assert_eq!(
        node_rect(button(&nodes, "Compile")),
        Some(compile),
        "the drag left the Compile button where it was"
    );
}

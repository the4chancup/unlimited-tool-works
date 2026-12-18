use std::borrow::Cow;
use std::path::PathBuf;

use egui::accesskit::{self, Role, Toggled};

use super::*;
use crate::events::{MessageCode, Severity};
use crate::help::{CatalogRow, HelpTopic};
use crate::shell::StudioApp;
use crate::shell::sidebar::SETTINGS_LABEL;
use crate::shell::test_harness::*;
use crate::status::{ActionEffect, Notice, NoticeAction, NoticeKind};
use crate::tool::{AppPaths, PlannedTool};
use crate::widgets::LogLine;
use crate::widgets::test_support::click_at;

mod layout;
mod navigation;
mod search;

/// Two chapters with a topic and a catalog row each, as a tool's `help()` yields.
fn sections() -> Vec<(&'static str, HelpSection)> {
    vec![
        (
            "a",
            HelpSection {
                title: "Alpha",
                topics: vec![HelpTopic {
                    slug: "a-one",
                    title: "One",
                    body: "Alpha writes TEAMS.\n\nSecond paragraph.\n",
                }],
                messages: vec![CatalogRow {
                    code: "a_code",
                    severity: "Info",
                    when: "a trigger",
                    effect: "an effect",
                }],
            },
        ),
        (
            "b",
            HelpSection {
                title: "Beta",
                topics: vec![HelpTopic {
                    slug: "b-one",
                    title: "B one",
                    body: "Beta body.\n",
                }],
                messages: vec![CatalogRow {
                    code: "b_code",
                    severity: "Warning",
                    when: "b trigger",
                    effect: "b effect",
                }],
            },
        ),
    ]
}

#[test]
fn paragraphs_split_at_blank_and_whitespace_lines() {
    let body = "One\nline\n\n  \nTwo.\n";
    assert_eq!(paragraphs(body), ["One\nline", "Two."]);
}

#[test]
fn a_blank_line_inside_a_fenced_block_keeps_the_block_whole() {
    let body = "First.\n\n```\ncode\n\nmore code\n```\n\nAfter.\n";
    assert_eq!(
        paragraphs(body),
        ["First.", "```\ncode\n\nmore code\n```", "After."]
    );
}

#[test]
fn the_search_matches_across_letter_case_and_orders_by_chapter() {
    let hits = search(&sections(), "tEaMs");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].label, "Alpha › One › Alpha writes TEAMS.");
    assert_eq!(hits[0].chapter, 0);
    assert_eq!(hits[0].topic, 0);
    assert_eq!(hits[0].paragraph, Some(0));
    assert_eq!(hits[0].code, None);

    // A code's hit is labeled with the row's when cell; every chapter's rows follow
    // its topics, chapter order holding.
    let hits = search(&sections(), "CODE");
    let labels: Vec<&str> = hits.iter().map(|hit| hit.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Alpha › Messages › a_code: a trigger",
            "Beta › Messages › b_code: b trigger",
        ],
    );

    // A non-code cell's hit is labeled with the cell that matched.
    let hits = search(&sections(), "effect");
    let labels: Vec<&str> = hits.iter().map(|hit| hit.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Alpha › Messages › a_code: an effect",
            "Beta › Messages › b_code: b effect",
        ],
    );

    assert!(search(&sections(), "no such text").is_empty());
    assert!(
        search(&sections(), "  ").is_empty(),
        "a blank query finds nothing"
    );
}

#[test]
fn a_search_hits_label_drops_the_lines_markdown_marks() {
    let chapters = vec![(
        "save-editor",
        HelpSection {
            title: "Save editor",
            topics: vec![HelpTopic {
                slug: "command-line",
                title: "Running from a terminal",
                body: "- `--json` is for scripts.\n\n**Writing a save**\n\nA command that writes a save reads the one `--base` names.\n",
            }],
            messages: Vec::new(),
        },
    )];
    // A list item's line loses its dash and backticks.
    assert_eq!(
        search(&chapters, "for scripts")[0].label,
        "Save editor › Running from a terminal › --json is for scripts."
    );
    // A bold subheading's line loses its asterisks.
    let hits = search(&chapters, "writing a save");
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › Writing a save"
    );
    assert_eq!(hits[0].paragraph, Some(1));
}

/// One chapter whose one topic's body is `body`, for the search's
/// shown-text cases.
fn body_section(body: &'static str) -> Vec<(&'static str, HelpSection)> {
    vec![(
        "save-editor",
        HelpSection {
            title: "Save editor",
            topics: vec![HelpTopic {
                slug: "command-line",
                title: "Running from a terminal",
                body,
            }],
            messages: Vec::new(),
        },
    )]
}

#[test]
fn a_search_matches_the_paragraph_as_shown_not_its_markdown_source() {
    // A phrase the source wraps and marks up: bold across a soft break.
    let chapters = body_section("Leave Edit mode first. **Reload and\nSave** then reads it.\n");
    let hits = search(&chapters, "reload and save");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › Leave Edit mode first. Reload and Save then reads it."
    );
    assert_eq!(hits[0].paragraph, Some(0));

    // A match inside the first of two shown lines labels that line alone.
    let chapters = body_section("First line hits here.\nSecond line does not.\n");
    let hits = search(&chapters, "first line");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › First line hits here."
    );

    // A fenced block's own lines are never shown, so they match nothing.
    let chapters = body_section("```text\nUTW save-editor export-toml\n```\n");
    assert!(search(&chapters, "text").is_empty());
    let hits = search(&chapters, "export-toml");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › UTW save-editor export-toml"
    );

    // A heading's `#` marks are not shown.
    let chapters = body_section("### Useful\n\nMore text.\n");
    let hits = search(&chapters, "useful");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › Useful"
    );

    // A table row reads as its cells; its rule line reads as nothing.
    let chapters = body_section(
        "| File | Replaces |\n|---|---|\n| `placeholder_kit.dds` | The texture of a kit that has none |\n",
    );
    let hits = search(&chapters, "placeholder");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › placeholder_kit.dds: The texture of a kit that has none"
    );
    assert!(search(&chapters, "---").is_empty());
}

#[test]
fn a_search_hits_label_reads_a_code_blocks_column_gap_as_one_space() {
    let chapters = body_section(
        "```text\nco Full Spring 2026/\n    Players/05 - Bob/        a folder per player\n```\n",
    );
    // The match reads the line with its gap, as the block shows it; only
    // the label reads the gap as one space.
    let hits = search(&chapters, "Bob/        a folder");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › Players/05 - Bob/ a folder per player"
    );
    assert!(search(&chapters, "Bob/ a folder").is_empty());
}

#[test]
fn a_search_hit_ending_a_line_does_not_label_the_next_line() {
    // `two` ends the middle shown line, so the label is that line alone:
    // the next line's span starts one space past the match's end, and a
    // `from` stepped short of `end + 1` would let it reach back in.
    let chapters = body_section("alpha one\nbeta two\ngamma three\n");
    let hits = search(&chapters, "two");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › beta two"
    );
}

#[test]
fn a_search_leaves_an_indented_fences_marker_out() {
    // A fence's own lines are never shown, indented or not: `text` is the
    // ```` ```text ```` marker's tag, which `plain_text` would leave as a
    // searchable line if the marker were not filtered first.
    let chapters = body_section("Run it:\n  ```text\nUTW command\n  ```\nDone.\n");
    assert!(search(&chapters, "text").is_empty());
    // The block's content is still shown and found.
    let hits = search(&chapters, "UTW command");
    assert_eq!(hits.len(), 1);
    assert_eq!(
        hits[0].label,
        "Save editor › Running from a terminal › UTW command"
    );
}

// A catalog row's hit labels the cell it matched as shown: Markdown marks
// dropped, and the search reads the Severity and Effect cells too.
#[test]
fn a_catalog_rows_hit_matches_and_labels_the_cell_as_shown() {
    let cases = [
        (
            CatalogRow {
                code: "c_code",
                severity: "Info",
                when: "The root holds a `NO_USE.txt` marker file.",
                effect: "plain",
            },
            "no_use.txt marker",
            "The root holds a NO_USE.txt marker file.",
        ),
        (
            CatalogRow {
                code: "c_code",
                severity: "Info",
                when: "a `players.txt` that is **missing**",
                effect: "plain",
            },
            "missing",
            "a players.txt that is missing",
        ),
        (
            CatalogRow {
                code: "sev_code",
                severity: "Error or Fatal",
                when: "unrelated trigger",
                effect: "plain",
            },
            "fatal",
            "Error or Fatal",
        ),
        (
            CatalogRow {
                code: "fx_code",
                severity: "Info",
                when: "unrelated trigger",
                effect: "**writes** `the save` now",
            },
            "writes the save",
            "writes the save now",
        ),
    ];
    for (row, query, shown) in cases {
        let code = row.code;
        let chapters = vec![(
            "c",
            HelpSection {
                title: "Compiler",
                topics: Vec::new(),
                messages: vec![row],
            },
        )];
        let hits = search(&chapters, query);
        assert_eq!(hits.len(), 1, "query {query:?}");
        assert_eq!(
            hits[0].label,
            format!("Compiler › Messages › {code}: {shown}"),
            "query {query:?}"
        );
    }
}

#[test]
fn plain_text_keeps_a_hash_that_is_not_a_heading() {
    // `#5` is not a heading's marks: the `#` and what follows stay.
    assert_eq!(plain_text("#5 shirt"), "#5 shirt");
    // A real heading still loses its marks.
    assert_eq!(plain_text("## Saving"), "Saving");
}

#[test]
fn match_share_finds_a_lowercased_needle_in_a_paragraph_with_capitals() {
    assert_eq!(match_share("Save The File", "the"), Some(5.0 / 13.0));
}

/// The first stub's chapter: two topics, the first holding an in-doc link to the
/// second stub's `beta-topic`, and two catalog rows.
fn alpha_section() -> HelpSection {
    HelpSection {
        title: "Alpha",
        topics: vec![
            HelpTopic {
                slug: "alpha-start",
                title: "Alpha start",
                body: "Alpha keeps its TEAMS in a folder.\n\nSee [the other](b#beta-topic) for more.\n",
            },
            HelpTopic {
                slug: "alpha-more",
                title: "Alpha more",
                body: "More of alpha.\n",
            },
        ],
        messages: vec![
            CatalogRow {
                code: "alpha_info",
                severity: "Info",
                when: "alpha informs",
                effect: "alpha notes",
            },
            CatalogRow {
                code: "alpha_error",
                severity: "Error",
                when: "alpha fails",
                effect: "alpha skips",
            },
        ],
    }
}

/// The second stub's chapter: two topics and two catalog rows.
fn beta_section() -> HelpSection {
    HelpSection {
        title: "Beta",
        topics: vec![
            HelpTopic {
                slug: "beta-topic",
                title: "Beta topic",
                body: "Beta does things.\n",
            },
            HelpTopic {
                slug: "beta-more",
                title: "Beta more",
                body: "More beta notes.\n",
            },
        ],
        messages: vec![
            CatalogRow {
                code: "beta_warn",
                severity: "Warning",
                when: "beta warns",
                effect: "beta continues",
            },
            CatalogRow {
                code: "beta_fatal",
                severity: "Fatal",
                when: "beta dies",
                effect: "beta stops",
            },
        ],
    }
}

/// The help window's own node: a `Role::Window` labeled with the help's name.
fn help_window_node(nodes: &[accesskit::Node]) -> Option<&accesskit::Node> {
    nodes
        .iter()
        .find(|node| node.role() == Role::Window && node.label() == Some(HELP_LABEL))
}

/// The sidebar's `?` button: a `Role::Button` labeled with the help entry's label.
fn help_button(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == Role::Button && node.label() == Some(HELP_LABEL))
        .expect("the sidebar's ? button")
}

/// The window's search box: its one text input.
fn search_box(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == Role::TextInput)
        .expect("the search box is drawn")
}

/// A key event.
fn key(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::default(),
    }
}

/// A shell over the `alpha`/`beta` stubs with their chapters, `beta` active.
fn help_shell(dir: &std::path::Path) -> Shell {
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
    let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
    let shell = shell_with(
        test_settings(dir),
        vec![a, b],
        &[],
        Some(dir.to_path_buf()),
        vec![calls_a, calls_b],
    );
    shell.ctx.switch_to_tool("b");
    shell
}

/// F1 opens the help, a few frames let the window land, a click focuses
/// the search box and `query` is typed as one `Text` event: the frame after.
fn search_for(egui_ctx: &egui::Context, app: &mut StudioApp, query: &str) -> FrameOutput {
    frame(egui_ctx, app, vec![key(egui::Key::F1, true)], true);
    // The window fades in and its chapter's header opens over the input
    // time: clock steps, as `clock_settled` gives them.
    let nodes = clock_settled(egui_ctx, app, 0.4).nodes;
    click(egui_ctx, app, search_box(&nodes));
    frame(
        egui_ctx,
        app,
        vec![egui::Event::Text(query.to_owned())],
        true,
    );
    frame(egui_ctx, app, Vec::new(), true)
}

/// A help search to its jump's end: `query` is typed in the search box and
/// `entry_label` clicked in the results, each step's frames letting it
/// settle. Returns the settled frame after the jump.
fn jump_through_search(
    egui_ctx: &egui::Context,
    app: &mut StudioApp,
    query: &str,
    entry_label: &str,
) -> FrameOutput {
    let nodes = search_for(egui_ctx, app, query).nodes;
    click(egui_ctx, app, entry(&nodes, entry_label));
    // The jump's scroll animates over the input time, past the sizing
    // pass and the frame the scroll is asked on: clock steps, the first of
    // which can be the asking frame.
    clock_settled(egui_ctx, app, 0.4);
    frame_after(egui_ctx, app, 0.5);
    frame_after(egui_ctx, app, 0.5)
}

/// F1 on a custom screen, then the fade waited out on that same screen:
/// frames of at most 0.1 s of egui clock, as `clock_settled` gives them,
/// each drawn with the screen's own input (`frame_after` draws the
/// default screen). Returns the landed frame.
fn open_help_on_screen(
    egui_ctx: &egui::Context,
    app: &mut StudioApp,
    input: impl Fn(Vec<egui::Event>, Option<f64>) -> egui::RawInput,
) -> FrameOutput {
    run_frame(egui_ctx, app, input(vec![key(egui::Key::F1, true)], None));
    let mut left: f64 = 0.5;
    let mut out = run_frame(
        egui_ctx,
        app,
        input(Vec::new(), Some(egui_ctx.input(|i| i.time) + left.min(0.1))),
    );
    left -= left.min(0.1);
    while left > 0.0 {
        let step = left.min(0.1);
        out = run_frame(
            egui_ctx,
            app,
            input(Vec::new(), Some(egui_ctx.input(|i| i.time) + step)),
        );
        left -= step;
    }
    out
}

// ST-HELP-05
#[test]
fn the_help_window_first_opens_at_1000_by_600_capped_at_ninety_percent_of_the_shells_window() {
    let dir = TestDir::new("help_size");
    for (size_px, native_ppp, min, size) in [
        // 1280 x 600 points: the height caps at 90% of the window's,
        // under 600, the width stays 1000, centered.
        (
            egui::vec2(1280.0, 600.0),
            1.0_f32,
            egui::pos2(140.0, 30.0),
            egui::vec2(1000.0, 540.0),
        ),
        // 1280 x 800 points: the full 1000 x 600, centered.
        (
            egui::vec2(1280.0, 800.0),
            1.0,
            egui::pos2(140.0, 100.0),
            egui::vec2(1000.0, 600.0),
        ),
        // 1037 x 648 native pixels at scale 1: under the design width the
        // shell zooms the UI to 81%, laying the window out at 1280 x 800
        // points, so the help is the 1000 x 600 of that layout.
        (
            egui::vec2(1037.0, 648.0),
            1.0,
            egui::pos2(140.0, 100.0),
            egui::vec2(1000.0, 600.0),
        ),
    ] {
        // One context per window: a kept area rect and a set zoom are
        // per-Context, and each iteration stands for a program run at
        // that window size.
        let egui_ctx = test_context();
        let Shell { mut app, .. } = help_shell(dir.path());
        let input = |events: Vec<egui::Event>, time: Option<f64>| {
            let mut input = window_input(&egui_ctx, size_px, native_ppp);
            input.events = events;
            input.time = time;
            input
        };
        // The zoom a narrow window asks for lands on the next pass, which
        // the zoom change discards; counted frames for it before F1, so
        // the window first lays out at the settled zoom.
        run_frame(&egui_ctx, &mut app, input(Vec::new(), None));
        for _ in 0..4 {
            run_frame(&egui_ctx, &mut app, input(Vec::new(), None));
        }
        let out = open_help_on_screen(&egui_ctx, &mut app, input);
        let bounds = help_window_node(&out.nodes)
            .expect("the help window is drawn")
            .bounds()
            .expect("the window carries bounds");
        let expected = egui::Rect::from_min_size(min, size);
        // A point of slack: the zoom is a ratio of the native width, so
        // the laid-out width lands a fraction off the design's.
        assert!(
            (bounds.x0 as f32 - expected.min.x).abs() <= 1.0
                && (bounds.y0 as f32 - expected.min.y).abs() <= 1.0
                && (bounds.x1 as f32 - expected.max.x).abs() <= 1.0
                && (bounds.y1 as f32 - expected.max.y).abs() <= 1.0,
            "window {size_px:?} at {native_ppp}: bounds {bounds:?} vs {expected:?}"
        );
    }
}

// The draft's `.help-win` floor: a drag of the window's corner far past
// 420 x 200 leaves it at 420 x 200.
#[test]
fn the_help_window_cannot_be_dragged_below_420_by_200() {
    let dir = TestDir::new("help_minsize");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let bounds = help_window_node(&nodes)
        .expect("the help window is drawn")
        .bounds()
        .expect("the window carries bounds");
    let press = egui::pos2(bounds.x1 as f32 - 1.0, bounds.y1 as f32 - 1.0);
    // Far past the floor: a 60 x 60 corner.
    let target = egui::pos2(bounds.x0 as f32 + 60.0, bounds.y0 as f32 + 60.0);
    drag(&egui_ctx, &mut app, press, target);
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    let after = help_window_node(&nodes)
        .expect("the help window is drawn")
        .bounds()
        .expect("the window carries bounds");
    let (width, height) = (after.x1 - after.x0, after.y1 - after.y0);
    assert!(
        (width - 420.0).abs() <= 0.5 && (height - 200.0).abs() <= 0.5,
        "the corner drag left {width} x {height}, not the 420 x 200 floor"
    );
}

/// A drag with the primary button from `from` to `to`: the press, five
/// moves, the release, a frame each.
fn drag(egui_ctx: &egui::Context, app: &mut StudioApp, from: egui::Pos2, to: egui::Pos2) {
    let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    frame(
        egui_ctx,
        app,
        vec![egui::Event::PointerMoved(from), button(from, true)],
        true,
    );
    for step in 1..=5 {
        let at = from + (to - from) * (step as f32 / 5.0);
        frame(egui_ctx, app, vec![egui::Event::PointerMoved(at)], true);
    }
    frame(egui_ctx, app, vec![button(to, false)], true);
}

// egui keeps the help window's rectangle by its id across a close and a
// reopen, for the session: a moved and resized window comes back as it
// was left, not at the first-open rect.
#[test]
fn a_moved_and_resized_help_window_keeps_its_rectangle_across_a_reopen() {
    let dir = TestDir::new("help_rect_kept");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let bounds = |nodes: &[accesskit::Node]| {
        help_window_node(nodes)
            .expect("the help window is drawn")
            .bounds()
            .expect("the window carries bounds")
    };
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let start = bounds(&nodes);

    // The title bar's drag moves the window; the corner's shrinks it,
    // staying well above the 420 x 200 floor.
    let title = egui::pos2((start.x0 + start.x1) as f32 / 2.0, start.y0 as f32 + 10.0);
    drag(&egui_ctx, &mut app, title, title + egui::vec2(80.0, -40.0));
    let moved = bounds(&clock_settled(&egui_ctx, &mut app, 0.5).nodes);
    let corner = egui::pos2(moved.x1 as f32 - 1.0, moved.y1 as f32 - 1.0);
    drag(&egui_ctx, &mut app, corner, corner - egui::vec2(90.0, 50.0));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let kept = bounds(&nodes);
    assert!(
        (kept.x0 - start.x0).abs() > 10.0 && (start.y1 - start.y0) - (kept.y1 - kept.y0) > 10.0,
        "premise: the drags moved and shrank the window: {start:?} -> {kept:?}"
    );

    // The × closes it; the `?` opens it again on the same rectangle.
    click(&egui_ctx, &mut app, entry(&nodes, "Close window"));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        help_window_node(&nodes).is_none(),
        "the × closed the window"
    );
    click(&egui_ctx, &mut app, help_button(&nodes));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    let back = bounds(&nodes);
    for (name, a, b) in [
        ("x0", kept.x0, back.x0),
        ("y0", kept.y0, back.y0),
        ("x1", kept.x1, back.x1),
        ("y1", kept.y1, back.y1),
    ] {
        assert!(
            (a - b).abs() <= 0.5,
            "the reopened window's {name} is {b}, not the {a} it had"
        );
    }
}

// ST-HELP-01
#[test]
fn f1_or_the_question_mark_opens_the_help_on_the_active_tools_chapter() {
    let dir = TestDir::new("help_open");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    assert_eq!(app.active, 1, "beta is the active tool");
    assert!(help_window_node(&nodes).is_none(), "no help yet");

    // F1 opens the window on the active tool's chapter, its first topic drawn.
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    // The chapter's header animates open over about 0.2 s of frames.
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert!(
        help_window_node(&nodes).is_some(),
        "F1 opened the help window"
    );
    assert_eq!(app.help_window.showing(), Some(("b", "beta-topic")));
    assert!(
        has_text(&nodes, "Beta does things."),
        "the chapter's first topic is drawn"
    );

    // The tree lists the core chapters, then the tools' in registry order. A
    // chapter's `CollapsingHeader` is a DisclosureTriangle node in the
    // AccessKit tree (egui 0.37's role names); the topic entries are buttons.
    let top = |title: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::DisclosureTriangle && node.label() == Some(title))
            .unwrap_or_else(|| panic!("no chapter header {title:?}"))
            .bounds()
            .unwrap()
            .y0
    };
    assert!(
        top("Setting up") < top("First run and data location")
            && top("First run and data location") < top("Updates")
            && top("Updates") < top("Reporting a problem")
            && top("Reporting a problem") < top("What's new")
            && top("What's new") < top("Alpha")
            && top("Alpha") < top("Beta"),
        "the chapters are in tree order"
    );

    // Beta's chapter alone is open: its tree entries are the two topics, then
    // Messages last (Alpha's collapsed chapter shows none of its own).
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.label() == Some("Messages"))
            .count(),
        1,
        "the open chapter alone shows its Messages entry"
    );
    let top_entry = |label: &str| entry(&nodes, label).bounds().unwrap().y0;
    assert!(
        top_entry("Beta topic") < top_entry("Beta more")
            && top_entry("Beta more") < top_entry("Messages"),
        "Messages is the chapter's last tree entry"
    );

    // Clicking it draws the catalog: every code with its severity.
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));
    for text in ["beta_warn", "Warning", "beta_fatal", "Fatal"] {
        assert!(has_text(&nodes, text), "the catalog row is drawn: {text}");
    }

    // The × closes it; the `?` opens it again on the active chapter.
    click(&egui_ctx, &mut app, entry(&nodes, "Close window"));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        help_window_node(&nodes).is_none(),
        "the × closed the window"
    );
    assert_eq!(app.help_window.showing(), None);

    click(&egui_ctx, &mut app, help_button(&nodes));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-topic")),
        "the ? reopened the help on the active tool's chapter"
    );
    assert!(has_text(&nodes, "Beta does things."));
}

// ST-HELP-01
#[test]
fn the_tools_chapters_follow_the_registry_where_the_rail_draws_a_tool_last() {
    // Gamma is CLI-only and registered first, as the Compiler is in a build
    // where it has no window: the rail draws Alpha and Beta, the window tools,
    // and then Gamma among the planned entries, while the help keeps the
    // registry's order.
    const PLANNED: &[PlannedTool] = &[PlannedTool {
        id: "c",
        label: "Gamma",
        icon: "c",
    }];
    let gamma = HelpSection {
        title: "Gamma",
        ..beta_section()
    };
    let (c, calls_c) = stub_help("c", "Gamma", None, gamma);
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
    let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
    let dir = TestDir::new("help_rail_order");
    let Shell { mut app, .. } = shell_in(
        test_settings(dir.path()),
        vec![c, a, b],
        PLANNED,
        &["c"],
        AppPaths {
            exe_dir: PathBuf::from("exe"),
            data_dir: Some(dir.path().to_path_buf()),
        },
        None,
        vec![calls_c, calls_a, calls_b],
    );
    let egui_ctx = test_context();

    // The texts of `nodes`' widgets of `roles`, top to bottom: a button's or a
    // header's text is its label, a planned entry's its value.
    fn top_down<'a>(nodes: &'a [accesskit::Node], roles: &[Role]) -> Vec<&'a str> {
        let mut found: Vec<_> = nodes
            .iter()
            .filter(|node| roles.contains(&node.role()))
            .filter_map(|node| Some((node.bounds()?.y0, node.label().or(node.value())?)))
            .collect();
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        found.into_iter().map(|(_, text)| text).collect()
    }
    // Before the help opens, the frame holds the rail alone.
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let rail: Vec<_> = top_down(&nodes, &[Role::Button, Role::Label])
        .into_iter()
        .filter(|text| ["Alpha", "Beta", "Gamma"].contains(text))
        .collect();
    assert_eq!(rail, ["Alpha", "Beta", "Gamma"], "the rail's order");

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(
        top_down(&nodes, &[Role::DisclosureTriangle]),
        [
            "Setting up",
            "First run and data location",
            "Updates",
            "Reporting a problem",
            "What's new",
            "Gamma",
            "Alpha",
            "Beta"
        ],
        "the help tree's chapters: the core ones, then the tools' in registry order"
    );
}

// ST-HELP-02
#[test]
fn the_search_lists_row_and_paragraph_hits_and_jumps_to_them() {
    let dir = TestDir::new("help_search");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    // A catalog code lists its row as "<chapter> › Messages › <code>: <when>".
    let nodes = search_for(&egui_ctx, &mut app, "beta_warn").nodes;
    click(
        &egui_ctx,
        &mut app,
        entry(&nodes, "Beta › Messages › beta_warn: beta warns"),
    );
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));
    assert_eq!(
        app.help_window.highlight(),
        (None, Some("beta_warn")),
        "the clicked code is the highlight"
    );
    assert!(
        app.help_window.search_text().is_empty(),
        "the click cleared the box"
    );
    assert!(has_text(&nodes, "beta warns"), "the row is drawn");

    // A topic body's word, in another letter case, lists the paragraph hit as
    // "<chapter> › <topic> › <its first matching line>".
    click(&egui_ctx, &mut app, search_box(&nodes));
    frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::Text("TeAmS".to_owned())],
        true,
    );
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(
        &egui_ctx,
        &mut app,
        entry(
            &nodes,
            "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
        ),
    );
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
    assert_eq!(
        app.help_window.highlight(),
        (Some(0), None),
        "the clicked paragraph is the highlight"
    );
    assert!(has_text(&nodes, "Alpha keeps its TEAMS in a folder."));

    // A string in no topic: the empty result.
    click(&egui_ctx, &mut app, search_box(&nodes));
    frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::Text("zzz no hit".to_owned())],
        true,
    );
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(has_text(&nodes, "Nothing matches."));
}

// The draft's `.help-res .sel { display: block }`: every result is the
// pane's whole width, a longer and a shorter one spanning the same range
// to the pane's right edge (the window content's, less the panel's own
// margin) — and a result row is a plain button, never painted in the
// selection fill a chosen row would carry.
#[test]
fn every_result_row_spans_the_panes_width_and_none_is_drawn_selected() {
    let dir = TestDir::new("help_res_span");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    search_for(&egui_ctx, &mut app, "alpha");
    let out = clock_settled(&egui_ctx, &mut app, 0.4);
    let nodes = &out.nodes;
    let selection_fill = egui_ctx.global_style().visuals.selection.bg_fill;

    let bounds = |label: &str| {
        nodes
            .iter()
            .find(|node| node.label() == Some(label))
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("no result {label:?}"))
    };
    // "alpha" hits four entries of different label lengths: the pane's
    // right edge is the search box's (the window content's right) less
    // the central panel's inner margin.
    let right = search_box(nodes).bounds().expect("search box bounds").x1
        - f64::from(
            egui::Frame::central_panel(&egui_ctx.style_of(egui_ctx.theme()))
                .inner_margin
                .right,
        );
    for label in [
        "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
        "Alpha › Alpha more › More of alpha.",
        "Alpha › Messages › alpha_info: alpha informs",
        "Alpha › Messages › alpha_error: alpha fails",
    ] {
        let entry = bounds(label);
        assert!(
            (entry.x1 - right).abs() <= 0.5,
            "{label:?} reaches the pane's right edge: {} vs {right}",
            entry.x1
        );
        assert!(
            (entry.x0 - bounds("Alpha › Alpha start › Alpha keeps its TEAMS in a folder.").x0)
                .abs()
                <= 0.5,
            "{label:?} shares the first result's left edge: {entry:?}"
        );
        let row = egui::Rect::from_min_max(
            egui::pos2(entry.x0 as f32, entry.y0 as f32),
            egui::pos2(entry.x1 as f32, entry.y1 as f32),
        );
        assert!(
            !out.shapes.iter().any(|clipped| {
                matches!(&clipped.shape, egui::Shape::Rect(shape)
                    if shape.fill == selection_fill
                        && row.expand(2.0).contains(shape.rect.center()))
            }),
            "{label:?} is not drawn selected"
        );
    }
}

// The draft's `text-overflow: ellipsis` on the same rule: a result longer
// than the pane shows on one line ending in "…", not wrapped over two.
#[test]
fn a_result_too_long_for_the_pane_is_one_row_ending_in_an_ellipsis() {
    let dir = TestDir::new("help_res_elide");
    let mut alpha = alpha_section();
    alpha.topics[0].body = Box::leak("zzwide ".repeat(40).into_boxed_str());
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    search_for(&egui_ctx, &mut app, "zzwide");
    let out = clock_settled(&egui_ctx, &mut app, 0.4);

    let label = format!("Alpha › Alpha start › {}", "zzwide ".repeat(40).trim_end());
    let entry = out
        .nodes
        .iter()
        .find(|node| node.label() == Some(label.as_str()))
        .and_then(accesskit::Node::bounds)
        .expect("the long result is drawn");
    assert!(
        entry.height() < 20.0,
        "the result is one row high: {entry:?}"
    );
    let text = text_shape(&out, &label);
    assert!(text.galley.elided, "the galley is truncated");
    assert_eq!(text.galley.rows.len(), 1, "the result is one galley row");
    let last = text
        .galley
        .rows
        .last()
        .and_then(|row| row.glyphs.last())
        .expect("the galley's last glyph");
    assert_eq!(last.chr, '…', "the line ends in the ellipsis");
}

// ST-HELP-03
#[test]
fn an_in_doc_link_opens_the_topic_it_names() {
    let dir = TestDir::new("help_link");
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
    let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    let egui_ctx = test_context();

    // Alpha's chapter opens on `alpha-start`, whose second paragraph holds the link.
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
    click(&egui_ctx, &mut app, entry(&nodes, "the other"));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-topic")),
        "the in-doc link jumped to Beta's topic"
    );
    assert!(has_text(&nodes, "Beta does things."));
}

// ST-HELP-03
#[test]
fn a_log_lines_message_code_opens_the_help_at_its_catalog_row() {
    let dir = TestDir::new("help_loglink");
    // Alpha's view is a log panel showing a finding line of its own catalog.
    let (a, calls_a) = stub_log(
        "a",
        "Alpha",
        alpha_section(),
        vec![LogLine {
            severity: Severity::Error,
            code: Some(MessageCode {
                tool_id: "a",
                code: Cow::Borrowed("alpha_error"),
            }),
            head: "Error - /a/ - ".to_owned(),
            body: "alpha_error at Players/01 - T".to_owned(),
        }],
    );
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    // egui reports a `ui.link` as a `Link` node carrying its text in `label`
    // (egui 0.37's `Role`, replacing `WidgetType`).
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    let link = nodes
        .iter()
        .find(|node| node.role() == Role::Link && node.label() == Some("alpha_error"))
        .expect("the code's link node");
    click(&egui_ctx, &mut app, link);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("a", "messages")),
        "the help opened at the code's Messages topic"
    );
    assert_eq!(
        app.help_window.highlight(),
        (None, Some("alpha_error")),
        "the row is highlighted"
    );
    assert!(has_text(&nodes, "alpha fails"), "the row is drawn");
}

#[test]
fn an_openhelp_notice_opens_the_window_at_the_target_closing_a_modal() {
    let dir = TestDir::new("help_notice");
    let Shell { mut app, ctx, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    // A notice whose action is OpenHelp opens the window at the target, the
    // anchor highlighted.
    ctx.notify(Notice {
        text: "see the help".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Read up".to_owned(),
            effect: ActionEffect::OpenHelp(HelpTarget {
                tool: "b".to_owned(),
                topic: Some("messages".to_owned()),
                anchor: Some("beta_warn".to_owned()),
            }),
        }),
    });
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Read up"));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));
    assert_eq!(
        app.help_window.highlight(),
        (None, Some("beta_warn")),
        "the notice's anchor is the highlight"
    );
    assert!(has_text(&nodes, "beta warns"), "the row is drawn");

    // Opening the help while the settings menu is open closes the menu.
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(has_text(&nodes, "Threads"), "the settings menu is open");
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(
        !has_text(&nodes, "Threads"),
        "opening the help closed the menu"
    );
    assert_eq!(app.help_window.showing(), Some(("b", "beta-topic")));

    // The same with the report dialog open. The help window covers the
    // opened sidebar's tail entries and takes the clicks there, so the
    // pointer leaves the rail and the rail's own entry opens the dialog:
    // its icon is the part of the sidebar the window leaves uncovered.
    let nodes = frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(egui::pos2(400.0, 300.0))],
        true,
    )
    .nodes;
    click(
        &egui_ctx,
        &mut app,
        entry(&nodes, crate::shell::sidebar::REPORT_LABEL),
    );
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(has_label(&nodes, "Save…"), "the report dialog is open");
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    assert!(
        !has_label(&nodes, "Save…"),
        "opening the help closed the report dialog"
    );
}

#[test]
fn a_long_catalog_cell_wraps_inside_the_pane() {
    let dir = TestDir::new("help_wrap");
    // A When cell the Compiler's size: ~400 characters.
    let long = Box::leak("plain words and more words ".repeat(16).into_boxed_str());
    let mut section = alpha_section();
    section.messages[0].when = long;
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

    // The wrapped label is the `Label` node carrying the whole cell text; its
    // `TextRun` children are per row (each one line tall).
    let cell = nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label
                && node.value().is_some_and(|text| text.contains("more words"))
        })
        .expect("the when cell's label node")
        .bounds()
        .unwrap();
    let code = nodes
        .iter()
        .find(|node| node.value() == Some("alpha_info"))
        .expect("the code cell's text node")
        .bounds()
        .unwrap();
    let effect = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("alpha notes"))
        .expect("the effect cell's label node")
        .bounds()
        .unwrap();
    // The When cell is at least a third of the row it spans. Its right edge is not
    // checked against the window: AccessKit clips node bounds to the window, so that
    // check cannot fail; `text_column_width`'s own test holds the width.
    let row_width = effect.x1 - code.x0;
    assert!(
        cell.width() >= row_width / 3.0,
        "the When cell is at least a third of the row's width: {} >= {}",
        cell.width(),
        row_width / 3.0,
    );
    assert!(
        cell.height() > 2.0 * code.height(),
        "the long cell wraps onto several lines: {} vs {}",
        cell.height(),
        code.height(),
    );
}

#[test]
fn a_wrapping_catalog_cell_pushes_the_next_row_down() {
    let dir = TestDir::new("help_rowheight");
    let mut section = alpha_section();
    // Long enough to wrap onto at least four lines in the default window.
    let long = Box::leak(
        "a condition long enough to need several wrapped lines in the pane "
            .repeat(4)
            .into_boxed_str(),
    );
    section.messages = vec![
        CatalogRow {
            code: "first_code",
            severity: "Info",
            when: long,
            effect: "first effect",
        },
        CatalogRow {
            code: "second_code",
            severity: "Warning",
            when: "second",
            effect: "second effect",
        },
        CatalogRow {
            code: "third_code",
            severity: "Error",
            when: "third",
            effect: "third effect",
        },
    ];
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

    let when = label_bounds(&nodes, "condition long enough")
        .expect("the long When cell")
        .bounds()
        .unwrap();
    let second = label_bounds(&nodes, "second_code")
        .expect("the second row's code")
        .bounds()
        .unwrap();
    let third = label_bounds(&nodes, "third_code")
        .expect("the third row's code")
        .bounds()
        .unwrap();
    // All three are inside the window: the vertical bounds are real, not
    // window-clipped.
    let window = help_window_node(&nodes)
        .expect("the help window is drawn")
        .bounds()
        .unwrap();
    for (name, bounds) in [("when", when), ("second", second), ("third", third)] {
        assert!(
            bounds.y0 >= window.y0 && bounds.y1 <= window.y1,
            "{name} is in view: {bounds:?} vs {window:?}"
        );
    }
    assert!(
        when.height() > 3.0 * second.height(),
        "the When cell wraps onto at least four lines: {} vs {}",
        when.height(),
        second.height()
    );
    assert!(
        second.y0 >= when.y1,
        "the second row starts at or below the long cell's bottom: {} >= {}",
        second.y0,
        when.y1
    );
    assert!(
        third.y0 >= second.y1,
        "the third row starts at or below the second's bottom: {} >= {}",
        third.y0,
        second.y1
    );
}

// The Messages table is a drafts' `table.grid`: its one-line rows stand 19 apart, a
// 15-point line of text and the forms' row spacing of 4, as the draft's header row
// measures in a browser.
#[test]
fn one_line_catalog_rows_stand_19_apart() {
    let dir = TestDir::new("help_rowpitch");
    let mut section = alpha_section();
    section.messages = ["first_code", "second_code", "third_code"]
        .into_iter()
        .map(|code| CatalogRow {
            code,
            severity: "Info",
            when: "short",
            effect: "short effect",
        })
        .collect();
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

    let top = |code: &str| {
        label_bounds(&nodes, code)
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("the {code} row"))
            .y0
    };
    for (upper, lower) in [("first_code", "second_code"), ("second_code", "third_code")] {
        let pitch = top(lower) - top(upper);
        assert!(
            (pitch - 19.0).abs() <= 0.5,
            "{lower} stands 19 under {upper}, not {pitch}"
        );
    }
}

#[test]
fn f1_opens_nothing_while_the_first_run_dialog_is_up() {
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
    let dir = TestDir::new("help_firstrun");
    // No data directory: the first-run dialog is up and nothing else is drawn.
    let Shell { mut app, .. } =
        shell_with(test_settings(dir.path()), vec![a], &[], None, vec![calls_a]);
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true).nodes;
    assert!(
        help_window_node(&nodes).is_none(),
        "F1 opens nothing while the first-run dialog is up"
    );
    assert_eq!(app.help_window.showing(), None);
}

#[test]
fn the_tree_marks_the_current_topic_entry_selected() {
    let dir = TestDir::new("help_sel");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    // A selectable_label reports its selected state as a toggle; the open
    // chapter's first topic is selected, the rest are not.
    let toggled = |nodes: &[accesskit::Node], label: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some(label))
            .map(|node| node.toggled())
    };
    assert_eq!(toggled(&nodes, "Beta topic"), Some(Some(Toggled::True)));
    assert_eq!(toggled(&nodes, "Beta more"), Some(Some(Toggled::False)));
    assert_eq!(toggled(&nodes, "Messages"), Some(Some(Toggled::False)));

    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(toggled(&nodes, "Beta topic"), Some(Some(Toggled::False)));
    assert_eq!(toggled(&nodes, "Beta more"), Some(Some(Toggled::False)));
    assert_eq!(toggled(&nodes, "Messages"), Some(Some(Toggled::True)));
}

// The window's title bar draws its title in the window-title style (the
// drafts' `.help-win .title`): 14 points in the strong colour, where egui's
// title bar falls back to `Heading`'s 15.
#[test]
fn the_help_windows_title_is_14_points_and_strong() {
    let dir = TestDir::new("help_title");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let shapes = clock_settled(&egui_ctx, &mut app, 0.5).shapes;
    let strong = egui_ctx
        .style_of(egui_ctx.theme())
        .visuals
        .strong_text_color();
    let titles: Vec<(f32, egui::Color32)> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "Help (WIP)" => {
                let format = &shape.galley.job.sections[0].format;
                Some((format.font_id.size, format.color))
            }
            _ => None,
        })
        .collect();
    assert!(
        titles.contains(&(14.0, strong)),
        "the title among the texts \"Help (WIP)\": {titles:?}"
    );
}

#[test]
fn the_severity_color_matches_the_severity() {
    let visuals = egui::Visuals::dark();
    for severity in ["Error", "Fatal", "Error or Fatal", "Error or Warning"] {
        assert_eq!(
            severity_color(severity, &visuals),
            visuals.error_fg_color,
            "{severity}"
        );
    }
    assert_eq!(severity_color("Warning", &visuals), visuals.warn_fg_color);
    assert_eq!(severity_color("Info", &visuals), visuals.weak_text_color());
}

#[test]
fn an_unknown_target_falls_back_to_the_active_tool_then_the_first_chapter() {
    let mut window = HelpWindow::new(sections());
    let target = |tool: &str| HelpTarget {
        tool: tool.to_owned(),
        topic: None,
        anchor: None,
    };
    window.open(&target("nope"), "b");
    assert_eq!(window.showing(), Some(("b", "b-one")));
    window.open(&target("nope"), "zz");
    assert_eq!(window.showing(), Some(("a", "a-one")));
}

// egui raises a pressed layer over the others of its `Order`, so a window drawn
// over the help (the grid's detail window, when a finding's code asks for the
// help) would take a click's frame; while the help is open its layer is moved to
// the top on every frame, so a retarget and any click leave it above.
#[test]
fn help_stays_on_top_of_the_window_it_covers() {
    assert_help_stays_above("cover", |ui| {
        let cover = egui::Window::new("Cover")
            .id(egui::Id::unique("cover"))
            .fixed_pos(egui::pos2(560.0, 420.0))
            .default_size(egui::vec2(300.0, 210.0));
        crate::widgets::show_window(ui.ctx(), cover, |ui| {
            ui.label("the window over the help");
        });
    });
}

// A tool's start page (the Save editor's and the Ruleset editor's, with nothing
// open) is a window like the others: the help stays above it, as in the drafts.
#[test]
fn help_stays_on_top_of_a_start_page() {
    assert_help_stays_above("start-page", |ui| {
        let corner = egui::Rect::from_min_max(egui::pos2(540.0, 400.0), egui::pos2(940.0, 720.0));
        let page = ui.new_child(egui::UiBuilder::new().max_rect(corner));
        crate::widgets::dialog_page(&page, egui::Id::unique("start-page"), "Start", |ui| {
            ui.label("the start page under the help");
        });
    });
}

/// Opens the help window with `cover` drawn after it each frame (an area whose
/// id is `cover_id`, over the help's lower right and reaching past its right
/// edge), then asserts the help is on top where they overlap: at first, after a
/// click there, after a click on the cover's own part, and after a retarget.
fn assert_help_stays_above(cover_id: &str, cover: impl Fn(&mut egui::Ui)) {
    let egui_ctx = test_context();
    let mut window = HelpWindow::new(vec![("a", alpha_section())]);
    let target = |topic: &str| HelpTarget {
        tool: "a".to_owned(),
        topic: Some(topic.to_owned()),
        anchor: None,
    };
    let help_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("help-window"));
    let cover_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique(cover_id));
    // Where each window stands is read off their areas once drawn.
    let show = |window: &mut HelpWindow, events: Vec<egui::Event>| {
        egui_ctx
            .run_ui(raw_input(events, true, None, None), |ui| {
                window.show(ui.ctx());
                cover(ui);
            })
            .drop_without_applying_deltas();
    };

    window.open(&target("alpha-start"), "a");
    show(&mut window, Vec::new());
    show(&mut window, Vec::new());
    let rect = |layer: egui::LayerId| {
        egui::AreaState::load(&egui_ctx, layer.id)
            .map(|state| state.rect())
            .expect("the window drew")
    };
    let (help_rect, cover_rect) = (rect(help_layer), rect(cover_layer));
    // A point inside them both, and one on the cover's part the help does
    // not reach: the two ends of the cover's overlap sliver.
    let both = help_rect.intersect(cover_rect).center();
    let bare = egui::pos2(
        (cover_rect.right() + help_rect.right().max(cover_rect.left())) / 2.0,
        cover_rect.center().y,
    );
    assert!(
        help_rect.contains(both)
            && cover_rect.contains(both)
            && !help_rect.contains(bare)
            && cover_rect.contains(bare),
        "premise: the windows share {both:?}, the cover alone holds {bare:?}: \
             {help_rect:?} {cover_rect:?}"
    );
    // Before any click the layers already read right: the start page's
    // cover on its own `Middle` layer under the help's.
    assert_eq!(
        egui_ctx.layer_id_at(bare),
        Some(cover_layer),
        "the cover's own part reads the cover's layer before any click"
    );
    assert_eq!(
        egui_ctx.layer_id_at(both),
        Some(help_layer),
        "the overlap reads the help's layer before any click"
    );

    // A click where the windows overlap lands on the help, which is on top.
    let [press, release] = click_at(both);
    show(&mut window, press);
    show(&mut window, release);
    assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));

    // A click on the cover's own part does not cover the help either: its layer
    // is moved to the top on every frame, so after the click it still is.
    let [press, release] = click_at(bare);
    show(&mut window, press);
    show(&mut window, release);
    assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));

    // A second `open` retargets the window: it stays on top.
    window.open(&target("alpha-more"), "a");
    show(&mut window, Vec::new());
    assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));
}

/// `beta_section` with 60 catalog rows: a Messages table longer than the pane,
/// so a jump to a row inside it scrolls.
fn rows_section() -> HelpSection {
    let mut section = beta_section();
    section.messages = (0..60)
        .map(|index| CatalogRow {
            code: Box::leak(format!("row_{index:02}").into_boxed_str()),
            severity: "Info",
            when: "when it happens",
            effect: "what the tool does",
        })
        .collect();
    section
}

/// A stub whose first topic is one-line paragraphs: the first is findable by text,
/// the paragraph at index 55 (`zzdistinct`) is the search jump's target, and
/// `tail` paragraphs follow it — a test that scrolls the target to the pane's
/// top needs enough under it for the pane to reach.
fn long_section(tail: usize) -> HelpSection {
    let body = "firstpara opener.\n\n".to_owned()
        + &"filler text.\n\n".repeat(54)
        + "zzdistinct target.\n\n"
        + &"filler text.\n\n".repeat(tail);
    HelpSection {
        title: "Long",
        topics: vec![HelpTopic {
            slug: "long",
            title: "Long topic",
            body: Box::leak(body.into_boxed_str()),
        }],
        messages: Vec::new(),
    }
}

/// A stub whose one topic is a single list paragraph of 120 items,
/// `- item NN of the list`: taller than the topic pane at the default
/// window, with room to scroll below item 70.
fn list_section() -> HelpSection {
    let body = (1..=120)
        .map(|index| format!("- item {index:02} of the list"))
        .collect::<Vec<_>>()
        .join("\n");
    HelpSection {
        title: "Long",
        topics: vec![HelpTopic {
            slug: "long",
            title: "Long topic",
            body: Box::leak(body.into_boxed_str()),
        }],
        messages: Vec::new(),
    }
}

/// A shell whose one help chapter is [`list_section`].
fn list_shell(dir: &TestDir) -> Shell {
    let (a, calls_a) = stub_help("a", "Long", None, list_section());
    shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    )
}

/// The topic pane's top edge: the y just under the search box.
fn pane_top(nodes: &[accesskit::Node]) -> f64 {
    search_box(nodes).bounds().expect("search box bounds").y1
}

/// The clip rect the topic pane applied to `text`'s painted shape: the
/// scroll area's visible rect.
fn pane_clip(shapes: &[egui::epaint::ClippedShape], text: &str) -> egui::Rect {
    shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == text => Some(clipped.clip_rect),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no painted text {text:?} in the pane"))
}

/// The topic pane's visible top edge as its scroll's clip marks it: the
/// `clip_rect.min.y` of the `Shape::Text` `text` paints inside the pane.
fn pane_clip_top(shapes: &[egui::epaint::ClippedShape], text: &str) -> f64 {
    f64::from(pane_clip(shapes, text).min.y)
}

/// The tree panel's separator line, the vertical line in `separator`'s
/// stroke under the search box that spans the panel's height (an open
/// chapter's indent line shares the stroke but is shorter; the shell's
/// sidebar edge shares it too but starts above the box).
fn tree_right_edge(out: &FrameOutput, separator: egui::Stroke) -> f64 {
    let below_box = search_box(&out.nodes)
        .bounds()
        .expect("the search box carries bounds")
        .y1;
    out.shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke }
                if *stroke == separator
                    && points[0].x == points[1].x
                    && f64::from(points[0].y.min(points[1].y)) > below_box =>
            {
                Some((points[0].x, (points[1].y - points[0].y).abs()))
            }
            _ => None,
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(x, _)| f64::from(x))
        .expect("the tree panel's separator line")
}

/// A `Label` node's bounds by its value.
fn label_bounds<'a>(nodes: &'a [accesskit::Node], text: &str) -> Option<&'a accesskit::Node> {
    nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value().is_some_and(|v| v.contains(text)))
}

#[test]
fn a_topics_paragraphs_stand_8_apart() {
    let dir = TestDir::new("help_paragap");
    let (_, alpha) = sections().remove(0);
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "a-one")));
    let bounds = |text: &str| {
        label_bounds(&nodes, text)
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("the paragraph {text:?} has bounds"))
    };
    let first = bounds("Alpha writes TEAMS.");
    let second = bounds("Second paragraph.");
    assert!(
        first.y0 >= pane_top(&nodes),
        "premise: the first paragraph is in the pane"
    );
    let gap = second.y0 - first.y1;
    assert!((gap - 8.0).abs() <= 0.5, "the paragraphs' gap: {gap}");
}

#[test]
fn a_long_paragraph_wraps_at_720_in_a_wider_pane() {
    let dir = TestDir::new("help_readwidth");
    let body = "A sentence long enough to wrap the paragraph over several lines. ".repeat(20);
    let section = HelpSection {
        title: "Alpha",
        topics: vec![HelpTopic {
            slug: "alpha-long",
            title: "Alpha long",
            body: Box::leak(body.into_boxed_str()),
        }],
        messages: Vec::new(),
    };
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();
    let input = |events: Vec<egui::Event>, time: Option<f64>| {
        let mut input = raw_input(events, true, time, None);
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        ));
        input
    };

    let out = open_help_on_screen(&egui_ctx, &mut app, input);
    let pane_right = help_window_node(&out.nodes)
        .and_then(accesskit::Node::bounds)
        .expect("the help window's bounds")
        .x1;
    let paragraph = label_bounds(&out.nodes, "A sentence long enough")
        .and_then(accesskit::Node::bounds)
        .expect("the paragraph's bounds");
    assert!(
        pane_right - paragraph.x0 > 760.0,
        "premise: the pane is wider than 720 ({} from the paragraph's left)",
        pane_right - paragraph.x0
    );
    let width = paragraph.width();
    assert!(
        width > 700.0 && width <= 720.0,
        "the paragraph wraps at 720: {width}"
    );
}

#[test]
fn the_highlighted_paragraph_is_scrolled_into_view() {
    let dir = TestDir::new("help_parascroll");
    let (a, calls_a) = stub_help("a", "Long", None, long_section(5));
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let nodes = jump_through_search(
        &egui_ctx,
        &mut app,
        "zzdistinct",
        "Long › Long topic › zzdistinct target.",
    )
    .nodes;
    assert_eq!(
        app.help_window.highlight(),
        (Some(55), None),
        "the 55th paragraph is the highlight"
    );

    let window = help_window_node(&nodes)
        .expect("the window is drawn")
        .bounds()
        .unwrap();
    let target =
        label_bounds(&nodes, "zzdistinct target").expect("the highlighted paragraph's node");
    assert!(
        target.bounds().unwrap().y1 <= window.y1,
        "the paragraph is inside the window: {} <= {}",
        target.bounds().unwrap().y1,
        window.y1
    );
    // The first paragraph scrolled away above the pane's top.
    let first = label_bounds(&nodes, "firstpara opener");
    if let Some(first) = first {
        assert!(
            first.bounds().unwrap().y1 <= pane_top(&nodes),
            "the first paragraph is scrolled out of view: {} <= {}",
            first.bounds().unwrap().y1,
            pane_top(&nodes)
        );
    }
}

// The same `hl.scrollIntoView()` for a paragraph hit: the highlighted
// paragraph stands at the pane's top, the highlight frame's margin
// under it.
#[test]
fn a_paragraph_jump_scrolls_the_paragraph_to_the_topic_panes_top() {
    let dir = TestDir::new("help_paratop");
    let (a, calls_a) = stub_help("a", "Long", None, long_section(30));
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "zzdistinct",
        "Long › Long topic › zzdistinct target.",
    );
    assert_eq!(
        app.help_window.highlight(),
        (Some(55), None),
        "premise: the 55th paragraph is the highlight"
    );

    let target =
        label_bounds(&out.nodes, "zzdistinct target").expect("the highlighted paragraph's node");
    // The pane's visible top edge, read off the scrolled clip of the
    // paragraph's own text shape; egui lands the scrolled-to rect's top
    // `item_spacing` under it, the highlight frame's margin under that.
    let clip_top = pane_clip_top(&out.shapes, "zzdistinct target.");
    let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y + 4.0);
    let gap = target.bounds().unwrap().y0 - clip_top;
    assert!(
        (gap - expected).abs() <= 0.5,
        "the paragraph's top stands at the pane's top: {gap} (the scroll's \
             {expected} expected)"
    );
}

#[test]
fn a_jump_scrolls_the_pane_to_its_top_only_once() {
    let dir = TestDir::new("help_scrolltop");
    let (a, calls_a) = stub_help("a", "Long", None, long_section(5));
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    // The first paragraph is in view at the top.
    let first = label_bounds(&nodes, "firstpara opener").expect("first paragraph");
    assert!(first.bounds().unwrap().y0 >= pane_top(&nodes));

    // Wheel down over the topic pane: the first paragraph leaves the view and
    // stays gone (no snap back).
    let pane_pos = centre(help_window_node(&nodes).expect("the window is drawn"));
    frame(
        &egui_ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(pane_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -200.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::default(),
                source: egui::MouseWheelSource::Wheel,
            },
        ],
        true,
    );
    // egui smooths wheel input across frames: the queued delta drains over a few.
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let first = label_bounds(&nodes, "firstpara opener");
    assert!(
        first.is_none() || first.unwrap().bounds().unwrap().y1 <= pane_top(&nodes),
        "the first paragraph is scrolled out of view and stays gone"
    );

    // A topic jump scrolls the pane back to its top.
    click(&egui_ctx, &mut app, entry(&nodes, "Long topic"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.6).nodes;
    let first = label_bounds(&nodes, "firstpara opener").expect("first paragraph");
    assert!(
        first.bounds().unwrap().y0 >= pane_top(&nodes) - 1.0,
        "the jump brought the first paragraph back into view: {} >= {}",
        first.bounds().unwrap().y0,
        pane_top(&nodes)
    );
}

// A search hit in a paragraph taller than the pane (a long list is one
// paragraph) opens with the matching line in view, the whole paragraph
// still marked green. The padded query is the same case on the first
// theme again: its spaces are not part of the match, so it centres the
// same line and keeps the same needle.
#[test]
fn a_tall_paragraphs_hit_scrolls_to_the_matching_line() {
    let dir = TestDir::new("help_hitline");
    for (theme, green, query) in [
        (HIT_GREENS[0].0, HIT_GREENS[0].1, "item 70 of"),
        (HIT_GREENS[1].0, HIT_GREENS[1].1, "item 70 of"),
        (HIT_GREENS[0].0, HIT_GREENS[0].1, "  item 70 of  "),
    ] {
        let Shell {
            mut app, settings, ..
        } = list_shell(&dir);
        settings.lock().unwrap().common.theme = theme;
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            query,
            "Long › Long topic › item 70 of the list",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(0), None),
            "premise: the jump marked the list paragraph ({theme:?}, {query:?})"
        );
        assert_eq!(
            app.help_window.needle(),
            Some("item 70 of"),
            "the query's padding is not part of the needle ({query:?})"
        );

        // The matching line stands whole inside the pane.
        let pane = pane_clip(&out.shapes, "item 70 of the list");
        let clip_top = f64::from(pane.top());
        let line = label_bounds(&out.nodes, "item 70 of the list")
            .expect("the matching line's node")
            .bounds()
            .unwrap();
        assert!(
            line.y0 >= clip_top && line.y1 <= f64::from(pane.bottom()),
            "item 70 ({}-{}) stands inside the pane {pane:?} ({theme:?}, {query:?})",
            line.y0,
            line.y1
        );

        // The mark still fills the whole paragraph: its top stands above
        // the pane's visible top.
        let mark = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == green => Some(shape.rect),
                _ => None,
            })
            .expect("the hit green fills the paragraph");
        assert!(
            f64::from(mark.top()) < clip_top,
            "the paragraph's mark reaches above the pane's top ({theme:?}, {query:?})"
        );
    }
}

// A tree click after a search jump clears the kept needle and opens the
// pane at the topic's top again.
#[test]
fn a_tree_click_after_a_search_jump_clears_the_needle() {
    let dir = TestDir::new("help_hitneedle");
    let Shell { mut app, .. } = list_shell(&dir);
    let egui_ctx = test_context();

    let nodes = jump_through_search(
        &egui_ctx,
        &mut app,
        "item 70 of",
        "Long › Long topic › item 70 of the list",
    )
    .nodes;
    assert_eq!(
        app.help_window.needle(),
        Some("item 70 of"),
        "premise: the result's click kept the needle"
    );

    click(&egui_ctx, &mut app, entry(&nodes, "Long topic"));
    let out = clock_settled(&egui_ctx, &mut app, 0.5);
    assert_eq!(
        app.help_window.needle(),
        None,
        "the tree click cleared the needle"
    );
    assert!(app.help_window.search_text().is_empty());

    // The pane's top is the topic's again: the list's first item stands
    // under the heading, item 70 far below the pane.
    let clip_top = pane_clip_top(&out.shapes, "item 01 of the list");
    let first = label_bounds(&out.nodes, "item 01 of the list").expect("the list's first item");
    let first_gap = first.bounds().unwrap().y0 - clip_top;
    assert!(
        (0.0..200.0).contains(&first_gap),
        "the first item stands at the pane's top: {first_gap} under the clip"
    );
    let seventieth =
        label_bounds(&out.nodes, "item 70 of the list").expect("the list's seventieth item");
    let seventieth_gap = seventieth.bounds().unwrap().y0 - clip_top;
    assert!(
        seventieth_gap > 500.0,
        "item 70 stands below the pane's top again: {seventieth_gap} under the clip"
    );
}

#[test]
fn an_openhelp_anchor_scrolls_the_catalog_row_into_view() {
    let dir = TestDir::new("help_rowscroll");
    let (b, calls_b) = stub_help("b", "Beta", None, rows_section());
    let Shell { mut app, ctx, .. } = shell_with(
        test_settings(dir.path()),
        vec![b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_b],
    );
    let egui_ctx = test_context();

    ctx.notify(Notice {
        text: "open the help".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Open help".to_owned(),
            effect: ActionEffect::OpenHelp(HelpTarget {
                tool: "b".to_owned(),
                topic: Some("messages".to_owned()),
                anchor: Some("row_30".to_owned()),
            }),
        }),
    });
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Open help"));
    clock_settled(&egui_ctx, &mut app, 0.4);
    frame_after(&egui_ctx, &mut app, 0.5);
    let nodes = frame_after(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));
    assert_eq!(app.help_window.highlight(), (None, Some("row_30")));

    let window = help_window_node(&nodes)
        .expect("the window is drawn")
        .bounds()
        .unwrap();
    let row = label_bounds(&nodes, "row_30").expect("the row's code node");
    assert!(
        row.bounds().unwrap().y0 >= window.y0 && row.bounds().unwrap().y1 <= window.y1,
        "the anchored row is inside the window: {row:?}"
    );
    // A row scrolled away keeps a node but its bounds leave the window's span.
    for code in ["row_00", "row_59"] {
        let bounds = label_bounds(&nodes, code).and_then(|node| node.bounds());
        assert!(
            bounds.is_none_or(|rect| rect.y1 <= window.y0 || rect.y0 >= window.y1),
            "{code} is scrolled out of the window's vertical span: {bounds:?} vs {window:?}"
        );
    }
}

#[test]
fn a_row_jump_scrolls_only_once() {
    let dir = TestDir::new("help_rowonce");
    let (egui_ctx, mut app, out) = jump_to_row_30(dir.path(), rows_section());
    let before = label_bounds(&out.nodes, "row_30")
        .expect("the anchored row")
        .bounds()
        .unwrap()
        .y0;

    // A member can scroll away from the anchored row: wheel down and it moves or
    // leaves the view.
    let pane_pos = centre(help_window_node(&out.nodes).expect("the window is drawn"));
    frame(
        &egui_ctx,
        &mut app,
        vec![
            egui::Event::PointerMoved(pane_pos),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::default(),
                source: egui::MouseWheelSource::Wheel,
            },
        ],
        true,
    );
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let moved = match label_bounds(&nodes, "row_30") {
        Some(node) => before - node.bounds().unwrap().y0,
        None => f64::MAX,
    };
    assert!(
        moved >= 100.0,
        "the member scrolled 400 points: row_30 moved {moved:.1} up or out"
    );
}

/// `section` as the stub tool `b`'s help, opened at its `row_30` by a
/// notice's Open help action: the frame once the jump's scroll has landed.
/// The scroll animates over up to 0.3 s past a modal's settle frames:
/// counted frames, then two clock steps, since the first can be the frame
/// the scroll's target is set on.
fn jump_to_row_30(
    dir: &std::path::Path,
    section: HelpSection,
) -> (egui::Context, StudioApp, FrameOutput) {
    let (b, calls_b) = stub_help("b", "Beta", None, section);
    let Shell { mut app, ctx, .. } = shell_with(
        test_settings(dir),
        vec![b],
        &[],
        Some(dir.to_path_buf()),
        vec![calls_b],
    );
    let egui_ctx = test_context();

    ctx.notify(Notice {
        text: "open the help".to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Open help".to_owned(),
            effect: ActionEffect::OpenHelp(HelpTarget {
                tool: "b".to_owned(),
                topic: Some("messages".to_owned()),
                anchor: Some("row_30".to_owned()),
            }),
        }),
    });
    let nodes = idle(&egui_ctx, &mut app, 2).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Open help"));
    clock_settled(&egui_ctx, &mut app, 0.4);
    frame_after(&egui_ctx, &mut app, 0.5);
    let out = frame_after(&egui_ctx, &mut app, 0.5);
    assert_eq!(app.help_window.highlight(), (None, Some("row_30")));
    (egui_ctx, app, out)
}

// The draft's `hl.scrollIntoView()` stands the hit at the pane's top: a jump's
// anchored row lands there, the scroll's own margin under it. The row's
// When cell wraps over several lines, so the code cell stands in the row's
// middle and the mark's top is the row's.
#[test]
fn a_row_jump_scrolls_the_row_to_the_topic_panes_top() {
    let dir = TestDir::new("help_rowtop");
    let mut section = rows_section();
    section.messages[30].when = Box::leak("when it happens ".repeat(12).into_boxed_str());
    let (egui_ctx, _app, out) = jump_to_row_30(dir.path(), section);

    let code = label_bounds(&out.nodes, "row_30").expect("the anchored row's code node");
    // The row's mark, the hit green over its four cells: its top is the
    // row's own, the code cell's standing in the row's middle.
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
    let mark = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == green && shape.rect.contains(centre(code)) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("the hit green marks the row");
    assert!(
        code.bounds().unwrap().y0 > f64::from(mark.min.y) + 1.0,
        "premise: a tall row's code cell stands under the row's top ({:?} vs {mark:?})",
        code.bounds().unwrap()
    );
    // The pane's visible top edge, read off the scrolled clip of the row's
    // own text shape; egui lands the scrolled-to rect's top `item_spacing`
    // under it.
    let clip_top = pane_clip_top(&out.shapes, "row_30");
    let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
    let gap = f64::from(mark.min.y) - clip_top;
    assert!(
        (gap - expected).abs() <= 0.5,
        "the mark's top stands at the pane's top: {gap} (the scroll's \
             {expected} expected)"
    );
}

// The mark is the four cells' union: a row tall on its Effect cell alone
// still gets its green over the cell's text, first line to last.
#[test]
fn a_row_jump_marks_a_row_tall_on_its_effect_cell() {
    let dir = TestDir::new("help_roweff");
    let mut section = rows_section();
    section.messages[30].effect = Box::leak("effectwrap ".repeat(40).into_boxed_str());
    let (egui_ctx, _app, out) = jump_to_row_30(dir.path(), section);

    let code = label_bounds(&out.nodes, "row_30").expect("the anchored row's code node");
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
    let mark = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == green && shape.rect.contains(centre(code)) =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("the hit green marks the row");

    // The Effect cell's painted text: its galleys wrapped over the cell's
    // lines, their union's top the first line's and its bottom the last's.
    let mut text = egui::Rect::NOTHING;
    for clipped in &out.shapes {
        if let egui::Shape::Text(shape) = &clipped.shape
            && shape.galley.text().contains("effectwrap")
        {
            text = text.union(egui::Rect::from_min_size(shape.pos, shape.galley.size()));
        }
    }
    assert_ne!(
        text,
        egui::Rect::NOTHING,
        "the Effect cell's text is painted"
    );
    assert!(
        mark.min.y <= text.min.y + 0.5,
        "the mark covers the Effect text's first line ({mark:?} vs {text:?})"
    );
    assert!(
        mark.max.y >= text.max.y - 0.5,
        "the mark covers the Effect text's last line ({mark:?} vs {text:?})"
    );
}

#[test]
fn a_when_cell_link_jumps_to_its_target() {
    let dir = TestDir::new("help_celllink");
    let mut alpha = alpha_section();
    alpha.messages[0].when = "see [the other topic](b#beta-topic) for it";
    let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
    let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a, b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a, calls_b],
    );
    let egui_ctx = test_context();

    // Alpha's chapter opens on `alpha-start`; click its Messages entry, then the
    // link in the first row's When cell.
    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "the other topic"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-topic")),
        "the When cell's link jumped to Beta's topic"
    );
    assert!(has_text(&nodes, "Beta does things."));
}

#[test]
fn a_tree_click_during_search_shows_the_topic() {
    let dir = TestDir::new("help_treeselect");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    let nodes = search_for(&egui_ctx, &mut app, "alpha").nodes;
    assert!(
        has_label(
            &nodes,
            "Alpha › Alpha start › Alpha keeps its TEAMS in a folder."
        ),
        "the results list is up"
    );

    // A click on another topic's tree entry (Beta's open chapter) jumps to it
    // and clears the box.
    click(&egui_ctx, &mut app, entry(&nodes, "Beta more"));
    clock_settled(&egui_ctx, &mut app, 0.5);
    assert!(
        app.help_window.search_text().is_empty(),
        "the tree click cleared the search box"
    );
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-more")),
        "the pane shows the clicked topic"
    );
}

#[test]
fn the_text_column_budget_splits_what_is_left_after_the_short_columns() {
    // A 720-point window's pane yields roughly these inputs: the When and
    // Effect columns split 500 - 80 - 50 - 32 = 338, each 169.
    assert_eq!(
        text_column_width(500.0, 80.0, 50.0, 32.0),
        169.0,
        "(500 - 80 - 50 - 32) / 2"
    );
    // At the floor: the remaining budget goes under 30 points per column and
    // clamps there — (150 - 80 - 50 - 32) is negative, so 60 / 2 = 30.
    assert_eq!(text_column_width(150.0, 80.0, 50.0, 32.0), 30.0, "60 / 2");
}

/// `draw` on a fresh context at `wide` points and then at `narrow`, two
/// frames each — the first is egui's sizing pass — as the root ui's
/// `min_rect().size()` after each width's drawn frames.
fn drawn_size_at_widths(
    wide: f32,
    narrow: f32,
    mut draw: impl FnMut(&mut egui::Ui),
) -> [egui::Vec2; 2] {
    let egui_ctx = test_context();
    let mut sizes = [egui::Vec2::ZERO; 2];
    for (i, points) in [wide, narrow].into_iter().enumerate() {
        for _ in 0..2 {
            egui_ctx
                .run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(points, 600.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        draw(ui);
                        sizes[i] = ui.min_rect().size();
                    },
                )
                .drop_without_applying_deltas();
        }
    }
    sizes
}

#[test]
fn the_catalog_grid_stays_inside_the_panes_width() {
    // AccessKit clips node bounds to the window, so a too-wide grid cannot be
    // caught from the drawn nodes; `ui.min_rect()` reads what the grid laid out.
    // egui offers a grid column other than the last its width in the frame
    // before, and the column cell's minimum cannot shrink it: the same grid
    // is drawn first at 900 points, where the cells fit one line, then at
    // 500, where they must wrap — a cell that kept the wide column would
    // push the grid past the pane.
    let mut section = alpha_section();
    for row in &mut section.messages {
        row.when = "a trigger phrase sized for a wide column";
        row.effect = "an effect phrase sized for a wide column";
    }
    let mut cache = CommonMarkCache::default();
    let [wide, narrow] = drawn_size_at_widths(900.0, 500.0, |ui| {
        messages(ui, &mut cache, &section, None, false);
    });
    assert!(
        narrow.y > wide.y + 15.0,
        "premise: the cells wrap only in the narrow pane: {wide:?} then {narrow:?}"
    );
    assert!(
        narrow.x <= 500.0,
        "the catalog grid is {} wide on a 500-point pane",
        narrow.x
    );
    assert!(
        narrow.x > 499.0,
        "the catalog grid meets the pane's right edge: {} on a 500-point pane",
        narrow.x
    );
}

/// The Compiler chapter's "What goes in an export" table, cut to its
/// header, its rule and the `UniformParameter`, `placeholder_kit` and
/// `referees` rows: a table wider than the pane.
const EXPORTS_TABLE: &str = "\
| File | Replaces |
|---|---|
| `UniformParameter18.bin`, `UniformParameter19.bin` | The kit config file, when no installed CPK has it (PES 2018, and PES 2019 to 2021) |
| `placeholder_kit.dds` | The texture of a kit that has none |
| `referees_fox/`, `referees_prefox/` | The files of the referees CPK, each at its path in it (PES 2018 to 2021, and PES 2015 to 2017) |
";

/// A shell over one chapter `a` ("Compiler") whose one topic "exports"
/// ("What goes in an export") has `body`, for the topic-table tests.
fn table_shell(dir: &std::path::Path, body: &'static str) -> Shell {
    let section = HelpSection {
        title: "Compiler",
        topics: vec![HelpTopic {
            slug: "exports",
            title: "What goes in an export",
            body,
        }],
        messages: Vec::new(),
    };
    let (a, calls_a) = stub_help("a", "Compiler", None, section);
    shell_with(
        test_settings(dir),
        vec![a],
        &[],
        Some(dir.to_path_buf()),
        vec![calls_a],
    )
}

/// The `TextFormat` of the painted text `needle` starts in: the galley
/// section covering the needle's first byte.
fn painted_section_format(
    shapes: &[egui::epaint::ClippedShape],
    needle: &str,
) -> egui::text::TextFormat {
    let shape = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text().contains(needle) => Some(shape),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no painted text {needle:?}"));
    let at = shape
        .galley
        .text()
        .find(needle)
        .expect("the needle is in the galley's text");
    shape
        .galley
        .job
        .format_at_byte(egui::text::ByteIndex(at))
        .clone()
}

/// The topic pane's right edge: the search box's right (the window
/// content's) less the central panel's inner margin, the results rows'
/// own measure of the pane's width.
fn pane_right(egui_ctx: &egui::Context, nodes: &[accesskit::Node]) -> f64 {
    search_box(nodes).bounds().expect("search box bounds").x1
        - f64::from(
            egui::Frame::central_panel(&egui_ctx.style_of(egui_ctx.theme()))
                .inner_margin
                .right,
        )
}

#[test]
fn a_table_rule_allows_colons_and_padding() {
    assert!(is_table_rule("| --- | :-: |"));
    assert!(is_table_rule("|---|---|"));
    assert!(!is_table_rule("| a | b |"));
}

#[test]
fn indented_pipe_lines_still_make_a_table() {
    assert!(is_table("  | a | b |\n  |---|---|\n  | c | d |"));
}

#[test]
fn table_cells_keep_an_empty_cell_inside_the_row() {
    assert_eq!(table_cells("| a |  | c |"), ["a", "", "c"]);
}

#[test]
fn table_column_widths_shares_the_room_the_gap_leaves() {
    // The naturals and the gap fit: each column keeps its natural width.
    assert_eq!(
        table_column_widths(500.0, &[100.0, 200.0], 8.0),
        vec![100.0, 200.0]
    );
    // They do not: the 400 points left after the gap split in the
    // naturals' 3:5 proportion — equal halves or unscaled naturals fail
    // here, and so does a gap left out (153, 255).
    assert_eq!(
        table_column_widths(408.0, &[300.0, 500.0], 8.0),
        vec![150.0, 250.0]
    );
    // The naturals fit only without the gap — 100 + 8 is over 104 — so
    // the 96 points left split evenly; keeping [50, 50] fails here.
    assert_eq!(
        table_column_widths(104.0, &[50.0, 50.0], 8.0),
        vec![48.0, 48.0]
    );
}

#[test]
fn a_code_spans_cell_measures_in_the_monospace_style() {
    let egui_ctx = test_context();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(500.0, 600.0),
        )),
        ..Default::default()
    };
    let mut widths = (0.0, 0.0, 0.0);
    for _ in 0..2 {
        egui_ctx
            .run_ui(input(), |ui| {
                widths = (
                    unwrapped_width(ui, "placeholder_kit.dds", egui::TextStyle::Monospace),
                    unwrapped_width(ui, "placeholder_kit.dds", egui::TextStyle::Body),
                    table_cell_width(ui, "`placeholder_kit.dds`"),
                );
            })
            .drop_without_applying_deltas();
    }
    let (monospace, body, cell) = widths;
    assert_ne!(
        monospace, body,
        "premise: the two styles measure the text differently"
    );
    assert_eq!(
        cell, monospace,
        "a lone code span's cell measures in the monospace style"
    );
}

#[test]
fn a_topic_tables_cells_wrap_inside_the_pane() {
    let dir = TestDir::new("help_topicwrap");
    let Shell { mut app, .. } = table_shell(dir.path(), EXPORTS_TABLE);
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.8).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "exports")));

    let right = pane_right(&egui_ctx, &nodes);
    // The wrapped cell is the `Label` node carrying the whole cell text.
    let cell = label_bounds(&nodes, "The files of the referees CPK")
        .expect("the referees row's Replaces cell")
        .bounds()
        .unwrap();
    let one_line = label_bounds(&nodes, "The texture of a kit that has none")
        .expect("the placeholder row's Replaces cell, one line")
        .bounds()
        .unwrap();
    assert!(
        cell.x1 <= right + 0.5,
        "the Replaces cell ends inside the pane's right edge: {} <= {right}",
        cell.x1
    );
    assert!(
        cell.height() > 1.5 * one_line.height(),
        "the long cell wraps onto several lines: {} vs {}",
        cell.height(),
        one_line.height()
    );
    // Every cell's label stands inside the pane.
    for needle in [
        "File",
        "Replaces",
        "UniformParameter18.bin",
        "UniformParameter19.bin",
        "The kit config file",
        "placeholder_kit.dds",
        "The texture of a kit that has none",
        "referees_fox/",
        "referees_prefox/",
        "The files of the referees CPK",
    ] {
        let bounds = label_bounds(&nodes, needle)
            .unwrap_or_else(|| panic!("the cell {needle:?} is drawn"))
            .bounds()
            .unwrap();
        assert!(
            bounds.x1 <= right + 0.5,
            "the cell {needle:?} ends inside the pane: {} <= {right}",
            bounds.x1
        );
    }
}

#[test]
fn a_shared_table_meets_the_panes_right_edge() {
    // AccessKit gives no node for the grid, and a wrapped cell's label
    // bounds end at its galley's, short of the column's, so the grid's
    // own response rect is read headless — `ui.min_rect()`'s measure in
    // `the_catalog_grid_stays_inside_the_panes_width` — on the topic
    // pane's width at the help window's default size: its right edge is
    // 745 and its left 275, 470 points.
    let egui_ctx = test_context();
    let mut cache = CommonMarkCache::default();
    let input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(470.0, 600.0),
        )),
        ..Default::default()
    };
    let mut edge: f32 = 0.0;
    for _ in 0..2 {
        egui_ctx
            .run_ui(input(), |ui| {
                let (response, _) = table_paragraph(ui, &mut cache, EXPORTS_TABLE);
                edge = response.rect.max.x;
            })
            .drop_without_applying_deltas();
    }
    assert!(
        (edge - 470.0).abs() <= 0.5,
        "the table's right edge meets the pane's: {edge} on a 470-point pane"
    );
}

#[test]
fn a_topic_table_keeps_the_panes_width_past_720() {
    let dir = TestDir::new("help_table720");
    let plain = "A sentence long enough to wrap the paragraph over several lines. ".repeat(20);
    let body = Box::leak(format!("{EXPORTS_TABLE}\n\n{plain}").into_boxed_str());
    let Shell { mut app, .. } = table_shell(dir.path(), body);
    let egui_ctx = test_context();
    let input = |events: Vec<egui::Event>, time: Option<f64>| {
        let mut input = raw_input(events, true, time, None);
        input.screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        ));
        input
    };

    let out = open_help_on_screen(&egui_ctx, &mut app, input);

    // The plain paragraph still wraps at the reading width.
    let paragraph = label_bounds(&out.nodes, "A sentence long enough")
        .and_then(accesskit::Node::bounds)
        .expect("the plain paragraph's bounds");
    assert!(
        paragraph.width() > 700.0 && paragraph.width() <= 720.0,
        "the paragraph wraps at 720: {}",
        paragraph.width()
    );
    // The table keeps the pane's width: its right edge passes 720 points
    // from the pane's left, where a `READING_WIDTH` cap would stop it.
    let cell = label_bounds(&out.nodes, "The files of the referees CPK")
        .and_then(accesskit::Node::bounds)
        .expect("the referees row's Replaces cell");
    assert!(
        cell.x1 - paragraph.x0 > 720.0,
        "the table's right edge passes 720 from the pane's left: {}",
        cell.x1 - paragraph.x0
    );
    assert!(
        cell.x1 <= pane_right(&egui_ctx, &out.nodes) + 0.5,
        "the table keeps the pane's width, not more: {}",
        cell.x1
    );
}

#[test]
fn a_table_header_wider_than_its_share_wraps_inside_the_pane() {
    let dir = TestDir::new("help_headwrap");
    let header = "A header sentence far longer than half the pane's width, \
                      describing everything the first column's cells stand for";
    let body: &'static str = Box::leak(
        format!("| {header} | Note |\n|---|---|\n| alpha cell | beta cell |\n| gamma | delta |\n")
            .into_boxed_str(),
    );
    let Shell { mut app, .. } = table_shell(dir.path(), body);
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let out = clock_settled(&egui_ctx, &mut app, 0.8);
    let nodes = &out.nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "exports")));

    let right = pane_right(&egui_ctx, nodes);
    let bounds = |text: &str| {
        label_bounds(nodes, text)
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("the label {text:?} has bounds"))
    };
    let head = bounds("A header sentence far longer");
    let one_line = bounds("alpha cell");
    assert!(
        head.x1 <= right + 0.5,
        "the header ends inside the pane's right edge: {} <= {right}",
        head.x1
    );
    assert!(
        head.height() > 1.5 * one_line.height(),
        "the header wraps onto several lines: {} vs {}",
        head.height(),
        one_line.height()
    );
    let head_format = painted_section_format(&out.shapes, "A header sentence far longer");
    assert_eq!(
        head_format.color,
        egui_ctx.global_style().visuals.strong_text_color(),
        "the table header's section is strong"
    );

    // egui offers a grid column other than the last its width in the frame
    // before, and the header cell's minimum cannot shrink it: the same kind
    // of table is drawn headless first at 900 points, where the header fits
    // its column's share, then at 500, where it must wrap — a header cell
    // that kept the wide column would push the grid past the pane.
    let narrow_header = "A header sentence sized to fill a wide pane's first \
                        column and wrap a narrow one's";
    let narrow_table = format!(
        "| {narrow_header} | Note |\n|---|---|\n| alpha cell | beta cell |\n| gamma | delta |\n"
    );
    let mut cache = CommonMarkCache::default();
    let [wide, narrow] = drawn_size_at_widths(900.0, 500.0, |ui| {
        table_paragraph(ui, &mut cache, &narrow_table);
    });
    assert!(
        narrow.y > wide.y + 10.0,
        "premise: the header wraps only in the narrow pane: {wide:?} then {narrow:?}"
    );
    assert!(
        narrow.x <= 500.0 && narrow.x > 499.0,
        "the table is {} wide on a 500-point pane",
        narrow.x
    );
}

// A column narrower than egui's 40-point default keeps its text's width:
// an Exit codes table's "Code" column stands at its widest cell, not the
// default, with the grid's item spacing before the next column.
#[test]
fn a_topic_tables_narrow_first_column_keeps_its_text_width() {
    let dir = TestDir::new("help_codecol");
    let Shell { mut app, .. } = table_shell(
        dir.path(),
        "| Code | Meaning |\n|---|---|\n| 0 | Done. |\n| 2 | The run stopped. |\n",
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.8).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "exports")));

    let code = label_bounds(&nodes, "Code")
        .and_then(accesskit::Node::bounds)
        .expect("the Code header's bounds");
    let meaning = label_bounds(&nodes, "Meaning")
        .and_then(accesskit::Node::bounds)
        .expect("the Meaning header's bounds");
    let font = egui::TextStyle::Body.resolve(&egui_ctx.global_style());
    let natural = ["Code", "0", "2"]
        .iter()
        .map(|text| {
            f64::from(
                egui_ctx
                    .fonts_mut(|fonts| {
                        fonts.layout_no_wrap(
                            (*text).to_owned(),
                            font.clone(),
                            egui::Color32::PLACEHOLDER,
                        )
                    })
                    .size()
                    .x,
            )
        })
        .fold(0.0, f64::max);
    assert!(
        natural < 40.0,
        "premise: the Code column's natural width is under 40: {natural}"
    );
    let item = f64::from(egui_ctx.global_style().spacing.item_spacing.x);
    let expected = code.x0 + natural + item;
    assert!(
        (meaning.x0 - expected).abs() <= 1.0,
        "the Meaning header stands at the Code column's right edge: {} vs {expected}",
        meaning.x0
    );
}

#[test]
fn a_table_paragraphs_hit_jumps_and_highlights() {
    let dir = TestDir::new("help_tablehit");
    const FILLER: usize = 40;
    let mut body = "A paragraph before the table.\n\n".repeat(FILLER);
    body.push_str(EXPORTS_TABLE);
    body.push('\n');
    body.push_str(&"A paragraph after the table.\n\n".repeat(30));
    let body: &'static str = Box::leak(body.into_boxed_str());
    let section = HelpSection {
        title: "Compiler",
        topics: vec![
            HelpTopic {
                slug: "start",
                title: "Start",
                body: "Start here.\n",
            },
            HelpTopic {
                slug: "exports",
                title: "What goes in an export",
                body,
            },
        ],
        messages: Vec::new(),
    };
    let (a, calls_a) = stub_help("a", "Compiler", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    // The jump starts on the chapter's first topic and the table stands
    // below the fold, so the pane must scroll to the hit.
    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "placeholder_kit",
        "Compiler › What goes in an export › placeholder_kit.dds: The texture of a kit that has none",
    );
    assert_eq!(
        app.help_window.highlight(),
        (Some(FILLER), None),
        "the table's paragraph is the highlight"
    );

    let cell_node = label_bounds(&out.nodes, "The texture of a kit that has none")
        .expect("the placeholder row's Replaces cell");
    let at = centre(cell_node);
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
    let hit_format = painted_section_format(&out.shapes, "placeholder_kit.dds");
    assert_eq!(
        hit_format.background, green,
        "the hit's code span paints on the hit green"
    );

    // The highlighted table still wraps inside the pane: a highlight arm
    // that kept the plain viewer would run the cells past its edge.
    let right = pane_right(&egui_ctx, &out.nodes);
    let wrapped_node = label_bounds(&out.nodes, "The files of the referees CPK")
        .expect("the referees row's Replaces cell");
    let wrapped = wrapped_node.bounds().unwrap();
    let one_line = cell_node.bounds().unwrap();
    assert!(
        wrapped.x1 <= right + 0.5,
        "the highlighted table's cell ends inside the pane: {} <= {right}",
        wrapped.x1
    );
    assert!(
        wrapped.height() > 1.5 * one_line.height(),
        "the highlighted cell still wraps: {} vs {}",
        wrapped.height(),
        one_line.height()
    );

    // The hit's top stands at the pane's top: the pane's visible top edge
    // read off the scrolled clip of the table's own text, the hit frame's
    // top the scroll's `item_spacing` under it.
    let clip_top = pane_clip_top(&out.shapes, "placeholder_kit.dds");
    let frame = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                Some(shape)
            }
            _ => None,
        })
        .expect("the hit green fills behind the table");
    let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
    let gap = f64::from(frame.rect.min.y) - clip_top;
    assert!(
        (gap - expected).abs() <= 0.5,
        "the hit's top stands at the pane's top: {gap} (the scroll's {expected} expected)"
    );
}

#[test]
fn a_wide_code_is_not_wrapped() {
    let dir = TestDir::new("help_codewidth");
    let mut section = alpha_section();
    section.messages[0].code = "a_very_long_message_code_with_forty_characters_x";
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let code = label_bounds(&nodes, "a_very_long_message_code_with_forty_characters_x")
        .expect("the code node");
    assert!(
        code.bounds().unwrap().height() < 20.0,
        "the code is one line tall: {}",
        code.bounds().unwrap().height()
    );
}

#[test]
fn catalog_cells_render_markdown_not_its_source() {
    let dir = TestDir::new("help_markup");
    let mut section = alpha_section();
    section.messages[0].when = "has **bold** and `code` inside";
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let out = clock_settled(&egui_ctx, &mut app, 0.5);
    let nodes = &out.nodes;
    assert!(has_text(nodes, "bold"), "the strong text is drawn");
    assert!(has_text(nodes, "code"), "the code span is drawn");
    let bold = painted_section_format(&out.shapes, "bold");
    assert_eq!(
        bold.color,
        egui_ctx.global_style().visuals.strong_text_color(),
        "the bold cell's section is strong"
    );
    let code = painted_section_format(&out.shapes, "code");
    assert_eq!(
        code.font_id.family,
        egui::FontFamily::Monospace,
        "the backticked cell's section is monospace"
    );
    assert!(
        !has_text(nodes, "**"),
        "the markup is rendered, not shown: {nodes:?}"
    );
    assert!(!has_text(nodes, "`"), "no backtick reaches the screen");
}

// A fixed-width panel shows no resize edge (the draft's plain edge): the tree
// column is `exact_size(220)`, so resting the pointer on its right edge leaves
// the default cursor and registers no splitter.
#[test]
fn the_tree_panels_fixed_width_edge_shows_no_resize_cursor() {
    let dir = TestDir::new("help_tree_edge");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let out = clock_settled(&egui_ctx, &mut app, 0.5);

    // The panel's right edge: the window's content left (the search box spans
    // the content width, so its own left edge is the panel's) plus the panel's
    // exact 220 points; the height is inside the window, below the tree's
    // entries and above the window's own bottom edge.
    let content_left = search_box(&out.nodes)
        .bounds()
        .expect("the search box carries bounds")
        .x0;
    let window_bottom = help_window_node(&out.nodes)
        .expect("the help window is drawn")
        .bounds()
        .expect("the window carries bounds")
        .y1;
    let edge = egui::pos2((content_left + 220.0) as f32, (window_bottom - 40.0) as f32);
    frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(edge)],
        true,
    );
    let out = clock_settled(&egui_ctx, &mut app, 0.3);
    assert_eq!(
        out.platform.cursor_icon,
        egui::CursorIcon::Default,
        "the fixed-width edge is not a resize handle"
    );
    // The resizable window's own edges register splitters too ("Resize window
    // …"); the panel's is the one labeled "Resize panel".
    assert!(
        !out.nodes
            .iter()
            .any(|node| node.role() == Role::Splitter && node.label() == Some("Resize panel")),
        "a fixed-width panel registers no splitter"
    );
}

/// A chapter carrying the longest topic name a tool has: the Save
/// editor's `The team view and the Team menu`
/// (`crates/tools/save_editor/src/lib.rs`), under the Save editor's own
/// title.
fn terminal_section() -> HelpSection {
    HelpSection {
        title: "Save editor",
        topics: vec![HelpTopic {
            slug: "team",
            title: "The team view and the Team menu",
            body: "Run it from a terminal.\n",
        }],
        messages: vec![CatalogRow {
            code: "team_info",
            severity: "Info",
            when: "the team view opens",
            effect: "it lists the team",
        }],
    }
}

// The tree is 220 points wide, its padding included (the drafts'
// `.help-tree`), so the longest chapter and topic names show whole: the
// panel's separator line stands 220 right of the content's left edge,
// and both names end left of it.
#[test]
fn the_tree_is_220_points_wide_and_holds_the_longest_names() {
    let dir = TestDir::new("help_tree_width");
    let (tool, calls) = stub_help("save-editor", "Save editor", None, terminal_section());
    let shell = shell_with(
        test_settings(dir.path()),
        vec![tool],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls],
    );
    shell.ctx.switch_to_tool("save-editor");
    let Shell { mut app, .. } = shell;
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    clock_settled(&egui_ctx, &mut app, 0.4);
    let out = frame_after(&egui_ctx, &mut app, 0.5);
    let content_left = search_box(&out.nodes)
        .bounds()
        .expect("the search box carries bounds")
        .x0;
    let separator = egui_ctx
        .style_of(egui_ctx.theme())
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let edge = tree_right_edge(&out, separator);
    for (role, label) in [
        (Role::DisclosureTriangle, "First run and data location"),
        (Role::Button, "The team view and the Team menu"),
    ] {
        let bounds = out
            .nodes
            .iter()
            .find(|node| node.role() == role && node.label() == Some(label))
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("no tree entry {label:?}"));
        assert!(
            bounds.x0 >= content_left && bounds.x1 <= edge,
            "{label:?} ends at {} past the tree's edge at {edge}",
            bounds.x1
        );
        for shape in out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if shape.galley.text().contains(label) && f64::from(shape.pos.x) < edge =>
                {
                    Some(shape)
                }
                _ => None,
            })
        {
            assert!(!shape.galley.elided, "{label:?}'s tree galley is elided");
        }
        // The painted text ends left of the edge too, wrapped or not:
        // the galleys starting left of it (the topic pane's own copy of
        // the title starts right of it and is not the tree's).
        let text_right = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if shape.galley.text().contains(label) && f64::from(shape.pos.x) < edge =>
                {
                    Some(f64::from(shape.pos.x) + f64::from(shape.galley.size().x))
                }
                _ => None,
            })
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            text_right > f64::NEG_INFINITY && text_right <= edge,
            "{label:?}'s painted text ends at {text_right} past the tree's edge at {edge}"
        );
    }
    assert!(
        (edge - content_left - 220.0).abs() <= 1.0,
        "the tree's width: {}",
        edge - content_left
    );
}

// A tree row is not a control, but the selection blue never fills
// without its edge: the shown entry's blue is stroked in the fill's
// `edge_color` at rest — the Messages entry's too, picked by
// `shown_messages` rather than a topic index.
#[test]
fn the_shown_topics_row_draws_its_blue_with_its_edge() {
    let dir = TestDir::new("help_tree_row_edge");
    let (tool, calls) = stub_help("save-editor", "Save editor", None, terminal_section());
    let shell = shell_with(
        test_settings(dir.path()),
        vec![tool],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls],
    );
    shell.ctx.switch_to_tool("save-editor");
    let Shell { mut app, .. } = shell;
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let before = clock_settled(&egui_ctx, &mut app, 0.5);
    // A written topic is shown: the Messages entry is not picked, so its
    // row paints no selection edge.
    let messages = before
        .nodes
        .iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("Messages"))
        .and_then(accesskit::Node::bounds)
        .expect("the Messages row");
    let rest_edge = crate::theme::edge_color(
        &egui_ctx.global_style().visuals,
        egui_ctx.global_style().visuals.selection.bg_fill,
    );
    let strokes: Vec<egui::Stroke> = before
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (f64::from(shape.rect.min.x) - messages.x0).abs() <= 2.0
                    && (f64::from(shape.rect.min.y) - messages.y0).abs() <= 2.0
                    && (f64::from(shape.rect.max.x) - messages.x1).abs() <= 2.0
                    && (f64::from(shape.rect.max.y) - messages.y1).abs() <= 2.0 =>
            {
                Some(shape.stroke)
            }
            _ => None,
        })
        .filter(|stroke| !stroke.is_empty())
        .collect();
    assert!(
        !strokes.contains(&egui::Stroke::new(1.0, rest_edge)),
        "the unshown Messages row paints no selection edge: {strokes:?}"
    );
    let nodes = before.nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    clock_settled(&egui_ctx, &mut app, 0.4);
    // The click leaves the pointer on the row, whose edge paints only at
    // rest: move it off before the measured frame.
    frame(
        &egui_ctx,
        &mut app,
        vec![egui::Event::PointerMoved(egui::pos2(4.0, 4.0))],
        true,
    );
    let out = idle(&egui_ctx, &mut app, 2);
    assert_eq!(
        app.help_window.showing(),
        Some(("save-editor", "messages")),
        "premise: the Messages entry is the shown one"
    );
    let topic = out
        .nodes
        .iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("Messages"))
        .and_then(accesskit::Node::bounds)
        .expect("the Messages row");
    let blue = egui_ctx.global_style().visuals.selection.bg_fill;
    let edge = crate::theme::edge_color(&egui_ctx.global_style().visuals, blue);
    let over: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (f64::from(shape.rect.min.x) - topic.x0).abs() <= 2.0
                    && (f64::from(shape.rect.min.y) - topic.y0).abs() <= 2.0
                    && (f64::from(shape.rect.max.x) - topic.x1).abs() <= 2.0
                    && (f64::from(shape.rect.max.y) - topic.y1).abs() <= 2.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect();
    assert!(
        over.iter().any(|shape| shape.fill == blue),
        "the shown topic's blue frame: {over:?}"
    );
    let strokes: Vec<egui::Stroke> = over
        .iter()
        .map(|shape| shape.stroke)
        .filter(|stroke| !stroke.is_empty())
        .collect();
    assert_eq!(
        strokes,
        [egui::Stroke::new(1.0, edge)],
        "the blue's edge painted over the row"
    );
}

// The draft's `.help-tree .sel { display: block }`: every tree entry is the
// collapsing body's whole width, so the shown one's blue runs across the
// tree and an unselected entry's response rect is the same span.
#[test]
fn every_tree_entry_spans_the_bodys_width() {
    let dir = TestDir::new("help_tree_span");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    clock_settled(&egui_ctx, &mut app, 0.4);
    let out = frame_after(&egui_ctx, &mut app, 0.5);
    let bounds = |label: &str| {
        out.nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some(label))
            .and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("no tree entry {label:?}"))
    };
    // Beta's chapter entries: "Beta topic" is the shown (selected) one,
    // "Beta more" and "Messages" are not; all span the body's width, which
    // ends the panel's inner margin (8, and the separator line's own half
    // point) inside the separator.
    let shown = bounds("Beta topic");
    let separator = egui_ctx
        .style_of(egui_ctx.theme())
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let body_right = tree_right_edge(&out, separator) - 8.5;
    for label in ["Beta topic", "Beta more", "Messages"] {
        let entry = bounds(label);
        assert!(
            (entry.x0 - shown.x0).abs() <= 0.5 && (entry.x1 - shown.x1).abs() <= 0.5,
            "{label:?} spans the body's width as the shown entry's: {entry:?} vs {shown:?}"
        );
        assert!(
            (entry.x1 - body_right).abs() <= 1.0,
            "{label:?} reaches the body's right edge: {} vs {body_right}",
            entry.x1
        );
    }

    // The shown entry's blue fill covers the same span (the blue's rect
    // over the entry's bounds, as the selected-row test reads it).
    let blue = egui_ctx.global_style().visuals.selection.bg_fill;
    let over: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (f64::from(shape.rect.min.x) - shown.x0).abs() <= 2.0
                    && (f64::from(shape.rect.min.y) - shown.y0).abs() <= 2.0
                    && (f64::from(shape.rect.max.x) - shown.x1).abs() <= 2.0
                    && (f64::from(shape.rect.max.y) - shown.y1).abs() <= 2.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect();
    assert!(
        over.iter().any(|shape| shape.fill == blue),
        "the shown entry's blue spans the body's width: {over:?}"
    );
    let edge = crate::theme::edge_color(&egui_ctx.global_style().visuals, blue);
    let strokes: Vec<egui::Stroke> = over
        .iter()
        .map(|shape| shape.stroke)
        .filter(|stroke| !stroke.is_empty())
        .collect();
    assert_eq!(
        strokes,
        [egui::Stroke::new(1.0, edge)],
        "the blue's edge painted over the body's span"
    );
}

/// Each theme with its search-hit green, written out rather than read from
/// the palette, so a lookup that ignores the theme fails.
const HIT_GREENS: [(crate::settings::Theme, egui::Color32); 2] = [
    (
        crate::settings::Theme::Dark,
        egui::Color32::from_rgb(0x2a, 0x3a, 0x1e),
    ),
    (
        crate::settings::Theme::Light,
        egui::Color32::from_rgb(0xa7, 0xdb, 0x80),
    ),
];

// A search jump's mark is the drafts' highlight green, not the selection
// blue, which marks a choice: each theme's own value, the frame's corner
// radius read from the style as the catalog row's mark's is.
#[test]
fn a_search_jump_fills_the_paragraph_in_the_hit_green() {
    let dir = TestDir::new("help_parahit");
    let mut window_fills = Vec::new();
    for (theme, green) in HIT_GREENS {
        let Shell {
            mut app, settings, ..
        } = help_shell(dir.path());
        settings.lock().unwrap().common.theme = theme;
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "TeAmS",
            "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(0), None),
            "premise: the jump marked the paragraph"
        );

        let paragraph = label_bounds(&out.nodes, "Alpha keeps its TEAMS")
            .expect("the jumped-to paragraph's node");
        let at = centre(paragraph);
        let fills = |colour| {
            out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => shape.fill == colour && shape.rect.contains(at),
                _ => false,
            })
        };
        let mark = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                    Some(shape)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("the hit green fills a rect over the paragraph ({theme:?})"));
        let radius = egui_ctx
            .global_style()
            .visuals
            .widgets
            .noninteractive
            .corner_radius;
        assert_ne!(
            radius,
            egui::CornerRadius::ZERO,
            "premise: the style's corner radius is non-zero"
        );
        assert_eq!(
            mark.corner_radius, radius,
            "the hit frame's corners ({theme:?})"
        );
        assert!(
            fills(green),
            "the hit green fills a rect over the paragraph ({theme:?})"
        );
        assert!(
            !fills(egui_ctx.global_style().visuals.selection.bg_fill),
            "the selection blue does not mark a search hit ({theme:?})"
        );
        window_fills.push(egui_ctx.global_style().visuals.window_fill);
    }
    assert_ne!(
        window_fills[0], window_fills[1],
        "premise: the two themes' window fills differ"
    );
}

// A code block's own background is `extreme_bg_color`, painted over the
// hit's frame: inside the mark it takes the hit green too, so the block's
// text still stands on green.
#[test]
fn a_search_jump_marks_a_fenced_blocks_text_on_the_hit_green() {
    let dir = TestDir::new("help_fencehit");
    for (theme, green) in HIT_GREENS {
        let mut section = beta_section();
        section.topics[0].body = "Run it:\n\n```text\nUTW save-editor export-toml\n```\n";
        let (b, calls_b) = stub_help("b", "Beta", None, section);
        let Shell {
            mut app, settings, ..
        } = shell_with(
            test_settings(dir.path()),
            vec![b],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_b],
        );
        settings.lock().unwrap().common.theme = theme;
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "export-toml",
            "Beta › Beta topic › UTW save-editor export-toml",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(1), None),
            "premise: the jump marked the fenced paragraph ({theme:?})"
        );

        // The block's text: the monospace galley holding the command, in the
        // topic pane (the results list's label holds it too, in body text).
        let (text_index, text_rect) = out
            .shapes
            .iter()
            .enumerate()
            .find_map(|(index, clipped)| match &clipped.shape {
                egui::Shape::Text(shape)
                    if shape.galley.text().contains("UTW save-editor export-toml")
                        && shape.galley.job.sections.iter().any(|section| {
                            section.format.font_id.family == egui::FontFamily::Monospace
                        }) =>
                {
                    Some((
                        index,
                        egui::Rect::from_min_size(shape.pos, shape.galley.size()),
                    ))
                }
                _ => None,
            })
            .expect("the block's text is painted");
        let at = text_rect.center();
        // The topmost filled rect painted under the text and holding the
        // point: the block's own background.
        let under = out.shapes[..text_index]
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill != egui::Color32::TRANSPARENT && shape.rect.contains(at) =>
                {
                    Some(shape.fill)
                }
                _ => None,
            })
            .expect("a filled rect lies under the block's text at its centre");
        assert_eq!(
            under, green,
            "the block's background is the hit green ({theme:?})"
        );
    }
}

// The catalog row's mark is the same green, opaque and painted under the
// row's text (the shapes are in paint order: a lower index is under), on
// each theme's own value.
#[test]
fn a_row_jump_marks_the_row_in_the_hit_green_under_its_text() {
    let dir = TestDir::new("help_rowhit");
    let mut window_fills = Vec::new();
    for (theme, green) in HIT_GREENS {
        let Shell {
            mut app, settings, ..
        } = help_shell(dir.path());
        settings.lock().unwrap().common.theme = theme;
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "beta_warn",
            "Beta › Messages › beta_warn: beta warns",
        );
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("beta_warn")),
            "premise: the jump marked the row"
        );

        let row = label_bounds(&out.nodes, "beta_warn").expect("the marked row's code cell");
        let at = centre(row);
        let mut fill_index = None;
        let mut text_index = None;
        for (index, clipped) in out.shapes.iter().enumerate() {
            match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                    fill_index.get_or_insert(index);
                }
                egui::Shape::Text(shape) if shape.galley.text() == "beta_warn" => {
                    text_index.get_or_insert(index);
                }
                _ => {}
            }
        }
        let fill_index =
            fill_index.unwrap_or_else(|| panic!("the hit green fills the row ({theme:?})"));
        let text_index = text_index.expect("the row's code text is drawn");
        assert!(
            fill_index < text_index,
            "the mark is painted under the row's text: shape {fill_index} before \
                 {text_index} ({theme:?})"
        );
        window_fills.push(egui_ctx.global_style().visuals.window_fill);
    }
    assert_ne!(
        window_fills[0], window_fills[1],
        "premise: the two themes' window fills differ"
    );
}

// The hit's green reaches a Messages row's code spans: the hit row's span
// paints on the hit colour inside its own cell scope, and the same span in
// a row that is not the hit keeps `code_bg_color`.
#[test]
fn a_row_hits_code_span_keeps_the_hit_green_only_on_the_hit_row() {
    let dir = TestDir::new("help_rowcodespan");
    let mut section = alpha_section();
    section.messages[0].when = "when `span` here";
    section.messages[1].when = "when `span` there";
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "span",
        "Alpha › Messages › alpha_info: when span here",
    );
    assert_eq!(
        app.help_window.highlight(),
        (None, Some("alpha_info")),
        "premise: the jump marked the row"
    );
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
    let code_bg = egui_ctx.global_style().visuals.code_bg_color;
    let backgrounds: Vec<egui::Color32> = out
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text().contains("span") => {
                let at = shape.galley.text().find("span").expect("span in galley");
                Some(
                    shape
                        .galley
                        .job
                        .format_at_byte(egui::text::ByteIndex(at))
                        .background,
                )
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        backgrounds.len(),
        2,
        "the hit and the other row each paint one span: {backgrounds:?}"
    );
    assert!(
        backgrounds.contains(&green),
        "the hit row's span is the hit green: {backgrounds:?}"
    );
    assert!(
        backgrounds.contains(&code_bg),
        "the other row's span keeps code_bg_color: {backgrounds:?}"
    );
}

// The Messages row's mark spans its columns: a row whose Effect cell is a
// short phrase still fills to the pane's right edge, the cell's column
// width counted, not the text's.
#[test]
fn a_row_jump_marks_a_short_effects_row_to_the_panes_edge() {
    let dir = TestDir::new("help_rowedge");
    let mut section = alpha_section();
    section.messages = vec![CatalogRow {
        code: "short_code",
        severity: "Info",
        when: "when it happens",
        effect: "Nothing to do.",
    }];
    let (a, calls_a) = stub_help("a", "Alpha", None, section);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "nothing",
        "Alpha › Messages › short_code: Nothing to do.",
    );
    assert_eq!(
        app.help_window.highlight(),
        (None, Some("short_code")),
        "premise: the jump marked the row"
    );
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
    let code = label_bounds(&out.nodes, "short_code").expect("the marked row's code cell");
    let at = centre(code);
    let mark = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("the hit green fills the row");
    let right = pane_right(&egui_ctx, &out.nodes);
    assert!(
        (right - f64::from(mark.max.x)).abs() <= 3.0,
        "the mark reaches the pane's right edge: {} vs {right}",
        mark.max.x
    );
}

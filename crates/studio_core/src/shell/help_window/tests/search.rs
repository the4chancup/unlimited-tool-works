//! The help window's search: what counts as a query and what a result row looks like.

use super::*;

// A query of spaces alone is no query: the window keeps showing the topic it
// was asked for instead of an empty results pane that claims nothing matches.
#[test]
fn a_search_of_spaces_alone_leaves_the_topic_up() {
    let dir = TestDir::new("help_spaces");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    // `search_for` opens the help itself: F1, the settle, the box's focus
    // and the three spaces typed as one event.
    let nodes = search_for(&egui_ctx, &mut app, "   ").nodes;
    assert_eq!(
        app.help_window.search_text(),
        "   ",
        "the box holds the three spaces"
    );
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-topic")),
        "the topic stays up under a spaces-only query"
    );
    assert!(
        has_text(&nodes, "Beta does things."),
        "the topic body is drawn"
    );
    assert!(
        !has_text(&nodes, "Nothing matches."),
        "spaces alone match nothing to report"
    );
}

// Whitespace around a query is not part of it: a padded query returns the same
// hits the bare one does, for catalog cells and for topic text alike.
#[test]
fn a_padded_query_finds_what_the_bare_one_does() {
    let chapters = sections();
    for query in ["a_code", "alpha writes"] {
        let bare = search(&chapters, query);
        let padded = search(&chapters, &format!("  {query}  "));
        let bare_labels: Vec<_> = bare.iter().map(|r| r.label.clone()).collect();
        let padded_labels: Vec<_> = padded.iter().map(|r| r.label.clone()).collect();
        assert_eq!(
            padded_labels, bare_labels,
            "\"{query}\" padded finds the same hits as bare"
        );
        assert!(!bare_labels.is_empty(), "premise: \"{query}\" hits");
    }
}

/// The first result of a search for the text that all of [`rows_section`]'s rows hold.
const FIRST_RESULT: &str = "Beta › Messages › row_00: when it happens";

/// Scrolls the right pane down by `points` with the pointer over it, and waits
/// the scroll out. Returns the settled frame's nodes.
fn scroll_pane(
    egui_ctx: &egui::Context,
    app: &mut StudioApp,
    nodes: &[accesskit::Node],
    points: f32,
) -> Vec<accesskit::Node> {
    let scroll = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -points),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Wheel,
    };
    let window = help_window_node(nodes).expect("the help window is drawn");
    let over = egui::Event::PointerMoved(centre(window));
    frame(egui_ctx, app, vec![over, scroll], true);
    clock_settled(egui_ctx, app, 0.5).nodes
}

/// `text` typed in the search box over what it holds, or nothing left in it
/// when `text` is empty. Returns the settled frame's nodes.
fn type_over(egui_ctx: &egui::Context, app: &mut StudioApp, text: &str) -> Vec<accesskit::Node> {
    let select_all = egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let typed = if text.is_empty() {
        key(egui::Key::Backspace, true)
    } else {
        egui::Event::Text(text.to_owned())
    };
    frame(egui_ctx, app, vec![select_all, typed], true);
    clock_settled(egui_ctx, app, 0.5).nodes
}

/// The top of the first result.
fn first_result_y(nodes: &[accesskit::Node]) -> f64 {
    entry(nodes, FIRST_RESULT)
        .bounds()
        .expect("a result has bounds")
        .y0
}

// The results scroll on their own: each new search starts at its top wherever
// the topic or the last results stood, its place then holds while nothing is
// typed, and the emptied box brings the topic back where it was.
// ST-HELP-02
#[test]
fn a_search_starts_at_its_top_and_leaves_the_topic_where_it_stood() {
    let dir = TestDir::new("help_results_place");
    let Shell { mut app, .. } = stub_shell(dir.path(), "b", "Beta", rows_section());
    let egui_ctx = test_context();
    let app = &mut app;
    frame(&egui_ctx, app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, app, 0.5).nodes;
    click(&egui_ctx, app, entry(&nodes, "Messages"));
    let nodes = clock_settled(&egui_ctx, app, 0.5).nodes;
    let row_y = |nodes: &[accesskit::Node]| {
        let row = label_bounds(nodes, "row_30").expect("the catalog's row");
        row.bounds().expect("a label has bounds").y0
    };
    let unscrolled = row_y(&nodes);
    let nodes = scroll_pane(&egui_ctx, app, &nodes, 300.0);
    let topic_place = row_y(&nodes);
    assert!(
        (unscrolled - topic_place - 300.0).abs() < 0.5,
        "premise: the topic is scrolled halfway: {unscrolled} to {topic_place}"
    );

    click(&egui_ctx, app, search_box(&nodes));
    let nodes = type_over(&egui_ctx, app, "happens");
    let top = first_result_y(&nodes);
    assert!(
        top >= pane_top(&nodes),
        "the results start at their top: {top}"
    );

    let nodes = scroll_pane(&egui_ctx, app, &nodes, 200.0);
    assert!(
        (top - first_result_y(&nodes) - 200.0).abs() < 0.5,
        "the results scroll, and keep their place"
    );
    let nodes = type_over(&egui_ctx, app, "happen");
    assert_eq!(first_result_y(&nodes), top, "another search, at its top");

    scroll_pane(&egui_ctx, app, &nodes, 200.0);
    let nodes = type_over(&egui_ctx, app, "");
    assert!(
        (row_y(&nodes) - topic_place).abs() < 0.5,
        "the topic stands where it was"
    );
    let nodes = type_over(&egui_ctx, app, "happen");
    assert_eq!(
        first_result_y(&nodes),
        top,
        "the same text typed again is a new search"
    );
}

// The help is searched when the box's text changes, not at every frame: a
// result struck from the kept list stays away while the pointer moves over the
// others, and one more letter lists it again.
#[test]
fn the_search_runs_once_per_text() {
    let dir = TestDir::new("help_search_once");
    let Shell { mut app, .. } = stub_shell(dir.path(), "b", "Beta", rows_section());
    let egui_ctx = test_context();
    let app = &mut app;
    let mut nodes = search_for(&egui_ctx, app, "happen").nodes;
    let over = centre(entry(&nodes, "Beta › Messages › row_05: when it happens"));
    for text in ["happen", "happens"] {
        assert_eq!(app.help_window.search_text(), text);
        assert!(has_label(&nodes, FIRST_RESULT), "{text:?} is searched");
        app.help_window.results.remove(0);
        for step in 0..10 {
            let at = over + egui::vec2(0.0, step as f32);
            let moved = vec![egui::Event::PointerMoved(at)];
            nodes = frame(&egui_ctx, app, moved, true).nodes;
            assert!(
                !has_label(&nodes, FIRST_RESULT),
                "{text:?} is searched again at frame {step}"
            );
        }
        nodes = type_over(&egui_ctx, app, "happens");
    }
}

// A code cell matches whatever its letter case: a row coded `Foo_Bar` answers
// a query for `foo_bar`, and only through its code, never through its text.
#[test]
fn a_code_matches_whatever_its_letter_case() {
    let chapters = vec![(
        "c",
        HelpSection {
            title: "Compiler",
            topics: vec![],
            messages: vec![CatalogRow {
                code: "Foo_Bar",
                severity: "Info",
                when: "a trigger",
                effect: "an effect",
            }],
        },
    )];

    let hits = search(&chapters, "foo_bar");
    assert_eq!(hits.len(), 1, "the lower-case code finds the row");
    assert_eq!(hits[0].code, Some("Foo_Bar"));
    assert_eq!(hits[0].label, "Compiler › Messages › Foo_Bar: a trigger");

    // No cell of the searched row carries the code's letters: the match is
    // the code's own, case folded, not a cell's.
    let row = &chapters[0].1.messages[0];
    for cell in [row.severity, row.when, row.effect] {
        assert!(
            !plain_text(cell).to_lowercase().contains("foo_bar"),
            "premise: {cell:?} does not contain the query"
        );
    }
}

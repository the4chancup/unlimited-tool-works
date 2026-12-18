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

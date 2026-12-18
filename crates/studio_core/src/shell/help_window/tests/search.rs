//! The help window's search: what counts as a query and what a result row looks like.

use super::*;

// A query of spaces alone is no query: the window keeps showing the topic it
// was asked for instead of an empty results pane that claims nothing matches.
#[test]
fn a_search_of_spaces_alone_leaves_the_topic_up() {
    let dir = TestDir::new("help_spaces");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    clock_settled(&egui_ctx, &mut app, 0.3);

    let nodes = search_for(&egui_ctx, &mut app, "   ").nodes;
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

// A result row is a plain button: it never paints the selection fill a chosen
// row would, so the list does not look like it has a current item.
#[test]
fn a_result_row_is_not_drawn_selected() {
    let dir = TestDir::new("help_rowfill");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    let out = search_for(&egui_ctx, &mut app, "alpha");
    let nodes = &out.nodes;
    let row = entry(
        nodes,
        "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
    )
    .bounds()
    .expect("the result row's bounds");
    let row = egui::Rect::from_min_max(
        egui::pos2(row.x0 as f32, row.y0 as f32),
        egui::pos2(row.x1 as f32, row.y1 as f32),
    );
    let selection_fill = egui_ctx.global_style().visuals.selection.bg_fill;

    let mut painted = false;
    for clipped in &out.shapes {
        if let egui::Shape::Rect(shape) = &clipped.shape
            && shape.fill == selection_fill
            && row.expand(2.0).contains(shape.rect.center())
        {
            painted = true;
        }
    }
    assert!(!painted, "no result row paints the selection fill");
}

// Padded spaces are not part of the match: the scroll lands on the same line a
// bare query would centre on, not flung to the paragraph's top.
#[test]
fn a_padded_search_still_centres_a_tall_paragraph_s_match() {
    let dir = TestDir::new("help_padded_scroll");
    let Shell { mut app, .. } = list_shell(&dir);
    let egui_ctx = test_context();

    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "  item 70 of  ",
        "Long › Long topic › item 70 of the list",
    );
    let nodes = &out.nodes;

    assert_eq!(
        app.help_window.needle(),
        Some("item 70 of"),
        "the padded query trims to the needle the bare one uses"
    );

    // The matching line stands whole inside the pane, as the bare query's
    // does in `a_tall_paragraphs_hit_scrolls_to_the_matching_line`.
    let pane = out
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "item 70 of the list" => {
                Some(clipped.clip_rect)
            }
            _ => None,
        })
        .expect("item 70 is painted in the pane");
    let clip_top = f64::from(pane.top());
    let line = label_bounds(nodes, "item 70 of the list")
        .expect("the matching line's node")
        .bounds()
        .unwrap();
    assert!(
        line.y0 >= clip_top && line.y1 <= f64::from(pane.bottom()),
        "item 70 ({:.1}-{:.1}) stands inside the pane {pane:?}",
        line.y0,
        line.y1
    );

    // The paragraph's mark still reaches above the pane's top: the padded
    // query centres the hit rather than flinging the paragraph to the top.
    let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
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
        "the paragraph's mark reaches above the pane's top ({:.1} vs {clip_top})",
        f64::from(mark.top())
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

    // No cell carries the code's letters: the match is the code's own, case
    // folded, not a cell's.
    for cell in ["a trigger", "an effect", "Info"] {
        assert!(
            !cell.to_lowercase().contains("foo_bar"),
            "premise: {cell:?} does not contain the query"
        );
    }
}

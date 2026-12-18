//! The help window's navigation: in-doc links and reopening.

use super::*;

/// A chapter whose first topic links `[the messages](a#messages)` to its own
/// Messages topic, which exists because the chapter has catalog rows.
fn messages_link_section() -> HelpSection {
    HelpSection {
        title: "Alpha",
        topics: vec![HelpTopic {
            slug: "alpha-start",
            title: "Alpha start",
            body: "Alpha writes TEAMS.\n\nSee [the messages](a#messages) for the catalog.\n",
        }],
        messages: vec![CatalogRow {
            code: "alpha_info",
            severity: "Info",
            when: "alpha informs",
            effect: "alpha notes",
        }],
    }
}

// A topic body may link to its chapter's Messages topic the way it links to
// another topic: the click opens the catalog, not a URL.
#[test]
fn a_link_to_a_chapter_s_messages_opens_its_messages_topic() {
    let dir = TestDir::new("help_msglink");
    let (a, calls_a) = stub_help("a", "Alpha", None, messages_link_section());
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    app.ctx.switch_to_tool("a");
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));

    click(&egui_ctx, &mut app, entry(&nodes, "the messages"));
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("a", "messages")),
        "the in-doc link jumped to the Messages topic"
    );
    assert!(has_text(&nodes, "alpha_info"), "the catalog is drawn");
}

// A search's results belong to the open window only: closing and reopening
// starts on the requested topic with an empty box, not the stale results.
#[test]
fn a_reopened_window_shows_its_topic_not_the_last_search() {
    let dir = TestDir::new("help_reopen");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    let nodes = search_for(&egui_ctx, &mut app, "alpha").nodes;
    assert!(
        has_label(
            &nodes,
            "Alpha › Alpha start › Alpha keeps its TEAMS in a folder."
        ),
        "premise: the results list is up"
    );

    click(&egui_ctx, &mut app, entry(&nodes, "Close window"));
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        help_window_node(&nodes).is_none(),
        "the × closed the window"
    );

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert_eq!(
        app.help_window.showing(),
        Some(("b", "beta-topic")),
        "the reopen landed on the active tool's first topic"
    );
    assert!(
        app.help_window.search_text().is_empty(),
        "the reopen cleared the search box"
    );
    assert!(
        has_text(&nodes, "Beta does things."),
        "the topic is drawn, not the old results"
    );
    assert!(
        !has_text(&nodes, "Nothing matches."),
        "no results pane stands over the topic"
    );
}

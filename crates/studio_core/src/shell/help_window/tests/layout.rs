//! The help window's layout: its frame, its panes and its headings.

use super::*;
use crate::widgets::test_support::click_at;

/// The `TextFormat` at `text`'s first byte as painted in the topic pane —
/// right of `pane_left`, which rules out the tree's entry of the same words.
fn pane_text_format(
    shapes: &[egui::epaint::ClippedShape],
    text: &str,
    pane_left: f64,
) -> egui::text::TextFormat {
    let shape = shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.text() == text && f64::from(shape.pos.x) > pane_left =>
            {
                Some(shape)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no painted text {text:?} in the topic pane"));
    shape
        .galley
        .job
        .format_at_byte(egui::text::ByteIndex(0))
        .clone()
}

/// A `Label`-role node's bounds by its whole value, in the topic pane: the
/// pane's left edge is the tree panel's right edge plus its separator.
fn pane_label<'a>(
    nodes: &'a [accesskit::Node],
    value: &str,
    pane_left: f64,
) -> Option<&'a accesskit::Node> {
    nodes.iter().find(|node| {
        node.role() == Role::Label
            && node.value() == Some(value)
            && node.bounds().is_some_and(|bounds| bounds.x0 > pane_left)
    })
}

// egui's fold offer is a title-bar button: the help window never shows one,
// and a double-click on its title cannot fold it either — the body stays.
#[test]
fn the_help_window_cannot_be_collapsed() {
    let dir = TestDir::new("help_nocollapse");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    let window = help_window_node(&nodes)
        .and_then(accesskit::Node::bounds)
        .expect("the help window's bounds");

    let offered = nodes.iter().any(|node| {
        matches!(node.label(), Some("Hide") | Some("Show"))
            && node.bounds().is_some_and(|bounds| {
                bounds.y0 >= window.y0
                    && bounds.y1 <= window.y0 + 40.0
                    && bounds.x0 >= window.x0
                    && bounds.x1 <= window.x1
            })
    });
    assert!(!offered, "no title-bar fold button is drawn");

    // Two clicks on the title bar in egui's double-click time.
    let pos = egui::pos2(
        ((window.x0 + window.x1) / 2.0) as f32,
        (window.y0 + 10.0) as f32,
    );
    let t0 = egui_ctx.input(|input| input.time) + 0.1;
    let [press, release] = click_at(pos);
    frame_at(&egui_ctx, &mut app, press.clone(), true, Some(t0));
    frame_at(&egui_ctx, &mut app, release.clone(), true, Some(t0 + 0.05));
    frame_at(&egui_ctx, &mut app, press, true, Some(t0 + 0.10));
    frame_at(&egui_ctx, &mut app, release, true, Some(t0 + 0.15));

    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    assert!(
        has_text(&nodes, "Beta does things."),
        "the double-click left the topic body shown"
    );
}

// A painted rule stands between the search box and the panes below it: the
// tree panel's own edge is a different, vertical line at its side.
#[test]
fn a_rule_parts_the_search_box_from_the_panes() {
    let dir = TestDir::new("help_rule");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let out = clock_settled(&egui_ctx, &mut app, 0.5);
    let nodes = &out.nodes;
    let search = search_box(nodes).bounds().expect("the search box's bounds");
    let stroke = egui_ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;

    let rule = out.shapes.iter().any(|clipped| {
        matches!(
            &clipped.shape,
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && f64::from(points[0].y) > search.y1
                    && f64::from(points[0].y) < search.y1 + 20.0
                    && f64::from(points[0].x) <= search.x0 + 2.0
                    && f64::from(points[1].x) >= search.x1 - 2.0
        )
    });
    assert!(rule, "a horizontal rule parts the box from the panes");
}

// With auto-shrink the tree's scroll area would take its content's width: a
// tall tree of narrow rows would leave its scroll bar floating mid-panel
// instead of standing at the panel's right edge.
#[test]
fn the_tree_s_scroll_area_keeps_the_panel_s_width() {
    let dir = TestDir::new("help_treewidth");
    let mut tools = Vec::new();
    let mut calls = Vec::new();
    for index in 0..24 {
        let section = HelpSection {
            title: Box::leak(format!("Chapter {index}").into_boxed_str()),
            topics: Vec::new(),
            messages: Vec::new(),
        };
        let (tool, call) = stub_help(
            Box::leak(format!("t{index}").into_boxed_str()),
            Box::leak(format!("T{index}").into_boxed_str()),
            None,
            section,
        );
        tools.push(tool);
        calls.push(call);
    }
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        tools,
        &[],
        Some(dir.path().to_path_buf()),
        calls,
    );
    app.ctx.switch_to_tool("t23");
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let out = clock_settled(&egui_ctx, &mut app, 0.6);
    let bar = out
        .nodes
        .iter()
        .find(|node| node.role() == Role::ScrollBar)
        .expect("the tall tree's scroll bar")
        .bounds()
        .expect("the scroll bar's bounds");
    let content_left = search_box(&out.nodes)
        .bounds()
        .expect("the search box's bounds")
        .x0;
    let edge = content_left + 220.0;
    assert!(
        edge - bar.x1 <= 15.0 && bar.x1 <= edge + 1.0,
        "the scroll bar stands at the panel's right edge ({bar:?} vs {edge})"
    );
}

// The Messages topic is headed "Messages" in the topic pane, above the
// table's header row — not the tree's own entry of the same name.
#[test]
fn the_messages_topic_is_headed_messages() {
    let dir = TestDir::new("help_msghead");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    let out = clock_settled(&egui_ctx, &mut app, 0.5);
    let nodes = &out.nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));

    let pane_left = search_box(nodes).bounds().unwrap().x0 + 220.0;
    let heading = pane_label(nodes, "Messages", pane_left)
        .and_then(accesskit::Node::bounds)
        .expect("a \"Messages\" heading in the topic pane");
    let code_head = pane_label(nodes, "Code", pane_left)
        .and_then(accesskit::Node::bounds)
        .expect("the table's Code header in the topic pane");
    assert!(
        heading.y1 <= code_head.y0 + 0.5,
        "the heading stands above the table's header row ({heading:?} vs {code_head:?})"
    );
    assert_eq!(
        pane_text_format(&out.shapes, "Messages", pane_left).font_id,
        egui::TextStyle::Heading.resolve(&egui_ctx.global_style()),
        "the Messages heading is drawn in the heading style"
    );
}

// A written topic is headed by its title in the topic pane, above its first
// paragraph — the tree's entry of the same title is a button, not this. The
// first paragraph follows the heading by the item spacing alone: the
// paragraph gap is for paragraphs after the first, not for the heading's own
// paragraph.
#[test]
fn a_topic_is_headed_by_its_title() {
    let dir = TestDir::new("help_topichead");
    let Shell { mut app, .. } = help_shell(dir.path());
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let out = clock_settled(&egui_ctx, &mut app, 0.5);
    let nodes = &out.nodes;
    assert_eq!(app.help_window.showing(), Some(("b", "beta-topic")));

    let pane_left = search_box(nodes).bounds().unwrap().x0 + 220.0;
    let heading = pane_label(nodes, "Beta topic", pane_left)
        .and_then(accesskit::Node::bounds)
        .expect("a \"Beta topic\" heading in the topic pane");
    let paragraph = label_bounds(nodes, "Beta does things.")
        .and_then(accesskit::Node::bounds)
        .expect("the topic's first paragraph");
    assert!(
        heading.y1 <= paragraph.y0 + 0.5,
        "the heading stands above the first paragraph ({heading:?} vs {paragraph:?})"
    );
    let item_spacing = egui_ctx.global_style().spacing.item_spacing.y;
    let gap = paragraph.y0 - heading.y1;
    assert!(
        (gap - f64::from(item_spacing)).abs() <= 1.0,
        "the heading's paragraph follows by the item spacing alone: {gap} vs {item_spacing}"
    );
    assert_eq!(
        pane_text_format(&out.shapes, "Beta topic", pane_left).font_id,
        egui::TextStyle::Heading.resolve(&egui_ctx.global_style()),
        "the topic's heading is drawn in the heading style"
    );
}

// A jump's scroll is asked on a drawn pass, not the table's invisible sizing
// one: the Messages table's first show is a sizing pass, its second has
// none — the pane must still scroll for the member either way.
#[test]
fn a_jump_s_scroll_lands_on_a_drawn_pass() {
    let dir = TestDir::new("help_drawnpass");
    let (b, calls_b) = stub_help("b", "Beta", None, rows_section());
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![b],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_b],
    );
    app.ctx.switch_to_tool("b");
    let egui_ctx = test_context();

    frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
    let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

    // The table's first show: its sizing pass is the one a jump's scroll
    // must not be spent on.
    click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
    clock_settled(&egui_ctx, &mut app, 0.5);

    // Away to a topic; the return is a search jump anchored on row_30, whose
    // scroll the table's second show must land on a drawn pass.
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, "Beta topic"));
    clock_settled(&egui_ctx, &mut app, 0.5);

    let out = jump_through_search(
        &egui_ctx,
        &mut app,
        "row_30",
        "Beta › Messages › row_30: when it happens",
    );
    assert_eq!(app.help_window.showing(), Some(("b", "messages")));
    assert_eq!(app.help_window.highlight(), (None, Some("row_30")));

    // row_30 stands whole inside the pane's clip — a scroll spent on a
    // sizing pass, or never asked, leaves it below the fold; one that
    // carried it past the top leaves it over the clip's top edge.
    let clip = pane_clip(&out.shapes, "row_30");
    let row_30 = label_bounds(&out.nodes, "row_30")
        .and_then(accesskit::Node::bounds)
        .expect("row_30's node");
    assert!(
        row_30.y0 >= f64::from(clip.min.y) && row_30.y1 <= f64::from(clip.max.y),
        "row_30 ({row_30:?}) stands inside the pane's clip {clip:?}"
    );
}

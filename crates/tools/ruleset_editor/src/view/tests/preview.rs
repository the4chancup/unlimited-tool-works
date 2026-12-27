//! The data-block preview: **Show preview** draws the block read-only,
//! and the lines it gained since the last recorded edit are the view's
//! `changed` set.

use super::general::{beside, choose_picture, focus_field, ruleset_name, small_png, type_text};
use super::tiers::{hovered, painted};
use super::*;

/// A real event logo the drafts draw, `stem` naming it (`dbc7`); each
/// is 84 pixels high, so a pick stores it made smaller.
fn draft_logo(stem: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../docs/prototypes/assets/logos/{stem}.png"))
}

/// The document's logo, as the PNG's bytes.
fn logo_png(view: &RulesetView) -> Vec<u8> {
    view.document
        .as_ref()
        .and_then(|document| document.ruleset.logo_png())
        .expect("a logo")
}

// A toolbar toggle is a row, not a control, but the selection blue
// never fills without its edge: held, the Show preview one's blue is
// stroked in the fill's `edge_color` at rest.
#[test]
fn the_show_preview_toggle_draws_its_blue_with_its_edge() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);
    let visuals = &window.ctx.global_style().visuals;
    let blue = visuals.selection.bg_fill;
    let edge = studio_core::theme::edge_color(visuals, blue);
    let toggle = node(&frame.nodes, "Show preview")
        .bounds()
        .expect("the toggle's bounds");
    let button = rect_of_fill_at(&frame.shapes, toggle, blue);
    assert_eq!(
        button.stroke,
        egui::Stroke::NONE,
        "the toggle's frame carries no stroke of its own"
    );
    let strokes: Vec<egui::Stroke> = frame
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if !shape.stroke.is_empty()
                    && (f64::from(shape.rect.min.x) - toggle.x0).abs() <= 2.0
                    && (f64::from(shape.rect.min.y) - toggle.y0).abs() <= 2.0
                    && (f64::from(shape.rect.max.x) - toggle.x1).abs() <= 2.0
                    && (f64::from(shape.rect.max.y) - toggle.y1).abs() <= 2.0 =>
            {
                Some(shape.stroke)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        strokes,
        [egui::Stroke::new(1.0, edge)],
        "the held toggle's edge painted over its blue"
    );
}

#[test]
fn the_preview_draws_the_block_and_the_edit_marks_its_changed_lines() {
    // The default window: a smaller one leaves the section no room for a
    // checklist column next to the preview's fixed width.
    let (ctx, _events) = crate::test_support::context();
    let mut window = Headless::sized(1224.0, 756.0);
    let mut view = RulesetView::new();
    open_document(&mut view, crate::document::blank());

    // Off at every start: no preview lines.
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !drawn(&frame.nodes, "Rules file: data block"),
        "the preview is off at start"
    );

    // Show preview on, through the toolbar toggle.
    click_labeled(&mut window, &frame.nodes, "Show preview", &mut view, &ctx);
    assert!(view.show_preview);
    let frame = window.draw(&mut view, &ctx);
    let title = |text: &str| node(&frame.nodes, text).bounds().expect("drawn");
    assert!(
        beside(title("Rules file: data block"), title("(read-only)")),
        "the title says the block is read-only"
    );
    let block_line = frame
        .nodes
        .iter()
        .find(|node| {
            node.value()
                .is_some_and(|text| text.starts_with("const RULESET"))
        })
        .expect("the block's lines are drawn");
    assert_eq!(
        block_line.role(),
        Role::Label,
        "read-only lines, not editors"
    );

    // A checkbox edit in the at-most list (the second same-named
    // checkbox): one gesture, one recorded snapshot, and `changed` is
    // the block's lines the edit rewrote.
    let before = view.document.as_ref().unwrap().ruleset.clone();
    click_drawn_nth(&mut window, &mut view, &ctx, "Attacking Prowess", 1);
    assert_ne!(
        view.document.as_ref().unwrap().ruleset,
        before,
        "premise: the click changed the ruleset"
    );
    let before = before.to_data_block();
    let after = view.document.as_ref().unwrap().ruleset.to_data_block();
    let expected: std::collections::BTreeSet<String> = after
        .lines()
        .filter(|line| !before.lines().any(|old| old == *line))
        .map(str::to_owned)
        .collect();
    assert!(!expected.is_empty(), "premise: the block changed");
    assert_eq!(
        view.changed, expected,
        "the changed lines are the new block's lines the old one lacked"
    );
    assert!(
        !view.changed.iter().any(|line| line.contains("name:")),
        "an untouched line is not marked: {:?}",
        view.changed
    );
}

/// Under the pointer, "(read-only)" says where the block can be edited.
#[test]
fn the_previews_read_only_mark_says_where_the_block_is_edited() {
    const TIP: &str = "The editor writes this block; you can also edit it by hand in the file. \
                       Changed lines are highlighted.";
    let (ctx, _events, mut window, mut view) = fresh_blank();
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(!painted(&frame, TIP), "no tooltip at rest");
    let mark = node(&frame.nodes, "(read-only)");
    let frame = hovered(&mut window, &mut view, &ctx, mark);
    assert!(painted(&frame, TIP), "the tooltip under the pointer");
}

#[test]
fn the_preview_shortens_the_logos_line_and_the_save_keeps_it_whole() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    choose_picture(&mut window, &mut view, &ctx, &draft_logo("dbc7"));
    // A smaller logo replaces it: the drawn line's size follows the
    // logo, a remake keyed on the logo's presence alone would keep the
    // first one's.
    let dir = crate::test_support::scratch("preview_logo_small");
    let small = small_png(&dir);
    choose_picture(&mut window, &mut view, &ctx, &small);
    let stored = logo_png(&view);
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);

    let logo = view
        .document
        .as_ref()
        .unwrap()
        .ruleset
        .logo
        .clone()
        .expect("a logo");
    let start: String = logo.chars().take(24).collect();
    let kb = stored.len().div_ceil(1024);
    let short = format!("    logo: \"{start}…\",  // a {kb} KB PNG, shortened in this view");
    let drawn = drawn_line(&frame.nodes, "    logo: ").expect("the logo's line is drawn");
    assert_eq!(
        drawn.value(),
        Some(short.as_str()),
        "the drawn line: {:.120}",
        drawn.value().unwrap_or_default()
    );
    let whole = block_line(&view, "    logo: ");
    assert!(
        view.changed.contains(&whole),
        "the pick marks the whole line"
    );
    assert!(!view.changed.contains(&short), "never the short one");
    assert!(view.previous_lines.contains(&whole));

    let path = dir.join("logo.4ccrules");
    save_as_via_menu(&mut window, &mut view, &ctx, &path);
    let written = std::fs::read_to_string(&path).expect("the save wrote the file");
    let rules = aatf::Rules::load(&written).expect("the saved file loads");
    assert_eq!(
        rules.ruleset().logo_png(),
        Some(stored),
        "the file holds the whole logo"
    );
}

#[test]
fn a_replaced_logo_of_the_same_size_marks_its_line() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // Autumn 26's and VGL's logos, made smaller, are both 9 KB.
    choose_picture(&mut window, &mut view, &ctx, &draft_logo("autumn26"));
    let first_kb = logo_png(&view).len().div_ceil(1024);
    let first_line = block_line(&view, "    logo: ");
    choose_picture(&mut window, &mut view, &ctx, &draft_logo("vgl"));
    assert_eq!(
        (first_kb, logo_png(&view).len().div_ceil(1024)),
        (9, 9),
        "premise: two logos of one size in KB"
    );
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);

    let vgl_line = block_line(&view, "    logo: ");
    assert_ne!(
        vgl_line, first_line,
        "premise: the second pick replaced the logo"
    );
    let short = "    logo: \"iVBORw0KGgoAAAANSUhEUgAA…\",  // a 9 KB PNG, shortened in this view";
    let drawn = drawn_line(&frame.nodes, "    logo: ").expect("the logo's line is drawn");
    assert!(
        drawn.value() == Some(short),
        "the drawn line is Autumn 26's shortened one too: {:.120}",
        drawn.value().unwrap_or_default()
    );
    assert!(
        view.changed.contains(&vgl_line),
        "the replacement marks the whole new line: {:.120?}",
        view.changed
    );

    // The painted line carries the highlight's background, an unchanged
    // neighbour none: the blue is in the text shape's galley sections.
    let blue = window.ctx.global_style().visuals.selection.bg_fill;
    let text_shape = |prefix: &str| {
        frame
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => Some(shape),
                _ => None,
            })
            .find(|shape| shape.galley.job.text.starts_with(prefix))
            .unwrap_or_else(|| panic!("the painted {prefix:?} line"))
    };
    assert!(
        text_shape("    logo: ")
            .galley
            .job
            .sections
            .iter()
            .any(|section| section.format.background == blue),
        "the replaced logo's line is painted highlighted"
    );
    assert!(
        text_shape("    name: ")
            .galley
            .job
            .sections
            .iter()
            .all(|section| section.format.background != blue),
        "an unchanged line carries no highlight"
    );
}

// The panel reserves the separator line's own width at its resizable edge:
// `width` adds the theme's non-interactive stroke width rounded to the
// nearest point, so a 0.7 stroke counts one point and a 0.3 one none.
#[test]
fn the_panels_width_reserves_the_separator_lines_own_width() {
    let mut window = Headless::new();
    let mut panel_width = |stroke: f32| {
        window
            .ctx
            .all_styles_mut(|style| style.visuals.widgets.noninteractive.bg_stroke.width = stroke);
        let mut panel = 0.0;
        window.frame(Vec::new(), |ui| {
            panel = crate::view::preview::width(ui);
        });
        panel
    };
    // A 2-point stroke stands over a 0.3 one, which rounds to nothing.
    assert_eq!(panel_width(2.0) - panel_width(0.3), 2.0);
    // A 0.7 stroke rounds up to one point where truncation would drop it.
    assert_eq!(panel_width(0.7) - panel_width(0.3), 1.0);
}

/// The bounds of the drawn data-block line starting `prefix`.
fn block_line_bounds(frame: &Frame, prefix: &str) -> accesskit::Rect {
    drawn_line(&frame.nodes, prefix)
        .unwrap_or_else(|| panic!("the {prefix:?} line is drawn"))
        .bounds()
        .expect("the line's bounds")
}

/// The preview text area's width in `frame`: the rightmost horizontal
/// scroll bar's bounds, its track spanning the scroll viewport (the
/// section's own horizontal bar draws only when its content overflows,
/// and stands left of the preview's).
fn text_area_width(frame: &Frame) -> f64 {
    frame
        .nodes
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .filter(|bounds| bounds.x1 - bounds.x0 > bounds.y1 - bounds.y0)
        .map(|bounds| (bounds.x1, bounds.x1 - bounds.x0))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, width)| width)
        .expect("the preview's horizontal scroll bar")
}

/// The data block's whole line starting `prefix` in `view`'s document.
fn block_line(view: &RulesetView, prefix: &str) -> String {
    view.document
        .as_ref()
        .unwrap()
        .ruleset
        .to_data_block()
        .lines()
        .find(|line| line.starts_with(prefix))
        .unwrap_or_else(|| panic!("the block's {prefix:?} line"))
        .to_owned()
}

/// The preview's drawn `name:` line in `frame`.
fn drawn_name_line(frame: &Frame) -> Option<String> {
    drawn_line(&frame.nodes, "    name:")
        .and_then(|node| node.value())
        .map(str::to_owned)
}

// A ruleset write that bypasses every refresh site — a field set on
// `view.document` directly, no form and no `edit_ruleset` — leaves the
// preview's kept lines stale: `preview::show` draws what was last
// refreshed, never a per-frame serialization of the ruleset.
#[test]
fn a_ruleset_write_outside_the_refresh_sites_leaves_the_preview_stale() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);
    let kept = block_line(&view, "    name:");
    assert_eq!(
        drawn_name_line(&frame).as_deref(),
        Some(kept.as_str()),
        "premise: the block's name line is drawn"
    );

    view.document.as_mut().expect("a document").ruleset.name = "Backdoor".to_string();
    // Two unchanged frames read the same kept lines.
    for _ in 0..2 {
        let frame = window.draw(&mut view, &ctx);
        assert_eq!(
            drawn_name_line(&frame).as_deref(),
            Some(kept.as_str()),
            "the kept lines still show the name from before the write"
        );
    }
}

/// Blank open with the preview on, in the default window (a smaller one
/// leaves the section no room for the Name field beside the preview's
/// fixed width), and "x" typed after its name, the field still focused.
fn x_typed_after_the_name() -> (
    ToolContext,
    Receiver<PipelineEventEnvelope>,
    Headless,
    RulesetView,
) {
    let (ctx, events) = crate::test_support::context();
    let mut window = Headless::sized(1224.0, 756.0);
    let mut view = RulesetView::new();
    open_document(&mut view, crate::document::blank());
    view.show_preview = true;
    settled(&mut window, &mut view, &ctx);
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "x");
    (ctx, events, window, view)
}

// A name typed in the window's form shows in the preview on the frames
// before the gesture seals: the frame's `ruleset != before` check
// refreshes the kept lines while the edit is still in flight.
#[test]
fn a_typed_name_shows_in_the_preview_before_the_gesture_seals() {
    let (ctx, _events, mut window, mut view) = x_typed_after_the_name();
    // A second character in a later frame: a refresh that ran only on
    // the gesture's first write would still show the first alone.
    type_text(&mut window, &mut view, &ctx, "y");
    assert!(
        window.ctx.text_edit_focused(),
        "premise: the field holds the keyboard, the gesture unsealed"
    );
    assert_eq!(ruleset_name(&view), "New rulesetxy", "premise: typed");
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(
        drawn_name_line(&frame).as_deref(),
        Some(block_line(&view, "    name:").as_str()),
        "the typed name shows while the gesture is still in flight"
    );
}

// A name typed after a sealed checkbox edit highlights its own line
// before the gesture seals: `changed` is recomputed on every frame the
// ruleset changed, `previous_lines` holding at the last recorded edit,
// so the gesture's lines stay marked while it goes on and the earlier
// edit's line drops out of the highlight.
#[test]
fn a_name_typed_after_a_checkbox_edit_is_highlighted_before_the_gesture_seals() {
    let (ctx, _events) = crate::test_support::context();
    let mut window = Headless::sized(1224.0, 756.0);
    let mut view = RulesetView::new();
    open_document(&mut view, crate::document::blank());
    view.show_preview = true;
    settled(&mut window, &mut view, &ctx);

    // A checkbox edit, its gesture sealed by the click's release.
    click_drawn_nth(&mut window, &mut view, &ctx, "Attacking Prowess", 1);
    let boxed = view.changed.clone();
    assert!(!boxed.is_empty(), "premise: the edit marked lines");

    // Two characters into Name over two frames, the field kept focused.
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "x");
    type_text(&mut window, &mut view, &ctx, "y");
    assert!(
        window.ctx.text_edit_focused(),
        "premise: the field holds the keyboard, the gesture unsealed"
    );
    assert_eq!(ruleset_name(&view), "New rulesetxy", "premise: typed");

    let name_line = block_line(&view, "    name:");
    assert!(
        view.changed.contains(&name_line),
        "the typed name's line is highlighted before the seal: {:?}",
        view.changed
    );
    assert!(
        view.changed.is_disjoint(&boxed),
        "the checkbox's lines are not still highlighted: {:?}",
        view.changed
    );
}

// An undo shows the restored line: `history_step`'s `remember_changed`
// refreshes the kept lines with the restored ruleset.
#[test]
fn an_undo_shows_the_restored_line_in_the_preview() {
    let (ctx, _events, mut window, mut view) = x_typed_after_the_name();
    // A click on dead space seals the typing gesture as one undo entry.
    let away = egui::pos2(5.0, 5.0);
    window.frame(pointer_at(away, true), |ui| show(ui, &mut view, &ctx));
    window.frame(pointer_at(away, false), |ui| show(ui, &mut view, &ctx));
    let frame = window.draw(&mut view, &ctx);
    assert!(
        drawn_name_line(&frame).is_some_and(|line| line.contains("New rulesetx")),
        "premise: the typed name shows"
    );

    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(ruleset_name(&view), "New ruleset", "premise: undone");
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(
        drawn_name_line(&frame).as_deref(),
        Some(block_line(&view, "    name:").as_str()),
        "the restored name shows"
    );
}

// Opening another template shows its lines: `set_document` refreshes
// the kept lines for the new document.
#[test]
fn opening_another_template_shows_its_lines_in_the_preview() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    view.show_preview = true;
    settled(&mut window, &mut view, &ctx);
    open_document(&mut view, template("4cc Autumn 26"));
    assert!(
        block_line(&view, "    name:").contains("4cc Autumn 26"),
        "premise: the template opened"
    );
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(
        drawn_name_line(&frame).as_deref(),
        Some(block_line(&view, "    name:").as_str()),
        "the new document's lines show"
    );
}

// A block scrolled down leaves the next file's at its first line, where
// its name stands.
#[test]
fn another_files_block_opens_at_its_first_line() {
    let (ctx, _events) = crate::test_support::context();
    let mut window = Headless::sized(1224.0, 756.0);
    let mut view = RulesetView::new();
    open_document(&mut view, template("4cc Autumn 26"));
    view.show_preview = true;
    let top = |frame: &Frame| block_line_bounds(frame, "    name:").y0;
    let first = top(&settled(&mut window, &mut view, &ctx));
    let scrolled = scroll_until(
        &mut window,
        &mut view,
        &ctx,
        egui::pos2(1000.0, 400.0),
        egui::vec2(0.0, -80.0),
        |frame| top(frame) < first - 100.0,
    );
    assert!(scrolled.is_some(), "the wheel scrolls the block");
    at_rest(&mut window, &mut view, &ctx);

    open_document(&mut view, template("4cc Autumn 26"));
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(top(&frame), first, "the other file's block is at its top");
}

// A ruleset whose `name:` line is wider than the preview's 100 columns
// reads broken onto a second row where the member should scroll sideways.
#[test]
fn a_line_wider_than_the_preview_stays_on_one_row() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // `    name: "` and `",` make the line 13 characters longer than the
    // name: 150 of them is a 163-column line.
    edit_ruleset(&mut view, |ruleset| ruleset.name = "x".repeat(150));
    view.show_preview = true;
    let frame = settled(&mut window, &mut view, &ctx);
    let name = block_line_bounds(&frame, "    name:");
    // One row is ~15 high; a wrap doubles it.
    assert!(
        name.y1 - name.y0 < 24.0,
        "the 163-column line is one row high ({name:?})"
    );
    // Its drawn width is past the text area's: `.truncate()` would cut
    // the line to the area's width and pass the height check alone.
    let area = text_area_width(&frame);
    assert!(
        name.x1 - name.x0 > area,
        "the 163-column line is wider than the text area ({name:?} vs {area})"
    );
}

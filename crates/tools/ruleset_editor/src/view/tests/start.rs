//! The start page: a dialog with no document and over one, no Close on
//! the first (RE-GUI-01), its entries in order (RE-GUI-01), each
//! template and Blank opening clean on General and saving back equal
//! (RE-GUI-02), and the refused-open listing (RE-FILE-03).

use super::*;

/// The buttons in `labels` appear in `expected`'s order (a subsequence,
/// not necessarily contiguous).
fn assert_order(labels: &[String], expected: &[&str]) {
    let mut at = 0;
    for entry in expected {
        let found = labels[at..]
            .iter()
            .position(|label| label == entry)
            .unwrap_or_else(|| panic!("{entry:?} not drawn after index {at}: {labels:?}"));
        at += found + 1;
    }
}

// RE-GUI-01
#[test]
fn the_start_page_offers_its_entries_in_order() {
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    let labels = labels(&frame.nodes);
    assert_order(
        &labels,
        &[
            "New from template",
            "4cc Autumn 26 (the official rules)",
            "4cc Spring 26",
            "/vg/ League 27",
            "/vg/ League 26",
            "/vt/ League 12 Friendlies",
            "/vt/ League 11",
            "Divegrass Before Christmas 7",
            "Blank: one tier, no height brackets, universal rules set",
            "Sensible",
            "Weird",
            "Crazy",
            "Random",
            "Open file…",
            "Recent files",
        ],
    );
}

// The draft's template buttons fill the frame's width, so they share
// both edges, the short names' with the longest's.
#[test]
fn the_start_pages_template_buttons_fill_its_frame() {
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    let bounds = |label: &str| {
        node(&frame.nodes, label)
            .bounds()
            .unwrap_or_else(|| panic!("{label:?}'s bounds"))
    };
    let longest = bounds("Blank: one tier, no height brackets, universal rules set");
    for label in [
        "4cc Spring 26",
        "/vt/ League 11",
        "Divegrass Before Christmas 7",
    ] {
        let short = bounds(label);
        assert!(
            (short.x0 - longest.x0).abs() <= 0.5 && (short.x1 - longest.x1).abs() <= 0.5,
            "{label:?} spans {:.1}..{:.1}, Blank {:.1}..{:.1}",
            short.x0,
            short.x1,
            longest.x0,
            longest.x1
        );
    }
}

/// The generator is a later build's: the start page's Sensible, Weird
/// and Crazy and the toolbar's Randomize menu are drawn disabled.
#[test]
fn the_generators_entries_are_disabled() {
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    for preset in ["Sensible", "Weird", "Crazy"] {
        assert!(node(&frame.nodes, preset).is_disabled(), "{preset}");
    }
    assert!(
        !node(&frame.nodes, "Open file…").is_disabled(),
        "premise: the page's other buttons are enabled"
    );

    open_document(&mut view, crate::document::blank());
    let frame = window.draw(&mut view, &ctx);
    assert!(node(&frame.nodes, &menu_label("Randomize")).is_disabled());
    assert!(
        !node(&frame.nodes, &menu_label("File")).is_disabled(),
        "premise: the other menus are enabled"
    );
}

// RE-GUI-01's toolbar clause: with no document the toolbar stands over
// the start page — File, Edit and Randomize in the band, what needs a
// document disabled inside File and Edit (Open… working), no name and
// no Show preview — and the page's title under it.
// RE-GUI-01
#[test]
fn the_toolbar_stands_over_the_start_page_with_its_document_items_disabled() {
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    for menu in ["File", "Edit", "Randomize"] {
        let top = node(&frame.nodes, &menu_label(menu))
            .bounds()
            .expect("drawn")
            .y0;
        assert!(top < 40.0, "{menu} is drawn at the band's place: {top}");
    }
    assert!(
        !drawn(&frame.nodes, "Show preview"),
        "no Show preview with no document"
    );

    click_labeled(
        &mut window,
        &frame.nodes,
        &menu_label("File"),
        &mut view,
        &ctx,
    );
    let frame = window.draw(&mut view, &ctx);
    for entry in ["New from template…", "Save Ctrl+S", "Save as…"] {
        assert!(node(&frame.nodes, entry).is_disabled(), "{entry}");
    }
    assert!(
        !node(&frame.nodes, "Open…").is_disabled(),
        "Open… works with no document"
    );
    // With File's menu open the pointer entering Edit's opens Edit —
    // Undo and Redo disabled with no document.
    let edit = centre(node(&frame.nodes, &menu_label("Edit")));
    window.frame(vec![egui::Event::PointerMoved(edit)], |ui| {
        show(ui, &mut view, &ctx)
    });
    let frame = window.draw(&mut view, &ctx);
    for entry in ["Undo Ctrl+Z", "Redo Ctrl+Y"] {
        assert!(node(&frame.nodes, entry).is_disabled(), "{entry}");
    }
    let title = node(&frame.nodes, "Ruleset editor")
        .bounds()
        .expect("drawn");
    let band = node(&frame.nodes, &menu_label("File"))
        .bounds()
        .expect("drawn");
    assert!(
        title.y0 > band.y1,
        "the start page's title stands under the band"
    );
}

/// The x of each vertical line in the separators' stroke inside the
/// toolbar's band (the File menu button's span), the toolbar separators.
fn separator_xs(window: &Headless, frame: &Frame) -> Vec<f32> {
    let band = node(&frame.nodes, &menu_label("File"))
        .bounds()
        .expect("drawn");
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    frame
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].x == points[1].x
                    && f64::from(points[0].y.min(points[1].y)) >= band.y0 - 1.0
                    && f64::from(points[0].y.max(points[1].y)) <= band.y1 + 1.0 =>
            {
                Some(points[0].x)
            }
            _ => None,
        })
        .collect()
}

/// The y of each horizontal line `frame` paints in the separators' stroke.
pub(super) fn separator_ys(window: &Headless, frame: &Frame) -> Vec<f32> {
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    frame
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke && points[0].y == points[1].y =>
            {
                Some(points[0].y)
            }
            _ => None,
        })
        .collect()
}

// With no document the toolbar ends at Randomize: the separator that
// parts it from the document's name is drawn only with a document (the
// draft's `topBar`), where it stands right of Randomize.
#[test]
fn the_separator_after_randomize_comes_with_a_document() {
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    let randomize = node(&frame.nodes, &menu_label("Randomize"))
        .bounds()
        .expect("drawn");
    let after = |xs: Vec<f32>| {
        xs.into_iter()
            .filter(|x| f64::from(*x) > randomize.x1)
            .count()
    };
    assert_eq!(
        after(separator_xs(&window, &frame)),
        0,
        "no separator after Randomize on the start page"
    );

    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        after(separator_xs(&window, &frame)),
        1,
        "one separator after Randomize with a document"
    );
}

// The toolbar's widgets stand left to right as the draft draws
// them — File, Edit, Randomize, then with a document the separator,
// its name and Show preview — and each menu's entries top to bottom in
// the same order: File's New from template…, Open…, Save, Save as…;
// Edit's Undo, Redo.
#[test]
fn the_toolbar_and_its_menus_read_in_the_drafts_order() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    let bounds = |label: &str| {
        node(&frame.nodes, label)
            .bounds()
            .unwrap_or_else(|| panic!("{label:?} is drawn"))
    };
    let file = bounds(&menu_label("File"));
    let edit = bounds(&menu_label("Edit"));
    let randomize = bounds(&menu_label("Randomize"));
    let preview = bounds("Show preview");
    // The document's name in the band (the General form's Name field
    // holds the same words): the node labeled it inside the File
    // button's row.
    let name = nodes_labeled(&frame.nodes, "New ruleset")
        .into_iter()
        .filter_map(|node| node.bounds())
        .find(|bounds| bounds.y0 < file.y1 && bounds.y1 > file.y0)
        .expect("the document's name in the toolbar's band");
    let separators = separator_xs(&window, &frame);
    assert_eq!(separators.len(), 1, "the document's one separator");
    let widgets = [
        ("File", file.x0, file.x1),
        ("Edit", edit.x0, edit.x1),
        ("Randomize", randomize.x0, randomize.x1),
        (
            "the separator",
            f64::from(separators[0]),
            f64::from(separators[0]),
        ),
        ("the name", name.x0, name.x1),
        ("Show preview", preview.x0, preview.x1),
    ];
    for pair in widgets.windows(2) {
        assert!(
            pair[0].2 <= pair[1].1,
            "{} left of {}: {widgets:?}",
            pair[0].0,
            pair[1].0
        );
    }

    // File's four entries top to bottom, then Edit's two (a menu's
    // items are its column's only buttons with these labels: the
    // bottom bar's Save reads "Save", without the shortcut).
    click_labeled(
        &mut window,
        &frame.nodes,
        &menu_label("File"),
        &mut view,
        &ctx,
    );
    let frame = window.draw(&mut view, &ctx);
    let top = |label: &str| {
        node(&frame.nodes, label)
            .bounds()
            .unwrap_or_else(|| panic!("{label:?} is drawn"))
            .y0
    };
    let file_entries = [
        top("New from template…"),
        top("Open…"),
        top("Save Ctrl+S"),
        top("Save as…"),
    ];
    for pair in file_entries.windows(2) {
        assert!(
            pair[0] < pair[1],
            "File's entries top to bottom: {file_entries:?}"
        );
    }

    // With File's menu open the pointer entering Edit's opens Edit.
    let edit = centre(node(&frame.nodes, &menu_label("Edit")));
    window.frame(vec![egui::Event::PointerMoved(edit)], |ui| {
        show(ui, &mut view, &ctx)
    });
    let frame = window.draw(&mut view, &ctx);
    let top = |label: &str| {
        node(&frame.nodes, label)
            .bounds()
            .unwrap_or_else(|| panic!("{label:?} is drawn"))
            .y0
    };
    assert!(
        top("Undo Ctrl+Z") < top("Redo Ctrl+Y"),
        "Edit's Undo above its Redo"
    );
}

// RE-GUI-01's first clause: with no document the start page is the
// dialog's frame and title centred on the view under the toolbar (the
// draft's `.start-page`), not a real dialog — one would hold the
// sidebar's tool switch too, so nothing of it is a modal.
// RE-GUI-01
#[test]
fn the_first_start_page_is_the_dialogs_frame_not_a_modal() {
    let (ctx, _events, mut window, mut view) = fresh();
    window.draw(&mut view, &ctx);
    window.draw(&mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    assert!(drawn(&frame.nodes, "Ruleset editor"), "the title");
    assert_order(
        &labels(&frame.nodes),
        &[
            "New from template",
            "4cc Autumn 26 (the official rules)",
            "4cc Spring 26",
            "/vg/ League 27",
            "/vg/ League 26",
            "/vt/ League 12 Friendlies",
            "/vt/ League 11",
            "Divegrass Before Christmas 7",
            "Blank: one tier, no height brackets, universal rules set",
            "Sensible",
            "Weird",
            "Crazy",
            "Random",
            "Open file…",
            "Recent files",
        ],
    );
    assert!(
        !drawn(&frame.nodes, "Close"),
        "no Close with no document behind"
    );
    assert!(
        window
            .ctx
            .memory(|memory| memory.top_modal_layer())
            .is_none(),
        "the page is no modal"
    );

    // The toolbar's band leaves the rest of the window for the page to
    // centre on; `card_centres` measures both centres off the drawn
    // frame (it fails when the band is not found).
    let (card, room) = card_centres(&frame, &window.ctx, window.screen);
    assert!(
        f64::from(card.x - room.x).abs() <= 1.0 && f64::from(card.y - room.y).abs() <= 1.0,
        "the entries centred under the band: {card:?} vs {room:?}"
    );
}

// RE-GUI-01
#[test]
fn the_recent_files_list_the_later_open_first_and_skip_a_deleted_file() {
    let dir = crate::test_support::scratch("recent_files");
    let first = write_file(&dir, "first.4ccrules", &valid_file());
    let second = write_file(&dir, "second.4ccrules", &valid_file());
    let saved = dir.join("saved.4ccrules");
    let (ctx, _events) = crate::test_support::context();

    // Two files opened in turn, then the tool restarted: the later
    // heads the list.
    let mut view = opened_view(&ctx, &first);
    open_path(&mut view, &ctx, &second);
    let mut restarted = RulesetView::new();
    let mut window = Headless::new();
    let frame = settled(&mut window, &mut restarted, &ctx);
    assert_order(
        &labels(&frame.nodes),
        &["second.4ccrules", "first.4ccrules"],
    );

    // One opened and one saved, restarted: the saved heads it.
    let mut view = opened_view(&ctx, &first);
    assert!(save_to(&mut view, &ctx, &saved));
    let mut restarted = RulesetView::new();
    let frame = settled(&mut window, &mut restarted, &ctx);
    assert_order(&labels(&frame.nodes), &["saved.4ccrules", "first.4ccrules"]);

    // A listed file deleted is no longer listed once the tool restarts:
    // a fresh view looks the list up again.
    std::fs::remove_file(&saved).unwrap();
    let mut restarted = RulesetView::new();
    let frame = settled(&mut window, &mut restarted, &ctx);
    assert!(
        !drawn(&frame.nodes, "saved.4ccrules"),
        "the deleted file is filtered"
    );
    assert!(drawn(&frame.nodes, "first.4ccrules"));
}

/// A fresh view's start page, settled, listing two recent files that exist
/// in the scratch folder `name`: `gone.4ccrules`, whose path comes last in
/// the tuple, then `keep.4ccrules`.
fn page_listing_gone_and_keep(
    name: &str,
) -> (
    ToolContext,
    Receiver<PipelineEventEnvelope>,
    Headless,
    RulesetView,
    PathBuf,
) {
    let dir = crate::test_support::scratch(name);
    let keep = write_file(&dir, "keep.4ccrules", &valid_file());
    let gone = write_file(&dir, "gone.4ccrules", &valid_file());
    let (ctx, events, mut window, mut view) = fresh();
    seed_settings(
        &ctx,
        &dir,
        vec![
            gone.to_string_lossy().into_owned(),
            keep.to_string_lossy().into_owned(),
        ],
    );
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "gone.4ccrules"));
    assert!(drawn(&frame.nodes, "keep.4ccrules"));
    (ctx, events, window, view, gone)
}

// A member who deletes a recent file while the start page shows it still
// sees it listed, the page not asking the disk on every frame; a restart
// looks the list up again and drops it.
#[test]
fn a_recent_file_deleted_while_the_page_shows_stays_listed_until_a_restart() {
    let (ctx, _events, mut window, mut view, gone) =
        page_listing_gone_and_keep("recent_deleted_live");

    std::fs::remove_file(&gone).unwrap();
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(
        drawn(&frame.nodes, "gone.4ccrules"),
        "a file deleted while the page shows stays listed"
    );
    assert!(drawn(&frame.nodes, "keep.4ccrules"));

    let mut restarted = RulesetView::new();
    let frame = settled(&mut window, &mut restarted, &ctx);
    assert!(
        !drawn(&frame.nodes, "gone.4ccrules"),
        "a restarted tool looks the list up again"
    );
    assert!(drawn(&frame.nodes, "keep.4ccrules"));
}

// The settings' recent list changed between two consecutive draws of
// the page (a save elsewhere rewrote it): the lookup runs again on the
// change alone, the new entry heading the list and the rest keeping
// their order.
#[test]
fn a_recent_list_changed_while_the_page_shows_is_read_again() {
    let dir = crate::test_support::scratch("recent_changed_live");
    let first = write_file(&dir, "first.4ccrules", &valid_file())
        .to_string_lossy()
        .into_owned();
    let second = write_file(&dir, "second.4ccrules", &valid_file())
        .to_string_lossy()
        .into_owned();
    let (ctx, _events) = crate::test_support::context();
    seed_settings(&ctx, &dir, vec![first.clone(), second.clone()]);
    let mut window = Headless::new();
    let mut view = RulesetView::new();
    let frame = settled(&mut window, &mut view, &ctx);
    assert_order(
        &labels(&frame.nodes),
        &["first.4ccrules", "second.4ccrules"],
    );

    // A third file remembered meanwhile heads the list.
    let third = write_file(&dir, "third.4ccrules", &valid_file())
        .to_string_lossy()
        .into_owned();
    seed_settings(&ctx, &dir, vec![third, first, second]);
    let frame = window.draw(&mut view, &ctx);
    assert_order(
        &labels(&frame.nodes),
        &["third.4ccrules", "first.4ccrules", "second.4ccrules"],
    );
}

// A file created while the page went undrawn — a document open over
// it — joins the list on its return: the lookup runs again on the gap
// between draws, the settings' list itself unchanged.
#[test]
fn a_file_created_while_the_page_was_undrawn_joins_the_recent_list() {
    let dir = crate::test_support::scratch("recent_created_gap");
    let keep = write_file(&dir, "keep.4ccrules", &valid_file())
        .to_string_lossy()
        .into_owned();
    let pending = dir.join("pending.4ccrules");
    let (ctx, _events) = crate::test_support::context();
    seed_settings(
        &ctx,
        &dir,
        vec![pending.to_string_lossy().into_owned(), keep],
    );
    let mut window = Headless::new();
    let mut view = RulesetView::new();
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "keep.4ccrules"));
    assert!(
        !drawn(&frame.nodes, "pending.4ccrules"),
        "premise: the file does not exist yet"
    );

    // A document opens over the page: frames pass without it drawn.
    open_document(&mut view, crate::document::blank());
    window.draw(&mut view, &ctx);
    write_file(&dir, "pending.4ccrules", &valid_file());

    view.document = None;
    let frame = window.draw(&mut view, &ctx);
    assert_order(
        &labels(&frame.nodes),
        &["pending.4ccrules", "keep.4ccrules"],
    );
}

// A member who deletes a recent file while a document is open and then
// reopens the start page sees the lookup run again: the page was not
// drawn on the frames between, so the deleted file drops out while the
// kept one stays.
#[test]
fn a_recent_file_deleted_while_a_document_is_open_drops_out_on_reopen() {
    // The page draws once with both files listed, then a document opens
    // over it: the page is not drawn while the file is deleted.
    let (ctx, _events, mut window, mut view, gone) =
        page_listing_gone_and_keep("recent_deleted_reopen");
    open_document(&mut view, crate::document::blank());
    window.draw(&mut view, &ctx);
    std::fs::remove_file(&gone).unwrap();

    open_start_modal(&mut window, &mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !drawn(&frame.nodes, "gone.4ccrules"),
        "the deleted file is gone from the reopened page"
    );
    assert!(drawn(&frame.nodes, "keep.4ccrules"));
}

/// The rail's labels in the order the rail shows them, `Custom checks`
/// when the document has them. They are spelled out, not read from
/// `Section::RAIL`, so a swapped constant fails here too.
fn rail_expected(custom_checks: bool) -> Vec<String> {
    [
        "General",
        "Tiers",
        "Heights",
        "Cards",
        "Universal rules",
        "Specials",
        "Suggestions",
        "Custom checks",
        "Summary",
    ]
    .into_iter()
    .filter(|label| *label != "Custom checks" || custom_checks)
    .map(str::to_string)
    .collect()
}

/// The rail clean: every section in order, no problem mark, and the
/// bottom bar's clean line.
fn assert_clean_rail(nodes: &[accesskit::Node], custom_checks: bool) {
    assert_eq!(rail_labels(nodes), rail_expected(custom_checks));
    assert!(
        !labels(nodes).iter().any(|label| label.contains('⚠')),
        "no rail entry carries a problem mark"
    );
    assert!(
        drawn(nodes, "✔ No problems found"),
        "the bottom bar's clean line"
    );
}

/// `index`'s template opened through its button: the document's name,
/// General drawn, the rail's sections in order with no problem mark,
/// and File > Save as… writing a file `Rules::load` reads back equal.
fn template_opens_clean(index: usize, test: &str) {
    let templates = crate::view::start::templates();
    let template = &templates[index];
    let dir = crate::test_support::scratch(test);
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    click_prefix(
        &mut window,
        &frame.nodes,
        &template.ruleset.name,
        &mut view,
        &ctx,
    );

    let document = view.document.as_ref().expect("a document opened");
    assert_eq!(document.ruleset.name, template.ruleset.name);
    assert!(document.path.is_none(), "a never-saved document");
    assert!(
        !document.is_dirty(),
        "a template opens with no unsaved changes"
    );
    assert_eq!(view.section, Section::General);
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !drawn(&frame.nodes, &format!("{} •", template.ruleset.name)),
        "no mark beside the name"
    );
    assert_clean_rail(&frame.nodes, template.custom_checks.is_some());

    let path = dir.join("saved.4ccrules");
    save_as_via_menu(&mut window, &mut view, &ctx, &path);
    assert!(path.is_file(), "Save as… wrote the file");
    let text = std::fs::read_to_string(&path).unwrap();
    let rules = aatf::Rules::load(&text).expect("the saved file loads");
    assert_eq!(rules.ruleset(), &template.ruleset);
}

// RE-GUI-02
#[test]
fn each_template_opens_clean_and_saves_back_equal() {
    for index in 0..crate::view::start::templates().len() {
        template_opens_clean(index, &format!("template_{index}"));
    }
}

// RE-GUI-02
#[test]
fn blank_opens_as_new_ruleset_and_saves_back_equal() {
    let dir = crate::test_support::scratch("template_blank");
    let (ctx, _events, mut window, mut view) = fresh();
    let frame = settled(&mut window, &mut view, &ctx);
    click_prefix(
        &mut window,
        &frame.nodes,
        "Blank: one tier, no height brackets, universal rules set",
        &mut view,
        &ctx,
    );

    let document = view.document.as_ref().expect("a document opened");
    assert_eq!(document.ruleset.name, "New ruleset");
    assert!(document.path.is_none(), "never saved");
    assert!(!document.is_dirty(), "Blank opens with no unsaved changes");
    assert_eq!(view.section, Section::General);
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !drawn(&frame.nodes, "New ruleset •"),
        "no mark beside the name"
    );
    assert_clean_rail(&frame.nodes, false);

    let path = dir.join("saved.4ccrules");
    save_as_via_menu(&mut window, &mut view, &ctx, &path);
    assert!(path.is_file(), "Save as… wrote the file");
    let text = std::fs::read_to_string(&path).unwrap();
    let rules = aatf::Rules::load(&text).expect("the saved file loads");
    assert_eq!(rules.ruleset(), &crate::document::blank());
}

/// `text` opened as `rules.4ccrules` under a fresh scratch folder: it is not
/// opened, and the start page's labels as drawn (the file's name, then
/// one line per finding).
fn refused_open_labels(test: &str, text: &str) -> Vec<String> {
    let dir = crate::test_support::scratch(test);
    let file = write_file(&dir, "rules.4ccrules", text);
    let (ctx, _events, mut window, mut view) = fresh();
    open_path(&mut view, &ctx, &file);
    assert!(view.document.is_none(), "not opened in the forms");
    let frame = settled(&mut window, &mut view, &ctx);
    labels(&frame.nodes)
}

/// `labels` (the refused-open listing) holds a finding matching
/// `predicate`.
fn assert_finding(labels: &[String], predicate: impl Fn(&str) -> bool) {
    assert!(
        labels.iter().any(|label| predicate(label)),
        "the finding names it: {labels:?}"
    );
}

// RE-FILE-03
#[test]
fn a_parse_error_is_refused_with_its_line_and_column() {
    let labels = refused_open_labels("open_parse", &crate::test_support::parse_error_file());
    assert_finding(&labels, |label| label == "Could not open rules.4ccrules:");
    assert_finding(&labels, |label| {
        label == "Line 12, column 39: Expecting ',' to separate the items of this array literal"
    });
}

// RE-FILE-03
#[test]
fn a_schema_error_is_refused_with_its_key_path() {
    let labels = refused_open_labels("open_schema", &crate::test_support::schema_error_file());
    assert_finding(&labels, |label| label.starts_with("tiers[2].free.tricks: "));
}

// RE-FILE-03
#[test]
fn a_duplicate_tier_id_is_refused_with_its_key_path() {
    let labels = refused_open_labels("open_duplicate", &crate::test_support::duplicate_id_file());
    assert_finding(&labels, |label| {
        label == "tiers[1]: tier id \"gold\" is used twice"
    });
}

// RE-FILE-03
#[test]
fn a_broken_file_is_refused_over_an_open_document() {
    let (ctx, _events, path, mut view) = official_opened("open_over_doc");
    let dir = path.parent().expect("the scratch folder").to_path_buf();
    let broken = write_file(
        &dir,
        "broken.4ccrules",
        &crate::test_support::parse_error_file(),
    );
    open_path(&mut view, &ctx, &broken);
    assert!(view.document.is_some(), "the open document is kept");
    assert!(
        matches!(view.dialog, Some(Dialog::OpenRefused { .. })),
        "the refusal is a dialog over the document"
    );
    // Its contents join the tree one frame after the modal's sizing
    // pass.
    let mut window = Headless::new();
    window.draw(&mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    assert!(contains_label(
        &frame.nodes,
        "Could not open broken.4ccrules:"
    ));
    assert!(contains_label(&frame.nodes, "Line 12"));
    click_labeled(&mut window, &frame.nodes, "OK", &mut view, &ctx);
    assert!(view.dialog.is_none(), "OK closes the refusal");
}

// A refused open's findings are gone when the start page comes back
// (the template pick replaced the document).
#[test]
fn a_template_pick_clears_the_refused_open_lines() {
    let dir = crate::test_support::scratch("stale_refusal");
    let broken = write_file(
        &dir,
        "broken.4ccrules",
        &crate::test_support::parse_error_file(),
    );
    let (ctx, _events, mut window, mut view) = fresh();
    open_path(&mut view, &ctx, &broken);
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(contains_label(
        &frame.nodes,
        "Could not open broken.4ccrules:"
    ));

    // Pick a template, then File > New from template…: no "Could not
    // open" line on the page's return.
    click_prefix(&mut window, &frame.nodes, "4cc Autumn 26", &mut view, &ctx);
    assert!(view.document.is_some(), "the template opened");
    open_start_modal(&mut window, &mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !contains_label(&frame.nodes, "Could not open"),
        "the refusal is gone"
    );
}

/// Ten rules files written to `dir`, as the settings list them: only the
/// files that exist are drawn.
fn ten_recent_files(dir: &Path) -> Vec<String> {
    (0..10)
        .map(|index| {
            write_file(dir, &format!("recent_{index}.4ccrules"), &valid_file())
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

// The start page as a modal with ten recent files is ~615 points tall.
// The shell keeps a window at 960 × 600 points or more, and under the
// 1280-point design width the UI zooms down, so the shortest screen a
// member can meet is 600 points — still under the modal. The harness's
// 1037 × 500-point screen stands for that with margin, its width giving
// the modal its room: a vertical scroll over the modal then brings its
// Close back in reach.
#[test]
fn the_start_modal_scrolls_when_it_outgrows_the_screen() {
    let dir = crate::test_support::scratch("start_modal_scroll");
    let (ctx, _events) = crate::test_support::context();
    seed_settings(&ctx, &dir, ten_recent_files(&dir));
    let mut window = Headless::sized(1037.0, 500.0);
    let mut view = RulesetView::new();
    blank_dirty(&mut view);
    open_start_modal(&mut window, &mut view, &ctx);

    // Premise: the modal's content is taller than the screen — Close
    // sits below its bottom edge until scrolled to.
    let frame = window.draw(&mut view, &ctx);
    let close = node(&frame.nodes, "Close");
    let over_x = centre(close).x;
    assert!(
        close.bounds().expect("drawn").y1 > 500.0,
        "premise: the modal is taller than the screen (Close {:?})",
        close.bounds()
    );

    // A vertical wheel scroll over the modal brings Close inside the
    // screen.
    scroll_until(
        &mut window,
        &mut view,
        &ctx,
        egui::pos2(over_x, 300.0),
        egui::vec2(0.0, -80.0),
        |frame| node(&frame.nodes, "Close").bounds().expect("drawn").y1 <= 500.0,
    )
    .expect("a scroll brought Close inside the screen");

    // The wheel scroll animates over several frames: the button's
    // first on-screen bounds are mid-animation, so draw until egui asks
    // for no next frame and click the fresh ones. Two equal tops are no
    // proof: the animation's tail moves under half a point a frame, so
    // its pixel-rounded top can repeat while it still moves.
    let top = |frame: &Frame| node(&frame.nodes, "Close").bounds().expect("drawn").y0;
    let mut frame = window.draw(&mut view, &ctx);
    for _ in 0..60 {
        if !frame.repaints {
            break;
        }
        frame = window.draw(&mut view, &ctx);
    }
    assert!(!frame.repaints, "the scroll still animates after 60 frames");
    assert_eq!(
        top(&frame),
        top(&window.draw(&mut view, &ctx)),
        "the scroll settled"
    );
    click(&mut window, node(&frame.nodes, "Close"), &mut view, &ctx);
    assert!(!view.start_open, "Close put the start page away");
    assert_name(&view, "Edited");
    assert!(view.document.as_ref().unwrap().is_dirty());
}

// The modal's height cap is for a window shrunk under an open modal
// (the shell's 960 × 600-point minimum still leaves a screen shorter
// than the modal): egui bounds a new modal's first frame
// itself (a new `Area` opens at `spacing.default_area_size`, at most
// the screen), so only then does the cap bind. Scrolled to its end,
// the modal's last row is back on the screen.
#[test]
fn the_start_modal_stays_on_a_shrunk_screen() {
    let dir = crate::test_support::scratch("start_modal_shrink");
    let (ctx, _events) = crate::test_support::context();
    seed_settings(&ctx, &dir, ten_recent_files(&dir));
    let mut window = Headless::sized(1037.0, 648.0);
    let mut view = RulesetView::new();
    blank_dirty(&mut view);
    open_start_modal(&mut window, &mut view, &ctx);

    // The modal opened on the 1037 x 648 screen and settled; its last
    // row's x is where a scroll over it lands.
    let frame = settled(&mut window, &mut view, &ctx);
    let over_x = centre(node(&frame.nodes, "Close")).x;

    // The window shrunk under the open modal: Close sits below the
    // 300-point screen until scrolled to.
    window.screen = egui::vec2(1037.0, 300.0);
    let frame = settled(&mut window, &mut view, &ctx);
    let close = node(&frame.nodes, "Close");
    assert!(
        close.bounds().expect("drawn").y1 > 300.0,
        "premise: the modal outgrows the shrunk screen (Close {:?})",
        close.bounds()
    );
    let frame = scroll_until(
        &mut window,
        &mut view,
        &ctx,
        egui::pos2(over_x, 150.0),
        egui::vec2(0.0, -80.0),
        |frame| node(&frame.nodes, "Close").bounds().expect("drawn").y1 <= 300.0,
    )
    .expect("a wheel scroll brings Close onto the shrunk screen");
    // The cap keeps the scroll viewport inside the screen: a bar's
    // track is its viewport's rect, and every drawn one (the modal's
    // among them) lies inside the screen.
    let tracks: Vec<_> = frame
        .nodes
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(|node| node.bounds())
        .collect();
    assert!(!tracks.is_empty(), "the modal's scroll bar is drawn");
    for track in tracks {
        assert!(
            track.y0 >= 0.0 && track.y1 <= 300.0,
            "a scroll viewport inside the 300-point screen ({track:?})"
        );
    }
}

// The start page's card is as tall as its entries while the pane has the room.
// A pane shrunk under it shrinks the card too: the card ends at the pane's bottom
// margin, and a scroll brings its last line, a refused file's, inside it.
#[test]
fn the_start_pages_card_shrinks_with_its_pane() {
    let dir = crate::test_support::scratch("start_page_shrink");
    let broken = write_file(
        &dir,
        "broken.4ccrules",
        &crate::test_support::parse_error_file(),
    );
    let (ctx, _events, _window, mut view) = fresh();
    seed_settings(&ctx, &dir, ten_recent_files(&dir));
    open_path(&mut view, &ctx, &broken);
    let last_bottom = |frame: &Frame| {
        drawn_line(&frame.nodes, "Line 12, column 39")
            .and_then(accesskit::Node::bounds)
            .expect("the refused file's line")
            .y1
    };
    let mut window = Headless::sized(1037.0, 900.0);
    let frame = settled(&mut window, &mut view, &ctx);
    let card = start_card(&window.ctx);
    assert!(
        last_bottom(&frame) < f64::from(card.bottom()),
        "the card holds its last line unscrolled: {card:?}"
    );
    assert!(
        card.height() > 300.0,
        "premise: the card is taller than the shrunk pane"
    );

    window.screen.y = 300.0;
    settled(&mut window, &mut view, &ctx);
    let card = start_card(&window.ctx);
    let margin = egui::Frame::central_panel(&window.ctx.global_style()).inner_margin;
    let bottom = 300.0 - margin.bottomf();
    assert!(
        (card.bottom() - bottom).abs() <= 1.0,
        "the card ends at the pane's bottom margin, {bottom}: {card:?}"
    );

    let frame = window.draw(&mut view, &ctx);
    assert!(
        last_bottom(&frame) > f64::from(card.bottom()),
        "premise: the last line stands under the card's edge"
    );
    scroll_until(
        &mut window,
        &mut view,
        &ctx,
        card.center(),
        egui::vec2(0.0, -80.0),
        |frame| last_bottom(frame) <= f64::from(card.bottom()),
    )
    .expect("a scroll brings the last line inside the card");
}

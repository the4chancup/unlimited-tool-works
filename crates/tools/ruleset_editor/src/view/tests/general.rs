//! Undo and redo over General edits (RE-GUI-14): two edits in order,
//! undone and redone by the keys and by the Edit menu's buttons; the
//! toolbar's menus switching on hover; the form scrolling sideways when
//! the preview narrows it; and the toolbar's band at the view's edges.

use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;

use super::*;

/// The document's `stats.at_most`.
fn at_most(view: &RulesetView) -> Vec<String> {
    view.document
        .as_ref()
        .map(|document| document.ruleset.stats.at_most.clone())
        .unwrap_or_default()
}

/// Whether the document's `stats.at_most` holds `name`.
pub(super) fn has_at_most(view: &RulesetView, name: &str) -> bool {
    at_most(view).iter().any(|target| target == name)
}

/// The document's `stats.rating` as labels.
fn rating(view: &RulesetView) -> Vec<String> {
    view.document
        .as_ref()
        .map(|document| {
            document
                .ruleset
                .stats
                .rating
                .iter()
                .map(|stat| stat.label().to_string())
                .collect()
        })
        .unwrap_or_default()
}

// RE-GUI-14
#[test]
fn two_edits_undo_and_redo_by_key_and_button() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // Blank's at_most holds attacking_prowess, its rating lacks
    // tight_possession (premises the clicks reverse).
    let frame = window.draw(&mut view, &ctx);
    assert!(has_at_most(&view, "attacking_prowess"));
    assert!(!rating(&view).iter().any(|name| name == "tight_possession"));

    // On the unedited document the Edit menu's entries are disabled.
    click_labeled(
        &mut window,
        &frame.nodes,
        &menu_label("Edit"),
        &mut view,
        &ctx,
    );
    let frame = window.draw(&mut view, &ctx);
    assert!(
        node(&frame.nodes, "Undo Ctrl+Z").is_disabled(),
        "nothing to undo"
    );
    assert!(
        node(&frame.nodes, "Redo Ctrl+Y").is_disabled(),
        "nothing to redo"
    );
    window.frame(vec![key(egui::Key::Escape, egui::Modifiers::NONE)], |ui| {
        show(ui, &mut view, &ctx)
    });

    // Edit 1: uncheck "Attacking Prowess" in the at-most list (the
    // second same-named checkbox, the rating list's being above it).
    let prowess = nodes_labeled(&frame.nodes, "Attacking Prowess");
    assert_eq!(prowess.len(), 2, "one checkbox per checklist");
    click(&mut window, prowess[1], &mut view, &ctx);
    // Edit 2: check "Tight Possession" in the rating list (the first).
    click_drawn_nth(&mut window, &mut view, &ctx, "Tight Possession", 0);
    assert!(!has_at_most(&view, "attacking_prowess"));
    assert!(rating(&view).iter().any(|name| name == "tight_possession"));

    // Ctrl+Z undoes the second edit only; Ctrl+Y redoes it.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert!(
        !rating(&view).iter().any(|name| name == "tight_possession"),
        "the second edit undone"
    );
    assert!(!has_at_most(&view, "attacking_prowess"), "the first kept");
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Y);
    assert!(
        rating(&view).iter().any(|name| name == "tight_possession"),
        "the second edit redone"
    );

    // Two more edits, undone and redone by the Edit menu's buttons:
    // "Attacking Prowess" checked in the rating list (the first) and
    // "Defensive Prowess" unchecked in the at-most list (the second).
    click_drawn_nth(&mut window, &mut view, &ctx, "Attacking Prowess", 0);
    click_drawn_nth(&mut window, &mut view, &ctx, "Defensive Prowess", 1);
    assert!(rating(&view).iter().any(|name| name == "attacking_prowess"));
    assert!(!has_at_most(&view, "defensive_prowess"));

    // In the Edit menu Redo reports disabled with nothing to redo, Undo
    // enabled beside it.
    let frame = window.draw(&mut view, &ctx);
    click_labeled(
        &mut window,
        &frame.nodes,
        &menu_label("Edit"),
        &mut view,
        &ctx,
    );
    let frame = window.draw(&mut view, &ctx);
    assert!(
        node(&frame.nodes, "Redo Ctrl+Y").is_disabled(),
        "nothing to redo"
    );
    assert!(
        !node(&frame.nodes, "Undo Ctrl+Z").is_disabled(),
        "the last edit undoes"
    );
    click_prefix(&mut window, &frame.nodes, "Undo", &mut view, &ctx);
    assert!(
        has_at_most(&view, "defensive_prowess"),
        "the second edit undone by the button"
    );
    assert!(
        rating(&view).iter().any(|name| name == "attacking_prowess"),
        "the first kept"
    );
    menu_click(&mut window, &mut view, &ctx, "Edit", "Redo");
    assert!(
        !has_at_most(&view, "defensive_prowess"),
        "the second edit redone by the button"
    );

    // Ctrl+Shift+Z redoes as Ctrl+Y does.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert!(has_at_most(&view, "defensive_prowess"), "undone again");
    let ctrl_shift_z = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    window.frame(vec![key(egui::Key::Z, ctrl_shift_z)], |ui| {
        show(ui, &mut view, &ctx)
    });
    assert!(
        !has_at_most(&view, "defensive_prowess"),
        "the second edit redone by Ctrl+Shift+Z"
    );
}

/// The single-line text field holding `value` (Name holds the ruleset's
/// name, an unset Event page nothing).
fn text_field<'a>(nodes: &'a [accesskit::Node], value: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some(value))
        .unwrap_or_else(|| panic!("a text field holding {value:?}"))
}

/// Blank's one tier's Rate control on the Tiers section (its rate is
/// 75, a value no other cell of the row holds).
fn rate_spin(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == Role::SpinButton && node.value() == Some("75"))
        .expect("the Rate control")
}

/// The rate of Blank's one tier.
fn rate(view: &RulesetView) -> u8 {
    view.document.as_ref().unwrap().ruleset.tiers[0].rate
}

/// The text field holding `from` focused (a click on it).
pub(super) fn focus_field(
    window: &mut Headless,
    view: &mut RulesetView,
    ctx: &ToolContext,
    from: &str,
) {
    let frame = window.draw(view, ctx);
    click(window, text_field(&frame.nodes, from), view, ctx);
}

/// `text` typed into the focused text field (the field keeps focus
/// between frames, so several calls are one typing gesture).
pub(super) fn type_text(
    window: &mut Headless,
    view: &mut RulesetView,
    ctx: &ToolContext,
    text: &str,
) {
    window.frame(vec![egui::Event::Text(text.to_string())], |ui| {
        show(ui, view, ctx)
    });
}

/// The document's ruleset's name.
pub(super) fn ruleset_name(view: &RulesetView) -> String {
    view.document.as_ref().unwrap().ruleset.name.clone()
}

/// General has no Squad size field: every squad is 23.
#[test]
fn general_draws_no_squad_field() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(
        drawn(&frame.nodes, "Event logo (optional)"),
        "premise: General is drawn"
    );
    assert!(!drawn(&frame.nodes, "Squad size"), "no Squad size field");
}

/// The Event page and Event logo labels say a ruleset can leave them out; the Name's does not.
#[test]
fn the_event_page_and_logo_labels_say_they_are_optional() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "Event page (optional)"));
    assert!(drawn(&frame.nodes, "Event logo (optional)"));
    assert!(drawn(&frame.nodes, "Name"));
    assert!(!drawn(&frame.nodes, "Name (optional)"));
}

/// General's form spaces its rows by the gaps between their boxes, as the
/// draft's does: the Name, Event page and Event logo rows' 18-point boxes 6
/// apart, 24 top to top, and a checklist's rows of checkboxes 8 between their
/// 14-point squares, 22 top to top.
#[test]
fn the_general_fields_stand_24_apart_and_the_checklist_rows_22() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    let nodes = &frame.nodes;
    // The first `role` node right of `label`, on its row.
    let top_right_of = |label: &str, role: Role| {
        let row = node(nodes, label).bounds().expect("a drawn label");
        nodes
            .iter()
            .filter(|node| node.role() == role)
            .filter_map(accesskit::Node::bounds)
            .filter(|b| b.x0 >= row.x1 && b.y0 < row.y1 && b.y1 > row.y0)
            .min_by(|a, b| a.x0.total_cmp(&b.x0))
            .unwrap_or_else(|| panic!("a {role:?} right of {label:?}"))
            .y0
    };
    // The rating checklist's (the first) checkbox `label`'s top.
    let rating_box = |label: &str| {
        nodes_labeled(nodes, label)[0]
            .bounds()
            .expect("a drawn checkbox")
            .y0
    };
    let name = top_right_of("Name", Role::TextInput);
    let page = top_right_of("Event page (optional)", Role::TextInput);
    let logo = top_right_of("Event logo (optional)", Role::Button);
    for (upper, lower, expected, what) in [
        (name, page, 24.0, "the Event page box under the Name box"),
        (
            page,
            logo,
            24.0,
            "the Event logo button under the Event page box",
        ),
        (
            rating_box("Attacking Prowess"),
            rating_box("Finishing"),
            22.0,
            "the rating checklist's second row under its first",
        ),
    ] {
        assert!(
            (lower - upper - expected).abs() <= 0.5,
            "{what}: {} apart, expected {expected}",
            lower - upper
        );
    }
}

// A checklist's first checkbox row stands 17 under its heading's line,
// as the draft's does: the `strong` heading, the `weak` help and the
// `statGrid` have no margins, and the draft's 22-point `tr` holds the
// 18-point checkbox centred in it. The 1280 window keeps the help
// lines to one line, so the distance is a gap and a line's height.
#[test]
fn each_checklist_starts_17_under_its_heading() {
    let (ctx, _events, _window, mut view) = fresh_blank();
    let mut window = Headless::sized(1280.0, 780.0);
    let frame = settled(&mut window, &mut view, &ctx);
    for (heading, nth) in [("Rating stats", 0), ("May sit below the target", 1)] {
        let heading_bottom = node(&frame.nodes, heading)
            .bounds()
            .expect("a drawn heading")
            .y1;
        let box_top = nodes_labeled(&frame.nodes, "Attacking Prowess")[nth]
            .bounds()
            .expect("a drawn checkbox")
            .y0;
        let gap = box_top - heading_bottom;
        assert!(
            (gap - 17.0).abs() <= 1.0,
            "{heading}: the first checkbox row {gap} under the heading, expected 17"
        );
    }
}

/// The note under the Event logo says where the Save editor shows it.
#[test]
fn general_notes_where_the_save_editor_shows_the_logo() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(
        &frame.nodes,
        "The Save editor shows the logo on its top right while this ruleset is picked; a click \
         on it opens the event page."
    ));
}

#[test]
fn ctrl_z_during_a_drag_restores_the_value_before_it() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    view.section = Section::Tiers;
    let frame = settled(&mut window, &mut view, &ctx);
    let rate_control = rate_spin(&frame.nodes);
    // A drag over two frames, the pointer still down.
    let at = centre(rate_control);
    window.frame(pointer_at(at, true), |ui| show(ui, &mut view, &ctx));
    for step in 1..=2 {
        window.frame(
            vec![egui::Event::PointerMoved(egui::pos2(
                at.x + 30.0 * step as f32,
                at.y,
            ))],
            |ui| show(ui, &mut view, &ctx),
        );
    }
    assert_ne!(rate(&view), 75, "premise: the drag changed the rate");
    // Ctrl+Z while the pointer is still down: the drag seals first, so
    // the undo lands before it.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(rate(&view), 75, "back to before the drag");
}

#[test]
fn a_text_field_and_a_click_are_two_undo_entries() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "x");
    assert_eq!(ruleset_name(&view), "New rulesetx");
    // A checkbox click is its own gesture (focus moved Some→Some).
    click_drawn_nth(&mut window, &mut view, &ctx, "Attacking Prowess", 1);
    assert!(!has_at_most(&view, "attacking_prowess"));

    // One undo: the checkbox is back, the name kept.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(ruleset_name(&view), "New rulesetx", "the name kept");
    assert!(has_at_most(&view, "attacking_prowess"), "the checkbox back");
    // A second undo takes the name's whole gesture.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(ruleset_name(&view), "New ruleset");
}

#[test]
fn typing_in_name_is_one_entry_and_focus_move_seals_it() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // Two characters over two frames: one gesture.
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "a");
    type_text(&mut window, &mut view, &ctx, "b");
    // A click on dead space ends the gesture.
    let away = egui::pos2(5.0, 5.0);
    window.frame(pointer_at(away, true), |ui| show(ui, &mut view, &ctx));
    window.frame(pointer_at(away, false), |ui| show(ui, &mut view, &ctx));
    assert_eq!(ruleset_name(&view), "New rulesetab");
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(
        ruleset_name(&view),
        "New ruleset",
        "the whole gesture undone"
    );

    // Focus Name, type, then move focus to Event page and type there:
    // the name's gesture is sealed before the page edit.
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "x");
    focus_field(&mut window, &mut view, &ctx, "");
    type_text(&mut window, &mut view, &ctx, "https://a.b");
    let page = |view: &RulesetView| view.document.as_ref().unwrap().ruleset.page.clone();
    assert_eq!(
        page(&view).as_deref(),
        Some("https://a.b"),
        "premise: the page edit happened"
    );
    window.frame(pointer_at(away, true), |ui| show(ui, &mut view, &ctx));
    window.frame(pointer_at(away, false), |ui| show(ui, &mut view, &ctx));
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(page(&view), None, "the page edit undone");
    assert_eq!(ruleset_name(&view), "New rulesetx", "the name kept");
}

// A checkbox reached with Tab and toggled with Space keeps the
// keyboard, and it is no text field, so the undo keys still act: the
// Space's edit undoes (the Save editor's rating cell is the precedent).
#[test]
fn ctrl_z_while_a_checkbox_holds_the_keyboard_undoes_its_edit() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // "Tight Possession" in the rating list (the first of that name),
    // focused as a Tab lands it: the AccessKit Focus leaves the
    // keyboard on it as Tab would.
    let (pairs, frame) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &ctx));
    let bounds = nodes_labeled(&frame.nodes, "Tight Possession")[0]
        .bounds()
        .expect("the checkbox's bounds");
    action_focus(&mut window, &mut view, &ctx, node_id(&pairs, bounds));
    let space = |pressed: bool| egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        modifiers: egui::Modifiers::NONE,
        repeat: false,
    };
    window.frame(vec![space(true), space(false)], |ui| {
        show(ui, &mut view, &ctx)
    });
    assert!(
        rating(&view).iter().any(|name| name == "tight_possession"),
        "premise: the Space press checked it"
    );
    assert!(
        window.ctx.egui_wants_keyboard_input(),
        "premise: the checkbox holds the keyboard"
    );
    assert!(
        !window.ctx.text_edit_focused(),
        "premise: it is no text field"
    );

    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert!(
        !rating(&view).iter().any(|name| name == "tight_possession"),
        "the checkbox's edit undone"
    );
}

// The Edit menu's Undo is enabled while a text field's edit is still
// unsealed, the first undo's step: the menu opens through an AccessKit
// click rather than the pointer's, since a press would end the field's
// gesture and seal it before the menu's first draw.
#[test]
fn the_edit_menus_undo_covers_the_gesture_in_flight() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    focus_field(&mut window, &mut view, &ctx, "New ruleset");
    type_text(&mut window, &mut view, &ctx, "x");
    assert_eq!(
        ruleset_name(&view),
        "New rulesetx",
        "premise: the typing landed"
    );
    assert!(
        window.ctx.text_edit_focused(),
        "premise: the field still holds the keyboard, its edit unsealed"
    );

    let (pairs, frame) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &ctx));
    let bounds = node(&frame.nodes, &menu_label("Edit"))
        .bounds()
        .expect("the Edit menu button's bounds");
    action_click(&mut window, &mut view, &ctx, node_id(&pairs, bounds));
    let frame = window.draw(&mut view, &ctx);
    assert!(
        !node(&frame.nodes, "Undo Ctrl+Z").is_disabled(),
        "Undo is enabled on the frame the menu first draws"
    );
    click_prefix(&mut window, &frame.nodes, "Undo", &mut view, &ctx);
    assert_eq!(ruleset_name(&view), "New ruleset", "the typing undone");
}

// After an undo, a gesture still in flight is a new edit waiting to seal,
// and sealing it empties the redo history: Redo is disabled while it
// differs, where Undo stays enabled to step over it. The menu opens
// through the AccessKit click, which moves no keyboard focus: a pointer
// press would seal the gesture before the menu's first draw.
#[test]
fn the_edit_menus_redo_is_disabled_over_the_gesture_in_flight() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    // One edit, undone: Redo has a step it could offer.
    click_drawn_nth(&mut window, &mut view, &ctx, "Attacking Prowess", 1);
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert!(
        view.document.as_ref().unwrap().can_redo(),
        "premise: the undo left a step to redo"
    );

    // "Tight Possession" focused as a Tab lands it, then toggled with
    // Space: a differing edit still in flight.
    let (pairs, frame) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &ctx));
    let bounds = nodes_labeled(&frame.nodes, "Tight Possession")[0]
        .bounds()
        .expect("the checkbox's bounds");
    action_focus(&mut window, &mut view, &ctx, node_id(&pairs, bounds));
    let space = |pressed: bool| egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        modifiers: egui::Modifiers::NONE,
        repeat: false,
    };
    window.frame(vec![space(true), space(false)], |ui| {
        show(ui, &mut view, &ctx)
    });
    assert!(
        rating(&view).iter().any(|name| name == "tight_possession"),
        "premise: the Space press checked it"
    );
    assert!(
        window.ctx.egui_wants_keyboard_input(),
        "premise: the checkbox still holds the keyboard, its edit unsealed"
    );

    let (pairs, frame) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &ctx));
    let bounds = node(&frame.nodes, &menu_label("Edit"))
        .bounds()
        .expect("the Edit menu button's bounds");
    action_click(&mut window, &mut view, &ctx, node_id(&pairs, bounds));
    let frame = window.draw(&mut view, &ctx);
    assert!(
        node(&frame.nodes, "Redo Ctrl+Y").is_disabled(),
        "Redo is disabled while the gesture in flight differs"
    );
    assert!(
        !node(&frame.nodes, "Undo Ctrl+Z").is_disabled(),
        "Undo is enabled"
    );
}

/// The "Attacking Prowess" at-most box unchecked (the second of that
/// name): one recorded edit.
pub(super) fn edited(window: &mut Headless, view: &mut RulesetView, ctx: &ToolContext) {
    click_drawn_nth(window, view, ctx, "Attacking Prowess", 1);
    assert!(
        !has_at_most(view, "attacking_prowess"),
        "premise: the click edited the ruleset"
    );
}

/// `edited`, then the edit undone: a step waits for Redo.
fn edited_and_undone(window: &mut Headless, view: &mut RulesetView, ctx: &ToolContext) {
    edited(window, view, ctx);
    ctrl_key(window, view, ctx, egui::Key::Z);
    assert!(has_at_most(view, "attacking_prowess"), "premise: undone");
}

// A shortcut pressed while a menu is open closes it, as a click on an
// entry does: every arm of the toolbar's close guard, each from a fresh
// scene with the Edit menu up, the key's own premise set before it.
#[test]
fn a_shortcut_pressed_over_an_open_menu_closes_it() {
    type Case = (
        &'static str,
        egui::Key,
        &'static dyn Fn(&mut Headless, &mut RulesetView, &ToolContext),
    );
    let cases: Vec<Case> = vec![
        ("Ctrl+S", egui::Key::S, &|_, _, _| {}),
        ("Ctrl+Z", egui::Key::Z, &edited),
        ("Ctrl+Y", egui::Key::Y, &edited_and_undone),
    ];
    for (name, pressed, prepare) in cases {
        let (ctx, _events, _path, mut view) = official_opened("shortcut_closes_menu");
        let mut window = Headless::new();
        prepare(&mut window, &mut view, &ctx);
        let frame = window.draw(&mut view, &ctx);
        click_labeled(
            &mut window,
            &frame.nodes,
            &menu_label("Edit"),
            &mut view,
            &ctx,
        );
        window.draw(&mut view, &ctx);
        assert!(
            egui::Popup::is_any_open(&window.ctx),
            "premise: the Edit menu is open"
        );

        window.frame(vec![key(pressed, egui::Modifiers::CTRL)], |ui| {
            show(ui, &mut view, &ctx)
        });
        window.draw(&mut view, &ctx);
        assert!(
            !egui::Popup::is_any_open(&window.ctx),
            "{name}: the menu closed on the shortcut's frame"
        );
    }
}

/// A menu entry picked with the arrow keys and Enter closes its menu. No
/// pointer is clicked, which closes a menu by itself.
#[test]
fn enter_on_a_menu_entry_closes_the_menu() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    edited(&mut window, &mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    click_labeled(
        &mut window,
        &frame.nodes,
        &menu_label("Edit"),
        &mut view,
        &ctx,
    );
    let frame = window.draw(&mut view, &ctx);
    assert!(
        drawn(&frame.nodes, "Redo Ctrl+Y"),
        "premise: the menu is open"
    );
    for pressed in [egui::Key::ArrowDown, egui::Key::Enter] {
        window.frame(vec![key(pressed, egui::Modifiers::NONE)], |ui| {
            show(ui, &mut view, &ctx)
        });
    }
    assert!(
        has_at_most(&view, "attacking_prowess"),
        "premise: Enter picked Undo"
    );
    for _ in 0..2 {
        let frame = window.draw(&mut view, &ctx);
        assert!(
            !drawn(&frame.nodes, "Redo Ctrl+Y"),
            "the menu's other entry is gone"
        );
    }
}

/// One frame of `view` under an `egui::Modal`, as the shell's Settings,
/// Report a problem, the update dialog or About stands over the tool's
/// view: egui marks the layer modal at the frame's end, so the frame
/// before a gated key must draw it already.
fn frame_under_modal(
    window: &mut Headless,
    view: &mut RulesetView,
    ctx: &ToolContext,
    events: Vec<egui::Event>,
) {
    window.frame(events, |ui| {
        show(ui, view, ctx);
        egui::Modal::new(egui::Id::unique("shell_modal")).show(ui.ctx(), |ui| {
            ui.label("modal");
        });
    });
}

// The shell's own modals are egui's top modal layer over the tool's
// view, and the same rule holds: no shortcut acts behind one — an undo
// under Settings would step the document unseen.
#[test]
fn no_shortcut_acts_behind_a_shell_modal() {
    let (ctx, _events, path, mut view) = official_opened("shell_modal_shortcuts");
    let mut window = Headless::new();
    // Two edits — "Attacking Prowess" unchecked, "Tight Possession"
    // checked — the second undone: a step to undo and one to redo, the
    // file not yet written with them.
    edited(&mut window, &mut view, &ctx);
    click_drawn_nth(&mut window, &mut view, &ctx, "Tight Possession", 0);
    assert!(
        rating(&view).iter().any(|name| name == "tight_possession"),
        "premise: a second edit"
    );
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert!(
        !rating(&view).iter().any(|name| name == "tight_possession"),
        "premise: a step to redo"
    );
    let before = std::fs::read(&path).unwrap();

    frame_under_modal(&mut window, &mut view, &ctx, Vec::new());
    assert!(
        window
            .ctx
            .memory(|memory| memory.top_modal_layer())
            .is_some(),
        "premise: egui's top modal layer is registered"
    );
    frame_under_modal(
        &mut window,
        &mut view,
        &ctx,
        vec![key(egui::Key::Z, egui::Modifiers::CTRL)],
    );
    assert!(
        !has_at_most(&view, "attacking_prowess"),
        "no undo behind the modal"
    );
    frame_under_modal(
        &mut window,
        &mut view,
        &ctx,
        vec![key(egui::Key::Y, egui::Modifiers::CTRL)],
    );
    assert!(
        !rating(&view).iter().any(|name| name == "tight_possession"),
        "no redo behind the modal"
    );
    frame_under_modal(
        &mut window,
        &mut view,
        &ctx,
        vec![key(egui::Key::S, egui::Modifiers::CTRL)],
    );
    assert_file_unchanged(&path, &before);
}

#[test]
fn the_checklists_draw_held_stats_checked_and_a_toggle_keeps_the_rest() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = window.draw(&mut view, &ctx);
    // Blank's rating holds "Dribbling" but not "Tight Possession" (the
    // checklist's drawn state, `Toggled` on the checkbox nodes).
    let toggled = |nodes: &[accesskit::Node], label: &str| {
        nodes_labeled(nodes, label)
            .into_iter()
            .map(|node| node.toggled())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        toggled(&frame.nodes, "Dribbling"),
        [
            Some(accesskit::Toggled::True),
            Some(accesskit::Toggled::False)
        ],
        "held in rating, not in at-most"
    );
    assert_eq!(
        toggled(&frame.nodes, "Tight Possession"),
        [
            Some(accesskit::Toggled::False),
            Some(accesskit::Toggled::False)
        ],
        "held in neither"
    );

    // Uncheck "Dribbling" in the rating list (the first): the others stay.
    click(
        &mut window,
        nodes_labeled(&frame.nodes, "Dribbling")[0],
        &mut view,
        &ctx,
    );
    let rating = rating(&view);
    assert!(!rating.iter().any(|name| name == "dribbling"), "unticked");
    for held in ["ball_control", "speed", "stamina"] {
        assert!(
            rating.iter().any(|name| name == held),
            "{held} is still rated"
        );
    }
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(
        toggled(&frame.nodes, "Ball Control")[0],
        Some(accesskit::Toggled::True),
        "the neighbours stay checked"
    );

    // Tick "Tight Possession" in the at-most list (the second): that list
    // alone gains it.
    let mut expected = at_most(&view);
    expected.push("tight_possession".to_string());
    click_nth(
        &mut window,
        &frame.nodes,
        "Tight Possession",
        1,
        &mut view,
        &ctx,
    );
    assert_eq!(at_most(&view), expected, "ticked into the at-most list");
    assert_eq!(self::rating(&view), rating, "the rating list as it was");
}

/// The preview panel's left edge: its fill is the panel-coloured rect
/// reaching the window's right edge between the toolbar and the bottom
/// bar (the `PanelState`'s id follows the scope the panels are drawn
/// in; the painted edge is what the member sees).
fn preview_left(window: &Headless, frame: &Frame) -> f64 {
    f64::from(preview_fill(frame, &window.ctx, window.screen).left())
}

// The draft's `.center` scrolls, it never clips: with Show preview on,
// the General checklist's fifth column starts past the central panel's
// right edge and a horizontal scroll over the form brings it in reach.
// The harness draws the tool 1037 points wide with no zoom, narrower
// than any layout the shell gives it: a window under the 1280-point
// design width is zoomed down (`width_zoom`) and still laid out 1280
// points wide.
#[test]
fn the_form_scrolls_sideways_to_its_rightmost_checkbox() {
    let (ctx, _events) = crate::test_support::context();
    let mut window = Headless::sized(1037.0, 648.0);
    let mut view = RulesetView::new();
    open_document(&mut view, crate::document::blank());
    view.show_preview = true;

    // The first checklist row's rightmost checkbox (the rating list's
    // fifth stat); the same label sits in the at-most list below, so the
    // first drawn top to bottom is the rating one's.
    let label = crate::summary::human(ABILITY_STATS[4]);
    let frame = window.draw(&mut view, &ctx);
    let right = preview_left(&window, &frame);
    let bounds = nodes_labeled(&frame.nodes, &label)[0]
        .bounds()
        .expect("the checkbox is drawn");
    assert!(
        bounds.x1 > right,
        "premise: the rightmost checkbox starts past the panel's right edge ({bounds:?} vs x={right})"
    );

    // A horizontal wheel scroll over the form, the pointer inside the
    // section's painted frame (right of the rail, left of the preview).
    let section = panel_fill_at(&frame, &window.ctx, |rect| {
        rect.height() > 100.0
            && rect.width() > 60.0
            && rect.left() > 100.0
            && f64::from(rect.right()) < right
    })
    .first()
    .copied()
    .expect("the section's fill");
    let frame = scroll_until(
        &mut window,
        &mut view,
        &ctx,
        egui::pos2(section.left() + 30.0, section.center().y),
        egui::vec2(-200.0, 0.0),
        |frame| {
            nodes_labeled(&frame.nodes, &label)[0]
                .bounds()
                .expect("the checkbox is drawn")
                .x1
                <= right
        },
    )
    .expect("a horizontal scroll brought the checkbox inside");

    let was_rated = rating(&view).iter().any(|name| name == ABILITY_STATS[4]);
    click(
        &mut window,
        nodes_labeled(&frame.nodes, &label)[0],
        &mut view,
        &ctx,
    );
    assert_eq!(
        rating(&view).iter().any(|name| name == ABILITY_STATS[4]),
        !was_rated,
        "the click toggled the stat"
    );
}

/// The Event logo's dialog stubbed to return `path`, then Choose
/// picture… clicked.
pub(super) fn choose_picture(
    window: &mut Headless,
    view: &mut RulesetView,
    ctx: &ToolContext,
    path: &Path,
) {
    let picked = path.to_path_buf();
    view.logo.dialog = Box::new(move |_| Some(picked.clone()));
    let frame = settled(window, view, ctx);
    click_labeled(window, &frame.nodes, "Choose picture…", view, ctx);
}

/// A 40 × 40 PNG of under 3 KB written to `dir`: a gradient, which
/// compresses partly, as a small logo does. Its bytes are not the ones
/// the logo field's own encoder makes of the same pixels, so a stored
/// copy equal to the file was not encoded again.
pub(super) fn small_png(dir: &Path) -> PathBuf {
    use image::ImageEncoder as _;
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    // The blue channel is noise from a fixed sequence (a linear
    // congruential one), which keeps the file from compressing below
    // 2 KB.
    let mut noise: u32 = 1;
    let mut pixels = Vec::new();
    for y in 0..40u8 {
        for x in 0..40u8 {
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let [_, _, blue, _] = noise.to_be_bytes();
            pixels.extend_from_slice(&[x * 6, y * 6, blue, 255]);
        }
    }
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Best, FilterType::Adaptive)
        .write_image(&pixels, 40, 40, image::ExtendedColorType::Rgba8)
        .expect("the picture encodes");
    assert_ne!(
        png,
        dds_convert::encode_png(&pixels, 40, 40).expect("the picture encodes"),
        "premise: the file's bytes are not a re-encoding's"
    );
    write_bytes(dir, "small.png", &png)
}

/// `bytes` written to `dir/name`; the path.
fn write_bytes(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// A copy in `dir` of `dds_convert`'s test fixture `name` (described in
/// that crate's `tests/fixtures/README.md`); the path.
fn dds_convert_fixture(dir: &Path, name: &str) -> PathBuf {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/dds_convert/tests/fixtures");
    write_bytes(dir, name, &std::fs::read(fixtures.join(name)).unwrap())
}

/// The document's logo decoded: its width and height in pixels.
fn logo_size(view: &RulesetView) -> (u32, u32) {
    let png = view
        .document
        .as_ref()
        .expect("a document")
        .ruleset
        .logo_png()
        .expect("a logo");
    let decoded =
        dds_convert::decode(&png, dds_convert::SourceFormat::Png).expect("the logo is a PNG");
    (decoded.width, decoded.height)
}

/// The document's logo text.
fn logo_text(view: &RulesetView) -> Option<String> {
    view.document
        .as_ref()
        .expect("a document")
        .ruleset
        .logo
        .clone()
}

/// The bounds of the node labeled (or valued) `label`.
fn bounds_of(nodes: &[accesskit::Node], label: &str) -> accesskit::Rect {
    node(nodes, label)
        .bounds()
        .unwrap_or_else(|| panic!("{label:?} has bounds"))
}

/// The Event logo field's picture: the image node (the row's label
/// carries the same words).
fn logo_picture(nodes: &[accesskit::Node]) -> Option<accesskit::Rect> {
    nodes
        .iter()
        .find(|node| node.role() == Role::Image && node.label() == Some("Event logo"))
        .and_then(accesskit::Node::bounds)
}

/// Whether `right` stands on `left`'s row, after it.
pub(super) fn beside(left: accesskit::Rect, right: accesskit::Rect) -> bool {
    right.x0 >= left.x1 && right.y0 < left.y1 && right.y1 > left.y0
}

// RE-GUI-19
#[test]
fn a_png_that_fits_shows_28_high_and_is_stored_as_it_is() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    assert_eq!(logo_text(&view), None, "premise: Blank has no logo");
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "None"), "no logo: a weak None");
    assert!(!drawn(&frame.nodes, "Remove"), "no logo, no Remove");

    let path = small_png(&crate::test_support::scratch("event_logo_small"));
    let png = std::fs::read(&path).unwrap();
    choose_picture(&mut window, &mut view, &ctx, &path);
    assert_eq!(
        view.document.as_ref().unwrap().ruleset.logo_png(),
        Some(png.clone()),
        "the picked file is the logo, byte for byte"
    );
    let frame = settled(&mut window, &mut view, &ctx);
    let picture = logo_picture(&frame.nodes).expect("the picture is drawn");
    assert_eq!(picture.y1 - picture.y0, 28.0, "28 points high");
    let choose = bounds_of(&frame.nodes, "Choose picture…");
    assert!(beside(picture, choose), "Choose picture… after the picture");
    assert!(
        beside(choose, bounds_of(&frame.nodes, "Remove")),
        "Remove beside Choose picture…"
    );
    assert!(!drawn(&frame.nodes, "None"));

    // Remove clears the logo, and the field draws None again.
    click_labeled(&mut window, &frame.nodes, "Remove", &mut view, &ctx);
    assert_eq!(logo_text(&view), None, "Remove clears the logo");
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "None"));
    assert_eq!(logo_picture(&frame.nodes), None);

    // The pick and Remove are edits like any other: the first Ctrl+Z
    // brings the logo back, the second takes the pick back.
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(
        view.document.as_ref().unwrap().ruleset.logo_png(),
        Some(png),
        "Remove undone"
    );
    ctrl_key(&mut window, &mut view, &ctx, egui::Key::Z);
    assert_eq!(logo_text(&view), None, "the pick undone");
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(drawn(&frame.nodes, "None"));
    assert_eq!(logo_picture(&frame.nodes), None);
}

// RE-GUI-19
#[test]
fn a_big_jpeg_is_made_smaller_to_fit_and_stored_as_a_png() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let dir = crate::test_support::scratch("event_logo_jpeg");
    let path = dir.join("wide.jpg");
    image::RgbImage::from_pixel(1000, 500, image::Rgb([200, 30, 30]))
        .save(&path)
        .expect("the JPEG is written");
    choose_picture(&mut window, &mut view, &ctx, &path);
    assert_eq!(logo_size(&view), (112, 56), "fitted into 168 × 56");
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(
        !contains_label(&frame.nodes, "is not a picture"),
        "no refusal"
    );
}

// RE-GUI-19
#[test]
fn a_jpeg_xl_is_stored_as_the_same_picture_in_webp_is() {
    // Both files decode to `source.png`'s pixels, 32 × 16, and neither is
    // a PNG, so each is encoded again. That encode zeroes the colour under
    // its fully transparent texels, so the logo is not those pixels exactly.
    let dir = crate::test_support::scratch("event_logo_jxl");
    let mut logos = Vec::new();
    for name in ["source.webp", "source.lossless.jxl"] {
        let (ctx, _events, mut window, mut view) = fresh_blank();
        choose_picture(
            &mut window,
            &mut view,
            &ctx,
            &dds_convert_fixture(&dir, name),
        );
        assert!(logo_text(&view).is_some(), "{name} is taken");
        assert_eq!(logo_size(&view), (32, 16), "{name} keeps its size");
        logos.push(view.document.as_ref().unwrap().ruleset.logo_png());
    }
    assert_eq!(logos[1], logos[0]);
}

// RE-GUI-19
#[test]
fn a_big_picture_made_smaller_keeps_its_edge_against_transparency_white() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let dir = crate::test_support::scratch("event_logo_edge");
    // Opaque white on the left half, transparent black on the right.
    let (width, height) = (336, 112);
    let mut pixels = Vec::new();
    for _ in 0..height {
        for x in 0..width {
            let texel = if x < width / 2 { [255; 4] } else { [0; 4] };
            pixels.extend_from_slice(&texel);
        }
    }
    let png = dds_convert::encode_png(&pixels, width, height).expect("the picture encodes");
    choose_picture(
        &mut window,
        &mut view,
        &ctx,
        &write_bytes(&dir, "edge.png", &png),
    );
    assert_eq!(logo_size(&view), (168, 56), "premise: fitted into 168 × 56");

    let stored = view
        .document
        .as_ref()
        .expect("a document")
        .ruleset
        .logo_png()
        .expect("a logo");
    let decoded =
        dds_convert::decode(&stored, dds_convert::SourceFormat::Png).expect("the logo is a PNG");
    let texels = decoded.mips[0].as_chunks::<4>().0;
    assert!(
        texels.iter().any(|texel| texel[3] > 0 && texel[3] < 255),
        "premise: a texel straddles the edge"
    );
    for (index, texel) in texels.iter().enumerate() {
        if texel[3] > 0 {
            assert!(
                texel[..3].iter().all(|&channel| channel >= 250),
                "texel {index} (x {}) reads {texel:?}",
                index % 168
            );
        }
    }
}

// RE-GUI-19
#[test]
fn a_file_that_is_no_picture_is_refused_with_its_line_and_the_logo_kept() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let dir = crate::test_support::scratch("event_logo_refused");
    choose_picture(&mut window, &mut view, &ctx, &small_png(&dir));
    let kept = logo_text(&view).expect("premise: the PNG was taken");

    let text = write_bytes(&dir, "logo.png", b"not a picture");
    choose_picture(&mut window, &mut view, &ctx, &text);
    assert_eq!(logo_text(&view).as_deref(), Some(kept.as_str()));
    let frame = settled(&mut window, &mut view, &ctx);
    let line = "logo.png is not a picture";
    assert!(
        beside(
            bounds_of(&frame.nodes, "Remove"),
            bounds_of(&frame.nodes, line)
        ),
        "the refusal beside the buttons"
    );

    // A file that does not read keeps its own line, which replaces the
    // last one.
    choose_picture(&mut window, &mut view, &ctx, &dir.join("missing.png"));
    assert_eq!(logo_text(&view).as_deref(), Some(kept.as_str()));
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(contains_label(
        &frame.nodes,
        "missing.png could not be read: "
    ));
    assert!(!drawn(&frame.nodes, line), "the newest refusal replaces it");

    // A pick that is taken clears the line.
    choose_picture(&mut window, &mut view, &ctx, &small_png(&dir));
    let frame = settled(&mut window, &mut view, &ctx);
    assert!(!contains_label(&frame.nodes, "missing.png"));
}

/// The Event page box: General's one text box not holding the name.
fn page_box<'a>(nodes: &'a [accesskit::Node], name: &str) -> &'a accesskit::Node {
    let boxes: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == Role::TextInput && node.value() != Some(name))
        .collect();
    assert_eq!(boxes.len(), 1, "one text box beside Name");
    boxes[0]
}

// RE-GUI-19
#[test]
fn an_event_page_that_is_no_web_address_is_a_general_problem() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(rail_labels(&frame.nodes)[0], "General", "premise: no mark");
    click(
        &mut window,
        page_box(&frame.nodes, "New ruleset"),
        &mut view,
        &ctx,
    );
    type_text(&mut window, &mut view, &ctx, "www.example");
    let ruleset = &view.document.as_ref().unwrap().ruleset;
    assert_eq!(ruleset.page.as_deref(), Some("www.example"));
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(rail_labels(&frame.nodes)[0], "General ⚠");
    assert!(contains_label(&frame.nodes, "✖ 1 problem:"));

    // An emptied box stores no page, and the problem goes.
    let backspaces = vec![key(egui::Key::Backspace, egui::Modifiers::NONE); "www.example".len()];
    window.frame(backspaces, |ui| show(ui, &mut view, &ctx));
    assert_eq!(view.document.as_ref().unwrap().ruleset.page, None);
    let frame = window.draw(&mut view, &ctx);
    assert_eq!(rail_labels(&frame.nodes)[0], "General");
}

/// The toolbar is a menu bar: with File open, the pointer entering Edit's
/// button (no click) opens Edit and closes File.
#[test]
fn hovering_edit_while_file_is_open_switches_the_menus() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = window.draw(&mut view, &ctx);
    let edit = centre(node(&frame.nodes, &menu_label("Edit")));
    let file = menu_label("File");
    click_labeled(&mut window, &frame.nodes, &file, &mut view, &ctx);
    let frame = window.draw(&mut view, &ctx);
    assert!(
        contains_label(&frame.nodes, "New from template"),
        "premise: the File menu is open"
    );

    window.frame(vec![egui::Event::PointerMoved(edit)], |ui| {
        show(ui, &mut view, &ctx)
    });
    let frame = window.draw(&mut view, &ctx);
    assert!(contains_label(&frame.nodes, "Undo"), "the Edit menu opened");
    assert!(
        !contains_label(&frame.nodes, "New from template"),
        "the File menu closed"
    );
}

/// The toolbar's row keeps 3 points clear of its panel's top and of the
/// panel's line under it (the draft's `.top` padding): the File menu
/// button's top stands 3 under the panel's top, the line's top 3 under
/// the button's bottom.
#[test]
fn the_toolbars_row_stands_3_points_inside_its_panel() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    let file = node(&frame.nodes, &menu_label("File"))
        .bounds()
        .expect("the File menu button's bounds");
    let visuals = window.ctx.global_style().visuals.clone();
    // The toolbar's own fill: a rect the band's height from the view's top
    // — not the window's fill, which shares the panel colour and the
    // (0, 0) corner.
    let panel = frame
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.fill == visuals.panel_fill
                    && rect.rect.left() == 0.0
                    && rect.rect.top() == 0.0
                    && rect.rect.height() < 40.0 =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .expect("the toolbar panel's fill");
    assert_eq!(
        file.y0,
        f64::from(panel.top()) + 3.0,
        "the button's top 3 under it"
    );

    let stroke = visuals.widgets.noninteractive.bg_stroke;
    let line = frame
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && f64::from(points[0].y) > file.y1
                    && f64::from(points[0].y) < file.y1 + 10.0 =>
            {
                Some(f64::from(points[0].y))
            }
            _ => None,
        })
        .min_by(|a, b| a.partial_cmp(b).expect("ordered lines"))
        .expect("the panel's line under the toolbar's row");
    // The stroke centres on `line`: its top stands `bottom` under the row.
    let line_top = line - 0.5 * f64::from(stroke.width);
    assert_eq!(line_top, file.y1 + 3.0, "the line 3 under the button");
    assert_eq!(
        f64::from(panel.bottom()),
        line_top,
        "the fill's bottom meets the line"
    );
}

/// With a document open the layout runs to the view's edges (the
/// draft's `.bleed`): the toolbar's fill spans the view's width from
/// its top, the File menu `TOOLBAR_MARGIN.left` in from the left.
#[test]
fn the_toolbars_band_starts_at_the_views_left_and_top_edges() {
    let (ctx, _events, mut window, mut view) = fresh_blank();
    let frame = settled(&mut window, &mut view, &ctx);
    let file = node(&frame.nodes, &menu_label("File"))
        .bounds()
        .expect("the File menu button's bounds");
    assert_eq!(
        file.x0,
        f64::from(TOOLBAR_MARGIN.left),
        "the File menu stands the toolbar margin in from the left edge"
    );
    let band = panel_fill_at(&frame, &window.ctx, |rect| {
        rect.left() == 0.0 && rect.top() == 0.0 && rect.height() < 100.0
    });
    assert_eq!(
        band.first()
            .expect("the band's fill at the view's top")
            .right(),
        800.0,
        "the band spans the view's width"
    );

    // The framed toggle at the row's right end: `TOOLBAR_MARGIN.right`
    // inside the band's edge, and under the pointer a visible outline —
    // the bar's menu style would paint it flat.
    let preview = node(&frame.nodes, "Show preview")
        .bounds()
        .expect("the Show preview toggle's bounds");
    assert_eq!(
        preview.x1,
        800.0 - 8.0,
        "the toggle's right edge 8 inside the band's (TOOLBAR_MARGIN.right)"
    );
    let at = centre(node(&frame.nodes, "Show preview"));
    window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        show(ui, &mut view, &ctx)
    });
    let frame = window.draw(&mut view, &ctx);
    let outlined = frame.shapes.iter().any(|clipped| match &clipped.shape {
        egui::Shape::Rect(rect) => {
            !rect.stroke.is_empty()
                && (f64::from(rect.rect.left()) - preview.x0).abs() <= 1.0
                && (f64::from(rect.rect.right()) - preview.x1).abs() <= 1.0
                && (f64::from(rect.rect.top()) - preview.y0).abs() <= 1.0
                && (f64::from(rect.rect.bottom()) - preview.y1).abs() <= 1.0
        }
        _ => false,
    });
    assert!(outlined, "the hovered toggle keeps its outline");
}

use super::*;

/// The dialog's nodes with the Kit slots dialog open over team 701's
/// PES 17 view (the fixture `open_kit_slots` drives).
fn kit_nodes(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    open_kit_slots(window, view, 701).0
}

/// The centre of `bounds` on the x axis.
fn centre_x(bounds: accesskit::Rect) -> f64 {
    (bounds.x0 + bounds.x1) / 2.0
}

// The two value columns' heads stand once over the grid, weak, each
// box's centre under its head's centre — the rows carry no words of
// their own.
#[test]
fn the_heads_stand_once_over_their_boxes() {
    let path = fixture(PesVersion::Pes17, "kit_slot_heads");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let nodes = kit_nodes(&mut window, &mut view);

    for head in ["Number", "Bound team ID"] {
        let labels: Vec<&accesskit::Node> = nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(head))
            .collect();
        assert_eq!(labels.len(), 1, "{head:?} drawn once: {labels:?}");
    }

    let number_head = label_bounds(&nodes, "Number");
    let bound_head = label_bounds(&nodes, "Bound team ID");
    for slot in 1..=10 {
        let row_y = label_bounds(&nodes, &format!("Slot {slot}")).y0;
        let mut boxes: Vec<accesskit::Rect> = nodes
            .iter()
            .filter(|node| node.role() == Role::SpinButton)
            .filter_map(accesskit::Node::bounds)
            .filter(|bounds| (bounds.y0 - row_y).abs() < 4.0 && bounds.x1 - bounds.x0 > 40.0)
            .collect();
        boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        assert_eq!(boxes.len(), 2, "slot {slot}'s two boxes");
        assert!(
            (centre_x(boxes[0]) - centre_x(number_head)).abs() <= 1.0,
            "slot {slot}'s Number box under its head ({:?} vs {number_head:?})",
            boxes[0]
        );
        assert!(
            (centre_x(boxes[1]) - centre_x(bound_head)).abs() <= 1.0,
            "slot {slot}'s Bound team ID box under its head ({:?} vs {bound_head:?})",
            boxes[1]
        );
    }
}

// The grid shares the dialog's body as the draft's table does: the heads
// (and, by the test above, their boxes) centred where the draft centres
// them, the Slot labels 4 in, the dialog kept at its 360 points.
#[test]
fn the_grid_shares_the_body_as_the_drafts_table_does() {
    let path = fixture(PesVersion::Pes17, "kit_slot_grid_width");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let nodes = kit_nodes(&mut window, &mut view);
    let outer = window
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("save_editor_kit_slots")))
        .expect("the dialog's modal has an area");
    // A grid wider than the body would widen the dialog, its right edge
    // moving with it.
    assert!(
        (outer.width() - 360.0).abs() <= 0.5,
        "the dialog keeps its 360 points, not {}",
        outer.width()
    );
    // The draft's `width:100%` table: each column its widest cell plus 8
    // points of padding, scaled up to the body's width (the dialog's 360
    // less its 13-point margin and stroke each side), the Slot labels 4 in.
    let left = f64::from(outer.left()) + 13.0;
    let body = f64::from(outer.width()) - 26.0;
    let mut text = |text: &str| -> f64 {
        let mut width = 0.0;
        window.frame(Vec::new(), |ui| {
            width = f64::from(
                egui::WidgetText::from(text)
                    .into_galley(ui, None, f32::INFINITY, egui::FontSelection::Default)
                    .size()
                    .x,
            );
        });
        width
    };
    let boxes = right_of_label(&nodes, "Slot 1", Role::SpinButton);
    let first = boxes[0].bounds().expect("slot 1's Number box");
    let box_width = first.x1 - first.x0;
    let natural = [
        text("Slot 10"),
        text("Number").max(box_width),
        text("Bound team ID").max(box_width),
    ];
    let scale = body / natural.iter().map(|n| n + 8.0).sum::<f64>();
    let [slot, number, bound] = natural.map(|n| (n + 8.0) * scale);
    let (number_centre, bound_centre) = (
        left + slot + number / 2.0,
        left + slot + number + bound / 2.0,
    );

    let slot_label = label_bounds(&nodes, "Slot 1");
    assert!(
        (slot_label.x0 - left - 4.0).abs() <= 1.0,
        "the Slot labels 4 in from the body's left {left}: {slot_label:?}"
    );
    for (name, centre) in [("Number", number_centre), ("Bound team ID", bound_centre)] {
        let head = label_bounds(&nodes, name);
        assert!(
            (centre_x(head) - centre).abs() <= 1.0,
            "{name}'s head centred at the draft's {centre}: {head:?}"
        );
    }
}

// The Kit slot assignments dialog (the team view's `Kit slots…` button):
// it opens, a slot's Number edit is one undoable edit, Close closes it.
#[test]
fn the_kit_slots_dialog_opens_edits_and_closes() {
    let (mut view, mut window) = open_734_with("kit_slots_dialog", &[], 0);
    open_team_view(&mut window, &mut view, 734);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Kit slots\u{2026}"),
        &mut view,
    );

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        label_value(&nodes, "Kit slot assignments"),
        "the dialog's title"
    );
    let before = team_entry(&view, 734).kit_slots.expect("PES 17 kit slots");
    assert_ne!(
        before[0].number, before[1].number,
        "premise: a box drawing slot 1's number on slot 2's row shows"
    );
    // Slot 2's row, so an edit written to the first slot shows: Number and
    // Bound team ID, in x order.
    let number = right_of_label(&nodes, "Slot 2", Role::SpinButton)
        .first()
        .copied()
        .expect("slot 2's Number");
    assert_eq!(
        number.value(),
        Some(before[1].number.to_string()).as_deref(),
        "slot 2's box shows its own number"
    );
    click(&mut window, number, &mut view);
    window.frame(vec![egui::Event::Text("9".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let after = team_entry(&view, 734).kit_slots.expect("kit slots");
    assert_eq!(after[1].number, 9);
    assert_ne!(before[1].number, 9, "premise: a real change");
    assert_eq!(after[0], before[0], "slot 1 untouched");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        right_of_label(&nodes, "Slot 2", Role::SpinButton)
            .first()
            .and_then(|node| node.value()),
        Some("9"),
        "slot 2's box shows the edit"
    );

    // Close closes the dialog (its title gone, the button back in reach).
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Close"),
        &mut view,
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !label_value(&nodes, "Kit slot assignments"),
        "the dialog closed"
    );
    // The dialog held Ctrl+Z while open; closed, the edit is one undo.
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undoable edit");
}

// The drafts' window on a version without kit slots: the short dialog is the
// window's 360 points wide, Close at its right inside the stroke and the
// 12-point margin.
#[test]
fn the_kit_slots_dialog_is_360_wide_with_close_at_the_right() {
    let path = fixture(PesVersion::Pes21, "kit_slots_window");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Kit slots\u{2026}"),
        &mut view,
    );
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        label_value(&nodes, "(this version does not store kit slots)"),
        "premise: PES 21 stores no kit slots"
    );
    let outer = window
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("save_editor_kit_slots")))
        .expect("the dialog's modal has an area");
    let close = node_labeled(&nodes, Role::Button, "Close")
        .bounds()
        .expect("Close has bounds");
    let width = outer.width();
    assert!(
        (width - 360.0).abs() <= 0.5,
        "the dialog is 360 wide, not {width}"
    );
    let right = f64::from(outer.right()) - close.x1;
    assert!(
        (right - 13.0).abs() <= 0.5,
        "Close's right is 13 inside the dialog's, not {right}"
    );
}

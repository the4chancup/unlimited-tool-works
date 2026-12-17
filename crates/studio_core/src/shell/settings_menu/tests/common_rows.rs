//! The common grid's checkboxes and number boxes: where the folder toggle
//! stands, what a stored value outside a row's range shows, and what a wheel
//! notch over a number box writes.

use super::*;

// The "A folder per version" toggle has no label of its own, and an empty
// one keeps it in the fields' column: without it a member would see the
// toggle under the labels, out of line with every checkbox below it.
#[test]
fn the_folder_toggle_stands_in_the_fields_column() {
    let dir = TestDir::new("settings_folder_column");
    let (a, calls_a) = stub("a", "A", None);
    let Shell { mut app, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    let toggle = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("A folder per version"))
        .expect("the folder toggle");
    let invert = widget_on_row(&nodes, "Invert number scrolling", Role::CheckBox);
    assert_eq!(
        toggle.bounds().expect("the toggle has bounds").x0,
        invert.bounds().expect("the checkbox has bounds").x0,
        "the folder toggle stands in the fields' column with the checkboxes"
    );
}

// A member who hand-set a value outside a number box's range (a memory cap
// of 150, an old hide ID) sees the box show the stored number, not the
// range's edge, and the stored value is not rewritten.
#[test]
fn a_stored_value_outside_a_rows_range_shows_as_stored() {
    let dir = TestDir::new("settings_out_of_range");
    let (a, calls_a) = stub("a", "A", None);
    let mut settings = test_settings(dir.path());
    settings.common.memory_cap_percent = 150.0;
    settings.common.fpc_hide_boots_id = 627;
    settings.common.fpc_hide_gloves_id = 5;
    let Shell { mut app, ctx, .. } = shell_with(
        settings,
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    for (label, stored) in [
        ("Memory cap", 150.0),
        ("FPC hide boots ID", 627.0),
        ("FPC hide gloves ID", 5.0),
    ] {
        let field = widget_on_row(&nodes, label, Role::SpinButton);
        assert_eq!(
            field.numeric_value(),
            Some(stored),
            "{label} shows its stored value"
        );
    }
    let common = ctx.common();
    assert_eq!(
        common.memory_cap_percent, 150.0,
        "Memory cap's stored value stands"
    );
    assert_eq!(
        common.fpc_hide_boots_id, 627,
        "FPC hide boots ID's stored value stands"
    );
    assert_eq!(
        common.fpc_hide_gloves_id, 5,
        "FPC hide gloves ID's stored value stands"
    );
}

// A member who turns the wheel over a number box changes its setting: one
// notch up is one more.
#[test]
fn a_wheel_notch_over_a_number_box_writes_its_setting() {
    let dir = TestDir::new("settings_wheel_rows");
    let (a, calls_a) = stub("a", "A", None);
    let Shell { mut app, ctx, .. } = shell_with(
        test_settings(dir.path()),
        vec![a],
        &[],
        Some(dir.path().to_path_buf()),
        vec![calls_a],
    );
    assert_eq!(
        ctx.common().memory_cap_percent,
        80.0,
        "the premise: the memory cap's default"
    );
    assert_eq!(
        ctx.common().fpc_hide_boots_id,
        55,
        "the premise: the boots ID's default"
    );
    assert_eq!(
        ctx.common().fpc_hide_gloves_id,
        11,
        "the premise: the gloves ID's default"
    );
    let egui_ctx = test_context();

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
    let mut nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
    for label in ["Memory cap", "FPC hide boots ID", "FPC hide gloves ID"] {
        frame(
            &egui_ctx,
            &mut app,
            wheel_notch(widget_on_row(&nodes, label, Role::SpinButton), true),
            true,
        );
        // Clock steps for any rest of the notch to show.
        nodes = clock_settled(&egui_ctx, &mut app, 0.4).nodes;
    }

    let common = ctx.common();
    assert_eq!(
        common.memory_cap_percent, 81.0,
        "one notch up over Memory cap is one more"
    );
    assert_eq!(
        common.fpc_hide_boots_id, 56,
        "one notch up over FPC hide boots ID is one more"
    );
    assert_eq!(
        common.fpc_hide_gloves_id, 12,
        "one notch up over FPC hide gloves ID is one more"
    );
}

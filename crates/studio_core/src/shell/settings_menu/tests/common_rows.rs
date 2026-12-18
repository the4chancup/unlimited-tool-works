//! The common grid's checkboxes and number boxes: what a stored value
//! outside a row's range shows, and what a wheel notch over a number box
//! writes.

use super::*;

// A member who hand-set a value outside a number box's range (a memory cap
// of 150, an old hide ID) sees the box show the stored number, not the
// range's edge, and the stored value is not rewritten.
#[test]
fn a_stored_value_outside_a_rows_range_shows_as_stored() {
    let (Shell { ctx, .. }, _, nodes) = open_menu(|dir| {
        let mut settings = test_settings(dir);
        settings.common.memory_cap_percent = 150.0;
        settings.common.fpc_hide_boots_id = 627;
        settings.common.fpc_hide_gloves_id = 5;
        settings
    });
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
// notch up is one more, and only that row's setting moves.
#[test]
fn a_wheel_notch_over_a_number_box_writes_its_setting() {
    let (Shell { mut app, ctx, .. }, egui_ctx, mut nodes) = open_menu(test_settings);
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

    for (label, expected) in [
        ("Memory cap", (81.0_f32, 55_u16, 11_u16)),
        ("FPC hide boots ID", (81.0, 56, 11)),
        ("FPC hide gloves ID", (81.0, 56, 12)),
    ] {
        frame(
            &egui_ctx,
            &mut app,
            wheel_notch(widget_on_row(&nodes, label, Role::SpinButton), true),
            true,
        );
        // Clock steps for any rest of the notch to show.
        nodes = clock_settled(&egui_ctx, &mut app, 0.4).nodes;
        let common = ctx.common();
        assert_eq!(
            (
                common.memory_cap_percent,
                common.fpc_hide_boots_id,
                common.fpc_hide_gloves_id
            ),
            expected,
            "a notch over {label}: its setting one higher, the others as before"
        );
    }
}

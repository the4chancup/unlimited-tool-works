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
// notch up is one more, a notch down at a range's bottom changes nothing,
// and only that row's setting moves.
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
        "the premise: the gloves ID's default, the bottom of its range"
    );
    assert_eq!(ctx.common().thread_count, 0, "the premise: automatic");

    // Each row: the label, whether the notch goes up, and the four settings
    // after it — a notch down over the gloves ID at the bottom of its range
    // (11 to 100) moves nothing.
    for (label, up, expected) in [
        (
            "FPC hide gloves ID",
            false,
            (80.0_f32, 55_u16, 11_u16, 0_usize),
        ),
        ("Memory cap", true, (81.0, 55, 11, 0)),
        ("FPC hide boots ID", true, (81.0, 56, 11, 0)),
        ("FPC hide gloves ID", true, (81.0, 56, 12, 0)),
        ("Threads", true, (81.0, 56, 12, 1)),
    ] {
        frame(
            &egui_ctx,
            &mut app,
            wheel_notch(widget_on_row(&nodes, label, Role::SpinButton), up),
            true,
        );
        // Clock steps for any rest of the notch to show.
        nodes = clock_settled(&egui_ctx, &mut app, 0.4).nodes;
        let common = ctx.common();
        assert_eq!(
            (
                common.memory_cap_percent,
                common.fpc_hide_boots_id,
                common.fpc_hide_gloves_id,
                common.thread_count
            ),
            expected,
            "a notch {} over {label}",
            if up { "up" } else { "down" }
        );
    }
}

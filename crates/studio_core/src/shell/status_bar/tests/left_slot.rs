//! The left slot's controls as a member sees them at rest: the condition
//! entries' cursor and selection behaviour.

use super::*;

/// The cursor the frame asks for with the pointer resting on the bar's
/// node carrying `text` (the bar is the 800x600 screen's bottom 24 points).
fn cursor_over(egui_ctx: &egui::Context, app: &mut StudioApp, text: &str) -> egui::CursorIcon {
    let nodes = frame(egui_ctx, app, Vec::new(), true).nodes;
    let node = nodes
        .iter()
        .find(|node| {
            node.value() == Some(text) && node.bounds().is_some_and(|bounds| bounds.y0 >= 576.0)
        })
        .unwrap_or_else(|| panic!("no bar node carries {text:?}"));
    frame(egui_ctx, app, hover(node), true).platform.cursor_icon
}

/// The condition's icon is a glyph, not text a member selects, and its text
/// is not selectable either: resting the pointer on either leaves the default
/// cursor, where a selectable label would ask for the text cursor.
#[test]
fn a_save_failed_condition_shows_no_text_cursor() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    // The first frame's version record saves the settings, which clears a
    // save-failed condition: it is raised after that frame.
    frame(&egui_ctx, &mut app, Vec::new(), true);
    app.status_bar.set_condition(
        ShellCondition::SettingsSaveFailed {
            error: "read-only".to_owned(),
        },
        true,
    );

    for text in [crate::icons::WARNING, "Settings could not be saved"] {
        assert_eq!(
            cursor_over(&egui_ctx, &mut app, text),
            egui::CursorIcon::Default,
            "{text} asks for no text cursor"
        );
    }
}

/// The update entry's link text is not selectable: a drag across it selects
/// nothing, so a Copy asks the clipboard for nothing.
#[test]
fn a_drag_across_a_condition_s_link_selects_no_text() {
    let Shell { mut app, _dir, .. } = shell();
    let egui_ctx = test_context();
    app.status_bar.set_condition(
        ShellCondition::UpdateAvailable {
            version: "0.0.2".to_owned(),
        },
        true,
    );

    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let bounds = nodes
        .iter()
        .find(|node| {
            node.value() == Some("Update available: v0.0.2")
                && node.bounds().is_some_and(|bounds| bounds.y0 >= 576.0)
        })
        .expect("the update entry's link text is drawn")
        .bounds()
        .unwrap();
    let mid_y = ((bounds.y0 + bounds.y1) / 2.0) as f32;
    let from = egui::pos2(bounds.x0 as f32 + 1.0, mid_y);
    let to = egui::pos2(bounds.x1 as f32 - 1.0, mid_y);
    let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    let outs = [
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(from), button(from, true)],
            true,
        ),
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(to)],
            true,
        ),
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(to), button(to, false)],
            true,
        ),
        frame(&egui_ctx, &mut app, vec![egui::Event::Copy], true),
    ];
    for out in &outs {
        assert!(
            !out.platform
                .commands
                .iter()
                .any(|command| matches!(command, egui::OutputCommand::CopyText(_))),
            "a frame of the drag and the copy asks to copy text"
        );
    }
}

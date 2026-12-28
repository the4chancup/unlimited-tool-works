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

// ST-BAR-09
#[test]
fn an_open_save_of_an_unofficial_version_is_named_beside_the_version_number() {
    let Shell {
        mut app,
        calls,
        _dir,
        ..
    } = shell();
    let egui_ctx = test_context();
    egui_ctx.all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    let version = crate::shell::version_label();
    let plain = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert_eq!(bottom_texts(&plain.nodes), [version.as_str()]);
    let font = |out: &FrameOutput, text: &str| {
        text_shape(out, text).galley.job.sections[0]
            .format
            .font_id
            .clone()
    };

    for (save, marked) in [
        (PesVersion::Pes15, true),
        (PesVersion::Pes16, true),
        (PesVersion::Pes17, false),
        (PesVersion::Pes18, true),
        (PesVersion::Pes19, false),
        (PesVersion::Pes20, true),
        (PesVersion::Pes21, false),
    ] {
        // The second tool's save, the first tool's view being the one shown.
        *calls[1].open_save_version.lock().unwrap() = Some(save);
        let out = frame(&egui_ctx, &mut app, Vec::new(), true);
        let text = format!("(PES{} not officially supported)", save.number());
        if marked {
            assert_eq!(bottom_texts(&out.nodes), [version.as_str(), &text]);
            assert_eq!(
                painted_color(text_shape(&out, &text)),
                egui_ctx.global_style().visuals.warn_fg_color,
                "in the warning amber"
            );
            assert_eq!(font(&out, &text), font(&out, &version), "as small");
        } else {
            assert_eq!(bottom_texts(&out.nodes), [version.as_str()], "{save}");
        }
    }

    *calls[1].open_save_version.lock().unwrap() = Some(PesVersion::Pes18);
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    let mark = nodes
        .iter()
        .find(|node| node.value() == Some("(PES18 not officially supported)"))
        .expect("the mark is drawn");
    frame(&egui_ctx, &mut app, hover(mark), true);
    let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
    assert!(
        nodes.iter().any(|node| node.value()
            == Some(
                "Officially supported: PES 2017, 2019 and 2021. With any other version, some \
                 things may not work as they should."
            )),
        "the tooltip names the official versions"
    );
    assert_eq!(
        cursor_over(&egui_ctx, &mut app, "(PES18 not officially supported)"),
        egui::CursorIcon::Default,
        "the mark asks for no text cursor"
    );

    // The shown tool's own save, with a condition held.
    *calls[1].open_save_version.lock().unwrap() = None;
    *calls[0].open_save_version.lock().unwrap() = Some(PesVersion::Pes18);
    let update = ShellCondition::UpdateAvailable {
        version: "0.0.2".to_owned(),
    };
    let condition = update.text();
    app.status_bar.set_condition(update, true);
    let own = frame(&egui_ctx, &mut app, Vec::new(), true);
    let left = [&version, "(PES18 not officially supported)", &condition]
        .map(|text| text_shape(&own, text).pos.x);
    assert!(
        left[0] < left[1] && left[1] < left[2],
        "between the version and the condition: {left:?}"
    );

    *calls[0].open_save_version.lock().unwrap() = None;
    let closed = frame(&egui_ctx, &mut app, Vec::new(), true);
    assert!(
        !closed
            .nodes
            .iter()
            .any(|node| node.value().is_some_and(|text| text.starts_with("(PES"))),
        "gone with the save"
    );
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

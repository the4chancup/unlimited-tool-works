//! The suite's text and number boxes: `text_box`, egui's `TextEdit` with
//! the drafts' resting border, `text_box_error`, the same in red,
//! `number_box`, the `DragValue` drawn as one on the light theme, and
//! `number_box_look`, that light look as a scope `slider`'s value box
//! shares.

/// A resting text box's outline under `visuals`: the 1-point border in the
/// theme's quiet line colour (the noninteractive stroke, grey 60 on the dark
/// theme) and the theme's corner radius. A widget that should read as a
/// field (the colour field's swatch) outlines itself with it, so it stays
/// visible on a fill as dark as the panel.
pub fn text_box_border(visuals: &egui::Visuals) -> (egui::Stroke, egui::CornerRadius) {
    (
        visuals.widgets.noninteractive.bg_stroke,
        visuals.widgets.noninteractive.corner_radius,
    )
}

/// `edit` drawn as the drafts' `input[type=text]`: at rest, a 1-point border
/// in the theme's quiet line colour (the noninteractive stroke, grey 60 on
/// the dark theme), its corners the theme's radius (`text_box_border`);
/// hovered and focused as egui draws them, the focus outline in the
/// selection's stroke. A disabled box draws none, as a disabled control
/// does. The box's outer size is egui's: the border takes its width off the
/// inner margin. Add it as any widget (`ui.add(text_box(…))`,
/// `ui.add_sized(…)`).
pub fn text_box<'t>(edit: egui::TextEdit<'t>) -> impl egui::Widget + 't {
    bordered(edit, false)
}

/// [`text_box`] for a value that has something wrong: its text is in the
/// theme's `error_fg_color`, and so is its border at rest and hovered.
/// Focused, it has `text_box`'s outline; disabled, no border.
pub fn text_box_error<'t>(edit: egui::TextEdit<'t>) -> impl egui::Widget + 't {
    bordered(edit, true)
}

/// `edit` drawn as [`text_box`], or as [`text_box_error`] when `error`.
/// egui draws a resting text box with the resting widgets' stroke, the
/// control's edge the buttons share, and its hook for a text box's look is
/// public only behind its `experimental` feature, so the border is set on
/// the box's own `Ui` for the one widget.
fn bordered<'t>(edit: egui::TextEdit<'t>, error: bool) -> impl egui::Widget + 't {
    move |ui: &mut egui::Ui| {
        let red = ui.visuals().error_fg_color;
        let edit = if error { edit.text_color(red) } else { edit };
        if !ui.is_enabled() {
            return ui.add(edit);
        }
        let widgets = ui.visuals().widgets.clone();
        let (mut border, _) = text_box_border(ui.visuals());
        if error {
            border.color = red;
            ui.visuals_mut().widgets.hovered.bg_stroke.color = red;
        }
        ui.visuals_mut().widgets.inactive.bg_stroke = border;
        let response = ui.add(edit);
        ui.visuals_mut().widgets = widgets;
        response
    }
}

/// The light theme's number-box look around `add`: on the light theme a
/// number box reads as a text box (the text edit's fill in every state
/// and the text box's border at rest), so the two kinds of field look
/// alike. It sets the live states' `weak_bg_fill` to the text edit's
/// fill and, while `ui` is enabled, the resting `bg_stroke` to
/// `text_box_border`'s stroke, runs `add` and puts the widgets back. On
/// the dark theme it only runs `add`: there the box is the grey every
/// control is, the look the drafts were reviewed in. `bg_fill` stays as
/// the theme has it: a `DragValue` never reads it, drawing as a button
/// (`weak_bg_fill`, `bg_stroke`) or, while edited, a `TextEdit`
/// (`text_edit_bg_color`). A slider's rail and handle are drawn from
/// `bg_fill`, so `slider`'s value box can share this scope.
pub fn number_box_look<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    if ui.visuals().dark_mode {
        return add(ui);
    }
    let widgets = ui.visuals().widgets.clone();
    let (border, _) = text_box_border(ui.visuals());
    let fill = ui.visuals().text_edit_bg_color();
    let enabled = ui.is_enabled();
    let states = &mut ui.visuals_mut().widgets;
    for state in [
        &mut states.inactive,
        &mut states.hovered,
        &mut states.active,
    ] {
        state.weak_bg_fill = fill;
    }
    if enabled {
        states.inactive.bg_stroke = border;
    }
    let result = add(ui);
    ui.visuals_mut().widgets = widgets;
    result
}

/// `drag` drawn as a text box on the light theme (`number_box_look`):
/// a light text box is nearly white and a light number box reads as one,
/// so the two kinds of field look alike.
/// Add it as any widget (`ui.add(number_box(…))`, `ui.add_sized(…)`);
/// every `egui::DragValue` the suite adds goes through it.
pub fn number_box<'a>(drag: egui::DragValue<'a>) -> impl egui::Widget + 'a {
    move |ui: &mut egui::Ui| number_box_look(ui, |ui| ui.add(drag))
}

#[cfg(test)]
mod tests {
    use egui::epaint::Shape;

    use super::*;
    use crate::widgets::test_support::frame;

    /// The rect shape painted exactly over `rect`.
    fn frame_at(shapes: &[Shape], rect: egui::Rect) -> egui::epaint::RectShape {
        shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Rect(shape) if shape.rect == rect => Some(shape.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no frame painted over {rect:?}"))
    }

    // A resting text box: a 1-point border in the theme's noninteractive
    // stroke, the theme's corner radius, at egui's own outer size, on both
    // themes; a button beside it draws the resting edge, not the box's
    // border, a frameless one none, and a focused box takes the selection's
    // stroke.
    #[test]
    fn a_resting_text_box_draws_the_drafts_border() {
        for (theme, border) in [
            (egui::Theme::Dark, egui::Color32::from_gray(60)),
            (egui::Theme::Light, egui::Color32::from_gray(190)),
        ] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.set_theme(theme);
            let mut text = "QUADS ONLY".to_owned();
            let mut plain = "QUADS ONLY".to_owned();
            let mut draw = |ui: &mut egui::Ui| {
                let boxed = ui.add(text_box(egui::TextEdit::singleline(&mut text)));
                let egui_own = ui.add(egui::TextEdit::singleline(&mut plain));
                let button = ui.button("Save");
                let frameless = ui.add(egui::Button::new("x").frame(false));
                (boxed, egui_own, button, frameless)
            };
            // egui styles a text box from its state on the frame before.
            frame(&ctx, Vec::new(), &mut draw);
            let (shapes, (boxed, egui_own, button, frameless)) = frame(&ctx, Vec::new(), &mut draw);
            let visuals = ctx.style_of(ctx.theme()).visuals.clone();
            assert_eq!(
                visuals.widgets.noninteractive.bg_stroke.color, border,
                "premise: {theme:?}'s noninteractive stroke"
            );

            let painted = frame_at(&shapes, boxed.rect);
            assert_eq!(
                painted.stroke,
                egui::Stroke::new(1.0, border),
                "{theme:?}: the resting border"
            );
            assert_eq!(
                painted.corner_radius, visuals.widgets.inactive.corner_radius,
                "{theme:?}: the corners"
            );
            assert_eq!(
                boxed.rect.size(),
                egui_own.rect.size(),
                "{theme:?}: the border keeps egui's outer size"
            );
            assert_eq!(boxed.rect.height(), 18.0, "{theme:?}: 18 tall");
            assert_eq!(
                frame_at(&shapes, button.rect).stroke,
                visuals.widgets.inactive.bg_stroke,
                "{theme:?}: a button drawn after it keeps the resting edge, \
                 not the box's border"
            );
            let frameless_frames: Vec<_> = shapes
                .iter()
                .filter(|shape| {
                    matches!(shape, egui::Shape::Rect(rect)
                        if rect.rect == frameless.rect
                            && (rect.fill != egui::Color32::TRANSPARENT
                                || !rect.stroke.is_empty()))
                })
                .collect();
            assert!(
                frameless_frames.is_empty(),
                "{theme:?}: a frameless button paints no frame: {frameless_frames:?}"
            );

            ctx.memory_mut(|memory| memory.request_focus(boxed.id));
            frame(&ctx, Vec::new(), &mut draw);
            let (shapes, (boxed, _, _, _)) = frame(&ctx, Vec::new(), &mut draw);
            assert!(boxed.has_focus(), "premise: the box holds the keyboard");
            assert_eq!(
                frame_at(&shapes, boxed.rect).stroke,
                visuals.selection.stroke,
                "{theme:?}: the focus outline"
            );
        }
    }

    // A disabled text box draws no border, as a disabled control draws
    // none: the disabled scope's resting stroke stays out.
    #[test]
    fn a_disabled_text_box_draws_no_border() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_theme(egui::Theme::Dark);
        let mut text = "QUADS ONLY".to_owned();
        let mut draw = |ui: &mut egui::Ui| {
            crate::widgets::add_enabled_ui(ui, false, |ui| {
                ui.add(text_box(egui::TextEdit::singleline(&mut text)))
            })
            .inner
        };
        // egui styles a text box from its state on the frame before.
        frame(&ctx, Vec::new(), &mut draw);
        let (shapes, boxed) = frame(&ctx, Vec::new(), &mut draw);
        assert_eq!(
            frame_at(&shapes, boxed.rect).stroke,
            egui::Stroke::NONE,
            "a disabled text box draws no border"
        );
    }

    // The red box: its text and its border in the theme's error colour at rest
    // and hovered, the plain box's outline focused, no border disabled. A plain
    // box drawn after it keeps its own border, at rest and hovered.
    #[test]
    fn a_text_box_in_error_is_red_until_focused() {
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.set_theme(theme);
            let visuals = ctx.style_of(theme).visuals.clone();
            let red = egui::Stroke::new(1.0, visuals.error_fg_color);
            let (resting, _) = text_box_border(&visuals);
            let hovered = visuals.widgets.hovered.bg_stroke;
            assert!(red != resting && red != hovered, "{theme:?}: premise");
            let mut wrong = "EDIT00000000".to_owned();
            let mut right = "exports".to_owned();
            // The two boxes' strokes, the red one's text colour, and the two boxes.
            let mut look = |enabled: bool, events: Vec<egui::Event>| {
                let mut draw = |ui: &mut egui::Ui| {
                    let edit = egui::TextEdit::singleline(&mut wrong);
                    let error = crate::widgets::add_enabled(ui, enabled, text_box_error(edit));
                    let edit = egui::TextEdit::singleline(&mut right);
                    (error, ui.add(text_box(edit)))
                };
                // egui styles a text box from its state on the frame before.
                frame(&ctx, events, &mut draw);
                let (shapes, (error, plain)) = frame(&ctx, Vec::new(), &mut draw);
                let text = shapes.iter().find_map(|shape| match shape {
                    Shape::Text(text) if text.galley.text() == "EDIT00000000" => {
                        Some(text.galley.job.sections[0].format.color)
                    }
                    _ => None,
                });
                let strokes = [error.rect, plain.rect].map(|rect| frame_at(&shapes, rect).stroke);
                (strokes, text.expect("the red box's text"), error, plain)
            };

            let (strokes, text, error, plain) = look(true, Vec::new());
            assert_eq!(strokes, [red, resting], "{theme:?}: at rest");
            assert_eq!(text, red.color, "{theme:?}: the text");

            let over = |rect: egui::Rect| vec![egui::Event::PointerMoved(rect.center())];
            let (strokes, _, error, _) = look(true, over(error.rect));
            assert!(error.hovered(), "{theme:?}: premise");
            assert_eq!(strokes, [red, resting], "{theme:?}: hovered");
            let (strokes, _, _, plain) = look(true, over(plain.rect));
            assert!(plain.hovered(), "{theme:?}: premise");
            assert_eq!(strokes, [red, hovered], "{theme:?}: the plain one hovered");

            ctx.memory_mut(|memory| memory.request_focus(error.id));
            let (strokes, _, error, _) = look(true, vec![egui::Event::PointerGone]);
            assert!(error.has_focus(), "{theme:?}: premise");
            let focused = [visuals.selection.stroke, resting];
            assert_eq!(strokes, focused, "{theme:?}: focused");

            let (strokes, text, error, _) = look(false, Vec::new());
            assert!(!error.enabled(), "{theme:?}: premise");
            let disabled = [egui::Stroke::NONE, resting];
            assert_eq!(strokes, disabled, "{theme:?}: disabled");
            assert_eq!(text, red.color, "{theme:?}: the disabled one's text");
        }
    }

    // On the light theme a number box draws as a text box: the text edit's
    // fill at rest and hovered, the text box's border at rest.
    #[test]
    fn a_light_number_box_draws_as_a_text_box() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_theme(egui::Theme::Light);
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let fill = egui::Color32::from_gray(253);
        let border = egui::Color32::from_gray(190);
        assert_eq!(
            visuals.text_edit_bg_color(),
            fill,
            "premise: the light text edit's fill"
        );
        assert_eq!(
            visuals.widgets.noninteractive.bg_stroke.color, border,
            "premise: the light theme's quiet line"
        );
        let mut value = 4u8;
        let mut text = "4".to_owned();
        let mut draw = |ui: &mut egui::Ui| {
            (
                ui.add(number_box(egui::DragValue::new(&mut value))),
                ui.add(text_box(egui::TextEdit::singleline(&mut text))),
            )
        };
        frame(&ctx, Vec::new(), &mut draw);
        let (shapes, (boxed, edit)) = frame(&ctx, Vec::new(), &mut draw);
        let painted = frame_at(&shapes, boxed.rect);
        assert_eq!(painted.fill, fill, "the resting number box's fill");
        assert_eq!(
            painted.stroke,
            egui::Stroke::new(1.0, border),
            "the resting number box's border"
        );
        assert_eq!(
            frame_at(&shapes, edit.rect).fill,
            fill,
            "the resting text box's fill"
        );

        // Hovered: the same fill, where the widgets' own hovered fill is
        // darker.
        assert_ne!(
            visuals.widgets.hovered.weak_bg_fill, fill,
            "premise: a control's hovered fill is not the text edit's"
        );
        let at = boxed.rect.center();
        frame(&ctx, vec![egui::Event::PointerMoved(at)], &mut draw);
        let (shapes, (boxed, _)) = frame(&ctx, vec![egui::Event::PointerMoved(at)], &mut draw);
        assert!(boxed.hovered(), "premise: the pointer is over the box");
        assert_eq!(
            frame_at(&shapes, boxed.rect).fill,
            fill,
            "the hovered number box's fill"
        );
        assert_eq!(
            frame_at(&shapes, boxed.rect).stroke,
            visuals.widgets.hovered.bg_stroke,
            "the hovered number box's stroke is the hovered widgets'"
        );

        // Pressed: the same fill, where the widgets' own pressed fill is
        // darker still.
        assert_ne!(
            visuals.widgets.active.weak_bg_fill, fill,
            "premise: a control's pressed fill is not the text edit's"
        );
        let press = vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        frame(&ctx, press.clone(), &mut draw);
        let (shapes, (boxed, _)) = frame(&ctx, press, &mut draw);
        assert!(
            boxed.is_pointer_button_down_on(),
            "premise: the pointer holds the box"
        );
        assert_eq!(
            frame_at(&shapes, boxed.rect).fill,
            fill,
            "the pressed number box's fill"
        );
        assert_eq!(
            frame_at(&shapes, boxed.rect).stroke,
            visuals.widgets.active.bg_stroke,
            "the pressed number box's stroke is the pressed widgets'"
        );
    }

    // A disabled light number box draws no border, as a disabled control
    // draws none: the scope's resting stroke stays out and the look does
    // not put the text box's in. Its fill stays the text edit's, faded by
    // the disabled scope as every disabled widget's is.
    #[test]
    fn a_disabled_light_number_box_draws_no_border() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_theme(egui::Theme::Light);
        let visuals = ctx.style_of(egui::Theme::Light).visuals.clone();
        let faded =
            |grey: u8| egui::Color32::from_gray(grey).gamma_multiply(visuals.disabled_alpha());
        assert_eq!(
            visuals.text_edit_bg_color(),
            egui::Color32::from_gray(253),
            "premise: the light text edit's fill"
        );
        assert_ne!(
            faded(253),
            faded(225),
            "premise: the faded text edit's fill is not the faded control's"
        );
        let mut value = 4u8;
        let mut draw = |ui: &mut egui::Ui| {
            crate::widgets::add_enabled_ui(ui, false, |ui| {
                ui.add(number_box(egui::DragValue::new(&mut value)))
            })
            .inner
        };
        // egui styles a widget from its state on the frame before.
        frame(&ctx, Vec::new(), &mut draw);
        let (shapes, boxed) = frame(&ctx, Vec::new(), &mut draw);
        let painted = frame_at(&shapes, boxed.rect);
        assert_eq!(
            painted.stroke,
            egui::Stroke::NONE,
            "a disabled number box draws no border"
        );
        assert_eq!(
            painted.fill,
            faded(253),
            "the disabled number box keeps the text edit's fill, faded"
        );
    }

    // On the dark theme a number box is the control every other is: the
    // resting widgets' fill and edge, as an unwrapped `DragValue` draws.
    #[test]
    fn a_dark_number_box_is_an_unwrapped_drag_value() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_theme(egui::Theme::Dark);
        let visuals = ctx.style_of(egui::Theme::Dark).visuals.clone();
        assert_eq!(
            visuals.widgets.inactive.weak_bg_fill,
            egui::Color32::from_gray(60),
            "premise: the dark resting fill"
        );
        let mut boxed = 4u8;
        let mut plain = 5u8;
        let mut draw = |ui: &mut egui::Ui| {
            (
                ui.add(number_box(egui::DragValue::new(&mut boxed))),
                ui.add(egui::DragValue::new(&mut plain)),
            )
        };
        frame(&ctx, Vec::new(), &mut draw);
        let (shapes, (boxed, plain)) = frame(&ctx, Vec::new(), &mut draw);
        let painted = frame_at(&shapes, boxed.rect);
        let unwrapped = frame_at(&shapes, plain.rect);
        assert_eq!(
            (painted.fill, painted.stroke),
            (unwrapped.fill, unwrapped.stroke),
            "the wrap is an unwrapped `DragValue` on the dark theme"
        );
        assert_eq!(
            (painted.fill, painted.stroke),
            (
                visuals.widgets.inactive.weak_bg_fill,
                visuals.widgets.inactive.bg_stroke,
            ),
            "the resting widgets' fill and edge"
        );
    }
}

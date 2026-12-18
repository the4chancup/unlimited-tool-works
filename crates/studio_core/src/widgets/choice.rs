//! The suite's checkbox and radio button: egui's own, laid out and sized as
//! egui lays them, with a checked box or a selected radio button filled in the
//! selection blue. A box marked mixed is filled in the warning colour
//! instead, its bar in the theme's extreme field colour (the darkest in
//! the dark theme).
//!
//! The blue is painted over the box or circle egui has just drawn, in the
//! hover and press states egui drew it in. egui's own hook for a checkbox's
//! look (`CheckboxStyle`) is public only behind its `experimental` feature,
//! and its radio button has none, so painting over is the one way that
//! covers both.

/// The width of a checked box's tick in every state. egui draws it in the
/// state's text stroke, 1 point at rest, which is too thin to read on the blue.
const TICK_WIDTH: f32 = 2.0;

/// A checkbox labelled `text`: egui's `Checkbox`, a checked box filled in the
/// selection blue with its tick in the selection's text colour. egui draws a
/// checked box on the same grey as an unchecked one, with a thin tick in the
/// label's colour, so a choice made hardly stands out; the suite's must.
pub fn checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    checkbox_mixed(ui, checked, false, text)
}

/// [`checkbox`] with the mixed mark `mixed`, the draft's
/// `indeterminate` for a value some of the things it stands for hold
/// and others do not: the box filled in the warning colour, a 2-point
/// bar in the theme's extreme field colour where the tick goes. The mark does
/// not change the click: `checked` still toggles, so drawn over a held
/// value the click unticks it.
/// With `mixed` off this is [`checkbox`].
pub fn checkbox_mixed(
    ui: &mut egui::Ui,
    checked: &mut bool,
    mixed: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    #[expect(
        clippy::disallowed_methods,
        reason = "the suite's checkbox is egui's with the blue painted over it"
    )]
    let response = ui.add(egui::Checkbox::new(checked, text.into()).indeterminate(mixed));
    if mixed || *checked {
        paint_checked_box(ui, &response, mixed);
    }
    response
}

/// [`checkbox`] with no label of its own, for a row whose label is drawn
/// beside it (pair it with `Response::labelled_by`).
pub fn checkbox_without_text(ui: &mut egui::Ui, checked: &mut bool) -> egui::Response {
    #[expect(
        clippy::disallowed_methods,
        reason = "the suite's checkbox is egui's with the blue painted over it"
    )]
    let response = ui.add(egui::Checkbox::without_text(checked));
    if *checked {
        paint_checked_box(ui, &response, false);
    }
    response
}

/// Draws `add_contents`, a grid cell's checkbox, on a row `CHECKBOX_ROW_HEIGHT`
/// tall in a grid of fields: egui sizes a checkbox to the ui's `interact_size`,
/// which the cell lowers to that height. The grid needs a `min_row_height` of at
/// most `CHECKBOX_ROW_HEIGHT`, or it keeps every row at least 18 tall. A grid's
/// first row stays 18 tall whatever its cells, since egui lays the grid out inside
/// a horizontal layout that tall: the row cannot be a grid's first.
pub fn checkbox_row<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = super::CHECKBOX_ROW_HEIGHT;
        add_contents(ui)
    })
    .inner
}

/// How much narrower than the ui's `icon_width`, a checkbox's side, a radio
/// button's circle is laid out. egui strokes a circle on its radius, so the
/// 1-point edge reaches half a point past it on each side: the circle with
/// its edge is then as wide as a checkbox, where it read larger. The gap to
/// the label takes the point back, so the button keeps egui's own room
/// and its label stands where egui's would.
pub const RADIO_EDGE: f32 = 1.0;

/// A radio button labelled `text`, drawn `selected` or not: egui's
/// `RadioButton`, a selected one filled in the selection blue with its dot in
/// the selection's text colour, for the same reason as [`checkbox`]. Its
/// circle, its edge included, is `icon_width` wide. A click is the caller's to
/// answer; [`radio_value`] answers it.
pub fn radio(
    ui: &mut egui::Ui,
    selected: bool,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let (icon_width, icon_spacing) = (ui.spacing().icon_width, ui.spacing().icon_spacing);
    ui.spacing_mut().icon_width = icon_width - RADIO_EDGE;
    ui.spacing_mut().icon_spacing = icon_spacing + RADIO_EDGE;
    #[expect(
        clippy::disallowed_methods,
        reason = "the suite's radio button is egui's with the blue painted over it"
    )]
    let response = ui.add(egui::RadioButton::new(selected, text.into()));
    if selected {
        paint_selected_radio(ui, &response);
    }
    ui.spacing_mut().icon_width = icon_width;
    ui.spacing_mut().icon_spacing = icon_spacing;
    response
}

/// The rects egui draws a checkbox's or radio button's mark and box in, as
/// `Spacing::icon_rectangles` gives them: the box at the left of the
/// widget's content, centred on its row. egui aligns the content inside the
/// response's rect as the ui's layout aligns widgets, so in a justified cell
/// wider than the content (a centred one, say) the box is not at the rect's
/// left. The content is as wide as the widget's unwrapped size, or the rect
/// when its label wraps.
fn icon_rectangles(ui: &egui::Ui, response: &egui::Response) -> (egui::Rect, egui::Rect) {
    let rect = response.rect;
    let width = response
        .intrinsic_size()
        .map_or(rect.width(), |size| size.x.min(rect.width()));
    let x_range = ui
        .layout()
        .horizontal_align()
        .align_size_within_range(width, rect.x_range());
    ui.spacing()
        .icon_rectangles(egui::Rect::from_x_y_ranges(x_range, rect.y_range()))
}

/// The stroke `response`'s painted `fill` is edged with: at rest
/// (`at_rest`) the fill's own edge, the control-edge rule on it; the
/// theme's resting stroke is the rule on the resting grey, not on the
/// fill. Hovered, pressed or focused the state's stroke stays. A
/// disabled mark draws none: its scope's resting stroke is already none.
fn fill_stroke(ui: &egui::Ui, response: &egui::Response, fill: egui::Color32) -> egui::Stroke {
    let visuals = ui.style().interact(response);
    if super::at_rest(ui, response) {
        egui::Stroke::new(
            visuals.bg_stroke.width,
            crate::theme::edge_color(ui.visuals(), fill),
        )
    } else {
        visuals.bg_stroke
    }
}

/// Paints a checked box over the one egui drew for `response`: the
/// selection blue inside the state's border and corners, then the tick
/// across the box's central 8 points, where egui draws its own. `mixed`
/// (the draft's `indeterminate`) paints the box in the warning colour
/// and a bar in the theme's extreme field colour across the same box.
fn paint_checked_box(ui: &egui::Ui, response: &egui::Response, mixed: bool) {
    let visuals = ui.style().interact(response);
    let selection = ui.visuals().selection;
    let (fill, mark_color) = if mixed {
        (ui.visuals().warn_fg_color, ui.visuals().extreme_bg_color)
    } else {
        (selection.bg_fill, selection.stroke.color)
    };
    let (tick, frame) = icon_rectangles(ui, response);
    let painter = ui.painter();
    painter.rect(
        frame,
        visuals.corner_radius,
        fill,
        fill_stroke(ui, response, fill),
        egui::StrokeKind::Inside,
    );
    let mark = if mixed {
        vec![tick.left_center(), tick.right_center()]
    } else {
        vec![tick.left_center(), tick.center_bottom(), tick.right_top()]
    };
    painter.line(mark, egui::Stroke::new(TICK_WIDTH, mark_color));
}

/// Paints a selected radio button over the one egui drew for `response`:
/// the selection blue inside the state's border, then the dot, a third of
/// the circle's central 8 points, as egui sizes its own.
fn paint_selected_radio(ui: &egui::Ui, response: &egui::Response) {
    let visuals = ui.style().interact(response);
    let selection = ui.visuals().selection;
    let (dot, frame) = icon_rectangles(ui, response);
    let painter = ui.painter();
    painter.circle(
        frame.center(),
        frame.width() / 2.0 + visuals.expansion,
        selection.bg_fill,
        fill_stroke(ui, response, selection.bg_fill),
    );
    painter.circle_filled(dot.center(), dot.width() / 3.0, selection.stroke.color);
}

/// A radio button that sets `current` to `alternative` when clicked, selected
/// while they are equal: egui's `Ui::radio_value` drawn as [`radio`].
pub fn radio_value<T: PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    alternative: T,
    text: impl Into<egui::WidgetText>,
) -> egui::Response {
    let mut response = radio(ui, *current == alternative, text);
    if response.clicked() && *current != alternative {
        *current = alternative;
        response.mark_changed();
    }
    response
}

#[cfg(test)]
mod tests {
    use egui::accesskit;
    use egui::epaint::{ColorMode, Shape};

    use super::*;

    /// The selection blue a checked box or selected radio button is filled in.
    const BLUE: egui::Color32 = egui::Color32::from_rgb(0x00, 0x5c, 0x80);
    /// The 1-point edge a checked box's or selected radio's blue takes at
    /// rest, 30 lighter than it (`edge_color`).
    const BLUE_EDGE: egui::Color32 = egui::Color32::from_rgb(0x1e, 0x7a, 0x9e);
    /// The light theme's selection fill, its `selection.bg_fill`.
    const LIGHT_BLUE: egui::Color32 = egui::Color32::from_rgb(0x90, 0xd1, 0xff);
    /// The light blue's edge at rest, 30 darker than it (`edge_color`).
    const LIGHT_BLUE_EDGE: egui::Color32 = egui::Color32::from_rgb(0x72, 0xb3, 0xe1);
    /// The 1-point edge a resting box takes on the widgets' grey, 30 lighter
    /// than its fill.
    const EDGE: egui::Color32 = egui::Color32::from_gray(90);
    /// The selection's text colour the tick and the dot are drawn in.
    const TICK: egui::Color32 = egui::Color32::from_rgb(0xc0, 0xde, 0xff);
    /// The light selection's text colour the tick is drawn in.
    const LIGHT_TICK: egui::Color32 = egui::Color32::from_rgb(0x00, 0x53, 0x7d);
    /// The 1-point border a hovered box gets inside its edge.
    const HOVER_BORDER: egui::Color32 = egui::Color32::from_rgb(0x96, 0x96, 0x96);
    /// The warning colour a mixed box is filled in, the dark theme's
    /// `warn_fg_color`.
    const WARN: egui::Color32 = egui::Color32::from_rgb(0xd2, 0x99, 0x22);
    /// The 1-point edge a mixed box's warning fill takes at rest, 30
    /// lighter than it (`edge_color`).
    const WARN_EDGE: egui::Color32 = egui::Color32::from_rgb(0xf0, 0xb7, 0x40);
    /// The dark preset's `extreme_bg_color` (grey 10), the dark bar's
    /// colour.
    const BAR: egui::Color32 = egui::Color32::from_gray(10);
    /// The light theme's warning colour, its `warn_fg_color`.
    const LIGHT_WARN: egui::Color32 = egui::Color32::from_rgb(0x95, 0x63, 0x00);
    /// The light warning fill's edge at rest, 30 darker than it
    /// (`edge_color`).
    const LIGHT_WARN_EDGE: egui::Color32 = egui::Color32::from_rgb(0x77, 0x45, 0x00);
    /// The light preset's `extreme_bg_color` (grey 255), the light bar's
    /// colour.
    const LIGHT_BAR: egui::Color32 = egui::Color32::from_gray(255);

    /// A context with the suite's look installed, as the window has it,
    /// in `theme`.
    fn context(theme: egui::Theme) -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.set_theme(theme);
        ctx
    }

    /// One 800 by 600 frame drawing `contents` in a top-down panel with
    /// `events` as its input; the frame's output and what `contents`
    /// returned.
    fn run<R>(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        contents: &mut impl FnMut(&mut egui::Ui) -> R,
    ) -> (egui::FullOutput, R) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut result = None;
        let output = ctx.run_ui(input, |ui| result = Some(contents(ui)));
        (output, result.expect("contents ran"))
    }

    /// One 800 by 600 frame drawing `contents` in a top-down panel, the pointer
    /// at `pointer` when given; the frame's shapes and the rects `contents`
    /// returned.
    fn frame(
        ctx: &egui::Context,
        pointer: Option<egui::Pos2>,
        contents: &mut impl FnMut(&mut egui::Ui) -> Vec<egui::Rect>,
    ) -> (Vec<Shape>, Vec<egui::Rect>) {
        let events = pointer.into_iter().map(egui::Event::PointerMoved).collect();
        let (mut output, rects) = run(ctx, events, contents);
        let shapes = std::mem::take(&mut output.shapes)
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        (shapes, rects)
    }

    /// One frame as `frame` runs it, on a context AccessKit is enabled on:
    /// the frame's AccessKit nodes and what `contents` returned.
    fn access_frame<R>(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        contents: &mut impl FnMut(&mut egui::Ui) -> R,
    ) -> (Vec<accesskit::Node>, R) {
        let (mut output, result) = run(ctx, events, contents);
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        (
            update.nodes.into_iter().map(|(_, node)| node).collect(),
            result,
        )
    }

    /// The shapes of the frame after `contents` has been drawn twice in
    /// `theme`: egui styles a checkbox from its state on the frame before,
    /// so a hover shows from the second frame on.
    fn settled(
        theme: egui::Theme,
        pointer: Option<egui::Pos2>,
        mut contents: impl FnMut(&mut egui::Ui) -> Vec<egui::Rect>,
    ) -> (Vec<Shape>, Vec<egui::Rect>) {
        let ctx = context(theme);
        frame(&ctx, pointer, &mut contents);
        frame(&ctx, pointer, &mut contents)
    }

    /// The filled rects painted inside `area`.
    fn rects_in(shapes: &[Shape], area: egui::Rect) -> Vec<&egui::epaint::RectShape> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) if area.contains_rect(rect.rect) => Some(rect),
                _ => None,
            })
            .collect()
    }

    /// The circles painted inside `area`.
    fn circles_in(shapes: &[Shape], area: egui::Rect) -> Vec<&egui::epaint::CircleShape> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Circle(circle) if area.contains(circle.center) => Some(circle),
                _ => None,
            })
            .collect()
    }

    /// The `(width, colour)` of every solid-coloured line painted inside `area`,
    /// with its points: paths, and segments, which egui's own mixed bar is.
    fn lines_in(shapes: &[Shape], area: egui::Rect) -> Vec<(f32, egui::Color32, Vec<egui::Pos2>)> {
        shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Path(path) if path.points.iter().all(|point| area.contains(*point)) => {
                    match path.stroke.color {
                        ColorMode::Solid(color) => {
                            Some((path.stroke.width, color, path.points.clone()))
                        }
                        ColorMode::UV(_) => None,
                    }
                }
                Shape::LineSegment { points, stroke }
                    if points.iter().all(|point| area.contains(*point)) =>
                {
                    Some((stroke.width, stroke.color, points.to_vec()))
                }
                _ => None,
            })
            .collect()
    }

    /// A checked and an unchecked checkbox, one under the other; their rects.
    fn two_checkboxes(ui: &mut egui::Ui) -> Vec<egui::Rect> {
        vec![
            checkbox(ui, &mut true, "Show suggestions").rect,
            checkbox(ui, &mut false, "Scroll names").rect,
        ]
    }

    /// The tick's polyline in a 14-point box at `min`: from the box's
    /// (3, 7) down to (7, 11) and up to (11, 3).
    fn tick_points(min: egui::Pos2) -> Vec<egui::Pos2> {
        [(3.0, 7.0), (7.0, 11.0), (11.0, 3.0)]
            .map(|(x, y)| min + egui::vec2(x, y))
            .to_vec()
    }

    /// The mixed mark's bar in a 14-point box at `min`: straight across,
    /// from the box's (3, 7) to (11, 7).
    fn bar_points(min: egui::Pos2) -> Vec<egui::Pos2> {
        [(3.0, 7.0), (11.0, 7.0)]
            .map(|(x, y)| min + egui::vec2(x, y))
            .to_vec()
    }

    /// Asserts `area` holds a 14-point box filled `fill` at its left edge,
    /// stroked with `border` and rounded `corner`, and the 2-point `mark`
    /// across it in `mark_color` (`tick_points`, or `bar_points` for the
    /// mixed mark). The suite's fill is painted over egui's own box, so in
    /// `shapes`' order the fill follows it and the mark follows the fill:
    /// every line painted in the box after the fill is the one mark,
    /// whatever its colour, while the lines before it are egui's own.
    fn assert_checked_box(
        shapes: &[Shape],
        area: egui::Rect,
        fill: egui::Color32,
        mark_color: egui::Color32,
        border: egui::Stroke,
        corner: u8,
        mark: fn(egui::Pos2) -> Vec<egui::Pos2>,
    ) {
        let painted: Vec<_> = shapes
            .iter()
            .enumerate()
            .filter_map(|(index, shape)| match shape {
                Shape::Rect(rect) if area.contains_rect(rect.rect) && rect.fill == fill => {
                    Some((index, rect))
                }
                _ => None,
            })
            .collect();
        let [(fill_at, box_shape)] = painted[..] else {
            panic!("one {fill:?} box in {area:?}, not {painted:?}");
        };
        let expected = egui::Rect::from_center_size(
            egui::pos2(area.left() + 7.0, area.center().y),
            egui::vec2(14.0, 14.0),
        );
        assert_eq!(
            box_shape.rect, expected,
            "the box is 14 points at the row's left"
        );
        assert!(
            rects_in(&shapes[..fill_at], area)
                .iter()
                .any(|rect| rect.fill != fill && rect.rect == expected),
            "the fill covers egui's own box exactly"
        );
        assert_eq!(box_shape.stroke, border, "the box's border");
        assert_eq!(box_shape.stroke_kind, egui::StrokeKind::Inside);
        assert_eq!(box_shape.corner_radius, egui::CornerRadius::same(corner));
        let marks = lines_in(&shapes[fill_at + 1..], area);
        assert_eq!(
            marks,
            vec![(2.0, mark_color, mark(expected.min))],
            "one 2-point mark in {mark_color:?}, the only line after the fill"
        );
    }

    #[test]
    fn a_checked_checkbox_is_filled_blue_with_a_two_point_tick() {
        let (shapes, rects) = settled(egui::Theme::Dark, None, two_checkboxes);
        assert_checked_box(
            &shapes,
            rects[0],
            BLUE,
            TICK,
            egui::Stroke::new(1.0, BLUE_EDGE),
            2,
            tick_points,
        );
        let box_at = |area: egui::Rect| {
            egui::Rect::from_center_size(
                egui::pos2(area.left() + 7.0, area.center().y),
                egui::vec2(14.0, 14.0),
            )
        };
        let [unchecked] = rects_in(&shapes, rects[1])
            .into_iter()
            .filter(|rect| rect.rect == box_at(rects[1]))
            .collect::<Vec<_>>()[..]
        else {
            panic!("one box painted under the unchecked checkbox's mark");
        };
        assert_ne!(unchecked.fill, BLUE, "an unchecked box keeps egui's grey");
        assert_eq!(
            unchecked.stroke,
            egui::Stroke::new(1.0, EDGE),
            "the resting box's edge, 30 lighter than its fill"
        );
        assert_eq!(unchecked.stroke_kind, egui::StrokeKind::Inside);
    }

    #[test]
    fn a_hovered_checkbox_keeps_its_fill_inside_the_hover_border() {
        let scene = |ui: &mut egui::Ui| {
            vec![
                checkbox(ui, &mut true, "Show suggestions").rect,
                checkbox_mixed(ui, &mut true, true, "Some hold it").rect,
            ]
        };
        let probe = settled(egui::Theme::Dark, None, scene).1;
        for (index, fill, mark_color, mark) in [
            (
                0_usize,
                BLUE,
                TICK,
                tick_points as fn(egui::Pos2) -> Vec<egui::Pos2>,
            ),
            (
                1_usize,
                WARN,
                BAR,
                bar_points as fn(egui::Pos2) -> Vec<egui::Pos2>,
            ),
        ] {
            // The pointer over the label, right of the box: egui's response
            // covers the whole row.
            let pointer = probe[index].right_center() - egui::vec2(10.0, 0.0);
            let (shapes, rects) = settled(egui::Theme::Dark, Some(pointer), scene);
            assert_checked_box(
                &shapes,
                rects[index],
                fill,
                mark_color,
                egui::Stroke::new(1.0, HOVER_BORDER),
                2,
                mark,
            );
        }
    }

    // The light theme's colours differ from the dark theme's: the
    // mixed-mark test asserts each theme's own constants, so each must
    // pin what `install` left in its style and no pair may coincide.
    #[test]
    fn the_two_themes_colours_differ() {
        let ctx = context(egui::Theme::Dark);
        let dark = ctx.style_of(egui::Theme::Dark).visuals.clone();
        let light = ctx.style_of(egui::Theme::Light).visuals.clone();
        assert_eq!(light.warn_fg_color, LIGHT_WARN, "the light warning fill");
        assert_eq!(dark.warn_fg_color, WARN, "the dark warning fill");
        assert_ne!(LIGHT_WARN, WARN, "the warning fills differ");
        assert_eq!(
            crate::theme::edge_color(&light, LIGHT_WARN),
            LIGHT_WARN_EDGE,
            "the light warning fill's edge"
        );
        assert_eq!(
            crate::theme::edge_color(&dark, WARN),
            WARN_EDGE,
            "the dark warning fill's edge"
        );
        assert_ne!(LIGHT_WARN_EDGE, WARN_EDGE, "the warning edges differ");
        assert_eq!(light.extreme_bg_color, LIGHT_BAR, "the light field colour");
        assert_eq!(dark.extreme_bg_color, BAR, "the dark field colour");
        assert_ne!(LIGHT_BAR, BAR, "the bar colours differ");
        assert_eq!(
            light.selection.bg_fill, LIGHT_BLUE,
            "the light selection fill"
        );
        assert_eq!(dark.selection.bg_fill, BLUE, "the dark selection fill");
        assert_ne!(LIGHT_BLUE, BLUE, "the selection fills differ");
        assert_eq!(
            crate::theme::edge_color(&light, LIGHT_BLUE),
            LIGHT_BLUE_EDGE,
            "the light selection fill's edge"
        );
        assert_eq!(
            crate::theme::edge_color(&dark, BLUE),
            BLUE_EDGE,
            "the dark selection fill's edge"
        );
        assert_ne!(LIGHT_BLUE_EDGE, BLUE_EDGE, "the selection edges differ");
        assert_eq!(
            light.selection.stroke.color, LIGHT_TICK,
            "the light selection's text"
        );
        assert_eq!(
            dark.selection.stroke.color, TICK,
            "the dark selection's text"
        );
        assert_ne!(LIGHT_TICK, TICK, "the tick colours differ");
    }

    // A box marked mixed paints the warning fill with the bar where the
    // tick goes, whatever the bool under it: `checkbox_mixed` paints
    // when `mixed` or the box is checked, the mark's shape following
    // `mixed` alone. Each theme paints its own warning colour, edge and
    // bar and its own selection pair, so the three boxes run on both.
    #[test]
    fn a_mixed_checkbox_paints_the_bar_not_the_tick() {
        let scene = |ui: &mut egui::Ui| {
            vec![
                checkbox_mixed(ui, &mut false, true, "Some hold it").rect,
                checkbox_mixed(ui, &mut true, true, "Some hold it too").rect,
                checkbox_mixed(ui, &mut true, false, "They all hold it").rect,
            ]
        };
        for (theme, warn_fill, warn_edge, bar, blue_fill, blue_edge, tick) in [
            (
                egui::Theme::Dark,
                WARN,
                WARN_EDGE,
                BAR,
                BLUE,
                BLUE_EDGE,
                TICK,
            ),
            (
                egui::Theme::Light,
                LIGHT_WARN,
                LIGHT_WARN_EDGE,
                LIGHT_BAR,
                LIGHT_BLUE,
                LIGHT_BLUE_EDGE,
                LIGHT_TICK,
            ),
        ] {
            let (shapes, rects) = settled(theme, None, scene);
            let warn = egui::Stroke::new(1.0, warn_edge);
            assert_checked_box(&shapes, rects[0], warn_fill, bar, warn, 2, bar_points);
            assert_checked_box(&shapes, rects[1], warn_fill, bar, warn, 2, bar_points);
            let blue = egui::Stroke::new(1.0, blue_edge);
            assert_checked_box(&shapes, rects[2], blue_fill, tick, blue, 2, tick_points);
        }
    }

    // The mark is a state the view's probes read, not only paint: a mixed
    // box reports `Toggled::Mixed` whichever way the bool under it sits, a
    // plain one True or False. A click on a mixed box still toggles it,
    // the drawn-checked box ending ticked with a change reported.
    #[test]
    fn a_mixed_checkbox_reports_mixed_and_a_click_toggles_it() {
        let ctx = context(egui::Theme::Dark);
        ctx.enable_accesskit();
        // A mixed box unchecked and one checked, then one of each unmixed.
        let mut held = [false, true, true, false];
        let mut draw = |ui: &mut egui::Ui| {
            [
                checkbox_mixed(ui, &mut held[0], true, "Mixed off").changed(),
                checkbox_mixed(ui, &mut held[1], true, "Mixed on").changed(),
                checkbox_mixed(ui, &mut held[2], false, "All hold").changed(),
                checkbox_mixed(ui, &mut held[3], false, "None hold").changed(),
            ]
        };
        let (nodes, _) = access_frame(&ctx, Vec::new(), &mut draw);
        let checkbox = |label: &str| {
            nodes
                .iter()
                .find(|node| {
                    node.role() == accesskit::Role::CheckBox && node.label() == Some(label)
                })
                .unwrap_or_else(|| panic!("the {label:?} checkbox"))
        };
        for (label, toggled) in [
            ("Mixed off", accesskit::Toggled::Mixed),
            ("Mixed on", accesskit::Toggled::Mixed),
            ("All hold", accesskit::Toggled::True),
            ("None hold", accesskit::Toggled::False),
        ] {
            assert_eq!(checkbox(label).toggled(), Some(toggled), "{label}");
        }

        // A click on the mixed box: a press frame, then the release frame
        // `clicked()` lands on.
        let at = |label: &str, pressed: bool| {
            let bounds = checkbox(label).bounds().expect("bounds");
            let pos = egui::pos2(
                ((bounds.x0 + bounds.x1) / 2.0) as f32,
                ((bounds.y0 + bounds.y1) / 2.0) as f32,
            );
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ]
        };
        access_frame(&ctx, at("Mixed off", true), &mut draw);
        let (_, clicked) = access_frame(&ctx, at("Mixed off", false), &mut draw);
        assert!(clicked[0], "its response reports the change");

        // The same on the mixed box that sat checked: the click unticks it.
        access_frame(&ctx, at("Mixed on", true), &mut draw);
        let (_, clicked_on) = access_frame(&ctx, at("Mixed on", false), &mut draw);
        assert!(clicked_on[1], "its response reports the change");
        assert!(held[0], "the first click ticked the mixed box");
        assert!(!held[1], "the second unticked the checked mixed box");
    }

    #[test]
    fn a_selected_radio_button_is_a_blue_circle_with_a_light_dot() {
        let (shapes, rects) = settled(egui::Theme::Dark, None, |ui| {
            let mut mode = 1;
            vec![
                radio_value(ui, &mut mode, 1, "Current team").rect,
                radio_value(ui, &mut mode, 2, "Select teams").rect,
            ]
        });
        let selected = circles_in(&shapes, rects[0]);
        let center = egui::pos2(rects[0].left() + 6.5, rects[0].center().y);
        assert!(
            selected.iter().any(|circle| circle.fill == BLUE
                && circle.center == center
                && circle.radius == 6.5
                && circle.stroke == egui::Stroke::new(1.0, BLUE_EDGE)),
            "a blue circle 14 across with its edge at the button, the edge 30 lighter: \
             {selected:?}"
        );
        assert!(
            selected.iter().any(|circle| circle.fill == TICK
                && circle.center == center
                && (circle.radius - 2.667).abs() <= 0.01),
            "a dot of radius 2.667 in the selection's text colour: {selected:?}"
        );
        let unselected = circles_in(&shapes, rects[1]);
        assert!(
            unselected
                .iter()
                .all(|circle| circle.fill != BLUE && circle.fill != TICK),
            "an unselected button has neither: {unselected:?}"
        );
    }

    // A radio with no label centred in a justified cell 54 points wide,
    // where egui draws the circle in the cell's middle.
    #[test]
    fn in_a_centred_cell_the_blue_covers_egui_s_own_circle() {
        let (shapes, rects) = settled(egui::Theme::Dark, None, |ui| {
            let cell = ui.allocate_ui(egui::vec2(54.0, 18.0), |ui| {
                ui.centered_and_justified(|ui| radio(ui, true, "")).inner
            });
            vec![cell.inner.rect]
        });
        let circles = circles_in(&shapes, rects[0]);
        let egui_s = circles
            .iter()
            .find(|circle| circle.radius == 6.5 && circle.fill != BLUE)
            .unwrap_or_else(|| panic!("egui's own circle: {circles:?}"));
        assert!(
            egui_s.center.x - (rects[0].left() + 6.5) > 1.0,
            "egui's circle is not at the cell's left (premise): {circles:?}"
        );
        assert!(
            circles
                .iter()
                .any(|circle| circle.fill == BLUE && circle.center == egui_s.center),
            "the blue circle sits on egui's: {circles:?}"
        );
        assert!(
            circles
                .iter()
                .any(|circle| circle.fill == TICK && circle.center == egui_s.center),
            "the dot sits on egui's circle: {circles:?}"
        );
    }

    /// The rects of `widget`'s response and of a label drawn under it, on a
    /// context of its own.
    fn layout(mut widget: impl FnMut(&mut egui::Ui) -> egui::Response) -> Vec<egui::Rect> {
        settled(egui::Theme::Dark, None, |ui| {
            let mut rects = Vec::new();
            ui.horizontal(|ui| {
                rects.push(widget(ui).rect);
                rects.push(ui.label("beside").rect);
            });
            rects.push(widget(ui).rect);
            rects.push(ui.label("under").rect);
            rects
        })
        .1
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the yardstick is egui's own widgets' layout"
    )]
    fn the_checkbox_and_the_radio_button_take_egui_s_own_room() {
        for checked in [true, false] {
            let ours = layout(|ui| {
                let mut value = checked;
                checkbox(ui, &mut value, "Show suggestions")
            });
            let egui_s = layout(|ui| {
                let mut value = checked;
                ui.checkbox(&mut value, "Show suggestions")
            });
            assert_eq!(ours, egui_s, "a checkbox checked: {checked}");
            let ours = layout(|ui| {
                let mut value = checked;
                checkbox_without_text(ui, &mut value)
            });
            let egui_s = layout(|ui| {
                let mut value = checked;
                ui.add(egui::Checkbox::without_text(&mut value))
            });
            assert_eq!(ours, egui_s, "a checkbox without text checked: {checked}");
            let ours = layout(|ui| radio(ui, checked, "Current team"));
            let egui_s = layout(|ui| ui.radio(checked, "Current team"));
            assert_eq!(ours, egui_s, "a radio button selected: {checked}");
        }
    }

    // In a grid of fields spaced by `FIELD_SPACING`, a row drawn through
    // `checkbox_row` is 16 points tall with its 14-point square centred: the
    // square stands 7 under a field's box, 8 under the square of the row
    // above and 7 above the next field's box.
    #[test]
    fn a_checkbox_rows_square_stands_7_from_a_field_and_8_from_another_square() {
        let rects = settled(egui::Theme::Dark, None, |ui| {
            // Each field is exactly 18 points high, whatever the font.
            let field = |ui: &mut egui::Ui| {
                ui.allocate_exact_size(egui::vec2(120.0, 18.0), egui::Sense::hover())
                    .0
            };
            let mut rects = Vec::new();
            egui::Grid::new("form")
                .num_columns(2)
                .spacing(egui::vec2(8.0, super::super::FIELD_SPACING))
                .min_row_height(super::super::CHECKBOX_ROW_HEIGHT)
                .show(ui, |ui| {
                    ui.label("Folder");
                    rects.push(field(ui));
                    ui.end_row();
                    for text in ["Portraits", "Settings"] {
                        ui.label("");
                        let mut checked = true;
                        rects.push(checkbox_row(ui, |ui| checkbox(ui, &mut checked, text)).rect);
                        ui.end_row();
                    }
                    ui.label("File name");
                    rects.push(field(ui));
                    ui.end_row();
                });
            rects
        })
        .1;
        // A checkbox's square is centred on its widget.
        let square =
            |rect: egui::Rect| egui::Rect::from_center_size(rect.center(), egui::vec2(14.0, 14.0));
        let boxes = [rects[0], square(rects[1]), square(rects[2]), rects[3]];
        for (pair, expected) in boxes.windows(2).zip([7.0, 8.0, 7.0]) {
            let gap = pair[1].top() - pair[0].bottom();
            assert!(
                (gap - expected).abs() <= 0.5,
                "{gap} between the boxes, expected {expected}: {boxes:?}"
            );
        }
    }

    // A checked box with no text of its own, the box a row draws beside a
    // label placed elsewhere, is marked as a labelled one is: painted as
    // mixed, the row would read as only partly set.
    #[test]
    fn a_checked_box_without_text_is_filled_blue_with_a_tick() {
        let (shapes, rects) = settled(egui::Theme::Dark, None, |ui| {
            vec![checkbox_without_text(ui, &mut true).rect]
        });
        assert_checked_box(
            &shapes,
            rects[0],
            BLUE,
            TICK,
            egui::Stroke::new(1.0, BLUE_EDGE),
            2,
            tick_points,
        );
    }

    // Two radios over one value: frames with no input leave it, a click on
    // the other one moves it and marks that frame's response changed, and a
    // click on the one now current marks nothing. Deciding on the values
    // alone would move the choice on any frame; leaving off the change
    // mark would keep the move out of the member's undo.
    #[test]
    fn a_radio_value_changes_on_a_click_alone_and_marks_the_change() {
        let ctx = context(egui::Theme::Dark);
        let mut current = 0;
        let mut draw = |ui: &mut egui::Ui| {
            let first = radio_value(ui, &mut current, 0, "First");
            let second = radio_value(ui, &mut current, 1, "Second");
            (
                first.changed(),
                second.changed(),
                first.rect,
                second.rect,
                current,
            )
        };
        let mut frame = |events: Vec<egui::Event>| {
            let (output, result) = run(&ctx, events, &mut draw);
            output.drop_without_applying_deltas();
            result
        };
        let mut second_rect = egui::Rect::NOTHING;
        for _ in 0..2 {
            let (first_changed, second_changed, _, rect, held) = frame(Vec::new());
            second_rect = rect;
            assert_eq!(held, 0, "no input moves nothing");
            assert!(!first_changed && !second_changed, "no input marks nothing");
        }
        let pos = second_rect.center();
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        let (first_changed, second_changed, _, _, held) = frame(vec![button(false)]);
        assert_eq!(held, 1, "the click on the second takes its value");
        assert!(second_changed, "that frame's second response marks it");
        assert!(!first_changed, "the first radio is not the one clicked");
        frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        let (first_changed, second_changed, _, _, held) = frame(vec![button(false)]);
        assert_eq!(held, 1, "the value stays on the second");
        assert!(
            !first_changed && !second_changed,
            "clicking the current radio marks no change"
        );
    }
}

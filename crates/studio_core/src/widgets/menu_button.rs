//! The toolbars' menu button: egui's menu button, its label ending in the
//! drafts' arrow and its entries meeting, the popup a plain button opens
//! above itself (`menu_above`), the split button whose arrow is such a button
//! (`split_arrow`, `split_main`), the menu a right-click opens
//! (`context_menu`), and the separator between groups of entries.

use egui::containers::menu::{MenuButton, MenuConfig, menu_style};

use super::combo::rows_meet;
use super::enabled::add_enabled;

/// The style `menu_button`, `menu_above` and `context_menu` draw a menu in:
/// egui's `menu_style` with the entries meeting (`combo::rows_meet` says why).
fn menu_style_meeting(style: &mut egui::Style) {
    menu_style(style);
    rows_meet(&mut style.spacing);
}

/// A menu's least width with its frame: the draft's `.menu` `min-width`,
/// which counts the border. Every menu takes it.
const MENU_MIN_WIDTH: f32 = 160.0;

/// Sets `ui`'s least width so the menu it lays out is `MENU_MIN_WIDTH`
/// wide with its frame: the width less what the popup's frame adds on both
/// sides, its margin and its stroke, read from the frame egui draws. A
/// longer entry still widens the menu.
fn menu_min_width(ui: &mut egui::Ui) {
    let frame_width = egui::Frame::popup(ui.style()).total_margin().sum().x;
    ui.set_min_width(MENU_MIN_WIDTH - frame_width);
}

/// A toolbar menu button: egui's menu button with `label` followed by ` ⏷`
/// (U+23F7, the symbols font's), as the drafts draw every menu button. egui
/// draws an arrow only on a submenu's button, and the arrow is what tells a
/// menu from a button.
///
/// The menu's entries meet, as a combo's rows do (`combo_label` says why):
/// each is 21 points high with nothing between two, so a click between two
/// entries acts on one of them instead of closing the menu with nothing
/// done. The menu takes egui's menu style with that change (`rows_meet`);
/// the rest of its configuration is the one egui would find for it, a
/// menu bar's when the button sits in one. Inside a menu it still opens a
/// menu, not a submenu. The menu is at least `MENU_MIN_WIDTH` points wide
/// with its frame, as every menu is; a longer entry widens it.
pub fn menu_button<R>(
    ui: &mut egui::Ui,
    label: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let config = MenuConfig::find(ui).style(menu_style_meeting);
    let (response, inner) = MenuButton::new(format!("{label} \u{23f7}"))
        .config(config)
        .ui(ui, |ui| {
            menu_min_width(ui);
            add_contents(ui)
        });
    egui::InnerResponse::new(inner.map(|inner| inner.inner), response)
}

/// A menu drawn above `response`'s widget, its bottom 2 points above the
/// widget's top and their right edges meeting (the draft's `modeMenu`;
/// `RectAlign::TOP_END` and a 2-point gap, since `Popup::menu` sits flush):
/// a click on the widget opens it, one inside or
/// outside it closes it, and a click on the widget while it is open closes
/// it too. Styled as `menu_button`'s menu is, so its entries
/// meet the same way and it takes the same least width; for a button that
/// opens its menu upward rather than under itself (a [`split_arrow`], the log
/// sitting below the toolbar).
pub fn menu_above<R>(
    response: &egui::Response,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    egui::Popup::menu(response)
        .align(egui::RectAlign::TOP_END)
        .gap(2.0)
        .style(menu_style_meeting)
        .show(|ui| {
            menu_min_width(ui);
            add_contents(ui)
        })
        .map(|inner| inner.inner)
}

/// The room between a split button's main part and its arrow (the draft's
/// `.tc-split` gap): the two meet as one control.
const SPLIT_GAP: f32 = 1.0;
/// The main part's smallest width (the draft's `.tc-split
/// button:first-child`).
const SPLIT_MAIN_MIN_WIDTH: f32 = 150.0;

/// The arrow of a split button, whose menu [`menu_above`] draws. `ui` is a
/// right-to-left row, and the next widget added to it is the main part
/// ([`split_main`]), which the arrow meets, their shared corners square.
/// `tooltip` says what the menu holds, and shows while the arrow is disabled too.
pub fn split_arrow(ui: &mut egui::Ui, enabled: bool, tooltip: &str) -> egui::Response {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    // The gap at the arrow's left is the arrow's own advance.
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, SPLIT_GAP);
    let arrow = add_enabled(
        ui,
        enabled,
        egui::Button::new("\u{23f7}").corner_radius(egui::CornerRadius {
            nw: 0,
            sw: 0,
            ..radius
        }),
    )
    .on_hover_text(tooltip)
    .on_disabled_hover_text(tooltip);
    ui.spacing_mut().item_spacing.x = spacing;
    arrow
}

/// The main part of a split button, reading `label`: the button to add at the
/// left of its [`split_arrow`].
pub fn split_main<'a>(ui: &egui::Ui, label: &'a str) -> egui::Button<'a> {
    egui::Button::new(label)
        .min_size(egui::vec2(SPLIT_MAIN_MIN_WIDTH, 0.0))
        .corner_radius(egui::CornerRadius {
            ne: 0,
            se: 0,
            ..ui.visuals().widgets.inactive.corner_radius
        })
}

/// The menu a right-click on `response`'s widget opens, at the pointer:
/// egui's context menu with two changes. Its entries meet, as `menu_button`'s
/// do, so a click between two entries acts on one of them instead of closing
/// the menu with nothing done. And it is at least `MENU_MIN_WIDTH` points
/// wide with its frame, as every menu is; a longer entry widens it. Returns
/// `add_contents`'s result while the menu is open, `None` while it is closed.
pub fn context_menu<R>(
    response: &egui::Response,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the suite's context menu is egui's with the meeting rows and the least width"
    )]
    let popup = egui::Popup::context_menu(response);
    popup
        .style(menu_style_meeting)
        .show(|ui| {
            menu_min_width(ui);
            add_contents(ui)
        })
        .map(|inner| inner.inner)
}

/// The line between two groups of a toolbar menu's entries, in the middle
/// of the 12 points it stands in: the room egui's separator takes in a
/// menu where entries are a gap apart (6, and the gap above and below
/// it). egui's separator has no style setting for that room, and with the
/// menu's entries meeting a bare one would stand in 6.
pub fn menu_separator(ui: &mut egui::Ui) -> egui::Response {
    ui.add(egui::Separator::default().spacing(12.0))
}

#[cfg(test)]
mod tests {
    use egui::accesskit::{self, Role};

    use super::*;
    use crate::widgets::test_support::{accessible_context, button_at, centre, click_at};

    /// The widget a `frame`'s toolbar holds: `menu_button`, alone or inside
    /// a `toolbar` (whose `MenuBar` brings its own menu configuration), or
    /// a plain "Team" button whose menu `menu_above` opens (the Compile
    /// arrow's pair), or one whose menu `context_menu` opens on a
    /// right-click.
    #[derive(Clone, Copy)]
    enum Widget {
        MenuButton,
        ToolbarMenu,
        MenuAbove,
        ContextMenu,
    }

    /// What one `frame` left: its AccessKit nodes, the "Team" button's
    /// response (its rect `menu_above`'s anchor, the popup's id its
    /// `id.with("popup")`), and what the widget's menu call returned
    /// (`None` while the menu was closed, `contents`'s return while open).
    struct Drawn<R> {
        nodes: Vec<accesskit::Node>,
        button: egui::Response,
        returned: Option<R>,
    }

    /// One frame of a toolbar holding `widget`'s "Team" button, `contents` its
    /// popup's, with `events` as its input. `MenuAbove` draws its button at
    /// `above_anchor`, low on the screen so the menu has room above it.
    fn frame<R>(
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        widget: Widget,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> Drawn<R> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut button = None;
        let mut returned = None;
        let mut output = ctx.run_ui(input, |ui| match widget {
            Widget::MenuButton => {
                let inner = menu_button(ui, "Team", &mut contents);
                returned = inner.inner;
                button = Some(inner.response);
            }
            Widget::ToolbarMenu => {
                let inner =
                    crate::widgets::toolbar(ui, |ui| menu_button(ui, "Team", &mut contents)).inner;
                returned = inner.inner;
                button = Some(inner.response);
            }
            Widget::MenuAbove => {
                let drawn = ui.put(above_anchor(), egui::Button::new("Team"));
                returned = menu_above(&drawn, &mut contents);
                button = Some(drawn);
            }
            Widget::ContextMenu => {
                let drawn = ui.button("Team");
                returned = context_menu(&drawn, &mut contents);
                button = Some(drawn);
            }
        });
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        Drawn {
            nodes: update.nodes.into_iter().map(|(_, node)| node).collect(),
            button: button.expect("a button is drawn"),
            returned,
        }
    }

    /// Where `Widget::MenuAbove`'s button stands, low on the screen so its
    /// menu has room above it.
    fn above_anchor() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 500.0), egui::vec2(80.0, 21.0))
    }

    fn button<'a>(nodes: &'a [accesskit::Node], label: &str) -> Option<&'a accesskit::Node> {
        nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some(label))
    }

    /// A node's bounds, in points.
    fn rect(node: &accesskit::Node) -> egui::Rect {
        let bounds = node.bounds().expect("a drawn button has bounds");
        egui::Rect::from_min_max(
            egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
            egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
        )
    }

    #[test]
    fn the_label_ends_in_the_arrow_and_a_click_opens_the_menu() {
        let ctx = accessible_context();
        let item = |ui: &mut egui::Ui| ui.button("Set edited flag");
        let nodes = frame(&ctx, Vec::new(), Widget::MenuButton, item).nodes;
        let team = button(&nodes, "Team \u{23f7}").expect("the menu button reads \"Team ⏷\"");
        assert!(
            button(&nodes, "Set edited flag").is_none(),
            "the menu starts closed"
        );
        let pos = centre(team);
        for events in click_at(pos) {
            frame(&ctx, events, Widget::MenuButton, item);
        }
        let nodes = frame(&ctx, Vec::new(), Widget::MenuButton, item).nodes;
        assert!(
            button(&nodes, "Set edited flag").is_some(),
            "the click opened the menu"
        );
    }

    /// The "Team" menu of three entries with a `menu_separator` between
    /// the second and the third, each entry setting its own flag and
    /// closing the menu. `rects` holds the last frame's entries and
    /// separator, top to bottom, and is empty while the menu is closed.
    struct ThreeEntries {
        ctx: egui::Context,
        widget: Widget,
        rects: Vec<egui::Rect>,
        acted: [bool; 3],
    }

    impl ThreeEntries {
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<accesskit::Node> {
            let (rects, acted) = (&mut self.rects, &mut self.acted);
            rects.clear();
            frame(&self.ctx, events, self.widget, |ui| {
                // A popup's first frame runs twice: the last pass's rects count.
                rects.clear();
                for (index, label) in ["One", "Two", "Three"].into_iter().enumerate() {
                    if index == 2 {
                        rects.push(menu_separator(ui).rect);
                    }
                    let entry = ui.button(label);
                    rects.push(entry.rect);
                    if entry.clicked() {
                        acted[index] = true;
                        ui.close();
                    }
                }
            })
            .nodes
        }

        /// A press and a release at `pos`, one frame each, then a frame
        /// with no input, so `rects` shows whether the menu is still open.
        fn click(&mut self, pos: egui::Pos2) {
            for events in click_at(pos) {
                self.frame(events);
            }
            self.frame(Vec::new());
        }

        /// Opens the closed menu with a click on its button, every flag
        /// cleared.
        fn open(&mut self) {
            let nodes = self.frame(Vec::new());
            let team = button(&nodes, "Team \u{23f7}").expect("the menu button");
            self.click(centre(team));
            assert_eq!(self.rects.len(), 4, "premise: the menu opened");
            self.acted = [false; 3];
        }
    }

    // ST-COMBO-02
    #[test]
    fn a_menus_entries_meet_so_every_click_on_them_acts() {
        // A bare menu button and one inside the toolbar's `MenuBar`: the bar's
        // own menu configuration must not cost the entries their meeting rows.
        for widget in [Widget::MenuButton, Widget::ToolbarMenu] {
            let mut menu = ThreeEntries {
                ctx: accessible_context(),
                widget,
                rects: Vec::new(),
                acted: [false; 3],
            };
            menu.open();
            let &[first, second, separator, third] = menu.rects.as_slice() else {
                panic!("three entries and a separator: {:?}", menu.rects);
            };
            for entry in [first, second, third] {
                assert_eq!(entry.height(), 21.0, "each entry is 21 high: {entry:?}");
            }
            assert_eq!(second.min.y, first.max.y, "the first two entries meet");
            assert_eq!(
                third.min.y - second.max.y,
                12.0,
                "the separator stands in 12 between its neighbours ({separator:?})"
            );

            menu.click(egui::pos2(first.center().x, first.max.y));
            assert!(
                menu.acted[0] != menu.acted[1] && !menu.acted[2],
                "one of the first two acted: {:?}",
                menu.acted
            );
            assert!(menu.rects.is_empty(), "the menu closed");

            let x = first.center().x;
            let mut y = first.min.y;
            while y <= third.max.y {
                if y <= second.max.y || y >= third.min.y {
                    menu.open();
                    menu.click(egui::pos2(x, y));
                    assert!(
                        menu.acted.contains(&true),
                        "a click at y = {y} acted on no entry ({first:?}, {second:?}, {third:?})"
                    );
                    for (index, entry) in [first, second, third].into_iter().enumerate() {
                        if y > entry.min.y && y < entry.max.y {
                            let mut alone = [false; 3];
                            alone[index] = true;
                            assert_eq!(
                                menu.acted, alone,
                                "a click inside entry {index}, at y = {y}"
                            );
                        }
                    }
                }
                y += 0.5;
            }
        }
    }

    /// The entries `menu_above`'s tests give its menu: two buttons reporting a
    /// click on either.
    fn entry(ui: &mut egui::Ui) -> bool {
        ui.button("Set edited flag").clicked() | ui.button("Clear edited flag").clicked()
    }

    /// `widget`'s menu clicked open on its button, labelled `label`,
    /// `contents` its menu: the last frame's `Drawn`, the menu open in
    /// its place.
    fn open_on_click<R>(
        ctx: &egui::Context,
        widget: Widget,
        label: &str,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> Drawn<R> {
        let first = frame(ctx, Vec::new(), widget, &mut contents);
        let pos = centre(button(&first.nodes, label).expect("the menu's button"));
        for events in click_at(pos) {
            frame(ctx, events, widget, &mut contents);
        }
        // A popup's first pass only measures; the next frame holds its place.
        frame(ctx, Vec::new(), widget, &mut contents);
        let drawn = frame(ctx, Vec::new(), widget, &mut contents);
        assert!(drawn.returned.is_some(), "premise: the menu is open");
        drawn
    }

    /// The area rect of the menu `drawn` opened, the popup its button owns.
    fn menu_rect<R>(ctx: &egui::Context, drawn: &Drawn<R>) -> egui::Rect {
        ctx.memory(|memory| memory.area_rect(drawn.button.id.with("popup")))
            .expect("the open menu's area")
    }

    /// A `menu_above` menu clicked open on the "Team" button.
    fn open_above<R>(ctx: &egui::Context, contents: impl FnMut(&mut egui::Ui) -> R) -> Drawn<R> {
        open_on_click(ctx, Widget::MenuAbove, "Team", contents)
    }

    // ST-COMBO-02
    #[test]
    fn the_upward_menus_entries_meet_as_a_downward_ones_do() {
        let ctx = accessible_context();
        let drawn = open_above(&ctx, entry);
        let first = rect(button(&drawn.nodes, "Set edited flag").expect("the first entry"));
        let second = rect(button(&drawn.nodes, "Clear edited flag").expect("the second entry"));
        for entry in [first, second] {
            assert_eq!(entry.height(), 21.0, "each entry is 21 high: {entry:?}");
        }
        assert_eq!(second.min.y, first.max.y, "the two entries meet");
    }

    /// A `context_menu` right-clicked open on the "Team" button, `contents` its
    /// menu: the last frame's `Drawn`, the menu open in its place.
    fn open_context<R>(
        ctx: &egui::Context,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> Drawn<R> {
        let first = frame(ctx, Vec::new(), Widget::ContextMenu, &mut contents);
        let pos = centre(button(&first.nodes, "Team").expect("the Team button"));
        let secondary = egui::PointerButton::Secondary;
        for events in [
            button_at(pos, secondary, true),
            button_at(pos, secondary, false),
            // A popup's first pass only measures; the next frame holds its place.
            Vec::new(),
        ] {
            frame(ctx, events, Widget::ContextMenu, &mut contents);
        }
        let drawn = frame(ctx, Vec::new(), Widget::ContextMenu, &mut contents);
        assert!(drawn.returned.is_some(), "premise: the menu is open");
        drawn
    }

    // ST-COMBO-03
    #[test]
    fn the_context_menu_s_entry_is_21_high_and_the_menu_160_wide_unless_the_entry_is_wider() {
        let long = "An entry whose label alone is far wider than the menu's least width";
        for (label, wider) in [("Open folder", false), (long, true)] {
            let ctx = accessible_context();
            let drawn = open_context(&ctx, |ui| ui.button(label).clicked());
            let entry = rect(button(&drawn.nodes, label).expect("the entry"));
            assert_eq!(entry.height(), 21.0, "the entry is 21 high: {entry:?}");
            let menu = menu_rect(&ctx, &drawn);
            if wider {
                assert!(
                    menu.width() > 161.0 && menu.contains_rect(entry),
                    "the menu widens to hold its entry: {menu:?} around {entry:?}"
                );
            } else {
                assert!(
                    (menu.width() - 160.0).abs() <= 0.5,
                    "the menu is 160 wide with its frame: {menu:?}"
                );
            }
        }
    }

    // ST-COMBO-03
    #[test]
    fn a_toolbar_menu_is_160_wide_with_its_frame() {
        // Every toolbar's menus sit in its `MenuBar`; a panel's own menu
        // (the tactics' Copy/swap) stands alone.
        for widget in [Widget::ToolbarMenu, Widget::MenuButton] {
            let ctx = accessible_context();
            let drawn = open_on_click(&ctx, widget, "Team \u{23f7}", |ui| {
                ui.button("Undo").clicked()
            });
            let menu = menu_rect(&ctx, &drawn);
            assert!(
                (menu.width() - 160.0).abs() <= 0.5,
                "the menu is 160 wide with its frame: {menu:?}"
            );
        }
    }

    // ST-COMBO-03
    #[test]
    fn the_upward_menu_is_160_wide_with_its_frame() {
        let ctx = accessible_context();
        let drawn = open_above(&ctx, |ui| ui.button("Undo").clicked());
        let menu = menu_rect(&ctx, &drawn);
        assert!(
            (menu.width() - 160.0).abs() <= 0.5,
            "the menu is 160 wide with its frame: {menu:?}"
        );
    }

    #[test]
    fn menu_above_opens_its_menu_two_points_above_the_buttons_right_edge() {
        let ctx = accessible_context();
        let drawn = open_above(&ctx, entry);
        let menu = menu_rect(&ctx, &drawn);
        let anchor = drawn.button.rect;
        assert!(
            (menu.max.x - anchor.max.x).abs() <= 0.5,
            "the right edges meet: {menu:?} on {anchor:?}"
        );
        assert!(
            (anchor.min.y - menu.max.y - 2.0).abs() <= 0.5,
            "the menu's bottom 2 points above the button's top: {menu:?} on {anchor:?}"
        );
    }

    #[test]
    fn a_split_button_s_parts_meet_and_the_next_widget_stands_a_gap_away() {
        let ctx = accessible_context();
        let radius = ctx.global_style().visuals.widgets.inactive.corner_radius.nw;
        assert!(radius > 0, "premise: a button's corners are round");
        for (label, enabled, widened) in [
            ("Upgrade", true, false),
            ("Upgrade", false, false),
            ("Compile for sideloading, then some", true, true),
        ] {
            let mut contents = |ui: &mut egui::Ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let arrow = split_arrow(ui, enabled, "More");
                    let main = split_main(ui, label);
                    [arrow, ui.add(main), ui.button("Next")]
                })
                .inner
            };
            let (shapes, [arrow, main, next]) =
                crate::widgets::test_support::frame(&ctx, Vec::new(), &mut contents);
            assert_eq!(arrow.enabled(), enabled, "{label}");
            assert_eq!(arrow.rect.left() - main.rect.right(), 1.0, "{label}");
            assert_eq!(main.rect.left() - next.rect.right(), 8.0, "{label}");
            assert_eq!(main.rect.width() > 150.0, widened, "{:?}", main.rect);
            assert!(main.rect.width() >= 150.0, "{:?}", main.rect);
            // The corners of the frame painted for each part: left and right.
            let corners = |part: &egui::Response| {
                shapes
                    .iter()
                    .find_map(|shape| match shape {
                        egui::Shape::Rect(shape)
                            if shape.rect.center().distance(part.rect.center()) < 1.0 =>
                        {
                            let corner = shape.corner_radius;
                            Some([(corner.nw, corner.sw), (corner.ne, corner.se)])
                        }
                        _ => None,
                    })
                    .expect("a button paints its frame")
            };
            let (round, square) = ((radius, radius), (0, 0));
            assert_eq!(corners(&main), [round, square], "{label}");
            assert_eq!(corners(&arrow), [square, round], "{label}");
        }
    }

    #[test]
    fn menu_above_returns_the_entry_s_result_and_closes_on_its_click() {
        let ctx = accessible_context();
        let drawn = open_above(&ctx, entry);
        let pos = centre(button(&drawn.nodes, "Set edited flag").expect("the entry"));
        let [press, release] = click_at(pos);
        frame(&ctx, press, Widget::MenuAbove, entry);
        let picked = frame(&ctx, release, Widget::MenuAbove, entry);
        assert_eq!(picked.returned, Some(true), "the entry's click returned");
        let after = frame(&ctx, Vec::new(), Widget::MenuAbove, entry);
        assert!(
            button(&after.nodes, "Set edited flag").is_none(),
            "the menu closed"
        );
    }

    #[test]
    fn menu_above_closes_on_a_second_click_on_the_button() {
        let ctx = accessible_context();
        let drawn = open_above(&ctx, entry);
        let pos = centre(button(&drawn.nodes, "Team").expect("the Team button"));
        for events in click_at(pos) {
            frame(&ctx, events, Widget::MenuAbove, entry);
        }
        let after = frame(&ctx, Vec::new(), Widget::MenuAbove, entry);
        assert!(
            button(&after.nodes, "Set edited flag").is_none(),
            "the second click closed it"
        );
    }
}

//! The status bar, as the draft `docs/prototypes/index.html` draws it: one 24 px row under the
//! sidebar and the tool view, drawn in every tool. Three slots: the version, the warning of
//! an open save from an unofficial PES version and the held `ShellCondition`s left at their
//! content's width, the other tools' `ToolActivity`s right at their text's width capped at a
//! third of the bar, and the latest `Notice` middle in the space they leave. Tools cannot draw
//! into the bar; they return an activity and their open save's version, and publish notices
//! (`crate::status`).

use std::time::Duration;

use pes_version::PesVersion;

use crate::shell::window_size;
use crate::status::{ActionEffect, Notice, ShellCondition};

/// How long a notice without an action stays in the middle slot (the draft's
/// `noticeTimeoutS`), measured on egui's clock from the frame it is first drawn. A notice
/// with an action stays until the action or the dismiss is clicked, or
/// [`StatusBar::tool_shown`] drops it.
const NOTICE_SECONDS: f64 = 5.0;

/// The PES versions that a release has promised to support. An open save of any other is
/// marked beside the version number.
const OFFICIAL_VERSIONS: [PesVersion; 3] =
    [PesVersion::Pes17, PesVersion::Pes19, PesVersion::Pes21];

/// The bar's state across frames: the conditions currently held and the latest notice.
#[derive(Default)]
pub(super) struct StatusBar {
    /// The held conditions, in the order they were raised; each leaves when the shell drops
    /// it, not by timeout.
    conditions: Vec<ShellCondition>,
    /// The latest notice; a new one replaces it (older notices are not kept).
    notice: Option<Notice>,
    /// egui time of the frame a no-action notice was first drawn.
    notice_shown_at: Option<f64>,
    /// The window a Reset window click was tried at: whether it was
    /// maximized, and its size. While the window still reports
    /// exactly that, the click changed nothing (a window manager can refuse
    /// the size asked for), so the button is not drawn: it would do nothing
    /// again. A window reporting anything else forgets the try.
    reset_tried: Option<(bool, Option<egui::Vec2>)>,
}

impl StatusBar {
    /// Raises `condition` while `holds`, drops it when it stops. A held condition is shown
    /// once even if raised twice. Its raisers are the settings save and the update check
    /// and install, neither of which runs in the browser build.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn set_condition(&mut self, condition: ShellCondition, holds: bool) {
        if holds {
            if !self.conditions.contains(&condition) {
                self.conditions.push(condition);
            }
        } else {
            self.conditions.retain(|held| *held != condition);
        }
    }

    /// Drops the settings-save condition however it was raised: a successful save has
    /// no error text to rebuild the raised instance with.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn clear_save_failed(&mut self) {
        self.conditions
            .retain(|held| !matches!(held, ShellCondition::SettingsSaveFailed { .. }));
    }

    /// The latest notice; it replaces the one before it.
    pub(super) fn set_notice(&mut self, notice: Notice) {
        self.notice = Some(notice);
        self.notice_shown_at = None;
    }

    /// Drops the notice whose action shows the tool `id`, the one shown: the button has nothing
    /// left to do.
    pub(super) fn tool_shown(&mut self, id: &str) {
        let action = self
            .notice
            .as_ref()
            .and_then(|notice| notice.action.as_ref());
        if let Some(action) = action
            && matches!(&action.effect, ActionEffect::SwitchTool(tool) if tool == id)
        {
            self.dismiss();
        }
    }

    /// Drops the shown notice, if any.
    fn dismiss(&mut self) {
        self.notice = None;
        self.notice_shown_at = None;
    }

    /// Drops a no-action notice once `NOTICE_SECONDS` have passed since the frame it was
    /// first drawn, and asks for the repaint that removes it while no input arrives.
    fn expire(&mut self, ui: &egui::Ui) {
        let now = ui.input(|input| input.time);
        let expired = match &self.notice {
            Some(notice) if notice.action.is_none() => {
                let shown_at = *self.notice_shown_at.get_or_insert(now);
                let remaining = NOTICE_SECONDS - (now - shown_at);
                if remaining > 0.0 {
                    ui.ctx()
                        .request_repaint_after(Duration::from_secs_f64(remaining));
                }
                remaining <= 0.0
            }
            _ => false,
        };
        if expired {
            self.dismiss();
        }
    }

    /// Draws the row's slots, the middle taking what the sides leave: the left and right
    /// slots are as wide as what they hold and the notice's slot is the rest.
    /// `save_version` is the PES version of the save a tool has open.
    /// `activities` are the not-active tools' activity texts in
    /// sidebar order (the active tool's run strip already shows its own).
    /// A text cut to its slot shows whole in a tooltip, which egui's label brings by itself:
    /// one added here would show it twice.
    /// `monitor_of` names the monitor the window stands on, from the frame's
    /// viewport and zoom (`window_size::monitor_under`), asked only when Reset window is
    /// clicked. Returns the clicked action's effect for the shell to apply: the
    /// notice's own, which also dismisses the notice, or a left-slot entry's
    /// (the update entry's Details), which dismisses nothing.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        save_version: Option<PesVersion>,
        activities: &[String],
        monitor_of: impl FnOnce(&egui::ViewportInfo, f32) -> Option<window_size::FitMonitor>,
    ) -> Option<ActionEffect> {
        self.expire(ui);
        let mut dismissed = false;
        let bar = ui.max_rect();
        let spacing = ui.spacing().item_spacing.x;
        let (left_right, mut effect) = self.left_slot(ui, save_version, monitor_of);
        // Right: the other tools' activities, at their text's width capped at a third
        // of the bar (an activity line is short; the cap keeps a long one from taking
        // the notice's room), packed against the right edge and truncating past the
        // cap. No activity, no width.
        let texts = activities.join(" · ");
        let right_width = if texts.is_empty() {
            0.0
        } else {
            ui.fonts_mut(|fonts| {
                fonts.layout_no_wrap(
                    texts.clone(),
                    egui::TextStyle::Body.resolve(ui.style()),
                    ui.visuals().text_color(),
                )
            })
            .size()
            .x
            .min(bar.width() / 3.0)
        };
        if right_width > 0.0 {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_max(
                        egui::pos2(bar.right() - right_width, bar.top()),
                        bar.right_bottom(),
                    ))
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                |ui| {
                    ui.add(egui::Label::new(&texts).truncate());
                },
            );
        }
        // Middle: the notice — text in its kind's colour, its action, the
        // dismiss X — centred in the space the sides leave as one group. egui
        // centres an allocated rect, not a row of widgets, so the group's width
        // is measured from the galleys and the buttons' padding and the row is
        // padded to it.
        let middle_left = left_right + spacing;
        let middle_right = if right_width > 0.0 {
            bar.right() - right_width - spacing
        } else {
            bar.right()
        }
        .max(middle_left);
        // The scope's id is pinned: the right slot's scope exists only while an
        // activity is up, and a salted id would change the notice's widget ids
        // the frame one appears.
        ui.scope_builder(
            egui::UiBuilder::new()
                .scope_id(ui.make_persistent_id("notice"))
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(middle_left, bar.top()),
                    egui::pos2(middle_right, bar.bottom()),
                )),
            |ui| {
                if let Some(notice) = &self.notice {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.horizontal_centered(|ui| {
                            let color = crate::theme::notice_color(notice.kind, ui.visuals());
                            let spacing = ui.spacing().item_spacing.x;
                            let button = egui::TextStyle::Button.resolve(ui.style());
                            // The notice's text is the label family's
                            // semibold at the Body size: seen, not found.
                            let body = egui::TextStyle::Body.resolve(ui.style());
                            let text_font = egui::FontId::new(
                                body.size,
                                egui::FontFamily::Name("label".into()),
                            );
                            let galley_width =
                                |ui: &mut egui::Ui, text: &str, font: &egui::FontId| {
                                    ui.fonts_mut(|fonts| {
                                        fonts.layout_no_wrap(text.to_owned(), font.clone(), color)
                                    })
                                    .size()
                                    .x
                                };
                            let padding = 2.0 * ui.spacing().button_padding.x;
                            let dismiss_width =
                                galley_width(ui, crate::icons::X, &button) + padding;
                            let action_width = notice.action.as_ref().map_or(0.0, |action| {
                                galley_width(ui, &action.label, &button) + padding
                            });
                            let gaps = if notice.action.is_some() {
                                2.0 * spacing
                            } else {
                                spacing
                            };
                            let text_width = galley_width(ui, &notice.text, &text_font)
                                .min(ui.available_width() - dismiss_width - action_width - gaps)
                                .max(0.0);
                            let group = text_width + action_width + dismiss_width + gaps;
                            ui.add_space(((ui.available_width() - group) / 2.0).max(0.0));
                            ui.add_sized(
                                [text_width, ui.spacing().interact_size.y],
                                egui::Label::new(
                                    egui::RichText::new(&notice.text)
                                        .color(color)
                                        .font(text_font.clone()),
                                )
                                .truncate(),
                            );
                            if let Some(action) = &notice.action
                                && ui.add(egui::Button::new(&action.label)).clicked()
                            {
                                dismissed = true;
                                effect = Some(action.effect.clone());
                            }
                            let x = ui.add(crate::widgets::frameless(egui::Button::new(
                                crate::icons::X,
                            )));
                            x.widget_info(|| {
                                egui::WidgetInfo::labeled(egui::Role::Button, true, "Dismiss")
                            });
                            if x.on_hover_text("Dismiss").clicked() {
                                dismissed = true;
                            }
                        });
                    });
                }
            },
        );
        // A left-slot effect (the update entry's Details) is not the
        // notice's: it changes nothing here, and the notice stays.
        if dismissed {
            self.dismiss();
        }
        effect
    }

    /// The left slot: the version, always, then the warning of an open save
    /// whose PES version is not an official one, then the Reset window button while
    /// the window sits off the main class's fitted design size, then one
    /// icon-and-text entry per held condition, each carrying its tooltip and at
    /// most one action: a `link` condition's text in the link blue, clickable
    /// with the pointing-hand cursor as its action's button is, both returning
    /// the action's effect. A condition without an action draws text only.
    /// Returns the content's right edge (the middle slot's left bound) and a
    /// clicked condition action's effect, if any.
    fn left_slot(
        &mut self,
        ui: &mut egui::Ui,
        save_version: Option<PesVersion>,
        monitor_of: impl FnOnce(&egui::ViewportInfo, f32) -> Option<window_size::FitMonitor>,
    ) -> (f32, Option<ActionEffect>) {
        let (viewport, screen_rect) =
            ui.input(|input| (input.viewport().clone(), input.raw.screen_rect));
        let zoom = ui.ctx().zoom_factor();
        let mut effect = None;
        let right = ui
            .horizontal_centered(|ui| {
                ui.label(
                    egui::RichText::new(crate::shell::version_label())
                        .small()
                        .weak(),
                );
                if let Some(version) = save_version
                    && !OFFICIAL_VERSIONS.contains(&version)
                {
                    let [first, second, last] = OFFICIAL_VERSIONS.map(PesVersion::year);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "(PES{} not officially supported)",
                                version.number()
                            ))
                            .small()
                            .color(ui.visuals().warn_fg_color),
                        )
                        .selectable(false),
                    )
                    .on_hover_text(format!(
                        "Officially supported: PES {first}, {second} and {last}. With any other \
                         version, some things may not work as they should."
                    ));
                }
                let window = (
                    viewport.maximized == Some(true),
                    screen_rect.map(|rect| rect.size()),
                );
                // A window other than the one a Reset was tried at forgets the try:
                // maximized again after a Reset it followed, it draws the button again.
                if self.reset_tried != Some(window) {
                    self.reset_tried = None;
                }
                if self.reset_tried.is_none()
                    && window_size::off_design_size(
                        &viewport,
                        screen_rect,
                        zoom,
                        window_size::DEFAULT_SIZE,
                    )
                {
                    let reset = ui
                        .add(crate::widgets::frameless(egui::Button::new(
                            egui::RichText::new("Reset window").small().weak(),
                        )))
                        .on_hover_text("Back to the default window size, centred on its monitor")
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if reset.clicked() {
                        self.reset_tried = Some(window);
                        window_size::reset(ui.ctx(), &viewport, monitor_of(&viewport, zoom));
                    }
                }
                for condition in &self.conditions {
                    let action = condition.action();
                    // The labels are not selectable: a selectable label senses click+drag and
                    // would shadow the entry's own `hovered`, keeping the tooltip shut.
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(condition.icon()).selectable(false));
                        let text = egui::RichText::new(condition.text());
                        let response = match action {
                            Some(_) => ui
                                .add(
                                    egui::Label::new(text.color(ui.visuals().hyperlink_color))
                                        .truncate()
                                        // The elided label's own "full text" tooltip
                                        // would mask the entry's, which explains the
                                        // condition.
                                        .show_tooltip_when_elided(false)
                                        .selectable(false)
                                        .sense(egui::Sense::click()),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand),
                            None => ui.add(
                                egui::Label::new(text)
                                    .truncate()
                                    .show_tooltip_when_elided(false)
                                    .selectable(false),
                            ),
                        };
                        if response.clicked() {
                            effect = action.as_ref().map(|action| action.effect.clone());
                        }
                        if let Some(action) = &action
                            && ui.button(&action.label).clicked()
                        {
                            effect = Some(action.effect.clone());
                        }
                    })
                    .response
                    .on_hover_text(condition.tooltip());
                }
                ui.min_rect().right()
            })
            .inner;
        (right, effect)
    }
}

#[cfg(test)]
mod tests;

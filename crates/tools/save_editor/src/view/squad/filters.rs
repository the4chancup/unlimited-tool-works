//! The Squad screen's Show row (the draft's `squadFilters`): a row of
//! boxes over the table's right end — `Show` in the weak colour, a
//! checkbox per column group in the Stats screen's order, the `All`
//! and `None` buttons, a vertical line, the weak `Cards` label and its
//! `All` `Owned` `Short` toggle. What it shows is the `squad_groups`
//! and `squad_cards` settings, which `Tool::view` syncs.

use studio_core::widgets::checkbox;

use crate::settings::default_squad_groups;
use crate::view::{SaveView, abilities, info_strip};

use super::columns::{CardsShown, Group};

/// The gap between the row's items (the draft's `.squad-filters` 10px).
const GAP: f32 = 10.0;

/// The row's draw, its right end at `ui`'s; returns its rect. Its items
/// are drawn left to right, since the keyboard visits them in that order
/// (egui's right-to-left layout would turn it round), from where the
/// width the last frame measured puts the first one.
pub(super) fn show(ui: &mut egui::Ui, view: &mut SaveView) -> egui::Rect {
    // The aside group's box stands only under a ruleset that has one.
    let aside = view
        .rules
        .as_ref()
        .and_then(|active| abilities::shared_aside_cards(active.rules.ruleset()));
    let mut groups = vec![
        Group::General,
        Group::Main,
        Group::Positions,
        Group::Abilities,
        Group::Skills,
    ];
    if let Some((title, _)) = aside {
        groups.push(Group::Aside(title));
    }
    groups.push(Group::Com);
    let width_id = ui.make_persistent_id("save_editor squad show row width");
    let known = ui.ctx().data(|data| data.get_temp::<f32>(width_id));
    let mut separator_x = None;
    let row = ui
        .allocate_ui_with_layout(
            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let left = known.map_or(ui.cursor().min.x, |width| ui.max_rect().max.x - width);
                let inner = ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_max(
                            egui::pos2(left, ui.max_rect().min.y),
                            ui.max_rect().max,
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        ui.label(egui::RichText::new("Show").weak());
                        for &group in &groups {
                            let key = group.key();
                            let mut shown = view.squad_groups.iter().any(|shown| shown == key);
                            if checkbox(ui, &mut shown, group.title()).changed() {
                                set_group(&mut view.squad_groups, key, shown);
                            }
                        }
                        // Every group, the one this ruleset has no box for
                        // included: another ruleset's table shows it.
                        let all = ui.button("All").clicked();
                        // Drawn whether `All` was clicked or not: left out, it
                        // would shorten the row for that pass.
                        let none = ui.button("None").clicked();
                        if all || none {
                            for key in default_squad_groups() {
                                set_group(&mut view.squad_groups, &key, all);
                            }
                        }
                        // The draft's `.vsep`: a 1-point line in the
                        // frame's stroke, stretched to the row's height
                        // once laid out.
                        let (_, rect) =
                            ui.allocate_space(egui::vec2(1.0, ui.spacing().interact_size.y));
                        separator_x = Some(rect.center().x);
                        ui.label(egui::RichText::new("Cards").weak());
                        cards_toggle(ui, &mut view.squad_cards);
                    },
                );
                let used = inner.response.rect;
                // A new width (the first frame, another ruleset's box) draws the
                // frame again, so the row never shows in the wrong place.
                if known.is_none_or(|width| (width - used.width()).abs() > 0.5) {
                    ui.ctx()
                        .data_mut(|data| data.insert_temp(width_id, used.width()));
                    ui.ctx()
                        .request_discard("the Squad Show row's width changed");
                }
            },
        )
        .response
        .rect;
    if let Some(x) = separator_x {
        ui.painter().vline(
            x,
            row.min.y..=row.max.y,
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
    }
    row
}

/// The `Cards` `All` `Owned` `Short` toggle after the vertical line
/// (the draft's `#squad-cards`), its words as the Playable positions
/// grid's layout toggle sizes its own, the held one in the selection
/// colour: the choice changes what the table shows. `cards` is the
/// `squad_cards` setting's view field.
fn cards_toggle(ui: &mut egui::Ui, cards: &mut CardsShown) {
    info_strip::word_toggle(
        ui,
        CardsShown::CHOICES,
        CardsShown::label,
        cards,
        info_strip::HeldFill::Blue,
    );
}

/// `key`'s tick in the `squad_groups` list: pushed when ticked and not
/// there, taken out when unticked; keys this version does not know stay.
fn set_group(groups: &mut Vec<String>, key: &str, on: bool) {
    if on {
        if !groups.iter().any(|shown| shown == key) {
            groups.push(key.to_owned());
        }
    } else {
        groups.retain(|shown| shown != key);
    }
}

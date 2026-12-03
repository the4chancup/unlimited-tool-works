//! The quick actions under the player list (the draft's `.qacol`s): the
//! Select all similar players button heading the grid, then two
//! columns — the medal tiers' "Make <tier>" buttons left in the
//! ruleset's order, the other tiers' right then the Set stats cell (the
//! Player menu's Set all stats in one click, 40 to 99). A Make button
//! runs `Session::apply_tier`, the Set stats cell `set_all_stats`, each
//! one undoable edit. They act on the selected
//! players, so a team row leaves them disabled with the reason on hover. A
//! failed `apply_tier` leaves the players as they were and shows the error
//! in the refusal dialog.

use studio_core::widgets::{
    add_enabled_ui, number_arrows, number_box, number_wheel_steps, step_number,
};

use crate::session::Session;
use crate::view::{
    NUMBER_BOX, Refusal, SaveView, group_on, member_ids, multi_aatf, selected_player, similar,
    surrender_focus,
};

/// The disabled controls' tooltip on a team selection.
const TEAM_TIP: &str = "These buttons act on a player: pick a player row";

/// A quick action cell's height, the draft's 20: the theme's
/// controls are 18 (`interact_size`), the quick actions keep their own.
const QUICK_ACTION_HEIGHT: f32 = 20.0;

/// The medal tiers' ids (the draft's `MEDAL_MARK`), which the left column
/// holds in the ruleset's order.
fn is_medal(id: &str) -> bool {
    matches!(id, "gold" | "silver" | "bronze")
}

/// The Select all similar players button's row, then the columns under
/// the list; the columns' controls disabled while the selection names
/// no rostered player (a team row).
pub(crate) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    // The Select all similar players button heads the grid, the draft's
    // `.wide` row (its `similarButton`), as wide as the two columns.
    similar_button(ui, view);
    // The columns' contents: the medal tiers left in the ruleset's order,
    // the others right then the Set stats cell (the draft's `.qacol`s).
    // The tiers are borrowed off `view.rules`; `session` and `refusal`
    // come off their own fields so the clicks can write while it lives.
    let SaveView {
        session,
        rules,
        refusal,
        set_stats: stat_value,
        members,
        ..
    } = view;
    let rules: &aatf::Rules = &rules
        .as_ref()
        .expect("`show` resolves the ruleset before the list draws")
        .rules;
    let (left, right): (Vec<&aatf::Tier>, Vec<&aatf::Tier>) = rules
        .ruleset()
        .tiers
        .iter()
        .partition(|tier| is_medal(&tier.id));
    // Each column is half the list's frame less the gap, egui's item
    // spacing (the draft's `1fr 1fr`), read from the panel's own width:
    // inside the columns a cell's `available_width` is the column's, not
    // the panel's.
    let cell = egui::vec2(
        (ui.available_width() - ui.spacing().item_spacing.x) / 2.0,
        QUICK_ACTION_HEIGHT,
    );
    ui.horizontal(|ui| {
        for (index, tiers) in [&left, &right].into_iter().enumerate() {
            ui.vertical(|ui| {
                // A ruleset with no medal tier leaves the left column
                // empty: it keeps its half all the same, so the right
                // column stays where it stands.
                ui.set_min_width(cell.x);
                for tier in tiers {
                    tier_button(ui, session, refusal, rules, tier, members, cell);
                }
                // Set stats ends the right column, under the other tiers.
                if index == 1 {
                    set_stats_cell(ui, session, stat_value, members, cell);
                }
            });
        }
    });
}

/// The Select all similar players button heading the grid (the draft's
/// `similarButton`): as wide as the two columns, a cell tall. Enabled on
/// a player row with no group on; a team row, a group or an empty save's
/// list leaves it disabled with the reason on hover. A click opens the
/// window on him.
fn similar_button(ui: &mut egui::Ui, view: &mut SaveView) {
    let player = selected_player(view);
    let enabled = player.is_some() && !group_on(view.selected, &view.group);
    let button = add_enabled_ui(ui, enabled, |ui| {
        ui.add_sized(
            [ui.available_width(), QUICK_ACTION_HEIGHT],
            egui::Button::new("Select all similar players"),
        )
    })
    .inner;
    let response = if enabled {
        button.on_hover_text("Select the players like this one, to edit their stats together")
    } else {
        button.on_disabled_hover_text("Select one player first")
    };
    if !response.clicked() {
        return;
    }
    surrender_focus(ui);
    if let Some((team_id, slot, _)) = player
        && let Some(session) = view.session.as_ref()
    {
        view.similar = Some(similar::Similar::open(session.file(), (team_id, slot)));
    }
}

/// One "Make <tier>" cell of a column: a
/// `Session::apply_tier` on the selected players as one undoable edit,
/// the tier's name on hover (also the elided label's name), a failed run
/// leaving them as they were with the error in `refusal`.
fn tier_button(
    ui: &mut egui::Ui,
    session: &mut Option<Session>,
    refusal: &mut Option<Refusal>,
    rules: &aatf::Rules,
    tier: &aatf::Tier,
    members: &[(u32, u8, u32)],
    size: egui::Vec2,
) {
    let enabled = !members.is_empty();
    let button = add_enabled_ui(ui, enabled, |ui| {
        ui.add_sized(
            size,
            egui::Button::new(format!("Make {}", tier.label)).truncate(),
        )
    })
    .inner;
    let response = if enabled {
        // The draft's `quickActions`: the members' count under a group,
        // "this player" alone.
        let whom = if members.len() > 1 {
            format!("the {}", multi_aatf::counted(members.len(), "player"))
        } else {
            "this player".to_owned()
        };
        button.on_hover_text(format!(
            "Give {whom} the {} tier's values from the AATF rules in use",
            tier.label
        ))
    } else {
        button.on_disabled_hover_text(TEAM_TIP)
    };
    if !response.clicked() {
        return;
    }
    surrender_focus(ui);
    let members: Vec<(u32, u8)> = members
        .iter()
        .map(|&(team_id, slot, _)| (team_id, slot))
        .collect();
    if let Some(session) = session.as_mut()
        && let Err(error) = session.apply_tier(rules, &members, &tier.id)
    {
        *refusal = Some(Refusal {
            title: "Cannot apply the tier",
            message: format!("{error:#}"),
        });
    }
}

/// The Set stats cell (the draft's `.row`): the button then its number
/// field sharing the cell, the field at `NUMBER_BOX` and the
/// button taking the rest of the cell (the draft's growing button).
fn set_stats_cell(
    ui: &mut egui::Ui,
    session: &mut Option<Session>,
    stat_value: &mut u8,
    members: &[(u32, u8, u32)],
    size: egui::Vec2,
) {
    let enabled = !members.is_empty();
    ui.allocate_ui(size, |ui| {
        ui.horizontal(|ui| {
            // The button elides past its room, the same rule as the Make
            // buttons.
            let button_width = (size.x - ui.spacing().item_spacing.x - NUMBER_BOX).max(0.0);
            let button = add_enabled_ui(ui, enabled, |ui| {
                ui.add_sized(
                    [button_width, size.y],
                    egui::Button::new("Set stats").truncate(),
                )
            })
            .inner;
            let response = if enabled {
                button.on_hover_text("Set every ability stat to the value next to this button")
            } else {
                button.on_disabled_hover_text(TEAM_TIP)
            };
            if response.clicked() {
                surrender_focus(ui);
                let players = member_ids(members);
                if let Some(session) = session.as_mut() {
                    session.set_all_stats(&players, *stat_value);
                }
            }
            // The field's `min_size` sets its width: a `DragValue`'s own
            // minimum would be the 40-point `interact_size`.
            let field = add_enabled_ui(ui, enabled, |ui| {
                number_arrows(ui, stat_value, 40..=99, |ui, value| {
                    ui.add(number_box(
                        egui::DragValue::new(value)
                            .range(40..=99)
                            .min_size(egui::vec2(NUMBER_BOX, size.y)),
                    ))
                })
            })
            .inner;
            step_number(stat_value, number_wheel_steps(ui, &field), 40..=99);
            if !enabled {
                field.on_disabled_hover_text(TEAM_TIP);
            }
        });
    });
}

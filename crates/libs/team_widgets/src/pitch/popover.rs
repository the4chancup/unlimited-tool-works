//! The slot popover, the draft's `slotPopover`: a marker click's per-slot
//! panel — the starter's name and roster number, the Position combo
//! beside Make GK and the X and Y fields.

use std::ops::RangeInclusive;

use pes_savefile::model::tactics::TeamTactics;
use studio_core::widgets::{
    add_enabled, add_enabled_ui, combo_item, number_arrows, number_box, number_wheel_steps,
    step_choice, step_number, wheel_steps, window_has_keys,
};

use super::{OutfieldRange, drop_rule, outfield_range, overalls_of, position_label};
use crate::names::{append_name, fill_plain};
use crate::tactics::{RosterRow, TacticsView, raw_name};

/// Closes the slot popover on a press anywhere but inside it. `pitch` runs
/// this before its markers: a click whose press and release come in one
/// frame, as a touchpad's tap can, would otherwise open the popover and
/// close it again.
pub(super) fn close_on_outside_press(ui: &egui::Ui, view: &mut TacticsView) {
    if view.popover.is_none() {
        return;
    }
    // Any button's press, as the draft's document `pointerdown` listener
    // takes it: one inside the popover — or inside a popup it opened, like
    // the Position combo's list — lands on a Foreground layer, everything
    // else is outside.
    let pressed_at = ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            egui::Event::PointerButton {
                pos, pressed: true, ..
            } => Some(*pos),
            _ => None,
        })
    });
    if pressed_at.is_some_and(|pos| {
        ui.ctx()
            .layer_id_at(pos)
            .is_none_or(|layer| layer.order < egui::Order::Foreground)
    }) {
        view.popover = None;
        // The popover's widgets are gone this frame — a keyboard gesture
        // inside it (a DragValue's typed edit) cannot end on its own, so
        // the outside press ends it here as the focused widget would have
        // under `SurrenderFocusOn::Presses` had it still been drawn. A
        // press on the focused widget itself is not elsewhere: it keeps
        // the keyboard.
        if let Some(focused) = ui.ctx().memory(|memory| memory.focused())
            && !pressed_at.is_some_and(|pos| {
                ui.ctx()
                    .read_response(focused)
                    .is_some_and(|response| response.interact_rect.contains(pos))
            })
        {
            ui.ctx()
                .memory_mut(|memory| memory.surrender_focus(focused));
        }
    }
}

/// The slot popover (the draft's `slotPopover`): its top-right corner on
/// the marker's bottom-left corner as the marker stood at the click
/// (`OpenSlot::at`, kept relative to `canvas` so it scrolls with the
/// pitch — it stays while the slot's X and Y move him, so the fields'
/// arrows stay under the pointer), and a press anywhere outside
/// it closes it, as Close does. Escape closes it too, unless it closes
/// the Position list or takes the keyboard from a number being typed,
/// which keeps what it had written. The starter's name and `player
/// <n>` head it (`(empty roster slot)` an empty roster slot), under it
/// the unlabeled Position combo of the positions his spot offers
/// (`drop_rule::spot_choices`, as the game's Select Position menu lists
/// them; his own first when the spot offers neither) with Make GK beside
/// it at its own width, the two filling the popover's width, and the X
/// and Y steppers (`stepper`) of the game's movable range — X 5 to 99,
/// Y 4 to 47 — and Close. The arrow keys step them too (`step_by_keys`).
/// A change of X or Y, typed or stepped, sets his position by the drop
/// rule at the new spot, as a release there does. Under a ruleset that
/// allows illegal formations (`illegal_formations`) the combo lists the
/// twelve outfield positions whatever his spot, the steppers span the
/// whole stored grid — X 0 to
/// 104, Y 0 to 48 — and an X or Y change keeps his
/// position. The keeper's slot shows a
/// disabled "GK", the two steppers disabled under "The goalkeeper's spot
/// is fixed" and Make GK disabled. Make GK exchanges the slot's
/// `starting_eleven` entry with the keeper slot's — the formation slots
/// stay — and closes the popover, as does Close; `pitch` also closes it
/// when the preset, the formation, the team or the open save changes.
pub(super) fn slot_popover(
    ui: &mut egui::Ui,
    canvas: egui::Rect,
    tactics: &mut TeamTactics,
    view: &mut TacticsView,
    roster: &[RosterRow<'_>],
    illegal_formations: bool,
) {
    let Some(open) = view.popover else {
        return;
    };
    let index = open.slot;
    let overalls = overalls_of(roster, tactics, index);
    let TeamTactics {
        presets,
        starting_eleven,
        ..
    } = tactics;
    let formation = &mut presets[open.preset.min(2)].formations[open.formation.min(2)];
    let slot = formation.players[index];
    let keeper = slot.position == 0;
    // What an Escape pressed this frame ends before the popover. The
    // Position list closes itself on it while the popover draws, so it is
    // asked for first. A number box has lost the keyboard as the frame
    // began, so the last frame's focus says whether one was typed in.
    let list_open = egui::Popup::is_any_open(ui.ctx());
    let mut was_typing = false;
    let range = outfield_range(illegal_formations);
    if !keeper && !list_open {
        let moving = &mut formation.players[index];
        step_by_keys(ui, &mut moving.x, &mut moving.y, &range);
    }
    // `pitch` has closed it unless `open.scope` is this widget's scope,
    // so the id is keyed to this pitch.
    let shown = egui::Popup::new(
        open.area_id(),
        ui.ctx().clone(),
        egui::PopupAnchor::Position(canvas.min + open.at),
        ui.layer_id(),
    )
    // The popover's top-right corner on the point (the draft's
    // `.tpopover` `translateX(-100%)`).
    .align(egui::RectAlign::outside(egui::Align2::LEFT_BOTTOM))
    // `close_on_outside_press` takes the presses.
    .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
    .show(|ui| {
        ui.horizontal(|ui| {
            // The name's colour codes, plain runs kept strong.
            let mut name = egui::text::LayoutJob::default();
            append_name(
                &mut name,
                raw_name(roster, starting_eleven[index]).unwrap_or("(empty roster slot)"),
                &egui::TextStyle::Body.resolve(ui.style()),
            );
            fill_plain(&mut name, ui.visuals().strong_text_color());
            ui.label(name);
            ui.weak(format!(
                "player {}",
                usize::from(starting_eleven[index]) + 1
            ));
        });
        // The draft's `.pos-row`: no label — the combo's abbreviations
        // say what it holds ("Position" is its hover and its accessible
        // name, as the draft's `title`) — it takes the row's width less
        // Make GK's, which keeps its own, the two spanning the popover.
        let goal = formation.players.iter().position(|slot| slot.position == 0);
        egui::Sides::new().shrink_left().show(
            ui,
            |ui| {
                // `available_width` here is the row less Make GK's
                // width and the gap — the popover's content width,
                // which its other rows set. It is unbounded on the
                // popover's sizing pass, so the combo takes 0 then and
                // the row stays its narrowest (the draft's
                // `.pos-row select { width: 0 }`).
                let width = if ui.is_sizing_pass() {
                    0.0
                } else {
                    ui.available_width()
                };
                if keeper {
                    add_enabled_ui(ui, false, |ui| {
                        egui::ComboBox::from_id_salt("slot position")
                            .width(width)
                            .selected_text("GK")
                            .show_ui(ui, |_ui| {})
                            .response
                            // Never shown, but it names the box for a
                            // screen reader, as the disabled hover does not.
                            .on_hover_text("Position")
                            .on_disabled_hover_text("Position");
                    });
                } else {
                    let choices: Vec<u8> = if illegal_formations {
                        // Every outfield position, CB (1) to CF (12).
                        (1..=12).collect()
                    } else {
                        let offered = drop_rule::spot_choices(formation, index, slot.x, slot.y);
                        let own = (!offered.contains(&slot.position)).then_some(slot.position);
                        own.into_iter().chain(offered).collect()
                    };
                    let mut position = slot.position;
                    let combo = egui::ComboBox::from_id_salt("slot position")
                        .width(width)
                        .selected_text(position_label(slot.position))
                        .show_ui(ui, |ui| {
                            for &value in &choices {
                                combo_item(ui, &mut position, value, position_label(value));
                            }
                        })
                        .response
                        .on_hover_text("Position");
                    if let Some(next) = step_choice(choices, &position, wheel_steps(ui, &combo)) {
                        position = next;
                    }
                    if position != slot.position {
                        formation.players[index].position = position;
                    }
                }
            },
            |ui| {
                if add_enabled(ui, !keeper, egui::Button::new("Make GK"))
                    .on_hover_text("Swaps him into goal; the keeper takes his slot")
                    .on_disabled_hover_text("He is the goalkeeper already")
                    .clicked()
                {
                    if let Some(goal) = goal
                        && goal != index
                    {
                        starting_eleven.swap(index, goal);
                    }
                    view.popover = None;
                }
            },
        );
        ui.horizontal(|ui| {
            // A step needs no `mark_changed`: the move below compares the
            // spot with the slot's.
            ui.label("X");
            let x = stepper(
                ui,
                &mut formation.players[index].x,
                *range.x.start(),
                *range.x.end(),
                !keeper,
            );
            ui.label("Y");
            let y = stepper(
                ui,
                &mut formation.players[index].y,
                *range.y.start(),
                *range.y.end(),
                !keeper,
            );
            if ui.button("Close").clicked() {
                view.popover = None;
            }
            was_typing = ui.memory(|memory| {
                memory.had_focus_last_frame(x.id) || memory.had_focus_last_frame(y.id)
            });
        });
        // A Y typed into another band changes his position with it.
        let moved = formation.players[index];
        if !illegal_formations && (moved.x, moved.y) != (slot.x, slot.y) {
            formation.players[index].position =
                drop_rule::dropped_position(formation, index, moved.x, moved.y, overalls);
        }
    });
    let ends_inside = list_open || was_typing;
    if !ends_inside && shown.is_some_and(|shown| shown.response.should_close()) {
        view.popover = None;
    }
}

/// Moves the spot `x`, `y` one step in `range` for each press of an arrow
/// key, the way the arrow points on the pitch: Right raises X, and Up,
/// towards the opponents' goal, raises Y. The keys wait while a widget has
/// the keyboard, since a number being typed takes them itself, and while a
/// dialog or a floating window does. A key does nothing where the
/// stepper's button for that way is disabled.
fn step_by_keys(ui: &egui::Ui, x: &mut u8, y: &mut u8, range: &OutfieldRange) {
    if ui.memory(|memory| memory.focused().is_some() || memory.top_modal_layer().is_some())
        || window_has_keys(ui.ctx())
    {
        return;
    }
    let step = |value: &mut u8, back: egui::Key, forth: egui::Key, range: &RangeInclusive<u8>| {
        let steps = ui.input_mut(|input| {
            let mut presses = |key| {
                i32::try_from(input.count_and_consume_key(egui::Modifiers::NONE, key))
                    .expect("a frame's key presses fit an i32")
            };
            presses(forth) - presses(back)
        });
        let room = if steps < 0 {
            *value > *range.start()
        } else {
            *value < *range.end()
        };
        if room {
            step_number(value, steps, range.clone());
        }
    };
    step(x, egui::Key::ArrowLeft, egui::Key::ArrowRight, &range.x);
    step(y, egui::Key::ArrowDown, egui::Key::ArrowUp, &range.y);
}

/// The hover of the keeper's X and Y fields and their arrows.
const SPOT_FIXED: &str = "The goalkeeper's spot is fixed";

/// A stepper over `value` in `min..=max` (the draft's `.spin`): `⏴`, the
/// number and `⏵` joined into one box as wide as the number box alone
/// was, so the popover is no wider. An arrow's click steps the value by
/// one, clamped into the range, so a stored value past either end steps
/// back to it; each arrow is disabled at its end of the range. The
/// number keeps the wheel's step and does not clamp a stored value on
/// draw. `enabled` false (the keeper's spot) disables all three under
/// `SPOT_FIXED`. Answers the number's response.
fn stepper(ui: &mut egui::Ui, value: &mut u8, min: u8, max: u8, enabled: bool) -> egui::Response {
    // The draft's widths, 52 points in all: `104` fits the number's 28.
    // An arrow's cell is 12, but the glyph's advance at the button font is
    // 12.5, which widens the button by half a point, its glyph centred:
    // within the one pixel a match allows.
    const ARROW_WIDTH: f32 = 12.0;
    const NUMBER_WIDTH: f32 = 28.0;
    let round = ui.visuals().widgets.inactive.corner_radius;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // The padding would widen an arrow past its 12 points, and the
        // number past its 28 with `104`.
        ui.spacing_mut().button_padding.x = 0.0;
        let arrow = |ui: &mut egui::Ui, glyph: &str, corner_radius, can_step: bool| {
            let response = cell(ui, ARROW_WIDTH, |ui| {
                add_enabled(
                    ui,
                    enabled && can_step,
                    // Clicks only, as a system spinner's arrows: Tab goes
                    // from X to Y, and the focused number steps with the
                    // arrow keys.
                    egui::Button::new(glyph)
                        .corner_radius(corner_radius)
                        .sense(egui::Sense::CLICK),
                )
            });
            // An arrow disabled at its end of the range is no fixed spot.
            if enabled {
                response
            } else {
                response.on_disabled_hover_text(SPOT_FIXED)
            }
        };
        let left = egui::CornerRadius {
            ne: 0,
            se: 0,
            ..round
        };
        if arrow(ui, "⏴", left, *value > min).clicked() {
            step_number(value, -1, min..=max);
        }
        let number = cell(ui, NUMBER_WIDTH, |ui| {
            // Square, so the arrows join it into one box.
            let widgets = &mut ui.visuals_mut().widgets;
            for visuals in [
                &mut widgets.noninteractive,
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                visuals.corner_radius = egui::CornerRadius::ZERO;
            }
            let size = ui.available_size();
            number_arrows(ui, value, min..=max, |ui, value| {
                add_enabled(
                    ui,
                    enabled,
                    number_box(
                        egui::DragValue::new(value)
                            .range(min..=max)
                            .clamp_existing_to_range(false)
                            .min_size(size),
                    ),
                )
                .on_disabled_hover_text(SPOT_FIXED)
            })
        });
        // `clamp_existing_to_range(false)` keeps a stored value outside
        // the range drawn as stored, so the clamp is on a change, never
        // on draw: the keyboard step and the AccessKit requests are the
        // edits `range` does not clamp itself.
        if number.changed() {
            *value = (*value).clamp(min, max);
        }
        step_number(value, number_wheel_steps(ui, &number), min..=max);
        let right = egui::CornerRadius {
            nw: 0,
            sw: 0,
            ..round
        };
        if arrow(ui, "⏵", right, *value < max).clicked() {
            step_number(value, 1, min..=max);
        }
        number
    })
    .inner
}

/// `add` in a cell `width` points wide and a widget's row high, its widget
/// filling the cell with its content centred.
fn cell<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        add,
    )
    .inner
}

#[cfg(test)]
mod tests {
    use egui::accesskit::{self, Role};
    use pes_savefile::model::formation_rule::{MOVABLE_X, MOVABLE_Y};
    use pes_savefile::model::tactics::FormationSlot;
    use pes_version::PesVersion;

    use super::*;
    use crate::pitch::tests::{marker_point, party_hard};
    use crate::test_support::{
        Headless, centre, control_right_of, controls_right_of, entry, fixture_rows,
        fixture_tactics, pointer_at, roster_rows,
    };

    // The draft's `slotPopover`: a click opens the player's slot details —
    // name and roster number, the outfield Position combo, Make GK, the X
    // and Y fields and Close — and Make GK exchanges his `starting_eleven`
    // entry with the keeper slot's, the formation slots untouched, closing
    // the popover.
    #[test]
    fn a_click_opens_the_popover_and_make_gk_exchanges_the_starters() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let formation = tactics.presets[0].formations[0].clone();
        let keeper = formation
            .players
            .iter()
            .position(|slot| slot.position == 0)
            .expect("the fixture has a keeper slot");
        let index = 4;
        assert_ne!(index, keeper, "premise: not the keeper's slot");
        // A non-identity eleven: an arm writing the two indices into the
        // eleven would look the same as an exchange on the fixture's
        // [0, 1, 2, ...].
        tactics.starting_eleven.swap(index, 9);
        tactics.starting_eleven.swap(keeper, 7);
        assert_ne!(
            tactics.starting_eleven[index], index as u8,
            "premise: his slot and index differ"
        );
        assert_ne!(
            tactics.starting_eleven[keeper], keeper as u8,
            "premise: the keeper's slot and index differ"
        );
        let before = tactics.clone();

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let at = marker_point(&nodes, &formation.players, index);
        let (_, changed) =
            window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
        assert!(!changed, "opening the popover writes no record");
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        assert_eq!(
            view.popover.map(|open| open.slot),
            Some(index),
            "the popover is the clicked slot's"
        );
        entry(&nodes, Role::Button, "Make GK");
        entry(&nodes, Role::Button, "Close");
        assert_eq!(
            entry(&nodes, Role::ComboBox, "Position").value(),
            Some(position_label(formation.players[index].position)),
            "the position combo"
        );

        let make_gk = entry(&nodes, Role::Button, "Make GK");
        let (_, changed) = window.click_pitch(
            centre(make_gk),
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        assert!(changed, "Make GK is an edit");
        assert_eq!(
            tactics.starting_eleven[index], before.starting_eleven[keeper],
            "he takes the goal"
        );
        assert_eq!(
            tactics.starting_eleven[keeper], before.starting_eleven[index],
            "the keeper takes his slot"
        );
        assert_eq!(tactics.presets, before.presets, "the formation slots stay");
        let mut expect = before;
        expect.starting_eleven.swap(index, keeper);
        assert_eq!(tactics, expect, "the two entries exchanged, nothing else");
        assert_eq!(view.popover, None, "and the popover closes");
    }

    // A touchpad's tap can press and release in one frame: the popover opens,
    // and a tap on another marker moves it there.
    #[test]
    fn a_click_in_one_frame_opens_the_popover() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let players = tactics.presets[0].formations[0].players;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        for index in [4, 9] {
            let at = marker_point(&nodes, &players, index);
            let tap = [pointer_at(at, true), pointer_at(at, false)].concat();
            window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, tap);
            assert_eq!(view.popover.map(|open| open.slot), Some(index));
        }
    }

    // The popover's fields write the stored slot: X typed to 55 lands on
    // the slot's x (0 to 104), leaving y alone.
    #[test]
    fn an_x_typed_in_the_popover_writes_x() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        let formation = tactics.presets[0].formations[0].clone();
        assert_ne!(formation.players[index].x, 55, "premise: a real change");
        let y = formation.players[index].y;

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let at = marker_point(&nodes, &formation.players, index);
        window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
        window.type_in_spin_field(
            "X",
            "55",
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        let slot = tactics.presets[0].formations[0].players[index];
        assert_eq!(slot.x, 55, "the typed x is written");
        assert_eq!(slot.y, y, "y stays");
    }

    // A stored coordinate outside the range (110 past the movable
    // range's end, 200 past the grid itself — a hand-edited or corrupt
    // save) shows as stored in the popover's fields and is not rewritten
    // by drawing them: the frame reports no change and x stays as stored.
    // SE-GUI-42
    #[test]
    fn an_out_of_range_stored_spot_is_not_clamped_on_draw() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let index = 4;
        tactics.presets[0].formations[0].players[index].x = 110;
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let at = marker_point(&nodes, &tactics.presets[0].formations[0].players, index);
        let (_, changed) =
            window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
        assert!(!changed, "opening the popover writes nothing");
        for stored in [110u8, 200] {
            tactics.presets[0].formations[0].players[index].x = stored;
            let (nodes, changed) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            assert!(!changed, "stored {stored}: the frame reports no change");
            assert_eq!(
                tactics.presets[0].formations[0].players[index].x, stored,
                "the stored x stays"
            );
            let field = controls_right_of(&nodes, "X", Role::SpinButton)
                .into_iter()
                .next()
                .expect("the X field");
            assert_eq!(
                field.numeric_value(),
                Some(f64::from(stored)),
                "the field shows the stored {stored}"
            );
        }
        let (_, changed) =
            window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        assert!(!changed, "and an idle frame keeps it");
        assert_eq!(tactics.presets[0].formations[0].players[index].x, 200);
    }

    // The keeper's popover ("The goalkeeper's slot is fixed"): Position a
    // disabled "GK", X and Y disabled under "The goalkeeper's spot is
    // fixed", Make GK disabled.
    #[test]
    fn the_keepers_popover_locks_the_spot() {
        let mut window = Headless::sized(600.0, 450.0);
        window
            .ctx
            .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let keeper = tactics.presets[0].formations[0]
            .players
            .iter()
            .position(|slot| slot.position == 0)
            .expect("the fixture has a keeper slot");

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let at = marker_point(&nodes, &tactics.presets[0].formations[0].players, keeper);
        window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let position = entry(&nodes, Role::ComboBox, "Position");
        assert!(position.is_disabled(), "the keeper's position is fixed");
        assert_eq!(position.value(), Some("GK"), "and shows GK");
        for label in ["X", "Y"] {
            let field = controls_right_of(&nodes, label, Role::SpinButton)
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("no {label} field"));
            assert!(field.is_disabled(), "the keeper's {label} is disabled");
            assert_eq!(
                window.pitch_tooltip(
                    centre(field),
                    "goalkeeper",
                    PesVersion::Pes21,
                    &mut tactics,
                    &mut view,
                    &roster,
                ),
                Some("The goalkeeper's spot is fixed".to_owned()),
                "the {label} field's hover"
            );
        }
        let make_gk = entry(&nodes, Role::Button, "Make GK");
        assert!(make_gk.is_disabled(), "the keeper's Make GK is disabled");
        assert_eq!(
            window.pitch_tooltip(
                centre(make_gk),
                "goalkeeper",
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
            ),
            Some("He is the goalkeeper already".to_owned()),
            "the button's hover says why"
        );
    }

    // The draft's `.pos-row`: no "Position" label — the combo's
    // abbreviations say what it holds — it takes the row's width less
    // Make GK's, which keeps its own, the two spanning the popover the
    // other rows size. The keeper's disabled "GK" combo lays out the
    // same.
    #[test]
    fn the_position_row_spans_the_popover() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let formation = tactics.presets[0].formations[0].clone();
        let keeper = formation
            .players
            .iter()
            .position(|slot| slot.position == 0)
            .expect("the fixture has a keeper slot");
        // A bare Make GK's own width in this window's style.
        let (bare, _) = window.frame(vec![], |ui| {
            ui.add(egui::Button::new("Make GK"));
        });
        let own = entry(&bare, Role::Button, "Make GK")
            .bounds()
            .expect("the bare button's bounds");
        let own_width = own.x1 - own.x0;
        let spacing = f64::from(window.ctx.global_style().spacing.item_spacing.x);

        for index in [4, keeper] {
            view.popover = None;
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let at = marker_point(&nodes, &formation.players, index);
            window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            assert!(
                nodes
                    .iter()
                    .all(|node| { node.role() != Role::Label || node.value() != Some("Position") }),
                "slot {index}: no \"Position\" label"
            );
            let popover = view
                .popover
                .and_then(|open| window.ctx.memory(|memory| memory.area_rect(open.area_id())))
                .expect("the popover is open");
            // The header's name label: the popover's top-left label.
            let name_left = nodes
                .iter()
                .filter(|node| node.role() == Role::Label)
                .filter_map(|node| node.bounds())
                .filter(|bounds| {
                    popover.contains(egui::pos2(
                        ((bounds.x0 + bounds.x1) / 2.0) as f32,
                        ((bounds.y0 + bounds.y1) / 2.0) as f32,
                    ))
                })
                .map(|bounds| (bounds.y0, bounds.x0))
                .min_by(|a, b| a.partial_cmp(b).expect("ordered bounds"))
                .expect("the header's name label")
                .1;
            let combo = entry(&nodes, Role::ComboBox, "Position")
                .bounds()
                .expect("the combo's bounds");
            let make_gk = entry(&nodes, Role::Button, "Make GK")
                .bounds()
                .expect("Make GK's bounds");
            let close = entry(&nodes, Role::Button, "Close")
                .bounds()
                .expect("Close's bounds");
            assert!(
                (combo.x0 - name_left).abs() <= 0.5,
                "slot {index}: the combo at the row's left ({combo:?} vs {name_left})"
            );
            assert!(
                (make_gk.x1 - close.x1).abs() <= 0.5,
                "slot {index}: Make GK at the row's right ({make_gk:?} vs {close:?})"
            );
            assert!(
                (combo.x1 + spacing - make_gk.x0).abs() <= 0.5,
                "slot {index}: the combo fills to the gap ({combo:?} vs {make_gk:?})"
            );
            assert!(
                (make_gk.x1 - make_gk.x0 - own_width).abs() <= 0.5,
                "slot {index}: Make GK keeps its own width ({} vs {own_width})",
                make_gk.x1 - make_gk.x0
            );
        }
    }

    // The popover follows the slot's shown formation: a formation change
    // closes it.
    #[test]
    fn the_popover_closes_when_the_formation_changes() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        // Fluid formation on, so the preset's In-possession can be shown.
        tactics.presets[0].style.fluid = Some(true);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let at = marker_point(&nodes, &tactics.presets[0].formations[0].players, index);
        window.click_pitch(at, PesVersion::Pes21, &mut tactics, &mut view, &roster);
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        entry(&nodes, Role::Button, "Close");

        // A formation switch on the bar (as `view.preset = 1` is a preset
        // switch in `a_preset_switch_closes_the_popover`).
        view.formation = 1;
        window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        assert_eq!(view.formation, 1, "in-possession is on screen");
        assert_eq!(view.popover, None, "and the popover closed");
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        assert!(
            nodes.iter().all(|node| node.label() != Some("Close")),
            "no popover is drawn"
        );
    }

    /// The stepper's two arrows right of `label` (`"X"` or `"Y"`): `⏴`,
    /// then `⏵`. A marker under the popover can share the row, so the
    /// other buttons are left out.
    fn arrows<'a>(nodes: &'a [accesskit::Node], label: &str) -> [&'a accesskit::Node; 2] {
        let found: Vec<&accesskit::Node> = controls_right_of(nodes, label, Role::Button)
            .into_iter()
            .filter(|node| matches!(node.label(), Some("⏴" | "⏵")))
            .collect();
        match found.as_slice() {
            [down, up, ..] if down.label() == Some("⏴") && up.label() == Some("⏵") => {
                [down, up]
            }
            found => panic!(
                "no ⏴ ⏵ right of {label:?}: {:?}",
                found.iter().map(|node| node.label()).collect::<Vec<_>>()
            ),
        }
    }

    /// Opens the popover of slot `index` of preset 1's Kick-off with a
    /// click on his marker.
    fn open(
        window: &mut Headless,
        tactics: &mut TeamTactics,
        view: &mut TacticsView,
        roster: &[RosterRow<'_>],
        index: usize,
    ) {
        let players = tactics.presets[0].formations[0].players;
        let (nodes, _) = window.pitch(PesVersion::Pes21, tactics, view, roster, vec![]);
        let at = marker_point(&nodes, &players, index);
        window.click_pitch(at, PesVersion::Pes21, tactics, view, roster);
    }

    /// A click on the open popover's arrow `arrow` (0 for `⏴`, 1 for `⏵`)
    /// right of `label`; answers whether the click's frame changed the
    /// record.
    fn click_arrow(
        window: &mut Headless,
        label: &str,
        arrow: usize,
        tactics: &mut TeamTactics,
        view: &mut TacticsView,
        roster: &[RosterRow<'_>],
    ) -> bool {
        let (nodes, _) = window.pitch(PesVersion::Pes21, tactics, view, roster, vec![]);
        let at = centre(arrows(&nodes, label)[arrow]);
        window
            .click_pitch(at, PesVersion::Pes21, tactics, view, roster)
            .1
    }

    /// A press of `key` alone.
    fn press(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
            repeat: false,
        }
    }

    /// An Escape pressed over the pitch.
    fn escape(
        window: &mut Headless,
        tactics: &mut TeamTactics,
        view: &mut TacticsView,
        roster: &[RosterRow<'_>],
    ) {
        let press = press(egui::Key::Escape);
        window.pitch(PesVersion::Pes21, tactics, view, roster, vec![press]);
    }

    // With his popover open, each arrow key moves him one step the way it
    // points on the pitch, and nothing else changes.
    #[test]
    fn the_arrow_keys_move_him_the_way_they_point() {
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);
        let before = tactics.clone();
        let slot = before.presets[0].formations[0].players[index];
        for (key, x, y) in [
            (egui::Key::ArrowRight, slot.x + 1, slot.y),
            (egui::Key::ArrowLeft, slot.x - 1, slot.y),
            (egui::Key::ArrowUp, slot.x, slot.y + 1),
            (egui::Key::ArrowDown, slot.x, slot.y - 1),
        ] {
            tactics = before.clone();
            let (_, changed) = window.pitch(
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
                vec![press(key)],
            );
            let mut expect = before.clone();
            expect.presets[0].formations[0].players[index] = FormationSlot { x, y, ..slot };
            assert_eq!(tactics, expect, "{key:?} moves him one step, alone");
            assert!(changed, "{key:?} is an edit");
            assert!(view.popover.is_some(), "{key:?}: his popover stays open");
        }
    }

    // Each press is a step, the repeats of a held key among them, which come
    // several in one frame when frames are slow. A release is none, and
    // neither is an arrow pressed with Ctrl.
    #[test]
    fn each_press_of_an_arrow_is_a_step_and_nothing_else_is() {
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);
        let mut expected = tactics.clone();
        expected.presets[0].formations[0].players[index].x += 2;
        let events = [
            (true, false, egui::Modifiers::NONE),
            (true, true, egui::Modifiers::NONE),
            (false, false, egui::Modifiers::NONE),
            (true, false, egui::Modifiers::CTRL),
        ]
        .map(|(pressed, repeat, modifiers)| egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: None,
            pressed,
            repeat,
            modifiers,
        });
        window.pitch(
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            events.to_vec(),
        );
        assert_eq!(tactics, expected);
    }

    // A key does what the stepper's button for that way does: nothing at
    // the range's end or past it, back to the end from past it, and
    // nothing for the keeper.
    #[test]
    fn the_arrow_keys_keep_to_the_steppers_range() {
        use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let keeper = tactics.presets[0].formations[0]
            .players
            .iter()
            .position(|slot| slot.position == 0)
            .expect("the fixture has a keeper slot");
        for (index, illegal_formations, stored, key, landed) in [
            (4, false, (99, 47), ArrowRight, (99, 47)),
            (4, false, (99, 47), ArrowUp, (99, 47)),
            (4, false, (5, 4), ArrowLeft, (5, 4)),
            (4, false, (5, 4), ArrowDown, (5, 4)),
            (4, false, (110, 20), ArrowRight, (110, 20)),
            (4, false, (110, 20), ArrowLeft, (99, 20)),
            (4, false, (50, 2), ArrowDown, (50, 2)),
            (4, false, (50, 2), ArrowUp, (50, 4)),
            (4, true, (99, 4), ArrowRight, (100, 4)),
            (4, true, (99, 4), ArrowDown, (99, 3)),
            (keeper, false, (50, 20), ArrowRight, (50, 20)),
            (keeper, false, (50, 20), ArrowUp, (50, 20)),
        ] {
            let mut window = Headless::sized(600.0, 450.0);
            window.illegal_formations = illegal_formations;
            let mut view = TacticsView::default();
            open(&mut window, &mut tactics, &mut view, &roster, index);
            let slot = &mut tactics.presets[0].formations[0].players[index];
            (slot.x, slot.y) = stored;
            let (_, changed) = window.pitch(
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
                vec![press(key)],
            );
            let slot = tactics.presets[0].formations[0].players[index];
            assert_eq!(
                (slot.x, slot.y),
                landed,
                "slot {index} at {stored:?} on {key:?}"
            );
            assert_eq!(changed, stored != landed, "slot {index} on {key:?}");
        }
    }

    // A step by key applies the drop rule: PARTY HARD, an LMF at (20, 34),
    // is an LWF one Up later.
    #[test]
    fn an_arrow_key_into_the_forwards_band_makes_party_hard_an_lwf() {
        let rows = fixture_rows(PesVersion::Pes21);
        let mut roster = roster_rows(&rows);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        party_hard(&mut tactics, &mut roster);
        let mut window = Headless::sized(600.0, 450.0);
        let mut view = TacticsView::default();
        let index = 8;
        open(&mut window, &mut tactics, &mut view, &roster, index);
        tactics.presets[0].formations[0].players[index].y = 34;
        for (key, spot) in [
            (egui::Key::ArrowUp, ("LWF", 20, 35)),
            (egui::Key::ArrowDown, ("LMF", 20, 34)),
        ] {
            window.pitch(
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
                vec![press(key)],
            );
            let slot = tactics.presets[0].formations[0].players[index];
            assert_eq!(
                (position_label(slot.position), slot.x, slot.y),
                spot,
                "{key:?}"
            );
        }
    }

    // The arrow keys leave him alone with his popover closed, and while
    // something else has the keyboard: the Position list, a dialog, a
    // floating window such as Help. A number being typed takes them itself:
    // Up in the X box raises X, where it would raise Y without the box.
    #[test]
    fn the_arrow_keys_wait_while_something_else_has_the_keyboard() {
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        for (held, key, moved) in [
            ("nothing", egui::Key::ArrowRight, (1, 0)),
            ("his popover closed", egui::Key::ArrowRight, (0, 0)),
            ("the Position list", egui::Key::ArrowRight, (0, 0)),
            ("a number being typed", egui::Key::ArrowRight, (0, 0)),
            ("a number being typed", egui::Key::ArrowUp, (1, 0)),
            ("a dialog", egui::Key::ArrowRight, (0, 0)),
            ("a floating window", egui::Key::ArrowRight, (0, 0)),
        ] {
            let mut window = Headless::sized(600.0, 450.0);
            let mut tactics = fixture_tactics(PesVersion::Pes21);
            let mut view = TacticsView::default();
            open(&mut window, &mut tactics, &mut view, &roster, 4);
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let clicked = match held {
                "his popover closed" => Some(entry(&nodes, Role::Button, "Close")),
                "the Position list" => Some(entry(&nodes, Role::ComboBox, "Position")),
                "a number being typed" => Some(control_right_of(&nodes, "X", Role::SpinButton)),
                _ => None,
            };
            if let Some(widget) = clicked {
                window.click_pitch(
                    centre(widget),
                    PesVersion::Pes21,
                    &mut tactics,
                    &mut view,
                    &roster,
                );
            }
            let before = tactics.clone();
            // Drawn once without the key: what is in front is known from
            // the frame before.
            for events in [vec![], vec![press(key)]] {
                window.frame(events, |ui| {
                    crate::pitch::pitch(
                        ui,
                        "pitch",
                        PesVersion::Pes21,
                        &mut tactics,
                        &mut view,
                        &roster,
                        false,
                    );
                    if held == "a dialog" {
                        egui::Modal::new(egui::Id::unique("dialog"))
                            .show(ui.ctx(), |ui| ui.label("Reload the save?"));
                    }
                    if held == "a floating window" {
                        studio_core::widgets::show_window(
                            ui.ctx(),
                            egui::Window::new("Help"),
                            |ui| ui.label("Contents"),
                        );
                    }
                });
            }
            assert_eq!(
                view.popover.is_some(),
                held != "his popover closed",
                "premise: {held}"
            );
            let mut expected = before;
            let slot = &mut expected.presets[0].formations[0].players[4];
            (slot.x, slot.y) = (slot.x + moved.0, slot.y + moved.1);
            assert_eq!(tactics, expected, "{held}, {key:?}");
        }
    }

    // Escape closes the popover, as it closes every other popup. While
    // the Position list is open it closes that alone, and while a number
    // is being typed it takes the keyboard from it alone, the number
    // keeping what it had written as every number box does: the next one
    // closes the popover.
    #[test]
    fn escape_closes_the_popover_after_what_is_open_in_it() {
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        for (open_in_it, held) in [
            ("nothing", None),
            ("the Position list", Some((Role::ComboBox, "Position"))),
            ("a half typed X", Some((Role::SpinButton, "X"))),
            ("a half typed Y", Some((Role::SpinButton, "Y"))),
        ] {
            let mut window = Headless::sized(600.0, 450.0);
            let mut tactics = fixture_tactics(PesVersion::Pes21);
            let mut view = TacticsView::default();
            open(&mut window, &mut tactics, &mut view, &roster, 4);
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            if let Some((role, label)) = held {
                let widget = match role {
                    Role::ComboBox => entry(&nodes, role, label),
                    _ => control_right_of(&nodes, label, role),
                };
                window.click_pitch(
                    centre(widget),
                    PesVersion::Pes21,
                    &mut tactics,
                    &mut view,
                    &roster,
                );
                let typed = match role {
                    Role::ComboBox => vec![],
                    _ => vec![egui::Event::Text("7".to_owned())],
                };
                let before = tactics.clone();
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, typed);
                if role == Role::SpinButton {
                    assert_ne!(tactics, before, "{open_in_it}: written as it is typed");
                }
                let typed = tactics.clone();
                assert!(
                    egui::Popup::is_any_open(&window.ctx)
                        || window.ctx.memory(|memory| memory.focused()).is_some(),
                    "premise: {open_in_it} is open"
                );
                escape(&mut window, &mut tactics, &mut view, &roster);
                assert!(view.popover.is_some(), "{open_in_it}: the popover stays");
                assert!(
                    !egui::Popup::is_any_open(&window.ctx),
                    "{open_in_it}: the list is closed"
                );
                assert_eq!(
                    window.ctx.memory(|memory| memory.focused()),
                    None,
                    "{open_in_it}: no box holds the keyboard"
                );
                assert_eq!(tactics, typed, "{open_in_it}: the Escape writes nothing");
            }
            escape(&mut window, &mut tactics, &mut view, &roster);
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            assert_eq!(view.popover, None, "{open_in_it}: Escape closes it");
            assert!(
                nodes.iter().all(|node| node.label() != Some("Close")),
                "{open_in_it}: nothing is drawn"
            );
        }
    }

    // A click on X's `⏴` lowers the slot's x by one, a click on Y's `⏵`
    // raises its y by one, each click one edit; nothing else changes.
    #[test]
    fn the_arrows_step_x_down_and_y_up_by_one() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        let before = tactics.clone();
        let slot = before.presets[0].formations[0].players[index];
        assert!(slot.position != 0, "premise: not the keeper's slot");
        assert!(
            slot.x > *MOVABLE_X.start() && slot.y < *MOVABLE_Y.end(),
            "premise: room to step"
        );

        open(&mut window, &mut tactics, &mut view, &roster, index);
        assert!(
            click_arrow(&mut window, "X", 0, &mut tactics, &mut view, &roster),
            "the click on X's ⏴ is an edit"
        );
        let mut expect = before.clone();
        expect.presets[0].formations[0].players[index].x = slot.x - 1;
        assert_eq!(tactics, expect, "x down by one, alone");

        assert!(
            click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster),
            "the click on Y's ⏵ is an edit"
        );
        expect.presets[0].formations[0].players[index].y = slot.y + 1;
        assert_eq!(tactics, expect, "y up by one, alone");
        assert_eq!(
            view.popover.map(|open| open.slot),
            Some(index),
            "it stays open"
        );
    }

    // The arrows take clicks, never the keyboard's focus: with X's number
    // focused, Tab moves the keyboard straight to Y's number.
    #[test]
    fn tab_from_x_moves_the_keyboard_to_y_past_the_arrows() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        open(&mut window, &mut tactics, &mut view, &roster, 4);
        let (with_ids, _) = window.frame_at_ids(None, vec![], |ui| {
            crate::pitch::pitch(
                ui,
                "pitch",
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
                false,
            );
        });
        let nodes: Vec<accesskit::Node> = with_ids.iter().map(|(_, node)| node.clone()).collect();
        // The number field's id right of `label`, matched by its bounds.
        let field_id = |label: &str| {
            let bounds = control_right_of(&nodes, label, Role::SpinButton).bounds();
            with_ids
                .iter()
                .find(|(_, node)| node.role() == Role::SpinButton && node.bounds() == bounds)
                .map(|(id, _)| *id)
                .unwrap_or_else(|| panic!("no {label} field id"))
        };
        let (x_id, y_id) = (field_id("X"), field_id("Y"));
        let focused = |window: &Headless| {
            window
                .ctx
                .memory(|memory| memory.focused().map(|id| id.accesskit_id()))
        };

        let x_field = control_right_of(&nodes, "X", Role::SpinButton);
        window.click_pitch(
            centre(x_field),
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        assert_eq!(
            focused(&window),
            Some(x_id),
            "premise: X's number is focused"
        );
        window.pitch(
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            vec![egui::Event::Key {
                key: egui::Key::Tab,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(focused(&window), Some(y_id), "Tab moved the keyboard to Y");
    }

    // A step applies the drop rule as a typed Y does: PARTY HARD, team
    // 718's LMF in slot 8 at (20, 26), stays an LMF while Y's `⏵` takes
    // him up to 34, the midfield band's top; the next click puts him at
    // 35, in the forwards' band, which offers SS and LWF, and his higher
    // overall makes him an LWF, 86 against 84.
    #[test]
    fn a_y_stepped_into_the_forwards_band_makes_party_hard_an_lwf() {
        let rows = fixture_rows(PesVersion::Pes21);
        let mut roster = roster_rows(&rows);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        party_hard(&mut tactics, &mut roster);
        let mut window = Headless::sized(600.0, 450.0);
        let mut view = TacticsView::default();
        let index = 8;
        let before = tactics.clone();
        let slot = before.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(slot.position), slot.x, slot.y),
            ("LMF", 20, 26),
            "premise: PARTY HARD's spot"
        );

        open(&mut window, &mut tactics, &mut view, &roster, index);
        for _ in 26..34 {
            click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster);
        }
        let stepped = tactics.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(stepped.position), stepped.x, stepped.y),
            ("LMF", 20, 34),
            "an LMF up to the midfield band's top"
        );
        click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster);
        let stepped = tactics.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(stepped.position), stepped.x, stepped.y),
            ("LWF", 20, 35),
            "an LWF at 35"
        );
        let mut expect = before;
        expect.presets[0].formations[0].players[index] = stepped;
        assert_eq!(tactics, expect, "his slot alone changes");
    }

    // Under a ruleset that allows illegal formations an X or Y change
    // keeps his position: PARTY HARD, the LMF at (20, 26), stepped up to
    // y 35, where the rule would make him an LWF, then right to x 21,
    // where it would make him an SS, stays an LMF.
    #[test]
    fn under_illegal_formations_x_and_y_steps_keep_party_hards_position() {
        let rows = fixture_rows(PesVersion::Pes21);
        let mut roster = roster_rows(&rows);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        party_hard(&mut tactics, &mut roster);
        let mut window = Headless::sized(600.0, 450.0);
        window.illegal_formations = true;
        let mut view = TacticsView::default();
        let index = 8;
        let before = tactics.clone();
        let slot = before.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(slot.position), slot.x, slot.y),
            ("LMF", 20, 26),
            "premise: PARTY HARD's spot"
        );
        // The position the rule would give him at (x, y).
        let ruled = |tactics: &TeamTactics, x: u8, y: u8| {
            position_label(drop_rule::dropped_position(
                &tactics.presets[0].formations[0],
                index,
                x,
                y,
                overalls_of(&roster, tactics, index),
            ))
        };
        assert_eq!(ruled(&tactics, 20, 35), "LWF", "premise: an LWF at y 35");
        assert_eq!(ruled(&tactics, 21, 35), "SS", "premise: an SS at x 21");

        open(&mut window, &mut tactics, &mut view, &roster, index);
        for _ in 26..35 {
            click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster);
        }
        let stepped = tactics.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(stepped.position), stepped.x, stepped.y),
            ("LMF", 20, 35),
            "still an LMF at y 35"
        );
        click_arrow(&mut window, "X", 1, &mut tactics, &mut view, &roster);
        let stepped = tactics.presets[0].formations[0].players[index];
        assert_eq!(
            (position_label(stepped.position), stepped.x, stepped.y),
            ("LMF", 21, 35),
            "still an LMF at x 21"
        );
        let mut expect = before;
        expect.presets[0].formations[0].players[index] = stepped;
        assert_eq!(tactics, expect, "his slot alone changes");
    }

    // A stored x outside the range (110 past its end, 2 below it) steps
    // back in: the arrow into the range is enabled and one click gives
    // the nearest end, 99 and 5 respectively.
    // SE-GUI-42
    #[test]
    fn a_stored_x_outside_the_range_steps_back_to_its_nearest_end() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;

        open(&mut window, &mut tactics, &mut view, &roster, index);
        for (stored, arrow, landed) in [(110, 0, 99), (2, 1, 5)] {
            tactics.presets[0].formations[0].players[index].x = stored;
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let pair = arrows(&nodes, "X");
            assert!(
                !pair[arrow].is_disabled(),
                "at x {stored} the arrow into the range is enabled"
            );
            assert!(
                pair[1 - arrow].is_disabled(),
                "at x {stored} the other arrow is disabled"
            );
            assert!(
                click_arrow(&mut window, "X", arrow, &mut tactics, &mut view, &roster),
                "at x {stored} the click is an edit"
            );
            assert_eq!(
                tactics.presets[0].formations[0].players[index].x, landed,
                "one click from {stored} gives {landed}"
            );
        }
    }

    // Each arrow is disabled at its end of the range: at x 5 `⏴`, at x
    // 99 `⏵`, and a click on the disabled one writes nothing. Neither
    // shows the keeper's hover: the spot is not fixed.
    #[test]
    fn each_arrow_is_disabled_at_its_end_of_the_range() {
        let mut window = Headless::sized(600.0, 450.0);
        window
            .ctx
            .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        for (x, disabled) in [(5, 0), (99, 1)] {
            tactics.presets[0].formations[0].players[index].x = x;
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let pair = arrows(&nodes, "X");
            assert!(
                pair[disabled].is_disabled(),
                "at x {x} arrow {disabled} is disabled"
            );
            assert!(
                !pair[1 - disabled].is_disabled(),
                "at x {x} the other is enabled"
            );
            let at = centre(pair[disabled]);
            assert!(
                !click_arrow(&mut window, "X", disabled, &mut tactics, &mut view, &roster),
                "at x {x} the disabled arrow's click writes nothing"
            );
            assert_eq!(tactics.presets[0].formations[0].players[index].x, x);
            assert_eq!(
                window.pitch_tooltip(
                    at,
                    "goalkeeper",
                    PesVersion::Pes21,
                    &mut tactics,
                    &mut view,
                    &roster,
                ),
                None,
                "at x {x} no keeper's hover"
            );
        }
    }

    // At (99, 47), the movable range's far corner, X's ⏵ and Y's ⏵ are
    // disabled, their ⏴s enabled; at x 5, the range's near end, X's ⏴ is
    // disabled.
    // SE-GUI-42
    #[test]
    fn at_the_ranges_ends_the_arrows_off_it_are_disabled() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        tactics.presets[0].formations[0].players[index].x = 99;
        tactics.presets[0].formations[0].players[index].y = 47;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        for label in ["X", "Y"] {
            let [down, up] = arrows(&nodes, label);
            assert!(up.is_disabled(), "at (99, 47) {label}'s ⏵ is disabled");
            assert!(!down.is_disabled(), "at (99, 47) {label}'s ⏴ is enabled");
        }
        tactics.presets[0].formations[0].players[index].x = 5;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let [down, up] = arrows(&nodes, "X");
        assert!(down.is_disabled(), "at x 5 X's ⏴ is disabled");
        assert!(!up.is_disabled(), "at x 5 X's ⏵ is enabled");
    }

    // The focused number's arrow keys: a press bursts past the range's
    // end clamps back to it, the value landing on the end and the frame
    // writing nothing net.
    // SE-GUI-42
    #[test]
    fn the_arrow_keys_step_no_further_than_the_ranges_ends() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        for (label, stored, key, end) in [
            ("X", 99u8, egui::Key::ArrowUp, 99u8),
            ("X", 5, egui::Key::ArrowDown, 5),
            ("Y", 47, egui::Key::ArrowUp, 47),
            ("Y", 4, egui::Key::ArrowDown, 4),
        ] {
            let slot = &mut tactics.presets[0].formations[0].players[index];
            if label == "X" {
                slot.x = stored;
            } else {
                slot.y = stored;
            }
            // A click on the number focuses it; one press then steps it,
            // the range's end holding.
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let field = control_right_of(&nodes, label, Role::SpinButton);
            window.click_pitch(
                centre(field),
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
            );
            assert!(
                window.ctx.egui_wants_keyboard_input(),
                "premise: {label}'s number holds the keyboard"
            );
            let presses = vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }];
            let (_, changed) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, presses);
            let slot = tactics.presets[0].formations[0].players[index];
            let at = if label == "X" { slot.x } else { slot.y };
            assert_eq!(at, end, "{label} at {stored} on {key:?} stays {end}");
            assert!(!changed, "{label} at {stored}: the keys write nothing");
        }
    }

    // Inside the range, the focused number's ArrowUp takes one more, the
    // press one edit.
    // ST-WHEEL-07
    #[test]
    fn one_arrow_up_on_the_focused_x_adds_one() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);
        let was = tactics.presets[0].formations[0].players[index].x;
        assert!(
            was > *MOVABLE_X.start() && was < *MOVABLE_X.end(),
            "premise: x {was} sits inside the range with room up"
        );

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let field = control_right_of(&nodes, "X", Role::SpinButton);
        window.click_pitch(
            centre(field),
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        assert!(
            window.ctx.egui_wants_keyboard_input(),
            "premise: X's number holds the keyboard"
        );
        let (_, changed) = window.pitch(
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
            vec![egui::Event::Key {
                key: egui::Key::ArrowUp,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let x = tactics.presets[0].formations[0].players[index].x;
        assert_eq!(x, was + 1, "one ArrowUp on X at {was} gives {}", was + 1);
        assert!(changed, "the press is an edit");
    }

    // Y's range starts at 4, the outfielders' lowest row, as a drag's
    // does: at y 4 `⏴` is disabled and its click writes nothing, and a
    // slot stored at y 2, below the range, steps back in to 4 on `⏵`.
    // SE-GUI-42
    #[test]
    fn y_stops_at_4_and_a_stored_y_below_steps_back_to_4() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        tactics.presets[0].formations[0].players[index].y = 4;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let [down, up] = arrows(&nodes, "Y");
        assert!(down.is_disabled(), "⏴ is disabled at y 4");
        assert!(!up.is_disabled(), "⏵ is enabled at y 4");
        assert!(
            !click_arrow(&mut window, "Y", 0, &mut tactics, &mut view, &roster),
            "the disabled ⏴'s click writes nothing"
        );
        assert_eq!(
            tactics.presets[0].formations[0].players[index].y, 4,
            "y stays 4"
        );

        tactics.presets[0].formations[0].players[index].y = 2;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let [down, up] = arrows(&nodes, "Y");
        assert!(down.is_disabled(), "⏴ is disabled below the range");
        assert!(!up.is_disabled(), "⏵ is enabled below the range");
        assert!(
            click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster),
            "the click is an edit"
        );
        assert_eq!(
            tactics.presets[0].formations[0].players[index].y, 4,
            "one ⏵ from 2 gives 4"
        );
    }

    // Under a ruleset that allows illegal formations Y's range starts at
    // 0, the keeper's rows included: at y 0 `⏴` is disabled and `⏵`
    // gives 1, and at y 4 `⏴` gives 3.
    #[test]
    fn under_illegal_formations_y_steps_down_to_0() {
        let mut window = Headless::sized(600.0, 450.0);
        window.illegal_formations = true;
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        tactics.presets[0].formations[0].players[index].y = 0;
        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let [down, up] = arrows(&nodes, "Y");
        assert!(down.is_disabled(), "⏴ is disabled at y 0");
        assert!(!up.is_disabled(), "⏵ is enabled at y 0");
        assert!(
            click_arrow(&mut window, "Y", 1, &mut tactics, &mut view, &roster),
            "the click is an edit"
        );
        assert_eq!(
            tactics.presets[0].formations[0].players[index].y, 1,
            "one ⏵ from 0 gives 1"
        );

        tactics.presets[0].formations[0].players[index].y = 4;
        assert!(
            click_arrow(&mut window, "Y", 0, &mut tactics, &mut view, &roster),
            "⏴ at y 4 is an edit"
        );
        assert_eq!(
            tactics.presets[0].formations[0].players[index].y, 3,
            "one ⏴ from 4 gives 3"
        );
    }

    // The flag's ranges are the whole stored grid: X reaches 0 and 104,
    // Y reaches 48, each arrow disabled only at its own end.
    // SE-GUI-45
    #[test]
    fn under_illegal_formations_the_steppers_span_the_whole_grid() {
        let mut window = Headless::sized(600.0, 450.0);
        window.illegal_formations = true;
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        for (label, stored, arrow, landed) in [("X", 1, 0, 0), ("X", 103, 1, 104), ("Y", 47, 1, 48)]
        {
            let slot = &mut tactics.presets[0].formations[0].players[index];
            if label == "X" {
                slot.x = stored;
            } else {
                slot.y = stored;
            }
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            let pair = arrows(&nodes, label);
            assert!(
                !pair[arrow].is_disabled(),
                "at {label} {stored} the arrow to {landed} is enabled"
            );
            assert!(
                click_arrow(&mut window, label, arrow, &mut tactics, &mut view, &roster),
                "at {label} {stored} the click is an edit"
            );
            let slot = tactics.presets[0].formations[0].players[index];
            assert_eq!(
                if label == "X" { slot.x } else { slot.y },
                landed,
                "{label} {stored} +1 gives {landed}"
            );
            let (nodes, _) =
                window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
            assert!(
                arrows(&nodes, label)[arrow].is_disabled(),
                "at {label} {landed} the arrow is disabled"
            );
        }
    }

    // The flag's X number focused at the grid's end: Up leaves it there,
    // the clamp holding the whole grid's end and no further.
    // SE-GUI-45
    #[test]
    fn under_illegal_formations_the_arrow_keys_stop_at_the_grids_end() {
        let mut window = Headless::sized(600.0, 450.0);
        window.illegal_formations = true;
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let index = 4;
        tactics.presets[0].formations[0].players[index].x = 104;
        open(&mut window, &mut tactics, &mut view, &roster, index);

        let (nodes, _) = window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
        let field = control_right_of(&nodes, "X", Role::SpinButton);
        window.click_pitch(
            centre(field),
            PesVersion::Pes21,
            &mut tactics,
            &mut view,
            &roster,
        );
        let presses = vec![egui::Event::Key {
            key: egui::Key::ArrowUp,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let (_, changed) =
            window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, presses);
        assert_eq!(
            tactics.presets[0].formations[0].players[index].x, 104,
            "Up at x 104 stays at the grid's end"
        );
        assert!(!changed, "the keys write nothing");
    }

    // The keeper's popover: all four arrows disabled, under the fields'
    // hover "The goalkeeper's spot is fixed".
    #[test]
    fn the_keepers_four_arrows_are_disabled() {
        let mut window = Headless::sized(600.0, 450.0);
        window
            .ctx
            .global_style_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        let keeper = tactics.presets[0].formations[0]
            .players
            .iter()
            .position(|slot| slot.position == 0)
            .expect("the fixture has a keeper slot");
        let slot = tactics.presets[0].formations[0].players[keeper];
        // His y 3 is below Y's range, so Y's `⏴` would be disabled for an
        // outfielder too; the hover below is the keeper's alone.
        assert!(
            slot.x > *MOVABLE_X.start() && slot.x < *MOVABLE_X.end() && slot.y < *MOVABLE_Y.end(),
            "premise: no arrow but Y's ⏴ is at its end of the range"
        );

        open(&mut window, &mut tactics, &mut view, &roster, keeper);
        for label in ["X", "Y"] {
            for arrow in 0..2 {
                let (nodes, _) =
                    window.pitch(PesVersion::Pes21, &mut tactics, &mut view, &roster, vec![]);
                let node = arrows(&nodes, label)[arrow];
                assert!(node.is_disabled(), "the keeper's {label} arrow {arrow}");
                assert_eq!(
                    window.pitch_tooltip(
                        centre(node),
                        "goalkeeper",
                        PesVersion::Pes21,
                        &mut tactics,
                        &mut view,
                        &roster,
                    ),
                    Some("The goalkeeper's spot is fixed".to_owned()),
                    "the {label} arrow {arrow}'s hover"
                );
            }
        }
    }

    // The draft's `.spin`: each stepper is one box 52 wide and 18 high,
    // `⏴` 12, the number 28 and `⏵` 12, each touching the next; the
    // outer corners rounded as a button's, the inner ones and the
    // number's square. An arrow measures 12.5, its glyph's advance, and
    // the box 53: within the one point allowed.
    #[test]
    fn each_stepper_is_one_box_as_wide_as_the_number_box_was() {
        let mut window = Headless::sized(600.0, 450.0);
        let mut tactics = fixture_tactics(PesVersion::Pes21);
        let mut view = TacticsView::default();
        let rows = fixture_rows(PesVersion::Pes21);
        let roster = roster_rows(&rows);
        open(&mut window, &mut tactics, &mut view, &roster, 4);
        let (nodes, shapes) = window.frame(vec![], |ui| {
            crate::pitch::pitch(
                ui,
                "pitch",
                PesVersion::Pes21,
                &mut tactics,
                &mut view,
                &roster,
                false,
            );
        });
        let round = window
            .ctx
            .global_style()
            .visuals
            .widgets
            .inactive
            .corner_radius;
        let left = egui::CornerRadius {
            ne: 0,
            se: 0,
            ..round
        };
        let right = egui::CornerRadius {
            nw: 0,
            sw: 0,
            ..round
        };
        // The corners of the frame painted over `bounds`.
        let corners = |bounds: accesskit::Rect| {
            shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape)
                        if (f64::from(shape.rect.min.x) - bounds.x0).abs() <= 0.5
                            && (f64::from(shape.rect.max.x) - bounds.x1).abs() <= 0.5
                            && (f64::from(shape.rect.min.y) - bounds.y0).abs() <= 0.5
                            && (f64::from(shape.rect.max.y) - bounds.y1).abs() <= 0.5 =>
                    {
                        Some(shape.corner_radius)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("no frame painted over {bounds:?}"))
        };
        for label in ["X", "Y"] {
            let [down, up] = arrows(&nodes, label).map(|node| node.bounds().expect("bounds"));
            let number = control_right_of(&nodes, label, Role::SpinButton)
                .bounds()
                .expect("bounds");
            for (part, bounds, width) in
                [("⏴", down, 12.0), ("number", number, 28.0), ("⏵", up, 12.0)]
            {
                assert!(
                    (bounds.x1 - bounds.x0 - width).abs() <= 1.0,
                    "{label}'s {part} is {width} wide: {bounds:?}"
                );
                assert!(
                    (bounds.y1 - bounds.y0 - 18.0).abs() <= 1.0,
                    "{label}'s {part} is 18 high: {bounds:?}"
                );
                assert!(
                    (bounds.y0 - down.y0).abs() <= 1.0,
                    "{label}'s {part} is on the box's row: {bounds:?} vs {down:?}"
                );
            }
            assert!(
                (number.x0 - down.x1).abs() <= 1.0 && (up.x0 - number.x1).abs() <= 1.0,
                "{label}'s three parts touch: {down:?} {number:?} {up:?}"
            );
            assert!(
                (up.x1 - down.x0 - 52.0).abs() <= 1.0,
                "{label}'s stepper is 52 wide: {down:?} to {up:?}"
            );
            assert_eq!(corners(down), left, "{label}'s ⏴ rounds its outer corners");
            assert_eq!(
                corners(number),
                egui::CornerRadius::ZERO,
                "{label}'s number is square"
            );
            assert_eq!(corners(up), right, "{label}'s ⏵ rounds its outer corners");
        }
    }
}

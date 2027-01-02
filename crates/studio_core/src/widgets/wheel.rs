//! The mouse wheel over a closed combo box or a drag value steps its value,
//! as the system's own controls do: `wheel_steps` reads the wheel for one
//! control, `number_wheel_steps` the same for a number box under the
//! `Invert number scrolling` switch, and `step_choice`, `cycle_choice` and
//! `step_number` turn the steps into the combo's next item, a toggle's
//! next choice or the number's next value. `number_arrows` gives a
//! whole-number drag value the one-per-press arrow-key step egui's
//! quarter-point key step cannot.

use std::ops::RangeInclusive;

use egui::emath::Numeric;

/// A notch's worth of a touchpad's small deltas, in points.
const NOTCH: f32 = 50.0;
/// How long, in seconds, a wheel scrolling a pane must rest before a control
/// under the pointer takes it.
const REST: f64 = 0.5;
/// How long, in seconds, a run of steps to one value stays one undo entry
/// after its last step: a wheel spun in one go is one entry, while a value
/// nudged again a while later is a new one.
pub const RUN_PAUSE: f64 = 1.0;

/// The steps the wheel gives the control `response` belongs to this frame:
/// `+1` for a notch up, `-1` for a notch down, 0 otherwise. A notch is one
/// line of a mouse wheel, or 50 points of a touchpad's small deltas added
/// up. A control takes the wheel only while it is hovered, enabled and, for
/// a combo box, closed; the wheel it takes no scroll area around it scrolls.
/// The turn ends where the pointer leaves the control: the notches not
/// stepped yet are dropped, and what egui's smoothing has left scrolls
/// nothing. With Shift held egui scrolls sideways, so such a turn steps
/// nothing. A wheel that began by scrolling a pane, sideways with Shift
/// too, keeps scrolling it while the pointer passes over such controls,
/// until it has rested 500 ms, so scrolling a pane never edits the boxes it
/// sweeps past. One step at most a frame, the rest of a fast turn coming on
/// the next frames: an editor seals its undo entry between frames, so each
/// notch is an edit of its own.
/// A notch first takes the keyboard from whatever widget holds it, the
/// control itself included, and steps two frames later: an editor seals
/// only once no widget holds the keyboard, so a step while a field kept it
/// would join that field's undo entry, and a field that commits on losing
/// the keyboard learns of the loss only on the next frame, where a step
/// would join its commit. A view that takes the keyboard back at once, as a
/// table that reads the keys of its active cell does, keeps it, and the step
/// comes all the same.
/// The caller applies the steps through the control's own change path
/// (`step_choice`, `cycle_choice`). The `Invert number scrolling` switch
/// never reaches them: members of either scrolling habit expect wheel
/// down to move a sideways control right and a list to the item below.
/// `number_wheel_steps` counts a number box's steps, where the switch
/// does apply. One call a frame per control: it consumes the gesture.
pub fn wheel_steps(ui: &egui::Ui, response: &egui::Response) -> i32 {
    let ctx = ui.ctx();
    let key = gesture_key(ctx);
    let mut gesture = ctx
        .data(|data| data.get_temp::<Gesture>(key))
        .unwrap_or_default();
    let steps = gesture.steps(ui, response);
    if steps != 0 {
        gesture.stepped = Some((ctx.cumulative_pass_nr(), response.id));
    }
    ctx.data_mut(|data| data.insert_temp(key, gesture));
    if steps != 0 {
        // The control drew its old value this frame, and the rest of a fast
        // turn steps on the next.
        ctx.request_repaint();
    }
    steps
}

/// The control a notch stepped this frame, for an editor that makes one undo
/// entry of a run of notches over one control.
pub fn wheel_stepped(ctx: &egui::Context) -> Option<egui::Id> {
    let gesture = ctx.data(|data| data.get_temp::<Gesture>(gesture_key(ctx)))?;
    let (pass, control) = gesture.stepped?;
    (pass == ctx.cumulative_pass_nr()).then_some(control)
}

/// The context-data key of the window's `Gesture`: the data is shared by
/// every window the context draws, and each window has its own wheel.
fn gesture_key(ctx: &egui::Context) -> egui::Id {
    egui::Id::unique(("studio_core wheel gesture", ctx.viewport_id()))
}

/// `wheel_steps` for a number box (a drag value, or a slider's value
/// box): the steps it counts, turned the other way while the `Invert
/// number scrolling` switch is on (`set_inverted`). A member whose wheel
/// or touchpad scrolls the "natural" way reads wheel down as "more" on a
/// number; a direction per box would split the suite, so the switch is
/// one flag every number box's wheel step reads and nothing else does.
pub fn number_wheel_steps(ui: &egui::Ui, response: &egui::Response) -> i32 {
    number_direction(ui.ctx(), wheel_steps(ui, response))
}

/// `steps` the other way while `set_inverted`'s switch is on: the one
/// negation every number box's wheel step goes through, so a slider can
/// apply it to steps it counted once (`wheel_steps` consumes the
/// gesture, never two calls for one control in a frame).
pub(super) fn number_direction(ctx: &egui::Context, steps: i32) -> i32 {
    if ctx
        .data(|data| data.get_temp::<bool>(inverted_key()))
        .unwrap_or_default()
    {
        -steps
    } else {
        steps
    }
}

/// The `Invert number scrolling` switch, set from the common setting once
/// per change as the theme is: while `inverted` is on,
/// `number_wheel_steps` and a slider's value box answer their steps the
/// other way for a member whose wheel or touchpad scrolls the "natural"
/// way (wheel down read as "more"). A context never given the call reads
/// it off.
pub fn set_inverted(ctx: &egui::Context, inverted: bool) {
    ctx.data_mut(|data| data.insert_temp(inverted_key(), inverted));
}

/// The context-data key `set_inverted` writes and `number_direction`
/// reads.
fn inverted_key() -> egui::Id {
    egui::Id::unique("studio_core wheel inverted")
}

/// The wheel's state across frames, one per window.
#[derive(Clone, Copy)]
struct Gesture {
    /// The pass whose wheel input `turn` holds.
    input_pass: u64,
    /// That pass's turn up or down (`wheel_turn`), 0 without one. Read once a
    /// pass: the controls drawn after the first would read a slanted scroll
    /// another way, since `taker` is cleared by then.
    turn: f32,
    /// When the wheel last turned up or down, or sideways with Shift.
    input_at: f64,
    /// The control that took that input; `None` while it scrolls a pane.
    taker: Option<egui::Id>,
    /// When the wheel last scrolled a pane.
    pane_at: f64,
    /// Whether a control took the last turn up or down: no scroll area gets
    /// what egui's smoothing has left of it, wherever the pointer went. Not
    /// `taker`'s to say, which a sideways turn clears while some is left.
    taken: bool,
    /// The taker's turn not stepped yet, in points, up positive.
    pending: f32,
    /// The control `pending` was turned over. `taker` is cleared at each
    /// new input, so it cannot say whose the rest of a fast turn is: a
    /// control taking the wheel while `pending` is another's starts from
    /// zero, and the rest never steps a control it was not turned over.
    pending_for: Option<egui::Id>,
    /// The pass a step comes on whoever holds the keyboard: two after the
    /// last pass on which a due step took it.
    step_from: u64,
    /// The last pass a step came on, and the control it stepped.
    stepped: Option<(u64, egui::Id)>,
}

impl Default for Gesture {
    fn default() -> Gesture {
        Gesture {
            input_pass: u64::MAX,
            turn: 0.0,
            input_at: f64::NEG_INFINITY,
            taker: None,
            pane_at: f64::NEG_INFINITY,
            taken: false,
            pending: 0.0,
            pending_for: None,
            step_from: 0,
            stepped: None,
        }
    }
}

impl Gesture {
    /// `wheel_steps` for this frame, the state updated.
    fn steps(&mut self, ui: &egui::Ui, response: &egui::Response) -> i32 {
        let ctx = ui.ctx();
        let pass = ctx.cumulative_pass_nr();
        let now = ui.input(|input| input.time);
        if self.input_pass != pass {
            self.input_pass = pass;
            let sideways_key =
                ctx.options(|options| options.input_options.horizontal_scroll_modifier);
            let taking = self.taker.is_some() && now - self.input_at < REST;
            let turn = ui.input(|input| wheel_turn(input, sideways_key, taking));
            self.turn = turn.up;
            if turn.up != 0.0 {
                // The first control drawn in a frame with wheel input files the
                // last input: one no control took scrolled a pane. Every control
                // drawn calls this, so a frame of pane scrolling is filed as long
                // as some control is on screen.
                if self.taker.is_none() {
                    self.pane_at = self.input_at;
                    self.pending = 0.0;
                }
                self.input_at = now;
                self.taker = None;
                self.taken = false;
            } else if turn.sideways {
                self.taker = None;
                // A touchpad's is not filed as the pane's: its turn up or down
                // often starts with a step sideways, and is the control's all
                // the same.
                if turn.keyed {
                    self.input_at = now;
                }
            }
        }
        // egui never reports a disabled widget hovered, so a disabled
        // control leaves the wheel to the pane as well.
        let takes = response.hovered() && !egui::ComboBox::is_open(ctx, response.id);
        if takes && self.turn != 0.0 && self.taker.is_none() && now - self.pane_at >= REST {
            if self.pending_for != Some(response.id) {
                self.pending = 0.0;
                self.pending_for = Some(response.id);
            }
            self.taker = Some(response.id);
            self.taken = true;
        }
        if self.taken {
            // The vertical part alone: a touchpad's sideways scroll is no
            // turn, so it may come long after the control's, and is the pane's.
            ctx.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
        }
        if !takes {
            if self.pending_for == Some(response.id) {
                self.pending = 0.0;
            }
            return 0;
        }
        if self.taker != Some(response.id) {
            return 0;
        }
        self.pending += self.turn;
        // The taker keeps a touchpad's drift sideways too, so no scroll area
        // moves under the pointer.
        ctx.input_mut(|input| input.smooth_scroll_delta = egui::Vec2::ZERO);
        if self.pending.abs() < NOTCH {
            return 0;
        }
        if pass > self.step_from
            && let Some(focused) = ctx.memory(|memory| memory.focused())
        {
            ctx.memory_mut(|memory| memory.surrender_focus(focused));
            self.step_from = pass + 2;
        }
        if pass < self.step_from {
            // The pending turn steps once the delay has passed, with no
            // further input to wake the window.
            ctx.request_repaint();
            return 0;
        }
        if self.pending > 0.0 {
            self.pending -= NOTCH;
            1
        } else {
            self.pending += NOTCH;
            -1
        }
    }
}

/// One frame's wheel input.
#[derive(Default)]
struct WheelTurn {
    /// The turn up or down, in points, up positive.
    up: f32,
    /// Whether the wheel also turned sideways, which `up` leaves out.
    sideways: bool,
    /// Whether it did so with egui's key for it held (Shift).
    keyed: bool,
}

/// This frame's wheel input. A turn is sideways with `sideways_key`
/// held, as egui scrolls sideways then, or in a touchpad's scroll that goes
/// more sideways than up or down. While a control is `taking` the wheel, such
/// a scroll is only the drift of its own turn. A mouse wheel's line or page
/// counts as one notch: egui's line is 40 points on the desktop, so in points
/// a notch would not step until the second.
fn wheel_turn(input: &egui::InputState, sideways_key: egui::Modifiers, taking: bool) -> WheelTurn {
    let mut turn = WheelTurn::default();
    for event in &input.raw.events {
        let egui::Event::MouseWheel {
            unit,
            delta,
            phase: egui::TouchPhase::Move,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        let swiped = !taking && delta.x.abs() > delta.y.abs();
        let keyed = modifiers.matches_any(sideways_key);
        if swiped || keyed {
            turn.sideways = true;
            turn.keyed |= keyed;
            continue;
        }
        turn.up += match unit {
            egui::MouseWheelUnit::Point => delta.y,
            egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y * NOTCH,
        };
    }
    turn
}

/// The value `steps` places from `current` among `values`, a combo box's
/// items in the order its list shows them: a positive step takes an item
/// above, a negative one an item below, stopping at the first and the last.
/// `None` when that is `current` itself, or `current` is not among them.
pub fn step_choice<T: PartialEq>(
    values: impl IntoIterator<Item = T>,
    current: &T,
    steps: i32,
) -> Option<T> {
    // Most frames carry no wheel input: never collect the list for them.
    if steps == 0 {
        return None;
    }
    let mut values: Vec<T> = values.into_iter().collect();
    let at = values.iter().position(|value| value == current)?;
    let distance = usize::try_from(steps.unsigned_abs()).expect("the targets have a 32-bit usize");
    let target = if steps > 0 {
        at.saturating_sub(distance)
    } else {
        at.saturating_add(distance).min(values.len() - 1)
    };
    (target != at).then(|| values.swap_remove(target))
}

/// The value `steps` places from `current` among `values`, a sliding
/// toggle's or a row selector's choices in the order it draws them:
/// a positive step takes the choice to the left, a negative one the
/// choice to the right, wrapping round to the other end past the first
/// and the last. `None` when that is `current`
/// itself, or `current` is not among them. A toggle wraps where a combo
/// box clamps (`step_choice`): clamped, a toggle at an end answers one
/// direction only, so a two-choice one ignores every notch the other
/// way, where a combo's long list needs its ends to stop a fast turn.
pub fn cycle_choice<T: PartialEq>(
    values: impl IntoIterator<Item = T>,
    current: &T,
    steps: i32,
) -> Option<T> {
    // As in `step_choice`: most frames carry no step.
    if steps == 0 {
        return None;
    }
    let mut values: Vec<T> = values.into_iter().collect();
    let at = values.iter().position(|value| value == current)?;
    let distance = usize::try_from(steps.unsigned_abs()).expect("the targets have a 32-bit usize")
        % values.len();
    let target = if steps > 0 {
        (at + values.len() - distance) % values.len()
    } else {
        (at + distance) % values.len()
    };
    (target != at).then(|| values.swap_remove(target))
}

/// Steps the drag value's `value` by `steps` of 1, clamped to `range` as a
/// typed value is; true when the value changed, for the caller to
/// `mark_changed` the control's response.
pub fn step_number<N: Numeric>(value: &mut N, steps: i32, range: RangeInclusive<N>) -> bool {
    if steps == 0 {
        return false;
    }
    let (low, high) = (range.start().to_f64(), range.end().to_f64());
    let stepped = N::from_f64((value.to_f64() + f64::from(steps)).clamp(low, high));
    if stepped == *value {
        return false;
    }
    *value = stepped;
    true
}

/// A whole-number field's arrow-key step: `value` moved one per
/// ArrowUp/ArrowDown pressed this frame while the field `add` draws holds
/// the keyboard, clamped inside `range` as `step_number` does, the presses
/// consumed first so the drag value's own key step never sees them — egui
/// steps a key press by the drag speed, a quarter point, which a whole
/// number rounds back to where it was. The drag speed itself is
/// untouched, so a drag moves the field as before. The field's id is
/// only known once drawn, so the last frame's `response.id` stands in,
/// kept under the call's widget position (`auto_id_with`, stable for a
/// field drawn every frame). `mark_changed` fires on a moved `value`,
/// as the wheel's `step_number` makes the caller do.
pub fn number_arrows<N: Numeric>(
    ui: &mut egui::Ui,
    value: &mut N,
    range: RangeInclusive<N>,
    add: impl FnOnce(&mut egui::Ui, &mut N) -> egui::Response,
) -> egui::Response {
    let key = ui.auto_id_with("number field arrows");
    let focused = ui
        .data(|data| data.get_temp::<egui::Id>(key))
        .is_some_and(|id| ui.memory(|memory| memory.has_focus(id)));
    let steps = if focused {
        ui.input_mut(|input| {
            let up = input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp);
            let down = input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown);
            i32::try_from(up).expect("a frame's key presses fit an i32")
                - i32::try_from(down).expect("a frame's key presses fit an i32")
        })
    } else {
        0
    };
    let stepped = step_number(value, steps, range);
    let mut response = add(ui, value);
    ui.data_mut(|data| data.insert_temp(key, response.id));
    if stepped {
        response.mark_changed();
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{click_at, wheel_notch_at};
    use crate::widgets::{add_enabled, combo_item, number_box};

    /// The controls' scroll area: this tall, inside a taller content.
    const VIEW_HEIGHT: f32 = 200.0;
    /// The five items of the test combo.
    const ITEMS: [&str; 5] = ["First", "Second", "Third", "Fourth", "Fifth"];
    /// One frame's time at 60 frames a second.
    const FRAME: f64 = 1.0 / 60.0;

    /// The state the test window edits, and what its last frame showed.
    struct Window {
        ctx: egui::Context,
        time: f64,
        text: String,
        value: u8,
        selected: usize,
        drag_enabled: bool,
        /// How far the area is scrolled down.
        offset: f32,
        /// How far the area is scrolled right.
        sideways: f32,
        field_id: egui::Id,
        field_rect: egui::Rect,
        drag_rect: egui::Rect,
        combo_rect: egui::Rect,
        empty_rect: egui::Rect,
        drag_id: egui::Id,
        combo_id: egui::Id,
        /// What `wheel_stepped` answered after the controls were drawn.
        stepped: Option<egui::Id>,
    }

    impl Window {
        /// ST-WHEEL-01's window: a drag value at 180 (0 to 255) and a combo
        /// on the second of five items in a scroll area taller and wider than
        /// its view, a text field above the area, drawn once so the controls
        /// have their rects.
        fn new() -> Window {
            let mut window = Window {
                ctx: egui::Context::default(),
                time: 0.0,
                text: String::new(),
                value: 180,
                selected: 1,
                drag_enabled: true,
                offset: 0.0,
                sideways: 0.0,
                field_id: egui::Id::NULL,
                field_rect: egui::Rect::NOTHING,
                drag_rect: egui::Rect::NOTHING,
                combo_rect: egui::Rect::NOTHING,
                empty_rect: egui::Rect::NOTHING,
                drag_id: egui::Id::NULL,
                combo_id: egui::Id::NULL,
                stepped: None,
            };
            window.frame(Vec::new());
            window
        }

        /// One frame `dt` seconds after the last, with `events` as its input.
        fn step(&mut self, events: Vec<egui::Event>, dt: f64) {
            self.time += dt;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400.0, 400.0),
                )),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut text = std::mem::take(&mut self.text);
            let mut value = self.value;
            let mut selected = self.selected;
            let drag_enabled = self.drag_enabled;
            let mut rects = (egui::Rect::NOTHING, egui::Rect::NOTHING);
            let mut ids = (egui::Id::NULL, egui::Id::NULL);
            let mut stepped = None;
            let mut offset = egui::Vec2::ZERO;
            let mut field = (egui::Id::NULL, egui::Rect::NOTHING);
            let output = self.ctx.run_ui(input, |ui| {
                // Above the scroll area, so the area's own layout is the
                // same with the field as without it.
                let response = ui.text_edit_singleline(&mut text);
                field = (response.id, response.rect);
                let shown = egui::ScrollArea::both()
                    .max_height(VIEW_HEIGHT)
                    .show(ui, |ui| {
                        // Room above the controls, so a pane turn of two
                        // notches leaves them in view.
                        ui.add_space(100.0);
                        let mut drag = number_arrows(ui, &mut value, 0..=255, |ui, value| {
                            add_enabled(
                                ui,
                                drag_enabled,
                                number_box(egui::DragValue::new(value).range(0..=255)),
                            )
                        });
                        if step_number(&mut value, number_wheel_steps(ui, &drag), 0..=255) {
                            drag.mark_changed();
                        }
                        let combo = egui::ComboBox::from_id_salt("items")
                            .selected_text(ITEMS[selected])
                            .show_ui(ui, |ui| {
                                for (index, item) in ITEMS.iter().enumerate() {
                                    combo_item(ui, &mut selected, index, *item);
                                }
                            })
                            .response;
                        if let Some(next) =
                            step_choice(0..ITEMS.len(), &selected, wheel_steps(ui, &combo))
                        {
                            selected = next;
                        }
                        rects = (drag.rect, combo.rect);
                        ids = (drag.id, combo.id);
                        ui.allocate_space(egui::vec2(1000.0, 1000.0));
                    });
                offset = shown.state.clamped_offset();
                stepped = wheel_stepped(ui.ctx());
            });
            output.drop_without_applying_deltas();
            self.text = text;
            (self.field_id, self.field_rect) = field;
            self.value = value;
            self.selected = selected;
            self.offset = offset.y;
            self.sideways = offset.x;
            (self.drag_rect, self.combo_rect) = rects;
            (self.drag_id, self.combo_id) = ids;
            self.stepped = stepped;
            // Below the combo, inside the view: no control there.
            self.empty_rect = egui::Rect::from_min_size(
                egui::pos2(rects.1.left(), rects.1.bottom() + 20.0),
                egui::vec2(50.0, 20.0),
            );
        }

        /// One frame 1/60 s after the last, with `events` as its input.
        fn frame(&mut self, events: Vec<egui::Event>) {
            self.step(events, FRAME);
        }

        /// One notch of the wheel (`up` or down) with the pointer at `at`,
        /// then frames until egui's smoothing of it is spent.
        fn notch(&mut self, at: egui::Pos2, up: bool) {
            self.frame(wheel_notch_at(at, up));
            self.settle();
        }

        /// Frames with no input for 0.3 s of clock, the wheel's smoothing
        /// (0.25 s) spent: egui takes at most 0.1 s of `stable_dt` a frame.
        fn settle(&mut self) {
            for _ in 0..3 {
                self.step(Vec::new(), 0.1);
            }
        }

        /// One frame `seconds` after the last, with no input: the pane's
        /// rest reads the input time, so one step spends it.
        fn rest(&mut self, seconds: f64) {
            self.step(Vec::new(), seconds);
        }
    }

    /// A wheel event of `delta` in `unit`, up when positive.
    fn wheel(unit: egui::MouseWheelUnit, delta: f32) -> egui::Event {
        wheel_event(unit, egui::vec2(0.0, delta), egui::Modifiers::NONE)
    }

    /// `key` pressed.
    fn press(key: egui::Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// One notch down of a mouse wheel turned with Shift held.
    fn shift_notch() -> egui::Event {
        wheel_event(
            egui::MouseWheelUnit::Line,
            egui::vec2(0.0, -1.0),
            egui::Modifiers::SHIFT,
        )
    }

    /// A touchpad's scroll of `delta` points.
    fn touchpad(delta: egui::Vec2) -> egui::Event {
        wheel_event(egui::MouseWheelUnit::Point, delta, egui::Modifiers::NONE)
    }

    /// A wheel event of `delta` in `unit` with `modifiers` held.
    fn wheel_event(
        unit: egui::MouseWheelUnit,
        delta: egui::Vec2,
        modifiers: egui::Modifiers,
    ) -> egui::Event {
        egui::Event::MouseWheel {
            unit,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers,
        }
    }

    // ST-WHEEL-01
    #[test]
    fn a_notch_over_a_control_steps_it_and_scrolls_nothing() {
        let mut window = Window::new();
        window.notch(window.drag_rect.center(), true);
        assert_eq!(window.value, 181, "one notch up over the drag value");
        assert_eq!(window.offset, 0.0, "the scroll area took none of the notch");
        window.notch(window.drag_rect.center(), false);
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 179, "two notches down");
        // At the top a notch up cannot scroll the area anyway; down can.
        assert_eq!(
            window.offset, 0.0,
            "the scroll area took none of the notches down"
        );
        assert_eq!(window.selected, 1, "the combo was not under the pointer");
        window.notch(window.combo_rect.center(), true);
        assert_eq!(window.selected, 0, "one notch up takes the item above");
        window.notch(window.combo_rect.center(), true);
        assert_eq!(window.selected, 0, "the first item stays: no wrap");
        assert_eq!(window.value, 179);
        assert_eq!(window.offset, 0.0, "no notch scrolled the area");
    }

    /// The control a notch stepped is known on the frame it did, and on no
    /// other.
    #[test]
    fn wheel_stepped_names_the_control_a_notch_stepped() {
        let mut window = Window::new();
        for (at, control) in [
            (window.drag_rect, Some(window.drag_id)),
            (window.combo_rect, Some(window.combo_id)),
            (window.empty_rect, None),
        ] {
            window.frame(vec![
                egui::Event::PointerMoved(at.center()),
                wheel(egui::MouseWheelUnit::Line, -1.0),
            ]);
            assert_eq!(window.stepped, control);
            window.frame(Vec::new());
            assert_eq!(window.stepped, None, "the frame after");
            window.settle();
        }
    }

    // ST-WHEEL-01
    #[test]
    fn two_notches_in_one_frame_step_twice_over_two_frames() {
        let mut window = Window::new();
        let at = window.drag_rect.center();
        window.frame(vec![
            egui::Event::PointerMoved(at),
            wheel(egui::MouseWheelUnit::Line, -2.0),
        ]);
        assert_eq!(window.value, 179, "the first notch steps on its own frame");
        window.frame(Vec::new());
        assert_eq!(window.value, 178, "the second on the next");
        window.settle();
        assert_eq!(window.value, 178);
        assert_eq!(window.offset, 0.0);
    }

    /// A fast turn's rest belongs to the control it was turned over, never
    /// to the next one the wheel turns.
    #[test]
    fn a_turns_rest_stays_with_the_control_it_was_turned_over() {
        let mut window = Window::new();
        window.frame(vec![
            egui::Event::PointerMoved(window.drag_rect.center()),
            wheel(egui::MouseWheelUnit::Line, -3.0),
        ]);
        assert_eq!(window.value, 179, "premise: the first notch stepped");
        window.frame(wheel_notch_at(window.combo_rect.center(), false));
        window.settle();
        assert_eq!(window.selected, 2, "the combo steps once, one item down");
        assert_eq!(
            window.value, 179,
            "the drag value steps no more once the pointer left"
        );
    }

    /// The notches a fast turn has left are dropped when the pointer leaves
    /// the control: they never step it when the pointer comes back, the wheel
    /// at rest.
    // ST-WHEEL-01
    #[test]
    fn a_turns_rest_is_dropped_when_the_pointer_leaves() {
        let mut window = Window::new();
        let at = window.drag_rect.center();
        window.frame(vec![
            egui::Event::PointerMoved(at),
            wheel(egui::MouseWheelUnit::Line, -3.0),
        ]);
        assert_eq!(window.value, 179, "premise: the first notch stepped");
        let empty = window.empty_rect.center();
        window.frame(vec![egui::Event::PointerMoved(empty)]);
        window.settle();
        let back = window.drag_rect.center();
        window.frame(vec![egui::Event::PointerMoved(back)]);
        window.settle();
        assert_eq!(window.value, 179, "the pointer back steps nothing");
    }

    /// So are they when the combo's list opens: closing it steps nothing.
    #[test]
    fn a_turns_rest_is_dropped_when_the_combos_list_opens() {
        let mut window = Window::new();
        let at = window.combo_rect.center();
        window.selected = 0;
        window.frame(vec![
            egui::Event::PointerMoved(at),
            wheel(egui::MouseWheelUnit::Line, -4.0),
        ]);
        for events in click_at(at) {
            window.frame(events);
        }
        assert!(
            egui::Popup::is_any_open(&window.ctx),
            "premise: the click opened the combo's list"
        );
        let selected = window.selected;
        assert!(selected < 4, "premise: the turn has notches left");
        window.frame(vec![press(egui::Key::Escape)]);
        window.settle();
        assert!(
            !egui::Popup::is_any_open(&window.ctx),
            "premise: Escape closed the list"
        );
        assert_eq!(window.selected, selected, "the list closed steps nothing");
    }

    /// egui spreads a notch over the next quarter of a second: what is left of
    /// one a control took scrolls nothing where the pointer goes meanwhile,
    /// and a new turn there scrolls as ever.
    #[test]
    fn a_control_s_notch_scrolls_nothing_once_the_pointer_left() {
        let mut window = Window::new();
        let line = window
            .ctx
            .options(|options| options.input_options.line_scroll_speed);
        window.frame(wheel_notch_at(window.drag_rect.center(), false));
        assert_eq!(window.value, 179, "premise: the notch stepped");
        let empty = window.empty_rect.center();
        window.frame(vec![egui::Event::PointerMoved(empty)]);
        window.settle();
        assert_eq!(window.offset, 0.0, "the notch's rest scrolled nothing");
        window.notch(empty, false);
        assert!(
            (window.offset - line).abs() < 0.5,
            "a new notch scrolls the pane by a line: offset {}",
            window.offset
        );
    }

    /// egui scrolls sideways while Shift is held, over a control too: such a
    /// turn steps nothing, and the control that took the last turn keeps none
    /// of it.
    // ST-WHEEL-01
    #[test]
    fn a_turn_with_shift_held_scrolls_sideways_and_steps_nothing() {
        // Short lines, so the drag value stays under the pointer.
        const LINE: f32 = 10.0;
        let mut window = Window::new();
        window
            .ctx
            .options_mut(|options| options.input_options.line_scroll_speed = LINE);
        window.frame(wheel_notch_at(window.drag_rect.center(), false));
        assert_eq!(window.value, 179, "premise: the plain notch stepped");
        // The first comes within the plain notch's smoothing, the second after.
        for turns in [1.0, 2.0] {
            window.frame(vec![
                egui::Event::PointerMoved(window.drag_rect.center()),
                shift_notch(),
            ]);
            window.settle();
            assert_eq!(window.value, 179, "{turns} with Shift: no step");
            assert!(
                (window.sideways - turns * LINE).abs() < 0.5,
                "{turns} with Shift: the pane went sideways by {}",
                window.sideways
            );
            assert_eq!(window.offset, 0.0, "{turns} with Shift: and not down");
        }
    }

    /// A touchpad's scroll is seldom straight: its drift sideways neither ends
    /// the control's turn nor scrolls the pane, and a turn that begins as far
    /// sideways as up is the control's too.
    #[test]
    fn a_touchpads_drift_sideways_leaves_the_control_its_turn() {
        let mut window = Window::new();
        // As in real use, the clock stands past the rest before the first turn.
        window.rest(2.0 * REST);
        window.frame(vec![egui::Event::PointerMoved(window.drag_rect.center())]);
        // To the left: the pane starts at its left edge, where a drift to the
        // right could not move it.
        for delta in [
            egui::vec2(-25.0, 25.0),
            egui::vec2(-2.0, 0.0),
            egui::vec2(-2.0, 25.0),
        ] {
            window.frame(vec![touchpad(delta)]);
        }
        window.settle();
        assert_eq!(window.value, 181, "50 points up step once");
        assert_eq!(window.sideways, 0.0, "the drift scrolled nothing");
    }

    /// A touchpad's sideways scroll over the pane is never a control's: it
    /// scrolls the pane however long ago a control took the last turn.
    #[test]
    fn a_sideways_scroll_over_the_pane_is_its_own_after_a_control_s_turn() {
        let mut window = Window::new();
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 179, "premise: the notch stepped");
        window.frame(vec![
            egui::Event::PointerMoved(window.empty_rect.center()),
            touchpad(egui::vec2(-5.0, 0.0)),
        ]);
        window.settle();
        assert_eq!(window.sideways, 5.0);
    }

    /// Over the control that took the last turn too, once the wheel has rested.
    // ST-WHEEL-01
    #[test]
    fn a_touchpads_sideways_swipe_over_a_control_scrolls_the_pane() {
        let mut window = Window::new();
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 179, "premise: the notch stepped");
        window.rest(REST);
        for turns in [1.0, 2.0] {
            window.frame(vec![
                egui::Event::PointerMoved(window.drag_rect.center()),
                touchpad(egui::vec2(-5.0, 0.0)),
            ]);
            window.settle();
            assert_eq!(window.sideways, turns * 5.0, "{turns} swipes");
        }
        assert_eq!(window.value, 179, "and steps nothing");
    }

    /// And it keeps nothing of the turn up that follows at once. The swipe goes to
    /// the right, where the pane has no room, so the controls stay under the
    /// pointer.
    // ST-WHEEL-01
    #[test]
    fn a_swipe_more_sideways_than_up_steps_nothing() {
        let mut window = Window::new();
        for (at, before, after) in [
            (window.drag_rect.center(), (180, 1), (181, 1)),
            (window.combo_rect.center(), (181, 1), (181, 0)),
        ] {
            window.rest(REST);
            window.frame(vec![egui::Event::PointerMoved(at)]);
            for _ in 0..12 {
                window.frame(vec![touchpad(egui::vec2(6.0, 5.0))]);
            }
            window.settle();
            assert_eq!((window.value, window.selected), before, "the swipe at {at}");
            for _ in 0..2 {
                window.frame(vec![touchpad(egui::vec2(0.0, 25.0))]);
            }
            window.settle();
            assert_eq!((window.value, window.selected), after, "50 points at {at}");
        }
    }

    // ST-WHEEL-02
    #[test]
    fn a_turn_that_shift_sent_sideways_keeps_scrolling_until_the_wheel_rests() {
        let mut window = Window::new();
        // Short lines, so the drag value stays in the pane.
        window
            .ctx
            .options_mut(|options| options.input_options.line_scroll_speed = 10.0);
        window.rest(2.0 * REST);
        window.notch(window.drag_rect.center(), true);
        assert_eq!(window.value, 181, "premise: a wheel at rest steps it");
        window.rest(REST);
        window.frame(vec![shift_notch()]);
        window.settle();
        assert!(window.sideways > 0.0, "premise: the pane went sideways");
        // 0.3 s after it, under the 500 ms.
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 181, "the pane's wheel left the drag value");
        assert!(window.offset > 0.0, "the pane scrolled down");
        window.rest(REST);
        window.notch(window.drag_rect.center(), true);
        assert_eq!(window.value, 182, "after a 500 ms rest the wheel steps it");
    }

    // ST-WHEEL-02
    #[test]
    fn a_wheel_that_began_over_the_pane_keeps_scrolling_until_it_rests() {
        let mut window = Window::new();
        let line = window
            .ctx
            .options(|options| options.input_options.line_scroll_speed);
        window.notch(window.empty_rect.center(), false);
        assert!(
            (window.offset - line).abs() < 0.5,
            "the first turn scrolled the pane: offset {}",
            window.offset
        );
        // 0.25 s of smoothing has passed: the second turn comes under 500 ms
        // after the first.
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 180, "the pane's wheel left the drag value");
        assert!(
            (window.offset - 2.0 * line).abs() < 0.5,
            "the area moved by both turns: offset {}",
            window.offset
        );
        window.rest(0.5);
        window.notch(window.drag_rect.center(), true);
        assert_eq!(window.value, 181, "after a 500 ms rest the wheel steps it");
        assert!((window.offset - 2.0 * line).abs() < 0.5);
    }

    // ST-WHEEL-03
    #[test]
    fn a_disabled_drag_value_and_an_open_combo_ignore_the_wheel() {
        let mut window = Window::new();
        window.drag_enabled = false;
        window.frame(Vec::new());
        let line = window
            .ctx
            .options(|options| options.input_options.line_scroll_speed);
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 180, "the disabled drag value stays");
        assert!(
            (window.offset - line).abs() < 0.5,
            "the disabled drag value leaves the wheel to the pane: offset {}",
            window.offset
        );
        window.rest(0.5);
        for events in click_at(window.combo_rect.center()) {
            window.frame(events);
        }
        assert!(
            egui::Popup::is_any_open(&window.ctx),
            "the click opened the combo's list"
        );
        window.notch(window.combo_rect.center(), true);
        assert_eq!(window.selected, 1, "the open combo's selection stays");
    }

    // A delayed step has to ask for the frame it waits on, as a step's
    // rest does (`a_step_asks_for_another_frame`): egui asks for repaints
    // while it smooths the notch's scroll delta, the same on every frame,
    // so the frame inside the delay is held against the resting frame
    // after the step — only the wheel code's ask makes it ask for more.
    // ST-WHEEL-04
    #[test]
    fn a_notch_takes_the_keyboard_from_a_field_and_steps_two_frames_later() {
        let mut window = Window::new();
        let repaints = count_repaint_requests(&window.ctx);
        assert_no_repaint_without_wheel(&mut window);
        for events in click_at(window.field_rect.center()) {
            window.frame(events);
        }
        let field_focused = |window: &Window| window.ctx.memory(|m| m.has_focus(window.field_id));
        assert!(
            field_focused(&window),
            "premise: the field holds the keyboard"
        );
        let at = window.drag_rect.center();
        window.frame(wheel_notch_at(at, true));
        assert!(!field_focused(&window), "the notch took the keyboard");
        assert_eq!(window.value, 180, "no step on the notch's frame");
        let delay_asked = repaint_requests(&mut window, &repaints);
        assert_eq!(window.value, 180, "nor on the next");
        window.frame(Vec::new());
        assert_eq!(window.value, 181, "the step comes on the frame after");
        let rest_asked = repaint_requests(&mut window, &repaints);
        assert!(
            delay_asked > rest_asked,
            "the frame inside the delay asks for the one the step comes on"
        );
        window.settle();
        assert_eq!(window.value, 181, "one notch, one step");
        assert_eq!(window.offset, 0.0);
    }

    // The Squad table does this: it holds the keyboard whenever no widget does.
    // ST-WHEEL-08
    #[test]
    fn a_notch_steps_beside_a_view_that_takes_the_keyboard_back_at_once() {
        let mut window = Window::new();
        let at = window.drag_rect.center();
        let two_notches = vec![
            egui::Event::PointerMoved(at),
            wheel(egui::MouseWheelUnit::Line, 2.0),
        ];
        let frame = |window: &mut Window, events| {
            window.frame(events);
            let taken = window.ctx.memory(|memory| memory.focused()).is_none();
            window
                .ctx
                .memory_mut(|memory| memory.request_focus(window.field_id));
            (window.value, taken)
        };
        frame(&mut window, Vec::new());
        assert_eq!(
            frame(&mut window, Vec::new()),
            (180, false),
            "premise: the keyboard is held as a frame begins"
        );
        let values: Vec<(u8, bool)> = std::iter::once(two_notches)
            .chain(std::iter::repeat_n(Vec::new(), 7))
            .map(|events| frame(&mut window, events))
            .collect();
        assert_eq!(
            values,
            [
                (180, true),
                (180, false),
                (181, false),
                (181, true),
                (181, false),
                (182, false),
                (182, false),
                (182, false),
            ],
            "the value, and whether the notch took the keyboard, a frame each"
        );
    }

    // The stepped control itself in typing mode leaves it, and
    // the step lands on the value typed. egui's drag value commits each
    // keystroke while typing, so the typed value holds before the notch.
    // ST-WHEEL-04
    #[test]
    fn a_notch_over_a_drag_value_being_typed_in_ends_typing_then_steps() {
        let mut window = Window::new();
        let at = window.drag_rect.center();
        for events in click_at(at) {
            window.frame(events);
        }
        // The field was never clicked: whatever holds the keyboard is the
        // drag value.
        let typing = |window: &Window| window.ctx.memory(|m| m.focused()).is_some();
        assert!(typing(&window), "premise: the click started typing");
        window.frame(vec![egui::Event::Text("200".to_owned())]);
        assert_eq!(window.value, 200, "premise: the typed value took");
        window.frame(wheel_notch_at(at, true));
        assert!(!typing(&window), "the notch ended typing");
        assert_eq!(window.value, 200, "no step on the notch's frame");
        window.frame(Vec::new());
        assert_eq!(window.value, 200, "nor on the next");
        window.frame(Vec::new());
        assert_eq!(window.value, 201, "then the step");
        window.settle();
        assert_eq!(window.value, 201, "one notch, one step");
        assert_eq!(window.offset, 0.0);
    }

    // ST-WHEEL-06
    #[test]
    fn the_invert_switch_turns_only_the_number_boxes_steps() {
        let mut window = Window::new();
        set_inverted(&window.ctx, true);
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 181, "a notch down takes one more");
        window.notch(window.drag_rect.center(), true);
        assert_eq!(window.value, 180, "a notch up takes one less");
        window.notch(window.combo_rect.center(), false);
        assert_eq!(
            window.selected, 2,
            "a notch down takes the item below, as with the switch off"
        );
        set_inverted(&window.ctx, false);
        window.notch(window.drag_rect.center(), false);
        assert_eq!(window.value, 179, "the switch off, a notch down steps down");
        // A turn over the empty space scrolls the pane by the same amount
        // either way.
        let line = window
            .ctx
            .options(|options| options.input_options.line_scroll_speed);
        window.notch(window.empty_rect.center(), false);
        let scrolled_off = window.offset;
        assert!(
            (scrolled_off - line).abs() < 0.5,
            "the pane took the turn: offset {scrolled_off}"
        );
        set_inverted(&window.ctx, true);
        window.notch(window.empty_rect.center(), false);
        assert!(
            (window.offset - scrolled_off - line).abs() < 0.5,
            "the same scroll with the switch on: offset {}",
            window.offset
        );
    }

    // ST-WHEEL-07
    #[test]
    fn an_arrow_press_steps_the_drag_value_being_typed_by_one() {
        let mut window = Window::new();
        for events in click_at(window.drag_rect.center()) {
            window.frame(events);
        }
        // The settle frame lets the field's edit install its key filter,
        // which keeps the arrows for itself.
        window.frame(Vec::new());
        assert!(
            window.ctx.egui_wants_keyboard_input(),
            "premise: the drag value holds the keyboard"
        );
        window.frame(vec![press(egui::Key::ArrowUp)]);
        assert_eq!(window.value, 181, "one ArrowUp added one");
        window.frame(vec![press(egui::Key::ArrowDown)]);
        window.frame(vec![press(egui::Key::ArrowDown)]);
        assert_eq!(window.value, 179, "two ArrowDowns took two");
        window.value = 255;
        window.frame(Vec::new());
        window.frame(vec![press(egui::Key::ArrowUp)]);
        assert_eq!(window.value, 255, "at 255 an ArrowUp stays 255");
    }

    #[test]
    fn a_touchpads_small_deltas_step_once_per_notchs_worth() {
        let mut window = Window::new();
        let at = window.drag_rect.center();
        for index in 0..10 {
            assert_eq!(
                window.value, 180,
                "no step before 50 points: {index} deltas"
            );
            window.frame(vec![
                egui::Event::PointerMoved(at),
                wheel(egui::MouseWheelUnit::Point, 5.0),
            ]);
        }
        assert_eq!(window.value, 181, "ten deltas of 5 points step once");
        window.settle();
        assert_eq!(window.value, 181);
        assert_eq!(window.offset, 0.0);
    }

    #[test]
    fn a_choice_steps_to_its_neighbour_and_stops_at_the_ends() {
        assert_eq!(step_choice(["a", "b", "c"], &"b", 1), Some("a"));
        assert_eq!(step_choice(["a", "b", "c"], &"b", -1), Some("c"));
        assert_eq!(step_choice(["a", "b", "c"], &"a", 1), None);
        assert_eq!(step_choice(["a", "b", "c"], &"c", -1), None);
        assert_eq!(step_choice(["a", "b", "c"], &"a", -5), Some("c"));
        assert_eq!(step_choice(["a", "b", "c"], &"b", 0), None);
        assert_eq!(step_choice(["a", "b", "c"], &"z", 1), None);
    }

    #[test]
    fn a_choice_with_no_step_never_reads_the_list() {
        let collect = || -> Option<u8> { panic!("iterated") };
        assert_eq!(step_choice(std::iter::from_fn(collect), &0, 0), None);
        assert_eq!(cycle_choice(std::iter::from_fn(collect), &0, 0), None);
    }

    #[test]
    fn a_toggle_choice_cycles_round_the_ends() {
        assert_eq!(cycle_choice(["a", "b", "c"], &"a", 1), Some("c"));
        assert_eq!(cycle_choice(["a", "b", "c"], &"c", -1), Some("a"));
        assert_eq!(cycle_choice(["a", "b", "c"], &"b", 1), Some("a"));
        assert_eq!(cycle_choice(["a", "b", "c"], &"b", 0), None);
        assert_eq!(cycle_choice(["a", "b", "c"], &"z", 1), None);
        assert_eq!(cycle_choice([false, true], &true, -1), Some(false));
    }

    #[test]
    fn a_number_steps_by_one_inside_its_range() {
        let mut value = 7u8;
        assert!(step_number(&mut value, 1, 0..=8));
        assert_eq!(value, 8);
        assert!(!step_number(&mut value, 1, 0..=8), "the top holds");
        assert_eq!(value, 8);
        assert!(step_number(&mut value, -3, 0..=8));
        assert_eq!(value, 5);
        let mut past = 48u8;
        assert!(
            step_number(&mut past, -1, 0..=20),
            "a value past the range lands in it"
        );
        assert_eq!(past, 20);
        let mut percent = 50.0f64;
        assert!(step_number(&mut percent, 1, 0.1..=100.0));
        assert_eq!(percent, 51.0);
        let mut zero = 0u8;
        assert!(!step_number(&mut zero, 0, 0..=8));
    }

    /// Counts the repaint requests egui sees, one per `request_repaint*`
    /// call, so a test can tell a request the wheel code made from the one
    /// egui makes for a frame that carried input.
    fn count_repaint_requests(
        ctx: &egui::Context,
    ) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = count.clone();
        ctx.set_repaint_observer(Box::new(move |_| {
            counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }));
        count
    }

    /// One frame with no input on `window`, returning the repaint
    /// requests it made.
    fn repaint_requests(window: &mut Window, repaints: &std::sync::atomic::AtomicUsize) -> usize {
        let before = repaints.load(std::sync::atomic::Ordering::Relaxed);
        window.frame(Vec::new());
        repaints.load(std::sync::atomic::Ordering::Relaxed) - before
    }

    /// Asserts no repaint is asked for on a frame with the pointer over the
    /// drag value and no wheel: a resting pointer asks for nothing, the
    /// premise for comparing two wheel frames. The pointer stays where the
    /// move left it.
    fn assert_no_repaint_without_wheel(window: &mut Window) {
        window.frame(vec![egui::Event::PointerMoved(window.drag_rect.center())]);
        window.settle();
        assert!(
            !window.ctx.has_requested_repaint(),
            "premise: the pointer over the control with no wheel asks for no repaint"
        );
    }

    // A notch that steps the control has to ask for the frame the rest of
    // a fast turn comes on: the frame that steps asks for more repaints
    // than the rest frame after it, egui's own asks being the same on
    // both.
    #[test]
    fn a_step_asks_for_another_frame() {
        let mut window = Window::new();
        let repaints = count_repaint_requests(&window.ctx);
        assert_no_repaint_without_wheel(&mut window);
        let at = window.drag_rect.center();
        window.frame(vec![
            egui::Event::PointerMoved(at),
            wheel(egui::MouseWheelUnit::Line, -3.0),
        ]);
        assert_eq!(window.value, 179, "premise: the first notch stepped");
        window.frame(Vec::new());
        assert_eq!(window.value, 178, "the turn's rest keeps stepping");
        let step_asked = repaint_requests(&mut window, &repaints);
        assert_eq!(window.value, 177, "the last of the rest stepped");
        let rest_asked = repaint_requests(&mut window, &repaints);
        assert!(
            step_asked > rest_asked,
            "a frame that steps asks for another"
        );
        window.settle();
    }
}

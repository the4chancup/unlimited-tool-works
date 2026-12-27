//! The team view (the draft's `teamView`): the selected team's id and name
//! with its colours as the title, one row holding the name, short name and colours
//! 1-2 fields (the former team bar's pairs), the manager and stadium IDs
//! and the `Kit slots…` button opening the kit slot assignments in a
//! dialog, then the Tactics editor. Every control edits a copy of the
//! team's entry and,
//! when it changes, pushes it with `Session::edit_team` under the control's
//! `egui::Id` (the undo stack's merge key, as `info_strip.rs` does). A
//! field the version does not store is drawn disabled in its place, its
//! tooltip naming the first version that has it (the kit slots PES 17
//! alone has); a value the save holds outside a control's range shows as
//! stored and changes only when edited (the Abilities rule: drawing never
//! edits).

use std::ops::RangeInclusive;

use pes_savefile::model::names::team_text_fits;
use pes_savefile::model::{TeamColor, TeamEntry, channel_to_show, channel_to_store};
use pes_savefile::schema::fields::{TeamField, TeamText};
use pes_savefile::schema::{VersionSchema, first_version_with_team, schema_for};
use pes_version::PesVersion;
use studio_core::widgets::{
    FIELD_SPACING, add_enabled_ui, modal, modal_body_min_width, modal_buttons, number_arrows,
    number_box, number_wheel_steps, step_number, text_box,
};

use crate::session::Session;
use crate::view::abilities::{gated_label, gated_number};
use crate::view::{SaveView, edit_team, info_strip, selected_team, tactics};

/// One unit of the header's row: a label with its field, or the button.
#[derive(Debug, Clone, Copy)]
pub(super) enum HeaderUnit {
    /// The `Name` pair.
    Name,
    /// The `Short name` pair.
    Short,
    /// `Color 1` (0) or `Color 2` (1), its picker and stored numbers.
    Colour(usize),
    /// The `Manager ID` pair.
    Manager,
    /// The `Stadium ID` pair.
    Stadium,
    /// The `Kit slots…` button.
    KitSlots,
}

/// The header's units in their order, each with its claimed width on the
/// row, measured once in a headless frame at 1600 x 1400 (each unit's
/// drawn `min_rect` width; the widths are fixed, a longer team name
/// changes nothing), each unit one `allocate_ui` at its claim.
pub(super) const TEAM_ROW: [(HeaderUnit, f32); 7] = [
    (HeaderUnit::Name, 182.0),
    (HeaderUnit::Short, 113.5),
    (HeaderUnit::Colour(0), 126.5),
    (HeaderUnit::Colour(1), 126.5),
    (HeaderUnit::Manager, 114.5),
    (HeaderUnit::Stadium, 111.0),
    (HeaderUnit::KitSlots, 64.0),
];
/// A space at the body size: the gap the draft's text leaves between a
/// colour's label, picker and numbers, and between an id's label and its
/// box.
pub(super) const SPACE_GAP: f32 = 3.0;
/// The padding on each side of the draft's id cells (the Manager and
/// Stadium IDs are cells of one grid there).
const ID_CELL_PADDING: f32 = 4.0;
/// The width of an id's box: the draft's `.info-grid` number box (egui's
/// own is 40). The number control and its disabled stand-in both take
/// their width from `interact_size`, so the id units set it.
const ID_BOX_WIDTH: f32 = 46.0;
/// The width of every Kit slots box, Number and Bound team ID alike: six
/// digits (the largest bound team ID, 262143) in the number boxes' font,
/// 42.7 points, and the box's 4-point padding either side, rounded up.
const KIT_BOX_WIDTH: f32 = 51.0;
/// The fields' row's height: the draft's row stands 24 (the name row's own
/// margin and the id cells' padding around its 18-point controls, centred).
const FIELDS_ROW_H: f32 = 24.0;
/// The room under the fields' row before the Tactics bars, now that no
/// line parts them (the draft's `margin-bottom` on the row): the draft's
/// 8 — the screens moved down to stand level with the player list, so 9
/// would take the Tactics' bottom past the pane's.
const UNDER_FIELDS: f32 = 8.0;

/// The room the id cells' padding adds before `unit`, past the row's gap
/// `row_gap`: 12 from the colours to Manager ID, 8 between the two cells
/// (their padding alone, no row gap) and 12 from Stadium ID to the button.
fn id_cell_padding_before(unit: HeaderUnit, row_gap: f32) -> f32 {
    match unit {
        HeaderUnit::Name | HeaderUnit::Short | HeaderUnit::Colour(_) => 0.0,
        HeaderUnit::Manager | HeaderUnit::KitSlots => ID_CELL_PADDING,
        HeaderUnit::Stadium => 2.0 * ID_CELL_PADDING - row_gap,
    }
}

/// The gap between the parts of `unit`: the row's gap `row_gap` between
/// the Name and Short labels and their boxes (the draft lays those out as
/// units of the row), a space inside a colour or an id.
fn parts_gap(unit: HeaderUnit, row_gap: f32) -> f32 {
    match unit {
        HeaderUnit::Name | HeaderUnit::Short | HeaderUnit::KitSlots => row_gap,
        HeaderUnit::Colour(_) | HeaderUnit::Manager | HeaderUnit::Stadium => SPACE_GAP,
    }
}

/// The view's name field (the title already says it is the team's).
pub(super) const TEAM_LABEL: &str = "Name";
/// The view's Short name field.
pub(super) const SHORT_LABEL: &str = "Short name";
/// The two colours' labels.
pub(super) const COLOUR_LABELS: [&str; 2] = ["Color 1", "Color 2"];
/// The view's Manager ID field.
pub(super) const MANAGER_LABEL: &str = "Manager ID";
/// The view's Stadium ID field.
pub(super) const STADIUM_LABEL: &str = "Stadium ID";
/// The `Kit slots…` button.
pub(super) const KIT_SLOTS_LABEL: &str = "Kit slots\u{2026}";
/// A kit slot's Number field.
pub(super) const KIT_NUMBER_LABEL: &str = "Number";
/// A kit slot's bound team field.
pub(super) const BOUND_TEAM_LABEL: &str = "Bound team ID";

/// The team view for the selected team: the title's row (the screens'
/// toggle, then `<id> <name>`), one row holding the name, short name and
/// colour pairs, the manager and stadium IDs and the `Kit slots…` button,
/// then the Tactics editor. Nothing when the selection names no team of
/// the save.
pub(crate) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    let Some((team_id, version, team)) = selected_team(view) else {
        return;
    };
    let generation = view.generation;
    let schema = schema_for(version);
    // Every widget id under the view is the team's within this open: a
    // text field's undo history, a DragValue's in-progress edit, a combo's
    // popup and the pickers' state never cross teams — nor saves (the
    // `generation` half), nor the player view's, the kind in the salt (a
    // save outside 4cc conventions can give a rostered player a team's
    // id). The session is re-taken per unit so the Tactics editor can
    // borrow the whole view.
    ui.push_id(("team", generation, team_id), |ui| {
        info_strip::view_title(ui, view, team_id, &team.name);
        // The fields, the ids and the button on one row, since the Tactics
        // editor below needs the height, each unit one `allocate_ui` at its
        // claim, the controls centred on the row's height (a horizontal's
        // own is only an `interact_size`). The pane is never narrower than
        // the row (a narrower window scales the whole UI down instead), so
        // it never wraps. `advance_cursor_after_rect` claims the row's
        // height under the controls: the child ui's own min_rect is only
        // the units'.
        let row = egui::Rect::from_min_size(
            ui.cursor().min,
            egui::vec2(ui.available_width(), FIELDS_ROW_H),
        );
        let mut open_kit_slots = false;
        ui.allocate_ui_with_layout(
            row.size(),
            egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(false),
            |ui| {
                let row_gap = ui.spacing().item_spacing.x;
                for (unit, width) in TEAM_ROW {
                    ui.add_space(id_cell_padding_before(unit, row_gap));
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = parts_gap(unit, row_gap);
                            let Some(session) = view.session.as_mut() else {
                                return;
                            };
                            match unit {
                                HeaderUnit::Name => name_pair(ui, session, team_id, version, &team),
                                HeaderUnit::Short => {
                                    short_pair(ui, session, team_id, version, &team)
                                }
                                HeaderUnit::Colour(index) => {
                                    colour_unit(ui, session, team_id, &team, index);
                                }
                                HeaderUnit::Manager => {
                                    manager_unit(ui, session, team_id, schema, &team)
                                }
                                HeaderUnit::Stadium => {
                                    stadium_unit(ui, session, team_id, schema, &team)
                                }
                                HeaderUnit::KitSlots => {
                                    if ui
                                        .button(KIT_SLOTS_LABEL)
                                        .on_hover_text("The kit slot assignments, rarely edited")
                                        .clicked()
                                    {
                                        open_kit_slots = true;
                                    }
                                }
                            }
                        },
                    );
                }
            },
        );
        ui.advance_cursor_after_rect(row);
        if open_kit_slots {
            view.kit_slots = Some(team_id);
        }
        // The row keeps `UNDER_FIELDS` under it before the Tactics bars:
        // the item spacing and the rest added to it.
        ui.add_space(UNDER_FIELDS - ui.spacing().item_spacing.y);
        tactics::show(ui, view);
    });
}

/// The Kit slot assignments dialog while `view.kit_slots` names its team
/// (the draft's `dlgKitSlots`): the assignments' rows in a modal, or the
/// sentence a version without them gets; Close or Escape closes.
pub(crate) fn kit_slots_dialog(ui: &mut egui::Ui, view: &mut SaveView) {
    let Some(team_id) = view.kit_slots else {
        return;
    };
    let Some(session) = view.session.as_mut() else {
        return;
    };
    let (version, team) = match session.file().team(team_id) {
        Some(team) => (session.file().version(), team.clone()),
        None => return,
    };
    let schema = schema_for(version);
    let mut close = false;
    // The rows' widget ids are the team's within this open, as the view's
    // are.
    let generation = view.generation;
    let id = egui::Id::unique("save_editor_kit_slots");
    let response = modal(ui.ctx(), id, "Kit slot assignments", |ui| {
        ui.push_id(("team", generation, team_id), |ui| {
            kit_slots(ui, session, team_id, schema, &team);
        });
        modal_buttons(ui, |ui| {
            if ui.button("Close").clicked() {
                close = true;
            }
        });
    });
    if close || response.should_close() {
        view.kit_slots = None;
    }
}

/// The name field's unit (the draft's `teamFields` pair), its colour codes
/// spelled as the info strip's Name field spells them. A keystroke
/// `team_text_fits` refuses, measured on the name as stored, is not taken —
/// the field shows the stored text again next frame, that field's rule. A
/// changed name sets the name flag.
fn name_pair(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    version: PesVersion,
    team: &TeamEntry,
) {
    ui.label(TEAM_LABEL);
    let mut shown = info_strip::shown_name(&team.name);
    // `add_sized` allocates the width itself: the field keeps its own 140
    // (the draft's `#team-name`) whatever the wrapped row offers it.
    let response = ui.add_sized(
        [140.0, ui.spacing().interact_size.y],
        text_box(egui::TextEdit::singleline(&mut shown).desired_width(140.0)),
    );
    let name = info_strip::typed_name(&shown);
    if response.changed() && team_text_fits(version, TeamText::Name, &name) {
        edit_team(session, team_id, response.id.value(), |team| {
            team.name = name;
            team.edit_flags.name = true;
        });
    }
}

/// The short-name field's unit: upper-cased as typed and holding at most
/// three letters (the cap the draft's short-name field enforced; the
/// codec's four-byte field is unterminated and would take a fourth). A
/// change sets the name flag and, on PES 15, the short-name flag too.
fn short_pair(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    version: PesVersion,
    team: &TeamEntry,
) {
    ui.label(SHORT_LABEL);
    let mut short = team.short_name.clone();
    // The same `add_sized` allocation as the name field's above (the
    // draft's 40-point `#team-short`); `char_limit` is the draft's
    // `maxlength: 3`: a fourth character never enters the box.
    let response = ui.add_sized(
        [40.0, ui.spacing().interact_size.y],
        text_box(
            egui::TextEdit::singleline(&mut short)
                .desired_width(40.0)
                .char_limit(3),
        ),
    );
    if response.changed() {
        let upper = short.to_uppercase();
        if upper.chars().count() <= 3 && team_text_fits(version, TeamText::ShortName, &upper) {
            edit_team(session, team_id, response.id.value(), |team| {
                team.short_name = upper;
                team.edit_flags.name = true;
                if team.edit_flags.short_name.is_some() {
                    team.edit_flags.short_name = Some(true);
                }
            });
        }
    }
}

/// One team colour's unit (PES 17+): `color_tools`' picker with no
/// suggestions, the stored 6-bit channels shown as 8 bits and back
/// (`channel_to_show`/`channel_to_store`), its R, G and B fields
/// counting to 63 as the game's Create Colour editor shows them, and the
/// stored channels beside it (`format_rgb`), which follow a drag in the
/// picker as the swatch does. On PES 15/16 the pair draws
/// disabled with the `PES NN+` tooltip, in the same place.
fn colour_unit(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    team: &TeamEntry,
    index: usize,
) {
    if team.colors.is_some() {
        ui.label(COLOUR_LABELS[index]);
    } else {
        gated_label(
            ui,
            COLOUR_LABELS[index],
            gating_tooltip([TeamField::Color1Red, TeamField::Color2Red][index]),
        );
    }
    match &team.colors {
        Some(colors) => {
            let mut shown = [
                channel_to_show(colors[index].red),
                channel_to_show(colors[index].green),
                channel_to_show(colors[index].blue),
            ];
            let out =
                color_tools::picker::color_field(ui, ("team colour", index), &mut shown, &[], 63);
            if out.changed {
                let stored = TeamColor {
                    red: channel_to_store(shown[0]),
                    green: channel_to_store(shown[1]),
                    blue: channel_to_store(shown[2]),
                };
                edit_team(session, team_id, out.response.id.value(), |team| {
                    team.colors
                        .as_mut()
                        .expect("the field is drawn only on a version that stores it")[index] =
                        stored;
                });
            }
            // `colors` still holds the value from before this frame's
            // edit, so the numbers come from the picker: the colour under
            // the pointer during a drag, else `shown`, either narrowed to
            // the channels the save stores.
            let shown = out.candidate.unwrap_or(shown);
            ui.label(
                egui::RichText::new(format_rgb(shown.map(channel_to_store)))
                    .monospace()
                    .weak(),
            );
        }
        None => {
            add_enabled_ui(ui, false, |ui| {
                color_tools::picker::color_field(
                    ui,
                    ("team colour", index),
                    &mut [0, 0, 0],
                    &[],
                    63,
                );
                // `Sense::CLICK` sends the numbers through the widget
                // colours the scope dims, as `gated_label` sends a
                // field's label.
                ui.add(
                    egui::Label::new(egui::RichText::new(format_rgb([0, 0, 0])).monospace())
                        .sense(egui::Sense::CLICK),
                );
            })
            .response
            .on_disabled_hover_text(gating_tooltip(
                [TeamField::Color1Red, TeamField::Color2Red][index],
            ));
        }
    }
}

/// The manager ID pair (PES 17+, `Option` on the entry). Elsewhere the
/// pair draws disabled with the `PES NN+` tooltip, in the same place.
fn manager_unit(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    schema: &VersionSchema,
    team: &TeamEntry,
) {
    ui.spacing_mut().interact_size.x = ID_BOX_WIDTH;
    match team.manager_id {
        Some(stored) => {
            number(
                ui,
                session,
                team_id,
                MANAGER_LABEL,
                stored,
                0..=u32::try_from(field_max(schema, TeamField::ManagerId))
                    .expect("the manager id's bound fits u32"),
                |team, shown| {
                    team.manager_id = Some(shown);
                },
            );
        }
        None => {
            gated_label(ui, MANAGER_LABEL, gating_tooltip(TeamField::ManagerId));
            gated_number(ui, gating_tooltip(TeamField::ManagerId));
        }
    }
}

/// The stadium ID pair (`Option` on the entry, which every version
/// fills): a changed stadium ID sets the stadium flag where the version
/// has it (PES 20/21). A `None` draws the pair disabled with the
/// `PES NN+` tooltip, in the same place, as the manager ID does.
fn stadium_unit(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    schema: &VersionSchema,
    team: &TeamEntry,
) {
    ui.spacing_mut().interact_size.x = ID_BOX_WIDTH;
    match team.stadium_id {
        Some(stored) => {
            number(
                ui,
                session,
                team_id,
                STADIUM_LABEL,
                stored,
                0..=u16::try_from(field_max(schema, TeamField::StadiumId))
                    .expect("the stadium id's bound fits u16"),
                |team, shown| {
                    team.stadium_id = Some(shown);
                    if team.edit_flags.stadium.is_some() {
                        team.edit_flags.stadium = Some(true);
                    }
                },
            );
        }
        None => {
            ui.label(STADIUM_LABEL);
            gated_number(ui, gating_tooltip(TeamField::StadiumId));
        }
    }
}

/// The ten kit slot rows (PES 17 only): each its Number (the stored `u8`)
/// and Bound team ID, drawn as `binding / 64` and written as
/// `id * 64 + binding % 64` (the low bits kept as stored). Either edit sets
/// the strip flag where the version has it (PES 17 alone, so `Some`), as
/// the stadium edit sets its own. Elsewhere the draft's no-records line,
/// its tooltip naming PES 17 only.
fn kit_slots(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    schema: &VersionSchema,
    team: &TeamEntry,
) {
    let Some(slots) = &team.kit_slots else {
        ui.weak("(this version does not store kit slots)")
            .on_hover_text("PES 17 only");
        return;
    };
    // The binding field's bit width gives the bound id's top (`binding` is
    // the id x 0x40, so the shown id runs to a sixty-fourth of the field's
    // own top).
    let bound_max = schema
        .team
        .max_value(TeamField::KitSlotTeam(0))
        .expect("the kit slots are drawn only where they are stored")
        / 64;
    // Every box one width, so the rows line up and a box does not widen
    // from a 3-digit value to a 6-digit one. The heads name the two value
    // columns once, over their boxes (`labelled_by` keeps each box findable
    // by its column's name); the Slot labels stay left. The grid spans the
    // dialog's body (`modal_body_min_width`), shared as a browser shares the
    // draft's `width:100%` table: each column its widest cell (the Slot
    // labels, a head or a box) plus the cells' padding, all scaled up to the
    // body's width. Equal value columns would stand the Number box 14
    // points left of the draft's. The grid's gap stands for the padding,
    // half of it before the Slot labels; each value cell's widget is centred.
    ui.spacing_mut().interact_size.x = KIT_BOX_WIDTH;
    let gap = ui.spacing().item_spacing.x;
    let natural = [
        text_width(ui, &format!("Slot {}", slots.len())),
        text_width(ui, KIT_NUMBER_LABEL).max(KIT_BOX_WIDTH),
        text_width(ui, BOUND_TEAM_LABEL).max(KIT_BOX_WIDTH),
    ];
    let scale = modal_body_min_width(ui.style()) / natural.iter().map(|n| n + gap).sum::<f32>();
    let [slot_width, number_width, bound_width] = natural.map(|n| (n + gap) * scale - gap);
    let slot_cell = |ui: &mut egui::Ui, label: &str| {
        padded_cell(
            ui,
            gap / 2.0,
            slot_width + gap / 2.0,
            text_width(ui, label),
            |ui| ui.weak(label),
        )
    };
    egui::Grid::new("team kit slots")
        .min_col_width(0.0)
        .spacing(egui::vec2(gap, FIELD_SPACING))
        .show(ui, |ui| {
            // The head row's empty Slot cell (the draft's `<td></td>`):
            // without it the Number head takes the Slot column.
            ui.allocate_space(egui::vec2(0.0, 0.0));
            let number_head =
                centred_cell(ui, number_width, text_width(ui, KIT_NUMBER_LABEL), |ui| {
                    ui.weak(KIT_NUMBER_LABEL)
                });
            let bound_head =
                centred_cell(ui, bound_width, text_width(ui, BOUND_TEAM_LABEL), |ui| {
                    ui.weak(BOUND_TEAM_LABEL)
                });
            ui.end_row();
            for (index, kit) in slots.iter().enumerate() {
                slot_cell(ui, &format!("Slot {}", index + 1));
                let low = kit.binding % 64;
                centred_cell(ui, number_width, KIT_BOX_WIDTH, |ui| {
                    number_field(
                        ui,
                        session,
                        team_id,
                        kit.number,
                        0..=u8::MAX,
                        move |team, shown| {
                            team.kit_slots
                                .as_mut()
                                .expect("the kit slots exist on PES 17")[index]
                                .number = shown;
                            if team.edit_flags.strip.is_some() {
                                team.edit_flags.strip = Some(true);
                            }
                        },
                    )
                })
                .labelled_by(number_head.id);
                centred_cell(ui, bound_width, KIT_BOX_WIDTH, |ui| {
                    number_field(
                        ui,
                        session,
                        team_id,
                        kit.binding / 64,
                        0..=u32::try_from(bound_max).expect("the binding's bound fits u32"),
                        move |team, shown| {
                            team.kit_slots
                                .as_mut()
                                .expect("the kit slots exist on PES 17")[index]
                                .binding = shown * 64 + low;
                            if team.edit_flags.strip.is_some() {
                                team.edit_flags.strip = Some(true);
                            }
                        },
                    )
                })
                .labelled_by(bound_head.id);
                ui.end_row();
            }
        });
}

/// `text`'s width in the body's font, for centring it in a kit slots'
/// column.
fn text_width(ui: &egui::Ui, text: &str) -> f32 {
    egui::WidgetText::from(text)
        .into_galley(ui, None, f32::INFINITY, egui::FontSelection::Default)
        .size()
        .x
}

/// `add`'s `widget`-point-wide widget centred in a `width`-point cell of
/// the kit slots' grid.
fn centred_cell(
    ui: &mut egui::Ui,
    width: f32,
    widget: f32,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    padded_cell(ui, ((width - widget) * 0.5).max(0.0), width, widget, add)
}

/// `add`'s `widget`-point-wide widget `left` points into a `width`-point
/// cell of the kit slots' grid: the pads make the cell `width` wide — the
/// column's share — while the widget keeps its own width inside it.
fn padded_cell(
    ui: &mut egui::Ui,
    left: f32,
    width: f32,
    widget: f32,
    add: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(left);
        let response = add(ui);
        ui.add_space((width - widget - left).max(0.0));
        response
    })
    .inner
}

/// The biggest value `schema`'s team record stores in `field`
/// (`2^width - 1`, the codec's `ValueTooWide` bound): the range the view's
/// number controls take; called only where the entry holds `Some`.
fn field_max(schema: &VersionSchema, field: TeamField) -> u64 {
    schema
        .team
        .max_value(field)
        .expect("the field is stored by this version")
}

/// `stored`'s channels, red, green and blue, as the game's Create Colour
/// editor counts them, each padded to two places so the text keeps one
/// width while a colour is picked — no letters, since with them the
/// fields' row is too wide for the `Kit slots…` button at the default
/// pane.
pub(super) fn format_rgb(stored: [u8; 3]) -> String {
    format!("{:>2} {:>2} {:>2}", stored[0], stored[1], stored[2])
}

/// A `label`/`DragValue` pair over `shown` in `range`; on a change `store`
/// writes the shown value into the team's entry through `edit_team` (the
/// widget's id as the undo merge key). `clamp_existing_to_range` stays
/// off: a stored value past the range draws as stored, never clamped on
/// sight.
fn number<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    label: impl Into<egui::WidgetText>,
    shown: T,
    range: RangeInclusive<T>,
    store: impl FnOnce(&mut TeamEntry, T),
) {
    ui.label(label);
    number_field(ui, session, team_id, shown, range, store);
}

/// `number`'s box alone, for a caller drawing the label itself (the kit
/// slots' grid heads name their column once, over the boxes).
fn number_field<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    session: &mut Session,
    team_id: u32,
    shown: T,
    range: RangeInclusive<T>,
    store: impl FnOnce(&mut TeamEntry, T),
) -> egui::Response {
    let mut shown = shown;
    let mut response = number_arrows(ui, &mut shown, range.clone(), |ui, value| {
        ui.add(number_box(
            egui::DragValue::new(value)
                .range(range.clone())
                .clamp_existing_to_range(false),
        ))
    });
    if step_number(&mut shown, number_wheel_steps(ui, &response), range) {
        response.mark_changed();
    }
    if response.changed() {
        edit_team(session, team_id, response.id.value(), |team| {
            store(team, shown);
        });
    }
    response
}

/// The tooltip naming the first version that stores `field` (`PES NN+`):
/// `abilities`' `gating_tooltip` for team-record fields.
fn gating_tooltip(field: TeamField) -> String {
    format!(
        "PES {}+",
        first_version_with_team(field)
            .expect("a gated field is stored by some version")
            .number()
    )
}

//! The player view's three columns (the draft's `playerView`/`.pcols`):
//! every panel a `Frame::group` as the Appearance screen's groups are,
//! the frames spanning the pane as theirs do — General info
//! (`info_strip::general`), Main stats (`info_strip::main_stats`,
//! Captain in its title's row) and Playable positions in the
//! first column, its width what the fixed columns leave; Skills with the
//! Cards used badge in its header row, the ruleset's apart cards (its
//! `tricks` group, else the skills its rules make free for him) and COM
//! playing styles in the second, its width its cards'; the 25 ability
//! stats in the third, its width theirs — `COLUMN_GAP` apart, the first
//! frames' tops where the Appearance screen's first groups' stand, the
//! columns ending on one line with each last frame running down to the
//! tallest's bottom. Star and playing attitude sit on the Appearance
//! screen, in its Presentation group
//! (`appearance::fields::PRESENTATION_STATS`); the quick actions sit under
//! the player list (`quick_actions`).
//! Every control edits a copy of each selected player's entry and, when it
//! changes, pushes it with `Session::edit_player` under the control's
//! `egui::Id` value — under a group, every selected row's entry as one
//! undo step (`edit_players`), as `info_strip.rs` does; General info's
//! Shirt number and Main stats' Captain write the team's entry instead
//! (`edit_team`). Edit flags are not touched. A field
//! the save's version does not store is drawn in its place disabled with
//! a `PES NN+` tooltip naming the first version that has it.

use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;

use aatf::TeamView;
use egui::emath::GuiRounding as _;
use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::labels::{
    self, ABILITY_STATS, FOOT, PLAYABLE_POSITIONS, POSITIONS, stat_name, title_case,
};
use pes_savefile::model::{PlayerEntry, PlayerPositions, PlayerSkills, PlayerStats};
use pes_savefile::schema::fields::{ABILITY_FIELDS, PlayerField};
use pes_savefile::schema::first_version_with;
use pes_version::PesVersion;
use studio_core::widgets::{
    FIELD_SPACING, add_enabled, number_arrows, number_box, number_box_look, number_wheel_steps,
    resting_edge, step_number,
};
use team_widgets::cards;
use team_widgets::pitch::POSITION_ROWS;
use team_widgets::violations::Wording;

use crate::session::Session;
use crate::view::group_frame::{GROUP_GAP, stretch_to};
use crate::view::group_locks::GroupLocks;
use crate::view::worker::{Pending, WorkerResult};
use crate::view::{
    ActiveRules, BadgeKey, OwnBadge, Refusal, SaveView, edit_players, edit_team, group_on,
    info_strip, live_marks, member_ids, selected_members, selected_player,
};

/// The Main stats panel's registered-position combo.
pub(super) const REGISTERED_POSITION_LABEL: &str = "Registered position";
/// The Main stats panel's playing-style combo.
pub(super) const PLAYING_STYLE_LABEL: &str = "Playing style";
/// The Main stats panel's `Left | Right` toggle for the stronger foot.
pub(super) const STRONGER_FOOT_LABEL: &str = "Stronger foot";
/// The Main stats panel's `Left | Right` toggle for the stronger hand.
pub(super) const STRONGER_HAND_LABEL: &str = "Stronger hand";

/// The playable positions' ratings, `(label, stored)` pairs: a stored
/// value past the table selects none of the three.
pub(super) const RATING_LABELS: [(&str, u8); 3] = [("C", 0), ("B", 1), ("A", 2)];

/// The playable positions' group heading; a diff row's own label starts
/// from it (`terms::row_term`).
pub(super) const PLAYABLE_POSITIONS_LABEL: &str = "Playable positions";

/// The layout the Playable positions grid draws in (the draft's
/// `POS_LAYOUT`): the toggle under the panel's title picks one of three,
/// kept as the `positions_layout` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PositionsLayout {
    /// The pitch's five rows, each centred in the panel (the draft's
    /// `#pos-grid`).
    Pitch,
    /// The same rows starting at one left edge, the block the widest row
    /// makes centred in the panel (`#pos-grid.left`).
    Left,
    /// One position a row, front to back (`POSITION_LIST`), its label
    /// left of its C B A, the column centred (`#pos-grid.list`).
    List,
}

impl PositionsLayout {
    /// The layouts in the toggle's order.
    pub(crate) const CHOICES: [PositionsLayout; 3] = [
        PositionsLayout::Pitch,
        PositionsLayout::Left,
        PositionsLayout::List,
    ];

    /// The segment's text.
    pub(crate) fn label(self) -> &'static str {
        match self {
            PositionsLayout::Pitch => "Pitch",
            PositionsLayout::Left => "Left",
            PositionsLayout::List => "List",
        }
    }

    /// The `positions_layout` setting's spelling of the layout.
    pub(crate) fn setting(self) -> &'static str {
        match self {
            PositionsLayout::Pitch => "pitch",
            PositionsLayout::Left => "left",
            PositionsLayout::List => "list",
        }
    }

    /// The layout `setting` spells; an unknown spelling reads as `Pitch`.
    pub(crate) fn from_setting(setting: &str) -> PositionsLayout {
        match setting {
            "left" => PositionsLayout::Left,
            "list" => PositionsLayout::List,
            _ => PositionsLayout::Pitch,
        }
    }
}

/// The line a tier check's failure draws in the badge's place: it opens
/// the error in the refusal dialog (the quick actions' line's shape).
const TIER_CHECK_FAILED_LINE: &str = "Tier check failed: click to see why.";

/// Between two panels of one column (the draft's `.pcol` `gap`).
const PANEL_GAP: f32 = 8.0;
/// Between two columns (the draft's `#player-view` grid `gap`).
const COLUMN_GAP: f32 = 8.0;
/// The gap a panel's title stands above the first thing drawn under it —
/// a field's frame, a checkbox's painted square or a label row's text:
/// the team view's titles' spacing, so the two views read alike. The
/// Appearance screen's groups leave the same under their titles.
pub(super) const TITLE_GAP: f32 = 6.0;
/// The card columns' own margin under a card panel's title (the draft's
/// `.skcols` `margin-top` is 1.5, a plain content block's ~1): a card
/// panel's first checkbox stands half a point lower than the same
/// `TITLE_GAP` puts a field panel's first row.
const CARD_COLS_MARGIN: f32 = 0.5;
/// The padding of the ability stats' cells, either side of a label and
/// of a box (the draft's `stats-grid` `td`), and how far every panel's and
/// group's content stands in from its title (`inset`), so a title heads
/// its body.
pub(super) const CELL_PADDING: i8 = 6;
/// The padding of the ability stats' cells under a box (the draft's
/// `stats-grid` `td`), half of `FIELD_SPACING`.
const CELL_BOTTOM_PADDING: i8 = 3;

/// The first column's floor, which the column never goes under: General
/// info's nominal width and its inset. It binds only when a window is
/// narrowed in one step, which lays it out once at its old zoom, in a pass
/// egui discards. The pane is then too narrow for three columns, and in the
/// width the other two leave, General info's rows would ask for a negative
/// size, on which a debug build panics.
fn first_column_width() -> f32 {
    info_strip::GENERAL_WIDTH + f32::from(CELL_PADDING)
}

/// The egui memory id `show` writes the two fixed columns' measured
/// widths to each pass — Skills' then Ability stats', clamped to their
/// floors (a pass that measures different ones is discarded). General
/// info's flexible width is not stored: it is already right in the pass
/// that computes it.
pub(super) const COLUMN_WIDTHS_ID: &str = "save_editor player column widths";

/// The egui memory id `show` writes the positions grid's extra room to
/// each pass — the tallest column's bottom less the first column's own
/// bottom measured with the grid at its rows' height (a pass that
/// measures a different one is discarded). The room is known only after
/// the columns are laid out, so the grid gets it a pass late, as the
/// fixed columns' widths are.
const GRID_ROOM_ID: &str = "save_editor positions grid room";

/// The Skills column's narrowest width, and the first pass's estimate:
/// the card columns' width plus the 20 points the panel's frame and the
/// 6-point inset take around them. A grid's discarded sizing pass
/// measures narrower and must not hand the first column the room.
const SECOND_COLUMN_MIN: f32 = cards::TWO_COLUMN_WIDTH + 20.0;
/// The Ability stats column's narrowest width, and the first pass's
/// estimate: the draft's 205.1, the column's one width on every version
/// (`stat_label_width`). A grid's discarded sizing pass measures it
/// narrower, so a floor under the real width costs the frame that shows
/// a player a third pass.
const THIRD_COLUMN_MIN: f32 = 205.125;

/// Which of `PlayerSkills`' two card lists a clicked card sits in: a
/// card click's write sets that list's one flag on every member.
#[derive(Clone, Copy)]
enum CardList {
    /// `PlayerSkills::skills` (the Skills panel's and the aside panel's).
    Skills,
    /// `PlayerSkills::com_styles` (the COM playing styles panel's).
    ComStyles,
}

/// The columns for the selected player, under `info_strip`'s title: the
/// three columns side by side spanning the pane — Skills' and Ability
/// stats' the width their content needs, General info's what they leave —
/// each a `column` of framed panels `PANEL_GAP` apart and `GROUP_GAP`
/// under the title's line, `COLUMN_GAP` between columns.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(super) fn show(ui: &mut egui::Ui, view: &mut SaveView) {
    let Some((team_id, slot, player_id)) = selected_player(view) else {
        return;
    };
    let (version, positions, stats, mut skills, captain) = {
        let Some(session) = view.session.as_ref() else {
            return;
        };
        let file = session.file();
        let player = file.player(player_id).expect("the selected player");
        let team = file.team(team_id).expect("the selected team");
        (
            file.version(),
            player.positions.clone(),
            player.stats.clone(),
            player.skills.clone(),
            team.tactics.set_pieces.captain == slot,
        )
    };
    // The members a field write reaches: every selected row's player,
    // the first selected first (a row naming no player — an empty or
    // stale slot — is skipped); the selected player alone with no group.
    // Resolved before the destructure below: `selected_members` reads
    // the whole view, which `session`'s `&mut` then blocks.
    let players = member_ids(selected_members(view));
    let selected: Vec<(u32, u8)> = selected_members(view)
        .iter()
        .map(|&(team, slot, _)| (team, slot))
        .collect();
    // Every widget id under the content is the player's within this open: a
    // DragValue's in-progress edit, a combo's popup and the pickers' state
    // never cross players — nor saves, since egui keys a TextEdit's undo
    // history by widget id and the same player id of the save opened next
    // would otherwise inherit the last save's (and the undo merge keys
    // differ per player, which is right).
    let SaveView {
        session,
        rules,
        cards: badge,
        generation,
        refusal,
        live,
        live_aatf,
        live_suggestions,
        positions_layout,
        focused,
        group_locks,
        ..
    } = view;
    // Live AATF's held check while it is the selected player's team's:
    // the field crosses below read it, worded under the active rules and
    // the open save's stat names.
    let held = rules.as_ref().and_then(|active| {
        live_marks::held_violations(*live_aatf, *live_suggestions, &live.check, &active.key)
            .filter(|(id, _)| *id == team_id)
            .map(|(_, violations)| (violations, active))
    });
    // While a group is on, the fields its players do not share are
    // marked (`locks`): a number box empty and locked, a choice blank
    // and live, a card checkbox mixed — and the view carries no field
    // marks or badge: each player's own count may differ, so no one
    // player's stands on the shared view. The locks are kept in
    // `group_locks`, keyed on the session's revision as the badge's
    // cache is: `refresh_members` drops them when the members move, and
    // a revision that moved under the same members recomputes them —
    // `GroupLocks::of` reads every member's entry, too much for every
    // frame.
    let locks = if group_on(view.selected, &view.group) {
        session.as_mut().map(|session| {
            let revision = session.revision();
            if group_locks
                .as_ref()
                .is_none_or(|(kept, _)| *kept != revision)
            {
                *group_locks = Some((revision, GroupLocks::of(session, &players)));
            }
            &group_locks.as_ref().expect("kept above").1
        })
    } else {
        None
    };
    let (own_badge, panels) = match (rules.as_ref(), session.as_ref()) {
        (Some(active), Some(session)) => {
            let (own_badge, free) = own_cards(ui.ctx(), active, badge, session, &selected);
            let panels = live_marks::CardPanels::of(active.rules.ruleset(), &free);
            (own_badge, Some(panels))
        }
        _ => (None, None),
    };
    let marks = if locks.is_some() {
        None
    } else {
        held.as_ref().map(|(violations, active)| live_marks::Marks {
            violations,
            slot,
            team_id,
            wording: Wording {
                ruleset: active.rules.ruleset(),
                version,
            },
            panels: panels.as_ref(),
        })
    };
    let Some(session) = session.as_mut() else {
        return;
    };
    let generation = *generation;
    // The card a click ticked or unticked this frame: its list, its
    // index there and the new flag — a frame clicks one card at most.
    let mut card_click: Option<CardClick> = None;
    ui.push_id(("player", generation, player_id), |ui| {
        let spacing = ui.spacing().item_spacing;
        // The fixed columns' widths are the last pass's measured ones
        // (the constants when none is stored): the ability stats' grid
        // is new on a player's first frame and sizes itself in a
        // discarded pass.
        let measured: Option<[f32; 2]> = ui
            .ctx()
            .data(|data| data.get_temp(egui::Id::unique(COLUMN_WIDTHS_ID)));
        let saved = measured.unwrap_or([SECOND_COLUMN_MIN, THIRD_COLUMN_MIN]);
        // The room the grid got on the last pass (its rows' height is all
        // it asks itself): laid out over it, the rows centre in the
        // stretch like the column widths' own late pass.
        let grid_room: f32 = ui
            .ctx()
            .data(|data| data.get_temp(egui::Id::unique(GRID_ROOM_ID)))
            .unwrap_or(0.0);
        // Rounded here as `add_space` rounds it, so that what is taken back
        // below is what was drawn: an unrounded half never settles.
        let grid_lead = (grid_room / 2.0).round_ui();
        // The columns' rects before any draws — General info's takes the
        // room the fixed columns leave (the draft's `1fr`).
        let second_width = saved[0].max(SECOND_COLUMN_MIN);
        let third_width = saved[1].max(THIRD_COLUMN_MIN);
        let height = ui.available_height();
        let first_width = (ui.available_width() - 2.0 * COLUMN_GAP - second_width - third_width)
            .max(first_column_width());
        let mut left = ui.cursor().min.x;
        let top = ui.cursor().min.y;
        let mut next_rect = |width: f32| {
            let rect = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(width, height));
            left += width + COLUMN_GAP;
            rect
        };
        let first_rect = next_rect(first_width);
        let second_rect = next_rect(second_width);
        let third_rect = next_rect(third_width);
        // Column 1: General info, Main stats (Captain in its title's
        // row: its click returns the undo merge key and the `edit_team`
        // lands after `panel_with`, since the title row and the fields
        // cannot share `session`), Playable positions.
        let mut first = column(ui, first_rect, |ui| {
            let general = panel(ui, spacing, "General info", None, 0.0, |ui| {
                ui.spacing_mut().item_spacing.y = FIELD_SPACING;
                info_strip::general(
                    ui,
                    session,
                    team_id,
                    slot,
                    &players,
                    (marks, locks),
                    focused,
                );
            });
            let (captained, main) = panel_with(
                ui,
                spacing,
                "Main stats",
                None,
                0.0,
                |ui, title| info_strip::captain_title(ui, title, captain, locks, version),
                |ui| {
                    ui.spacing_mut().item_spacing.y = FIELD_SPACING;
                    info_strip::main_stats(
                        ui,
                        session,
                        &players,
                        &stats,
                        &positions,
                        version,
                        (marks, locks),
                    );
                },
            );
            if let Some(key) = captained {
                edit_team(session, team_id, key, |team| {
                    team.tactics.set_pieces.captain = slot;
                });
            }
            let positions_panel = panel(
                ui,
                spacing,
                PLAYABLE_POSITIONS_LABEL,
                marks.map(|marks| (marks, live_marks::MarkedField::PlayablePositions)),
                0.0,
                |ui| {
                    playable_positions(
                        ui,
                        session,
                        &players,
                        &positions,
                        positions_layout,
                        grid_lead,
                        locks,
                    );
                },
            );
            vec![general, main, positions_panel]
        });
        // Column 2: Skills (the Cards used badge in its header row), then
        // the ruleset's apart cards in their own panel when it names them,
        // then COM playing styles, their two columns 158 wide.
        let mut second = column(ui, second_rect, |ui| {
            let aside = panels.as_ref().and_then(|panels| panels.aside.as_ref());
            let (panels, click) = card_panels(
                ui,
                (version, spacing),
                (own_badge, aside),
                (marks, locks),
                &mut skills,
                refusal,
            );
            card_click = click;
            panels
        });
        // Column 3: the ability stats, one pair a row.
        let mut third = column(ui, third_rect, |ui| {
            vec![panel(ui, spacing, "Ability stats", None, 0.0, |ui| {
                // The cells' padding after each box and under the last
                // row's boxes (the panel's inset is the one before each
                // label), so the column is the draft's.
                egui::Frame::NONE
                    .inner_margin(egui::Margin {
                        right: CELL_PADDING,
                        bottom: CELL_BOTTOM_PADDING,
                        ..egui::Margin::ZERO
                    })
                    .show(ui, |ui| {
                        ability_stats(ui, session, &players, &stats, (marks, locks));
                    });
            })]
        });
        // The widths the next pass lays the fixed columns out on: this
        // pass's measured ones clamped to the floors, so a sizing pass's
        // narrow measure hands the next pass the floors this pass
        // already allocated.
        let widths = [
            second.rect.width().max(SECOND_COLUMN_MIN),
            third.rect.width().max(THIRD_COLUMN_MIN),
        ];
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::unique(COLUMN_WIDTHS_ID), widths);
        });
        // Discard the pass only when it laid out on other widths than
        // the clamped ones it just measured — the sizing pass's measure
        // clamps to what it allocated, so a new player's first frame
        // stays two passes, not three.
        if [second_width, third_width] != widths {
            ui.ctx()
                .request_discard("the player view's column widths changed");
        }
        // The room the grid's next pass lays out over its rows: the
        // tallest column's bottom less the first column's own — the drawn
        // bottom stands only the lead lower (its rows are
        // centred in it), which is all that is taken back; measured with
        // the whole room, the column could never shrink back.
        let own_first_bottom = first.rect.max.y - grid_lead;
        let row_bottom = own_first_bottom
            .max(second.rect.max.y)
            .max(third.rect.max.y);
        let room = (row_bottom - own_first_bottom).max(0.0);
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::unique(GRID_ROOM_ID), room);
        });
        if room != grid_room {
            ui.ctx()
                .request_discard("the positions grid's room changed");
        }
        // The three columns end on one line: each column's last frame
        // runs down to the tallest's bottom, as the Appearance screen's
        // rows do (`finish_columns`).
        let (second_drawn, third_drawn) = (second.rect.width(), third.rect.width());
        finish_columns(
            ui,
            [
                (&mut first, first_rect.width()),
                (&mut second, second_drawn),
                (&mut third, third_drawn),
            ],
            row_bottom,
        );
    });
    // A card click writes the clicked card's one flag to every member
    // — nothing else of `skills`, the first player's clone: written
    // whole it would put his other cards over a member's own. One key,
    // so the pushes merge into a single undo entry (`edit_players`),
    // sealed: a press is its own step, and a run kept within `RUN_PAUSE`
    // would merge a mixed card's second click (the give) into its first
    // (the take), one Undo going straight back to mixed.
    if let Some((list, index, held)) = card_click {
        let key = egui::Id::unique(("abilities cards", player_id)).value();
        edit_players(session, &players, key, move |player| match list {
            CardList::Skills => player.skills.skills[index] = held,
            CardList::ComStyles => player.skills.com_styles[index] = held,
        });
        session.seal();
    }
}

/// A card a click ticked or unticked: its list, its index there and its
/// new value.
type CardClick = (CardList, usize, bool);

/// The second column's panels: Skills with the `badge` in its header, the
/// cards the ruleset sets apart (`aside`, their panel's title and skills)
/// when it does, and the COM playing styles. Returns them with the card a
/// click changed, its new value written into `skills`.
fn card_panels(
    ui: &mut egui::Ui,
    (version, spacing): (pes_version::PesVersion, egui::Vec2),
    (badge, aside): (Option<&OwnBadge>, Option<&(&'static str, Vec<u8>)>),
    (marks, locks): (Option<live_marks::Marks<'_>>, Option<&GroupLocks>),
    skills: &mut PlayerSkills,
    refusal: &mut Option<Refusal>,
) -> (Vec<egui::containers::frame::Prepared>, Option<CardClick>) {
    let mut click = None;
    let mut panels = vec![panel_frame(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            if let Some(index) = skills_panel(
                ui,
                version,
                (badge, aside.map(|(_, cards)| cards.as_slice())),
                (marks, locks),
                skills,
                refusal,
            ) {
                click = Some((CardList::Skills, index, skills.skills[index]));
            }
        });
    })];
    if let Some((title, aside)) = aside {
        panels.push(panel(
            ui,
            spacing,
            title,
            marks.map(|marks| (marks, live_marks::MarkedField::AsideCards)),
            card_box_inset(ui) - CARD_COLS_MARGIN,
            |ui| {
                if let Some(index) = cards::card_columns(
                    ui,
                    version,
                    &mut skills.skills,
                    locks.map(|locks| &locks.cards.skills[..]),
                    &labels::SKILLS,
                    aside,
                    PlayerField::Skill,
                ) {
                    click = Some((CardList::Skills, index, skills.skills[index]));
                }
            },
        ));
    }
    panels.push(panel(
        ui,
        spacing,
        "COM playing styles",
        marks.map(|marks| (marks, live_marks::MarkedField::ComStyles)),
        card_box_inset(ui) - CARD_COLS_MARGIN,
        |ui| {
            if let Some(index) = cards::card_columns(
                ui,
                version,
                &mut skills.com_styles,
                locks.map(|locks| &locks.cards.com_styles[..]),
                &labels::COM_STYLES,
                &all_indices(&labels::COM_STYLES),
                PlayerField::ComStyle,
            ) {
                click = Some((CardList::ComStyles, index, skills.com_styles[index]));
            }
        },
    ));
    (panels, click)
}

/// One of the view's three columns: `add`'s panels' `Prepared`s, each
/// allocated where it was drawn but unpainted until `finish_columns`
/// stretches and paints it, and the column's drawn bounds.
struct Column {
    /// The column's panels, top to bottom.
    panels: Vec<egui::containers::frame::Prepared>,
    /// The column's drawn bounds (its panels' allocated outer rects).
    rect: egui::Rect,
}

/// One of the view's three columns, drawn left to right in `rect` (the
/// rects are known before any draws, so each draws at its own place
/// rather than as the next item in a left-to-right row): its panels
/// `PANEL_GAP` apart and `GROUP_GAP` under the title's line, as the
/// Appearance screen's groups stand.
fn column(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    add: impl FnOnce(&mut egui::Ui) -> Vec<egui::containers::frame::Prepared>,
) -> Column {
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = PANEL_GAP;
            ui.add_space(GROUP_GAP);
            let panels = add(ui);
            Column {
                panels,
                rect: ui.min_rect(),
            }
        },
    )
    .inner
}

/// The three columns' frames painted: every panel's stretched to its
/// column's `width` (General info's allocated, the fixed columns' widest
/// panel's, as the draft's `.pcol` children stretch) and each column's
/// last down to `row_bottom`, the tallest column's bottom, so the
/// columns end on one line as the Appearance screen's rows do (the
/// draft's `.pcol > :last-child { flex: 1 }`).
fn finish_columns(ui: &egui::Ui, columns: [(&mut Column, f32); 3], row_bottom: f32) {
    let margin = egui::Frame::group(ui.style()).total_margin().sum();
    for (column, width) in columns {
        let last = column.panels.len() - 1;
        for (at, prepared) in column.panels.iter_mut().enumerate() {
            let mut size = prepared.content_ui.min_rect().size();
            size.x = width - margin.x;
            if at == last {
                // The content's bottom the frame's lower margin above
                // the line (the group's margins are symmetric).
                size.y = row_bottom - margin.y / 2.0 - prepared.content_ui.min_rect().min.y;
            }
            stretch_to(prepared, size);
            prepared.paint(ui);
        }
    }
}

/// One panel of a column, drawn in a `Frame::group` (the Appearance
/// screen's groups' frame) with the `ui.strong` title inside, `TITLE_GAP`
/// above the first thing `add` paints — `first_inset` is how deep into
/// `add`'s first row that thing sits (a card row's painted square is
/// centred in the taller control, `card_box_inset`; a field's frame or a
/// label's text paints from the row's top). The title's row is
/// top-aligned like the Skills header's `horizontal_wrapped`, so every
/// title of the view shares the one line — `ui.horizontal`'s row would
/// centre it in the `interact_size` height and sit it lower. `mark` is
/// Live AATF's held check's with the panel's field: its mark stands
/// after the title. `add` draws through `inset`, `CELL_PADDING` in
/// from the title, `spacing` (the pane's own) restored inside. The
/// returned frame's space is allocated but unpainted: `finish_columns`
/// stretches and paints it.
fn panel(
    ui: &mut egui::Ui,
    spacing: egui::Vec2,
    title: &str,
    mark: Option<(live_marks::Marks<'_>, live_marks::MarkedField)>,
    first_inset: f32,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::containers::frame::Prepared {
    panel_with(ui, spacing, title, mark, first_inset, |_, _| (), add).1
}

/// `panel` with `title_row` drawn on the title's row after the title,
/// given the title's rect to stand on — Main stats' Captain pair. Its
/// result returns with the frame's. What it draws must leave the row a
/// bare title's height (a child `Ui` at a rect, not a widget the row
/// lays out), or every row under moves.
fn panel_with<R>(
    ui: &mut egui::Ui,
    spacing: egui::Vec2,
    title: &str,
    mark: Option<(live_marks::Marks<'_>, live_marks::MarkedField)>,
    first_inset: f32,
    title_row: impl FnOnce(&mut egui::Ui, egui::Rect) -> R,
    add: impl FnOnce(&mut egui::Ui),
) -> (R, egui::containers::frame::Prepared) {
    let mut extra = None;
    let prepared = panel_frame(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.scope_builder(
                egui::UiBuilder::new().layout(egui::Layout::left_to_right(egui::Align::Min)),
                |ui| {
                    let title = ui.strong(title);
                    if let Some((marks, field)) = mark {
                        marks.paint_after(ui, title.rect, field, live_marks::MARK_GAP);
                    }
                    extra = Some(title_row(ui, title.rect));
                },
            );
            ui.add_space(TITLE_GAP - spacing.y - first_inset);
            inset(ui, add);
        });
    });
    (extra.expect("the title row ran"), prepared)
}

/// `add` inside a `Frame::group` begun in `ui`, the frame's space in the
/// column allocated: the returned `Prepared` is unpainted — `paint` it
/// now, or stretch it first when it is its column's last (`finish_columns`).
fn panel_frame(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::containers::frame::Prepared {
    let mut prepared = egui::Frame::group(ui.style()).begin(ui);
    add(&mut prepared.content_ui);
    prepared.allocate_space(ui);
    prepared
}

/// `add`'s content `CELL_PADDING` in from the title above it, labels and
/// controls alike (the draft's 6-point indent under every title): every
/// panel of the Stats screen and every group of the Appearance screen
/// draws its content through it, so each title reads as the heading of
/// what is under it.
pub(super) fn inset<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: CELL_PADDING,
            ..egui::Margin::ZERO
        })
        .show(ui, add)
        .inner
}

/// How deep into a `cards::card_columns` row its painted square sits
/// (egui centres the `icon_width` box in the control's `interact_size`
/// height): a card panel's title leaves it that much less of `TITLE_GAP`
/// than a first row painted from its top takes; the card columns' own
/// `.skcols` `margin-top` comes off it too (`CARD_COLS_MARGIN`).
fn card_box_inset(ui: &egui::Ui) -> f32 {
    (ui.spacing().interact_size.y - ui.spacing().icon_width) / 2.0
}

/// `end_row` after `index` pairs (1-based) of `per_row` are done, so a row
/// takes as many pairs as `per_row` allows.
pub(super) fn maybe_end_row(ui: &mut egui::Ui, index: usize, per_row: usize) {
    if index.is_multiple_of(per_row) {
        ui.end_row();
    }
}

/// One small stored field of the Main stats panel or the Appearance
/// screen's Presentation group: the term's name, the drawn label, its
/// schema field, the shown range and the shift between shown and stored
/// (the shifted fields are stored one below the game's numbers, the
/// draft's `+ 1`/`v - 1`).
#[derive(Clone, Copy)]
pub(super) struct SmallStat {
    /// The diff row's name for the field (`terms::row_term`), read through
    /// `label_on`; the control draws `shown`.
    pub(super) label: &'static str,
    /// The control's drawn label (the weak foot's two share one's:
    /// "Weak Foot: Usage", then "Accuracy"), read through `shown_on`.
    pub(super) shown: &'static str,
    /// The schema field gating it.
    pub(super) field: PlayerField,
    /// The shown range.
    pub(super) min: u8,
    /// The shown range's top.
    pub(super) max: u8,
    /// `shown - shift` is the stored value.
    pub(super) shift: u8,
    /// The stored value (`None` on a version that does not store it).
    pub(super) get: fn(&PlayerStats) -> Option<u8>,
    /// The stored write.
    pub(super) set: fn(&mut PlayerStats, u8),
}

impl SmallStat {
    /// The diff row's and the Squad column's name for the field on `version`.
    pub(super) fn label_on(&self, version: PesVersion) -> String {
        self.named_on(version, self.label)
    }

    /// The control's drawn label on `version`.
    pub(super) fn shown_on(&self, version: PesVersion) -> String {
        self.named_on(version, self.shown)
    }

    /// `stored`, except for Form, the one entry whose name depends on the
    /// version: it is the game's (`stat_name`).
    fn named_on(&self, version: PesVersion, stored: &str) -> String {
        if self.field == PlayerField::Form {
            stat_name(version, "form")
        } else {
            stored.to_owned()
        }
    }
}

/// An ability stat's shown range, the `number_field` range the stats
/// grid gives every stat and the Squad table's typed text takes.
pub(super) const ABILITY_STAT_RANGE: std::ops::RangeInclusive<u8> = 40..=99;

/// The Main stats panel's four stored fields, in the draft's order: form
/// 1-8, injury resistance 1-3, weak foot usage and accuracy 1-4 (each
/// stored one lower). Star and playing attitude sit on the Appearance
/// screen, in `appearance::fields::PRESENTATION_STATS`.
pub(super) const SMALL_STATS: [SmallStat; 4] = [
    SmallStat {
        label: "Form",
        shown: "Form",
        field: PlayerField::Form,
        min: 1,
        max: 8,
        shift: 1,
        get: |stats| Some(stats.form),
        set: |stats, value| stats.form = value,
    },
    SmallStat {
        label: "Injury Resistance",
        shown: "Injury Resistance",
        field: PlayerField::InjuryResistance,
        min: 1,
        max: 3,
        shift: 1,
        get: |stats| Some(stats.injury_resistance),
        set: |stats, value| stats.injury_resistance = value,
    },
    SmallStat {
        label: "Weak Foot Usage",
        shown: "Weak Foot: Usage",
        field: PlayerField::WeakFootUsage,
        min: 1,
        max: 4,
        shift: 1,
        get: |stats| Some(stats.weak_foot_usage),
        set: |stats, value| stats.weak_foot_usage = value,
    },
    SmallStat {
        label: "Weak Foot Accuracy",
        shown: "Accuracy",
        field: PlayerField::WeakFootAccuracy,
        min: 1,
        max: 4,
        shift: 1,
        get: |stats| Some(stats.weak_foot_accuracy),
        set: |stats, value| stats.weak_foot_accuracy = value,
    },
];

/// One `SmallStat`'s label/control pair: `number` for a stored field, the
/// `-` stand-in for a gated one (the label stays too: the gated control
/// keeps its cell). The Appearance screen's Presentation group uses it;
/// the Main stats panel's `small` pairs draw the halves apart.
pub(super) fn small_stat(
    ui: &mut egui::Ui,
    session: &mut Session,
    player_id: u32,
    stats: &PlayerStats,
    small: &SmallStat,
) {
    let shown = small.shown_on(session.version());
    match (small.get)(stats) {
        Some(stored) => {
            number(
                ui,
                session,
                player_id,
                shown,
                stored + small.shift,
                small.min..=small.max,
                move |player, shown| {
                    (small.set)(&mut player.stats, shown - small.shift);
                },
            );
        }
        None => {
            gated_label(ui, &shown, gating_tooltip(small.field));
            gated_number(ui, gating_tooltip(small.field));
        }
    }
}

/// A positions cell's width (the draft's `.poscell` 62px).
const POS_CELL_WIDTH: f32 = 62.0;
/// A rating square's side (the draft's `.rate .sel` 17px).
const RATING_SIDE: f32 = 17.0;
/// The gap between a cell's rating squares (the draft's `.rate` 2px).
const RATING_GAP: f32 = 2.0;
/// A cell's three rating squares' width.
const RATINGS_WIDTH: f32 = 3.0 * RATING_SIDE + 2.0 * RATING_GAP;
/// The gap between a row's cells (the draft's `#pos-grid .posrow` 4px).
const POS_CELL_GAP: f32 = 4.0;
/// The gap between a cell's label and its rating squares (the draft's
/// `.plabel` 2px margin under it).
const POS_LABEL_GAP: f32 = 2.0;
/// The gap between the grid's rows: the draft's `.poscell` padding, 2
/// above and 3 below, and the `#pos-grid` 4px gap between them.
const POS_ROW_GAP: f32 = 9.0;
/// The `#pos-layout`'s own `margin-top` over a first field row's (the
/// draft's 4.5 against ~3): the positions' selector stands this much
/// lower under the panel's title than a field's row.
const POS_LAYOUT_MARGIN: f32 = 1.5;
/// The gap between the layout toggle and the grid under it: the draft's
/// `#pos-layout` bottom to its `#pos-grid` top (7), plus the half point
/// by which the build's toggle stands higher than the draft's.
pub(super) const TOGGLE_GRID_GAP: f32 = 7.5;
/// The gap between the List layout's rows: a cell's padding, 1 above and
/// 1 below, and the `#pos-grid.list` 1px gap between them.
const LIST_ROW_GAP: f32 = 3.0;
/// The List layout's order (the draft's `POS_LIST`): the forwards, the
/// wide and attacking midfielders, the central ones, the full backs
/// before the centre back, the keeper.
const POSITION_LIST: [&str; 13] = [
    "CF", "SS", "LWF", "RWF", "AMF", "LMF", "RMF", "CMF", "DMF", "LB", "RB", "CB", "GK",
];
/// A List row's label cell's width (the draft's `.plabel` 34px).
const LIST_LABEL_WIDTH: f32 = 34.0;
/// A List row's cell padding on each side (the draft's `.poscell` 1px
/// 3px; its 1 above and below only widens the registered outline).
const LIST_CELL_PAD: f32 = 3.0;
/// The gap between a List row's label cell and its ratings (the draft's
/// `.plabel` 6px margin right).
const LIST_LABEL_GAP: f32 = 6.0;
/// A List row's whole cell width: the padding, the label cell, the gap
/// and the three rating squares.
const LIST_CELL_WIDTH: f32 =
    2.0 * LIST_CELL_PAD + LIST_LABEL_WIDTH + LIST_LABEL_GAP + RATINGS_WIDTH;

/// The chosen rating's fill and text colours (the draft's `.sel.on`
/// variants): A a deep green under a white letter, B the selection colour
/// with its foreground, C a grey square with the normal text — named
/// outright, since a selected button's own text colour is the
/// selection's foreground.
pub(super) fn rating_colors(ui: &egui::Ui, rating: u8) -> (egui::Color32, egui::Color32) {
    let palette = studio_core::theme::palette(ui.visuals());
    match rating {
        2 => (palette.rating_a_fill, palette.rating_a_text),
        1 => (
            ui.visuals().selection.bg_fill,
            ui.visuals().selection.stroke.color,
        ),
        _ => (palette.rating_c_fill, ui.visuals().text_color()),
    }
}

/// `name`'s position byte (its `POSITIONS` index, as `registered` stores
/// it) and its `playable` index — the label's index is not the array's.
pub(super) fn playable_index(name: &str) -> (usize, usize) {
    let index = POSITIONS
        .iter()
        .position(|position| *position == name)
        .expect("every grid position is a POSITIONS name");
    let at = PLAYABLE_POSITIONS
        .iter()
        .position(|&position| position == index)
        .expect("PLAYABLE_POSITIONS is a permutation of 0..13");
    (index, at)
}

/// A `POSITION_ROWS` row's drawn width: its cells and the gaps between.
fn row_width(row: &[&str]) -> f32 {
    row.len() as f32 * POS_CELL_WIDTH + (row.len() - 1) as f32 * POS_CELL_GAP
}

/// The `Pitch` `Left` `List` toggle under the panel's title (the draft's
/// `#pos-layout`), left-aligned, each segment its word padded 5 a side
/// (`.rate .sel`): the held one filled in the quiet grey of the Stronger
/// foot toggle's, not the selection's blue — the choice is set once and
/// forgotten, and the accent would pull the eye to it. `layout` is the
/// `positions_layout` setting's view field: a press on an unheld segment
/// holds it, on the held one it writes nothing.
fn layout_toggle(ui: &mut egui::Ui, layout: &mut PositionsLayout) {
    info_strip::word_toggle(
        ui,
        PositionsLayout::CHOICES,
        PositionsLayout::label,
        layout,
        info_strip::HeldFill::Grey,
    );
}

/// The 13 positions in the selected `layout` (the draft's `POS_LAYOUT`),
/// behind `layout_toggle`: `Pitch` and `Left` draw `POSITION_ROWS` (the
/// rows the Tactics pitch's formation name reads too), each cell the
/// position's label above the three `C` `B` `A` ratings (stored 0, 1, 2;
/// a stored 3 selects none), the cell's contents centred so the label
/// sits over the B — each Pitch row centred in the panel, the Left
/// rows starting at the block's left edge, the block as wide as the
/// widest row itself centred (`#pos-grid.left`); `List` draws
/// `POSITION_LIST` one position a row, the label in a fixed-width cell
/// left of its ratings, the column centred (`#pos-grid.list`). The
/// registered position's cell is outlined in the selection colour (the
/// draft's `.poscell.reg`) in every layout. `playable[i]` is
/// `POSITIONS[PLAYABLE_POSITIONS[i]]`'s rating. `locks` is the group's
/// while one is on: a rating the players do not share draws blank — no
/// square chosen — and live, and a registered position they do not
/// share outlines no cell while the labels' clicks still register (the
/// draft's `blank`, the cell's `reg` class removed). `lead` is the
/// height over the rows: half of what the panel's stretch to the
/// tallest column's bottom leaves them (`GRID_ROOM_ID`), so they stand
/// centred between the toggle and the panel's bottom (the draft's
/// `#pos-grid` `justify-content: center`).
fn playable_positions(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    positions: &PlayerPositions,
    layout: &mut PositionsLayout,
    lead: f32,
    locks: Option<&GroupLocks>,
) {
    // `item_spacing.y` is consumed by the advance after each drawn row:
    // the gap under the toggle stands before `layout_toggle`, the rows'
    // own pitch before theirs.
    ui.spacing_mut().item_spacing.y = TOGGLE_GRID_GAP;
    ui.add_space(POS_LAYOUT_MARGIN);
    layout_toggle(ui, layout);
    let mut playable = positions.playable;
    // The rows centre in the panel's content span. `ui` is the panel's
    // inset content, so the frame's left stands `CELL_PADDING` left of
    // it and a row's lead space is that much shorter.
    let padding = f32::from(CELL_PADDING);
    let column_width = ui.available_width() + padding;
    let lead_x = |width: f32| ((column_width - width) / 2.0 - padding).max(0.0);
    let row_gap = match *layout {
        PositionsLayout::Pitch | PositionsLayout::Left => POS_ROW_GAP,
        PositionsLayout::List => LIST_ROW_GAP,
    };
    ui.scope(|ui| {
        // `add_space` advances the cursor outright, no item spacing.
        ui.add_space(lead);
        ui.spacing_mut().item_spacing.y = row_gap;
        match *layout {
            PositionsLayout::Pitch | PositionsLayout::Left => {
                // Left starts every row at the block's left edge; Pitch
                // centres each row's own width.
                let widest = POSITION_ROWS
                    .iter()
                    .map(|row| row_width(row))
                    .fold(0.0_f32, f32::max);
                for row in POSITION_ROWS {
                    let width = if *layout == PositionsLayout::Left {
                        widest
                    } else {
                        row_width(row)
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = POS_CELL_GAP;
                        ui.add_space(lead_x(width));
                        for name in row {
                            grid_cell(ui, session, players, positions, &mut playable, name, locks);
                        }
                    });
                }
            }
            PositionsLayout::List => {
                // The row a rating square tall, as the draft's list cells
                // are; the column of them centred in the panel.
                ui.spacing_mut().interact_size.y = RATING_SIDE;
                let pad = lead_x(LIST_CELL_WIDTH);
                for name in POSITION_LIST {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(pad);
                        list_row(ui, session, players, positions, &mut playable, name, locks);
                    });
                }
            }
        }
    });
}

/// One `POSITION_ROWS` cell (the draft's `.poscell`): the position's
/// label above its three ratings, both centred in the 62-wide cell, the
/// registered position's outlined around it. `locks` is the group's
/// while one is on: an unshared rating's squares draw blank and a
/// registered position the players do not share outlines no cell (the
/// draft's `blank`, the cell's `reg` class removed), the label's click
/// staying live.
fn grid_cell(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    positions: &PlayerPositions,
    playable: &mut [u8; 13],
    name: &'static str,
    locks: Option<&GroupLocks>,
) {
    let (index, at) = playable_index(name);
    let registered_differs = locks.is_some_and(|locks| locks.registered);
    let cell = ui.vertical(|ui| {
        // The draft's `.poscell` 62px and `.rate`'s squares 2 apart:
        // `Button::selectable` is what `selectable_value` draws.
        ui.set_width(POS_CELL_WIDTH);
        // The label's row one line of text high and the squares
        // `RATING_SIDE` high, as the draft's: egui would make either row
        // at least a control's height.
        ui.spacing_mut().interact_size.y = ui.text_style_height(&egui::TextStyle::Body);
        ui.spacing_mut().item_spacing.y = POS_LABEL_GAP;
        // The cell's contents centred (the draft's `align-items:
        // center`): the label padded to the cell's centre, so over the
        // B; the squares 3.5 in.
        let galley = ui.painter().layout_no_wrap(
            name.to_owned(),
            egui::TextStyle::Body.resolve(ui.style()),
            egui::Color32::PLACEHOLDER,
        );
        ui.horizontal(|ui| {
            ui.add_space(((POS_CELL_WIDTH - galley.size().x) / 2.0).max(0.0));
            let label = ui
                .add(
                    egui::Label::new(name)
                        .sense(egui::Sense::click())
                        .selectable(false),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(format!("Make {name} the registered position"));
            register_on_click(
                &label,
                session,
                players,
                index,
                positions,
                registered_differs,
            );
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = RATING_GAP;
            ui.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
            ui.add_space((POS_CELL_WIDTH - RATINGS_WIDTH) / 2.0);
            rating_squares(
                ui,
                session,
                players,
                playable,
                at,
                locks.is_some_and(|locks| locks.playable[at]),
            );
        });
    });
    if !registered_differs && index == usize::from(positions.registered) {
        registered_outline(ui, cell.response.rect.expand(2.0));
    }
}

/// One `POSITION_LIST` row (the draft's `#pos-grid.list .poscell`): the
/// position's label at the left of a fixed-width cell, its `C` `B` `A`
/// at the right — the whole label cell the click target, as the draft's
/// `.plabel` is — the registered position's outlined around the cell
/// and its padding. `locks` is the group's while one is on: an unshared
/// rating's squares draw blank and a registered position the players
/// do not share outlines no cell, the label cell's click staying live.
fn list_row(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    positions: &PlayerPositions,
    playable: &mut [u8; 13],
    name: &'static str,
    locks: Option<&GroupLocks>,
) {
    let (index, at) = playable_index(name);
    let registered_differs = locks.is_some_and(|locks| locks.registered);
    let cell_min = ui.cursor().min;
    ui.add_space(LIST_CELL_PAD);
    // The label cell's click target is its whole box, so it is a hand-
    // drawn galley over an interact rather than a Label widget (whose
    // click region would be the text alone).
    let (label_rect, cell) = ui.allocate_exact_size(
        egui::vec2(LIST_LABEL_WIDTH, ui.spacing().interact_size.y),
        egui::Sense::click(),
    );
    let cell = cell
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Make {name} the registered position"));
    cell.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name.to_owned())
    });
    register_on_click(
        &cell,
        session,
        players,
        index,
        positions,
        registered_differs,
    );
    let galley = ui.painter().layout_no_wrap(
        name.to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        egui::Color32::PLACEHOLDER,
    );
    ui.painter().galley(
        egui::pos2(
            label_rect.min.x,
            label_rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        ui.style().interact(&cell).text_color(),
    );
    ui.add_space(LIST_LABEL_GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = RATING_GAP;
        ui.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
        rating_squares(
            ui,
            session,
            players,
            playable,
            at,
            locks.is_some_and(|locks| locks.playable[at]),
        );
    });
    if !registered_differs && index == usize::from(positions.registered) {
        // Around the whole cell, padding included (the draft's outline
        // sits on the `.poscell` box): the cell's 1 point above and
        // below the squares' row.
        let cell_rect = egui::Rect::from_min_size(
            cell_min - egui::vec2(0.0, 1.0),
            egui::vec2(LIST_CELL_WIDTH, RATING_SIDE + 2.0),
        );
        registered_outline(ui, cell_rect);
    }
}

/// `response`'s click makes `index` the registered position of each of
/// `players`' entries (the draft's `.plabel`, the same undoable edit as
/// Main stats' Registered position combo); on a held position's own
/// label it writes nothing, so no empty undo entry — unless `differs`,
/// the group's flag while its registered positions differ, when a click
/// writes `index` to every member, the first player's own position's
/// label included.
fn register_on_click(
    response: &egui::Response,
    session: &mut Session,
    players: &[u32],
    index: usize,
    positions: &PlayerPositions,
    differs: bool,
) {
    if response.clicked() && (differs || index != usize::from(positions.registered)) {
        edit_players(session, players, response.id.value(), |player| {
            player.positions.registered = u8::try_from(index).expect("a POSITIONS index is a byte");
        });
    }
}

/// The position `at`'s `C` `B` `A` squares (the draft's `.rate`): the
/// chosen one filled (`rating_colors`), a click on another writing
/// `playable[at]` back on each of `players`' entries as one undoable
/// edit —
/// the square's one rating, the other cells' ratings left each
/// player's own. `blank` is the group's flag
/// for `at` while one is on: the players' ratings differ, so the row
/// draws no square chosen (a `held` no rating carries) and stays live,
/// a click writing its rating to every member, the first player's own
/// rating's square included. The letters not chosen draw
/// the normal text colour, darker than a resting button's own grey, so
/// the chosen one stands out (the draft's `.rate:not(.off)
/// .sel:not(.on)`): the row's resting colour is set to it inside, where
/// only these squares draw, and a hover still takes the hovered state's
/// brighter grey.
fn rating_squares(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    playable: &mut [u8; 13],
    at: usize,
    blank: bool,
) {
    ui.visuals_mut().widgets.inactive.fg_stroke.color = ui.visuals().text_color();
    // A stored value past the table selects none; a blank row shows
    // the same.
    let held = if blank { u8::MAX } else { playable[at] };
    let unheld = studio_core::theme::unheld_edge(ui.visuals());
    for (label, rating) in RATING_LABELS {
        let on = held == rating;
        // The chosen square's edge is its fill's (`edge_color`), an
        // unchosen one's the panel's (`unheld_edge`).
        let (response, edge) = if on {
            // The chosen rating filled (the draft's `.sel.on.*`).
            let (fill, text) = rating_colors(ui, rating);
            (
                ui.add(
                    egui::Button::selectable(true, egui::RichText::new(label).color(text))
                        .min_size(egui::vec2(RATING_SIDE, RATING_SIDE))
                        .fill(fill),
                ),
                studio_core::theme::edge_color(ui.visuals(), fill),
            )
        } else {
            (
                ui.add(
                    egui::Button::selectable(false, label)
                        .min_size(egui::vec2(RATING_SIDE, RATING_SIDE)),
                ),
                unheld,
            )
        };
        resting_edge(ui, &response, edge);
        if response.clicked() && (blank || playable[at] != rating) {
            playable[at] = rating;
            edit_players(session, players, response.id.value(), |player| {
                player.positions.playable[at] = rating;
            });
        }
    }
}

/// The registered position's cell outline (the draft's `.poscell.reg`):
/// the selection colour's stroke outside `rect`, rounded as the widgets'
/// frames are.
fn registered_outline(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_stroke(
        rect,
        ui.visuals().widgets.inactive.corner_radius,
        egui::Stroke::new(1.0, ui.visuals().selection.stroke.color),
        egui::StrokeKind::Outside,
    );
}

/// The 25 stats of `ABILITY_STATS` in one column in PES 2017's Edit
/// screen's order, PES 2020's Tight Possession and Aggression last, on
/// every version (the
/// view's third column), each label beside its `DragValue` 40-99 (the
/// draft's `td.ilabel`): the labels start at one x, the grid's first
/// column, and the numbers stand in its second, so a short label stands
/// far from its number; a stat the version lacks shows `-`, disabled,
/// its name dimmed with it as a version-gated card's is.
/// Each label is padded to `stat_label_width`, so the label column keeps
/// one width on every save; a new grid's first pass is an invisible
/// sizing pass, so the numbers stand at their final x from the first
/// frame drawn. `marks` is Live AATF's held
/// check's: a stat a violation is about carries its mark before its
/// label's left edge, over the cell padding before it; every label starts
/// at the column's left edge, so the stats' marks share one x whatever
/// the labels' lengths. `locks` is the group's while one is on: a stat
/// the players do not share is `locked_number` instead of
/// `number_field`.
fn ability_stats(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    stats: &PlayerStats,
    (marks, locks): (Option<live_marks::Marks<'_>>, Option<&GroupLocks>),
) {
    let abilities = stats.abilities();
    let version = session.version();
    // The labels' column keeps one width on every save: as wide as the
    // widest name any version gives a stat (`stat_label_width`), each
    // label padded to it, the draft's hidden sizer rows' width.
    let label_width = stat_label_width(ui);
    egui::Grid::new("abilities stats")
        .num_columns(2)
        .spacing(egui::vec2(info_strip::LABEL_GAP, FIELD_SPACING))
        .show(ui, |ui| {
            for (index, &label) in ABILITY_STATS.iter().enumerate() {
                let name = stat_name(version, label);
                // A stat the version lacks reads dimmed with its `-`, as a
                // version-gated card's name is, under the same tooltip.
                let label_cell = ui
                    .horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let response = if abilities[index].is_some() {
                            ui.label(name.as_str())
                        } else {
                            gated_label(ui, &name, gating_tooltip(ABILITY_FIELDS[index]))
                        };
                        ui.add_space((label_width - response.rect.width()).max(0.0));
                        response
                    })
                    .inner
                    .rect;
                match abilities[index] {
                    Some(value) => {
                        if locks.is_some_and(|locks| locks.abilities[index]) {
                            locked_number(ui, ui.spacing().interact_size);
                        } else {
                            number_field(
                                ui,
                                session,
                                players,
                                value,
                                ABILITY_STAT_RANGE.clone(),
                                move |player, shown| player.stats.set_ability(index, shown),
                            );
                            if let Some(marks) = marks {
                                let stat = aatf::Stat::try_from(label.to_owned())
                                    .expect("ABILITY_STATS are stat names");
                                marks.paint(ui, label_cell, live_marks::MarkedField::Stat(stat));
                            }
                        }
                    }
                    // The gated control keeps its cell too.
                    None => {
                        gated_number(ui, gating_tooltip(ABILITY_FIELDS[index]));
                    }
                }
                ui.end_row();
            }
        });
}

/// The abilities stats grid's label column width: the widest
/// `stat_name(version, stat)` over `PesVersion::ALL` and `ABILITY_STATS`
/// in the body's font, so the column keeps one width on every save,
/// measured once and kept in egui's temporary data.
fn stat_label_width(ui: &egui::Ui) -> f32 {
    // Not `make_persistent_id`: under the player's `push_id` it would
    // measure again for each player selected.
    let id = egui::Id::unique("save_editor_abilities_label_width");
    if let Some(width) = ui.ctx().data(|data| data.get_temp::<f32>(id)) {
        return width;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = PesVersion::ALL
        .iter()
        .flat_map(|version| {
            ABILITY_STATS
                .iter()
                .map(move |stat| stat_name(*version, stat))
        })
        .map(|name| {
            ui.painter()
                .layout_no_wrap(name, font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    ui.ctx().data_mut(|data| data.insert_temp(id, width));
    width
}

/// The Skills panel's content: the header row's Cards used badge — the
/// player's own tier's, the tier `Rules::player_tier` reads him as, then
/// that tier's `card_limits`; no tier matching draws the stand-in, and a
/// check that fails on him draws the red click line that opens the
/// error in `refusal`, then the checkboxes in their two columns, the
/// skills but the `aside` indices (the aside panel's own).
/// Returns the index into `skills.skills` of the card a click ticked or
/// unticked this frame — its new value written into `skills` — `None`
/// when no card changed. `held_badge` is `own_cards`' answer, `None` until
/// the player's own lands and under a group. `marks` is Live AATF's
/// held check's: the header's mark, the skills' and the card budget's in
/// one, stands after the header row's last item. `locks` is the group's
/// while one is on.
fn skills_panel(
    ui: &mut egui::Ui,
    version: pes_version::PesVersion,
    (held_badge, aside): (Option<&OwnBadge>, Option<&[u8]>),
    (marks, locks): (Option<live_marks::Marks<'_>>, Option<&GroupLocks>),
    skills: &mut PlayerSkills,
    refusal: &mut Option<Refusal>,
) -> Option<usize> {
    // A tier check that fails on him draws `Cards used` then a red click
    // line in the badge's place, opening its error in the refusal dialog
    // (the AATF check never runs the two functions the badge asks, so a
    // member's edit that breaks only them would otherwise show nowhere).
    let tier_error = if let Some(OwnBadge::Failed(error)) = held_badge {
        Some(error.clone())
    } else {
        None
    };
    // The header's row one line of text high, as the draft's: a wrapping
    // row is otherwise a control's height, which stood the badge's text and
    // every card under the title lower than the draft's.
    let control_height = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = ui.text_style_height(&egui::TextStyle::Body);
    let mut title_rect = egui::Rect::NOTHING;
    let header = ui.horizontal_wrapped(|ui| {
        title_rect = ui.strong("Skills").rect;
        if let Some(error) = &tier_error {
            ui.label("Cards used:");
            let response = ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(TIER_CHECK_FAILED_LINE)
                            .color(ui.visuals().error_fg_color),
                    )
                    .sense(egui::Sense::click()),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                *refusal = Some(Refusal {
                    title: "The tier check failed",
                    message: error.clone(),
                });
            }
        } else {
            match held_badge {
                Some(OwnBadge::Tier { label, limits }) => cards::cards_used(
                    ui,
                    &cards::CardsBadge::Tier(cards::TierCards { label, limits }),
                ),
                Some(OwnBadge::NoTier) => cards::cards_used(ui, &cards::CardsBadge::NoTier),
                // A failing held badge is the error line above; another
                // player's or ruleset's draws nothing until its own lands,
                // and a group has none.
                Some(OwnBadge::Failed(_) | OwnBadge::Group(_)) | None => {}
            }
        }
    });
    // The header's mark stands after the row's last item — the badge,
    // its stand-in or the title — the row's item spacing off it, as the
    // next item would stand: after the title it would overlap the badge,
    // before the badge it would shift the badge whenever one showed.
    if let Some(marks) = marks {
        marks.paint_after(
            ui,
            title_rect.with_max_x(header.response.rect.max.x),
            live_marks::MarkedField::Skills,
            ui.spacing().item_spacing.x,
        );
    }
    ui.spacing_mut().interact_size.y = control_height;
    // The title stands `TITLE_GAP` above the first card row's painted
    // square, as `panel`'s do, the card columns' own margin with it.
    ui.add_space(TITLE_GAP - ui.spacing().item_spacing.y - card_box_inset(ui) + CARD_COLS_MARGIN);
    let shown: Vec<u8> = all_indices(&labels::SKILLS)
        .into_iter()
        .filter(|index| !aside.is_some_and(|aside| aside.contains(index)))
        .collect();
    inset(ui, |ui| {
        cards::card_columns(
            ui,
            version,
            &mut skills.skills,
            locks.map(|locks| &locks.cards.skills[..]),
            &labels::SKILLS,
            &shown,
            PlayerField::Skill,
        )
    })
}

/// `names`' whole index range, a `card_columns` `shown` when no panel
/// splits the kind.
fn all_indices(names: &[&'static str]) -> Vec<u8> {
    (0..u8::try_from(names.len()).expect("a label table is byte-indexed")).collect()
}

/// The title and the skill indices the aside panel lists, in `SKILLS`
/// order with none twice: the ruleset's `tricks` card group ("Tricks"),
/// else the skills among `free`, the cards free for the players shown
/// ("Free cards"). A card free only for a tier, a position or the captain
/// stands under Skills on everyone else, where the Cards used badge counts
/// it: under "Free cards" it would read as free for him too. `None` when
/// there is no such card: every skill then stays under Skills.
pub(super) fn aside_cards(
    ruleset: &aatf::Ruleset,
    free: &[aatf::Card],
) -> Option<(&'static str, Vec<u8>)> {
    let mut indices: Vec<u8> = ruleset
        .card_groups
        .get("tricks")
        .into_iter()
        .flatten()
        .filter_map(skill_index)
        .collect();
    if !indices.is_empty() {
        indices.sort_unstable();
        indices.dedup();
        return Some(("Tricks", indices));
    }
    indices.extend(free.iter().filter_map(skill_index));
    indices.sort_unstable();
    indices.dedup();
    (!indices.is_empty()).then_some(("Free cards", indices))
}

/// `aside_cards` where players of every kind share one list, as the Squad
/// table's rows share its columns: the cards free for all of them.
pub(super) fn shared_aside_cards(ruleset: &aatf::Ruleset) -> Option<(&'static str, Vec<u8>)> {
    aside_cards(ruleset, &always_free_cards(ruleset))
}

/// The cards `ruleset` makes free for every player: those of its specials
/// with no condition. A choice's are left out, since a player may take
/// another of its options.
fn always_free_cards(ruleset: &aatf::Ruleset) -> Vec<aatf::Card> {
    ruleset
        .specials
        .iter()
        .filter(|special| special.when == aatf::Condition::default())
        .flat_map(|special| special.then.free_cards.iter().copied())
        .collect()
}

/// Every card one of `ruleset`'s `free_cards` effects names, a choice's
/// options included, as often as they name it.
pub(super) fn free_cards(ruleset: &aatf::Ruleset) -> impl Iterator<Item = &aatf::Card> {
    ruleset
        .specials
        .iter()
        .flat_map(|special| std::iter::once(&special.then).chain(special.then.choice.iter()))
        .flat_map(|effects| effects.free_cards.iter())
}

/// `card`'s index when it is a skill; a COM style is no aside card (it
/// stays under COM playing styles).
pub(super) fn skill_index(card: &aatf::Card) -> Option<u8> {
    match card {
        aatf::Card::Skill(index) => Some(*index),
        aatf::Card::ComStyle(_) => None,
    }
}

/// The Skills header's Cards used badge (`read_badge`) for a `BadgeKey`:
/// the last answer with its key and the run in flight
/// (`worker::WorkerResult`'s poll-and-spawn cycle).
pub(super) type Cards = WorkerResult<BadgeKey, OwnBadge>;

/// One frame of `cards`' cycle for the `selected` players, run on a worker
/// thread under their `BadgeKey`: a `Session::revision` bump, a selection
/// change or another ruleset asks again. Returns the badge to draw and the
/// cards that are free for every one of them.
///
/// Until the answer lands the kept one stands in. The badge is drawn only
/// when it is the same player's, the revision alone having moved. The free
/// cards are the last players' under the same ruleset, so that the cards
/// do not move away and back each time another player is selected; with no
/// answer to go by, those free for everyone.
///
/// A group has no badge, so a run is started for one only when its
/// players' cards can differ in which panel draws them.
fn own_cards<'a>(
    ctx: &egui::Context,
    active: &ActiveRules,
    cards: &'a mut Cards,
    session: &Session,
    selected: &[(u32, u8)],
) -> (Option<&'a OwnBadge>, Vec<aatf::Card>) {
    let ruleset = active.rules.ruleset();
    let every_free: Vec<aatf::Card> = free_cards(ruleset).copied().collect();
    let panels_differ = aside_cards(ruleset, &every_free) != shared_aside_cards(ruleset);
    if selected.len() == 1 || panels_differ {
        let key = BadgeKey {
            revision: session.revision(),
            players: selected.to_vec(),
            ruleset: active.key.clone(),
        };
        // One run in flight: a key that moves while a run is up waits
        // for its reply (`settled` stays off, so `update` keeps
        // polling without spawning), and the frame the reply lands on
        // starts the queued run. A spawn waits for no settled edit: a
        // wheel notch is a whole edit.
        let can_start = cards.pending.is_none();
        let waiting = cards.update(&key, true, can_start, |key| {
            spawn_badge(ctx, session.file(), &active.rules, key.clone())
        });
        if waiting && cards.pending.is_none() {
            // A run is due but none could start on this frame (the
            // in-flight run's reply landed inside `update`): the next
            // frame starts it, so ask for the frame rather than wait
            // for input.
            ctx.request_repaint();
        }
    }
    let held = cards
        .result
        .as_ref()
        .filter(|(held, _)| held.ruleset == active.key);
    let free = held.map_or_else(
        || always_free_cards(ruleset),
        |(_, own)| own_free_cards(own, ruleset),
    );
    let badge = held
        .filter(|(held, _)| selected.len() == 1 && held.players == selected)
        .map(|(_, own)| own);
    (badge, free)
}

/// The cards free for the player or the group `badge` was read for: what
/// its count leaves out. With no tier to read them under, those free for
/// everyone.
fn own_free_cards(badge: &OwnBadge, ruleset: &aatf::Ruleset) -> Vec<aatf::Card> {
    match badge {
        OwnBadge::Tier { limits, .. } => limits.free_cards.clone(),
        OwnBadge::Group(free) => free.clone(),
        OwnBadge::NoTier | OwnBadge::Failed(_) => always_free_cards(ruleset),
    }
}

/// One badge run's worker: the teams of `key`'s players viewed on the caller's thread
/// (the `EditFile` lives there), then each team's reading, `player_tier`
/// and `card_limits` on the shared ruleset off it, the key riding the reply and a repaint
/// asked for with it.
fn spawn_badge(
    ctx: &egui::Context,
    file: &EditFile,
    rules: &Arc<aatf::Rules>,
    key: BadgeKey,
) -> Pending<BadgeKey, OwnBadge> {
    let ids: BTreeSet<u32> = key.players.iter().map(|&(team, _)| team).collect();
    let teams: Result<Vec<(u32, TeamView)>, String> = ids
        .into_iter()
        .map(|id| match TeamView::new(file, id) {
            Ok(team) => Ok((id, team)),
            Err(error) => Err(error.to_string()),
        })
        .collect();
    let (sender, replies) = crossbeam_channel::unbounded();
    let rules = Arc::clone(rules);
    let ctx = ctx.clone();
    let reply_key = key.clone();
    let players = key.players.clone();
    std::thread::spawn(move || {
        let badge = match teams {
            Ok(teams) => read_badge(&rules, &teams, &players),
            Err(error) => OwnBadge::Failed(error),
        };
        // A newer run can replace the receiver mid-flight; that send's
        // failure is the superseded thread ending, not an error.
        if sender.send((reply_key, badge)).is_err() {
            log::debug!("the badge run's caller dropped a superseded run");
        }
        ctx.request_repaint();
    });
    Pending { key, replies }
}

/// What `rules` read `players` of `teams` as: one player's badge
/// (`player_badge`), or a group's free cards. The script calls run on the
/// badge run's worker thread: a team's reading reads the whole team under
/// every candidate height system, and its players' calls share it.
fn read_badge(rules: &aatf::Rules, teams: &[(u32, TeamView)], players: &[(u32, u8)]) -> OwnBadge {
    let mut shared: Option<Vec<aatf::Card>> = None;
    for (id, team) in teams {
        let reading = match rules.team_reading(team.clone()) {
            Ok(reading) => reading,
            Err(error) => return OwnBadge::Failed(error.to_string()),
        };
        for &(_, slot) in players.iter().filter(|(team, _)| team == id) {
            let badge = player_badge(rules, &reading, team, slot);
            if players.len() == 1 {
                return badge;
            }
            let free = own_free_cards(&badge, rules.ruleset());
            match &mut shared {
                Some(shared) => shared.retain(|card| free.contains(card)),
                None => shared = Some(free),
            }
        }
    }
    OwnBadge::Group(shared.unwrap_or_default())
}

/// What `rules` read `team`'s roster `slot` as under the team's `reading`:
/// his own tier with its card economy, no tier, or a check that failed
/// with its error (an empty slot fails too).
fn player_badge(
    rules: &aatf::Rules,
    reading: &aatf::TeamReading,
    team: &TeamView,
    slot: u8,
) -> OwnBadge {
    let Some(player) = team.player(slot) else {
        // The slot as the player list numbers it, from 01.
        return OwnBadge::Failed(format!(
            "slot {:02} of the roster holds no player",
            u32::from(slot) + 1
        ));
    };
    match rules.player_tier(reading, player) {
        Ok(Some(tier)) => match rules.card_limits(reading, player, &tier.id) {
            Ok(limits) => OwnBadge::Tier {
                label: tier.label.clone(),
                limits,
            },
            Err(error) => OwnBadge::Failed(error.to_string()),
        },
        Ok(None) => OwnBadge::NoTier,
        Err(error) => OwnBadge::Failed(error.to_string()),
    }
}

/// A `label`/`DragValue` pair over `shown` in `range`; on a change `store`
/// maps the shown value onto the player's stored one.
/// `clamp_existing_to_range` stays off: an egui number control clamps the
/// value it draws unless told not to, and a stored value past the range
/// would come back changed on the frame that drew it (drawing a player
/// never edits him).
pub(super) fn number<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    session: &mut Session,
    player_id: u32,
    label: impl Into<egui::WidgetText>,
    shown: T,
    range: RangeInclusive<T>,
    store: impl Fn(&mut PlayerEntry, T),
) -> egui::Response {
    ui.label(label);
    number_field(ui, session, &[player_id], shown, range, store)
}

/// `number`'s `DragValue` alone, for a caller drawing the label itself.
/// `players` is the members a change writes — the group's, or the one
/// player's.
fn number_field<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    session: &mut Session,
    players: &[u32],
    shown: T,
    range: RangeInclusive<T>,
    store: impl Fn(&mut PlayerEntry, T),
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
        edit_players(session, players, response.id.value(), |player| {
            store(player, shown);
        });
    }
    response
}

/// The disabled stand-in for a number the save's version does not store:
/// `-` inside the control's usual bounds (a Button at the DragValue's
/// minimum size, so an enabled version's control takes the same rect,
/// SE-GUI-06) drawn as a disabled number box, under `tooltip` (the `PES
/// NN+` tooltip, as `gated_label`'s).
pub(super) fn gated_number(ui: &mut egui::Ui, tooltip: String) {
    number_box_look(ui, |ui| {
        add_enabled(
            ui,
            false,
            egui::Button::new("-").min_size(ui.spacing().interact_size),
        )
    })
    .on_disabled_hover_text(tooltip);
}

/// The disabled stand-in for a field the group's view locks (the
/// draft's `lockGroupView`'s emptied inputs): an empty box in the same
/// rect the enabled control takes (`size`, its minimum: `interact_size`
/// where a `DragValue` sizes itself, the pair rows' box where the
/// control is added sized). No tooltip: a locked field is not gated on
/// a version, it just has no one value to show.
pub(super) fn locked_number(ui: &mut egui::Ui, size: egui::Vec2) {
    number_box_look(ui, |ui| {
        add_enabled(ui, false, egui::Button::new("").min_size(size))
    });
}

/// The label of a field the save's version does not store: dimmed as its
/// disabled control is, under the control's `PES NN+` tooltip, so the row
/// reads as a field this game does not have rather than one left to
/// fill. `Sense::CLICK` sends the label's text through the widget colours
/// `add_enabled` dims (a hover-sensed label paints the plain text colour);
/// `CLICK` alone, not `Sense::click()`, whose focus bit would offer a
/// focus the disabled label can never take.
pub(super) fn gated_label(ui: &mut egui::Ui, text: &str, tooltip: String) -> egui::Response {
    add_enabled(ui, false, egui::Label::new(text).sense(egui::Sense::CLICK))
        .on_disabled_hover_text(tooltip)
}

/// The tooltip naming the first version that stores `field` (`PES NN+`).
pub(super) fn gating_tooltip(field: PlayerField) -> String {
    format!(
        "PES {}+",
        first_version_with(field)
            .expect("a gated field is stored by some version")
            .number()
    )
}

/// The registered position's full names in `POSITIONS` order (the draft's
/// `POS_FULL`, one spelling throughout — not the Team TOML/TSV's own
/// table, whose mixed "Center Back" and "Centre Forward" the parity
/// output keeps).
pub(super) const POSITIONS_FULL: [&str; 13] = [
    "Goalkeeper",
    "Centre Back",
    "Left Back",
    "Right Back",
    "Defensive Midfielder",
    "Centre Midfielder",
    "Left Midfielder",
    "Right Midfielder",
    "Attacking Midfielder",
    "Left Wing Forward",
    "Right Wing Forward",
    "Second Striker",
    "Centre Forward",
];

/// `stored`'s position as the registered-position combo shows it,
/// `<abbr> - <full name>` (`CB - Centre Back`, British spelling), `?`
/// past the table.
pub(super) fn position_label(stored: u8) -> String {
    match POSITIONS.get(usize::from(stored)) {
        Some(abbr) => format!("{abbr} - {}", POSITIONS_FULL[usize::from(stored)]),
        None => "?".to_owned(),
    }
}

/// `stored`'s foot/hand label (`FOOT` title-cased), its number when past
/// the table.
pub(super) fn foot_label(stored: u8) -> String {
    FOOT.get(usize::from(stored))
        .map(|name| title_case(name))
        .unwrap_or_else(|| stored.to_string())
}

#[cfg(test)]
mod tests;

//! The Squad table's columns measured: how wide each one is and how tall the
//! column headings' row, kept from one draw to the next.

use crate::session::Session;

use super::columns::{self, Cell, CellRead, RowRead};
use super::grid::{CELL_PAD, CHIP_TEXT_PAD, HELD_PAD};
use super::headings::HEADING_UP_PAD;

/// The egui memory id the measured column widths are kept under: one
/// entry, the last team shown, the save's revision, the ruleset, the
/// Show row's choices and the screen scale it measured — a ruleset change
/// moves cards between Skills and the aside group, and two Show choices
/// can give the same number of held columns with other cards in them, so
/// the same widths would land on other columns.
const WIDTHS_ID: &str = "save_editor squad column widths";

/// What `widths` keeps under `WIDTHS_ID`: the team, the save's revision,
/// the ruleset's key (its built-in stem or imported file name), the Show
/// row's groups and Cards mode the measure is of, the screen's pixels per
/// point it was taken at, then the measure itself.
type KeptWidths = (
    u32,
    u64,
    Option<String>,
    Vec<String>,
    columns::CardsShown,
    f32,
    (Vec<f32>, f32),
);

/// The columns' widths and the column headings' row's height: each
/// column as wide as its widest text — an upward heading counting its
/// line height, the headings that read across (the positions' codes)
/// their width, a row's value and the texts it always has room for
/// (`Column::room_for`) their width — plus `CELL_PAD` each side,
/// a group's last column wider where the group would else be narrower
/// than its name, and the row as tall as the longest upward heading's
/// text plus `HEADING_UP_PAD` (the draft's `.sqheads th`). The row's height
/// comes from every heading the save's version has, the columns the
/// Show row hides among them, so no Show choice moves the table; the
/// widths still come from the shown columns. Measured once per shown
/// team, ruleset, Show choices and screen scale at a save's revision and
/// kept under `WIDTHS_ID`: a frame runs per input event, and the font
/// pass over every column's every row is too much for one.
pub(super) fn widths(
    ui: &egui::Ui,
    session: &Session,
    shown: &columns::Shown,
    team_id: u32,
    cols: &[columns::Column],
    rows: &[RowRead],
) -> (Vec<f32>, f32) {
    let id = egui::Id::unique(WIDTHS_ID);
    let revision = session.revision();
    let ruleset = shown.rules.map(|active| active.key.as_str());
    let scale = ui.ctx().pixels_per_point();
    let kept = ui.ctx().data(|data| data.get_temp::<KeptWidths>(id));
    if let Some((at_team, at_revision, at_ruleset, at_groups, at_cards, at_scale, measured)) = kept
        && at_team == team_id
        && at_revision == revision
        && at_ruleset.as_deref() == ruleset
        && at_groups == shown.groups
        && at_cards == shown.cards
        && at_scale == scale
    {
        return measured;
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let galley = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
    };
    // The row's height comes from every column the save's version has,
    // the Show row's hidden ones among them, not only those in view or
    // shown: it is the same however far the table is scrolled and under
    // every Show choice. The upward ones alone count: they are far longer
    // than a line of text is high.
    let all_groups = crate::settings::default_squad_groups();
    let every = columns::columns(
        session.file().version(),
        &columns::Shown {
            rules: shown.rules,
            groups: &all_groups,
            cards: columns::CardsShown::All,
        },
        rows,
    );
    let head_height = every
        .iter()
        .filter(|column| column.reads_up())
        .map(|column| galley(&column.heading).mesh_bounds.width())
        .fold(0.0_f32, f32::max);
    let mut widths: Vec<f32> = cols
        .iter()
        .map(|column| {
            let heading = galley(&column.heading);
            let held = matches!(column.cell, CellRead::Held { .. });
            let mut widest = if held {
                // The run's one heading spans its columns; a held
                // column is as wide as its widest chip.
                0.0
            } else if column.reads_up() {
                // A box, narrower than this, asks for no more.
                heading.size().y
            } else {
                heading.size().x
            };
            for text in column.room_for() {
                widest = widest.max(galley(&text).size().x);
            }
            for row in rows {
                match column.cell(row) {
                    Cell::Text(text) => widest = widest.max(galley(&text).size().x),
                    Cell::Rating(stored) => {
                        widest = widest.max(galley(&columns::rating_letter(stored)).size().x);
                    }
                    Cell::Held {
                        card: Some(card), ..
                    } => {
                        widest = widest.max(galley(&card).size().x);
                    }
                    Cell::Held { card: None, .. } | Cell::Radio(_) | Cell::Check(_) => {}
                }
            }
            if held {
                widest + 2.0 * (CHIP_TEXT_PAD + HELD_PAD)
            } else {
                widest + 2.0 * CELL_PAD
            }
        })
        .collect();
    // A group's name spans its columns, and so does the cards-held run's one
    // heading: the group is at least as wide as either with the cells'
    // padding, the room missing going to its last column.
    let mut end = 0;
    for run in cols.chunk_by(|a, b| a.group == b.group) {
        let start = end;
        end += run.len();
        let mut text = galley(run[0].group.title()).size().x;
        if run[0].group == columns::Group::Held {
            text = text.max(galley(columns::HELD_HEADING).size().x);
        }
        let need = text + 2.0 * CELL_PAD;
        let have: f32 = widths[start..end].iter().sum();
        if have < need {
            widths[end - 1] += need - have;
        }
    }
    let measured = (widths, head_height + HEADING_UP_PAD);
    let kept: KeptWidths = (
        team_id,
        revision,
        ruleset.map(str::to_owned),
        shown.groups.to_vec(),
        shown.cards,
        scale,
        measured.clone(),
    );
    ui.ctx().data_mut(|data| {
        data.insert_temp(id, kept);
    });
    measured
}

/// Drops the column widths `widths` measured and kept under `WIDTHS_ID`:
/// an imported rules file replacing a copy under the same file name
/// keeps the ruleset's key, so a measure taken of the old file's columns
/// would land on the new file's.
pub(in crate::view) fn forget_widths(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.remove::<KeptWidths>(egui::Id::unique(WIDTHS_ID));
    });
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use pes_savefile::interchange::team_toml::labels::{SKILLS, card_name};
    use pes_version::PesVersion;
    use team_widgets::cards::playing_styles;

    use super::*;
    use crate::nations::nations;
    use crate::view::{ActiveRules, abilities};

    /// The PES 2021 fixture opened from a folder of `test`'s own.
    fn opened(test: &str) -> Session {
        let path = crate::test_support::scratch(test).join("EDIT00000000");
        std::fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        Session::open(&path, studio_core::Recorder::default()).unwrap()
    }

    /// What `contents` answers in a frame drawn with the window's fonts.
    fn in_frame<R>(ctx: &egui::Context, mut contents: impl FnMut(&egui::Ui) -> R) -> R {
        let mut result = None;
        ctx.run_ui(egui::RawInput::default(), |ui| result = Some(contents(ui)))
            .drop_without_applying_deltas();
        result.expect("run_ui calls the closure")
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        studio_core::theme::install(&ctx);
        ctx
    }

    /// `team_id`'s table measured under `shown`.
    fn measure(
        ctx: &egui::Context,
        session: &Session,
        shown: &columns::Shown,
        team_id: u32,
    ) -> (Vec<f32>, f32) {
        let file = session.file();
        let rows = columns::team_rows(file, file.team(team_id).unwrap());
        let cols = columns::columns(file.version(), shown, &rows);
        in_frame(ctx, |ui| widths(ui, session, shown, team_id, &cols, &rows))
    }

    /// How wide `text` is in a cell.
    fn text_width(ctx: &egui::Context, text: &str) -> f32 {
        in_frame(ctx, |ui| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let color = egui::Color32::PLACEHOLDER;
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, color)
                .size()
                .x
        })
    }

    // The columns are measured once: a draw that changes nothing reads what
    // the last one kept, and another team, an edit, another ruleset and
    // another choice of the Show row each measure again. What is kept is
    // overwritten with a mark, which only a draw that measures replaces.
    #[test]
    fn the_columns_are_measured_again_only_when_something_changed() {
        let ctx = context();
        let mut session = opened("squad_widths_kept");
        let rules = |key: &str| ActiveRules {
            setting: key.to_owned(),
            key: key.to_owned(),
            rules: Arc::new(aatf::Rules::official()),
            logo: None,
        };
        let (rules, others) = (rules("autumn26"), rules("cup.4ccrules"));
        let groups = crate::settings::default_squad_groups();
        let shown = columns::Shown {
            rules: Some(&rules),
            groups: &groups,
            cards: columns::CardsShown::All,
        };
        let mark = (vec![7.0], 7.0);
        let overwrite = || {
            let id = egui::Id::unique(WIDTHS_ID);
            ctx.data_mut(|data| {
                let mut kept = data.get_temp::<KeptWidths>(id).expect("a measure is kept");
                kept.6 = mark.clone();
                data.insert_temp(id, kept);
            });
        };
        let real = measure(&ctx, &session, &shown, 722);
        assert_ne!(real, mark, "premise: the mark is no real measure");

        overwrite();
        assert_eq!(
            measure(&ctx, &session, &shown, 722),
            mark,
            "nothing changed: what was kept"
        );
        assert_ne!(measure(&ctx, &session, &shown, 717), mark, "another team");

        measure(&ctx, &session, &shown, 722);
        overwrite();
        let other = columns::Shown {
            rules: Some(&others),
            ..shown
        };
        assert_ne!(
            measure(&ctx, &session, &other, 722),
            mark,
            "another ruleset"
        );

        for (what, groups, cards) in [
            ("a group unticked", &groups[1..], columns::CardsShown::All),
            ("the cards held", &groups[..], columns::CardsShown::Owned),
        ] {
            measure(&ctx, &session, &shown, 722);
            overwrite();
            let other = columns::Shown {
                rules: Some(&rules),
                groups,
                cards,
            };
            assert_ne!(measure(&ctx, &session, &other, 722), mark, "{what}");
        }

        measure(&ctx, &session, &shown, 722);
        overwrite();
        let id = session.slot_player(722, 0).expect("/gd/'s first player");
        let mut entry = session.file().player(id).unwrap().clone();
        entry.stats.finishing = entry.stats.finishing.wrapping_add(1);
        session.edit_players(vec![entry]);
        assert_ne!(measure(&ctx, &session, &shown, 722), mark, "an edit");

        overwrite();
        ctx.set_pixels_per_point(1.25);
        assert_ne!(
            measure(&ctx, &session, &shown, 722),
            mark,
            "another screen scale"
        );
    }

    // Picking another team moves no column: a team of light players with the
    // shortest playing style, a one-digit nation and one-digit shirt numbers
    // gets the same widths as one with the longest and three digits each. The
    // playing style's column has room for the longest name of any version.
    #[test]
    fn every_team_gets_the_same_column_widths() {
        let ctx = context();
        let groups = crate::settings::default_squad_groups();
        let shown = columns::Shown {
            rules: None,
            groups: &groups,
            cards: columns::CardsShown::All,
        };
        let width = |(_, name): &(u8, String)| text_width(&ctx, name);
        let longest = PesVersion::ALL
            .iter()
            .flat_map(|&version| playing_styles(version))
            .map(|style| width(&style))
            .fold(0.0_f32, f32::max);
        let mut styles = playing_styles(PesVersion::Pes21);
        styles.sort_by(|a, b| width(a).total_cmp(&width(b)));
        let (short, long) = (styles[0].0, styles[styles.len() - 1].0);
        let nations: Vec<u16> = nations(PesVersion::Pes21)
            .iter()
            .map(|(id, _)| *id)
            .collect();
        let nation = |digits: usize| {
            let id = nations.iter().find(|id| id.to_string().len() == digits);
            *id.expect("a nation of so many digits")
        };
        let mut session = opened("squad_widths_teams");
        let teams = [
            (722, short, 60, nation(1), 7),
            (717, long, 105, nation(3), 100),
        ];
        for (team_id, style, weight, nation, number) in teams {
            let mut team = session.file().team(team_id).unwrap().clone();
            for slot in &mut team.roster {
                slot.number = number;
            }
            let ids = team.roster.iter().map(|slot| slot.player_id);
            let entries = ids.filter(|&id| id != 0).map(|id| {
                let mut entry = session.file().player(id).unwrap().clone();
                entry.positions.playing_style = style;
                entry.basic.weight = weight;
                entry.basic.nationality = nation;
                entry
            });
            let entries = entries.collect();
            session.edit_entries(entries, vec![team]);
        }
        let (light, heavy) = (
            measure(&ctx, &session, &shown, 722),
            measure(&ctx, &session, &shown, 717),
        );
        assert_eq!(light, heavy);

        let file = session.file();
        let rows = columns::team_rows(file, file.team(722).unwrap());
        let at = columns::columns(file.version(), &shown, &rows)
            .iter()
            .position(|column| column.heading == abilities::PLAYING_STYLE_LABEL)
            .expect("the playing style's column");
        assert_eq!(light.0[at], longest + 8.0);
    }

    // Room is kept for the longest text a cell can hold in these columns
    // alone. The boxes and the letters of the others need no more than their
    // heading, and three digits' room would widen each of them.
    #[test]
    fn only_the_columns_whose_texts_vary_keep_room() {
        let session = opened("squad_widths_room");
        let groups = crate::settings::default_squad_groups();
        let shown = columns::Shown {
            rules: None,
            groups: &groups,
            cards: columns::CardsShown::All,
        };
        let file = session.file();
        let rows = columns::team_rows(file, file.team(722).unwrap());
        let cols = columns::columns(file.version(), &shown, &rows);
        let roomy: Vec<&str> = cols
            .iter()
            .filter(|column| !column.room_for().is_empty())
            .map(|column| column.name.as_str())
            .collect();
        assert_eq!(
            roomy,
            [
                "Shirt number",
                "Nation",
                "Height",
                "Weight",
                "Playing style"
            ]
        );
    }

    // A column of held cards leaves its widest chip's text 7 points each
    // side: 2 to the chip's edge and 5 inside it. The run is never narrower
    // than its one heading, `Cards held`, with 4 points each side.
    #[test]
    fn the_held_cards_columns_fit_their_widest_chip_and_their_heading() {
        let ctx = context();
        let mut session = opened("squad_widths_held");
        let ids: Vec<u32> = (0..2)
            .map(|slot| session.slot_player(722, slot).expect("a /gd/ player"))
            .collect();
        let groups = crate::settings::default_squad_groups();
        let shown = columns::Shown {
            rules: None,
            groups: &groups,
            cards: columns::CardsShown::Owned,
        };
        let cols = |session: &Session| {
            let file = session.file();
            let rows = columns::team_rows(file, file.team(722).unwrap());
            columns::columns(file.version(), &shown, &rows)
        };
        // The widths of the run once the first two players hold `cards`.
        let mut run = |cards: [&[usize]; 2]| -> Vec<f32> {
            let entries = ids.iter().zip(cards).map(|(&id, cards)| {
                let mut entry = session.file().player(id).unwrap().clone();
                entry.skills = pes_savefile::model::PlayerSkills::default();
                for &card in cards {
                    entry.skills.skills[card] = true;
                }
                entry
            });
            let entries = entries.collect();
            session.edit_players(entries);
            let (widths, _) = measure(&ctx, &session, &shown, 722);
            cols(&session)
                .iter()
                .zip(widths)
                .filter(|(column, _)| matches!(column.cell, CellRead::Held { .. }))
                .map(|(_, width)| width)
                .collect()
        };
        let chip: Vec<f32> = SKILLS
            .iter()
            .map(|skill| text_width(&ctx, &card_name(skill)))
            .collect();
        let heading = text_width(&ctx, "Cards held") + 8.0;
        let by_width = |a: &usize, b: &usize| chip[*a].total_cmp(&chip[*b]);
        let room = |card: &usize| chip[*card] + 14.0;
        let fits = (0..SKILLS.len())
            .filter(|card| room(card) < heading)
            .max_by(by_width)
            .expect("a card narrower than the heading");
        let wider = (0..SKILLS.len())
            .filter(|card| room(card) > heading)
            .min_by(by_width)
            .expect("a card wider than the heading");
        assert!(
            heading - room(&fits) < 8.0 && room(&wider) - heading < 8.0,
            "premise: one fits by a little and the other does not: {} {} {heading}",
            room(&fits),
            room(&wider)
        );

        assert_eq!(run([&[], &[]]), [heading], "no card held");
        assert_eq!(run([&[fits], &[]]), [heading], "a chip that fits");
        assert_eq!(run([&[wider], &[]]), [room(&wider)], "one that does not");
        assert_eq!(
            run([&[fits], &[wider]]),
            [room(&wider)],
            "the widest of the rows'"
        );
        let mut both = [fits, wider];
        both.sort_unstable();
        assert_eq!(
            run([&both, &[]]),
            both.map(|card| room(&card)),
            "two columns, which need no more room for the heading"
        );
    }
}

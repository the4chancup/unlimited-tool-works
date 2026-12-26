//! The Squad table's columns measured: how wide each one is and how tall the
//! column headings' row, kept from one draw to the next.

use crate::session::Session;

use super::columns::{self, Cell, CellRead, RowRead};
use super::grid::{BOX_SIDE, CELL_PAD, CHIP_TEXT_PAD, HELD_PAD};
use super::headings::{HEADING_ACROSS_PAD, HEADING_UP_PAD};

/// The egui memory id the measured column widths are kept under: one
/// entry, the last team shown, the save's revision, the ruleset and the
/// Show row's choices it measured — a ruleset change moves cards
/// between Skills and the aside group, and two Show choices can give
/// the same number of held columns with other cards in them, so the
/// same widths would land on other columns.
const WIDTHS_ID: &str = "save_editor squad column widths";

/// What `widths` keeps under `WIDTHS_ID`: the team, the save's revision,
/// the ruleset's key (its built-in stem or imported file name), the Show
/// row's groups and Cards mode the measure is of, then the measure
/// itself.
type KeptWidths = (
    u32,
    u64,
    Option<String>,
    Vec<String>,
    columns::CardsShown,
    (Vec<f32>, f32),
);

/// The columns' widths and the column headings' row's height: each
/// column as wide as its widest text — an upward heading counting its
/// line height, the headings that read across (the positions' codes)
/// their width, a row's value its width — plus `CELL_PAD` each side,
/// and the row as tall as the longest upward heading's text plus
/// `HEADING_UP_PAD` (the draft's `.sqheads th`; the headings read
/// upwards so a column is only as wide as its values). The row's height
/// comes from every heading the save's version has, the columns the
/// Show row hides among them, so no Show choice moves the table; the
/// widths still come from the shown columns. Measured once per shown
/// team, ruleset and Show choices at a save's revision and kept under
/// `WIDTHS_ID`: a frame runs per input event, and the font pass over
/// every column's every row is too much for one.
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
    let kept = ui.ctx().data(|data| data.get_temp::<KeptWidths>(id));
    if let Some((at_team, at_revision, at_ruleset, at_groups, at_cards, measured)) = kept
        && at_team == team_id
        && at_revision == revision
        && at_ruleset.as_deref() == ruleset
        && at_groups == shown.groups
        && at_cards == shown.cards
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
    // every Show choice. It is at least what a heading that reads
    // across needs: its line and `HEADING_ACROSS_PAD`.
    let across = ui.text_style_height(&egui::TextStyle::Body) + HEADING_ACROSS_PAD;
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
                heading.size().y
            } else {
                heading.size().x
            };
            widest = match column.cell {
                CellRead::Captain | CellRead::Skill(_) | CellRead::ComStyle(_) => {
                    widest.max(BOX_SIDE)
                }
                _ => widest,
            };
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
    // The cards-held run's one heading spans its columns: the run is at
    // least as wide as `Cards held` with the cells' padding, any room
    // it needs beyond its chips going to its last column.
    let held_at: Vec<usize> = cols
        .iter()
        .enumerate()
        .filter_map(|(at, column)| matches!(column.cell, CellRead::Held { .. }).then_some(at))
        .collect();
    if let Some(&last) = held_at.last() {
        let need = galley(columns::HELD_HEADING).size().x + 2.0 * CELL_PAD;
        let have: f32 = held_at.iter().map(|&at| widths[at]).sum();
        if have < need {
            widths[last] += need - have;
        }
    }
    let measured = (widths, (head_height + HEADING_UP_PAD).max(across));
    let kept: KeptWidths = (
        team_id,
        revision,
        ruleset.map(str::to_owned),
        shown.groups.to_vec(),
        shown.cards,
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

    use super::*;
    use crate::view::ActiveRules;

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
                kept.5 = mark.clone();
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

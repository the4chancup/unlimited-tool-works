//! The table's sums on plain numbers, with no window.

use pes_savefile::fixture_save;
use pes_savefile::schema::fields::PlayerField;

use super::super::columns::{CardsShown, Column, Group, Shown, team_rows};
use super::*;

/// /gd/'s columns with one of its players holding three cards, so that the
/// cards-held run is three columns.
fn held_columns() -> Vec<Column> {
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let id = file.team(722).unwrap().roster[0].player_id;
    let player = file.player_mut(id).expect("/gd/'s first player");
    player.skills = pes_savefile::model::PlayerSkills::default();
    player.skills.skills[..3].fill(true);
    let groups = crate::settings::default_squad_groups();
    let shown = Shown {
        rules: None,
        groups: &groups,
        cards: CardsShown::Owned,
    };
    let cols = columns::columns(
        file.version(),
        &shown,
        &team_rows(&file, file.team(722).unwrap()),
    );
    let held = cols.iter().filter(|column| column.group == Group::Held);
    assert_eq!(held.count(), 3, "premise: three columns of held cards");
    cols
}

/// The first column of `group`.
fn first_of(cols: &[Column], group: Group) -> &Column {
    cols.iter()
        .find(|column| column.group == group)
        .expect("the group is shown")
}

/// The column a sort by `field` names.
fn by_field(cols: &[Column], field: PlayerField) -> &Column {
    cols.iter()
        .find(|column| column.sort_by() == SortBy::Field(field))
        .expect("the field has a column")
}

fn sort(by: SortBy) -> Sort {
    Sort {
        by,
        greatest_first: true,
    }
}

#[test]
fn the_columns_are_laid_end_to_end_from_the_frozen_ones() {
    let cols = held_columns();
    let placed = place_columns(&cols[..3], &[20.5, 31.0, 44.25]);
    let places: Vec<(f32, f32)> = placed.iter().map(|placed| (placed.x, placed.w)).collect();
    assert_eq!(places, [(254.0, 20.5), (274.5, 31.0), (305.5, 44.25)]);

    // The table is as wide as its last column's right, or as the frozen
    // ones alone.
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let width = |placed: &[Placed]| {
        TableModel {
            team: file.team(722).unwrap(),
            placed,
            columns: &cols,
            rows: &[],
            marks: None,
        }
        .width()
    };
    assert_eq!(width(&placed), 349.75);
    assert_eq!(width(&[]), 254.0);
}

#[test]
fn the_sorts_span_is_its_column_or_the_whole_run_of_held_cards() {
    let cols = held_columns();
    let height = by_field(&cols, PlayerField::Height);
    let held: Vec<&Column> = cols
        .iter()
        .filter(|column| column.group == Group::Held)
        .collect();
    let place = |column, x, w| Placed { column, x, w };
    let placed = [
        place(height, 232.0, 30.25),
        place(held[0], 262.25, 60.5),
        place(held[1], 322.75, 40.0),
        place(held[2], 362.75, 71.5),
    ];
    let by_height = sort(SortBy::Field(PlayerField::Height));
    let by_held = sort(SortBy::Held);
    assert_eq!(
        sorted_span(&placed, Some(&by_height)),
        Some((232.0, 262.25))
    );
    assert_eq!(sorted_span(&placed, Some(&by_held)), Some((262.25, 434.25)));
    assert_eq!(
        sorted_span(&placed[..2], Some(&by_held)),
        Some((262.25, 322.75)),
        "a run of one column"
    );
    // Pos is no scrollable column, and Weight has none here.
    for by in [SortBy::Position, SortBy::Field(PlayerField::Weight)] {
        assert_eq!(sorted_span(&placed, Some(&sort(by))), None);
    }
    assert_eq!(sorted_span(&placed, None), None);
}

#[test]
fn a_groups_run_ends_where_the_next_group_starts() {
    let cols = held_columns();
    let runs = |groups: &[Group]| {
        let placed: Vec<Placed> = groups
            .iter()
            .map(|&group| Placed {
                column: first_of(&cols, group),
                x: 0.0,
                w: 0.0,
            })
            .collect();
        group_runs(&placed)
    };
    use Group::{General, Held, Main};
    assert_eq!(runs(&[]), []);
    assert_eq!(runs(&[Main]), [(0, 0)]);
    assert_eq!(runs(&[Main, Main, Main]), [(0, 2)]);
    assert_eq!(
        runs(&[General, General, Main, Held, Held, Held]),
        [(0, 1), (2, 2), (3, 5)]
    );
    assert_eq!(
        runs(&[General, Main, Main, General]),
        [(0, 0), (1, 2), (3, 3)],
        "a group that comes twice has two runs"
    );
}

#[test]
fn the_reveal_reaches_past_the_frozen_span_and_the_headings() {
    let cols = held_columns();
    let placed = Placed {
        column: &cols[0],
        x: 300.5,
        w: 40.25,
    };
    // Row 4 stands from 140.5 to 160.5 under headings 60.5 high.
    let cell = reveal_rect(Some(&placed), 4, 37.5, 60.5);
    assert_eq!(
        cell,
        egui::Rect::from_min_max(egui::pos2(46.5, 80.0), egui::pos2(340.75, 160.5))
    );
    // Pos asks for no scroll across: where the frozen columns end.
    let pos = reveal_rect(None, 4, 37.5, 60.5);
    assert_eq!(
        pos,
        egui::Rect::from_min_max(egui::pos2(291.5, 80.0), egui::pos2(291.5, 160.5))
    );
}

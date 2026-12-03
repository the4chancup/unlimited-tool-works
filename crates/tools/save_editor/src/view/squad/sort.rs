//! The Squad table's sort (the draft's `SQ.sort`): a heading's click
//! orders the rows of the next draws by its column. It is a look: no
//! record moves and nothing becomes unsaved.

use pes_savefile::EditFile;
use pes_savefile::model::TeamEntry;
use pes_savefile::schema::fields::PlayerField;

use crate::session::selection;

use super::columns::{Cell, Column, RowRead};

/// The table's sort, kept across draws, teams and saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::view) struct Sort {
    /// The sorted column. A table without it draws the roster's order.
    pub(super) by: SortBy,
    /// Greatest first when set, smallest first when not.
    pub(super) greatest_first: bool,
}

/// A column as a sort names it. Not by its name alone, which two columns
/// can share: `Heading` is an ability stat and a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SortBy {
    /// The frozen Pos column.
    Position,
    /// The column reading this player field.
    Field(PlayerField),
    /// A column reading the team's record (the shirt number, the
    /// captain), by its name.
    Team(String),
    /// The cards-held columns, ranked by how many cards a player holds.
    Held,
}

/// A row's rank under the sorted column. `Text` first, so the `?` of a
/// slot's dangling id ranks under every number.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// A text that is no number.
    Text(String),
    /// A number, the stored value of a rating, a radio or a check, or
    /// the registered position's place in the game's order.
    Number(i32),
}

/// `rows` in `sort`'s order, ties keeping the roster's.
pub(super) fn sort_rows(
    file: &EditFile,
    team: &TeamEntry,
    cols: &[Column],
    rows: &mut [selection::Row],
    sort: &Sort,
) {
    let column = cols.iter().find(|column| column.sort_by() == sort.by);
    if column.is_none() && sort.by != SortBy::Position {
        return;
    }
    let rank = |row: &selection::Row| {
        let player = file.player(row.player_id);
        let Some(column) = column else {
            // The codes' alphabet would mix defenders with forwards.
            return player.map_or_else(
                || Rank::Text("?".to_owned()),
                |player| Rank::Number(i32::from(player.positions.registered)),
            );
        };
        let read = RowRead {
            version: file.version(),
            team,
            player,
            slot: row.slot,
        };
        match column.cell(&read) {
            Cell::Text(text) => match text.parse() {
                Ok(number) => Rank::Number(number),
                Err(_) => Rank::Text(text),
            },
            Cell::Rating(stored) => Rank::Number(i32::from(stored)),
            Cell::Radio(on) | Cell::Check(on) => Rank::Number(i32::from(on)),
            Cell::Held { count, .. } => Rank::Number(i32::try_from(count).unwrap_or(i32::MAX)),
        }
    };
    // Both directions are sorts of their own: a reversed list would turn
    // the ties round.
    if sort.greatest_first {
        rows.sort_by_cached_key(|row| std::cmp::Reverse(rank(row)));
    } else {
        rows.sort_by_cached_key(rank);
    }
}

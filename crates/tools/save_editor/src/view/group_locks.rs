//! The fields a selected group marks unshared (the draft's
//! `lockGroupView` and `blank`): a value every player in the group
//! shares is drawn and stays editable; a number box they do not share
//! is drawn empty and locked, a choice (a combo, a toggle, a rating
//! row) blank and live, and a card only some of them hold drawn with
//! the checkbox's mixed mark, rather than show the first player's own.

use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;
use pes_savefile::model::player::PlayerSkills;

use crate::session::Session;
use crate::view::abilities::SMALL_STATS;

/// Which of a group's fields the players do not share: `true` marks the
/// field, the group's view drawing a number box empty and locked, a
/// choice (a combo, a toggle, a rating row) blank but live, and a card
/// checkbox's mixed mark. Built by
/// `of` once a frame while a group is on. The small stats and ability
/// stats are kept by their index in `SMALL_STATS` and
/// `PlayerStats::abilities`, the positions' ratings by their index in
/// `PlayerPositions::playable`, the cards by `PlayerSkills`' own two
/// arrays.
#[derive(Default)]
pub(crate) struct GroupLocks {
    pub(crate) height: bool,
    pub(crate) weight: bool,
    /// `SMALL_STATS`' fields, by index there.
    pub(crate) small_stats: [bool; SMALL_STATS.len()],
    /// The ability stats, by `PlayerStats::abilities`' index.
    pub(crate) abilities: [bool; ABILITY_STATS.len()],
    /// The nation.
    pub(crate) nation: bool,
    /// The registered position.
    pub(crate) registered: bool,
    /// The playing style.
    pub(crate) playing_style: bool,
    /// The stronger foot.
    pub(crate) stronger_foot: bool,
    /// The stronger hand.
    pub(crate) stronger_hand: bool,
    /// The playable positions' ratings, by `PlayerPositions::playable`'s
    /// index.
    pub(crate) playable: [bool; 13],
    /// The skills and COM styles, a flag per card in `PlayerSkills`' own
    /// two arrays: `true` where some row holds the card and the first
    /// row does not, or the other way.
    pub(crate) cards: PlayerSkills,
}

impl GroupLocks {
    /// The fields `group`'s players do not share, read off `session`: a
    /// field is `true` when any of them stores a different value than
    /// the first row's — a card's flag when any row holds it and another
    /// does not. A row naming no player (an empty slot, a stale
    /// id) is skipped.
    pub(crate) fn of(session: &Session, group: &[(u32, u8)]) -> GroupLocks {
        let player = |&(team, slot)| {
            session
                .slot_player(team, slot)
                .and_then(|id| session.file().player(id))
        };
        let mut locks = GroupLocks::default();
        let mut players = group.iter().filter_map(player);
        let Some(first) = players.next() else {
            return locks;
        };
        let shared = first.stats.abilities();
        for other in players {
            locks.height |= other.basic.height != first.basic.height;
            locks.weight |= other.basic.weight != first.basic.weight;
            locks.nation |= other.basic.nationality != first.basic.nationality;
            locks.registered |= other.positions.registered != first.positions.registered;
            locks.playing_style |= other.positions.playing_style != first.positions.playing_style;
            locks.stronger_foot |= other.positions.stronger_foot != first.positions.stronger_foot;
            locks.stronger_hand |= other.positions.stronger_hand != first.positions.stronger_hand;
            for (index, small) in SMALL_STATS.iter().enumerate() {
                locks.small_stats[index] |= (small.get)(&other.stats) != (small.get)(&first.stats);
            }
            let own = other.stats.abilities();
            for (index, locked) in locks.abilities.iter_mut().enumerate() {
                *locked |= own[index] != shared[index];
            }
            for (index, locked) in locks.playable.iter_mut().enumerate() {
                *locked |= other.positions.playable[index] != first.positions.playable[index];
            }
            for (index, locked) in locks.cards.skills.iter_mut().enumerate() {
                *locked |= other.skills.skills[index] != first.skills.skills[index];
            }
            for (index, locked) in locks.cards.com_styles.iter_mut().enumerate() {
                *locked |= other.skills.com_styles[index] != first.skills.com_styles[index];
            }
        }
        locks
    }
}

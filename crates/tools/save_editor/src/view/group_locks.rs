//! The fields a selected group locks (the draft's `lockGroupView`): a
//! value every player in the group shares is drawn and stays editable;
//! one they do not share is drawn empty and locked rather than show the
//! first player's own.

use pes_savefile::interchange::team_toml::labels::ABILITY_STATS;

use crate::session::Session;
use crate::view::abilities::SMALL_STATS;

/// Which of a group's fields the players do not share: `true` locks the
/// field, the group's view drawing it empty and disabled. Built by `of`
/// once a frame while a group is on. The small stats and ability stats
/// are kept by their index in `SMALL_STATS` and
/// `PlayerStats::abilities`.
#[derive(Default)]
pub(crate) struct GroupLocks {
    /// Height.
    pub(crate) height: bool,
    /// Weight.
    pub(crate) weight: bool,
    /// `SMALL_STATS`' fields, by index there.
    pub(crate) small_stats: [bool; SMALL_STATS.len()],
    /// The ability stats, by `PlayerStats::abilities`' index.
    pub(crate) abilities: [bool; ABILITY_STATS.len()],
}

impl GroupLocks {
    /// The fields `group`'s players do not share, read off `session`: a
    /// field is `true` when any of them stores a different value than
    /// the first row's. A row naming no player (an empty slot, a stale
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
            for (index, small) in SMALL_STATS.iter().enumerate() {
                locks.small_stats[index] |= (small.get)(&other.stats) != (small.get)(&first.stats);
            }
            let own = other.stats.abilities();
            for (index, locked) in locks.abilities.iter_mut().enumerate() {
                *locked |= own[index] != shared[index];
            }
        }
        locks
    }
}

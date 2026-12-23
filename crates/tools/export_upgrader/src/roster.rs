//! The team's roster as the save records it: each rostered player's display
//! name, his worn boots and gloves IDs for pairing the item folders with
//! their wearers, the player whose face he copies, and his player ID for
//! reading his record when `settings.toml` is generated.

use std::collections::BTreeMap;

use pes_savefile::EditFile;
use pes_savefile::model::PlayerEntry;
use pes_savefile::model::names::display_name;

/// One rostered player of the resolved team, as the save records him (step 2).
#[derive(Debug)]
pub(crate) struct RosteredPlayer {
    /// The player ID the roster entry named and his record was read by
    /// (`team_id * 100 + NN`), for step 8's `save.player` read.
    pub(crate) id: u32,
    /// The save's name with its colour codes stripped (`pes_savefile`'s
    /// `display_name`).
    pub(crate) name: String,
    /// The custom boots ID his appearance record wears (the wearer map of
    /// the item folders' migration).
    pub(crate) boots_id: u32,
    /// The custom gloves ID his appearance record wears (the wearer map of
    /// the item folders' migration).
    pub(crate) gloves_id: u32,
    /// The player whose face the game shows on him; `None` when he copies no
    /// one.
    pub(crate) copies: Option<CopiedPlayer>,
}

/// The player another player's record copies the face of.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CopiedPlayer {
    /// His player ID.
    pub(crate) id: u32,
    /// Who he is, when he plays in one of the save's own teams. `None` for any
    /// other ID, a stock player's or one no player has.
    pub(crate) of_save: Option<SavePlayer>,
}

/// A player of one of the save's teams, by the names the save gives.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SavePlayer {
    /// His name, its colour codes stripped.
    pub(crate) name: String,
    /// His team's name, its colour codes stripped (`/co/`).
    pub(crate) team: String,
}

/// The ID of the player whose face `player`'s record copies, `None` when it
/// copies no one: the ID is 0 or his own. The record's base-copy flag
/// (`edit_flags.base_copy`) is not read, because the game shows the copy with
/// the flag clear too.
fn copied_id(player: &PlayerEntry) -> Option<u32> {
    let id = player.appearance.base_copy_id;
    (id != 0 && id != player.id).then_some(id)
}

/// The player `id` of the save's team numbered `id / 100`; `None` when `save`
/// holds no such team or its roster does not hold him.
fn save_player(save: &EditFile, id: u32) -> Option<SavePlayer> {
    let team = save.team(id / 100)?;
    if !team.roster.iter().any(|slot| slot.player_id == id) {
        return None;
    }
    Some(SavePlayer {
        name: display_name(&save.player(id)?.name),
        team: display_name(&team.name),
    })
}

/// The resolved team's rostered players by slot (1-23), read by player ID
/// (`team_id * 100 + slot`, `spec/aesthetics_export/player_folders.md`
/// "Savefile identity"), never by roster position: a real save's roster need
/// not be in slot order.
#[derive(Debug)]
pub(crate) struct Roster(pub(crate) BTreeMap<u8, RosteredPlayer>);

impl Roster {
    /// The roster of the save's team `team` (its record ID, whatever the
    /// save numbers it) in `save`: every roster entry whose player ID is the
    /// team's `team_id * 100 + NN` with NN 1-23 and whose record the save
    /// holds. A roster entry naming a player of another team (a real save's
    /// roster may hold a transferred player) is not a slot of this team's
    /// folders: it is skipped.
    pub(crate) fn read(save: &EditFile, team: u32) -> Roster {
        let mut players = BTreeMap::new();
        if let Some(team) = save.team(team) {
            for slot in &team.roster {
                // The slot number is the last two digits of the team's own
                // player ID (`team_id * 100 + NN`); 0 (empty) and any other
                // team's ID fail it.
                let Some(nn) = slot
                    .player_id
                    .checked_sub(team.id * 100)
                    .filter(|nn| (1..=23).contains(nn))
                else {
                    continue;
                };
                let Some(player) = save.player(slot.player_id) else {
                    continue;
                };
                players.insert(
                    nn as u8,
                    RosteredPlayer {
                        id: slot.player_id,
                        name: display_name(&player.name),
                        boots_id: player.appearance.boots_id,
                        gloves_id: player.appearance.gloves_id,
                        copies: copied_id(player).map(|id| CopiedPlayer {
                            id,
                            of_save: save_player(save, id),
                        }),
                    },
                );
            }
        }
        Roster(players)
    }

    /// The player rostered at `slot` (1-23), if any.
    pub(crate) fn get(&self, slot: u8) -> Option<&RosteredPlayer> {
        self.0.get(&slot)
    }
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;

    /// The PES 21 fixture save with `edit` applied to its model, saved back.
    fn edited_save(edit: impl FnOnce(&mut EditFile)) -> EditFile {
        edited_save_of(PesVersion::Pes21, edit)
    }

    /// `edited_save` of `version`'s fixture save.
    fn edited_save_of(version: PesVersion, edit: impl FnOnce(&mut EditFile)) -> EditFile {
        let mut file = EditFile::from_bytes(&pes_savefile::fixture_save(version))
            .expect("the fixture save loads");
        edit(&mut file);
        file
    }

    #[test]
    fn the_roster_is_read_by_player_id_never_position() {
        let file = edited_save(|file| {
            let team = file.team_mut(714).unwrap();
            // A roster out of slot order, an entry of another team (a
            // transferred player) and an empty entry.
            team.roster.swap(0, 22);
            team.roster[5].player_id = 71523;
        });
        let roster = Roster::read(&file, 714);
        // The swapped entries land on their own slots by ID.
        assert!(roster.get(23).is_some(), "71423 at its own slot");
        assert_eq!(
            roster.get(1).unwrap().name,
            display_name(&file.player(71401).unwrap().name)
        );
        // 71523's entry contributes nothing: the slot it replaced is empty.
        assert!(roster.get(6).is_none());
    }

    #[test]
    fn a_record_copies_the_player_its_id_names_unless_it_is_his_own() {
        let save = edited_save(|file| {
            for (id, copied) in [
                (71401, 71401),
                (71402, 0),
                (71403, 7511),
                (71404, 71402),
                (71405, 71503),
                (71406, 71504),
            ] {
                file.player_mut(id).unwrap().appearance.base_copy_id = copied;
            }
            file.player_mut(71402).unwrap().name = "\u{11}c789922ffsnuffy".to_owned();
            file.player_mut(71503).unwrap().name = "Drawfag".to_owned();
            // 71504 keeps his record and leaves his team's roster.
            let team = file.team_mut(715).unwrap();
            let entry = team.roster.iter_mut().find(|slot| slot.player_id == 71504);
            entry.unwrap().player_id = 0;
        });
        assert!(save.player(71504).is_some(), "premise: his record stays");
        let roster = Roster::read(&save, 714);
        let of_save = |name: &str, team: &str| {
            Some(SavePlayer {
                name: name.to_owned(),
                team: team.to_owned(),
            })
        };
        for (slot, expected) in [
            (1, None),
            (2, None),
            (3, Some((7511, None))),
            (4, Some((71402, of_save("snuffy", "/co/")))),
            (5, Some((71503, of_save("Drawfag", "/d/")))),
            (6, Some((71504, None))),
        ] {
            let expected = expected.map(|(id, of_save)| CopiedPlayer { id, of_save });
            assert_eq!(roster.get(slot).unwrap().copies, expected, "slot {slot}");
        }
    }

    #[test]
    fn a_record_copies_whatever_its_base_copy_flag_says() {
        let save = edited_save_of(PesVersion::Pes17, |file| {
            for (id, flag) in [(71401, false), (71402, true)] {
                let player = file.player_mut(id).unwrap();
                player.appearance.base_copy_id = 7511;
                player.edit_flags.base_copy = Some(flag);
            }
        });
        let save = EditFile::from_bytes(&save.to_bytes(&[7; 320]).unwrap()).unwrap();
        for (id, flag) in [(71401, false), (71402, true)] {
            let stored = save.player(id).unwrap().edit_flags.base_copy;
            assert_eq!(stored, Some(flag), "premise: {id}'s flag");
        }
        let roster = Roster::read(&save, 714);
        for slot in [1, 2] {
            let copied = roster.get(slot).unwrap().copies.as_ref();
            assert_eq!(copied.map(|copied| copied.id), Some(7511), "slot {slot}");
        }
    }

    #[test]
    fn an_empty_entry_is_no_slot() {
        let file = edited_save(|file| {
            let team = file.team_mut(714).unwrap();
            let position = team
                .roster
                .iter()
                .position(|slot| slot.player_id == 71423)
                .unwrap();
            team.roster[position].player_id = 0;
        });
        let roster = Roster::read(&file, 714);
        assert!(roster.get(23).is_none());
        assert!(roster.get(1).is_some());
    }
}

//! `EditFile`: the whole save, open in memory. The one module that composes
//! `container` (bytes ↔ decrypted sections) and `codec` (sections ↔ fields):
//! it keeps the retained container and every unmodeled payload byte, so a
//! `to_bytes` patches only the modeled records and re-encrypts.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pes_version::PesVersion;

use crate::codec::{
    CodecError, read_player, read_player_into, read_roster_into, read_tactics_into, read_team,
    write_player, write_roster, write_tactics, write_team,
};
use crate::container::{ContainerError, SaveContainer};
use crate::model::names::display_name;
use crate::model::player::PlayerEntry;
use crate::model::team::TeamEntry;
use crate::schema::{COACH_RECORD_SIZE, SectionLayout, VersionSchema, schema_for};

/// An open save: the retained container plus the decoded players and teams.
#[derive(Clone)]
pub struct EditFile {
    container: SaveContainer,
    schema: &'static VersionSchema,
    players: Vec<PlayerEntry>,
    /// Where each id stood in `players` at the load, the first of two entries
    /// with one id. An edit can move an entry or write its id, so read it
    /// through `player_position`, which checks the entry. Shared by the
    /// clones.
    loaded_positions: Arc<HashMap<u32, usize>>,
    /// The appearance record index of each player (PES 15/16 only).
    appearance_records: Vec<usize>,
    teams: Vec<TeamEntry>,
}

/// A team's own record bytes in the open save, as loaded: slices of the
/// retained payload, so an edit made through `team_mut` is not in them (the
/// Texport writer writes the entry over them).
pub struct TeamRecords<'a> {
    /// The team record.
    pub team: &'a [u8],
    /// The coach record the team's manager id names, as edited (the id the
    /// Texport writer writes over the team record); `None` when the version
    /// has no coach section or no record carries that id.
    pub coach: Option<&'a [u8]>,
    /// The roster record.
    pub roster: &'a [u8],
    /// The tactics record.
    pub tactics: &'a [u8],
}

/// Why a buffer is not a loadable save, or the save cannot be written.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The container crypto failed.
    #[error(transparent)]
    Container(#[from] ContainerError),
    /// A record codec failed.
    #[error(transparent)]
    Codec(#[from] CodecError),
    /// File I/O failed (`load`/`save`, native only).
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A section's count or records run past the payload.
    #[error("{section}: {detail}")]
    Layout {
        /// The malformed section.
        section: &'static str,
        /// What is wrong with it.
        detail: String,
    },
    /// A record names an id the owning section lacks.
    #[error("{section}: record id {id} has no matching record")]
    RecordId {
        /// The section the stray record sits in.
        section: &'static str,
        /// The unmatched id.
        id: u32,
    },
    /// Two teams have the same manager (`save`, PES 17 and later).
    #[error("{first} and {second} have the same Manager ID, {manager}: give each team its own")]
    SharedManager {
        /// The first team's id and name.
        first: String,
        /// The second team's id and name.
        second: String,
        /// Their manager id.
        manager: u32,
    },
    /// A team's manager id names no coach record (`save`, PES 17 and later).
    #[error("{team} has Manager ID {manager}, which no manager in the save has")]
    NoManager {
        /// The team's id and name.
        team: String,
        /// Its manager id.
        manager: u32,
    },
}

/// The record count of a section and its bounds-checked record slices.
fn section_records<'a>(
    payload: &'a [u8],
    section: &SectionLayout,
    size: usize,
    name: &'static str,
) -> Result<Vec<&'a [u8]>, SaveError> {
    if section.count_offset + 2 > payload.len() {
        return Err(SaveError::Layout {
            section: name,
            detail: format!(
                "count offset {} is past the {}-byte payload",
                section.count_offset,
                payload.len()
            ),
        });
    }
    let count = u16::from_le_bytes(
        payload[section.count_offset..section.count_offset + 2]
            .try_into()
            .expect("two bytes"),
    ) as usize;
    let end = section
        .offset
        .checked_add(count.saturating_mul(size))
        .ok_or_else(|| SaveError::Layout {
            section: name,
            detail: format!("{count} records of {size} bytes overflow"),
        })?;
    if end > payload.len() {
        return Err(SaveError::Layout {
            section: name,
            detail: format!(
                "{count} records of {size} bytes need {end}, the payload has {}",
                payload.len()
            ),
        });
    }
    Ok((0..count)
        .map(|i| &payload[section.offset + i * size..section.offset + (i + 1) * size])
        .collect())
}

/// The little-endian u32 id at a record's start.
fn record_id(record: &[u8]) -> u32 {
    u32::from_le_bytes(record[..4].try_into().expect("an id field"))
}

/// A roster or tactics section's records, checked against the team section:
/// same count, and the same ids in the same order (`Layout` on a count or
/// order break, `RecordId` on an id the team section lacks).
fn side_section<'a>(
    payload: &'a [u8],
    section: &SectionLayout,
    size: usize,
    name: &'static str,
    teams: &[TeamEntry],
    team_ids: &HashSet<u32>,
) -> Result<Vec<&'a [u8]>, SaveError> {
    let records = section_records(payload, section, size, name)?;
    if records.len() != teams.len() {
        return Err(SaveError::Layout {
            section: name,
            detail: format!(
                "{} records, the team section has {}",
                records.len(),
                teams.len()
            ),
        });
    }
    for (i, rec) in records.iter().enumerate() {
        let id = record_id(rec);
        if id != teams[i].id {
            if team_ids.contains(&id) {
                return Err(SaveError::Layout {
                    section: name,
                    detail: format!(
                        "record {i} is team {id}, the team section's {i} is {}",
                        teams[i].id
                    ),
                });
            }
            return Err(SaveError::RecordId { section: name, id });
        }
    }
    Ok(records)
}

impl EditFile {
    /// Decrypts and decodes; the version is the container's.
    pub fn from_bytes(bytes: &[u8]) -> Result<EditFile, SaveError> {
        let container = SaveContainer::decrypt(bytes)?;
        let schema = schema_for(container.version());
        let payload = &container.payload;

        let player_records =
            section_records(payload, &schema.players, schema.player.size, "players")?;
        let mut players = Vec::with_capacity(player_records.len());
        for rec in &player_records {
            players.push(read_player(rec, schema.player)?);
        }
        let mut loaded_positions = HashMap::with_capacity(players.len());
        for (position, player) in players.iter().enumerate() {
            loaded_positions.entry(player.id).or_insert(position);
        }

        let mut appearance_records = Vec::with_capacity(players.len());
        if let Some((section, appearance)) = &schema.appearance {
            let records = section_records(payload, section, appearance.size, "appearance")?;
            let index_of: HashMap<u32, usize> = records
                .iter()
                .enumerate()
                .map(|(i, rec)| (record_id(rec), i))
                .collect();
            for player in players.iter_mut() {
                let index = *index_of.get(&player.id).ok_or(SaveError::RecordId {
                    section: "appearance",
                    id: player.id,
                })?;
                read_player_into(player, records[index], appearance)?;
                appearance_records.push(index);
            }
        }

        let team_records = section_records(payload, &schema.teams, schema.team.size, "teams")?;
        let mut teams = Vec::with_capacity(team_records.len());
        for rec in &team_records {
            teams.push(read_team(rec, schema.team)?);
        }
        let team_ids: HashSet<u32> = teams.iter().map(|t| t.id).collect();

        // The three team sections must list the same ids in the same order.
        let rosters = side_section(
            payload,
            &schema.rosters,
            schema.roster.size,
            "rosters",
            &teams,
            &team_ids,
        )?;
        for (team, rec) in teams.iter_mut().zip(rosters) {
            read_roster_into(team, rec, schema.roster)?;
        }
        let tactics = side_section(
            payload,
            &schema.tactics,
            schema.tactic.size,
            "tactics",
            &teams,
            &team_ids,
        )?;
        for (team, rec) in teams.iter_mut().zip(tactics) {
            read_tactics_into(team, rec, schema.tactic)?;
        }

        Ok(EditFile {
            container,
            schema,
            players,
            loaded_positions: Arc::new(loaded_positions),
            appearance_records,
            teams,
        })
    }

    /// `from_bytes` over a file (native only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(path: &std::path::Path) -> Result<EditFile, SaveError> {
        Self::from_bytes(&std::fs::read(path)?)
    }

    /// The game version this save belongs to.
    pub fn version(&self) -> PesVersion {
        self.container.version()
    }

    /// The container's writer serial: the UTF-16LE text a PES 2016 to 2021
    /// save carries as its writer's serial, kept as read (empty on PES
    /// 2015). A PES 2017 Texport the editor writes carries the open save's.
    pub fn serial(&self) -> &[u8] {
        &self.container.serial
    }

    /// Every player, in record order.
    pub fn players(&self) -> &[PlayerEntry] {
        &self.players
    }

    /// Every player for editing, in record order.
    pub fn players_mut(&mut self) -> &mut [PlayerEntry] {
        &mut self.players
    }

    /// The player with `id`, if the save has one. None for 0, the id that an
    /// empty roster slot holds.
    pub fn player(&self, id: u32) -> Option<&PlayerEntry> {
        self.player_position(id).map(|at| &self.players[at])
    }

    /// [`player`](Self::player), for editing.
    pub fn player_mut(&mut self, id: u32) -> Option<&mut PlayerEntry> {
        self.player_position(id).map(|at| &mut self.players[at])
    }

    /// Where the player with `id` stands in `players`: where the load found
    /// him while the entry there still has his id, else by a scan. An id the
    /// save lacks costs that scan at every call, but for 0, which an empty
    /// roster slot holds. When an edit gives an earlier entry an id that a
    /// loaded one has, the loaded one is found.
    fn player_position(&self, id: u32) -> Option<usize> {
        if id == 0 {
            return None;
        }
        self.loaded_positions
            .get(&id)
            .copied()
            .filter(|&at| self.players[at].id == id)
            .or_else(|| self.players.iter().position(|p| p.id == id))
    }

    /// Every team (team, roster and tactics joined), in record order.
    pub fn teams(&self) -> &[TeamEntry] {
        &self.teams
    }

    /// Every team for editing, in record order.
    pub fn teams_mut(&mut self) -> &mut [TeamEntry] {
        &mut self.teams
    }

    /// The team with `id`, if the save has one.
    pub fn team(&self, id: u32) -> Option<&TeamEntry> {
        self.teams.iter().find(|t| t.id == id)
    }

    /// The team with `id` for editing, if the save has one.
    pub fn team_mut(&mut self, id: u32) -> Option<&mut TeamEntry> {
        self.teams.iter_mut().find(|t| t.id == id)
    }

    /// Team `id`'s own record bytes as loaded, and the coach record its
    /// manager id (as edited) names; `None` when the save has no team `id`. The records
    /// sit where `to_bytes` writes the team: its section's offset plus the
    /// team's index times the record size.
    pub fn team_records(&self, id: u32) -> Option<TeamRecords<'_>> {
        let schema = self.schema;
        let index = self.teams.iter().position(|t| t.id == id)?;
        let payload = &self.container.payload;
        let record = |section: &SectionLayout, size: usize| {
            let at = section.offset + index * size;
            &payload[at..at + size]
        };
        let team = record(&schema.teams, schema.team.size);
        Some(TeamRecords {
            team,
            coach: self.teams[index]
                .manager_id
                .and_then(|manager| self.coach_record(manager)),
            roster: record(&schema.rosters, schema.roster.size),
            tactics: record(&schema.tactics, schema.tactic.size),
        })
    }

    /// The coach record whose coach id is `manager`, by a scan of the coach
    /// section's counted records; `None` when the version has no coach
    /// section or no counted record inside the payload carries that id.
    fn coach_record(&self, manager: u32) -> Option<&[u8]> {
        let section = self.schema.coaches.as_ref()?;
        let payload = &self.container.payload;
        let count = payload.get(section.count_offset..section.count_offset + 2)?;
        let count = u16::from_le_bytes(count.try_into().expect("two bytes"));
        (0..usize::from(count))
            .map_while(|i| {
                let at = section.offset + i * COACH_RECORD_SIZE;
                payload.get(at..at + COACH_RECORD_SIZE)
            })
            .find(|coach| record_id(coach) == manager)
    }

    /// Player `id`'s own record bytes as loaded (the player record alone, on
    /// PES 15 and 16 too); `None` when the save has no player `id`. The
    /// record sits where `to_bytes` writes the player.
    pub fn player_record(&self, id: u32) -> Option<&[u8]> {
        let schema = self.schema;
        let index = self.player_position(id)?;
        let at = schema.players.offset + index * schema.player.size;
        Some(&self.container.payload[at..at + schema.player.size])
    }

    /// Every player and team written back into the retained payload, then
    /// re-encrypted under `salt`. The record order and count are the file's
    /// own (no player or team is added or removed through this API).
    pub fn to_bytes(&self, salt: &[u8; 320]) -> Result<Vec<u8>, SaveError> {
        let schema = self.schema;
        let mut payload = self.container.payload.clone();
        for (i, player) in self.players.iter().enumerate() {
            let at = schema.players.offset + i * schema.player.size;
            write_player(
                player,
                &mut payload[at..at + schema.player.size],
                schema.player,
            )?;
        }
        if let Some((section, appearance)) = &schema.appearance {
            for (i, player) in self.players.iter().enumerate() {
                let at = section.offset + self.appearance_records[i] * appearance.size;
                write_player(player, &mut payload[at..at + appearance.size], appearance)?;
            }
        }
        for (i, team) in self.teams.iter().enumerate() {
            let team_at = schema.teams.offset + i * schema.team.size;
            write_team(
                team,
                &mut payload[team_at..team_at + schema.team.size],
                schema.team,
            )?;
            let roster_at = schema.rosters.offset + i * schema.roster.size;
            write_roster(
                team,
                &mut payload[roster_at..roster_at + schema.roster.size],
                schema.roster,
            )?;
            let tactics_at = schema.tactics.offset + i * schema.tactic.size;
            write_tactics(
                team,
                &mut payload[tactics_at..tactics_at + schema.tactic.size],
                schema.tactic,
            )?;
        }
        let mut container = self.container.clone();
        container.payload = payload;
        Ok(container.to_bytes(salt)?)
    }

    /// Every team's manager id names a coach record, and no two teams' the
    /// same: PES 2019 refuses the whole save otherwise, and PES 2017 gives
    /// one team the other's starting eleven. `to_bytes` makes no such check,
    /// since a repro bundle holds the save as it is.
    #[cfg(not(target_arch = "wasm32"))]
    fn check_managers(&self) -> Result<(), SaveError> {
        for (index, team) in self.teams.iter().enumerate() {
            self.check_manager_among(team, self.teams[..index].iter())?;
        }
        Ok(())
    }

    /// Whether the save can take the manager of `team`, the entry of one of its teams before
    /// it is written back: `NoManager` when no coach record of the save has the manager's id,
    /// `SharedManager` when another team has the same manager. PES 2015 and 2016 store no
    /// manager id, so every team passes there.
    pub fn check_team_manager(&self, team: &TeamEntry) -> Result<(), SaveError> {
        self.check_manager_among(team, self.teams.iter().filter(|other| other.id != team.id))
    }

    /// `team`'s manager id names a coach record, and no team of `others` has the same id.
    fn check_manager_among<'a>(
        &self,
        team: &TeamEntry,
        mut others: impl Iterator<Item = &'a TeamEntry>,
    ) -> Result<(), SaveError> {
        let Some(manager) = team.manager_id else {
            return Ok(());
        };
        // Two teams can have one name, and a name can hold colour codes.
        let label = |team: &TeamEntry| format!("{} {}", team.id, display_name(&team.name));
        if self.coach_record(manager).is_none() {
            return Err(SaveError::NoManager {
                team: label(team),
                manager,
            });
        }
        if let Some(first) = others.find(|other| other.manager_id == Some(manager)) {
            return Err(SaveError::SharedManager {
                first: label(first),
                second: label(team),
                manager,
            });
        }
        Ok(())
    }

    /// `to_bytes` with a fresh salt, written next to `path` and renamed over
    /// it after the existing file was copied to `<path>.bak` (native only).
    /// Refused when two teams share a manager, or a team's manager id names no
    /// coach record.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(&self, path: &std::path::Path) -> Result<(), SaveError> {
        use std::ffi::OsString;
        self.check_managers()?;
        let bytes = self.to_bytes(&fresh_salt(&self.container.payload))?;
        let sibling = |ext: &str| {
            let mut name: OsString = path.as_os_str().to_owned();
            name.push(ext);
            std::path::PathBuf::from(name)
        };
        let tmp = sibling(".tmp");
        let bak = sibling(".bak");
        let write_and_swap = || -> std::io::Result<()> {
            std::fs::write(&tmp, bytes)?;
            if path.exists() {
                // The `.bak` holds the previous version and is overwritten on every
                // save on purpose: one level of backup. Its own failure names it, since `path`
                // is then not the file at fault: the copy of a read-only save is read-only too,
                // and stays so once the save is writable again.
                std::fs::copy(path, &bak).map_err(|error| {
                    let bak = bak.display();
                    let message = format!("the old one cannot be copied to {bak} ({error})");
                    std::io::Error::new(error.kind(), message)
                })?;
            }
            std::fs::rename(&tmp, path)
        };
        if let Err(error) = write_and_swap() {
            // Best effort: the original error is the one to report.
            if let Err(cleanup) = std::fs::remove_file(&tmp) {
                log::debug!("could not remove {}: {cleanup}", tmp.display());
            }
            return Err(error.into());
        }
        Ok(())
    }
}

/// 320 salt bytes that differ per write: ten SHA-256 blocks over the payload,
/// the clock and a counter; the salt only diversifies the file key (the
/// master keys are public). The save's writer seeds it with the save's
/// payload; a Texport's writer passes it to `Texport::to_bytes`, where only
/// a PES 2015-2017 file, a savefile container, uses it.
#[cfg(not(target_arch = "wasm32"))]
pub fn fresh_salt(payload: &[u8]) -> [u8; 320] {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    fresh_salt_at(payload, nanos)
}

/// `fresh_salt` with the clock reading passed in, so the salt is
/// deterministic under test.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn fresh_salt_at(payload: &[u8], nanos: u128) -> [u8; 320] {
    use sha2::{Digest, Sha256};
    let mut salt = [0u8; 320];
    let mut block: Vec<u8> = {
        let mut hasher = Sha256::new();
        hasher.update(payload);
        hasher.update(nanos.to_be_bytes());
        hasher.update(0u64.to_be_bytes());
        hasher.finalize().to_vec()
    };
    for (n, chunk) in salt.chunks_mut(32).enumerate() {
        if n > 0 {
            let mut hasher = Sha256::new();
            hasher.update(&block);
            hasher.update((n as u64).to_be_bytes());
            block = hasher.finalize().to_vec();
        }
        chunk.copy_from_slice(&block);
    }
    salt
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;
    use crate::test_support::{FIXTURES, fixture_container, open, test_salt};

    #[test]
    fn every_fixture_opens_and_rewrites_byte_for_byte() {
        let player_counts = [5060usize, 5060, 5060, 4646, 4830, 5060, 5060];
        let team_counts = [220usize, 220, 220, 202, 346, 220, 220];
        for (i, version) in FIXTURES.iter().enumerate() {
            let (file, bytes) = open(*version);
            assert_eq!(file.version(), *version);
            assert_eq!(
                file.players().len(),
                player_counts[i],
                "{version:?} players"
            );
            assert_eq!(file.teams().len(), team_counts[i], "{version:?} teams");
            assert!(file.player(70101).is_some(), "{version:?} player 70101");
            let team_id = if *version == PesVersion::Pes19 {
                100
            } else {
                701
            };
            let team = file.team(team_id).expect("the team exists");
            assert_eq!(team.id, team_id);
            assert_eq!(
                file.to_bytes(&test_salt()).expect("the save writes"),
                bytes,
                "{version:?} lossless"
            );
        }
        // The joined roster literals.
        let (file, _) = open(PesVersion::Pes15);
        assert_eq!(
            file.team(701).expect("team 701").roster[..4]
                .iter()
                .map(|s| s.player_id)
                .collect::<Vec<_>>(),
            [70101, 70102, 70103, 70104]
        );
        let (file, _) = open(PesVersion::Pes21);
        assert_eq!(
            file.team(701).expect("team 701").roster[..4]
                .iter()
                .map(|s| s.player_id)
                .collect::<Vec<_>>(),
            [70101, 70102, 70103, 70104]
        );
    }

    /// Every team's records are its own (each carries the team's id), and
    /// on 17-21 its manager id names a coach record of the save, the one
    /// handed over; every player's record carries his id. PES 15 and 16
    /// have no coach section.
    #[test]
    fn every_teams_manager_id_names_a_coach_record() {
        for version in FIXTURES {
            let (file, _) = open(version);
            for team in file.teams() {
                let records = file.team_records(team.id).expect("the team's records");
                for record in [records.team, records.roster, records.tactics] {
                    assert_eq!(record_id(record), team.id, "{version:?} team {}", team.id);
                }
                let manager = record_id(&records.team[4..]);
                match version {
                    PesVersion::Pes15 | PesVersion::Pes16 => {
                        assert!(records.coach.is_none(), "{version:?} team {}", team.id);
                    }
                    PesVersion::Pes17
                    | PesVersion::Pes18
                    | PesVersion::Pes19
                    | PesVersion::Pes20
                    | PesVersion::Pes21 => {
                        let coach = records.coach.unwrap_or_else(|| {
                            panic!("{version:?} team {}: no coach {manager}", team.id)
                        });
                        assert_eq!(coach.len(), COACH_RECORD_SIZE);
                        assert_eq!(record_id(coach), manager, "{version:?} team {}", team.id);
                    }
                }
            }
            for player in file.players() {
                let record = file.player_record(player.id).expect("the player's record");
                assert_eq!(record_id(record), player.id, "{version:?}");
            }
            assert!(file.team_records(0).is_none(), "{version:?}: no team 0");
            assert!(file.player_record(0).is_none(), "{version:?}: no player 0");
        }
    }

    /// PES 17 and 18 keep the manager id (the team record's u32 at +4) and
    /// the home stadium id (its u16 at +10) where PES 19 does; PES 15 and
    /// 16, whose record lacks the manager id's four bytes, keep the stadium
    /// id at +6. Every team reads them there.
    #[test]
    fn pes15_to_18_teams_read_their_manager_and_stadium_ids() {
        let mut stadiums = std::collections::BTreeSet::new();
        for (version, manager_at, stadium_at) in [
            (PesVersion::Pes15, None, 6),
            (PesVersion::Pes16, None, 6),
            (PesVersion::Pes17, Some(4), 10),
            (PesVersion::Pes18, Some(4), 10),
        ] {
            let (file, _) = open(version);
            for team in file.teams() {
                let record = file.team_records(team.id).expect("the team's records").team;
                let manager = manager_at.map(|at| record_id(&record[at..]));
                let stadium = u16::from_le_bytes(
                    record[stadium_at..stadium_at + 2]
                        .try_into()
                        .expect("a u16"),
                );
                stadiums.insert(stadium);
                assert_eq!(
                    (team.manager_id, team.stadium_id),
                    (manager, Some(stadium)),
                    "{version:?} team {}",
                    team.id
                );
            }
        }
        // Every PES 15, 16 and 17 fixture team has stadium 29; the PES 18
        // ones vary. None is the record's `ff ff` filler.
        assert!(stadiums.len() > 1, "premise: the stadiums differ");
        assert!(!stadiums.contains(&0xFFFF), "premise: no filler read");
    }

    /// A save reports its container's serial, the one a PES 2017 Texport
    /// written from it carries.
    #[test]
    fn a_save_reports_its_containers_serial() {
        let serial: Vec<u8> = "S-1-5-21-0-0-0-1000"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(
            serial.len() > 1,
            "premise: the serial is neither empty nor a single byte"
        );
        let mut container = crate::fixtures::fixture_container(PesVersion::Pes17);
        container.serial = serial.clone();
        let bytes = container.to_bytes(&test_salt()).expect("container encodes");
        let file = EditFile::from_bytes(&bytes).expect("the save opens");
        assert_eq!(file.serial(), serial);
    }

    /// The edited player and team are past the first of their records, so a
    /// write loop that stops after its first entry fails.
    #[test]
    fn an_edit_round_trip_touches_only_the_edited_records() {
        let (mut file, bytes) = open(PesVersion::Pes17);
        let schema = schema_for(PesVersion::Pes17);
        let player_at = file
            .players()
            .iter()
            .position(|p| p.id == 70201)
            .expect("player 70201");
        let team_at = file
            .teams()
            .iter()
            .position(|t| t.id == 702)
            .expect("team 702");
        assert!(
            player_at > 0 && team_at > 0,
            "premise: not the first records"
        );
        assert_ne!(file.player(70201).expect("player").basic.age, 33, "premise");
        assert_ne!(
            file.team(702).expect("team").tactics.set_pieces.captain,
            4,
            "premise"
        );
        file.player_mut(70201).expect("player").basic.age = 33;
        file.player_mut(70201).expect("player").name = "EDITED".to_string();
        file.team_mut(702).expect("team").tactics.set_pieces.captain = 4;
        let roster_number = file.team(702).expect("team").roster[0].number;
        let roster_number = roster_number.wrapping_add(1) % 256;
        file.team_mut(702).expect("team").roster[0].number = roster_number;

        let out = file.to_bytes(&test_salt()).expect("the save writes");
        let back = EditFile::from_bytes(&out).expect("the save reopens");
        let player = back.player(70201).expect("player");
        assert_eq!(player.basic.age, 33);
        assert_eq!(player.name, "EDITED");
        let team = back.team(702).expect("team");
        assert_eq!(team.tactics.set_pieces.captain, 4);
        assert_eq!(team.roster[0].number, roster_number);
        // Every other entry is unchanged.
        for (a, b) in file.players().iter().zip(back.players()) {
            if a.id != 70201 {
                assert_eq!(a, b, "player {}", a.id);
            }
        }
        for (a, b) in file.teams().iter().zip(back.teams()) {
            if a.id != 702 {
                assert_eq!(a, b, "team {}", a.id);
            }
        }
        // The two payloads differ only inside the edited records.
        let old_payload = SaveContainer::decrypt(&bytes).expect("decrypt").payload;
        let new_payload = SaveContainer::decrypt(&out).expect("decrypt").payload;
        let ranges = [
            (
                schema.players.offset + player_at * schema.player.size,
                schema.player.size,
            ),
            (
                schema.teams.offset + team_at * schema.team.size,
                schema.team.size,
            ),
            (
                schema.rosters.offset + team_at * schema.roster.size,
                schema.roster.size,
            ),
            (
                schema.tactics.offset + team_at * schema.tactic.size,
                schema.tactic.size,
            ),
        ];
        assert_eq!(old_payload.len(), new_payload.len());
        let diffs: Vec<usize> = (0..old_payload.len())
            .filter(|&i| old_payload[i] != new_payload[i])
            .collect();
        assert!(!diffs.is_empty(), "the edit changed something");
        for i in diffs {
            assert!(
                ranges.iter().any(|(at, size)| i >= *at && i < at + size),
                "payload byte {i} changed outside the edited records"
            );
        }
    }

    /// On PES 16 a player's appearance fields live in the separate
    /// appearance record `appearance_records` maps to by player id, an
    /// order that need not match the player records'. The fixture keeps
    /// them in player order, so its second and third appearance records are
    /// swapped (each starts with its player's id, which `from_bytes` maps
    /// by), which puts the edited player and his record past the first. The
    /// payload diff must sit inside the edited player's record: writing by
    /// player order would permute the records and still decode, but move
    /// every diff.
    #[test]
    fn an_appearance_edit_lands_on_the_mapped_appearance_record() {
        let schema = schema_for(PesVersion::Pes16);
        let (section, appearance) = schema
            .appearance
            .as_ref()
            .expect("PES 16's appearance section");
        let size = appearance.size;
        let at = section.offset + size;
        let mut container = fixture_container(PesVersion::Pes16);
        let (head, tail) = container.payload.split_at_mut(at + size);
        let (first, second) = (&mut head[at..], &mut tail[..size]);
        let moved = first.to_vec();
        first.copy_from_slice(second);
        second.copy_from_slice(&moved);
        let bytes = container.to_bytes(&test_salt()).expect("container encodes");
        let mut file = EditFile::from_bytes(&bytes).expect("the swapped save opens");
        let player_at = file
            .appearance_records
            .iter()
            .enumerate()
            .find_map(|(i, &record)| (record != i).then_some(i))
            .expect("a player whose appearance index differs from his");
        assert_ne!(file.appearance_records[player_at], player_at);
        assert!(
            player_at > 0 && file.appearance_records[player_at] > 0,
            "premise: neither the first player nor the first record"
        );
        let player_id = file.players()[player_at].id;
        let neck_length = {
            let player = file.player_mut(player_id).expect("the player");
            let new = if player.appearance.neck_length == 0 {
                1
            } else {
                0
            };
            player.appearance.neck_length = new;
            new
        };

        let out = file.to_bytes(&test_salt()).expect("the save writes");
        let back = EditFile::from_bytes(&out).expect("the save reopens");
        assert_eq!(
            back.player(player_id)
                .expect("the player")
                .appearance
                .neck_length,
            neck_length
        );
        // The neck length lives only in the appearance record: the diff
        // must sit inside the one `appearance_records` maps the player to.
        let record_at = section.offset + file.appearance_records[player_at] * size;
        let old_payload = SaveContainer::decrypt(&bytes).expect("decrypt").payload;
        let new_payload = SaveContainer::decrypt(&out).expect("decrypt").payload;
        assert_eq!(old_payload.len(), new_payload.len());
        let diffs: Vec<usize> = (0..old_payload.len())
            .filter(|&i| old_payload[i] != new_payload[i])
            .collect();
        assert!(!diffs.is_empty(), "the edit changed something");
        for i in diffs {
            assert!(
                i >= record_at && i < record_at + size,
                "payload byte {i} changed outside the edited appearance record"
            );
        }
    }

    /// A PES 17 team given team 702's manager and stadium 46 (the PES 19
    /// fixture's team 100 plays there) writes them at +4 (u32) and +10
    /// (u16); a PES 16 team given stadium 15 (where 38 teams of a real
    /// PES 16 save play: every fixture team plays in 29) writes it at +6.
    /// Each reads back, and no other byte of its record changes.
    #[test]
    fn a_manager_and_stadium_edit_writes_only_their_bytes() {
        for (version, manager, stadium, stadium_at) in [
            (PesVersion::Pes17, Some(702u32), 46u16, 10),
            (PesVersion::Pes16, None, 15, 6),
        ] {
            let (mut file, _) = open(version);
            let before = file.team_records(701).expect("team 701").team.to_vec();
            if let Some(manager) = manager {
                assert_ne!(
                    before[4..8],
                    manager.to_le_bytes(),
                    "{version:?} premise: another manager"
                );
            }
            assert_ne!(
                before[stadium_at..stadium_at + 2],
                stadium.to_le_bytes(),
                "{version:?} premise: another stadium"
            );
            let team = file.team_mut(701).expect("team 701");
            team.manager_id = manager;
            team.stadium_id = Some(stadium);

            let out = file.to_bytes(&test_salt()).expect("the save writes");
            let back = EditFile::from_bytes(&out).expect("the save reopens");
            let team = back.team(701).expect("team 701");
            assert_eq!(
                (team.manager_id, team.stadium_id),
                (manager, Some(stadium)),
                "{version:?}"
            );
            let mut expected = before;
            if let Some(manager) = manager {
                expected[4..8].copy_from_slice(&manager.to_le_bytes());
            }
            expected[stadium_at..stadium_at + 2].copy_from_slice(&stadium.to_le_bytes());
            assert_eq!(
                back.team_records(701).expect("team 701").team,
                expected,
                "{version:?}"
            );
        }
    }

    /// A team's coach record follows its manager id as edited, unsaved: the
    /// Texport writer writes the edited id over the team record, so the coach
    /// block beside it must be the one that id names, and an id naming no
    /// coach record gives none.
    #[test]
    fn a_teams_coach_record_follows_its_edited_manager_id() {
        let (mut file, _) = open(PesVersion::Pes17);
        let coach_id = |file: &EditFile| {
            file.team_records(701)
                .expect("team 701")
                .coach
                .map(record_id)
        };
        assert_eq!(coach_id(&file), Some(701), "premise: 701's own coach");

        file.team_mut(701).expect("team 701").manager_id = Some(702);
        assert_eq!(coach_id(&file), Some(702));

        file.team_mut(701).expect("team 701").manager_id = Some(999_999);
        assert_eq!(coach_id(&file), None, "no coach record carries 999999");
    }

    /// A payload ending exactly at a section's count field still reads the
    /// count (and hits the record-end check); one byte shorter is the
    /// count-offset `Layout` error.
    #[test]
    fn a_payload_ending_at_the_count_fields_end_reads_it() {
        let schema = schema_for(PesVersion::Pes19);
        let section = &schema.players;
        let exact = section.count_offset + 2;
        let mut payload = vec![0u8; exact];
        // count 0: the count itself reads; the section's first record offset
        // lands past the payload, which is the other Layout error.
        let err = section_records(&payload, section, schema.player.size, "players")
            .expect_err("a payload past the section's end");
        match err {
            SaveError::Layout { detail, .. } => assert!(detail.contains("need"), "{detail}"),
            other => panic!("expected SaveError::Layout, got {other:?}"),
        }
        payload.pop();
        let err = section_records(&payload, section, schema.player.size, "players")
            .expect_err("a payload short of the count field");
        match err {
            SaveError::Layout { detail, .. } => {
                assert!(detail.contains("count offset"), "{detail}")
            }
            other => panic!("expected SaveError::Layout, got {other:?}"),
        }
        // A payload ending exactly at the section's end is fine: count 0,
        // `end == len` is inside bounds.
        let payload = vec![0u8; section.offset];
        assert!(
            section_records(&payload, section, schema.player.size, "players")
                .expect("count 0 fills the payload exactly")
                .is_empty()
        );
    }

    /// An edit through `players_mut`/`teams_mut` lands on the entry and
    /// survives `to_bytes` -> `from_bytes`.
    #[test]
    fn edits_through_the_mut_slices_are_written_back() {
        let (mut file, _) = open(PesVersion::Pes19);
        let player_id = file.players()[0].id;
        let team_id = file.teams()[0].id;
        file.players_mut().first_mut().expect("a player").name = "MUTATED".to_string();
        file.teams_mut().first_mut().expect("a team").short_name = "MTD".to_string();
        assert_eq!(file.player(player_id).expect("the player").name, "MUTATED");
        assert_eq!(file.team(team_id).expect("the team").short_name, "MTD");
        let bytes = file.to_bytes(&test_salt()).expect("to_bytes");
        let back = EditFile::from_bytes(&bytes).expect("the save reopens");
        assert_eq!(back.player(player_id).expect("the player").name, "MUTATED");
        assert_eq!(back.team(team_id).expect("the team").short_name, "MTD");
    }

    /// The position in `players`, by a scan, of the first entry with `id`:
    /// what every lookup answers, unless an edit gave an earlier entry a
    /// loaded one's id. The lookups then find the loaded one.
    fn scanned(file: &EditFile, id: u32) -> Option<usize> {
        file.players().iter().position(|p| p.id == id)
    }

    /// Asserts that the three lookups find the entry with `id` that the scan
    /// finds, his record the payload's at that entry's position.
    fn assert_found_as_scanned(file: &mut EditFile, id: u32) {
        let at = scanned(file, id);
        let expected = at.map(|at| file.players()[at].clone());
        assert_eq!(file.player(id), expected.as_ref(), "player {id}");
        let schema = file.schema;
        let record = at.map(|at| {
            let start = schema.players.offset + at * schema.player.size;
            file.container.payload[start..start + schema.player.size].to_vec()
        });
        assert_eq!(
            file.player_record(id),
            record.as_deref(),
            "player {id}'s record"
        );
        // Told apart by place, not by value: two entries can hold the same.
        let found = file.player_mut(id).map(|player| std::ptr::from_ref(player));
        let there = at.map(|at| std::ptr::from_ref(&file.players()[at]));
        assert_eq!(found, there, "player {id} for editing");
    }

    /// Two entries swapped through `players_mut`, and an id rewritten, are
    /// each found where they stand now, in the file and in its clone; the id
    /// written over is gone.
    #[test]
    fn a_player_moved_or_renumbered_since_the_load_is_still_found() {
        let (mut file, _) = open(PesVersion::Pes21);
        let ids: Vec<u32> = file.players()[..4].iter().map(|p| p.id).collect();
        for id in &ids {
            assert_found_as_scanned(&mut file, *id);
        }

        file.players_mut().swap(1, 3);
        assert_eq!(scanned(&file, ids[1]), Some(3), "premise: he moved");
        file.players_mut()[2].id = 9_999_999;
        assert_eq!(scanned(&file, ids[2]), None, "premise: his id is gone");
        let mut clone = file.clone();
        for file in [&mut file, &mut clone] {
            for id in ids.iter().copied().chain([9_999_999, 0]) {
                assert_found_as_scanned(file, id);
            }
        }
    }

    /// Of two records with one id, every lookup finds the first.
    #[test]
    fn of_two_records_with_one_id_the_first_is_found() {
        let schema = schema_for(PesVersion::Pes21);
        let mut container = fixture_container(PesVersion::Pes21);
        let at = |record: usize| schema.players.offset + record * schema.player.size;
        let id = record_id(&container.payload[at(1)..]);
        container.payload[at(4)..at(4) + 4].copy_from_slice(&id.to_le_bytes());
        let bytes = container.to_bytes(&test_salt()).expect("container encodes");
        let mut file = EditFile::from_bytes(&bytes).expect("the save opens");
        assert_eq!(file.players()[4].id, id, "premise: two entries, one id");
        assert_ne!(file.players()[4], file.players()[1], "premise: told apart");
        assert_eq!(scanned(&file, id), Some(1));
        assert_found_as_scanned(&mut file, id);
    }

    /// An entry given the id of a loaded one that stands after it does not
    /// take his place.
    #[test]
    fn a_loaded_player_is_found_before_an_earlier_entry_given_his_id() {
        let (mut file, _) = open(PesVersion::Pes21);
        let loaded = file.players()[4].clone();
        file.players_mut()[1].id = loaded.id;
        assert_eq!(scanned(&file, loaded.id), Some(1), "premise: he is second");
        assert_ne!(file.players()[1], loaded, "premise: told apart");
        assert_eq!(file.player(loaded.id), Some(&loaded));
    }

    /// Two payloads at one instant get different salts: the payload seeds
    /// the hash, so two teams exported inside one clock tick still get
    /// different file keys.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn fresh_salt_differs_by_payload() {
        assert_ne!(
            fresh_salt_at(b"one team", 42),
            fresh_salt_at(b"another", 42)
        );
    }

    /// One payload at two instants gets different salts: the clock is the
    /// hash's second seed, so the salt differs per write.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn fresh_salt_differs_by_instant() {
        assert_ne!(
            fresh_salt_at(b"a payload", 1),
            fresh_salt_at(b"a payload", 2)
        );
    }

    /// Chunks 1 to 9 hash the previous block in, so the seed reaches the
    /// tail too: two payloads' salts differ past the first 32 bytes.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn fresh_salt_tail_carries_the_seed() {
        assert_ne!(
            fresh_salt_at(b"one team", 42)[32..],
            fresh_salt_at(b"another", 42)[32..]
        );
    }

    /// The write salt is 320 fresh bytes: nonzero, and its ten 32-byte
    /// chunks pairwise different (they chain-hash the payload and clock).
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn fresh_salt_is_diverse() {
        let salt = fresh_salt(b"a payload");
        assert!(salt.iter().any(|&b| b != 0), "an all-zero salt");
        let chunks: Vec<&[u8]> = salt.chunks(32).collect();
        for (i, a) in chunks.iter().enumerate() {
            for b in &chunks[i + 1..] {
                assert_ne!(a, b, "two salt chunks are equal");
            }
        }
    }

    #[test]
    fn the_decorated_name_census_matches_the_measurement() {
        use crate::model::names::display_name;
        // (version, players whose display name differs from the raw name).
        let decorated = [
            (PesVersion::Pes16, 60usize),
            (PesVersion::Pes19, 103),
            (PesVersion::Pes21, 183),
        ];
        for (version, expected) in decorated {
            let (file, _) = open(version);
            let mut seen = 0;
            for player in file.players() {
                let shown = display_name(&player.name);
                if shown != player.name {
                    seen += 1;
                }
                assert!(
                    !shown.contains('\x11'),
                    "{version:?} player {} display name {shown:?}",
                    player.id
                );
            }
            assert_eq!(seen, expected, "{version:?} decorated names");
        }
    }

    /// A fresh, empty folder for the native save/load tests, under the test binary's
    /// build folder (`target/<profile>/pes_savefile_tests/test_<name>`).
    /// [`test_scratch::fresh`] says when the folder is removed and what `name` must be.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        test_scratch::fresh(
            &test_scratch::build_folder().join("pes_savefile_tests"),
            &format!("test_{name}"),
        )
    }

    #[test]
    fn save_and_load_round_trip_through_the_filesystem() {
        // A keyed version: PES 15's one-byte seed collides with the test salt's
        // once in 256 saves, which made the `assert_ne` below flaky.
        let (file, bytes) = open(PesVersion::Pes16);
        let dir = temp_dir("save");
        let path = dir.join("EDIT00000000");
        std::fs::write(&path, &bytes).expect("seed file");

        file.save(&path).expect("first save");
        let first = std::fs::read(&path).expect("read");
        assert_ne!(first, bytes, "a fresh salt rewrites the bytes");
        file.save(&path).expect("second save");
        let bak = dir.join("EDIT00000000.bak");
        assert_eq!(std::fs::read(&bak).expect("the .bak"), first);
        let loaded = EditFile::load(&path).expect("load");
        assert_eq!(loaded.players(), file.players());
        assert_eq!(loaded.teams(), file.teams());

        // A save whose folder does not exist is an io::Error.
        let missing = dir.join("nope").join("EDIT00000000");
        assert!(matches!(file.save(&missing), Err(SaveError::Io(_))));
    }

    #[test]
    fn a_failed_save_leaves_no_tmp_sibling() {
        let (file, _bytes) = open(PesVersion::Pes15);
        let dir = temp_dir("save_fail");
        // `path` is a directory: the copy to `.bak` fails after `.tmp` was written.
        let path = dir.join("EDIT.bin");
        std::fs::create_dir(&path).expect("directory in the way");

        assert!(matches!(file.save(&path), Err(SaveError::Io(_))));
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        assert!(
            !std::path::Path::new(&tmp).exists(),
            "the .tmp sibling was cleaned up"
        );
    }

    /// A backup that cannot be written stops the write, and the error names it.
    #[test]
    fn a_backup_that_cannot_be_written_is_named_and_leaves_the_save() {
        let (file, bytes) = open(PesVersion::Pes15);
        let dir = temp_dir("save_bak_fail");
        let path = dir.join("EDIT.bin");
        std::fs::write(&path, &bytes).expect("seed file");
        let bak = dir.join("EDIT.bin.bak");
        std::fs::create_dir(&bak).expect("directory in the way");

        let error = file.save(&path).expect_err("the backup fails").to_string();
        assert!(error.contains(&bak.display().to_string()), "{error}");
        assert_eq!(std::fs::read(&path).expect("read"), bytes);
        assert!(!dir.join("EDIT.bin.tmp").exists(), "no .tmp is left");
    }

    /// Two teams with one manager, then a team whose manager the save lacks,
    /// are refused with nothing written; two teams that swap managers save.
    #[test]
    fn a_save_whose_teams_share_a_manager_or_lack_one_is_refused() {
        let (mut file, _bytes) = open(PesVersion::Pes17);
        let path = temp_dir("save_managers").join("EDIT00000000");
        file.team_mut(701).expect("team 701").name = "\x11cff0000ff/3/\x11d".to_owned();
        file.team_mut(702).expect("team 702").name = "/a/".to_owned();

        file.team_mut(701).expect("team 701").manager_id = Some(702);
        file.to_bytes(&test_salt())
            .expect("a repro bundle holds the save as it is");
        let error = file.save(&path).expect_err("702 leads both teams");
        assert_eq!(
            error.to_string(),
            "701 /3/ and 702 /a/ have the same Manager ID, 702: give each team its own"
        );

        file.team_mut(702).expect("team 702").manager_id = Some(999_999);
        let error = file
            .save(&path)
            .expect_err("no coach record carries 999999");
        assert_eq!(
            error.to_string(),
            "702 /a/ has Manager ID 999999, which no manager in the save has"
        );
        assert!(!path.exists(), "a refused save writes nothing");

        file.team_mut(702).expect("team 702").manager_id = Some(701);
        file.save(&path).expect("the swapped managers save");
        let back = EditFile::load(&path).expect("the save reopens");
        assert_eq!(back.teams(), file.teams());
    }

    /// One team's entry, not yet in the save, is checked against the other teams of the
    /// save, whichever side of it they are on, and never against its own entry there. PES
    /// 2015 and 2016 store no manager id, so there is nothing to refuse.
    #[test]
    fn a_teams_new_manager_is_checked_against_the_other_teams() {
        let (file, _bytes) = open(PesVersion::Pes17);
        let refusal = |id: u32, manager: u32| {
            let mut team = file.team(id).expect("the team").clone();
            team.manager_id = Some(manager);
            let refused = file.check_team_manager(&team).err();
            refused.map(|error| error.to_string())
        };
        assert_eq!(refusal(702, 702), None, "its own manager");
        assert_eq!(
            refusal(702, 701).as_deref(),
            Some("701 /3/ and 702 /a/ have the same Manager ID, 701: give each team its own")
        );
        assert_eq!(
            refusal(702, 703).as_deref(),
            Some("703 /aco/ and 702 /a/ have the same Manager ID, 703: give each team its own")
        );
        assert_eq!(
            refusal(702, 999_999).as_deref(),
            Some("702 /a/ has Manager ID 999999, which no manager in the save has")
        );
        for version in [PesVersion::Pes15, PesVersion::Pes16] {
            let (file, _bytes) = open(version);
            let team = &file.teams()[0];
            assert_eq!(team.manager_id, None, "premise: {version:?} stores none");
            file.check_team_manager(team).expect("nothing to refuse");
        }
    }
}

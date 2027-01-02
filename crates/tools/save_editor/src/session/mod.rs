//! The session: the save that is open, and the operations over it that the commands run (and
//! the window will, through its undo stack). egui-free, so the command line and the window
//! cannot diverge (`spec/save_editor/README.md` "Crate layout"). `pes_savefile` owns every byte and
//! every operation on the model; the session resolves ids against the open save and hands
//! the lib the entries it asks for.

pub(crate) mod cup;
pub(crate) mod database;
pub(crate) mod import_sections;
pub(crate) mod journal;
pub(crate) mod player_ops;
pub(crate) mod rules;
pub(crate) mod selection;
pub(crate) mod tactics_ops;
pub(crate) mod team_ops;
pub(crate) mod undo;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use anyhow::{Context, anyhow};
use pes_savefile::EditFile;
#[cfg(not(target_arch = "wasm32"))]
use pes_savefile::file::fresh_salt;
use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchError, PatchSummary};
use pes_savefile::interchange::team_toml::{ImportNote, TeamToml};
use pes_savefile::model::{PlayerEntry, TeamEntry};
use pes_savefile::ops::apply::{apply_player, apply_team, overwrite_player, overwrite_team};
use pes_savefile::ops::compare::{PlayerDiff, TeamDiff, compare_players, compare_teams};
use pes_savefile::schema::fields::RosterField;
use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_savefile::schema::schema_for;
use pes_version::PesVersion;
use studio_core::{Recorder, RunningPes};

use crate::messages::TOOL_ID;
use crate::session::journal::{
    Op, Step, change_lines, op_table, open_failed, player_lines, read_failed, team_lines,
    write_failed,
};
use crate::session::undo::{Change, UndoStack};

/// The ticks `Session::revision` draws from, one per open and per change:
/// a revision never repeats, so a cache keyed on it (the view's Cards used badge) is
/// never stale across saves.
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// The undo merge key every sealed operation's changes go under (an edit of
/// several players or teams, an import, and a trade of records, a drag's or
/// a put-back's): each is one sealed entry, never part of a widget's open
/// gesture; a widget's key is its `egui::Id` value, never `u64::MAX`.
const SEALED_KEY: u64 = u64::MAX;

/// The fields of the in-game face run `player_export` carries (its appearance
/// section ends at `iris_col`; the face structure and the hair are not in the
/// struct): a move trades them with the record, the rest of the run stays with
/// the slot's id (`move_player`, SE-GUI-08).
const EXPORT_FACE_FIELDS: [IngameFaceField; 4] = [
    IngameFaceField::PlayerGloves,
    IngameFaceField::PlayerGlovesColor,
    IngameFaceField::SkinColor,
    IngameFaceField::IrisColor,
];

/// The differences from the baselines `is_dirty` compares against, as plain
/// data for the unsaved-changes prompt (`Session::unsaved_changes`): every
/// player and team whose entry differs, with the diffs the compares list,
/// and the groups of roster places whose players traded records.
pub(crate) struct UnsavedChanges {
    /// `(player id, his diffs)`, in record order.
    pub(crate) players: Vec<(u32, Vec<PlayerDiff>)>,
    /// `(team id, the team's diffs)`, in record order.
    pub(crate) teams: Vec<(u32, Vec<TeamDiff>)>,
    /// `(team id, one group's places in roster order)`: the places on the
    /// team `Session::moves` groups the trade under; a cycle no roster
    /// holds whole keeps one team's places only, so a group can leave out
    /// a place of the trade. The whole trade is the cycle of `origins`.
    pub(crate) moves: Vec<(u32, Vec<MovedPlace>)>,
}

/// One roster place of a group of moved players (`UnsavedChanges::moves`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MovedPlace {
    /// The roster slot, 0-based (place 04 is slot 3).
    pub(crate) slot: u8,
    /// The player id the slot holds, in the file and now: the file's
    /// player on the place is the baseline's record of this id.
    pub(crate) id: u32,
    /// The id whose record of the file the place holds now: the player now
    /// on the place is the file's player of this id, with what was edited
    /// on him since.
    pub(crate) origin: u32,
}

/// What one row of the unsaved changes names, to put back alone
/// (`Session::put_back`): the X at the end of the row, in the toolbar's list and the
/// close prompt alike.
#[derive(Debug)]
pub(crate) enum PutBack {
    /// One field of the player `id`, as `unsaved_changes` compared it.
    Player {
        /// The player.
        id: u32,
        /// The field's diff, its old value the one to write back.
        diff: PlayerDiff,
    },
    /// The fields of the team `id` one row names: one diff, or a team
    /// colour's channels, which the row shows as one colour.
    Team {
        /// The team.
        id: u32,
        /// The fields' diffs, their old values the ones to write back.
        diffs: Vec<TeamDiff>,
    },
    /// A group of players who traded places, each to go back on his place
    /// in the file.
    Order(Vec<MovedPlace>),
}

/// For every player id holding another id's record of the file as opened
/// or last saved, that other id (the record's origin); an id holding its
/// own record has no entry. The moves write it, and so does an import that
/// takes one back, so the unsaved changes compare each player with the
/// record he came from.
pub(crate) type Origins = HashMap<u32, u32>;

/// The id whose record of the file `id` holds.
fn origin(origins: &Origins, id: u32) -> u32 {
    origins.get(&id).copied().unwrap_or(id)
}

/// The ids of the trade `start` sits in, each holding the next one's record
/// of the file and the last holding `start`'s: `start` alone when he holds
/// his own.
fn cycle_of(origins: &Origins, start: u32) -> Vec<u32> {
    let mut cycle = vec![start];
    let mut id = origin(origins, start);
    while !cycle.contains(&id) {
        cycle.push(id);
        id = origin(origins, id);
    }
    cycle
}

/// The trade that takes back the one `start` sits in: each `(id, from)` of
/// it is an id and the one that holds its record, the id before it in the
/// cycle.
fn pairs_back(origins: &Origins, start: u32) -> Vec<(u32, u32)> {
    let cycle = cycle_of(origins, start);
    (0..cycle.len())
        .map(|at| (cycle[(at + 1) % cycle.len()], cycle[at]))
        .collect()
}

/// Applies a trade of records to `origins`: every `(id, from)` of `took`
/// now holds what `from` held. Every origin is read before the first
/// write, since a trade's ids are its sources too.
pub(crate) fn trade(origins: &mut Origins, took: impl Iterator<Item = (u32, u32)>) {
    let traded: Vec<(u32, u32)> = took.map(|(id, from)| (id, origin(origins, from))).collect();
    for (id, from) in traded {
        if id == from {
            origins.remove(&id);
        } else {
            origins.insert(id, from);
        }
    }
}

/// A file's last write time and its length.
type FileStamp = (SystemTime, u64);

/// The stamp of the file at `path`; `None` when there is no such file.
fn file_stamp(path: &Path) -> Option<FileStamp> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

/// The open save: the file, the path it came from, the undo stack and the
/// baseline the unsaved-changes marks compare against (the file's players
/// and teams as opened or last saved).
pub(crate) struct Session {
    file: EditFile,
    /// The file this editor last read or wrote: where Save writes.
    path: PathBuf,
    /// `path`'s stamp when this editor read or wrote it, which any
    /// other write changes.
    stamp: Option<FileStamp>,
    /// Undo and redo, one entry per gesture and one per run of steps to
    /// one value.
    undo: UndoStack,
    /// Every player by id, as opened or last saved.
    baseline_players: HashMap<u32, PlayerEntry>,
    /// Every team by id, as opened or last saved.
    baseline_teams: HashMap<u32, TeamEntry>,
    /// Whose record of the baseline each player id holds, after the moves
    /// since the open or the last save and the imports that took one back.
    origins: Origins,
    /// Whether the model differs from the baseline, recomputed by each
    /// mutating call (the toolbar's marker reads the flag, not a rescan).
    dirty: bool,
    /// The tick of the last change to the open file (`revision()`; every
    /// change takes a fresh one, so it never repeats).
    revision: u64,
    /// The frame's clock (egui's `input.time`, seconds), set per frame by
    /// the view (`set_time`): the undo run's pause measures real seconds,
    /// not frames. 0.0 until a frame sets it — the command line's pushes,
    /// all sealed, keep no run either way.
    now: f64,
    /// The repro journal `changed` records every step into and `open`
    /// and `write` keep their files in: the context's shared one in the
    /// window, a default one on the command line, so a bundle covers the
    /// whole session.
    recorder: Recorder,
}

impl Session {
    /// Opens the save at `path`. The error names the path and what
    /// `pes_savefile` refused. `recorder` gets the open's step and keeps
    /// the file's bytes as read — what the tool started from is the part
    /// a saved-over file would destroy — and a refused open records its
    /// own step, keeping the bytes it read.
    pub(crate) fn open(path: &Path, recorder: Recorder) -> anyhow::Result<Session> {
        Self::open_step(path, recorder, "")
    }

    /// `open` for the comparator's second save: the step reads `opened
    /// <path> for comparison`, so the bundle tells the pick from the
    /// session's own open.
    pub(crate) fn open_for_comparison(path: &Path, recorder: Recorder) -> anyhow::Result<Session> {
        Self::open_step(path, recorder, " for comparison")
    }

    /// `open`'s body, `suffix` on the open step's path (`""` for the
    /// session's own open).
    fn open_step(path: &Path, recorder: Recorder, suffix: &str) -> anyhow::Result<Session> {
        // Taken before the read, so that a write between the two counts as one
        // made after it.
        let stamp = file_stamp(path);
        let bytes: Arc<[u8]> = match std::fs::read(path) {
            Ok(bytes) => bytes.into(),
            Err(error) => return Err(open_failed(path, &recorder, error.into(), None)),
        };
        let file = match EditFile::from_bytes(&bytes) {
            Ok(file) => file,
            Err(error) => {
                return Err(open_failed(path, &recorder, error.into(), Some(bytes)));
            }
        };
        let (baseline_players, baseline_teams) = baselines(&file);
        let what = format!(
            "opened {}{} ({}, {} bytes)",
            path.display(),
            suffix,
            file.version(),
            bytes.len()
        );
        let input = keep_read_input(&recorder, path, bytes);
        if suffix.is_empty() {
            // The session's own open names the kept input it read: replay
            // starts from it. The comparator's second open is a note.
            recorder.step_op(TOOL_ID, what, op_table(&Op::Open { input }));
        } else {
            recorder.step(TOOL_ID, what);
        }
        Ok(Session {
            file,
            path: path.to_path_buf(),
            stamp,
            undo: UndoStack::new(),
            baseline_players,
            baseline_teams,
            origins: Origins::new(),
            dirty: false,
            revision: NEXT_REVISION.fetch_add(1, Ordering::Relaxed),
            now: 0.0,
            recorder,
        })
    }

    /// The save's file: the one it was opened from, or the last Save as
    /// wrote. Save writes there.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The open save's game version.
    pub(crate) fn version(&self) -> PesVersion {
        self.file.version()
    }

    /// The open save, for the read-only operations over two saves (the comparator).
    pub(crate) fn file(&self) -> &EditFile {
        &self.file
    }

    /// The session's repro journal: the sites that keep a file the member
    /// picked (an export, the roster sheet) record through it — the same
    /// journal `changed`, `open` and `write` record to.
    pub(crate) fn recorder(&self) -> &Recorder {
        &self.recorder
    }

    /// The tick of the last change to the open file, which keys the Cards
    /// left badge's cache: a fresh number every change — an edit pushed, an
    /// undo, a redo, an import, a patch, a successful open — and
    /// never twice the same.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// Marks the model changed: `steps` recorded in the journal (one per
    /// field or event, each carrying its typed change where the ops
    /// cover it, so a bundle replays the change), then the next
    /// `revision`.
    fn changed(&mut self, steps: Vec<Step>) {
        for step in steps {
            match step.op {
                Some(op) => self.recorder.step_op(TOOL_ID, step.line, op_table(&op)),
                None => self.recorder.step(TOOL_ID, step.line),
            }
        }
        self.revision = NEXT_REVISION.fetch_add(1, Ordering::Relaxed);
    }

    /// The ids of the save's cup teams, in record order: the teams a
    /// command naming no team reads.
    pub(crate) fn cup_team_ids(&self) -> impl Iterator<Item = u32> {
        cup::cup_teams(&self.file).map(|team| team.id)
    }

    /// The player id `team`'s roster `slot` (0-based) holds, `None` for a
    /// team the save lacks, a slot past the roster, an empty slot (id 0)
    /// or an id no player record carries. The selection's player, the
    /// info strip's, `apply_tier`'s and the Copy/swap stats window's are
    /// all read this way.
    pub(crate) fn slot_player(&self, team_id: u32, slot: u8) -> Option<u32> {
        let player_id = self
            .file
            .team(team_id)?
            .roster
            .get(usize::from(slot))?
            .player_id;
        if player_id == 0 {
            return None;
        }
        self.file.player(player_id)?;
        Some(player_id)
    }

    /// The id whose record of the file as opened or last saved `id` holds
    /// (its own id when it holds its own).
    pub(crate) fn record_of(&self, id: u32) -> u32 {
        origin(&self.origins, id)
    }

    /// Replaces the player `edited.id` names with `edited` and pushes the
    /// change under `key` (the widget's `egui::Id` value, the undo stack's
    /// merge key); `edited` equal to the stored entry pushes nothing.
    pub(crate) fn edit_player(&mut self, key: u64, edited: PlayerEntry) {
        let Some(entry) = self.file.player_mut(edited.id) else {
            return;
        };
        if *entry == edited {
            return;
        }
        let before = std::mem::replace(entry, edited.clone());
        let steps = player_lines(&before, &edited, schema_for(self.version()));
        self.undo.push(
            key,
            Change::Player {
                before: Box::new(before),
                after: Box::new(edited),
            },
            self.now,
        );
        self.changed(steps);
        self.dirty = self.compute_dirty();
    }

    /// Replaces each player `edited` names (by `id`) with its entry, as one sealed undo entry; an
    /// entry equal to the stored one, or naming a player the save lacks, is skipped; nothing
    /// changed pushes nothing.
    pub(crate) fn edit_players(&mut self, edited: Vec<PlayerEntry>) {
        self.edit_entries(edited, Vec::new());
    }

    /// `edit_players` widened to teams (Fix database changes both in one
    /// step): every player of `players` and every team of `teams` replaced
    /// as one sealed undo entry, the same skip rules on both.
    pub(crate) fn edit_entries(&mut self, players: Vec<PlayerEntry>, teams: Vec<TeamEntry>) {
        self.write_sealed(players, teams, Vec::new());
    }

    /// `edit_entries` for a team file's import, which can give the players
    /// of a move their own values back. A move it takes back
    /// (`moves_taken_back`) ends in the import's own undo entry, so an undo
    /// of the import brings it back.
    pub(crate) fn import_entries(&mut self, players: Vec<PlayerEntry>, teams: Vec<TeamEntry>) {
        let took = self.moves_taken_back(&players);
        self.write_sealed(players, teams, took);
    }

    /// The trades that end every move an import of `players` takes back
    /// (`pairs_back`), worked out on the save before the import. A move is
    /// taken back when the import's values differ in fewer fields from what
    /// its players would hold without the move than from what they hold now.
    /// The fields are counted over all of its players, because the file can
    /// hold edits of its own or leave a player out. On equal counts the move
    /// stays.
    fn moves_taken_back(&self, players: &[PlayerEntry]) -> Vec<(u32, u32)> {
        let schema = schema_for(self.version());
        let differing = |before: &PlayerEntry, after: &PlayerEntry| {
            compare_players(before, after, schema)
                .expect("a session's entries match its version's schema")
                .len()
        };
        self.moves_ended(|pairs| {
            let (mut kept, mut back) = (0, 0);
            for &(id, holder) in pairs {
                let now = self.traded(id);
                let after = players.iter().find(|player| player.id == id).unwrap_or(now);
                kept += differing(now, after);
                back += differing(&moved_record(self.traded(holder), now), after);
            }
            back < kept
        })
    }

    /// The trades that end every move that is over: each of its slots holds
    /// what the file has there, or a player exactly like the one it had
    /// there, both in the file and now. An import can leave a move so, and
    /// so can a second move, where some of the players are alike. Players
    /// who became alike only since the file was read keep their move: Reload
    /// and Save gives each slot the look of the player who was moved there.
    /// A slot's own fields (`moved_record`) keep no move, since no move
    /// carries them.
    fn moves_over(&self) -> Vec<(u32, u32)> {
        let alike = |one: &PlayerEntry, other: &PlayerEntry| moved_record(one, other) == *other;
        self.moves_ended(|pairs| {
            pairs.iter().all(|&(id, holder)| {
                let (now, in_file) = (self.traded(id), &self.baseline_players[&id]);
                let taken = &self.baseline_players[&self.record_of(id)];
                alike(in_file, now) || (alike(taken, in_file) && alike(self.traded(holder), now))
            })
        })
    }

    /// The player `id` of a move, as the save holds him now.
    fn traded(&self, id: u32) -> &PlayerEntry {
        self.file
            .player(id)
            .expect("a move trades players of the save")
    }

    /// The trades that end every move for which `ended` holds, asked with
    /// the move's own trades back (`pairs_back`).
    fn moves_ended(&self, ended: impl Fn(&[(u32, u32)]) -> bool) -> Vec<(u32, u32)> {
        let mut asked: HashSet<u32> = HashSet::new();
        let mut took = Vec::new();
        for &start in self.origins.keys() {
            if asked.contains(&start) {
                continue;
            }
            let pairs = pairs_back(&self.origins, start);
            asked.extend(pairs.iter().map(|(id, _)| id));
            if ended(&pairs) {
                took.extend(pairs);
            }
        }
        took
    }

    /// The body of the sealed edits: `players` and `teams` written
    /// (`push_entries`), the trade `took` applied to `origins`, and the
    /// moves that are then over ended (`moves_over`), all as one sealed
    /// undo entry. When no entry
    /// changes nothing is kept, the trade included: records equal on every
    /// traded id leave the unsaved changes as empty as the save.
    fn write_sealed(
        &mut self,
        players: Vec<PlayerEntry>,
        teams: Vec<TeamEntry>,
        took: Vec<(u32, u32)>,
    ) {
        let Some(steps) = self.push_entries(players, teams) else {
            return;
        };
        // Into the entry the changes opened: one undo takes all three.
        trade(&mut self.origins, took.iter().copied());
        self.undo.push(SEALED_KEY, Change::Move { took }, self.now);
        let took = self.moves_over();
        trade(&mut self.origins, took.iter().copied());
        self.undo.push(SEALED_KEY, Change::Move { took }, self.now);
        // One entry for the whole batch, sealed: the next edit does not merge.
        self.undo.seal();
        self.changed(steps);
        self.dirty = self.compute_dirty();
    }

    /// `write_sealed`'s writes and pushes, the entry left open for its
    /// trade: the journal's steps, or `None` when nothing changed and
    /// nothing was pushed.
    fn push_entries(
        &mut self,
        players: Vec<PlayerEntry>,
        teams: Vec<TeamEntry>,
    ) -> Option<Vec<Step>> {
        // The before/after pairs are computed before the first write, as in
        // `move_player`: the write and the undo entry are the same data.
        let mut changed_players = Vec::new();
        for after in players {
            let Some(entry) = self.file.player(after.id) else {
                continue;
            };
            if *entry == after {
                continue;
            }
            changed_players.push((entry.clone(), after));
        }
        let mut changed_teams = Vec::new();
        for after in teams {
            let Some(entry) = self.file.team(after.id) else {
                continue;
            };
            if *entry == after {
                continue;
            }
            changed_teams.push((entry.clone(), after));
        }
        if changed_players.is_empty() && changed_teams.is_empty() {
            return None;
        }
        // The journal's lines are read off the same before/after pairs the
        // undo entry takes: a change the model took is a change recorded.
        let schema = schema_for(self.version());
        let mut steps = Vec::new();
        for (before, after) in &changed_players {
            steps.extend(player_lines(before, after, schema));
        }
        for (before, after) in &changed_teams {
            steps.extend(team_lines(before, after, schema));
        }
        for (before, after) in changed_players {
            *self.file.player_mut(after.id).expect("resolved above") = after.clone();
            self.undo.push(
                SEALED_KEY,
                Change::Player {
                    before: Box::new(before),
                    after: Box::new(after),
                },
                self.now,
            );
        }
        for (before, after) in changed_teams {
            *self.file.team_mut(after.id).expect("resolved above") = after.clone();
            self.undo.push(
                SEALED_KEY,
                Change::Team {
                    before: Box::new(before),
                    after: Box::new(after),
                },
                self.now,
            );
        }
        Some(steps)
    }

    /// `edit_player` for a team entry (a roster slot's number, the
    /// captain, the Tactics editor's edited clone).
    pub(crate) fn edit_team(&mut self, key: u64, edited: TeamEntry) {
        let Some(entry) = self.file.team_mut(edited.id) else {
            return;
        };
        if *entry == edited {
            return;
        }
        let before = std::mem::replace(entry, edited.clone());
        let steps = team_lines(&before, &edited, schema_for(self.version()));
        self.undo.push(
            key,
            Change::Team {
                before: Box::new(before),
                after: Box::new(edited),
            },
            self.now,
        );
        self.changed(steps);
        self.dirty = self.compute_dirty();
    }

    /// Whether the record on roster slot `from` moved onto `to` would write
    /// anything (`move_player`'s own rule, shared with the row's drop
    /// outline): `from` another slot than `to`, the team in the save, both
    /// slots inside its roster, and neither slot empty (player id 0).
    pub(crate) fn moves_player(&self, team_id: u32, from: u8, to: u8) -> bool {
        if from == to {
            return false;
        }
        let Some(team) = self.file.team(team_id) else {
            return false;
        };
        let (from, to) = (usize::from(from), usize::from(to));
        let Some(range) = team.roster.get(from.min(to)..=from.max(to)) else {
            return false;
        };
        let lo = from.min(to);
        range[from - lo].player_id != 0 && range[to - lo].player_id != 0
    }

    /// The player-list drop: the record on roster slot `from` lands on `to`'s player id
    /// and the records between shift one filled slot along, each slot keeping what
    /// belongs to its id (`id`, `appearance_id`, `appearance.base_copy_id`, and the face
    /// and hair in the in-game face run: `moved_record`). The roster is never written,
    /// so its ids, the shirt numbers and the captain stay put (slot `NN` holds player
    /// `team id x 100 + NN` by 4cc rule). The whole move is one sealed undo entry.
    /// `from == to`, a team or player the save lacks, or an empty `from` or `to` slot
    /// does nothing (`moves_player`); an empty slot between them is skipped over.
    pub(crate) fn move_player(&mut self, team_id: u32, from: u8, to: u8) {
        if !self.moves_player(team_id, from, to) {
            return;
        }
        let (from, to) = (usize::from(from), usize::from(to));
        let lo = from.min(to);
        let range = &self
            .file
            .team(team_id)
            .expect("`moves_player` passed: the team is in the save")
            .roster[lo..=from.max(to)];
        // The filled slots' ids in slot order: the sequence the move rotates.
        let filled: Vec<u32> = range
            .iter()
            .filter(|slot| slot.player_id != 0)
            .map(|slot| slot.player_id)
            .collect();
        let mut order = filled.clone();
        let taken = order.remove(
            filled
                .iter()
                .position(|id| *id == range[from - lo].player_id)
                .expect("`from` is filled"),
        );
        order.insert(
            filled
                .iter()
                .position(|id| *id == range[to - lo].player_id)
                .expect("`to` is filled"),
            taken,
        );
        // Each filled slot's player takes `order`'s record for it.
        let took = filled
            .iter()
            .zip(&order)
            .filter(|(slot_id, record_id)| slot_id != record_id)
            .map(|(&slot_id, &record_id)| (slot_id, record_id))
            .collect();
        self.trade_records(took);
    }

    /// Writes a trade of records as one sealed undo entry, the drag's and
    /// the `Player order` row's put-back alike: every `(id, from)` of `took`
    /// takes the record `from` holds now, keeping its slot's own part of it
    /// (`moved_record`), and `origins` follows. Every entry is computed
    /// before the first write: an id the save lacks aborts the whole trade.
    fn trade_records(&mut self, took: Vec<(u32, u32)>) {
        let mut edited = Vec::new();
        for &(slot_id, record_id) in &took {
            let (Some(dest), Some(source)) =
                (self.file.player(slot_id), self.file.player(record_id))
            else {
                return;
            };
            edited.push(moved_record(source, dest));
        }
        self.write_sealed(edited, Vec::new(), took);
    }

    /// Puts back what one row of the unsaved changes names, and nothing
    /// else, as one sealed undo entry recorded as any edit: a field gets the
    /// value of the record its player came from (or the team's file value),
    /// the player's or team's other changes kept; a group of moved players
    /// goes back on its places in the file through the trade a drag makes,
    /// the whole trade the group sits in (on every roster it spans), each
    /// player keeping what was edited on him. An error names the row's
    /// player or team when its field no longer holds the row's new value
    /// (the row is stale: the model changed since the rows were read).
    pub(crate) fn put_back(&mut self, row: &PutBack) -> anyhow::Result<()> {
        match row {
            PutBack::Player { id, diff } => {
                let mut player = self
                    .file
                    .player(*id)
                    .ok_or_else(|| anyhow!("the save has no player {id}"))?
                    .clone();
                apply_player(&mut player, &diff.reversed())
                    .with_context(|| format!("player {id}"))?;
                self.edit_entries(vec![player], Vec::new());
            }
            PutBack::Team { id, diffs } => {
                let mut team = self
                    .file
                    .team(*id)
                    .ok_or_else(|| anyhow!("the save has no team {id}"))?
                    .clone();
                for diff in diffs {
                    apply_team(&mut team, &diff.reversed())
                        .with_context(|| format!("team {id}"))?;
                }
                self.edit_entries(Vec::new(), vec![team]);
            }
            // The whole trade the group's first place sits in, read from
            // `origins`, not the group's places: a trade no single roster
            // holds whole keeps only one roster's places in its group
            // (`moves`).
            PutBack::Order(group) => {
                let first = group.first().expect("a group holds a place");
                self.trade_records(pairs_back(&self.origins, first.id));
            }
        }
        Ok(())
    }

    /// Undoes the newest gesture; `false` when the stack is empty.
    pub(crate) fn undo(&mut self) -> bool {
        // The journal's lines come off the entry before `undo` moves it:
        // the fields' values run from the edit's `after` back to its
        // `before`.
        let steps = self.undo.undo_changes().map(|changes| {
            let schema = schema_for(self.version());
            let mut steps = vec![Step::note("undo")];
            for change in changes {
                steps.extend(change_lines(change, schema, true));
            }
            steps
        });
        let undone = self.undo.undo(&mut self.file, &mut self.origins);
        if undone {
            self.changed(steps.expect("`undo` returned true"));
            self.dirty = self.compute_dirty();
        }
        undone
    }

    /// Reapplies the newest undone gesture; `false` when the redo stack is
    /// empty.
    pub(crate) fn redo(&mut self) -> bool {
        let steps = self.undo.redo_changes().map(|changes| {
            let schema = schema_for(self.version());
            let mut steps = vec![Step::note("redo")];
            for change in changes {
                steps.extend(change_lines(change, schema, false));
            }
            steps
        });
        let redone = self.undo.redo(&mut self.file, &mut self.origins);
        if redone {
            self.changed(steps.expect("`redo` returned true"));
            self.dirty = self.compute_dirty();
        }
        redone
    }

    /// Whether `undo` would do anything (the Undo button's enabled state).
    pub(crate) fn can_undo(&self) -> bool {
        self.undo.can_undo()
    }

    /// Whether `redo` would do anything.
    pub(crate) fn can_redo(&self) -> bool {
        self.undo.can_redo()
    }

    /// Ends the open gesture and any run of steps under way: the next
    /// change starts a fresh undo entry (the keyboard moved off a
    /// widget, or a sealed operation ran).
    pub(crate) fn seal(&mut self) {
        self.undo.seal();
    }

    /// Ends only the open gesture, keeping a run of steps to one value:
    /// a push under the run's key within its pause still joins the
    /// newest entry (the frame's soft end — the pointer up with no text
    /// edit holding the keyboard).
    pub(crate) fn settle(&mut self) {
        self.undo.settle();
    }

    /// The frame's clock, in seconds: the undo run's pause is measured
    /// against it at each push. The view sets it once a frame from
    /// egui's `input.time` before any widget draws.
    pub(crate) fn set_time(&mut self, now: f64) {
        self.now = now;
    }

    /// Whether the save differs from the file as opened or last saved, the
    /// toolbar's marker; undoing back to the saved state clears it. The flag
    /// is kept by `compute_dirty` at every mutating call, so a frame can ask
    /// it without rescanning the model.
    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The deep compare behind `dirty`: any player or team unlike its
    /// baseline entry.
    fn compute_dirty(&self) -> bool {
        self.file
            .players()
            .iter()
            .any(|player| self.baseline_players.get(&player.id) != Some(player))
            || self
                .file
                .teams()
                .iter()
                .any(|team| self.baseline_teams.get(&team.id) != Some(team))
    }

    /// Whether the player of `team`'s roster `slot` (0-based) differs from
    /// the baseline: his `PlayerEntry` or his slot's shirt number, which his
    /// row's dot covers.
    pub(crate) fn player_dirty(&self, team_id: u32, slot: u8) -> bool {
        let Some(slot_entry) = self
            .file
            .team(team_id)
            .and_then(|team| team.roster.get(usize::from(slot)))
        else {
            return false;
        };
        let baseline_slot = self
            .baseline_teams
            .get(&team_id)
            .and_then(|team| team.roster.get(usize::from(slot)));
        if baseline_slot.is_none_or(|base| base != slot_entry) {
            return true;
        }
        self.file
            .player(slot_entry.player_id)
            .is_some_and(|player| self.baseline_players.get(&player.id) != Some(player))
    }

    /// Whether the team `team_id`'s own entry differs from the baseline:
    /// its fields, tactics and kit slots, but not the roster slots' shirt
    /// numbers, which the player's dot covers.
    pub(crate) fn team_dirty(&self, team_id: u32) -> bool {
        let (Some(team), Some(baseline)) =
            (self.file.team(team_id), self.baseline_teams.get(&team_id))
        else {
            return false;
        };
        let mut masked = team.clone();
        for (slot, baseline_slot) in masked.roster.iter_mut().zip(&baseline.roster) {
            slot.number = baseline_slot.number;
        }
        masked != *baseline
    }

    /// The baseline entry of the player `id` (the file as opened or last
    /// saved), `None` when the baseline holds none: the old side of the
    /// unsaved-changes table's roster rows, whose names are the baseline's.
    pub(crate) fn baseline_player(&self, id: u32) -> Option<&PlayerEntry> {
        self.baseline_players.get(&id)
    }

    /// `baseline_player` for a team's entry: the old side's tactics an
    /// instruction-target row words its target byte under.
    pub(crate) fn baseline_team(&self, id: u32) -> Option<&TeamEntry> {
        self.baseline_teams.get(&id)
    }

    /// The differences from the baselines `is_dirty` compares against (the
    /// unsaved-changes table's rows): every player whose entry differs from
    /// the record he came from, `compare_players` on that record and his
    /// current one; every team that differs, `compare_teams`; and the
    /// groups of places whose players traded records (`moves`). A codec
    /// error is named by the player or team it hit (a gated field `None` on
    /// an entry never read from this save).
    pub(crate) fn unsaved_changes(&self) -> anyhow::Result<UnsavedChanges> {
        let schema = schema_for(self.version());
        let mut players = Vec::new();
        for player in self.file.players() {
            let Some(own) = self.baseline_players.get(&player.id) else {
                continue;
            };
            // What the file would hold on his id had the moves been made
            // in it: the record he came from, with his slot's own part.
            let moved;
            let baseline = match self.origins.get(&player.id) {
                Some(from) => {
                    let source = self
                        .baseline_players
                        .get(from)
                        .expect("an origin is an id of the baseline");
                    moved = moved_record(source, own);
                    &moved
                }
                None => own,
            };
            if baseline == player {
                continue;
            }
            let diffs = compare_players(baseline, player, schema)
                .with_context(|| format!("player {}", player.id))?;
            players.push((player.id, diffs));
        }
        let mut teams = Vec::new();
        for team in self.file.teams() {
            let Some(baseline) = self.baseline_teams.get(&team.id) else {
                continue;
            };
            if baseline == team {
                continue;
            }
            let diffs = compare_teams(baseline, team, schema)
                .with_context(|| format!("team {}", team.id))?;
            teams.push((team.id, diffs));
        }
        Ok(UnsavedChanges {
            players,
            teams,
            moves: self.moves(),
        })
    }

    /// The groups of roster places whose players traded records, one per
    /// cycle of `origins` (each id holds its origin's record, the origin
    /// holds its own origin's, and so on back to the first), teams in
    /// record order, each team's groups in the order of their first place.
    /// A cycle is grouped under the first team, in record order, whose
    /// roster holds every player of it — a player rostered on two teams
    /// (his club's and his national team's) joins the group of the team
    /// holding the whole trade, and a trade no single roster holds whole
    /// keeps the places of the team its first player was found on (its
    /// Put back still takes back the whole trade).
    fn moves(&self) -> Vec<(u32, Vec<MovedPlace>)> {
        let mut grouped: HashSet<u32> = HashSet::new();
        let mut moves = Vec::new();
        for team in self.file.teams() {
            for slot in &team.roster {
                let start = slot.player_id;
                if !self.origins.contains_key(&start) || grouped.contains(&start) {
                    continue;
                }
                // The whole cycle `start` sits in, walked before any
                // team claims it: the places come from the roster that
                // holds them all, not from the one `start` was found on.
                let cycle = cycle_of(&self.origins, start);
                for &member in &cycle {
                    grouped.insert(member);
                }
                let claiming = self
                    .file
                    .teams()
                    .iter()
                    .find(|candidate| {
                        cycle.iter().all(|member| {
                            candidate
                                .roster
                                .iter()
                                .any(|slot| slot.player_id == *member)
                        })
                    })
                    .unwrap_or(team);
                let mut places: Vec<MovedPlace> = cycle
                    .iter()
                    .filter_map(|&member| {
                        let slot = claiming
                            .roster
                            .iter()
                            .position(|slot| slot.player_id == member)?;
                        Some(MovedPlace {
                            slot: u8::try_from(slot).ok()?,
                            id: member,
                            origin: origin(&self.origins, member),
                        })
                    })
                    .collect();
                places.sort_by_key(|place| place.slot);
                moves.push((claiming.id, places));
            }
        }
        // A cycle found on an earlier team can be claimed by a later
        // one: the list stays in team record order, each team's groups
        // in the order of their first place.
        let order: HashMap<u32, usize> = self
            .file
            .teams()
            .iter()
            .enumerate()
            .map(|(index, team)| (team.id, index))
            .collect();
        moves.sort_by_key(|(team, places)| (order[team], places.first().map(|place| place.slot)));
        moves
    }

    /// Whether `target` is the open file and something else wrote it since
    /// this editor last read or wrote it. A file that is gone is no such
    /// write: there is nothing in it to keep.
    pub(crate) fn changed_outside(&self, target: &Path) -> bool {
        let stamp = file_stamp(target);
        target == self.path && stamp.is_some() && stamp != self.stamp
    }

    /// Writes the save to `path` (Save as; Save passes the session's own
    /// path), then makes `path` the session's file, where the next Save
    /// writes, and the current model the baseline. The open undo entry is
    /// sealed: a write is a boundary, so the next edit is its own undo
    /// step, never merged into one made before the save. `edit_mode_closed`
    /// lets the write go ahead while the save's own PES runs (the command
    /// line's `--edit-mode-closed`; the window's running-game dialog's
    /// Reload and Save is `reload_and_save`, which does not come through
    /// here): refused only when that PES runs, `path` is its own save
    /// (`writes_running_game_save`) and it is `false` (the game
    /// can write its save back over ours when the member leaves Edit mode);
    /// a game of another version, or a write to any other file, does not
    /// block it.
    pub(crate) fn save_to(
        &mut self,
        path: &Path,
        running: &[RunningPes],
        edit_mode_closed: bool,
    ) -> anyhow::Result<()> {
        refuse_while_running(running, self.version(), path, edit_mode_closed)?;
        self.write(path)?;
        self.path = path.to_path_buf();
        self.stamp = file_stamp(path);
        (self.baseline_players, self.baseline_teams) = baselines(&self.file);
        self.origins.clear();
        self.undo.seal();
        self.dirty = false;
        Ok(())
    }

    /// Reload and Save's write (the running-game dialog's button, which
    /// asked first), and a plain Save's onto a file changed outside it
    /// (`changed_outside`): `path`, the file it writes — under Save the session's
    /// own, under Save as onto the game's save that save — is read again,
    /// holding whatever the game or a compile wrote into it.
    /// This editor's unsaved changes are written onto it
    /// (`unsaved_changes`: each player holding another's record first, his id taking
    /// `moved_record` of the read file's records — the origin's as the
    /// source, his own for the slot's part — then every player and team
    /// row through `overwrite_player` and `overwrite_team`, this
    /// editor's value winning a field both changed; a shirt number is
    /// written, after its team's other rows, onto the slot that holds its
    /// player then, an empty slot's by slot, and a merge whose team no
    /// longer holds him fails naming him, the team and the member's two
    /// ways on), and the merged
    /// model is written to `path` as `save_to` writes — the same `.bak`,
    /// the `wrote` step — with no look at a running game: both callers made
    /// it. The journal records the read-again as an open of
    /// the kept input and one row per field the merge changed: a
    /// player's row as an operation a bundle replays onto the file read
    /// again, a team's (a shirt number's included) as a note, as
    /// every team edit is journaled; a merge or a write that fails records neither
    /// and keeps no input. The written model becomes the
    /// session's file, `path` its
    /// path, the baselines and a clean `dirty` as after `save_to`, a
    /// fresh `revision`. The undo history is sealed as `save_to` seals it
    /// when the file read again holds the baselines (nothing else wrote
    /// a player or a team), both stacks cleared when it does not: an undo restores
    /// whole records, and an entry older than the other writer's changes would
    /// write its record back over them. A file that cannot be read or does not parse is an error
    /// naming it: nothing written, the session unchanged.
    pub(crate) fn reload_and_save(&mut self, path: &Path) -> anyhow::Result<()> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                read_failed(path, &self.recorder, &error, None);
                return Err(anyhow::Error::new(error)
                    .context(format!("{}: cannot read the save", path.display())));
            }
        };
        let mut reread = match EditFile::from_bytes(&bytes) {
            Ok(file) => file,
            Err(error) => {
                read_failed(path, &self.recorder, &error, Some(bytes.as_slice().into()));
                return Err(anyhow::Error::new(error)
                    .context(format!("{}: cannot read the save", path.display())));
            }
        };
        // Nothing else wrote a player or a team when the file read again
        // holds those the baselines hold (the file as opened or
        // last written): what undo restores is those entries alone.
        let (read_players, read_teams) = baselines(&reread);
        let wrote_outside =
            read_players != self.baseline_players || read_teams != self.baseline_teams;
        let changes = self.unsaved_changes()?;
        // The file as read again, before the merge writes onto `reread`:
        // the journal rows' old values below.
        let as_read_again = reread.clone();
        // The moved records are computed before any is written, from
        // `origins` — every id holding another's record — not from the
        // unsaved changes' groups: a traded pair reads each other's file
        // records, and a written place would otherwise stand in for its
        // origin's. Each lookup names the id the file read again lacks.
        let mut traded: Vec<(u32, u32)> =
            self.origins.iter().map(|(&id, &from)| (id, from)).collect();
        traded.sort_unstable();
        let mut moved = Vec::new();
        for (id, from) in traded {
            let Some(source) = reread.player(from) else {
                return Err(anyhow!("the file read again has no player {from}"));
            };
            let Some(own) = reread.player(id) else {
                return Err(anyhow!("the file read again has no player {id}"));
            };
            moved.push((id, moved_record(source, own)));
        }
        for (id, record) in moved {
            *reread.player_mut(id).expect("`player` found it a line up") = record;
        }
        for (id, diffs) in &changes.players {
            let Some(player) = reread.player_mut(*id) else {
                return Err(anyhow!("the file read again has no player {id}"));
            };
            for diff in diffs {
                overwrite_player(player, diff).with_context(|| format!("player {id}"))?;
            }
        }
        for (id, diffs) in &changes.teams {
            let Some(team) = reread.team_mut(*id) else {
                return Err(anyhow!("the file read again has no team {id}"));
            };
            let mut numbers = Vec::new();
            for diff in diffs {
                if let TeamDiff::Roster {
                    field: RosterField::Number(slot),
                    old,
                    new,
                } = diff
                {
                    numbers.push((*slot, *old, *new));
                } else {
                    overwrite_team(team, diff).with_context(|| format!("team {id}"))?;
                }
            }
            for (slot, old, new) in numbers {
                let player_id = self
                    .file
                    .team(*id)
                    .and_then(|team| team.roster.get(usize::from(slot)))
                    .map_or(0, |held| held.player_id);
                let target = if player_id == 0 {
                    slot
                } else {
                    team.roster
                        .iter()
                        .position(|held| held.player_id == player_id)
                        .map(|index| {
                            u8::try_from(index).expect("a roster holds fewer than 256 slots")
                        })
                        .ok_or_else(|| {
                            anyhow!(
                                "player {player_id}'s shirt number was changed here, but team {id} \
                                 in {file} does not hold him: undo the number change, or put him \
                                 on that team in the game's Edit mode",
                                file = path.file_name().map_or_else(
                                    || path.display().to_string(),
                                    |name| name.to_string_lossy().into_owned()
                                ),
                            )
                        })?
                };
                overwrite_team(
                    team,
                    &TeamDiff::Roster {
                        field: RosterField::Number(target),
                        old,
                        new,
                    },
                )
                .with_context(|| format!("team {id}"))?;
            }
        }
        self.write_model(&reread, path)?;
        // Kept only once the merge is written: each retry of a save that
        // fails would leave the whole file in the bundle again.
        let read_len = bytes.len();
        let input = keep_read_input(&self.recorder, path, bytes.into());
        // The merge's journal rows: the read-again as an open of the kept
        // input — its op puts replay on the file read again — then one row
        // per field each changed entry differs by, the old value that
        // file's (`as_read_again`).
        let mut steps = vec![Step {
            line: format!(
                "read {} again before saving ({}, {} bytes)",
                path.display(),
                reread.version(),
                read_len
            ),
            op: Some(Op::Open { input }),
        }];
        let schema = schema_for(self.version());
        for player in reread.players() {
            let before = as_read_again
                .player(player.id)
                .expect("the merge writes entries in place: no player joins or leaves the file");
            if before != player {
                steps.extend(player_lines(before, player, schema));
            }
        }
        for team in reread.teams() {
            let before = as_read_again
                .team(team.id)
                .expect("the merge writes entries in place: no team joins or leaves the file");
            if before != team {
                steps.extend(team_lines(before, team, schema));
            }
        }
        self.changed(steps);
        self.record_written(path);
        self.path = path.to_path_buf();
        self.stamp = file_stamp(path);
        self.file = reread;
        (self.baseline_players, self.baseline_teams) = baselines(&self.file);
        self.origins.clear();
        if wrote_outside {
            self.undo = UndoStack::new();
        } else {
            self.undo.seal();
        }
        self.dirty = false;
        Ok(())
    }

    /// The Team TOML text of the team with `id`: its entry, tactics and every rostered
    /// player with every field. An id the save lacks is an error naming it.
    pub(crate) fn export_team(&self, id: u32) -> anyhow::Result<String> {
        let team = self
            .file
            .team(id)
            .ok_or_else(|| anyhow!("the save has no team {id}"))?;
        // The whole pool, borrowed: `from_team` picks the roster's players out of it.
        let players: Vec<&PlayerEntry> = self.file.players().iter().collect();
        let document = TeamToml::from_team(self.version(), team, &players)
            .with_context(|| format!("team {id} cannot be exported"))?;
        document
            .to_toml()
            .with_context(|| format!("team {id} cannot be written as Team TOML"))
    }

    /// Imports `document` onto the team its `[team] id` names, with the lib's import rules
    /// (absent = untouched, cross-version conversion when the document's version differs),
    /// all or nothing. The notes are `TeamToml::apply`'s (its doc says which conversions and
    /// drops go unnoted). A document with no id, one naming a team the save lacks, or one the
    /// lib refuses (a team's name, short name or banner that does not fit the version's field; a
    /// player's name or shirt name is cut to it with a warning instead) is an error and the
    /// save is untouched.
    pub(crate) fn import_team(&mut self, document: &TeamToml) -> anyhow::Result<Vec<ImportNote>> {
        let id = document
            .team
            .id
            .ok_or_else(|| anyhow!("the Team TOML names no team: [team] id is required"))?;
        // Applied to a copy of the team, put back once every key applied: the lib takes the
        // team and the player pool as two borrows, which one `EditFile` cannot hand out at once.
        let mut team = self
            .file
            .team(id)
            .ok_or_else(|| anyhow!("the save has no team {id}"))?
            .clone();
        // For the journal's field lines: the import writes only the team
        // and its rostered players, so those are the entries compared.
        let before_team = team.clone();
        let before_players: Vec<PlayerEntry> = team
            .roster
            .iter()
            .filter(|slot| slot.player_id != 0)
            .filter_map(|slot| self.file.player(slot.player_id))
            .cloned()
            .collect();
        let version = self.version();
        let notes = document.apply(version, &mut team, self.file.players_mut())?;
        *self.file.team_mut(id).expect("found above") = team;
        let schema = schema_for(version);
        let mut steps = vec![Step::note(format!("imported Team TOML onto team {id}"))];
        steps.extend(team_lines(
            &before_team,
            self.file.team(id).expect("found above"),
            schema,
        ));
        for before in &before_players {
            if let Some(after) = self.file.player(before.id) {
                steps.extend(player_lines(before, after, schema));
            }
        }
        self.changed(steps);
        self.dirty = self.compute_dirty();
        Ok(notes)
    }

    /// Applies the compiler's patch: each listed player's names, whole look and base copy
    /// as his entry holds them, an entry's `[appearance]` making the record his
    /// (`AestheticsPatch::apply`). The summary lists the teams applied
    /// and the items the save lacked; a version or scheme mismatch is an error with the
    /// save untouched.
    pub(crate) fn apply_patch(
        &mut self,
        patch: &AestheticsPatch,
    ) -> Result<PatchSummary, PatchError> {
        let summary = patch.apply(&mut self.file)?;
        if summary.applied_players.is_empty() {
            return Ok(summary);
        }
        // A team is named only when one of its players was written (a cup
        // player id is its team's id x 100 + slot): `applied_teams` alone
        // would name a team whose every patched player the save lacked.
        let mut steps = vec![Step::note("applied the aesthetics patch")];
        let mut teams: Vec<u32> = Vec::new();
        for id in &summary.applied_players {
            let team = id / 100;
            if !teams.contains(&team) {
                teams.push(team);
                steps.push(Step::note(format!("applied to team {team}")));
            }
        }
        self.changed(steps);
        self.dirty = self.compute_dirty();
        Ok(summary)
    }

    /// Writes the save to `out`, an existing file there first copied to `<out>.bak` (one
    /// level, as every save does); `out` may be the path the save was opened from.
    /// A failed write records `could not write <path>` and keeps nothing.
    pub(crate) fn write(&self, out: &Path) -> anyhow::Result<()> {
        self.write_model(&self.file, out)?;
        self.record_written(out);
        Ok(())
    }

    /// `write`'s file write alone, of the session's `file` or of
    /// `reload_and_save`'s merged one: a failed one is in the journal, one
    /// that succeeds is `record_written`'s to record.
    fn write_model(&self, file: &EditFile, out: &Path) -> anyhow::Result<()> {
        if let Err(error) = file.save(out) {
            write_failed(out, &self.recorder, &error);
            return Err(anyhow::Error::new(error)
                .context(format!("{}: cannot write the save", out.display())));
        }
        Ok(())
    }

    /// Keeps the save just written to `out` for a repro bundle, and records its `wrote` step.
    fn record_written(&self, out: &Path) {
        let output = match std::fs::read(out) {
            Ok(written) => {
                let written: Arc<[u8]> = written.into();
                // The pack runs only for a listening session writer:
                // nobody else reads it back.
                Some(if self.recorder.listens() {
                    match packed(&written, out) {
                        Some(packed) => self
                            .recorder
                            .keep_output_packed(TOOL_ID, out, written, packed),
                        None => self.recorder.keep_output(TOOL_ID, out, written),
                    }
                } else {
                    self.recorder.keep_output(TOOL_ID, out, written)
                })
            }
            // The save was written; a journal that cannot keep it loses the
            // bundle's output, never the member's write.
            Err(error) => {
                log::debug!(
                    "{}: the written save cannot be kept ({error})",
                    out.display()
                );
                None
            }
        };
        self.recorder.step_op(
            TOOL_ID,
            format!("wrote {}", out.display()),
            op_table(&Op::Wrote { output }),
        );
    }

    /// The session's state for a repro bundle's `state/` section: the open
    /// save encoded as it would be written now — every modeled field
    /// written back and the file re-encrypted under a fresh salt, as `save`
    /// does — named as the save's file. `None` when the encode fails: a
    /// failed one drops the bundle's state, never the member's save.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn repro_state(&self) -> Option<(String, Vec<u8>)> {
        let name = self
            .path
            .file_name()
            .unwrap_or_else(|| self.path.as_os_str())
            .to_string_lossy()
            .into_owned();
        // `save` seeds the salt with the payload, which the session cannot
        // see; the serial is the save's own bytes and seeds it the same way.
        match self.file.to_bytes(&fresh_salt(self.file.serial())) {
            Ok(bytes) => Some((name, bytes)),
            Err(error) => {
                log::debug!(
                    "{}: the save cannot be encoded for the repro bundle ({error})",
                    self.path.display()
                );
                None
            }
        }
    }
}

/// `source`'s record retargeted onto `dest`'s slot (`move_player`): the fields
/// `player_export` carries move with the record; the fields it does not carry
/// are `dest`'s — `id`, `appearance_id`, `base_copy_id`, and the in-game face
/// run apart from `EXPORT_FACE_FIELDS`, whose four the export holds and so
/// moves (its appearance section ends at `iris_col`; the face structure and
/// the hair are not in the struct).
fn moved_record(source: &PlayerEntry, dest: &PlayerEntry) -> PlayerEntry {
    let mut record = source.clone();
    record.id = dest.id;
    record.appearance_id = dest.appearance_id;
    record.appearance.base_copy_id = dest.appearance.base_copy_id;
    record.appearance.ingame_face = dest.appearance.ingame_face.clone();
    // A loaded save reads every player's whole run, and both layouts hold
    // the four fields, so neither call can fail on a record of the save.
    for field in EXPORT_FACE_FIELDS {
        let value = source
            .appearance
            .ingame_face
            .get(field)
            .expect("a loaded player's face run holds the exported fields");
        record
            .appearance
            .ingame_face
            .set(field, value)
            .expect("two players of one save share a face layout");
    }
    record
}

/// `bytes`'s packed form for the session folder (`container::pack_file`);
/// `None`, a debug line, when it does not pack — unreachable after a clean
/// open or write, and the raw keep then stands.
fn packed(bytes: &[u8], path: &Path) -> Option<Vec<u8>> {
    match pes_savefile::container::pack_file(bytes) {
        Ok(packed) => Some(packed),
        Err(error) => {
            log::debug!(
                "{}: the save cannot be packed for the session ({error})",
                path.display()
            );
            None
        }
    }
}

/// The kept input of a file the session read — `open_step`'s open and
/// `reload_and_save`'s reread: packed while the recorder listens (nobody
/// else reads it back), the raw bytes otherwise. Answers the input's
/// index, which an open's op and a read-again step's op name.
fn keep_read_input(recorder: &Recorder, path: &Path, bytes: Arc<[u8]>) -> usize {
    if recorder.listens() {
        match packed(&bytes, path) {
            Some(packed) => recorder.keep_input_packed(TOOL_ID, path, bytes, packed),
            None => recorder.keep_input(TOOL_ID, path, bytes),
        }
    } else {
        recorder.keep_input(TOOL_ID, path, bytes)
    }
}

/// The save's players and teams by id: the baseline `is_dirty` and
/// `player_dirty` compare against, taken at `open` and after `save`.
fn baselines(file: &EditFile) -> (HashMap<u32, PlayerEntry>, HashMap<u32, TeamEntry>) {
    (
        file.players()
            .iter()
            .map(|player| (player.id, player.clone()))
            .collect(),
        file.teams()
            .iter()
            .map(|team| (team.id, team.clone()))
            .collect(),
    )
}

/// Whether `a` and `b` name one file: compared canonicalized, so one file
/// under two names still matches, and a path that does not exist matches
/// none. It asks the file system, so no frame calls it.
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    matches!(
        (std::fs::canonicalize(a), std::fs::canonicalize(b)),
        (Ok(a), Ok(b)) if a == b
    )
}

/// Whether a write of `written` while `version`'s PES runs is checked: a PES
/// of `version` runs and `written` is that version's own save, the file the
/// game can write back over when the member leaves Edit mode
/// (`pes_savefile::discovery::is_game_save`). The window's Save asks its
/// question on this, `refuse_while_running` refuses on it: one rule, one
/// place.
pub(crate) fn writes_running_game_save(
    running: &[RunningPes],
    version: PesVersion,
    written: &Path,
) -> bool {
    running.iter().any(|game| game.version == version)
        && pes_savefile::discovery::is_game_save(written, version)
}

/// The refusal a writing operation makes while the PES of `version` runs,
/// `written` is its own save and `edit_mode_closed` is not given (the
/// command line's word that the game's
/// Edit mode is closed; the window's running-game dialog's Reload and Save
/// never reaches it): the game can write the save it holds over the file when
/// the member leaves Edit mode, so a write made while it is open can be lost
/// unless Edit mode's Load reads it in first. A game of another version, or
/// a write to any other file, never
/// writes this save, so it does not refuse (`spec/save_editor/README.md` "CLI").
pub(crate) fn refuse_while_running(
    running: &[RunningPes],
    version: PesVersion,
    written: &Path,
    edit_mode_closed: bool,
) -> anyhow::Result<()> {
    if edit_mode_closed || !writes_running_game_save(running, version, written) {
        return Ok(());
    }
    Err(anyhow!(
        "{} is running: the game can write the save it holds over the file when you leave \
         its Edit mode, so nothing was written. Close the \
         game's Edit mode, then run the command again with `--edit-mode-closed`. The save \
         is then written, and opening Edit mode reads it in without restarting the game.",
        version
    ))
}

#[cfg(test)]
mod tests;

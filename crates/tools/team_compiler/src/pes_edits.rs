//! The players changed in PES since the last compile (`compile_record.toml` says what the compiles
//! left of them in the save): each value that the save holds now, the compiles did not leave there,
//! and the next compile would write over. [`EditSearch`] looks for them on a thread of its own.
//!
//! The search goes from cheap to dear and stops at the first step that leaves nothing: the record,
//! then the save, then the exports of the teams with an edited player. The next compile's values
//! come from an export's listing, its small metadata and its players' settings alone, so what only
//! a model tells is not known here: which folders the deep pass drops, and which players get
//! gloves out of a face model.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aesthetics_export::{ExportIdentity, PlayerFolder, ValidatedAestheticsExport, ValidatedRoster};
use anyhow::{Context, anyhow};
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use pes_savefile::interchange::aesthetics_patch::{PatchKey, PatchPlayer, PatchTeam};
use pes_savefile::model::names::display_name;
use pes_savefile::settings_toml::{PlayerSettings, SettingKey};
use pes_version::PesVersion;
use pipeline::{FolderChange, FolderWatch};
use studio_core::ToolContext;

use crate::check::installed_paths;
use crate::check::live::rows::label_text;
use crate::cli::{self, RunInputs};
use crate::compile::locate_save;
use crate::output::compile_record;
use crate::output::savefile::{self, Located};
use crate::plan::item_rows::{IdSource, ItemTable, id_source};
use crate::plan::patch::{can_lose_star_rating, patch_names, written_look};
use crate::reader;
use crate::validation::{
    CheckedSource, refuse_duplicate_teams, run_budget, run_pool, settings_check,
};

/// A player with edits that the next compile would write over.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlayerEdits {
    /// His ID, his team's times 100 plus his slot (71405).
    pub(crate) id: u32,
    /// His export's label in the grid, his slot and his folder's player name: `/a/ 07 - Snuffy`.
    pub(crate) label: String,
    /// His edits, at least one.
    pub(crate) edits: Vec<Edit>,
}

/// One value edited in PES, its words as a member reads them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Edit {
    pub(crate) key: PatchKey,
    /// The name of the setting: `Free kick motion`.
    pub(crate) setting: String,
    /// The value that the next compile writes.
    pub(crate) export: String,
    /// The value in the save.
    pub(crate) save: String,
}

/// What makes the watch over a file that a search is about to read; `None` when it is not watched.
pub(crate) type WatchFile = fn(&Path, &ToolContext) -> Option<FolderWatch>;

/// The watch over `file` in production. Each change asks `ctx` for a frame, so a window at rest
/// ticks again. A file whose folder is not there, as the output folder is not before the first
/// compile, cannot be watched: the search after that compile watches it.
pub(crate) fn watch_file(file: &Path, ctx: &ToolContext) -> Option<FolderWatch> {
    let wake = ctx.clone();
    match FolderWatch::of_file(file, move || wake.request_repaint_after(Duration::ZERO)) {
        Ok(watch) => Some(watch),
        Err(error) => {
            log::debug!("players changed in PES are not looked for at a change: {error}");
            None
        }
    }
}

/// The search for the players changed in PES, and the watches over the save and the record.
pub(crate) struct EditSearch {
    /// Makes each search's watches: `watch_file` in production, none under `cargo test`
    /// (`edits_watch` in `lib.rs`).
    watch_file: WatchFile,
    /// The watches the last search that ended made.
    watches: Vec<FolderWatch>,
    running: Option<Running>,
}

/// A search on its thread.
struct Running {
    /// Brings what it found, once.
    found: Receiver<Found>,
    /// Another search was asked for since: what it finds is not taken.
    let_go: bool,
}

/// What a search gives at its end.
#[derive(Default)]
struct Found {
    players: Vec<PlayerEdits>,
    /// The watches over the record and the save, made before either was read.
    watches: Vec<FolderWatch>,
}

impl EditSearch {
    /// No search started, and `watch_file` to make each one's watches.
    pub(crate) fn new(watch_file: WatchFile) -> EditSearch {
        EditSearch {
            watch_file,
            watches: Vec::new(),
            running: None,
        }
    }

    /// Starts a search on a thread of its own. While another runs, that one is let go, since it
    /// may have read its files before what made the caller ask, and the asked-for search starts
    /// once it has ended.
    pub(crate) fn start(&mut self, ctx: &ToolContext) {
        if let Some(running) = &mut self.running {
            running.let_go = true;
            return;
        }
        let ctx = ctx.clone();
        let watch_file = self.watch_file;
        let (sender, found) = bounded(1);
        std::thread::spawn(move || {
            if sender.send(search(&ctx, watch_file)).is_ok() {
                ctx.request_repaint_after(Duration::ZERO);
            }
        });
        self.running = Some(Running {
            found,
            let_go: false,
        });
    }

    /// The players a search found, once it has ended. Never waits for it. Not called while a run
    /// goes, which writes the save first and the record after it: between the two every player
    /// looks edited.
    pub(crate) fn poll(&mut self, ctx: &ToolContext) -> Option<Vec<PlayerEdits>> {
        let running = self.running.as_ref()?;
        let found = match running.found.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                log::warn!("the search for players changed in PES stopped because it crashed");
                Found::default()
            }
        };
        let let_go = running.let_go;
        self.running = None;
        if let_go {
            self.start(ctx);
            return None;
        }
        self.watches = found.watches;
        Some(found.players)
    }

    /// What has happened to the save and the record, as of `now`, since the last search read them.
    /// `None` while a search is in flight, whose own watches come at its end.
    pub(crate) fn change(&self, now: Instant) -> FolderChange {
        if self.running.is_some() {
            return FolderChange::None;
        }
        FolderWatch::change_of_any(&self.watches, now)
    }
}

#[cfg(test)]
impl EditSearch {
    /// A search that stays in flight, and so are those asked for after it: it asks for no frame.
    pub(crate) fn never_ending() -> EditSearch {
        EditSearch {
            running: Some(Running {
                found: crossbeam_channel::never(),
                let_go: false,
            }),
            ..EditSearch::new(|_, _| None)
        }
    }

    /// Whether a search is in flight, or its result not taken yet.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether the search in flight has ended, its result waiting.
    pub(crate) fn has_ended(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| !running.found.is_empty())
    }
}

/// The players changed in PES since the last compile of `ctx`'s settings, with the watches that
/// `watch_file` makes. What cannot be read gives no player and a line in the diagnostic log: the
/// grid's check and the next compile report it to the member.
fn search(ctx: &ToolContext, watch_file: WatchFile) -> Found {
    let compared = match Compared::of(ctx) {
        Ok(compared) => compared,
        Err(error) => {
            log::warn!("players changed in PES not looked for: {error:#}");
            return Found::default();
        }
    };
    let watches = compared
        .files()
        .iter()
        .filter_map(|file| watch_file(file, ctx))
        .collect();
    let players = find(ctx, &compared).unwrap_or_else(|error| {
        log::warn!("players changed in PES not looked for: {error:#}");
        Vec::new()
    });
    Found { players, watches }
}

/// What a search compares: the save a compile would write, and what the record holds of it.
struct Compared {
    version: PesVersion,
    save: Located,
    /// The folder the record is in.
    output_folder: PathBuf,
}

impl Compared {
    /// What `ctx`'s settings name.
    fn of(ctx: &ToolContext) -> anyhow::Result<Compared> {
        let version = ctx.common().pes_version;
        Ok(Compared {
            version,
            save: locate_save(&cli::savefile_path(ctx)?, version),
            output_folder: cli::output_folder(ctx)?,
        })
    }

    /// The record's path and the save's, there or not.
    fn files(&self) -> Vec<PathBuf> {
        let mut files = vec![self.output_folder.join(compile_record::FILE_NAME)];
        match &self.save {
            Located::Configured(path) | Located::Detected { path, .. } => files.push(path.clone()),
            Located::Missing(path) => files.extend(path.clone()),
        }
        files
    }
}

/// The players whose edits the next compile would write over, in the order of their exports, then
/// of their slots. Creates nothing.
fn find(ctx: &ToolContext, compared: &Compared) -> anyhow::Result<Vec<PlayerEdits>> {
    let save = match &compared.save {
        Located::Configured(path) | Located::Detected { path, .. } => path,
        Located::Missing(_) => return Ok(Vec::new()),
    };
    let record = &compared.output_folder;
    let teams = compile_record::teams_of(record, save, compared.version)
        .with_context(|| format!("{} in {}", compile_record::FILE_NAME, record.display()))?;
    if teams.is_empty() {
        return Ok(Vec::new());
    }
    let edited = edited_players(&teams, save, compared.version)?;
    let exports_root = cli::exports_root(None, &ctx.common(), &ctx.paths().exe_dir);
    // The preflight would create a missing default folder.
    if edited.is_empty() || !exports_root.is_dir() {
        return Ok(Vec::new());
    }
    let inputs = cli::check_inputs(ctx)?;
    let mut exports = read_exports(&inputs, &edited)?;
    refuse_duplicate_teams(&mut exports);
    Ok(exports
        .iter()
        .flat_map(|checked| export_edits(&inputs, checked, &edited))
        .collect())
}

/// A player whose values in the save are not those the compiles left there.
struct Edited {
    recorded: PatchPlayer,
    save: PatchPlayer,
}

/// The players of `teams`, the record's, edited since in the save at `path`, by ID.
fn edited_players(
    teams: &[PatchTeam],
    path: &Path,
    version: PesVersion,
) -> anyhow::Result<BTreeMap<u32, Edited>> {
    let save = savefile::open(path, version)
        .map_err(|failure| anyhow!("{} {:?}", failure.code.as_str(), failure.context))?;
    let mut edited = BTreeMap::new();
    for team in teams {
        for (slot, recorded) in &team.players {
            let id = team.id * 100 + u32::from(*slot);
            let Some(player) = save.player(id) else {
                continue;
            };
            match PatchPlayer::from_player(player) {
                Ok(held) if held.differing_keys(recorded, version).is_empty() => {}
                Ok(held) => {
                    let recorded = recorded.clone();
                    let save = held;
                    edited.insert(id, Edited { recorded, save });
                }
                Err(error) => log::warn!("player {id} not compared with the record: {error}"),
            }
        }
    }
    Ok(edited)
}

/// The exports whose settings a search read, by path, for the test that tells which ones it leaves
/// alone.
#[cfg(test)]
pub(crate) static SETTINGS_READ: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// The exports of the teams that `edited` has a player of, read as far as their players' settings,
/// one after another so that one `.7z` at a time is held decompressed. The others are told by their
/// names and not opened.
fn read_exports(
    inputs: &RunInputs,
    edited: &BTreeMap<u32, Edited>,
) -> anyhow::Result<Vec<CheckedSource>> {
    let mut sources = reader::discover(&inputs.exports_root, &inputs.exports)?.sources;
    let referees = reader::holds_referees(&sources);
    let teams: BTreeSet<u32> = edited.keys().map(|player| player / 100).collect();
    sources.retain(|source| {
        source
            .team_name
            .as_ref()
            .and_then(|name| inputs.teams_list.id_of(name))
            .is_some_and(|id| teams.contains(&u32::from(id.get())))
    });
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let routed = run_pool(inputs)?.install(|| reader::route(sources));
    let installed = installed_paths(inputs, referees);
    let budget = run_budget(inputs);
    Ok(routed
        .into_iter()
        .filter_map(|routed| {
            #[cfg(test)]
            SETTINGS_READ
                .lock()
                .unwrap()
                .push(routed.source.path.clone());
            settings_check(inputs, &installed, routed, &budget)
        })
        .collect())
}

/// The players of `checked`, by slot, whose edits among `edited` the next compile would write over.
/// None for an export that a finding refused.
fn export_edits(
    inputs: &RunInputs,
    checked: &CheckedSource,
    edited: &BTreeMap<u32, Edited>,
) -> Vec<PlayerEdits> {
    let Some(resolved) = &checked.resolved else {
        return Vec::new();
    };
    let export = &resolved.export;
    let (ExportIdentity::Team { id: team, .. }, ValidatedRoster::Team(slots)) =
        (&resolved.identity, &export.roster)
    else {
        return Vec::new();
    };
    slots
        .iter()
        .filter_map(|(slot, index)| {
            let id = slot.player_id(*team);
            let edited = edited.get(&id)?;
            let player = &export.players[index.0];
            let next = next_entry(inputs, checked, export, player, &edited.recorded);
            let edits = overwritten(edited, &next, inputs.common.pes_version);
            (!edits.is_empty()).then(|| PlayerEdits {
                id,
                label: format!(
                    "{} {:02} - {}",
                    label_text(&checked.source),
                    slot.get(),
                    player.player_name
                ),
                edits,
            })
        })
        .collect()
}

/// What the next compile writes of a player of `player`, a folder of `checked`'s `export`; `None`
/// for a value it leaves as the save has it. `recorded`, what the last compile left of him, stands
/// in for what only the deep pass and planning know: the ID his own models take, and whether his
/// models show the kit, which decides his star rating.
fn next_entry(
    inputs: &RunInputs,
    checked: &CheckedSource,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    recorded: &PatchPlayer,
) -> PatchPlayer {
    let version = inputs.common.pes_version;
    let settings = checked.settings.get(&player.path);
    let refused = checked.settings_refused.contains(&player.path);

    let mut appearance = written_look(settings, refused, version);
    let recorded_star = recorded
        .appearance
        .as_ref()
        .and_then(|look| look.presentation.star);
    if recorded_star == Some(0)
        && can_lose_star_rating(player.fpc, player.base_copy, settings)
        && let Some(look) = &mut appearance
    {
        look.presentation.star = recorded_star;
    }

    let id = |table: ItemTable, recorded: Option<u16>| {
        let engine = version.engine();
        match id_source(export, player, settings, table, engine, inputs.hide_ids) {
            IdSource::Models => recorded,
            // A refused settings file holds these back with his look.
            IdSource::Settings(_) | IdSource::Default(_) if refused => None,
            IdSource::Settings(id) => Some(u16::from(id)),
            // A base copy can get a plain pair in place of boots ID 0.
            IdSource::Default(_) if player.base_copy.is_some() => recorded,
            IdSource::Default(id) => u16::try_from(id).ok(),
            IdSource::Save => None,
        }
    };
    let write_names = export.root.write_names;
    // How many players share the folder only decides a finding, which a search doesn't give.
    let names = patch_names(settings, &player.player_name, 1, write_names, version);
    PatchPlayer {
        name: names.name,
        shirt_name: names.shirt_name,
        boots_id: id(ItemTable::Boots, recorded.boots_id),
        gloves_id: id(ItemTable::Gloves, recorded.gloves_id),
        base_copy_id: None,
        appearance,
    }
}

/// The edits of `edited` that `next`, what the next compile writes of him, has another value for.
fn overwritten(edited: &Edited, next: &PatchPlayer, version: PesVersion) -> Vec<Edit> {
    let changed_by_next = edited.save.differing_keys(next, version);
    edited
        .save
        .differing_keys(&edited.recorded, version)
        .into_iter()
        .filter(|key| changed_by_next.contains(key))
        .filter_map(|key| {
            Some(Edit {
                key,
                setting: setting_name(key),
                export: value_words(next, key, version)?,
                save: value_words(&edited.save, key, version)?,
            })
        })
        .collect()
}

/// The name of `key` in the table.
fn setting_name(key: PatchKey) -> String {
    match key {
        PatchKey::Name => "Name".to_owned(),
        PatchKey::ShirtName => "Shirt name".to_owned(),
        PatchKey::BootsId => SettingKey::BootsId.name_alone().into_owned(),
        PatchKey::GlovesId => SettingKey::GlovesId.name_alone().into_owned(),
        PatchKey::Appearance(key) => key.name_alone().into_owned(),
    }
}

/// The value that `player` has for `key`, as the Save editor's Appearance screen shows it, or as
/// `ingame_face.toml` writes it for the face and the hair, which that screen does not draw. `None`
/// when he has none.
fn value_words(player: &PatchPlayer, key: PatchKey, version: PesVersion) -> Option<String> {
    match key {
        PatchKey::Name => player.name.as_deref().map(display_name),
        PatchKey::ShirtName => player.shirt_name.as_deref().map(display_name),
        PatchKey::BootsId => player.boots_id.map(|id| id.to_string()),
        PatchKey::GlovesId => player.gloves_id.map(|id| id.to_string()),
        PatchKey::Appearance(key) => {
            let look = PlayerSettings {
                appearance: player.appearance.clone()?,
                ..PlayerSettings::default()
            };
            let stored = look.get(key)?;
            Some(match key.screen_label() {
                Some(_) => key.value_words(version, u32::from(stored)),
                None => key.file_words(stored),
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;

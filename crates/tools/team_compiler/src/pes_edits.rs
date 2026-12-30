//! The players changed in PES since the last compile (`compile_record.toml` says what the compiles
//! left of them in the save): each value that the save holds now, the compiles did not leave there,
//! and the next compile would write over. [`EditSearch`] looks for them on a thread of its own.
//!
//! The search goes from cheap to dear and stops at the first step that leaves nothing: the record,
//! then the save, then the exports of the teams with an edited player. The next compile's values
//! come from an export's listing, its small metadata and its players' settings alone, so what only
//! a model tells is not known here: which folders the deep pass drops, and which players get
//! gloves out of a body model, where the last compile's ID stands in ([`next_id_source`]).
//!
//! An edit can be brought into the export when the next compile would then write the save's value,
//! which is asked of the steps that the compile itself takes (`no_boxes`). [`bring()`] writes the
//! edits that the member picked into the players' files.

mod bring;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aesthetics_export::{
    ExportIdentity, FileDescriptor, FpcDirective, PlayerFolder, PlayerIndex, PlayerSlot,
    ValidatedAestheticsExport, ValidatedRoster,
};
use anyhow::{Context, anyhow};
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use pes_savefile::interchange::aesthetics_patch::{PatchKey, PatchPlayer, PatchTeam};
use pes_savefile::model::names::display_name;
use pes_savefile::settings_toml::{
    AppearanceSettings, NameSetting, PlayerSettings, SettingKey, SettingsError,
};
use pes_version::{Engine, PesVersion};
use pipeline::{FolderChange, FolderWatch};
use studio_core::ToolContext;

use crate::check::installed_paths;
use crate::check::live::rows::label_text;
use crate::cli::{self, RunInputs};
use crate::compile::locate_save;
use crate::fixes::path_on_disk;
use crate::output::compile_record;
use crate::output::savefile::{self, Located};
use crate::plan::item_rows::{IdSource, ItemTable, id_source};
use crate::plan::patch::{can_lose_star_rating, patch_names, written_look};
use crate::plan::roles::{ModelPackage, has_effective_part};
use crate::reader::{self, SourceKind};
use crate::validation::{
    CheckedSource, apply_directive, refuse_duplicate_teams, run_budget, run_pool, settings_check,
};

pub(crate) use bring::{Brought, bring};

/// A player with edits that the next compile would write over.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlayerEdits {
    /// His ID, his team's times 100 plus his slot (71405).
    pub(crate) id: u32,
    /// His export's label in the grid, his slot and his folder's player name: `/a/ 07 - Snuffy`.
    pub(crate) label: String,
    /// The key of his export's row in the grid.
    pub(crate) row: String,
    /// His folder's files; `None` in an archive, which nothing is written into.
    pub(crate) files: Option<PlayerFiles>,
    /// The other slots that wear his folder, edited or not.
    pub(crate) shared_with: Vec<u8>,
    /// His edits, at least one.
    pub(crate) edits: Vec<Edit>,
}

impl PlayerEdits {
    /// Whether the box of `edit`, one of his, starts ticked. It does not where bringing the edit
    /// would undo what the member did in the export, or change another player.
    pub(crate) fn starts_ticked(&self, edit: &Edit) -> bool {
        edit.value.is_ok() && !edit.changed_in_both && self.shared_with.is_empty()
    }
}

/// Where the settings files of a player's folder are on the disk, each there or not.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PlayerFiles {
    pub(crate) settings: PathBuf,
    pub(crate) ingame_face: PathBuf,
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
    /// The save's value for the export's file to take, or why the edit cannot be brought.
    pub(crate) value: Result<SavedValue, NoBox>,
    /// Whether the next compile's value is not the one that the last compile left either: the member
    /// changed the export too.
    pub(crate) changed_in_both: bool,
}

/// A value of the save, with the setting it is for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SavedValue {
    /// The name as stored, colour codes included.
    Name(String),
    ShirtName(String),
    /// A setting's stored value, a stock boots or gloves ID included.
    Setting(SettingKey, u8),
}

impl SavedValue {
    /// The value that `save` holds for `key`; `None` for an ID too big for any settings file.
    fn of(save: &PatchPlayer, key: PatchKey) -> Option<SavedValue> {
        let setting = |key, stored: Option<u8>| Some(SavedValue::Setting(key, stored?));
        let id = |id: Option<u16>| u8::try_from(id?).ok();
        match key {
            PatchKey::Name => save.name.clone().map(SavedValue::Name),
            PatchKey::ShirtName => save.shirt_name.clone().map(SavedValue::ShirtName),
            PatchKey::BootsId => setting(SettingKey::BootsId, id(save.boots_id)),
            PatchKey::GlovesId => setting(SettingKey::GlovesId, id(save.gloves_id)),
            PatchKey::Appearance(key) => setting(key, stored(save.appearance.as_ref()?, key)),
        }
    }

    /// Sets the value in `settings`. `Err` when no settings file can hold it.
    fn put(&self, settings: &mut PlayerSettings) -> Result<(), SettingsError> {
        match self {
            SavedValue::Name(name) => settings.name = Some(NameSetting::Explicit(name.clone())),
            SavedValue::ShirtName(name) => settings.shirt_name = Some(name.clone()),
            SavedValue::Setting(key, stored) => return settings.set(*key, *stored),
        }
        Ok(())
    }
}

/// Why an edit cannot be brought into the export, so that its row has no box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoBox {
    /// The export is an archive, and nothing else keeps the edit from being brought. The player's
    /// line says it.
    Archive,
    /// One of the folder's settings files was refused.
    RefusedFile,
    /// The setting's file is `ingame_face.toml`, and the folder has none. It is never created: it
    /// would put the game's own head on the player, or have his folder refused beside a face model.
    NoIngameFace,
    /// The ID is the one of the player's own models, or of a shared folder he links.
    Models,
    /// The ID is past the game's stock ones, the only ones that a settings file takes.
    NotStock,
    /// The folder's marker decides the value.
    Marker(FpcDirective),
    /// The target version, or the file, does not take the value.
    OutOfRange,
}

impl NoBox {
    /// The words at the end of the edit's row; `None` where the player's line says it.
    pub(crate) fn words(self) -> Option<&'static str> {
        Some(match self {
            NoBox::Archive => return None,
            NoBox::RefusedFile => "error in his settings file",
            NoBox::NoIngameFace => "no ingame_face.toml",
            NoBox::Models => "set by his models",
            NoBox::NotStock => "not a stock ID",
            NoBox::Marker(FpcDirective::On) => "set by his fpc_on",
            NoBox::Marker(FpcDirective::Off) => "set by his fpc_off",
            NoBox::OutOfRange => "outside the game's range",
        })
    }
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

    /// Whether a search is in flight, or its result not taken yet.
    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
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

    /// A search in flight, and what ends it with the players it found. Dropped without a call, the
    /// search ends as one that crashed.
    pub(crate) fn in_flight() -> (EditSearch, impl FnOnce(Vec<PlayerEdits>)) {
        let (sender, found) = bounded(1);
        let search = EditSearch {
            running: Some(Running {
                found,
                let_go: false,
            }),
            ..EditSearch::new(|_, _| None)
        };
        let end = move |players| {
            let watches = Vec::new();
            let found = Found { players, watches };
            sender.send(found).expect("the search waits for its end");
        };
        (search, end)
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
            let edits = overwritten(inputs, checked, export, player, edited);
            (!edits.is_empty()).then(|| PlayerEdits {
                id,
                label: format!(
                    "{} {:02} - {}",
                    label_text(&checked.source),
                    slot.get(),
                    player.player_name
                ),
                row: checked.source.file_name.clone(),
                files: player_files(checked, player),
                shared_with: others_of(slots, *slot, *index),
                edits,
            })
        })
        .collect()
}

/// The slots besides `slot` that `slots` gives the folder at `index` to.
fn others_of(
    slots: &BTreeMap<PlayerSlot, PlayerIndex>,
    slot: PlayerSlot,
    index: PlayerIndex,
) -> Vec<u8> {
    slots
        .iter()
        .filter(|(other, folder)| **other != slot && **folder == index)
        .map(|(other, _)| other.get())
        .collect()
}

/// Whether `checked`'s export is an archive.
fn is_archive(checked: &CheckedSource) -> bool {
    match checked.source.kind {
        SourceKind::Folder => false,
        SourceKind::Zip | SourceKind::SevenZ => true,
    }
}

/// The settings files of `player`, a folder of `checked`'s export; `None` in an archive. A file
/// that is there keeps the case its name is written in.
fn player_files(checked: &CheckedSource, player: &PlayerFolder) -> Option<PlayerFiles> {
    if is_archive(checked) {
        return None;
    }
    let folder = path_on_disk(&checked.messages, &player.path);
    let folder = checked.source.path.join(folder);
    let file = |there: &Option<FileDescriptor>, name: &str| {
        folder.join(there.as_ref().map_or(name, |file| file.path.name()))
    };
    Some(PlayerFiles {
        settings: file(&player.settings, "settings.toml"),
        ingame_face: file(&player.ingame_face, "ingame_face.toml"),
    })
}

/// What the next compile writes of a player of `player`, a folder of `checked`'s `export`, with
/// `settings`; `None` for a value it leaves as the save has it. `recorded`, what the last compile
/// left of him, stands in for what only the deep pass and planning know: the ID his own models
/// take, and whether his models show the kit, which decides his star rating. A recorded rating of
/// 0 counts as decided by his models even when his file gave the 0, since the record holds the
/// value alone, and a rating wrongly offered would be written as 0 again.
fn next_entry(
    inputs: &RunInputs,
    checked: &CheckedSource,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    settings: Option<&PlayerSettings>,
    recorded: &PatchPlayer,
) -> PatchPlayer {
    let version = inputs.common.pes_version;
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

    let id = |table: ItemTable, recorded_id: Option<u16>| {
        let id = match next_id_source(inputs, export, player, settings, table, recorded) {
            IdSource::Models => recorded_id,
            // A refused settings file holds these back with his look.
            IdSource::Settings(_) | IdSource::Default(_) if refused => None,
            IdSource::Settings(id) => Some(u16::from(id)),
            IdSource::Default(id) => u16::try_from(id).ok(),
            IdSource::Save => None,
        };
        let bare_copy = table == ItemTable::Boots && id == Some(0) && player.base_copy.is_some();
        match version.engine() {
            // The write gives a base copy a plain pair in place of boots ID 0.
            Engine::PreFox if bare_copy => recorded_id,
            Engine::PreFox | Engine::Fox => id,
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

/// Where the next compile takes the ID of `player` for `table` from: [`id_source`], with one
/// exception. On Fox, a compile can split the hands of a player's face models off into gloves,
/// which no listing shows. So if he has such a model, a gloves ID past the stock ones that the last
/// compile left counts as made by his models. If he has none, the save only holds it from before.
fn next_id_source(
    inputs: &RunInputs,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    settings: Option<&PlayerSettings>,
    table: ItemTable,
    recorded: &PatchPlayer,
) -> IdSource {
    let engine = inputs.common.pes_version.engine();
    let can_split = match engine {
        Engine::Fox => {
            has_effective_part(export, player, ModelPackage::Face, engine, &BTreeSet::new())
        }
        // The hands stay in the face.
        Engine::PreFox => false,
    };
    let past_stock = |id| id > *fpc::HideIds::GLOVES.end();
    if table == ItemTable::Gloves && can_split && recorded.gloves_id.is_some_and(past_stock) {
        return IdSource::Models;
    }
    id_source(export, player, settings, table, engine, inputs.hide_ids)
}

/// The edits of `edited`, a player of `player`, that the next compile has another value for.
fn overwritten(
    inputs: &RunInputs,
    checked: &CheckedSource,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    edited: &Edited,
) -> Vec<Edit> {
    let version = inputs.common.pes_version;
    let settings = checked.settings.get(&player.path);
    let Edited { recorded, save } = edited;
    let next = next_entry(inputs, checked, export, player, settings, recorded);
    let changed_by_next = save.differing_keys(&next, version);
    let changed_in_export = next.differing_keys(recorded, version);
    let mut keys = save.differing_keys(recorded, version);
    keys.retain(|key| changed_by_next.contains(key));
    let no_boxes = no_boxes(inputs, checked, export, player, edited, &keys);
    keys.into_iter()
        .zip(no_boxes)
        .filter_map(|(key, no_box)| {
            let export = value_words(&next, key, version)?;
            let mut words = value_words(save, key, version)?;
            if matches!(key, PatchKey::Name | PatchKey::ShirtName) && words == export {
                // Names are shown without their colour codes, so those are all that differ.
                words.push_str(" (other colors)");
            }
            Some(Edit {
                key,
                setting: setting_name(key),
                export,
                save: words,
                value: match no_box {
                    Some(no_box) => Err(no_box),
                    None => Ok(SavedValue::of(save, key)?),
                },
                changed_in_both: changed_in_export.contains(&key),
            })
        })
        .collect()
}

/// For each of `keys`, edits of `edited`, why it cannot be brought into the files of his folder
/// `player`, or `None` when the next compile would then write the save's value.
fn no_boxes(
    inputs: &RunInputs,
    checked: &CheckedSource,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    edited: &Edited,
    keys: &[PatchKey],
) -> Vec<Option<NoBox>> {
    let version = inputs.common.pes_version;
    let not_kept = |player: &PlayerFolder| {
        entry_once_brought(inputs, checked, export, player, edited, keys)
            .differing_keys(&edited.save, version)
    };
    let changed_again = not_kept(player);
    // A value that is kept once the marker is out of the way is the marker's to decide.
    let changed_without_marker = not_kept(&PlayerFolder {
        fpc: None,
        ..player.clone()
    });
    let from_models = |table| {
        let settings = checked.settings.get(&player.path);
        next_id_source(inputs, export, player, settings, table, &edited.recorded)
            == IdSource::Models
    };
    let refused = checked.settings_refused.contains(&player.path);
    keys.iter()
        .map(|key| {
            let no_face_file = player.ingame_face.is_none();
            let no_box = match key {
                _ if refused => Some(NoBox::RefusedFile),
                PatchKey::Appearance(key) if key.is_ingame_face() && no_face_file => {
                    Some(NoBox::NoIngameFace)
                }
                PatchKey::BootsId if from_models(ItemTable::Boots) => Some(NoBox::Models),
                PatchKey::GlovesId if from_models(ItemTable::Gloves) => Some(NoBox::Models),
                _ if !changed_again.contains(key) => None,
                PatchKey::BootsId | PatchKey::GlovesId => Some(NoBox::NotStock),
                PatchKey::Name | PatchKey::ShirtName | PatchKey::Appearance(_) => {
                    let marker = player.fpc.filter(|_| !changed_without_marker.contains(key));
                    Some(marker.map_or(NoBox::OutOfRange, NoBox::Marker))
                }
            };
            // Told last: unpacking the archive helps only where nothing else is in the way.
            no_box.or_else(|| is_archive(checked).then_some(NoBox::Archive))
        })
        .collect()
}

/// What the next compile writes of `edited`, a player of `player`, once the folder's files hold the
/// save's value for each of `keys`: those values take the steps that a compile takes a file's
/// through. One that no file can hold is left out.
fn entry_once_brought(
    inputs: &RunInputs,
    checked: &CheckedSource,
    export: &ValidatedAestheticsExport,
    player: &PlayerFolder,
    edited: &Edited,
    keys: &[PatchKey],
) -> PatchPlayer {
    let settings = checked.settings.get(&player.path);
    let mut settings = settings.cloned().unwrap_or_default();
    for value in keys
        .iter()
        .filter_map(|key| SavedValue::of(&edited.save, *key))
    {
        if let Err(error) = value.put(&mut settings) {
            log::debug!("{}: cannot be brought: {error}", player.path);
        }
    }
    settings.narrow_to(inputs.common.pes_version);
    if let Some(directive) = player.fpc {
        apply_directive(directive, &mut settings, inputs.hide_ids);
    }
    let recorded = &edited.recorded;
    next_entry(inputs, checked, export, player, Some(&settings), recorded)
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
            let stored = stored(player.appearance.as_ref()?, key)?;
            Some(match key.screen_label() {
                Some(_) => key.value_words(version, u32::from(stored)),
                None => key.file_words(stored),
            })
        }
    }
}

/// The stored value that `look` holds for `key`.
fn stored(look: &AppearanceSettings, key: SettingKey) -> Option<u8> {
    let settings = PlayerSettings {
        appearance: look.clone(),
        ..PlayerSettings::default()
    };
    settings.get(key)
}

#[cfg(test)]
pub(crate) mod tests;

//! The canonical-order CPK writer (`spec/team_compiler/pipeline.md` "5. Writer"): the `overrides/`
//! files first, then task batches in manifest order whatever order they arrive in, a model
//! folder's group decided as one once its last batch is in, then the bins. In multi-CPK
//! mode the batches' entries go to the teams parts instead, a team at a time (`parts`). In a
//! normal run holding a refs export that is not disabled, that export's entries go to the refs
//! CPK instead, followed by the referee template tree (`Referees`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use aesthetics_export::ExportCoverage;
use anyhow::{Context, ensure};
use kit_config::{KitConfig, KitSlot};
use pes_version::{Engine, PesVersion};
use studio_core::{Disposition, Message, Scope};

use crate::bins::kit_configs::{is_of_dropped_kit, kit_configs, loose_kit_configs};
use crate::bins::shared_ids::SharedIds;
use crate::bins::{KitColorEntry, Rgb, WorkingBins, uni_color_kit_number};
use crate::messages::{Code, tool_message};
use crate::output::parts::TeamsParts;
use crate::output::sink::OutputSink;
use crate::paths::{self, REFEREE_MARKER_COLLAR};
use crate::plan::TeamKits;
use crate::plan::patch::{self as plan_patch, PlannedPatchTeam};
use crate::processing::TaskBatch;
use crate::templates::Templates;
use crate::written_menus::WrittenMenus;

/// The manifest's per-team writes beside the tasks' own: the `TeamColor.bin` colors, the
/// `UniColor.bin`/`UniformParameter.bin` kits and the shared-IDs records.
#[derive(Clone, Copy)]
pub(crate) struct BinsEdits<'a> {
    /// Each planned team's colors for its `TeamColor.bin` record.
    pub(crate) team_colors: &'a [(u16, Vec<Rgb>)],
    /// Each planned team export's kits, for its `UniColor.bin` record and
    /// `UniformParameter.bin` configs.
    pub(crate) team_kits: &'a [TeamKits],
    /// Each planned team export's shared-IDs record to write, whatever its folders' tasks'
    /// outcomes.
    pub(crate) shared_ids: &'a [(u16, SharedIds)],
    /// The run's planned patch teams, which `finish_team` settles against the committed
    /// batches: a patch that still holds an entry then is the run's work as an override
    /// is, so a run that committed nothing still writes a CPK to publish it; a patch
    /// that settles to nothing forces none.
    pub(crate) patch_teams: &'a [PlannedPatchTeam],
}

impl BinsEdits<'static> {
    /// The empty edits: no team compiled anything.
    #[cfg(test)]
    pub(crate) fn empty() -> BinsEdits<'static> {
        BinsEdits {
            team_colors: &[],
            team_kits: &[],
            shared_ids: &[],
            patch_teams: &[],
        }
    }
}

/// The entries a run's outputs have taken, and their bytes: what each occupies in its CPK, or
/// as its loose file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct OutputCounts {
    pub(crate) files: usize,
    pub(crate) bytes: u64,
}

impl OutputCounts {
    /// Counts one more entry, holding `bytes`.
    pub(crate) fn count(&mut self, bytes: &[u8]) {
        self.files += 1;
        self.bytes += bytes.len() as u64;
    }
}

/// One CPK's entries being written into `sink`, a CPK file or a folder of loose files. The
/// overrides go in with the first committed entry, or at the end when only they go in, so a
/// run that commits nothing and has no override adds nothing to the sink, which then creates
/// no file and no folder.
pub(crate) struct CpkOutput {
    /// Where the entries are written.
    sink: OutputSink,
    /// Whether the overrides are in the sink: they are its first entries.
    started: bool,
    /// The `overrides/` files, by CPK path: the first entries of the CPK, and the paths no task
    /// or bin may take.
    overrides: BTreeMap<String, PathBuf>,
    /// The manifest position of the next batch to commit.
    next: usize,
    /// Batches that arrived before an earlier one, or a model folder's held for the last of
    /// its group, by manifest position.
    pending: BTreeMap<usize, TaskBatch>,
    /// The committed kits' and, on PES 18-21, the referee template tree's kit configs'
    /// `UniformParameter.bin` entries.
    uniform_parameters: Vec<(String, Vec<u8>)>,
    /// The committed kits' `UniColor.bin` entries, each with its team ID, in commit order.
    kit_colors: Vec<(u16, KitColorEntry)>,
    /// The committed `Midcup` kits that emitted no config, each with its team ID and slot:
    /// `kit_configs` edits each slot's installed config in place, or writes the template
    /// where none is installed.
    configless_kits: Vec<(u16, KitSlot)>,
    /// The loose kit config paths the committed tasks' entries took, in the sink or a teams
    /// part: `finish_team` carries no config of the bins CPK to one of them.
    kit_config_paths: BTreeSet<String>,
    /// The manifest positions of the batches committed, which the patch is settled against
    /// (`plan_patch::settle`).
    committed: BTreeSet<usize>,
    /// What goes before each bin's game path in the sink: empty, or test mode's `_bins/`.
    bins_prefix: String,
    /// Multi-CPK mode's teams parts, which take the batches' entries, the sink then being the
    /// bins CPK; `None` when every entry goes into the sink.
    parts: Option<TeamsParts>,
    /// The refs export's tasks, whose entries go to the refs CPK when there is one and are
    /// followed by the referee template tree; `None` when the run writes no tree (test mode,
    /// or a run without a refs export).
    referees: Option<Referees>,
    /// Where `finish_team` keeps the kits' menu icons and colors it writes.
    written_menus: Arc<WrittenMenus>,
    /// The entries written across the run's outputs, and their bytes: the sink's, the parts'
    /// and the refs CPK's, for the run's files-written counts.
    written: OutputCounts,
}

/// Which of a run's outputs `CpkOutput::finish` wrote: each is written only when something
/// went into it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Written {
    /// The team side: the sink (the single CPK, the bins CPK or the loose tree), with the teams
    /// parts and their placeholders when there are parts.
    pub(crate) team: bool,
    /// The refs CPK.
    pub(crate) refs: bool,
}

/// The refs export's tasks being written: into the refs CPK, which no entry of the team side
/// goes into, in a normal run; with the team side's entries in sideload mode. Whether an entry
/// of them went in decides whether the referee template tree is written after them.
pub(crate) struct Referees {
    /// The manifest positions of the refs export's tasks: one export's, so one range.
    tasks: Range<usize>,
    /// The refs CPK, created with its first entry; `None` when the refs export's entries go
    /// into the team side's sink with the others (sideload mode).
    cpk: Option<OutputSink>,
    /// Whether an entry of the tasks went in: a refs export that commits nothing writes no
    /// refs CPK and no tree, so the installed referees stay.
    committed: bool,
    /// The paths of the tasks' entries that went in, wherever they went: the tree's file at
    /// one of them is left out, the member's file laying over the template's.
    entry_paths: BTreeSet<String>,
    /// Whether the referees' marker went in: on PES 18-21 the referee kit configs of the tree
    /// are then written wearing its collar.
    marker: bool,
    /// The game path of the entry that is the marker for the run's engine
    /// (`paths::referee_marker`): the collar's model on Fox, the prop texture on pre-Fox. The
    /// entry that notes the marker.
    marker_path: String,
}

impl Referees {
    /// The tasks at the manifest positions `tasks`, compiled for a target of `engine`, their
    /// entries going into the refs CPK at `path`. Nothing is written yet.
    pub(crate) fn cpk(path: PathBuf, tasks: Range<usize>, engine: Engine) -> Referees {
        Referees {
            tasks,
            cpk: Some(OutputSink::cpk(path)),
            committed: false,
            entry_paths: BTreeSet::new(),
            marker: false,
            marker_path: paths::referee_marker(engine),
        }
    }

    /// The tasks at the manifest positions `tasks`, compiled for a target of `engine`, their
    /// entries going into the team side's sink with the others.
    pub(crate) fn in_sink(tasks: Range<usize>, engine: Engine) -> Referees {
        Referees {
            tasks,
            cpk: None,
            committed: false,
            entry_paths: BTreeSet::new(),
            marker: false,
            marker_path: paths::referee_marker(engine),
        }
    }

    /// Takes the entry `path` of the task at manifest position `index` when that task is the
    /// refs export's: noted as committed, its path noted (and as the marker, at the marker's
    /// path), and written as `bytes` into the refs CPK when there is one. Whether the refs CPK
    /// took it; an entry it did not take goes to the team side.
    fn add(&mut self, index: usize, path: &str, bytes: &[u8]) -> anyhow::Result<bool> {
        if !self.tasks.contains(&index) {
            return Ok(false);
        }
        self.committed = true;
        self.entry_paths.insert(path.to_owned());
        // The path alone tells: only the marker task writes the marker's path (on Fox with the
        // kits' textures in the same batch, and a batch commits whole or not at all).
        if path == self.marker_path {
            self.marker = true;
        }
        let Some(cpk) = &mut self.cpk else {
            return Ok(false);
        };
        cpk.add(path, bytes)?;
        Ok(true)
    }
}

/// The referee kit config at game path `path`, holding `bytes`, wearing the referees' marker:
/// its collar and winter collar set to the marker's collar and nothing else changed, encoded
/// for `version`. A config that does not decode is the error, naming its path.
fn wearing_marker(path: &str, bytes: &[u8], version: PesVersion) -> anyhow::Result<Vec<u8>> {
    let mut config =
        KitConfig::decode(bytes, version).with_context(|| format!("{path} is not a kit config"))?;
    config.shirt.collar = REFEREE_MARKER_COLLAR;
    config.shirt.winter_collar = REFEREE_MARKER_COLLAR;
    Ok(config.encode(version).to_vec())
}

impl CpkOutput {
    /// A CPK's entries to be written into `sink`, starting with `overrides` (CPK path, file on
    /// disk), each file read when it is added, the bins at their game paths after
    /// `bins_prefix`; the batches' entries go to `parts` instead when there are parts.
    /// Nothing is written yet.
    pub(crate) fn new(
        sink: OutputSink,
        overrides: BTreeMap<String, PathBuf>,
        bins_prefix: &str,
        parts: Option<TeamsParts>,
    ) -> CpkOutput {
        CpkOutput {
            sink,
            started: false,
            overrides,
            next: 0,
            pending: BTreeMap::new(),
            uniform_parameters: Vec::new(),
            kit_colors: Vec::new(),
            configless_kits: Vec::new(),
            kit_config_paths: BTreeSet::new(),
            committed: BTreeSet::new(),
            bins_prefix: bins_prefix.to_owned(),
            parts,
            referees: None,
            written_menus: Arc::default(),
            written: OutputCounts::default(),
        }
    }

    /// The entries written so far across the run's outputs, and their bytes.
    pub(crate) fn written(&self) -> OutputCounts {
        self.written
    }

    /// The same output, with the entries of `referees`' tasks going where it says, and the
    /// referee template tree after them when one went in.
    pub(crate) fn with_referees(self, referees: Referees) -> CpkOutput {
        CpkOutput {
            referees: Some(referees),
            ..self
        }
    }

    /// The same output, keeping the kits' menu icons and colors it writes in `written_menus`.
    pub(crate) fn with_written_menus(self, written_menus: Arc<WrittenMenus>) -> CpkOutput {
        CpkOutput {
            written_menus,
            ..self
        }
    }

    /// Takes `batch` and commits every batch that is now next in manifest order. Committing in
    /// manifest order, not arrival order, is what makes the CPK's layout the same on every run.
    /// A model folder's group (`TaskBatch::group`) is decided only once every batch of it is
    /// in: the earlier ones wait, their memory still charged, for the last. Returns the batches
    /// decided, in manifest order, as each one's manifest position, finish time and messages
    /// (a `duplicate_path` for each entry an override replaced among them), and whether the
    /// task's model folder was written — the group's decision,
    /// `false` for a batch in no group — so the caller reports findings in manifest order
    /// too; empty when `batch` waits for an earlier one. With parts, a team is placed once
    /// the batches decided hold its export's last task, whether that task committed or
    /// not; a team the parts cannot take is the error (`parts::Unplaced`).
    pub(crate) fn submit(&mut self, batch: TaskBatch) -> anyhow::Result<Vec<CommittedBatch>> {
        self.pending.insert(batch.index, batch);
        let mut committed = Vec::new();
        while let Some(next) = self.pending.get(&self.next) {
            let group = next.group.clone();
            let range = group
                .as_ref()
                .map_or(self.next..self.next + 1, |group| group.tasks.clone());
            if !range.clone().all(|index| self.pending.contains_key(&index)) {
                break;
            }
            let mut batches: Vec<TaskBatch> = range
                .clone()
                .map(|index| {
                    self.pending
                        .remove(&index)
                        .expect("every position was checked")
                })
                .collect();
            let mut folder_written = false;
            let result = match group {
                Some(group) => self
                    .commit_folder(&mut batches, group.ends_with_textures)
                    .map(|written| folder_written = written),
                None => batches.iter_mut().try_for_each(|batch| self.commit(batch)),
            };
            // After the decision, whatever it was: a failed last task ends its team too.
            let result = result.and_then(|()| match &mut self.parts {
                Some(parts) => parts.decided(range.clone()),
                None => Ok(()),
            });
            if let Err(error) = result {
                // The CPK is lost, so the batches waiting here go now: their permits may be
                // what the coordinator is waiting for, and it must reach the end of the run.
                self.pending.clear();
                return Err(error);
            }
            for batch in batches {
                committed.push((batch.index, batch.finished, batch.messages, folder_written));
            }
            self.next = range.end;
        }
        Ok(committed)
    }

    /// Decides a model folder's group, `batches` in manifest order, the last the folder's
    /// textures when `ends_with_textures`. When the textures failed nothing of the folder
    /// commits: a package in the CPK would point at textures that are not. Otherwise each
    /// package that succeeded commits, then the textures, if any, when at least one package
    /// did. A batch that failed has no entries; one that succeeded emits at least one, unless
    /// a texture link stood at every path a source supplied, the Common texture each link names
    /// serving the models that look for them — then the textures batch is legitimately empty and
    /// the folder's packages commit all the same. Returns whether the folder was written:
    /// `false` when the textures failed, and when no package wrote an entry.
    fn commit_folder(
        &mut self,
        batches: &mut [TaskBatch],
        ends_with_textures: bool,
    ) -> anyhow::Result<bool> {
        let (packages, textures) = if ends_with_textures {
            let (textures, packages) = batches
                .split_last_mut()
                .expect("a model folder's group holds two batches or more");
            if textures.entries.is_empty()
                && textures
                    .messages
                    .iter()
                    .any(|message| message.disposition != Disposition::Keep)
            {
                return Ok(false);
            }
            (packages, Some(textures))
        } else {
            (batches, None)
        };
        let mut written = false;
        for package in packages {
            written |= !package.entries.is_empty();
            self.commit(package)?;
        }
        if written && let Some(textures) = textures {
            self.commit(textures)?;
        }
        Ok(written)
    }

    /// Adds the referee template tree of `templates` and closes the refs CPK
    /// (`finish_referees`), then finishes the team side (`finish_team`). Returns which were
    /// written, the entries written across them and their bytes, the findings: the tree's,
    /// then the team side's, and the manifest positions of the batches committed, which the
    /// patch is settled against.
    pub(crate) fn finish(
        mut self,
        version: PesVersion,
        bins: WorkingBins,
        edits: BinsEdits<'_>,
        templates: &Templates,
    ) -> anyhow::Result<(Written, OutputCounts, Vec<Message>, BTreeSet<usize>)> {
        ensure!(
            self.pending.is_empty(),
            "the writer never received task {} of the manifest",
            self.next
        );
        let mut messages = Vec::new();
        let refs = match self.referees.take() {
            Some(referees) => self.finish_referees(referees, version, templates, &mut messages)?,
            None => false,
        };
        let (team, counts, team_messages, committed) = self.finish_team(version, bins, &edits)?;
        messages.extend(team_messages);
        Ok((Written { team, refs }, counts, messages, committed))
    }

    /// When an entry of the refs export went in, adds `version`'s engine's referee template
    /// tree of `templates` after it, each file at its game path unless an entry of the refs
    /// export went in at that path (left out with no finding: the member's file lays over the
    /// template's) or an override holds it (`overridden`,
    /// its `duplicate_path` going to `messages`): into the refs CPK, or without one into the
    /// team side's sink, which it then starts. When the referees' marker went in, on PES 18-21
    /// each referee kit config of the tree is written wearing its collar, encoded for
    /// `version` (`wearing_marker`); a config that does not decode is the error. On PES 18-21
    /// each kit config written is also staged as the `UniformParameter.bin` entry of its file
    /// name, with the bytes written. Closes the refs CPK, and returns whether it was written.
    fn finish_referees(
        &mut self,
        referees: Referees,
        version: PesVersion,
        templates: &Templates,
        messages: &mut Vec<Message>,
    ) -> anyhow::Result<bool> {
        let Referees {
            mut cpk,
            committed,
            entry_paths,
            marker,
            ..
        } = referees;
        // The pre-Fox marker is the prop's texture, no collar: the configs keep their own.
        let configs_wear_marker = marker
            && match version.engine() {
                Engine::Fox => true,
                Engine::PreFox => false,
            };
        if committed {
            for (path, bytes) in templates.referee_tree(version.engine()) {
                // Exact comparison, as the CPK's own duplicate check compares. A path a
                // task's entry already went in at, the marker's among them, holds the member's
                // file, and the sink refuses a duplicate path.
                if entry_paths.contains(path) {
                    continue;
                }
                if self.overridden(path, messages) {
                    continue;
                }
                let config_name = path.strip_prefix(paths::REFEREE_KIT_CONFIGS);
                let bytes = if configs_wear_marker && config_name.is_some() {
                    Cow::Owned(wearing_marker(path, bytes, version)?)
                } else {
                    Cow::Borrowed(bytes)
                };
                match &mut cpk {
                    Some(cpk) => cpk.add(path, &bytes)?,
                    None => {
                        self.start()?;
                        self.sink.add(path, &bytes)?;
                    }
                }
                self.written.count(&bytes);
                let Some(name) = config_name else {
                    continue;
                };
                match version.engine() {
                    // The game needs the loose file but reads a referee config's values from
                    // its `UniformParameter.bin` entry, as it does for a team's kit configs.
                    Engine::Fox => self
                        .uniform_parameters
                        .push((name.to_owned(), bytes.into_owned())),
                    Engine::PreFox => {}
                }
            }
        }
        match cpk {
            Some(cpk) => {
                cpk.finish()?;
                Ok(committed)
            }
            None => Ok(false),
        }
    }

    /// Writes the bins and closes the CPK, when a team's batch committed something, there is
    /// an override, the referee configs changed the bins on PES 18-21, team colors, a kit's
    /// colors or any configless slot committed, or the patch holds an entry once it
    /// is settled (else no file exists, no bin is built and nothing is reported):
    /// `UniformParameter.bin`, built on `bins`' by `kit_configs` from `team_kits` and the
    /// committed kit configs, when that changed it, and the loose kit configs `kit_configs`
    /// generates for the configless kits whether it changed or not; on PES 15-17, which have
    /// no such bin (a
    /// committed kit config there is an error), the installed loose kit configs that
    /// `loose_kit_configs` edits for `team_kits`, each at its loose path; then each loose kit
    /// config the bins CPK itself held (`WorkingBins::carried_kit_configs`, multi-CPK mode
    /// alone), at its loose path, except one at a path the run wrote a file at, a committed
    /// kit task's or the kit-config step's, and one of a kit its team's `Full` export dropped
    /// (`is_of_dropped_kit`); then
    /// `TeamColor.bin`,
    /// built on `bins`' with every record's header set from its position and each of
    /// `team_colors` (team id, colors) set in its team's record; then `UniColor.bin`, built on
    /// `bins`' the same way, each `Full` export's team of `team_kits` keeping only its kit
    /// tasks' kits in its record, then each committed kit's entry merged into its team's record
    /// in commit order, and what the records of `team_kits` then hold kept in `written_menus`;
    /// then each planned shared-IDs record, the planned assignment whatever
    /// the folders' tasks' outcomes, then each record the bins CPK held for a team with none
    /// planned (`WorkingBins::shared_ids`); with parts, the teams parts are finished after
    /// the sink, the slots left over written as the placeholder (no part and no placeholder
    /// when no file is written). Returns whether a CPK was written, the entries written
    /// across the run's outputs so far and their bytes (`self.written`: the sink's, the
    /// parts' and the refs CPK's), the findings to report: `kit_configs`'
    /// (or `loose_kit_configs`') FPC findings, one `bin_header_repaired` per working bin that
    /// had a header wrong, naming the teams, and a `duplicate_path` for each bin an override
    /// replaced; and the manifest positions of the batches committed.
    fn finish_team(
        mut self,
        version: PesVersion,
        bins: WorkingBins,
        edits: &BinsEdits<'_>,
    ) -> anyhow::Result<(bool, OutputCounts, Vec<Message>, BTreeSet<usize>)> {
        let BinsEdits {
            team_colors,
            team_kits,
            shared_ids,
            patch_teams,
        } = *edits;
        // A run in which no team committed anything writes no file, so it adds no bin either,
        // unless the overrides go into the CPK: they are written whatever the exports bring;
        // or the referee configs changed the bins on PES 18-21: their entries need the bin;
        // or the patch still holds an entry once it is settled against the
        // committed batches: the patch is the run's work as an override is, a settings-only
        // export's compile otherwise losing it with no error; or the
        // team colors, a kit's committed `UniColor.bin` entry or any configless slot
        // committed: the bins are then the run's whole work.
        if !self.started
            && self.overrides.is_empty()
            && self.uniform_parameters.is_empty()
            && self.kit_colors.is_empty()
            && self.configless_kits.is_empty()
            && team_colors.is_empty()
            && !plan_patch::settles_to_anything(patch_teams, &self.committed)
        {
            return Ok((
                false,
                self.written,
                Vec::new(),
                std::mem::take(&mut self.committed),
            ));
        }
        self.start()?;
        let WorkingBins {
            team_color,
            uni_color,
            uniform_parameter,
            loose_kit_configs: installed_kit_configs,
            shared_ids: mut carried_ids,
            carried_kit_configs,
        } = bins;
        let mut messages = Vec::new();
        // The bins hold what every committed kit contributed, so they are built only once
        // every batch is in, and go last.
        let committed_configs = std::mem::take(&mut self.uniform_parameters);
        // The loose kit config paths the committed tasks' entries took, then the
        // kit-config step's, which a carried config does not repeat.
        let mut written_configs = std::mem::take(&mut self.kit_config_paths);
        match uniform_parameter {
            Some(mut bin) => {
                // Before `UniColor.bin` is edited below: the kits an absent slot is patched
                // for are those the team's working record holds.
                let (changed, generated, findings) = kit_configs(
                    &mut bin,
                    &uni_color,
                    team_kits,
                    committed_configs,
                    &self.configless_kits,
                    version,
                )?;
                messages.extend(findings);
                if changed {
                    self.add_bin(paths::UNIFORM_PARAMETER, &bin.write(), &mut messages)?;
                }
                // The template a `Midcup` kit without `config.toml` gets where nothing
                // is installed goes out as a kit task's own does: the loose file too.
                for (path, config) in generated {
                    written_configs.insert(path.clone());
                    self.add_bin(&path, &config, &mut messages)?;
                }
            }
            None => {
                // A committed kit's loose config is its task's entry on PES 15-17.
                ensure!(
                    committed_configs.is_empty(),
                    "{version} has no UniformParameter.bin"
                );
                // As above, before `UniColor.bin` is edited. An absent slot has no kit task,
                // so no committed entry shares its path.
                let (configs, findings) = loose_kit_configs(
                    &installed_kit_configs,
                    &uni_color,
                    team_kits,
                    &self.configless_kits,
                    version,
                )?;
                messages.extend(findings);
                for (path, config) in configs {
                    written_configs.insert(path.clone());
                    self.add_bin(&path, &config, &mut messages)?;
                }
            }
        }
        // Each loose kit config the bins CPK itself held, carried into its replacement,
        // except where the run wrote a file at the same path (a committed kit task's or
        // the kit-config step's), and except a dropped kit's, which the run takes out of the
        // bins too.
        for ((team_id, name), bytes) in carried_kit_configs {
            let path = paths::kit_config(team_id, &name);
            let dropped = team_kits
                .iter()
                .any(|team| team.team_id == team_id && is_of_dropped_kit(team, &name));
            if !dropped && !written_configs.contains(&path) {
                self.add_bin(&path, &bytes, &mut messages)?;
            }
        }
        let mut bin = team_color;
        messages.extend(header_repaired("TeamColor.bin", &bin.repair_headers()));
        for (team_id, colors) in team_colors {
            bin.set_colors(*team_id, colors)?;
        }
        self.add_bin(paths::TEAM_COLOR, &bin.into_bytes(), &mut messages)?;
        let mut bin = uni_color;
        messages.extend(header_repaired("UniColor.bin", &bin.repair_headers()));
        // Before the merge: a failed kit's number is among a `Full` team's, so its entry stays
        // as it was, and every committed entry then replaces or joins what is kept.
        for team in team_kits {
            match team.coverage {
                ExportCoverage::Full => {
                    let numbers: Vec<u8> = team
                        .slots
                        .iter()
                        .map(|slot| uni_color_kit_number(*slot))
                        .collect();
                    bin.keep_kits(team.team_id, &numbers)?;
                }
                ExportCoverage::Midcup => {}
            }
        }
        for (team_id, entry) in std::mem::take(&mut self.kit_colors) {
            bin.set_kit(team_id, &entry)?;
        }
        for team in team_kits {
            match bin.menus(team.team_id) {
                Ok(menus) => self.written_menus.keep(team.export_id, menus),
                // The bin can lack the team, which is no reason to fail the compile: the window's
                // cells go without.
                Err(error) => log::debug!("team {}'s menu colors: {error:#}", team.team_id),
            }
        }
        self.add_bin(paths::UNI_COLOR, &bin.into_bytes(), &mut messages)?;
        // Each planned shared-IDs record, the planned assignment whatever the folders'
        // tasks' outcomes, then each record the bins CPK held for a team with none planned,
        // beside the bins.
        for (team_id, record) in shared_ids {
            carried_ids.remove(team_id);
            self.add_bin(&paths::shared_ids(*team_id), &record.write(), &mut messages)?;
        }
        for (team_id, record) in carried_ids {
            self.add_bin(&paths::shared_ids(team_id), &record.write(), &mut messages)?;
        }
        self.sink.finish()?;
        if let Some(parts) = self.parts {
            let placeholders = parts.finish()?;
            self.written.files += placeholders.files;
            self.written.bytes += placeholders.bytes;
        }
        Ok((
            true,
            self.written,
            messages,
            std::mem::take(&mut self.committed),
        ))
    }

    /// A failed task contributes nothing: no entry, no kit config or kit colors to the bins.
    /// A task with an entry an override replaced still contributes the
    /// rest, its kit config and kit colors included, and the `duplicate_path` joins its
    /// messages. With parts, the entries are held for the task's team instead of written. A
    /// task of the refs export writes into the refs CPK when there is one, and then does not
    /// start the team side. A `Midcup` kit may commit with no file at all: one resending only
    /// its colors holds only a `UniColor.bin` entry.
    fn commit(&mut self, batch: &mut TaskBatch) -> anyhow::Result<()> {
        if let Some(kit) = batch.configless_kit.take() {
            self.configless_kits.push(kit);
        }
        if batch.entries.is_empty() && batch.uniparam.is_none() && batch.uni_color.is_none() {
            return Ok(());
        }
        for (path, bytes) in std::mem::take(&mut batch.entries) {
            if self.overridden(&path, &mut batch.messages) {
                continue;
            }
            let in_refs_cpk = match &mut self.referees {
                Some(referees) => referees.add(batch.index, &path, &bytes)?,
                None => false,
            };
            if in_refs_cpk {
                self.written.count(&bytes);
                continue;
            }
            self.start()?;
            if path.starts_with(paths::TEAM_KIT_CONFIGS) {
                self.kit_config_paths.insert(path.clone());
            }
            self.written.count(&bytes);
            match &mut self.parts {
                Some(parts) => parts.hold(path, bytes),
                None => self.sink.add(&path, &bytes)?,
            }
        }
        self.uniform_parameters.extend(batch.uniparam.take());
        self.kit_colors.extend(batch.uni_color.take());
        self.committed.insert(batch.index);
        // The task's bytes are in the CPK, or held for its team, and the batch holds none, so
        // its permit and its output's charge go now. The release is explicit: a grouped batch
        // can stay in `submit`'s vector after its own commit, so waiting on its destruction
        // would hold them longer. A held team's bytes are thus outside the budget: its next
        // task cannot start until its charge fits, so a team whose charges exceed the budget
        // would otherwise wait forever on its own held batches.
        batch.permit = None;
        batch.output = None;
        Ok(())
    }

    /// Adds `bytes` at `path` to the sink, after the overrides when this is its first entry,
    /// unless an override holds `path` (`overridden`).
    fn add(&mut self, path: &str, bytes: &[u8], messages: &mut Vec<Message>) -> anyhow::Result<()> {
        if self.overridden(path, messages) {
            return Ok(());
        }
        self.start()?;
        self.sink.add(path, bytes)?;
        self.written.count(bytes);
        Ok(())
    }

    /// Whether an override holds `path`, so that an entry there does not go into the output,
    /// the override having won: a `duplicate_path` naming the path then goes to `messages`.
    /// Paths compare exactly, as the CPK's own duplicate check does.
    fn overridden(&self, path: &str, messages: &mut Vec<Message>) -> bool {
        if !self.overrides.contains_key(path) {
            return false;
        }
        messages.push(tool_message(
            Code::DuplicatePath,
            Scope::Run,
            Disposition::Keep,
            vec![("path", path.to_owned())],
        ));
        true
    }

    /// Adds the bin `bytes` at its game path `path`, after the bins prefix, as `add` adds an
    /// entry.
    fn add_bin(
        &mut self,
        path: &str,
        bytes: &[u8],
        messages: &mut Vec<Message>,
    ) -> anyhow::Result<()> {
        let path = format!("{}{path}", self.bins_prefix);
        self.add(&path, bytes, messages)
    }

    /// Adds the overrides, in path order, so they are the sink's first entries; nothing once
    /// they are in. Each override is read as it is added: a handful of files, never charged to
    /// the memory budget. One that cannot be read fails the output, naming it: a file the
    /// operator put there on purpose is not skipped.
    fn start(&mut self) -> anyhow::Result<()> {
        if self.started {
            return Ok(());
        }
        for (path, file) in &self.overrides {
            let bytes = fs::read(file)
                .with_context(|| format!("cannot read the override {}", file.display()))?;
            self.sink.add(path, &bytes)?;
            self.written.count(&bytes);
        }
        self.started = true;
        Ok(())
    }
}

/// A batch `CpkOutput::submit` decided: its manifest position, finish time and
/// messages, and whether its task's model folder was written.
pub(crate) type CommittedBatch = (usize, Instant, Vec<Message>, bool);

/// The `bin_header_repaired` finding for the working bin `bin` whose headers were wrong for
/// the `repaired` teams; none when every header was sound.
fn header_repaired(bin: &str, repaired: &[u16]) -> Option<Message> {
    if repaired.is_empty() {
        return None;
    }
    let teams: Vec<String> = repaired.iter().map(u16::to_string).collect();
    Some(tool_message(
        Code::BinHeaderRepaired,
        Scope::Run,
        Disposition::Keep,
        vec![("bin", bin.to_owned()), ("teams", teams.join(", "))],
    ))
}

#[cfg(test)]
mod tests;

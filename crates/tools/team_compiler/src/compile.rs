//! The `compile` command (`spec/team_compiler/pipeline.md` "Run driver shapes"). For a run
//! that deploys, it first checks that it can install into the game. Then it runs the
//! validation `check` runs (the structure pass and the deep pass) and run planning. Each task's
//! files are read in manifest order and the task processed on the worker pool, and the writer
//! thread commits the batches in manifest order.
//!
//! At the end the CPK is installed into the game's `download/` or promoted from staging to the
//! output folder: in multi-CPK mode, the bins CPK and the teams parts; with a refs export that
//! is not disabled, the refs CPK too; in test and sideload mode, the loose tree promoted to
//! its place. The staging is discarded instead when writing or promoting it fails, when a
//! team does not fit the teams parts, or when an export's file changes while it is read, or
//! when the run is cancelled, so the previous CPK stays as it was.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use aesthetics_export::ExportIdentity;
use anyhow::Context;
use crossbeam_channel::{Receiver, Sender, unbounded};
use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchTeam};
use pes_version::PesVersion;
use pipeline::{Cancelled, CpkStem, MemoryBudget, Permit};
use studio_core::{
    Disposition, ExportId, FolderStatus, Message, RunningPes, Scope, Severity, ToolContext,
};
use vtree::ScopePath;

use crate::bins::WorkingBins;
use crate::bins::installed::{self, InstalledPaths};
use crate::cancel::RunCancel;
use crate::cli::{self, RunInputs};
use crate::events::{RunEvents, Stage, TaskReports, task_outcome};
use crate::made_sizes::MadeSizes;
use crate::messages::{Code, size_text, tool_message};
use crate::output::deploy::{self, DeployFailure, Download, Installed, Staging};
use crate::output::parts::{self, TeamsParts, Unplaced};
use crate::output::patch;
use crate::output::savefile::{self, EditMode};
use crate::output::sink::OutputSink;
use crate::output::teamnotes;
use crate::output::writer::{BinsEdits, CpkOutput, OutputCounts, Referees};
use crate::paths::REFEREE_TEAM_ID;
use crate::plan::{
    BuildManifest, BuildTask, ExportToPlan, overrides, patch as plan_patch, plan_run,
};
use crate::processing::{
    CompileContext, EntryTarget, TEST_BINS_PREFIX, TaskBatch, TaskFailure, TaskFiles,
    failure_message, process_task,
};
use crate::reader::{self, ContentSource, ExportSource, SourceFailure, SourceKind, SourceRevision};
use crate::settings::SavefilePath;
use crate::templates::{self, Templates};
use crate::validation::{AfterCheck, run_budget, run_pool, validation_pass};
use crate::written_menus::WrittenMenus;

/// Where a compile puts what it writes, decided on the command line before the run starts.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum OutputMode {
    /// The CPKs of the run's `CpkLayout`, installed into the PES folder's `download/`, or
    /// promoted to the output folder when the run cannot install them (its finding says why)
    /// or `no_deploy` is set (the run says it installed nothing).
    Normal { no_deploy: bool },
    /// What the compiler made of each export, as loose files that replace the output folder's
    /// `test_output/`: one folder per export, the model packages unpacked, the bins under
    /// `_bins/`. Nothing is installed, and the overrides are not applied: an override is not
    /// an export's.
    Test,
    /// The CPK's entries as loose files that replace the contents of `pes_folder`'s `livecpk/`,
    /// which a sideloading runtime serves to the running game. `pes_folder` was checked to be a
    /// folder.
    Sideload { pes_folder: PathBuf },
}

impl OutputMode {
    /// Whether the run installs into the PES folder's `download/`: only a normal run without
    /// `--no-deploy` does, so a missing `DpFileList.bin` is an Error for it alone.
    fn deploys(&self) -> bool {
        match self {
            OutputMode::Normal { no_deploy } => !no_deploy,
            OutputMode::Test | OutputMode::Sideload { .. } => false,
        }
    }

    /// Whether the run applies the `overrides/` files: test mode shows the exports' own output
    /// alone.
    fn applies_overrides(&self) -> bool {
        match self {
            OutputMode::Normal { .. } | OutputMode::Sideload { .. } => true,
            OutputMode::Test => false,
        }
    }
}

/// How the savefile step treats the compile target's game running: the running-PES probe it
/// asks, and what the member says of the game's Edit mode.
pub(crate) struct RunningGame {
    pub(crate) probe: fn() -> Vec<RunningPes>,
    pub(crate) edit_mode: EditMode,
}

/// The two destinations a run's outputs go to, resolved on the command line: the output
/// folder, and the local save the `aesthetics_patch.toml` is applied to when the game loads the
/// run's output. It also says how the savefile step treats the compile target's game running,
/// and carries the window's Cancel.
pub(crate) struct RunPaths {
    pub(crate) output_folder: PathBuf,
    pub(crate) savefile_path: SavefilePath,
    pub(crate) game: RunningGame,
    pub(crate) cancel: Arc<RunCancel>,
}

/// The CPKs a normal compile writes, decided on the command line from the settings.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CpkLayout {
    /// One CPK, `name`, warned past `cap` (`cpk_size_over_limit`).
    Single { name: CpkStem, cap: u64 },
    /// Multi-CPK mode: team content into the official list's `teams_stem` slots, `cap`
    /// each, the overrides and the bins into `bins`.
    Parts {
        bins: CpkStem,
        teams_stem: String,
        cap: u64,
    },
}

impl CpkLayout {
    /// The run's first CPK in the list's order, which is the bins CPK in multi-CPK mode. The
    /// working-bin walk reads the CPKs below it, plus the boundary itself first in multi-CPK
    /// mode; the lookups of installed textures and portraits use the paths below it. Every
    /// part the run writes replaces the one installed under its name, so the lookups leave
    /// those installed copies out.
    pub(crate) fn boundary(&self) -> &CpkStem {
        match self {
            CpkLayout::Single { name, .. } => name,
            CpkLayout::Parts { bins, .. } => bins,
        }
    }

    /// The CPKs the run writes, in the order they are installed and promoted: the one CPK, or
    /// the bins CPK, then the `official` list's teams slots by number (`parts::slots`); then
    /// the refs CPK `refs`, when the run holds a refs export that is not disabled.
    pub(crate) fn cpks(&self, official: &[String], refs: Option<&CpkStem>) -> Vec<CpkStem> {
        let mut cpks = match self {
            CpkLayout::Single { name, .. } => vec![name.clone()],
            CpkLayout::Parts {
                bins, teams_stem, ..
            } => std::iter::once(bins.clone())
                .chain(parts::slots(official, teams_stem))
                .collect(),
        };
        cpks.extend(refs.cloned());
        cpks
    }

    /// Where a run that does not install its CPKs leaves them, which its findings name: the
    /// one CPK's path in `output_folder`, or the folder itself, which takes every CPK of a
    /// multi-CPK run, or of a run with a refs CPK `refs`.
    fn promoted(&self, output_folder: &Path, refs: Option<&CpkStem>) -> PathBuf {
        match (self, refs) {
            (CpkLayout::Single { name, .. }, None) => {
                output_folder.join(deploy::cpk_file_name(name))
            }
            (CpkLayout::Single { .. }, Some(_)) | (CpkLayout::Parts { .. }, _) => {
                output_folder.to_owned()
            }
        }
    }
}

/// Compiles every export validation keeps into the CPKs of `layout` (`<name>.cpk`, or the
/// bins CPK and the teams parts), and a refs export that is not disabled into the refs CPK
/// `refs_name` when there is one (a normal `mode`'s alone), installed into the PES folder's
/// `download/` when `mode` deploys and the checks made before any export is read pass, else
/// into `<output_folder>` (in sideload `mode`, into the PES folder's `livecpk/` as loose
/// files; in test `mode`, into `<output_folder>/test_output/`), after the files of the data
/// directory's `overrides/` folder unless in test mode, reported as events, then collects the
/// compiled exports' notes into `<output_folder>/teamnotes.txt`. Its resources are the
/// embedded ones or the data directory's `templates/` files replacing them (`templates`), and
/// its bins are built on those of the installed CPKs listed before its first, nearest first,
/// and in multi-CPK mode on those of the bins CPK itself before them (`bins::installed`). A
/// normal run holding a refs export that a `NO_USE` file does not disable passes over the
/// installed refs CPK, whether or not it writes one; in test and sideload mode that CPK stays
/// installed, so it is read like the others. Returns
/// the worst severity reported: a `templates/` file or an installed bin that cannot be read, an
/// installed `DpFileList.bin` that does not list the run's CPKs, a save that a deploying run
/// would have to refuse (`savefile::check`), an output that cannot be written or put in place, a
/// team the parts cannot take, or an export file that changes while the run reads it, is a Fatal
/// finding, after which the previous output is all that is left, unless it was a loose tree whose
/// replacement stopped partway ([`deploy::promote_tree`]). An exports folder or an `overrides/`
/// folder that cannot be read is an error. A run of several CPKs installs all of them or none. A
/// run cancelled (`paths`' [`RunCancel`]) before its tasks and its writer are done puts nothing in
/// place. The `aesthetics_patch.toml` written beside the output is applied to the
/// save `savefile_path` resolves to when the game loads the run's output
/// (`spec/team_compiler/pipeline.md` "6. Post-processing"), and what the save then holds goes into
/// `<output_folder>/compile_record.toml`.
pub(crate) fn run(
    inputs: &RunInputs,
    layout: &CpkLayout,
    refs_name: Option<&CpkStem>,
    paths: &RunPaths,
    mode: &OutputMode,
    ctx: &ToolContext,
) -> anyhow::Result<Option<Severity>> {
    let mut events = RunEvents::new(ctx, inputs.timestamps);
    events.stage(Stage::Processing);
    let Some(templates) = templates::read_reported(ctx, &mut events) else {
        return Ok(events.worst());
    };
    // Listed before the preflight: whether the run holds a refs export that is not disabled,
    // and so writes the refs CPK, is known from the sources' names and root listings before
    // any export is validated.
    let discovery = reader::discover(&inputs.exports_root, &inputs.exports)?;
    for path in &discovery.skipped {
        events.message(tool_message(
            Code::ExportUpgradeUnfinished,
            Scope::Run,
            Disposition::Keep,
            vec![("path", path.display().to_string())],
        ));
    }
    let sources = discovery.sources;
    let refs = refs_name.filter(|_| reader::holds_referees(&sources));
    let download = if mode.deploys() {
        let official = templates.official_list();
        let (download, messages) = deploy::preflight(
            &inputs.common.pes_folder(),
            inputs.common.pes_version,
            &layout.cpks(&official, refs),
            &layout.promoted(&paths.output_folder, refs),
            &official,
        );
        // An aborted preflight ends the run once its findings are reported: nothing was
        // compiled, so nothing is promoted, written or patched.
        let aborted = messages
            .iter()
            .any(|message| message.disposition == Disposition::AbortRun);
        for message in messages {
            events.message(message);
        }
        if aborted {
            return Ok(events.worst());
        }
        // Only a run the game will load writes the save.
        if download.as_ref().is_some_and(|download| download.loaded) {
            let version = inputs.common.pes_version;
            let located = locate_save(&paths.savefile_path, version);
            if let Err(failure) = savefile::check(&mut events, &located, version) {
                events.message(tool_message(
                    failure.code,
                    Scope::Run,
                    Disposition::AbortRun,
                    failure.context,
                ));
                return Ok(events.worst());
            }
        }
        download
    } else {
        None
    };
    let Some((bins, installed)) = working_bins(
        inputs,
        layout,
        refs,
        mode.deploys(),
        &templates,
        &mut events,
    ) else {
        return Ok(events.worst());
    };
    let budget = run_budget(inputs);
    paths.cancel.register(&budget);
    let planned = plan(
        inputs,
        sources,
        installed,
        RunOutput {
            applies_overrides: mode.applies_overrides(),
            download,
        },
        budget,
        events,
        ctx,
    )?;
    build(planned, bins, templates, layout, refs, paths, mode)
}

/// The save `setting` resolves to for `version`, looked for under Documents\KONAMI at `auto`.
pub(crate) fn locate_save(setting: &SavefilePath, version: PesVersion) -> savefile::Located {
    savefile::locate(setting, || {
        pes_savefile::discovery::discover_savefiles(version)
    })
}

/// The findings about the game's `DpFileList.bin` that a normal compile, installing (no
/// `--no-deploy`), would report in its preflight, for the CPKs it would install: the layout
/// `inputs`' settings give that mode (the refs CPK only when `referees`, a refs export that is
/// not disabled being among them), its CPK file names checked by `deploy::list_findings` in
/// the PES folder's `download/` against the official list `data_dir`'s templates give, and
/// whether one of those CPKs cannot be written there for want of rights, probed as the
/// preflight probes it. Empty and `false` when the settings or the templates are refused,
/// or the list is missing or unreadable, because the Compile run reports each of those
/// itself.
pub(crate) fn list_findings(
    inputs: &RunInputs,
    referees: bool,
    data_dir: Option<&Path>,
) -> (Vec<Message>, bool) {
    let installing = OutputMode::Normal { no_deploy: false };
    let Ok((layout, refs_name)) = cli::compile_settings(&inputs.settings, &installing) else {
        return (Vec::new(), false);
    };
    let Ok((templates, _)) = Templates::read(data_dir) else {
        return (Vec::new(), false);
    };
    let official = templates.official_list();
    let refs = refs_name.filter(|_| referees);
    let names: Vec<String> = layout
        .cpks(&official, refs.as_ref())
        .iter()
        .map(deploy::cpk_file_name)
        .collect();
    let download = inputs.common.pes_folder().join(deploy::DOWNLOAD);
    let Some(findings) = deploy::list_findings(&download, &names, &official) else {
        return (Vec::new(), false);
    };
    let refused = names.iter().any(|name| {
        matches!(
            deploy::probe_download(&download, name),
            Err((_, error)) if elevation::is_access_denied(&error)
        )
    });
    (findings, refused)
}

/// The bins the run builds on, from the installed CPKs of the PES folder listed before
/// `layout`'s boundary but the refs CPK `refs` the run replaces, or the bundled bases in
/// `templates`, and the entry paths of the installed CPKs walked below the boundary, for the
/// lookups of installed textures and portraits, with the walk's findings reported first.
/// In multi-CPK mode the boundary is the bins CPK, whose installed copy the walk starts
/// at, for the working bins, the shared-IDs records and the loose kit configs alike. A
/// file of the walk that cannot be read is `installed_bin_unreadable`, Fatal, and `None`:
/// the run stops before any export is read, the previous CPK kept, rather than build on an
/// older copy that its CPK, loaded above it, would put back for every team.
fn working_bins(
    inputs: &RunInputs,
    layout: &CpkLayout,
    refs: Option<&CpkStem>,
    deploys: bool,
    templates: &Templates,
    events: &mut RunEvents,
) -> Option<(WorkingBins, InstalledPaths)> {
    let pes_folder = inputs.common.pes_folder();
    let version = inputs.common.pes_version;
    let multicpk = matches!(layout, CpkLayout::Parts { .. });
    match installed::working_bins(
        &pes_folder,
        layout.boundary(),
        refs,
        multicpk,
        version,
        deploys,
        templates,
    ) {
        Ok((bins, installed, messages)) => {
            for message in messages {
                events.message(message);
            }
            Some((bins, installed))
        }
        Err(unreadable) => {
            events.message(tool_message(
                Code::InstalledBinUnreadable,
                Scope::Run,
                Disposition::AbortRun,
                vec![
                    ("path", unreadable.path.display().to_string()),
                    ("error", format!("{:#}", unreadable.error)),
                ],
            ));
            None
        }
    }
}

/// One export source as validation hands it to the coordinator.
pub(crate) struct CompileSource {
    /// The export's folder or archive as discovered (`reader::discover`).
    source: ExportSource,
    /// What the source looked like when it was listed, which its tasks' reads are checked
    /// against; `None` when routing or the listing's parse set it aside.
    revision: Option<SourceRevision>,
    /// The `.7z` kept decompressed from its check for its tasks
    /// (`validation::keeps_archive`), holding its permit; `None` when the coordinator opens
    /// the source itself.
    content: Option<ContentSource>,
}

/// A run validated and planned, which `build` compiles: its own function so a test can change
/// an export's files between planning and building.
struct PlannedRun {
    version: PesVersion,
    /// The events so far: validation's and planning's findings.
    events: RunEvents,
    /// The `download/` the run's CPKs are installed into, and whether the game will load
    /// them; `None` when the run does not deploy or cannot.
    download: Option<Download>,
    budget: Arc<MemoryBudget>,
    pool: rayon::ThreadPool,
    /// The `overrides/` folder's files, by CPK path.
    overrides: BTreeMap<String, PathBuf>,
    /// Every source in export order, as the coordinator reads its tasks from it.
    sources: Vec<CompileSource>,
    /// The entry paths of the installed CPKs below the walk's boundary, which validation
    /// looked in and the tasks look in.
    installed: InstalledPaths,
    manifest: BuildManifest,
    /// Whether the tasks WESYS-zlib every DDS they emit (`CompileContext::compress_dds`).
    compress_dds: bool,
    /// Where the tasks keep the sizes of the textures they make (`CompileContext::made_sizes`).
    made_sizes: Arc<MadeSizes>,
    /// Where the writer keeps the kits' menu icons and colors it writes
    /// (`RunInputs::written_menus`).
    written_menus: Arc<WrittenMenus>,
}

/// What the run's output mode means for `plan`: whether the `overrides/` folder applies,
/// and the PES folder's `download/` that a deploying run's preflight resolved (`None` when
/// the run does not deploy or cannot).
struct RunOutput {
    applies_overrides: bool,
    download: Option<Download>,
}

/// `compile`'s first half: the `overrides/` folder listed when `output` applies it, the
/// validation pass over the discovered `sources` under `budget`, in which a texture link may
/// name a texture one of the `installed` CPKs holds, each export's findings reported through
/// `events`, and the run planned, to be installed into `output`'s `download` when there is one.
fn plan(
    inputs: &RunInputs,
    sources: Vec<ExportSource>,
    installed: InstalledPaths,
    output: RunOutput,
    budget: Arc<MemoryBudget>,
    mut events: RunEvents,
    ctx: &ToolContext,
) -> anyhow::Result<PlannedRun> {
    let version = inputs.common.pes_version;
    // Listed before any export is read, so a tree that cannot be listed stops the run first.
    let (overrides, overrides_active) = if output.applies_overrides {
        overrides::list(ctx.paths().data_dir.as_deref())?
    } else {
        (BTreeMap::new(), None)
    };
    let pool = run_pool(inputs)?;
    let pass = validation_pass(
        inputs,
        sources,
        &installed,
        &budget,
        &pool,
        AfterCheck::KeepForTasks,
    )?;
    for message in pass.run_messages {
        events.message(message);
    }
    let mut sources = Vec::new();
    let mut exports = Vec::new();
    for checked in pass.sources {
        events.started(&checked.source);
        for message in checked.messages {
            events.message(message);
        }
        if let Some(resolved) = checked.resolved {
            let shared_ids = match &resolved.identity {
                ExportIdentity::Team { id, .. } => installed.shared_ids(id.get()).cloned(),
                ExportIdentity::Referees => None,
            };
            exports.push(ExportToPlan {
                export_id: checked.source.export_id,
                export: resolved,
                team_colors: checked.team_colors,
                notes: checked.notes,
                shared_ids,
                hand_weighted: checked.hand_weighted,
                metal_models: checked.metal_models,
                xml_materials: checked.xml_materials,
                shows_kit: checked.shows_kit,
                settings: checked.settings,
                settings_refused: checked.settings_refused,
                collar: checked.collar,
            });
        }
        sources.push(CompileSource {
            source: checked.source,
            revision: checked.revision,
            content: checked.content,
        });
    }
    events.exports_validated();

    let report = plan_run(exports, version, inputs.hide_ids);
    for message in report.messages.into_iter().chain(overrides_active) {
        events.message(message);
    }
    Ok(PlannedRun {
        version,
        events,
        download: output.download,
        budget,
        pool,
        overrides,
        sources,
        installed,
        manifest: report.manifest,
        compress_dds: inputs.settings.compresses_dds(version),
        made_sizes: Arc::clone(&inputs.made_sizes),
        written_menus: Arc::clone(&inputs.written_menus),
    })
}

/// `compile`'s second half: the planned tasks read and processed with the run's `templates`
/// and the installed CPKs' entry paths, and written into the staged CPKs of `layout` and the
/// refs CPK `refs`, the refs export's tasks into the latter (or loose tree, in test and
/// sideload `mode`), followed by the referee template tree when one of them committed (not in
/// test `mode`), the bins built on `bins`; those written are then promoted, and
/// `teamnotes.txt` written. A source that changed while its tasks were read aborts the run
/// with `source_changed_during_run`, and a team the parts cannot take with its finding, the
/// staging discarded. So does a cancel clicked before the tasks and the writer are done
/// (`paths`' [`RunCancel`]), with no finding of its own.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn build(
    planned: PlannedRun,
    bins: WorkingBins,
    templates: Templates,
    layout: &CpkLayout,
    refs: Option<&CpkStem>,
    paths: &RunPaths,
    mode: &OutputMode,
) -> anyhow::Result<Option<Severity>> {
    let output_folder = &paths.output_folder;
    let savefile_path = &paths.savefile_path;
    let PlannedRun {
        version,
        mut events,
        download,
        budget,
        pool,
        overrides,
        sources,
        installed,
        manifest,
        compress_dds,
        made_sizes,
        written_menus,
    } = planned;
    let tasks = manifest.tasks;
    let task_count = tasks.len();
    let team_colors = manifest.team_colors;
    let team_kits = manifest.team_kits;
    let patch_teams = manifest.patch_teams;
    let notes = manifest.notes;
    let shared_ids = manifest.shared_ids;
    let mut last_task_of: BTreeMap<ExportId, usize> = BTreeMap::new();
    for (index, task) in tasks.iter().enumerate() {
        last_task_of.insert(task.export_id, index);
    }
    for CompileSource { source, .. } in &sources {
        if !last_task_of.contains_key(&source.export_id) {
            events.processed(source.export_id);
        }
    }
    let last_tasks: BTreeMap<usize, ExportId> = last_task_of
        .into_iter()
        .map(|(export_id, index)| (index, export_id))
        .collect();
    // Each task's export and folder-or-file by manifest position, for the `FolderStatus`
    // the writer reports when the task's batch commits.
    let task_folders: Vec<(ExportId, ScopePath)> = tasks
        .iter()
        .map(|task| (task.export_id, task.kind.folder_path()))
        .collect();

    // `target` is the path the output is promoted to, which a failure names: the previous
    // output there is what a failed run leaves (in multi-CPK mode, the CPKs of the output
    // folder).
    let target = match mode {
        OutputMode::Normal { .. } => layout.promoted(output_folder, refs),
        OutputMode::Test => output_folder.join(deploy::TEST_OUTPUT),
        OutputMode::Sideload { pes_folder } => pes_folder.join(deploy::LIVECPK),
    };
    // Dropped on every way out of this function, which removes what is left in it: a failed
    // run's staged output included.
    let staging = match Staging::create(output_folder) {
        Ok(staging) => staging,
        Err(error) => {
            abort_output(&mut events, &target, Code::CpkWriteFailed, error);
            return Ok(events.worst());
        }
    };
    let source_names: BTreeMap<ExportId, String> = sources
        .iter()
        .map(|CompileSource { source, .. }| (source.export_id, source.file_name.clone()))
        .collect();
    let referee_tasks = referee_tasks(&tasks);
    // The refs export is no team to place in the parts: its entries go to the refs CPK.
    let ends = last_tasks
        .iter()
        .filter(|(index, _)| !referee_tasks.contains(index))
        .map(|(index, export_id)| {
            let name = source_names
                .get(export_id)
                .expect("every task's export is among the run's sources");
            (*index, name.clone())
        })
        .collect();
    let (sink, staged, parts) =
        staged_output(mode, layout, refs, staging.folder(), &templates, ends);
    let (entry_target, bins_prefix) = match mode {
        OutputMode::Normal { .. } | OutputMode::Sideload { .. } => (
            EntryTarget::GamePaths {
                engine: version.engine(),
            },
            "",
        ),
        OutputMode::Test => (
            EntryTarget::TestOutput {
                sources: source_names,
            },
            TEST_BINS_PREFIX,
        ),
    };
    let mut output =
        CpkOutput::new(sink, overrides, bins_prefix, parts).with_written_menus(written_menus);
    // Test mode writes no referee template tree: it is no export's, as the overrides are not.
    let referees = match (mode, refs) {
        (OutputMode::Normal { .. }, Some(refs)) => {
            let path = staging.folder().join(deploy::cpk_file_name(refs));
            Some(Referees::cpk(path, referee_tasks))
        }
        (OutputMode::Sideload { .. }, _) => Some(Referees::in_sink(referee_tasks)),
        (OutputMode::Normal { .. }, None) | (OutputMode::Test, _) => None,
    };
    if let Some(referees) = referees {
        output = output.with_referees(referees);
    }
    let context = CompileContext {
        made_sizes,
        ..CompileContext::new(
            version,
            last_tasks.len(),
            templates,
            installed,
            entry_target,
            Arc::clone(&budget),
            compress_dds,
        )
    };
    let task_reports = events.task_reports();
    let (coordinated, (mut events, written)) = std::thread::scope(|scope| {
        let (batches_tx, batches_rx) = unbounded();
        let last_tasks = &last_tasks;
        let task_folders = &task_folders;
        let team_colors = &team_colors;
        let team_kits = &team_kits;
        let shared_ids = &shared_ids;
        let patch_teams = &patch_teams;
        let budget = &budget;
        let templates = &context.templates;
        let writer = scope.spawn(move || {
            let mut output = output;
            let mut events = events;
            // The writer finishes the CPK too, so its file is closed when the thread ends,
            // before a failure removes the staging folder.
            let written = write_batches(
                batches_rx,
                &mut output,
                &mut events,
                last_tasks,
                task_folders,
                task_count,
                budget,
            )
            .and_then(|()| {
                // A cancelled run, or one a changed source aborts, throws its staged output
                // away, so it finishes none.
                if budget.is_cancelled() {
                    return Err(Cancelled.into());
                }
                // Only a normal compile writes CPKs: the loose-file modes have none to pack.
                match mode {
                    OutputMode::Normal { .. } => events.stage(Stage::Packing),
                    OutputMode::Test | OutputMode::Sideload { .. } => {}
                }
                output.finish(
                    version,
                    bins,
                    BinsEdits {
                        team_colors,
                        team_kits,
                        shared_ids,
                        patch_teams,
                    },
                    templates,
                )
            });
            (events, written)
        });
        let coordinated = pool.in_place_scope(|pool_scope| {
            let change = coordinate(
                sources,
                tasks,
                &context,
                &task_reports,
                &batches_tx,
                pool_scope,
            );
            // The run is aborted, its output thrown away: the textures still converting stop,
            // and the writer finishes no CPK.
            if change.is_some() {
                budget.cancel();
            }
            change
        });
        drop(batches_tx);
        let written = writer.join().expect("the writer thread does not panic");
        (coordinated, written)
    });
    // The last point a cancel stops the run: nothing has been put in place yet, and the
    // staged output, whatever the writer made of it, goes with the staging folder.
    if paths.cancel.stop_run() {
        if let Err(error) = written {
            log::debug!("the cancelled run's staged CPK: {error:#}");
        }
        return Ok(end_run(&events, OutputCounts::default()));
    }
    if let Some(change) = coordinated {
        // The writer stopped on the cancelled budget, or had failed before the change: the
        // change is reported alone, never also as a write failure, and the staging goes either
        // way.
        if let Err(error) = written {
            log::debug!("the aborted run's staged CPK: {error:#}");
        }
        events.message(tool_message(
            Code::SourceChangedDuringRun,
            Scope::Export {
                export_id: change.export_id,
            },
            Disposition::AbortRun,
            vec![("path", change.path)],
        ));
        return Ok(end_run(&events, OutputCounts::default()));
    }

    // A bins failure is a CPK write failure too, with no finding of its own.
    // A working bin that does not parse never gets here, stopped where it was read.
    let (written, counts, committed) = match written {
        Ok((written, counts, messages, committed)) => {
            for message in messages {
                events.message(message);
            }
            (written, counts, committed)
        }
        Err(error) => {
            // A team the parts cannot take is its own finding, not a write failure; no part
            // is written either way.
            match error.downcast::<Unplaced>() {
                Ok(Unplaced(message)) => events.message(message),
                Err(error) => abort_output(&mut events, &target, Code::CpkWriteFailed, error),
            }
            return Ok(end_run(&events, OutputCounts::default()));
        }
    };
    if !written.team && !written.refs {
        return Ok(end_run(&events, counts));
    }
    if written.team
        && let (OutputMode::Normal { .. }, CpkLayout::Single { name, cap }) = (mode, layout)
    {
        match size_over_limit(staging.folder(), name, *cap) {
            Ok(Some(message)) => events.message(message),
            Ok(None) => {}
            Err(error) => {
                abort_output(&mut events, &target, Code::CpkWriteFailed, error);
                return Ok(end_run(&events, OutputCounts::default()));
            }
        }
    }
    // Only what was written is put in place: a side nothing went into leaves the installed or
    // promoted CPKs of its names as they were. The refs CPK is named apart from the team
    // side's, which `compile_settings` refuses it to share.
    let staged: Vec<CpkStem> = staged
        .into_iter()
        .filter(|cpk| match refs {
            Some(refs) if refs == cpk => written.refs,
            Some(_) | None => written.team,
        })
        .collect();
    match promote(
        mode,
        &staging,
        output_folder,
        &staged,
        download.as_ref(),
        &target,
        &mut events,
    ) {
        Ok(published) => {
            // What stays of the patch now that the committed batches are known
            // (`PlannedPatchTeam::settled`).
            let patch_teams = plan_patch::settle(patch_teams, &committed);
            match write_patch(&mut events, output_folder, version, &patch_teams, &staged) {
                Ok(patch) => {
                    // The savefile step applies the patch the run just wrote, never a
                    // re-read of the file, and only when the game loads the run's output: a
                    // deployment the game runs vanilla over commits the same, silently.
                    let failure = match (&published, &patch) {
                        (
                            Published::Deployed { loaded: true, .. } | Published::Sideloaded,
                            Some(patch),
                        ) => {
                            events.stage(Stage::UpdatingSave);
                            savefile::update(
                                &mut events,
                                locate_save(savefile_path, version),
                                &(paths.game.probe)(),
                                &paths.game.edit_mode,
                                output_folder,
                                patch,
                            )
                            .err()
                        }
                        (Published::Output | Published::Deployed { loaded: false, .. }, _)
                        | (_, None) => None,
                    };
                    match (published, failure) {
                        (Published::Deployed { installed, .. }, None) => {
                            installed.commit();
                            write_teamnotes(&mut events, output_folder, &notes);
                        }
                        (Published::Deployed { installed, .. }, Some(failure)) => {
                            installed.roll_back();
                            // Reported before the promotion, so a promotion that fails adds
                            // its own finding rather than hiding why the run rolled back.
                            let mut context = failure.context;
                            context.push(("output", output_folder.display().to_string()));
                            events.message(tool_message(
                                failure.code,
                                Scope::Run,
                                Disposition::AbortRun,
                                context,
                            ));
                            // The compiled artifacts remain available: the staged CPKs
                            // promoted to the output folder beside the patch naming them.
                            if let Err(error) =
                                deploy::promote_all(&staging, output_folder, &staged)
                            {
                                abort_output(&mut events, &target, Code::OutputCommitFailed, error);
                                return Ok(end_run(&events, OutputCounts::default()));
                            }
                            // An AbortRun publishes nothing more: no teamnotes.
                        }
                        (Published::Sideloaded, failure) => {
                            if let Some(failure) = failure {
                                events.message(tool_message(
                                    failure.code,
                                    Scope::Run,
                                    Disposition::Keep,
                                    failure.context,
                                ));
                            }
                            write_teamnotes(&mut events, output_folder, &notes);
                        }
                        // `update` does not run for `Output`, which is `Ok` or no patch.
                        (Published::Output, _) => {
                            write_teamnotes(&mut events, output_folder, &notes);
                        }
                    }
                }
                Err(error) => {
                    let rolled_back = if let Published::Deployed { installed, .. } = published {
                        installed.roll_back();
                        true
                    } else {
                        false
                    };
                    abort_output(
                        &mut events,
                        &output_folder.join(patch::FILE_NAME),
                        Code::PatchWriteFailed,
                        error,
                    );
                    if rolled_back {
                        // Nothing was promoted to the output folder either: the run put
                        // nothing in place.
                        return Ok(end_run(&events, OutputCounts::default()));
                    }
                }
            }
        }
        Err(error) => {
            abort_output(&mut events, &target, Code::OutputCommitFailed, error);
            return Ok(end_run(&events, OutputCounts::default()));
        }
    }
    Ok(end_run(&events, counts))
}

/// The run's `Complete` (sent once, here at each way out of `build`, where the compile ran),
/// then the worst severity `build` returns. `written` counts what the run put in place, the
/// entries of its CPKs or, in the loose-file modes, its files, and their bytes; none when it
/// put nothing in place.
fn end_run(events: &RunEvents, written: OutputCounts) -> Option<Severity> {
    events.complete(written);
    events.worst()
}

/// Where `build` writes in the run's staging folder `run_folder` for `mode` and `layout`: the
/// sink; the CPKs staged there, the refs CPK `refs` among them, in the order they are promoted
/// (`CpkLayout::cpks`), none for a loose tree; and multi-CPK mode's teams parts, the slots
/// those of the official list in `templates`, each team ending at a manifest position of
/// `ends`.
fn staged_output(
    mode: &OutputMode,
    layout: &CpkLayout,
    refs: Option<&CpkStem>,
    run_folder: &Path,
    templates: &Templates,
    ends: BTreeMap<usize, String>,
) -> (OutputSink, Vec<CpkStem>, Option<TeamsParts>) {
    match mode {
        OutputMode::Normal { .. } => {
            let official = templates.official_list();
            let staged = layout.cpks(&official, refs);
            match layout {
                CpkLayout::Single { name, .. } => {
                    let sink = OutputSink::cpk(run_folder.join(deploy::cpk_file_name(name)));
                    (sink, staged, None)
                }
                CpkLayout::Parts {
                    bins,
                    teams_stem,
                    cap,
                } => {
                    let slots = parts::slots(&official, teams_stem);
                    let parts = TeamsParts::new(
                        run_folder.to_owned(),
                        slots,
                        teams_stem,
                        *cap,
                        templates.placeholder_cpk().to_vec(),
                        ends,
                    );
                    let sink = OutputSink::cpk(run_folder.join(deploy::cpk_file_name(bins)));
                    (sink, staged, Some(parts))
                }
            }
        }
        OutputMode::Test => (
            OutputSink::loose(run_folder.join(deploy::TEST_OUTPUT)),
            Vec::new(),
            None,
        ),
        OutputMode::Sideload { .. } => (
            OutputSink::loose(run_folder.join(deploy::LIVECPK)),
            Vec::new(),
            None,
        ),
    }
}

/// The manifest positions of the refs export's tasks, those of team `REFEREE_TEAM_ID`: the
/// manifest keeps an export's tasks together, and a run compiles one refs export at most
/// (`multiple_ref_exports`), so they are one range; empty when there are none.
fn referee_tasks(tasks: &[BuildTask]) -> Range<usize> {
    let is_referee = |task: &BuildTask| task.team_id == REFEREE_TEAM_ID;
    let Some(start) = tasks.iter().position(is_referee) else {
        return 0..0;
    };
    let count = tasks[start..]
        .iter()
        .take_while(|task| is_referee(task))
        .count();
    start..start + count
}

/// `cpk_size_over_limit` when the CPK `name` staged in `run_folder` is longer than `cap`
/// bytes: a single CPK is not split, only warned about.
/// The CPK was just written, so a size that cannot be read is the error.
fn size_over_limit(run_folder: &Path, name: &CpkStem, cap: u64) -> anyhow::Result<Option<Message>> {
    let file_name = deploy::cpk_file_name(name);
    let path = run_folder.join(&file_name);
    let size = fs::metadata(&path)
        .with_context(|| format!("cannot read the size of {}", path.display()))?
        .len();
    if size <= cap {
        return Ok(None);
    }
    Ok(Some(tool_message(
        Code::CpkSizeOverLimit,
        Scope::Run,
        Disposition::Keep,
        vec![
            ("cpk", file_name),
            ("size", size_text(size)),
            ("cap", size_text(cap)),
        ],
    )))
}

/// What `promote` published, and so what the rest of the run commits or undoes.
enum Published {
    /// The CPKs (or test mode's tree) in the output folder: the game loads nothing new.
    Output,
    /// The CPKs installed in `download/`, the old ones kept aside until the run commits;
    /// `loaded` `false` when the game will not load them (`dpfilelist_cpk_missing`): the run
    /// commits the same, and only the savefile step is skipped.
    Deployed { installed: Installed, loaded: bool },
    /// Sideload mode's tree in `livecpk/`: in place, with no undo.
    Sideloaded,
}

/// Puts the output staged in `staging` in place for `mode`: in normal mode the CPKs `staged`,
/// in that order. A run that deploys installs all of them into `download`'s folder when there
/// is one, else, or when installing fails (one `old_cpk_locked` or `deploy_target_unwritable`,
/// an Error naming `promoted`, the CPK's path in the output folder or the folder itself), every
/// one goes into the output folder; under `--no-deploy` each CPK goes there,
/// `deploy_skipped_by_flag` naming each. In test and sideload mode the loose tree becomes the
/// output folder's `test_output/` or the PES folder's `livecpk/`. Returns what was published:
/// a `Deployed` install's old CPKs stay aside for the run to commit or roll back, and the
/// savefile step runs for a `Deployed` the game will load and for `Sideloaded` alone, the
/// publications whose output the game loads (`spec/team_compiler/pipeline.md` "6.
/// Post-processing"). Only a failure to put the output in the output folder or the loose tree
/// in place is the error.
fn promote(
    mode: &OutputMode,
    staging: &Staging,
    output_folder: &Path,
    staged: &[CpkStem],
    download: Option<&Download>,
    promoted: &Path,
    events: &mut RunEvents,
) -> anyhow::Result<Published> {
    match mode {
        OutputMode::Normal { no_deploy } => {
            if let Some(download) = download {
                match deploy::deploy(staging, &download.folder, staged) {
                    Ok(installed) => {
                        return Ok(Published::Deployed {
                            installed,
                            loaded: download.loaded,
                        });
                    }
                    Err(failure) => {
                        events.message(deploy_failed(failure, &download.folder, promoted));
                    }
                }
            }
            let promoted = deploy::promote_all(staging, output_folder, staged)?;
            if *no_deploy {
                for path in &promoted {
                    events.message(tool_message(
                        Code::DeploySkippedByFlag,
                        Scope::Run,
                        Disposition::Keep,
                        vec![("path", path.display().to_string())],
                    ));
                }
            }
            Ok(Published::Output)
        }
        OutputMode::Test => deploy::promote_tree(
            staging,
            deploy::TEST_OUTPUT,
            &output_folder.join(deploy::TEST_OUTPUT),
        )
        .map(|()| Published::Output),
        OutputMode::Sideload { pes_folder } => {
            deploy::promote_tree(staging, deploy::LIVECPK, &pes_folder.join(deploy::LIVECPK))
                .map(|()| Published::Sideloaded)
        }
    }
}

/// The Error for CPKs that could not be installed into `download`, by the step that failed:
/// a copy is `deploy_target_unwritable` naming the folder, a rename `old_cpk_locked` naming
/// the old CPK whose rename failed; each names the OS error and `output`, where the CPKs go
/// instead.
fn deploy_failed(failure: DeployFailure, download: &Path, output: &Path) -> Message {
    let (code, path, error) = match failure {
        DeployFailure::Copy(error) => (Code::DeployTargetUnwritable, download.to_owned(), error),
        DeployFailure::Rename { cpk, error } => (
            Code::OldCpkLocked,
            download.join(deploy::cpk_file_name(&cpk)),
            error,
        ),
    };
    tool_message(
        code,
        Scope::Run,
        Disposition::Keep,
        vec![
            ("path", path.display().to_string()),
            ("error", error.to_string()),
            ("output", output.display().to_string()),
        ],
    )
}

/// Writes the run's `aesthetics_patch.toml` into `output_folder` — `patch::write` moves an
/// earlier one aside to `.bak` when `teams` is empty (no player holds a key once settled) — reporting
/// `patch_written` with the path and the team ids it covers, and returns
/// the patch written, for the savefile step to apply. A write or rename failing is
/// `patch_write_failed` through `abort_output` at the caller, which first rolls a deployment
/// back and then aborts the run. Called once the run's outputs are
/// in place, so a run that published nothing (returned above) leaves the patch alone.
fn write_patch(
    events: &mut RunEvents,
    output_folder: &Path,
    version: PesVersion,
    teams: &[PatchTeam],
    staged: &[CpkStem],
) -> anyhow::Result<Option<AestheticsPatch>> {
    let patch = patch::write(output_folder, version, teams, staged)?;
    if let Some(patch) = &patch {
        events.message(tool_message(
            Code::PatchWritten,
            Scope::Run,
            Disposition::Keep,
            vec![
                (
                    "path",
                    output_folder.join(patch::FILE_NAME).display().to_string(),
                ),
                (
                    "teams",
                    patch
                        .teams
                        .iter()
                        .map(|team| team.id.to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
            ],
        ));
    }
    Ok(patch)
}

/// Writes `notes` (team name, note text) as `<output_folder>/teamnotes.txt`, or removes a
/// previous one when there is no note: a file left over would show the notes of exports this
/// run did not compile. Called once the output is in place, so a run that writes none leaves
/// the previous file. A failure is `teamnotes_write_failed`, an Error on the run naming the file
/// and the whole error chain; the CPK stays.
fn write_teamnotes(events: &mut RunEvents, output_folder: &Path, notes: &[(String, String)]) {
    let path = output_folder.join(teamnotes::FILE_NAME);
    if let Err(error) = teamnotes::write(&path, teamnotes::render(notes).as_deref()) {
        events.message(tool_message(
            Code::TeamnotesWriteFailed,
            Scope::Run,
            Disposition::Keep,
            vec![
                ("path", path.display().to_string()),
                ("error", format!("{error:#}")),
            ],
        ));
    }
}

/// A failure writing the output or the patch, or putting the output in place, reported as
/// `code`, Fatal on the run, naming `target` (the CPK, the output folder for several, a loose
/// tree's folder or the patch) and the whole error chain. The run's staging goes when it is
/// dropped, and the previous CPKs stay as they were; a loose tree that failed to replace the
/// previous one may leave part of either ([`deploy::promote_tree`]).
fn abort_output(events: &mut RunEvents, target: &Path, code: Code, error: anyhow::Error) {
    events.message(tool_message(
        code,
        Scope::Run,
        Disposition::AbortRun,
        vec![
            ("path", target.display().to_string()),
            ("error", format!("{error:#}")),
        ],
    ));
}

/// A file of an export that changed while the run read it: `source_changed_during_run`.
#[derive(Debug, PartialEq, Eq)]
struct SourceChange {
    /// The export whose file changed.
    export_id: ExportId,
    /// The file, or the archive, as the system displays its path.
    path: String,
}

/// The coordinator: every task's files read from its export's source, in manifest order, and
/// the task handed to `pool` with its permit, acquired from the run's budget (`context`'s),
/// each finished batch sent to `batches` with its entries' bytes charged to that budget. A
/// task's worker reports through `task_reports` when it starts, so a task still queued in the
/// pool is not reported as processing, and when its work ends, before the batch waits its
/// turn at the writer. Each export's source is opened
/// once for all its tasks, which the manifest keeps together, or read through the `.7z`
/// validation kept open for them. After each read the files read are checked against the
/// source's revision; on a change no further task is read or spawned, and the change is
/// returned. A cancelled budget stops the coordinator before the
/// next task's read and at a waiting acquire, with no change to report; a `.7z` that was
/// waiting for memory is still read before the stop ([`ContentSource`]). A task still queued
/// in the pool then does nothing and sends no batch. The window's Cancel cancels the budget,
/// and so does a write that fails, which the writer reports itself.
fn coordinate<'scope>(
    sources: Vec<CompileSource>,
    tasks: Vec<BuildTask>,
    context: &'scope CompileContext,
    task_reports: &'scope TaskReports,
    batches: &'scope Sender<TaskBatch>,
    pool: &rayon::Scope<'scope>,
) -> Option<SourceChange> {
    let budget = &context.budget;
    let spawn = move |index: usize,
                      task: BuildTask,
                      files: Result<TaskFiles, SourceFailure>,
                      permit: Option<Arc<Permit>>| {
        pool.spawn(move |_| {
            // The run can stop while the task waits for a worker, and its batch would only be
            // thrown away.
            if context.budget.is_cancelled() {
                return;
            }
            let (export_id, path) = (task.export_id, task.kind.folder_path());
            task_reports.started(export_id, path.clone());
            let mut batch = task_batch(index, task, files, context);
            task_reports.worked(export_id, path);
            // The findings' `made` time is the task's own finish, before the batch waits
            // on the writer behind a slower task.
            batch.finished = Instant::now();
            batch.permit = permit;
            // Charged, never acquired: a task waiting here would hold its source permit
            // while it waits (`MemoryBudget::charge`).
            batch.output = Some(context.budget.charge(batch.output_len()));
            batches
                .send(batch)
                .expect("the writer receives until every sender is gone");
        });
    };
    // The coordinator reads, not the task: an archive is one sequential stream, so tasks
    // sharing it would only wait on each other, and processing needs no source handle.
    let mut tasks = tasks.into_iter().enumerate().peekable();
    for CompileSource {
        source,
        revision,
        content,
    } in sources
    {
        // A kept `.7z` is already decompressed and charged: its tasks read the same buffer.
        let content = content.unwrap_or_else(|| ContentSource::new(&source, budget));
        if source.kind == SourceKind::SevenZ {
            // A `.7z` holds one permit for its whole decompressed buffer, and a task asking
            // for its own while that is held waits forever when the archive is over the cap.
            // So every task is read first, the buffer freed, and the tasks share its permit.
            let mut read = Vec::new();
            while let Some((index, task)) =
                tasks.next_if(|(_, task)| task.export_id == source.export_id)
            {
                // The cancelled check sits at each task, not each source: a `.7z` acquires
                // inside its first `read`, so a cancel landing while its permit is held
                // would otherwise read and spawn the rest of the archive.
                if budget.is_cancelled() {
                    return None;
                }
                let files = read_files(&task, &content);
                read.push((index, task, files));
            }
            // Once, after the one read that decompressed the archive for every task; the
            // archive's stamp is checked whatever the files.
            if !read.is_empty()
                && let Some(change) = source_change(&source, revision.as_ref(), [])
            {
                return Some(change);
            }
            let permit = content.into_permit().map(Arc::new);
            for (index, task, files) in read {
                spawn(index, task, files, permit.clone());
            }
        } else {
            // A model folder's group is charged once, at its first task, and its tasks share
            // the permit: the writer holds the group's batches until the last one is in, so a
            // later task waiting for a permit of its own would wait for memory the held
            // batches never release.
            let mut group_permit: Option<Arc<Permit>> = None;
            while let Some((index, task)) =
                tasks.next_if(|(_, task)| task.export_id == source.export_id)
            {
                // The same check at each task: a group's later tasks share its permit, so
                // they never reach an `acquire` that would turn a cancel into `None`.
                if budget.is_cancelled() {
                    return None;
                }
                let permit = match &task.group {
                    Some(group) if index == group.tasks.start => {
                        // The previous group's tasks are all spawned (groups
                        // are contiguous), so the coordinator's share goes
                        // before the wait: only its batches still hold it.
                        drop(group_permit.take());
                        match budget.acquire(group.charge) {
                            Ok(held) => {
                                let permit = Arc::new(held);
                                group_permit = Some(permit.clone());
                                permit
                            }
                            Err(Cancelled) => return None,
                        }
                    }
                    Some(_) => group_permit
                        .clone()
                        .expect("a group's first task acquired the shared permit"),
                    None => {
                        // The same drop for an ungrouped task's acquire: the
                        // group before it, when there was one, is done.
                        drop(group_permit.take());
                        match budget.acquire(task.charge) {
                            Ok(held) => Arc::new(held),
                            Err(Cancelled) => return None,
                        }
                    }
                };
                let files = read_files(&task, &content);
                // After the read, not before it: a file saved over while it was being read is
                // caught too. A file gone before the read is a change, not a failed read.
                let read = task.kind.files();
                let read = read.iter().map(|file| file.source.as_str());
                if let Some(change) = source_change(&source, revision.as_ref(), read) {
                    return Some(change);
                }
                spawn(index, task, files, Some(permit));
            }
        }
    }
    None
}

/// The change `source`'s `revision` sees among `files`, the paths in the source a task read;
/// an archive's own stamp is checked whatever they are.
fn source_change<'a>(
    source: &ExportSource,
    revision: Option<&SourceRevision>,
    files: impl IntoIterator<Item = &'a str>,
) -> Option<SourceChange> {
    let revision = revision.expect("a source with a task was validated, so it was listed");
    let path = revision.changed(source, files)?;
    Some(SourceChange {
        export_id: source.export_id,
        path,
    })
}

/// The writer thread's work: each batch received is committed in manifest order, then every
/// committed batch's messages reported, its `FolderStatus` outcome (`task_folders` names the
/// task's export and folder-or-file by manifest position; a model folder's group's failed
/// task reports done with errors when its folder was written, its `Error` reserved for a
/// folder nothing of which was written), its export's `ExportProcessed` after the
/// export's last task (`last_tasks`, by manifest position), and its `Progress` (`done` of
/// `tasks_total`, the manifest's task count). Each arrival that commits
/// batches then reports one `MetricsUpdated`: the entries written so far, and the bytes
/// `budget` holds once the committed batches have dropped their permits. Returns the first
/// error writing the CPK, once every batch has been received. A failed `submit` cancels the
/// budget, so the coordinator stops reading and the pool stops processing the rest of the
/// run: the failure this function returns is the finding the run reports.
fn write_batches(
    batches: Receiver<TaskBatch>,
    output: &mut CpkOutput,
    events: &mut RunEvents,
    last_tasks: &BTreeMap<usize, ExportId>,
    task_folders: &[(ExportId, ScopePath)],
    tasks_total: usize,
    budget: &Arc<MemoryBudget>,
) -> anyhow::Result<()> {
    let mut done = 0;
    for batch in &batches {
        let committed = match output.submit(batch) {
            Ok(committed) => committed,
            Err(error) => {
                budget.cancel();
                // Keep receiving until the channel closes: a pool task's send must never
                // find it closed, and the coordinator may be waiting for a permit that only
                // dropping a later batch frees.
                for unwritten in &batches {
                    drop(unwritten);
                }
                return Err(error);
            }
        };
        let any_committed = !committed.is_empty();
        for (index, finished, messages, folder_written) in committed {
            let (export_id, path) = task_folders
                .get(index)
                .expect("a committed batch's index is a manifest position");
            let mut outcome = task_outcome(&messages);
            if folder_written && outcome == FolderStatus::Error {
                outcome = FolderStatus::DoneWithErrors;
            }
            for message in messages {
                events.message_made(message, finished);
            }
            events.folder_status(*export_id, path.clone(), outcome);
            if let Some(export_id) = last_tasks.get(&index) {
                events.processed(*export_id);
            }
            done += 1;
            events.progress(done, tasks_total);
        }
        // `submit` has dropped the committed batches, and their permits with them.
        if any_committed {
            events.metrics(output.written(), budget.in_flight());
        }
    }
    Ok(())
}

/// The batch of `task`, the manifest's task number `index`, processed over `files`, the
/// coordinator's read of it. A file that could not be read fails the task with
/// `source_read_failed` naming it, reported as a failed processing is (`failure_message`), and
/// the task is not processed.
fn task_batch(
    index: usize,
    task: BuildTask,
    files: Result<TaskFiles, SourceFailure>,
    ctx: &CompileContext,
) -> TaskBatch {
    match files {
        Ok(files) => process_task(index, task, files, ctx),
        Err(failure) => TaskBatch {
            index,
            entries: Vec::new(),
            group: task.group.clone(),
            uniparam: None,
            uni_color: None,
            configless_kit: None,
            messages: vec![failure_message(
                &task,
                TaskFailure {
                    code: Code::SourceReadFailed,
                    context: vec![("path", failure.path), ("error", failure.error)],
                },
            )],
            finished: Instant::now(),
            permit: None,
            output: None,
        },
    }
}

/// The bytes of every file `task` reads, from `content`; the first file that cannot be read
/// stops the reading.
fn read_files(task: &BuildTask, content: &ContentSource) -> Result<TaskFiles, SourceFailure> {
    let mut files = TaskFiles::new();
    for file in task.kind.files() {
        let bytes = content.read(file.source.as_str())?;
        files.insert(file.path.clone(), bytes);
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs::{self, File};
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    use aesthetics_export::{
        ExportCoverage, FileDescriptor, KitFolder, KitTexture, KitTextureSource,
    };
    use kit_config::KitSlot;
    use pes_version::{Engine, PesVersion};
    use pipeline::MemoryBudget;
    use studio_core::{ExportId, Message, PipelineEvent};
    use teams_list::TeamsList;
    use vtree::ScopePath;

    use super::*;
    use crate::paths::{PackageKey, TextureHome};
    use crate::plan::roles::ModelPackage;
    use crate::plan::{EffectiveTeamKitFpc, ModelFolder, TaskGroup, TaskKind, TeamKitEdits};
    use crate::reader::{ExportSource, Route};
    use crate::settings::TeamCompilerSettings;
    use crate::testing::{names_in, run_events, sandbox, scratch, tool_context};

    const PLAYER: &str = "Players/05 - The Chad Stormworks Player";

    /// The tracer bullet's export folder, as export 4.
    fn tracer_source() -> ExportSource {
        ExportSource {
            export_id: ExportId(4),
            path: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/tracer/studio/egg Midcup Tracer"),
            kind: SourceKind::Folder,
            file_name: "egg Midcup Tracer".to_owned(),
            display_name: "egg Midcup Tracer".to_owned(),
            team_name: None,
        }
    }

    /// The tracer's player folder holding the files `names`, sizes unknown.
    fn player(names: &[&str]) -> ModelFolder {
        ModelFolder {
            path: ScopePath::new(PLAYER).unwrap(),
            files: names
                .iter()
                .map(|name| {
                    let path = ScopePath::new(&format!("{PLAYER}/{name}")).unwrap();
                    FileDescriptor {
                        size: 0,
                        kind: aesthetics_export::classify(path.name()),
                        source: path.clone(),
                        path,
                    }
                })
                .collect(),
            ingame_face: false,
            engine: Engine::Fox,
            combined: Vec::new(),
            common_models: Vec::new(),
            common_texture_stems: BTreeSet::new(),
            common_files: Vec::new(),
            xml_materials: BTreeMap::new(),
            hand_split: BTreeSet::new(),
            environment_map: false,
            refkit_body: false,
            textures: TextureHome::PlayerCommon {
                folder_name: "05 - The Chad Stormworks Player".to_owned(),
            },
        }
    }

    /// `source` with the revision its listing gives now, as validation hands it on.
    fn listed(source: ExportSource) -> CompileSource {
        let routed = crate::reader::route(vec![source]).remove(0);
        assert!(matches!(routed.route, Route::Validate { .. }), "{routed:?}");
        CompileSource {
            source: routed.source,
            revision: routed.revision,
            content: None,
        }
    }

    /// Three tasks of the tracer's player 05, as export 4: its face package and its textures
    /// (`shirt.dds`) as one group of charge 30, then a portrait (`shirt.dds` again) of charge 7.
    fn tracer_tasks() -> Vec<BuildTask> {
        let folder = player(&[
            "face_diff.bin",
            "fcl_hair.fmdl",
            "fcl_hair.skl",
            "fcl_hair_sim.fclo",
            "shirt.dds",
        ]);
        let group = TaskGroup {
            tasks: 0..2,
            ends_with_textures: true,
            charge: 30,
        };
        let task = |kind, charge, group| BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind,
            charge,
            group,
        };
        vec![
            task(
                TaskKind::Models {
                    folder: folder.clone(),
                    package: ModelPackage::Face,
                    ids: vec![PackageKey::Id(79205)],
                    kits: Vec::new(),
                },
                10,
                Some(group.clone()),
            ),
            task(
                TaskKind::Textures {
                    folder: folder.clone(),
                    kits: Vec::new(),
                },
                20,
                Some(group),
            ),
            // The tracer's `shirt.dds` stands in for a portrait: a DDS that passes through.
            task(
                TaskKind::Portrait {
                    player_id: 79205,
                    file: folder
                        .files
                        .iter()
                        .find(|file| file.path.name() == "shirt.dds")
                        .unwrap()
                        .clone(),
                },
                7,
                None,
            ),
        ]
    }

    /// The context of a PES 21 run of one export over the bundled templates, its tasks charging
    /// `budget`.
    fn context_with(budget: &Arc<MemoryBudget>) -> CompileContext {
        CompileContext::new(
            PesVersion::Pes21,
            1,
            Templates::embedded(),
            InstalledPaths::Unknown,
            EntryTarget::GamePaths {
                engine: Engine::Fox,
            },
            Arc::clone(budget),
            false,
        )
    }

    /// A `TaskReports` for `coordinate` tests: its events go to a receiver no test reads.
    fn task_reports() -> TaskReports {
        run_events(false).0.task_reports()
    }

    /// `coordinate` over the tracer's source and `tasks` on a spawned thread with a budget of
    /// `cap` bytes, the batches dropped as they arrive (the writer's role, so permits free
    /// mid-run): the change it returned, the budget's peak and the batches the drain thread
    /// received, or `None` when it did not come back within the guard.
    fn coordinated_with_cap(
        tasks: Vec<BuildTask>,
        cap: usize,
    ) -> Option<(Option<SourceChange>, usize, usize)> {
        let (done_tx, done) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let budget = MemoryBudget::new(cap);
            let sources = vec![listed(tracer_source())];
            let context = context_with(&budget);
            let reports = task_reports();
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(2)
                .build()
                .unwrap();
            let (batches_tx, batches_rx) = unbounded();
            let (sent_tx, sent_rx) = std::sync::mpsc::channel();
            thread::spawn(move || {
                let mut sent = 0;
                for batch in &batches_rx {
                    drop(batch);
                    sent += 1;
                }
                sent_tx.send(sent).unwrap();
            });
            let change = pool.in_place_scope(|scope| {
                coordinate(sources, tasks, &context, &reports, &batches_tx, scope)
            });
            drop(batches_tx);
            let sent = sent_rx.recv().unwrap();
            done_tx.send((change, budget.peak(), sent)).unwrap();
        });
        done.recv_timeout(Duration::from_secs(120)).ok()
    }

    /// The coordinator over `sources` and `tasks` on a pool of two threads, charging `budget`:
    /// what it returned, and every batch it sent, in manifest order.
    fn coordinated_on(
        budget: &Arc<MemoryBudget>,
        sources: Vec<CompileSource>,
        tasks: Vec<BuildTask>,
    ) -> (Option<SourceChange>, Vec<TaskBatch>) {
        let context = context_with(budget);
        let reports = task_reports();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let (batches_tx, batches_rx) = unbounded();

        let change = pool.in_place_scope(|scope| {
            coordinate(sources, tasks, &context, &reports, &batches_tx, scope)
        });
        drop(batches_tx);

        let mut batches: Vec<TaskBatch> = batches_rx.iter().collect();
        batches.sort_by_key(|batch| batch.index);
        (change, batches)
    }

    /// `coordinated_on` a budget no test fills.
    fn coordinated(
        sources: Vec<CompileSource>,
        tasks: Vec<BuildTask>,
    ) -> (Option<SourceChange>, Vec<TaskBatch>) {
        coordinated_on(&MemoryBudget::new(1 << 30), sources, tasks)
    }

    #[test]
    fn a_group_s_tasks_share_one_permit_of_the_group_s_charge_and_other_tasks_have_their_own() {
        let (change, batches) = coordinated(vec![listed(tracer_source())], tracer_tasks());

        assert_eq!(change, None);
        let permits: Vec<&Arc<Permit>> = batches
            .iter()
            .map(|batch| batch.permit.as_ref().expect("every task is charged"))
            .collect();
        assert_eq!(permits.len(), 3);
        assert!(
            Arc::ptr_eq(permits[0], permits[1]),
            "the group's two tasks hold the one permit"
        );
        assert_eq!(permits[0].size(), 30, "the group's whole charge, once");
        assert!(!Arc::ptr_eq(permits[0], permits[2]));
        assert_eq!(permits[2].size(), 7, "the ungrouped task's own charge");
    }

    /// The tracer's tasks reworked: `groups` as (tasks range, charge) pairs, `ungrouped`
    /// charges as single tasks after them, every task's files the tracer's five.
    fn grouped_tasks(groups: &[(usize, usize, usize)], ungrouped: &[usize]) -> Vec<BuildTask> {
        let folder = player(&[
            "face_diff.bin",
            "fcl_hair.fmdl",
            "fcl_hair.skl",
            "fcl_hair_sim.fclo",
            "shirt.dds",
        ]);
        let kind = || TaskKind::Models {
            folder: folder.clone(),
            package: ModelPackage::Face,
            ids: vec![PackageKey::Id(79205)],
            kits: Vec::new(),
        };
        let task = |group| BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind: kind(),
            charge: 0,
            group,
        };
        let mut tasks = Vec::new();
        for (start, end, charge) in groups {
            let group = TaskGroup {
                tasks: *start..*end,
                ends_with_textures: true,
                charge: *charge,
            };
            for _ in *start..*end {
                tasks.push(task(Some(group.clone())));
            }
        }
        for charge in ungrouped {
            tasks.push(BuildTask {
                charge: *charge,
                ..task(None)
            });
        }
        tasks
    }

    #[test]
    fn an_oversized_group_lets_the_next_acquire_once_its_batches_are_free() {
        // A group over the cap admits alone; the ungrouped task after it
        // acquires once the group's batches are gone — the coordinator's own
        // share must not hold the group charged.
        let tasks = grouped_tasks(&[(0, 2, 50)], &[5]);
        let task_count = tasks.len();
        let Some((change, _peak, sent)) = coordinated_with_cap(tasks, 30) else {
            panic!("the coordinator never returned")
        };
        assert_eq!(change, None, "no source change");
        assert_eq!(sent, task_count, "every task's batch was sent");
    }

    #[test]
    fn two_groups_over_the_cap_together_do_not_hang_the_coordinator() {
        // Each group fits alone; together they exceed the cap, so the second
        // acquires only after the first's batches are dropped — again only if
        // the coordinator released its own share first.
        let tasks = grouped_tasks(&[(0, 2, 30), (2, 4, 30)], &[]);
        let task_count = tasks.len();
        let Some((change, _peak, sent)) = coordinated_with_cap(tasks, 40) else {
            panic!("the coordinator never returned")
        };
        assert_eq!(change, None, "no source change");
        assert_eq!(sent, task_count, "every task's batch was sent");
    }

    /// The tracer's file at `relative`, size unknown.
    fn tracer_file(relative: &str) -> FileDescriptor {
        let path = ScopePath::new(relative).unwrap();
        FileDescriptor {
            size: 0,
            kind: aesthetics_export::classify(path.name()),
            source: path.clone(),
            path,
        }
    }

    /// The task of the tracer's `g1` kit, its config and its 16x16 `kit.dds`, as export 4's,
    /// charged `charge`.
    fn tracer_kit_task(charge: usize) -> BuildTask {
        BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind: TaskKind::Kit {
                slot: KitSlot::G1,
                kit: KitFolder {
                    path: ScopePath::new("Kits/g1").unwrap(),
                    label: None,
                    config: Some(tracer_file("Kits/g1/config.toml")),
                    colors: None,
                    icon: Some(11),
                    layout: None,
                    textures: vec![KitTexture {
                        stem: "kit".to_owned(),
                        file: tracer_file("Kits/g1/kit.dds"),
                        source: KitTextureSource::Own,
                    }],
                },
                edits: TeamKitEdits {
                    fpc: EffectiveTeamKitFpc::Unknown,
                    collar: None,
                },
                coverage: ExportCoverage::Full,
            },
            charge,
            group: None,
        }
    }

    #[test]
    fn a_running_task_charges_its_decode_on_top_of_its_source_permit() {
        // The tracer's `shirt.dds`: 128x128 BC3 with its eight levels, the only texture of a
        // textures task of source charge 7. Its FTEX, about the size of the DDS, is charged
        // after the decode is gone, so the decode is the peak.
        let task = BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind: TaskKind::Textures {
                folder: player(&["shirt.dds"]),
                kits: Vec::new(),
            },
            charge: 7,
            group: None,
        };
        let budget = MemoryBudget::new(1 << 30);

        let (change, batches) = coordinated_on(&budget, vec![listed(tracer_source())], vec![task]);

        assert_eq!(change, None);
        assert_eq!(batches.len(), 1);
        assert!(batches[0].messages.is_empty(), "{:?}", batches[0].messages);
        let pixels = 128 * 128 + 64 * 64 + 32 * 32 + 16 * 16 + 8 * 8 + 4 * 4 + 2 * 2 + 1;
        let file_len = 22_000;
        assert_eq!(budget.peak(), 7 + 4 * pixels + file_len);
    }

    #[test]
    fn a_batch_carries_its_entries_and_kit_config_s_bytes_as_its_output_charge() {
        let (change, batches) =
            coordinated(vec![listed(tracer_source())], vec![tracer_kit_task(5)]);

        assert_eq!(change, None);
        let batch = &batches[0];
        let (_, config) = batch.uniparam.as_ref().expect("the kit's config");
        let entries: usize = batch.entries.iter().map(|(_, bytes)| bytes.len()).sum();
        assert_eq!(batch.entries.len(), 2, "the kit's texture and its config");
        assert_eq!(
            batch.output.as_ref().map(Permit::size),
            Some(entries + config.len())
        );
    }

    #[test]
    fn a_run_whose_decodes_pass_the_cap_charges_them_and_still_completes() {
        // A cap of 1 KiB is under every decode of the run: the kit's 16x16 texture alone is
        // 4 * 341 bytes decoded, the face folder's `shirt.dds` 4 * 21845. A charge that waited
        // for room would wait on its own task's permit.
        let mut tasks = tracer_tasks();
        tasks.push(tracer_kit_task(5));

        let (change, peak, _sent) =
            coordinated_with_cap(tasks, 1024).expect("the coordinator never returned");

        assert_eq!(change, None);
        assert!(peak > 1024, "{peak}");
    }

    #[test]
    fn a_cancelled_budget_stops_the_coordinator_before_any_task_is_spawned() {
        let budget = MemoryBudget::new(1 << 30);
        budget.cancel();
        let context = context_with(&budget);
        let reports = task_reports();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let (batches_tx, batches_rx) = unbounded::<TaskBatch>();
        let sources = vec![listed(tracer_source())];

        let change = pool.in_place_scope(|scope| {
            coordinate(
                sources,
                grouped_tasks(&[], &[10, 20, 30]),
                &context,
                &reports,
                &batches_tx,
                scope,
            )
        });
        drop(batches_tx);

        assert_eq!(change, None);
        assert!(
            batches_rx.try_iter().next().is_none(),
            "a task was spawned on a cancelled budget"
        );
    }

    #[test]
    fn a_cancelled_budget_stops_the_coordinator_before_a_7z_source() {
        // A `.7z` source never calls `acquire` itself: its first `read` does, inside
        // `ContentSource`, which still reads the archive in a cancelled run rather than
        // stopping it. The cancelled check must come before the source is opened.
        let budget = MemoryBudget::new(1 << 30);
        budget.cancel();
        let context = context_with(&budget);
        let reports = task_reports();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let (batches_tx, batches_rx) = unbounded::<TaskBatch>();
        let sources = vec![listed(tracer_7z_source())];

        let change = pool.in_place_scope(|scope| {
            coordinate(
                sources,
                grouped_tasks(&[], &[10, 20, 30]),
                &context,
                &reports,
                &batches_tx,
                scope,
            )
        });
        drop(batches_tx);

        assert_eq!(change, None);
        assert!(
            batches_rx.try_iter().next().is_none(),
            "a task was spawned on a cancelled budget"
        );
    }

    /// The tracer export as the solid `.7z` fixture, as export 4.
    fn tracer_7z_source() -> ExportSource {
        ExportSource {
            path: Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/sources/egg Midcup Tracer.7z"),
            kind: SourceKind::SevenZ,
            file_name: "egg Midcup Tracer.7z".to_owned(),
            ..tracer_source()
        }
    }

    #[test]
    fn a_7z_kept_from_its_check_is_read_by_its_tasks_without_a_second_decompression() {
        let budget = MemoryBudget::new(1 << 30);
        let mut kept = listed(tracer_7z_source());
        // As the check leaves it: decompressed by a read, holding its permit.
        let content = ContentSource::new(&kept.source, &budget);
        content.read(&format!("{PLAYER}/shirt.dds")).unwrap();
        let decompressed = content.held();
        assert!(decompressed > 0);
        kept.content = Some(content);
        // Kit tasks, whose decodes and outputs charge a few KB: the face package's tasks
        // charge more than the archive's size, which would hide a second decompression.
        let tasks = vec![tracer_kit_task(5), tracer_kit_task(5), tracer_kit_task(5)];

        let (change, batches) = coordinated_on(&budget, vec![kept], tasks);

        assert_eq!(change, None);
        let permits: Vec<&Arc<Permit>> = batches
            .iter()
            .map(|batch| {
                batch
                    .permit
                    .as_ref()
                    .expect("every task holds the archive's")
            })
            .collect();
        assert_eq!(permits.len(), 3);
        assert!(
            permits.iter().all(|permit| Arc::ptr_eq(permit, permits[0])),
            "the tasks share one permit"
        );
        assert_eq!(permits[0].size(), decompressed, "the kept source's permit");
        // Decompressed once: a second `ContentSource` would acquire `decompressed` again while
        // the kept permit is held.
        let peak = budget.peak();
        assert!(
            peak < 2 * decompressed,
            "peak {peak}, decompressed {decompressed}"
        );
    }

    #[test]
    fn a_failed_cpk_write_cancels_the_budget_so_no_task_waits_on_it() {
        let temp = scratch("write_batches_cancel");
        let root = temp.path();
        // A file where the CPK's folder goes: it cannot be created in it.
        fs::write(root.join("blocker"), "").unwrap();
        let mut output = CpkOutput::new(
            OutputSink::cpk(root.join("blocker").join("cup.cpk")),
            BTreeMap::new(),
            "",
            None,
        );
        let budget = MemoryBudget::new(1 << 30);
        let (batches_tx, batches_rx) = unbounded();
        batches_tx
            .send(TaskBatch {
                index: 0,
                entries: vec![("common/etc/TeamColor.bin".to_owned(), b"bin".to_vec())],
                group: None,
                uniparam: None,
                uni_color: None,
                configless_kit: None,
                messages: Vec::new(),
                finished: Instant::now(),
                permit: None,
                output: None,
            })
            .unwrap();
        drop(batches_tx);
        let mut events = RunEvents::new(&tool_context(root, ""), false);

        assert!(
            write_batches(
                batches_rx,
                &mut output,
                &mut events,
                &BTreeMap::new(),
                &[(ExportId(0), ScopePath::new("Kits/p1").unwrap())],
                1,
                &budget
            )
            .is_err(),
            "the CPK could not be created"
        );
        assert!(
            matches!(budget.acquire(1), Err(Cancelled)),
            "the budget is cancelled"
        );
    }

    #[test]
    fn a_task_s_findings_are_timed_when_it_finished_and_reported_in_manifest_order() {
        let temp = scratch("write_batches_made_at");
        let mut output = CpkOutput::new(
            OutputSink::cpk(temp.path().join("cup.cpk")),
            BTreeMap::new(),
            "",
            None,
        );
        let (mut events, rx) = run_events(true);
        // Taken after the run's clock started, so a time measured from the clock is at least
        // its distance from here.
        let now = Instant::now();
        let batch = |index: usize, finished: Instant| TaskBatch {
            index,
            entries: Vec::new(),
            group: None,
            uniparam: None,
            uni_color: None,
            configless_kit: None,
            messages: vec![tool_message(
                Code::FolderPackFailed,
                Scope::Run,
                Disposition::DropFolder,
                vec![("task", index.to_string())],
            )],
            finished,
            permit: None,
            output: None,
        };
        // Task 1 finished first and arrives first; task 0 finished 60 s later. Reported in
        // manifest order, task 0's finding comes first, each timed by its own task.
        let (batches_tx, batches_rx) = unbounded();
        batches_tx.send(batch(1, now)).unwrap();
        batches_tx
            .send(batch(0, now + Duration::from_secs(60)))
            .unwrap();
        drop(batches_tx);

        write_batches(
            batches_rx,
            &mut output,
            &mut events,
            &BTreeMap::new(),
            &[
                (ExportId(0), ScopePath::new("Kits/p1").unwrap()),
                (ExportId(0), ScopePath::new("Kits/g1").unwrap()),
            ],
            2,
            &MemoryBudget::new(1 << 30),
        )
        .unwrap();

        let made: Vec<(String, Duration)> = rx
            .try_iter()
            .filter_map(|envelope| match envelope.event {
                PipelineEvent::Message(message) => {
                    Some((message.context[0].1.clone(), envelope.made_at.unwrap()))
                }
                _ => None,
            })
            .collect();
        let tasks: Vec<&str> = made.iter().map(|(task, _)| task.as_str()).collect();
        assert_eq!(tasks, ["0", "1"], "{made:?}");
        assert!(made[0].1 >= Duration::from_secs(60), "{made:?}");
        assert!(made[1].1 < Duration::from_secs(60), "{made:?}");
    }

    #[test]
    fn a_task_is_reported_as_its_worker_takes_it_and_as_the_worker_ends_it() {
        let budget = MemoryBudget::new(1 << 30);
        let context = context_with(&budget);
        let (events, rx) = run_events(false);
        let reports = events.task_reports();
        let marker = events.task_reports();
        let tasks = tracer_tasks();
        let task_count = tasks.len();
        // One worker, and a blocker spawned ahead of the tasks that holds it until the
        // coordinator has queued them all: the worker takes the blocker first, so every
        // task's `Processing` must arrive after the blocker's marker.
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let (batches_tx, batches_rx) = unbounded();
        let (release, blocked) = unbounded::<()>();
        pool.in_place_scope(|scope| {
            // Owned by this closure, not the test: a panic in `coordinate` drops it,
            // so the blocker's `recv` ends the task instead of waiting forever.
            let release = release;
            scope.spawn(move |_| {
                blocked.recv().expect("the test releases the blocker");
                marker.started(ExportId(99), ScopePath::new("Players/99 - Marker").unwrap());
            });
            let change = coordinate(
                vec![listed(tracer_source())],
                tasks,
                &context,
                &reports,
                &batches_tx,
                scope,
            );
            release.send(()).unwrap();
            assert_eq!(change, None, "no source change");
        });
        drop(batches_tx);
        drop(batches_rx);

        let sent: Vec<(ExportId, ScopePath, FolderStatus)> = rx
            .try_iter()
            .map(|envelope| match envelope.event {
                PipelineEvent::FolderStatus {
                    export_id,
                    path,
                    status,
                } => (export_id, path, status),
                other => panic!("a worker reports its tasks alone: {other:?}"),
            })
            .collect();
        let (first, tasks) = sent.split_first().expect("the blocker's marker was sent");
        assert_eq!(first.0, ExportId(99), "a task before the marker: {sent:?}");
        assert_eq!(tasks.len(), 2 * task_count, "two of each task: {sent:?}");
        // No writer ran: a task's work is reported ended all the same.
        for reports in tasks.chunks(2) {
            let (export_id, path, _) = &reports[0];
            let worked = [FolderStatus::Processing, FolderStatus::AwaitingWrite]
                .map(|status| (*export_id, path.clone(), status));
            assert_eq!(*export_id, ExportId(4));
            assert_eq!(reports, worked, "one worker's reports, in its order");
        }
    }

    /// A batch of player 05's folder group at `group`, `entries` its paths or empty for a
    /// failed one, its `DropFolder` finding when `dropped`.
    fn group_batch(
        index: usize,
        group: Range<usize>,
        entries: &[&str],
        dropped: bool,
    ) -> TaskBatch {
        TaskBatch {
            index,
            entries: entries
                .iter()
                .map(|path| ((*path).to_owned(), path.as_bytes().to_vec()))
                .collect(),
            group: Some(TaskGroup {
                tasks: group,
                ends_with_textures: true,
                charge: 0,
            }),
            uniparam: None,
            uni_color: None,
            configless_kit: None,
            messages: if dropped {
                vec![tool_message(
                    Code::FolderPackFailed,
                    Scope::Folder {
                        export_id: ExportId(0),
                        path: ScopePath::new("Players/05 - A").unwrap(),
                    },
                    Disposition::DropFolder,
                    Vec::new(),
                )]
            } else {
                Vec::new()
            },
            finished: Instant::now(),
            permit: None,
            output: None,
        }
    }

    /// The events `write_batches` sends for `batches`, received in the order given, with the
    /// run's `budget`.
    fn writer_events(
        scratch_name: &str,
        batches: Vec<TaskBatch>,
        budget: &Arc<MemoryBudget>,
    ) -> Vec<PipelineEvent> {
        let temp = scratch(scratch_name);
        let mut output = CpkOutput::new(
            OutputSink::cpk(temp.path().join("cup.cpk")),
            BTreeMap::new(),
            "",
            None,
        );
        let (mut events, rx) = run_events(false);
        let (batches_tx, batches_rx) = unbounded();
        for batch in batches {
            batches_tx.send(batch).unwrap();
        }
        drop(batches_tx);
        let task_folders: Vec<(ExportId, ScopePath)> = (0..4)
            .map(|index| {
                (
                    ExportId(0),
                    ScopePath::new(&format!("Players/05 - A/{index}")).unwrap(),
                )
            })
            .collect();
        write_batches(
            batches_rx,
            &mut output,
            &mut events,
            &BTreeMap::new(),
            &task_folders,
            4,
            budget,
        )
        .unwrap();
        rx.try_iter().map(|envelope| envelope.event).collect()
    }

    /// The `FolderStatus`es `write_batches` reports for `batches`, in manifest order.
    fn folder_statuses(scratch_name: &str, batches: Vec<TaskBatch>) -> Vec<FolderStatus> {
        writer_events(scratch_name, batches, &MemoryBudget::new(1 << 30))
            .into_iter()
            .filter_map(|event| match event {
                PipelineEvent::FolderStatus { status, .. } => Some(status),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn each_commit_s_figures_are_what_is_written_and_what_the_budget_still_holds() {
        let budget = MemoryBudget::new(1 << 30);
        let _held = budget.acquire(100).unwrap();
        // The third task's batch comes before the second's, and waits for it: that arrival
        // commits nothing, and the next one commits both.
        let batches = [
            (0, "face/face.fpk", 10),
            (2, "glove/glove.fpk", 40),
            (1, "boots/boots.fpk", 5),
        ]
        .into_iter()
        .map(|(index, path, charge)| TaskBatch {
            group: None,
            permit: Some(Arc::new(budget.acquire(charge).unwrap())),
            ..group_batch(index, 0..4, &[path], false)
        })
        .collect();

        let figures: Vec<String> = writer_events("writer_figures", batches, &budget)
            .into_iter()
            .filter_map(|event| match event {
                PipelineEvent::Progress { processed, .. } => Some(format!("task {processed}")),
                PipelineEvent::MetricsUpdated {
                    files_written,
                    bytes_written,
                    memory_in_use,
                } => Some(format!(
                    "{files_written} files, {bytes_written} bytes, {memory_in_use} held"
                )),
                _ => None,
            })
            .collect();
        // Each entry's bytes are its path's: 13, then 15 and 15. The batches still to come
        // hold 45 beside the test's 100.
        assert_eq!(
            figures,
            [
                "task 1",
                "1 files, 13 bytes, 145 held",
                "task 2",
                "task 3",
                "3 files, 43 bytes, 100 held",
            ]
        );
    }

    #[test]
    fn a_failed_package_of_a_written_folder_ends_done_with_errors() {
        // The boots package failed while its face, gloves and textures wrote: the
        // folder was written, so the boots task reports done with errors, not Error.
        let batches = vec![
            group_batch(0, 0..4, &["face/face.fpk"], false),
            group_batch(1, 0..4, &[], true),
            group_batch(2, 0..4, &["glove/glove.fpk"], false),
            group_batch(3, 0..4, &["textures/skin.ftex"], false),
        ];
        assert_eq!(
            folder_statuses("a_failed_package_of_a_written_folder", batches),
            [
                FolderStatus::Done,
                FolderStatus::DoneWithErrors,
                FolderStatus::Done,
                FolderStatus::Done,
            ]
        );
    }

    #[test]
    fn a_group_whose_textures_failed_reports_error_for_its_textures_task() {
        // The textures failed, so nothing of the folder was written: the textures
        // task keeps its Error.
        let batches = vec![
            group_batch(0, 0..4, &["face/face.fpk"], false),
            group_batch(1, 0..4, &["boots/boots.fpk"], false),
            group_batch(2, 0..4, &["glove/glove.fpk"], false),
            group_batch(3, 0..4, &[], true),
        ];
        assert_eq!(
            folder_statuses("a_group_whose_textures_failed", batches),
            [
                FolderStatus::Done,
                FolderStatus::Done,
                FolderStatus::Done,
                FolderStatus::Error,
            ]
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_fails_its_task_naming_it() {
        let source = tracer_source();
        let tracer = source.path.clone();
        // The tracer's player folder holds no `kit_boots.fmdl`.
        let folder = player(&["kit_boots.fmdl"]);
        let task = BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind: TaskKind::Models {
                folder,
                package: ModelPackage::Boots,
                ids: vec![PackageKey::Id(625)],
                kits: Vec::new(),
            },
            charge: 0,
            group: None,
        };

        let files = read_files(
            &task,
            &ContentSource::new(&source, &MemoryBudget::new(1 << 30)),
        );
        let batch = task_batch(3, task, files, &context_with(&MemoryBudget::new(1 << 30)));

        assert_eq!(batch.index, 3);
        assert!(batch.entries.is_empty() && batch.uniparam.is_none());
        let [message] = batch.messages.as_slice() else {
            panic!("{:?}", batch.messages);
        };
        assert_eq!(message.code.code, "source_read_failed");
        assert_eq!(
            (message.severity, message.disposition),
            (Severity::Error, Disposition::DropPart)
        );
        assert_eq!(
            message.scope,
            Scope::Folder {
                export_id: ExportId(4),
                path: ScopePath::new(PLAYER).unwrap(),
            }
        );
        let path = tracer.join(format!("{PLAYER}/kit_boots.fmdl"));
        let [read, (error, _), part] = message.context.as_slice() else {
            panic!("{:?}", message.context);
        };
        assert_eq!(*read, ("path".to_owned(), path.display().to_string()));
        assert_eq!(error, "error");
        assert_eq!(*part, ("part".to_owned(), "boots".to_owned()));
    }

    #[test]
    fn a_portrait_that_cannot_be_read_drops_its_file_as_a_failed_processing_does() {
        let source = tracer_source();
        // The tracer holds no `Portraits/` folder.
        let task = BuildTask {
            export_id: ExportId(4),
            team_id: 792,
            kind: TaskKind::Portrait {
                player_id: 79205,
                file: tracer_file("Portraits/05.dds"),
            },
            charge: 0,
            group: None,
        };

        let files = read_files(
            &task,
            &ContentSource::new(&source, &MemoryBudget::new(1 << 30)),
        );
        let batch = task_batch(0, task, files, &context_with(&MemoryBudget::new(1 << 30)));

        let [message] = batch.messages.as_slice() else {
            panic!("{:?}", batch.messages);
        };
        assert_eq!(message.code.code, "source_read_failed");
        assert_eq!(
            message.disposition,
            Disposition::DropFile,
            "a portrait task's unit is its one file, whichever step fails"
        );
        assert_eq!(
            message.scope,
            Scope::File {
                export_id: ExportId(4),
                path: ScopePath::new("Portraits/05.dds").unwrap(),
            }
        );
    }

    /// How far a test moves a modified time: far past any file system's time granularity.
    const MOVED: Duration = Duration::from_secs(10);

    fn move_modified_time(path: &Path) {
        let listed = fs::metadata(path).unwrap().modified().unwrap();
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(listed + MOVED)
            .unwrap();
    }

    #[test]
    fn a_file_rewritten_after_the_listing_stops_the_coordinator_at_the_task_that_reads_it() {
        let temp = sandbox("coordinate_folder_changed");
        let source = ExportSource {
            path: temp.path().join("exports").join("egg Midcup Tracer"),
            ..tracer_source()
        };
        let shirt = source.path.join(format!("{PLAYER}/shirt.dds"));
        let sources = vec![listed(source)];
        // Read by the second task, the group's textures, and by the third, the portrait.
        fs::write(&shirt, b"saved over").unwrap();

        let (change, batches) = coordinated(sources, tracer_tasks());

        let indices: Vec<usize> = batches.iter().map(|batch| batch.index).collect();
        assert_eq!(indices, [0], "only the first task's batch is sent");
        assert_eq!(
            change,
            Some(SourceChange {
                export_id: ExportId(4),
                path: shirt.display().to_string(),
            })
        );
    }

    #[test]
    fn an_archive_whose_modified_time_moved_after_the_listing_sends_no_batch() {
        for name in ["egg Midcup Tracer.zip", "egg Midcup Tracer.7z"] {
            let temp = scratch("coordinate_archive_changed");
            let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/sources")
                .join(name);
            let kind = if name.ends_with(".7z") {
                SourceKind::SevenZ
            } else {
                SourceKind::Zip
            };
            let source = ExportSource {
                path: temp.path().join(name),
                kind,
                file_name: name.to_owned(),
                ..tracer_source()
            };
            fs::copy(&fixture, &source.path).unwrap();
            let archive = source.path.display().to_string();
            let sources = vec![listed(source)];
            move_modified_time(&sources[0].source.path);

            let (change, batches) = coordinated(sources, tracer_tasks());

            assert!(batches.is_empty(), "{name}: {} batches", batches.len());
            assert_eq!(
                change,
                Some(SourceChange {
                    export_id: ExportId(4),
                    path: archive,
                }),
                "{name}"
            );
        }
    }

    /// The run inputs `compile` resolves for a `sandbox` with no arguments, over `ctx`'s
    /// settings.
    fn sandbox_inputs(root: &Path, ctx: &ToolContext) -> RunInputs {
        RunInputs {
            settings: TeamCompilerSettings::default(),
            common: ctx.common(),
            hide_ids: fpc::HideIds::CONVENTION,
            teams_list: TeamsList::parse("ID\tName\n792\t/egg/\n").unwrap(),
            exports_root: root.join("exports"),
            exports: Vec::new(),
            timestamps: false,
            made_sizes: Arc::default(),
            written_menus: Arc::default(),
        }
    }

    /// The run `run` plans over `inputs`' exports for `mode`, with no game to deploy to, its
    /// tasks charging `budget` and its events going to `ctx`.
    fn planned(
        inputs: &RunInputs,
        mode: &OutputMode,
        budget: Arc<MemoryBudget>,
        ctx: &ToolContext,
    ) -> PlannedRun {
        plan(
            inputs,
            reader::discover(&inputs.exports_root, &[]).unwrap().sources,
            InstalledPaths::Unknown,
            RunOutput {
                applies_overrides: mode.applies_overrides(),
                download: None,
            },
            budget,
            RunEvents::new(ctx, false),
            ctx,
        )
        .unwrap()
    }

    #[test]
    fn a_7z_export_s_source_keeps_its_decompressed_content_into_the_planned_run() {
        // `check` lets the archive go (`check.rs`'s call), `compile` keeps it: the tasks
        // read the bytes the pass decompressed, not a second read of the archive.
        let temp = scratch("compile_7z_kept");
        let root = temp.path();
        fs::create_dir_all(root.join("exports")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/sources/egg Midcup Tracer.7z"),
            root.join("exports/egg Midcup Tracer.7z"),
        )
        .unwrap();
        let ctx = tool_context(root, "");
        let inputs = sandbox_inputs(root, &ctx);
        // A fixed cap, so the keep does not depend on the machine's free memory: the
        // fixture's archive decompresses to 365,975 bytes, under an eighth of the 2 GiB cap
        // and under the 1 GiB the cap leaves beside MIN_FREE_BUDGET.
        let budget = MemoryBudget::new(2 << 30);

        let planned = planned(&inputs, &OutputMode::Test, budget, &ctx);

        let [source] = planned.sources.as_slice() else {
            panic!("{} sources", planned.sources.len());
        };
        assert!(
            source.content.is_some(),
            "the .7z stays decompressed for its tasks"
        );
    }

    /// A never-deploying normal run's destinations in `root/output`, made ready, with
    /// `cancel` as its Cancel: its CPK is promoted to `output/4cc_99_test.cpk`.
    fn cancellable_paths(root: &Path, cancel: &Arc<RunCancel>) -> RunPaths {
        let output = root.join("output");
        deploy::prepare_output_folder(&output).unwrap();
        RunPaths {
            output_folder: output,
            savefile_path: SavefilePath::Path(root.join("save/EDIT00000000")),
            game: RunningGame {
                probe: Vec::new,
                edit_mode: EditMode::Unsaid,
            },
            cancel: Arc::clone(cancel),
        }
    }

    /// The findings of `messages` at Error or above, as `<code> (<severity>)`: what the
    /// cancel must not add to these clean exports' run, a failed read or a texture task's
    /// failure among them.
    fn errors(messages: &[Message]) -> Vec<String> {
        messages
            .iter()
            .filter(|message| message.severity >= Severity::Error)
            .map(|message| format!("{} ({:?})", message.code.code, message.severity))
            .collect()
    }

    // TC-GUI-13
    #[test]
    fn a_compile_cancelled_mid_run_writes_nothing_and_replaces_nothing() {
        // Two exports, the tracer and its copy as /co/'s, and a previous output in place.
        let temp = sandbox("compile_cancelled");
        let root = temp.path();
        crate::testing::copy_tree(
            &root.join("exports/egg Midcup Tracer"),
            &root.join("exports/co Midcup Tracer"),
        );
        let cancel = Arc::new(RunCancel::default());
        let paths = cancellable_paths(root, &cancel);
        let cpk = paths.output_folder.join("4cc_99_test.cpk");
        fs::write(&cpk, b"the previous output").unwrap();
        // Each event waits for the test to take it, so a cancel made on taking one lands
        // before the run's next event. A cap of 0 makes every task's permit wait for the
        // tasks before it to be written, so the second export's first task is still
        // waiting when the first task's `Progress` comes.
        let (events_tx, events) = crossbeam_channel::bounded(0);
        let ctx = tool_context(root, "").with_events(events_tx);
        let mut inputs = sandbox_inputs(root, &ctx);
        inputs.common.memory_cap_percent = 0.0;
        inputs.teams_list = TeamsList::parse("ID\tName\n714\t/co/\n792\t/egg/\n").unwrap();
        let layout = CpkLayout::Single {
            name: CpkStem::new("4cc_99_test").unwrap(),
            cap: 3 << 30,
        };
        let compile = thread::spawn(move || {
            let mode = OutputMode::Normal { no_deploy: true };
            run(&inputs, &layout, None, &paths, &mode, &ctx)
        });

        let mut messages = Vec::new();
        let mut stages = Vec::new();
        let mut progress = None;
        loop {
            let envelope = match events.recv_timeout(Duration::from_secs(120)) {
                Ok(envelope) => envelope,
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                    panic!("the run sent nothing for 120 s")
                }
            };
            match envelope.event {
                PipelineEvent::Progress { processed, total } => {
                    cancel.cancel();
                    progress = Some((processed, total));
                }
                PipelineEvent::Message(message) => messages.push(message),
                PipelineEvent::StageChanged { stage } => stages.push(stage),
                _ => {}
            }
        }
        compile.join().unwrap().unwrap();

        let (processed, total) = progress.expect("premise: a task was committed");
        assert!(
            processed < total,
            "the cancel stopped the tasks: {processed} of {total}"
        );
        assert_eq!(stages, ["Processing"], "a cancelled run packs nothing");
        assert_eq!(fs::read(&cpk).unwrap(), b"the previous output");
        assert_eq!(
            names_in(&root.join("output")),
            ["4cc_99_test.cpk"],
            "no new CPK, and the staging folder gone"
        );
        assert_eq!(errors(&messages), Vec::<String>::new());
        assert!(cancel.stopped_run(), "the run stopped for the cancel");
    }

    #[test]
    fn a_compile_cancelled_while_it_plans_reads_its_7z_and_writes_nothing() {
        let temp = scratch("compile_cancelled_7z");
        let root = temp.path();
        fs::create_dir_all(root.join("exports")).unwrap();
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/sources/egg Midcup Tracer.7z"),
            root.join("exports/egg Midcup Tracer.7z"),
        )
        .unwrap();
        let cancel = Arc::new(RunCancel::default());
        cancel.cancel();
        let paths = cancellable_paths(root, &cancel);
        let (events_tx, events) = unbounded();
        let ctx = tool_context(root, "").with_events(events_tx);
        let inputs = sandbox_inputs(root, &ctx);
        let layout = CpkLayout::Single {
            name: CpkStem::new("4cc_99_test").unwrap(),
            cap: 3 << 30,
        };

        run(
            &inputs,
            &layout,
            None,
            &paths,
            &OutputMode::Normal { no_deploy: true },
            &ctx,
        )
        .unwrap();

        let messages: Vec<Message> = events
            .try_iter()
            .filter_map(|envelope| match envelope.event {
                PipelineEvent::Message(message) => Some(message),
                _ => None,
            })
            .collect();
        assert_eq!(errors(&messages), Vec::<String>::new());
        assert_eq!(names_in(&root.join("output")), Vec::<String>::new());
        assert!(cancel.stopped_run(), "the run stopped for the cancel");
    }

    // TC-PLN-06
    #[test]
    fn a_file_replaced_after_planning_aborts_the_run_and_keeps_the_previous_cpk() {
        // The boots are read before any batch is committed, so nothing is staged yet; the kit
        // is read after the player's group and the portrait are, so a staged CPK may exist and
        // must be discarded.
        for (scratch_name, replaced) in [
            ("compile_boots_changed", format!("{PLAYER}/boots.fmdl")),
            ("compile_kit_changed", "Kits/g1/kit.dds".to_owned()),
        ] {
            let temp = sandbox(scratch_name);
            let root = temp.path();
            let output = root.join("output");
            deploy::prepare_output_folder(&output).unwrap();
            let layout = CpkLayout::Single {
                name: CpkStem::new("4cc_99_test").unwrap(),
                cap: 3 << 30,
            };
            let cpk = output.join("4cc_99_test.cpk");
            let ctx = tool_context(root, "");
            let inputs = sandbox_inputs(root, &ctx);
            let normal = OutputMode::Normal { no_deploy: false };
            let paths = RunPaths {
                output_folder: output.clone(),
                savefile_path: SavefilePath::Path(root.join("save/EDIT00000000")),
                game: RunningGame {
                    probe: Vec::new,
                    edit_mode: EditMode::Unsaid,
                },
                cancel: Arc::default(),
            };
            run(&inputs, &layout, None, &paths, &normal, &ctx).unwrap();
            let previous = fs::read(&cpk).unwrap();

            let (events_tx, events) = unbounded();
            let ctx = ctx.with_events(events_tx);
            let planned = planned(&inputs, &normal, run_budget(&inputs), &ctx);
            let file = root
                .join("exports")
                .join("egg Midcup Tracer")
                .join(&replaced);
            fs::write(&file, b"saved over from Blender").unwrap();
            let bins = WorkingBins::bundled(PesVersion::Pes21, &Templates::embedded());
            let worst = build(
                planned,
                bins,
                Templates::embedded(),
                &layout,
                None,
                &paths,
                &normal,
            )
            .unwrap();

            // Fatal is exit code 3: `cli.rs`'s `the_worst_severity_decides_the_exit_code`.
            assert_eq!(worst, Some(Severity::Fatal), "{replaced}");
            let mut fatal = Vec::new();
            let mut stages = Vec::new();
            for envelope in events.try_iter() {
                match envelope.event {
                    PipelineEvent::Message(message) if message.severity == Severity::Fatal => {
                        fatal.push(message);
                    }
                    PipelineEvent::StageChanged { stage } => stages.push(stage),
                    _ => {}
                }
            }
            assert_eq!(
                stages,
                Vec::<String>::new(),
                "{replaced}: no CPK is packed to be thrown away"
            );
            let [message] = fatal.as_slice() else {
                panic!("{replaced}: {fatal:?}");
            };
            assert_eq!(message.code.code, "source_changed_during_run");
            assert_eq!(message.disposition, Disposition::AbortRun);
            assert_eq!(
                message.scope,
                Scope::Export {
                    export_id: ExportId(0)
                }
            );
            assert_eq!(
                message.context,
                [("path".to_owned(), file.display().to_string())]
            );
            assert!(
                fs::read(&cpk).unwrap() == previous,
                "{replaced}: the previous CPK is kept"
            );
            assert!(!output.join(".staging").exists(), "{replaced}");
        }
    }

    #[test]
    fn the_tasks_still_queued_when_the_run_stops_are_never_processed() {
        let temp = sandbox("compile_queued_tasks");
        let root = temp.path();
        let (events_tx, events) = unbounded();
        let ctx = tool_context(root, "").with_events(events_tx);
        let mut inputs = sandbox_inputs(root, &ctx);
        inputs.common.thread_count = 1;
        let mode = OutputMode::Normal { no_deploy: true };
        let budget = MemoryBudget::new(2 << 30);
        let planned = planned(&inputs, &mode, Arc::clone(&budget), &ctx);
        assert!(
            planned.manifest.tasks.len() > 1,
            "premise: tasks are read before the kit's"
        );
        fs::write(
            root.join("exports/egg Midcup Tracer/Kits/g1/kit.dds"),
            b"saved over",
        )
        .unwrap();
        // The pool's one worker is busy until the changed kit has stopped the run, so every
        // task read before it is still queued then.
        let (release, busy) = unbounded::<()>();
        planned.pool.spawn(move || while busy.recv().is_ok() {});
        let stopped = thread::spawn(move || {
            let _release = release;
            crate::testing::poll_until_done(|| !budget.is_cancelled());
        });

        let worst = build(
            planned,
            WorkingBins::bundled(PesVersion::Pes21, &Templates::embedded()),
            Templates::embedded(),
            &CpkLayout::Single {
                name: CpkStem::new("4cc_99_test").unwrap(),
                cap: 3 << 30,
            },
            None,
            &cancellable_paths(root, &Arc::default()),
            &mode,
        )
        .unwrap();

        stopped
            .join()
            .expect("the changed kit stops the run while the worker is busy");
        assert_eq!(worst, Some(Severity::Fatal), "source_changed_during_run");
        let processed: Vec<PipelineEvent> = events
            .try_iter()
            .map(|envelope| envelope.event)
            .filter(|event| matches!(event, PipelineEvent::FolderStatus { .. }))
            .collect();
        assert_eq!(processed, Vec::new());
    }

    #[test]
    fn a_single_cpk_longer_than_the_cap_is_cpk_size_over_limit_and_one_at_the_cap_is_not() {
        let temp = scratch("compile_size_over_limit");
        let folder = temp.path();
        let name = CpkStem::new("4cc_61_midcup").unwrap();
        fs::write(folder.join("4cc_61_midcup.cpk"), vec![0; 5000]).unwrap();

        assert_eq!(
            size_over_limit(folder, &name, 4096).unwrap(),
            Some(tool_message(
                Code::CpkSizeOverLimit,
                Scope::Run,
                Disposition::Keep,
                vec![
                    ("cpk", "4cc_61_midcup.cpk".to_owned()),
                    ("size", "4.9 KiB".to_owned()),
                    ("cap", "4 KiB".to_owned()),
                ],
            ))
        );
        assert_eq!(size_over_limit(folder, &name, 5000).unwrap(), None);

        // The CPK was just written: a size that cannot be read is the error, naming it.
        let missing = CpkStem::new("4cc_62_midcup").unwrap();
        let error = size_over_limit(folder, &missing, 4096).unwrap_err();
        let path = folder.join("4cc_62_midcup.cpk");
        assert_eq!(
            error.to_string(),
            format!("cannot read the size of {}", path.display())
        );
    }

    #[test]
    fn the_refs_cpk_is_the_run_s_last_cpk_in_either_layout_and_sends_its_cpks_to_the_folder() {
        let stem = |name: &str| CpkStem::new(name).unwrap();
        let refs = stem("4cc_18_referees");
        let official = [
            "4cc_08_bins.cpk".to_owned(),
            "4cc_18_referees.cpk".to_owned(),
            "4cc_42_teams.cpk".to_owned(),
            "4cc_41_teams.cpk".to_owned(),
        ];
        let single = CpkLayout::Single {
            name: stem("4cc_99_test"),
            cap: 3 << 30,
        };
        let parts = CpkLayout::Parts {
            bins: stem("4cc_08_bins"),
            teams_stem: "teams".to_owned(),
            cap: 3 << 30,
        };

        assert_eq!(single.cpks(&official, None), [stem("4cc_99_test")]);
        assert_eq!(
            single.cpks(&official, Some(&refs)),
            [stem("4cc_99_test"), refs.clone()]
        );
        assert_eq!(
            parts.cpks(&official, Some(&refs)),
            [
                stem("4cc_08_bins"),
                stem("4cc_41_teams"),
                stem("4cc_42_teams"),
                refs.clone()
            ]
        );

        let output = Path::new("output");
        assert_eq!(
            single.promoted(output, None),
            output.join("4cc_99_test.cpk")
        );
        assert_eq!(single.promoted(output, Some(&refs)), output);
        assert_eq!(parts.promoted(output, Some(&refs)), output);
    }
}

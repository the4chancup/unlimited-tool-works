//! Validation of every export source of a run, which `check` reports and `compile` starts
//! from: each source's route, the structure pass's issues, the deep pass's content findings
//! over the export it leaves (`spec/team_compiler/pipeline.md` "2. Per-export serial steps"), the
//! identity, and the refusal of two exports of one team. The lib validates and `deep` reads
//! the contents; this schedules them on the run's worker pool, each export's outcome kept in
//! discovery order.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use aesthetics_export::{
    CanonicalListing, ExportCoverage, ExportIdentity, FileDescriptor, FileKind, FpcDirective,
    ModelFormat, ModelSuffix, ParsedAestheticsExport, PlayerFolder, PlayerIndex, PlayerSlot,
    ResolvedAestheticsExport, SharedKind, SmallMetadata, SourceError, TEAM_COLORS,
    ValidatedAestheticsExport, ValidatedRoster, ValidationContext, ValidationIssue,
    ValidationReport, common_link_name, common_link_target, is_small_metadata, is_txt_note,
    misplaced_type, model_suffix, parse_listing, read_colors_txt,
};
use anyhow::Context;
use dds_convert::VramSize;
use egui::ColorImage;
use kit_config::KitSlot;
use pes_savefile::portrait::portrait_path;
use pes_savefile::settings_toml::PlayerSettings;
use pes_version::{Engine, PesVersion};
use pipeline::{MIN_FREE_BUDGET, MemoryBudget};
use rayon::prelude::*;
use studio_core::{Disposition, ExportId, Message, Scope};
use teams_list::TeamId;
use vtree::ScopePath;

use crate::bins::installed::InstalledPaths;
use crate::bins::shared_ids::SharedIds;
use crate::bins::{KitMenu, Rgb};
use crate::check::live::rows::pictured_files;
use crate::cli::RunInputs;
use crate::deep::{self, FollowedXmls};
use crate::kit_variants::texture_variant_messages;
use crate::messages::{Code, issue_message, tool_message};
use crate::model_textures::model_texture_messages;
use crate::mtl_search::XmlMaterials;
use crate::picture;
use crate::plan::collars::export_collar;
use crate::plan::ids::{
    PlannedModelIds, assigned_shared_ids, folder_ids, shared_folders_with_no_model,
};
use crate::plan::item_rows::{check_gloves_id, conflicting_id_keys};
use crate::plan::mapped_players;
use crate::plan::patch::patch_names;
use crate::plan::roles::{
    FolderModels, ModelPackage, PlayerFile, below_common, combined_folders, common_skeleton,
    file_stem, is_read_common_file, is_user_face_xml, linked_common_files, part_source_models,
    plans_a_package, player_file, role_position, selected_common_model, shared_folders,
};
use crate::processing::{DEFAULT_ICON, listed_colors};
use crate::reader::{self, ContentSource, ExportSource, Route, Routed, SourceKind, SourceRevision};

/// Validation's outcome for the whole run.
pub(crate) struct ValidationPass {
    /// Findings about the run rather than one export (`no_exports_found`), reported
    /// before any export's.
    pub(crate) run_messages: Vec<Message>,
    /// Every source, in discovery order.
    pub(crate) sources: Vec<CheckedSource>,
}

/// One source after validation. [`shallow_check`] fills `source`, `messages`, `resolved` and
/// `parsed` alone.
pub(crate) struct CheckedSource {
    /// The source.
    pub(crate) source: ExportSource,
    /// Its findings: its route's when it was set aside, else its issues and its identity, then
    /// those that take every source of the run (`finish_sources`).
    pub(crate) messages: Vec<Message>,
    /// The export with its identity resolved; `None` when a finding dropped it.
    pub(crate) resolved: Option<ResolvedAestheticsExport>,
    /// The export as its listing parsed, before any finding dropped a part of it: the
    /// window's grid draws a dropped export's player and kit folders from it, a disabled
    /// export's and a conflicting referee export's included ([`set_aside`]). `None` for a
    /// balls export, and for a source that could not be listed or parsed. Its `metadata` holds
    /// no file's contents for a `.7z` set aside, nor after a [`shallow_check`].
    pub(crate) parsed: Option<ParsedAestheticsExport>,
    /// The valid colors of the export's root `colors.txt`, at most four (empty when no line
    /// gives one); `None` when the export has no such file, is a referee export, or a
    /// finding dropped it before its identity was resolved. Read only beside `resolved`.
    pub(crate) team_colors: Option<Vec<Rgb>>,
    /// The menu colors and menu icon the check knows of the export's kits, by slot:
    ///
    /// - a kit in `resolved` is there when its `colors.txt` gives two colors (`kit_menus`);
    /// - one a finding dropped is there, in the window's check alone, when the bins a compile
    ///   would build on hold an entry for it (`InstalledKits::add_dropped_menus`).
    ///
    /// Empty when the export is a referee export, or a finding dropped it before its identity
    /// was resolved. Read only beside `resolved`.
    pub(crate) kit_menus: BTreeMap<KitSlot, KitMenu>,
    /// The text of the root `notes.txt` validation kept, its BOM removed; `None` when the
    /// export has no such note or a finding dropped it before its identity was resolved.
    pub(crate) notes: Option<String>,
    /// The export paths of the models the deep pass found the hand auto-split may take apart
    /// (`deep::ContentPass::hand_weighted`), which planning reads;
    /// empty when the deep pass did not run. Read only beside `resolved`.
    pub(crate) hand_weighted: BTreeSet<ScopePath>,
    /// The export paths of the FMDLs the deep pass found holding a metal material
    /// (`deep::ContentPass::metal_models`), which planning reads for the template environment
    /// map on PES 15-17; empty when the deep pass did not run. Read only beside `resolved`.
    pub(crate) metal_models: BTreeSet<ScopePath>,
    /// What the members' `face.xml` files say of the materials of their folders' models on PES 18-21
    /// (`deep::FollowedXmls::materials`), which planning gives the tasks converting them; empty
    /// on PES 15-17 and when the deep pass did not run. Read only beside `resolved`.
    pub(crate) xml_materials: XmlMaterials,
    /// The export paths of the model folders the deep pass found showing the team's kit
    /// (`deep::ContentPass::shows_kit`), which planning reads for the star rating of a player
    /// whose body is hidden; empty when the deep pass did not run. Read only beside `resolved`.
    pub(crate) shows_kit: BTreeSet<ScopePath>,
    /// The collar the export keeps of its `Collars/` files, with the stock collar it replaces
    /// (`claim_collars`). Read only beside `resolved`.
    pub(crate) collar: Option<(FileDescriptor, u8)>,
    /// Each player folder's settings, its `settings.toml` joined with its
    /// `ingame_face.toml`'s keys, by folder path (`deep::ContentPass::settings`), which planning resolves the compiled players' patch
    /// entries from; empty when the deep pass did not run. Read only beside `resolved`.
    pub(crate) settings: BTreeMap<ScopePath, PlayerSettings>,
    /// The player folders whose `settings.toml` or `ingame_face.toml` was refused
    /// (`deep::ContentPass::settings_refused`), which planning gives their players no
    /// `[appearance]` in the patch; empty when the deep pass did not run. Read only
    /// beside `resolved`.
    pub(crate) settings_refused: BTreeSet<ScopePath>,
    /// Each file the deep pass read whose bytes give a size in the game's video memory,
    /// by its export path, with that size (`deep::ContentPass::vram`), a picture's the one
    /// of the texture a compile made of it once one has (`RunInputs::made_sizes`); `None`
    /// when the deep pass did not run, as in a [`shallow_check`]. Read for a dropped export
    /// too: its row's label and cells still carry their VRAM sizes.
    pub(crate) vram: Option<BTreeMap<ScopePath, VramSize>>,
    /// What the source looked like when it was listed, which `compile` checks its tasks'
    /// reads against; `None` when routing or the listing's parse set the source aside.
    /// `check` carries it and does nothing with it.
    pub(crate) revision: Option<SourceRevision>,
    /// The source kept open from its check for its tasks: a `.7z` `keeps_archive` admits,
    /// decompressed and holding its permit, so the coordinator reads the tasks' files out of
    /// the same buffer; `None` for a folder or a `.zip` (opened cheaply by the coordinator),
    /// for a `.7z` not kept, and when no compile follows the check.
    pub(crate) content: Option<ContentSource>,
    /// The pictures the grid's detail window shows of a `.7z` (`rows::pictured_files`), by the
    /// file's `source` path; one that could not be read or decoded is not in it. `None` for a
    /// folder or a `.zip`, whose files the window reads itself, for a `.7z` its check did not
    /// decompress, and when the check is not the window's.
    pub(crate) pictures: Option<BTreeMap<String, Arc<ColorImage>>>,
}

/// What a caller of the check has done with each `.7z` once it is checked.
#[derive(Clone, Copy)]
pub(crate) enum AfterCheck {
    /// Let go: the `check` command.
    LetGo,
    /// Kept decompressed for its tasks when `keeps_archive` admits it: `compile`.
    KeepForTasks,
    /// Its pictures read out of it (`CheckedSource::pictures`), then let go: the window.
    ReadPictures,
}

/// The run's memory budget, at the share of the available memory the settings give.
pub(crate) fn run_budget(inputs: &RunInputs) -> Arc<MemoryBudget> {
    MemoryBudget::new(pipeline::memory_cap(f64::from(
        inputs.common.memory_cap_percent,
    )))
}

/// The run's worker pool, of the `thread_count` the settings give (every logical core but one
/// when it is 0): validation's parallel work runs on it, then `compile`'s tasks.
pub(crate) fn run_pool(inputs: &RunInputs) -> anyhow::Result<rayon::ThreadPool> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(pipeline::thread_count_detect(inputs.common.thread_count))
        .build()
        .context("cannot start the worker threads")
}

/// Validation of all of the run's `sources` (`reader::discover`'s): each one routed on `pool`,
/// then checked (`check_routed`), and the findings about the run (`run_findings`).
pub(crate) fn validation_pass(
    inputs: &RunInputs,
    sources: Vec<ExportSource>,
    installed: &InstalledPaths,
    budget: &Arc<MemoryBudget>,
    pool: &rayon::ThreadPool,
    after_check: AfterCheck,
) -> anyhow::Result<ValidationPass> {
    let run_messages = run_findings(inputs, &sources);
    let routed = pool.install(|| reader::route(sources));
    Ok(ValidationPass {
        run_messages,
        sources: check_routed(inputs, installed, routed, budget, pool, after_check),
    })
}

/// The findings about the run rather than one export: `no_exports_found` when discovery gave
/// no source at all.
pub(crate) fn run_findings(inputs: &RunInputs, sources: &[ExportSource]) -> Vec<Message> {
    // Every `--export` path yields a source, so no source at all means the root's scan found
    // none.
    if !sources.is_empty() {
        return Vec::new();
    }
    vec![tool_message(
        Code::NoExportsFound,
        Scope::Run,
        Disposition::Keep,
        vec![("folder", inputs.exports_root.display().to_string())],
    )]
}

/// Runs the structure pass, the deep pass and identity on each of `routed` headed for
/// validation, on `pool`; a `.7z` export is read once for both passes, charged to `budget`, and
/// then let go or kept as `after_check` says. A texture `.common` link may name a texture of the
/// team's Common output that one of the `installed` CPKs holds. The same paths say which player
/// slots already have an installed portrait. Then come the rules that look past one export
/// (`finish_sources`): the exports of one team refuse each other, and only the first of those
/// replacing a stock collar keeps it. So a caller that gives some of the exports alone gives
/// every export of their teams and, when one holds a collar, every export that holds one.
pub(crate) fn check_routed(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: Vec<Routed>,
    budget: &Arc<MemoryBudget>,
    pool: &rayon::ThreadPool,
    after_check: AfterCheck,
) -> Vec<CheckedSource> {
    let mut sources =
        pool.install(|| check_sources(inputs, installed, routed, budget, after_check));
    finish_sources(&mut sources, inputs.common.pes_version.engine());
    sources
}

/// `duplicate_aesthetics_export` on each export of a team that two or more of `sources`
/// resolve to, naming the team's ID and every one of those exports in export order, and none
/// of them compiled. Only an export whose identity resolved to a team counts: one a finding
/// dropped before has no team to conflict over, and a referee export has
/// `multiple_ref_exports`.
pub(crate) fn refuse_duplicate_teams(sources: &mut [CheckedSource]) {
    let mut by_team: BTreeMap<TeamId, Vec<usize>> = BTreeMap::new();
    for (index, checked) in sources.iter().enumerate() {
        if let Some(ResolvedAestheticsExport {
            identity: ExportIdentity::Team { id, .. },
            ..
        }) = &checked.resolved
        {
            by_team.entry(*id).or_default().push(index);
        }
    }
    for (id, indices) in by_team {
        if indices.len() < 2 {
            continue;
        }
        let exports: Vec<&str> = indices
            .iter()
            .map(|&index| sources[index].source.file_name.as_str())
            .collect();
        let exports = exports.join(", ");
        for index in indices {
            let checked = &mut sources[index];
            checked.messages.push(tool_message(
                Code::DuplicateAestheticsExport,
                Scope::Export {
                    export_id: checked.source.export_id,
                },
                Disposition::DropExport,
                vec![("id", id.to_string()), ("exports", exports.clone())],
            ));
            checked.resolved = None;
            // A refused export has no task, so a `.7z` kept for its tasks goes now.
            checked.content = None;
        }
    }
}

/// The rules that take every source of the run. The duplicate rule goes first: a refused export
/// claims no collar.
fn finish_sources(sources: &mut [CheckedSource], engine: Engine) {
    refuse_duplicate_teams(sources);
    claim_collars(sources, engine);
}

/// Each team export's collar, claimed in the sources' order (`export_collar`), so the earlier
/// export keeps one that two replace.
fn claim_collars(sources: &mut [CheckedSource], engine: Engine) {
    let mut claimed: BTreeMap<u8, String> = BTreeMap::new();
    for checked in sources {
        let Some(resolved) = &checked.resolved else {
            continue;
        };
        if !matches!(resolved.identity, ExportIdentity::Team { .. }) {
            continue;
        }
        let export = &resolved.export;
        checked.collar = export_collar(
            checked.source.export_id,
            &export.export_display_name,
            &export.collars,
            engine,
            &mut claimed,
            &mut checked.messages,
        );
    }
}

/// Each source through `check_source` with its route, returned in discovery order: the
/// folder and `.zip` sources in parallel, then the `.7z` sources one after another, each
/// let go or kept as `after_check` says before the next is checked.
fn check_sources(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: Vec<Routed>,
    budget: &Arc<MemoryBudget>,
    after_check: AfterCheck,
) -> Vec<CheckedSource> {
    // Not one parallel iterator over every source: a `.7z`'s check waits for its whole-archive
    // permit, and a worker waiting on its own export's parallel checks takes other work. A
    // `.7z` check started that way can wait for the permit of a `.7z` export suspended below
    // it on the same thread, which never resumes. A folder's or a zip's check never waits for
    // memory, so those run in parallel; the `.7z` ones run in turn, once the others are done.
    let (in_turn, in_parallel): (Vec<_>, Vec<_>) =
        routed
            .into_iter()
            .enumerate()
            .partition(|(_, routed)| match routed.source.kind {
                SourceKind::SevenZ => true,
                SourceKind::Folder | SourceKind::Zip => false,
            });
    let mut checked: Vec<(usize, CheckedSource)> = in_parallel
        .into_par_iter()
        .map(|(index, routed)| (index, check_source(inputs, installed, routed, budget)))
        .collect();
    // Every `.7z`'s size, known from its listing before any is checked: the keep rule leaves
    // room for the largest of the others.
    let sizes: Vec<usize> = in_turn
        .iter()
        .map(|(_, routed)| match &routed.route {
            Route::Validate { decompressed, .. } => *decompressed,
            Route::Unreadable(_)
            | Route::Disabled(_)
            | Route::Balls
            | Route::ConflictingRefs(_) => 0,
        })
        .collect();
    // Decided here, in the order the `.7z` exports are checked, and before the next one's
    // check: an archive not kept is let go at once, so the next check's whole-archive acquire
    // never waits on a buffer no task will read.
    let mut kept = 0;
    for (position, (index, routed)) in in_turn.into_iter().enumerate() {
        let mut outcome = check_source(inputs, installed, routed, budget);
        let held = outcome.content.as_ref().map_or(0, ContentSource::held);
        let keep = match after_check {
            AfterCheck::LetGo => false,
            AfterCheck::KeepForTasks => {
                let others = largest_other(&sizes, position);
                // An export a finding dropped has no task to read the archive for.
                outcome.resolved.is_some() && keeps_archive(held, kept, budget.cap(), others)
            }
            AfterCheck::ReadPictures => {
                // Read here, since the archive is let go before `finish_sources` can refuse the
                // export. One the check read nothing of holds no bytes, and is not decompressed
                // for its pictures alone.
                if let Some(content) = outcome.content.as_ref().filter(|_| held > 0) {
                    outcome.pictures = Some(read_pictures(&outcome, content));
                }
                false
            }
        };
        if keep {
            kept += held;
        } else {
            outcome.content = None;
        }
        checked.push((index, outcome));
    }
    checked.sort_by_key(|(index, _)| *index);
    checked.into_iter().map(|(_, checked)| checked).collect()
}

/// The pictures the boxes of `checked`'s row name (`pictured_files`), read out of `content` and
/// decoded in parallel, by the file's `source` path. One that cannot be read or decoded is left
/// out.
fn read_pictures(
    checked: &CheckedSource,
    content: &ContentSource,
) -> BTreeMap<String, Arc<ColorImage>> {
    pictured_files(checked)
        .into_par_iter()
        .filter_map(|path| {
            let image = content
                .read(&path)
                .map_err(|failure| anyhow::anyhow!(failure.error))
                .and_then(|bytes| picture::image(&path, &bytes));
            match image {
                Ok(image) => Some((path, Arc::new(image))),
                Err(error) => {
                    log::debug!("{}: {path}: {error:#}", checked.source.file_name);
                    None
                }
            }
        })
        .collect()
}

/// Whether `compile` keeps a solid `.7z` export of `size` decompressed bytes from its check to
/// its tasks, with `kept` bytes of archives already kept, on a budget of `cap`, when the
/// largest of the run's other `.7z` exports decompresses to `largest_other` bytes
/// (`spec/libs/pipeline.md` "What a solid `.7z` is charged"): when it is at most an eighth of the
/// cap and, with it kept, the cap leaves free of kept archives at least `MIN_FREE_BUDGET` and
/// at least `largest_other`.
///
/// The eighth keeps the small exports a midcup compiles from archives and leaves a large one
/// to a second decompression. The floor leaves the tasks room to run: a task's charges do not
/// wait for room, and kept archives filling the budget would stall the tasks that release
/// them. The `largest_other` clause exists because `acquire` waits where `charge` does not,
/// and a kept permit is released only when the coordinator reaches its source: a later
/// check's whole-archive acquire, or an earlier source's in the coordinator, that needs more
/// than the kept archives leave would wait forever. An archive over the cap acquires only on
/// an empty budget, so with one in the run nothing is kept.
fn keeps_archive(size: usize, kept: usize, cap: usize, largest_other: usize) -> bool {
    // A sum past `usize` (a 32-bit host only) is over the cap, never a wrap into a keep.
    size <= cap / 8
        && kept
            .checked_add(size)
            .is_some_and(|total| total <= cap.saturating_sub(MIN_FREE_BUDGET.max(largest_other)))
}

/// The largest of `sizes` but the one at `index`; 0 when there is no other. Counting the
/// archives already kept too is conservative (each holds its bytes already) and needs no
/// record of which ones are.
fn largest_other(sizes: &[usize], index: usize) -> usize {
    sizes
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .map(|(_, size)| *size)
        .max()
        .unwrap_or(0)
}

/// One source through its route, the structure pass, the deep pass and identity. The small
/// metadata and the deep pass's files are read through one `ContentSource`, so a `.7z` is
/// decompressed once for both passes, under one permit; a `.7z`'s source comes back in
/// `content` for the caller to read its pictures from, keep for its tasks or let go.
fn check_source(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: Routed,
    budget: &Arc<MemoryBudget>,
) -> CheckedSource {
    let Routed {
        source,
        route,
        revision,
    } = routed;
    let export = Scope::Export {
        export_id: source.export_id,
    };
    let listing = match route {
        Route::Unreadable(failure) => {
            return skipped(
                source,
                Code::ExportExtractFailed,
                vec![("path", failure.path), ("error", failure.error)],
            );
        }
        Route::Disabled(listing) => {
            return set_aside(source, Code::ExportDisabled, listing, budget);
        }
        Route::Balls => return skipped(source, Code::ExportBallsSkipped, vec![]),
        Route::ConflictingRefs(listing) => {
            return set_aside(source, Code::MultipleRefExports, listing, budget);
        }
        Route::Validate { listing, .. } => listing,
    };

    let content = ContentSource::new(&source, budget);
    let metadata = content.read_metadata(&listing);
    let parsed = match parse_listing(listing, metadata) {
        Ok(parsed) => parsed,
        Err(error) => {
            let (path, error) = match error {
                SourceError::Path { path, error } => (path, error.to_string()),
                SourceError::Collision { path, error } => (path, error.to_string()),
            };
            return skipped(
                source,
                Code::ExportExtractFailed,
                vec![("path", path), ("error", error)],
            );
        }
    };
    let StructurePass {
        mut report,
        context,
        installed_stems,
    } = structure_pass(inputs, installed, parsed);
    // The members' `face.xml` files choose on PES 18-21 what the deep pass reads, so they are
    // followed first, and it runs on the export without what they leave out.
    let FollowedXmls {
        findings: mut content_findings,
        materials: xml_materials,
        followed: followed_xmls,
        links,
    } = match &report.validated {
        Some(validated) => deep::follow_xmls(validated, &content, inputs.common.pes_version),
        None => FollowedXmls::default(),
    };
    if !content_findings.is_empty() || !links.is_empty() {
        FollowedXmls::add_links(links, &mut report.parsed.draft);
        report = report.with_content_findings(content_findings.clone(), &context);
    }
    // The deep pass reads only what the structure pass kept; its findings derive the report
    // again, so they drop, cascade and pass through as the structure pass's own do.
    let mut hand_weighted = BTreeSet::new();
    let mut metal_models = BTreeSet::new();
    let mut shows_kit = BTreeSet::new();
    let mut settings = BTreeMap::new();
    let mut settings_refused = BTreeSet::new();
    let mut vram = None;
    let mut used_textures = BTreeMap::new();
    if let Some(validated) = &report.validated {
        let pass = deep::content_findings(
            validated,
            &content,
            inputs.common.pes_version,
            &xml_materials,
            installed_stems.clone(),
            context.pass_through,
        );
        hand_weighted = pass.hand_weighted;
        metal_models = pass.metal_models;
        shows_kit = pass.shows_kit;
        settings = pass.settings;
        settings_refused = pass.settings_refused;
        vram = Some(inputs.made_sizes.settled(pass.vram));
        used_textures = pass.used_textures;
        if !pass.findings.is_empty() {
            // The report is derived from the parsed export each time, so the xmls' findings go in
            // again: without them the files they drop would be back.
            content_findings.extend(pass.findings);
            report = report.with_content_findings(content_findings, &context);
        }
    }
    FollowedXmls::remove_links(&followed_xmls, &mut report.parsed.draft);
    let team_colors = report
        .validated
        .as_ref()
        .and_then(|validated| team_colors(validated, &content));
    let notes = report
        .validated
        .as_ref()
        .and_then(|validated| notes(validated, &content));
    let kit_menus = report
        .validated
        .as_ref()
        .map(|validated| kit_menus(validated, &content))
        .unwrap_or_default();
    // Nothing past the deep pass reads the source. A folder or a zip is let go now: its tasks
    // open it again cheaply. A `.7z` is returned for the caller, which holds its buffer and
    // permit through identity too, a few microseconds.
    let content = match source.kind {
        SourceKind::SevenZ => Some(content),
        SourceKind::Folder | SourceKind::Zip => None,
    };
    let (mut messages, identified) =
        issues_and_identity(inputs, &report.issues, report.validated, source.export_id);
    let (version, export_id) = (inputs.common.pes_version, source.export_id);
    let resolved = identified.and_then(|resolved| {
        messages.extend(kit_colors_messages(&resolved, &kit_menus, export_id));
        messages.extend(model_name_messages(
            &resolved,
            version,
            export_id,
            &hand_weighted,
            &followed_xmls,
        ));
        messages.extend(model_texture_messages(
            &resolved,
            version,
            export_id,
            &hand_weighted,
            &used_textures,
            installed_stems.as_ref(),
        ));
        messages.extend(texture_variant_messages(
            &resolved,
            version,
            export_id,
            &hand_weighted,
        ));
        messages.extend(no_model_messages(
            &resolved,
            version,
            export_id,
            &hand_weighted,
        ));
        messages.extend(settings_id_messages(
            &resolved,
            version,
            export_id,
            &settings,
            &hand_weighted,
        ));
        messages.extend(fpc_settings_messages(
            &resolved,
            version,
            export_id,
            &mut settings,
            &hand_weighted,
            inputs.hide_ids,
        ));
        messages.extend(settings_name_messages(
            &resolved, version, export_id, &settings,
        ));
        // The team's shared-IDs record the installed CPKs hold, which a `Midcup`
        // export's folders keep their IDs from and its `shared_ids_unrecorded` reads.
        let record = match &resolved.identity {
            ExportIdentity::Team { id, .. } => installed.shared_ids(id.get()),
            ExportIdentity::Referees => None,
        };
        let exhausted = pool_messages(&resolved, version, &export, &hand_weighted, record);
        if exhausted.is_empty() {
            messages.extend(unrecorded_message(
                &resolved,
                version,
                &export,
                &hand_weighted,
                record,
            ));
            Some(resolved)
        } else {
            messages.extend(exhausted);
            None
        }
    });
    CheckedSource {
        source,
        messages,
        resolved,
        parsed: Some(report.parsed),
        team_colors,
        kit_menus,
        notes,
        hand_weighted,
        metal_models,
        xml_materials,
        shows_kit,
        collar: None,
        settings,
        settings_refused,
        vram,
        revision,
        content,
        pictures: None,
    }
}

/// What the structure pass gives.
struct StructurePass {
    report: ValidationReport,
    /// What the pass was run with, to derive the report again from the deep pass's findings.
    context: ValidationContext,
    /// `installed_common_stems` for the export's team: computed once, since the pass's texture
    /// links, the deep pass's `.mtl` paths and the FMDL texture check all look in them.
    installed_stems: Option<BTreeSet<String>>,
}

/// The structure pass over `parsed`, which reads no file of the export.
fn structure_pass(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    parsed: ParsedAestheticsExport,
) -> StructurePass {
    let team_id = team_id(inputs, &parsed);
    let installed_stems = installed_common_stems(inputs, installed, team_id);
    let context = ValidationContext {
        version: inputs.common.pes_version,
        strict_file_type_check: inputs.settings.strict_file_type_check,
        pass_through: inputs.settings.pass_through,
        installed_common_textures: installed_link_textures(inputs, installed_stems.as_ref()),
        installed_portrait_slots: installed_portrait_slots(inputs, installed, team_id),
        team_id,
    };
    StructurePass {
        report: parsed.validate(&context),
        context,
        installed_stems,
    }
}

/// The messages of `issues`, then the one the identity of `validated` gives:
/// `export_identified`, with the export resolved, or `team_name_unknown`. There is neither when
/// an issue dropped the export (`validated` is `None`), and that issue is among the messages.
fn issues_and_identity(
    inputs: &RunInputs,
    issues: &[ValidationIssue],
    validated: Option<ValidatedAestheticsExport>,
    export_id: ExportId,
) -> (Vec<Message>, Option<ResolvedAestheticsExport>) {
    let strict = inputs.settings.strict_file_type_check;
    let export = Scope::Export { export_id };
    let mut messages: Vec<Message> = issues
        .iter()
        .map(|issue| issue_message(issue, export_id, strict))
        .collect();
    let Some(validated) = validated else {
        return (messages, None);
    };
    match validated.resolve_identity(&inputs.teams_list) {
        Ok(resolved) => {
            messages.push(identified_message(export, &resolved.identity));
            (messages, Some(resolved))
        }
        Err(error) => {
            messages.push(tool_message(
                Code::TeamNameUnknown,
                export,
                Disposition::DropExport,
                vec![("team_name", error.team_name.as_str().to_owned())],
            ));
            (messages, None)
        }
    }
}

/// The check of `routed` from its listing alone: the structure pass and the identity, with no
/// file of the export opened. The window shows it for a `.7z` until `check_routed` has
/// decompressed the archive. `None` for an export not headed for validation, for a listing that
/// does not parse, and for an export with a roster file, since only that file says which player
/// each folder is.
pub(crate) fn shallow_check(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: &Routed,
) -> Option<CheckedSource> {
    let Route::Validate { listing, .. } = &routed.route else {
        return None;
    };
    // Given as empty files, not left out: a file left out is reported as one that cannot be
    // read, and an empty `notes.txt` is not reported.
    let files = listing
        .entries
        .iter()
        .filter(|entry| is_small_metadata(&entry.path))
        .map(|entry| (entry.path.clone(), Ok(Vec::new())))
        .collect();
    let parsed = parse_listing(listing.clone(), SmallMetadata { files }).ok()?;
    if parsed.raw_roster.is_some() {
        return None;
    }
    Some(structure_check(
        inputs,
        installed,
        routed.source.clone(),
        parsed,
    ))
}

/// The structure pass and the identity of `source`, listed as `parsed`.
fn structure_check(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    source: ExportSource,
    parsed: ParsedAestheticsExport,
) -> CheckedSource {
    let report = structure_pass(inputs, installed, parsed).report;
    let (messages, resolved) =
        issues_and_identity(inputs, &report.issues, report.validated, source.export_id);
    CheckedSource {
        messages,
        resolved,
        parsed: Some(report.parsed),
        ..unfilled(source)
    }
}

/// The check of `routed` as far as its players' settings: the structure pass and the identity, then
/// the `settings` and `settings_refused` that a compile plans with, read as the deep pass reads
/// them and with the markers' presets applied. Of the export's files it reads the small metadata
/// and those settings, a `.7z` decompressed for them under `budget`. `None` for an export not
/// headed for validation, and for a listing that does not parse.
pub(crate) fn settings_check(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    routed: Routed,
    budget: &Arc<MemoryBudget>,
) -> Option<CheckedSource> {
    let Route::Validate { listing, .. } = routed.route else {
        return None;
    };
    let content = ContentSource::new(&routed.source, budget);
    let metadata = content.read_metadata(&listing);
    let parsed = parse_listing(listing, metadata).ok()?;
    let mut checked = structure_check(inputs, installed, routed.source, parsed);
    if let Some(resolved) = &checked.resolved {
        for player in mapped_players(&resolved.export) {
            let joined = deep::joined_settings(&content, player, inputs.common.pes_version);
            if joined.refused {
                checked.settings_refused.insert(player.path.clone());
            }
            if let Some(settings) = joined.settings {
                checked.settings.insert(player.path.clone(), settings);
            }
            apply_marker(player, &mut checked.settings, inputs.hide_ids);
        }
    }
    Some(checked)
}

/// `source` skipped whole, with `code` and its `context` as its one finding: the catalog
/// consequence of every route but `Validate`, and of a listing that does not parse.
fn skipped(
    source: ExportSource,
    code: Code,
    context: Vec<(&'static str, String)>,
) -> CheckedSource {
    let export = Scope::Export {
        export_id: source.export_id,
    };
    CheckedSource {
        messages: vec![tool_message(code, export, Disposition::DropExport, context)],
        ..unfilled(source)
    }
}

/// `source` with no finding and nothing read of it.
fn unfilled(source: ExportSource) -> CheckedSource {
    CheckedSource {
        source,
        messages: Vec::new(),
        resolved: None,
        parsed: None,
        team_colors: None,
        kit_menus: BTreeMap::new(),
        notes: None,
        hand_weighted: BTreeSet::new(),
        metal_models: BTreeSet::new(),
        xml_materials: XmlMaterials::new(),
        shows_kit: BTreeSet::new(),
        collar: None,
        settings: BTreeMap::new(),
        settings_refused: BTreeSet::new(),
        vram: None,
        revision: None,
        content: None,
        pictures: None,
    }
}

/// `source` skipped with `code`, its `listing` parsed all the same for the grid to draw its
/// cells. A listing that does not parse gives no cell, and is not reported: the source keeps
/// its one finding. A folder's and a `.zip`'s small metadata is read, whose roster says which
/// slot each player folder has. A `.7z`'s is not, since reading it decompresses the whole
/// archive: one that holds a roster file shows no player cell.
fn set_aside(
    source: ExportSource,
    code: Code,
    listing: CanonicalListing,
    budget: &Arc<MemoryBudget>,
) -> CheckedSource {
    let metadata = match source.kind {
        SourceKind::Folder | SourceKind::Zip => {
            ContentSource::new(&source, budget).read_metadata(&listing)
        }
        SourceKind::SevenZ => SmallMetadata {
            files: BTreeMap::new(),
        },
    };
    CheckedSource {
        parsed: parse_listing(listing, metadata).ok(),
        ..skipped(source, code, vec![])
    }
}

/// The ID of `parsed`'s team, read from the teams list before validation resolves the
/// identity; `None` for an export with none (a referee export, a team the list does not hold,
/// a name with no team token).
fn team_id(inputs: &RunInputs, parsed: &ParsedAestheticsExport) -> Option<TeamId> {
    parsed
        .draft
        .team_name
        .as_ref()
        .and_then(|name| inputs.teams_list.id_of(name))
}

/// The textures of `installed_stems` (`installed_common_stems`) the export's texture `.common`
/// links may name: a midcup export ships a changed player whose links point at Common textures
/// compiled on an earlier day. Empty when there are no such stems, and for a pre-Fox target,
/// where an installed Common texture does not satisfy a link yet.
fn installed_link_textures(
    inputs: &RunInputs,
    installed_stems: Option<&BTreeSet<String>>,
) -> BTreeSet<String> {
    match inputs.common.pes_version.engine() {
        Engine::Fox => installed_stems.cloned().unwrap_or_default(),
        Engine::PreFox => BTreeSet::new(),
    }
}

/// The stems, folded, of the textures the `installed` CPKs hold in the Common output of team
/// `team_id` for the run's target, which the deep pass looks a `.mtl`'s Common path up in
/// (`deep::content_findings`) and the FMDL texture check an FMDL's (`model_texture_messages`);
/// `None` when the lookup cannot be made or the export has no team ID, so a texture not in the
/// export may still be installed.
fn installed_common_stems(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    team_id: Option<TeamId>,
) -> Option<BTreeSet<String>> {
    let team_id = team_id?;
    match installed {
        InstalledPaths::Unknown => None,
        InstalledPaths::Known(_) => {
            Some(installed.common_texture_stems(inputs.common.pes_version.engine(), team_id.get()))
        }
    }
}

/// Team `team_id`'s slots whose portrait the `installed` CPKs already hold, at the path the
/// run's version gives it. A `Midcup` player with no portrait is reported only when his slot
/// is not among them. `None` when the lookup cannot be made or the export has no team ID: a
/// portrait not in the export may still be installed.
fn installed_portrait_slots(
    inputs: &RunInputs,
    installed: &InstalledPaths,
    team_id: Option<TeamId>,
) -> Option<BTreeSet<PlayerSlot>> {
    let team_id = team_id?;
    match installed {
        InstalledPaths::Unknown => None,
        InstalledPaths::Known(_) => Some(
            (1..=23)
                .filter_map(PlayerSlot::new)
                .filter(|slot| {
                    installed.holds(&portrait_path(
                        inputs.common.pes_version,
                        slot.player_id(team_id),
                    ))
                })
                .collect(),
        ),
    }
}

/// The valid colors of `export`'s root `colors.txt`, read from `content`, or `None` when the
/// export has none. A referee export has no `TeamColor.bin` record, so its file is not read.
/// The deep pass has already reported the file's refused lines, and a read that failed there
/// removed the file from `export`, so nothing is reported here; a read that fails only now is
/// logged and gives no color: the file exists, so it must not be reported as missing.
fn team_colors(export: &ValidatedAestheticsExport, content: &ContentSource) -> Option<Vec<Rgb>> {
    if export.team_name.is_referees() {
        return None;
    }
    let file = export.root.team_colors.as_ref()?;
    match content.read(file.source.as_str()) {
        Ok(bytes) => Some(read_colors_txt(&bytes, TEAM_COLORS).colors),
        Err(failure) => {
            log::debug!(
                "{}: the team colors cannot be read again: {}",
                failure.path,
                failure.error
            );
            Some(Vec::new())
        }
    }
}

/// Each kit of `export`'s menu colors and menu icon, by slot: the two colors its
/// `colors.txt`, read from `content`, gives (`listed_colors`), and the number of its
/// `icon_<N>` marker, the default 3 without one. A kit with no `colors.txt`, or one
/// giving fewer than two colors, is not in the map: what the kit's `UniColor.bin` entry
/// writes then is `processing::kit`'s choice. A referee export has no team record, so
/// its kits' files are not read. The deep pass has already reported the file's refused
/// lines, and a read that failed there removed the file from `export`, so nothing is
/// reported here; a read that fails only now is logged and the kit is left out.
fn kit_menus(
    export: &ValidatedAestheticsExport,
    content: &ContentSource,
) -> BTreeMap<KitSlot, KitMenu> {
    if export.team_name.is_referees() {
        return BTreeMap::new();
    }
    let mut menus = BTreeMap::new();
    for (slot, kit) in &export.kits.kits {
        let Some(file) = &kit.colors else { continue };
        let bytes = match content.read(file.source.as_str()) {
            Ok(bytes) => bytes,
            Err(failure) => {
                log::debug!(
                    "{}: the kit colors cannot be read again: {}",
                    failure.path,
                    failure.error
                );
                continue;
            }
        };
        if let Some(colors) = listed_colors(&bytes) {
            menus.insert(
                *slot,
                KitMenu {
                    colors,
                    icon: kit.icon.unwrap_or(DEFAULT_ICON),
                },
            );
        }
    }
    menus
}

/// `kit_colors_missing` on each kit of a `Full` team export that neither lists two colors
/// (`kit_menus`) nor has a main texture to take them from. A main texture that gives none is the
/// kit's task's to report, which decodes it.
fn kit_colors_messages(
    resolved: &ResolvedAestheticsExport,
    kit_menus: &BTreeMap<KitSlot, KitMenu>,
    export_id: ExportId,
) -> Vec<Message> {
    let export = &resolved.export;
    match (&resolved.identity, export.coverage) {
        (ExportIdentity::Team { .. }, ExportCoverage::Full) => {}
        (ExportIdentity::Referees, _) | (_, ExportCoverage::Midcup) => return Vec::new(),
    }
    export
        .kits
        .kits
        .iter()
        .filter(|(slot, kit)| {
            !kit_menus.contains_key(slot)
                && !kit.textures.iter().any(|texture| texture.stem == "kit")
        })
        .map(|(_, kit)| {
            tool_message(
                Code::KitColorsMissing,
                Scope::Folder {
                    export_id,
                    path: kit.path.clone(),
                },
                Disposition::Keep,
                vec![],
            )
        })
        .collect()
}

/// The text of `export`'s root `notes.txt`, read from `content`, its BOM removed, or `None`
/// when validation kept no note. Validation has reported the file and dropped one that is not
/// UTF-8 or holds only whitespace; a read that fails only now is logged and gives no note.
fn notes(export: &ValidatedAestheticsExport, content: &ContentSource) -> Option<String> {
    let file = export.root.notes.as_ref()?;
    let bytes = match content.read(file.source.as_str()) {
        Ok(bytes) => bytes,
        Err(failure) => {
            log::debug!(
                "{}: the notes cannot be read again: {}",
                failure.path,
                failure.error
            );
            return None;
        }
    };
    match String::from_utf8(bytes) {
        Ok(text) => match text.strip_prefix('\u{feff}') {
            Some(without_bom) => Some(without_bom.to_owned()),
            None => Some(text),
        },
        Err(error) => {
            log::debug!(
                "{}: the notes are no longer UTF-8: {error}",
                file.path.as_str()
            );
            None
        }
    }
}

/// `boots_id_pool_exhausted` and `gloves_id_pool_exhausted`, each when its kind's folders
/// taking a shared id need more of the team's block's shared ids than it holds
/// (`assigned_shared_ids` over `folder_ids`' `shared`; a folder one slot links plainly takes
/// his exclusive id, which is no entry of the pool), naming the count. The export is dropped
/// (TC-MOD-06). A `Midcup` export's folders are counted with the
/// `record` the installed CPKs hold, a `Full` export's from the export alone. A referee
/// export has no block: its ids are its slots' (`k99NN`). `hand_weighted` is the deep pass's,
/// as planning counts the folders with it (`folder_ids`).
fn pool_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export: &Scope,
    hand_weighted: &BTreeSet<ScopePath>,
    record: Option<&SharedIds>,
) -> Vec<Message> {
    let id = match resolved.identity {
        ExportIdentity::Team { id, .. } => id,
        ExportIdentity::Referees => return Vec::new(),
    };
    let record = match resolved.export.coverage {
        ExportCoverage::Midcup => record,
        ExportCoverage::Full => None,
    };
    let ids = PlannedModelIds::for_team(id);
    [
        (SharedKind::Boots, Code::BootsIdPoolExhausted),
        (SharedKind::Gloves, Code::GlovesIdPoolExhausted),
    ]
    .into_iter()
    .filter_map(|(kind, code)| {
        let folders = folder_ids(
            &resolved.export,
            version.engine(),
            kind,
            hand_weighted,
            record,
        );
        assigned_shared_ids(ids, kind, &folders.shared, record)
            .err()
            .map(|count| {
                tool_message(
                    code,
                    export.clone(),
                    Disposition::DropExport,
                    vec![("count", count.to_string())],
                )
            })
    })
    .collect()
}

/// `shared_ids_unrecorded`, naming the team, for a `Midcup` export whose shared boots or
/// gloves folders take a shared id while no CPK the working bins' walk reads holds the
/// team's record of them. A `Midcup` export keeps the shared IDs the team already has, and
/// without the record its folders, numbered alphabetically, may take ids the main CPK gives
/// other folders. A folder under its one wearer's exclusive id takes no shared id.
fn unrecorded_message(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export: &Scope,
    hand_weighted: &BTreeSet<ScopePath>,
    record: Option<&SharedIds>,
) -> Option<Message> {
    if resolved.export.coverage == ExportCoverage::Full || record.is_some() {
        return None;
    }
    let id = match &resolved.identity {
        ExportIdentity::Team { id, .. } => *id,
        ExportIdentity::Referees => return None,
    };
    let takes = [SharedKind::Boots, SharedKind::Gloves]
        .into_iter()
        .any(|kind| {
            !folder_ids(
                &resolved.export,
                version.engine(),
                kind,
                hand_weighted,
                None,
            )
            .shared
            .is_empty()
        });
    takes.then(|| {
        tool_message(
            Code::SharedIdsUnrecorded,
            export.clone(),
            Disposition::Keep,
            vec![("team", id.to_string())],
        )
    })
}

/// `settings_model_id_conflict` on each mapped player folder of `resolved` whose
/// `settings.toml` (the deep pass's `settings`) authors a `boots_id`/`gloves_id` for a
/// category whose ID the compile assigns from the folder's own models or a shared folder it
/// links (`item_rows::conflicting_id_keys`, the same decision `export_rows` makes over the
/// manifest planning never builds under `check`). Only for a team export,
/// whose compiled players the patch gives their IDs.
/// It runs here so that `check` reports a
/// `settings.toml`'s findings as `compile` does.
fn settings_id_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    settings: &BTreeMap<ScopePath, PlayerSettings>,
    hand_weighted: &BTreeSet<ScopePath>,
) -> Vec<Message> {
    match resolved.identity {
        ExportIdentity::Team { .. } => {}
        // A referee export's settings reach no patch yet, so a
        // warning would single out one ignored key of many. The gate lifts
        // once they do.
        ExportIdentity::Referees => return Vec::new(),
    }
    mapped_players(&resolved.export)
        .into_iter()
        .flat_map(|player| {
            let path = player.path.clone();
            conflicting_id_keys(
                &resolved.export,
                player,
                settings.get(&player.path),
                version.engine(),
                hand_weighted,
            )
            .into_iter()
            .map(move |key| {
                tool_message(
                    Code::SettingsModelIdConflict,
                    Scope::Folder {
                        export_id,
                        path: path.clone(),
                    },
                    Disposition::Keep,
                    vec![("key", key.to_owned())],
                )
            })
            .collect::<Vec<Message>>()
        })
        .collect()
}

/// Applies the preset of `player`'s marker, when he has one, to his entry of `settings` (`fpc_on`
/// the hide, `fpc_off` the unhide). A folder with a marker and no settings file gains an entry,
/// which is what his patch entry's `[appearance]` is built from. Returns the keys that his files
/// had set to another value.
fn apply_marker(
    player: &PlayerFolder,
    settings: &mut BTreeMap<ScopePath, PlayerSettings>,
    hide_ids: fpc::HideIds,
) -> Vec<String> {
    let Some(directive) = player.fpc else {
        return Vec::new();
    };
    let settings = settings.entry(player.path.clone()).or_default();
    apply_directive(directive, settings, hide_ids)
}

/// Applies the preset of the marker `directive` to one folder's `settings`, and returns the keys that
/// it changed of those they had set.
pub(crate) fn apply_directive(
    directive: FpcDirective,
    settings: &mut PlayerSettings,
    hide_ids: fpc::HideIds,
) -> Vec<String> {
    let preset = match directive {
        FpcDirective::On => fpc::Preset::Hide,
        FpcDirective::Off => fpc::Preset::Unhide,
    };
    settings.apply_fpc_preset(&fpc::preset(preset, hide_ids))
}

/// The `fpc_on`/`fpc_off` markers' findings on each mapped player folder of `resolved`
/// holding a `settings.toml`, an `ingame_face.toml` or a marker, for team and referee exports
/// on either engine. It runs here so that `check` reports them as `compile` does.
///
/// The marker's preset is applied to the `settings` planning receives (`apply_marker`), and one
/// `fpc_strip_conflict` is reported per key the file had set to another value.
///
/// Then `fpc::check` runs over the strip style the settings give
/// (`PlayerSettings::strip_style`), `is_fpc_player` being the `fpc_on` marker, with the gloves
/// ID the resolution gives (`item_rows::check_gloves_id`). That ID is `None` on a `Midcup`
/// export's markerless player, the save keeping his own, so his gloves rule does not run.
/// The lib's `fpc_custom_skin_on_non_fpc` maps to no code: the marker is the check's
/// `is_fpc_player`, and a custom skin with no marker is the partial-hide setup (a custom body
/// in a stock jersey), which no marker names. On Fox the deep pass has already narrowed it
/// to 1.
fn fpc_settings_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    settings: &mut BTreeMap<ScopePath, PlayerSettings>,
    hand_weighted: &BTreeSet<ScopePath>,
    hide_ids: fpc::HideIds,
) -> Vec<Message> {
    let engine = version.engine();
    let mut messages = Vec::new();
    for player in mapped_players(&resolved.export) {
        for key in apply_marker(player, settings, hide_ids) {
            messages.push(tool_message(
                Code::FpcStripConflict,
                Scope::Folder {
                    export_id,
                    path: player.path.clone(),
                },
                Disposition::Keep,
                vec![("key", key)],
            ));
        }
        let Some(folder_settings) = settings.get(&player.path) else {
            continue;
        };
        let gloves_id = check_gloves_id(
            &resolved.export,
            player,
            Some(folder_settings),
            engine,
            hand_weighted,
            hide_ids,
        );
        // A `None` ID only gates the gloves rule; the field's value feeds nothing else.
        let style = folder_settings.strip_style(gloves_id.unwrap_or(0));
        let is_fpc_player = player.fpc == Some(FpcDirective::On);
        for finding in fpc::check(&style, is_fpc_player) {
            let code = match finding.code {
                "fpc_inners_break_hiding" => Code::FpcInnersBreakHiding,
                "fpc_undershorts_break_hiding" => Code::FpcUndershortsBreakHiding,
                "fpc_taping_shows_pieces" => Code::FpcTapingShowsPieces,
                "fpc_gloves_checkbox_winter_gloves" if gloves_id.is_some() => {
                    Code::FpcGlovesCheckboxWinterGloves
                }
                // `fpc_custom_skin_on_non_fpc` is never reported (the doc comment above);
                // the gloves finding at a `None` ID is the Midcup keep-installed case.
                "fpc_custom_skin_on_non_fpc" | "fpc_gloves_checkbox_winter_gloves" => continue,
                other => unreachable!("fpc::check emits its five codes, got {other}"),
            };
            messages.push(tool_message(
                code,
                Scope::Folder {
                    export_id,
                    path: player.path.clone(),
                },
                Disposition::Keep,
                vec![],
            ));
        }
    }
    messages
}

/// `settings_toml_name_shared` and `settings_name_invalid` on each mapped player folder of a
/// `write_names` team export of `resolved` (`plan::patch::patch_names`, the same names rule
/// planning builds the patch with). Only for a team export, whose compiled
/// players' names reach the save only through the patch. It runs here so that `check` reports
/// a `settings.toml`'s findings as `compile` does.
fn settings_name_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    settings: &BTreeMap<ScopePath, PlayerSettings>,
) -> Vec<Message> {
    let slots = match &resolved.export.roster {
        ValidatedRoster::Team(slots) => slots,
        // A referee export's settings reach no patch yet, so a
        // warning would single out one ignored key of many. A referee
        // export also cannot carry `write_names` (the marker is
        // `root_file_unexpected` on one), the marker the names rule reads.
        ValidatedRoster::Referees(_) => {
            return Vec::new();
        }
    };
    let mut messages = Vec::new();
    for (index, player) in resolved.export.players.iter().enumerate() {
        let mapped = slots
            .values()
            .filter(|slot| **slot == PlayerIndex(index))
            .count();
        if mapped == 0 {
            continue;
        }
        let names = patch_names(
            settings.get(&player.path),
            &player.player_name,
            mapped,
            resolved.export.root.write_names,
            version,
        );
        if names.shared {
            messages.push(tool_message(
                Code::SettingsTomlNameShared,
                Scope::Folder {
                    export_id,
                    path: player.path.clone(),
                },
                Disposition::Keep,
                vec![],
            ));
        }
        messages.extend(names.invalid.into_iter().map(|key| {
            tool_message(
                Code::SettingsNameInvalid,
                Scope::Folder {
                    export_id,
                    path: player.path.clone(),
                },
                Disposition::Keep,
                vec![("key", key.to_owned())],
            )
        }));
    }
    messages
}

/// `shared_folder_no_model` on each shared boots or gloves folder a mapped player links
/// plainly that holds no model of its kind for `version`, boots first, naming the first
/// player folder linking it plainly, in roster order. Planning gives it no ID and no task, and
/// that player wears the game's own.
/// A shared face, or a folder linked beside the player's own model, is a texture source and
/// gets nothing. `hand_weighted` as for `pool_messages`.
fn no_model_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    hand_weighted: &BTreeSet<ScopePath>,
) -> Vec<Message> {
    [SharedKind::Boots, SharedKind::Gloves]
        .into_iter()
        .flat_map(|kind| {
            shared_folders_with_no_model(&resolved.export, version.engine(), kind, hand_weighted)
        })
        .map(|(folder, player)| {
            tool_message(
                Code::SharedFolderNoModel,
                Scope::Folder {
                    export_id,
                    path: folder.path.clone(),
                },
                Disposition::Keep,
                vec![("player", player.path.as_str().to_owned())],
            )
        })
        .collect()
}

/// The findings on model folders' files that no package uses, over every mapped player folder,
/// read over every source his packages are built from (`part_source_models`), and every shared
/// folder, each finding on the folder holding the file:
///
/// - `fmdl_fcl_hair_fallback` for each Fox model the `fcl_hair` merge takes without being
///   named for it, its name saying nothing about what it is. A model takes its role from its
///   name, at any depth of the folder.
/// - `model_name_type_misplaced` beside it when the name says boots, gloves or hands before its
///   end.
/// - `skl_no_slot` for each `.skl` paired with a `face_high`, `hair_high` or `oral` model,
///   which has no slot to land in and is ignored (TC-MOD-13).
/// - `face_file_not_used` for each face file of a folder with no face model, which is not read
///   (TC-MOD-32).
/// - `file_not_used` for each file a model folder admits that no package reads, planning
///   giving it no role, and for a texture or a texture link of a mapped player folder planning
///   no package (`plans_a_package`), which gets no textures task. `hand_weighted` is the models
///   the hand auto-split may take apart (`ContentPass::hand_weighted`).
///
/// A `.common` model link is reported like the model it brings in, naming the link: the
/// fallback by the linked name's suffix, `skl_no_slot` when `Common/` holds the `.skl` of a
/// slotless model's stem. The roles
/// are `roles::player_file`'s, so a finding never disagrees with the routing: for a player
/// with no face folder a model the hair would take is the boots', and no fallback. A pre-Fox
/// target types a model by its name, so it reports neither the fallback nor `skl_no_slot`. A
/// Fox target reports a folder's own `face.xml` (directly in it) as `xml_ignored_fox` unless it is
/// among `followed_xmls` (`deep::follow_xmls`): it chooses nothing, and the folder's models compile
/// as without it. A link that stands for an entry of such an xml is among them too, and has no
/// finding. A pre-Fox target reports a
/// shared boots or gloves folder's own as `xml_ignored_shared`: its output is one model or a
/// `glove.xml`, which no face xml drives. Then `file_not_used` on the export for each
/// `Common/` file of a kind no task reads, on PES 18-21 also every file below a subfolder, and
/// for a refs export's kits, logo, root `colors.txt`, portraits and collars
/// (`referee_messages`).
fn model_name_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    hand_weighted: &BTreeSet<ScopePath>,
    followed_xmls: &BTreeSet<ScopePath>,
) -> Vec<Message> {
    let engine = version.engine();
    let export = &resolved.export;
    let mut messages = Vec::new();
    for folder in mapped_players(export) {
        // Read over every source his packages are built from, as planning reads them: a
        // per-kit variant a combined folder's lower one leaves out has no role.
        let combined = combined_folders(export, folder, engine, hand_weighted);
        let (models, _) = part_source_models(
            &folder.path,
            &folder.files,
            None,
            folder.has_no_face_folder(),
            &combined,
            engine,
        );
        messages.extend(file_role_messages(
            &folder.path,
            &folder.files,
            &models,
            plans_a_package(export, folder, engine, hand_weighted),
            &export.common,
            followed_xmls,
            export_id,
        ));
    }
    // Validation drops a shared folder no mapped player links, so every shared folder here is
    // one some player's package is assembled from or one compiled on its own, which holds a
    // model of its kind or is `shared_folder_no_model`. Its own files are read alone, as the
    // deep pass reads them: players combining it may each leave out other variants.
    for (kind, folder) in shared_folders(export) {
        let models = FolderModels::of_shared(&folder.path, &folder.files, kind, engine);
        messages.extend(file_role_messages(
            &folder.path,
            &folder.files,
            &models,
            true,
            &export.common,
            followed_xmls,
            export_id,
        ));
    }
    // `Common/` is a library: a model, `.mtl` or `.skl` no link or conversion takes is no
    // mistake, a texture is the Common textures task's and a glTF planning's
    // (`model_gltf_unsupported`). A file the target does not read (`is_read_common_file`: on
    // Fox a subfolder's that no link reaches, `linked_common_files`) is read by nothing
    // whatever its kind.
    let linked_common = linked_common_files(export);
    for file in &export.common {
        let read_by_no_task = !is_read_common_file(&file.path, engine, &linked_common)
            || matches!(
                file.kind,
                FileKind::Fclo | FileKind::Xml | FileKind::Bin | FileKind::MaterialsToml
            )
            || is_txt_note(file.path.name());
        if read_by_no_task {
            messages.push(export_file_not_used(export_id, file.path.as_str()));
        }
    }
    match resolved.identity {
        ExportIdentity::Team { .. } => {}
        ExportIdentity::Referees => referee_messages(export, export_id, &mut messages),
    }
    messages
}

/// `file_not_used` on the export for each of the refs `export`'s kit folders, its logo files,
/// its root `colors.txt`, its portraits (a mapped folder's, then `Portraits/`) and its
/// `Collars/` files, each named by its export path: a referee has no kit slot, team record or
/// player id, so none of them has a place to go, the referees' kits being the template tree's,
/// and planning keeps them out.
fn referee_messages(
    export: &ValidatedAestheticsExport,
    export_id: ExportId,
    messages: &mut Vec<Message>,
) {
    let kits = export.kits.kits.values().map(|kit| &kit.path);
    let logo = export
        .logo
        .iter()
        .flat_map(|logo| std::iter::once(&logo.main).chain(&logo.small))
        .map(|file| &file.file.path);
    let portraits = mapped_players(export)
        .into_iter()
        .filter_map(|folder| folder.portrait.as_ref())
        .chain(export.portraits.values())
        .map(|file| &file.path);
    let colors = export.root.team_colors.iter().map(|file| &file.path);
    let collars = export.collars.iter().map(|file| &file.path);
    for path in kits
        .chain(logo)
        .chain(colors)
        .chain(portraits)
        .chain(collars)
    {
        messages.push(export_file_not_used(export_id, path.as_str()));
    }
}

/// `file_not_used` on the export `export_id`, naming the file (or a kit folder) at the export
/// path `path`.
fn export_file_not_used(export_id: ExportId, path: &str) -> Message {
    tool_message(
        Code::FileNotUsed,
        Scope::Export { export_id },
        Disposition::Keep,
        vec![("file", path.to_owned())],
    )
}

/// `model_name_messages`'s findings on `files`, the files of the folder at `path` whose models
/// are `models`, for the target `models` were computed for, in file order; `plans_package`
/// says whether planning gives the folder a package task (`plans_a_package`), without which
/// its textures and texture links are `file_not_used`; `common` is the export's `Common/`
/// files, where a `.common` link's model and skeleton are; a file among `followed_xmls`, a
/// `face.xml` or a link that stands for an entry of one, has no finding.
fn file_role_messages(
    path: &ScopePath,
    files: &[FileDescriptor],
    models: &FolderModels,
    plans_package: bool,
    common: &[FileDescriptor],
    followed_xmls: &BTreeSet<ScopePath>,
    export_id: ExportId,
) -> Vec<Message> {
    let mut messages = Vec::new();
    for file in files {
        if followed_xmls.contains(&file.path) {
            continue;
        }
        let name = file.path.name();
        // Fox has no `face.xml`: one that chooses none of the folder's models is ignored. Pre-Fox
        // ignores a shared boots or gloves folder's: its output is one model or a `glove.xml`,
        // which no face xml drives.
        let ignored_xml = match models.engine() {
            Engine::Fox if is_user_face_xml(path, file) => Some(Code::XmlIgnoredFox),
            Engine::PreFox
                if models.is_shared_boots_or_gloves() && is_user_face_xml(path, file) =>
            {
                Some(Code::XmlIgnoredShared)
            }
            Engine::Fox | Engine::PreFox => None,
        };
        if let Some(code) = ignored_xml {
            messages.push(tool_message(
                code,
                Scope::Folder {
                    export_id,
                    path: path.clone(),
                },
                Disposition::Keep,
                vec![("file", deep::relative(&file.path, path))],
            ));
            continue;
        }
        let code = match player_file(path, file, models) {
            Some(PlayerFile::Model {
                package: ModelPackage::Face,
                name: "fcl_hair",
            }) if model_suffix(file_stem(name)) != Some(ModelSuffix::FclHair) => {
                Code::FmdlFclHairFallback
            }
            Some(PlayerFile::SlotlessSkeleton) => Code::SklNoSlot,
            Some(PlayerFile::UnusedFaceFile) => Code::FaceFileNotUsed,
            // Planning gives a folder planning no package no textures task, and no model of
            // his names the texture a link of his stands for.
            Some(PlayerFile::Texture { .. } | PlayerFile::CommonTexture(_)) if !plans_package => {
                Code::FileNotUsed
            }
            Some(PlayerFile::CommonModel {
                package: ModelPackage::Face,
                name: allowed,
            }) => {
                let linked = common_link_name(name)
                    .expect("a CommonModel role implies a `.common` link name");
                if allowed == "fcl_hair" {
                    if model_suffix(file_stem(&linked)) == Some(ModelSuffix::FclHair) {
                        continue;
                    }
                    Code::FmdlFclHairFallback
                } else if common_link_target(&file.path, path)
                    .and_then(|target| selected_common_model(common, &target, models.engine()))
                    .and_then(|model| common_skeleton(common, below_common(&model.path)))
                    .is_some()
                {
                    Code::SklNoSlot
                } else {
                    continue;
                }
            }
            Some(
                PlayerFile::Model { .. }
                | PlayerFile::CommonModel {
                    package: ModelPackage::Boots | ModelPackage::Gloves,
                    ..
                }
                | PlayerFile::Packed { .. }
                | PlayerFile::FaceDiffXml
                | PlayerFile::Skeleton { .. }
                | PlayerFile::LeftOutKitVariant
                | PlayerFile::Texture { .. }
                | PlayerFile::CommonTexture(_)
                | PlayerFile::PreFoxModel { .. }
                | PlayerFile::PreFoxPart { .. }
                | PlayerFile::PreFoxCommonModel { .. }
                | PlayerFile::Material
                | PlayerFile::CommonMaterial
                | PlayerFile::FaceXml
                | PlayerFile::ConversionSkeleton
                | PlayerFile::UnsupportedGltf,
            ) => continue,
            // Named below the folder, as `xml_ignored_fox` names its file: `gloves/keeper.fmdl`
            // says where the member put it.
            None if !unread_for_a_known_reason(path, file, models) => {
                messages.push(tool_message(
                    Code::FileNotUsed,
                    Scope::Folder {
                        export_id,
                        path: path.clone(),
                    },
                    Disposition::Keep,
                    vec![("file", deep::relative(&file.path, path))],
                ));
                continue;
            }
            None => continue,
        };
        // Named below the folder, as `file_not_used` names its file: `gloves/keeper.fmdl`
        // takes its role from its name, and the path says where the member put it.
        messages.push(tool_message(
            code,
            Scope::Folder {
                export_id,
                path: path.clone(),
            },
            Disposition::Keep,
            vec![("file", deep::relative(&file.path, path))],
        ));
        let linked = common_link_name(name);
        let stem = file_stem(linked.as_deref().unwrap_or(name));
        if code == Code::FmdlFclHairFallback
            && let Some(misplaced) = misplaced_type(stem)
        {
            messages.push(tool_message(
                Code::ModelNameTypeMisplaced,
                Scope::Folder {
                    export_id,
                    path: path.clone(),
                },
                Disposition::Keep,
                vec![
                    ("file", deep::relative(&file.path, path)),
                    ("rename", format!("new_{misplaced}{}", &name[stem.len()..])),
                ],
            ));
        }
    }
    messages
}

/// Whether `file` of the model folder at `path`, which has no role among `models`, is left
/// unread for a reason that needs no `file_not_used`: a model compiled into nothing
/// (`FolderModels::passed_over`); on PES 15-17 a Fox file the target has no counterpart for, an
/// FMDL with no role, a `.skl` no converted FMDL pairs or a `.fclo`; a file the structure
/// pass names when it is out of place (`file_type_disallowed`): a marker, a shared folder or
/// `.copy` link, a metadata or no-kind file that is no `.txt` note (one is model content now), or
/// one outside the places a model folder admits a file with a role (`roles::role_position`).
fn unread_for_a_known_reason(
    path: &ScopePath,
    file: &FileDescriptor,
    models: &FolderModels,
) -> bool {
    let other_engine_companion = match models.engine() {
        Engine::Fox => false,
        Engine::PreFox => matches!(
            file.kind,
            FileKind::Model(ModelFormat::Fmdl) | FileKind::Skl | FileKind::Fclo
        ),
    };
    // A `.txt` note is admitted model content now, so the structure pass names it nowhere:
    // its `file_not_used` is the finding, like any other file no role takes.
    let named_by_the_structure_pass =
        matches!(
            file.kind,
            FileKind::Marker(_) | FileKind::SharedLink(_) | FileKind::CopyLink
        ) || (matches!(file.kind, FileKind::Metadata(_) | FileKind::Other)
            && !is_txt_note(file.path.name()))
            || !role_position(path, file);
    models.passed_over(path, file) || other_engine_companion || named_by_the_structure_pass
}

/// `export_identified` naming the team and its id, or the referees.
fn identified_message(export: Scope, identity: &ExportIdentity) -> Message {
    let context = match identity {
        ExportIdentity::Team { id, name } => {
            vec![("team", name.as_str().to_owned()), ("id", id.to_string())]
        }
        ExportIdentity::Referees => vec![("team", "referees".to_owned())],
    };
    tool_message(Code::ExportIdentified, export, Disposition::Keep, context)
}

#[cfg(test)]
mod tests {
    use studio_core::Severity;

    use super::*;
    use crate::bins::KIT_COLORS;
    use crate::testing::{resolved, resolved_with_check, resolved_with_issues, scratch};

    /// The export `co Midcup Pool` whose slots 01 to `count` each link their own shared folder of
    /// `kind` (`Boots/S01/` for slot 01), each player folder also holding `local`.
    fn linking_export(count: u8, kind: SharedKind, local: &[&str]) -> ResolvedAestheticsExport {
        let (extension, content_folder, model) = match kind {
            SharedKind::Face => ("face", "Faces", "face_high.fmdl"),
            SharedKind::Boots => ("boots", "Boots", "boots.fmdl"),
            SharedKind::Gloves => ("gloves", "Gloves", "glove_l.fmdl"),
        };
        let mut files = Vec::new();
        for slot in 1..=count {
            let player = format!("Players/{slot:02} - P{slot:02}");
            files.push(format!("{player}/S{slot:02}.{extension}"));
            for name in local {
                files.push(format!("{player}/{name}"));
            }
            files.push(format!("{content_folder}/S{slot:02}/{model}"));
        }
        let files: Vec<(&str, u64)> = files.iter().map(|path| (path.as_str(), 1)).collect();
        resolved("co Midcup Pool", &files, &[], None)
    }

    /// `pool_messages` over `export` for `version` with the installed `record`, each as
    /// (code, disposition, count).
    fn pool(
        export: &ResolvedAestheticsExport,
        version: PesVersion,
        record: Option<&SharedIds>,
    ) -> Vec<(String, Disposition, String)> {
        let scope = Scope::Export {
            export_id: ExportId(0),
        };
        pool_messages(export, version, &scope, &BTreeSet::new(), record)
            .into_iter()
            .map(|message| {
                assert_eq!(message.scope, scope);
                assert_eq!(message.severity, Severity::Error);
                let [(key, count)] = message.context.as_slice() else {
                    panic!("{:?}", message.context);
                };
                assert_eq!(key, "count");
                (
                    message.code.code.to_string(),
                    message.disposition,
                    count.clone(),
                )
            })
            .collect()
    }

    /// `model_name_messages` over `export` for `version`, no `face.xml` followed, each as one
    /// line: severity, code, disposition, folder (none for a finding on the export) and context.
    fn names(export: &ResolvedAestheticsExport, version: PesVersion) -> Vec<String> {
        names_following(export, version, &[])
    }

    /// `names` with the `face.xml` files at the export paths `followed` followed.
    fn names_following(
        export: &ResolvedAestheticsExport,
        version: PesVersion,
        followed: &[&str],
    ) -> Vec<String> {
        let followed = followed
            .iter()
            .map(|path| ScopePath::new(path).unwrap())
            .collect();
        model_name_messages(export, version, ExportId(2), &BTreeSet::new(), &followed)
            .into_iter()
            .map(line)
            .collect()
    }

    /// `message`, a finding on export 2, as one line: severity, code, disposition, folder
    /// (none for a finding on the export) and context.
    fn line(message: Message) -> String {
        let location = match &message.scope {
            Scope::Folder { export_id, path } => {
                assert_eq!(*export_id, ExportId(2));
                format!(" at {}", path.as_str())
            }
            Scope::Export { export_id } => {
                assert_eq!(*export_id, ExportId(2));
                String::new()
            }
            Scope::Run | Scope::File { .. } | Scope::RosterEntry { .. } => {
                panic!("{:?}", message.scope)
            }
        };
        let context: Vec<String> = message
            .context
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        format!(
            "{:?} {} [{:?}]{location} ({})",
            message.severity,
            message.code.code,
            message.disposition,
            context.join(", ")
        )
    }

    #[test]
    fn an_unsuffixed_model_and_a_slotless_skeleton_are_reported_on_their_folder_on_fox_only() {
        let files = [
            ("Players/03 - A/torso.fmdl", 1),
            ("Players/03 - A/torso.skl", 1),
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/face_high.skl", 1),
            ("Players/03 - A/x_fcl_hair.fmdl", 1),
            ("Players/03 - A/x_fcl_hair.skl", 1),
            ("Players/07 - B/Round.face", 0),
            ("Players/07 - B/kit_boots.fmdl", 1),
            ("Players/07 - B/kit_boots.skl", 1),
            ("Faces/Round/legs.fmdl", 1),
            ("Faces/Round/oral.fmdl", 1),
            ("Faces/Round/oral.skl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // The hair's and the boots' skeletons have their slots; a shared face folder's files
        // are reported on that folder, once, however many players link it. Within a folder
        // the findings follow its files, in the folded name order validation keeps them in.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning skl_no_slot [Keep] at Players/03 - A (file=face_high.skl)",
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=torso.fmdl)",
                "Info fmdl_fcl_hair_fallback [Keep] at Faces/Round (file=legs.fmdl)",
                "Warning skl_no_slot [Keep] at Faces/Round (file=oral.skl)",
            ]
        );
        assert_eq!(names(&export, PesVersion::Pes17), Vec::<String>::new());
    }

    #[test]
    fn a_subfolder_s_part_is_reported_by_its_own_name_naming_it_below_the_folder() {
        let files = [
            ("Players/03 - A/boots/hair_high.fmdl", 1),
            ("Players/03 - A/boots/hair_high.skl", 1),
            ("Players/03 - A/face/boots.fmdl", 1),
            ("Players/03 - A/face/torso.fmdl", 1),
            ("Players/03 - A/gloves/keeper.fmdl", 1),
            ("Players/03 - A/fcl_hair.fmdl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // No subfolder name forces a category: `hair_high` in `boots/` is face content, whose
        // skeleton has no slot, `boots.fmdl` in `face/` the boots, and a model named for no part
        // in `face/` or `gloves/` hair content, each named below the folder.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning skl_no_slot [Keep] at Players/03 - A (file=boots/hair_high.skl)",
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=face/torso.fmdl)",
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=gloves/keeper.fmdl)",
            ]
        );
    }

    #[test]
    fn a_common_link_is_reported_like_the_model_it_brings_in_naming_the_link() {
        let files = [
            ("Players/03 - A/legs.fmdl.common", 0),
            ("Players/03 - A/x_fcl_hair.fmdl.common", 0),
            ("Players/03 - A/face_high.fmdl.common", 0),
            ("Players/03 - A/oral.fmdl.common.txt", 0),
            ("Common/legs.fmdl", 1),
            ("Common/legs.skl", 1),
            ("Common/x_fcl_hair.fmdl", 1),
            ("Common/face_high.fmdl", 1),
            ("Common/face_high.skl", 1),
            ("Common/oral.fmdl", 1),
            ("Players/03 - A/oral_kitN.fmdl.common", 0),
            ("Common/oral_kit2.fmdl", 1),
            ("Common/oral_kit2.skl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // `legs` is hair content by its name; `face_high` and the model of the set `oral_kitN`
        // have no slot for Common's skeleton, and `oral` has none to report.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning skl_no_slot [Keep] at Players/03 - A (file=face_high.fmdl.common)",
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=legs.fmdl.common)",
                "Warning skl_no_slot [Keep] at Players/03 - A (file=oral_kitN.fmdl.common)",
            ]
        );
        assert_eq!(
            names(&export, PesVersion::Pes17),
            ["Warning file_not_used [Keep] at Players/03 - A (file=oral_kitN.fmdl.common)"]
        );
    }

    #[test]
    fn a_boots_or_gloves_type_before_the_name_s_end_is_reported_with_a_name_to_give_it() {
        let files = [
            ("Players/03 - A/boots - Copy.fmdl", 1),
            ("Players/03 - A/boots_oral.fmdl", 1),
            ("Players/03 - A/boots_oral.skl", 1),
            ("Players/03 - A/glove_l2.fmdl.common", 0),
            ("Players/03 - A/new_boots.fmdl", 1),
            ("Common/glove_l2.fmdl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=boots - Copy.fmdl)",
                "Warning model_name_type_misplaced [Keep] at Players/03 - A (file=boots - Copy.fmdl, rename=new_boots.fmdl)",
                "Warning skl_no_slot [Keep] at Players/03 - A (file=boots_oral.skl)",
                "Info fmdl_fcl_hair_fallback [Keep] at Players/03 - A (file=glove_l2.fmdl.common)",
                "Warning model_name_type_misplaced [Keep] at Players/03 - A (file=glove_l2.fmdl.common, rename=new_glove_l.fmdl.common)",
            ]
        );
        assert_eq!(names(&export, PesVersion::Pes17), Vec::<String>::new());
    }

    #[test]
    fn under_ingame_face_a_model_the_hair_would_take_is_no_fallback() {
        let files = [
            ("Players/03 - A/ingame_face.toml", 0),
            ("Players/03 - A/torso.fmdl", 1),
            ("Players/03 - A/face/hat.fmdl", 1),
            ("Players/03 - A/legs.fmdl.common", 0),
            ("Common/legs.fmdl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    #[test]
    fn each_face_file_of_a_folder_with_no_face_model_is_not_used_in_file_order() {
        let files = [
            ("Players/03 - A/ingame_face.toml", 0),
            ("Players/03 - A/boots.fmdl", 1),
            ("Players/03 - A/fcl_hair_sim.fclo", 1),
            ("Players/03 - A/face_diff.bin", 1),
            ("Players/05 - B/kit_boots.fmdl", 1),
            ("Players/05 - B/face_diff.xml", 1),
            ("Players/05 - B/fcl_hair_sim.fclo", 1),
            ("Players/07 - C/face_high.fmdl", 1),
            ("Players/07 - C/face_diff.bin", 1),
            ("Players/07 - C/fcl_hair_sim.fclo", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // A marked folder and an unmarked one with no face model; a face model uses them.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Info face_file_not_used [Keep] at Players/03 - A (file=face_diff.bin)",
                "Info face_file_not_used [Keep] at Players/03 - A (file=fcl_hair_sim.fclo)",
                "Info face_file_not_used [Keep] at Players/05 - B (file=face_diff.xml)",
                "Info face_file_not_used [Keep] at Players/05 - B (file=fcl_hair_sim.fclo)",
            ]
        );
        // Pre-Fox converts an unmarked folder's `.fmdl` for the face, which uses its face
        // diff, and gives a `.fclo` no role, so the simulation file is not reported.
        assert_eq!(
            names(&export, PesVersion::Pes17),
            ["Info face_file_not_used [Keep] at Players/03 - A (file=face_diff.bin)"]
        );
    }

    #[test]
    fn a_face_s_own_face_xml_is_ignored_on_fox_only() {
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/face.xml", 1),
            ("Players/05 - B/kit_boots.fmdl", 1),
            ("Players/05 - B/face.xml", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // In a folder with no face model too.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Info xml_ignored_fox [Keep] at Players/03 - A (file=face.xml)",
                "Info xml_ignored_fox [Keep] at Players/05 - B (file=face.xml)",
            ]
        );
        assert_eq!(names(&export, PesVersion::Pes17), Vec::<String>::new());
    }

    #[test]
    fn a_shared_boots_or_gloves_folder_s_face_xml_is_ignored_and_a_followed_one_is_not_reported() {
        let files = [
            ("Players/05 - A/Round.face", 0),
            ("Players/05 - A/Crocs.boots", 0),
            ("Faces/Round/face_high.model", 1),
            ("Faces/Round/face_high.mtl", 1),
            ("Faces/Round/face.xml", 1),
            ("Boots/Crocs/boots.model", 1),
            ("Boots/Crocs/boots.mtl", 1),
            ("Boots/Crocs/face.xml", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // On pre-Fox a shared face's xml is the xml of each face linking it, read with no
        // finding; a boots folder's output is one model, which no face xml drives.
        assert_eq!(
            names(&export, PesVersion::Pes17),
            ["Info xml_ignored_shared [Keep] at Boots/Crocs (file=face.xml)"]
        );
        // On Fox the deep pass follows the shared face's, for its `.model`.
        assert_eq!(
            names_following(&export, PesVersion::Pes21, &["Faces/Round/face.xml"]),
            ["Info xml_ignored_fox [Keep] at Boots/Crocs (file=face.xml)"]
        );
    }

    #[test]
    fn on_pre_fox_a_link_to_a_per_kit_model_is_file_not_used() {
        let files = [
            ("Players/05 - A/pants_kit1.model.common", 0),
            ("Common/pants_kit1.model", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(
            names(&export, PesVersion::Pes17),
            ["Warning file_not_used [Keep] at Players/05 - A (file=pants_kit1.model.common)"]
        );
    }

    #[test]
    fn a_player_folder_no_slot_maps_is_not_walked() {
        let (export, issues) = resolved_with_issues(
            "co Midcup Names",
            &[
                ("Players/A/face_high.fmdl", 1),
                ("Players/Unlisted/torso.fmdl", 1),
            ],
            &[],
            Some(b"03 A\n"),
        );
        assert_eq!(issues, ["player_unlisted"]);
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    #[test]
    fn a_file_no_package_reads_is_file_not_used_on_its_folder_named_below_it() {
        let files = [
            // A `.bin` other than the face diff, below a subfolder; a glove's skeleton (no glove
            // has a slot); a `.model` the FMDL of its stem beats.
            ("Players/03 - A/boots.fmdl", 1),
            ("Players/03 - A/boots.model", 1),
            ("Players/03 - A/boots/extra.bin", 1),
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/glove_l.fmdl", 1),
            ("Players/03 - A/glove_l.skl", 1),
            // A pre-Fox face, a `.bin` deeper down, and a skeleton pairing no model.
            ("Players/05 - B/face_high.model", 1),
            ("Players/05 - B/face_high.mtl", 1),
            ("Players/05 - B/parts/old/extra.bin", 1),
            ("Players/05 - B/torso.skl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning file_not_used [Keep] at Players/03 - A (file=boots/extra.bin)",
                "Warning file_not_used [Keep] at Players/03 - A (file=glove_l.skl)",
                "Warning file_not_used [Keep] at Players/05 - B (file=parts/old/extra.bin)",
                "Warning file_not_used [Keep] at Players/05 - B (file=torso.skl)",
            ]
        );
        // Pre-Fox converts the FMDLs (`glove_l.skl` the bind pose of `glove_l.fmdl`), and an
        // FMDL or a `.skl` with no role there is the other engine's companion: not reported.
        assert_eq!(
            names(&export, PesVersion::Pes17),
            [
                "Warning file_not_used [Keep] at Players/03 - A (file=boots/extra.bin)",
                "Warning file_not_used [Keep] at Players/05 - B (file=parts/old/extra.bin)",
            ]
        );
    }

    #[test]
    fn a_file_the_structure_pass_named_is_not_file_not_used_again() {
        let files = [
            ("Players/05 - A/face_high.fmdl", 1),
            ("Players/05 - A/torso.skl", 1),
        ];
        let mut export = resolved("co Midcup Names", &files, &[], None);
        // Kept only with the strict file-type check off, which `resolved` has on: added as the
        // structure pass would keep them, with their `file_type_disallowed` (a per-player
        // singleton below a subfolder and an unknown kind are out of place).
        for name in ["extra/face_diff.bin", "common/x.exe"] {
            let path = ScopePath::new(&format!("Players/05 - A/{name}")).unwrap();
            export.export.players[0].files.push(FileDescriptor {
                size: 0,
                kind: aesthetics_export::classify(path.name()),
                source: path.clone(),
                path,
            });
        }
        assert_eq!(
            names(&export, PesVersion::Pes21),
            ["Warning file_not_used [Keep] at Players/05 - A (file=torso.skl)"]
        );
    }

    #[test]
    fn a_link_file_lenient_validation_keeps_in_a_shared_folder_is_not_file_not_used_again() {
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/Crocs.boots", 0),
            ("Boots/Crocs/kit_boots.fmdl", 1),
            // A `.face` link inside a shared boots folder is off its allowlist.
            ("Boots/Crocs/extra.face", 1),
        ];
        let (export, issues) = resolved_with_check("co Midcup Names", &files, &[], None, false);
        // The strict check off keeps the file, which the structure pass already named: it
        // takes no role, and no `file_not_used` repeats the finding.
        assert_eq!(issues, ["file_type_disallowed"]);
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    #[test]
    fn a_shared_folder_s_and_common_s_files_no_task_reads_are_file_not_used() {
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/Round.face", 0),
            ("Players/03 - A/Grip.gloves", 0),
            ("Faces/Round/hair_high.fmdl", 1),
            ("Faces/Round/legs.fmdl.common", 0),
            ("Gloves/Grip/glove_l.fmdl", 1),
            ("Gloves/Grip/glove_l.skl", 1),
            ("Common/notes.xml", 1),
            ("Common/guide.txt", 1),
            ("Common/legs.fmdl", 1),
            ("Common/x.mtl", 1),
            ("Common/x.model", 1),
            ("Common/x.skl", 1),
            ("Common/x.dds", 1),
            // Kinds the Common allowlist admits that no task can read either.
            ("Common/x.fclo", 1),
            ("Common/x.bin", 1),
            ("Common/materials.toml", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // On Fox the shared face's model link takes the linked model's role: `legs` names
        // face content, reported as a face-named model would be. On pre-Fox every link in
        // a shared folder is `file_not_used`.
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Info fmdl_fcl_hair_fallback [Keep] at Faces/Round (file=legs.fmdl.common)",
                "Warning file_not_used [Keep] at Gloves/Grip (file=glove_l.skl)",
                "Warning file_not_used [Keep] (file=Common/guide.txt)",
                "Warning file_not_used [Keep] (file=Common/materials.toml)",
                "Warning file_not_used [Keep] (file=Common/notes.xml)",
                "Warning file_not_used [Keep] (file=Common/x.bin)",
                "Warning file_not_used [Keep] (file=Common/x.fclo)",
            ]
        );
        assert_eq!(
            names(&export, PesVersion::Pes17),
            [
                "Warning file_not_used [Keep] at Faces/Round (file=legs.fmdl.common)",
                "Warning file_not_used [Keep] (file=Common/guide.txt)",
                "Warning file_not_used [Keep] (file=Common/materials.toml)",
                "Warning file_not_used [Keep] (file=Common/notes.xml)",
                "Warning file_not_used [Keep] (file=Common/x.bin)",
                "Warning file_not_used [Keep] (file=Common/x.fclo)",
            ]
        );
    }

    #[test]
    fn on_fox_a_common_subfolder_s_file_a_link_reaches_is_read_and_the_others_are_not_used() {
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/jessie/boots.model.common", 0),
            // The linked model, the FMDL of its stem the target selects, its skeleton, the
            // `.mtl` files its search may land on and the textures of its directory travel
            // with it.
            ("Common/jessie/boots.model", 1),
            ("Common/jessie/boots.fmdl", 1),
            ("Common/jessie/boots.skl", 1),
            ("Common/jessie/cloth.mtl", 1),
            ("Common/jessie/skin.dds", 1),
            // No link reaches these.
            ("Common/jessie/hat.fmdl", 1),
            ("Common/other/boots.fmdl", 1),
            ("Common/other/skin.dds", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning file_not_used [Keep] (file=Common/jessie/hat.fmdl)",
                "Warning file_not_used [Keep] (file=Common/other/boots.fmdl)",
                "Warning file_not_used [Keep] (file=Common/other/skin.dds)",
            ]
        );
        // Pre-Fox reads every directory.
        assert_eq!(names(&export, PesVersion::Pes17), Vec::<String>::new());
    }

    #[test]
    fn on_fox_a_link_taking_no_role_marks_no_common_file_read() {
        // `jessie/legs.skl.common` is a link kind `player_file` gives no role to: nothing
        // reads `Common/jessie/legs.skl` for it, and the link itself is reported on its
        // folder.
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/jessie/legs.skl.common", 0),
            ("Common/jessie/legs.skl", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning file_not_used [Keep] at Players/03 - A (file=jessie/legs.skl.common)",
                "Warning file_not_used [Keep] (file=Common/jessie/legs.skl)",
            ]
        );
    }

    #[test]
    fn on_fox_a_texture_link_below_a_subfolder_reaches_the_common_file_at_its_path() {
        let files = [
            ("Players/05 - A/face_high.fmdl", 1),
            ("Players/05 - A/jessie/hair.dds.common", 0),
            ("Common/jessie/hair.dds", 1),
        ];
        let export = resolved("co Midcup Names", &files, &[], None);
        // The link stands for `Common/jessie/hair.dds`: no `file_not_used` names it.
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    #[test]
    fn a_refs_export_s_kits_logo_portraits_and_collars_are_file_not_used_and_a_team_s_are_not() {
        let content = [
            ("Kits/p1/kit.dds", 1),
            ("logo.png", 1),
            ("Collars/collar_12.fmdl", 1),
        ];
        let referees: Vec<(&str, u64)> = [
            ("Players/Ref A/face_high.fmdl", 1),
            ("Players/Ref A/portrait.dds", 1),
            ("Portraits/02.dds", 1),
        ]
        .into_iter()
        .chain(content)
        .collect();
        let export = resolved("refs Cup", &referees, &[], Some(b"01 Ref A\n"));
        assert_eq!(
            names(&export, PesVersion::Pes21),
            [
                "Warning file_not_used [Keep] (file=Kits/p1)",
                "Warning file_not_used [Keep] (file=logo.png)",
                "Warning file_not_used [Keep] (file=Players/Ref A/portrait.dds)",
                "Warning file_not_used [Keep] (file=Portraits/02.dds)",
                "Warning file_not_used [Keep] (file=Collars/collar_12.fmdl)",
            ]
        );
        let team: Vec<(&str, u64)> = [("Players/03 - A/face_high.fmdl", 1)]
            .into_iter()
            .chain(content)
            .collect();
        let export = resolved("co Midcup Names", &team, &[], None);
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    /// `team_colors` over the folder export `name`, in the scratch folder `scratch_name`,
    /// holding `files` (path, size) and, when given, a root `colors.txt` of `colors`.
    fn colors_of(
        scratch_name: &str,
        name: &str,
        files: &[(&str, u64)],
        players_txt: Option<&[u8]>,
        colors: Option<&[u8]>,
    ) -> Option<Vec<Rgb>> {
        let temp = scratch(scratch_name);
        let mut files = files.to_vec();
        if let Some(bytes) = colors {
            std::fs::write(temp.path().join("colors.txt"), bytes).unwrap();
            files.push(("colors.txt", bytes.len() as u64));
        }
        let export = resolved(name, &files, &[], players_txt);
        let source = ExportSource {
            export_id: ExportId(0),
            path: temp.path().to_path_buf(),
            kind: SourceKind::Folder,
            file_name: name.to_owned(),
            display_name: name.to_owned(),
            team_name: None,
        };
        team_colors(
            &export.export,
            &ContentSource::new(&source, &MemoryBudget::new(1 << 30)),
        )
    }

    #[test]
    fn a_team_s_root_colors_txt_gives_its_valid_colors() {
        let kit = [("Kits/p1/kit.dds", 1)];
        assert_eq!(
            colors_of(
                "team_colors_two",
                "co Midcup Colors",
                &kit,
                None,
                Some(b"#c11200\n#414141\n")
            ),
            Some(vec![[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]])
        );
        // A line that gives no color, which the deep pass reported, and a fifth color past
        // the record's four.
        assert_eq!(
            colors_of(
                "team_colors_capped",
                "co Midcup Colors",
                &kit,
                None,
                Some(b"bad\n1 2 3\n4 5 6\n7 8 9\n10 11 12\n13 14 15\n")
            ),
            Some(vec![[1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12]])
        );
        assert_eq!(
            colors_of(
                "team_colors_invalid",
                "co Midcup Colors",
                &kit,
                None,
                Some(b"bad\n")
            ),
            Some(Vec::new())
        );
        assert_eq!(
            colors_of("team_colors_none", "co Midcup Colors", &kit, None, None),
            None
        );
    }

    #[test]
    fn a_referee_export_s_colors_txt_is_not_read() {
        assert_eq!(
            colors_of(
                "team_colors_referees",
                "refs Cup",
                &[("Players/Keeper/face_high.fmdl", 1)],
                Some(b"01 Keeper\n"),
                Some(b"#c11200\n")
            ),
            None
        );
    }

    /// `notes` over a folder export `co Midcup Notes`, in the scratch folder `scratch_name`, whose
    /// root `notes.txt` validation kept holding `bytes`, or without one.
    fn notes_of(scratch_name: &str, bytes: Option<&[u8]>) -> Option<String> {
        let temp = scratch(scratch_name);
        let mut export = resolved("co Midcup Notes", &[("Kits/p1/kit.dds", 1)], &[], None);
        if let Some(bytes) = bytes {
            std::fs::write(temp.path().join("notes.txt"), bytes).unwrap();
            let path = ScopePath::new("notes.txt").unwrap();
            export.export.root.notes = Some(FileDescriptor {
                size: bytes.len() as u64,
                kind: aesthetics_export::classify(path.name()),
                source: path.clone(),
                path,
            });
        }
        let source = ExportSource {
            export_id: ExportId(0),
            path: temp.path().to_path_buf(),
            kind: SourceKind::Folder,
            file_name: "co Midcup Notes".to_owned(),
            display_name: "co Midcup Notes".to_owned(),
            team_name: None,
        };
        notes(
            &export.export,
            &ContentSource::new(&source, &MemoryBudget::new(1 << 30)),
        )
    }

    #[test]
    fn a_kept_notes_txt_gives_its_text_without_its_bom_and_no_note_gives_none() {
        assert_eq!(
            notes_of(
                "notes_bom",
                Some(b"\xEF\xBB\xBFOur GK kit\r\nis invisible.\r\n")
            )
            .as_deref(),
            Some("Our GK kit\r\nis invisible.\r\n")
        );
        assert_eq!(
            notes_of("notes_plain", Some(b"Hello")).as_deref(),
            Some("Hello")
        );
        assert_eq!(notes_of("notes_none", None), None);
    }

    /// The folder source `file_name`, numbered `export_id`: the duplicate rule reads only the
    /// id and the file name.
    fn source(export_id: u64, file_name: &str) -> ExportSource {
        ExportSource {
            export_id: ExportId(export_id),
            path: file_name.into(),
            kind: SourceKind::Folder,
            file_name: file_name.to_owned(),
            display_name: file_name.to_owned(),
            team_name: aesthetics_export::team_name(file_name),
        }
    }

    /// `file_name`, numbered `export_id`, as validation leaves a clean export: identified as
    /// its name's team, holding one kit.
    fn identified(export_id: u64, file_name: &str) -> CheckedSource {
        identified_with(export_id, file_name, &[("Kits/p1/kit.dds", 1)])
    }

    /// `identified`, holding `files` (path, size).
    fn identified_with(export_id: u64, file_name: &str, files: &[(&str, u64)]) -> CheckedSource {
        let resolved = resolved(file_name, files, &[], None);
        let export = Scope::Export {
            export_id: ExportId(export_id),
        };
        CheckedSource {
            source: source(export_id, file_name),
            messages: vec![identified_message(export, &resolved.identity)],
            resolved: Some(resolved),
            parsed: None,
            team_colors: None,
            kit_menus: BTreeMap::new(),
            notes: None,
            hand_weighted: BTreeSet::new(),
            metal_models: BTreeSet::new(),
            xml_materials: XmlMaterials::new(),
            shows_kit: BTreeSet::new(),
            collar: None,
            settings: BTreeMap::new(),
            settings_refused: BTreeSet::new(),
            vram: None,
            revision: None,
            content: None,
            pictures: None,
        }
    }

    #[test]
    fn a_full_export_s_kit_with_no_colors_and_no_main_texture_has_its_colors_missing() {
        let kits = [
            ("Kits/p1/kit.dds", 1),
            ("Kits/p2/kit_back.dds", 1),
            ("Kits/g1/kit_back.dds", 1),
        ];
        let menus = BTreeMap::from([(
            KitSlot::G1,
            KitMenu {
                colors: [[0, 0, 0]; KIT_COLORS],
                icon: DEFAULT_ICON,
            },
        )]);
        let missing = |export: &ResolvedAestheticsExport| -> Vec<String> {
            kit_colors_messages(export, &menus, ExportId(0))
                .iter()
                .map(|message| match &message.scope {
                    Scope::Folder { path, .. } => {
                        format!("{} {}", message.code.code, path.as_str())
                    }
                    scope => panic!("{scope:?}"),
                })
                .collect()
        };
        let full = resolved("co Full Kits", &kits, &[], None);
        assert_eq!(missing(&full), ["kit_colors_missing Kits/p2"]);
        let midcup = resolved("co Midcup Kits", &kits, &[], None);
        assert_eq!(missing(&midcup), Vec::<String>::new());
        let referees: Vec<(&str, u64)> = [("Players/Ref A/face_high.fmdl", 1)]
            .into_iter()
            .chain(kits)
            .collect();
        let referees = resolved("refs Full Cup", &referees, &[], Some(b"01 Ref A\n"));
        assert_eq!(missing(&referees), Vec::<String>::new());
    }

    /// `file_name`, numbered `export_id`, as validation leaves an export its `NO_USE` marker
    /// disables: no identity.
    fn disabled(export_id: u64, file_name: &str) -> CheckedSource {
        let export = Scope::Export {
            export_id: ExportId(export_id),
        };
        CheckedSource {
            source: source(export_id, file_name),
            messages: vec![tool_message(
                Code::ExportDisabled,
                export,
                Disposition::DropExport,
                vec![],
            )],
            resolved: None,
            parsed: None,
            team_colors: None,
            kit_menus: BTreeMap::new(),
            notes: None,
            hand_weighted: BTreeSet::new(),
            metal_models: BTreeSet::new(),
            xml_materials: XmlMaterials::new(),
            shows_kit: BTreeSet::new(),
            collar: None,
            settings: BTreeMap::new(),
            settings_refused: BTreeSet::new(),
            vram: None,
            revision: None,
            content: None,
            pictures: None,
        }
    }

    /// Each of `sources` after the duplicate rule, as its file name, whether it is still
    /// resolved, and its messages, each as one line: severity, code, disposition and context.
    fn after_duplicate_rule(mut sources: Vec<CheckedSource>) -> Vec<(String, bool, Vec<String>)> {
        refuse_duplicate_teams(&mut sources);
        sources
            .into_iter()
            .map(|checked| {
                let export = Scope::Export {
                    export_id: checked.source.export_id,
                };
                let lines = checked
                    .messages
                    .iter()
                    .map(|message| {
                        assert_eq!(message.scope, export);
                        let context: Vec<String> = message
                            .context
                            .iter()
                            .map(|(key, value)| format!("{key}={value}"))
                            .collect();
                        format!(
                            "{:?} {} [{:?}] ({})",
                            message.severity,
                            message.code.code,
                            message.disposition,
                            context.join(", ")
                        )
                    })
                    .collect();
                (checked.source.file_name, checked.resolved.is_some(), lines)
            })
            .collect()
    }

    /// One `after_duplicate_rule` entry.
    fn outcome(file_name: &str, resolved: bool, lines: &[&str]) -> (String, bool, Vec<String>) {
        (
            file_name.to_owned(),
            resolved,
            lines.iter().map(|line| (*line).to_owned()).collect(),
        )
    }

    const IDENTIFIED_702: &str = "Info export_identified [Keep] (team=/a/, id=702)";
    const IDENTIFIED_714: &str = "Info export_identified [Keep] (team=/co/, id=714)";

    #[test]
    fn two_exports_of_one_team_are_both_refused_and_the_other_team_s_kept() {
        let duplicate = "Error duplicate_aesthetics_export [DropExport] (id=714, exports=co Midcup A, co Midcup B.zip)";
        assert_eq!(
            after_duplicate_rule(vec![
                identified(0, "a Midcup Home"),
                identified(1, "co Midcup A"),
                identified(2, "co Midcup B.zip"),
            ]),
            [
                outcome("a Midcup Home", true, &[IDENTIFIED_702]),
                outcome("co Midcup A", false, &[IDENTIFIED_714, duplicate]),
                outcome("co Midcup B.zip", false, &[IDENTIFIED_714, duplicate]),
            ]
        );
    }

    #[test]
    fn a_refused_duplicate_lets_go_of_the_source_kept_for_its_tasks() {
        let budget = MemoryBudget::new(1 << 30);
        let mut sources = vec![
            identified(0, "a Midcup Home"),
            identified(1, "co Midcup A"),
            identified(2, "co Midcup B"),
        ];
        for checked in &mut sources {
            checked.content = Some(ContentSource::new(&checked.source, &budget));
        }

        refuse_duplicate_teams(&mut sources);

        let kept: Vec<bool> = sources
            .iter()
            .map(|checked| checked.content.is_some())
            .collect();
        assert_eq!(kept, [true, false, false]);
    }

    #[test]
    fn an_archive_is_kept_when_at_most_an_eighth_of_the_cap_and_the_floor_stays_free() {
        const GIB: usize = 1 << 30;
        let cap = 8 * GIB;
        assert!(keeps_archive(GIB, 0, cap, 0));
        assert!(
            !keeps_archive(GIB + 1, 0, cap, 0),
            "over an eighth of the cap"
        );
        assert!(
            keeps_archive(GIB, 6 * GIB, cap, 0),
            "7 GiB kept leaves the floor"
        );
        assert!(
            !keeps_archive(GIB, 6 * GIB + 1, cap, 0),
            "the floor is not left"
        );
        // A cap of the floor alone leaves nothing to keep.
        assert!(!keeps_archive(1, 0, GIB, 0));
        assert!(!keeps_archive(GIB / 8, 0, GIB, 0));
        // A total past `usize` is over the cap, not a wrap into a keep.
        assert!(!keeps_archive(1, usize::MAX, usize::MAX, 0));
    }

    #[test]
    fn an_archive_is_kept_only_when_the_largest_other_archive_still_fits_beside_the_kept() {
        const GIB: usize = 1 << 30;
        let cap = 8 * GIB;
        // `cap - 7 GiB` leaves 1 GiB, exactly this archive.
        assert!(keeps_archive(GIB, 0, cap, 7 * GIB));
        assert!(!keeps_archive(GIB, 0, cap, 7 * GIB + 1));
        // Another archive over the cap acquires only on an empty budget: nothing is kept.
        assert!(!keeps_archive(GIB, 0, cap, 9 * GIB));
        assert!(!keeps_archive(1, 0, cap, 9 * GIB));
    }

    /// The validation pass over `archives`, each a `.7z` fixture and the name it is copied
    /// under, on a budget of `cap` bytes, with `after_check`: the sources it gives.
    fn seven_z_sources(
        scratch_name: &str,
        archives: &[(&str, &str)],
        cap: usize,
        after_check: AfterCheck,
    ) -> Vec<CheckedSource> {
        let temp = scratch(scratch_name);
        let exports = temp.path().join("exports");
        std::fs::create_dir_all(&exports).unwrap();
        let fixtures =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sources");
        for (fixture, name) in archives {
            std::fs::copy(fixtures.join(fixture), exports.join(name)).unwrap();
        }
        checked_sources(temp.path(), cap, after_check)
    }

    /// The validation pass for PES 2021 over the exports in `exports/` below `root`, on a budget
    /// of `cap` bytes, with `after_check`: the sources it gives.
    fn checked_sources(
        root: &std::path::Path,
        cap: usize,
        after_check: AfterCheck,
    ) -> Vec<CheckedSource> {
        let exports = root.join("exports");
        let inputs = RunInputs {
            settings: crate::settings::TeamCompilerSettings::default(),
            common: crate::testing::tool_context(root, "").common(),
            hide_ids: fpc::HideIds::CONVENTION,
            teams_list: teams_list::TeamsList::parse("ID\tName\n714\t/co/\n792\t/egg/\n").unwrap(),
            exports_root: exports.clone(),
            exports: Vec::new(),
            timestamps: false,
            made_sizes: Arc::default(),
            written_menus: Arc::default(),
        };
        let sources = reader::discover(&exports, &[]).unwrap().sources;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(2)
            .build()
            .unwrap();
        let budget = MemoryBudget::new(cap);
        let installed = InstalledPaths::Unknown;
        validation_pass(&inputs, sources, &installed, &budget, &pool, after_check)
            .unwrap()
            .sources
    }

    /// `seven_z_sources` over the fixtures `co Midcup Spring.7z` and `egg Midcup Tracer.7z`:
    /// each source's file name and the bytes its kept content holds, `None` when none is kept.
    fn seven_z_pass(
        scratch_name: &str,
        cap: usize,
        after_check: AfterCheck,
    ) -> Vec<(String, Option<usize>)> {
        let archives = ["co Midcup Spring.7z", "egg Midcup Tracer.7z"].map(|name| (name, name));
        seven_z_sources(scratch_name, &archives, cap, after_check)
            .into_iter()
            .map(|checked| {
                let held = checked.content.as_ref().map(ContentSource::held);
                (checked.source.file_name, held)
            })
            .collect()
    }

    #[test]
    fn compile_keeps_both_small_7z_exports_for_their_tasks_and_check_keeps_none() {
        // The archives decompress to 201,339 and 365,975 bytes, 567,314 kept in all: far under
        // an eighth of the cap, and the cap less the floor leaves room for both.
        assert_eq!(
            seven_z_pass("keep_7z_compile", 2 << 30, AfterCheck::KeepForTasks),
            [
                ("co Midcup Spring.7z".to_owned(), Some(201_339)),
                ("egg Midcup Tracer.7z".to_owned(), Some(365_975)),
            ]
        );
        assert_eq!(
            seven_z_pass("keep_7z_check", 2 << 30, AfterCheck::LetGo),
            [
                ("co Midcup Spring.7z".to_owned(), None),
                ("egg Midcup Tracer.7z".to_owned(), None),
            ]
        );
    }

    #[test]
    fn an_archive_the_kept_ones_leave_no_room_for_is_not_kept() {
        // The cap leaves 567,313 bytes past the floor: room for the first archive checked,
        // `co Midcup Spring.7z` (201,339 bytes), or for the tracer (365,975) alone, but 1 byte
        // short of both (567,314), so the tracer, checked second, is let go.
        assert_eq!(
            seven_z_pass(
                "keep_7z_running_total",
                (1 << 30) + 567_313,
                AfterCheck::KeepForTasks
            ),
            [
                ("co Midcup Spring.7z".to_owned(), Some(201_339)),
                ("egg Midcup Tracer.7z".to_owned(), None),
            ]
        );
    }

    #[test]
    fn a_7z_is_let_go_kept_for_its_tasks_or_let_go_after_its_pictures() {
        let archive = "egg Midcup Tracer.7z";
        for (name, after_check, pictures, content) in [
            ("7z_let_go", AfterCheck::LetGo, false, false),
            ("7z_kept", AfterCheck::KeepForTasks, false, true),
            ("7z_pictures", AfterCheck::ReadPictures, true, false),
        ] {
            let sources = seven_z_sources(name, &[(archive, archive)], 2 << 30, after_check);
            assert_eq!(sources[0].pictures.is_some(), pictures, "{name}: pictures");
            assert_eq!(sources[0].content.is_some(), content, "{name}: content");
        }
    }

    #[test]
    fn a_7z_its_names_alone_drop_is_not_decompressed_for_its_pictures() {
        // The name says neither `Full` nor `Midcup`, which drops the export before any of its
        // files is read: it holds no `notes.txt` and no roster file.
        let sources = seven_z_sources(
            "7z_no_pictures",
            &[("egg Midcup Tracer.7z", "egg Tracer.7z")],
            2 << 30,
            AfterCheck::ReadPictures,
        );
        let checked = &sources[0];
        assert_eq!(checked.messages[0].code.code, "export_tag_missing");
        let named = pictured_files(checked);
        assert_eq!(named, BTreeSet::from(["logo.png".to_owned()]), "premise");
        assert!(checked.pictures.is_none());
    }

    #[test]
    fn the_listing_that_leaves_the_check_holds_no_link_made_for_a_face_xml() {
        let temp = scratch("listing_without_made_links");
        let export = temp.path().join("exports/co Midcup Links");
        let xml = r#"<config><model level="0" type="parts" path="./face_high.model"/>
            <model level="0" type="parts" path="team_common_folder/legs.model"/></config>"#;
        for (path, contents) in [
            ("Players/05 - A/face_high.model", "junk"),
            ("Players/05 - A/face.xml", xml),
            ("Players/05 - A/pants.model.common", ""),
            ("Players/06 - B/Round.face", ""),
            ("Faces/Round/face_high.model", "junk"),
            ("Faces/Round/face.xml", xml),
            ("Common/legs.model", "junk"),
            ("Common/pants.model", "junk"),
        ] {
            let file = export.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, contents).unwrap();
        }

        let sources = checked_sources(temp.path(), 2 << 30, AfterCheck::LetGo);

        let draft = &sources[0].parsed.as_ref().unwrap().draft;
        for (folder, listed, own) in [
            (
                "Players/05 - A",
                &draft.players[0].files,
                BTreeSet::from(["face.xml", "face_high.model", "pants.model.common"]),
            ),
            (
                "Faces/Round",
                &draft.faces[0].files,
                BTreeSet::from(["face.xml", "face_high.model"]),
            ),
        ] {
            let made = ScopePath::new(&format!("{folder}/legs.model.common")).unwrap();
            assert!(
                sources[0].xml_materials.contains_key(&made),
                "premise: {folder}"
            );
            let names: BTreeSet<&str> = listed.iter().map(|file| file.path.name()).collect();
            assert_eq!(names, own, "{folder}");
        }
    }

    #[test]
    fn the_largest_other_size_leaves_out_the_one_at_its_index() {
        let sizes = [5, 9, 7];
        assert_eq!(largest_other(&sizes, 0), 9);
        assert_eq!(largest_other(&sizes, 1), 7);
        assert_eq!(largest_other(&sizes, 2), 9);
        assert_eq!(largest_other(&[5], 0), 0);
    }

    #[test]
    fn a_disabled_export_beside_one_of_its_team_is_no_duplicate() {
        assert_eq!(
            after_duplicate_rule(vec![
                identified(0, "co Midcup A"),
                disabled(1, "co Midcup B")
            ]),
            [
                outcome("co Midcup A", true, &[IDENTIFIED_714]),
                outcome(
                    "co Midcup B",
                    false,
                    &["Info export_disabled [DropExport] ()"]
                ),
            ]
        );
    }

    #[test]
    fn each_of_three_exports_of_one_team_names_all_three() {
        let duplicate = "Error duplicate_aesthetics_export [DropExport] (id=714, exports=co Midcup A, co Midcup B.zip, co Midcup C.7z)";
        assert_eq!(
            after_duplicate_rule(vec![
                identified(0, "co Midcup A"),
                identified(1, "co Midcup B.zip"),
                identified(2, "co Midcup C.7z"),
            ]),
            [
                outcome("co Midcup A", false, &[IDENTIFIED_714, duplicate]),
                outcome("co Midcup B.zip", false, &[IDENTIFIED_714, duplicate]),
                outcome("co Midcup C.7z", false, &[IDENTIFIED_714, duplicate]),
            ]
        );
    }

    #[test]
    fn a_duplicate_names_the_exports_in_export_order_not_name_order() {
        let duplicate = "Error duplicate_aesthetics_export [DropExport] (id=714, exports=co Midcup zz, co Midcup aa)";
        assert_eq!(
            after_duplicate_rule(vec![
                identified(0, "co Midcup zz"),
                identified(1, "co Midcup aa"),
            ]),
            [
                outcome("co Midcup zz", false, &[IDENTIFIED_714, duplicate]),
                outcome("co Midcup aa", false, &[IDENTIFIED_714, duplicate]),
            ]
        );
    }

    #[test]
    fn new_folders_past_the_installed_record_s_exhaust_the_pool() {
        // A record of 16 shared gloves ids leaves one free: a second new folder taking a
        // shared id needs an 18th. Every folder the record does not name is worn by two
        // slots: a one-wearer folder takes its wearer's exclusive id and is no entry.
        let record = SharedIds {
            boots: BTreeMap::new(),
            gloves: (0..16u16)
                .map(|index| (644 + index, format!("R{index:02}")))
                .collect(),
        };
        let export = |folders: u8| {
            let paths: Vec<String> = (1..=folders)
                .flat_map(|n| {
                    [
                        format!("Players/{:02} - A/S{n:02}.gloves", n * 2 - 1),
                        format!("Players/{:02} - B/S{n:02}.gloves", n * 2),
                        format!("Gloves/S{n:02}/glove_l.fmdl"),
                    ]
                })
                .collect();
            let files: Vec<(&str, u64)> = paths.iter().map(|path| (path.as_str(), 1)).collect();
            resolved("co Midcup Pool", &files, &[], None)
        };
        assert_eq!(
            pool(&export(2), PesVersion::Pes21, Some(&record)),
            [(
                "gloves_id_pool_exhausted".to_owned(),
                Disposition::DropExport,
                "18".to_owned()
            )]
        );
        assert_eq!(pool(&export(1), PesVersion::Pes21, Some(&record)), []);
        // And without a record the pool is never reached: every folder of `linking_export`
        // has the one wearer.
        assert_eq!(
            pool(
                &linking_export(18, SharedKind::Gloves, &[]),
                PesVersion::Pes21,
                None
            ),
            []
        );
    }

    #[test]
    fn links_beside_local_boots_count_only_pre_fox() {
        // On Fox each player combines its link into its own package, so no folder takes an
        // id; pre-Fox has no package of the player's own, so every folder takes its one
        // wearer's exclusive id.
        let export = linking_export(18, SharedKind::Boots, &["kit_boots.fmdl"]);
        let counts = |version: PesVersion| {
            let ids = folder_ids(
                &export.export,
                version.engine(),
                SharedKind::Boots,
                &BTreeSet::new(),
                None,
            );
            (ids.own.len(), ids.shared.len())
        };
        assert_eq!(counts(PesVersion::Pes21), (0, 0));
        assert_eq!(counts(PesVersion::Pes17), (18, 0));
    }

    #[test]
    fn a_plainly_linked_boots_folder_with_no_model_is_reported_naming_its_first_linking_player() {
        // Studs (textures only) is linked plainly by slots 05 and 09; Zebra holds a model and
        // Glb a glTF, which planning drops it for. Round is a face, a texture source; Combi is
        // linked beside slot 08's own boots on Fox, a texture source of his boots too.
        let files = [
            ("Players/05 - A/Studs.boots", 0),
            ("Players/06 - B/Zebra.boots", 0),
            ("Players/07 - C/Round.face", 0),
            ("Players/07 - C/Glb.gloves", 0),
            ("Players/08 - D/Combi.boots", 0),
            ("Players/08 - D/boots.fmdl", 1),
            ("Players/09 - E/Studs.boots", 0),
            ("Boots/Studs/studs.dds", 1),
            ("Boots/Zebra/boots.fmdl", 1),
            ("Boots/Zebra/boots.model", 1),
            ("Boots/Combi/combi.dds", 1),
            ("Gloves/Glb/glove_l.glb", 1),
            ("Faces/Round/round.dds", 1),
        ];
        let export = resolved("co Midcup Studs", &files, &[], None);
        let lines = |version| -> Vec<String> {
            no_model_messages(&export, version, ExportId(2), &BTreeSet::new())
                .into_iter()
                .map(line)
                .collect()
        };
        assert_eq!(
            lines(PesVersion::Pes21),
            ["Warning shared_folder_no_model [Keep] at Boots/Studs (player=Players/05 - A)"]
        );
        // Pre-Fox, slot 08's link is plain (his boots model is a part of his face), so Combi
        // is reported too, in the export's folder order.
        assert_eq!(
            lines(PesVersion::Pes17),
            [
                "Warning shared_folder_no_model [Keep] at Boots/Combi (player=Players/08 - D)",
                "Warning shared_folder_no_model [Keep] at Boots/Studs (player=Players/05 - A)",
            ]
        );
    }

    #[test]
    fn installed_portrait_slots_are_the_team_s_slots_whose_portrait_the_walk_holds() {
        // Slot 23, the last, so a range that stops short of it fails.
        let walked = InstalledPaths::Known(crate::bins::installed::WalkedCpks::from(
            std::collections::HashSet::from([
                "common/render/symbol/player/71403.dds".to_owned(),
                "common/render/symbol/player/71423.dds".to_owned(),
            ]),
        ));
        // PES 15-18 name the portraits `player_<id>.dds`.
        let walked_prefixed = InstalledPaths::Known(crate::bins::installed::WalkedCpks::from(
            std::collections::HashSet::from([
                "common/render/symbol/player/player_71403.dds".to_owned(),
                "common/render/symbol/player/player_71423.dds".to_owned(),
            ]),
        ));
        let co = TeamId::new(714).ok();
        let slots = BTreeSet::from([PlayerSlot::new(3).unwrap(), PlayerSlot::new(23).unwrap()]);
        for (version, installed, team_id, expected) in [
            (PesVersion::Pes21, &walked, co, Some(slots.clone())),
            (PesVersion::Pes17, &walked_prefixed, co, Some(slots.clone())),
            (PesVersion::Pes18, &walked_prefixed, co, Some(slots)),
            // PES 18 names the portraits `player_<id>.dds`, which the walk does not hold.
            (PesVersion::Pes18, &walked, co, Some(BTreeSet::new())),
            (PesVersion::Pes21, &InstalledPaths::Unknown, co, None),
            (PesVersion::Pes21, &walked, None, None),
        ] {
            let inputs = RunInputs {
                settings: crate::settings::TeamCompilerSettings::default(),
                common: studio_core::CommonSettings {
                    pes_version: version,
                    ..Default::default()
                },
                hide_ids: fpc::HideIds::CONVENTION,
                teams_list: teams_list::TeamsList::parse("ID\tName\n714\t/co/\n").unwrap(),
                exports_root: std::path::PathBuf::new(),
                exports: Vec::new(),
                timestamps: false,
                made_sizes: Arc::default(),
                written_menus: Arc::default(),
            };
            assert_eq!(
                installed_portrait_slots(&inputs, installed, team_id),
                expected,
                "{version}, {installed:?}, {team_id:?}"
            );
        }
    }

    #[test]
    fn a_marker_file_is_not_reported_as_unused() {
        // A marker where the structure pass names it (`file_type_disallowed`): no
        // `file_not_used` reports it as a file nothing reads.
        let files = [
            ("Players/03 - A/face_high.fmdl", 1),
            ("Players/03 - A/jessie/fpc_on", 1),
        ];
        let (export, issues) = resolved_with_check("co Midcup Names", &files, &[], None, false);
        assert_eq!(issues, ["file_type_disallowed"]);
        assert_eq!(names(&export, PesVersion::Pes21), Vec::<String>::new());
    }

    #[test]
    fn a_refused_or_a_referee_export_s_collar_is_free_for_the_next() {
        // The /co/ exports are refused as two of one team.
        let collar: &[(&str, u64)] = &[("Collars/collar_13.fmdl", 1), ("Kits/p1/kit.dds", 1)];
        let mut referees = identified_with(2, "dbg Midcup Home", collar);
        referees.resolved = Some(resolved(
            "refs Cup",
            &[
                ("Collars/collar_13.fmdl", 1),
                ("Players/Ref A/face_high.fmdl", 1),
            ],
            &[],
            Some(b"01 Ref A\n"),
        ));
        let mut sources = vec![
            identified_with(0, "co Midcup A", collar),
            identified_with(1, "co Midcup B", collar),
            referees,
            identified_with(3, "a Midcup Home", collar),
        ];

        finish_sources(&mut sources, PesVersion::Pes21.engine());

        assert!(sources[0].resolved.is_none() && sources[1].resolved.is_none());
        assert!(sources[2].resolved.is_some() && sources[2].collar.is_none());
        let kept = &sources[3];
        assert!(kept.collar.is_some());
        assert!(
            kept.messages
                .iter()
                .all(|message| message.code.code != "collar_id_conflict")
        );
    }
}

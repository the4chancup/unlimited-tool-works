//! The `check` command: validation (the structure pass and the deep pass) over every export,
//! reported export by export, with nothing compiled. The window's grid runs the same
//! validation over the exports that need it (`live`).

pub(crate) mod live;

use std::collections::BTreeSet;
use std::path::Path;

use aesthetics_export::{ExportCoverage, ExportIdentity};
use kit_config::KitSlot;
use studio_core::{Disposition, Message, Scope, Severity, ToolContext};
use vtree::ScopePath;

use self::live::rows::kit_folder_slot;
use crate::bins::WorkingBins;
use crate::bins::installed::{self, InstalledPaths};
use crate::bins::kit_configs::installed_kit_warnings;
use crate::cli::{self, RunInputs};
use crate::compile::OutputMode;
use crate::events::RunEvents;
use crate::messages::{Code, tool_message};
use crate::plan::{EffectiveTeamKitFpc, TeamKitEdits, TeamKits};
use crate::reader::{self, ExportSource};
use crate::templates::Templates;
use crate::validation::{
    AfterCheck, CheckedSource, ValidationPass, run_budget, run_pool, validation_pass,
};

/// The `check` command: validation, each export reported between its start and its end.
/// Textures for links and installed portraits are looked up in the installed CPKs `compile`
/// would use, with the refs CPK passed over when the exports hold a refs export that is not
/// disabled, as `compile` passes it over. Returns the worst severity reported; an exports
/// folder that cannot be read is an error.
pub(crate) fn run(inputs: &RunInputs, ctx: &ToolContext) -> anyhow::Result<Option<Severity>> {
    let mut events = RunEvents::new(ctx, inputs.timestamps);
    let discovery = reader::discover(&inputs.exports_root, &inputs.exports)?;
    for path in &discovery.skipped {
        events.message(tool_message(
            Code::ExportUpgradeUnfinished,
            Scope::Run,
            Disposition::Keep,
            vec![("path", path.display().to_string())],
        ));
    }
    let pass = validate(inputs, discovery.sources, ctx.paths().data_dir.as_deref())?;
    for message in pass.run_messages {
        events.message(message);
    }
    for checked in pass.sources {
        events.started(&checked.source);
        for message in checked.messages {
            events.message(message);
        }
        events.processed(checked.source.export_id);
    }
    Ok(events.worst())
}

/// `check`'s validation of `sources`, against the installed CPKs of [`installed_paths`], then the
/// findings on the installed kit configs ([`InstalledKits`]), with the templates of `data_dir`.
fn validate(
    inputs: &RunInputs,
    sources: Vec<ExportSource>,
    data_dir: Option<&Path>,
) -> anyhow::Result<ValidationPass> {
    let referees = reader::holds_referees(&sources);
    let installed = installed_paths(inputs, referees);
    let pool = run_pool(inputs)?;
    // No tasks follow a check, so no archive is kept past its check.
    let mut pass = validation_pass(
        inputs,
        sources,
        &installed,
        &run_budget(inputs),
        &pool,
        AfterCheck::LetGo,
    )?;
    InstalledKits::new(inputs, referees, data_dir).check(&mut pass.sources);
    Ok(pass)
}

/// What one check reads of the installed kits: their configs, which it warns about, and the menu
/// colors of the kits a finding dropped from the exports. The templates and the installed bins
/// are opened once, for the first export the check comes to that needs them (`team_kits`,
/// `dropped_kits`).
pub(crate) struct InstalledKits<'a> {
    inputs: &'a RunInputs,
    /// Whether the exports hold a refs export that is not disabled.
    referees: bool,
    data_dir: Option<&'a Path>,
    /// What was opened: nothing yet, or what `installed_bins` gave.
    bins: Option<Option<(WorkingBins, InstalledPaths)>>,
}

impl<'a> InstalledKits<'a> {
    pub(crate) fn new(
        inputs: &'a RunInputs,
        referees: bool,
        data_dir: Option<&'a Path>,
    ) -> InstalledKits<'a> {
        InstalledKits {
            inputs,
            referees,
            data_dir,
            bins: None,
        }
    }

    /// Adds to the findings of each `Midcup` team export of `sources` the Warnings a `compile`
    /// in normal mode reports as it writes the team's FPC values and collar into the installed
    /// kit configs. Nothing when the bins cannot be opened (`installed_bins`), nor when they are the
    /// bundled ones because the installed CPKs cannot be looked in.
    pub(crate) fn check(&mut self, sources: &mut [CheckedSource]) {
        let teams: Vec<(&mut Vec<Message>, TeamKits)> =
            sources.iter_mut().filter_map(team_kits).collect();
        if teams.is_empty() {
            return;
        }
        let version = self.inputs.common.pes_version;
        let Some((bins, InstalledPaths::Known(_))) = self.opened() else {
            return;
        };
        for (messages, team) in teams {
            match installed_kit_warnings(bins, &team, version) {
                Ok(warnings) => messages.extend(warnings),
                Err(error) => log::debug!("team {}'s installed kits: {error:#}", team.team_id),
            }
        }
    }

    /// Adds to the `kit_menus` of each team export of `sources` the menu icon and colors that the
    /// `UniColor.bin` a `compile` builds on holds for each kit a finding dropped from the export.
    /// Nothing for a kit it has no entry for, nor when the bins cannot be opened
    /// (`installed_bins`).
    pub(crate) fn add_dropped_menus(&mut self, sources: &mut [CheckedSource]) {
        for checked in sources {
            let Some((team_id, dropped)) = dropped_kits(checked) else {
                continue;
            };
            let Some((bins, _)) = self.opened() else {
                return;
            };
            match bins.uni_color.menus(team_id) {
                Ok(mut menus) => {
                    menus.retain(|slot, _| dropped.contains(slot));
                    checked.kit_menus.append(&mut menus);
                }
                Err(error) => log::debug!("team {team_id}'s installed menu colors: {error:#}"),
            }
        }
    }

    /// The bins, opened at the first call; `None` when they cannot be (`installed_bins`).
    fn opened(&mut self) -> Option<&mut (WorkingBins, InstalledPaths)> {
        self.bins
            .get_or_insert_with(|| installed_bins(self.inputs, self.referees, self.data_dir))
            .as_mut()
    }
}

/// The team ID of `checked`'s export and the slots of the kit folders a finding dropped from it.
/// `None` with no such slot, and for an export that is not a team's or was dropped whole. The
/// findings are read, not the slots the validated export lacks: a `Full` export whose only player
/// kit was dropped is given an empty `p1`.
fn dropped_kits(checked: &CheckedSource) -> Option<(u16, BTreeSet<KitSlot>)> {
    let resolved = checked.resolved.as_ref()?;
    let ExportIdentity::Team { id, .. } = &resolved.identity else {
        return None;
    };
    let dropped_folders: BTreeSet<&ScopePath> = checked
        .messages
        .iter()
        .filter(|message| message.disposition == Disposition::DropFolder)
        .filter_map(|message| match &message.scope {
            Scope::Folder { path, .. } => Some(path),
            Scope::Run | Scope::Export { .. } | Scope::File { .. } | Scope::RosterEntry { .. } => {
                None
            }
        })
        .collect();
    let listed = &checked.parsed.as_ref()?.draft.kits;
    let dropped: BTreeSet<KitSlot> = listed
        .iter()
        .filter(|kit| dropped_folders.contains(&kit.path))
        .filter_map(kit_folder_slot)
        .collect();
    (!dropped.is_empty()).then(|| (id.get(), dropped))
}

/// The PES folder of each `installed_bins` call, for the test that counts a check's.
#[cfg(test)]
pub(crate) static INSTALLED_BINS_CALLS: std::sync::Mutex<Vec<std::path::PathBuf>> =
    std::sync::Mutex::new(Vec::new());

/// The bins a `compile` in normal mode builds on, the installed ones or the bundled ones, and what
/// the walk of the installed CPKs took. `None` when the settings, a template or an installed bin is
/// refused, which `compile` reports.
fn installed_bins(
    inputs: &RunInputs,
    referees: bool,
    data_dir: Option<&Path>,
) -> Option<(WorkingBins, InstalledPaths)> {
    #[cfg(test)]
    INSTALLED_BINS_CALLS
        .lock()
        .unwrap()
        .push(inputs.common.pes_folder());
    let installing = OutputMode::Normal { no_deploy: false };
    let (layout, refs) = cli::compile_settings(&inputs.settings, &installing).ok()?;
    let (templates, _) = Templates::read(data_dir).ok()?;
    let (bins, installed, _) = installed::working_bins(
        &inputs.common.pes_folder(),
        layout.boundary(),
        refs.as_ref().filter(|_| referees),
        inputs.settings.multicpk_mode,
        inputs.common.pes_version,
        false,
        &templates,
    )
    .ok()?;
    Some((bins, installed))
}

/// The findings and the kits of `checked` when it is a team's `Midcup` export that sets something
/// in the installed kit configs.
fn team_kits(checked: &mut CheckedSource) -> Option<(&mut Vec<Message>, TeamKits)> {
    let resolved = checked.resolved.as_ref()?;
    let ExportIdentity::Team { id, .. } = &resolved.identity else {
        return None;
    };
    let export = &resolved.export;
    if export.coverage != ExportCoverage::Midcup {
        return None;
    }
    let edits = TeamKitEdits {
        fpc: EffectiveTeamKitFpc::of(export),
        collar: checked.collar.as_ref().map(|(_, id)| *id),
    };
    if edits.is_empty() {
        return None;
    }
    let kits = TeamKits::new(
        checked.source.export_id,
        id.get(),
        export.coverage,
        edits,
        &export.kits.kits,
    );
    Some((&mut checked.messages, kits))
}

/// The installed CPKs `compile` would use, in which a check looks up textures for links and
/// installed portraits. The refs CPK is passed over when `referees`, the exports holding a refs
/// export that is not disabled (`reader::holds_referees`).
pub(crate) fn installed_paths(inputs: &RunInputs, referees: bool) -> InstalledPaths {
    installed::installed_paths(
        &inputs.common.pes_folder(),
        inputs.settings.boundary_cpk_name(),
        referees.then_some(inputs.settings.refs_cpk_name.as_str()),
        inputs.settings.multicpk_mode,
    )
}

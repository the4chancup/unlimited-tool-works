//! The `check` command: validation (the structure pass and the deep pass) over every export,
//! reported export by export, with nothing compiled. The window's grid runs the same
//! validation (`live`).

pub(crate) mod live;

use std::path::Path;

use aesthetics_export::{ExportCoverage, ExportIdentity};
use studio_core::{Disposition, Message, Scope, Severity, ToolContext};

use crate::bins::installed::{self, InstalledPaths};
use crate::bins::kit_configs::installed_kit_warnings;
use crate::cli::{self, RunInputs};
use crate::compile::OutputMode;
use crate::events::RunEvents;
use crate::messages::{Code, tool_message};
use crate::plan::{EffectiveTeamKitFpc, TeamKitEdits, TeamKits};
use crate::reader::{self, ExportSource};
use crate::templates::Templates;
use crate::validation::{CheckedSource, ValidationPass, run_budget, run_pool, validation_pass};

/// The `check` command: validation, each export reported between its start and its end.
/// Textures for links and installed portraits are looked up in the installed CPKs `compile`
/// would use, with the refs CPK passed over when the exports hold a refs export, as `compile`
/// passes it over. Returns the worst severity reported; an exports folder that cannot be read
/// is an error.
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

/// `check`'s validation of `sources`: textures for links and installed portraits looked up in
/// the installed CPKs `compile` would use, the refs CPK passed over when the sources hold a
/// refs export; then the findings on the installed kit configs (`check_installed_kits`), with
/// the templates of `data_dir`.
pub(crate) fn validate(
    inputs: &RunInputs,
    sources: Vec<ExportSource>,
    data_dir: Option<&Path>,
) -> anyhow::Result<ValidationPass> {
    let referees = sources.iter().any(ExportSource::is_referees);
    let refs_name = referees.then_some(inputs.settings.refs_cpk_name.as_str());
    let installed = installed::installed_paths(
        &inputs.common.pes_folder(),
        inputs.settings.boundary_cpk_name(),
        refs_name,
        inputs.settings.multicpk_mode,
    );
    let pool = run_pool(inputs)?;
    // No tasks follow a check, so no archive is kept past its check.
    let mut pass = validation_pass(
        inputs,
        sources,
        &installed,
        &run_budget(inputs),
        &pool,
        false,
    )?;
    check_installed_kits(inputs, referees, data_dir, &mut pass.sources);
    Ok(pass)
}

/// Adds to each `Midcup` export's findings the Warnings a `compile` in normal mode reports as it
/// writes the team's FPC values and collar into the installed kit configs. Nothing when no
/// installed CPK can be looked in, or when the settings, a template or an installed bin is
/// refused, which `compile` reports.
fn check_installed_kits(
    inputs: &RunInputs,
    referees: bool,
    data_dir: Option<&Path>,
    sources: &mut [CheckedSource],
) {
    let teams: Vec<(&mut Vec<Message>, TeamKits)> =
        sources.iter_mut().filter_map(team_kits).collect();
    if teams.is_empty() {
        return;
    }
    let installing = OutputMode::Normal { no_deploy: false };
    let Ok((layout, refs)) = cli::compile_settings(&inputs.settings, &installing) else {
        return;
    };
    let Ok((templates, _)) = Templates::read(data_dir) else {
        return;
    };
    let version = inputs.common.pes_version;
    let Ok((mut bins, InstalledPaths::Known(_), _)) = installed::working_bins(
        &inputs.common.pes_folder(),
        layout.boundary(),
        refs.as_ref().filter(|_| referees),
        inputs.settings.multicpk_mode,
        version,
        false,
        &templates,
    ) else {
        return;
    };
    for (messages, team) in teams {
        match installed_kit_warnings(&mut bins, &team, version) {
            Ok(warnings) => messages.extend(warnings),
            Err(error) => log::debug!("team {}'s installed kits: {error:#}", team.team_id),
        }
    }
}

/// The findings and the kits of `checked` when it is a team's `Midcup` export.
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
    let kits = TeamKits::new(
        checked.source.export_id,
        id.get(),
        export.coverage,
        edits,
        &export.kits.kits,
    );
    Some((&mut checked.messages, kits))
}

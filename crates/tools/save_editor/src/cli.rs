//! The `save-editor` command line (`spec/save_editor/README.md` "CLI"): the batch surface for the
//! operations the cups script. Every command but `unpack-session` (which reads a session
//! zip) reads an explicit save; a refusal (a bad argument, an unreadable file, a team the
//! save lacks) comes before anything is written.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::anyhow;
use clap::{ArgGroup, Args, Command, FromArgMatches, Subcommand};
use pes_savefile::SaveError;
use pes_savefile::interchange::aesthetics_patch::AestheticsPatch;
use pes_savefile::interchange::team_toml::TeamToml;
use pes_savefile::ops::compare::{CompareError, DiffScope};
use pes_version::PesVersion;
use studio_core::{CliError, Recorder, RunningPes, Severity, ToolContext};
use team_widgets::violations::Wording;

use crate::events::Report;
use crate::messages::{
    Code, TOOL_ID, aatf_check_failed, aatf_ruleset_gone, aatf_violation, import_note, message,
    patch_skip,
};
use crate::session::import_sections::Sections;
use crate::session::{self, Session};
use crate::{diff, replay, settings, teams_list, texports};

// The exit codes are the command line's contract with scripts, the Compiler's meanings.
/// Exit code of a command that did its work with no Error finding.
const DONE: u8 = 0;
/// Exit code of a command that did its work with an Error finding (a patch's team the save
/// lacks).
const ERRORS: u8 = 1;
/// Exit code of a command refused before anything was written.
const INVALID: u8 = 2;
/// Exit code of a command whose write failed; what was already written stands.
const WRITE_FAILED: u8 = 3;

#[derive(Debug, Subcommand)]
enum SaveEditorCommand {
    /// Write one team of a save as a Team TOML file, or every cup team as one file each.
    ExportToml(ExportTomlArgs),
    /// Patch a save's team from a Team TOML file. The team its [team] id names takes the
    /// file's keys, and the rest of the save is untouched.
    ImportToml(ApplyArgs),
    /// Apply the Compiler's aesthetics patch (its players' looks and names) to a save.
    ApplyPatch(ApplyArgs),
    /// Import a folder of Texports (the team files that the game exports) into a save, each
    /// onto the team with the same ID.
    ImportTexports(ImportTexportsArgs),
    /// List what differs between two saves of the same PES version, for the players of the
    /// cup teams.
    Diff(DiffArgs),
    /// Check the save's cup teams against an AATF ruleset, one line per violation.
    CheckAatf(CheckAatfArgs),
    /// Merge the save's team names and ids into the data directory's teams_list.txt.
    ExportTeamsList(ExportTeamsListArgs),
    /// Write a problem report's earlier session (a zip under its sessions/ folder) back as
    /// files, its saves rebuilt.
    UnpackSession(UnpackSessionArgs),
}

/// `check-aatf <save> [--teams <list>] [--rules <file|name>]`.
#[derive(Debug, Args)]
struct CheckAatfArgs {
    /// The save to read (EDIT00000000, EDIT.bin on PES 2015).
    save: PathBuf,
    /// Only these teams, comma-separated ids and inclusive ranges (701,705-710). Without it,
    /// every team of the save in the cup range (701 to 920) is checked.
    #[arg(long, value_name = "LIST")]
    teams: Option<String>,
    /// The AATF ruleset to check against: a rules file, or when no file has that name, a
    /// built-in ruleset by its short name (dbc7, vgl27). Without it, the ruleset picked in the
    /// Save editor's toolbar dropdown is used (the aatf_ruleset setting).
    #[arg(long, value_name = "FILE|NAME")]
    rules: Option<PathBuf>,
}

/// `export-teams-list <save> [--yes]`.
#[derive(Debug, Args)]
struct ExportTeamsListArgs {
    /// The save whose teams are merged in (EDIT00000000, EDIT.bin on PES 2015).
    save: PathBuf,
    /// Write the merged list instead of only printing what would change.
    #[arg(long)]
    yes: bool,
}

/// `diff <first> <second> [--aesthetics | --gameplay] [--json]`.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("scope").args(["aesthetics", "gameplay"]))]
struct DiffArgs {
    /// The save whose values are the old ones.
    first: PathBuf,
    /// The save whose values are the new ones.
    second: PathBuf,
    /// Only the look: appearance id, boots, gloves, Copy from ID, physique, strip, face, motions,
    /// star rating, playing attitude, and the face, hair, physique and strip edit flags.
    #[arg(long)]
    aesthetics: bool,
    /// Only the rest: names, basics, abilities, positions, playing styles, skills, and the other
    /// edit flags.
    #[arg(long)]
    gameplay: bool,
    /// The report as one JSON document on stdout, for tooling.
    #[arg(long)]
    json: bool,
}

/// `<file> --base <save> --out <save> [--edit-mode-closed]`.
#[derive(Debug, Args)]
struct ApplyArgs {
    /// The Team TOML or aesthetics patch to apply.
    file: PathBuf,
    #[command(flatten)]
    saves: SaveArgs,
}

/// `import-texports <folder> --base <save> --out <save> [--gameplan] [--edit-mode-closed]`.
#[derive(Debug, Args)]
struct ImportTexportsArgs {
    /// The folder of Texports, read with its subfolders. The files can have any name.
    folder: PathBuf,
    /// Import only the tactics: the players, names and looks stay as the save has them.
    #[arg(long)]
    gameplan: bool,
    #[command(flatten)]
    saves: SaveArgs,
}

/// `--base <save> --out <save> [--edit-mode-closed]`, the arguments of every command that
/// writes a save: the save it changes, and where the result goes (`--out` may be `--base`; an
/// existing file there is first copied to `<out>.bak`).
#[derive(Debug, Args)]
struct SaveArgs {
    /// The save to read (EDIT00000000, EDIT.bin on PES 2015), which is never written unless it
    /// is also --out.
    #[arg(long, value_name = "SAVE")]
    base: PathBuf,
    /// Where the changed save goes. An existing file there is kept as <out>.bak when it is
    /// written.
    #[arg(long, value_name = "SAVE")]
    out: PathBuf,
    /// The game's Edit mode is closed: write the game's own save even while its PES runs.
    #[arg(long)]
    edit_mode_closed: bool,
}

/// `unpack-session <session zip> <folder>`.
#[derive(Debug, Args)]
struct UnpackSessionArgs {
    /// The session's zip.
    bundle: PathBuf,
    /// The folder to write into: new, or empty.
    folder: PathBuf,
}

/// `export-toml <save> --team <id> --out <file>` or `--all-teams --out-dir <folder>`: the
/// two forms are exclusive, one is required, and each takes its own destination.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("selection").required(true).args(["team", "all_teams"]))]
struct ExportTomlArgs {
    /// The save to read (EDIT00000000, EDIT.bin on PES 2015).
    save: PathBuf,
    /// The one team to write, by id.
    #[arg(long, value_name = "ID", requires = "out")]
    team: Option<u32>,
    /// The file the one team goes to. It is replaced when it exists.
    #[arg(short, long, value_name = "FILE", requires = "team")]
    out: Option<PathBuf>,
    /// Every cup team of the save (ids 701 to 920), one <id>.toml each.
    #[arg(long, requires = "out_dir")]
    all_teams: bool,
    /// The folder the <id>.toml files go in. It is created when missing, and files already
    /// there are replaced.
    #[arg(long, value_name = "FOLDER", requires = "all_teams")]
    out_dir: Option<PathBuf>,
}

/// The `save-editor` subcommand and its own subcommands.
pub(crate) fn command() -> Command {
    SaveEditorCommand::augment_subcommands(Command::new(TOOL_ID).subcommand_required(true))
}

/// Runs a parsed `save-editor` command. `running` is the running-PES probe the commands that
/// write a save ask before writing.
pub(crate) fn run(
    matches: &clap::ArgMatches,
    ctx: &ToolContext,
    running: fn() -> Vec<RunningPes>,
) -> Result<u8, CliError> {
    let command = SaveEditorCommand::from_arg_matches(matches)
        .map_err(|error| CliError::new(INVALID, error))?;
    let mut report = Report::new(ctx);
    match command {
        SaveEditorCommand::ExportToml(args) => export_toml(&args, &mut report)?,
        SaveEditorCommand::ImportToml(args) => import_toml(&args, running, &mut report)?,
        SaveEditorCommand::ApplyPatch(args) => apply_patch(&args, running, &mut report)?,
        SaveEditorCommand::ImportTexports(args) => import_texports(&args, running, &mut report)?,
        SaveEditorCommand::Diff(args) => diff_saves(&args, &mut report)?,
        SaveEditorCommand::CheckAatf(args) => check_aatf(&args, ctx, &mut report)?,
        SaveEditorCommand::ExportTeamsList(args) => {
            export_teams_list(&args, ctx.paths().data_dir.as_deref(), &mut report)?;
        }
        SaveEditorCommand::UnpackSession(args) => {
            let bundle = replay::unpackable_bundle(&args.bundle, &args.folder).map_err(invalid)?;
            replay::unpack_bundle(&bundle, &args.folder)
                .map_err(|error| CliError::new(WRITE_FAILED, error))?;
        }
    }
    Ok(exit_code(report.worst()))
}

/// `ERRORS` when a finding was an Error, else `DONE`, warnings and notes included.
fn exit_code(worst: Option<Severity>) -> u8 {
    match worst {
        Some(Severity::Error | Severity::Fatal) => ERRORS,
        Some(Severity::Warning | Severity::Info) | None => DONE,
    }
}

/// A refusal before anything was written.
fn invalid(error: anyhow::Error) -> CliError {
    CliError::new(INVALID, error)
}

/// The refusal a writing command makes while the PES of the save's `version` runs, `written`
/// is its own save and it was not given `--edit-mode-closed` (`edit_mode_closed`): the game
/// can write the save it holds over the file when the member leaves its Edit mode. A game of
/// another version, or a write to any other file, never writes this save, so it does not
/// refuse.
fn refuse_while_running(
    running: &[RunningPes],
    version: PesVersion,
    written: &Path,
    edit_mode_closed: bool,
) -> Result<(), CliError> {
    session::refuse_while_running(running, version, written, edit_mode_closed).map_err(invalid)
}

/// Opens the save a command reads; an unreadable one is a refusal.
fn open(path: &Path) -> Result<Session, CliError> {
    Session::open(path, Recorder::default()).map_err(invalid)
}

/// Whether both paths name one file, however each is spelled. A missing file is no other's.
fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Opens the save that a command changes and writes to `--out`, refused when it is the backup
/// that the write would replace, and while its own game runs (`refuse_while_running`).
fn open_to_write(saves: &SaveArgs, running: fn() -> Vec<RunningPes>) -> Result<Session, CliError> {
    let mut backup = saves.out.clone().into_os_string();
    backup.push(".bak");
    if saves.out.exists() && same_file(&saves.base, Path::new(&backup)) {
        return Err(invalid(anyhow!(
            "--base {}: writing --out would replace this backup, so copy it to another name and \
             use the copy as --base",
            saves.base.display()
        )));
    }
    let session = open(&saves.base)?;
    refuse_while_running(
        &running(),
        session.version(),
        &saves.out,
        saves.edit_mode_closed,
    )?;
    Ok(session)
}

/// Reads the text file a command applies; an unreadable one is a refusal naming it.
fn read_text(path: &Path) -> Result<String, CliError> {
    fs::read_to_string(path).map_err(|error| {
        invalid(anyhow!(
            "{}: cannot read the file ({error})",
            path.display()
        ))
    })
}

/// Writes `text` to `path`, replacing an existing file; a failure names the file.
fn write_text(path: &Path, text: &str) -> Result<(), CliError> {
    fs::write(path, text.as_bytes()).map_err(|error| {
        CliError::new(
            WRITE_FAILED,
            anyhow!("{}: cannot write the file ({error})", path.display()),
        )
    })
}

/// Writes the session's save to `out`; a failure is the write-failed code. Two teams with one
/// manager, or a manager no record has, are found before the file is touched, so they are a
/// refusal.
fn write_save(session: &Session, out: &Path) -> Result<(), CliError> {
    session.write(out).map_err(|error| {
        let refused = matches!(
            error.downcast_ref(),
            Some(SaveError::SharedManager { .. } | SaveError::NoManager { .. })
        );
        CliError::new(if refused { INVALID } else { WRITE_FAILED }, error)
    })
}

/// `write_save` to `--out`, skipped when the command `applied` nothing and `--out` is
/// `--base`: that write would change nothing but turn the save's `.bak` over, losing the
/// previous backup.
fn write_applied(session: &Session, saves: &SaveArgs, applied: bool) -> Result<(), CliError> {
    if !applied && same_file(&saves.base, &saves.out) {
        return Ok(());
    }
    write_save(session, &saves.out)
}

/// `import-toml`: the document is parsed and applied in memory first, so a document the lib
/// refuses (a team's name, short name or banner too long, a key it does not know) refuses
/// the command with `--out` unwritten; each note is one line, emitted once `--out` is
/// written, so a failed write reports no note.
fn import_toml(
    args: &ApplyArgs,
    running: fn() -> Vec<RunningPes>,
    report: &mut Report,
) -> Result<(), CliError> {
    let mut session = open_to_write(&args.saves, running)?;
    let text = read_text(&args.file)?;
    let document = TeamToml::parse(&text)
        .map_err(|error| invalid(anyhow!("{}: {error}", args.file.display())))?;
    let notes = session.import_team(&document).map_err(invalid)?;
    let lines: Vec<_> = notes.iter().map(import_note).collect();
    write_save(&session, &args.saves.out)?;
    for line in lines {
        report.message(line);
    }
    Ok(())
}

/// `apply-patch`: a version or allocation-scheme mismatch is refused before anything is
/// touched; a team or player the save lacks is an Error finding and the rest is written
/// (SE-PAT-12 aside).
/// The applied and skipped lines are emitted once `--out` is written, or once the write is
/// skipped because the patch applied no player in place (SE-PAT-12), so a failed write
/// reports none of them.
fn apply_patch(
    args: &ApplyArgs,
    running: fn() -> Vec<RunningPes>,
    report: &mut Report,
) -> Result<(), CliError> {
    let mut session = open_to_write(&args.saves, running)?;
    let text = read_text(&args.file)?;
    let patch = AestheticsPatch::parse(&text)
        .map_err(|error| invalid(anyhow!("{}: {error}", args.file.display())))?;
    let summary = session
        .apply_patch(&patch)
        .map_err(|error| invalid(anyhow!("{}: {error}", args.file.display())))?;
    let mut lines = Vec::new();
    for team in &summary.applied_teams {
        // A team is applied only when at least one of its players was written: a team the
        // save holds whose every patch player it lacks prints only their skips (a cup
        // player id is its team's id x 100 + slot).
        if summary
            .applied_players
            .iter()
            .any(|player| player / 100 == *team)
        {
            lines.push(message(
                Code::PatchTeamApplied,
                vec![("team", team.to_string())],
            ));
        }
    }
    for skip in &summary.skipped {
        lines.push(patch_skip(*skip));
    }
    // SE-PAT-12: the save may hold none of the patch's players.
    write_applied(&session, &args.saves, !summary.applied_players.is_empty())?;
    for line in lines {
        report.message(line);
    }
    Ok(())
}

/// `import-texports`: a folder with no Texport is refused before anything is touched; a file
/// that cannot be imported is an Error finding, and the other teams are written. The lines
/// are emitted once `--out` is written, or once the write is skipped (`write_applied`), so a
/// failed write reports none of them.
fn import_texports(
    args: &ImportTexportsArgs,
    running: fn() -> Vec<RunningPes>,
    report: &mut Report,
) -> Result<(), CliError> {
    let mut session = open_to_write(&args.saves, running)?;
    let files = texports::read_folder(&args.folder).map_err(invalid)?;
    let chosen = Sections {
        stats: !args.gameplan,
        aesthetics: !args.gameplan,
        gameplan: true,
    };
    let outcome = texports::import(&mut session, &files, chosen);
    write_applied(&session, &args.saves, outcome.any_imported)?;
    for line in outcome.lines {
        report.message(line);
    }
    Ok(())
}

/// `export-toml`: every team's text is built before the first file is written, so a team
/// that cannot be exported refuses the command with nothing written.
fn export_toml(args: &ExportTomlArgs, report: &mut Report) -> Result<(), CliError> {
    let session = open(&args.save)?;
    let files: Vec<(u32, PathBuf, String)> = match (args.team, &args.out, &args.out_dir) {
        (Some(id), Some(out), _) => {
            // An --out naming the save itself is refused before anything is written: the
            // no-backup rule is for a Team TOML, and replacing the save with one would
            // lose it.
            if same_file(out, &args.save) {
                return Err(invalid(anyhow!(
                    "--out {}: that is the save being read, and a Team TOML written over it would lose it",
                    out.display()
                )));
            }
            vec![(id, out.clone(), session.export_team(id).map_err(invalid)?)]
        }
        (None, _, Some(out_dir)) => {
            let mut files = Vec::new();
            for id in session.cup_team_ids() {
                let path = out_dir.join(format!("{id}.toml"));
                files.push((id, path, session.export_team(id).map_err(invalid)?));
            }
            if files.is_empty() {
                return Err(invalid(anyhow!(
                    "the save holds no cup team (ids 701 to 920)"
                )));
            }
            fs::create_dir_all(out_dir).map_err(|error| {
                CliError::new(
                    WRITE_FAILED,
                    anyhow!("{}: cannot create the folder ({error})", out_dir.display()),
                )
            })?;
            files
        }
        // clap requires one form and each form's destination.
        (Some(_), None, _) | (None, _, None) => {
            return Err(invalid(anyhow!(
                "export-toml takes --team <id> with --out <file>, or --all-teams with --out-dir <folder>"
            )));
        }
    };
    for (id, path, text) in files {
        write_text(&path, &text)?;
        report.message(message(
            Code::TeamExported,
            vec![
                ("team", id.to_string()),
                ("path", path.display().to_string()),
            ],
        ));
    }
    Ok(())
}

/// `diff`: the comparator's report as findings; differences are its output, so the exit
/// code is 0, and two versions are refused.
fn diff_saves(args: &DiffArgs, report: &mut Report) -> Result<(), CliError> {
    let first = open(&args.first)?;
    let second = open(&args.second)?;
    let scope = match (args.aesthetics, args.gameplay) {
        (true, false) => Some(DiffScope::Aesthetics),
        (false, true) => Some(DiffScope::Gameplay),
        // clap makes the two flags exclusive.
        (false, false) | (true, true) => None,
    };
    let result = if args.json {
        diff::report_json(first.file(), second.file(), scope, report)
    } else {
        diff::report(first.file(), second.file(), scope, report)
    };
    result.map_err(|error| match error {
        CompareError::VersionMismatch { a, b } => invalid(anyhow!(
            "the first save is a {a} save and the second a {b} one, but both must be of the same \
             version"
        )),
        CompareError::Codec(_) => invalid(error.into()),
    })
}

/// `check-aatf`: the ruleset is `--rules`, else the one the `aatf_ruleset` setting picks
/// (`rules`); a `--rules` file that does not read or fails load-time validation is refused
/// naming it, so the command doubles as a rules file's check. The teams are checked in
/// parallel on the one loaded file (each check is ~50 ms of script) and reported in id order; a
/// team's failed check is an error line and the other teams are still reported; a violation is
/// one line at its severity, suggestions aside, a height row's players named in its problem.
fn check_aatf(
    args: &CheckAatfArgs,
    ctx: &ToolContext,
    report: &mut Report,
) -> Result<(), CliError> {
    let rules = rules(args, ctx, report)?;
    let session = open(&args.save)?;
    let ids = match &args.teams {
        Some(text) => parse_teams(text).map_err(|error| invalid(anyhow!("--teams: {error}")))?,
        None => {
            let mut ids: Vec<u32> = session.cup_team_ids().collect();
            if ids.is_empty() {
                return Err(invalid(anyhow!(
                    "the save holds no cup team (ids 701 to 920)"
                )));
            }
            ids.sort_unstable();
            ids
        }
    };
    for id in &ids {
        if session.file().team(*id).is_none() {
            return Err(invalid(anyhow!("the save has no team {id}")));
        }
    }
    let views = session::rules::team_views(session.file(), &ids);
    let results = session::rules::check_teams(&rules, &views);
    let listed = session::rules::listed_players(session.file(), &ids);
    for ((id, result), players) in ids.into_iter().zip(results).zip(&listed) {
        let violations = match result {
            Ok(check) => check.violations,
            Err(error) => {
                report.message(aatf_check_failed(id, error));
                continue;
            }
        };
        for violation in violations {
            let severity = match violation.severity {
                aatf::Severity::Error => Severity::Error,
                aatf::Severity::Warning => Severity::Warning,
                // Suggestions are not printed: there is nothing to fix in an unused allowance.
                aatf::Severity::Suggestion => continue,
            };
            report.message(aatf_violation(
                id,
                players,
                &violation,
                Wording {
                    ruleset: rules.ruleset(),
                    version: session.version(),
                },
                severity,
            ));
        }
    }
    Ok(())
}

/// The ruleset `check-aatf` checks against: `--rules`, a command-line path used as given
/// when a file has that name, else a built-in ruleset's stem, else refused with the stems
/// listed; without it, the `aatf_ruleset` setting resolved as the window resolves it
/// (`session::rules::resolve`), a choice that is gone reported as a warning line.
fn rules(
    args: &CheckAatfArgs,
    ctx: &ToolContext,
    report: &mut Report,
) -> Result<Arc<aatf::Rules>, CliError> {
    if let Some(path) = &args.rules {
        if path.is_file() {
            return session::rules::load_file(path)
                .map(Arc::new)
                .map_err(invalid);
        }
        let name = path.to_string_lossy();
        return aatf::builtin(&name).map(Arc::new).ok_or_else(|| {
            let stems: Vec<&str> = session::rules::builtins()
                .iter()
                .map(|(stem, _)| *stem)
                .collect();
            invalid(anyhow!(
                "--rules {name}: no rules file has that name, and no built-in ruleset either \
                 (the built-in ones are {})",
                stems.join(", ")
            ))
        });
    }
    // A toml error's text ends with a newline, which would leave a blank line under `error: `.
    let settings = settings::from_table(&ctx.tool_settings(TOOL_ID)).map_err(|error| {
        invalid(anyhow!(
            "the [{TOOL_ID}] settings cannot be read: {}",
            error.to_string().trim_end()
        ))
    })?;
    let imported = session::rules::imported(ctx.paths().data_dir.as_deref());
    let choice = session::rules::resolve(&settings.aatf_ruleset, &imported);
    if choice.notice.is_some() {
        report.message(aatf_ruleset_gone(
            &settings.aatf_ruleset,
            &choice.rules.ruleset().name,
        ));
    }
    Ok(choice.rules)
}

/// `--teams`' list: comma-separated ids and inclusive ranges (`701,705-710`), sorted with
/// duplicates dropped; a malformed item or a range whose start is past its end is an `Err`
/// naming it.
fn parse_teams(text: &str) -> Result<Vec<u32>, String> {
    let mut ids = Vec::new();
    for item in text.split(',') {
        let item = item.trim();
        let (start, end) = match item.split_once('-') {
            Some((first, last)) => (
                first
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| format!("{item:?} is not a team id or a range"))?,
                last.trim()
                    .parse::<u32>()
                    .map_err(|_| format!("{item:?} is not a team id or a range"))?,
            ),
            None => {
                let id = item
                    .parse::<u32>()
                    .map_err(|_| format!("{item:?} is not a team id or a range"))?;
                (id, id)
            }
        };
        if start > end {
            return Err(format!("{item:?} is a range whose start is past its end"));
        }
        ids.extend(start..=end);
    }
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

/// `export-teams-list`: the save's teams merged into the data directory's list, the summary
/// one line per change, the file written only with `--yes`. A data directory that cannot
/// take the file (none chosen yet, or unwritable, found by attempting the write) is the
/// `teams_list_read_only` error with nothing written. A dropped change is an error too; the
/// other changes are written.
fn export_teams_list(
    args: &ExportTeamsListArgs,
    data_dir: Option<&Path>,
    report: &mut Report,
) -> Result<(), CliError> {
    let session = open(&args.save)?;
    if session.cup_team_ids().next().is_none() {
        return Err(invalid(anyhow!(
            "the save holds no cup team (ids 701 to 920)"
        )));
    }
    // The working list is read before the first finding: a refusal emits nothing, and a
    // list that cannot be read is one (the upstream list is never merged over it).
    let path = data_dir.map(|dir| dir.join(teams_list::FILE_NAME));
    let working = teams_list::load_working(path.as_deref()).map_err(invalid)?;
    let (incoming, duplicates) = teams_list::from_save(session.file());
    for duplicate in &duplicates {
        report.message(message(
            Code::TeamsListNameDuplicate,
            vec![
                ("team", duplicate.team.to_string()),
                ("name", duplicate.name.as_str().to_owned()),
                ("kept", duplicate.kept.to_string()),
            ],
        ));
    }
    let (merged, summary) = teams_list::reconcile(&working, &incoming);
    for (id, name) in &summary.added {
        report.message(message(
            Code::TeamsListAdded,
            vec![
                ("team", id.get().to_string()),
                ("name", name.as_str().to_owned()),
            ],
        ));
    }
    for (name, old, new) in &summary.overridden {
        report.message(message(
            Code::TeamsListOverridden,
            vec![
                ("name", name.as_str().to_owned()),
                ("old", old.get().to_string()),
                ("new", new.get().to_string()),
            ],
        ));
    }
    for (id, name) in &summary.unresolved {
        report.message(message(
            Code::TeamsListUnresolved,
            vec![
                ("team", id.get().to_string()),
                ("name", name.as_str().to_owned()),
            ],
        ));
    }
    // `placeholders_added` stays empty: the save's list carries team rows alone.
    report.message(message(
        Code::TeamsListKept,
        vec![("count", summary.kept.to_string())],
    ));
    let shown = path.as_deref().map_or_else(
        || teams_list::FILE_NAME.to_owned(),
        |path| path.display().to_string(),
    );
    if !args.yes {
        report.message(message(Code::TeamsListNotWritten, vec![("path", shown)]));
        return Ok(());
    }
    let written = match &path {
        Some(path) => teams_list::write(path, &merged),
        None => Err(io::Error::other("no data directory is chosen yet")),
    };
    match written {
        Ok(()) => report.message(message(Code::TeamsListWritten, vec![("path", shown)])),
        Err(error) => report.message(message(
            Code::TeamsListReadOnly,
            vec![("path", shown), ("error", error.to_string())],
        )),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_code_is_one_for_an_error_and_zero_otherwise() {
        assert_eq!(exit_code(None), 0);
        assert_eq!(exit_code(Some(Severity::Info)), 0);
        assert_eq!(exit_code(Some(Severity::Warning)), 0);
        assert_eq!(exit_code(Some(Severity::Error)), 1);
        assert_eq!(exit_code(Some(Severity::Fatal)), 1);
    }

    #[test]
    fn refuse_while_running_refuses_only_a_write_to_the_games_own_save() {
        let game = |version| RunningPes { version, exe: None };
        let own = Path::new(
            "KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000",
        );
        let plain = Path::new("scratch/EDIT00000000");
        assert!(refuse_while_running(&[], PesVersion::Pes21, own, false).is_ok());
        assert!(
            refuse_while_running(&[game(PesVersion::Pes15)], PesVersion::Pes21, own, false).is_ok()
        );
        assert!(
            refuse_while_running(&[game(PesVersion::Pes21)], PesVersion::Pes21, plain, false)
                .is_ok()
        );
        let error = refuse_while_running(&[game(PesVersion::Pes21)], PesVersion::Pes21, own, false)
            .unwrap_err();
        assert_eq!(error.exit_code, 2);
        assert!(error.error.to_string().contains("PES 2021"));
        assert!(
            refuse_while_running(&[game(PesVersion::Pes21)], PesVersion::Pes21, own, true).is_ok()
        );
    }

    #[test]
    fn parse_teams_reads_ids_and_inclusive_ranges_sorted_without_duplicates() {
        assert_eq!(parse_teams("718").unwrap(), vec![718]);
        assert_eq!(
            parse_teams("705-707,701,706").unwrap(),
            vec![701, 705, 706, 707]
        );
        for text in ["710-705", "7x", ""] {
            assert!(parse_teams(text).is_err(), "{text}");
        }
    }

    #[test]
    fn export_toml_requires_one_form_with_its_own_destination() {
        let parse = |args: &[&str]| {
            command()
                .try_get_matches_from(std::iter::once("save-editor").chain(args.iter().copied()))
        };
        assert!(parse(&["export-toml", "EDIT", "--team", "714", "--out", "a.toml"]).is_ok());
        assert!(parse(&["export-toml", "EDIT", "--all-teams", "--out-dir", "teams"]).is_ok());
        for bad in [
            vec!["export-toml", "EDIT"],
            vec!["export-toml", "EDIT", "--team", "714"],
            vec!["export-toml", "EDIT", "--all-teams"],
            vec!["export-toml", "EDIT", "--team", "714", "--out-dir", "teams"],
            vec![
                "export-toml",
                "EDIT",
                "--team",
                "714",
                "--out",
                "a.toml",
                "--all-teams",
                "--out-dir",
                "t",
            ],
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
    }

    // SE-TOML-10
    #[test]
    fn export_toml_all_teams_writes_the_cup_teams_alone() {
        use crate::test_support::cup_save::{OUTSIDE_TEAM, outside_cup_file};
        use crate::test_support::{TEST_SALT, cli_stdout, scratch};

        let dir = scratch("export_toml_cup_teams");
        let (file, _) = outside_cup_file(PesVersion::Pes21);
        fs::write(dir.join("EDIT"), file.to_bytes(&TEST_SALT).unwrap()).unwrap();
        let save = dir.join("EDIT").display().to_string();
        let out = dir.join("teams");
        let out_dir = out.display().to_string();
        cli_stdout(
            &dir,
            &["export-toml", &save, "--all-teams", "--out-dir", &out_dir],
        );
        let mut written: Vec<String> = fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        written.sort();
        let mut expected: Vec<String> = file
            .teams()
            .iter()
            .filter(|team| team.id != OUTSIDE_TEAM)
            .map(|team| format!("{}.toml", team.id))
            .collect();
        expected.sort();
        assert_eq!(expected.len(), 219, "premise: 219 cup teams");
        assert_eq!(written, expected, "one file per cup team, no 300.toml");

        // Named by its id, team 300 is written.
        let single = dir.join("300.toml");
        let single_arg = single.display().to_string();
        cli_stdout(
            &dir,
            &["export-toml", &save, "--team", "300", "--out", &single_arg],
        );
        let text = fs::read_to_string(&single).expect("team 300's file is written");
        assert!(text.contains("id = 300"), "team 300's own file: {text}");
    }

    #[test]
    fn a_command_is_required() {
        // A bare `save-editor` is a usage refusal: the parse fails before a command runs,
        // so nothing is written.
        let error = command().try_get_matches_from(["save-editor"]).unwrap_err();
        assert_eq!(error.exit_code(), 2);
        assert_eq!(
            error.to_string().lines().next().unwrap(),
            "error: 'save-editor' requires a subcommand but one was not provided"
        );
    }

    #[test]
    fn parse_teams_trims_around_items_and_range_ends() {
        assert_eq!(
            parse_teams(" 701 , 705 - 707 ").unwrap(),
            vec![701, 705, 706, 707]
        );
        assert_eq!(parse_teams("701, 702").unwrap(), vec![701, 702]);
        assert_eq!(parse_teams("705 -707").unwrap(), vec![705, 706, 707]);
        assert_eq!(parse_teams("705- 707").unwrap(), vec![705, 706, 707]);
    }
}

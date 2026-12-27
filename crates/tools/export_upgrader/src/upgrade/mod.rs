//! `upgrade`: each old export read (`read.rs`) up to the write, then
//! written under its derived name and validated, in the order
//! `spec/export_upgrader.md` "CLI" gives: the invocation checks first
//! (nothing written by a refusal), then the read — the source, the
//! identity, what would be written, its findings returned for the write to send —
//! then the write: the staging folder claimed, the files written, the
//! migration report and the shared validation's findings on what was
//! written. A run of several exports writes them one after the other, each
//! as if it ran alone, while it reads the next ones (`ahead.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use aesthetics_export::{
    CanonicalListing, ListedEntry, ListedKind, SmallMetadata, SourceError, ValidationContext,
    ValidationIssue, is_small_metadata, parse_listing,
};
use anyhow::anyhow;
use pes_savefile::EditFile;
use pes_version::PesVersion;
use studio_core::{
    CliError, Disposition, ExportId, Message, PipelineEvent, PipelineEventEnvelope, RunId, Scope,
    Severity, ToolContext,
};
use teams_list::TeamName;

pub(crate) use self::read::{ExportRead, ReadOutcome, TeamNotInSave, read_export};
use crate::ahead::read_ahead;
use crate::cancel::RunCancel;
use crate::cli::{ABORTED, CLEAN, ERRORS, INVALID, UpgradeArgs};
use crate::messages::{Code, INPUT, OUTPUT, extract_failed, issue_message, tool_message};
use crate::source::{self, FolderListing, SourceFailure};
use crate::staging::{claim_staging, finish_staging, write_output_file, write_planned};

mod read;

/// The run id of a command's first run. Each export `upgrade` runs is a run
/// of its own, numbered on from this one, so the export ids `INPUT` and
/// `OUTPUT` always name the current export's input and output.
pub(crate) const FIRST_RUN: RunId = RunId(1);

/// The input path made absolute, so its name and parent are the export's own:
/// `upgrade .` run inside an export resolves to the export folder itself, and
/// `upgrade ..` to its parent — `absolute` keeps a trailing `..` on POSIX, so
/// a path with no file name after it is canonicalized (the folder it points
/// at).
pub(crate) fn resolve_input(path: &Path) -> Result<PathBuf, CliError> {
    let resolved = std::path::absolute(path).map_err(|error| {
        invalid(anyhow!(
            "cannot resolve the path {}: {error}",
            path.display()
        ))
    })?;
    let resolved = if resolved.file_name().is_some() {
        resolved
    } else {
        fs::canonicalize(&resolved).map_err(|error| {
            invalid(anyhow!(
                "cannot resolve the path {}: {error}",
                path.display()
            ))
        })?
    };
    // A filesystem root still has no file name: it is no export (and
    // `source_name`'s `expect` holds).
    if resolved.file_name().is_none() {
        return Err(invalid(anyhow!(
            "{} is a filesystem root, not an export",
            path.display()
        )));
    }
    Ok(resolved)
}

/// The run's verdict: `migration_clean` and
/// exit 0 when no finding is an Error or Fatal and none dropped what a clean
/// upgrade keeps ([`drops_content`]); `migration_not_clean` and exit 1 otherwise,
/// a Warning that drops a folder included, since the compile would lose it.
pub(crate) fn verdict(worst: Option<Severity>, dropped: bool) -> (Code, u8) {
    if worst.is_none_or(|worst| worst < Severity::Error) && !dropped {
        (Code::MigrationClean, CLEAN)
    } else {
        (Code::MigrationNotClean, ERRORS)
    }
}

/// Whether `message` drops something a clean upgrade keeps. A leftover is none: the Studio export
/// is complete without it, and the Warning tells the author what was left behind. Nor is the
/// `.ftex` of a resolved `.dds`/`.ftex` pair, whose `.dds` stays, nor a far-hidden model, which
/// never drew anything in game.
fn drops_content(message: &Message) -> bool {
    message.disposition != Disposition::Keep
        && message.code.code.as_ref() != Code::LeftoverDropped.as_str()
        && message.code.code.as_ref() != Code::TextureDuplicateDropped.as_str()
        && message.code.code.as_ref() != Code::ModelFarDropped.as_str()
}

/// `message` as a member is shown it, by the run and by the window's read alike: one that keeps
/// an upgrade from being clean drops the export, since the upgrade then writes nothing.
pub(crate) fn as_reported(mut message: Message) -> Message {
    if message.scope.export_id().is_some() && stops_export(&message) {
        message.disposition = Disposition::DropExport;
    }
    message
}

/// Whether `message` keeps an upgrade from being clean, by [`verdict`]'s rule: a Warning that
/// drops a folder does, as an Error does.
pub(crate) fn stops_export(message: &Message) -> bool {
    drops_content(message) || message.severity >= Severity::Error
}

/// What the run upgrades: a team's export or the referee package. The
/// Studio format names no team ID: the save's team is found by name,
/// whatever ID the save gives it.
#[derive(Debug)]
pub(crate) enum Identity {
    /// A team, by the canonical `/xx/` name.
    Team {
        /// The canonical `/xx/` name.
        name: TeamName,
    },
    /// A referee export; its name's first word is `refs`.
    Referees,
}

/// A run's event stream: the findings it reports to the console (one line
/// each) or the shell, and the worst severity among them and whether any
/// drops something, which decide the exit code.
pub(crate) struct RunEvents {
    ctx: ToolContext,
    run_id: RunId,
    worst: Option<Severity>,
    dropped: bool,
    processed_sent: bool,
    cancel: Arc<RunCancel>,
}

impl RunEvents {
    /// Events of the run `run_id` sent through `ctx`, none yet.
    fn new(ctx: &ToolContext, run_id: RunId) -> RunEvents {
        // A clone shares the context's channels, so the events reach the same
        // receivers.
        RunEvents {
            ctx: ctx.clone(),
            run_id,
            worst: None,
            dropped: false,
            processed_sent: false,
            cancel: Arc::default(),
        }
    }

    /// The event stream of the run after this one, none of its events sent
    /// yet: the next export of a run of several.
    fn next_run(&self) -> RunEvents {
        RunEvents::new(&self.ctx, RunId(self.run_id.0 + 1)).cancelled_by(&self.cancel)
    }

    /// The event stream reading `cancel`'s checks instead of a never-cancelled
    /// one.
    fn cancelled_by(mut self, cancel: &Arc<RunCancel>) -> RunEvents {
        self.cancel = Arc::clone(cancel);
        self
    }

    /// The run's cancel check before an export or a planned file.
    pub(crate) fn stop_here(&self) -> bool {
        self.cancel.stop_here()
    }

    /// Whether the run stopped for the cancel.
    fn stopped_run(&self) -> bool {
        self.cancel.stopped_run()
    }

    /// How many exports the command runs one after the other, sent before
    /// the first: the console's progress line counts them all from its
    /// first frame.
    fn exports_expected(&self, total: usize) {
        self.emit(None, PipelineEvent::ExportsExpected { total });
    }

    /// A line printed as it is, around the findings (a run of several
    /// exports' naming lines and tally).
    fn output(&self, line: String) {
        self.emit(None, PipelineEvent::Output(line));
    }

    /// An export the run refused or aborted, named as its naming line names
    /// it: the console prints the `error: ` line, the window's log an `Error`
    /// line naming the export.
    fn refused(&self, name: &str, reason: String) {
        self.emit(
            None,
            PipelineEvent::ExportRefused {
                name: name.to_owned(),
                reason,
            },
        );
    }

    /// An export entered the run: the console names its findings by this name.
    fn started(&self, export_id: ExportId, display_name: &str) {
        self.emit(
            Some(export_id),
            PipelineEvent::ExportStarted {
                export_id,
                display_name: display_name.to_owned(),
            },
        );
    }

    /// A name for the findings of `export_id`, which is no export of its own
    /// in this run (the upgrade's output, the second half of the export):
    /// the console names its findings by this name, and no counter counts
    /// it.
    fn named(&self, export_id: ExportId, display_name: &str) {
        self.emit(
            Some(export_id),
            PipelineEvent::ExportNamed {
                export_id,
                display_name: display_name.to_owned(),
            },
        );
    }

    /// One finding, addressed to the export its scope names ([`as_reported`]).
    pub(crate) fn message(&mut self, message: Message) {
        self.worst = self.worst.max(Some(message.severity));
        self.dropped |= drops_content(&message);
        let message = as_reported(message);
        self.emit(message.scope.export_id(), PipelineEvent::Message(message));
    }

    /// The one event for unmigrated content existing at all.
    fn unmigrated(&self) {
        self.emit(None, PipelineEvent::UnmigratedContentFound);
    }

    /// The export left the pipeline, whatever its outcome. Sent once per run,
    /// however often it is asked: a refusal or an abort returns before the
    /// upgrade sends it, a failed rename or removal of the staging folder
    /// after, and the driver of a run of several exports asks either way.
    fn processed(&mut self, export_id: ExportId) {
        if self.processed_sent {
            return;
        }
        self.processed_sent = true;
        self.emit(
            Some(export_id),
            PipelineEvent::ExportProcessed { export_id },
        );
    }

    /// `processed` of `total` parts done (the files the run writes into its
    /// staging folder).
    pub(crate) fn progress(&self, processed: usize, total: usize) {
        self.emit(None, PipelineEvent::Progress { processed, total });
    }

    /// The worst severity reported so far; `None` when no finding was.
    fn worst(&self) -> Option<Severity> {
        self.worst
    }

    /// Whether a finding reported so far drops something (a file, a folder,
    /// the export): the verdict's "nothing dropped" half for the tool's own
    /// findings, beside the output validation's issues.
    fn dropped(&self) -> bool {
        self.dropped
    }

    fn emit(&self, export_id: Option<ExportId>, event: PipelineEvent) {
        self.ctx.emit(PipelineEventEnvelope {
            run_id: self.run_id,
            export_id,
            export_revision: None,
            made_at: None,
            event,
        });
    }
}

/// A refusal before anything was written.
pub(crate) fn invalid(error: anyhow::Error) -> CliError {
    CliError::new(INVALID, error)
}

/// A run aborted before anything was written, or while writing the staging
/// folder (`cli.rs`'s `ABORTED`: the incomplete staging folder is left).
pub(crate) fn aborted(error: anyhow::Error) -> CliError {
    CliError::new(ABORTED, error)
}

/// What `check_export` approved (the "CLI" paragraph's checks of one
/// export): the input resolved and named, the flags checked against its
/// kind.
pub(crate) struct Invocation {
    /// The input path, made absolute.
    path: PathBuf,
    /// The export's name: the folder's name, or the archive file's stem.
    name: String,
    /// Whether the name's first word is `refs`: a referee export.
    referees: bool,
}

/// Whether `name`'s first word folds to `refs`: a referee export, which the
/// "CLI" checks and the window's read both tell by it.
pub(crate) fn is_referee_export(name: &str) -> bool {
    aesthetics_export::team_name(name).is_some_and(|name| name.is_referees())
}

/// The "CLI" paragraph's invocation checks of the export at `path`, before
/// anything is written (`spec/export_upgrader.md` "CLI").
pub(crate) fn check_export(path: &Path, args: &UpgradeArgs) -> Result<Invocation, CliError> {
    // "CLI": the export must exist and be a folder or a `.zip`/`.7z`.
    if !path.exists() {
        return Err(invalid(anyhow!("{} does not exist", path.display())));
    }
    if !path.is_dir() && !source::is_archive(path) {
        return Err(invalid(anyhow!(
            "{} is not a folder, a .zip or a .7z file",
            path.display()
        )));
    }
    let path = resolve_input(path)?;
    let name = source::source_name(&path);

    // "CLI": a referee export (the name's first word is `refs`) takes none
    // of the flags; a team export takes exactly one of --savefile and
    // --loose.
    let referees = is_referee_export(&name);
    if referees {
        let flag = if args.savefile.is_some() {
            Some("--savefile")
        } else if args.loose {
            Some("--loose")
        } else {
            args.coverage.is_some().then_some("--coverage")
        };
        if let Some(flag) = flag {
            return Err(invalid(anyhow!(
                "{flag} does not apply to a referee export, which takes none of --savefile, \
                 --loose or --coverage"
            )));
        }
    } else if args.savefile.is_some() == args.loose {
        return Err(invalid(anyhow!(
            "a team export takes exactly one of --savefile or --loose"
        )));
    }

    Ok(Invocation {
        path,
        name,
        referees,
    })
}

/// The save `--savefile` names, loaded once for the whole run; `None`
/// without the flag. "CLI": it must read as a save.
pub(crate) fn load_save(args: &UpgradeArgs) -> Result<Option<EditFile>, CliError> {
    args.savefile.as_deref().map(load_savefile).transpose()
}

/// The save at `path`, or the refusal of a file that does not read as one.
pub(crate) fn load_savefile(path: &Path) -> Result<EditFile, CliError> {
    EditFile::load(path).map_err(|error| {
        invalid(anyhow!(
            "cannot read the savefile {}: {error}",
            path.display()
        ))
    })
}

/// Reads the export at `path` as its own `upgrade` with `args` does, up to the
/// write: the invocation checks, the save when `args` names one, the read.
/// Returns the export's name with what the read found.
///
/// `save` is the save that `args` names, already loaded, since one save serves
/// many exports. When it did not load, an export naming it is refused with its
/// error.
pub(crate) fn read_with_save(
    path: &Path,
    args: &UpgradeArgs,
    save: &Result<Option<EditFile>, CliError>,
) -> Result<(String, ReadOutcome), CliError> {
    let invocation = check_export(path, args)?;
    let save = match save {
        _ if args.savefile.is_none() => None,
        Ok(save) => save.as_ref(),
        Err(error) => return Err(CliError::new(error.exit_code, anyhow!("{error}"))),
    };
    let read = read_export(&invocation, args, save)?;
    Ok((invocation.name, read))
}

/// The exports a run upgrades, in order: the ones named, then `--all`'s.
fn export_paths(args: &UpgradeArgs) -> Result<Vec<PathBuf>, CliError> {
    let mut paths = args.exports.clone();
    if let Some(folder) = &args.all {
        let listed = exports_in(folder).map_err(|error| invalid(error.into()))?;
        if listed.is_empty() {
            return Err(invalid(anyhow!(
                "{} holds no export (a folder, a .zip or a .7z file)",
                folder.display()
            )));
        }
        paths.extend(listed);
    }
    Ok(paths)
}

/// Every export directly inside `folder`: its folders and its `.zip` and `.7z`
/// files, sorted by name without regard to letter case (ties by the exact
/// name). Any other file is passed over, an archive being copied in included,
/// and so are two kinds of folder, by the end of their names:
/// - `.upgrading`: the incomplete output an interrupted run left;
/// - [`pipeline::COPYING`], in any letter case: an export being copied in.
///
/// `NotFound` when `folder` is missing. `--all`'s list and the window's share
/// it; an empty listing is the caller's refusal, not this one's.
pub(crate) fn exports_in(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    if !folder.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} does not exist", folder.display()),
        ));
    }
    if !folder.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            format!("{} is not a folder", folder.display()),
        ));
    }
    let cannot_list = |error: std::io::Error| {
        std::io::Error::new(
            error.kind(),
            format!("cannot list the folder {}: {error}", folder.display()),
        )
    };
    let mut exports = Vec::new();
    for entry in fs::read_dir(folder).map_err(cannot_list)? {
        let entry = entry.map_err(cannot_list)?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let copying = name.to_ascii_lowercase().ends_with(pipeline::COPYING);
        if path.is_dir() && (copying || name.ends_with(".upgrading")) {
            continue;
        }
        if path.is_dir() || source::is_archive(&path) {
            exports.push((name.to_lowercase(), name, path));
        }
    }
    exports.sort();
    Ok(exports.into_iter().map(|(_, _, path)| path).collect())
}

/// The name a run of several exports gives `path` on its naming line: the
/// folder's or the archive file's name, as the path ends.
fn naming_line_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Runs `upgrade`: the exports listed and the save loaded once, then each
/// export upgraded as if it ran alone.
///
/// A run of one named export prints what that export's upgrade prints. A run
/// of several, or of `--all`, is [`run_each`]'s.
pub(crate) fn run(
    args: &UpgradeArgs,
    ctx: &ToolContext,
    cancel: &Arc<RunCancel>,
) -> Result<u8, CliError> {
    let paths = export_paths(args)?;
    if let ([path], None) = (paths.as_slice(), &args.all) {
        // The export's own checks before the save's, as a run of one export
        // has always made them: the same refusal wins.
        let invocation = check_export(path, args)?;
        let save = load_save(args)?;
        let mut events = RunEvents::new(ctx, FIRST_RUN).cancelled_by(cancel);
        events.started(INPUT, &invocation.name);
        let read = read_export(&invocation, args, save.as_ref())?;
        return finish_export(read, &mut events);
    }
    let save = load_save(args)?;
    let exports: Vec<(&Path, &UpgradeArgs)> =
        paths.iter().map(|path| (path.as_path(), args)).collect();
    Ok(run_each(&exports, &Ok(save), ctx, cancel))
}

/// Upgrades each of `exports`, a path with the arguments of its own `upgrade`,
/// as if it ran alone. Returns the highest exit code any of them gave.
///
/// `save` is the one save their `--savefile`s name. When it did not load, each
/// export naming it is refused with its error and the others go on.
///
/// The exports are read a few at a time and written one by one in their order,
/// so of two that write one output folder the later is refused when the earlier was written.
///
/// Prints a line naming each export before its findings, a refused or aborted
/// export's error as the last line of its block, and the tally of exports
/// upgraded at the end, unless `cancel` stopped the run.
pub(crate) fn run_each(
    exports: &[(&Path, &UpgradeArgs)],
    save: &Result<Option<EditFile>, CliError>,
    ctx: &ToolContext,
    cancel: &Arc<RunCancel>,
) -> u8 {
    let mut events = RunEvents::new(ctx, FIRST_RUN).cancelled_by(cancel);
    events.exports_expected(exports.len());
    let mut worst = CLEAN;
    let mut upgraded = 0;
    let mut first = true;
    let read = |&(path, args): &(&Path, &UpgradeArgs)| read_with_save(path, args, save);
    read_ahead(exports, read, |&(path, _), read| {
        if events.stop_here() {
            return ControlFlow::Break(());
        }
        if !std::mem::take(&mut first) {
            events = events.next_run();
            events.output(String::new());
        }
        let name = naming_line_name(path);
        events.output(format!("Upgrading {name}"));
        let outcome = read.and_then(|(export_name, read)| {
            events.started(INPUT, &export_name);
            finish_export(read, &mut events)
        });
        let exit_code = match outcome {
            Ok(exit_code) => exit_code,
            Err(error) => {
                if events.stopped_run() {
                    return ControlFlow::Break(());
                }
                // The progress line counts every export done once, whatever
                // its outcome.
                events.processed(INPUT);
                events.refused(&name, error.to_string());
                error.exit_code
            }
        };
        worst = worst.max(exit_code);
        if exit_code == CLEAN {
            upgraded += 1;
        }
        ControlFlow::Continue(())
    });
    if events.stopped_run() {
        return worst;
    }
    events.output(String::new());
    events.output(format!(
        "Upgraded: {upgraded}. Not upgraded: {}.",
        exports.len() - upgraded
    ));
    worst
}

/// Ends one export's upgrade from what its `read` found: the finding that
/// stopped the read reported, or the export written, validated and judged.
/// An abort is the `Err`, the export's verdict the exit code.
fn finish_export(read: ReadOutcome, events: &mut RunEvents) -> Result<u8, CliError> {
    match read {
        ReadOutcome::Stopped(finding) => {
            events.message(finding);
            events.processed(INPUT);
            Ok(ERRORS)
        }
        ReadOutcome::Read(read) => write_export(*read, events),
    }
}

/// Writes one export: `read`'s findings sent in the order the read returns
/// them, the output's place claimed before anything is written, the root
/// files, the planned writes and the empty folders put into the staging
/// folder, then the output validated and published.
fn write_export(mut read: ExportRead, events: &mut RunEvents) -> Result<u8, CliError> {
    // "CLI": the staging folder beside the output, claimed before anything
    // is written; an earlier run's leftover is removed and reported.
    let (staging, removed) = claim_staging(&read.output)?;
    events.named(OUTPUT, &read.output_name);
    for message in read.heading {
        events.message(message);
    }
    if removed {
        events.message(tool_message(
            Code::StagingFolderRemoved,
            Scope::Export { export_id: OUTPUT },
            Disposition::Keep,
            vec![("path", staging.display().to_string())],
        ));
    }
    for message in read.root {
        events.message(message);
    }
    for (name, bytes) in &read.root_files {
        write_output_file(&staging, name, bytes)?;
    }
    for message in read.steps {
        events.message(message);
    }
    if let Err(error) = write_planned(
        &staging,
        &read.planned,
        read.root_files.len(),
        events,
        |path| read.export.read(path),
    ) {
        if events.stopped_run() {
            finish_staging(&staging, &read.output, false)?;
        }
        return Err(error);
    }
    // Every player folder exists even when no file lands in it: an empty
    // face folder's player folder is what makes the compiler write the
    // blank face (step 3).
    for folder in read.folders.values() {
        fs::create_dir_all(staging.join(folder)).map_err(|error| {
            aborted(anyhow!(
                "cannot create the folder {}: {error}. The output {} is incomplete",
                staging.join(folder).display(),
                staging.display()
            ))
        })?;
    }
    for message in read.fallback {
        events.message(message);
    }
    if read.any_unmigrated {
        events.unmigrated();
    }

    // "Verification": the shared validation on what was written, read in the
    // staging folder. Every issue goes through `events.message`, whose
    // disposition sets `dropped`.
    validate_output(&staging, &read.output_name, read.version, events);
    // The export ends once its output is validated.
    events.processed(INPUT);

    // "CLI": the verdict line and the exit code: not clean when a finding
    // was an Error or dropped anything, the tool's own and the output
    // validation's alike.
    publish(events, &staging, &read.output)
}

/// The run's end: the staging folder renamed to `output` when the run is
/// clean, else removed, then the verdict line, and the exit code. The line
/// says whether the export is written, so it follows the rename or removal
/// that makes it true: one that fails aborts the run with no verdict line.
fn publish(events: &mut RunEvents, staging: &Path, output: &Path) -> Result<u8, CliError> {
    let (code, exit_code) = verdict(events.worst(), events.dropped());
    finish_staging(staging, output, exit_code == CLEAN)?;
    events.message(tool_message(code, Scope::Run, Disposition::Keep, vec![]));
    Ok(exit_code)
}

/// Lists `output`, parses it back and validates it ("Verification"), reporting
/// every issue on the output export; nothing when the listing cannot be read
/// or parsed (`export_extract_failed`, already reported).
fn validate_output(output: &Path, output_name: &str, version: PesVersion, events: &mut RunEvents) {
    for issue in output_issues(output, output_name, version, events) {
        events.message(issue_message(&issue, OUTPUT));
    }
}

/// The shared validation's issues on the folder `output` ("Verification"),
/// its small metadata read from where it was written, the listing named
/// `display_name`. Empty, `export_extract_failed` on the output reported
/// instead, when the listing cannot be read or parsed.
pub(crate) fn output_issues(
    output: &Path,
    display_name: &str,
    version: PesVersion,
    events: &mut RunEvents,
) -> Vec<ValidationIssue> {
    let (files, folders) = match source::list_folder(output) {
        Ok(listed) => listed,
        Err(failure) => {
            events.message(extract_failed(OUTPUT, failure));
            return Vec::new();
        }
    };
    let mut metadata = BTreeMap::new();
    for (path, _) in &files {
        if is_small_metadata(path) {
            metadata.insert(
                path.clone(),
                fs::read(output.join(path)).map_err(|error| error.to_string()),
            );
        }
    }
    match listing_issues(display_name, (files, folders), metadata, version) {
        Ok(issues) => issues,
        Err(failure) => {
            events.message(extract_failed(OUTPUT, failure));
            Vec::new()
        }
    }
}

/// What the run will report on the output of `read`, found with nothing written: the shared
/// validation's issues on the files `read` plans, as [`output_issues`] finds them on the
/// files written. The validation reads no size, and of the files' contents only those of the
/// root files that [`is_small_metadata`] names.
pub(crate) fn planned_findings(read: &ExportRead) -> Vec<Message> {
    let mut files = Vec::new();
    let mut metadata = BTreeMap::new();
    for (name, bytes) in &read.root_files {
        if is_small_metadata(name) {
            metadata.insert((*name).to_owned(), Ok(bytes.clone()));
        }
        files.push(((*name).to_owned(), 0));
    }
    for write in &read.planned {
        files.push((write.output().to_owned(), 0));
    }
    let folders = read.folders.values().cloned().collect();
    match listing_issues(&read.output_name, (files, folders), metadata, read.version) {
        Ok(issues) => issues
            .iter()
            .map(|issue| issue_message(issue, OUTPUT))
            .collect(),
        Err(failure) => vec![extract_failed(OUTPUT, failure)],
    }
}

/// The shared validation's issues on an output named `display_name` that holds `files` and
/// `folders`, `metadata` the contents of its small metadata files. The `Err` is a listing that
/// cannot be parsed.
fn listing_issues(
    display_name: &str,
    (files, folders): FolderListing,
    metadata: BTreeMap<String, Result<Vec<u8>, String>>,
    version: PesVersion,
) -> Result<Vec<ValidationIssue>, SourceFailure> {
    let files = files.into_iter().map(|(path, size)| ListedEntry {
        path,
        kind: ListedKind::File { size },
    });
    let folders = folders.into_iter().map(|path| ListedEntry {
        path,
        kind: ListedKind::Folder,
    });
    let listing = CanonicalListing {
        display_name: display_name.to_owned(),
        entries: files.chain(folders).collect(),
    };
    let metadata = SmallMetadata { files: metadata };
    let parsed = parse_listing(listing, metadata).map_err(|error| {
        let (path, error) = match error {
            SourceError::Path { path, error } => (path, error.to_string()),
            SourceError::Collision { path, error } => (path, error.to_string()),
        };
        SourceFailure { path, error }
    })?;
    let context = ValidationContext {
        version,
        // On, as the compiler's default has it: a file type no step
        // expected stops the run rather than being written. Off, the output
        // was written and the compile then refused the player's folder, so
        // it was not the clean export a clean run promises.
        strict_file_type_check: true,
        pass_through: false,
        installed_common_textures: BTreeSet::new(),
        installed_portrait_slots: None,
        team_id: None,
    };
    Ok(parsed.validate(&context).issues)
}

#[cfg(test)]
mod tests;

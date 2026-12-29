//! A run's event stream: what `check` and `compile` report to the shell or the console, export
//! by export, and the worst severity among it, which decides the command's exit code.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use studio_core::{
    Disposition, ExportId, FolderStatus, Message, PipelineEvent, PipelineEventEnvelope, RunId,
    Scope, Severity, ToolContext,
};
use vtree::ScopePath;

use crate::messages::Code;
use crate::output::writer::OutputCounts;
use crate::reader::ExportSource;

/// A command is one run per process, so every event carries the same run id.
const RUN_ID: RunId = RunId(1);

/// A run's event stream, and the worst severity among the messages it carried, which decides
/// the command's exit code.
pub(crate) struct RunEvents {
    ctx: ToolContext,
    /// The run's start when the run times its findings, so a `Message` can carry when it
    /// was made (`--timestamps`); `None` when it does not.
    clock: Option<Instant>,
    worst: Option<Severity>,
    /// The exports a finding refused whole (`DropExport`), by their id, for `Complete`'s
    /// summary: one export counts once however many findings refused it.
    skipped_exports: BTreeSet<ExportId>,
    /// The folders nothing of which is compiled: a finding's verdict dropped them (`DropFolder`,
    /// mapped as `folders_with_errors`' are), or every part of theirs failed. One folder counts
    /// once however many findings it has.
    skipped_folders: BTreeSet<(ExportId, ScopePath)>,
    /// The entries an `overrides/` file replaced (`duplicate_path`), for `Complete`'s summary.
    duplicates: usize,
    /// The folders that reported an error-level finding, by their canonical path inside their
    /// export: one folder counts once however many findings it has.
    folders_with_errors: BTreeSet<(ExportId, ScopePath)>,
}

impl RunEvents {
    /// Events sent through `ctx`, none yet. `timestamps` starts the clock each finding's
    /// `made_at` is measured from.
    pub(crate) fn new(ctx: &ToolContext, timestamps: bool) -> RunEvents {
        // A clone shares the context's channels, so the events reach the same receivers.
        RunEvents {
            ctx: ctx.clone(),
            clock: timestamps.then(Instant::now),
            worst: None,
            skipped_exports: BTreeSet::new(),
            skipped_folders: BTreeSet::new(),
            duplicates: 0,
            folders_with_errors: BTreeSet::new(),
        }
    }

    /// `source` entered the pipeline.
    pub(crate) fn started(&self, source: &ExportSource) {
        // The console names the export by its file name, extension included, so a folder and
        // an archive with one stem stay apart in every line (TC-SRC-02).
        self.emit(
            Some(source.export_id),
            PipelineEvent::ExportStarted {
                export_id: source.export_id,
                display_name: source.file_name.clone(),
            },
        );
    }

    /// One finding, addressed to the export its scope names, made when it is reported.
    pub(crate) fn message(&mut self, message: Message) {
        self.message_made(message, Instant::now());
    }

    /// One finding made at `made`: a task's findings were made when the task finished on
    /// its worker, however long the batch then waited to be reported.
    pub(crate) fn message_made(&mut self, message: Message, made: Instant) {
        self.worst = self.worst.max(Some(message.severity));
        if message.disposition == Disposition::DropExport
            && let Some(export_id) = message.scope.export_id()
        {
            self.skipped_exports.insert(export_id);
        }
        if message.disposition == Disposition::DropFolder
            && let Some(folder) = scope_folder(&message.scope)
        {
            self.skipped_folders.insert(folder);
        }
        if message.code.code.as_ref() == Code::DuplicatePath.as_str() {
            self.duplicates += 1;
        }
        // A file's error is its folder's too; a roster line's or an export's counts no folder.
        if message.severity >= Severity::Error
            && let Some(folder) = scope_folder(&message.scope)
        {
            self.folders_with_errors.insert(folder);
        }
        let made_at = self
            .clock
            .map(|start| made.saturating_duration_since(start));
        self.emit_at(
            message.scope.export_id(),
            PipelineEvent::Message(message),
            made_at,
        );
    }

    /// Every export has been validated, its findings sent (`ExportsValidated`).
    pub(crate) fn exports_validated(&self) {
        self.emit(None, PipelineEvent::ExportsValidated);
    }

    /// The export left the pipeline, whatever its outcome.
    pub(crate) fn processed(&self, export_id: ExportId) {
        self.emit(
            Some(export_id),
            PipelineEvent::ExportProcessed { export_id },
        );
    }

    /// A task's folder or file ended with `status`, its batch decided (written or
    /// not): the outcome is `task_outcome`'s of the task's findings, except a
    /// model folder's failed task whose folder was written, which the writer
    /// reports done with errors. An `Error` is thus a task nothing of which was written, not
    /// always a whole folder: on PES 15-17 the models and the textures of `Common/` are two
    /// tasks, and one goes in when the other fails.
    pub(crate) fn folder_status(
        &mut self,
        export_id: ExportId,
        path: ScopePath,
        status: FolderStatus,
    ) {
        if status == FolderStatus::Error {
            self.skipped_folders.insert((export_id, path.clone()));
        }
        self.emit(
            Some(export_id),
            PipelineEvent::FolderStatus {
                export_id,
                path,
                status,
            },
        );
    }

    /// The handle a pool worker reports its task's work through: `RunEvents` stays on the
    /// writer thread, which owns the run's counters, so a worker gets a clone of the context
    /// alone.
    pub(crate) fn task_reports(&self) -> TaskReports {
        TaskReports {
            ctx: self.ctx.clone(),
        }
    }

    /// `processed` of the manifest's `total` tasks committed (`Progress`, the console's parts
    /// counter). Run-wide: a task is the run's work, no export's.
    pub(crate) fn progress(&self, processed: usize, total: usize) {
        self.emit(None, PipelineEvent::Progress { processed, total });
    }

    /// The run entered `stage` (`StageChanged`).
    pub(crate) fn stage(&self, stage: Stage) {
        self.emit(
            None,
            PipelineEvent::StageChanged {
                stage: stage.text().to_owned(),
            },
        );
    }

    /// The run's totals so far (`MetricsUpdated`): `written`, the entries the output has
    /// taken, and `memory_in_use`, the bytes the run's memory budget holds.
    pub(crate) fn metrics(&self, written: OutputCounts, memory_in_use: usize) {
        self.emit(
            None,
            PipelineEvent::MetricsUpdated {
                files_written: written.files,
                bytes_written: written.bytes,
                memory_in_use,
            },
        );
    }

    /// The run ended after compiling (`Complete`): `written`, what it put in place (the
    /// entries of its CPKs or, in the loose-file modes, its files) and their bytes, the
    /// counts the findings kept, and `success` when nothing error-level was reported.
    pub(crate) fn complete(&self, written: OutputCounts) {
        self.emit(
            None,
            PipelineEvent::Complete {
                success: self.worst.is_none_or(|worst| worst < Severity::Error),
                files_written: written.files,
                bytes_written: written.bytes,
                skipped_exports: self.skipped_exports.len(),
                skipped_folders: self.skipped_folders.len(),
                duplicates: self.duplicates,
                folders_with_errors: self.folders_with_errors.len(),
            },
        );
    }

    /// The worst severity reported so far; `None` when no message was.
    pub(crate) fn worst(&self) -> Option<Severity> {
        self.worst
    }

    fn emit(&self, export_id: Option<ExportId>, event: PipelineEvent) {
        self.emit_at(export_id, event, None);
    }

    fn emit_at(
        &self,
        export_id: Option<ExportId>,
        event: PipelineEvent,
        made_at: Option<Duration>,
    ) {
        self.ctx.emit(PipelineEventEnvelope {
            run_id: RUN_ID,
            export_id,
            export_revision: None,
            made_at,
            event,
        });
    }
}

/// What a pool worker holds to report its work on a task: a clone of the run's context, so the
/// `FolderStatus` reaches the same receivers `RunEvents`' do. It carries no counters: the
/// worker only says the task's work began and ended.
pub(crate) struct TaskReports {
    ctx: ToolContext,
}

impl TaskReports {
    /// The task compiling `path` of `export_id` started on a worker (`Processing`). Sent from
    /// the worker, not the coordinator, because a task queued in the pool is not being
    /// processed yet.
    pub(crate) fn started(&self, export_id: ExportId, path: ScopePath) {
        self.emit(export_id, path, FolderStatus::Processing);
    }

    /// The worker is done with the task compiling `path` of `export_id` (`AwaitingWrite`),
    /// whose outcome the writer reports once it commits the task's batch. It commits the
    /// batches in manifest order, so that may be long after.
    pub(crate) fn worked(&self, export_id: ExportId, path: ScopePath) {
        self.emit(export_id, path, FolderStatus::AwaitingWrite);
    }

    fn emit(&self, export_id: ExportId, path: ScopePath, status: FolderStatus) {
        self.ctx.emit(PipelineEventEnvelope {
            run_id: RUN_ID,
            export_id: Some(export_id),
            export_revision: None,
            made_at: None,
            event: PipelineEvent::FolderStatus {
                export_id,
                path,
                status,
            },
        });
    }
}

/// A stage of a compile, as the run strip names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    /// The run's work before its CPKs are packed, from its start.
    Processing,
    /// A normal compile's CPKs being finished, once the last task is written.
    Packing,
    /// The savefile step.
    UpdatingSave,
}

impl Stage {
    /// The stage's text in the run strip.
    fn text(self) -> &'static str {
        match self {
            Stage::Processing => "Processing",
            Stage::Packing => "Packing the CPKs",
            Stage::UpdatingSave => "Updating the save",
        }
    }
}

/// A task's outcome from its own findings: `Error` when a finding dropped more than a file or
/// aborted the run (the task's unit was not written), `DoneWithErrors` when a file was dropped
/// or a finding is error-level, `DoneWithWarning` on a warning, `Done` otherwise. The writer
/// reports it as the task's `FolderStatus`, raised to `DoneWithErrors` instead of `Error`
/// when the task's folder was written anyway.
pub(crate) fn task_outcome(messages: &[Message]) -> FolderStatus {
    if messages.iter().any(|message| {
        matches!(
            message.disposition,
            Disposition::DropFolder
                | Disposition::DropPart
                | Disposition::DropSlot
                | Disposition::DropExport
                | Disposition::AbortRun
        )
    }) {
        return FolderStatus::Error;
    }
    if messages.iter().any(|message| {
        message.disposition == Disposition::DropFile || message.severity >= Severity::Error
    }) {
        return FolderStatus::DoneWithErrors;
    }
    if messages
        .iter()
        .any(|message| message.severity == Severity::Warning)
    {
        return FolderStatus::DoneWithWarning;
    }
    FolderStatus::Done
}

/// The folder `scope` names, as a `(export, path)` count key: its own for a folder, its
/// file's parent for a file; `None` for a scope that names no folder (the run, a whole
/// export, a roster line, whose finding is often about a malformed line or a missing
/// target rather than the folder holding the file).
fn scope_folder(scope: &Scope) -> Option<(ExportId, ScopePath)> {
    match scope {
        Scope::Folder { export_id, path } => Some((*export_id, path.clone())),
        Scope::File { export_id, path } => path.parent().map(|parent| (*export_id, parent)),
        Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::tool_message;

    /// `code`'s finding at `disposition`, for `task_outcome`'s cases.
    fn finding(code: Code, disposition: Disposition) -> Message {
        tool_message(code, Scope::Run, disposition, vec![])
    }

    #[test]
    fn a_task_outcome_is_the_worst_its_own_findings_allow() {
        assert_eq!(task_outcome(&[]), FolderStatus::Done);
        assert_eq!(
            task_outcome(&[finding(Code::ExportIdentified, Disposition::Keep)]),
            FolderStatus::Done,
            "an Info finding leaves the task Done"
        );
        assert_eq!(
            task_outcome(&[finding(Code::NoExportsFound, Disposition::Keep)]),
            FolderStatus::DoneWithWarning,
            "a Warning finding makes the task done with warning"
        );
        assert_eq!(
            task_outcome(&[finding(Code::ExportExtractFailed, Disposition::Keep)]),
            FolderStatus::DoneWithErrors,
            "an Error kept (a pass-through) makes the task done with errors"
        );
        assert_eq!(
            task_outcome(&[finding(Code::FolderPackFailed, Disposition::DropFile)]),
            FolderStatus::DoneWithErrors,
            "a dropped file still leaves the task's folder written"
        );
        assert_eq!(
            task_outcome(&[finding(Code::FolderPackFailed, Disposition::DropFolder)]),
            FolderStatus::Error,
            "a dropped folder means the task's unit was not written"
        );
        assert_eq!(
            task_outcome(&[finding(Code::FolderPackFailed, Disposition::DropPart)]),
            FolderStatus::Error,
            "a dropped part is the whole of its task's unit"
        );
        assert_eq!(
            task_outcome(&[
                finding(Code::NoExportsFound, Disposition::Keep),
                finding(Code::FolderPackFailed, Disposition::DropFolder),
            ]),
            FolderStatus::Error,
            "the outcome reads every finding, not the first"
        );
    }
}

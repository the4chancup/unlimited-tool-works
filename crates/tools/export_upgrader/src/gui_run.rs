//! The window's reads and its run: `old_exports` listed once on the first
//! frame and the Save field filled from save discovery until the member
//! edits it, and the `upgrade --all` the Upgrade button starts on a thread
//! of its own through the command line's own parser and `cli::run`, its
//! events drained into the log each frame.

use std::ffi::OsString;
use std::path::PathBuf;

use pes_savefile::discovery::SavefileCandidate;
use pes_version::PesVersion;
use studio_core::{
    ActionEffect, CliError, CommandRun, EventLines, LogLine, Notice, NoticeAction, NoticeKind,
    PipelineEvent, PipelineEventEnvelope, Polled, Severity, ToolContext,
};

use crate::messages::{Code, TOOL_ID};
use crate::{Tool, cli, upgrade};

/// Save discovery for the window's Save field: the saves of one version under
/// Documents, newest first (`discover_savefiles` in the window, a folder of the
/// test's own under `cargo test`, which must never list the developer's saves).
pub(crate) type Discover = Box<dyn Fn(PesVersion) -> Vec<SavefileCandidate>>;

/// Discovery under the shell's Documents folder.
#[cfg(not(test))]
pub(crate) fn default_discover() -> Discover {
    Box::new(pes_savefile::discovery::discover_savefiles)
}

/// `default_discover` under `cargo test`: a test reaching the real Documents
/// folder panics; the tests build the tool with `Tool::with_documents`.
#[cfg(test)]
pub(crate) fn default_discover() -> Discover {
    Box::new(|_| {
        panic!("a test reached the real Documents folder: build the tool with with_documents")
    })
}

/// `exe_dir`'s `old_exports` folder, the one the window lists and the run
/// upgrades.
pub(crate) fn old_exports(ctx: &ToolContext) -> PathBuf {
    ctx.paths().exe_dir.join("old_exports")
}

/// The exports folder `-o` writes and the arguments row names: the
/// executable's folder joined with `exports_folder_path`, an absolute path
/// replacing it (`Path::join`).
pub(crate) fn exports_folder(ctx: &ToolContext) -> PathBuf {
    ctx.paths().exe_dir.join(ctx.common().exports_folder_path)
}

impl Tool {
    /// The window's reads, each once: `old_exports` listed on the first frame
    /// (the folder watcher is a later slice), save discovery once per selected
    /// version. While the member has not edited the Save field it takes the
    /// newest save found; once edited, discovery never changes it.
    pub(crate) fn refresh(&mut self, ctx: &ToolContext) {
        if self.exports.is_none() {
            self.exports = Some(upgrade::exports_in(&old_exports(ctx)));
        }
        let version = ctx.common().pes_version;
        if self.discovered_for == Some(version) {
            return;
        }
        self.discovered_for = Some(version);
        if self.save_edited {
            return;
        }
        self.save_text = (self.discover)(version)
            .into_iter()
            .next()
            .map(|candidate| candidate.path.display().to_string())
            .unwrap_or_default();
    }

    /// Upgrade's click: `upgrade --all` over `old_exports` with the field's
    /// save and `-o` the exports folder, parsed through the command line's own
    /// parser and run through its own `cli::run`, so the button cannot upgrade
    /// anything the command line would refuse. A field the parser refuses
    /// appends its `Error` line to the log as it stands; the log is cleared
    /// only when a run starts (`start_run`).
    pub(crate) fn upgrade(&mut self, ctx: &ToolContext) {
        let args = [
            OsString::from(TOOL_ID),
            OsString::from("upgrade"),
            OsString::from("--all"),
            old_exports(ctx).into_os_string(),
            OsString::from("--savefile"),
            OsString::from(self.save_text.clone()),
            OsString::from("-o"),
            exports_folder(ctx).into_os_string(),
        ];
        let matches = match cli::command().try_get_matches_from(args) {
            Ok(matches) => matches,
            Err(error) => {
                self.lines
                    .push(LogLine::plain(Severity::Error, error.to_string()));
                return;
            }
        };
        self.start_run(ctx, move |ctx| cli::run(&matches, ctx));
    }

    /// Starts `command` on a thread of its own as the window's run: the log
    /// cleared, a fresh formatter (export ids restart with each run), the
    /// written-export count and the accent reset. The click calls it with the
    /// upgrade's command; a test calls it with a command that waits on it.
    pub(crate) fn start_run(
        &mut self,
        ctx: &ToolContext,
        command: impl FnOnce(&ToolContext) -> Result<u8, CliError> + Send + 'static,
    ) {
        self.lines.clear();
        self.formatter = EventLines::new();
        self.upgraded = 0;
        self.written = false;
        self.run = Some(CommandRun::start(ctx, command));
    }

    /// `tick`'s poll of the run: each event the log shows becomes a line
    /// (`LogLine::from_event` returns `None` for some), a `migration_clean`
    /// finding counting one written export; once the run has ended its
    /// closing lines are appended and the notice published.
    pub(crate) fn tick_run(&mut self, ctx: &ToolContext) {
        let Some(run) = self.run.take() else {
            return;
        };
        match run.poll(|envelope| self.append_event(envelope)) {
            Polled::Running(run) => self.run = Some(run),
            Polled::Ended { lines, .. } => {
                self.lines.extend(lines);
                self.finish_run(ctx);
            }
        }
    }

    /// `envelope`'s line pushed to the log when the log shows the event, a
    /// `migration_clean` finding also counted: the verdict an export gets only
    /// when it was written.
    fn append_event(&mut self, envelope: &PipelineEventEnvelope) {
        if let PipelineEvent::Message(message) = &envelope.event
            && message.code.code.as_ref() == Code::MigrationClean.as_str()
        {
            self.upgraded += 1;
        }
        let source = |name: &str| name.to_owned();
        if let Some(line) = LogLine::from_event(&mut self.formatter, &envelope.event, &source) {
            self.lines.push(line);
        }
    }

    /// The run's end, as the notice it publishes: the exports it wrote counted
    /// from its `migration_clean` findings — `Upgraded N export(s)` with Open
    /// exports folder when at least one was written (Switch to the Compiler
    /// takes the accent until the next run starts), `No export upgraded: check
    /// the log` in the error colour with no action when none was.
    fn finish_run(&mut self, ctx: &ToolContext) {
        if self.upgraded == 0 {
            ctx.notify(Notice {
                text: "No export upgraded: check the log".to_owned(),
                kind: NoticeKind::Error,
                action: None,
            });
            return;
        }
        self.written = true;
        let exports = self.upgraded;
        let noun = if exports == 1 { "export" } else { "exports" };
        ctx.notify(Notice {
            text: format!("Upgraded {exports} {noun}"),
            kind: NoticeKind::Success,
            action: Some(NoticeAction {
                label: "Open exports folder".to_owned(),
                effect: ActionEffect::OpenFolder(exports_folder(ctx)),
            }),
        });
    }
}

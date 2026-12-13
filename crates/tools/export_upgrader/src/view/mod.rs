//! The Export upgrader's window, render-only: it reads the tool's state — the
//! `old_exports` listing, the Save field, the run's log — and reports the
//! clicks that ask for work (Upgrade). The window lists the exports beside the
//! app, fills the Save field from save discovery until the member edits it,
//! and runs the command's own `upgrade --all` on a thread when Upgrade is
//! clicked, the run's events becoming the log's lines.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use pes_savefile::discovery::SavefileCandidate;
use pes_version::PesVersion;
use studio_core::widgets::{add_enabled, dashed_rect, resting_edge, text_box};
use studio_core::{
    ActionEffect, CliError, CommandRun, EventLines, HelpTarget, LogLine, Notice, NoticeAction,
    NoticeKind, PipelineEvent, PipelineEventEnvelope, Polled, Severity, ToolContext,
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

/// A click's ask of the tool, reported for it to act on: the view is
/// render-only, so a click never starts a run itself.
pub(crate) enum Intent {
    /// Upgrade: the run of `upgrade --all` over `old_exports` starts.
    Upgrade,
}

/// `exe_dir`'s `old_exports` folder, the one the window lists and the run
/// upgrades.
pub(crate) fn old_exports(ctx: &ToolContext) -> PathBuf {
    ctx.paths().exe_dir.join("old_exports")
}

/// `exe_dir`'s exports folder, the one the Compiler reads
/// (`exports_folder_path`, relative to the executable): where `-o` writes and
/// the arguments row names.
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

    /// Upgrade's click: the log cleared, then `upgrade --all` over `old_exports`
    /// with the field's save and `-o` the exports folder, parsed through the
    /// command line's own parser and run through its own `cli::run`, so the
    /// button cannot upgrade anything the command line would refuse.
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

    /// `tick`'s poll of the run: each event becomes a log line, a
    /// `migration_clean` finding counting one written export; once the thread
    /// has ended its closing lines are appended and the notice published.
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

/// The window over `tool`'s state: the arguments row, the `old_exports` list,
/// the toolbar and the log, laid out as the Compiler's view lays out its
/// toolbar and log (the dock claims the bottom first, the toolbar the row
/// above it). The `Intent` a click asked for this frame, when one was.
pub(crate) fn show(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool) -> Option<Intent> {
    let running = tool.run.is_some();
    let on_log = tool.log_panel.show(ui, &tool.lines);
    if let Some(code) = on_log.help {
        ctx.open_help(HelpTarget::message(&code));
    }
    let intent = toolbar(ui, ctx, tool, running);
    arguments(ui, ctx, tool, running);
    list(ui, ctx, tool);
    if running {
        // egui repaints only on input, and the run's events arrive on their
        // own: without this the window would advance only when the mouse moves.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    intent
}

/// The arguments row: `Save` and its field (the discovered save until the
/// member edits it, disabled while a run goes), the weak `into` and the
/// exports folder's path.
fn arguments(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool, running: bool) {
    ui.horizontal(|ui| {
        ui.label("Save");
        let edit = egui::TextEdit::singleline(&mut tool.save_text)
            .font(egui::TextStyle::Monospace)
            .desired_width(320.0);
        let tip = "The save the teams were made in: each player's skin, build and strip \
                   style, and who wears which boots and gloves, are read from it. It is \
                   never changed";
        let response = add_enabled(ui, !running, text_box(edit))
            .on_hover_text(tip)
            .on_disabled_hover_text(tip);
        if response.changed() {
            tool.save_edited = true;
        }
        ui.weak("into");
        let path = exports_folder(ctx);
        ui.add(
            egui::Label::new(egui::RichText::new(path.display().to_string()).monospace())
                .sense(egui::Sense::hover()),
        )
        .on_hover_text("Each upgraded export is written beside the others the Compiler reads");
    });
}

/// The list: the weak column title `Old export` over one row per export of
/// `exports_in`'s order, each its `old_exports\<name>` path, in a scroll
/// area. A missing or empty folder instead centres `No old exports found` and
/// the folder's path in a frame with a dashed edge; any other listing error
/// keeps the title, then its message and the path.
fn list(ui: &mut egui::Ui, ctx: &ToolContext, tool: &Tool) {
    let old_exports = old_exports(ctx);
    match &tool.exports {
        Some(Ok(paths)) if !paths.is_empty() => {
            ui.weak("Old export");
            egui::ScrollArea::vertical()
                .id_salt((TOOL_ID, "exports"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for path in paths {
                        // `old_exports\<name>`: the path under the executable's
                        // folder, `/`-separated on Linux.
                        path_label(ui, path.strip_prefix(&ctx.paths().exe_dir).unwrap_or(path));
                    }
                });
        }
        Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
            ui.weak("Old export");
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("The folder cannot be read: {error}"),
            );
            path_label(ui, &old_exports);
        }
        _ => empty_state(ui, &old_exports),
    }
}

/// The empty state: `No old exports found` and the folder's path, each centred
/// in a frame as wide as the list, its edge dashed, 8 points under what is
/// above. The lines are spaced as the draft's paragraphs: 24 points of padding
/// and the body size's 12.5 points above and below them, 12.5 between them.
fn empty_state(ui: &mut egui::Ui, old_exports: &std::path::Path) {
    ui.add_space(8.0);
    let width = ui.available_width();
    let response = egui::Frame::new()
        // 24 + 12.5, rounded to the whole points a margin takes.
        .inner_margin(egui::Margin::symmetric(24, 37))
        .show(ui, |ui| {
            ui.set_min_width(width - 48.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 12.5;
                ui.strong("No old exports found");
                path_label(ui, old_exports);
            });
        });
    dashed_rect(
        ui.painter(),
        response.response.rect,
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
}

/// `path`'s text, monospace, as a list row or the folder path under a notice.
fn path_label(ui: &mut egui::Ui, path: &std::path::Path) {
    ui.add(
        egui::Label::new(egui::RichText::new(path.display().to_string()).monospace())
            .sense(egui::Sense::hover()),
    );
}

/// The toolbar, a bottom panel above the log: `Upgrade` at the row's right —
/// enabled once the list holds an export, the Save field is not empty and no
/// run goes — and `Switch to the Compiler` left of it, enabled whenever no
/// run goes and drawn in the accent once a run has written an export, until
/// the next run starts.
fn toolbar(ui: &mut egui::Ui, ctx: &ToolContext, tool: &Tool, running: bool) -> Option<Intent> {
    let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::bottom((TOOL_ID, "toolbar"))
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let holds_export = tool
                    .exports
                    .as_ref()
                    .and_then(|exports| exports.as_ref().ok())
                    .is_some_and(|paths| !paths.is_empty());
                let upgrade = add_enabled(
                    ui,
                    !running && holds_export && !tool.save_text.is_empty(),
                    egui::Button::new("Upgrade"),
                )
                .on_disabled_hover_text("No old export is ready to upgrade");
                let switch = if running {
                    add_enabled(ui, false, egui::Button::new("Switch to the Compiler"))
                } else if tool.written {
                    let response =
                        ui.add(egui::Button::new("Switch to the Compiler").selected(true));
                    resting_edge(
                        ui,
                        &response,
                        studio_core::theme::edge_color(
                            ui.visuals(),
                            ui.visuals().selection.bg_fill,
                        ),
                    );
                    response
                } else {
                    ui.add(egui::Button::new("Switch to the Compiler"))
                };
                let tip = "The upgraded exports are in its exports folder: it checks them \
                           like any other";
                let switch = switch.on_hover_text(tip).on_disabled_hover_text(tip);
                if switch.clicked() {
                    ctx.switch_to_tool("compiler");
                }
                upgrade.clicked().then_some(Intent::Upgrade)
            })
            .inner
        })
        .inner
}

#[cfg(test)]
mod tests;

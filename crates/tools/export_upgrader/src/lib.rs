//! The Export upgrader: exports in the old (AET) layout migrated to the Studio
//! player-folder format the Compiler reads (`spec/export_upgrader.md`).
//!
//! `Tool` registers the tool with the shell: its window (`view` draws it
//! render-only over the state `gui_run` and `reads` keep — the `old_exports` listing,
//! made again when the folder changes, the Save field discovery fills until
//! the member edits it or picks a save, the switch that upgrades without one,
//! each listed export read on a thread as the upgrade reads it up to the write
//! and shown as a grid row, the member's Full or Midcup for each, the upgraded
//! folders that already exist or that two exports share, the move of an export
//! that needs no upgrade, and the run Upgrade starts), its help chapter and its
//! `export-upgrader` command line. The migration itself lives in `upgrade`:
//! the old export is read through `source`, its Note through `note`, the
//! roster through `roster`, the player folders planned by `players` (a
//! referee export's roster and folders by `referees`), the kit folders by
//! `kits`, the carried folders by `carried`, the `.mtl` rewrites by
//! `materials`, the `face.xml` respells by `face_xml`, the distance-hidden
//! models' drop by `far`, the `.dds`/`.ftex` stem pairs by `texture_pairs`,
//! the kit magic by `kit_magic`, the pre-Fox model renames by `model_names`,
//! the `settings.toml` files by `settings`, the output's name through
//! `naming`, the staging folder by `staging`, and every finding goes through
//! the `messages` catalog.

mod ahead;
mod cancel;
mod carried;
mod cli;
mod face_xml;
mod far;
mod grid_rows;
mod gui_run;
mod kit_magic;
mod kits;
mod materials;
mod messages;
mod model_names;
mod naming;
mod note;
mod players;
mod reads;
mod referees;
mod roster;
mod settings;
mod source;
mod staging;
#[cfg(any(test, feature = "test-support"))]
pub mod test_exports;
#[cfg(test)]
mod test_support;
mod texture_pairs;
mod undrawn_gloves;
mod upgrade;
mod view;

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use export_grid::ExportsDrop;
use pes_version::PesVersion;
use pipeline::FolderWatch;
use studio_core::widgets::RunClose;
use studio_core::{
    CatalogRow, CliError, CommandRun, EventLines, HelpSection, HelpTopic, LogLine, LogPanel,
    StudioTool, ToolActivity, ToolContext,
};

use crate::cancel::RunCancel;
use crate::cli::Coverage;
use crate::gui_run::{Discover, MakeWatch, PickSave};
use crate::messages::TOOL_ID;
use crate::reads::Reads;
use crate::view::loose_question::LooseQuestion;

/// The Export upgrader, as registered with the `studio` binary. Its state is
/// the window's: the `old_exports` listing and the watch that says when to
/// make it again, the Save field discovery fills until the member edits it or
/// picks a save, the switch that upgrades without one, each listed export read
/// on a thread before the run, and the run's log and count while an upgrade
/// goes.
pub struct Tool {
    /// The Save field's text: the newest save discovery found for the
    /// selected version until `save_edited`, which discovery then never
    /// overwrites.
    save_field: String,
    /// The path the reads and the run take: the one found or picked, or the one
    /// typed once the field no longer holds the keyboard. While a path is being
    /// typed, `save_field` differs from it.
    save_text: String,
    /// Whether the member edited the Save field or picked a save with Browse.
    save_edited: bool,
    /// Upgrade without the save, the switch: ticked, the exports are read and
    /// upgraded with no save, whatever `save_text` holds. Kept for the session.
    loose: bool,
    /// The dialog that asks before an upgrade without the save, while it is
    /// open.
    loose_question: Option<LooseQuestion>,
    /// Browse's file picker: the system's in the window, which blocks it while
    /// open; a closure of the test's own under `cargo test`.
    pick_save: PickSave,
    /// The PES version the Save field was last filled for, or left alone for
    /// when `save_edited`; `None` before the window's first frame.
    discovered_for: Option<PesVersion>,
    /// Save discovery for the field and for the folder Browse starts in: in
    /// the window, the Documents folders that can hold the games' saves; under
    /// `cargo test`, a folder of the test's own.
    discover: Discover,
    /// `old_exports`'s listing, made on the window's first frame, again once
    /// the folder has changed or Move to exports has moved an export out of it,
    /// and when a drop or Open old_exports folder creates it: `exports_in`'s
    /// exports in its order, or why the folder cannot be read. `None` before the
    /// first.
    exports: Option<io::Result<Vec<PathBuf>>>,
    /// Makes `watch`, `output_watch` and `save_watch`: `gui_run::start_watch`
    /// in the window, none under `cargo test`.
    make_watch: MakeWatch,
    /// The watch over `old_exports`, made just before `exports` was listed;
    /// `None` before the first listing and when it could not be made.
    watch: Option<FolderWatch>,
    /// The watch over the exports folder while a row says its upgraded folder
    /// exists, made just before the folders were last looked for; `None`
    /// otherwise and when it could not be made.
    output_watch: Option<FolderWatch>,
    /// The watch over the save's file, made just before the last read of every
    /// export; `None` before the first, for a read with no save, and when it
    /// could not be made.
    save_watch: Option<FolderWatch>,
    /// The old exports dropped on the window, being copied into `old_exports`.
    exports_drop: ExportsDrop,
    /// Full or Midcup as the member picked it, by row key, for each export
    /// where it differs from the name's guess: the `--coverage` its read and
    /// its run take. Kept for the session, an export gone from the folder
    /// included.
    picks: BTreeMap<String, Coverage>,
    /// The read of the listed exports, each as the upgrade reads it up to
    /// the write: its rows the grid's, its readiness Upgrade's enabling, and
    /// which of them their upgraded folders hold back.
    reads: Reads,
    /// The look the member picked with the toggle, kept for the session; `None`
    /// until then, when the count of exports chooses.
    look: Option<view::Look>,
    /// The detail window's state, one for both looks, kept across frames.
    detail: export_grid::Detail,
    /// Opens the file manager. A double-click on a cell opens the cell's old
    /// folder, or shows its old file in its folder; a cell with neither opens
    /// nothing. A click on the window's Open the old folder opens the
    /// export's folder, whichever cell the window is on. For an archive, both
    /// show the archive in its folder. The Upgrade button's menu opens
    /// `old_exports` and the exports folder, and a row's Open the existing
    /// folder the upgraded folder. It is
    /// [`export_grid::open_in_file_manager`]; a test replaces it with a
    /// recorder, since a test cannot open the file manager.
    file_manager: Box<dyn FnMut(&export_grid::Open)>,
    /// The message catalog the detail window explains findings from, built
    /// once rather than every frame.
    catalog: Vec<CatalogRow>,
    /// The upgrade's run while one goes.
    run: Option<CommandRun>,
    /// The window's close asked while a run goes, with its prompt
    /// (`hold_close`).
    run_close: RunClose,
    /// The run's Cancel, read by the command on its thread.
    cancel: Arc<RunCancel>,
    /// The exports whose `ExportProcessed` has arrived this run: the ones a run
    /// cut short by its Cancel or a crash passes, since an export whose read
    /// stopped on a finding sends no verdict.
    ended: usize,
    /// The run's log formatter: export ids restart with each run, so it is
    /// reset at each start.
    formatter: EventLines,
    /// The log's lines: the read's lines first, then the run's events
    /// through the formatter and the closing lines `Ended` brings. A drop that
    /// copied nothing, an export that was not moved and a folder that could not
    /// be created each add a line at the end.
    lines: Vec<LogLine>,
    /// How many of `lines` are the read's: its cell lines, then each stopped
    /// read's `Error - ` line. A run start drops what follows.
    read_len: usize,
    /// The grid cell each of the read's cell lines acts for, one per line
    /// that has one: `lines[..read_cells.len()]` are those lines.
    read_cells: Vec<export_grid::CellKey>,
    /// The exports the run wrote, counted from its `migration_clean`
    /// findings — the verdict an export gets only when it was written.
    upgraded: usize,
    /// Whether the last run wrote an export: Switch to the Compiler takes the
    /// accent until the next run starts.
    written: bool,
    /// The row keys the run's events name, in `exports_in` order: an event's run ID is
    /// `upgrade::FIRST_RUN`'s plus its export's place here.
    run_keys: Vec<String>,
    /// Whether each `run_keys` export's run sent `migration_clean`.
    run_written: Vec<bool>,
    /// How many of `run_keys`' exports the run has passed: their written
    /// marks are final.
    passed: usize,
    /// `reads.rows()` with the passed exports' outcomes applied, while a
    /// run's outcomes show, its rows that are messages kept up to date by
    /// `look_at_outputs`.
    outcome_rows: Option<Vec<export_grid::Row>>,
    /// The ended run's strip line, `Upgrade finished in …`, `Cancelled after
    /// …` or `Stopped after …`, until the next run starts or a read ends.
    run_line: Option<String>,
    /// When the run in flight started: the strip's live line and the status
    /// bar's elapsed read it.
    run_started: Instant,
    /// The exports folder the latest run writes into, kept from its start,
    /// since the setting may change while it goes.
    run_output: PathBuf,
    /// The log panel at the window's bottom.
    log_panel: LogPanel,
    /// Whether the log's start is settled: once every export has been read it is
    /// collapsed when, open, it leaves some rows out of view. A team's export left
    /// unread for want of a save is one line, so nothing is settled on it. After
    /// that only the member opens and closes it.
    log_start_decided: bool,
}

impl Tool {
    /// The tool.
    pub fn new() -> Tool {
        Tool {
            save_field: String::new(),
            save_text: String::new(),
            save_edited: false,
            loose: false,
            loose_question: None,
            pick_save: gui_run::default_pick_save(),
            discovered_for: None,
            discover: gui_run::default_discover(),
            exports: None,
            make_watch: gui_run::default_watch(),
            watch: None,
            output_watch: None,
            save_watch: None,
            exports_drop: ExportsDrop::new("the old_exports folder", gui_run::is_export),
            picks: BTreeMap::new(),
            reads: Reads::default(),
            look: None,
            detail: export_grid::Detail::default(),
            file_manager: Box::new(export_grid::open_in_file_manager),
            catalog: messages::catalog(),
            run: None,
            run_close: RunClose::default(),
            cancel: Arc::default(),
            ended: 0,
            formatter: EventLines::new(),
            lines: Vec::new(),
            read_len: 0,
            read_cells: Vec::new(),
            upgraded: 0,
            written: false,
            run_keys: Vec::new(),
            run_written: Vec::new(),
            passed: 0,
            outcome_rows: None,
            run_line: None,
            run_started: Instant::now(),
            run_output: PathBuf::new(),
            log_panel: LogPanel::new(TOOL_ID),
            log_start_decided: false,
        }
    }

    /// The tool whose save discovery walks `documents` instead of the PC's
    /// own folders: the tests', which must never list the developer's saves.
    #[cfg(test)]
    pub(crate) fn with_documents(documents: PathBuf) -> Tool {
        let mut tool = Tool::new();
        tool.discover = Box::new(move |version| {
            pes_savefile::discovery::discover_savefiles_in(&documents, version)
        });
        tool
    }
}

impl Default for Tool {
    fn default() -> Tool {
        Tool::new()
    }
}

impl StudioTool for Tool {
    fn id(&self) -> &'static str {
        TOOL_ID
    }

    fn label(&self) -> &'static str {
        "Export upgrader"
    }

    fn icon(&self) -> &'static str {
        studio_core::icons::EXPORT_UPGRADER
    }

    /// The window. An old export dropped on the app's window while the view is
    /// shown is copied into `old_exports`.
    fn view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext) {
        self.refresh(ctx);
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        self.take_dropped(ctx, &dropped);
        match view::show(ui, ctx, self) {
            Some(view::Intent::Upgrade) => self.upgrade(ctx, false),
            Some(view::Intent::UpgradeWithoutSave) => self.upgrade(ctx, true),
            Some(view::Intent::Browse) => self.browse(ctx),
            Some(view::Intent::Cancel) => self.cancel_run(),
            Some(view::Intent::Pick(pick)) => self.pick_coverage(ctx, pick),
            Some(view::Intent::OpenOldExports) => self.open_old_exports(ctx),
            Some(view::Intent::OpenExports) => self.open_exports(ctx),
            Some(view::Intent::MoveToExports(row)) => self.move_to_exports(ctx, &row),
            Some(view::Intent::OpenExisting(row)) => self.open_existing(&row),
            None => {}
        }
    }

    /// The polls of the copies, the run and the reads, each frame as the
    /// Compiler's `tick` does.
    fn tick(&mut self, ctx: &ToolContext) {
        let refusal = self.exports_drop.poll(ctx);
        self.log_refusals(refusal);
        self.tick_run(ctx);
        self.tick_reads(ctx);
    }

    /// While a run goes: its elapsed time, and as its progress the exports it is
    /// done with of those it takes, which the strip counts too.
    fn activity(&self) -> Option<ToolActivity> {
        self.run.is_some().then(|| ToolActivity {
            tool_label: self.label(),
            progress: Some(self.run_progress()),
            elapsed: self.run_started.elapsed(),
            waiting: false,
        })
    }

    /// The tool has no settings.
    fn default_settings(&self) -> toml::Table {
        toml::Table::new()
    }

    fn help(&self) -> HelpSection {
        HelpSection {
            title: "Export upgrader",
            topics: vec![
                HelpTopic {
                    slug: "command-line",
                    title: "Running from a terminal",
                    body: include_str!("../help/01_command_line.md"),
                },
                HelpTopic {
                    slug: "window",
                    title: "The window",
                    body: include_str!("../help/02_window.md"),
                },
                HelpTopic {
                    slug: "unmigrated-content",
                    title: "Fixing unmigrated content",
                    body: include_str!("../help/03_unmigrated_content.md"),
                },
            ],
            messages: messages::catalog(),
        }
    }

    fn cli_command(&self) -> clap::Command {
        cli::command()
    }

    fn cli_run(&self, matches: &clap::ArgMatches, ctx: &ToolContext) -> Result<u8, CliError> {
        let cancel = Arc::default();
        cli::run(matches, ctx, &cancel)
    }

    /// The window's save discovery looks for saves of the version the sidebar's
    /// selector holds.
    fn targets_pes_version(&self) -> bool {
        true
    }

    /// A run in flight holds the window's close with the prompt the view
    /// draws: Cancel and close cancels the run and closes the window once it
    /// has ended, Keep upgrading leaves both. A run already cancelled has
    /// nothing left to keep: its close waits for the run's end and asks
    /// nothing.
    fn hold_close(&mut self) -> bool {
        if !self.holds_close() {
            return false;
        }
        self.run_close.hold(!self.cancel.is_cancelled());
        true
    }

    /// Whether a run is in flight.
    fn holds_close(&self) -> bool {
        self.run.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_registered_as_the_export_upgrader() {
        let tool = Tool::new();
        assert_eq!(tool.id(), "export-upgrader");
        assert_eq!(tool.label(), "Export upgrader");
        assert!(tool.default_settings().is_empty());
        assert!(tool.targets_pes_version());
    }

    #[test]
    fn the_help_has_the_terminal_the_window_and_the_unmigrated_content_topics() {
        let topics = Tool::new().help().topics;
        let names: Vec<(&str, &str)> = topics
            .iter()
            .map(|topic| (topic.slug, topic.title))
            .collect();
        assert_eq!(
            names,
            [
                ("command-line", "Running from a terminal"),
                ("window", "The window"),
                ("unmigrated-content", "Fixing unmigrated content"),
            ]
        );
        assert!(topics[0].body.contains("**Exit codes**"));
        assert!(topics[1].body.contains("**The save**"));
        assert!(topics[2].body.contains("**Face folders and portraits**"));
    }
}

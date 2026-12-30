//! The Compiler: Studio-format aesthetics exports compiled to CPK archives.
//!
//! `Tool` registers the tool with the shell: its window (`view`, over the run log in
//! `gui_run`), its settings section, its help chapter and its `compiler` command line,
//! whose preflight refuses an invalid invocation or configuration. `check` runs validation (the
//! structure pass, then the deep pass over file contents) on every export; `compile` runs the
//! same validation, plans the kept exports' face and kit tasks, processes them and writes the
//! CPK; `upgrade-dpfl` installs the cup's official `DpFileList.bin` in the game.

mod bins;
mod cancel;
mod check;
mod cli;
mod compile;
mod deep;
mod events;
mod face_diff;
mod face_xml;
mod fixes;
mod gui_run;
mod id_cell;
mod kit_variants;
mod made_sizes;
mod messages;
mod mip_levels;
mod model_textures;
mod mtl_search;
mod output;
mod paths;
mod pes_edits;
mod picture;
mod plan;
mod processing;
mod reader;
mod row_actions;
mod run_cells;
mod save_question;
mod settings;
mod templates;
#[cfg(any(test, feature = "test-support"))]
pub mod test_files;
#[cfg(test)]
mod testing;
mod texture_lookup;
mod upgrade;
mod user_face_xml;
mod validation;
mod view;
mod written_menus;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use elevation::ElevationError;
use export_grid::{EnteredId, FixClick, Row, RowButton, Unit};
use pes_savefile::interchange::aesthetics_patch::PatchKey;
use pes_version::PesVersion;
use pipeline::FolderChange;
use studio_core::{
    ActionEffect, CliError, CommonSettings, HelpSection, HelpTopic, LogPanel, Message, Notice,
    NoticeAction, NoticeKind, RestartRefusal, RunningPes, StudioTool, Theme, ToolActivity,
    ToolContext, until_next_second,
};
use teams_list::TeamId;

use crate::check::live::{LiveCheck, MakeWatch, Polled, Reach};
use crate::gui_run::{Game, RunLog};
use crate::id_cell::{IdNotes, Note, Verdict};
use crate::messages::{Code, TOOL_ID};
use crate::pes_edits::{Brought, EditSearch, PlayerEdits, WatchFile};
use crate::row_actions::RowAction;
use crate::view::picks::picked_exports;
use crate::view::sort::Sort;
use crate::view::{
    Answer, CompileClick, CompileQuestion, CompileState, DpflDialog, EditsTable, GridDetail,
    HeldClick, Intent, ListChanged, SettingsForm,
};

/// The least time between two reads of the running-PES probe into `detail.running_versions`, so
/// that few frames ask anything of the system. `tick` reads it at the first frame past this and
/// asks for no frame itself: the pointer reaching a window left alone brings one before any click.
const RUNNING_PROBE_EVERY: Duration = Duration::from_secs(5);

/// What starts a game's exe: `Tool::launcher`.
type Launcher = Box<dyn FnMut(&Path) -> io::Result<()>>;

/// What starts a game's exe as administrator: `Tool::elevated_launcher`.
type ElevatedLauncher = Box<dyn FnMut(&Path) -> Result<(), ElevationError>>;

/// The rows the grid draws, kept across frames and rebuilt only when the check's
/// rows, the ID notes, the run's cells, the compile column, the picked sort or the
/// Sizes unit changed since the last build.
#[derive(Default)]
struct ShownRows {
    /// The last build's rows.
    rows: Vec<Row>,
    /// What `rows` was built from: the check's, the notes', the run cells' and the
    /// compile column's versions, the sort they were ordered by, and the unit the
    /// size orders compared in.
    built_from: (u64, u64, u64, u64, Sort, Unit),
}

/// The Compiler, as registered with the `studio` binary. Its window state is
/// the run log — the `compile` a click or a launch started, and its lines — the
/// grid's check and its rows, the grid's detail window, and the log panel's own
/// view state.
pub struct Tool {
    run_log: RunLog,
    live_check: LiveCheck,
    detail: GridDetail,
    /// What the last Enter in each ID cell left there.
    id_notes: IdNotes,
    /// The rows `view` draws, rebuilt by `refresh_rows` when a source changed.
    shown_rows: ShownRows,
    log_panel: LogPanel,
    /// The settings the grid's check last started with, the common ones and the tool's
    /// table: the rows, the toolbar's buttons and an open dialog all describe what a
    /// check found under them, so a change to either checks the grid again.
    checked_settings: Option<(CommonSettings, toml::Table)>,
    /// The search for the players changed in PES since the last compile. What it finds goes to
    /// `detail.pes_edits`.
    edit_search: EditSearch,
    /// The settings that search last started with, kept as `checked_settings` are. It is there
    /// without them until the view is first shown, which starts the first check.
    searched_settings: Option<(CommonSettings, toml::Table)>,
    /// The edits that the last search found, all of which a notice was given for: by player ID, each
    /// edit's key and the save's value.
    noticed_edits: BTreeMap<u32, Vec<(PatchKey, String)>>,
    /// The edit buffers of the tool's section of the settings menu.
    settings_form: SettingsForm,
    /// What a `UTW --gui compiler` launch asked this window to start with.
    autorun: Autorun,
    /// What waits for the shell's answer to `ask_restart`. Only a refusal reads it
    /// (`restart_refused`): a restart that goes through closes the window.
    asked: Option<Asked>,
    /// The running-PES probe, which `tick` and a compile's savefile step ask: the real
    /// process list in production, a stub reporting no game under `cargo test`
    /// (`running_probe`), a test's own through `with_running_probe`.
    running: fn() -> Vec<RunningPes>,
    /// Whether the process runs with administrator rights, read once when the tool is built.
    /// While it does, a folder that refuses writes never sets `detail.elevation_needed`: a
    /// restart would give the app nothing more. A test sets it.
    elevated: bool,
    /// When `tick` last read `detail.running_versions` from `running`.
    running_read: Option<Instant>,
    /// What `launch_pes` starts a game's exe through: `spawn_pes` in production; a
    /// test replaces it with a recorder, since a test cannot start the game.
    launcher: Launcher,
    /// What `launch_alone` starts a game's exe through: `prompt_pes`. A test that reaches it
    /// replaces it, since a test cannot answer Windows' permission prompt.
    elevated_launcher: ElevatedLauncher,
    /// Whether the view was drawn since the last tick. It was not while another tool is shown,
    /// nor in a minimized window.
    shown: bool,
    /// Whether a notice already said that the compile in flight asks about the save.
    save_noticed: bool,
}

impl Tool {
    /// The tool with no run started. The log panel's egui state keys on the tool id.
    pub fn new() -> Tool {
        Tool::with_running_probe(running_probe())
    }

    /// The tool with `running` as its running-PES probe in place of the real process list: the
    /// in-process command-line tests' probe (`spec/team_compiler/README.md` TC-SAV-17), so no test
    /// reads the machine's processes.
    pub fn with_running_probe(running: fn() -> Vec<RunningPes>) -> Tool {
        Tool {
            run_log: RunLog::default(),
            live_check: LiveCheck::new(inputs_watch()),
            detail: GridDetail::new(),
            id_notes: IdNotes::default(),
            shown_rows: ShownRows::default(),
            log_panel: LogPanel::new(TOOL_ID),
            checked_settings: None,
            edit_search: EditSearch::new(edits_watch()),
            searched_settings: None,
            noticed_edits: BTreeMap::new(),
            settings_form: SettingsForm::default(),
            autorun: Autorun::Idle,
            asked: None,
            running,
            elevated: elevation::is_elevated(),
            running_read: None,
            launcher: Box::new(spawn_pes),
            elevated_launcher: Box::new(prompt_pes),
            shown: false,
            save_noticed: false,
        }
    }

    /// Carries out a queued autorun through the click's own path (`ask_or_start`), called
    /// while no check of the grid runs. For a compile the Compile button takes its mode
    /// first; when the button would not take a click in that mode
    /// ([`view::compile_state`]), the autorun is dropped, and the button's disabled tooltip
    /// says why. One that writes the save then waits for the open table of the changes made in PES to
    /// close, since it would write over them. A compile with no exports of its own takes those the
    /// compile column picks, as the button does; a restart's own are kept.
    fn fire_autorun(&mut self, ctx: &ToolContext) {
        if let Autorun::Queued(Asked::Compile { mode, .. }) = self.autorun {
            self.detail.mode = mode;
            if !self.takes_compile(ctx, mode) {
                self.autorun = Autorun::Idle;
                return;
            }
            if self.save_compile_queued() && self.detail.pes_edits.is_open() {
                return;
            }
        }
        let Autorun::Queued(asked) = &self.autorun else {
            return;
        };
        let mut asked = asked.clone();
        self.autorun = Autorun::Idle;
        if let Asked::Compile { exports, .. } = &mut asked
            && exports.is_empty()
        {
            *exports = picked_exports(&self.shown_rows.rows);
        }
        self.ask_or_start(ctx, asked);
    }

    /// Whether the queued autorun is a compile that writes the save.
    fn save_compile_queued(&self) -> bool {
        matches!(
            self.autorun,
            Autorun::Queued(Asked::Compile {
                mode: cli::Mode::Normal | cli::Mode::Sideload,
                ..
            })
        )
    }

    /// Whether the Compile button would take a click in `mode` now ([`view::compile_state`]), but
    /// for a click that waits, which is the one asked about.
    fn takes_compile(&mut self, ctx: &ToolContext, mode: cli::Mode) -> bool {
        // Drawn last in the frame before, the shown rows may lack a check's last steps.
        self.refresh_rows();
        let rows = &self.shown_rows.rows;
        let served = cli::sideload_served(ctx.common().pes_version);
        view::compile_state(&self.run_log, mode, served, rows, false) == CompileState::Enabled
    }

    /// Holds `click` ([`Tool::hold`]), but for a test output's, which writes no save, so it never
    /// waits and is never asked about. The click takes the place of a quick compile still queued,
    /// which would start over the question.
    fn compile_clicked(&mut self, ctx: &ToolContext, click: CompileClick) {
        if matches!(self.autorun, Autorun::Queued(Asked::Compile { .. })) {
            self.autorun = Autorun::Idle;
        }
        match click.mode {
            cli::Mode::Test => self.compile(ctx, click),
            cli::Mode::Normal | cli::Mode::Sideload => self.hold(ctx, HeldClick::Compile(click)),
        }
    }

    /// Drops a quick compile that has not started yet, when it would write over a change that the
    /// member asked to keep and that was not brought into its export.
    fn drop_save_compile(&mut self) {
        if self.save_compile_queued() {
            self.autorun = Autorun::Idle;
        }
    }

    /// Holds `click` for a search for players changed in PES that starts now. The last one knows
    /// nothing of what the save or an export holds since, and the exports are not even watched while
    /// the grid's check runs, which can take minutes.
    fn hold(&mut self, ctx: &ToolContext, click: HeldClick) {
        self.start_edit_search(ctx);
        self.detail.held_click = Some(click);
    }

    /// Answers the held click once the search it started has ended, as if it were made then. A click
    /// on Bring into the exports is gone by then when that search found other edits than those it was
    /// about (`edits_found`).
    fn answer_held_click(&mut self, ctx: &ToolContext) {
        if self.edit_search.is_running() {
            return;
        }
        match self.detail.held_click.take() {
            Some(HeldClick::Compile(click)) => {
                if self.takes_compile(ctx, click.mode) {
                    self.ask_or_compile(ctx, click);
                }
            }
            Some(HeldClick::CompileWithoutThem) => self.compile_answered(ctx, false),
            Some(HeldClick::BringInAndCompile) => self.compile_answered(ctx, true),
            Some(HeldClick::Bring) if self.detail.pes_edits.is_open() => self.bring_edits(ctx),
            // Cancel, which closes the table, takes the click on Bring back.
            Some(HeldClick::Bring) | None => {}
        }
    }

    /// Opens the question over the changes made in PES that the compile of `click` would write over,
    /// when one of them can still be kept; compiles otherwise.
    fn ask_or_compile(&mut self, ctx: &ToolContext, click: CompileClick) {
        let table = EditsTable::new(self.edits_in(&click.exports));
        if table.can_keep_any() {
            self.detail.pes_edits.close();
            self.detail.compile_question = Some(CompileQuestion { click, table });
        } else {
            self.compile(ctx, click);
        }
    }

    /// The players found changed in PES whose exports are at the paths `exports`: all of them when
    /// it is empty, as a compile given none takes every export.
    fn edits_in(&self, exports: &[PathBuf]) -> Vec<PlayerEdits> {
        let rows = self.live_check.rows();
        let is_given = |player: &&PlayerEdits| {
            let path = row_actions::export_path(rows, &player.row);
            exports.is_empty() || path.is_some_and(|path| exports.iter().any(|given| given == path))
        };
        let found = self.detail.pes_edits.found().iter();
        found.filter(is_given).cloned().collect()
    }

    /// Starts the compile of `click`, or asks for the rights it needs first (`ask_or_start`).
    fn compile(&mut self, ctx: &ToolContext, click: CompileClick) {
        let CompileClick { mode, exports } = click;
        let asked = Asked::Compile {
            mode,
            quick: false,
            exports,
        };
        self.ask_or_start(ctx, asked);
    }

    /// Takes the answer to the question that a click on Compile opened. Cancel closes it; the others
    /// are held ([`Tool::hold`]), the question staying open meanwhile.
    fn answer_compile(&mut self, ctx: &ToolContext, answer: Answer) {
        match answer {
            Answer::Cancel => self.detail.compile_question = None,
            Answer::CompileWithoutThem => self.hold(ctx, HeldClick::CompileWithoutThem),
            Answer::BringInAndCompile => self.hold(ctx, HeldClick::BringInAndCompile),
        }
    }

    /// Closes the question that a click on Compile opened and compiles, the ticked edits brought into
    /// the exports first with `bring`. When the Compile button no longer takes the click, nothing is
    /// written or started.
    ///
    /// Over other edits than those found since, the question is asked again instead. With none that
    /// can be kept among those, there is nothing to ask: the compile starts, but not with `bring`,
    /// since a search finds nothing either when the save or the export could not be read, and the
    /// compile would write over what the member asked to keep.
    fn compile_answered(&mut self, ctx: &ToolContext, bring: bool) {
        let Some(CompileQuestion { click, table }) = self.detail.compile_question.take() else {
            return;
        };
        if !self.takes_compile(ctx, click.mode) {
            return;
        }
        let found = self.edits_in(&click.exports);
        if found != table.players() {
            let mut table = EditsTable::new(found);
            if table.can_keep_any() {
                table.list_changed = Some(ListChanged::AtClick);
                self.detail.compile_question = Some(CompileQuestion { click, table });
                return;
            }
            if bring {
                notice_list_changed(ctx);
                return;
            }
        }
        if bring {
            self.bring_and_compile(ctx, click, &table);
        } else {
            self.compile(ctx, click);
        }
    }

    /// Writes the edits ticked in `table` into the exports, then compiles as `click` asks. When a
    /// file is refused, nothing is compiled: that would write over a change that the member chose to
    /// keep. While no run has started, whose end checks every export, those written are checked
    /// again.
    fn bring_and_compile(&mut self, ctx: &ToolContext, click: CompileClick, table: &EditsTable) {
        let (rows, refusal) = write_ticked(table);
        match refusal {
            None => self.compile(ctx, click),
            Some(refusal) => self.refuse(ctx, &refusal),
        }
        if !self.run_log.is_running() {
            self.check_written(ctx, &rows);
        }
    }

    /// Starts `asked`, or first asks for the app to restart as administrator when `asked`
    /// writes to the game folder and the last check found that this needs the rights
    /// (`detail.elevation_needed`). The ask comes before the compile or the upgrade starts, since a
    /// restart would lose what it had done.
    fn ask_or_start(&mut self, ctx: &ToolContext, asked: Asked) {
        let writes_to_game = match asked {
            Asked::Compile { mode, .. } => {
                matches!(mode, cli::Mode::Normal | cli::Mode::Sideload)
            }
            Asked::Upgrade => true,
            // Only the start itself tells whether a game needs the rights (`launch_pes`).
            Asked::Game(_) => false,
        };
        if writes_to_game && self.detail.elevation_needed {
            self.ask_restart(ctx, asked);
        } else {
            self.start(ctx, asked);
        }
    }

    /// Asks the shell to restart the app as administrator, the new window starting with
    /// `asked`, which is kept for `restart_refused`.
    fn ask_restart(&mut self, ctx: &ToolContext, asked: Asked) {
        ctx.restart_elevated(TOOL_ID, cli::gui_args(&asked));
        self.asked = Some(asked);
    }

    /// Starts `asked` in this window with the rights it has.
    fn start(&mut self, ctx: &ToolContext, asked: Asked) {
        match asked {
            Asked::Compile {
                mode,
                quick,
                exports,
            } => {
                // A quick compile starts at the first check's end, under a dialog opened meanwhile,
                // whose Upgrade would start a second run beside it.
                self.detail.dpfl_dialog = None;
                self.make_way();
                let made_sizes = self.live_check.made_sizes();
                self.run_log
                    .start_compile(ctx, mode, &exports, self.running, made_sizes);
                if quick {
                    self.autorun = Autorun::Running;
                }
            }
            Asked::Upgrade => self.open_upgrade(ctx),
            Asked::Game(version) => {
                self.launch_pes(ctx, &installed_game(ctx, version), false);
            }
        }
    }

    /// The Upgrade DpFileList button's click: `upgrade`'s preview of `download/` (found as the
    /// command finds it), read once now, opens the dialog on it, unless the list is already
    /// the official one with every CPK it names there (`up_to_date`, the member having fixed
    /// it by hand or through the command line), when the upgrade runs at once with nothing
    /// deleted. The folder the preview was read from goes with the dialog and the run, so the
    /// run acts on the folder the dialog showed, whatever else runs in the click's frame. A
    /// preview that cannot be read, `download/` missing or a file in it unreadable, is refused
    /// ([`Tool::refuse`]), and opens nothing.
    fn open_upgrade(&mut self, ctx: &ToolContext) {
        let preview = cli::download_folder(&ctx.common())
            .map_err(|error| error.to_string())
            .and_then(|download| {
                upgrade::preview(&download, ctx)
                    .map(|preview| (download, preview))
                    .map_err(|error| format!("{error:#}"))
            });
        match preview {
            Ok((download, preview)) if preview.up_to_date => {
                self.start_upgrade(ctx, download, BTreeSet::new());
            }
            Ok((download, preview)) => {
                self.detail.dpfl_dialog = Some(DpflDialog::new(preview, download))
            }
            Err(error) => self.refuse(ctx, &error),
        }
    }

    /// Starts the DpFileList upgrade in `download`, `delete` the dropped CPKs it deletes
    /// ([`RunLog::start_upgrade`]).
    fn start_upgrade(&mut self, ctx: &ToolContext, download: PathBuf, delete: BTreeSet<String>) {
        self.make_way();
        self.run_log.start_upgrade(download, delete, ctx);
    }

    /// Lets the grid's check go as a run starts, and the players found changed in PES, whose edits
    /// the run may write over. The check and the search at its end bring both again, and that
    /// search takes the place of one still in flight.
    fn make_way(&mut self) {
        self.live_check.let_go();
        self.forget_edits();
    }

    /// Forgets the players found changed in PES, and what rests on them: the held click and the open
    /// question.
    fn forget_edits(&mut self) {
        self.detail.pes_edits.replace(Vec::new());
        self.detail.held_click = None;
        self.detail.compile_question = None;
    }

    /// Says why a click could not do what it is for: `error` in a line of the log, and in a
    /// notice, since the log may be collapsed.
    fn refuse(&mut self, ctx: &ToolContext, error: &str) {
        self.run_log.append_refusal(error);
        ctx.notify(Notice {
            text: error.to_owned(),
            kind: NoticeKind::Error,
            action: None,
        });
    }

    /// Starts the grid's check, of `reach`, and keeps the settings it started with
    /// (`checked_settings`). What asks for a check may have changed what the search for players
    /// changed in PES reads too, so that starts with it.
    fn start_check(&mut self, ctx: &ToolContext, reach: Reach) {
        self.checked_settings = Some(check_settings(ctx));
        self.live_check.start(ctx, reach);
        self.start_edit_search(ctx);
    }

    /// Starts the search for players changed in PES, and keeps the settings it started with
    /// (`searched_settings`).
    fn start_edit_search(&mut self, ctx: &ToolContext) {
        self.searched_settings = Some(check_settings(ctx));
        self.edit_search.start(ctx);
    }

    /// Takes what a search for players changed in PES found, once it has ended, and starts another
    /// once the save or the compile record has changed and both have then been quiet for a second.
    /// Not called while a run goes.
    fn follow_edits(&mut self, ctx: &ToolContext, now: Instant) {
        if let Some(players) = self.edit_search.poll(ctx) {
            self.edits_found(ctx, players);
        }
        match self.edit_search.change(now) {
            FolderChange::None => {}
            FolderChange::Settling(left) => ctx.request_repaint_after(left),
            FolderChange::Settled => self.start_edit_search(ctx),
        }
    }

    /// Hands `players`, those a search found, to the window, and says in the status bar how many
    /// they are when one of their edits was not there at the search before. The notice's Show opens
    /// their table (`notice_followed`). A table open over other edits than those found now shows the
    /// new ones, and a click on its Bring into the exports is dropped. With nothing to show, a notice
    /// tells of that click, and a quick compile that would follow it is dropped too, for the reason
    /// that `compile_answered` gives. A question stays as the member reads it, since each of its
    /// answers searches again.
    fn edits_found(&mut self, ctx: &ToolContext, players: Vec<PlayerEdits>) {
        let edits: BTreeMap<u32, Vec<(PatchKey, String)>> = players
            .iter()
            .map(|player| {
                let edits = player.edits.iter();
                let edits = edits.map(|edit| (edit.key, edit.save.clone()));
                (player.id, edits.collect())
            })
            .collect();
        let was_open = self.detail.pes_edits.is_open();
        if self.detail.pes_edits.replace(players) && was_open {
            let brings = matches!(self.detail.held_click, Some(HeldClick::Bring));
            self.detail.pes_edits.open();
            self.detail.pes_edits.table.list_changed = Some(if brings {
                ListChanged::AtClick
            } else {
                ListChanged::Meanwhile
            });
            if brings {
                self.detail.held_click = None;
                if !self.detail.pes_edits.is_open() {
                    self.drop_save_compile();
                    notice_list_changed(ctx);
                }
            }
        }
        let told = |player: &u32, edit| {
            let before = self.noticed_edits.get(player);
            before.is_some_and(|before| before.contains(edit))
        };
        let any_new = edits
            .iter()
            .any(|(player, edits)| edits.iter().any(|edit| !told(player, edit)));
        // An edit that is gone is forgotten, so that one made again after a compile wrote over it
        // is told.
        self.noticed_edits = edits;
        if !any_new {
            return;
        }
        let Some(text) = self.detail.pes_edits.summary() else {
            return;
        };
        ctx.notify(Notice {
            text,
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Show".to_owned(),
                effect: ActionEffect::ShowInTool(TOOL_ID.to_owned()),
            }),
        });
    }

    /// Writes the ticked edits into the exports, which are then checked again. The files that could
    /// not be written are refused ([`Tool::refuse`]), and a quick compile still queued is dropped
    /// then (`drop_save_compile`).
    fn bring_edits(&mut self, ctx: &ToolContext) {
        let table = &self.detail.pes_edits.table;
        let (rows, refusal) = write_ticked(table);
        let brought = table.brought_text();
        self.detail.pes_edits.close();
        match refusal {
            None => ctx.notify(Notice {
                text: brought,
                kind: NoticeKind::Success,
                action: None,
            }),
            Some(refusal) => {
                self.drop_save_compile();
                self.refuse(ctx, &refusal);
            }
        }
        self.check_written(ctx, &rows);
    }

    /// Starts the check of the exports with the grid rows `rows`, which edits were just written into,
    /// as after any change made from the window, and the search for edits with it. None starts when
    /// nothing was written.
    fn check_written(&mut self, ctx: &ToolContext, rows: &BTreeSet<String>) {
        if rows.is_empty() {
            return;
        }
        for row in rows {
            self.live_check.mark_row(row);
        }
        self.start_check(ctx, Reach::Changed);
    }

    /// Starts the check of what the member just changed from the row keyed `row`, which is
    /// drawn as being checked from the next frame.
    fn check_from_row(&mut self, ctx: &ToolContext, row: &str) {
        self.live_check.mark_row(row);
        self.start_check(ctx, Reach::Changed);
    }

    /// What a change to the settings the grid's check started with asks of the window:
    /// an open dialog's preview is stale, so it closes, and every export is checked again.
    /// The players changed in PES are looked for again too, those found with the old settings gone
    /// and with them a click on Compile that waits (`forget_edits`);
    /// before the first check that search alone starts, the first call's included.
    /// Called in `tick` and again at the start of `view`, since the shell may change
    /// the settings between the two (the sidebar's switch to a game that started
    /// running): the dialog and buttons drawn would describe the old install.
    fn recheck_settings(&mut self, ctx: &ToolContext) {
        // `common` and `tool_settings` are small in-memory copies under the settings lock
        // (no file read), so comparing them each frame is cheap.
        let settings = check_settings(ctx);
        // Each check starts a search too, so the search's settings are as new as the check's.
        if self.searched_settings.as_ref() == Some(&settings) {
            return;
        }
        self.forget_edits();
        if self.checked_settings.is_some() {
            self.detail.dpfl_dialog = None;
            self.id_notes.close_questions();
            self.start_check(ctx, Reach::Every);
        } else {
            self.start_edit_search(ctx);
        }
    }

    /// The verdict on `text`, typed into an ID cell ([`id_cell::judge`]); `None` before a check's
    /// first step, when there is no row to type into.
    fn judge_id(&self, text: &str) -> Option<Verdict> {
        let checked = self.live_check.teams_list()?;
        let path = self.live_check.teams_list_file();
        Some(id_cell::judge(text, path, checked))
    }

    /// Enter in the ID cell `entered` names, answered by [`Tool::judge_id`]: an entry that is
    /// no team ID leaves its note; an ID another team holds is asked about in the row's place,
    /// but only once [`id_cell::test_write`] finds the data folder takes a file — a refusal
    /// leaves the read-only note at once, no question asked; and any other ID is written.
    fn enter_id(&mut self, ctx: &ToolContext, egui_ctx: &egui::Context, entered: EnteredId) {
        let Some(verdict) = self.judge_id(&entered.text) else {
            return;
        };
        match verdict {
            Verdict::NotAnId => {
                self.id_notes.set(&entered.row, Some(Note::NotAnId));
            }
            Verdict::InUse { id, holder } => {
                let path = self.live_check.teams_list_file();
                match id_cell::test_write(path) {
                    Ok(()) => {
                        self.id_notes
                            .set(&entered.row, Some(Note::InUse { id, holder }));
                    }
                    Err(error) => {
                        export_grid::clear_typed_id(egui_ctx, &entered.row);
                        self.write_refused(&entered.row, &error);
                    }
                }
            }
            Verdict::Free(id) => self.write_id(ctx, egui_ctx, &entered.row, id),
        }
    }

    /// A click on a button of the row keyed `row` that changes the exports folder: `action` is
    /// done to the row's export, at the path the row was read from, whatever folder the
    /// settings name by now, and ends as `end_change` says. An upgrade that was not refused then
    /// goes on in the Export upgrader.
    fn act_on_export(&mut self, ctx: &ToolContext, row: &str, action: RowAction) {
        let Some(path) = row_actions::export_path(self.live_check.rows(), row) else {
            return;
        };
        let changed = action.run(path, row, &ctx.paths().exe_dir);
        if self.end_change(ctx, row, changed) && action == RowAction::Upgrade {
            ctx.switch_to_tool("export-upgrader");
        }
    }

    /// A click on the button under a finding: its rename is made in the export its row was read
    /// from, and ends as `end_change` says.
    fn fix_finding(&mut self, ctx: &ToolContext, click: &FixClick) {
        if let Some(renamed) = fixes::run(self.live_check.rows(), click) {
            self.end_change(ctx, &click.row, renamed);
        }
    }

    /// Ends a change a click made to the export of the row keyed `row`. Once made, the exports it
    /// changed are checked again, which brings the row back as the export now is, or takes it
    /// away; refused ([`Tool::refuse`]), no check starts. Returns whether it was made.
    fn end_change(&mut self, ctx: &ToolContext, row: &str, change: anyhow::Result<()>) -> bool {
        match change {
            Ok(()) => {
                self.check_from_row(ctx, row);
                true
            }
            Err(error) => {
                self.refuse(ctx, &format!("{error:#}"));
                false
            }
        }
    }

    /// A click on Yes or No, the reassign question's buttons. No takes the question away, the
    /// typed text kept. Yes answers from the ID cell's current text, as the draft's
    /// `confirmId(r, true)` does: a text that is no team ID leaves the `NotAnId` note in the
    /// question's place, and any other is written — Yes being the answer to "reassign?".
    fn answer_question(&mut self, ctx: &ToolContext, egui_ctx: &egui::Context, button: RowButton) {
        if !matches!(self.id_notes.get(&button.row), Some(Note::InUse { .. })) {
            return;
        }
        if button.label != id_cell::YES {
            self.id_notes.set(&button.row, None);
            return;
        }
        let text = export_grid::typed_id(egui_ctx, &button.row).unwrap_or_default();
        let Some(verdict) = self.judge_id(&text) else {
            return;
        };
        match verdict {
            Verdict::NotAnId => self.id_notes.set(&button.row, Some(Note::NotAnId)),
            Verdict::InUse { id, .. } | Verdict::Free(id) => {
                self.write_id(ctx, egui_ctx, &button.row, id);
            }
        }
    }

    /// Writes `id` for the team of the row keyed `row` to the teams list, and empties the
    /// row's ID cell. Written, the exports of that team and of any team that lost the ID are
    /// checked again, with those checked together with them, which shows both. While a run goes
    /// that is left to the check at its end, the row drawn as being checked until then. Refused,
    /// the cell's note is `teams_list_read_only`.
    fn write_id(&mut self, ctx: &ToolContext, egui_ctx: &egui::Context, row: &str, id: TeamId) {
        let Some(team) = id_cell::team_of(self.live_check.rows(), row) else {
            return;
        };
        export_grid::clear_typed_id(egui_ctx, row);
        match id_cell::write(self.live_check.teams_list_file(), id, team) {
            Ok(()) => {
                self.id_notes.set(row, None);
                self.live_check.mark_entered(row);
                if !self.run_log.is_running() {
                    self.start_check(ctx, Reach::Changed);
                }
            }
            Err(error) => self.write_refused(row, &error),
        }
    }

    /// A teams-list write that failed: the error logged and the row's note
    /// `teams_list_read_only`, shared by `write_id`'s failed write and `enter_id`'s test.
    fn write_refused(&mut self, row: &str, error: &anyhow::Error) {
        log::warn!("the teams list was not changed: {error:#}");
        self.id_notes.set(row, Some(Note::ReadOnly));
    }

    /// The Compile menu's Open output folder: `create_output_folder`'s folder opened in
    /// the file manager; a folder that cannot be resolved or created is refused
    /// ([`Tool::refuse`]).
    fn open_output_folder(&mut self, ctx: &ToolContext) {
        match create_output_folder(ctx) {
            Ok(folder) => studio_core::files::open_folder(&folder),
            Err(error) => self.refuse(ctx, &error),
        }
    }

    /// Starts `game`'s exe through `launcher`, not waited for, and answers whether it was
    /// started. The Launch PES button's click passes the selected version's game, a
    /// compile's end with `run_pes` on the game the compile was for, and a launch that
    /// resumes a game's start that version's (`installed_game`).
    ///
    /// Windows refuses an exe that runs only as administrator with
    /// `ERROR_ELEVATION_REQUIRED`. The app then asks to restart with the rights, and the new
    /// window starts the game, so later starts prompt for nothing. In two cases the game alone is
    /// started through the prompt: a window that is `closing` has no later start, and one whose log
    /// tells of changes that were written over would lose it.
    fn launch_pes(&mut self, ctx: &ToolContext, game: &Game, closing: bool) -> bool {
        match (self.launcher)(&exe_of(game)) {
            Err(error) if error.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED) => {
                if closing || self.run_log.edits_overwritten() {
                    return self.launch_alone(ctx, game);
                }
                self.ask_restart(ctx, Asked::Game(game.version));
                false
            }
            answer => self.launched(ctx, game, answer.map_err(|error| error.to_string())),
        }
    }

    /// Starts `game`'s exe alone as administrator, through Windows' permission prompt, the
    /// app staying as it is. Answers whether it was started.
    fn launch_alone(&mut self, ctx: &ToolContext, game: &Game) -> bool {
        let answer = (self.elevated_launcher)(&exe_of(game));
        self.launched(ctx, game, answer.map_err(|error| error.to_string()))
    }

    /// Takes the `answer` to `game`'s start, and answers whether it was started. A started
    /// version joins `detail.running_versions` at once, so a second ask before the probe's
    /// next read starts nothing. A failed start is refused ([`Tool::refuse`]). At a compile's
    /// end its notice takes the place of the compile's own: the grid shows what the compile did,
    /// and nothing else shows that no game came.
    fn launched(&mut self, ctx: &ToolContext, game: &Game, answer: Result<(), String>) -> bool {
        match answer {
            Ok(()) => {
                if !self.detail.running_versions.contains(&game.version) {
                    self.detail.running_versions.push(game.version);
                }
                true
            }
            Err(error) => {
                self.refuse(
                    ctx,
                    &format!("cannot start {}: {error}", exe_of(game).display()),
                );
                false
            }
        }
    }

    /// Reads the running-PES probe into `detail.running_versions`, as of `now`.
    fn read_running(&mut self, now: Instant) {
        self.detail.running_versions = (self.running)()
            .into_iter()
            .map(|running| running.version)
            .collect();
        self.running_read = Some(now);
    }

    /// Says in the status bar, once, that the compile asks about the save, unless the view, which
    /// draws the question, was `shown`. Its Show opens the view.
    fn notice_save_question(&mut self, ctx: &ToolContext, shown: bool) {
        let Some(version) = self.run_log.save_asked() else {
            self.save_noticed = false;
            return;
        };
        if shown || self.save_noticed {
            return;
        }
        self.save_noticed = true;
        ctx.notify(Notice {
            text: format!("The Compiler asks: update {version}'s save?"),
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Show".to_owned(),
                effect: ActionEffect::SwitchTool(TOOL_ID.to_owned()),
            }),
        });
    }

    /// Says in the status bar how the compile that ended with `exit_code` went: the exports it
    /// compiled, whether they could not be installed into the game, or that the log says why
    /// there are none. Nothing for a compile that stopped for its Cancel, which the member
    /// chose, nor for the DpFileList upgrade.
    fn notice_end(&self, ctx: &ToolContext, exit_code: Option<u8>) {
        let Some(exports) = self.run_log.compiled_exports() else {
            return;
        };
        let failure = if !cli::ran_through(exit_code) {
            // Not "no export": a run that failed at the save leaves its CPKs in the output folder.
            Some("The compile failed: check the log")
        } else if exports == 0 {
            Some("No export compiled: check the log")
        } else {
            None
        };
        if let Some(text) = failure {
            ctx.notify(Notice {
                text: text.to_owned(),
                kind: NoticeKind::Error,
                action: None,
            });
            return;
        }
        let noun = if exports == 1 { "export" } else { "exports" };
        let compiled = format!("Compiled {exports} {noun}");
        let (text, kind) = if self.run_log.not_installed() {
            (
                format!("{compiled}, but not into the game: check the log"),
                NoticeKind::Error,
            )
        } else {
            (compiled, NoticeKind::Success)
        };
        ctx.notify(Notice {
            text,
            kind,
            action: self.run_log.output_folder().map(|folder| NoticeAction {
                label: "Open output".to_owned(),
                effect: ActionEffect::OpenFolder(folder.to_owned()),
            }),
        });
    }

    /// Rebuilds `shown_rows` when the check's rows, the ID notes, the run's cells, the
    /// compile column, the picked sort or the Sizes unit changed since it was built: the
    /// check's rows with the run's outcomes over them, in the sort's order, then the
    /// column's boxes, then the notes.
    /// A frame with nothing new copies no row.
    fn refresh_rows(&mut self) {
        let built_from = (
            self.live_check.rows_version(),
            self.id_notes.version(),
            self.run_log.run_cells().version(),
            self.detail.picks.version(),
            self.detail.sort,
            self.detail.unit,
        );
        if self.shown_rows.built_from == built_from {
            return;
        }
        let mut rows = run_cells::with_outcomes(self.live_check.rows(), self.run_log.run_cells());
        view::sort::order(&mut rows, self.detail.sort, self.detail.unit);
        self.detail.picks.show_on(&mut rows);
        // After the sort: a question takes the place of the cells the sort reads.
        self.id_notes.show_on(&mut rows);
        self.shown_rows.rows = rows;
        self.shown_rows.built_from = built_from;
    }

    /// The rows the grid draws, rebuilt as `view` does: for a test to read.
    #[cfg(test)]
    fn rows(&mut self) -> &[Row] {
        self.refresh_rows();
        &self.shown_rows.rows
    }
}

/// Says that a click which asked to bring edits into the exports did nothing, when no list is left
/// to say it over.
fn notice_list_changed(ctx: &ToolContext) {
    ctx.notify(Notice {
        text: "The list of PES edits has just changed, so nothing was done".to_owned(),
        kind: NoticeKind::Info,
        action: None,
    });
}

/// Writes the edits ticked in `table` into the exports. Returns the grid rows of the exports
/// written, and the line that refuses the files that could not be: the first one's reason, then how
/// many more there are.
fn write_ticked(table: &EditsTable) -> (BTreeSet<String>, Option<String>) {
    let Brought { rows, refused } = pes_edits::bring(table.ticked());
    let refusal = match refused.as_slice() {
        [] => None,
        [only] => Some(only.clone()),
        [first, _] => Some(format!("{first} (1 more file not changed)")),
        [first, others @ ..] => {
            let others = others.len();
            Some(format!("{first} ({others} more files not changed)"))
        }
    };
    (rows, refusal)
}

/// `ctx`'s output folder, `cli::output_folder`'s, created with `fs::create_dir_all` when
/// no run has made it yet: a file manager asked for a missing folder opens another one
/// instead. The path, or the error's text as `append_refusal` prints it.
pub(crate) fn create_output_folder(ctx: &ToolContext) -> Result<PathBuf, String> {
    let folder = cli::output_folder(ctx).map_err(|error| error.to_string())?;
    fs::create_dir_all(&folder).map_err(|error| {
        format!(
            "cannot create the output folder {}: {error}",
            folder.display()
        )
    })?;
    Ok(folder)
}

/// The settings the grid's check is compared against (`checked_settings`): `ctx`'s common
/// ones with the fields only the window and the updater read reset to fixed values
/// (`theme`, `invert_number_scrolling`, `check_for_updates`, `skipped_version`,
/// `last_tool`, `last_run_version`, `window_main`), and the tool's table whole.
/// `last_tool` matters because the shell writes it at every tool switch, which the member
/// does freely while the window is up: compared, each switch would re-check every export.
/// Struct-update syntax over `ctx.common()`, so a field added later is compared unless
/// someone resets it here: a needless re-check is the safe way to be wrong, a missed one
/// leaves the grid stale.
fn check_settings(ctx: &ToolContext) -> (CommonSettings, toml::Table) {
    let common = CommonSettings {
        theme: Theme::Dark,
        invert_number_scrolling: false,
        check_for_updates: false,
        skipped_version: None,
        last_tool: None,
        last_run_version: None,
        window_main: None,
        ..ctx.common()
    };
    (common, ctx.tool_settings(TOOL_ID))
}

/// The exports folder in which a check found no export, from its `findings` about the run; `None`
/// when it found some.
fn empty_folder(findings: &[Message]) -> Option<PathBuf> {
    let finding = findings
        .iter()
        .find(|finding| finding.code.code == Code::NoExportsFound.as_str())?;
    let (_, folder) = finding.context.iter().find(|(key, _)| key == "folder")?;
    Some(PathBuf::from(folder))
}

/// Something the window does that may need administrator rights: what a click or a compile's
/// end asks for, and what a `UTW --gui compiler` launch starts its window with. A restart as
/// administrator carries it to the new window as that launch's arguments ([`cli::gui_args`]).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Asked {
    /// A compile.
    Compile {
        /// The output mode it compiles in.
        mode: cli::Mode,
        /// Set when it is `quick_compile.bat`'s, whose window may close at its end.
        quick: bool,
        /// The exports it compiles, as `--export` names them: empty for every export of the
        /// exports folder. A quick compile a launch queues has none, and takes those the
        /// compile column picks when it starts.
        exports: Vec<PathBuf>,
    },
    /// The Upgrade DpFileList button's click.
    Upgrade,
    /// The start of this version's game.
    Game(PesVersion),
}

/// Where what a `UTW --gui compiler` launch asked for stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Autorun {
    /// No launch asked for anything, or it was carried out or dropped.
    Idle,
    /// Waiting: a game's start for the first tick, a compile or the upgrade for the grid's
    /// first check to end, and a compile for the table of the changes made in PES to close too.
    /// Those two are dropped when another run ends while they wait, and a compile also when the
    /// Compile button would be disabled once it could start.
    Queued(Asked),
    /// A quick compile's run is in flight: when it ends, the window may close.
    Running,
}

/// `version`'s game, in the folder `ctx`'s settings give for that version.
fn installed_game(ctx: &ToolContext, version: PesVersion) -> Game {
    Game {
        version,
        folder: ctx.common().pes_folder_for(version),
    }
}

/// The path of `game`'s exe.
fn exe_of(game: &Game) -> PathBuf {
    game.folder.join(output::deploy::pes_exe(game.version))
}

/// Whether `quick_compile_close_on_success` reads true in `ctx`'s `[compiler]` table now. A
/// table that cannot be read reads false, so the window stays open, and the grid's check
/// that follows the run reports the table's error.
fn close_on_success(ctx: &ToolContext) -> bool {
    settings::from_table(&ctx.tool_settings(TOOL_ID))
        .is_ok_and(|settings| settings.quick_compile_close_on_success)
}

/// Whether `run_pes` reads true in `ctx`'s `[compiler]` table now, read as
/// `close_on_success` reads its setting: a table that cannot be read reads false.
fn run_pes(ctx: &ToolContext) -> bool {
    settings::from_table(&ctx.tool_settings(TOOL_ID)).is_ok_and(|settings| settings.run_pes)
}

impl Default for Tool {
    fn default() -> Tool {
        Tool::new()
    }
}

/// The running-PES probe: the real process list (`studio_core::running_pes`).
#[cfg(not(test))]
fn running_probe() -> fn() -> Vec<RunningPes> {
    studio_core::running_pes
}

/// `running_probe` under `cargo test`: no game at all — a unit test never reads
/// the real process list, which would skip the savefile step on a machine with
/// the fixture's PES running.
#[cfg(test)]
fn running_probe() -> fn() -> Vec<RunningPes> {
    || Vec::new()
}

/// What makes the watches over the grid's exports folder and its teams list: the system's.
#[cfg(not(test))]
fn inputs_watch() -> MakeWatch {
    check::live::watch_inputs
}

/// `inputs_watch` under `cargo test`: no watch, or a test that writes an export and then
/// takes over a second on a loaded machine would meet a check it never asked for. A test of
/// the watches gives its tool the real ones.
#[cfg(test)]
fn inputs_watch() -> MakeWatch {
    |_, _| None
}

/// What makes the watches over the save and the compile record: the system's.
#[cfg(not(test))]
fn edits_watch() -> WatchFile {
    pes_edits::watch_file
}

/// `edits_watch` under `cargo test`: no watch, as `inputs_watch` there.
#[cfg(test)]
fn edits_watch() -> WatchFile {
    |_, _| None
}

/// Windows' error 740, "The requested operation requires elevation": what starting a
/// program answers when it asks for administrator rights (its manifest or compatibility
/// flags) and the caller has none. No other platform's error numbers collide with it.
const ERROR_ELEVATION_REQUIRED: i32 = 740;

/// `Tool::launcher` in production: `exe` started as [`pes_command`] says and not waited for.
fn spawn_pes(exe: &Path) -> io::Result<()> {
    pes_command(exe).spawn()?;
    Ok(())
}

/// The start of `exe`, a game's `PES20xx.exe`, its working folder the game folder it sits in.
fn pes_command(exe: &Path) -> Command {
    let folder = exe
        .parent()
        .expect("`exe_of` joins the exe onto its game folder");
    let mut command = Command::new(exe);
    command.current_dir(folder);
    command
}

/// `Tool::elevated_launcher`: `exe` started as `spawn_pes` starts it, but as administrator,
/// through Windows' permission prompt.
#[cfg(not(test))]
fn prompt_pes(exe: &Path) -> Result<(), ElevationError> {
    elevation::relaunch_elevated(exe, &[], exe.parent())
}

/// `prompt_pes` under `cargo test`: a panic, so that no test, a failing one included, opens
/// the permission prompt on the screen of whoever runs it.
#[cfg(test)]
fn prompt_pes(exe: &Path) -> Result<(), ElevationError> {
    panic!("a test must never ask Windows to start {}", exe.display());
}

impl StudioTool for Tool {
    fn id(&self) -> &'static str {
        TOOL_ID
    }

    fn label(&self) -> &'static str {
        "The Compiler"
    }

    fn icon(&self) -> &'static str {
        studio_core::icons::TEAM_COMPILER
    }

    /// The window; the first time it is shown, it starts the grid's check. A click on Compile or a
    /// row's Compile only this export first waits for a search for players changed in PES, then may
    /// open a question over the changes that its compile would write over (`compile_clicked`). An
    /// autorun and the compile that a restart was asked for skip both, having nobody to ask. The
    /// compile then goes through `ask_or_start`, as a click on Upgrade DpFileList does, which may ask
    /// for a restart as administrator in place of starting anything. What is dropped on the app's
    /// window while the view is shown is copied into the exports folder.
    fn view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext) {
        self.shown = true;
        if !self.run_log.is_running() {
            self.recheck_settings(ctx);
        }
        if !self.live_check.has_started() && !self.run_log.is_running() {
            self.start_check(ctx, Reach::Every);
        }
        self.run_log
            .stamp_processing(ui.ctx().input(|input| input.time));
        self.refresh_rows();
        self.detail.compile_queued = self.save_compile_queued();
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        let folder = cli::exports_root(None, &ctx.common(), &ctx.paths().exe_dir);
        for refusal in self.detail.exports_drop.take(ctx, &dropped, Ok(folder)) {
            self.run_log.append_refusal(&refusal);
        }
        let rows = &self.shown_rows.rows;
        let checking = self.live_check.checking(self.run_log.is_running());
        let panel = &mut self.log_panel;
        match view::show(
            ui,
            ctx,
            &self.run_log,
            panel,
            rows,
            checking,
            &mut self.detail,
        ) {
            Some(Intent::Compile(mode, exports)) => {
                self.compile_clicked(ctx, CompileClick { mode, exports });
            }
            Some(Intent::AnswerCompile(answer)) => self.answer_compile(ctx, answer),
            Some(Intent::Cancel) => self.run_log.cancel(),
            Some(Intent::AnswerSave(update)) => self.run_log.answer_save(update),
            Some(Intent::LaunchPes) => {
                self.launch_pes(ctx, &Game::of(ctx), false);
            }
            Some(Intent::OpenOutputFolder) => self.open_output_folder(ctx),
            Some(Intent::UpgradeDpfl) => self.ask_or_start(ctx, Asked::Upgrade),
            Some(Intent::Upgrade(download, delete)) => self.start_upgrade(ctx, download, delete),
            Some(Intent::EnterId(entered)) => self.enter_id(ctx, ui.ctx(), entered),
            Some(Intent::AnswerRow(button)) => match RowAction::of_label(button.label) {
                Some(action) => self.act_on_export(ctx, &button.row, action),
                None => self.answer_question(ctx, ui.ctx(), button),
            },
            Some(Intent::FixFinding(click)) => self.fix_finding(ctx, &click),
            Some(Intent::BringEdits) => self.hold(ctx, HeldClick::Bring),
            None => {}
        }
    }

    /// A run in flight holds the window's close. A compile's asks first with the
    /// prompt the view draws: Cancel and close cancels the compile and closes the
    /// window once the run has ended, Keep compiling leaves both. A compile already
    /// cancelled has nothing left to keep, and the DpFileList upgrade takes moments
    /// and has no Cancel: their close waits for the run's end and asks nothing.
    fn hold_close(&mut self) -> bool {
        if !self.holds_close() {
            return false;
        }
        let can_keep = self.run_log.can_cancel() && !self.run_log.cancelled();
        self.detail.run_close.hold(can_keep);
        true
    }

    /// Whether a run is in flight, a compile or the DpFileList upgrade.
    fn holds_close(&self) -> bool {
        self.run_log.is_running()
    }

    /// What a restart as administrator that did not happen leaves to do here. A compile in the
    /// normal mode starts all the same: it degrades to the output folder. A sideload compile
    /// and the upgrade have nowhere else to write, so they start nothing: a No needs no
    /// words, and a restart that failed is refused ([`Tool::refuse`]). When a tool would hold the
    /// window's close, none of them starts, the normal compile included: the refusal says what to
    /// do first. A game's start that was refused is a failed start as any other, but where a
    /// tool holds the close, the game alone is started through the prompt.
    fn restart_refused(&mut self, refusal: RestartRefusal, ctx: &ToolContext) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        let has_other_place = match asked {
            Asked::Game(version) => {
                let game = installed_game(ctx, version);
                match refusal {
                    RestartRefusal::Held(_) => self.launch_alone(ctx, &game),
                    RestartRefusal::Declined => {
                        self.launched(ctx, &game, Err(ElevationError::Declined.to_string()))
                    }
                    RestartRefusal::Failed(error) => self.launched(ctx, &game, Err(error)),
                };
                return;
            }
            Asked::Compile { mode, .. } => mode == cli::Mode::Normal,
            Asked::Upgrade => false,
        };
        match refusal {
            RestartRefusal::Held(tool) => self.refuse(
                ctx,
                &format!(
                    "Writing to the game folder needs the app restarted as administrator. Save or \
                     finish your work in the {tool} first, then try again"
                ),
            ),
            RestartRefusal::Declined | RestartRefusal::Failed(_) if has_other_place => {
                self.start(ctx, asked)
            }
            RestartRefusal::Declined => {}
            RestartRefusal::Failed(error) => self.refuse(
                ctx,
                &format!("cannot restart the app as administrator: {error}"),
            ),
        }
    }

    /// The notice about players changed in PES: their table opens, when there are still any. None
    /// are kept while a run goes (`make_way`). Nothing opens under a compile's question, which shows
    /// the same changes.
    fn notice_followed(&mut self) {
        if self.detail.compile_question.is_none() {
            self.detail.pes_edits.open();
        }
    }

    /// The run's events into the log; every export checked again once a run ends.
    ///
    /// A check's rows reach the grid step by step ([`LiveCheck::poll`]), and only while no run
    /// is in flight, since the run may change what they describe. At each step the findings of
    /// the grid's rows replace the check's lines at the top of the log, and the last run's
    /// outcomes are placed in the rows as they now are, without what the run's validation found in
    /// the exports read by then ([`RunLog::place_cells_again`]). A refused check is the check's one `Error - `
    /// line there, and takes the rows only when the exports folder is missing.
    ///
    /// The exports that changed are checked again once the exports folder or the teams list has
    /// changed and both have then been quiet for a second ([`LiveCheck::folder_change`]); until
    /// then a frame is asked for at that second's end. After a check refused because that folder
    /// is missing, they are checked as soon as it is there. During a run the change waits for the
    /// check at the run's end.
    ///
    /// A queued game's start is made on the first tick, unless that version already runs. Any
    /// other queued autorun fires once a check has ended, never at a step before (`fire_autorun`);
    /// a run that ends while it waits drops it: that run was the member's, so the command's
    /// place is taken. Once a quick compile's run ends with exit code 0, with no Cancel
    /// clicked, the window is asked to close when `quick_compile_close_on_success` is on. It
    /// stays open after `savefile_edits_overwritten`, which nobody would read otherwise.
    ///
    /// With `run_pes` on, a compile in the normal or sideload mode ending the same way starts
    /// the game the compile was for, its own PES version and folder rather than the
    /// selector's, through `launch_pes`, unless that version is already running as the probe,
    /// read again then, says; a test compile and the DpFileList upgrade start nothing. A start
    /// that fails keeps a window about to close open for its error line.
    ///
    /// A close waiting for the run's end goes to the shell however the run ended, its last
    /// line already in the log (`RunClose::run_ended`).
    ///
    /// A compile's end is told by a notice (`notice_end`).
    ///
    /// The copy of an export dropped on the window is reported once it ends, during a run too.
    ///
    /// A compile's question about the save, asked while another tool is shown, is told by a notice
    /// (`notice_save_question`).
    ///
    /// The players changed in PES since the last compile are looked for from the first tick on,
    /// whatever tool is shown, but never while a run goes (`follow_edits`). A click that waited for
    /// them is then answered (`answer_held_click`).
    ///
    /// While a compile runs, a frame is asked for at each whole second of its elapsed time,
    /// which the run strip, the status bar and the window title show. While the Compile or
    /// the sideload mode is picked, the running-PES probe is read at most once every
    /// `RUNNING_PROBE_EVERY`, ahead of the run-in-flight return so it goes on during a
    /// compile.
    fn tick(&mut self, ctx: &ToolContext) {
        let now = Instant::now();
        if matches!(self.detail.mode, cli::Mode::Normal | cli::Mode::Sideload)
            && self
                .running_read
                .is_none_or(|read| now.duration_since(read) >= RUNNING_PROBE_EVERY)
        {
            self.read_running(now);
        }
        if let Autorun::Queued(Asked::Game(version)) = self.autorun {
            self.autorun = Autorun::Idle;
            if !self.detail.running_versions.contains(&version) {
                self.start(ctx, Asked::Game(version));
            }
        }
        if let Some(refusal) = self.detail.exports_drop.poll(ctx) {
            self.run_log.append_refusal(&refusal);
        }
        let compiling = self.run_log.is_running();
        let exit_code = self.run_log.poll(now);
        self.run_log.place_cells(&self.live_check);
        let shown = std::mem::take(&mut self.shown);
        self.notice_save_question(ctx, shown);
        if self.run_log.is_running() {
            // The elapsed time ticks between the run's events, which may be seconds apart.
            if let Some((_, elapsed)) = self.run_log.compile_activity(now) {
                ctx.request_repaint_after(until_next_second(elapsed));
            }
            return;
        }
        if compiling {
            let clean = exit_code == Some(0) && !self.run_log.cancelled();
            let mut closing = clean
                && self.autorun == Autorun::Running
                && !self.run_log.edits_overwritten()
                && close_on_success(ctx);
            self.autorun = Autorun::Idle;
            self.notice_end(ctx, exit_code);
            // The game starts before the close is asked: a start that fails keeps the window
            // open for its error line.
            if let Some((mode, game)) = self.run_log.ended_compile()
                && matches!(mode, cli::Mode::Normal | cli::Mode::Sideload)
                && clean
                && run_pes(ctx)
            {
                // The last read may be some seconds old, and the member may have closed the game
                // or started it since.
                self.read_running(now);
                if !self.detail.running_versions.contains(&game.version) {
                    closing &= self.launch_pes(ctx, &game, closing);
                }
            }
            if closing {
                ctx.request_close();
            }
            self.detail.run_close.run_ended(ctx);
            // A run that wrote nothing leaves no outcome: a done cell would say
            // its files were written.
            if !self.run_log.cells_kept() {
                self.run_log.clear_cells();
            }
            self.start_check(ctx, Reach::Every);
        }
        self.recheck_settings(ctx);
        self.follow_edits(ctx, now);
        match self.live_check.poll(ctx) {
            Polled::Nothing => {}
            Polled::Step(read) => {
                self.detail.rows_replaced(&read);
                self.detail.elevation_needed = self.live_check.download_refused() && !self.elevated;
                self.detail.empty_folder = empty_folder(self.live_check.list_findings());
                self.id_notes.rows_replaced(self.live_check.rows());
                self.run_log
                    .set_check(self.live_check.rows(), self.live_check.list_findings());
                self.run_log.place_cells_again(&self.live_check, &read);
            }
            Polled::Ended => self.run_log.check_ended(),
            Polled::Refused(refusal) => {
                // The folder the last check found empty may be the missing one now.
                self.detail.empty_folder = None;
                // A missing exports folder took the rows, and the notes go with them.
                self.id_notes.rows_replaced(self.live_check.rows());
                self.run_log.set_check_refusal(&refusal);
                // egui fits a scroll position to what its area holds only after drawing it, so
                // this frame can draw a log that became shorter past its end, blank. A check's
                // steps need no such ask: each wakes the window itself.
                ctx.request_repaint_after(Duration::ZERO);
            }
        }
        self.answer_held_click(ctx);
        // After the held click, whose answer may start a check: what it brought is then read first.
        if self.live_check.has_started() && !self.live_check.is_running() {
            self.fire_autorun(ctx);
        }
        // The queued compile or the held one may have started just above.
        if self.run_log.is_running() {
            return;
        }
        // Asked after the poll: a check's end brings the changes made while it ran.
        match self.live_check.folder_change(now) {
            FolderChange::None => {}
            FolderChange::Settling(left) => ctx.request_repaint_after(left),
            FolderChange::Settled => self.start_check(ctx, Reach::Changed),
        }
    }

    fn has_settings_view(&self) -> bool {
        true
    }

    fn settings_view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext) {
        let mut table = ctx.tool_settings(TOOL_ID);
        // The table as read with only the changed keys replaced, so a key the
        // section does not draw survives.
        if self.settings_form.show(ui, &mut table) {
            ctx.set_tool_settings(TOOL_ID, table);
        }
    }

    fn default_settings(&self) -> toml::Table {
        settings::default_table()
    }

    fn help(&self) -> HelpSection {
        HelpSection {
            title: "The Compiler",
            topics: vec![
                HelpTopic {
                    slug: "exports",
                    title: "What goes in an export",
                    body: include_str!("../help/01_exports.md"),
                },
                HelpTopic {
                    slug: "window",
                    title: "The window",
                    body: include_str!("../help/02_window.md"),
                },
                HelpTopic {
                    slug: "command-line",
                    title: "Running from a terminal",
                    body: include_str!("../help/03_command_line.md"),
                },
            ],
            messages: messages::catalog(),
        }
    }

    /// While a compile runs: its latest `Progress` and the time since it started, and whether it
    /// waits for the answer about the save. The DpFileList upgrade shows none.
    fn activity(&self) -> Option<ToolActivity> {
        let (progress, elapsed) = self.run_log.compile_activity(Instant::now())?;
        Some(ToolActivity {
            tool_label: self.label(),
            progress,
            elapsed,
            waiting: self.run_log.save_asked().is_some(),
        })
    }

    fn cli_command(&self) -> clap::Command {
        cli::command()
    }

    fn cli_run(&self, matches: &clap::ArgMatches, ctx: &ToolContext) -> Result<u8, CliError> {
        let (cancel, made_sizes, written_menus) = (Arc::default(), Arc::default(), Arc::default());
        cli::run(
            matches,
            ctx,
            self.running,
            &cancel,
            &made_sizes,
            &written_menus,
            None,
        )
    }

    /// A quick compile, or what a restart as administrator was asked for ([`cli::gui_asked`]),
    /// queued: `Autorun::Queued` says until when, and when it is dropped instead. The Compile
    /// button takes a compile's mode at once, since it can be clicked before the queued compile
    /// starts.
    fn gui_run(&mut self, matches: &clap::ArgMatches, _ctx: &ToolContext) -> anyhow::Result<()> {
        let asked = cli::gui_asked(matches)?;
        if let Asked::Compile { mode, .. } = asked {
            self.detail.mode = mode;
        }
        self.autorun = Autorun::Queued(asked);
        Ok(())
    }

    /// The compile's CPK and the conversions into it are for the version the
    /// sidebar's selector holds.
    fn targets_pes_version(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_is_registered_as_the_compiler() {
        let tool = Tool::new();
        assert_eq!(tool.id(), "compiler");
        assert_eq!(tool.label(), "The Compiler");
        assert_eq!(
            tool.default_settings()["cpk_name"].as_str(),
            Some("4cc_99_test")
        );
        assert!(tool.targets_pes_version());
        // The settings menu lists the tool's section.
        assert!(tool.has_settings_view());
    }

    // Launch PES on a version whose exe is not there is an error the log
    // shows: a start that reports success leaves the button disabled and no
    // line for the member, with nothing running.
    #[test]
    fn launching_a_game_whose_exe_is_missing_is_an_error() {
        let temp = testing::scratch("launch_missing_exe");
        let exe = temp.path().join("PES2021.exe");
        assert!(spawn_pes(&exe).is_err());
    }

    #[test]
    fn a_game_starts_in_its_own_folder() {
        let folder = Path::new("E:/PES 2021");
        let command = pes_command(&folder.join("PES2021.exe"));
        assert_eq!(command.get_current_dir(), Some(folder));
    }

    #[test]
    fn a_compile_in_flight_is_the_compiler_s_activity_and_the_upgrade_is_none() {
        let mut tool = Tool::new();
        assert_eq!(tool.activity(), None, "idle");

        let (release, until) = crossbeam_channel::unbounded();
        tool.run_log = RunLog::in_flight(until);
        let started = Instant::now();
        let activity = tool.activity().expect("a compile in flight");
        assert_eq!(
            (activity.tool_label, activity.progress),
            ("The Compiler", None)
        );
        tool.run_log.append_test_events([3, 4].map(|processed| {
            studio_core::PipelineEvent::Progress {
                processed,
                total: 10,
            }
        }));
        let since = started.elapsed();
        let activity = tool.activity().unwrap();
        assert_eq!(activity.progress, Some((4, 10)), "the latest");
        assert!(activity.elapsed >= since, "{activity:?}, {since:?}");
        drop(release);
        testing::poll_until_done(|| {
            tool.run_log.poll(Instant::now());
            tool.run_log.is_running()
        });
        assert_eq!(tool.activity(), None, "the compile has ended");

        let (release, until) = crossbeam_channel::unbounded();
        tool.run_log = RunLog::in_flight_dpfl(until);
        assert!(tool.run_log.is_running(), "premise: the upgrade runs");
        assert_eq!(tool.activity(), None, "the DpFileList upgrade");
        drop(release);
        testing::poll_until_done(|| {
            tool.run_log.poll(Instant::now());
            tool.run_log.is_running()
        });
    }

    #[test]
    fn the_help_has_the_export_the_window_and_the_terminal_topics() {
        let topics = Tool::new().help().topics;
        let slugs_and_titles: Vec<(&str, &str)> = topics
            .iter()
            .map(|topic| (topic.slug, topic.title))
            .collect();
        assert_eq!(
            slugs_and_titles,
            vec![
                ("exports", "What goes in an export"),
                ("window", "The window"),
                ("command-line", "Running from a terminal"),
            ]
        );

        let export = topics[0].body;
        assert!(export.starts_with("An export is a folder"));
        assert!(export.contains("**Kits**"));
        assert!(!export.contains("**Which exports a run reads**"));

        assert!(topics[1].body.contains("**Sideloading**"));

        let terminal = topics[2].body;
        assert!(terminal.starts_with("The Compiler runs from a terminal"));
        assert!(terminal.contains("**Which exports a run reads**"));
        assert!(terminal.contains("**Exit codes**"));
        assert!(terminal.contains("**The aesthetics patch and your save**"));
        assert!(!terminal.contains("**Kits**"));
    }
}

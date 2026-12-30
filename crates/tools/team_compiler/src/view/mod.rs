//! The Compiler's window, render-only (`spec/team_compiler/README.md` "Crate layout"): it
//! reads the tool's state (the run log, the grid's rows) and reports the user's intent
//! (Compile clicked, the DpFileList upgrade's dialog); it never calls into the pipeline
//! itself. It shows the export grid under its legend, or that the exports folder is empty, the
//! toolbar under it, and the log panel.

mod compile_question;
mod pes_edits;
pub(crate) mod picks;
mod pictures;
mod save_question;
mod settings_form;
pub(crate) mod sort;
mod toolbar;
mod upgrade_dpfl;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use export_grid::{
    CellState, Checking, Colouring, ColumnGroup, Columns, Detail, EnteredId, ExportsDrop, FixClick,
    GridResponse, LegendContent, LegendEntry, Open, OpenButton, Outline, Painting, PictureFile,
    Row, RowButton, Sources, StateWords, Unit, Width, WindowLook, drop_outline, empty_state,
    open_folder_button, open_in_file_manager, open_of,
};
use pes_version::PesVersion;
use studio_core::widgets::{
    RunClose, add_enabled, add_enabled_ui, combo_item, combo_width, context_menu, default_width,
    edge_to_edge, lock_selection, step_choice, wheel_steps,
};
use studio_core::{CatalogRow, HelpTarget, LogPanel, Severity, ToolContext};

use crate::cli::{Mode, sideload_served};
use crate::fixes;
use crate::gui_run::RunLog;
use crate::messages::{self, TOOL_ID};
use crate::reader::source_kind;
use crate::row_actions::export_path;
use crate::view::picks::Picks;
use crate::view::pictures::Pictures;

pub(crate) use compile_question::{Answer, CompileClick, CompileQuestion, HeldClick};
use pes_edits::PesEdits;
pub(crate) use pes_edits::{EditsTable, ListChanged};
pub(crate) use settings_form::SettingsForm;
pub(crate) use toolbar::{CompileState, compile_state, mode_label, skipped};
pub(crate) use upgrade_dpfl::DpflDialog;
use upgrade_dpfl::Outcome;

/// A click's ask of the tool, reported for it to act on: the view is render-only, so a
/// click never starts a run itself.
pub(crate) enum Intent {
    /// Compile the exports at these paths in `Mode`, with none every export of the exports
    /// folder. The split button's main part, labelled by the same mode, gives those the
    /// compile column picks ([`picks::picked_exports`]); Compile only this export, in the
    /// menu of a row's label, gives that row's. The run may wait for a search for players
    /// changed in PES to end, and for the answer to [`CompileQuestion`].
    Compile(Mode, Vec<PathBuf>),
    /// The answer to [`CompileQuestion`], which it closes.
    AnswerCompile(Answer),
    /// Cancel: the split button's main part while a compile runs, or the close prompt's
    /// Cancel and close.
    Cancel,
    /// The answer to the compile's question about the save: `true` for Update save.
    AnswerSave(bool),
    /// Launch PES: the toolbar's button beside Compile while the sideload mode is
    /// picked, starting the selected version's game from its install folder.
    LaunchPes,
    /// Upgrade DpFileList: the upgrade's dialog opens on its preview, or the upgrade runs
    /// at once when the preview has nothing to do ([`crate::upgrade::Preview::up_to_date`]),
    /// with nothing deleted.
    UpgradeDpfl,
    /// The dialog's Upgrade: the upgrade applies in `download`, the folder the dialog's
    /// preview was made for, the ticked dropped CPKs deleted.
    Upgrade(PathBuf, BTreeSet<String>),
    /// Open output folder: the folder a compile writes into, opened in the file manager,
    /// created first when no run has made it yet.
    OpenOutputFolder,
    /// Enter in a row's ID cell: the typed ID is checked, then written to the teams list.
    EnterId(EnteredId),
    /// A click on a row's button: one that changes the exports folder
    /// ([`crate::row_actions::RowAction`]), or the reassign question's Yes or No.
    AnswerRow(RowButton),
    /// A click on the button under a finding in a cell's window: the rename that fixes it
    /// ([`crate::fixes`]).
    FixFinding(FixClick),
    /// The table of the players changed in PES: Bring into the exports, for the edits ticked in it
    /// ([`EditsTable::ticked`]).
    BringEdits,
}

/// The grid's column groups: a player's 23 positions, the portraits, the 10 kits.
const GROUPS: [ColumnGroup; 3] = [
    ColumnGroup {
        title: "Players",
        columns: 23,
        width: Width::Square,
    },
    ColumnGroup {
        title: "Portraits",
        columns: 1,
        width: Width::Wide,
    },
    ColumnGroup {
        title: "Kits",
        columns: 10,
        width: Width::Square,
    },
];

/// The words the grid's detail windows and its legend give the cell states.
const WORDS: StateWords = StateWords::CHECK;

/// The tooltip of the compile column's checkboxes.
const TICK_TOOLTIP: &str = "Compile this export at the next Compile";

/// The grid's columns while the compile column is hidden: the team's ID beside its label,
/// the groups, and the column of each row's own buttons (Enable, Disable, Move to unused).
const COLUMNS: Columns = Columns {
    tick_tooltip: None,
    id_title: Some("ID"),
    line_names: false,
    groups: &GROUPS,
    last_title: "Actions",
    row_gap: 0.0,
    window: WindowLook {
        words: WORDS,
        top_box: true,
        open_button: OpenButton::CellFolder,
    },
};

/// The space between the Sort label and its list, past the controls' own spacing.
const SORT_GAP: f32 = 4.0;
/// The line between two groups of the legend's controls: its height, and the space each
/// side of it past the controls' own spacing.
const SEPARATOR_HEIGHT: f32 = 14.0;
const SEPARATOR_SIDE: f32 = 6.0;

/// A legend entry for `state` with `outline`, named `name`.
const fn entry(state: CellState, outline: Option<Outline>, name: &'static str) -> LegendEntry {
    LegendEntry {
        state,
        outline,
        name,
    }
}

/// The legend's columns: pairs of related states, and the two states with no pair alone.
const LEGEND: [&[LegendEntry]; 6] = [
    &[
        entry(CellState::Unchecked, None, WORDS.unchecked),
        entry(CellState::Checking, None, WORDS.checking),
    ],
    // A literal, not `WORDS.partial_ok`: the legend breaks the word over two lines.
    &[entry(
        CellState::PartialOk,
        None,
        "Shallow check done\n(archive)",
    )],
    &[
        entry(CellState::FullOk, Some(Outline::Warning), WORDS.warning),
        entry(CellState::FullOk, Some(Outline::Error), WORDS.error),
    ],
    &[
        entry(CellState::DoneWithWarnings, None, WORDS.done_with_warnings),
        entry(CellState::DoneWithErrors, None, WORDS.done_with_errors),
    ],
    &[
        entry(CellState::FullOk, None, WORDS.full_ok),
        entry(CellState::Done, None, WORDS.done),
    ],
    &[entry(CellState::Blocked, None, WORDS.blocked)],
];

/// The grid's detail window: what it keeps from frame to frame, the catalog it explains
/// findings from, built once rather than on every frame, the pictures of its top box, and
/// the Compile button's output mode, a pick for the session alone (the next launch starts
/// on Normal unless a `--gui` launch names another mode; it is no setting). It also keeps
/// whether `show` has already decided if the log starts collapsed, the Upgrade
/// DpFileList dialog while it is open, the players changed in PES with their table, and the
/// question that a compile asks about them.
pub(crate) struct GridDetail {
    state: Detail,
    catalog: Vec<CatalogRow>,
    pictures: Pictures,
    log_start_decided: bool,
    /// The output mode the Compile button's main part reads, and that it and a row's Compile
    /// only this export run: `Normal` until the arrow's menu or a `--gui` launch's compile
    /// picks another, never written to the settings.
    pub(crate) mode: Mode,
    /// The Upgrade DpFileList dialog's state while it is open: the preview it was
    /// opened on and the member's delete ticks.
    pub(crate) dpfl_dialog: Option<DpflDialog>,
    /// The players changed in PES since the last compile, none while a run goes, and their table.
    pub(crate) pes_edits: PesEdits,
    /// The question of a click on Compile that would write over changes made in PES, while it is
    /// open. The table of `pes_edits` is closed meanwhile.
    pub(crate) compile_question: Option<CompileQuestion>,
    /// The click that waits for a search for players changed in PES.
    pub(crate) held_click: Option<HeldClick>,
    /// Whether a quick compile that writes the save starts once the table of `pes_edits` has closed.
    pub(crate) compile_queued: bool,
    /// The window's close asked while a run is in flight, with its prompt
    /// (`Tool::hold_close`).
    pub(crate) run_close: RunClose,
    /// The PES versions that run: those the running-PES probe reported when `Tool::tick` last
    /// read it, and those the tool has started since.
    pub(crate) running_versions: Vec<PesVersion>,
    /// Whether the last check found the game's `download/` refusing the run's CPKs for
    /// want of rights, while the app is not elevated. The Compile button's badge then says
    /// so, and what writes to the game folder first asks for the app to restart as
    /// administrator (`Tool::ask_or_start`).
    pub(crate) elevation_needed: bool,
    /// The exports folder the last check listed, while it held no export: the window then shows
    /// that in the grid's place.
    pub(crate) empty_folder: Option<PathBuf>,
    /// The exports dropped on the window, being copied into the exports folder.
    pub(crate) exports_drop: ExportsDrop,
    /// What the grid's cells are coloured by: their check state, or their size in
    /// the picked unit, for the session. In Sizes a cell's window gives its sizes and the
    /// toolbar's strip the exports' total.
    colouring: Colouring,
    /// The unit a size is measured in, disk or the game's video memory, for the session:
    /// the Sizes colouring's, and in either colouring the sorts' by size.
    pub(crate) unit: Unit,
    /// The rows' order the Sort control picked, for the session.
    pub(crate) sort: sort::Sort,
    /// The compile column, and the rows unticked in it, for the session.
    pub(crate) picks: Picks,
    /// Opens a cell's folder in the file manager after a double-click on the cell, or a
    /// click on Open folder in its window, in a row's label's menu or in a log line's, and the
    /// exports folder after a click on Open exports folder. It is
    /// [`open_in_file_manager`]; a test replaces it with a recorder, since a test cannot
    /// open the file manager.
    file_manager: Box<dyn FnMut(&Open)>,
}

impl GridDetail {
    /// No window open, the Compiler's catalog, no picture read yet, the normal output mode.
    pub(crate) fn new() -> GridDetail {
        GridDetail {
            state: Detail::default(),
            catalog: messages::catalog(),
            pictures: Pictures::default(),
            log_start_decided: false,
            mode: Mode::Normal,
            dpfl_dialog: None,
            pes_edits: PesEdits::default(),
            compile_question: None,
            held_click: None,
            compile_queued: false,
            run_close: RunClose::default(),
            running_versions: Vec::new(),
            elevation_needed: false,
            empty_folder: None,
            exports_drop: ExportsDrop::new("the exports folder", |path| {
                source_kind(path).is_some()
            }),
            colouring: Colouring::Status,
            unit: Unit::Disk,
            sort: sort::Sort::default(),
            picks: Picks::default(),
            file_manager: Box::new(open_in_file_manager),
        }
    }

    /// A step of the grid's check replaced the rows, the exports at the paths `read` read in it.
    /// When a picture held is of one of them, all are forgotten, since that one's file may have
    /// changed, and each comes again when next shown (`Pictures::clear`). Otherwise they stay:
    /// read again at every step, the open window's picture would blink.
    pub(crate) fn rows_replaced(&mut self, read: &[PathBuf]) {
        if self.pictures.holds_any_of(read) {
            self.pictures.clear();
        }
    }
}

/// Shows the window over `rows`, the grid's check's, those of `checking` drawn as being checked,
/// with `detail`'s windows over the grid; the `Intent` a click asked for this frame, when
/// one was. A right-click on a row's label opens a menu: Compile only this export, and Open
/// folder. A folder the grid, that menu or a log line's asks for opens in the file manager. While
/// the exports folder is empty ([`GridDetail::empty_folder`]), a box saying so takes the place of
/// the grid and its legend. The grid's area, or the box's, is outlined while files are dragged
/// over the window. At the first frame with rows the log is collapsed if, open, it left the grid
/// too little room to show them all; after that only the member opens and closes it. In a window
/// wider than the default only the log grows with it: the rest keeps its width, centred.
pub(crate) fn show(
    ui: &mut egui::Ui,
    ctx: &ToolContext,
    log: &RunLog,
    panel: &mut LogPanel,
    rows: &[Row],
    checking: Checking<'_>,
    detail: &mut GridDetail,
) -> Option<Intent> {
    let ui = &mut edge_to_edge(ui);
    // The dock claims the bottom first (`spec/core/gui.md` "Shell layout"), the
    // toolbar the row above it, and the legend and the grid take what is left. A
    // clicked message code and a line's own link are shell requests, not pipeline
    // calls: the view stays render-only. A line acting for a cell offers the cell's Open folder from a
    // right-click; the others open no menu.
    let mut chosen = None;
    let mut menu_open = false;
    let on_log = panel.show_with_menu(ui, log.lines(), &mut |line, response| {
        let Some(cell) = log.cell_of(line) else {
            return;
        };
        let menu = context_menu(response, |ui| {
            let open = open_of(rows, cell);
            if open_folder_button(ui, open.as_ref()).clicked() {
                chosen = open;
                ui.close();
            }
        });
        menu_open |= menu.is_some();
    });
    if let Some(code) = on_log.help {
        ctx.open_help(HelpTarget::message(&code));
    }
    if let Some(link) = on_log.link {
        ctx.open_in_tool(link.tool, &link.file);
    }
    // A check's line acts for its cell: resting on it opens the cell's window, and a click
    // on a Warning or Error line goes to the cell. An Info takes no click. While a line's
    // menu is open, egui still reports the line under the pointer as hovered, so no line
    // points at its cell then: the cell's window would open under the menu.
    let pointed = if menu_open {
        None
    } else {
        on_log.hovered.and_then(|line| log.cell_of(line))
    };
    detail.state.point_at(pointed.cloned());
    if let Some(line) = on_log.clicked
        && log.lines()[line].severity >= Severity::Warning
        && let Some(cell) = log.cell_of(line)
    {
        detail.state.go_to(cell.clone());
    }
    let ui = &mut default_width(ui);
    detail.pes_edits.leave_out(detail.picks.unticked());
    let mut intent = toolbar::show(ui, ctx, panel, rows, log, detail);
    if detail.empty_folder.is_none() {
        legend(ui, detail);
    }
    let area = ui.available_rect_before_wrap();
    let egui_ctx = ui.ctx().clone();
    detail.pictures.receive(&egui_ctx);
    let pictures = &mut detail.pictures;
    let mode = detail.mode;
    let served = sideload_served(ctx.common().pes_version);
    let waits = detail.held_click.is_some();
    let state = compile_state(log, mode, served, rows, waits);
    let mut sources = Sources {
        catalog: &detail.catalog,
        pictures: &mut |file: &PictureFile| pictures.texture(&egui_ctx, file),
        label_menu: &mut |row: &Row, label: &egui::Response| {
            let menu = context_menu(label, |ui| {
                if compile_only_button(ui, row, state).clicked() {
                    intent = export_path(rows, &row.key)
                        .map(|path| Intent::Compile(mode, vec![path.to_owned()]));
                    ui.close();
                }
                if open_folder_button(ui, row.label.open.as_ref()).clicked() {
                    chosen = row.label.open.clone();
                    ui.close();
                }
            });
            menu.is_some()
        },
        fixes: &fixes::button,
    };
    let columns = Columns {
        tick_tooltip: detail.picks.shown().then_some(TICK_TOOLTIP),
        ..COLUMNS
    };
    let grid = match &detail.empty_folder {
        Some(folder) => empty_grid(ui, folder),
        None => export_grid::show(
            ui,
            (TOOL_ID, "grid"),
            &columns,
            rows,
            Painting {
                checking,
                running: log.is_running(),
                colouring: detail.colouring,
                unit: detail.unit,
            },
            &mut detail.state,
            &mut sources,
        ),
    };
    drop_outline(ui, area);
    if !detail.log_start_decided && !rows.is_empty() {
        detail.log_start_decided = true;
        if grid.overflows {
            panel.collapse();
            // The log and the toolbar were already drawn open this frame, so the collapse
            // asks for the next one itself: the grid's scroll bar, appearing on this same
            // frame, asks too today, but nothing ties the two together.
            ui.ctx().request_repaint();
        }
    }
    if let Some(code) = grid.help {
        ctx.open_help(HelpTarget::message(&code));
    }
    if let Some(open) = grid.open.or(chosen) {
        (detail.file_manager)(&open);
    }
    if let Some(entered) = grid.entered_id {
        intent = Some(Intent::EnterId(entered));
    }
    if let Some(row) = grid.ticked {
        detail.picks.toggle(row);
    }
    if let Some(button) = grid.row_button {
        intent = Some(Intent::AnswerRow(button));
    }
    if let Some(click) = grid.fix {
        intent = Some(Intent::FixFinding(click));
    }
    if let Some(open) = detail.dpfl_dialog.as_mut() {
        match open.show(ui) {
            Outcome::Open => {}
            Outcome::Closed => detail.dpfl_dialog = None,
            Outcome::Upgrade(download, delete) => {
                detail.dpfl_dialog = None;
                intent = Some(Intent::Upgrade(download, delete));
            }
        }
    }
    if detail.pes_edits.show(ui, waits, detail.compile_queued) {
        intent = Some(Intent::BringEdits);
    }
    if let Some(question) = detail.compile_question.as_mut()
        && let Some(answer) = question.show(ui, waits)
    {
        intent = Some(Intent::AnswerCompile(answer));
    }
    // The question waits for an open close prompt: egui draws the newer dialog on top, so it would
    // hide the prompt.
    if detail.run_close != RunClose::Asking
        && let Some(version) = log.save_asked()
        && let Some(update) = save_question::show(ui, version)
    {
        intent = Some(Intent::AnswerSave(update));
    }
    if detail
        .run_close
        .show(ui, "A compile is running", "Keep compiling")
    {
        intent = Some(Intent::Cancel);
    }
    if checking != Checking::NoRow && !log.is_running() {
        // egui repaints only on input, and the check's rows arrive on their own: without
        // this the window would advance only when the mouse moves. No check's rows arrive while
        // a run goes, whose events and end wake the window themselves.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    intent
}

/// The legend over the grid, with its controls at the right end: the colouring, the unit of the
/// Sizes one, and the rows' order.
fn legend(ui: &mut egui::Ui, detail: &mut GridDetail) {
    let colouring = detail.colouring;
    let content = match colouring {
        Colouring::Status => LegendContent::States(&LEGEND),
        Colouring::Sizes => LegendContent::Sizes,
    };
    export_grid::legend(ui, (TOOL_ID, "legend"), content, |ui| {
        // The legend places its controls right to left, the first added rightmost:
        // the combo, its "Sort" label and the separator, then the unit pair and its
        // separator, then Sizes and Status, the row reading Status, Sizes, the
        // separator, Disk, VRAM, the separator, Sort, the combo.
        let combo = egui::ComboBox::from_id_salt((TOOL_ID, "sort"))
            .selected_text(detail.sort.name())
            .width(combo_width(ui, sort::Sort::ALL.map(sort::Sort::name)))
            .show_ui(ui, |ui| {
                for sort in sort::Sort::ALL {
                    combo_item(ui, &mut detail.sort, sort, sort.name());
                }
            })
            .response
            .on_hover_text("The order of the rows");
        if let Some(sort) = step_choice(sort::Sort::ALL, &detail.sort, wheel_steps(ui, &combo)) {
            detail.sort = sort;
        }
        ui.add_space(SORT_GAP);
        ui.label(egui::RichText::new("Sort").weak());
        group_separator(ui);
        // The Sizes colouring's unit pair, live only while Sizes is picked: its held
        // choice draws as a disabled button then, the Save editor's formation picker's
        // look (`lock_selection`).
        let units_enabled = colouring == Colouring::Sizes;
        add_enabled_ui(ui, units_enabled, |ui| {
            if !units_enabled {
                lock_selection(ui);
            }
            for (unit, name, tooltip) in [
                (
                    Unit::Vram,
                    "VRAM",
                    "The textures' and models' size in the game's video memory. A PNG or other picture with alpha counts as DXT5 until a compile converts it.",
                ),
                (Unit::Disk, "Disk", "The files' size on disk"),
            ] {
                ui.selectable_value(&mut detail.unit, unit, name)
                    .on_hover_text(tooltip)
                    .on_disabled_hover_text("The unit of the Sizes colouring");
            }
        });
        group_separator(ui);
        ui.selectable_value(&mut detail.colouring, Colouring::Sizes, "Sizes")
            .on_hover_text("Each cell's size against the size guide, green to red");
        ui.selectable_value(&mut detail.colouring, Colouring::Status, "Status")
            .on_hover_text("Each cell's check and compile state");
    });
}

/// What stands in the grid's place while the exports folder, `folder`, has no export: it says so,
/// invites a drop, and its button gives the folder to open.
fn empty_grid(ui: &mut egui::Ui, folder: &Path) -> GridResponse {
    let mut response = GridResponse::default();
    egui::Frame::NONE.inner_margin(8).show(ui, |ui| {
        // The button is no paragraph: only the frame's padding stands under it.
        empty_state(ui, "No exports found", folder, 24, |ui| {
            ui.label("Drop an export here: a folder, a .zip or a .7z.");
            if ui.button("Open exports folder").clicked() {
                response.open = Some(Open::Folder(folder.to_owned()));
            }
        });
    });
    response
}

/// The entry of `row`'s label's menu that compiles its export alone. It is greyed when a compile
/// skips the export whole ([`toolbar::skipped`]), and whenever the Compile button, whose state is
/// `state`, would not start a compile. A disabled button's tooltip is the entry's too.
fn compile_only_button(ui: &mut egui::Ui, row: &Row, state: CompileState) -> egui::Response {
    let enabled = state == CompileState::Enabled && !toolbar::skipped(row);
    let entry = add_enabled(ui, enabled, egui::Button::new("Compile only this export"));
    match state {
        CompileState::Off(tip) => entry.on_disabled_hover_text(tip),
        CompileState::Enabled | CompileState::Cancel | CompileState::Running => entry,
    }
}

/// The line between two groups of the legend's controls (the draft's `.tc-modes .sep-v`):
/// shorter than the bar, `SEPARATOR_SIDE` clear on each side of it.
fn group_separator(ui: &mut egui::Ui) {
    let width = 1.0 + 2.0 * SEPARATOR_SIDE;
    ui.add_sized(
        [width, SEPARATOR_HEIGHT],
        egui::Separator::default().vertical().spacing(width),
    );
}

#[cfg(test)]
mod tests;

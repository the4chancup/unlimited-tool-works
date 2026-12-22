//! The Export upgrader's window, render-only: it reads the tool's state — the
//! `old_exports` listing, the Save field, the read's rows, the run's log —
//! and reports the clicks that ask for work (Upgrade). `gui_run` holds the
//! listing and save discovery the window reads, the read of each listed
//! export, and the `upgrade --all` run a click starts.

use std::io;
use std::time::Duration;

use export_grid::{
    Checking, Colouring, ColumnGroup, Columns, LegendContent, LegendEntry, OpenButton, Painting,
    StateWords, Unit, Width, WindowLook,
};
use studio_core::widgets::{
    add_enabled, dashed_rect, edge_to_edge, resting_edge, show_strip, text_box,
};
use studio_core::{HelpTarget, Severity, ToolContext};

use crate::Tool;
use crate::gui_run::{exports_folder, old_exports};
use crate::messages::TOOL_ID;

/// A click's ask of the tool, reported for it to act on: the view is
/// render-only, so a click never starts a run itself.
pub(crate) enum Intent {
    /// Upgrade: the run of `upgrade --all` over `old_exports` starts.
    Upgrade,
    /// Cancel, or the close prompt's Cancel and close: the run in flight
    /// stops at its next check.
    Cancel,
}

/// The grid's column groups, the Compiler's: a player's 23 positions, the
/// portraits, the 10 kits.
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

/// The words the detail windows give the cell states and rings, the draft's
/// `STATE_NAMES`.
const WORDS: StateWords = StateWords {
    unchecked: "Not read yet",
    checking: "Reading",
    partial_ok: "Ready",
    full_ok: "Ready",
    warning: "Warning",
    error: "Error",
    done: "Upgraded",
    done_with_warnings: "Upgraded with warnings",
    done_with_errors: "Not written",
    blocked: "Not written",
    blocked_by: None,
    off: "Off: not upgraded",
};

/// The grid's columns: no ID column, the lines' names, the groups, and an
/// empty column titled Export type. The grid's detail windows take
/// no top box — the upgrader has no preview — name the states in `WORDS`, and
/// their open button opens the row label's folder.
const COLUMNS: Columns = Columns {
    id_title: None,
    line_names: true,
    groups: &GROUPS,
    last_title: "Export type",
    row_gap: 6.0,
    window: WindowLook {
        words: WORDS,
        top_box: false,
        open_button: OpenButton::ExportFolder,
    },
};

/// A legend entry for `state` with `outline`, named `name`.
const fn entry(
    state: export_grid::CellState,
    outline: Option<export_grid::Outline>,
    name: &'static str,
) -> LegendEntry {
    LegendEntry {
        state,
        outline,
        name,
    }
}

/// The legend's columns: the unread and reading states, the Warning and
/// Error rings, Ready and Upgraded, the two not-written-and-warned states.
const LEGEND: [&[LegendEntry]; 4] = [
    &[
        entry(export_grid::CellState::Unchecked, None, WORDS.unchecked),
        entry(export_grid::CellState::Checking, None, WORDS.checking),
    ],
    &[
        entry(
            export_grid::CellState::FullOk,
            Some(export_grid::Outline::Warning),
            WORDS.warning,
        ),
        entry(
            export_grid::CellState::FullOk,
            Some(export_grid::Outline::Error),
            WORDS.error,
        ),
    ],
    &[
        entry(export_grid::CellState::FullOk, None, WORDS.full_ok),
        entry(export_grid::CellState::Done, None, WORDS.done),
    ],
    &[
        entry(
            export_grid::CellState::DoneWithWarnings,
            None,
            WORDS.done_with_warnings,
        ),
        entry(export_grid::CellState::Blocked, None, WORDS.blocked),
    ],
];

/// The window over `tool`'s state: the arguments row, the export grid or the
/// `old_exports` states, the toolbar and the log, laid out as the Compiler's
/// view lays out its toolbar and log (the dock claims the bottom first, the
/// toolbar the row above it). The `Intent` a click asked for this frame,
/// when one was.
pub(crate) fn show(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool) -> Option<Intent> {
    let ui = &mut edge_to_edge(ui);
    let running = tool.run.is_some();
    let on_log = tool.log_panel.show(ui, &tool.lines);
    if let Some(code) = on_log.help {
        ctx.open_help(HelpTarget::message(&code));
    }
    // A read's line acts for its cell, as the Compiler's check lines do:
    // resting on it opens the cell's window, a click on a Warning or Error
    // line goes to the cell. An Info takes no click.
    let pointed = on_log.hovered.and_then(|line| tool.cell_of(line).cloned());
    tool.detail.point_at(pointed);
    if let Some(line) = on_log.clicked
        && tool.lines[line].severity >= Severity::Warning
        && let Some(cell) = tool.cell_of(line).cloned()
    {
        tool.detail.go_to(cell);
    }
    let mut intent = toolbar(ui, ctx, tool, running);
    let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::top((TOOL_ID, "arguments"))
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| arguments(ui, ctx, tool, running));
    list(ui, ctx, tool);
    if tool
        .run_close
        .show(ui, "An upgrade is running", "Keep upgrading")
    {
        intent = Some(Intent::Cancel);
    }
    if running || tool.reads.is_running() {
        // egui repaints only on input, and the run's events and the read's
        // rows arrive on their own: without this the window would advance
        // only when the mouse moves.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    intent
}

/// The arguments row: `Save` and its field (the discovered save until the
/// member edits it, disabled while a run goes), the weak `into` and the
/// exports folder's path.
fn arguments(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool, running: bool) {
    let path = exports_folder(ctx);
    let path_text = path.display().to_string();
    ui.horizontal(|ui| {
        ui.label("Save");
        // The field takes the width the row leaves after `into` and the
        // exports path, never under the draft's 120 points.
        let body = egui::FontSelection::Default.resolve(ui.style());
        let mono = egui::TextStyle::Monospace.resolve(ui.style());
        let width = |text: &str, font: egui::FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
                .size()
                .x
        };
        let fixed =
            width("into", body) + width(&path_text, mono) + 2.0 * ui.spacing().item_spacing.x;
        let field = (ui.available_width() - fixed).max(120.0);
        let edit = egui::TextEdit::singleline(&mut tool.save_text)
            .font(egui::TextStyle::Monospace)
            .desired_width(field);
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
        ui.add(egui::Label::new(egui::RichText::new(path_text).monospace()))
            .on_hover_text("Each upgraded export is written beside the others the Compiler reads");
    });
}

/// The list: while `exports_in`'s listing holds an export, the legend and the
/// grid — a row per export as the read left it, painted as being read while
/// a read runs — in place of the paths. A missing or empty folder instead
/// centres `No old exports found` and the folder's path in a frame with a
/// dashed edge; any other listing error keeps the title, then its message
/// and the path.
fn list(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool) {
    let old_exports = old_exports(ctx);
    // The view's edges are the panel's: the grid and its legend bring their own margins,
    // and what stands in their place takes this one.
    let margin = egui::Frame::NONE.inner_margin(8);
    match &tool.exports {
        Some(Ok(paths)) if !paths.is_empty() => {
            export_grid::legend(
                ui,
                (TOOL_ID, "legend"),
                LegendContent::States(&LEGEND),
                |_| {},
            );
            let checking = if tool.reads.is_running() {
                Checking::EveryRow
            } else {
                Checking::NoRow
            };
            let mut sources = export_grid::Sources {
                catalog: &tool.catalog,
                pictures: &mut |_| None,
            };
            let rows = tool
                .outcome_rows
                .as_deref()
                .unwrap_or_else(|| tool.reads.rows());
            let grid = export_grid::show(
                ui,
                (TOOL_ID, "grid"),
                &COLUMNS,
                rows,
                Painting {
                    checking,
                    running: tool.run.is_some(),
                    colouring: Colouring::Status,
                    unit: Unit::Disk,
                },
                &mut tool.detail,
                &mut sources,
            );
            if let Some(code) = grid.help {
                ctx.open_help(HelpTarget::message(&code));
            }
            if let Some(open) = grid.open {
                (tool.file_manager)(&open);
            }
        }
        Some(Err(error)) if error.kind() != io::ErrorKind::NotFound => {
            margin.show(ui, |ui| {
                ui.weak("Old export");
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("The folder cannot be read: {error}"),
                );
                path_label(ui, &old_exports);
            });
        }
        _ => {
            margin.show(ui, |ui| empty_state(ui, &old_exports));
        }
    }
}

/// The empty state: `No old exports found` and the folder's path, each centred
/// in a frame as wide as the list, its edge dashed. The lines are spaced as the
/// draft's paragraphs: 24 points of padding and the body size's 12.5 points above
/// and below them, 12.5 between them.
fn empty_state(ui: &mut egui::Ui, old_exports: &std::path::Path) {
    let response = egui::Frame::new()
        // 24 + 12.5, rounded to the whole points a margin takes.
        .inner_margin(egui::Margin::symmetric(24, 37))
        .show(ui, |ui| {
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

/// `path`'s text, monospace: a list row, or the folder's path in the empty
/// state and under the listing error.
fn path_label(ui: &mut egui::Ui, path: &std::path::Path) {
    ui.add(egui::Label::new(
        egui::RichText::new(path.display().to_string()).monospace(),
    ));
}

/// The toolbar, a bottom panel above the log, right to left:
/// - `Upgrade`, enabled once no read runs, the last read left an export ready
///   and the Save field is not empty; while a run goes it reads `Cancel`,
///   enabled, with no tip;
/// - `Switch to the Compiler`, enabled whenever no run goes, and drawn in the
///   accent once a run has written an export, until the next run starts;
/// - the strip (`strip::parts`).
fn toolbar(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool, running: bool) -> Option<Intent> {
    let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::bottom((TOOL_ID, "toolbar"))
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // egui pairs a release with the id pressed, so Cancel and Upgrade are two ids.
                let upgrade = ui
                    .push_id(running, |ui| {
                        add_enabled(
                            ui,
                            running
                                || (!tool.reads.is_running()
                                    && tool.reads.any_ready()
                                    && !tool.save_text.is_empty()),
                            egui::Button::new(if running { "Cancel" } else { "Upgrade" }),
                        )
                    })
                    .inner;
                let upgrade = if running {
                    upgrade
                } else {
                    upgrade.on_disabled_hover_text("No old export is ready to upgrade")
                };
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
                let parts = strip::parts(tool);
                show_strip(ui, &parts, &mut tool.log_panel);
                upgrade.clicked().then_some(if running {
                    Intent::Cancel
                } else {
                    Intent::Upgrade
                })
            })
            .inner
        })
        .inner
}

pub(crate) mod strip;
#[cfg(test)]
mod tests;

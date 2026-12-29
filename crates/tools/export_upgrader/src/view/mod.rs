//! The Export upgrader's window, render-only: it reads the tool's state — the
//! `old_exports` listing, the read's rows, the run's log — and reports the
//! clicks and picks that ask for work (`Intent`). What asks for none it sets
//! itself: the Save field's text and path, and Upgrade without the save. It
//! draws the dialog that asks before such an upgrade (`loose_question`) while
//! the tool holds one: whether Upgrade's click opens it is the tool's to say.
//! `gui_run` holds the listing and save discovery the window reads, the member's
//! pick for each listed export, what a row's button does, and the run a click
//! starts; `reads` holds the read of each export.

use std::io;
use std::time::Duration;

use export_grid::{
    Checking, Colouring, ColumnGroup, Columns, LegendContent, LegendEntry, Maps, OpenButton,
    Painting, RowPick, StateWords, Unit, Width, WindowLook, drop_outline, empty_state, path_label,
};
use studio_core::widgets::{
    add_enabled, add_enabled_ui, bar_frame, checkbox, default_width, edge_to_edge, menu_above,
    menu_separator, resting_edge, show_strip, split_arrow, split_main, text_box, text_box_error,
};
use studio_core::{HelpTarget, LogLine, Severity, ToolContext};

use crate::Tool;
use crate::grid_rows::{BROWSE, MOVE_TO_EXPORTS, OPEN_EXISTING};
use crate::gui_run::{exports_folder, old_exports};
use crate::messages::TOOL_ID;
use crate::reads::RowsRead;

/// The switch that upgrades with no save, and the title of the dialog Upgrade
/// then opens.
const LOOSE: &str = "Upgrade without the save";
/// What the Save field and its Browse button say while the switch greys them.
const SAVE_UNREAD: &str = "Untick Upgrade without the save to use a save";

/// What the member asks of the tool, reported for it to act on: the view is
/// render-only, so it never starts a run or a read itself.
pub(crate) enum Intent {
    /// Upgrade: a run over the exports in `old_exports` whose row is no message
    /// starts, or with the switch ticked the dialog opens, when one of them is
    /// ready.
    Upgrade,
    /// The dialog's Upgrade: the run starts, when an export is still ready.
    UpgradeWithoutSave,
    /// Browse, beside the Save field or on the row of an export whose team the
    /// save does not hold: the file picker opens for another save.
    Browse,
    /// Cancel, or the close prompt's Cancel and close: the run in flight
    /// stops at its next check.
    Cancel,
    /// Full or Midcup, picked in a row's combo: the row's export is read again
    /// as the one picked.
    Pick(RowPick),
    /// Open old_exports folder, in the Upgrade button's menu.
    OpenOldExports,
    /// Open exports folder, in the Upgrade button's menu.
    OpenExports,
    /// Move to exports, on the row with this key: its export, already in the UTW
    /// format, is moved into the exports folder.
    MoveToExports(String),
    /// Open the existing folder, on the row with this key: its export's upgraded
    /// folder opens.
    OpenExisting(String),
}

/// How the exports are shown.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// A map of each export's old folders and where they go.
    Files,
    /// A row of cells for each export.
    Grid,
}

/// How many exports the grid is the look for, or more, until the member picks one.
const GRID_FROM: usize = 5;

/// The two looks as the toggle names them, each with its tooltip.
const LOOKS: [(Look, &str, &str); 2] = [
    (
        Look::Files,
        "Files",
        "Each export's old files beside where they go: the look for a few exports",
    ),
    (
        Look::Grid,
        "Grid",
        "One row of cells per export: the look for many exports",
    ),
];
/// The room between the toggle's two names.
const LOOK_GAP: f32 = 2.0;
/// The room between the exports path and the toggle.
const LOOK_MARGIN: f32 = 16.0;

/// What the Files look's combos call the options of a row's Full or Midcup: no
/// column title says there what they are.
const MAP_OPTIONS: [&str; 2] = ["Full export", "Midcup export"];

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

/// The grid's columns: no ID column, the lines' names, the groups, and under
/// Export type each team export's Full or Midcup combo. A referee export's row
/// has none, and neither has one whose read was refused or stopped: the title
/// says what the empty space there is for. The grid's detail windows take no top box — the
/// upgrader has no preview — name the states in `WORDS`, and their open button
/// opens the row label's folder.
const COLUMNS: Columns = Columns {
    tick_tooltip: None,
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
/// Error rings, Ready and Upgraded, Upgraded with warnings and Not written.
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
/// toolbar the row above it), and over them the open dialog. In a window wider
/// than the default only the log and the Files look's maps grow with it: the
/// rest keeps its width, centred. The `Intent` the member asked for this frame,
/// when there is one.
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
    let pane = ui.max_rect().x_range();
    let ui = &mut default_width(ui);
    let mut intent = toolbar(ui, ctx, tool, running);
    let browse = egui::Panel::top((TOOL_ID, "arguments"))
        .resizable(false)
        .frame(bar_frame(ui))
        .show(ui, |ui| arguments(ui, ctx, tool, running))
        .inner;
    if browse {
        intent = Some(Intent::Browse);
    }
    if let Some(asked) = list(ui, pane, ctx, tool) {
        intent = Some(asked);
    }
    if let Some(mut question) = tool.loose_question.take() {
        match question.show(ui, tool.upgrade_off()) {
            None => tool.loose_question = Some(question),
            Some(true) => intent = Some(Intent::UpgradeWithoutSave),
            Some(false) => {}
        }
    }
    if tool
        .run_close
        .show(ui, "An upgrade is running", "Keep upgrading")
    {
        intent = Some(Intent::Cancel);
    }
    if tool.reads.is_running() {
        // egui repaints only on input, and a read's rows arrive on their own:
        // without this they would show only when the mouse moves.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    intent
}

/// The arguments row, left to right:
/// - `Save` and its field: the discovered save until the member edits it or
///   picks one. The path typed in it is taken in each frame in which it does not
///   hold the keyboard. It is red while a shown row's team is missing from the
///   save, its tooltip naming those teams while the rows were read with the path
///   it shows;
/// - `Browse…`, which picks another save;
/// - `Upgrade without the save`, the switch. Ticked, it greys the field and
///   Browse, and the field, its text kept, is not red;
/// - the weak `into` and the exports folder's path, the one a run in flight
///   writes into, cut before the toggle when it is too long, and then whole in
///   its tooltip;
/// - the toggle of the two looks ([`LOOKS`]).
///
/// A run greys the field, Browse and the switch. Returns whether Browse was
/// clicked.
fn arguments(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool, running: bool) -> bool {
    let path = if running {
        tool.run_output.clone()
    } else {
        exports_folder(ctx)
    };
    let path_text = path.display().to_string();
    let missing: Vec<&str> = if tool.loose {
        Vec::new()
    } else {
        let teams = tool.reads.missing_teams().into_iter();
        teams.map(|team| team.as_str()).collect()
    };
    let wrong = !missing.is_empty();
    let rows_are_its = tool.save_field == tool.save_text && !tool.reads.is_running();
    let save_tip = if tool.loose {
        SAVE_UNREAD.to_owned()
    } else if wrong && rows_are_its {
        format!("It holds no team named {}", missing.join(", "))
    } else {
        "The save the teams were made in: each player's skin, build and strip style, and who \
         wears which boots and gloves, are read from it. It is never changed"
            .to_owned()
    };
    ui.horizontal(|ui| {
        ui.label("Save");
        // The field takes the width the row leaves after what follows it,
        // never under the draft's 120 points.
        let body = egui::FontSelection::Default.resolve(ui.style());
        let button = egui::TextStyle::Button.resolve(ui.style());
        let mono = egui::TextStyle::Monospace.resolve(ui.style());
        let width = |text: &str, font: egui::FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
                .size()
                .x
        };
        let spacing = ui.spacing();
        let fixed = width(BROWSE, button.clone())
            + 2.0 * spacing.button_padding.x
            + spacing.icon_width
            + spacing.icon_spacing
            + width(LOOSE, button.clone())
            + width("into", body)
            + width(&path_text, mono)
            + 4.0 * spacing.item_spacing.x
            + LOOK_MARGIN
            + LOOK_GAP
            + LOOKS
                .iter()
                .map(|(_, name, _)| width(name, button.clone()) + 2.0 * spacing.button_padding.x)
                .sum::<f32>();
        let field = (ui.available_width() - fixed).max(120.0);
        let edit = egui::TextEdit::singleline(&mut tool.save_field)
            .font(egui::TextStyle::Monospace)
            .desired_width(field);
        let save_on = !running && !tool.loose;
        let response = if wrong {
            add_enabled(ui, save_on, text_box_error(edit))
        } else {
            add_enabled(ui, save_on, text_box(edit))
        };
        let response = response
            .on_hover_text(&save_tip)
            .on_disabled_hover_text(&save_tip);
        if response.changed() {
            tool.save_edited = true;
        }
        // Not `lost_focus`, which is missed when the field loses the keyboard in a frame
        // that does not draw it.
        if !response.has_focus() && tool.save_text != tool.save_field {
            tool.save_text.clone_from(&tool.save_field);
            // The exports are read with it from the next frame on.
            ui.ctx().request_repaint();
        }
        let mut browse = add_enabled(ui, save_on, egui::Button::new(BROWSE));
        if tool.loose {
            browse = browse.on_disabled_hover_text(SAVE_UNREAD);
        }
        let loose_tip = "Each boots or gloves folder goes to the player at its ID's position in \
                         the team's old block of 25 IDs, and no player's looks are read";
        add_enabled_ui(ui, !running, |ui| checkbox(ui, &mut tool.loose, LOOSE))
            .inner
            .on_hover_text(loose_tip)
            .on_disabled_hover_text(loose_tip);
        ui.weak("into");
        // Right to left, so the path is cut where the toggle begins.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let shown = look(tool);
            for (index, (each, name, tooltip)) in LOOKS.into_iter().rev().enumerate() {
                if index > 0 {
                    ui.add_space(LOOK_GAP);
                }
                let pick = ui.selectable_label(shown == each, name);
                if pick.on_hover_text(tooltip).clicked() {
                    tool.look = Some(each);
                }
            }
            ui.add_space(LOOK_MARGIN);
            ui.add(egui::Label::new(egui::RichText::new(path_text).monospace()).truncate())
                .on_hover_text(
                    "Each upgraded export is written beside the others the Compiler reads",
                );
        });
        browse.clicked()
    })
    .inner
}

/// The look the exports are shown in: the member's pick, or while there is none
/// the one for their count.
fn look(tool: &Tool) -> Look {
    let by_count = if tool.listed().len() < GRID_FROM {
        Look::Files
    } else {
        Look::Grid
    };
    tool.look.unwrap_or(by_count)
}

/// The list: while `exports_in`'s listing holds an export, the legend and the
/// exports in the look [`look`] gives: a map or a row for each as the read left
/// it, or saying what holds it back, drawn as a row being checked
/// ([`Checking`]) while a read that gives it runs or is queued. Once every one has been read,
/// the log is collapsed when it leaves some of them out of view. A missing or empty folder instead
/// centres `No old exports found`, the folder's path and the drop's invitation
/// in a frame with a dashed edge; any other listing error gives `Old export`,
/// its message and the path. While files are dragged over the window,
/// whichever stands there is outlined, the legend left out. The maps span
/// `pane`, all the width beside the sidebar, which their two columns share. Returns what
/// a row was asked this frame: the Full or Midcup picked in it, or its button.
fn list(
    ui: &mut egui::Ui,
    pane: egui::Rangef,
    ctx: &ToolContext,
    tool: &mut Tool,
) -> Option<Intent> {
    let old_exports = old_exports(ctx);
    // The view's edges are the panel's: the grid and its legend bring their own margins,
    // and what stands in their place takes this one.
    let margin = egui::Frame::NONE.inner_margin(8);
    let mut area = ui.available_rect_before_wrap();
    let mut asked = None;
    match &tool.exports {
        Some(Ok(paths)) if !paths.is_empty() => {
            let look = look(tool);
            match look {
                Look::Files => export_grid::map_legend(ui, (TOOL_ID, "map legend")),
                Look::Grid => export_grid::legend(
                    ui,
                    (TOOL_ID, "legend"),
                    LegendContent::States(&LEGEND),
                    |_| {},
                ),
            }
            area = ui.available_rect_before_wrap();
            if look == Look::Files {
                area = egui::Rect::from_x_y_ranges(pane, area.y_range());
            }
            let reading = tool.reads.rows_read();
            let checking = match &reading {
                RowsRead::Every => Checking::EveryRow,
                RowsRead::Only(keys) => Checking::Rows(keys),
            };
            let mut sources = export_grid::Sources {
                catalog: &tool.catalog,
                pictures: &mut |_| None,
                label_menu: &mut |_, _| false,
                fixes: &|_, _| None,
            };
            let rows = tool
                .outcome_rows
                .as_deref()
                .unwrap_or_else(|| tool.reads.rows());
            let painting = Painting {
                checking,
                running: tool.run.is_some(),
                colouring: Colouring::Status,
                unit: Unit::Disk,
            };
            let detail = &mut tool.detail;
            let shown = match look {
                Look::Files => {
                    let maps = Maps {
                        columns: &COLUMNS,
                        rows,
                        maps: tool.reads.maps(),
                        titles: ["Old export", "Upgraded export"],
                        options: &MAP_OPTIONS,
                    };
                    export_grid::show_maps(
                        &mut ui.new_child(egui::UiBuilder::new().max_rect(area)),
                        (TOOL_ID, "maps"),
                        &maps,
                        painting,
                        detail,
                        &mut sources,
                    )
                }
                Look::Grid => export_grid::show(
                    ui,
                    (TOOL_ID, "grid"),
                    &COLUMNS,
                    rows,
                    painting,
                    detail,
                    &mut sources,
                ),
            };
            if !tool.log_start_decided && !tool.reads.any_unread() {
                tool.log_start_decided = true;
                if shown.overflows {
                    tool.log_panel.collapse();
                    // The log was already drawn open this frame.
                    ui.ctx().request_repaint();
                }
            }
            if let Some(code) = shown.help {
                ctx.open_help(HelpTarget::message(&code));
            }
            if let Some(open) = shown.open {
                (tool.file_manager)(&open);
            }
            asked = shown.picked.map(Intent::Pick);
            if let Some(button) = shown.row_button {
                asked = match button.label {
                    BROWSE => Some(Intent::Browse),
                    MOVE_TO_EXPORTS => Some(Intent::MoveToExports(button.row)),
                    OPEN_EXISTING => Some(Intent::OpenExisting(button.row)),
                    label => unreachable!("no row has a button labelled {label}"),
                };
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
            margin.show(ui, |ui| {
                // The last line keeps a paragraph's space under it, as the first does above it.
                empty_state(ui, "No old exports found", &old_exports, 37, |ui| {
                    ui.label("Drop an old export here: a folder, a .zip or a .7z.");
                });
            });
        }
    }
    drop_outline(ui, area);
    asked
}

/// The menu of the Upgrade button's arrow: the two folders, and Copy report,
/// which puts every line of the log on the clipboard, `lines`, whatever the
/// log's filter hides. The `Intent` of the folder picked, when one was.
fn more_menu(ui: &mut egui::Ui, lines: &[LogLine]) -> Option<Intent> {
    let mut intent = None;
    if ui.button("Open old_exports folder").clicked() {
        intent = Some(Intent::OpenOldExports);
        ui.close();
    }
    if ui.button("Open exports folder").clicked() {
        intent = Some(Intent::OpenExports);
        ui.close();
    }
    menu_separator(ui);
    if ui.button("Copy report").clicked() {
        let report: Vec<String> = lines.iter().map(LogLine::text).collect();
        ui.ctx().copy_text(report.join("\n"));
        ui.close();
    }
    intent
}

/// The toolbar, a bottom panel above the log, right to left:
/// - the arrow of the Upgrade button, which opens its menu ([`more_menu`]),
///   disabled while a run goes;
/// - `Upgrade`, disabled with its reason as the tip while something holds it
///   back (`Tool::upgrade_off`); while a run goes it reads `Cancel`, enabled,
///   with no tip;
/// - `Switch to the Compiler`, enabled whenever no run goes, and drawn in the
///   accent once a run has written an export, until the next run starts;
/// - the strip (`strip::parts`).
fn toolbar(ui: &mut egui::Ui, ctx: &ToolContext, tool: &mut Tool, running: bool) -> Option<Intent> {
    egui::Panel::bottom((TOOL_ID, "toolbar"))
        .resizable(false)
        .frame(bar_frame(ui))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let arrow = split_arrow(ui, !running, "Open a folder, or copy the report");
                let picked = menu_above(&arrow, |ui| more_menu(ui, &tool.lines)).flatten();
                let off = if running { None } else { tool.upgrade_off() };
                // egui pairs a release with the id pressed, so Cancel and Upgrade are two ids.
                let upgrade = ui
                    .push_id(running, |ui| {
                        let label = if running { "Cancel" } else { "Upgrade" };
                        add_enabled(ui, off.is_none(), split_main(ui, label))
                    })
                    .inner;
                let upgrade = match off {
                    Some(tip) => upgrade.on_disabled_hover_text(tip),
                    None => upgrade,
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
                let clicked = if !upgrade.clicked() {
                    None
                } else if running {
                    Some(Intent::Cancel)
                } else {
                    Some(Intent::Upgrade)
                };
                clicked.or(picked)
            })
            .inner
        })
        .inner
}

pub(crate) mod loose_question;
pub(crate) mod strip;
#[cfg(test)]
mod tests;

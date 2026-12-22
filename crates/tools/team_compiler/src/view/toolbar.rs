//! The toolbar under the grid, the draft's `.tc-bar`: the strip, which follows a compile
//! while it runs and then sums up the grid after the compile's line, and the Compile button
//! at its right, the Launch PES and Upgrade DpFileList buttons beside it when they apply.

use std::time::Instant;

use export_grid::{Cell, CellState, Colouring, Row, Unit, cell_places, megabytes};
use studio_core::widgets::{
    StripCount, StripPart, add_enabled, counts, menu_above, menu_separator, resting_edge,
    show_strip,
};
use studio_core::{LogFilter, LogPanel, Severity, ToolContext};

use crate::cli::{self, Mode};
use crate::gui_run::RunLog;
use crate::messages::TOOL_ID;
use crate::view::picks::{Picks, picked_exports};
use crate::view::sort::export_size;
use crate::view::{GridDetail, Intent};

/// The room between the strip and the button (the draft's `.tc-bar` gap).
const GAP: f32 = 8.0;
/// The room between the split button's main part and its arrow (the draft's `.tc-split`
/// gap): the two meet as one control.
const SPLIT_GAP: f32 = 1.0;
/// The main part's smallest width (the draft's `.tc-split button:first-child`).
const MAIN_MIN_WIDTH: f32 = 150.0;
/// The disabled tooltip of the sideload menu entry and of the main part while its picked
/// sideload mode has no runtime on the selected PES version.
const SIDELOAD_UNSERVED_TIP: &str = "No runtime serves sideloaded files on PES 2015 and 2016";
/// The badge's tooltip while the selected version's game runs.
const BADGE_RUNNING: &str = "PES is running: the compile cannot replace the installed CPKs. Close the game, or the run writes to the output folder only";
/// The badge's tooltip while the game's `download/` needs administrator rights. Only Windows
/// has a permission prompt for the app to restart through.
const BADGE_ELEVATION: &str = if cfg!(windows) {
    "Writing to the game folder needs administrator rights. When you compile, Windows asks for them and the app restarts with them"
} else {
    "The game folder needs administrator rights to write to. Restart the app as administrator"
};

/// The grid summed up: its rows, how many of them a Compile skips, and how many of the others
/// have an error or a warning.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Summary {
    pub(crate) exports: usize,
    pub(crate) skipped: usize,
    pub(crate) with_errors: usize,
    pub(crate) with_warnings: usize,
}

/// Whether a compile skips `row`'s export whole. It does when the row is off (disabled, or
/// unticked in the compile column), and when the check dropped the export: the row then has no
/// cell past its label (its listing was not parsed, or it shows a message in place of the
/// cells), or one of its cells is blocked. A row with no check yet, not even a `.7z`'s shallow
/// one, has no cell either, and is not skipped unless it is off.
pub(super) fn skipped(row: &Row) -> bool {
    row.off
        || row.label.state != CellState::Unchecked
            && (cells(row).nth(1).is_none()
                || cells(row)
                    .skip(1)
                    .any(|cell| cell.state == CellState::Blocked))
}

/// `rows` summed up. A row that is [`skipped`] counts in no other way, since a Compile compiles
/// none of it. A row with no check yet counts among the exports alone. The others count by the
/// colour each cell shows, its worst finding's (the draft's cell status): a row is with errors
/// when its label or one of its cells shows an Error or a Fatal, and with warnings when one
/// shows a Warning, so a row can count in both. A cell holding both an Error and a Warning shows
/// the Error alone, and counts only there.
pub(crate) fn summary(rows: &[Row]) -> Summary {
    let having = |wanted: fn(Severity) -> bool| {
        rows.iter()
            .filter(|row| !skipped(row))
            .filter(|row| {
                cells(row).any(|cell| {
                    cell.messages
                        .iter()
                        .map(|message| message.severity)
                        .max()
                        .is_some_and(wanted)
                })
            })
            .count()
    };
    Summary {
        exports: rows.len(),
        skipped: rows.iter().filter(|row| skipped(row)).count(),
        with_errors: rows
            .iter()
            .filter(|row| !skipped(row))
            .filter(|row| worst(row).is_some_and(|severity| severity >= Severity::Error))
            .count(),
        with_warnings: having(|severity| severity == Severity::Warning),
    }
}

/// `row`'s label, then every cell of its lines.
fn cells(row: &Row) -> impl Iterator<Item = &Cell> {
    cell_places(row).map(|(_, cell)| cell)
}

/// `row`'s worst finding's severity: the highest among the messages of its label
/// and cells, `None` when they hold none.
pub(crate) fn worst(row: &Row) -> Option<Severity> {
    cells(row)
        .flat_map(|cell| cell.messages.iter().map(|message| message.severity))
        .max()
}

/// The strip's counts for `summary` (the draft's `summary`): the export count,
/// then the rows skipped, with errors and with warnings. A count of zero is
/// left out by [`counts`], so a grid with no rows gives no text.
pub(crate) fn strip(summary: &Summary) -> Vec<StripCount> {
    [
        (summary.exports, "export", "exports", None),
        (summary.skipped, "skipped", "skipped", None),
        (
            summary.with_errors,
            "with errors",
            "with errors",
            Some((LogFilter::Errors, "Show only the errors in the log")),
        ),
        (
            summary.with_warnings,
            "with warnings",
            "with warnings",
            Some((
                LogFilter::Warnings,
                "Show only the warnings and errors in the log",
            )),
        ),
    ]
    .into_iter()
    .map(|(count, one, many, link)| StripCount {
        count,
        one,
        many,
        link,
    })
    .collect()
}

/// What the exports of `rows` that are not off weigh together in `unit` (`2.5 GB on disk`), with
/// `at least` before it when one of them is not measured in it; `None` while none is. A blocked
/// export counts, since the check measured it too.
fn total_size(rows: &[Row], unit: Unit) -> Option<String> {
    let sizes: Vec<Option<u64>> = rows
        .iter()
        .filter(|row| !row.off)
        .map(|row| export_size(row, unit))
        .collect();
    let measured: Vec<u64> = sizes.iter().flatten().copied().collect();
    if measured.is_empty() {
        return None;
    }
    let at_least = if measured.len() < sizes.len() {
        "at least "
    } else {
        ""
    };
    let place = match unit {
        Unit::Disk => "on disk",
        Unit::Vram => "in VRAM",
    };
    let total = megabytes(measured.iter().sum());
    Some(format!("{at_least}{total} {place}"))
}

/// What the strip shows at `now` (the draft's `toolbar()`): while a compile runs, its live
/// line alone ([`RunLog::live_line`]); else, while the dropped export named `copying` is copied,
/// a line saying so; while the DpFileList upgrade runs, nothing; with no run in flight, the last
/// compile's line ([`RunLog::run_line`]), ` — `, then `rows` summed up ([`strip`]), either alone
/// when the other is missing. In the Sizes colouring the counts end with the exports'
/// `total_size`, in the unit `sized_in`, which is `None` in Status.
fn strip_parts(
    log: &RunLog,
    copying: Option<&str>,
    rows: &[Row],
    sized_in: Option<Unit>,
    now: Instant,
) -> Vec<StripPart> {
    if let Some(line) = log.live_line(now) {
        return vec![StripPart::plain(line)];
    }
    if let Some(name) = copying {
        return vec![StripPart::plain(format!("Copying {name}…"))];
    }
    if log.is_running() {
        return Vec::new();
    }
    let mut row_counts = counts(&strip(&summary(rows)));
    if let Some(total) = sized_in.and_then(|unit| total_size(rows, unit)) {
        row_counts.push(StripPart::plain(" · "));
        row_counts.push(StripPart::plain(total));
    }
    let Some(line) = log.run_line() else {
        return row_counts;
    };
    let mut parts = vec![StripPart::plain(line)];
    if !row_counts.is_empty() {
        parts.push(StripPart::plain(" — ".to_owned()));
        parts.extend(row_counts);
    }
    parts
}

/// Whether the Compile button's main part takes a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompileState {
    /// It does.
    Enabled,
    /// A compile is in flight: it reads Cancel and takes a click, with no tooltip.
    Cancel,
    /// The DpFileList upgrade is in flight: disabled, with no tooltip.
    Running,
    /// Disabled, the tooltip saying why.
    Off(&'static str),
}

/// The Compile button's main part in `mode`, from `log`, `served` (whether a sideloading
/// runtime exists for the selected PES version) and the grid's `rows`, whose boxes may all be
/// unticked: what the toolbar draws, what greys a row's Compile only this export, and what a
/// `--gui` launch's compile checks before it starts as a click would.
pub(crate) fn compile_state(log: &RunLog, mode: Mode, served: bool, rows: &[Row]) -> CompileState {
    if log.can_cancel() {
        return CompileState::Cancel;
    }
    if log.is_running() {
        return CompileState::Running;
    }
    // A Normal-mode run's preflight would stop it before anything is
    // compiled, so the outdated list is why the installing mode is off; the
    // loose-file modes install no CPK, and the two Warnings leave it enabled.
    // A sideload pick the version can no longer serve is off too, since its
    // click would only reach the preflight's refusal. With no box ticked, a compile has nothing
    // to take: it skips the rows that have no box, and one given no export would take them all.
    match mode {
        Mode::Normal if log.dpfl_outdated() => CompileState::Off(
            "The game's DpFileList.bin does not list this compile's CPK, so the game would \
             not load it. Upgrade DpFileList first",
        ),
        Mode::Sideload if !served => CompileState::Off(SIDELOAD_UNSERVED_TIP),
        Mode::Normal | Mode::Sideload | Mode::Test if none_ticked(rows) => {
            CompileState::Off("No export is ticked")
        }
        Mode::Normal | Mode::Sideload | Mode::Test => CompileState::Enabled,
    }
}

/// Whether `rows` show boxes in the compile column and none of them is ticked.
fn none_ticked(rows: &[Row]) -> bool {
    let holds = |tick| rows.iter().any(|row| row.tick == Some(tick));
    holds(false) && !holds(true)
}

/// The main part's and the menu's label for `mode` (the draft's `MODES`), which also names
/// the mode in the run strip's line once a compile has ended.
pub(crate) fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "Compile",
        Mode::Sideload => "Compile for sideloading",
        Mode::Test => "Test output",
    }
}

/// The Compile button's writability badge tooltip: what keeps a compile in `mode` from writing
/// to the game folder, `None` when nothing does. `running` (the selected version among the
/// probe's) counts in the installing mode alone: it replaces CPKs, which the running game
/// holds open. `elevation_needed` ([`GridDetail::elevation_needed`]) counts in the sideload
/// mode too. The test mode writes nothing there. The badge holds one reason, and `running`
/// wins: closing the game is the remedy at hand.
pub(super) fn badge(mode: Mode, running: bool, elevation_needed: bool) -> Option<&'static str> {
    match mode {
        Mode::Normal if running => Some(BADGE_RUNNING),
        Mode::Normal | Mode::Sideload => elevation_needed.then_some(BADGE_ELEVATION),
        Mode::Test => None,
    }
}

/// The arrow's menu (the draft's `modeMenu`): the three output modes, a pick writing
/// `mode` and so relabelling the main part for the session, then the compile column shown or
/// hidden in `picks`, Open output folder and Copy report. `served` is whether a sideloading
/// runtime exists for the selected PES version, worked out once in `show`. The `Intent` Open
/// output folder asked for, when it was picked.
fn mode_menu(
    ui: &mut egui::Ui,
    log: &RunLog,
    mode: &mut Mode,
    served: bool,
    picks: &mut Picks,
) -> Option<Intent> {
    if ui.button(mode_label(Mode::Normal)).clicked() {
        *mode = Mode::Normal;
        ui.close();
    }
    let sideload = add_enabled(ui, served, egui::Button::new(mode_label(Mode::Sideload)));
    let sideload = if served {
        sideload.on_hover_text("Unpacked into the game folder's livecpk")
    } else {
        sideload.on_disabled_hover_text(SIDELOAD_UNSERVED_TIP)
    };
    if sideload.clicked() {
        *mode = Mode::Sideload;
        ui.close();
    }
    if ui
        .button(mode_label(Mode::Test))
        .on_hover_text("The processed exports, unpacked in their own layout")
        .clicked()
    {
        *mode = Mode::Test;
        ui.close();
    }
    menu_separator(ui);
    let column = if picks.shown() {
        "Hide the compile column"
    } else {
        "Show the compile column"
    };
    if ui.button(column).clicked() {
        picks.toggle_column();
        ui.close();
    }
    let mut intent = None;
    if ui.button("Open output folder").clicked() {
        intent = Some(Intent::OpenOutputFolder);
        ui.close();
    }
    menu_separator(ui);
    if ui.button("Copy report").clicked() {
        ui.ctx().copy_text(log.report());
        ui.close();
    }
    intent
}

/// Draws the toolbar as a bottom panel of `ui`: the strip ([`strip_parts`]), the Compile
/// split button, and the Launch PES and Upgrade DpFileList buttons beside it when they
/// apply. The split button's main part runs a compile of `detail.mode` over the exports the
/// compile column picks ([`picked_exports`]). It reads Cancel while a compile runs, and is
/// disabled as [`compile_state`] says: while the DpFileList upgrade runs, in the installing
/// mode alone while `log`'s findings say the game's list is the cup's outdated one, in the
/// sideload mode while the selected PES version has no runtime to serve it, and while the
/// column shows boxes and none is ticked. Its arrow opens the mode menu,
/// disabled while a run is in flight. A `⚠` badge beside the button names what keeps the
/// compile from writing to the game folder as things stand ([`badge`]). While `detail.mode`
/// is the sideload one, the Launch PES button starts the selected version's game; it is
/// disabled while the selected version is among `detail.running_versions`, the versions the
/// running-PES probe last reported. A click on a count shows only its lines in `panel`.
/// The `Intent` a click asked for, when one was made this frame.
pub(crate) fn show(
    ui: &mut egui::Ui,
    ctx: &ToolContext,
    panel: &mut LogPanel,
    rows: &[Row],
    log: &RunLog,
    detail: &mut GridDetail,
) -> Option<Intent> {
    let running = log.is_running();
    let served = cli::sideload_served(ctx.common().pes_version);
    let frame = egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::bottom((TOOL_ID, "toolbar"))
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mode = &mut detail.mode;
                let mut intent = None;
                // The draft's `.tc-split`: the arrow at the row's right edge, the main
                // part meeting it at its left, their shared corners square. The gap
                // between them is the arrow's own advance, so SPLIT_GAP is set first.
                let radius = ui.visuals().widgets.inactive.corner_radius;
                ui.spacing_mut().item_spacing.x = SPLIT_GAP;
                let arrow = add_enabled(
                    ui,
                    !running,
                    egui::Button::new("\u{23f7}").corner_radius(egui::CornerRadius {
                        nw: 0,
                        sw: 0,
                        ..radius
                    }),
                )
                .on_hover_text("Compile options");
                ui.spacing_mut().item_spacing.x = GAP;
                let state = compile_state(log, *mode, served, rows);
                let label = match state {
                    CompileState::Cancel => "Cancel",
                    CompileState::Enabled | CompileState::Running | CompileState::Off(_) => {
                        mode_label(*mode)
                    }
                };
                // egui pairs a release with the id pressed, so Cancel and Compile are two ids.
                let compile = ui
                    .push_id(matches!(state, CompileState::Cancel), |ui| {
                        add_enabled(
                            ui,
                            matches!(state, CompileState::Enabled | CompileState::Cancel),
                            egui::Button::new(label)
                                .min_size(egui::vec2(MAIN_MIN_WIDTH, 0.0))
                                .corner_radius(egui::CornerRadius {
                                    ne: 0,
                                    se: 0,
                                    ..radius
                                }),
                        )
                    })
                    .inner;
                let compile = match state {
                    CompileState::Off(tip) => compile.on_disabled_hover_text(tip),
                    CompileState::Enabled | CompileState::Cancel | CompileState::Running => compile,
                };
                if compile.clicked() {
                    intent = Some(match state {
                        CompileState::Cancel => Intent::Cancel,
                        CompileState::Enabled | CompileState::Running | CompileState::Off(_) => {
                            Intent::Compile(*mode, picked_exports(rows))
                        }
                    });
                }
                if let Some(tip) = badge(
                    *mode,
                    detail.running_versions.contains(&ctx.common().pes_version),
                    detail.elevation_needed,
                ) {
                    ui.colored_label(ui.visuals().warn_fg_color, "⚠")
                        .on_hover_text(tip);
                }
                let picks = &mut detail.picks;
                if let Some(asked) =
                    menu_above(&arrow, |ui| mode_menu(ui, log, mode, served, picks)).flatten()
                {
                    intent = Some(asked);
                }
                // Left of Compile in the right-to-left row, beside the button it
                // unblocks; gone while a run is in flight. Filled in the selection blue
                // with its edge, as a held control is, so it reads as the run's remedy
                // and not as one more button.
                if !running && log.dpfl_found() {
                    let upgrade = ui
                        .add(egui::Button::new("Upgrade DpFileList").selected(true))
                        .on_hover_text(
                            "Replace the game's DpFileList.bin with the cup's official list",
                        );
                    resting_edge(
                        ui,
                        &upgrade,
                        studio_core::theme::edge_color(
                            ui.visuals(),
                            ui.visuals().selection.bg_fill,
                        ),
                    );
                    if upgrade.clicked() {
                        intent = Some(Intent::UpgradeDpfl);
                    }
                }
                // Left of the upgrade button and right of the strip: the sideload
                // mode's way into the game it writes for, shown in every run state
                // and on every version, disabled while the selected one runs.
                if *mode == Mode::Sideload {
                    let version = ctx.common().pes_version;
                    let runs = detail.running_versions.contains(&version);
                    let launch = add_enabled(ui, !runs, egui::Button::new("Launch PES"));
                    let launch = if runs {
                        launch.on_disabled_hover_text(format!(
                            "PES {} is already running",
                            version.year()
                        ))
                    } else {
                        launch.on_hover_text(
                            "Starts the selected version's game from its install folder",
                        )
                    };
                    if launch.clicked() {
                        intent = Some(Intent::LaunchPes);
                    }
                }
                let sized_in = match detail.colouring {
                    Colouring::Status => None,
                    Colouring::Sizes => Some(detail.unit),
                };
                let copying = detail.exports_drop.copying();
                let parts = strip_parts(log, copying, rows, sized_in, Instant::now());
                show_strip(ui, &parts, panel);
                intent
            })
            .inner
        })
        .inner
}

//! The Export upgrader's window, render-only: it reads the tool's state — the
//! `old_exports` listing, the Save field, the run's log — and reports the
//! clicks that ask for work (Upgrade). `gui_run` holds the listing and save
//! discovery the window reads and the `upgrade --all` run a click starts.

use std::io;
use std::time::Duration;

use studio_core::widgets::{add_enabled, dashed_rect, resting_edge, text_box};
use studio_core::{HelpTarget, ToolContext};

use crate::Tool;
use crate::gui_run::{exports_folder, old_exports};
use crate::messages::TOOL_ID;

/// A click's ask of the tool, reported for it to act on: the view is
/// render-only, so a click never starts a run itself.
pub(crate) enum Intent {
    /// Upgrade: the run of `upgrade --all` over `old_exports` starts.
    Upgrade,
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
/// in a frame as wide as the list, its edge dashed, 8 points past the item
/// spacing under the arguments row (egui adds `item_spacing.y` before
/// `add_space`). The lines are spaced as the draft's paragraphs: 24 points of
/// padding and the body size's 12.5 points above and below them, 12.5 between
/// them.
fn empty_state(ui: &mut egui::Ui, old_exports: &std::path::Path) {
    ui.add_space(8.0);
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
                );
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
                upgrade.clicked().then_some(Intent::Upgrade)
            })
            .inner
        })
        .inner
}

#[cfg(test)]
mod tests;

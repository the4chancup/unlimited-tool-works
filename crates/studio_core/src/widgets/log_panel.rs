//! The log panel, the draft `docs/prototypes/index.html`'s `logPanel`: a `BottomDock`
//! titled `Log` holding a run's newest `LOG_CAP` lines. They are colored by severity,
//! filterable, and stuck to the bottom until the member scrolls up; a long line wraps
//! under the text after its head (`Severity - <source> - `, or `Severity - ` for a line
//! about no export or not a finding), and each finding's message code links to its row
//! in the help. A line may end in a link that opens a file in another tool. The panel
//! reports the line under the
//! pointer and the line clicked, and the tool decides what they stand for (the
//! Compiler's lines stand for the grid's cells). The tool may also give a line a
//! right-click menu of its own.

use std::cell::Cell;
use std::path::PathBuf;

use super::BottomDock;
use crate::events::{EventLines, Message, MessageCode, PipelineEvent, Severity, message_body};

/// The most lines the body draws (the draft's `LOG_CAP`): egui's text rendering is
/// not made for thousands of widgets, so only the newest show; full logs are the
/// tool's own files on disk.
const LOG_CAP: usize = 300;

/// The jump button's margin from the body's bottom-right corner, in points.
const JUMP_MARGIN: f32 = 10.0;

/// One line of the log: a head (`head`) and the body after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// Color and filter bucket.
    pub severity: Severity,
    /// The finding's code, when the line carries one: drawn as the help link.
    pub code: Option<MessageCode>,
    /// `Severity - <source> - `, or `Severity - ` for a line about no export: the part
    /// a wrapped line's later rows start after.
    pub head: String,
    /// The rest: a finding's `message_body`, its code first; any other line's text.
    pub body: String,
    /// The link drawn after the body, `None` on most lines. It is no part of [`LogLine::text`].
    pub link: Option<LogLink>,
}

/// A link at the end of a log line whose remedy is one click away: it opens a file in
/// another tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLink {
    /// The link's text.
    pub label: &'static str,
    /// Its tooltip.
    pub tip: &'static str,
    /// The id of the tool that opens the file.
    pub tool: &'static str,
    /// The file the link opens in `tool`.
    pub file: PathBuf,
}

impl LogLine {
    /// The line `event` shows in the log, or `None` for events the log does not
    /// show. `lines` is the run's formatter: events it does not show (an
    /// `ExportStarted`) still update it. A `Message` is a [`LogLine::finding`]
    /// whose source is `source` applied to its export's name, or `export <id>` when
    /// no event named the export; a message about no export has no source. An
    /// `ExportRefused` is an `Error` line: `Error - `, `source` applied to the
    /// export's name, ` - `, then the reason. An `Output` of empty text (a run's
    /// separator) shows no line; any other shown event is a plain `Info` line of
    /// the formatter's text.
    pub fn from_event(
        lines: &mut EventLines,
        event: &PipelineEvent,
        source: &dyn Fn(&str) -> String,
    ) -> Option<LogLine> {
        let text = lines.line(event)?;
        match event {
            PipelineEvent::Message(message) => {
                let source =
                    message
                        .scope
                        .export_id()
                        .map(|export_id| match lines.export_name(export_id) {
                            Some(name) => source(name),
                            None => format!("export {}", export_id.0),
                        });
                Some(LogLine::finding(source.as_deref(), message))
            }
            PipelineEvent::ExportRefused { name, reason } => Some(LogLine {
                severity: Severity::Error,
                code: None,
                head: format!("{} - {} - ", Severity::Error.name(), source(name)),
                body: reason.clone(),
                link: None,
            }),
            PipelineEvent::Output(text) if text.is_empty() => None,
            _ => Some(LogLine::plain(Severity::Info, text)),
        }
    }

    /// A finding's line: `Severity - <source> - `, or `Severity - ` with no source, then the
    /// text `message_body` gives for `message`.
    pub fn finding(source: Option<&str>, message: &Message) -> LogLine {
        let severity = message.severity.name();
        let head = match source {
            Some(source) => format!("{severity} - {source} - "),
            None => format!("{severity} - "),
        };
        LogLine {
            severity: message.severity,
            code: Some(message.code.clone()),
            head,
            body: message_body(message),
            link: None,
        }
    }

    /// A line that is not a finding (the run's exit line): `Severity - ` and `text`.
    pub fn plain(severity: Severity, text: impl Into<String>) -> LogLine {
        LogLine {
            severity,
            code: None,
            head: format!("{} - ", severity.name()),
            body: text.into(),
            link: None,
        }
    }

    /// The line's text, head then body, without the link that may end it: what a copy of the
    /// log holds.
    pub fn text(&self) -> String {
        format!("{}{}", self.head, self.body)
    }
}

/// Which severities the log's body shows, as its header's filter chips pick them (the
/// draft's `LOG_FILTERS`). A filter hides lines; it never drops them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    /// Every line.
    All,
    /// Warning, error and fatal.
    Warnings,
    /// Error and fatal.
    Errors,
}

impl LogFilter {
    /// `(filter, chip label)` in header order.
    const CHIPS: [(LogFilter, &'static str); 3] = [
        (LogFilter::All, "All"),
        (LogFilter::Warnings, "Warnings"),
        (LogFilter::Errors, "Errors"),
    ];

    /// Whether a line of `severity` is drawn under this filter.
    fn shows(self, severity: Severity) -> bool {
        match self {
            LogFilter::All => true,
            LogFilter::Warnings => severity >= Severity::Warning,
            LogFilter::Errors => severity >= Severity::Error,
        }
    }
}

/// The body's auto-scroll state (the draft's `logStick`/`logNew`): whether the view
/// follows its newest line, the line count when it left the bottom (the `↓ N new`
/// button counts the lines past it that the filter shows), the count last seen (a
/// shorter one is a new run's cleared log), and the pending snap the jump button
/// asked for: `stick_to_bottom` only holds a bottom the view never left, it cannot
/// pull back to one.
struct Follow {
    stick: bool,
    left_at: usize,
    seen: usize,
    snap: bool,
}

/// What the member did on the log this frame. A line is named by its index in the
/// `lines` slice `LogPanel::show` was given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogResponse {
    /// The message code whose help link was clicked.
    pub help: Option<MessageCode>,
    /// The link at a line's end that was clicked.
    pub link: Option<LogLink>,
    /// The line under the pointer.
    pub hovered: Option<usize>,
    /// The line clicked anywhere but on its links.
    pub clicked: Option<usize>,
}

/// The docked log: the `BottomDock` frame plus the view's own state — the severity
/// filter and the follow state. The lines live with the tool.
pub struct LogPanel {
    dock: BottomDock,
    /// The body scroll area's salt, derived from the dock's, so two tools' panels keep
    /// their scroll and dock heights apart: the Export upgrader has a log of its own.
    salt: egui::Id,
    filter: LogFilter,
    follow: Follow,
}

impl LogPanel {
    /// A panel titled `Log` whose egui state (the dock height, the scroll offset)
    /// is keyed under `id_salt`: pass the tool's own id, or a salt of its own. Its
    /// body opens 180 points high (the drafts' `logHeight`).
    pub fn new(id_salt: impl egui::AsIdSalt) -> LogPanel {
        let id = egui::Id::unique(id_salt);
        LogPanel {
            dock: BottomDock::new(id, "Log", "the log", 180.0),
            salt: id.with("body"),
            filter: LogFilter::All,
            follow: Follow {
                stick: true,
                left_at: 0,
                seen: 0,
                snap: false,
            },
        }
    }

    /// Draws the panel over `lines` (oldest first) and returns what the member did on
    /// them this frame. No line has a menu.
    pub fn show(&mut self, ui: &mut egui::Ui, lines: &[LogLine]) -> LogResponse {
        self.show_with_menu(ui, lines, &mut |_, _| {})
    }

    /// [`LogPanel::show`], with `menu` called once for each line drawn: its index in
    /// `lines`, and the whole line's response, its links included. A tool gives a
    /// line a right-click menu by handing that response to
    /// [`context_menu`](crate::widgets::context_menu); a line it gives none opens
    /// nothing.
    pub fn show_with_menu(
        &mut self,
        ui: &mut egui::Ui,
        lines: &[LogLine],
        menu: &mut dyn FnMut(usize, &egui::Response),
    ) -> LogResponse {
        // A shorter `lines` than last frame is a new run's cleared log: the jump
        // counter starts over.
        if lines.len() < self.follow.seen {
            self.follow.left_at = lines.len();
        }
        self.follow.seen = lines.len();
        // The header's chips and the body both read the filter this frame, but the
        // chips set it: it crosses through a cell so the count and the body see the
        // click's result in the same frame.
        let filter = Cell::new(self.filter);
        let mut response = LogResponse::default();
        // A collapsed log shows no lines, so it has nothing to filter: no chips.
        let open = self.dock.is_expanded();
        self.dock.show(
            ui,
            |ui| {
                // A chip is a row, not a control (`row`): a picked one
                // fills in the selection blue, whose edge `row` paints at
                // rest.
                if open {
                    for (choice, label) in LogFilter::CHIPS {
                        let picked = filter.get() == choice;
                        if super::row(ui, picked, egui::Button::selectable(picked, label)).clicked()
                        {
                            filter.set(choice);
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(count_text(filter.get(), lines));
                });
            },
            |ui| {
                body(
                    &mut self.follow,
                    self.salt,
                    ui,
                    lines,
                    filter.get(),
                    menu,
                    &mut response,
                )
            },
        );
        self.filter = filter.get();
        response
    }

    /// Picks `filter`'s chip and opens the log if it is collapsed: what a click on a
    /// count elsewhere in the tool's view asks of the log (`2 with errors`).
    pub fn show_only(&mut self, filter: LogFilter) {
        self.filter = filter;
        self.dock.set_expanded(true);
    }

    /// Collapses the log to its header row, as its chevron does.
    pub fn collapse(&mut self) {
        self.dock.set_expanded(false);
    }

    /// Whether the log's body is shown: `false` while it is collapsed to its header row.
    pub fn is_expanded(&self) -> bool {
        self.dock.is_expanded()
    }
}

/// The body: the capped tail of the filtered lines in a vertical scroll area, a long
/// line wrapping inside its width, and the jump button over its bottom-right while new
/// lines wait unseen.
fn body(
    follow: &mut Follow,
    salt: egui::Id,
    ui: &mut egui::Ui,
    lines: &[LogLine],
    filter: LogFilter,
    menu: &mut dyn FnMut(usize, &egui::Response),
    response: &mut LogResponse,
) {
    // A paused view draws only the lines present when the pause began
    // (`lines[..follow.left_at]`): later arrivals raise the `↓ N new` count
    // without moving the text under a member reading scrolled-up lines.
    let pool = if follow.stick {
        lines
    } else {
        &lines[..follow.left_at]
    };
    let shown = pool
        .iter()
        .filter(|line| filter.shows(line.severity))
        .count();
    let skip = shown.saturating_sub(LOG_CAP);
    let output = well_frame(ui.visuals())
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(salt)
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                // The jump button's scroll lands at once; the member's wheel input
                // keeps egui's own smoothing, which is a different path.
                .animated(false)
                .show(ui, |ui| {
                    // The lines stand one text row apart, as the draft's `.log-body` does.
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, line) in pool
                        .iter()
                        .enumerate()
                        .filter(|(_, line)| filter.shows(line.severity))
                        .skip(skip)
                    {
                        let drawn = show_line(ui, index, line);
                        menu(index, &drawn.whole);
                        if drawn.hovered {
                            response.hovered = Some(index);
                        }
                        if drawn.clicked {
                            response.clicked = Some(index);
                        }
                        if drawn.help.is_some() {
                            response.help = drawn.help;
                        }
                        if drawn.link_clicked {
                            response.link = line.link.clone();
                        }
                    }
                    if follow.snap {
                        ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                    }
                })
        })
        .inner;
    follow.snap = false;
    // egui's own criterion for `scroll_stuck_to_end` (scroll_area.rs): the offset
    // at exactly the clamped end, or content fitting the view. A wheel back down
    // that stops a fraction short leaves the bottom too — the button must show.
    let max_offset = output.content_size.y - output.inner_rect.height();
    let at_bottom = output.state.clamped_offset().y == max_offset || max_offset < 0.0;
    if follow.stick && !at_bottom {
        follow.left_at = lines.len();
    }
    follow.stick = at_bottom;
    let new = lines[follow.left_at..]
        .iter()
        .filter(|line| filter.shows(line.severity))
        .count();
    if !follow.stick && new > 0 {
        // A bottom-up, right-aligned child over the body's bottom-right sizes and
        // places the button itself.
        let button = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(output.inner_rect.shrink(JUMP_MARGIN))
                    .layout(egui::Layout::bottom_up(egui::Align::Max)),
                |ui| ui.button(format!("↓ {new} new")),
            )
            .inner;
        if button.on_hover_text("Jump to the newest line").clicked() {
            follow.stick = true;
            follow.left_at = lines.len();
            follow.snap = true;
        }
    }
}

/// The log panel's well, the drafts' `.log-body` and `.live-body`: the extreme fill
/// and the window stroke, 6 points of margin beside the rows and 2 above and below.
/// A dock's body draws its rows inside it.
pub fn well_frame(visuals: &egui::Visuals) -> egui::Frame {
    egui::Frame::new()
        .fill(visuals.extreme_bg_color)
        .stroke(visuals.window_stroke())
        .inner_margin(egui::Margin::symmetric(6, 2))
}

/// The header's count line (the draft's `log-count`): `last 300 of N lines` when the
/// shown lines overflow the cap, `N of M lines` when a filter hides some, `N lines`
/// when everything shows.
fn count_text(filter: LogFilter, lines: &[LogLine]) -> String {
    let shown = lines
        .iter()
        .filter(|line| filter.shows(line.severity))
        .count();
    let total = lines.len();
    let noun = if total == 1 { "line" } else { "lines" };
    if shown > LOG_CAP {
        format!("last {LOG_CAP} of {shown} lines")
    } else if shown < total {
        format!("{shown} of {total} {noun}")
    } else {
        format!("{total} {noun}")
    }
}

/// A line's color (the draft's `warn`/`err` classes): warning amber, error and
/// fatal red, info the normal text color.
fn line_color(severity: Severity, visuals: &egui::Visuals) -> Option<egui::Color32> {
    match severity {
        Severity::Info => None,
        Severity::Warning => Some(visuals.warn_fg_color),
        Severity::Error | Severity::Fatal => Some(visuals.error_fg_color),
    }
}

/// What the pointer did on one drawn line.
struct LineResponse {
    /// The response a line's menu opens on: the whole line's, its links included.
    whole: egui::Response,
    hovered: bool,
    /// Clicked anywhere but on a link.
    clicked: bool,
    /// The code whose help link was clicked.
    help: Option<MessageCode>,
    /// Whether the link at the line's end was clicked.
    link_clicked: bool,
}

/// One line of the body: monospace, severity-colored, at least as wide as the body,
/// sensing the pointer and clicks as a whole, for the tool to act on. The head is drawn
/// first. The body wraps beside it, so its later rows start under the body's first
/// character, never under the head. A body starting with the line's code draws the
/// code as a link to its catalog row in the help (ST-HELP-03). The line's own link, when
/// it has one, stands a space after the body. A click on either link is not the line's
/// click. `index` is the line's place in the log, which keeps its identity from frame to
/// frame.
fn show_line(ui: &mut egui::Ui, index: usize, line: &LogLine) -> LineResponse {
    let color = line_color(line.severity, ui.visuals());
    let rich = |text: &str| {
        let text = egui::RichText::new(text).monospace();
        match color {
            Some(color) => text.color(color),
            None => text,
        }
    };
    let mut help = None;
    let mut code_link = None;
    let mut end_link = None;
    // A `Ui` built with a sense senses below the widgets drawn in it, so a link takes
    // its own clicks.
    let row = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(index)
            .sense(egui::Sense::click())
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
        |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 0.0;
            let head = ui.label(rich(&line.head));
            // A wrapping layout starts its rows at the interact height, taller than a
            // text row: the body would stand lower than the head, the lines further apart.
            ui.spacing_mut().interact_size.y = 0.0;
            // A wrapping layout's label starts its first row after the widgets before
            // it and its later rows at the layout's left: here, the body's left.
            let body = ui.horizontal_wrapped(|ui| {
                let mut rest = line.body.as_str();
                if let Some(code) = &line.code
                    && let Some(after_code) = rest.strip_prefix(code.code.as_ref())
                {
                    let link = ui
                        .link(egui::RichText::new(code.code.as_ref()).monospace())
                        .on_hover_text("Open the help at this message");
                    if link.clicked() {
                        help = Some(code.clone());
                    }
                    code_link = Some(link);
                    rest = after_code;
                }
                let Some(link) = &line.link else {
                    return ui.label(rich(rest));
                };
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                ui.spacing_mut().item_spacing.x =
                    ui.fonts_mut(|fonts| fonts.glyph_width(&font, ' '));
                let text = ui.label(rich(rest));
                // Whole on the next row when the rest of this one is too short for it.
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                end_link = Some(
                    ui.link(egui::RichText::new(link.label).monospace())
                        .on_hover_text(link.tip),
                );
                text
            });
            head | body.inner
        },
    );
    // The text's labels are selectable, so they take the clicks and the hover on the
    // text from the row beneath them.
    let text = row.response | row.inner;
    // A click on a link is the link's, never the line's, while a right-click on it
    // reaches the response the line's menu is handed, as one anywhere else on the line
    // does.
    let clicked = text.clicked();
    let link_clicked = end_link.as_ref().is_some_and(egui::Response::clicked);
    let whole = [code_link, end_link]
        .into_iter()
        .flatten()
        .fold(text, |whole, link| whole | link);
    LineResponse {
        hovered: whole.hovered(),
        clicked,
        help,
        link_clicked,
        whole,
    }
}

#[cfg(test)]
mod tests;

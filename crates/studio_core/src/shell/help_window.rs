//! The help window, the draft `docs/prototypes/index.html`'s `drawHelp`: a non-modal,
//! resizable `egui::Window` the sidebar's `?`, F1, the About
//! popup's Help link and a notice's `ActionEffect::OpenHelp` open. It reads the chapters
//! `help::chapters` assembles (the core chapters first, then one per registered tool),
//! draws the current topic's Markdown with `egui_commonmark`, generates each chapter's
//! Messages topic from its catalog rows, and searches every paragraph and row from the
//! box above the tree.

use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::help::{HelpSection, HelpTarget, MESSAGES_SLUG};
use crate::widgets::{TEXT_ROW_SPACING, text_box};

use super::sidebar::HELP_LABEL;

/// The space between two of a topic's paragraphs, the drafts' `.help-topic p` margin. Each
/// paragraph is its own viewer, so search can highlight one, and only egui's item spacing
/// would stand between them: a paragraph break would read as a line break.
const PARAGRAPH_SPACING: f32 = 8.0;

/// The widest a topic's paragraph, list or code block is drawn, the drafts' reading width:
/// about 110 characters at the body size: on a line much longer than this the eye loses the
/// next line's start. A `|` table is not held to it: the table keeps its columns' natural
/// widths when they fit the pane and shares the pane in proportion to them when they do not.
const READING_WIDTH: f32 = 720.0;

/// The window's first outer size, title bar and frame included, before the cap at 90% of
/// Studio's window. 1000 points hold the 220-point chapter tree and a `READING_WIDTH` text
/// column, or a topic table up to the pane's width, with a scroll bar beside it; a wider
/// window would only add empty room right of the text.
const FIRST_SIZE: egui::Vec2 = egui::vec2(1000.0, 600.0);

/// The window's state across frames: the chapters it was built over, whether it is open,
/// where it is (chapter index; the topic index in the list the tree shows — the written
/// topics, then `Messages` when the chapter has catalog rows), the paragraph or catalog
/// code a jump highlighted, the search text, and the Markdown cache the in-doc link
/// hooks live on.
pub(super) struct HelpWindow {
    chapters: Vec<(&'static str, HelpSection)>,
    open: bool,
    chapter: usize,
    topic: usize,
    /// The paragraph index a jump highlighted; cleared by the next plain navigation.
    highlight_para: Option<usize>,
    /// The catalog code a jump highlighted, same lifetime.
    highlight_code: Option<String>,
    /// The query a result's click kept for `draw_topic`, trimmed and lowercased
    /// as the search reads it: a hit paragraph taller than the pane opens
    /// scrolled near the match. `open` and `jump` clear it with the highlight.
    highlight_needle: Option<String>,
    search: String,
    /// What the search found for `results_for`. Kept, because searching every topic,
    /// the changelog included, is no work for each frame.
    results: Vec<SearchResult>,
    /// The text `results` answer, trimmed; empty while the box holds none.
    results_for: String,
    /// The chapter whose tree header the next drawn frame opens (the settings menu's
    /// `pending` pattern).
    pending_open: Option<usize>,
    /// A jump scrolls the topic pane once: to the highlight, or to the top without one.
    scroll_pending: bool,
    cache: CommonMarkCache,
}

impl HelpWindow {
    /// The window over `chapters`, closed. Every in-doc link target (`<chapter-id>#<slug>`,
    /// `messages` included) is registered as a link hook on the cache once, so a rendered
    /// `[text](id#slug)` reports its click instead of opening a URL.
    pub(super) fn new(chapters: Vec<(&'static str, HelpSection)>) -> HelpWindow {
        let mut cache = CommonMarkCache::default();
        for (id, section) in &chapters {
            for topic in &section.topics {
                cache.add_link_hook(format!("{id}#{}", topic.slug));
            }
            if !section.messages.is_empty() {
                cache.add_link_hook(format!("{id}#messages"));
            }
        }
        HelpWindow {
            chapters,
            open: false,
            chapter: 0,
            topic: 0,
            highlight_para: None,
            highlight_code: None,
            highlight_needle: None,
            search: String::new(),
            results: Vec::new(),
            results_for: String::new(),
            pending_open: None,
            scroll_pending: false,
            cache,
        }
    }

    /// Opens (or retargets) the window at `target` (the draft's `openHelp`): the chapter
    /// `target.tool` names, else the active tool's, else the first; the topic
    /// `target.topic` names (`messages` for the generated Messages topic), else the
    /// chapter's first; `target.anchor` the catalog code to highlight. The search box
    /// is cleared and the chapter's tree header opens on the next drawn frame.
    pub(super) fn open(&mut self, target: &HelpTarget, active_tool_id: &str) {
        let chapter = self
            .chapters
            .iter()
            .position(|(id, _)| *id == target.tool)
            .or_else(|| {
                self.chapters
                    .iter()
                    .position(|(id, _)| *id == active_tool_id)
            })
            .unwrap_or(0);
        let topic = match &target.topic {
            Some(slug) => self.topic_index(chapter, slug).unwrap_or(0),
            None => 0,
        };
        self.open = true;
        self.chapter = chapter;
        self.topic = topic;
        self.highlight_para = None;
        self.highlight_code = target.anchor.clone();
        self.highlight_needle = None;
        self.search.clear();
        self.pending_open = Some(chapter);
        self.scroll_pending = true;
    }

    /// The extended topic index `slug` names within `chapter` — `messages` counts only
    /// when the chapter has catalog rows. `None` names no topic of the chapter.
    fn topic_index(&self, chapter: usize, slug: &str) -> Option<usize> {
        let (_, section) = &self.chapters[chapter];
        if slug == MESSAGES_SLUG {
            return (!section.messages.is_empty()).then_some(section.topics.len());
        }
        section.topics.iter().position(|topic| topic.slug == slug)
    }

    /// Shows `chapter`'s topic `topic` (its extended index), dropping any highlight and
    /// the search box's text — a tree click while the results are up would otherwise
    /// change the topic invisibly, the results staying on the right — and scrolling the
    /// pane to its top on the next frame.
    fn jump(&mut self, chapter: usize, topic: usize) {
        self.chapter = chapter;
        self.topic = topic;
        self.highlight_para = None;
        self.highlight_code = None;
        self.highlight_needle = None;
        self.search.clear();
        self.pending_open = Some(chapter);
        self.scroll_pending = true;
    }

    /// A clicked in-doc link's jump (the draft's `helpLink`): `<chapter-id>#<slug>`
    /// resolves like `open`, without the fallbacks — every registered hook is a valid
    /// target.
    fn jump_to_link(&mut self, destination: &str) {
        let Some((id, slug)) = destination.split_once('#') else {
            return;
        };
        let Some(chapter) = self.chapters.iter().position(|(cid, _)| *cid == id) else {
            return;
        };
        let Some(topic) = self.topic_index(chapter, slug) else {
            return;
        };
        self.jump(chapter, topic);
    }

    /// Draws the window while open; the × closes it. egui keeps the rectangle by the
    /// window's id across a close and a reopen, for the session only. Keeping it across
    /// restarts would mean a settings save after every drag or resize of a window members
    /// open now and then.
    pub(super) fn show(&mut self, egui_ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        // `default_rect` counts the whole window — `default_size` is the *outer*
        // size, egui subtracts the frame's margins and the title bar inside
        // `Window::show` — so the first rect is `FIRST_SIZE`, or 90% of Studio's
        // on a side where that is smaller, centered in it. A moved or resized
        // rect is kept by the window's id afterwards.
        let screen = egui_ctx.content_rect();
        let size = FIRST_SIZE.min((screen.size() * 0.9).round());
        let id = egui::Id::unique("help-window");
        // egui raises a pressed layer over the others of its `Order`, so a click on the
        // pinned detail window would lift it over Help; while Help is open its layer is
        // moved to the top of `Order::Middle` on every frame, not only on `open`.
        egui_ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id));
        // `open` was called since the last frame, perhaps with the window open already.
        if self.pending_open.is_some() {
            crate::widgets::take_window_keys(egui_ctx);
        }
        let window = egui::Window::new(crate::theme::window_title_text(HELP_LABEL))
            .id(id)
            .default_rect(egui::Rect::from_center_size(screen.center(), size))
            .collapsible(false)
            .resizable(true)
            // The draft's `.help-win` is 420 x 200; `min_width`/`min_height`
            // count the outer box, frame margins and title bar included.
            .min_width(420.0)
            .min_height(200.0)
            .open(&mut open);
        crate::widgets::show_window(egui_ctx, window, |ui| self.contents(ui));
        self.open = open;
    }

    /// The window's body (the draft's `drawHelp`): the search box above, then the
    /// chapter tree in a left column and the right pane — the current topic, or the
    /// search results while the box holds non-blank text. Each of the two has a scroll
    /// place of its own: the results of a new text start at their top, and the topic
    /// stands where it was once the box is emptied. The columns are `Panel`s, as the
    /// shell's own layout is: a `ui.horizontal` row would cap the scroll areas at one
    /// widget height and clip their interact rects out of the hit test.
    fn contents(&mut self, ui: &mut egui::Ui) {
        ui.add(text_box(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search the help")
                .desired_width(f32::INFINITY),
        ));
        ui.separator();
        egui::Panel::left("help-tree")
            .resizable(false)
            .exact_size(220.0)
            .show(ui, |ui| {
                // The default auto-shrink would size each pane to its first frame's
                // content and clip every interact below or right of it.
                egui::ScrollArea::vertical()
                    .id_salt("help-tree")
                    .auto_shrink(false)
                    .show(ui, |ui| self.draw_tree(ui));
            });
        egui::CentralPanel::default().show(ui, |ui| {
            let query = self.search.trim();
            let searching = !query.is_empty();
            let new_search = self.results_for != query;
            if new_search {
                self.results_for = query.to_owned();
                if searching {
                    self.results = search(&self.chapters, query);
                }
            }
            // A jump with no highlight scrolls the topic to its top (the draft's
            // `helpScroll.topic = 0`); while the results are up the flag stays for
            // the topic pane's return.
            let (id_salt, to_top) = if searching {
                ("help-results", new_search)
            } else {
                ("help-topic", self.scroll_pending)
            };
            let mut area = egui::ScrollArea::vertical()
                .id_salt(id_salt)
                .auto_shrink(false);
            if to_top {
                area = area.scroll_offset(egui::Vec2::ZERO);
            }
            area.show(ui, |ui| {
                if searching {
                    self.draw_results(ui);
                } else {
                    self.draw_topic(ui);
                }
            });
        });
    }

    /// The tree (the draft's `collapsing` loop): one `CollapsingHeader` per chapter in
    /// `chapters` order, salted by the chapter's id; under it one selectable label per
    /// topic and `Messages` last when the chapter has catalog rows. The chapter a jump
    /// targets opens on the frame after the jump (the settings menu's `pending`
    /// pattern); the current topic's label is drawn selected.
    fn draw_tree(&mut self, ui: &mut egui::Ui) {
        let pending = self.pending_open.take();
        let mut clicked = None;
        for (chapter, (id, section)) in self.chapters.iter().enumerate() {
            let mut header =
                crate::widgets::collapsing_header(section.title).id_salt(("help-chapter", *id));
            if pending == Some(chapter) {
                header = header.open(Some(true));
            }
            header.show(ui, |ui| {
                // A topic's row is not a control (`row`): the shown
                // topic's fills in the selection blue, whose edge `row`
                // paints at rest.
                // The draft's `.sel { display: block }`: an entry is the
                // body's whole width, so the shown one's blue runs across
                // the tree.
                let width = ui.available_width();
                let entry_button = |shown, title| {
                    egui::Button::selectable(shown, title).min_size(egui::vec2(width, 0.0))
                };
                for (topic, entry) in section.topics.iter().enumerate() {
                    let shown = chapter == self.chapter && topic == self.topic;
                    if crate::widgets::row(ui, shown, entry_button(shown, entry.title)).clicked() {
                        clicked = Some((chapter, topic));
                    }
                }
                let shown_messages = chapter == self.chapter && self.topic == section.topics.len();
                if !section.messages.is_empty() {
                    let messages_button = entry_button(shown_messages, "Messages");
                    if crate::widgets::row(ui, shown_messages, messages_button).clicked() {
                        clicked = Some((chapter, section.topics.len()));
                    }
                }
            });
        }
        if let Some((chapter, topic)) = clicked {
            self.jump(chapter, topic);
        }
    }

    /// The right pane's topic (the draft's `drawHelpTopic`): its title as a heading,
    /// then the body rendered paragraph by paragraph, `PARAGRAPH_SPACING` apart. Every
    /// paragraph but a table is at most `READING_WIDTH` wide; a table can be wider, up
    /// to the pane. The highlighted one is inside a filled frame and scrolled to the top
    /// of the pane once, on the first drawn frame after the jump — or, when it is taller
    /// than the pane and a search result's click kept `highlight_needle`, its part near
    /// the match is centred in the pane, the whole paragraph still marked. A Messages topic is the catalog table instead. After the
    /// draw, an in-doc link whose hook reported a click jumps to its target.
    fn draw_topic(&mut self, ui: &mut egui::Ui) {
        let mut clicked_link = None;
        let mut applied = false;
        {
            let Some((_, section)) = self.chapters.get(self.chapter) else {
                self.scroll_pending = false;
                return;
            };
            let scroll = self.scroll_pending;
            if self.topic == section.topics.len() && !section.messages.is_empty() {
                ui.heading("Messages");
                let (consumed, link) = messages(
                    ui,
                    &mut self.cache,
                    section,
                    self.highlight_code.as_deref(),
                    scroll,
                );
                applied = consumed;
                clicked_link = link;
            } else if let Some(topic) = section.topics.get(self.topic) {
                ui.heading(topic.title);
                for (index, para) in paragraphs(topic.body).iter().enumerate() {
                    if index > 0 {
                        ui.add_space(PARAGRAPH_SPACING - ui.spacing().item_spacing.y);
                    }
                    // A paragraph's `show` resets every link hook at its start, so the
                    // click's flag is read after each call, not once at the end.
                    let cache = &mut self.cache;
                    let (response, link) = ui
                        .push_id(("help-para", index), |ui| {
                            if self.highlight_para == Some(index) {
                                let hit = crate::theme::palette(ui.visuals()).search_hit;
                                let shown = egui::Frame::new()
                                    .fill(hit)
                                    .corner_radius(
                                        ui.visuals().widgets.noninteractive.corner_radius,
                                    )
                                    .inner_margin(egui::Margin::same(4))
                                    .show(ui, |ui| {
                                        // The viewer paints a code block's
                                        // background in `extreme_bg_color` and
                                        // an inline code span's in
                                        // `code_bg_color`, both over the
                                        // frame's fill: inside the hit they
                                        // are the hit colour too.
                                        ui.visuals_mut().extreme_bg_color = hit;
                                        ui.visuals_mut().code_bg_color = hit;
                                        show_paragraph(ui, cache, para)
                                    });
                                (shown.response, shown.inner.1)
                            } else {
                                show_paragraph(ui, cache, para)
                            }
                        })
                        .inner;
                    if scroll && self.highlight_para == Some(index) {
                        // A paragraph taller than the pane: the match's share
                        // of the paragraph's text, taken as its share of the
                        // height, is centred, which absorbs the line or two
                        // the estimate can be off by.
                        let rect = response.rect;
                        let share = self
                            .highlight_needle
                            .as_deref()
                            .filter(|_| rect.height() > ui.clip_rect().height())
                            .and_then(|needle| match_share(para, needle));
                        match share {
                            Some(share) => {
                                let y = rect.top() + share * rect.height();
                                ui.scroll_to_rect(
                                    egui::Rect::from_x_y_ranges(rect.x_range(), y..=y),
                                    Some(egui::Align::Center),
                                );
                            }
                            None => response.scroll_to_me(Some(egui::Align::TOP)),
                        }
                    }
                    if link.is_some() {
                        clicked_link = link;
                    }
                }
                // A paragraph's table draws a `Grid`, whose first frame is an
                // invisible sizing pass: the scroll area keeps a target asked there,
                // but the pane stays pending, to ask again against the rows as drawn.
                applied = !ui.ctx().will_discard();
            }
        }
        // A `Grid`'s first frame is an invisible sizing pass: the scroll area keeps a target
        // asked there, but the jump stays pending, to be asked again against the rows as drawn.
        self.scroll_pending = self.scroll_pending && !applied;
        if let Some(dest) = clicked_link {
            self.jump_to_link(&dest);
        }
    }

    /// The results pane while the box holds non-blank text (the draft's
    /// `drawHelpResults`): one selectable label per hit, `Nothing matches.` for none.
    /// A click clears the box and jumps to the hit with the paragraph or row
    /// highlighted.
    fn draw_results(&mut self, ui: &mut egui::Ui) {
        if self.results.is_empty() {
            ui.weak("Nothing matches.");
            return;
        }
        // The draft's `.help-res .sel { display: block; white-space: nowrap;
        // overflow: hidden; text-overflow: ellipsis }`: a result is the pane's
        // whole width on one line, cut with an ellipsis.
        let width = ui.available_width();
        for result in &self.results {
            if ui
                .add(
                    egui::Button::selectable(false, &result.label)
                        .min_size(egui::vec2(width, 0.0))
                        .truncate(),
                )
                .clicked()
            {
                self.highlight_needle = Some(self.search.trim().to_lowercase());
                self.search.clear();
                self.chapter = result.chapter;
                self.topic = result.topic;
                self.highlight_para = result.paragraph;
                self.highlight_code = result.code.map(str::to_owned);
                self.pending_open = Some(result.chapter);
                self.scroll_pending = true;
            }
        }
    }

    /// `(chapter id, topic slug — `messages` for the generated topic)` the window shows,
    /// `None` while closed. The harness reads position and highlight from state, which a
    /// frame's nodes do not carry.
    #[cfg(test)]
    pub(super) fn showing(&self) -> Option<(&'static str, &'static str)> {
        if !self.open {
            return None;
        }
        let (id, section) = &self.chapters[self.chapter];
        let slug = if self.topic < section.topics.len() {
            section.topics[self.topic].slug
        } else {
            MESSAGES_SLUG
        };
        Some((id, slug))
    }

    /// The highlighted paragraph's index or catalog code, whichever the jump set.
    #[cfg(test)]
    pub(super) fn highlight(&self) -> (Option<usize>, Option<&str>) {
        (self.highlight_para, self.highlight_code.as_deref())
    }

    /// The needle a result click kept, `None` after any other jump.
    #[cfg(test)]
    pub(super) fn needle(&self) -> Option<&str> {
        self.highlight_needle.as_deref()
    }

    /// The search box's text.
    #[cfg(test)]
    pub(super) fn search_text(&self) -> &str {
        &self.search
    }
}

/// A hit of `search`: where it lands (chapter and extended topic index, the paragraph
/// or the row's code) and the line the results list shows.
struct SearchResult {
    chapter: usize,
    topic: usize,
    /// The matching paragraph's index, for a topic hit.
    paragraph: Option<usize>,
    /// The matching row's code, for a Messages hit.
    code: Option<&'static str>,
    label: String,
}

/// A topic body split at blank lines, except inside a fenced code block, which stays
/// whole even holding a blank line. The one split `search` scans and the window renders,
/// so a hit's paragraph index is the highlight's.
fn paragraphs(body: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut fenced = false;
    let mut start = 0;
    let mut offset = 0;
    for line in body.split_inclusive('\n') {
        let bare = line.trim();
        if bare.starts_with("```") {
            fenced = !fenced;
        } else if !fenced && bare.is_empty() {
            let para = body[start..offset].trim();
            if !para.is_empty() {
                out.push(para);
            }
            start = offset + line.len();
        }
        offset += line.len();
    }
    let tail = body[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

/// The draft's `helpSearch`: case-insensitive substring over every paragraph of every
/// topic and every catalog row (code, severity, when, effect), in chapter order, each
/// matched as the window shows it — `plain_text` per line, a paragraph's shown lines
/// joined by one space, a fence's own line left out — so a phrase the source wraps or
/// marks up is still found. A paragraph hit is labeled `<chapter> › <topic> › <the
/// shown lines the match overlaps, joined by a space, each run of spaces read as
/// one>`, a row hit `<chapter> ›
/// Messages › <code>: <the cleaned cell that matched, the when cell for a code
/// match>`.
fn search(chapters: &[(&'static str, HelpSection)], query: &str) -> Vec<SearchResult> {
    let needle = query.trim().to_lowercase();
    let mut results = Vec::new();
    for (chapter, (_, section)) in chapters.iter().enumerate() {
        for (topic, entry) in section.topics.iter().enumerate() {
            for (index, para) in paragraphs(entry.body).iter().enumerate() {
                let shown = shown_lines(para);
                let lowered: Vec<String> = shown.iter().map(|line| line.to_lowercase()).collect();
                let haystack = lowered.join(" ");
                let Some(at) = haystack.find(&needle) else {
                    continue;
                };
                // The label is the shown lines the match overlaps: one line
                // mostly, two when the match crosses the join's space.
                let mut label_lines = Vec::new();
                let mut from = 0;
                for (line, lowered_line) in shown.iter().zip(&lowered) {
                    let end = from + lowered_line.len();
                    if from < at + needle.len() && end > at {
                        label_lines.push(line.as_str());
                    }
                    from = end + 1;
                }
                results.push(SearchResult {
                    chapter,
                    topic,
                    paragraph: Some(index),
                    code: None,
                    // A code block's column gap means nothing outside the block.
                    label: format!(
                        "{} › {} › {}",
                        section.title,
                        entry.title,
                        label_lines
                            .join(" ")
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                });
            }
        }
        for row in &section.messages {
            let cells: [String; 3] = [row.severity, row.when, row.effect].map(plain_text);
            let code_hit = row.code.to_lowercase().contains(&needle);
            let cell = cells
                .iter()
                .position(|cell| cell.to_lowercase().contains(&needle));
            // A code match shows the when cell; a cell's match shows that cell.
            let text = if code_hit {
                &cells[1]
            } else if let Some(cell) = cell {
                &cells[cell]
            } else {
                continue;
            };
            results.push(SearchResult {
                chapter,
                topic: section.topics.len(),
                paragraph: None,
                code: Some(row.code),
                label: format!("{} › Messages › {}: {}", section.title, row.code, text),
            });
        }
    }
    results
}

/// A Markdown source line as the window shows it, for `search`: `**` and backticks
/// dropped, then a table row (a line starting with `|`) reads as its non-empty
/// cells, each trimmed, joined by `": "`, its `|---|` rule line reading as nothing;
/// any other line also loses a leading run of `#` and a space (a heading) or a
/// leading `- ` (a list item).
fn plain_text(line: &str) -> String {
    let unmarked = line.replace("**", "").replace('`', "");
    let bare = unmarked.trim();
    if bare.starts_with('|') {
        if is_table_rule(bare) {
            return String::new();
        }
        return table_cells(bare)
            .into_iter()
            .filter(|cell| !cell.is_empty())
            .collect::<Vec<_>>()
            .join(": ");
    }
    let hashes = bare.bytes().take_while(|&b| b == b'#').count();
    let stripped = if let Some(rest) = bare.strip_prefix("- ") {
        rest
    } else if hashes > 0 && bare[hashes..].starts_with(' ') {
        &bare[hashes + 1..]
    } else {
        bare
    };
    stripped.to_owned()
}

/// Whether a paragraph is a Markdown table: every line, trimmed, starts with
/// `|`. Each table is its own paragraph — a blank line always precedes it.
fn is_table(para: &str) -> bool {
    para.lines().all(|line| line.trim().starts_with('|'))
}

/// Whether a `|` line is a table's `|---|` rule rather than a row.
fn is_table_rule(line: &str) -> bool {
    line.chars().all(|c| matches!(c, ' ' | '|' | ':' | '-'))
}

/// A `|` row's cells: the line split at `|`, each trimmed, the empty cells at
/// its ends dropped — `| a | b |` reads as `a` and `b`. An empty cell inside
/// the row is kept, so the columns stay aligned.
fn table_cells(line: &str) -> Vec<&str> {
    let cells: Vec<&str> = line.split('|').map(str::trim).collect();
    let Some(first) = cells.iter().position(|cell| !cell.is_empty()) else {
        return Vec::new();
    };
    let last = cells
        .iter()
        .rposition(|cell| !cell.is_empty())
        .unwrap_or(first);
    cells[first..=last].to_vec()
}

/// The generated Messages topic's table (the draft's `messagesTable`): a header row,
/// then one row per catalog row — the code monospace, the severity colored, the two
/// text cells rendered with `CommonMarkViewer` inside a `Ui` of the text-column
/// width, so a long cell wraps instead of overflowing the pane. The highlighted
/// code's row is filled in the search hit's green across its four cells, under their
/// text, and on a jump frame (`scroll`) scrolled to the top of the pane. Returns whether the pending jump is spent — a jump
/// frame's drawn pass, a `Grid`'s first frame being an invisible sizing
/// one (`ui.is_sizing_pass()`) that leaves it pending — and an in-doc
/// link's destination if one of the cells' links was clicked.
fn messages(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    section: &HelpSection,
    highlight: Option<&str>,
    scroll: bool,
) -> (bool, Option<String>) {
    let measure = |text: &str, style: egui::TextStyle| unwrapped_width(ui, text, style);
    // A column is as wide as its widest cell, the header's included: "Severity"
    // is wider than "Info" or "Error", and a column measured from its rows alone
    // pushed the grid past the pane.
    let code_width = section
        .messages
        .iter()
        .map(|row| measure(row.code, egui::TextStyle::Monospace))
        .fold(measure("Code", egui::TextStyle::Body), f32::max);
    let severity_width = section
        .messages
        .iter()
        .map(|row| measure(row.severity, egui::TextStyle::Body))
        .fold(measure("Severity", egui::TextStyle::Body), f32::max);
    let text_width = text_column_width(
        ui.available_width(),
        code_width,
        severity_width,
        // A grid's spacing stands between its columns: three gaps for four.
        3.0 * ui.spacing().item_spacing.x,
    );
    let mut consumed = false;
    let mut clicked_link = None;
    // The drafts' `table.grid` rows: a line of text with 2 points above and below. A grid's
    // rows are otherwise at least a control's height, 3 points more than a line of text.
    table_grid(ui, ("help-messages", section.title))
        .num_columns(4)
        .show(ui, |ui| {
            if scroll && !ui.is_sizing_pass() {
                consumed = true;
            }
            for head in ["Code", "Severity", "When", "Effect"] {
                ui.strong(head);
            }
            ui.end_row();
            for (index, row) in section.messages.iter().enumerate() {
                // A hit's mark goes under the row's text: its slot stands in paint order
                // before the cells, and is filled after them.
                let mark = ui.painter().add(egui::Shape::Noop);
                let hit = highlight == Some(row.code);
                let hit_color = crate::theme::palette(ui.visuals()).search_hit;
                let code = ui.label(egui::RichText::new(row.code).monospace());
                let severity = ui.label(
                    egui::RichText::new(row.severity)
                        .color(severity_color(row.severity, ui.visuals())),
                );
                let when = column_cell(ui, text_width, |ui| {
                    if hit {
                        ui.visuals_mut().code_bg_color = hit_color;
                    }
                    text_cell(ui, cache, index, 2, text_width, row.when)
                });
                let effect = column_cell(ui, text_width, |ui| {
                    if hit {
                        ui.visuals_mut().code_bg_color = hit_color;
                    }
                    text_cell(ui, cache, index, 3, text_width, row.effect)
                });
                let (_, when_link) = when.inner;
                let (_, effect_link) = effect.inner;
                // The row keeps the first link clicked, the When cell's before the
                // Effect's.
                let dest = when_link.or(effect_link);
                if clicked_link.is_none() {
                    clicked_link = dest;
                }
                if hit {
                    // The four cells' span, with the row's room above and below its text,
                    // filled in the hit green under them (`mark`, reserved before them).
                    let rect = code
                        .rect
                        .union(severity.rect)
                        .union(when.response.rect)
                        .union(effect.response.rect)
                        .expand2(egui::vec2(2.0, TEXT_ROW_SPACING / 2.0));
                    ui.painter().set(
                        mark,
                        egui::Shape::rect_filled(
                            rect,
                            ui.visuals().widgets.noninteractive.corner_radius,
                            hit_color,
                        ),
                    );
                    if scroll {
                        ui.scroll_to_rect(rect, Some(egui::Align::TOP));
                    }
                }
                ui.end_row();
            }
        });
    (consumed, clicked_link)
}

/// The width each of the When and Effect columns gets: what the pane has left after
/// the code and severity columns and the `gap` of grid spacing, split in two, never
/// under 30 points each — the 60-point floor applies before the halving.
fn text_column_width(available: f32, code: f32, severity: f32, gap: f32) -> f32 {
    (available - code - severity - gap).max(60.0) / 2.0
}

/// The width each of a topic table's columns gets: a column's natural width is
/// its widest cell's, the header's included. When the naturals and the `gap`
/// of grid spacing fit `available` each column keeps its natural width;
/// otherwise the room left after the `gap` is shared in proportion to them.
fn table_column_widths(available: f32, natural: &[f32], gap: f32) -> Vec<f32> {
    let total: f32 = natural.iter().sum();
    if total <= 0.0 || total + gap <= available {
        return natural.to_vec();
    }
    let share = (available - gap) / total;
    natural.iter().map(|width| width * share).collect()
}

/// A When/Effect cell: a `Ui` of the text-column width, the cell's Markdown rendered
/// inside it, wrapping in that width; the code and severity cells keep their natural
/// width. Returns the cell's response and, when the cell's link was clicked, its
/// destination — the hooks are read right after this cell's `show`, before the next
/// cell's `show` resets them all.
fn text_cell(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    row: usize,
    column: usize,
    width: f32,
    text: &str,
) -> (egui::Response, Option<String>) {
    // A scoped child gets the grid's `available_rect`: anchored at the cell's top,
    // spanning the rows below. `allocate_ui_with_layout` would vertically center a
    // small rect in the cell instead, and a wrapping cell's Markdown would draw
    // past its bottom onto the next row. The child's `min_rect` is what the grid
    // measures the row height from.
    let inner = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("help-msg", row, column))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            // The last column's `available_rect` runs to the pane's edge; the cell
            // keeps the shared text-column width whatever the grid offers.
            ui.set_max_width(width);
            CommonMarkViewer::new().show(ui, cache, text)
        },
    );
    let dest = cache
        .link_hooks()
        .iter()
        .find(|(_, hit)| **hit)
        .map(|(dest, _)| dest.clone());
    (inner.response, dest)
}

/// One topic paragraph drawn: a plain one is the Markdown viewer capped at the
/// reading width; a `|` table is a wrapping grid that keeps its columns'
/// natural widths when they fit the pane and shares the pane in proportion to
/// them when they do not. Returns the paragraph's response and, when a link in
/// it was clicked, its destination — the cache's hooks are read after the draw,
/// which resets them at its start.
fn show_paragraph(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    para: &str,
) -> (egui::Response, Option<String>) {
    if is_table(para) {
        return table_paragraph(ui, cache, para);
    }
    ui.set_max_width(ui.available_width().min(READING_WIDTH));
    let shown = CommonMarkViewer::new().show(ui, cache, para);
    let dest = cache
        .link_hooks()
        .iter()
        .find(|(_, hit)| **hit)
        .map(|(dest, _)| dest.clone());
    (shown.response, dest)
}

/// The paragraph's lines as shown, the way the search reads them: a fence's
/// own lines left out, each line through `plain_text`, the empty ones dropped.
fn shown_lines(para: &str) -> Vec<String> {
    para.lines()
        .filter(|line| !line.trim().starts_with("```"))
        .map(plain_text)
        .filter(|line| !line.is_empty())
        .collect()
}

/// How far into `para`'s shown text `needle` (already lowercased) first
/// matches, from 0 at its start to 1 at its end; `None` when it does not.
fn match_share(para: &str, needle: &str) -> Option<f32> {
    let haystack = shown_lines(para).join(" ").to_lowercase();
    let at = haystack.find(needle)?;
    Some(at as f32 / haystack.len() as f32)
}

/// A `|` table paragraph: the first line the header row, the `|---|` rule
/// skipped, the rest the rows. The grid is the Messages table's (`table_grid`)
/// with the header's column count; the header's cells are strong labels and
/// each row's cells `text_cell`s, every cell capped at its column's width, so
/// a cell longer than its column wraps inside the pane instead of running
/// past its edge. The columns keep their natural widths when they fit the
/// pane and share it in proportion to them when they do not
/// (`table_column_widths`), less the `columns - 1` spacings a grid puts
/// between them. Returns the grid's response and the first link a cell
/// reports clicked.
fn table_paragraph(
    ui: &mut egui::Ui,
    cache: &mut CommonMarkCache,
    para: &str,
) -> (egui::Response, Option<String>) {
    let mut lines = para.lines();
    let header = table_cells(lines.next().unwrap_or_default());
    let rows: Vec<Vec<&str>> = lines
        .filter(|line| !is_table_rule(line))
        .map(table_cells)
        .collect();
    let columns = header.len();
    if columns == 0 {
        return (ui.response(), None);
    }
    let mut natural = vec![0.0f32; columns];
    for (column, natural_column) in natural.iter_mut().enumerate() {
        *natural_column = std::iter::once(&header)
            .chain(rows.iter())
            .filter_map(|row| row.get(column))
            .map(|cell| table_cell_width(ui, cell))
            .fold(0.0, f32::max);
    }
    let widths = table_column_widths(
        ui.available_width(),
        &natural,
        // A grid's spacing stands between its columns: `columns - 1` gaps.
        (columns - 1) as f32 * ui.spacing().item_spacing.x,
    );
    let mut clicked_link = None;
    let shown = table_grid(ui, ("help-topic-table", para))
        .num_columns(columns)
        .show(ui, |ui| {
            // A header cell wraps at its column's width as a row's does
            // (`text_cell`), as strong plain text: a header is not Markdown.
            for (cell, width) in header.iter().copied().zip(widths.iter().copied()) {
                column_cell(ui, width, |ui| {
                    ui.set_max_width(width);
                    ui.add(egui::Label::new(egui::RichText::new(cell).strong()).wrap());
                });
            }
            ui.end_row();
            for (row, cells) in rows.iter().enumerate() {
                for (column, (cell, width)) in cells
                    .iter()
                    .copied()
                    .zip(widths.iter().copied())
                    .enumerate()
                {
                    let cell = column_cell(ui, width, |ui| {
                        text_cell(ui, cache, row, column, width, cell)
                    });
                    if clicked_link.is_none() {
                        clicked_link = cell.inner.1;
                    }
                }
                ui.end_row();
            }
        });
    (shown.response, clicked_link)
}

/// One grid cell drawn at its column's `width`: a top-down scope whose width is
/// at least `width`. The grid learns a column's width from what its cells
/// report, and a wrapped cell's galley alone reports less (a ragged break, a
/// span broken at punctuation or between glyphs), which would shrink the
/// column.
fn column_cell<R>(
    ui: &mut egui::Ui,
    width: f32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    ui.scope_builder(
        egui::UiBuilder::new().layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_min_width(width);
            add_contents(ui)
        },
    )
}

/// The grid the help's tables share — the Messages table's and a topic's:
/// the drafts' `table.grid` row spacing, a one-line row height, and no least
/// column width, since egui's own (a control's) would widen a narrow column.
fn table_grid(ui: &egui::Ui, id_salt: impl egui::AsIdSalt) -> egui::Grid {
    egui::Grid::new(id_salt)
        .spacing(egui::vec2(ui.spacing().item_spacing.x, TEXT_ROW_SPACING))
        .min_col_width(0.0)
        .min_row_height(ui.text_style_height(&egui::TextStyle::Body))
}

/// The width `text` takes in `style` with no wrapping, for a column's natural
/// width: the Messages table's code and severity columns and a topic table's.
fn unwrapped_width(ui: &egui::Ui, text: &str, style: egui::TextStyle) -> f32 {
    ui.fonts_mut(|fonts| {
        fonts.layout_no_wrap(
            text.to_owned(),
            style.resolve(ui.style()),
            egui::Color32::PLACEHOLDER,
        )
    })
    .size()
    .x
}

/// A table cell's natural width, unwrapped: `**` dropped, the text between
/// backticks in the monospace style and the rest in the body style, the runs
/// summed.
fn table_cell_width(ui: &egui::Ui, cell: &str) -> f32 {
    let plain = cell.replace("**", "");
    let mut width = 0.0;
    let mut monospace = false;
    for run in plain.split('`') {
        if !run.is_empty() {
            width += unwrapped_width(
                ui,
                run,
                if monospace {
                    egui::TextStyle::Monospace
                } else {
                    egui::TextStyle::Body
                },
            );
        }
        monospace = !monospace;
    }
    width
}

/// A row's severity color (the draft's `sevCls`): a severity holding `Error` or `Fatal`
/// in red, `Warning` amber, anything else weak.
fn severity_color(severity: &str, visuals: &egui::Visuals) -> egui::Color32 {
    if severity.contains("Error") || severity.contains("Fatal") {
        visuals.error_fg_color
    } else if severity.contains("Warning") {
        visuals.warn_fg_color
    } else {
        visuals.weak_text_color()
    }
}

#[cfg(test)]
mod tests;

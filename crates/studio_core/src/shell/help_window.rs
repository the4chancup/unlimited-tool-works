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
    /// scrolled to the painted line holding it, or at its top when no painted
    /// line does. `open` and `jump` clear it with the highlight.
    highlight_needle: Option<String>,
    search: String,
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
    /// search results while the box holds non-blank text. The columns are `Panel`s,
    /// as the shell's own layout is: a `ui.horizontal` row would cap the scroll areas
    /// at one widget height and clip their interact rects out of the hit test.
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
            let searching = !self.search.trim().is_empty();
            let mut area = egui::ScrollArea::vertical()
                .id_salt("help-topic")
                .auto_shrink(false);
            if !searching && self.scroll_pending {
                // A jump with no highlight scrolls the topic to its top (the draft's
                // `helpScroll.topic = 0`); while the results are up the flag stays for
                // the topic pane's return.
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
    /// than the pane and a search result's click kept `highlight_needle`, to the painted
    /// line the needle matches (to the paragraph's top when none does), the whole
    /// paragraph still marked. A Messages topic is the catalog table instead. After the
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
                    // A hit paragraph taller than the pane opens at the
                    // painted line the kept needle matches, not at its top.
                    // A label paints only inside the clip, so the hit
                    // paragraph draws against `EVERYTHING` and every shape's
                    // clip is narrowed back to the pane's below: the whole
                    // paragraph's text is found, and nothing paints outside.
                    let watched = scroll
                        && self.highlight_needle.is_some()
                        && self.highlight_para == Some(index);
                    let layer = ui.layer_id();
                    let viewport = ui.clip_rect();
                    let from =
                        watched.then(|| ui.ctx().graphics_mut(|g| g.entry(layer).next_idx()));
                    if watched {
                        ui.set_clip_rect(egui::Rect::EVERYTHING);
                    }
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
                    let to = watched.then(|| ui.ctx().graphics_mut(|g| g.entry(layer).next_idx()));
                    if watched {
                        ui.set_clip_rect(viewport);
                    }
                    let mut line = None;
                    if let (Some(from), Some(to)) = (from, to) {
                        let texts = ui.ctx().graphics_mut(|g| {
                            let list = g.entry(layer);
                            let mut texts = Vec::new();
                            for idx in from.0..to.0 {
                                list.mutate_shape(egui::layers::ShapeIdx(idx), |clipped| {
                                    clipped.clip_rect = clipped.clip_rect.intersect(viewport);
                                    if let egui::Shape::Text(text) = &clipped.shape {
                                        texts.push(text.clone());
                                    }
                                });
                            }
                            texts
                        });
                        if response.rect.height() > viewport.height() {
                            line = self
                                .highlight_needle
                                .as_deref()
                                .and_then(|needle| hit_line_rect(&texts, needle));
                        }
                    }
                    if scroll && self.highlight_para == Some(index) {
                        match line {
                            Some(rect) => ui.scroll_to_rect(rect, Some(egui::Align::TOP)),
                            None => response.scroll_to_me(Some(egui::Align::TOP)),
                        }
                    }
                    if link.is_some() {
                        clicked_link = link;
                    }
                }
                // A paragraph's table draws a `Grid`, whose first frame is an
                // invisible sizing pass the pass discards: a scroll asked on it
                // never reaches the member, so the pane stays pending a pass.
                applied = !ui.ctx().will_discard();
            }
        }
        // A `Grid`'s first frame is an invisible sizing pass: a scroll consumed by it
        // would never reach the member, so it stays pending until a drawn pass.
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
        let results = search(&self.chapters, self.search.trim());
        if results.is_empty() {
            ui.weak("Nothing matches.");
            return;
        }
        // The draft's `.help-res .sel { display: block; white-space: nowrap;
        // overflow: hidden; text-overflow: ellipsis }`: a result is the pane's
        // whole width on one line, cut with an ellipsis.
        let width = ui.available_width();
        for result in results {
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
    if needle.is_empty() {
        return results;
    }
    for (chapter, (_, section)) in chapters.iter().enumerate() {
        for (topic, entry) in section.topics.iter().enumerate() {
            for (index, para) in paragraphs(entry.body).iter().enumerate() {
                // The paragraph as shown: its lines less a fence's own, each
                // through `plain_text`, the empty ones dropped, joined by a space.
                let shown: Vec<String> = para
                    .lines()
                    .filter(|line| !line.trim().starts_with("```"))
                    .map(plain_text)
                    .filter(|line| !line.is_empty())
                    .collect();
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
/// text, and on a jump frame (`scroll`) scrolled to the top of the pane. Returns whether the scroll landed on a drawn pass (a `Grid`'s first
/// frame is an invisible sizing one, `ui.is_sizing_pass()`) and an in-doc link's
/// destination if one of the cells' links was clicked.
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
                    // The four cells' span, filled in the hit green under them (`mark`,
                    // reserved before them).
                    let rect = code
                        .rect
                        .union(severity.rect)
                        .union(when.response.rect)
                        .union(effect.response.rect)
                        .expand2(egui::vec2(2.0, 0.0));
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
/// inside it (`\|` read as `|`, the catalog table's escape), wrapping in that width;
/// the code and severity cells keep their natural width. Returns the cell's response
/// and, when the cell's link was clicked, its destination — the hooks are read right
/// after this cell's `show`, before the next cell's `show` resets them all.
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
            CommonMarkViewer::new().show(ui, cache, &text.replace("\\|", "|"))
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

/// The rect of the painted line holding `needle` among `texts` — the hit
/// paragraph's `Shape::Text`s in paint order — `None` when none holds it.
/// The painted text is read because the Markdown viewer draws a paragraph as
/// many labels and returns none of them: their galleys' texts join in paint
/// order, each run of whitespace read as one space (none before the first
/// word) and lowercased, and the
/// galley row holding the match's first character gives the line, its rect
/// offset by the shape's `pos`.
fn hit_line_rect(texts: &[egui::epaint::TextShape], needle: &str) -> Option<egui::Rect> {
    let needle = needle
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if needle.is_empty() {
        return None;
    }
    // `origins` keeps, per `haystack` character, the galley character it came
    // from: which text shape and which character of its galley's text.
    let mut haystack = String::new();
    let mut origins = Vec::new();
    for (shape, text) in texts.iter().enumerate() {
        for (index, c) in text.galley.text().chars().enumerate() {
            if c.is_whitespace() {
                if !haystack.is_empty() && !haystack.ends_with(' ') {
                    haystack.push(' ');
                    origins.push((shape, index));
                }
                continue;
            }
            for lower in c.to_lowercase() {
                haystack.push(lower);
                origins.push((shape, index));
            }
        }
    }
    let at = haystack.find(&needle)?;
    let (shape, index) = origins[haystack[..at].chars().count()];
    let text = &texts[shape];
    let line = text.galley.pos_from_cursor(egui::text::CCursor::new(index));
    Some(line.translate(text.pos.to_vec2()))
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
/// column and leave the table short of the pane's edge.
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
/// the drafts' `table.grid` row spacing and a one-line row height.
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
mod tests {
    use std::borrow::Cow;
    use std::path::PathBuf;

    use egui::accesskit::{self, Role, Toggled};

    use super::*;
    use crate::events::{MessageCode, Severity};
    use crate::help::{CatalogRow, HelpTopic};
    use crate::shell::StudioApp;
    use crate::shell::sidebar::SETTINGS_LABEL;
    use crate::shell::test_harness::*;
    use crate::status::{ActionEffect, Notice, NoticeAction, NoticeKind};
    use crate::tool::{AppPaths, PlannedTool};
    use crate::widgets::LogLine;

    /// Two chapters with a topic and a catalog row each, as a tool's `help()` yields.
    fn sections() -> Vec<(&'static str, HelpSection)> {
        vec![
            (
                "a",
                HelpSection {
                    title: "Alpha",
                    topics: vec![HelpTopic {
                        slug: "a-one",
                        title: "One",
                        body: "Alpha writes TEAMS.\n\nSecond paragraph.\n",
                    }],
                    messages: vec![CatalogRow {
                        code: "a_code",
                        severity: "Info",
                        when: "a trigger",
                        effect: "an effect",
                    }],
                },
            ),
            (
                "b",
                HelpSection {
                    title: "Beta",
                    topics: vec![HelpTopic {
                        slug: "b-one",
                        title: "B one",
                        body: "Beta body.\n",
                    }],
                    messages: vec![CatalogRow {
                        code: "b_code",
                        severity: "Warning",
                        when: "b trigger",
                        effect: "b effect",
                    }],
                },
            ),
        ]
    }

    #[test]
    fn paragraphs_split_at_blank_and_whitespace_lines() {
        let body = "One\nline\n\n  \nTwo.\n";
        assert_eq!(paragraphs(body), ["One\nline", "Two."]);
    }

    #[test]
    fn a_blank_line_inside_a_fenced_block_keeps_the_block_whole() {
        let body = "First.\n\n```\ncode\n\nmore code\n```\n\nAfter.\n";
        assert_eq!(
            paragraphs(body),
            ["First.", "```\ncode\n\nmore code\n```", "After."]
        );
    }

    #[test]
    fn the_search_matches_across_letter_case_and_orders_by_chapter() {
        let hits = search(&sections(), "tEaMs");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].label, "Alpha › One › Alpha writes TEAMS.");
        assert_eq!(hits[0].chapter, 0);
        assert_eq!(hits[0].topic, 0);
        assert_eq!(hits[0].paragraph, Some(0));
        assert_eq!(hits[0].code, None);

        // A code's hit is labeled with the row's when cell; every chapter's rows follow
        // its topics, chapter order holding.
        let hits = search(&sections(), "CODE");
        let labels: Vec<&str> = hits.iter().map(|hit| hit.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Alpha › Messages › a_code: a trigger",
                "Beta › Messages › b_code: b trigger",
            ],
        );

        // A non-code cell's hit is labeled with the cell that matched.
        let hits = search(&sections(), "effect");
        let labels: Vec<&str> = hits.iter().map(|hit| hit.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Alpha › Messages › a_code: an effect",
                "Beta › Messages › b_code: b effect",
            ],
        );

        assert!(search(&sections(), "no such text").is_empty());
        assert!(
            search(&sections(), "  ").is_empty(),
            "a blank query finds nothing"
        );
    }

    #[test]
    fn a_search_hits_label_drops_the_lines_markdown_marks() {
        let chapters = vec![(
            "save-editor",
            HelpSection {
                title: "Save editor",
                topics: vec![HelpTopic {
                    slug: "command-line",
                    title: "Running from a terminal",
                    body: "- `--json` is for scripts.\n\n**Writing a save**\n\nA command that writes a save reads the one `--base` names.\n",
                }],
                messages: Vec::new(),
            },
        )];
        // A list item's line loses its dash and backticks.
        assert_eq!(
            search(&chapters, "for scripts")[0].label,
            "Save editor › Running from a terminal › --json is for scripts."
        );
        // A bold subheading's line loses its asterisks.
        let hits = search(&chapters, "writing a save");
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › Writing a save"
        );
        assert_eq!(hits[0].paragraph, Some(1));
    }

    /// One chapter whose one topic's body is `body`, for the search's
    /// shown-text cases.
    fn body_section(body: &'static str) -> Vec<(&'static str, HelpSection)> {
        vec![(
            "save-editor",
            HelpSection {
                title: "Save editor",
                topics: vec![HelpTopic {
                    slug: "command-line",
                    title: "Running from a terminal",
                    body,
                }],
                messages: Vec::new(),
            },
        )]
    }

    #[test]
    fn a_search_matches_the_paragraph_as_shown_not_its_markdown_source() {
        // A phrase the source wraps and marks up: bold across a soft break.
        let chapters = body_section("Leave Edit mode first. **Reload and\nSave** then reads it.\n");
        let hits = search(&chapters, "reload and save");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › Leave Edit mode first. Reload and Save then reads it."
        );
        assert_eq!(hits[0].paragraph, Some(0));

        // A match inside the first of two shown lines labels that line alone.
        let chapters = body_section("First line hits here.\nSecond line does not.\n");
        let hits = search(&chapters, "first line");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › First line hits here."
        );

        // A fenced block's own lines are never shown, so they match nothing.
        let chapters = body_section("```text\nUTW save-editor export-toml\n```\n");
        assert!(search(&chapters, "text").is_empty());
        let hits = search(&chapters, "export-toml");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › UTW save-editor export-toml"
        );

        // A heading's `#` marks are not shown.
        let chapters = body_section("### Useful\n\nMore text.\n");
        let hits = search(&chapters, "useful");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › Useful"
        );

        // A table row reads as its cells; its rule line reads as nothing.
        let chapters = body_section(
            "| File | Replaces |\n|---|---|\n| `placeholder_kit.dds` | The texture of a kit that has none |\n",
        );
        let hits = search(&chapters, "placeholder");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › placeholder_kit.dds: The texture of a kit that has none"
        );
        assert!(search(&chapters, "---").is_empty());
    }

    #[test]
    fn a_search_hits_label_reads_a_code_blocks_column_gap_as_one_space() {
        let chapters = body_section(
            "```text\nco Full Spring 2026/\n    Players/05 - Bob/        a folder per player\n```\n",
        );
        // The match reads the line with its gap, as the block shows it; only
        // the label reads the gap as one space.
        let hits = search(&chapters, "Bob/        a folder");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › Players/05 - Bob/ a folder per player"
        );
        assert!(search(&chapters, "Bob/ a folder").is_empty());
    }

    #[test]
    fn a_search_hit_ending_a_line_does_not_label_the_next_line() {
        // `two` ends the middle shown line, so the label is that line alone:
        // the next line's span starts one space past the match's end, and a
        // `from` stepped short of `end + 1` would let it reach back in.
        let chapters = body_section("alpha one\nbeta two\ngamma three\n");
        let hits = search(&chapters, "two");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › beta two"
        );
    }

    #[test]
    fn a_search_leaves_an_indented_fences_marker_out() {
        // A fence's own lines are never shown, indented or not: `text` is the
        // ```` ```text ```` marker's tag, which `plain_text` would leave as a
        // searchable line if the marker were not filtered first.
        let chapters = body_section("Run it:\n  ```text\nUTW command\n  ```\nDone.\n");
        assert!(search(&chapters, "text").is_empty());
        // The block's content is still shown and found.
        let hits = search(&chapters, "UTW command");
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].label,
            "Save editor › Running from a terminal › UTW command"
        );
    }

    // A catalog row's hit labels the cell it matched as shown: Markdown marks
    // dropped, and the search reads the Severity and Effect cells too.
    #[test]
    fn a_catalog_rows_hit_matches_and_labels_the_cell_as_shown() {
        let cases = [
            (
                CatalogRow {
                    code: "c_code",
                    severity: "Info",
                    when: "The root holds a `NO_USE.txt` marker file.",
                    effect: "plain",
                },
                "no_use.txt marker",
                "The root holds a NO_USE.txt marker file.",
            ),
            (
                CatalogRow {
                    code: "c_code",
                    severity: "Info",
                    when: "a `players.txt` that is **missing**",
                    effect: "plain",
                },
                "missing",
                "a players.txt that is missing",
            ),
            (
                CatalogRow {
                    code: "sev_code",
                    severity: "Error or Fatal",
                    when: "unrelated trigger",
                    effect: "plain",
                },
                "fatal",
                "Error or Fatal",
            ),
            (
                CatalogRow {
                    code: "fx_code",
                    severity: "Info",
                    when: "unrelated trigger",
                    effect: "**writes** `the save` now",
                },
                "writes the save",
                "writes the save now",
            ),
        ];
        for (row, query, shown) in cases {
            let code = row.code;
            let chapters = vec![(
                "c",
                HelpSection {
                    title: "Compiler",
                    topics: Vec::new(),
                    messages: vec![row],
                },
            )];
            let hits = search(&chapters, query);
            assert_eq!(hits.len(), 1, "query {query:?}");
            assert_eq!(
                hits[0].label,
                format!("Compiler › Messages › {code}: {shown}"),
                "query {query:?}"
            );
        }
    }

    #[test]
    fn plain_text_keeps_a_hash_that_is_not_a_heading() {
        // `#5` is not a heading's marks: the `#` and what follows stay.
        assert_eq!(plain_text("#5 shirt"), "#5 shirt");
        // A real heading still loses its marks.
        assert_eq!(plain_text("## Saving"), "Saving");
    }

    /// The first stub's chapter: two topics, the first holding an in-doc link to the
    /// second stub's `beta-topic`, and two catalog rows.
    fn alpha_section() -> HelpSection {
        HelpSection {
            title: "Alpha",
            topics: vec![
                HelpTopic {
                    slug: "alpha-start",
                    title: "Alpha start",
                    body: "Alpha keeps its TEAMS in a folder.\n\nSee [the other](b#beta-topic) for more.\n",
                },
                HelpTopic {
                    slug: "alpha-more",
                    title: "Alpha more",
                    body: "More of alpha.\n",
                },
            ],
            messages: vec![
                CatalogRow {
                    code: "alpha_info",
                    severity: "Info",
                    when: "alpha informs",
                    effect: "alpha notes",
                },
                CatalogRow {
                    code: "alpha_error",
                    severity: "Error",
                    when: "alpha fails",
                    effect: "alpha skips",
                },
            ],
        }
    }

    /// The second stub's chapter: two topics and two catalog rows.
    fn beta_section() -> HelpSection {
        HelpSection {
            title: "Beta",
            topics: vec![
                HelpTopic {
                    slug: "beta-topic",
                    title: "Beta topic",
                    body: "Beta does things.\n",
                },
                HelpTopic {
                    slug: "beta-more",
                    title: "Beta more",
                    body: "More beta notes.\n",
                },
            ],
            messages: vec![
                CatalogRow {
                    code: "beta_warn",
                    severity: "Warning",
                    when: "beta warns",
                    effect: "beta continues",
                },
                CatalogRow {
                    code: "beta_fatal",
                    severity: "Fatal",
                    when: "beta dies",
                    effect: "beta stops",
                },
            ],
        }
    }

    /// The help window's own node: a `Role::Window` labeled with the help's name.
    fn help_window_node(nodes: &[accesskit::Node]) -> Option<&accesskit::Node> {
        nodes
            .iter()
            .find(|node| node.role() == Role::Window && node.label() == Some(HELP_LABEL))
    }

    /// The sidebar's `?` button: a `Role::Button` labeled with the help entry's label.
    fn help_button(nodes: &[accesskit::Node]) -> &accesskit::Node {
        nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some(HELP_LABEL))
            .expect("the sidebar's ? button")
    }

    /// The window's search box: its one text input.
    fn search_box(nodes: &[accesskit::Node]) -> &accesskit::Node {
        nodes
            .iter()
            .find(|node| node.role() == Role::TextInput)
            .expect("the search box is drawn")
    }

    /// A key event.
    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    /// A shell over the `alpha`/`beta` stubs with their chapters, `beta` active.
    fn help_shell(dir: &std::path::Path) -> Shell {
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
        let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
        let shell = shell_with(
            test_settings(dir),
            vec![a, b],
            &[],
            Some(dir.to_path_buf()),
            vec![calls_a, calls_b],
        );
        shell.ctx.switch_to_tool("b");
        shell
    }

    /// F1 opens the help, a few frames let the window land, a click focuses
    /// the search box and `query` is typed as one `Text` event: the frame after.
    fn search_for(egui_ctx: &egui::Context, app: &mut StudioApp, query: &str) -> FrameOutput {
        frame(egui_ctx, app, vec![key(egui::Key::F1, true)], true);
        // The window fades in and its chapter's header opens over the input
        // time: clock steps, as `clock_settled` gives them.
        let nodes = clock_settled(egui_ctx, app, 0.4).nodes;
        click(egui_ctx, app, search_box(&nodes));
        frame(
            egui_ctx,
            app,
            vec![egui::Event::Text(query.to_owned())],
            true,
        );
        frame(egui_ctx, app, Vec::new(), true)
    }

    /// A help search to its jump's end: `query` is typed in the search box and
    /// `entry_label` clicked in the results, each step's frames letting it
    /// settle. Returns the settled frame after the jump.
    fn jump_through_search(
        egui_ctx: &egui::Context,
        app: &mut StudioApp,
        query: &str,
        entry_label: &str,
    ) -> FrameOutput {
        let nodes = search_for(egui_ctx, app, query).nodes;
        click(egui_ctx, app, entry(&nodes, entry_label));
        // The jump's scroll animates over the input time, past the sizing
        // pass and the frame the scroll is asked on: clock steps, the first of
        // which can be the asking frame.
        clock_settled(egui_ctx, app, 0.4);
        frame_after(egui_ctx, app, 0.5);
        frame_after(egui_ctx, app, 0.5)
    }

    /// F1 on a custom screen, then the fade waited out on that same screen:
    /// frames of at most 0.1 s of egui clock, as `clock_settled` gives them,
    /// each drawn with the screen's own input (`frame_after` draws the
    /// default screen). Returns the landed frame.
    fn open_help_on_screen(
        egui_ctx: &egui::Context,
        app: &mut StudioApp,
        input: impl Fn(Vec<egui::Event>, Option<f64>) -> egui::RawInput,
    ) -> FrameOutput {
        run_frame(egui_ctx, app, input(vec![key(egui::Key::F1, true)], None));
        let mut left: f64 = 0.5;
        let mut out = run_frame(
            egui_ctx,
            app,
            input(Vec::new(), Some(egui_ctx.input(|i| i.time) + left.min(0.1))),
        );
        left -= left.min(0.1);
        while left > 0.0 {
            let step = left.min(0.1);
            out = run_frame(
                egui_ctx,
                app,
                input(Vec::new(), Some(egui_ctx.input(|i| i.time) + step)),
            );
            left -= step;
        }
        out
    }

    // ST-HELP-05
    #[test]
    fn the_help_window_first_opens_at_1000_by_600_capped_at_ninety_percent_of_the_shells_window() {
        let dir = TestDir::new("help_size");
        for (size_px, native_ppp, min, size) in [
            // 1280 x 600 points: the height caps at 90% of the window's,
            // under 600, the width stays 1000, centered.
            (
                egui::vec2(1280.0, 600.0),
                1.0_f32,
                egui::pos2(140.0, 30.0),
                egui::vec2(1000.0, 540.0),
            ),
            // 1280 x 800 points: the full 1000 x 600, centered.
            (
                egui::vec2(1280.0, 800.0),
                1.0,
                egui::pos2(140.0, 100.0),
                egui::vec2(1000.0, 600.0),
            ),
            // 1037 x 648 native pixels at scale 1: under the design width the
            // shell zooms the UI to 81%, laying the window out at 1280 x 800
            // points, so the help is the 1000 x 600 of that layout.
            (
                egui::vec2(1037.0, 648.0),
                1.0,
                egui::pos2(140.0, 100.0),
                egui::vec2(1000.0, 600.0),
            ),
        ] {
            // One context per window: a kept area rect and a set zoom are
            // per-Context, and each iteration stands for a program run at
            // that window size.
            let egui_ctx = test_context();
            let Shell { mut app, .. } = help_shell(dir.path());
            let input = |events: Vec<egui::Event>, time: Option<f64>| {
                let mut input = window_input(&egui_ctx, size_px, native_ppp);
                input.events = events;
                input.time = time;
                input
            };
            // The zoom a narrow window asks for lands on the next pass, which
            // the zoom change discards; counted frames for it before F1, so
            // the window first lays out at the settled zoom.
            run_frame(&egui_ctx, &mut app, input(Vec::new(), None));
            for _ in 0..4 {
                run_frame(&egui_ctx, &mut app, input(Vec::new(), None));
            }
            let out = open_help_on_screen(&egui_ctx, &mut app, input);
            let bounds = help_window_node(&out.nodes)
                .expect("the help window is drawn")
                .bounds()
                .expect("the window carries bounds");
            let expected = egui::Rect::from_min_size(min, size);
            // A point of slack: the zoom is a ratio of the native width, so
            // the laid-out width lands a fraction off the design's.
            assert!(
                (bounds.x0 as f32 - expected.min.x).abs() <= 1.0
                    && (bounds.y0 as f32 - expected.min.y).abs() <= 1.0
                    && (bounds.x1 as f32 - expected.max.x).abs() <= 1.0
                    && (bounds.y1 as f32 - expected.max.y).abs() <= 1.0,
                "window {size_px:?} at {native_ppp}: bounds {bounds:?} vs {expected:?}"
            );
        }
    }

    // The draft's `.help-win` floor: a drag of the window's corner far past
    // 420 x 200 leaves it at 420 x 200.
    #[test]
    fn the_help_window_cannot_be_dragged_below_420_by_200() {
        let dir = TestDir::new("help_minsize");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let bounds = help_window_node(&nodes)
            .expect("the help window is drawn")
            .bounds()
            .expect("the window carries bounds");
        let press = egui::pos2(bounds.x1 as f32 - 1.0, bounds.y1 as f32 - 1.0);
        // Far past the floor: a 60 x 60 corner.
        let target = egui::pos2(bounds.x0 as f32 + 60.0, bounds.y0 as f32 + 60.0);
        drag(&egui_ctx, &mut app, press, target);
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        let after = help_window_node(&nodes)
            .expect("the help window is drawn")
            .bounds()
            .expect("the window carries bounds");
        let (width, height) = (after.x1 - after.x0, after.y1 - after.y0);
        assert!(
            (width - 420.0).abs() <= 0.5 && (height - 200.0).abs() <= 0.5,
            "the corner drag left {width} x {height}, not the 420 x 200 floor"
        );
    }

    /// A drag with the primary button from `from` to `to`: the press, five
    /// moves, the release, a frame each.
    fn drag(egui_ctx: &egui::Context, app: &mut StudioApp, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        frame(
            egui_ctx,
            app,
            vec![egui::Event::PointerMoved(from), button(from, true)],
            true,
        );
        for step in 1..=5 {
            let at = from + (to - from) * (step as f32 / 5.0);
            frame(egui_ctx, app, vec![egui::Event::PointerMoved(at)], true);
        }
        frame(egui_ctx, app, vec![button(to, false)], true);
    }

    // egui keeps the help window's rectangle by its id across a close and a
    // reopen, for the session: a moved and resized window comes back as it
    // was left, not at the first-open rect.
    #[test]
    fn a_moved_and_resized_help_window_keeps_its_rectangle_across_a_reopen() {
        let dir = TestDir::new("help_rect_kept");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let bounds = |nodes: &[accesskit::Node]| {
            help_window_node(nodes)
                .expect("the help window is drawn")
                .bounds()
                .expect("the window carries bounds")
        };
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let start = bounds(&nodes);

        // The title bar's drag moves the window; the corner's shrinks it,
        // staying well above the 420 x 200 floor.
        let title = egui::pos2((start.x0 + start.x1) as f32 / 2.0, start.y0 as f32 + 10.0);
        drag(&egui_ctx, &mut app, title, title + egui::vec2(80.0, -40.0));
        let moved = bounds(&clock_settled(&egui_ctx, &mut app, 0.5).nodes);
        let corner = egui::pos2(moved.x1 as f32 - 1.0, moved.y1 as f32 - 1.0);
        drag(&egui_ctx, &mut app, corner, corner - egui::vec2(90.0, 50.0));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let kept = bounds(&nodes);
        assert!(
            (kept.x0 - start.x0).abs() > 10.0 && (start.y1 - start.y0) - (kept.y1 - kept.y0) > 10.0,
            "premise: the drags moved and shrank the window: {start:?} -> {kept:?}"
        );

        // The × closes it; the `?` opens it again on the same rectangle.
        click(&egui_ctx, &mut app, entry(&nodes, "Close window"));
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        assert!(
            help_window_node(&nodes).is_none(),
            "the × closed the window"
        );
        click(&egui_ctx, &mut app, help_button(&nodes));
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        let back = bounds(&nodes);
        for (name, a, b) in [
            ("x0", kept.x0, back.x0),
            ("y0", kept.y0, back.y0),
            ("x1", kept.x1, back.x1),
            ("y1", kept.y1, back.y1),
        ] {
            assert!(
                (a - b).abs() <= 0.5,
                "the reopened window's {name} is {b}, not the {a} it had"
            );
        }
    }

    // ST-HELP-01
    #[test]
    fn f1_or_the_question_mark_opens_the_help_on_the_active_tools_chapter() {
        let dir = TestDir::new("help_open");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        let nodes = idle(&egui_ctx, &mut app, 2).nodes;
        assert_eq!(app.active, 1, "beta is the active tool");
        assert!(help_window_node(&nodes).is_none(), "no help yet");

        // F1 opens the window on the active tool's chapter, its first topic drawn.
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        // The chapter's header animates open over about 0.2 s of frames.
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert!(
            help_window_node(&nodes).is_some(),
            "F1 opened the help window"
        );
        assert_eq!(app.help_window.showing(), Some(("b", "beta-topic")));
        assert!(
            has_text(&nodes, "Beta does things."),
            "the chapter's first topic is drawn"
        );

        // The tree lists the core chapters, then the tools' in registry order. A
        // chapter's `CollapsingHeader` is a DisclosureTriangle node in the
        // AccessKit tree (egui 0.37's role names); the topic entries are buttons.
        let top = |title: &str| {
            nodes
                .iter()
                .find(|node| node.role() == Role::DisclosureTriangle && node.label() == Some(title))
                .unwrap_or_else(|| panic!("no chapter header {title:?}"))
                .bounds()
                .unwrap()
                .y0
        };
        assert!(
            top("Setting up") < top("First run and data location")
                && top("First run and data location") < top("Updates")
                && top("Updates") < top("Reporting a problem")
                && top("Reporting a problem") < top("What's new")
                && top("What's new") < top("Alpha")
                && top("Alpha") < top("Beta"),
            "the chapters are in tree order"
        );

        // Beta's chapter alone is open: its tree entries are the two topics, then
        // Messages last (Alpha's collapsed chapter shows none of its own).
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.label() == Some("Messages"))
                .count(),
            1,
            "the open chapter alone shows its Messages entry"
        );
        let top_entry = |label: &str| entry(&nodes, label).bounds().unwrap().y0;
        assert!(
            top_entry("Beta topic") < top_entry("Beta more")
                && top_entry("Beta more") < top_entry("Messages"),
            "Messages is the chapter's last tree entry"
        );

        // Clicking it draws the catalog: every code with its severity.
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(app.help_window.showing(), Some(("b", "messages")));
        for text in ["beta_warn", "Warning", "beta_fatal", "Fatal"] {
            assert!(has_text(&nodes, text), "the catalog row is drawn: {text}");
        }

        // The × closes it; the `?` opens it again on the active chapter.
        click(&egui_ctx, &mut app, entry(&nodes, "Close window"));
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        assert!(
            help_window_node(&nodes).is_none(),
            "the × closed the window"
        );
        assert_eq!(app.help_window.showing(), None);

        click(&egui_ctx, &mut app, help_button(&nodes));
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(
            app.help_window.showing(),
            Some(("b", "beta-topic")),
            "the ? reopened the help on the active tool's chapter"
        );
        assert!(has_text(&nodes, "Beta does things."));
    }

    // ST-HELP-01
    #[test]
    fn the_tools_chapters_follow_the_registry_where_the_rail_draws_a_tool_last() {
        // Gamma is CLI-only and registered first, as the Compiler is in a build
        // where it has no window: the rail draws Alpha and Beta, the window tools,
        // and then Gamma among the planned entries, while the help keeps the
        // registry's order.
        const PLANNED: &[PlannedTool] = &[PlannedTool {
            id: "c",
            label: "Gamma",
            icon: "c",
        }];
        let gamma = HelpSection {
            title: "Gamma",
            ..beta_section()
        };
        let (c, calls_c) = stub_help("c", "Gamma", None, gamma);
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
        let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
        let dir = TestDir::new("help_rail_order");
        let Shell { mut app, .. } = shell_in(
            test_settings(dir.path()),
            vec![c, a, b],
            PLANNED,
            &["c"],
            AppPaths {
                exe_dir: PathBuf::from("exe"),
                data_dir: Some(dir.path().to_path_buf()),
            },
            None,
            vec![calls_c, calls_a, calls_b],
        );
        let egui_ctx = test_context();

        // The texts of `nodes`' widgets of `roles`, top to bottom: a button's or a
        // header's text is its label, a planned entry's its value.
        fn top_down<'a>(nodes: &'a [accesskit::Node], roles: &[Role]) -> Vec<&'a str> {
            let mut found: Vec<_> = nodes
                .iter()
                .filter(|node| roles.contains(&node.role()))
                .filter_map(|node| Some((node.bounds()?.y0, node.label().or(node.value())?)))
                .collect();
            found.sort_by(|x, y| x.0.total_cmp(&y.0));
            found.into_iter().map(|(_, text)| text).collect()
        }
        // Before the help opens, the frame holds the rail alone.
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        let rail: Vec<_> = top_down(&nodes, &[Role::Button, Role::Label])
            .into_iter()
            .filter(|text| ["Alpha", "Beta", "Gamma"].contains(text))
            .collect();
        assert_eq!(rail, ["Alpha", "Beta", "Gamma"], "the rail's order");

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(
            top_down(&nodes, &[Role::DisclosureTriangle]),
            [
                "Setting up",
                "First run and data location",
                "Updates",
                "Reporting a problem",
                "What's new",
                "Gamma",
                "Alpha",
                "Beta"
            ],
            "the help tree's chapters: the core ones, then the tools' in registry order"
        );
    }

    // ST-HELP-02
    #[test]
    fn the_search_lists_row_and_paragraph_hits_and_jumps_to_them() {
        let dir = TestDir::new("help_search");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        // A catalog code lists its row as "<chapter> › Messages › <code>: <when>".
        let nodes = search_for(&egui_ctx, &mut app, "beta_warn").nodes;
        click(
            &egui_ctx,
            &mut app,
            entry(&nodes, "Beta › Messages › beta_warn: beta warns"),
        );
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(app.help_window.showing(), Some(("b", "messages")));
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("beta_warn")),
            "the clicked code is the highlight"
        );
        assert!(
            app.help_window.search_text().is_empty(),
            "the click cleared the box"
        );
        assert!(has_text(&nodes, "beta warns"), "the row is drawn");

        // A topic body's word, in another letter case, lists the paragraph hit as
        // "<chapter> › <topic> › <its first matching line>".
        click(&egui_ctx, &mut app, search_box(&nodes));
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::Text("TeAmS".to_owned())],
            true,
        );
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        click(
            &egui_ctx,
            &mut app,
            entry(
                &nodes,
                "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
            ),
        );
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
        assert_eq!(
            app.help_window.highlight(),
            (Some(0), None),
            "the clicked paragraph is the highlight"
        );
        assert!(has_text(&nodes, "Alpha keeps its TEAMS in a folder."));

        // A string in no topic: the empty result.
        click(&egui_ctx, &mut app, search_box(&nodes));
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::Text("zzz no hit".to_owned())],
            true,
        );
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        assert!(has_text(&nodes, "Nothing matches."));
    }

    // The draft's `.help-res .sel { display: block }`: every result is the
    // pane's whole width, a longer and a shorter one spanning the same range
    // to the pane's right edge (the window content's, less the panel's own
    // margin).
    #[test]
    fn every_result_row_spans_the_panes_width() {
        let dir = TestDir::new("help_res_span");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        search_for(&egui_ctx, &mut app, "alpha");
        let nodes = clock_settled(&egui_ctx, &mut app, 0.4).nodes;

        let bounds = |label: &str| {
            nodes
                .iter()
                .find(|node| node.label() == Some(label))
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("no result {label:?}"))
        };
        // "alpha" hits four entries of different label lengths: the pane's
        // right edge is the search box's (the window content's right) less
        // the central panel's inner margin.
        let right = search_box(&nodes).bounds().expect("search box bounds").x1
            - f64::from(
                egui::Frame::central_panel(&egui_ctx.style_of(egui_ctx.theme()))
                    .inner_margin
                    .right,
            );
        for label in [
            "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
            "Alpha › Alpha more › More of alpha.",
            "Alpha › Messages › alpha_info: alpha informs",
            "Alpha › Messages › alpha_error: alpha fails",
        ] {
            let entry = bounds(label);
            assert!(
                (entry.x1 - right).abs() <= 0.5,
                "{label:?} reaches the pane's right edge: {} vs {right}",
                entry.x1
            );
            assert!(
                (entry.x0 - bounds("Alpha › Alpha start › Alpha keeps its TEAMS in a folder.").x0)
                    .abs()
                    <= 0.5,
                "{label:?} shares the first result's left edge: {entry:?}"
            );
        }
    }

    // The draft's `text-overflow: ellipsis` on the same rule: a result longer
    // than the pane shows on one line ending in "…", not wrapped over two.
    #[test]
    fn a_result_too_long_for_the_pane_is_one_row_ending_in_an_ellipsis() {
        let dir = TestDir::new("help_res_elide");
        let mut alpha = alpha_section();
        alpha.topics[0].body = Box::leak("zzwide ".repeat(40).into_boxed_str());
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        search_for(&egui_ctx, &mut app, "zzwide");
        let out = clock_settled(&egui_ctx, &mut app, 0.4);

        let label = format!("Alpha › Alpha start › {}", "zzwide ".repeat(40).trim_end());
        let entry = out
            .nodes
            .iter()
            .find(|node| node.label() == Some(label.as_str()))
            .and_then(accesskit::Node::bounds)
            .expect("the long result is drawn");
        assert!(
            entry.height() < 20.0,
            "the result is one row high: {entry:?}"
        );
        let text = text_shape(&out, &label);
        assert!(text.galley.elided, "the galley is truncated");
        assert_eq!(text.galley.rows.len(), 1, "the result is one galley row");
        let last = text
            .galley
            .rows
            .last()
            .and_then(|row| row.glyphs.last())
            .expect("the galley's last glyph");
        assert_eq!(last.chr, '…', "the line ends in the ellipsis");
    }

    // ST-HELP-03
    #[test]
    fn an_in_doc_link_opens_the_topic_it_names() {
        let dir = TestDir::new("help_link");
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
        let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a, b],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a, calls_b],
        );
        let egui_ctx = test_context();

        // Alpha's chapter opens on `alpha-start`, whose second paragraph holds the link.
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
        click(&egui_ctx, &mut app, entry(&nodes, "the other"));
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(
            app.help_window.showing(),
            Some(("b", "beta-topic")),
            "the in-doc link jumped to Beta's topic"
        );
        assert!(has_text(&nodes, "Beta does things."));
    }

    // ST-HELP-03
    #[test]
    fn a_log_lines_message_code_opens_the_help_at_its_catalog_row() {
        let dir = TestDir::new("help_loglink");
        // Alpha's view is a log panel showing a finding line of its own catalog.
        let (a, calls_a) = stub_log(
            "a",
            "Alpha",
            alpha_section(),
            vec![LogLine {
                severity: Severity::Error,
                code: Some(MessageCode {
                    tool_id: "a",
                    code: Cow::Borrowed("alpha_error"),
                }),
                head: "Error - /a/ - ".to_owned(),
                body: "alpha_error at Players/01 - T".to_owned(),
            }],
        );
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        // egui reports a `ui.link` as a `Link` node carrying its text in `label`
        // (egui 0.37's `Role`, replacing `WidgetType`).
        let nodes = idle(&egui_ctx, &mut app, 2).nodes;
        let link = nodes
            .iter()
            .find(|node| node.role() == Role::Link && node.label() == Some("alpha_error"))
            .expect("the code's link node");
        click(&egui_ctx, &mut app, link);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(
            app.help_window.showing(),
            Some(("a", "messages")),
            "the help opened at the code's Messages topic"
        );
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("alpha_error")),
            "the row is highlighted"
        );
        assert!(has_text(&nodes, "alpha fails"), "the row is drawn");
    }

    #[test]
    fn an_openhelp_notice_opens_the_window_at_the_target_closing_a_modal() {
        let dir = TestDir::new("help_notice");
        let Shell { mut app, ctx, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        // A notice whose action is OpenHelp opens the window at the target, the
        // anchor highlighted.
        ctx.notify(Notice {
            text: "see the help".to_owned(),
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Read up".to_owned(),
                effect: ActionEffect::OpenHelp(HelpTarget {
                    tool: "b".to_owned(),
                    topic: Some("messages".to_owned()),
                    anchor: Some("beta_warn".to_owned()),
                }),
            }),
        });
        let nodes = idle(&egui_ctx, &mut app, 2).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Read up"));
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert_eq!(app.help_window.showing(), Some(("b", "messages")));
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("beta_warn")),
            "the notice's anchor is the highlight"
        );
        assert!(has_text(&nodes, "beta warns"), "the row is drawn");

        // Opening the help while the settings menu is open closes the menu.
        let nodes = frame(&egui_ctx, &mut app, Vec::new(), true).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, SETTINGS_LABEL));
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(has_text(&nodes, "Threads"), "the settings menu is open");
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(
            !has_text(&nodes, "Threads"),
            "opening the help closed the menu"
        );
        assert_eq!(app.help_window.showing(), Some(("b", "beta-topic")));

        // The same with the report dialog open. The help window covers the
        // opened sidebar's tail entries and takes the clicks there, so the
        // pointer leaves the rail and the rail's own entry opens the dialog:
        // its icon is the part of the sidebar the window leaves uncovered.
        let nodes = frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(400.0, 300.0))],
            true,
        )
        .nodes;
        click(
            &egui_ctx,
            &mut app,
            entry(&nodes, crate::shell::sidebar::REPORT_LABEL),
        );
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(has_label(&nodes, "Save…"), "the report dialog is open");
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 1.0).nodes;
        assert!(
            !has_label(&nodes, "Save…"),
            "opening the help closed the report dialog"
        );
    }

    #[test]
    fn a_long_catalog_cell_wraps_inside_the_pane() {
        let dir = TestDir::new("help_wrap");
        // A When cell the Compiler's size: ~400 characters.
        let long = Box::leak("plain words and more words ".repeat(16).into_boxed_str());
        let mut section = alpha_section();
        section.messages[0].when = long;
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

        // The wrapped label is the `Label` node carrying the whole cell text; its
        // `TextRun` children are per row (each one line tall).
        let cell = nodes
            .iter()
            .find(|node| {
                node.role() == Role::Label
                    && node.value().is_some_and(|text| text.contains("more words"))
            })
            .expect("the when cell's label node")
            .bounds()
            .unwrap();
        let code = nodes
            .iter()
            .find(|node| node.value() == Some("alpha_info"))
            .expect("the code cell's text node")
            .bounds()
            .unwrap();
        let effect = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some("alpha notes"))
            .expect("the effect cell's label node")
            .bounds()
            .unwrap();
        // The When cell is at least a third of the row it spans. Its right edge is not
        // checked against the window: AccessKit clips node bounds to the window, so that
        // check cannot fail; `text_column_width`'s own test holds the width.
        let row_width = effect.x1 - code.x0;
        assert!(
            cell.width() >= row_width / 3.0,
            "the When cell is at least a third of the row's width: {} >= {}",
            cell.width(),
            row_width / 3.0,
        );
        assert!(
            cell.height() > 2.0 * code.height(),
            "the long cell wraps onto several lines: {} vs {}",
            cell.height(),
            code.height(),
        );
    }

    #[test]
    fn a_wrapping_catalog_cell_pushes_the_next_row_down() {
        let dir = TestDir::new("help_rowheight");
        let mut section = alpha_section();
        // Long enough to wrap onto at least four lines in the default window.
        let long = Box::leak(
            "a condition long enough to need several wrapped lines in the pane "
                .repeat(4)
                .into_boxed_str(),
        );
        section.messages = vec![
            CatalogRow {
                code: "first_code",
                severity: "Info",
                when: long,
                effect: "first effect",
            },
            CatalogRow {
                code: "second_code",
                severity: "Warning",
                when: "second",
                effect: "second effect",
            },
            CatalogRow {
                code: "third_code",
                severity: "Error",
                when: "third",
                effect: "third effect",
            },
        ];
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

        let when = label_bounds(&nodes, "condition long enough")
            .expect("the long When cell")
            .bounds()
            .unwrap();
        let second = label_bounds(&nodes, "second_code")
            .expect("the second row's code")
            .bounds()
            .unwrap();
        let third = label_bounds(&nodes, "third_code")
            .expect("the third row's code")
            .bounds()
            .unwrap();
        // All three are inside the window: the vertical bounds are real, not
        // window-clipped.
        let window = help_window_node(&nodes)
            .expect("the help window is drawn")
            .bounds()
            .unwrap();
        for (name, bounds) in [("when", when), ("second", second), ("third", third)] {
            assert!(
                bounds.y0 >= window.y0 && bounds.y1 <= window.y1,
                "{name} is in view: {bounds:?} vs {window:?}"
            );
        }
        assert!(
            when.height() > 3.0 * second.height(),
            "the When cell wraps onto at least four lines: {} vs {}",
            when.height(),
            second.height()
        );
        assert!(
            second.y0 >= when.y1,
            "the second row starts at or below the long cell's bottom: {} >= {}",
            second.y0,
            when.y1
        );
        assert!(
            third.y0 >= second.y1,
            "the third row starts at or below the second's bottom: {} >= {}",
            third.y0,
            second.y1
        );
    }

    // The Messages table is a drafts' `table.grid`: its one-line rows stand 19 apart, a
    // 15-point line of text and the forms' row spacing of 4, as the draft's header row
    // measures in a browser.
    #[test]
    fn one_line_catalog_rows_stand_19_apart() {
        let dir = TestDir::new("help_rowpitch");
        let mut section = alpha_section();
        section.messages = ["first_code", "second_code", "third_code"]
            .into_iter()
            .map(|code| CatalogRow {
                code,
                severity: "Info",
                when: "short",
                effect: "short effect",
            })
            .collect();
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;

        let top = |code: &str| {
            label_bounds(&nodes, code)
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("the {code} row"))
                .y0
        };
        for (upper, lower) in [("first_code", "second_code"), ("second_code", "third_code")] {
            let pitch = top(lower) - top(upper);
            assert!(
                (pitch - 19.0).abs() <= 0.5,
                "{lower} stands 19 under {upper}, not {pitch}"
            );
        }
    }

    #[test]
    fn f1_opens_nothing_while_the_first_run_dialog_is_up() {
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha_section());
        let dir = TestDir::new("help_firstrun");
        // No data directory: the first-run dialog is up and nothing else is drawn.
        let Shell { mut app, .. } =
            shell_with(test_settings(dir.path()), vec![a], &[], None, vec![calls_a]);
        let egui_ctx = test_context();

        let nodes = frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true).nodes;
        assert!(
            help_window_node(&nodes).is_none(),
            "F1 opens nothing while the first-run dialog is up"
        );
        assert_eq!(app.help_window.showing(), None);
    }

    #[test]
    fn the_tree_marks_the_current_topic_entry_selected() {
        let dir = TestDir::new("help_sel");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        // A selectable_label reports its selected state as a toggle; the open
        // chapter's first topic is selected, the rest are not.
        let toggled = |nodes: &[accesskit::Node], label: &str| {
            nodes
                .iter()
                .find(|node| node.role() == Role::Button && node.label() == Some(label))
                .map(|node| node.toggled())
        };
        assert_eq!(toggled(&nodes, "Beta topic"), Some(Some(Toggled::True)));
        assert_eq!(toggled(&nodes, "Beta more"), Some(Some(Toggled::False)));
        assert_eq!(toggled(&nodes, "Messages"), Some(Some(Toggled::False)));

        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(toggled(&nodes, "Beta topic"), Some(Some(Toggled::False)));
        assert_eq!(toggled(&nodes, "Beta more"), Some(Some(Toggled::False)));
        assert_eq!(toggled(&nodes, "Messages"), Some(Some(Toggled::True)));
    }

    // The window's title bar draws its title in the window-title style (the
    // drafts' `.help-win .title`): 14 points in the strong colour, where egui's
    // title bar falls back to `Heading`'s 15.
    #[test]
    fn the_help_windows_title_is_14_points_and_strong() {
        let dir = TestDir::new("help_title");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let shapes = clock_settled(&egui_ctx, &mut app, 0.5).shapes;
        let strong = egui_ctx
            .style_of(egui_ctx.theme())
            .visuals
            .strong_text_color();
        let titles: Vec<(f32, egui::Color32)> = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text() == "Help (WIP)" => {
                    let format = &shape.galley.job.sections[0].format;
                    Some((format.font_id.size, format.color))
                }
                _ => None,
            })
            .collect();
        assert!(
            titles.contains(&(14.0, strong)),
            "the title among the texts \"Help (WIP)\": {titles:?}"
        );
    }

    #[test]
    fn the_severity_color_matches_the_severity() {
        let visuals = egui::Visuals::dark();
        for severity in ["Error", "Fatal", "Error or Fatal", "Error or Warning"] {
            assert_eq!(
                severity_color(severity, &visuals),
                visuals.error_fg_color,
                "{severity}"
            );
        }
        assert_eq!(severity_color("Warning", &visuals), visuals.warn_fg_color);
        assert_eq!(severity_color("Info", &visuals), visuals.weak_text_color());
    }

    #[test]
    fn an_unknown_target_falls_back_to_the_active_tool_then_the_first_chapter() {
        let mut window = HelpWindow::new(sections());
        let target = |tool: &str| HelpTarget {
            tool: tool.to_owned(),
            topic: None,
            anchor: None,
        };
        window.open(&target("nope"), "b");
        assert_eq!(window.showing(), Some(("b", "b-one")));
        window.open(&target("nope"), "zz");
        assert_eq!(window.showing(), Some(("a", "a-one")));
    }

    // egui raises a pressed layer over the others of its `Order`, so a window drawn
    // over the help (the grid's detail window, when a finding's code asks for the
    // help) would take a click's frame; while the help is open its layer is moved to
    // the top on every frame, so a retarget and any click leave it above.
    #[test]
    fn help_stays_on_top_of_the_window_it_covers() {
        assert_help_stays_above("cover", |ui| {
            let cover = egui::Window::new("Cover")
                .id(egui::Id::unique("cover"))
                .fixed_pos(egui::pos2(560.0, 420.0))
                .default_size(egui::vec2(300.0, 210.0));
            crate::widgets::show_window(ui.ctx(), cover, |ui| {
                ui.label("the window over the help");
            });
        });
    }

    // A tool's start page (the Save editor's and the Ruleset editor's, with nothing
    // open) is a window like the others: the help stays above it, as in the drafts.
    #[test]
    fn help_stays_on_top_of_a_start_page() {
        assert_help_stays_above("start-page", |ui| {
            let corner =
                egui::Rect::from_min_max(egui::pos2(540.0, 400.0), egui::pos2(940.0, 720.0));
            let page = ui.new_child(egui::UiBuilder::new().max_rect(corner));
            crate::widgets::dialog_page(&page, egui::Id::unique("start-page"), "Start", |ui| {
                ui.label("the start page under the help");
            });
        });
    }

    /// Opens the help window with `cover` drawn after it each frame (an area whose
    /// id is `cover_id`, over the help's lower right and reaching past its right
    /// edge), then asserts the help is on top where they overlap: at first, after a
    /// click there, after a click on the cover's own part, and after a retarget.
    fn assert_help_stays_above(cover_id: &str, cover: impl Fn(&mut egui::Ui)) {
        let egui_ctx = test_context();
        let mut window = HelpWindow::new(vec![("a", alpha_section())]);
        let target = |topic: &str| HelpTarget {
            tool: "a".to_owned(),
            topic: Some(topic.to_owned()),
            anchor: None,
        };
        let help_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("help-window"));
        let cover_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique(cover_id));
        // Where each window stands is read off their areas once drawn.
        let show = |window: &mut HelpWindow, events: Vec<egui::Event>| {
            egui_ctx
                .run_ui(raw_input(events, true, None, None), |ui| {
                    window.show(ui.ctx());
                    cover(ui);
                })
                .drop_without_applying_deltas();
        };
        let pointer = |at: egui::Pos2, pressed: bool| {
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ]
        };

        window.open(&target("alpha-start"), "a");
        show(&mut window, Vec::new());
        show(&mut window, Vec::new());
        let rect = |layer: egui::LayerId| {
            egui::AreaState::load(&egui_ctx, layer.id)
                .map(|state| state.rect())
                .expect("the window drew")
        };
        let (help_rect, cover_rect) = (rect(help_layer), rect(cover_layer));
        // A point inside them both, and one on the cover's part the help does
        // not reach: the two ends of the cover's overlap sliver.
        let both = help_rect.intersect(cover_rect).center();
        let bare = egui::pos2(
            (cover_rect.right() + help_rect.right().max(cover_rect.left())) / 2.0,
            cover_rect.center().y,
        );
        assert!(
            help_rect.contains(both)
                && cover_rect.contains(both)
                && !help_rect.contains(bare)
                && cover_rect.contains(bare),
            "premise: the windows share {both:?}, the cover alone holds {bare:?}: \
             {help_rect:?} {cover_rect:?}"
        );
        // Before any click the layers already read right: the start page's
        // cover on its own `Middle` layer under the help's.
        assert_eq!(
            egui_ctx.layer_id_at(bare),
            Some(cover_layer),
            "the cover's own part reads the cover's layer before any click"
        );
        assert_eq!(
            egui_ctx.layer_id_at(both),
            Some(help_layer),
            "the overlap reads the help's layer before any click"
        );

        // A click where the windows overlap lands on the help, which is on top.
        show(&mut window, pointer(both, true));
        show(&mut window, pointer(both, false));
        assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));

        // A click on the cover's own part does not cover the help either: its layer
        // is moved to the top on every frame, so after the click it still is.
        show(&mut window, pointer(bare, true));
        show(&mut window, pointer(bare, false));
        assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));

        // A second `open` retargets the window: it stays on top.
        window.open(&target("alpha-more"), "a");
        show(&mut window, Vec::new());
        assert_eq!(egui_ctx.layer_id_at(both), Some(help_layer));
    }

    /// `beta_section` with 60 catalog rows: a Messages table longer than the pane,
    /// so a jump to a row inside it scrolls.
    fn rows_section() -> HelpSection {
        let mut section = beta_section();
        section.messages = (0..60)
            .map(|index| CatalogRow {
                code: Box::leak(format!("row_{index:02}").into_boxed_str()),
                severity: "Info",
                when: "when it happens",
                effect: "what the tool does",
            })
            .collect();
        section
    }

    /// A stub whose first topic is one-line paragraphs: the first is findable by text,
    /// the paragraph at index 55 (`zzdistinct`) is the search jump's target, and
    /// `tail` paragraphs follow it — a test that scrolls the target to the pane's
    /// top needs enough under it for the pane to reach.
    fn long_section(tail: usize) -> HelpSection {
        let body = "firstpara opener.\n\n".to_owned()
            + &"filler text.\n\n".repeat(54)
            + "zzdistinct target.\n\n"
            + &"filler text.\n\n".repeat(tail);
        HelpSection {
            title: "Long",
            topics: vec![HelpTopic {
                slug: "long",
                title: "Long topic",
                body: Box::leak(body.into_boxed_str()),
            }],
            messages: Vec::new(),
        }
    }

    /// A stub whose one topic is a single list paragraph of 120 items,
    /// `- item NN of the list`, item 70's text `item70` instead (`item 70`,
    /// or `item **70**` to split the painted line into runs): taller than the
    /// topic pane at the default window with room to scroll below item 70, so
    /// a search jump into it must find the matching line rather than the
    /// paragraph's top. A paragraph `tail of the list` follows it, drawn after
    /// the hit paragraph has given the pane its clip back.
    fn list_section(item70: &str) -> HelpSection {
        let items = (1..=120)
            .map(|index| {
                if index == 70 {
                    format!("- {item70} of the list")
                } else {
                    format!("- item {index:02} of the list")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let body = format!("{items}\n\ntail of the list");
        HelpSection {
            title: "Long",
            topics: vec![HelpTopic {
                slug: "long",
                title: "Long topic",
                body: Box::leak(body.into_boxed_str()),
            }],
            messages: Vec::new(),
        }
    }

    /// A shell whose one help chapter is [`list_section`]`(item70)`.
    fn list_shell(dir: &TestDir, item70: &str) -> Shell {
        let (a, calls_a) = stub_help("a", "Long", None, list_section(item70));
        shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        )
    }

    /// The topic pane's top edge: the y just under the search box.
    fn pane_top(nodes: &[accesskit::Node]) -> f64 {
        search_box(nodes).bounds().expect("search box bounds").y1
    }

    /// The topic pane's visible top edge as its scroll's clip marks it: the
    /// `clip_rect.min.y` of the `Shape::Text` `text` paints inside the pane.
    fn pane_clip_top(shapes: &[egui::epaint::ClippedShape], text: &str) -> f64 {
        shapes
            .iter()
            .find(|clipped| {
                matches!(&clipped.shape, egui::Shape::Text(shape) if shape.galley.text() == text)
            })
            .map(|clipped| f64::from(clipped.clip_rect.min.y))
            .unwrap_or_else(|| panic!("no painted text {text:?} in the pane"))
    }

    /// The tree panel's separator line, the vertical line in `separator`'s
    /// stroke under the search box that spans the panel's height (an open
    /// chapter's indent line shares the stroke but is shorter; the shell's
    /// sidebar edge shares it too but starts above the box).
    fn tree_right_edge(out: &FrameOutput, separator: egui::Stroke) -> f64 {
        let below_box = search_box(&out.nodes)
            .bounds()
            .expect("the search box carries bounds")
            .y1;
        out.shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke }
                    if *stroke == separator
                        && points[0].x == points[1].x
                        && f64::from(points[0].y.min(points[1].y)) > below_box =>
                {
                    Some((points[0].x, (points[1].y - points[0].y).abs()))
                }
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(x, _)| f64::from(x))
            .expect("the tree panel's separator line")
    }

    /// A `Label` node's bounds by its value.
    fn label_bounds<'a>(nodes: &'a [accesskit::Node], text: &str) -> Option<&'a accesskit::Node> {
        nodes.iter().find(|node| {
            node.role() == Role::Label && node.value().is_some_and(|v| v.contains(text))
        })
    }

    #[test]
    fn a_topics_paragraphs_stand_8_apart() {
        let dir = TestDir::new("help_paragap");
        let (_, alpha) = sections().remove(0);
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "a-one")));
        let bounds = |text: &str| {
            label_bounds(&nodes, text)
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("the paragraph {text:?} has bounds"))
        };
        let first = bounds("Alpha writes TEAMS.");
        let second = bounds("Second paragraph.");
        assert!(
            first.y0 >= pane_top(&nodes),
            "premise: the first paragraph is in the pane"
        );
        let gap = second.y0 - first.y1;
        assert!((gap - 8.0).abs() <= 0.5, "the paragraphs' gap: {gap}");
    }

    #[test]
    fn a_long_paragraph_wraps_at_720_in_a_wider_pane() {
        let dir = TestDir::new("help_readwidth");
        let body = "A sentence long enough to wrap the paragraph over several lines. ".repeat(20);
        let section = HelpSection {
            title: "Alpha",
            topics: vec![HelpTopic {
                slug: "alpha-long",
                title: "Alpha long",
                body: Box::leak(body.into_boxed_str()),
            }],
            messages: Vec::new(),
        };
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();
        let input = |events: Vec<egui::Event>, time: Option<f64>| {
            let mut input = raw_input(events, true, time, None);
            input.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            ));
            input
        };

        let out = open_help_on_screen(&egui_ctx, &mut app, input);
        let pane_right = help_window_node(&out.nodes)
            .and_then(accesskit::Node::bounds)
            .expect("the help window's bounds")
            .x1;
        let paragraph = label_bounds(&out.nodes, "A sentence long enough")
            .and_then(accesskit::Node::bounds)
            .expect("the paragraph's bounds");
        assert!(
            pane_right - paragraph.x0 > 760.0,
            "premise: the pane is wider than 720 ({} from the paragraph's left)",
            pane_right - paragraph.x0
        );
        let width = paragraph.width();
        assert!(
            width > 700.0 && width <= 720.0,
            "the paragraph wraps at 720: {width}"
        );
    }

    #[test]
    fn the_highlighted_paragraph_is_scrolled_into_view() {
        let dir = TestDir::new("help_parascroll");
        let (a, calls_a) = stub_help("a", "Long", None, long_section(5));
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        let nodes = jump_through_search(
            &egui_ctx,
            &mut app,
            "zzdistinct",
            "Long › Long topic › zzdistinct target.",
        )
        .nodes;
        assert_eq!(
            app.help_window.highlight(),
            (Some(55), None),
            "the 55th paragraph is the highlight"
        );

        let window = help_window_node(&nodes)
            .expect("the window is drawn")
            .bounds()
            .unwrap();
        let target =
            label_bounds(&nodes, "zzdistinct target").expect("the highlighted paragraph's node");
        assert!(
            target.bounds().unwrap().y1 <= window.y1,
            "the paragraph is inside the window: {} <= {}",
            target.bounds().unwrap().y1,
            window.y1
        );
        // The first paragraph scrolled away above the pane's top.
        let first = label_bounds(&nodes, "firstpara opener");
        if let Some(first) = first {
            assert!(
                first.bounds().unwrap().y1 <= pane_top(&nodes),
                "the first paragraph is scrolled out of view: {} <= {}",
                first.bounds().unwrap().y1,
                pane_top(&nodes)
            );
        }
    }

    // The same `hl.scrollIntoView()` for a paragraph hit: the highlighted
    // paragraph stands at the pane's top, the highlight frame's margin
    // under it.
    #[test]
    fn a_paragraph_jump_scrolls_the_paragraph_to_the_topic_panes_top() {
        let dir = TestDir::new("help_paratop");
        let (a, calls_a) = stub_help("a", "Long", None, long_section(30));
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "zzdistinct",
            "Long › Long topic › zzdistinct target.",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(55), None),
            "premise: the 55th paragraph is the highlight"
        );

        let target = label_bounds(&out.nodes, "zzdistinct target")
            .expect("the highlighted paragraph's node");
        // The pane's visible top edge, read off the scrolled clip of the
        // paragraph's own text shape; egui lands the scrolled-to rect's top
        // `item_spacing` under it, the highlight frame's margin under that.
        let clip_top = pane_clip_top(&out.shapes, "zzdistinct target.");
        let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y + 4.0);
        let gap = target.bounds().unwrap().y0 - clip_top;
        assert!(
            (gap - expected).abs() <= 0.5,
            "the paragraph's top stands at the pane's top: {gap} (the scroll's \
             {expected} expected)"
        );
    }

    #[test]
    fn a_jump_scrolls_the_pane_to_its_top_only_once() {
        let dir = TestDir::new("help_scrolltop");
        let (a, calls_a) = stub_help("a", "Long", None, long_section(5));
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        // The first paragraph is in view at the top.
        let first = label_bounds(&nodes, "firstpara opener").expect("first paragraph");
        assert!(first.bounds().unwrap().y0 >= pane_top(&nodes));

        // Wheel down over the topic pane: the first paragraph leaves the view and
        // stays gone (no snap back).
        let pane_pos = centre(help_window_node(&nodes).expect("the window is drawn"));
        frame(
            &egui_ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(pane_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -200.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::default(),
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
            true,
        );
        // egui smooths wheel input across frames: the queued delta drains over a few.
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let first = label_bounds(&nodes, "firstpara opener");
        assert!(
            first.is_none() || first.unwrap().bounds().unwrap().y1 <= pane_top(&nodes),
            "the first paragraph is scrolled out of view and stays gone"
        );

        // A topic jump scrolls the pane back to its top.
        click(&egui_ctx, &mut app, entry(&nodes, "Long topic"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.6).nodes;
        let first = label_bounds(&nodes, "firstpara opener").expect("first paragraph");
        assert!(
            first.bounds().unwrap().y0 >= pane_top(&nodes) - 1.0,
            "the jump brought the first paragraph back into view: {} >= {}",
            first.bounds().unwrap().y0,
            pane_top(&nodes)
        );
    }

    // A search hit in a paragraph taller than the pane (a long list is one
    // paragraph) opens at the matching line, the draft's `hitLine`, the whole
    // paragraph still marked green.
    #[test]
    fn a_tall_paragraphs_hit_scrolls_to_the_matching_line() {
        let dir = TestDir::new("help_hitline");
        for (theme, green) in HIT_GREENS {
            let Shell {
                mut app, settings, ..
            } = list_shell(&dir, "item 70");
            settings.lock().unwrap().common.theme = theme;
            let egui_ctx = test_context();

            let out = jump_through_search(
                &egui_ctx,
                &mut app,
                "item 70 of",
                "Long › Long topic › item 70 of the list",
            );
            assert_eq!(
                app.help_window.highlight(),
                (Some(0), None),
                "premise: the jump marked the list paragraph ({theme:?})"
            );

            // The matching line's top stands at the pane's top: a
            // `scroll_to_rect` lands the rect's top `item_spacing` under the
            // clip, as `a_paragraph_jump_scrolls_the_paragraph_to_the_topic_panes_top`
            // measures a paragraph's.
            let clip_top = pane_clip_top(&out.shapes, "item 70 of the list");
            let target =
                label_bounds(&out.nodes, "item 70 of the list").expect("the matching line's node");
            let gap = target.bounds().unwrap().y0 - clip_top;
            let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
            assert!(
                (gap - expected).abs() <= 0.5,
                "the matching line's top stands at the pane's top: {gap} \
                 ({expected} expected) ({theme:?})"
            );

            // The mark still fills the whole paragraph: its top stands above
            // the pane's visible top.
            let mark = out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.fill == green => Some(shape.rect),
                    _ => None,
                })
                .expect("the hit green fills the paragraph");
            assert!(
                f64::from(mark.top()) < clip_top,
                "the paragraph's mark reaches above the pane's top ({theme:?})"
            );
        }
    }

    // The same landing when the match crosses a bold run: `70 of the` starts
    // inside the strong galley and ends in the plain one after it, so a
    // search confined to one galley's text finds nothing and the paragraph
    // would open at its top instead.
    #[test]
    fn a_tall_paragraphs_hit_across_a_bold_run_scrolls_to_the_line() {
        let dir = TestDir::new("help_hitlinebold");
        let Shell { mut app, .. } = list_shell(&dir, "item **70**");
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "70 of the",
            "Long › Long topic › item 70 of the list",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(0), None),
            "premise: the jump marked the list paragraph"
        );

        // The bold run splits the line's text into `item `, `70` and
        // ` of the list` galleys, so no one label holds the whole line: the
        // `70` shape's row is measured where the scroll put it — the rect's
        // top `item_spacing` under the clip, as `scroll_to_rect` lands it.
        let shape = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text() == "70" => Some(shape),
                _ => None,
            })
            .expect("the bold run's text is painted");
        let clip_top = pane_clip_top(&out.shapes, "70");
        let line = shape.galley.pos_from_cursor(egui::text::CCursor::new(0));
        let gap = f64::from(line.top() + shape.pos.y) - clip_top;
        let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
        assert!(
            (gap - expected).abs() <= 0.5,
            "the matching line's top stands at the pane's top: {gap} \
             ({expected} expected)"
        );
    }

    // A tree click after a search jump clears the kept needle and opens the
    // pane at the topic's top again.
    #[test]
    fn a_tree_click_after_a_search_jump_clears_the_needle() {
        let dir = TestDir::new("help_hitneedle");
        let Shell { mut app, .. } = list_shell(&dir, "item 70");
        let egui_ctx = test_context();

        let nodes = jump_through_search(
            &egui_ctx,
            &mut app,
            "item 70 of",
            "Long › Long topic › item 70 of the list",
        )
        .nodes;
        assert_eq!(
            app.help_window.needle(),
            Some("item 70 of"),
            "premise: the result's click kept the needle"
        );

        click(&egui_ctx, &mut app, entry(&nodes, "Long topic"));
        let out = clock_settled(&egui_ctx, &mut app, 0.5);
        assert_eq!(
            app.help_window.needle(),
            None,
            "the tree click cleared the needle"
        );
        assert!(app.help_window.search_text().is_empty());

        // The pane's top is the topic's again: the list's first item stands
        // under the heading, item 70 far below the pane.
        let clip_top = pane_clip_top(&out.shapes, "item 01 of the list");
        let first = label_bounds(&out.nodes, "item 01 of the list").expect("the list's first item");
        let first_gap = first.bounds().unwrap().y0 - clip_top;
        assert!(
            (0.0..200.0).contains(&first_gap),
            "the first item stands at the pane's top: {first_gap} under the clip"
        );
        let seventieth =
            label_bounds(&out.nodes, "item 70 of the list").expect("the list's seventieth item");
        let seventieth_gap = seventieth.bounds().unwrap().y0 - clip_top;
        assert!(
            seventieth_gap > 500.0,
            "item 70 stands below the pane's top again: {seventieth_gap} under the clip"
        );
    }

    // The frame the scroll is asked on draws the hit paragraph against an
    // unbounded clip so every line paints; each of its shapes' clip (its
    // text, its bullets, its green fill) is narrowed back to the pane, and
    // the paragraph after it is drawn in the pane's clip, so on no frame does
    // anything below the fold paint over the window.
    #[test]
    fn a_tall_paragraphs_hit_paints_nothing_outside_the_pane() {
        let dir = TestDir::new("help_hitclip");
        let Shell { mut app, .. } = list_shell(&dir, "item 70");
        let egui_ctx = test_context();

        let nodes = search_for(&egui_ctx, &mut app, "item 70 of").nodes;
        let mut frames = vec![click(
            &egui_ctx,
            &mut app,
            entry(&nodes, "Long › Long topic › item 70 of the list"),
        )];
        for _ in 0..10 {
            frames.push(frame_after(&egui_ctx, &mut app, 0.1));
        }
        let pane = frames
            .last()
            .unwrap()
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text() == "item 70 of the list" => {
                    Some(clipped.clip_rect)
                }
                _ => None,
            })
            .expect("premise: the jump brought item 70 into the pane");
        let greens = HIT_GREENS.map(|(_, green)| green);
        for (index, out) in frames.iter().enumerate() {
            for clipped in &out.shapes {
                let what = match &clipped.shape {
                    egui::Shape::Text(shape) if shape.galley.text().ends_with("of the list") => {
                        shape.galley.text().to_owned()
                    }
                    egui::Shape::Circle(_) => "a bullet".to_owned(),
                    egui::Shape::Rect(shape) if greens.contains(&shape.fill) => {
                        "the hit's fill".to_owned()
                    }
                    _ => continue,
                };
                assert!(
                    pane.contains_rect(clipped.clip_rect),
                    "frame {index}: {what} clipped to {:?}, outside the pane {pane:?}",
                    clipped.clip_rect
                );
            }
        }
    }

    #[test]
    fn an_openhelp_anchor_scrolls_the_catalog_row_into_view() {
        let dir = TestDir::new("help_rowscroll");
        let (b, calls_b) = stub_help("b", "Beta", None, rows_section());
        let Shell { mut app, ctx, .. } = shell_with(
            test_settings(dir.path()),
            vec![b],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_b],
        );
        let egui_ctx = test_context();

        ctx.notify(Notice {
            text: "open the help".to_owned(),
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Open help".to_owned(),
                effect: ActionEffect::OpenHelp(HelpTarget {
                    tool: "b".to_owned(),
                    topic: Some("messages".to_owned()),
                    anchor: Some("row_30".to_owned()),
                }),
            }),
        });
        let nodes = idle(&egui_ctx, &mut app, 2).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Open help"));
        clock_settled(&egui_ctx, &mut app, 0.4);
        frame_after(&egui_ctx, &mut app, 0.5);
        let nodes = frame_after(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(app.help_window.showing(), Some(("b", "messages")));
        assert_eq!(app.help_window.highlight(), (None, Some("row_30")));

        let window = help_window_node(&nodes)
            .expect("the window is drawn")
            .bounds()
            .unwrap();
        let row = label_bounds(&nodes, "row_30").expect("the row's code node");
        assert!(
            row.bounds().unwrap().y0 >= window.y0 && row.bounds().unwrap().y1 <= window.y1,
            "the anchored row is inside the window: {row:?}"
        );
        // A row scrolled away keeps a node but its bounds leave the window's span.
        for code in ["row_00", "row_59"] {
            let bounds = label_bounds(&nodes, code).and_then(|node| node.bounds());
            assert!(
                bounds.is_none_or(|rect| rect.y1 <= window.y0 || rect.y0 >= window.y1),
                "{code} is scrolled out of the window's vertical span: {bounds:?} vs {window:?}"
            );
        }
    }

    #[test]
    fn a_row_jump_scrolls_only_once() {
        let dir = TestDir::new("help_rowonce");
        let (egui_ctx, mut app, out) = jump_to_row_30(dir.path(), rows_section());
        let before = label_bounds(&out.nodes, "row_30")
            .expect("the anchored row")
            .bounds()
            .unwrap()
            .y0;

        // A member can scroll away from the anchored row: wheel down and it moves or
        // leaves the view.
        let pane_pos = centre(help_window_node(&out.nodes).expect("the window is drawn"));
        frame(
            &egui_ctx,
            &mut app,
            vec![
                egui::Event::PointerMoved(pane_pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -400.0),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::default(),
                    source: egui::MouseWheelSource::Wheel,
                },
            ],
            true,
        );
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let moved = match label_bounds(&nodes, "row_30") {
            Some(node) => before - node.bounds().unwrap().y0,
            None => f64::MAX,
        };
        assert!(
            moved >= 100.0,
            "the member scrolled 400 points: row_30 moved {moved:.1} up or out"
        );
    }

    /// `section` as the stub tool `b`'s help, opened at its `row_30` by a
    /// notice's Open help action: the frame once the jump's scroll has landed.
    /// The scroll animates over up to 0.3 s past a modal's settle frames:
    /// counted frames, then two clock steps, since the first can be the frame
    /// the scroll's target is set on.
    fn jump_to_row_30(
        dir: &std::path::Path,
        section: HelpSection,
    ) -> (egui::Context, StudioApp, FrameOutput) {
        let (b, calls_b) = stub_help("b", "Beta", None, section);
        let Shell { mut app, ctx, .. } = shell_with(
            test_settings(dir),
            vec![b],
            &[],
            Some(dir.to_path_buf()),
            vec![calls_b],
        );
        let egui_ctx = test_context();

        ctx.notify(Notice {
            text: "open the help".to_owned(),
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Open help".to_owned(),
                effect: ActionEffect::OpenHelp(HelpTarget {
                    tool: "b".to_owned(),
                    topic: Some("messages".to_owned()),
                    anchor: Some("row_30".to_owned()),
                }),
            }),
        });
        let nodes = idle(&egui_ctx, &mut app, 2).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Open help"));
        clock_settled(&egui_ctx, &mut app, 0.4);
        frame_after(&egui_ctx, &mut app, 0.5);
        let out = frame_after(&egui_ctx, &mut app, 0.5);
        assert_eq!(app.help_window.highlight(), (None, Some("row_30")));
        (egui_ctx, app, out)
    }

    // The draft's `hl.scrollIntoView()` stands the hit at the pane's top: a jump's
    // anchored row lands there, the scroll's own margin under it. The row's
    // When cell wraps over several lines, so the code cell stands in the row's
    // middle and the mark's top is the row's.
    #[test]
    fn a_row_jump_scrolls_the_row_to_the_topic_panes_top() {
        let dir = TestDir::new("help_rowtop");
        let mut section = rows_section();
        section.messages[30].when = Box::leak("when it happens ".repeat(12).into_boxed_str());
        let (egui_ctx, _app, out) = jump_to_row_30(dir.path(), section);

        let code = label_bounds(&out.nodes, "row_30").expect("the anchored row's code node");
        // The row's mark, the hit green over its four cells: its top is the
        // row's own, the code cell's standing in the row's middle.
        let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
        let mark = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == green && shape.rect.contains(centre(code)) =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .expect("the hit green marks the row");
        assert!(
            code.bounds().unwrap().y0 > f64::from(mark.min.y) + 1.0,
            "premise: a tall row's code cell stands under the row's top ({:?} vs {mark:?})",
            code.bounds().unwrap()
        );
        // The pane's visible top edge, read off the scrolled clip of the row's
        // own text shape; egui lands the scrolled-to rect's top `item_spacing`
        // under it.
        let clip_top = pane_clip_top(&out.shapes, "row_30");
        let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
        let gap = f64::from(mark.min.y) - clip_top;
        assert!(
            (gap - expected).abs() <= 0.5,
            "the mark's top stands at the pane's top: {gap} (the scroll's \
             {expected} expected)"
        );
    }

    // The mark is the four cells' union: a row tall on its Effect cell alone
    // still gets its green over the cell's text, first line to last.
    #[test]
    fn a_row_jump_marks_a_row_tall_on_its_effect_cell() {
        let dir = TestDir::new("help_roweff");
        let mut section = rows_section();
        section.messages[30].effect = Box::leak("effectwrap ".repeat(40).into_boxed_str());
        let (egui_ctx, _app, out) = jump_to_row_30(dir.path(), section);

        let code = label_bounds(&out.nodes, "row_30").expect("the anchored row's code node");
        let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
        let mark = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == green && shape.rect.contains(centre(code)) =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .expect("the hit green marks the row");

        // The Effect cell's painted text: its galleys wrapped over the cell's
        // lines, their union's top the first line's and its bottom the last's.
        let mut text = egui::Rect::NOTHING;
        for clipped in &out.shapes {
            if let egui::Shape::Text(shape) = &clipped.shape
                && shape.galley.text().contains("effectwrap")
            {
                text = text.union(egui::Rect::from_min_size(shape.pos, shape.galley.size()));
            }
        }
        assert_ne!(
            text,
            egui::Rect::NOTHING,
            "the Effect cell's text is painted"
        );
        assert!(
            mark.min.y <= text.min.y + 0.5,
            "the mark covers the Effect text's first line ({mark:?} vs {text:?})"
        );
        assert!(
            mark.max.y >= text.max.y - 0.5,
            "the mark covers the Effect text's last line ({mark:?} vs {text:?})"
        );
    }

    #[test]
    fn a_when_cell_link_jumps_to_its_target() {
        let dir = TestDir::new("help_celllink");
        let mut alpha = alpha_section();
        alpha.messages[0].when = "see [the other topic](b#beta-topic) for it";
        let (a, calls_a) = stub_help("a", "Alpha", None, alpha);
        let (b, calls_b) = stub_help("b", "Beta", None, beta_section());
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a, b],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a, calls_b],
        );
        let egui_ctx = test_context();

        // Alpha's chapter opens on `alpha-start`; click its Messages entry, then the
        // link in the first row's When cell.
        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "alpha-start")));
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "the other topic"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        assert_eq!(
            app.help_window.showing(),
            Some(("b", "beta-topic")),
            "the When cell's link jumped to Beta's topic"
        );
        assert!(has_text(&nodes, "Beta does things."));
    }

    #[test]
    fn a_tree_click_during_search_shows_the_topic() {
        let dir = TestDir::new("help_treeselect");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        let nodes = search_for(&egui_ctx, &mut app, "alpha").nodes;
        assert!(
            has_label(
                &nodes,
                "Alpha › Alpha start › Alpha keeps its TEAMS in a folder."
            ),
            "the results list is up"
        );

        // A click on another topic's tree entry (Beta's open chapter) jumps to it
        // and clears the box.
        click(&egui_ctx, &mut app, entry(&nodes, "Beta more"));
        clock_settled(&egui_ctx, &mut app, 0.5);
        assert!(
            app.help_window.search_text().is_empty(),
            "the tree click cleared the search box"
        );
        assert_eq!(
            app.help_window.showing(),
            Some(("b", "beta-more")),
            "the pane shows the clicked topic"
        );
    }

    #[test]
    fn the_text_column_budget_splits_what_is_left_after_the_short_columns() {
        // A 720-point window's pane yields roughly these inputs: the When and
        // Effect columns split 500 - 80 - 50 - 32 = 338, each 169.
        assert_eq!(
            text_column_width(500.0, 80.0, 50.0, 32.0),
            169.0,
            "(500 - 80 - 50 - 32) / 2"
        );
        // At the floor: the remaining budget goes under 30 points per column and
        // clamps there — (150 - 80 - 50 - 32) is negative, so 60 / 2 = 30.
        assert_eq!(text_column_width(150.0, 80.0, 50.0, 32.0), 30.0, "60 / 2");
    }

    #[test]
    fn the_catalog_grid_stays_inside_the_panes_width() {
        // AccessKit clips node bounds to the window, so a too-wide grid cannot be
        // caught from the drawn nodes; `ui.min_rect()` reads what the grid laid out.
        let long = Box::leak(
            "a condition long enough to wrap onto several lines when the column is narrow "
                .repeat(4)
                .into_boxed_str(),
        );
        let mut section = alpha_section();
        for row in &mut section.messages {
            row.when = long;
            row.effect = long;
        }
        let mut cache = CommonMarkCache::default();
        let egui_ctx = test_context();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 600.0),
            )),
            ..Default::default()
        };
        let mut width = 0.0;
        for _ in 0..2 {
            egui_ctx
                .run_ui(input(), |ui| {
                    messages(ui, &mut cache, &section, None, false);
                    width = ui.min_rect().width();
                })
                .drop_without_applying_deltas();
        }
        assert!(
            width <= 500.0,
            "the catalog grid is {width} wide on a 500-point pane"
        );
        assert!(
            width > 499.0,
            "the catalog grid meets the pane's right edge: {width} on a 500-point pane"
        );
    }

    /// The Compiler chapter's "What goes in an export" table, cut to its
    /// header, its rule and the `UniformParameter`, `placeholder_kit` and
    /// `referees` rows: a table wider than the pane.
    const EXPORTS_TABLE: &str = "\
| File | Replaces |
|---|---|
| `UniformParameter18.bin`, `UniformParameter19.bin` | The kit config file, when no installed CPK has it (PES 2018, and PES 2019 to 2021) |
| `placeholder_kit.dds` | The texture of a kit that has none |
| `referees_fox/`, `referees_prefox/` | The files of the referees CPK, each at its path in it (PES 2018 to 2021, and PES 2015 to 2017) |
";

    /// A shell over one chapter `a` ("Compiler") whose one topic "exports"
    /// ("What goes in an export") has `body`, for the topic-table tests.
    fn table_shell(dir: &std::path::Path, body: &'static str) -> Shell {
        let section = HelpSection {
            title: "Compiler",
            topics: vec![HelpTopic {
                slug: "exports",
                title: "What goes in an export",
                body,
            }],
            messages: Vec::new(),
        };
        let (a, calls_a) = stub_help("a", "Compiler", None, section);
        shell_with(
            test_settings(dir),
            vec![a],
            &[],
            Some(dir.to_path_buf()),
            vec![calls_a],
        )
    }

    /// The `TextFormat` of the painted text `needle` starts in: the galley
    /// section covering the needle's first byte.
    fn painted_section_format(
        shapes: &[egui::epaint::ClippedShape],
        needle: &str,
    ) -> egui::text::TextFormat {
        let shape = shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text().contains(needle) => Some(shape),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no painted text {needle:?}"));
        let at = shape
            .galley
            .text()
            .find(needle)
            .expect("the needle is in the galley's text");
        shape
            .galley
            .job
            .format_at_byte(egui::text::ByteIndex(at))
            .clone()
    }

    /// The topic pane's right edge: the search box's right (the window
    /// content's) less the central panel's inner margin, the results rows'
    /// own measure of the pane's width.
    fn pane_right(egui_ctx: &egui::Context, nodes: &[accesskit::Node]) -> f64 {
        search_box(nodes).bounds().expect("search box bounds").x1
            - f64::from(
                egui::Frame::central_panel(&egui_ctx.style_of(egui_ctx.theme()))
                    .inner_margin
                    .right,
            )
    }

    #[test]
    fn a_table_rule_allows_colons_and_padding() {
        assert!(is_table_rule("| --- | :-: |"));
        assert!(is_table_rule("|---|---|"));
        assert!(!is_table_rule("| a | b |"));
    }

    #[test]
    fn indented_pipe_lines_still_make_a_table() {
        assert!(is_table("  | a | b |\n  |---|---|\n  | c | d |"));
    }

    #[test]
    fn table_cells_keep_an_empty_cell_inside_the_row() {
        assert_eq!(table_cells("| a |  | c |"), ["a", "", "c"]);
    }

    #[test]
    fn table_column_widths_shares_the_room_the_gap_leaves() {
        // The naturals and the gap fit: each column keeps its natural width.
        assert_eq!(
            table_column_widths(500.0, &[100.0, 200.0], 8.0),
            vec![100.0, 200.0]
        );
        // They do not: the 400 points left after the gap split in the
        // naturals' 3:5 proportion — equal halves or unscaled naturals fail
        // here, and so does a gap left out (153, 255).
        assert_eq!(
            table_column_widths(408.0, &[300.0, 500.0], 8.0),
            vec![150.0, 250.0]
        );
        // The naturals fit only without the gap — 100 + 8 is over 104 — so
        // the 96 points left split evenly; keeping [50, 50] fails here.
        assert_eq!(
            table_column_widths(104.0, &[50.0, 50.0], 8.0),
            vec![48.0, 48.0]
        );
    }

    #[test]
    fn a_code_spans_cell_measures_in_the_monospace_style() {
        let egui_ctx = test_context();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 600.0),
            )),
            ..Default::default()
        };
        let mut widths = (0.0, 0.0, 0.0);
        for _ in 0..2 {
            egui_ctx
                .run_ui(input(), |ui| {
                    widths = (
                        unwrapped_width(ui, "placeholder_kit.dds", egui::TextStyle::Monospace),
                        unwrapped_width(ui, "placeholder_kit.dds", egui::TextStyle::Body),
                        table_cell_width(ui, "`placeholder_kit.dds`"),
                    );
                })
                .drop_without_applying_deltas();
        }
        let (monospace, body, cell) = widths;
        assert_ne!(
            monospace, body,
            "premise: the two styles measure the text differently"
        );
        assert_eq!(
            cell, monospace,
            "a lone code span's cell measures in the monospace style"
        );
    }

    #[test]
    fn a_topic_tables_cells_wrap_inside_the_pane() {
        let dir = TestDir::new("help_topicwrap");
        let Shell { mut app, .. } = table_shell(dir.path(), EXPORTS_TABLE);
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.8).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "exports")));

        let right = pane_right(&egui_ctx, &nodes);
        // The wrapped cell is the `Label` node carrying the whole cell text.
        let cell = label_bounds(&nodes, "The files of the referees CPK")
            .expect("the referees row's Replaces cell")
            .bounds()
            .unwrap();
        let one_line = label_bounds(&nodes, "The texture of a kit that has none")
            .expect("the placeholder row's Replaces cell, one line")
            .bounds()
            .unwrap();
        assert!(
            cell.x1 <= right + 0.5,
            "the Replaces cell ends inside the pane's right edge: {} <= {right}",
            cell.x1
        );
        assert!(
            cell.height() > 1.5 * one_line.height(),
            "the long cell wraps onto several lines: {} vs {}",
            cell.height(),
            one_line.height()
        );
        // Every cell's label stands inside the pane.
        for needle in [
            "File",
            "Replaces",
            "UniformParameter18.bin",
            "UniformParameter19.bin",
            "The kit config file",
            "placeholder_kit.dds",
            "The texture of a kit that has none",
            "referees_fox/",
            "referees_prefox/",
            "The files of the referees CPK",
        ] {
            let bounds = label_bounds(&nodes, needle)
                .unwrap_or_else(|| panic!("the cell {needle:?} is drawn"))
                .bounds()
                .unwrap();
            assert!(
                bounds.x1 <= right + 0.5,
                "the cell {needle:?} ends inside the pane: {} <= {right}",
                bounds.x1
            );
        }
    }

    #[test]
    fn a_shared_table_meets_the_panes_right_edge() {
        // AccessKit gives no node for the grid, and a wrapped cell's label
        // bounds end at its galley's, short of the column's, so the grid's
        // own response rect is read headless — `ui.min_rect()`'s measure in
        // `the_catalog_grid_stays_inside_the_panes_width` — on the topic
        // pane's width at the help window's default size: its right edge is
        // 745 and its left 275, 470 points.
        let egui_ctx = test_context();
        let mut cache = CommonMarkCache::default();
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(470.0, 600.0),
            )),
            ..Default::default()
        };
        let mut edge: f32 = 0.0;
        for _ in 0..2 {
            egui_ctx
                .run_ui(input(), |ui| {
                    let (response, _) = table_paragraph(ui, &mut cache, EXPORTS_TABLE);
                    edge = response.rect.max.x;
                })
                .drop_without_applying_deltas();
        }
        assert!(
            (edge - 470.0).abs() <= 0.5,
            "the table's right edge meets the pane's: {edge} on a 470-point pane"
        );
    }

    #[test]
    fn a_topic_table_keeps_the_panes_width_past_720() {
        let dir = TestDir::new("help_table720");
        let plain = "A sentence long enough to wrap the paragraph over several lines. ".repeat(20);
        let body = Box::leak(format!("{EXPORTS_TABLE}\n\n{plain}").into_boxed_str());
        let Shell { mut app, .. } = table_shell(dir.path(), body);
        let egui_ctx = test_context();
        let input = |events: Vec<egui::Event>, time: Option<f64>| {
            let mut input = raw_input(events, true, time, None);
            input.screen_rect = Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            ));
            input
        };

        let out = open_help_on_screen(&egui_ctx, &mut app, input);

        // The plain paragraph still wraps at the reading width.
        let paragraph = label_bounds(&out.nodes, "A sentence long enough")
            .and_then(accesskit::Node::bounds)
            .expect("the plain paragraph's bounds");
        assert!(
            paragraph.width() > 700.0 && paragraph.width() <= 720.0,
            "the paragraph wraps at 720: {}",
            paragraph.width()
        );
        // The table keeps the pane's width: its right edge passes 720 points
        // from the pane's left, where a `READING_WIDTH` cap would stop it.
        let cell = label_bounds(&out.nodes, "The files of the referees CPK")
            .and_then(accesskit::Node::bounds)
            .expect("the referees row's Replaces cell");
        assert!(
            cell.x1 - paragraph.x0 > 720.0,
            "the table's right edge passes 720 from the pane's left: {}",
            cell.x1 - paragraph.x0
        );
        assert!(
            cell.x1 <= pane_right(&egui_ctx, &out.nodes) + 0.5,
            "the table keeps the pane's width, not more: {}",
            cell.x1
        );
    }

    #[test]
    fn a_table_header_wider_than_its_share_wraps_inside_the_pane() {
        let dir = TestDir::new("help_headwrap");
        let header = "A header sentence far longer than half the pane's width, \
                      describing everything the first column's cells stand for";
        let body: &'static str = Box::leak(
            format!(
                "| {header} | Note |\n|---|---|\n| alpha cell | beta cell |\n| gamma | delta |\n"
            )
            .into_boxed_str(),
        );
        let Shell { mut app, .. } = table_shell(dir.path(), body);
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let out = clock_settled(&egui_ctx, &mut app, 0.8);
        let nodes = &out.nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "exports")));

        let right = pane_right(&egui_ctx, nodes);
        let bounds = |text: &str| {
            label_bounds(nodes, text)
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("the label {text:?} has bounds"))
        };
        let head = bounds("A header sentence far longer");
        let one_line = bounds("alpha cell");
        assert!(
            head.x1 <= right + 0.5,
            "the header ends inside the pane's right edge: {} <= {right}",
            head.x1
        );
        assert!(
            head.height() > 1.5 * one_line.height(),
            "the header wraps onto several lines: {} vs {}",
            head.height(),
            one_line.height()
        );
        let head_format = painted_section_format(&out.shapes, "A header sentence far longer");
        assert_eq!(
            head_format.color,
            egui_ctx.global_style().visuals.strong_text_color(),
            "the table header's section is strong"
        );
    }

    // A column narrower than egui's 40-point default keeps its text's width:
    // an Exit codes table's "Code" column stands at its widest cell, not the
    // default, with the grid's item spacing before the next column.
    #[test]
    fn a_topic_tables_narrow_first_column_keeps_its_text_width() {
        let dir = TestDir::new("help_codecol");
        let Shell { mut app, .. } = table_shell(
            dir.path(),
            "| Code | Meaning |\n|---|---|\n| 0 | Done. |\n| 2 | The run stopped. |\n",
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.8).nodes;
        assert_eq!(app.help_window.showing(), Some(("a", "exports")));

        let code = label_bounds(&nodes, "Code")
            .and_then(accesskit::Node::bounds)
            .expect("the Code header's bounds");
        let meaning = label_bounds(&nodes, "Meaning")
            .and_then(accesskit::Node::bounds)
            .expect("the Meaning header's bounds");
        let font = egui::TextStyle::Body.resolve(&egui_ctx.global_style());
        let natural = ["Code", "0", "2"]
            .iter()
            .map(|text| {
                f64::from(
                    egui_ctx
                        .fonts_mut(|fonts| {
                            fonts.layout_no_wrap(
                                (*text).to_owned(),
                                font.clone(),
                                egui::Color32::PLACEHOLDER,
                            )
                        })
                        .size()
                        .x,
                )
            })
            .fold(0.0, f64::max);
        assert!(
            natural < 40.0,
            "premise: the Code column's natural width is under 40: {natural}"
        );
        let item = f64::from(egui_ctx.global_style().spacing.item_spacing.x);
        let expected = code.x0 + natural + item;
        assert!(
            (meaning.x0 - expected).abs() <= 1.0,
            "the Meaning header stands at the Code column's right edge: {} vs {expected}",
            meaning.x0
        );
    }

    #[test]
    fn a_table_paragraphs_hit_jumps_and_highlights() {
        let dir = TestDir::new("help_tablehit");
        const FILLER: usize = 40;
        let mut body = "A paragraph before the table.\n\n".repeat(FILLER);
        body.push_str(EXPORTS_TABLE);
        body.push('\n');
        body.push_str(&"A paragraph after the table.\n\n".repeat(30));
        let body: &'static str = Box::leak(body.into_boxed_str());
        let section = HelpSection {
            title: "Compiler",
            topics: vec![
                HelpTopic {
                    slug: "start",
                    title: "Start",
                    body: "Start here.\n",
                },
                HelpTopic {
                    slug: "exports",
                    title: "What goes in an export",
                    body,
                },
            ],
            messages: Vec::new(),
        };
        let (a, calls_a) = stub_help("a", "Compiler", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        // The jump starts on the chapter's first topic and the table stands
        // below the fold, so the pane must scroll to the hit.
        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "placeholder_kit",
            "Compiler › What goes in an export › placeholder_kit.dds: The texture of a kit that has none",
        );
        assert_eq!(
            app.help_window.highlight(),
            (Some(FILLER), None),
            "the table's paragraph is the highlight"
        );

        let cell_node = label_bounds(&out.nodes, "The texture of a kit that has none")
            .expect("the placeholder row's Replaces cell");
        let at = centre(cell_node);
        let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
        let hit_format = painted_section_format(&out.shapes, "placeholder_kit.dds");
        assert_eq!(
            hit_format.background, green,
            "the hit's code span paints on the hit green"
        );

        // The highlighted table still wraps inside the pane: a highlight arm
        // that kept the plain viewer would run the cells past its edge.
        let right = pane_right(&egui_ctx, &out.nodes);
        let wrapped_node = label_bounds(&out.nodes, "The files of the referees CPK")
            .expect("the referees row's Replaces cell");
        let wrapped = wrapped_node.bounds().unwrap();
        let one_line = cell_node.bounds().unwrap();
        assert!(
            wrapped.x1 <= right + 0.5,
            "the highlighted table's cell ends inside the pane: {} <= {right}",
            wrapped.x1
        );
        assert!(
            wrapped.height() > 1.5 * one_line.height(),
            "the highlighted cell still wraps: {} vs {}",
            wrapped.height(),
            one_line.height()
        );

        // The hit's top stands at the pane's top: the pane's visible top edge
        // read off the scrolled clip of the table's own text, the hit frame's
        // top the scroll's `item_spacing` under it.
        let clip_top = pane_clip_top(&out.shapes, "placeholder_kit.dds");
        let frame = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                    Some(shape)
                }
                _ => None,
            })
            .expect("the hit green fills behind the table");
        let expected = f64::from(egui_ctx.global_style().spacing.item_spacing.y);
        let gap = f64::from(frame.rect.min.y) - clip_top;
        assert!(
            (gap - expected).abs() <= 0.5,
            "the hit's top stands at the pane's top: {gap} (the scroll's {expected} expected)"
        );
    }

    #[test]
    fn a_wide_code_is_not_wrapped() {
        let dir = TestDir::new("help_codewidth");
        let mut section = alpha_section();
        section.messages[0].code = "a_very_long_message_code_with_forty_characters_x";
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        let code = label_bounds(&nodes, "a_very_long_message_code_with_forty_characters_x")
            .expect("the code node");
        assert!(
            code.bounds().unwrap().height() < 20.0,
            "the code is one line tall: {}",
            code.bounds().unwrap().height()
        );
    }

    #[test]
    fn catalog_cells_render_markdown_not_its_source() {
        let dir = TestDir::new("help_markup");
        let mut section = alpha_section();
        section.messages[0].when = "has **bold** and `code` inside";
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let nodes = clock_settled(&egui_ctx, &mut app, 0.5).nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        let out = clock_settled(&egui_ctx, &mut app, 0.5);
        let nodes = &out.nodes;
        assert!(has_text(nodes, "bold"), "the strong text is drawn");
        assert!(has_text(nodes, "code"), "the code span is drawn");
        let bold = painted_section_format(&out.shapes, "bold");
        assert_eq!(
            bold.color,
            egui_ctx.global_style().visuals.strong_text_color(),
            "the bold cell's section is strong"
        );
        let code = painted_section_format(&out.shapes, "code");
        assert_eq!(
            code.font_id.family,
            egui::FontFamily::Monospace,
            "the backticked cell's section is monospace"
        );
        assert!(
            !has_text(nodes, "**"),
            "the markup is rendered, not shown: {nodes:?}"
        );
        assert!(!has_text(nodes, "`"), "no backtick reaches the screen");
    }

    // A fixed-width panel shows no resize edge (the draft's plain edge): the tree
    // column is `exact_size(220)`, so resting the pointer on its right edge leaves
    // the default cursor and registers no splitter.
    #[test]
    fn the_tree_panels_fixed_width_edge_shows_no_resize_cursor() {
        let dir = TestDir::new("help_tree_edge");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let out = clock_settled(&egui_ctx, &mut app, 0.5);

        // The panel's right edge: the window's content left (the search box spans
        // the content width, so its own left edge is the panel's) plus the panel's
        // exact 220 points; the height is inside the window, below the tree's
        // entries and above the window's own bottom edge.
        let content_left = search_box(&out.nodes)
            .bounds()
            .expect("the search box carries bounds")
            .x0;
        let window_bottom = help_window_node(&out.nodes)
            .expect("the help window is drawn")
            .bounds()
            .expect("the window carries bounds")
            .y1;
        let edge = egui::pos2((content_left + 220.0) as f32, (window_bottom - 40.0) as f32);
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(edge)],
            true,
        );
        let out = clock_settled(&egui_ctx, &mut app, 0.3);
        assert_eq!(
            out.platform.cursor_icon,
            egui::CursorIcon::Default,
            "the fixed-width edge is not a resize handle"
        );
        // The resizable window's own edges register splitters too ("Resize window
        // …"); the panel's is the one labeled "Resize panel".
        assert!(
            !out.nodes
                .iter()
                .any(|node| node.role() == Role::Splitter && node.label() == Some("Resize panel")),
            "a fixed-width panel registers no splitter"
        );
    }

    /// A chapter carrying the longest topic name a tool has: the Save
    /// editor's `The team view and the Team menu`
    /// (`crates/tools/save_editor/src/lib.rs`), under the Save editor's own
    /// title.
    fn terminal_section() -> HelpSection {
        HelpSection {
            title: "Save editor",
            topics: vec![HelpTopic {
                slug: "team",
                title: "The team view and the Team menu",
                body: "Run it from a terminal.\n",
            }],
            messages: vec![CatalogRow {
                code: "team_info",
                severity: "Info",
                when: "the team view opens",
                effect: "it lists the team",
            }],
        }
    }

    // The tree is 220 points wide, its padding included (the drafts'
    // `.help-tree`), so the longest chapter and topic names show whole: the
    // panel's separator line stands 220 right of the content's left edge,
    // and both names end left of it.
    #[test]
    fn the_tree_is_220_points_wide_and_holds_the_longest_names() {
        let dir = TestDir::new("help_tree_width");
        let (tool, calls) = stub_help("save-editor", "Save editor", None, terminal_section());
        let shell = shell_with(
            test_settings(dir.path()),
            vec![tool],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls],
        );
        shell.ctx.switch_to_tool("save-editor");
        let Shell { mut app, .. } = shell;
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        clock_settled(&egui_ctx, &mut app, 0.4);
        let out = frame_after(&egui_ctx, &mut app, 0.5);
        let content_left = search_box(&out.nodes)
            .bounds()
            .expect("the search box carries bounds")
            .x0;
        let separator = egui_ctx
            .style_of(egui_ctx.theme())
            .visuals
            .widgets
            .noninteractive
            .bg_stroke;
        let edge = tree_right_edge(&out, separator);
        for (role, label) in [
            (Role::DisclosureTriangle, "First run and data location"),
            (Role::Button, "The team view and the Team menu"),
        ] {
            let bounds = out
                .nodes
                .iter()
                .find(|node| node.role() == role && node.label() == Some(label))
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("no tree entry {label:?}"));
            assert!(
                bounds.x0 >= content_left && bounds.x1 <= edge,
                "{label:?} ends at {} past the tree's edge at {edge}",
                bounds.x1
            );
            for shape in out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(shape)
                        if shape.galley.text().contains(label) && f64::from(shape.pos.x) < edge =>
                    {
                        Some(shape)
                    }
                    _ => None,
                })
            {
                assert!(!shape.galley.elided, "{label:?}'s tree galley is elided");
            }
            // The painted text ends left of the edge too, wrapped or not:
            // the galleys starting left of it (the topic pane's own copy of
            // the title starts right of it and is not the tree's).
            let text_right = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(shape)
                        if shape.galley.text().contains(label) && f64::from(shape.pos.x) < edge =>
                    {
                        Some(f64::from(shape.pos.x) + f64::from(shape.galley.size().x))
                    }
                    _ => None,
                })
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                text_right > f64::NEG_INFINITY && text_right <= edge,
                "{label:?}'s painted text ends at {text_right} past the tree's edge at {edge}"
            );
        }
        assert!(
            (edge - content_left - 220.0).abs() <= 1.0,
            "the tree's width: {}",
            edge - content_left
        );
    }

    // A tree row is not a control, but the selection blue never fills
    // without its edge: the shown entry's blue is stroked in the fill's
    // `edge_color` at rest — the Messages entry's too, picked by
    // `shown_messages` rather than a topic index.
    #[test]
    fn the_shown_topics_row_draws_its_blue_with_its_edge() {
        let dir = TestDir::new("help_tree_row_edge");
        let (tool, calls) = stub_help("save-editor", "Save editor", None, terminal_section());
        let shell = shell_with(
            test_settings(dir.path()),
            vec![tool],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls],
        );
        shell.ctx.switch_to_tool("save-editor");
        let Shell { mut app, .. } = shell;
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        let before = clock_settled(&egui_ctx, &mut app, 0.5);
        // A written topic is shown: the Messages entry is not picked, so its
        // row paints no selection edge.
        let messages = before
            .nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some("Messages"))
            .and_then(accesskit::Node::bounds)
            .expect("the Messages row");
        let rest_edge = crate::theme::edge_color(
            &egui_ctx.global_style().visuals,
            egui_ctx.global_style().visuals.selection.bg_fill,
        );
        let strokes: Vec<egui::Stroke> = before
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if (f64::from(shape.rect.min.x) - messages.x0).abs() <= 2.0
                        && (f64::from(shape.rect.min.y) - messages.y0).abs() <= 2.0
                        && (f64::from(shape.rect.max.x) - messages.x1).abs() <= 2.0
                        && (f64::from(shape.rect.max.y) - messages.y1).abs() <= 2.0 =>
                {
                    Some(shape.stroke)
                }
                _ => None,
            })
            .filter(|stroke| !stroke.is_empty())
            .collect();
        assert!(
            !strokes.contains(&egui::Stroke::new(1.0, rest_edge)),
            "the unshown Messages row paints no selection edge: {strokes:?}"
        );
        let nodes = before.nodes;
        click(&egui_ctx, &mut app, entry(&nodes, "Messages"));
        clock_settled(&egui_ctx, &mut app, 0.4);
        // The click leaves the pointer on the row, whose edge paints only at
        // rest: move it off before the measured frame.
        frame(
            &egui_ctx,
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(4.0, 4.0))],
            true,
        );
        let out = idle(&egui_ctx, &mut app, 2);
        assert_eq!(
            app.help_window.showing(),
            Some(("save-editor", "messages")),
            "premise: the Messages entry is the shown one"
        );
        let topic = out
            .nodes
            .iter()
            .find(|node| node.role() == Role::Button && node.label() == Some("Messages"))
            .and_then(accesskit::Node::bounds)
            .expect("the Messages row");
        let blue = egui_ctx.global_style().visuals.selection.bg_fill;
        let edge = crate::theme::edge_color(&egui_ctx.global_style().visuals, blue);
        let over: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if (f64::from(shape.rect.min.x) - topic.x0).abs() <= 2.0
                        && (f64::from(shape.rect.min.y) - topic.y0).abs() <= 2.0
                        && (f64::from(shape.rect.max.x) - topic.x1).abs() <= 2.0
                        && (f64::from(shape.rect.max.y) - topic.y1).abs() <= 2.0 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .collect();
        assert!(
            over.iter().any(|shape| shape.fill == blue),
            "the shown topic's blue frame: {over:?}"
        );
        let strokes: Vec<egui::Stroke> = over
            .iter()
            .map(|shape| shape.stroke)
            .filter(|stroke| !stroke.is_empty())
            .collect();
        assert_eq!(
            strokes,
            [egui::Stroke::new(1.0, edge)],
            "the blue's edge painted over the row"
        );
    }

    // The draft's `.help-tree .sel { display: block }`: every tree entry is the
    // collapsing body's whole width, so the shown one's blue runs across the
    // tree and an unselected entry's response rect is the same span.
    #[test]
    fn every_tree_entry_spans_the_bodys_width() {
        let dir = TestDir::new("help_tree_span");
        let Shell { mut app, .. } = help_shell(dir.path());
        let egui_ctx = test_context();

        frame(&egui_ctx, &mut app, vec![key(egui::Key::F1, true)], true);
        clock_settled(&egui_ctx, &mut app, 0.4);
        let out = frame_after(&egui_ctx, &mut app, 0.5);
        let bounds = |label: &str| {
            out.nodes
                .iter()
                .find(|node| node.role() == Role::Button && node.label() == Some(label))
                .and_then(accesskit::Node::bounds)
                .unwrap_or_else(|| panic!("no tree entry {label:?}"))
        };
        // Beta's chapter entries: "Beta topic" is the shown (selected) one,
        // "Beta more" and "Messages" are not; all span the body's width, which
        // ends the panel's inner margin (8, and the separator line's own half
        // point) inside the separator.
        let shown = bounds("Beta topic");
        let separator = egui_ctx
            .style_of(egui_ctx.theme())
            .visuals
            .widgets
            .noninteractive
            .bg_stroke;
        let body_right = tree_right_edge(&out, separator) - 8.5;
        for label in ["Beta topic", "Beta more", "Messages"] {
            let entry = bounds(label);
            assert!(
                (entry.x0 - shown.x0).abs() <= 0.5 && (entry.x1 - shown.x1).abs() <= 0.5,
                "{label:?} spans the body's width as the shown entry's: {entry:?} vs {shown:?}"
            );
            assert!(
                (entry.x1 - body_right).abs() <= 1.0,
                "{label:?} reaches the body's right edge: {} vs {body_right}",
                entry.x1
            );
        }

        // The shown entry's blue fill covers the same span (the blue's rect
        // over the entry's bounds, as the selected-row test reads it).
        let blue = egui_ctx.global_style().visuals.selection.bg_fill;
        let over: Vec<_> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if (f64::from(shape.rect.min.x) - shown.x0).abs() <= 2.0
                        && (f64::from(shape.rect.min.y) - shown.y0).abs() <= 2.0
                        && (f64::from(shape.rect.max.x) - shown.x1).abs() <= 2.0
                        && (f64::from(shape.rect.max.y) - shown.y1).abs() <= 2.0 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .collect();
        assert!(
            over.iter().any(|shape| shape.fill == blue),
            "the shown entry's blue spans the body's width: {over:?}"
        );
        let edge = crate::theme::edge_color(&egui_ctx.global_style().visuals, blue);
        let strokes: Vec<egui::Stroke> = over
            .iter()
            .map(|shape| shape.stroke)
            .filter(|stroke| !stroke.is_empty())
            .collect();
        assert_eq!(
            strokes,
            [egui::Stroke::new(1.0, edge)],
            "the blue's edge painted over the body's span"
        );
    }

    /// Each theme with its search-hit green, written out rather than read from
    /// the palette, so a lookup that ignores the theme fails.
    const HIT_GREENS: [(crate::settings::Theme, egui::Color32); 2] = [
        (
            crate::settings::Theme::Dark,
            egui::Color32::from_rgb(0x2a, 0x3a, 0x1e),
        ),
        (
            crate::settings::Theme::Light,
            egui::Color32::from_rgb(0xa7, 0xdb, 0x80),
        ),
    ];

    // A search jump's mark is the drafts' highlight green, not the selection
    // blue, which marks a choice: each theme's own value, the frame's corner
    // radius read from the style as the catalog row's mark's is.
    #[test]
    fn a_search_jump_fills_the_paragraph_in_the_hit_green() {
        let dir = TestDir::new("help_parahit");
        let mut window_fills = Vec::new();
        for (theme, green) in HIT_GREENS {
            let Shell {
                mut app, settings, ..
            } = help_shell(dir.path());
            settings.lock().unwrap().common.theme = theme;
            let egui_ctx = test_context();

            let out = jump_through_search(
                &egui_ctx,
                &mut app,
                "TeAmS",
                "Alpha › Alpha start › Alpha keeps its TEAMS in a folder.",
            );
            assert_eq!(
                app.help_window.highlight(),
                (Some(0), None),
                "premise: the jump marked the paragraph"
            );

            let paragraph = label_bounds(&out.nodes, "Alpha keeps its TEAMS")
                .expect("the jumped-to paragraph's node");
            let at = centre(paragraph);
            let fills = |colour| {
                out.shapes.iter().any(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape) => shape.fill == colour && shape.rect.contains(at),
                    _ => false,
                })
            };
            let mark = out
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                        Some(shape)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!("the hit green fills a rect over the paragraph ({theme:?})")
                });
            let radius = egui_ctx
                .global_style()
                .visuals
                .widgets
                .noninteractive
                .corner_radius;
            assert_ne!(
                radius,
                egui::CornerRadius::ZERO,
                "premise: the style's corner radius is non-zero"
            );
            assert_eq!(
                mark.corner_radius, radius,
                "the hit frame's corners ({theme:?})"
            );
            assert!(
                fills(green),
                "the hit green fills a rect over the paragraph ({theme:?})"
            );
            assert!(
                !fills(egui_ctx.global_style().visuals.selection.bg_fill),
                "the selection blue does not mark a search hit ({theme:?})"
            );
            window_fills.push(egui_ctx.global_style().visuals.window_fill);
        }
        assert_ne!(
            window_fills[0], window_fills[1],
            "premise: the two themes' window fills differ"
        );
    }

    // A code block's own background is `extreme_bg_color`, painted over the
    // hit's frame: inside the mark it takes the hit green too, so the block's
    // text still stands on green.
    #[test]
    fn a_search_jump_marks_a_fenced_blocks_text_on_the_hit_green() {
        let dir = TestDir::new("help_fencehit");
        for (theme, green) in HIT_GREENS {
            let mut section = beta_section();
            section.topics[0].body = "Run it:\n\n```text\nUTW save-editor export-toml\n```\n";
            let (b, calls_b) = stub_help("b", "Beta", None, section);
            let Shell {
                mut app, settings, ..
            } = shell_with(
                test_settings(dir.path()),
                vec![b],
                &[],
                Some(dir.path().to_path_buf()),
                vec![calls_b],
            );
            settings.lock().unwrap().common.theme = theme;
            let egui_ctx = test_context();

            let out = jump_through_search(
                &egui_ctx,
                &mut app,
                "export-toml",
                "Beta › Beta topic › UTW save-editor export-toml",
            );
            assert_eq!(
                app.help_window.highlight(),
                (Some(1), None),
                "premise: the jump marked the fenced paragraph ({theme:?})"
            );

            // The block's text: the monospace galley holding the command, in the
            // topic pane (the results list's label holds it too, in body text).
            let (text_index, text_rect) = out
                .shapes
                .iter()
                .enumerate()
                .find_map(|(index, clipped)| match &clipped.shape {
                    egui::Shape::Text(shape)
                        if shape.galley.text().contains("UTW save-editor export-toml")
                            && shape.galley.job.sections.iter().any(|section| {
                                section.format.font_id.family == egui::FontFamily::Monospace
                            }) =>
                    {
                        Some((
                            index,
                            egui::Rect::from_min_size(shape.pos, shape.galley.size()),
                        ))
                    }
                    _ => None,
                })
                .expect("the block's text is painted");
            let at = text_rect.center();
            // The topmost filled rect painted under the text and holding the
            // point: the block's own background.
            let under = out.shapes[..text_index]
                .iter()
                .rev()
                .find_map(|clipped| match &clipped.shape {
                    egui::Shape::Rect(shape)
                        if shape.fill != egui::Color32::TRANSPARENT && shape.rect.contains(at) =>
                    {
                        Some(shape.fill)
                    }
                    _ => None,
                })
                .expect("a filled rect lies under the block's text at its centre");
            assert_eq!(
                under, green,
                "the block's background is the hit green ({theme:?})"
            );
        }
    }

    // The catalog row's mark is the same green, opaque and painted under the
    // row's text (the shapes are in paint order: a lower index is under), on
    // each theme's own value.
    #[test]
    fn a_row_jump_marks_the_row_in_the_hit_green_under_its_text() {
        let dir = TestDir::new("help_rowhit");
        let mut window_fills = Vec::new();
        for (theme, green) in HIT_GREENS {
            let Shell {
                mut app, settings, ..
            } = help_shell(dir.path());
            settings.lock().unwrap().common.theme = theme;
            let egui_ctx = test_context();

            let out = jump_through_search(
                &egui_ctx,
                &mut app,
                "beta_warn",
                "Beta › Messages › beta_warn: beta warns",
            );
            assert_eq!(
                app.help_window.highlight(),
                (None, Some("beta_warn")),
                "premise: the jump marked the row"
            );

            let row = label_bounds(&out.nodes, "beta_warn").expect("the marked row's code cell");
            let at = centre(row);
            let mut fill_index = None;
            let mut text_index = None;
            for (index, clipped) in out.shapes.iter().enumerate() {
                match &clipped.shape {
                    egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                        fill_index.get_or_insert(index);
                    }
                    egui::Shape::Text(shape) if shape.galley.text() == "beta_warn" => {
                        text_index.get_or_insert(index);
                    }
                    _ => {}
                }
            }
            let fill_index =
                fill_index.unwrap_or_else(|| panic!("the hit green fills the row ({theme:?})"));
            let text_index = text_index.expect("the row's code text is drawn");
            assert!(
                fill_index < text_index,
                "the mark is painted under the row's text: shape {fill_index} before \
                 {text_index} ({theme:?})"
            );
            window_fills.push(egui_ctx.global_style().visuals.window_fill);
        }
        assert_ne!(
            window_fills[0], window_fills[1],
            "premise: the two themes' window fills differ"
        );
    }

    // The hit's green reaches a Messages row's code spans: the hit row's span
    // paints on the hit colour inside its own cell scope, and the same span in
    // a row that is not the hit keeps `code_bg_color`.
    #[test]
    fn a_row_hits_code_span_keeps_the_hit_green_only_on_the_hit_row() {
        let dir = TestDir::new("help_rowcodespan");
        let mut section = alpha_section();
        section.messages[0].when = "when `span` here";
        section.messages[1].when = "when `span` there";
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "span",
            "Alpha › Messages › alpha_info: when span here",
        );
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("alpha_info")),
            "premise: the jump marked the row"
        );
        let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
        let code_bg = egui_ctx.global_style().visuals.code_bg_color;
        let backgrounds: Vec<egui::Color32> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) if shape.galley.text().contains("span") => {
                    let at = shape.galley.text().find("span").expect("span in galley");
                    Some(
                        shape
                            .galley
                            .job
                            .format_at_byte(egui::text::ByteIndex(at))
                            .background,
                    )
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            backgrounds.len(),
            2,
            "the hit and the other row each paint one span: {backgrounds:?}"
        );
        assert!(
            backgrounds.contains(&green),
            "the hit row's span is the hit green: {backgrounds:?}"
        );
        assert!(
            backgrounds.contains(&code_bg),
            "the other row's span keeps code_bg_color: {backgrounds:?}"
        );
    }

    // The Messages row's mark spans its columns: a row whose Effect cell is a
    // short phrase still fills to the pane's right edge, the cell's column
    // width counted, not the text's.
    #[test]
    fn a_row_jump_marks_a_short_effects_row_to_the_panes_edge() {
        let dir = TestDir::new("help_rowedge");
        let mut section = alpha_section();
        section.messages = vec![CatalogRow {
            code: "short_code",
            severity: "Info",
            when: "when it happens",
            effect: "Nothing to do.",
        }];
        let (a, calls_a) = stub_help("a", "Alpha", None, section);
        let Shell { mut app, .. } = shell_with(
            test_settings(dir.path()),
            vec![a],
            &[],
            Some(dir.path().to_path_buf()),
            vec![calls_a],
        );
        let egui_ctx = test_context();

        let out = jump_through_search(
            &egui_ctx,
            &mut app,
            "nothing",
            "Alpha › Messages › short_code: Nothing to do.",
        );
        assert_eq!(
            app.help_window.highlight(),
            (None, Some("short_code")),
            "premise: the jump marked the row"
        );
        let green = crate::theme::palette(&egui_ctx.global_style().visuals).search_hit;
        let code = label_bounds(&out.nodes, "short_code").expect("the marked row's code cell");
        let at = centre(code);
        let mark = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if shape.fill == green && shape.rect.contains(at) => {
                    Some(shape.rect)
                }
                _ => None,
            })
            .expect("the hit green fills the row");
        let right = pane_right(&egui_ctx, &out.nodes);
        assert!(
            (right - f64::from(mark.max.x)).abs() <= 3.0,
            "the mark reaches the pane's right edge: {} vs {right}",
            mark.max.x
        );
    }
}

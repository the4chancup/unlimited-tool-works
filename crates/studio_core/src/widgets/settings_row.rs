//! A settings row, the draft `docs/prototypes/index.html`'s `sRow`: the label cell, its
//! tooltip leading with the settings key, and the widget cell. `path_row` is the one row
//! every section's path setting draws, the common grid's and a tool's alike, and
//! `text_row` the one a tool's other text settings draw. Both commit through one helper,
//! so no tool's text commits differently from the common paths: on Enter or focus loss,
//! never per keystroke, and never on Escape, which gives the edit up. A path row's Browse
//! button opens `rfd`'s native folder or file picker, a pick committing at once.

use std::path::PathBuf;

use super::text_box::text_box;

/// A row's left cell: the plain label, its tooltip the settings key then `tip`, the row's
/// own sentence for a member (the draft's `sRow`), so a member who edits `settings.toml`
/// by hand still finds it. An empty `tip` leaves the key alone, for a label that says it all.
/// The tip is written for the member, not copied from the field's
/// doc comment, which is written for the developer.
pub fn row_label(ui: &mut egui::Ui, label: &str, key: &str, tip: &str) -> egui::Response {
    let text = if tip.is_empty() {
        key.to_owned()
    } else {
        format!("{key}: {tip}")
    };
    ui.label(label).on_hover_text(text)
}

/// What a path row's Browse button picks: the kind of path its setting holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    /// A folder, through the native folder picker.
    Folder,
    /// Any file, through the native file picker: a save has no extension to filter on.
    AnyFile,
    /// A file of one kind, through the native file picker filtered to `extensions`,
    /// the filter named `name`.
    File {
        /// The filter's name in the picker (`Teams list`).
        name: &'static str,
        /// The extensions it lists, without the dot (`txt`).
        extensions: &'static [&'static str],
    },
}

/// A path row: the edit binds `buffer` and commits it to `current` when it loses focus
/// or Enter is pressed, returning whether the commit changed the setting; Escape puts
/// `current` back in the edit. The Browse button after the edit opens the native picker
/// for `kind`, and a pick sets the buffer and the setting at once (a commit). While the
/// row has no focus the buffer follows `current`, so a change made outside the menu (the
/// notice's "Fix PES path") still shows.
pub fn path_row(
    ui: &mut egui::Ui,
    label: &str,
    key: &str,
    tip: &str,
    kind: PathKind,
    buffer: &mut String,
    current: &mut String,
) -> bool {
    path_row_commit(ui, label, key, tip, kind, buffer, current).is_some()
}

/// A text row: a path row without Browse, its edit `PATH_EDIT_WIDTH` wide
/// as a path row's is, so the menu's fields are one width. The edit
/// binds `buffer` and commits it to `current` when it loses focus or Enter is
/// pressed, returning whether the commit changed the setting; Escape puts
/// `current` back in the edit; while the row has no focus the buffer follows
/// `current`.
pub fn text_row(
    ui: &mut egui::Ui,
    label: &str,
    key: &str,
    tip: &str,
    buffer: &mut String,
    current: &mut String,
) -> bool {
    let label = row_label(ui, label, key, tip);
    let response = ui
        .add(text_box(
            egui::TextEdit::singleline(buffer).desired_width(PATH_EDIT_WIDTH),
        ))
        .labelled_by(label.id);
    ui.end_row();
    commit_edit(ui, &response, buffer, current)
}

/// How a path row's setting changed this frame: typed into the edit, or picked with
/// Browse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathCommit {
    /// The edit committed on Enter or focus loss, its text stored as typed.
    Typed,
    /// Browse's picker returned a path, stored as `Path::display` writes it.
    Picked,
}

/// The width of every settings row's edit, path and text alike: the one
/// that shows Steam's PES 2019 install path whole. Its galley is 434
/// points wide at the 12.5-point body font, inside the 456 points the
/// edit's 8-point margin on each side leaves; the menu's width test
/// measures it.
const PATH_EDIT_WIDTH: f32 = 472.0;

/// `path_row`, saying which way the setting changed: the PES folder row stores a
/// picked folder through its own rule (the selected version's year written `20**`),
/// a typed one as typed.
pub(crate) fn path_row_commit(
    ui: &mut egui::Ui,
    label: &str,
    key: &str,
    tip: &str,
    kind: PathKind,
    buffer: &mut String,
    current: &mut String,
) -> Option<PathCommit> {
    let label = row_label(ui, label, key, tip);
    let (response, picked) = ui
        .horizontal(|ui| {
            let response = ui
                .add(text_box(
                    egui::TextEdit::singleline(buffer).desired_width(PATH_EDIT_WIDTH),
                ))
                .labelled_by(label.id);
            (response, browse(ui, kind))
        })
        .inner;
    ui.end_row();
    if let Some(path) = picked {
        *buffer = path.display().to_string();
        *current = buffer.clone();
        return Some(PathCommit::Picked);
    }
    commit_edit(ui, &response, buffer, current).then_some(PathCommit::Typed)
}

/// The commit of a text or path row's edit, given the edit's `response`: once the
/// edit loses focus (Enter included), `buffer` is stored in `current`, returning
/// whether that changed it; while the edit has no focus, `buffer` follows `current`.
/// An edit that loses focus to Escape is given up: `buffer` goes back to `current`.
fn commit_edit(
    ui: &egui::Ui,
    response: &egui::Response,
    buffer: &mut String,
    current: &mut String,
) -> bool {
    if response.lost_focus() && !ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        if buffer == current {
            return false;
        }
        *current = buffer.clone();
        return true;
    }
    // The buffer follows `current` only while the edit lacks focus in
    // egui's memory: `Response::has_focus` is also false while the
    // window is unfocused, so resetting on it would drop a half-typed
    // path on an Alt+Tab.
    if !ui.ctx().memory(|memory| memory.has_focus(response.id)) {
        *buffer = current.clone();
    }
    false
}

/// The Browse button and the native picker it opens; `Some` only on a pick.
#[cfg(not(target_arch = "wasm32"))]
fn browse(ui: &mut egui::Ui, kind: PathKind) -> Option<PathBuf> {
    if !ui.button("Browse").clicked() {
        return None;
    }
    pick(kind)
}

/// `rfd`'s blocking folder or file dialog, as `kind` asks.
#[cfg(all(not(target_arch = "wasm32"), not(test)))]
fn pick(kind: PathKind) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new();
    match kind {
        PathKind::Folder => dialog.pick_folder(),
        PathKind::AnyFile => dialog.pick_file(),
        PathKind::File { name, extensions } => dialog.add_filter(name, extensions).pick_file(),
    }
}

// `pick`'s queued answers under `cargo test`, thread-local so tests running
// at once never share a queue.
#[cfg(all(not(target_arch = "wasm32"), test))]
thread_local! {
    static QUEUED_PICKS: std::cell::RefCell<std::collections::VecDeque<PathBuf>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// Queues `path` as the next answer `pick` returns for a Browse click
/// under `cargo test`: the stand-in for the native dialog a headless test
/// cannot open. One queue per test thread.
#[cfg(all(not(target_arch = "wasm32"), test))]
pub(crate) fn queue_pick(path: PathBuf) {
    QUEUED_PICKS.with(|queue| queue.borrow_mut().push_back(path));
}

/// `pick` under `cargo test`: a real dialog would open on the desktop and
/// block the test, so it answers with the paths `queue_pick` queued, one
/// per Browse click; with nothing queued it panics.
#[cfg(all(not(target_arch = "wasm32"), test))]
fn pick(_kind: PathKind) -> Option<PathBuf> {
    let queued = QUEUED_PICKS.with(|queue| queue.borrow_mut().pop_front());
    let path = queued
        .unwrap_or_else(|| panic!("a test reached a real file dialog: settings_row's Browse"));
    Some(path)
}

/// `rfd`'s pickers are native-only, so the wasm row is the edit alone.
#[cfg(target_arch = "wasm32")]
fn browse(_ui: &mut egui::Ui, _kind: PathKind) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support::{click_at, context, frame};

    /// A text row and the setting it edits, `4cc_99_test` at the start.
    struct TextRow {
        ctx: egui::Context,
        buffer: String,
        current: String,
    }

    impl TextRow {
        /// The row, `4cc_75_midcup` typed over its text and not committed.
        fn typed_in() -> TextRow {
            let mut row = TextRow {
                ctx: context(egui::Theme::Dark),
                buffer: String::new(),
                current: "4cc_99_test".to_owned(),
            };
            let (rect, _) = row.frame(Vec::new());
            assert_eq!(row.buffer, "4cc_99_test", "the edit follows the setting");
            // The edit is the grid's right-hand cell.
            for events in click_at(egui::pos2(rect.right() - 4.0, rect.center().y)) {
                row.frame(events);
            }
            let (_, committed) = row.frame(vec![
                key(egui::Key::A, egui::Modifiers::COMMAND),
                egui::Event::Text("4cc_75_midcup".to_owned()),
            ]);
            assert_eq!(
                row.buffer, "4cc_75_midcup",
                "premise: the typing reached the edit"
            );
            assert!(!committed, "no commit while typing");
            assert_eq!(row.current, "4cc_99_test", "the setting holds the old text");
            row
        }

        /// One frame of the row with `events` as its input: its rect, and
        /// whether it committed.
        fn frame(&mut self, events: Vec<egui::Event>) -> (egui::Rect, bool) {
            let (buffer, current) = (&mut self.buffer, &mut self.current);
            let mut draw = |ui: &mut egui::Ui| {
                let grid = egui::Grid::new("row")
                    .show(ui, |ui| text_row(ui, "Name", "name", "", buffer, current));
                (grid.response.rect, grid.inner)
            };
            frame(&self.ctx, events, &mut draw).1
        }
    }

    /// `key` pressed with `modifiers` held.
    fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    // A text row's edit starts with the setting, takes typing without storing it,
    // and stores it on Enter, reporting the commit on that frame alone.
    #[test]
    fn a_text_row_commits_on_enter_not_per_keystroke() {
        let mut row = TextRow::typed_in();
        let (_, committed) = row.frame(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
        assert!(committed, "Enter commits");
        assert_eq!(row.current, "4cc_75_midcup");
        let (_, committed) = row.frame(Vec::new());
        assert!(!committed, "the next frame commits nothing more");
    }

    // Escape gives the edit up: on that very frame the setting and the edit
    // are what they were before the typing, and nothing is reported.
    #[test]
    fn escape_puts_the_settings_own_text_back() {
        let mut row = TextRow::typed_in();
        let (_, committed) = row.frame(vec![key(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(!committed, "Escape commits nothing");
        assert_eq!(row.current, "4cc_99_test", "the setting stays");
        assert_eq!(row.buffer, "4cc_99_test", "the edit shows it again");
        let (_, committed) = row.frame(Vec::new());
        assert!(!committed, "nor does the next frame");
        assert_eq!(row.current, "4cc_99_test");
    }

    // The menu's text fields and path fields are one width, as the draft's
    // are: a text row's edit is exactly a path row's.
    #[test]
    fn a_text_row_s_edit_is_as_wide_as_a_path_row_s() {
        let ctx = context(egui::Theme::Dark);
        ctx.enable_accesskit();
        let (mut text_buffer, mut text_current) = (String::new(), "name".to_owned());
        let (mut path_buffer, mut path_current) = (String::new(), "folder".to_owned());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 300.0),
            )),
            ..Default::default()
        };
        let mut edits = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                egui::Grid::new("rows").num_columns(2).show(ui, |ui| {
                    text_row(ui, "Name", "name", "", &mut text_buffer, &mut text_current);
                    path_row(
                        ui,
                        "Folder",
                        "folder",
                        "",
                        PathKind::Folder,
                        &mut path_buffer,
                        &mut path_current,
                    );
                });
            });
            edits = output
                .platform_output
                .accesskit_update
                .take()
                .expect("AccessKit is enabled on the context")
                .nodes
                .into_iter()
                .filter(|(_, node)| node.role() == egui::accesskit::Role::TextInput)
                .filter_map(|(_, node)| node.bounds().map(|bounds| bounds.x1 - bounds.x0))
                .collect();
            // Nothing renders here, so the frame's texture deltas are dropped
            // on purpose.
            output.drop_without_applying_deltas();
        }
        assert_eq!(edits.len(), 2, "premise: the two edits are drawn");
        assert!(
            (edits[0] - edits[1]).abs() < 0.5,
            "the text row's edit is the path row's width: {edits:?}"
        );
    }
}

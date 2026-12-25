//! The exports dropped on a tool's window, copied into the folder it lists its exports from. The
//! copies run on a thread of their own, since a large export takes seconds. The list is not read
//! again from here: the tool's watch over the folder sees the copy, as any change there.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use pipeline::{CopyInError, copy_in};
use studio_core::widgets::dashed_rect;
use studio_core::{Notice, NoticeKind, ToolContext};

/// The outline of the area an export is dropped on (the draft's `.tc-drop`): its width, and how
/// far inside the area it stands.
const DROP_OUTLINE: f32 = 2.0;
const DROP_INSET: f32 = 4.0;

/// The drops of one window.
pub struct ExportsDrop {
    /// What the notices call the folder the exports are copied into.
    folder_name: &'static str,
    /// Whether the tool takes the path for an export.
    is_export: fn(&Path) -> bool,
    /// The names of the exports not copied yet, in the order dropped: the first is the one being
    /// copied.
    names: VecDeque<String>,
    /// Made by the first drop.
    copier: Option<Copier>,
}

/// The thread that copies the exports, one after another. It ends once the window lets go of it,
/// after the copy it is making.
struct Copier {
    /// Takes an export's path and the folder to copy it into.
    asked: Sender<(PathBuf, PathBuf)>,
    /// Gives each copy's end, in the order asked.
    ended: Receiver<Result<(), CopyInError>>,
}

impl ExportsDrop {
    /// No export dropped yet. The notices call the folder `folder_name` ("the exports folder"),
    /// and `is_export` says which dropped paths are exports.
    pub fn new(folder_name: &'static str, is_export: fn(&Path) -> bool) -> ExportsDrop {
        ExportsDrop {
            folder_name,
            is_export,
            names: VecDeque::new(),
            copier: None,
        }
    }

    /// Takes the files and folders dropped in a frame, and gives the text of each refusal for the
    /// tool's log. A path that is no export is refused at once. The others are copied into
    /// `folder`, or refused for its error when there is no such folder and none could be made.
    pub fn take(
        &mut self,
        ctx: &ToolContext,
        dropped: &[egui::DroppedFileHandle],
        folder: io::Result<PathBuf>,
    ) -> Vec<String> {
        let mut refused = Vec::new();
        for file in dropped {
            let path = file.path();
            let name = name_of(path);
            if !(self.is_export)(path) {
                let why = "an export is a folder, a .zip or a .7z";
                refused.extend(notify(ctx, NoticeKind::Warning, not_copied(&name, why)));
                continue;
            }
            let folder = match &folder {
                Ok(folder) => folder.clone(),
                Err(error) => {
                    let text = not_copied(&name, &error.to_string());
                    refused.extend(notify(ctx, NoticeKind::Error, text));
                    continue;
                }
            };
            self.copier
                .get_or_insert_with(|| Copier::new(ctx.clone()))
                .asked
                .send((path.to_owned(), folder))
                .expect("the thread listens until this sender is gone");
            self.names.push_back(name);
        }
        refused
    }

    /// Shows a notice of how the next copy that has ended went, and gives its text for the tool's
    /// log when nothing was copied. It takes at most one a call, so that each is drawn. The notice
    /// asks for a frame, whose own call takes the next.
    pub fn poll(&mut self, ctx: &ToolContext) -> Option<String> {
        let end = self.copier.as_ref()?.ended.try_recv().ok()?;
        let name = self.names.pop_front().expect("each copy asked has a name");
        let folder = self.folder_name;
        let (kind, text) = match end {
            Ok(()) => (NoticeKind::Success, format!("{name} copied into {folder}")),
            Err(CopyInError::NameTaken) => (
                NoticeKind::Warning,
                format!("{name} is already in {folder}: nothing copied"),
            ),
            Err(CopyInError::HoldsFolder) => (
                NoticeKind::Warning,
                not_copied(&name, &format!("{folder} is inside it")),
            ),
            Err(CopyInError::Failed(error)) => {
                (NoticeKind::Error, not_copied(&name, &error.to_string()))
            }
        };
        notify(ctx, kind, text)
    }

    /// The toolbar strip's line naming the export being copied; `None` when none is.
    pub fn strip_line(&self) -> Option<String> {
        let name = self.names.front()?;
        Some(format!("Copying {name}…"))
    }
}

impl Copier {
    /// The thread started, with nothing to copy yet. It asks `ctx` for a frame at each copy's
    /// end, so that a window at rest shows it.
    fn new(ctx: ToolContext) -> Copier {
        let (asked, to_copy) = unbounded::<(PathBuf, PathBuf)>();
        let (end, ended) = unbounded();
        std::thread::spawn(move || {
            for (source, folder) in to_copy {
                if end.send(copy_in(&source, &folder)).is_err() {
                    log::debug!("{}: copy ended after the window closed", source.display());
                    return;
                }
                ctx.request_repaint_after(Duration::ZERO);
            }
        });
        Copier { asked, ended }
    }
}

/// Outlines `area`, where the exports are listed, while files are dragged over the window.
pub fn drop_outline(ui: &egui::Ui, area: egui::Rect) {
    if ui.input(|input| !input.raw.hovered_files.is_empty()) {
        let color = ui.visuals().selection.stroke.color;
        let stroke = egui::Stroke::new(DROP_OUTLINE, color);
        dashed_rect(ui.painter(), area.shrink(DROP_INSET), stroke);
    }
}

/// The name of the file or folder at `path`; a whole drive's is its path.
fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The notice of an export refused, or whose copy failed, because of `why`.
fn not_copied(name: &str, why: &str) -> String {
    format!("{name} not copied: {why}")
}

/// Shows `text` as a notice of `kind`, and gives it back for the log when nothing was copied: of
/// several exports dropped at once, only the last one's notice stays on screen.
fn notify(ctx: &ToolContext, kind: NoticeKind, text: String) -> Option<String> {
    let logged = (kind != NoticeKind::Success).then(|| text.clone());
    ctx.notify(Notice {
        text,
        kind,
        action: None,
    });
    logged
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    use studio_core::{AppPaths, Settings, ShellRequest};

    use super::*;
    use crate::testing::dark;

    #[derive(Debug)]
    struct Dropped(PathBuf);

    impl egui::DroppedFile for Dropped {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            panic!("a dropped export is copied from its path")
        }
    }

    fn dropped(paths: &[PathBuf]) -> Vec<egui::DroppedFileHandle> {
        let handle = |path: &PathBuf| Arc::new(Dropped(path.clone())) as egui::DroppedFileHandle;
        paths.iter().map(handle).collect()
    }

    /// A drop that takes whatever is no `.txt` for an export, and a tool's context with what
    /// receives its notices.
    fn scene() -> (ExportsDrop, ToolContext, Receiver<ShellRequest>) {
        let is_export = |path: &Path| path.extension().is_none_or(|kind| kind != "txt");
        let paths = AppPaths {
            exe_dir: PathBuf::new(),
            data_dir: None,
        };
        let (requests, received) = unbounded();
        let settings = Arc::new(Mutex::new(Settings::default()));
        let ctx = ToolContext::new(settings, paths, unbounded().0, requests);
        (
            ExportsDrop::new("the old_exports folder", is_export),
            ctx,
            received,
        )
    }

    /// The notices asked for since the last call: the kind and the text of each.
    fn notices(received: &Receiver<ShellRequest>) -> Vec<(NoticeKind, String)> {
        let asked = received.try_iter().filter_map(|request| match request {
            ShellRequest::Notify(notice) => Some((notice.kind, notice.text)),
            _ => None,
        });
        asked.collect()
    }

    /// Calls `done` until it answers true, bounded: a test fails, it never hangs.
    fn wait_until(never: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(120);
        while !done() {
            assert!(Instant::now() < deadline, "{never} in 120 s");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn each_drops_end_is_a_notice_and_a_line_for_the_log_when_nothing_was_copied() {
        let root = test_scratch::fresh(&test_scratch::build_folder(), "exports_drop_ends");
        let folder = root.join("old_exports");
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("co Autumn.zip"), "ours").unwrap();
        for name in ["co Spring.7z", "co Autumn.zip", "notes.txt"] {
            fs::write(root.join(name), name).unwrap();
        }
        let (mut drop, ctx, received) = scene();
        let frames = Arc::new(Mutex::new(Vec::new()));
        let asked = Arc::clone(&frames);
        ctx.set_wake(move |delay| asked.lock().unwrap().push(delay));

        let gone = root.join("co Gone.zip");
        let reason = fs::File::open(&gone).unwrap_err();
        let paths = [
            root.join("notes.txt"),
            root.join("co Spring.7z"),
            root.join("co Autumn.zip"),
            root.clone(),
            gone,
        ];
        let refused = drop.take(&ctx, &dropped(&paths), Ok(folder.clone()));
        let no_export = "notes.txt not copied: an export is a folder, a .zip or a .7z";
        assert_eq!(refused, [no_export]);
        assert_eq!(
            notices(&received),
            [(NoticeKind::Warning, no_export.to_owned())]
        );
        // Every copy has ended before the first end is taken: each end asks for a frame, as the
        // notice above did.
        wait_until("four copies did not end", || {
            frames.lock().unwrap().len() == 5
        });
        assert_eq!(*frames.lock().unwrap(), [Duration::ZERO; 5]);

        use NoticeKind::{Error, Success, Warning};
        let gone = format!("co Gone.zip not copied: {reason}");
        for (name, kind, text) in [
            (
                "co Spring.7z",
                Success,
                "co Spring.7z copied into the old_exports folder",
            ),
            (
                "co Autumn.zip",
                Warning,
                "co Autumn.zip is already in the old_exports folder: nothing copied",
            ),
            (
                "exports_drop_ends",
                Warning,
                "exports_drop_ends not copied: the old_exports folder is inside it",
            ),
            ("co Gone.zip", Error, gone.as_str()),
        ] {
            assert_eq!(drop.strip_line(), Some(format!("Copying {name}…")));
            let logged = (kind != Success).then(|| text.to_owned());
            assert_eq!(drop.poll(&ctx), logged, "{name}");
            assert_eq!(notices(&received), [(kind, text.to_owned())], "one a call");
        }
        assert_eq!(drop.strip_line(), None);
        assert_eq!(drop.poll(&ctx), None);
        assert_eq!(
            fs::read(folder.join("co Spring.7z")).unwrap(),
            b"co Spring.7z"
        );
        assert_eq!(fs::read(folder.join("co Autumn.zip")).unwrap(), b"ours");
    }

    #[test]
    fn without_a_folder_to_copy_into_each_export_is_refused_with_its_error() {
        let (mut drop, ctx, received) = scene();
        let paths = ["co Spring.7z", "co Autumn.zip"].map(PathBuf::from);
        let refused = drop.take(&ctx, &dropped(&paths), Err(io::Error::other("no room")));
        let texts =
            ["co Spring.7z", "co Autumn.zip"].map(|name| format!("{name} not copied: no room"));
        assert_eq!(refused, texts);
        assert_eq!(
            notices(&received),
            texts.map(|text| (NoticeKind::Error, text))
        );
        assert_eq!(drop.strip_line(), None);
    }

    #[test]
    fn the_area_is_outlined_only_while_files_are_dragged_over_the_window() {
        let area = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(200.0, 100.0));
        let stroke = egui::Stroke::new(2.0, dark().selection.stroke.color);
        let ctx = egui::Context::default();
        studio_core::theme::install(&ctx);
        for hovered in [vec![egui::HoveredFile::default()], Vec::new()] {
            let dragged = !hovered.is_empty();
            let input = egui::RawInput {
                hovered_files: hovered,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| drop_outline(ui, area));
            let shapes = std::mem::take(&mut output.shapes);
            // Nothing renders here, so the frame's texture deltas are dropped on purpose.
            output.drop_without_applying_deltas();
            let lines = shapes.iter().filter_map(|clipped| match &clipped.shape {
                egui::Shape::LineSegment { points, stroke: s } if *s == stroke => {
                    Some(egui::Rect::from_two_pos(points[0], points[1]))
                }
                _ => None,
            });
            // 4 points inside the area, and `dashed_rect` draws half a point further in.
            let edge = dragged.then(|| area.shrink(4.5));
            assert_eq!(lines.reduce(egui::Rect::union), edge);
        }
    }
}

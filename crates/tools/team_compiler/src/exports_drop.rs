//! The exports dropped on the window, copied into the exports folder. The copies run on a thread
//! of their own, since a large export takes seconds. The check that shows a new export in the grid
//! is not started here: the watch over the exports folder starts it, as for any change there.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use pipeline::{CopyInError, copy_in};
use studio_core::{Notice, NoticeKind, ToolContext};

use crate::cli::exports_root;
use crate::gui_run::RunLog;
use crate::reader::source_kind;

/// The drops of one window.
#[derive(Default)]
pub(crate) struct ExportsDrop {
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
    /// Takes the files and folders dropped in a frame. A path that is no export is refused at
    /// once; the others are copied into the exports folder the settings name now.
    pub(crate) fn take(
        &mut self,
        ctx: &ToolContext,
        log: &mut RunLog,
        dropped: &[egui::DroppedFileHandle],
    ) {
        for file in dropped {
            let path = file.path();
            let name = name_of(path);
            if source_kind(path).is_none() {
                let why = "an export is a folder, a .zip or a .7z";
                notify(ctx, log, NoticeKind::Warning, not_copied(&name, why));
                continue;
            }
            let folder = exports_root(None, &ctx.common(), &ctx.paths().exe_dir);
            self.copier
                .get_or_insert_with(|| Copier::new(ctx.clone()))
                .asked
                .send((path.to_owned(), folder))
                .expect("the thread listens until this sender is gone");
            self.names.push_back(name);
        }
    }

    /// Shows a notice of how the next copy that has ended went. It takes at most one a call, so
    /// that each is drawn. The notice asks for a frame, whose own call takes the next.
    pub(crate) fn poll(&mut self, ctx: &ToolContext, log: &mut RunLog) {
        let Some(copier) = &self.copier else {
            return;
        };
        let Ok(end) = copier.ended.try_recv() else {
            return;
        };
        let name = self.names.pop_front().expect("each copy asked has a name");
        let (kind, text) = match end {
            Ok(()) => (
                NoticeKind::Success,
                format!("{name} copied into the exports folder"),
            ),
            Err(CopyInError::NameTaken) => (
                NoticeKind::Warning,
                format!("{name} is already in the exports folder: nothing copied"),
            ),
            Err(CopyInError::HoldsFolder) => (
                NoticeKind::Warning,
                not_copied(&name, "the exports folder is inside it"),
            ),
            Err(CopyInError::Failed(error)) => {
                (NoticeKind::Error, not_copied(&name, &error.to_string()))
            }
        };
        notify(ctx, log, kind, text);
    }

    /// The name of the export being copied; `None` when none is.
    pub(crate) fn copying(&self) -> Option<&str> {
        self.names.front().map(String::as_str)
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
                    log::debug!("{}: copied after the window closed", source.display());
                    return;
                }
                ctx.request_repaint_after(Duration::ZERO);
            }
        });
        Copier { asked, ended }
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

/// Shows `text` as a notice of `kind`, and adds it to the log too when nothing was copied: of
/// several exports dropped at once, only the last one's notice stays on screen.
fn notify(ctx: &ToolContext, log: &mut RunLog, kind: NoticeKind, text: String) {
    if kind != NoticeKind::Success {
        log.append_refusal(&text);
    }
    ctx.notify(Notice {
        text,
        kind,
        action: None,
    });
}

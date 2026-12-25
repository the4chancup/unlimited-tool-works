//! The pictures the grid's detail window shows, each an export file a top box names, uploaded
//! as a texture once. A picture the file already holds (`PictureFile::kept`) is uploaded by the
//! frame that first asks for it. Any other is sent to a thread of its own at the first ask,
//! which reads it, decodes it and scales it down, and a later frame uploads it.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use archives::Archive;
use crossbeam_channel::{Receiver, Sender};
use export_grid::PictureFile;

use crate::picture;

/// Where one picture stands.
enum Picture {
    /// Sent to the worker, not answered yet.
    Loading,
    /// Uploaded.
    Loaded(egui::TextureHandle),
    /// It could not be read or decoded: asked once, never again.
    Unreadable,
}

/// The detail window's pictures: each file's texture, from the picture the file holds or once
/// the worker has read it, kept until `clear`.
#[derive(Default)]
pub(crate) struct Pictures {
    pictures: HashMap<PictureFile, Picture>,
    /// The reading thread, started at the first ask and stopped by `clear`.
    worker: Option<Worker>,
}

/// The reading thread, as its channels: files in, decoded images out (`None`: the file could
/// not be read or decoded).
struct Worker {
    asks: Sender<PictureFile>,
    answers: Receiver<(PictureFile, Option<egui::ColorImage>)>,
}

impl Worker {
    /// A thread that reads each file sent to it, until the sender drops, and asks `ctx` for a
    /// repaint after each answer.
    fn spawn(ctx: &egui::Context) -> Worker {
        let (asks, asked) = crossbeam_channel::unbounded::<PictureFile>();
        let (answer, answers) = crossbeam_channel::unbounded();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for file in asked {
                let image = match read(&file) {
                    Ok(image) => Some(image),
                    Err(error) => {
                        log::debug!("{}: {error:#}", file.path);
                        None
                    }
                };
                // The send fails once `clear` has dropped the receiver: the answer is stale.
                if answer.send((file, image)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Worker { asks, answers }
    }
}

impl Pictures {
    /// `file`'s texture, or `None` while it loads or when it cannot be read. The first ask
    /// uploads the picture `file` holds, or sends `file` to the worker when it holds none.
    pub(crate) fn texture(
        &mut self,
        ctx: &egui::Context,
        file: &PictureFile,
    ) -> Option<egui::TextureHandle> {
        match self.pictures.get(file) {
            Some(Picture::Loaded(texture)) => return Some(texture.clone()),
            Some(Picture::Loading | Picture::Unreadable) => return None,
            None => {}
        }
        if let Some(image) = &file.kept {
            let texture = upload(ctx, file, Arc::clone(image));
            self.pictures
                .insert(file.clone(), Picture::Loaded(texture.clone()));
            return Some(texture);
        }
        let worker = self.worker.get_or_insert_with(|| Worker::spawn(ctx));
        // The send fails only when the worker has stopped; the picture then stays loading.
        if worker.asks.send(file.clone()).is_err() {
            log::debug!("the pictures' worker has stopped");
        }
        self.pictures.insert(file.clone(), Picture::Loading);
        None
    }

    /// Uploads the pictures the worker has answered since the last call.
    pub(crate) fn receive(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else {
            return;
        };
        for (file, image) in worker.answers.try_iter() {
            let picture = match image {
                Some(image) => Picture::Loaded(upload(ctx, &file, Arc::new(image))),
                None => Picture::Unreadable,
            };
            self.pictures.insert(file, picture);
        }
    }

    /// Forgets every picture, so each is read again when next asked for, since the files may
    /// have changed; one its file holds is only uploaded again. The worker stops, and the
    /// answers it still had on the way are dropped.
    pub(crate) fn clear(&mut self) {
        self.pictures.clear();
        self.worker = None;
    }

    /// Whether a picture asked for since the last `clear` is of one of `exports`, the exports'
    /// folders and archives.
    pub(crate) fn holds_any_of(&self, exports: &[PathBuf]) -> bool {
        self.pictures
            .keys()
            .any(|file| exports.contains(&file.export))
    }

    /// Whether `file` was asked for and its answer has not been received yet.
    #[cfg(test)]
    pub(crate) fn is_loading(&self, file: &PictureFile) -> bool {
        matches!(self.pictures.get(file), Some(Picture::Loading))
    }
}

/// `image`, the picture of `file`, as a texture.
fn upload(
    ctx: &egui::Context,
    file: &PictureFile,
    image: Arc<egui::ColorImage>,
) -> egui::TextureHandle {
    ctx.load_texture(file.path.clone(), image, egui::TextureOptions::LINEAR)
}

/// `file` read from its export's folder or `.zip`, as [`picture::image`] makes it. A `.7z`'s
/// file is asked for only when its check kept no picture of it, and fails here: no folder is
/// at the archive's path.
fn read(file: &PictureFile) -> anyhow::Result<egui::ColorImage> {
    // For a `.zip` export `export` is the archive itself, opened again for each picture:
    // `open` reads the entry table alone and inflates nothing, so holding a zip open per
    // export would save little.
    let zip = file
        .export
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    let bytes = if zip {
        Archive::open(&file.export)?.read(&file.path)?
    } else {
        fs::read(file.export.join(&file.path))?
    };
    picture::image(&file.path, &bytes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use dds_convert::{BlockCodec, SourceFormat};

    use super::*;
    use crate::testing::scratch;

    /// A PNG `width` × `height`, opaque white.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let pixels = vec![255; width as usize * height as usize * 4];
        dds_convert::encode_png(&pixels, width, height).unwrap()
    }

    /// A DXT1 DDS `width` × `height` with its whole mip chain.
    fn dds(width: u32, height: u32) -> Vec<u8> {
        let decoded = dds_convert::decode(&png(width, height), SourceFormat::Png).unwrap();
        dds_convert::encode_dds(&decoded, BlockCodec::Bc1).unwrap()
    }

    /// The picture `name` of the export folder `export`.
    fn picture(export: &Path, name: &str) -> PictureFile {
        PictureFile {
            export: export.to_owned(),
            path: name.to_owned(),
            kept: None,
        }
    }

    /// Receives the worker's answers until none of `files` is loading, a real nap between
    /// tries: a hang guard of 120 s, not a speed bound.
    fn answered(pictures: &mut Pictures, ctx: &egui::Context, files: &[&PictureFile]) {
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            pictures.receive(ctx);
            if !files.iter().any(|file| pictures.is_loading(file)) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "no answer for {files:?} in 120 s"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_picture_reaches_the_window_at_most_256_texels_on_its_longer_side() {
        let temp = scratch("pictures_longest_side");
        let export = temp.path();
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        // A large raster, a DDS whose 500 × 250 mip is the smallest still long enough, and a
        // small raster, which keeps its size.
        for (name, bytes, size) in [
            ("large.png", png(600, 300), [256, 128]),
            ("kit.dds", dds(1000, 500), [256, 128]),
            ("small.png", png(40, 20), [40, 20]),
        ] {
            fs::write(export.join(name), bytes).unwrap();
            let file = picture(export, name);
            assert!(pictures.texture(&ctx, &file).is_none(), "{name}: loading");
            answered(&mut pictures, &ctx, &[&file]);
            let texture = pictures.texture(&ctx, &file).expect(name);
            assert_eq!(texture.size(), size, "{name}");
        }
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_asked_for_once() {
        let temp = scratch("pictures_unreadable");
        let export = temp.path();
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        fs::write(export.join("broken.dds"), b"not a texture").unwrap();
        let missing = picture(export, "missing.png");
        let broken = picture(export, "broken.dds");
        for file in [&missing, &broken] {
            pictures.texture(&ctx, file);
        }
        answered(&mut pictures, &ctx, &[&missing, &broken]);
        // Both become readable: asked again, the worker would now answer with a texture.
        fs::write(export.join("missing.png"), png(4, 4)).unwrap();
        fs::write(export.join("broken.dds"), dds(4, 4)).unwrap();
        for file in [&missing, &broken] {
            assert!(pictures.texture(&ctx, file).is_none(), "{file:?}");
        }
        // The worker answers in the order it is asked: once a later ask is answered, an
        // ask sent again before it would have been too.
        fs::write(export.join("later.png"), png(4, 4)).unwrap();
        let later = picture(export, "later.png");
        pictures.texture(&ctx, &later);
        answered(&mut pictures, &ctx, &[&later]);
        assert!(
            pictures.texture(&ctx, &later).is_some(),
            "premise: answered"
        );
        for file in [&missing, &broken] {
            assert!(pictures.texture(&ctx, file).is_none(), "{file:?}");
        }
    }

    #[test]
    fn a_picture_its_file_holds_is_uploaded_once_at_the_first_ask() {
        let ctx = egui::Context::default();
        let mut pictures = Pictures::default();
        // No file is there: a texture can only come from `kept`.
        let held = |width, height| PictureFile {
            kept: Some(Arc::new(
                picture::image("logo.png", &png(width, height)).unwrap(),
            )),
            ..picture(Path::new("co Midcup Map.7z"), "logo.png")
        };
        let logo = held(4, 2);
        let first = pictures.texture(&ctx, &logo).expect("at the first ask");
        assert_eq!(first.size(), [4, 2]);
        let second = pictures.texture(&ctx, &logo).expect("at the second");
        assert_eq!(second.id(), first.id(), "uploaded again");
        assert!(pictures.worker.is_none(), "sent to the worker");
        let other = pictures.texture(&ctx, &held(2, 4)).expect("another logo");
        assert_eq!(other.size(), [2, 4], "the first logo's texture");
    }

    // Once the worker has answered, the context is asked for a repaint: without the ask
    // the window would keep showing the empty box until something else woke it. The ask
    // is seen as it happens, before the answer is received, so an ask made only when a
    // frame receives the answer cannot pass for the worker's.
    #[test]
    fn a_picture_s_answer_asks_for_a_repaint() {
        let temp = scratch("pictures_repaint");
        let export = temp.path();
        let ctx = egui::Context::default();
        let asks = Arc::new(AtomicUsize::new(0));
        let seen = asks.clone();
        ctx.set_repaint_observer(move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
        });
        let mut pictures = Pictures::default();
        fs::write(export.join("logo.png"), png(8, 8)).unwrap();
        let file = picture(export, "logo.png");
        pictures.texture(&ctx, &file);
        // A hang guard of 120 s, not a speed bound. `receive` has not run, so the only
        // repaint this context can be asked for is the worker's, sent after its answer.
        let deadline = Instant::now() + Duration::from_secs(120);
        while asks.load(Ordering::Relaxed) == 0 {
            assert!(
                Instant::now() < deadline,
                "the answer asked for no repaint in 120 s"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        pictures.receive(&ctx);
        assert!(
            pictures.texture(&ctx, &file).is_some(),
            "the answer was already queued when the repaint was asked"
        );
    }
}

//! The pictures the grid's detail window shows: each export file a top box names, read and
//! decoded on a thread of its own, scaled down and uploaded as a texture once. A frame only
//! looks a picture up, or sends it to the thread the first time it is asked for.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use archives::Archive;
use crossbeam_channel::{Receiver, Sender};
use dds_convert::SourceFormat;
use export_grid::PictureFile;

/// The longest side a picture reaches the window with. The top box draws none larger than
/// 180 points, and a kit's texture, which can be 2048 texels square, must not reach the GPU
/// whole.
const LONGEST_SIDE: u32 = 256;

/// Where one picture stands.
enum Picture {
    /// Sent to the worker, not answered yet.
    Loading,
    /// Read, decoded and uploaded.
    Loaded(egui::TextureHandle),
    /// It could not be read or decoded: asked once, never again.
    Unreadable,
}

/// The detail window's pictures: each file's texture once the worker has read it, kept until
/// `clear`.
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
    /// sends it to the worker.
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
                Some(image) => Picture::Loaded(ctx.load_texture(
                    file.path.clone(),
                    image,
                    egui::TextureOptions::LINEAR,
                )),
                None => Picture::Unreadable,
            };
            self.pictures.insert(file, picture);
        }
    }

    /// Forgets every picture, so each is read again when next asked for: the files may have
    /// changed since. The worker stops, and the answers it still had on the way are dropped.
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

/// `file` read and decoded, scaled down so its longer side is at most `LONGEST_SIDE`.
fn read(file: &PictureFile) -> anyhow::Result<egui::ColorImage> {
    let format = Path::new(&file.path)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(SourceFormat::from_extension)
        .context("not an image the Compiler reads")?;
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
    let decoded = dds_convert::decode(&bytes, format)?;
    let (pixels, width, height) = small_enough(&decoded)?;
    let size = [width as usize, height as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, &pixels))
}

/// `decoded`'s pixels with a longer side of at most `LONGEST_SIDE`, and their width and
/// height: the smallest mip the texture carries that is still at least that long, scaled
/// down the rest of the way.
fn small_enough(decoded: &dds_convert::Decoded) -> anyhow::Result<(Vec<u8>, u32, u32)> {
    let side = |length: u32, level: usize| (length >> level).max(1);
    let mut level = 0;
    while level + 1 < decoded.mips.len()
        && side(decoded.width, level + 1).max(side(decoded.height, level + 1)) >= LONGEST_SIDE
    {
        level += 1;
    }
    let (width, height) = (side(decoded.width, level), side(decoded.height, level));
    let pixels = decoded
        .mips
        .get(level)
        .context("a texture with no pixels")?;
    // Checked here: an image of the wrong length panics on its way to a texture.
    anyhow::ensure!(
        pixels.len() == width as usize * height as usize * 4,
        "mip {level} does not fill {width} × {height}"
    );
    let longer = width.max(height);
    if longer <= LONGEST_SIDE {
        return Ok((pixels.clone(), width, height));
    }
    let scaled = |length: u32| ((length * LONGEST_SIDE + longer / 2) / longer).max(1);
    let (new_width, new_height) = (scaled(width), scaled(height));
    // Portraits and logos are cut out on transparency: a straight-alpha resize keeps a
    // transparent texel's colour from bleeding into its neighbours.
    let resized = dds_convert::resize_straight_alpha(pixels, width, height, new_width, new_height)?;
    Ok((resized, new_width, new_height))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use dds_convert::BlockCodec;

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

    /// The solid colour mip `level` of a test chain is painted in.
    fn mip_colour(level: usize) -> [u8; 4] {
        [level as u8 * 16, level as u8 * 8, level as u8 * 4, 255]
    }

    /// A `Decoded` `width` × `height` with its whole mip chain, each mip one solid colour
    /// of its own (`mip_colour`), so a test can tell which mip `small_enough` picked.
    fn solid_decoded(width: u32, height: u32) -> dds_convert::Decoded {
        let mut mips = Vec::new();
        for level in 0..32 {
            let (w, h) = ((width >> level).max(1), (height >> level).max(1));
            let colour = mip_colour(level);
            let mut mip = Vec::with_capacity(w as usize * h as usize * 4);
            for _ in 0..w as usize * h as usize {
                mip.extend_from_slice(&colour);
            }
            mips.push(mip);
            if w == 1 && h == 1 {
                break;
            }
        }
        dds_convert::Decoded {
            width,
            height,
            mips,
            blocks: None,
            authored_mips: true,
            uncompressed: false,
        }
    }

    /// The pixels of `small_enough`'s answer all in `colour`.
    fn all_of(pixels: &[u8], colour: [u8; 4]) -> bool {
        pixels.as_chunks::<4>().0.iter().all(|px| *px == colour)
    }

    // A member's kit texture comes down its mip chain to the smallest mip still 256 long,
    // and that mip is what reaches the window — scaled the rest of the way, never a bigger
    // mip's sharper pixels nor a smaller mip's softer ones.
    #[test]
    fn the_smallest_mip_still_256_long_is_the_one_scaled() {
        // 1000 × 500: mip 1 is 500 × 250, the last with a side of 256 or more.
        let (pixels, width, height) = small_enough(&solid_decoded(1000, 500)).unwrap();
        assert_eq!((width, height), (256, 128));
        assert_eq!(pixels.len(), 256 * 128 * 4);
        assert!(all_of(&pixels, mip_colour(1)), "mip 1's colour");
        // 1024 × 512: mip 2 is 256 × 128, a side of exactly 256 still long enough.
        let (pixels, width, height) = small_enough(&solid_decoded(1024, 512)).unwrap();
        assert_eq!((width, height), (256, 128));
        assert_eq!(pixels.len(), 256 * 128 * 4);
        assert!(all_of(&pixels, mip_colour(2)), "mip 2's colour");
    }

    // A tall picture's mip is picked by its height as much as its width: 100 × 1000's
    // mip 1 is 50 × 500, scaled to 26 × 256 — a pick by width alone would find no mip
    // 256 wide and take mip 0's pixels instead.
    #[test]
    fn a_tall_picture_takes_the_mip_its_height_picks() {
        let (pixels, width, height) = small_enough(&solid_decoded(100, 1000)).unwrap();
        assert_eq!((width, height), (26, 256));
        assert!(all_of(&pixels, mip_colour(1)), "mip 1's colour");
    }

    // A scaled side rounds to the nearest texel: 601 × 300's height scales to 128, not
    // the 127 a truncation gives — a portrait's edge would sit a texel off.
    #[test]
    fn a_scaled_side_is_rounded_to_the_nearest_texel() {
        let mut decoded = solid_decoded(601, 300);
        decoded.mips.truncate(1);
        let (pixels, width, height) = small_enough(&decoded).unwrap();
        assert_eq!((width, height), (256, 128));
        assert_eq!(pixels.len(), 256 * 128 * 4);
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

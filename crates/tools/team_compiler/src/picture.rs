//! A texture's bytes as an image the grid's detail window shows, scaled down to what the
//! window's top box needs.

use std::path::Path;

use anyhow::Context as _;
use dds_convert::SourceFormat;

/// The longest side a picture reaches the window with. The top box draws none larger than
/// 180 points, and a kit's texture, which can be 2048 texels square, must not reach the GPU
/// whole.
const LONGEST_SIDE: u32 = 256;

/// `bytes`, the contents of the file at `path`, decoded in the format its extension names and
/// scaled down so its longer side is at most `LONGEST_SIDE`.
pub(crate) fn image(path: &str, bytes: &[u8]) -> anyhow::Result<egui::ColorImage> {
    let format = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .and_then(SourceFormat::from_extension)
        .context("not an image the Compiler reads")?;
    let decoded = dds_convert::decode(bytes, format)?;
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
    use super::*;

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
}

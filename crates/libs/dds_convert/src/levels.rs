//! Hand-made mip levels: a texture's smaller levels taken from other images, or faded by a
//! list of alpha values.

use std::ops::RangeInclusive;

use crate::resample::{resize, rounded_ratio};
use crate::{ConvertError, Decoded, mips, validate};

/// An image that gives some of a texture's smaller levels.
#[derive(Debug, Clone)]
pub(crate) struct LevelSource<'a> {
    /// The levels it gives, level 0 being the texture itself. Those past the texture's
    /// smallest level are ignored.
    pub(crate) levels: RangeInclusive<u32>,
    /// The image, of any size, whose top level is resized to each of those levels.
    pub(crate) image: &'a Decoded,
}

/// `texture` with hand-made levels, to convert as any texture. A level that one of `sources`
/// gives is that source's image. With a source, every other level is made from the top one.
/// With none, a raster texture's are made from its top one, and so are those of a DDS or FTEX
/// that holds only its top one when `alpha` holds several values; any other DDS or FTEX keeps
/// its own levels. `alpha` then fades the levels no source gives: from level 0 on, each one's
/// alpha is multiplied by its value over 255, the last value standing for every smaller level.
/// An empty `alpha` fades nothing.
///
/// # Errors
///
/// `ConvertError::InvalidDecoded` as [`crate::convert`], for the texture or a source's image.
pub(crate) fn with_levels(
    mut texture: Decoded,
    sources: &[LevelSource],
    alpha: &[u8],
) -> Result<Decoded, ConvertError> {
    validate(&texture)?;
    for source in sources {
        validate(source.image)?;
    }
    if !sources.is_empty() {
        texture.mips.truncate(1);
        texture.authored_mips = false;
    }
    if !texture.authored_mips || (texture.mips.len() == 1 && alpha.len() > 1) {
        let below = mips::generate(texture.width, texture.height, &texture.mips[0]);
        texture
            .mips
            .extend(below.into_iter().map(|mip| mip.pixels.into_owned()));
        texture.authored_mips = true;
    }
    // The blocks hold the levels as they were.
    texture.blocks = None;
    for (level, pixels) in (0..).zip(&mut texture.mips) {
        if let Some(source) = sources.iter().find(|source| source.levels.contains(&level)) {
            let image = source.image;
            let width = (texture.width >> level).max(1);
            let height = (texture.height >> level).max(1);
            *pixels = resize(&image.mips[0], image.width, image.height, width, height)?;
        } else if let Some(&value) = alpha.get(level as usize).or(alpha.last()) {
            for texel in pixels.as_chunks_mut::<4>().0 {
                texel[3] = rounded_ratio(u32::from(texel[3]) * u32::from(value), 255);
            }
        }
    }
    Ok(texture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resample::resize_straight_alpha;
    use crate::{BlockCodec, Blocks};

    const RED: [u8; 4] = [200, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 200, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 200, 255];
    const YELLOW: [u8; 4] = [200, 200, 0, 255];

    /// A `side` x `side` image whose levels are `colors`, one flat colour each: a raster
    /// source's for one colour, a DDS's own chain for several.
    fn flat(side: u32, colors: &[[u8; 4]]) -> Decoded {
        let mips = colors
            .iter()
            .enumerate()
            .map(|(level, color)| color.repeat(((side >> level) * (side >> level)) as usize))
            .collect();
        Decoded {
            width: side,
            height: side,
            mips,
            blocks: None,
            authored_mips: colors.len() > 1,
            uncompressed: false,
        }
    }

    /// The colour of each level of `texture`, each checked to be flat and of its level's size.
    fn colors(texture: &Decoded) -> Vec<[u8; 4]> {
        validate(texture).unwrap();
        assert!(texture.authored_mips, "conversion keeps the levels");
        texture
            .mips
            .iter()
            .map(|pixels| {
                let texels = pixels.as_chunks::<4>().0;
                assert!(texels.iter().all(|texel| *texel == texels[0]));
                texels[0]
            })
            .collect()
    }

    fn source(levels: RangeInclusive<u32>, image: &Decoded) -> LevelSource<'_> {
        LevelSource { levels, image }
    }

    #[test]
    fn each_level_is_its_source_s_or_made_from_the_top_one() {
        let (full_size, small) = (flat(32, &[GREEN]), flat(2, &[BLUE]));
        // The second source reaches past the smallest level.
        let sources = [source(2..=2, &full_size), source(4..=u32::MAX, &small)];
        let levels = with_levels(flat(32, &[RED]), &sources, &[]).unwrap();
        assert_eq!(colors(&levels), [RED, RED, GREEN, RED, BLUE, BLUE]);
    }

    // A normal map can hold a direction in its alpha, which must not weigh on its other
    // channels.
    #[test]
    fn a_source_s_image_is_resized_with_each_channel_on_its_own() {
        let (opaque, faint) = ([200, 100, 0, 255], [0, 50, 100, 51]);
        let image = Decoded {
            mips: vec![[opaque, faint, opaque, faint].concat()],
            ..flat(2, &[RED])
        };
        // Halfway between the two texels, in every channel.
        let mean = [100, 75, 50, 153];
        let weighted = resize_straight_alpha(&image.mips[0], 2, 2, 1, 1).unwrap();
        assert_ne!(weighted, mean, "premise: weighing by alpha shows");
        let levels = with_levels(flat(2, &[RED]), &[source(1..=1, &image)], &[]).unwrap();
        assert_eq!(colors(&levels), [RED, mean]);
    }

    #[test]
    fn a_source_drops_the_texture_s_own_smaller_levels_and_its_blocks() {
        let mut dds = flat(8, &[RED, YELLOW, YELLOW]);
        dds.blocks = Some(Blocks {
            codec: BlockCodec::Bc1,
            mips: vec![vec![0; 32], vec![0; 8], vec![0; 8]],
        });
        let green = flat(8, &[GREEN, YELLOW]);
        let levels = with_levels(dds, &[source(2..=2, &green)], &[]).unwrap();
        assert_eq!(colors(&levels), [RED, RED, GREEN, RED]);
        assert_eq!(levels.blocks, None);
    }

    #[test]
    fn the_alpha_list_fades_each_level_by_its_value_and_the_last_one_repeats() {
        let levels = with_levels(flat(16, &[RED]), &[], &[255, 255, 127, 0]).unwrap();
        let alphas: Vec<u8> = colors(&levels).iter().map(|color| color[3]).collect();
        assert_eq!(alphas, [255, 255, 127, 0, 0]);
    }

    #[test]
    fn the_alpha_list_keeps_a_texture_s_own_levels_and_spares_a_source_s() {
        let own = with_levels(flat(8, &[RED, YELLOW]), &[], &[51]).unwrap();
        assert_eq!(colors(&own), [[200, 0, 0, 51], [200, 200, 0, 51]]);

        let green = flat(8, &[GREEN]);
        let mixed = with_levels(flat(4, &[RED]), &[source(1..=1, &green)], &[255, 0]).unwrap();
        assert_eq!(colors(&mixed), [RED, GREEN, [200, 0, 0, 0]]);
    }

    #[test]
    fn a_list_of_several_values_makes_the_levels_a_one_level_dds_lacks() {
        let one_level = || Decoded {
            authored_mips: true,
            ..flat(8, &[RED])
        };
        let alphas = |list: &[u8]| -> Vec<u8> {
            let levels = with_levels(one_level(), &[], list).unwrap();
            colors(&levels).iter().map(|color| color[3]).collect()
        };
        assert_eq!(alphas(&[255, 127, 0]), [255, 127, 0, 0]);
        assert_eq!(alphas(&[255, 0]), [255, 0, 0, 0]);
        // One value fades what is there.
        assert_eq!(alphas(&[127]), [127]);
        // Two levels are the file's own, however many values the list holds.
        let two = with_levels(flat(8, &[RED, YELLOW]), &[], &[255, 127, 0]).unwrap();
        assert_eq!(colors(&two), [RED, [200, 200, 0, 127]]);
    }

    #[test]
    fn a_source_s_image_that_no_decode_makes_is_refused() {
        let mut broken = flat(4, &[GREEN]);
        broken.mips.clear();
        let result = with_levels(flat(4, &[RED]), &[source(1..=1, &broken)], &[]);
        assert!(matches!(result, Err(ConvertError::InvalidDecoded(_))));
    }

    #[test]
    fn the_alpha_list_fades_every_generated_level_from_the_unmultiplied_chain() {
        // A flat alpha of 127 fades once by 128 on every level, to 63.75
        // rounded to 64: the smaller levels are generated from the unfaded top
        // level, so a version that faded the top level first would halve them
        // again to 32.
        let levels = with_levels(flat(16, &[[200, 0, 0, 127]]), &[], &[128]).unwrap();
        let alphas: Vec<u8> = colors(&levels).iter().map(|color| color[3]).collect();
        assert_eq!(alphas, vec![64; 5]);
    }
}

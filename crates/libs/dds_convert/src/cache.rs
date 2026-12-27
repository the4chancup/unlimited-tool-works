//! The session conversion cache: finished container bytes keyed by source
//! hash, source format and target.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use crate::encode::is_bc5_source;
use crate::levels::{LevelSource, with_levels};
use crate::{
    BlockCodec, CachePolicy, ConvertError, Decoded, SourceFormat, SourceHash, Target, TextureRole,
    dds, source_hash,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    hash: SourceHash,
    format: SourceFormat,
    target: Target,
}

/// One file giving some of a texture's smaller levels, before decoding.
pub struct LevelFile<'a> {
    /// The levels it gives; those past the texture's smallest level are ignored.
    pub levels: RangeInclusive<u32>,
    /// The file's bytes, in `format`.
    pub bytes: &'a [u8],
    /// The format `bytes` is in.
    pub format: SourceFormat,
    /// What the caller calls the file: a [`ConvertError::LevelFile`] gives the file's
    /// place in `files`, and the caller reports it by this name. `""` when it has none.
    pub name: &'a str,
}

/// The session cache in front of `decode` + `convert`: finished container
/// bytes by (source hash, source format, target). `Bypass` never inserts
/// and never reads.
pub struct Converter {
    entries: Mutex<HashMap<CacheKey, Arc<[u8]>>>,
}

impl Converter {
    /// An empty cache.
    pub fn new() -> Self {
        Converter {
            entries: Mutex::new(HashMap::new()),
        }
    }

    /// Decodes `bytes` as `format`, converts for `target`, and caches the
    /// result under `hash` when `cache` is `Use`. A DDS or FTEX source whose
    /// blocks `target` keeps is rewrapped without the decode: the output is
    /// the bytes `decode` + `convert` would make. `hash` is the caller's
    /// [`crate::source_hash`] of `bytes`, computed once at materialization.
    pub fn convert(
        &self,
        hash: SourceHash,
        bytes: &[u8],
        format: SourceFormat,
        target: Target,
        cache: CachePolicy,
    ) -> Result<Arc<[u8]>, ConvertError> {
        self.convert_keyed(hash, format, target, cache, || {
            decode_and_convert(bytes, format, target)
        })
    }

    /// `bytes` in `format` with hand-made levels, converted for `target`, cached under a key
    /// covering the texture's and every file's bytes, their levels and `alpha`.
    ///
    /// With `files`, each level that one names is that file's image, resized, and every other
    /// level is made from the texture's top one. With none, a DDS or FTEX keeps its own levels,
    /// unless it holds one level and `alpha` several values: it then gets the full chain, as a
    /// picture does. `alpha` multiplies the alpha of each level that no file gives by its value
    /// over 255, from level 0 on, the last value standing for every smaller level.
    ///
    /// Unlike [`Converter::convert`] there is no pass-through: the texture's own blocks are
    /// dropped. A BC5 texture is written as a normal map whatever role `target` gives, and
    /// `alpha` fades no normal map, whose alpha holds the normal's X. A level file that cannot
    /// be decoded fails as [`ConvertError::LevelFile`], naming its place in `files`.
    pub fn convert_levels(
        &self,
        bytes: &[u8],
        format: SourceFormat,
        files: &[LevelFile],
        alpha: &[u8],
        target: Target,
        cache: CachePolicy,
    ) -> Result<Arc<[u8]>, ConvertError> {
        self.convert_keyed(
            levels_hash(bytes, files, alpha),
            format,
            target,
            cache,
            || decode_levels_and_convert(bytes, format, files, alpha, target),
        )
    }

    /// The cache's look-up, insert and `Bypass` logic, shared by `convert` and
    /// `convert_levels`: `work` runs only on a miss or a bypass.
    fn convert_keyed(
        &self,
        hash: SourceHash,
        format: SourceFormat,
        target: Target,
        cache: CachePolicy,
        work: impl FnOnce() -> Result<Vec<u8>, ConvertError>,
    ) -> Result<Arc<[u8]>, ConvertError> {
        if cache == CachePolicy::Bypass {
            return Ok(work()?.into());
        }
        let key = CacheKey {
            hash,
            format,
            target,
        };
        if let Some(hit) = self.entries.lock().unwrap().get(&key).cloned() {
            log::debug!("conversion cache hit");
            return Ok(hit);
        }
        let output: Arc<[u8]> = work()?.into();
        log::debug!("conversion cache miss, storing {} bytes", output.len());
        self.entries.lock().unwrap().insert(key, output.clone());
        Ok(output)
    }

    /// Bytes currently retained, for the pipeline's memory budget.
    pub fn retained_bytes(&self) -> usize {
        self.entries
            .lock()
            .unwrap()
            .values()
            .map(|entry| entry.len())
            .sum()
    }

    /// Drops every retained entry.
    pub fn clear(&self) {
        self.entries.lock().unwrap().clear();
    }
}

impl Default for Converter {
    fn default() -> Self {
        Self::new()
    }
}

/// The cache key's hash for a texture with level files or an alpha list: a SHA-256 over
/// the texture's bytes, then for each file its range's two ends as little-endian `u32`s
/// and its bytes' hash, then `alpha`. Nothing separates the parts: two sources could share
/// a hash only if one's bytes ended in the other's parts, which no texture file's do.
fn levels_hash(bytes: &[u8], files: &[LevelFile], alpha: &[u8]) -> SourceHash {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    for file in files {
        hasher.update(file.levels.start().to_le_bytes());
        hasher.update(file.levels.end().to_le_bytes());
        hasher.update(source_hash(file.bytes).0);
    }
    hasher.update(alpha);
    SourceHash(hasher.finalize().into())
}

/// `decode` + `convert`, skipping the decode when the source's blocks pass
/// through: a whole mip chain decoded to RGBA (about 22 MB for a 2048x2048
/// texture) would be thrown away unread.
fn decode_and_convert(
    bytes: &[u8],
    format: SourceFormat,
    target: Target,
) -> Result<Vec<u8>, ConvertError> {
    let dds_bytes = match format {
        SourceFormat::Dds => wezlib::decompress_if_wrapped(bytes)?,
        SourceFormat::Ftex => Cow::Owned(ftex::ftex_to_dds(bytes)?),
        SourceFormat::Png
        | SourceFormat::Jpeg
        | SourceFormat::Bmp
        | SourceFormat::WebP
        | SourceFormat::Tga
        | SourceFormat::Tiff
        | SourceFormat::Jxl => return crate::convert(&crate::decode(bytes, format)?, target),
    };
    if let Some(output) = dds::pass_through(&dds_bytes, target)? {
        return Ok(output);
    }
    crate::convert(&dds::decode_dds(&dds_bytes)?, target)
}

/// `decode` of the texture and of each level file, [`with_levels`] with `alpha`,
/// then `convert`, in the normal-map role for a BC5 texture whatever `target`'s.
fn decode_levels_and_convert(
    bytes: &[u8],
    format: SourceFormat,
    files: &[LevelFile],
    alpha: &[u8],
    mut target: Target,
) -> Result<Vec<u8>, ConvertError> {
    let mut texture = crate::decode(bytes, format)?;
    // `convert` tells a BC5 source by its blocks, which `with_levels` drops.
    if is_bc5_source(&texture) {
        target.role = TextureRole::Normal;
    }
    let mut images = files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            crate::decode(file.bytes, file.format).map_err(|error| ConvertError::LevelFile {
                index,
                source: Box::new(error),
            })
        })
        .collect::<Result<Vec<Decoded>, _>>()?;
    if target.role == TextureRole::Normal {
        bc3_normal_x_in_red(&mut texture);
        for image in &mut images {
            bc3_normal_x_in_red(image);
        }
    }
    let sources = files
        .iter()
        .zip(&images)
        .map(|(file, image)| LevelSource {
            levels: file.levels.clone(),
            image,
        })
        .collect::<Vec<_>>();
    let textured = with_levels(texture, &sources, alpha)?;
    crate::convert(&textured, target)
}

/// A BC3 image bound for a normal-role target is stored in the DXT5nm
/// layout — X in alpha, Y in green, red a value the shader does not read —
/// but the normal-map encode reads X from red. Every level's red takes its
/// alpha's value first. An image whose blocks are not BC3 (a raster decode,
/// BC5) already carries X in red.
fn bc3_normal_x_in_red(decoded: &mut Decoded) {
    if !matches!(
        decoded.blocks.as_ref().map(|blocks| blocks.codec),
        Some(BlockCodec::Bc3)
    ) {
        return;
    }
    for mip in &mut decoded.mips {
        for texel in mip.as_chunks_mut::<4>().0 {
            texel[0] = texel[3];
        }
    }
}

#[cfg(test)]
mod tests {
    use pes_version::{Engine, PesVersion};

    use super::*;
    use crate::{BlockCodec, TextureRole, encode_png};

    /// BC3's error on a flat texel: the color endpoints quantize to 565 and
    /// the alpha block interpolates a ramp, so a flat value can land a few
    /// steps off. 16 bounds that and stays far below the 40-against-200 gap
    /// these tests read.
    const BC3_TOLERANCE: u8 = 16;

    fn target(version: PesVersion, role: TextureRole) -> Target {
        Target {
            version,
            role,
            keep_uncompressed: false,
        }
    }

    /// A `side` x `side` texture of one flat texel, encoded to a BC3 DDS with
    /// its whole chain generated. `texel` is what `decode` reads back: the
    /// DXT5nm layout a normal-map source is stored in carries X in alpha and
    /// Y in green.
    fn bc3_dds(texel: [u8; 4], side: u32) -> Vec<u8> {
        let decoded = Decoded {
            width: side,
            height: side,
            mips: vec![texel.repeat((side * side) as usize)],
            blocks: None,
            authored_mips: false,
            uncompressed: false,
        };
        crate::encode_dds(&decoded, BlockCodec::Bc3).unwrap()
    }

    /// A `side` x `side` PNG of one flat texel.
    fn png(texel: [u8; 4], side: u32) -> Vec<u8> {
        encode_png(&texel.repeat((side * side) as usize), side, side).unwrap()
    }

    /// `bytes` in `format` giving level 2, named as a member would name it.
    fn level_file<'a>(bytes: &'a [u8], format: SourceFormat) -> LevelFile<'a> {
        LevelFile {
            levels: 2..=2,
            bytes,
            format,
            name: "body_mip2",
        }
    }

    /// The texture `bytes` converted for `target` with `files` as its level
    /// files and no alpha list, decoded back to its mips.
    fn convert_levels(
        bytes: &[u8],
        format: SourceFormat,
        files: &[LevelFile],
        target: Target,
    ) -> Decoded {
        let out = Converter::new()
            .convert_levels(bytes, format, files, &[], target, CachePolicy::Use)
            .unwrap();
        decoded_for(&out, target.version)
    }

    /// `made`, a texture converted for `version`, decoded.
    fn decoded_for(made: &[u8], version: PesVersion) -> Decoded {
        let format = match version.engine() {
            Engine::PreFox => SourceFormat::Dds,
            Engine::Fox => SourceFormat::Ftex,
        };
        crate::decode(made, format).unwrap()
    }

    /// Every texel's `channel` of `mip` within `BC3_TOLERANCE` of `expected`.
    fn assert_channel(mip: &[u8], channel: usize, expected: u8) {
        for texel in mip.as_chunks::<4>().0 {
            assert!(
                texel[channel].abs_diff(expected) <= BC3_TOLERANCE,
                "channel {channel}: {texel:?} is not within {BC3_TOLERANCE} of {expected}"
            );
        }
    }

    #[test]
    fn a_bc3_normal_texture_gives_its_levels_x_from_alpha() {
        // Pre-Fox DXT5nm: Y in every color channel, X in alpha.
        let texture = bc3_dds([200, 200, 200, 40], 16);
        let level_png = png([90, 160, 0, 255], 8);
        let files = [level_file(&level_png, SourceFormat::Png)];
        let decoded = convert_levels(
            &texture,
            SourceFormat::Dds,
            &files,
            target(PesVersion::Pes17, TextureRole::Normal),
        );
        for (mip, (x, y)) in decoded
            .mips
            .iter()
            .take(3)
            .zip([(40, 200), (40, 200), (90, 160)])
        {
            assert_channel(mip, 3, x);
            assert_channel(mip, 1, y);
        }
    }

    #[test]
    fn a_bc3_normal_texture_on_a_fox_target_gives_its_levels_x_from_alpha() {
        // Fox DXT5nm: red 255, blue 0, Y in green, X in alpha.
        let texture = bc3_dds([255, 200, 0, 40], 16);
        let level_png = png([90, 160, 0, 255], 8);
        let files = [level_file(&level_png, SourceFormat::Png)];
        let decoded = convert_levels(
            &texture,
            SourceFormat::Dds,
            &files,
            target(PesVersion::Pes21, TextureRole::Normal),
        );
        for (mip, (x, y)) in decoded
            .mips
            .iter()
            .take(3)
            .zip([(40, 200), (40, 200), (90, 160)])
        {
            assert_channel(mip, 3, x);
            assert_channel(mip, 1, y);
        }
    }

    #[test]
    fn a_bc3_level_file_gives_its_level_x_from_alpha() {
        let texture = bc3_dds([200, 200, 200, 40], 16);
        let level_dds = bc3_dds([160, 160, 160, 90], 8);
        let files = [level_file(&level_dds, SourceFormat::Dds)];
        let decoded = convert_levels(
            &texture,
            SourceFormat::Dds,
            &files,
            target(PesVersion::Pes17, TextureRole::Normal),
        );
        assert_channel(&decoded.mips[0], 3, 40);
        assert_channel(&decoded.mips[2], 3, 90);
        assert_channel(&decoded.mips[2], 1, 160);
    }

    #[test]
    fn a_bc5_texture_with_a_level_file_stays_a_normal_map_in_the_color_role() {
        let texture = include_bytes!("../tests/fixtures/bc5.dds");
        let read = crate::decode(texture, SourceFormat::Dds).unwrap();
        assert_eq!(read.blocks.unwrap().codec, BlockCodec::Bc5, "premise");
        let level_png = png([90, 160, 0, 255], 8);
        // One drawn as a picture, X in red, and one stored as the game's own normal maps are,
        // X in alpha.
        let level_dds = bc3_dds([160, 160, 160, 90], 8);
        // PES 21 reads BC5, so it keeps the blocks of the texture without the file. PES 18, of
        // the same engine, does not: it gets the texture that this crate makes of them.
        for (version, without_file, blue) in [
            (PesVersion::Pes17, PesVersion::Pes17, 160),
            (PesVersion::Pes21, PesVersion::Pes18, 0),
        ] {
            let without_file = target(without_file, TextureRole::Color);
            let plain = crate::convert(
                &crate::decode(texture, SourceFormat::Dds).unwrap(),
                without_file,
            )
            .unwrap();
            let plain = decoded_for(&plain, version);
            for file in [
                level_file(&level_png, SourceFormat::Png),
                level_file(&level_dds, SourceFormat::Dds),
            ] {
                let format = file.format;
                let made = convert_levels(
                    texture,
                    SourceFormat::Dds,
                    &[file],
                    target(version, TextureRole::Color),
                );
                let codec = |image: &Decoded| image.blocks.as_ref().unwrap().codec;
                assert_eq!(codec(&made), codec(&plain), "{version}, {format:?}");
                assert_eq!(made.mips[0], plain.mips[0], "{version}, {format:?}");
                assert_channel(&made.mips[2], 3, 90);
                assert_channel(&made.mips[2], 1, 160);
                assert_channel(&made.mips[2], 2, blue);
            }
        }
    }

    #[test]
    fn a_bc3_colour_texture_keeps_its_channels() {
        let texture = bc3_dds([200, 200, 200, 40], 16);
        let level_png = png([90, 160, 0, 255], 8);
        let files = [level_file(&level_png, SourceFormat::Png)];
        let decoded = convert_levels(
            &texture,
            SourceFormat::Dds,
            &files,
            target(PesVersion::Pes17, TextureRole::Color),
        );
        assert_channel(&decoded.mips[0], 0, 200);
        assert_channel(&decoded.mips[0], 3, 40);
        assert_channel(&decoded.mips[2], 0, 90);
        assert_channel(&decoded.mips[2], 3, 255);
    }
}

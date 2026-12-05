//! The session conversion cache: finished container bytes keyed by source
//! hash, source format and target.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use crate::{
    CachePolicy, ConvertError, Decoded, LevelSource, SourceFormat, SourceHash, Target, dds,
    source_hash, with_levels,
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

    /// `bytes` in `format` with the levels `files` give and `alpha`'s fade
    /// ([`crate::with_levels`]), converted for `target`, cached under a key covering
    /// the texture's and every file's bytes, their levels and `alpha`. Unlike
    /// [`Converter::convert`] there is no pass-through: the texture's own blocks are
    /// dropped, and its authored levels too when `files` is not empty. A level file that
    /// cannot be decoded fails as [`ConvertError::LevelFile`], naming its place in `files`.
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

/// The cache key's hash for a texture with level files: a SHA-256 over a fixed tag,
/// the texture's bytes, then for each file its range's two ends as little-endian
/// `u32`s and its bytes' hash, then `alpha`'s length and bytes, so it never equals
/// `source_hash` of the texture alone.
fn levels_hash(bytes: &[u8], files: &[LevelFile], alpha: &[u8]) -> SourceHash {
    let mut hasher = Sha256::new();
    hasher.update(b"levels");
    hasher.update(bytes);
    for file in files {
        hasher.update(file.levels.start().to_le_bytes());
        hasher.update(file.levels.end().to_le_bytes());
        hasher.update(source_hash(file.bytes).0);
    }
    hasher.update((alpha.len() as u64).to_le_bytes());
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
/// then `convert`.
fn decode_levels_and_convert(
    bytes: &[u8],
    format: SourceFormat,
    files: &[LevelFile],
    alpha: &[u8],
    target: Target,
) -> Result<Vec<u8>, ConvertError> {
    let texture = crate::decode(bytes, format)?;
    let images = files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            crate::decode(file.bytes, file.format).map_err(|error| ConvertError::LevelFile {
                index,
                source: Box::new(error),
            })
        })
        .collect::<Result<Vec<Decoded>, _>>()?;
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

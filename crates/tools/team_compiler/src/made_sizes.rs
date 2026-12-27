//! What only a compile finds out of some pictures, their size in the game's video memory, kept
//! for the window's next checks.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use dds_convert::{SourceHash, VramSize};
use vtree::ScopePath;

/// The size in bytes of the texture a compile made of each picture a check can only count as
/// DXT5 ([`VramSize::assumed_dxt5`]), by the picture's hash. Going by the content, a picture
/// changed since is counted as DXT5 again, and one that only moved keeps its size. No size is
/// kept of a texture with level files or an alpha list, which can make it a DXT5 where the
/// picture alone gives a DXT1, and a check never counts its size as assumed.
#[derive(Debug, Default)]
pub(crate) struct MadeSizes(Mutex<HashMap<SourceHash, u64>>);

impl MadeSizes {
    /// A compile made of `picture` a texture of `bytes`.
    pub(crate) fn keep(&self, picture: SourceHash, bytes: u64) {
        self.0.lock().unwrap().insert(picture, bytes);
    }

    /// `vram`, a check's size of each file it read, with the size of the texture a compile made
    /// of a picture in place of the assumed one.
    pub(crate) fn settled(
        &self,
        mut vram: BTreeMap<ScopePath, VramSize>,
    ) -> BTreeMap<ScopePath, VramSize> {
        let made = self.0.lock().unwrap();
        for size in vram.values_mut() {
            if let Some(&bytes) = size.assumed_dxt5.and_then(|picture| made.get(&picture)) {
                *size = VramSize {
                    bytes,
                    assumed_dxt5: None,
                };
            }
        }
        vram
    }
}

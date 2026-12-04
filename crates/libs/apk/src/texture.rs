//! A pack's texture: one image (`TXDT`) of an atlas, and its decoding to RGBA.

use block_compression::CompressionVariant;
use block_compression::decode::decompress_blocks_as_rgba8;
use block_compression::encode::compress_rgba8;
use image::RgbaImage;

use crate::Error;

/// The image header's length: the pixels start right after it.
pub(crate) const HEADER_LEN: usize = 64;

/// How a texture's pixels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Four bytes a pixel: alpha, red, green, blue. Format number `0x15`.
    Argb8888,
    /// BC3 (DXT5) blocks of 4x4 pixels, 16 bytes each, every 16-bit word
    /// stored big-endian. Format number `0x1A`.
    Bc3,
}

impl PixelFormat {
    /// The format's number, the low byte of the image header's word at +20.
    pub(crate) fn code(self) -> u8 {
        match self {
            Self::Argb8888 => 0x15,
            Self::Bc3 => 0x1A,
        }
    }
}

/// The pixels of `image` in `format`'s stored layout: ARGB8888 bytes, or
/// BC3 blocks with each 16-bit word big-endian.
pub(crate) fn encode_pixels(image: &RgbaImage, format: PixelFormat) -> Vec<u8> {
    match format {
        PixelFormat::Argb8888 => image
            .as_raw()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| [a, r, g, b])
            .collect(),
        PixelFormat::Bc3 => bc3_blocks(image),
    }
}

/// `image`, whose sides are multiples of 4, as BC3 blocks.
fn bc3_blocks(image: &RgbaImage) -> Vec<u8> {
    let (width, height) = image.dimensions();
    let mut blocks = vec![0; CompressionVariant::BC3.blocks_byte_size(width, height)];
    compress_rgba8(
        CompressionVariant::BC3,
        image.as_raw(),
        &mut blocks,
        width,
        height,
        width * 4,
    );
    for word in blocks.as_chunks_mut::<2>().0 {
        word.swap(0, 1);
    }
    blocks
}

/// One texture of a pack: an atlas whose named regions are the menu's
/// sprites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// The name the textures table gives it, `tex000` and on.
    pub name: String,
    /// The image's width in pixels.
    pub width: u32,
    /// The image's height in pixels.
    pub height: u32,
    /// How the pixels are stored.
    pub format: PixelFormat,
    /// The texture record's bytes once decompressed, still undecoded: the
    /// 64-byte image header, then the pixels.
    pub data: Vec<u8>,
}

impl Texture {
    /// Reads the image header of `data`, a decompressed texture record.
    pub(crate) fn new(name: String, data: Vec<u8>) -> Result<Self, Error> {
        let Some(header) = data.get(..HEADER_LEN) else {
            return Err(Error::ShortImage {
                texture: name,
                len: data.len(),
                needed: HEADER_LEN as u64,
            });
        };
        if header[..4] != *b"TXDT" {
            return Err(Error::WrongMagic {
                what: format!("texture {name}'s image"),
                found: [header[0], header[1], header[2], header[3]],
            });
        }
        let width = u32::from(u16::from_be_bytes([header[16], header[17]]));
        let height = u32::from(u16::from_be_bytes([header[18], header[19]]));
        // The format is the low byte of the big-endian word at +20.
        let Some(format) = [PixelFormat::Argb8888, PixelFormat::Bc3]
            .into_iter()
            .find(|format| format.code() == header[23])
        else {
            return Err(Error::UnknownPixelFormat {
                texture: name,
                format: header[23],
            });
        };
        Ok(Self {
            name,
            width,
            height,
            format,
            data,
        })
    }

    /// The whole atlas decoded to RGBA, one byte a channel.
    pub fn to_rgba(&self) -> Result<RgbaImage, Error> {
        let blocks_wide = u64::from(self.width).div_ceil(4);
        let blocks_high = u64::from(self.height).div_ceil(4);
        let pixels_len = match self.format {
            PixelFormat::Argb8888 => u64::from(self.width) * u64::from(self.height) * 4,
            PixelFormat::Bc3 => blocks_wide * blocks_high * 16,
        };
        let needed = HEADER_LEN as u64 + pixels_len;
        if (self.data.len() as u64) < needed {
            return Err(Error::ShortImage {
                texture: self.name.clone(),
                len: self.data.len(),
                needed,
            });
        }
        let pixels = &self.data[HEADER_LEN..needed as usize];
        let image = match self.format {
            PixelFormat::Argb8888 => {
                let rgba = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|&[a, r, g, b]| [r, g, b, a])
                    .collect();
                RgbaImage::from_raw(self.width, self.height, rgba)
            }
            PixelFormat::Bc3 => {
                let mut blocks = pixels.to_vec();
                for word in blocks.as_chunks_mut::<2>().0 {
                    word.swap(0, 1);
                }
                // The decoder writes whole blocks: decode at the block-rounded
                // size, then crop.
                let padded_width = blocks_wide as u32 * 4;
                let padded_height = blocks_high as u32 * 4;
                let mut rgba = vec![0u8; pixels_len as usize * 4];
                decompress_blocks_as_rgba8(
                    CompressionVariant::BC3,
                    padded_width,
                    padded_height,
                    &blocks,
                    &mut rgba,
                );
                RgbaImage::from_raw(padded_width, padded_height, rgba).map(|padded| {
                    image::imageops::crop_imm(&padded, 0, 0, self.width, self.height).to_image()
                })
            }
        };
        Ok(image.expect("the buffer holds exactly width x height pixels"))
    }
}

//! Konami's menu packs (`.bin` files in `common/menu/`, internally `afp_*.apk`):
//! each holds a menu screen's textures, atlases of named sprites. The reader
//! returns a pack's textures and its named regions, the sprites' rectangles.
//!
//! A file is WESYS-wrapped zlib ([`wezlib`]) or the bare payload. The payload
//! starts with a little-endian container header: `1`, `8`, the chunk area's
//! offset and size, and the offset of the pack's name. The chunk area holds one
//! big-endian `TXP2` chunk, and every offset inside the chunk is relative to
//! the area's start. The chunk's header ends in a feature mask whose set bits
//! say which section fields follow, in ascending bit order. The reader reads
//! three sections: the textures table, the regions table and the regions'
//! name map.
//!
//! A texture or a region's pixels can be replaced and the pack written back
//! ([`Apk::write`]), every other section carried across as bytes.

mod lzss;
mod texture;

use image::RgbaImage;

pub use texture::{PixelFormat, Texture};

/// The container header: five little-endian `u32`s.
const CONTAINER_LEN: usize = 20;
/// The chunk's fixed header before the feature table: magic, 8 bytes of
/// flags, the chunk's length, the header's length and the feature mask.
const CHUNK_HEADER_LEN: usize = 24;

/// Feature bits whose field is a count and an offset (8 bytes).
const COUNTED_SECTIONS: u32 = 0x1 | 0x8 | 0x40 | 0x100 | 0x800 | 0x2000;
/// Feature bits whose field is an offset alone (4 bytes).
const OFFSET_SECTIONS: u32 =
    0x2 | 0x10 | 0x80 | 0x200 | 0x400 | 0x1000 | 0x4000 | 0x8000 | 0x10000 | 0x20000;
/// The feature bit that says the texture records are LZSS-compressed. It has
/// no field.
const LZSS_FLAG: u32 = 0x4;
const TEXTURES: u32 = 0x1;
const REGIONS: u32 = 0x8;
const REGION_NAMES: u32 = 0x10;

/// `read` could not read the bytes as a menu pack.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file's WESYS wrapper is bad.
    #[error("WESYS wrapper: {0}")]
    Wrapper(#[from] wezlib::Error),
    /// The payload is shorter than the container header.
    #[error("the pack is {0} bytes, shorter than its 20-byte header")]
    ShorterThanHeader(usize),
    /// The container's chunk area reaches past the payload's end.
    #[error("the chunk area at {offset} of {size} bytes runs past the pack's {len} bytes")]
    ChunkAreaPastEnd {
        /// The chunk area's offset.
        offset: u32,
        /// The chunk area's size.
        size: u32,
        /// The payload's length.
        len: usize,
    },
    /// A field, table, record or name runs past the chunk area's end.
    #[error("{what} runs past the chunk area's end ({len} bytes)")]
    PastChunkArea {
        /// What was being read: the section, or the texture's or region's name.
        what: String,
        /// The chunk area's length.
        len: usize,
    },
    /// A chunk, name map or image does not start with its magic bytes.
    #[error("{what} starts with {found:?}, not its magic")]
    WrongMagic {
        /// What was being read.
        what: String,
        /// The four bytes found.
        found: [u8; 4],
    },
    /// The feature mask sets bits the reader does not know, so the layout
    /// of the feature table past them is unknown.
    #[error("the feature mask sets unknown bits {0:#x}")]
    UnknownFeatures(u32),
    /// The feature mask leaves out the bit that marks the texture records
    /// LZSS-compressed; every pack the games ship sets it, so a mask without
    /// it is a record layout the reader does not know.
    #[error("the feature mask leaves out bit 0x4, the textures' LZSS-compressed flag")]
    TexturesNotCompressed,
    /// A texture's pixel format is neither ARGB8888 nor BC3.
    #[error("texture {texture} has the unknown pixel format {format:#04x}")]
    UnknownPixelFormat {
        /// The texture's name.
        texture: String,
        /// The format number.
        format: u8,
    },
    /// A texture's LZSS stream ends before its decompressed length.
    #[error("texture {texture}'s stream ends after {produced} of its {expected} bytes")]
    LzssEnded {
        /// The texture's name.
        texture: String,
        /// The bytes the stream decoded to.
        produced: usize,
        /// The decompressed length its record states.
        expected: u32,
    },
    /// A texture's image is shorter than its header and pixels need.
    #[error("texture {texture}'s image is {len} bytes; its size needs {needed}")]
    ShortImage {
        /// The texture's name.
        texture: String,
        /// The image's length.
        len: usize,
        /// The bytes its header and pixels need.
        needed: u64,
    },
    /// A name holds a byte outside ASCII.
    #[error("{what} is not ASCII")]
    NameNotAscii {
        /// Whose name it is.
        what: String,
    },
    /// The regions' name map names a region past the last one.
    #[error("the regions' name map names region {index}; the pack has {regions}")]
    RegionNameIndex {
        /// The region index the entry names.
        index: u32,
        /// The pack's region count.
        regions: usize,
    },
    /// The regions' name map names one region twice.
    #[error("the regions' name map names region {0} twice")]
    RegionNamedTwice(u32),
    /// A region has no entry in the regions' name map.
    #[error("region {0} has no name in the regions' name map")]
    RegionWithoutName(usize),
    /// A texture index named a texture past the last.
    #[error("no texture {index}: the pack has {textures}, counted from 0")]
    TextureIndex {
        /// The index asked for.
        index: usize,
        /// The pack's texture count.
        textures: usize,
    },
    /// `replace_texture`'s image is not the texture's size.
    #[error(
        "the image for texture {texture} is {}x{} pixels, not the texture's {}x{}",
        actual.0, actual.1, expected.0, expected.1
    )]
    ImageSize {
        /// The texture's name.
        texture: String,
        /// The texture's width and height.
        expected: (u32, u32),
        /// The image's width and height.
        actual: (u32, u32),
    },
    /// A texture whose sides are not multiples of 4 is stored as BC3, or
    /// `replace_texture` was asked to store it so: Direct3D loads no such
    /// texture.
    #[error("texture {texture} is {}x{} pixels; BC3 needs multiples of 4", size.0, size.1)]
    SizeNotInBlocks {
        /// The texture's name.
        texture: String,
        /// The texture's width and height.
        size: (u32, u32),
    },
    /// `replace_region` named a region the pack does not have.
    #[error("the pack has no region named {name}")]
    UnknownRegion {
        /// The name asked for.
        name: String,
    },
    /// `replace_region`'s region does not fit inside its texture.
    #[error("region {region} does not fit inside texture {texture}'s {}x{}", size.0, size.1)]
    RegionOutsideTexture {
        /// The region's name.
        region: String,
        /// The texture's name.
        texture: String,
        /// The texture's width and height.
        size: (u32, u32),
    },
    /// `replace_region`'s image is not the region's size.
    #[error(
        "the image for region {region} is {}x{} pixels, not the region's {}x{}",
        actual.0, actual.1, expected.0, expected.1
    )]
    RegionImageSize {
        /// The region's name.
        region: String,
        /// The region's width and height.
        expected: (u32, u32),
        /// The image's width and height.
        actual: (u32, u32),
    },
}

/// A menu pack's textures and their named regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apk {
    textures: Vec<Texture>,
    regions: Vec<Region>,
    /// The payload's bytes before the first texture record: the container
    /// header, the pack's name unless it sits after the chunk area
    /// (`name_in_tail`), and the chunk's sections. `write` patches the sizes
    /// and offsets in it that describe the records, and the name's offset
    /// when the name sits after the chunk area.
    head: Vec<u8>,
    /// The payload's bytes after the chunk area.
    tail: Vec<u8>,
    /// Each texture's stored LZSS stream as read, parallel to `textures`;
    /// `replace_texture` and `replace_region` replace the one they change.
    streams: Vec<Vec<u8>>,
    /// The textures table's offset in the payload, where `write` patches
    /// the record lengths and offsets.
    table_at: usize,
    /// The pack name's offset into `tail`, when the name sits after the
    /// chunk area; `write` moves it with the area's end.
    name_in_tail: Option<usize>,
    /// The wrapper's first three bytes, when the file read was wrapped.
    wrapper: Option<[u8; 3]>,
}

impl Apk {
    /// The pack's textures, in file order.
    pub fn textures(&self) -> &[Texture] {
        &self.textures
    }

    /// The texture a region's `texture` index names, `None` past the last.
    pub fn texture(&self, index: usize) -> Option<&Texture> {
        self.textures.get(index)
    }

    /// The pack's regions, in the regions table's order.
    pub fn regions(&self) -> &[Region] {
        &self.regions
    }

    /// The region named `name`, `None` when the pack has none.
    pub fn region(&self, name: &str) -> Option<&Region> {
        self.regions.iter().find(|region| region.name == name)
    }

    /// Replaces texture `index`'s image with `image` stored as `format`,
    /// for [`Apk::write`] to pack. The image must be the texture's size.
    pub fn replace_texture(
        &mut self,
        index: usize,
        image: &RgbaImage,
        format: PixelFormat,
    ) -> Result<(), Error> {
        let Some(texture) = self.textures.get(index) else {
            return Err(Error::TextureIndex {
                index,
                textures: self.textures.len(),
            });
        };
        let expected = (texture.width, texture.height);
        let actual = image.dimensions();
        if actual != expected {
            return Err(Error::ImageSize {
                texture: texture.name.clone(),
                expected,
                actual,
            });
        }
        texture.check_blocks(format)?;
        // The image's header keeps its bytes but for the format.
        let mut data = texture.data[..texture::HEADER_LEN].to_vec();
        data[23] = format.code();
        data.extend_from_slice(&texture::encode_pixels(image, format));
        let texture = &mut self.textures[index];
        texture.format = format;
        texture.data = data;
        self.store_texture(index);
        Ok(())
    }

    /// Replaces the pixels of the region named `name` with `image`, for
    /// [`Apk::write`] to pack. The image must be the region's size; the
    /// texture keeps its format.
    pub fn replace_region(&mut self, name: &str, image: &RgbaImage) -> Result<(), Error> {
        let Some(region) = self.region(name).cloned() else {
            return Err(Error::UnknownRegion {
                name: name.to_owned(),
            });
        };
        let textures = self.textures.len();
        let Some(texture) = self.textures.get_mut(region.texture) else {
            return Err(Error::TextureIndex {
                index: region.texture,
                textures,
            });
        };
        texture.replace_region(&region, image)?;
        self.store_texture(region.texture);
        Ok(())
    }

    /// Makes `textures[index]` the record `write` packs: the header's
    /// decompressed length set to the data's length, and its LZSS stream.
    fn store_texture(&mut self, index: usize) {
        let texture = &mut self.textures[index];
        let len =
            u32::try_from(texture.data.len()).expect("a texture's decompressed length fits u32");
        texture.data[12..16].copy_from_slice(&len.to_be_bytes());
        self.streams[index] = lzss::encode(&texture.data);
    }

    /// The pack's bytes, `wrapper` saying which form to wrap the payload
    /// in. A stock pack written with nothing changed is the payload it was
    /// read from, byte for byte. The 4cc patch's packs come out with a true
    /// chunk length and their records on 4-byte boundaries.
    pub fn write(&self, wrapper: Wrapper) -> Vec<u8> {
        let payload = self.payload();
        match (wrapper, self.wrapper) {
            (Wrapper::AsRead, Some(prefix)) => {
                let mut wrapped = wezlib::compress(&payload);
                // The file's own three bytes, not the compressor's.
                wrapped[..3].copy_from_slice(&prefix);
                wrapped
            }
            _ => payload,
        }
    }

    /// The payload `write` wraps: `head` with the record-describing fields
    /// patched (and the name's offset, for a name after the chunk area), then
    /// the records on 4-byte boundaries, then `tail`.
    fn payload(&self) -> Vec<u8> {
        let chunk_at = le_u32(&self.head, 8) as usize;
        // The first record's offset in the chunk area: `head` ends where
        // the records begin.
        let first = self.head.len() - chunk_at;
        // Lay the records out from `first`, each on a 4-byte boundary.
        let mut at = first;
        let mut offsets = Vec::with_capacity(self.textures.len());
        let mut area = Vec::new();
        for (texture, stream) in self.textures.iter().zip(&self.streams) {
            let pad = at.next_multiple_of(4) - at;
            area.extend(std::iter::repeat_n(0, pad));
            at += pad;
            offsets.push(at);
            area.extend_from_slice(
                &u32::try_from(texture.data.len())
                    .expect("a texture's decompressed length fits u32")
                    .to_be_bytes(),
            );
            area.extend_from_slice(
                &u32::try_from(stream.len())
                    .expect("a texture's stored length fits u32")
                    .to_be_bytes(),
            );
            area.extend_from_slice(stream);
            at += 8 + stream.len();
        }
        let chunk_size = at.next_multiple_of(4);
        area.extend(std::iter::repeat_n(0, chunk_size - at));
        let chunk_size =
            u32::try_from(chunk_size).expect("a pack's chunk fits the container's u32 size");

        let mut out = self.head.clone();
        out[12..16].copy_from_slice(&chunk_size.to_le_bytes());
        if let Some(index) = self.name_in_tail {
            let name_at = chunk_at as u64 + u64::from(chunk_size) + index as u64;
            out[16..20].copy_from_slice(
                &u32::try_from(name_at)
                    .expect("the name's offset fits u32")
                    .to_le_bytes(),
            );
        }
        // The TXP2 chunk's length field at its +12.
        out[chunk_at + 12..chunk_at + 16].copy_from_slice(&chunk_size.to_be_bytes());
        for (index, offset) in offsets.iter().enumerate() {
            let entry = self.table_at + 12 * index;
            let record_len = 8 + self.streams[index].len();
            out[entry + 4..entry + 8].copy_from_slice(
                &u32::try_from(record_len)
                    .expect("a texture record's length fits u32")
                    .to_be_bytes(),
            );
            out[entry + 8..entry + 12].copy_from_slice(
                &u32::try_from(*offset)
                    .expect("a texture record's offset fits u32")
                    .to_be_bytes(),
            );
        }
        out.extend_from_slice(&area);
        out.extend_from_slice(&self.tail);
        out
    }
}

/// Which wrapper [`Apk::write`] puts around the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrapper {
    /// The form the pack was read in: wrapped when it was, bare otherwise.
    AsRead,
    /// No wrapper: the bare payload.
    None,
}

/// A named rectangle of one texture: a menu sprite, such as the Game Plan
/// screen's pitch (`gmPlanGameField`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// The name the regions' name map gives it.
    pub name: String,
    /// The index of its texture in [`Apk::textures`].
    pub texture: usize,
    /// The left edge, in pixels.
    pub x0: u32,
    /// The top edge, in pixels.
    pub y0: u32,
    /// The right edge, exclusive.
    pub x1: u32,
    /// The bottom edge, exclusive.
    pub y1: u32,
}

/// Reads `bytes` as a menu pack, WESYS-wrapped or the bare payload.
pub fn read(bytes: &[u8]) -> Result<Apk, Error> {
    let payload = wezlib::decompress_if_wrapped(bytes)?;
    let (chunk_at, area) = chunk_area(&payload)?;
    let what = "the TXP2 chunk";
    let magic = slice(area, 0, 4, what)?;
    if magic != b"TXP2" {
        return Err(Error::WrongMagic {
            what: what.to_owned(),
            found: [magic[0], magic[1], magic[2], magic[3]],
        });
    }
    let mask = be_u32(area, 20, what)?;
    let unknown = mask & !(COUNTED_SECTIONS | OFFSET_SECTIONS | LZSS_FLAG);
    if unknown != 0 {
        return Err(Error::UnknownFeatures(unknown));
    }
    if mask & LZSS_FLAG == 0 {
        return Err(Error::TexturesNotCompressed);
    }
    let sections = sections(area, mask)?;
    let records = textures(area, sections.textures)?;
    // The records are the chunk's last section: `head` holds everything
    // before the first, `tail` everything after the chunk area.
    let records_at = records
        .iter()
        .map(|record| record.offset)
        .min()
        .map_or(chunk_at + area.len(), |first| chunk_at + first as usize);
    let chunk_end = chunk_at + area.len();
    let name_at = u32::from_le_bytes([payload[16], payload[17], payload[18], payload[19]]);
    let mut textures = Vec::with_capacity(records.len());
    let mut streams = Vec::with_capacity(records.len());
    for record in records {
        textures.push(record.texture);
        streams.push(record.stream);
    }
    Ok(Apk {
        textures,
        regions: regions(area, sections.regions, sections.region_names)?,
        head: payload[..records_at].to_vec(),
        tail: payload[chunk_end..].to_vec(),
        streams,
        table_at: chunk_at + sections.textures.1 as usize,
        name_in_tail: (name_at as usize >= chunk_end).then(|| name_at as usize - chunk_end),
        wrapper: wezlib::is_wrapped(bytes).then_some([bytes[0], bytes[1], bytes[2]]),
    })
}

/// The payload's chunk area and its offset in the payload, which every
/// offset in the chunk is relative to.
fn chunk_area(payload: &[u8]) -> Result<(usize, &[u8]), Error> {
    let header = payload
        .get(..CONTAINER_LEN)
        .ok_or(Error::ShorterThanHeader(payload.len()))?;
    let offset = u32::from_le_bytes([header[8], header[9], header[10], header[11]]);
    let size = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
    let end = u64::from(offset) + u64::from(size);
    if end > payload.len() as u64 {
        return Err(Error::ChunkAreaPastEnd {
            offset,
            size,
            len: payload.len(),
        });
    }
    Ok((offset as usize, &payload[offset as usize..end as usize]))
}

/// The feature table's fields the reader uses. A table the mask leaves out
/// has no entries.
#[derive(Default)]
struct Sections {
    /// The textures table's entry count and offset.
    textures: (u32, u32),
    /// The regions table's entry count and offset.
    regions: (u32, u32),
    /// The regions' name map's offset.
    region_names: Option<u32>,
}

/// Walks the feature table, one field for each bit `mask` sets, in ascending
/// bit order.
fn sections(area: &[u8], mask: u32) -> Result<Sections, Error> {
    let what = "the feature table";
    let mut sections = Sections::default();
    let mut at = CHUNK_HEADER_LEN as u64;
    for bit in set_bits(mask) {
        match bit {
            TEXTURES => sections.textures = (be_u32(area, at, what)?, be_u32(area, at + 4, what)?),
            REGIONS => sections.regions = (be_u32(area, at, what)?, be_u32(area, at + 4, what)?),
            REGION_NAMES => sections.region_names = Some(be_u32(area, at, what)?),
            _ => {}
        }
        at += field_len(bit);
    }
    Ok(sections)
}

/// The bits `mask` sets, lowest first.
fn set_bits(mask: u32) -> impl Iterator<Item = u32> {
    (0..32)
        .map(|shift| 1 << shift)
        .filter(move |bit| mask & bit != 0)
}

/// The length of a feature bit's field in the feature table.
fn field_len(bit: u32) -> u64 {
    if COUNTED_SECTIONS & bit != 0 {
        8
    } else if OFFSET_SECTIONS & bit != 0 {
        4
    } else {
        0
    }
}

/// A texture record as read: the image, where the record sits and the
/// stored stream `write` reuses while the texture is unchanged.
struct ReadTexture {
    texture: Texture,
    /// The record's offset in the chunk area.
    offset: u32,
    /// The stored LZSS stream.
    stream: Vec<u8>,
}

/// The textures table's 12-byte entries (name offset, record length, record
/// offset), each record read and LZSS-decompressed. A record is the
/// decompressed length, the stored length, then the stored bytes.
fn textures(area: &[u8], (count, offset): (u32, u32)) -> Result<Vec<ReadTexture>, Error> {
    let table_at = u64::from(offset);
    slice(area, table_at, 12 * u64::from(count), "the textures table")?;
    let mut textures = Vec::with_capacity(count as usize);
    for index in 0..u64::from(count) {
        let entry_at = table_at + 12 * index;
        let name_at = be_u32(area, entry_at, "the textures table")?;
        let name = name(area, name_at, &format!("texture {index}'s name"))?;
        // The entry's record length is not read: the record states its own
        // stored length.
        let record_at = u64::from(be_u32(area, entry_at + 8, "the textures table")?);
        let what = format!("texture {name}'s record");
        let unpacked = be_u32(area, record_at, &what)?;
        let stored = be_u32(area, record_at + 4, &what)?;
        let stream = slice(area, record_at + 8, u64::from(stored), &what)?;
        let data = lzss::decode(stream, unpacked as usize);
        if data.len() < unpacked as usize {
            return Err(Error::LzssEnded {
                texture: name,
                produced: data.len(),
                expected: unpacked,
            });
        }
        textures.push(ReadTexture {
            texture: Texture::new(name, data)?,
            offset: record_at as u32,
            stream: stream.to_vec(),
        });
    }
    Ok(textures)
}

/// The regions table's 10-byte entries (texture index, then the left, top,
/// right and bottom edges, each a `u16`), named through the regions' name map.
fn regions(
    area: &[u8],
    (count, offset): (u32, u32),
    names_at: Option<u32>,
) -> Result<Vec<Region>, Error> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let what = "the regions table";
    let table_at = u64::from(offset);
    slice(area, table_at, 10 * u64::from(count), what)?;
    let names_at = names_at.ok_or(Error::RegionWithoutName(0))?;
    let names = region_names(area, names_at, count as usize)?;
    let mut regions = Vec::with_capacity(names.len());
    for (name, entry_at) in names.into_iter().zip((table_at..).step_by(10)) {
        let texture = be_u16(area, entry_at, what)?;
        let left = be_u16(area, entry_at + 2, what)?;
        let top = be_u16(area, entry_at + 4, what)?;
        let right = be_u16(area, entry_at + 6, what)?;
        let bottom = be_u16(area, entry_at + 8, what)?;
        // The edges are stored doubled: left and top as 2x + 1, right and
        // bottom as 2x - 1. Halving the left and top rounds their one away
        // without the underflow `(left - 1) / 2` would hit on a zero; halving
        // the right and bottom rounds it up.
        regions.push(Region {
            name,
            texture: usize::from(texture),
            x0: u32::from(left) / 2,
            y0: u32::from(top) / 2,
            x1: u32::from(right).div_ceil(2),
            y1: u32::from(bottom).div_ceil(2),
        });
    }
    Ok(regions)
}

/// The regions' names, in region order, from the name map at `at`: a
/// 28-byte header (magic, three constants, the entry count at +16, one more
/// field, the entries' offset at +24), then 12-byte entries (the name's hash,
/// the region's index, the name's offset).
fn region_names(area: &[u8], at: u32, regions: usize) -> Result<Vec<String>, Error> {
    let what = "the regions' name map";
    let at = u64::from(at);
    let magic = slice(area, at, 4, what)?;
    if magic != b"NAMP" {
        return Err(Error::WrongMagic {
            what: what.to_owned(),
            found: [magic[0], magic[1], magic[2], magic[3]],
        });
    }
    let count = be_u32(area, at + 16, what)?;
    let entries_at = u64::from(be_u32(area, at + 24, what)?);
    slice(area, entries_at, 12 * u64::from(count), what)?;
    let mut names = vec![None; regions];
    for entry in 0..u64::from(count) {
        let entry_at = entries_at + 12 * entry;
        // The entries are sorted by the hash, so the region an entry names is
        // its index field, never its position.
        let index = be_u32(area, entry_at + 4, what)?;
        let name_at = be_u32(area, entry_at + 8, what)?;
        let slot = names
            .get_mut(index as usize)
            .ok_or(Error::RegionNameIndex { index, regions })?;
        if slot.is_some() {
            return Err(Error::RegionNamedTwice(index));
        }
        *slot = Some(name(area, name_at, &format!("region {index}'s name"))?);
    }
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| name.ok_or(Error::RegionWithoutName(index)))
        .collect()
}

/// The NUL-terminated ASCII name at `at`; `what` names it in the error.
fn name(area: &[u8], at: u32, what: &str) -> Result<String, Error> {
    let past_end = || Error::PastChunkArea {
        what: what.to_owned(),
        len: area.len(),
    };
    let rest = area.get(at as usize..).ok_or_else(past_end)?;
    let len = rest
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(past_end)?;
    let bytes = &rest[..len];
    if !bytes.is_ascii() {
        return Err(Error::NameNotAscii {
            what: what.to_owned(),
        });
    }
    Ok(bytes.iter().map(|&byte| char::from(byte)).collect())
}

/// The `len` bytes of the chunk area at `at`; `what` names them in the error.
/// The arithmetic is in `u64`, so a count read from the file cannot wrap it.
fn slice<'a>(area: &'a [u8], at: u64, len: u64, what: &str) -> Result<&'a [u8], Error> {
    let end = at + len;
    if end > area.len() as u64 {
        return Err(Error::PastChunkArea {
            what: what.to_owned(),
            len: area.len(),
        });
    }
    Ok(&area[at as usize..end as usize])
}

fn be_u32(area: &[u8], at: u64, what: &str) -> Result<u32, Error> {
    let bytes = slice(area, at, 4, what)?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn be_u16(area: &[u8], at: u64, what: &str) -> Result<u16, Error> {
    let bytes = slice(area, at, 2, what)?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// The little-endian `u32` at `at` of the container header `head` starts
/// with; `head` always holds the whole 20-byte header.
fn le_u32(head: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(head[at..at + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    const PES21: &[u8] = include_bytes!("../tests/fixtures/pes21_gamePlan.bin");
    const PES21_PITCH: &[u8] = include_bytes!("../tests/fixtures/pes21_gmPlanGameField.png");
    const PES21_MARK_CIRCLE: &[u8] = include_bytes!("../tests/fixtures/pes21_gmPlanMarkCircle.png");
    const PES14: &[u8] = include_bytes!("../tests/fixtures/pes14_pitchFigureGamePlan.bin");
    const PES14_PITCH: &[u8] = include_bytes!("../tests/fixtures/pes14_pitchTexBaseGamePlan.png");

    /// Where the chunk area starts in each fixture's payload.
    const PES21_AREA: usize = 0x30;
    const PES14_AREA: usize = 0x14;
    /// Offsets inside PES 2021's chunk area: the regions' name map's
    /// entries, and the textures' records.
    const PES21_REGION_NAME_ENTRIES: usize = 446_752;
    const PES21_TEX000_RECORD: usize = 0x75494;
    const PES21_TEX001_RECORD: usize = 0xbb664;
    /// The texture's record inside PES 2014's chunk area.
    const PES14_TEX000_RECORD: usize = 0x10ac;

    fn payload(pack: &[u8]) -> Vec<u8> {
        wezlib::decompress(pack).unwrap()
    }

    fn be_word(bytes: &[u8], at: usize) -> u32 {
        u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    /// `payload` with the big-endian word at `at` replaced by `value`, after
    /// asserting it held `before`.
    fn patched(mut payload: Vec<u8>, at: usize, before: u32, value: u32) -> Vec<u8> {
        assert_eq!(be_word(&payload, at), before, "the word at {at:#x}");
        payload[at..at + 4].copy_from_slice(&value.to_be_bytes());
        payload
    }

    fn rect(region: &Region) -> (usize, u32, u32, u32, u32) {
        (region.texture, region.x0, region.y0, region.x1, region.y1)
    }

    /// The region `name`, cropped from its decoded texture, against the PNG.
    /// Each channel may differ by at most 1: BC3 decoders round the colours
    /// between a block's two endpoints differently, and the PNG came from a
    /// different decoder than `block_compression`.
    fn assert_region_matches_png(pack: &[u8], name: &str, png: &[u8]) {
        let apk = read(pack).unwrap();
        let region = apk.region(name).unwrap();
        let atlas = apk.texture(region.texture).unwrap().to_rgba().unwrap();
        let (width, height) = (region.x1 - region.x0, region.y1 - region.y0);
        let cropped = image::imageops::crop_imm(&atlas, region.x0, region.y0, width, height);
        let cropped = cropped.to_image();
        let expected = image::load_from_memory(png).unwrap().to_rgba8();
        assert_eq!(cropped.dimensions(), expected.dimensions(), "{name}");
        let first_difference =
            cropped
                .enumerate_pixels()
                .zip(expected.pixels())
                .find(|((_, _, decoded), png)| {
                    (0..4).any(|channel| decoded[channel].abs_diff(png[channel]) > 1)
                });
        if let Some(((x, y, decoded), png)) = first_difference {
            let largest = (0..4).map(|c| decoded[c].abs_diff(png[c])).max().unwrap();
            panic!("{name} ({x}, {y}): decoded {decoded:?}, PNG {png:?}, off by up to {largest}");
        }
    }

    #[test]
    fn pes21_pack_has_its_textures_and_regions() {
        let apk = read(PES21).unwrap();
        let textures: Vec<_> = apk
            .textures()
            .iter()
            .map(|texture| {
                (
                    texture.name.as_str(),
                    texture.width,
                    texture.height,
                    texture.format,
                )
            })
            .collect();
        assert_eq!(
            textures,
            [
                ("tex000", 1024, 880, PixelFormat::Bc3),
                ("tex001", 255, 126, PixelFormat::Argb8888)
            ]
        );
        assert_eq!(apk.regions().len(), 60);
        assert_eq!(apk.regions()[0].name, "gmPlanGameField-ts");
        assert_eq!(apk.regions()[1].name, "gmPlanGameField");
        for (name, expected) in [
            ("gmPlanGameField", (0, 480, 0, 960, 573)),
            ("gmPlanGameField-ts", (0, 0, 0, 480, 573)),
            ("gmPlanTeamSpirit", (0, 0, 576, 303, 879)),
        ] {
            assert_eq!(rect(apk.region(name).unwrap()), expected, "{name}");
        }
    }

    #[test]
    fn pes14_pack_has_its_texture_and_region() {
        let apk = read(PES14).unwrap();
        let [texture] = apk.textures() else {
            panic!("{} textures", apk.textures().len());
        };
        assert_eq!(
            (
                texture.name.as_str(),
                texture.width,
                texture.height,
                texture.format
            ),
            ("tex000", 512, 512, PixelFormat::Bc3)
        );
        let [region] = apk.regions() else {
            panic!("{} regions", apk.regions().len());
        };
        assert_eq!(region.name, "pitchTexBaseGamePlan");
        assert_eq!(rect(region), (0, 0, 0, 326, 418));
    }

    #[test]
    fn each_pitch_decodes_to_its_png() {
        assert_region_matches_png(PES21, "gmPlanGameField", PES21_PITCH);
        assert_region_matches_png(PES14, "pitchTexBaseGamePlan", PES14_PITCH);
    }

    #[test]
    fn a_region_with_transparency_decodes_to_its_png() {
        assert_region_matches_png(PES21, "gmPlanMarkCircle", PES21_MARK_CIRCLE);
    }

    #[test]
    fn argb8888_pixels_read_alpha_red_green_blue() {
        // A 1x1 image whose one pixel is stored alpha, red, green, blue.
        let mut data = vec![0u8; 68];
        data[..4].copy_from_slice(b"TXDT");
        data[16..18].copy_from_slice(&1u16.to_be_bytes());
        data[18..20].copy_from_slice(&1u16.to_be_bytes());
        data[23] = 0x15;
        data[64..68].copy_from_slice(&[0x80, 0x11, 0x22, 0x33]);
        let texture = Texture::new("tex".to_owned(), data).unwrap();
        assert_eq!(
            texture.to_rgba().unwrap().into_raw(),
            [0x11, 0x22, 0x33, 0x80]
        );
    }

    #[test]
    fn the_unwrapped_payload_reads_as_the_wrapped_file() {
        let unwrapped = payload(PES21);
        assert!(!wezlib::is_wrapped(&unwrapped));
        let wrapped = read(PES21).unwrap();
        let bare = read(&unwrapped).unwrap();
        assert_eq!(wrapped.textures(), bare.textures());
        assert_eq!(wrapped.regions(), bare.regions());
    }

    #[test]
    fn an_unknown_region_name_is_none() {
        assert!(read(PES21).unwrap().region("gmPlanPitch").is_none());
    }

    #[test]
    fn an_unknown_feature_bit_is_refused() {
        let pack = patched(payload(PES21), PES21_AREA + 20, 0x37fdf, 0x37fdf | 0x20);
        assert!(matches!(read(&pack), Err(Error::UnknownFeatures(0x20))));
    }

    #[test]
    fn a_mask_without_the_lzss_bit_is_refused() {
        let pack = patched(payload(PES21), PES21_AREA + 20, 0x37fdf, 0x37fdf & !0x4);
        let Err(error) = read(&pack) else {
            panic!("a mask without 0x4 was accepted");
        };
        assert!(matches!(&error, Error::TexturesNotCompressed), "{error}");
        assert!(error.to_string().contains("0x4"), "{error}");
    }

    #[test]
    fn an_unknown_pixel_format_is_refused() {
        // The format byte is the image's byte 23, a literal at the same
        // place in its LZSS stream, which starts 8 bytes into the record.
        let at = PES14_AREA + PES14_TEX000_RECORD + 8 + 23;
        let mut pack = payload(PES14);
        assert_eq!(pack[at], 0x1A);
        pack[at] = 0x16;
        assert!(matches!(
            read(&pack),
            Err(Error::UnknownPixelFormat { texture, format: 0x16 }) if texture == "tex000"
        ));
    }

    #[test]
    fn a_stream_that_ends_early_is_refused() {
        // tex000's stored length cut to 1,000 bytes: its stream ends long
        // before the 0xdc040 bytes the record states.
        let at = PES21_AREA + PES21_TEX000_RECORD + 4;
        let pack = patched(payload(PES21), at, 0x461c6, 1000);
        assert!(matches!(
            read(&pack),
            Err(Error::LzssEnded { texture, expected: 0xdc040, .. }) if texture == "tex000"
        ));
    }

    #[test]
    fn a_truncated_payload_is_an_error_at_sampled_lengths() {
        // Cuts before the last record's end sampled every 997 bytes plus the
        // last, each read twice: as cut, and with the container's chunk size
        // shrunk to match, so the reader gets past the container and meets
        // the cut inside the area.
        let whole = payload(PES21);
        let last_record_end = PES21_AREA + PES21_TEX001_RECORD + 8 + 0x50fd;
        for cut in (0..last_record_end)
            .step_by(997)
            .chain([last_record_end - 1])
        {
            let mut pack = whole[..cut].to_vec();
            assert!(read(&pack).is_err(), "cut at {cut}");
            if cut > PES21_AREA {
                let size = (cut - PES21_AREA) as u32;
                pack[12..16].copy_from_slice(&size.to_le_bytes());
                assert!(read(&pack).is_err(), "cut at {cut}, chunk size matching");
            }
        }
        // Cut right after the last record, only padding is gone: the pack reads whole.
        let mut pack = whole[..last_record_end].to_vec();
        let size = (last_record_end - PES21_AREA) as u32;
        assert!(size < le_u32(&whole, 12), "premise: padding is cut");
        pack[12..16].copy_from_slice(&size.to_le_bytes());
        assert_eq!(
            read(&pack).unwrap().textures(),
            read(&whole).unwrap().textures()
        );
    }

    #[test]
    fn a_section_the_mask_leaves_out_has_no_field() {
        // Without the textures' name map (bit 0x2), the later fields move up over its offset.
        let whole = payload(PES14);
        let table = PES14_AREA + CHUNK_HEADER_LEN;
        let records = PES14_AREA + be_word(&whole, table + 4) as usize;
        let mut pack = patched(whole.clone(), PES14_AREA + 20, 0x37fdf, 0x37fdf & !0x2);
        pack.copy_within(table + 12..records, table + 8);
        let (stock, back) = (read(&whole).unwrap(), read(&pack).unwrap());
        assert_eq!(back.textures(), stock.textures());
        assert_eq!(back.regions(), stock.regions());
    }

    #[test]
    fn a_count_past_the_chunk_area_is_refused_by_its_table() {
        let whole = payload(PES14);
        let field = |at: usize| PES14_AREA + CHUNK_HEADER_LEN + at;
        let area_len = le_u32(&whole, 12);
        let names = PES14_AREA + be_word(&whole, field(20)) as usize;
        for (count_at, table_at, entry_len, table) in [
            (field(0), field(4), 12, "the textures table"),
            (field(12), field(16), 10, "the regions table"),
            (names + 16, names + 24, 12, "the regions' name map"),
        ] {
            // The first count whose entries no longer fit in the area.
            let count = (area_len - be_word(&whole, table_at)) / entry_len + 1;
            let pack = patched(whole.clone(), count_at, 1, count);
            let error = read(&pack).unwrap_err();
            assert!(
                matches!(&error, Error::PastChunkArea { what, .. } if what == table),
                "{table}: {error}"
            );
        }
    }

    // The 4cc patch's packs have both: a `TXP2` length that is not the chunk's,
    // and a stream one byte shorter than its stored length.
    #[test]
    fn a_stale_chunk_length_and_a_short_stream_read_as_the_stock_pack() {
        let stock = read(PES21).unwrap();
        let bare = payload(PES21);
        let stale = patched(bare.clone(), PES21_AREA + 12, le_u32(&bare, 12), 0x1000);
        let back = read(&stale).unwrap();
        assert_eq!(back.textures(), stock.textures());
        assert_eq!(
            back.write(Wrapper::None),
            bare,
            "written with the true length"
        );
        let short = patched(bare, PES21_AREA + PES21_TEX001_RECORD + 4, 0x50fd, 0x50fe);
        assert_eq!(read(&short).unwrap().textures(), stock.textures());
    }

    #[test]
    fn a_name_map_naming_a_region_twice_or_past_the_last_is_refused() {
        // Entry 35 names region 0; entry 56 names region 1.
        let at = PES21_AREA + PES21_REGION_NAME_ENTRIES + 12 * 35 + 4;
        let twice = patched(payload(PES21), at, 0, 1);
        assert!(matches!(read(&twice), Err(Error::RegionNamedTwice(1))));
        let past = patched(payload(PES21), at, 0, 60);
        assert!(matches!(
            read(&past),
            Err(Error::RegionNameIndex {
                index: 60,
                regions: 60
            })
        ));
    }

    #[test]
    fn a_name_outside_ascii_is_refused() {
        let mut pack = payload(PES21);
        let entry = PES21_AREA + PES21_REGION_NAME_ENTRIES + 12 * 35;
        let name_at = PES21_AREA + be_word(&pack, entry + 8) as usize;
        assert_eq!(&pack[name_at..name_at + 3], b"gmP");
        pack[name_at] = 0xE9;
        assert!(matches!(
            read(&pack),
            Err(Error::NameNotAscii { what }) if what == "region 0's name"
        ));
    }

    #[test]
    fn a_pack_written_unchanged_is_its_payload() {
        let (pes21, pes14) = (payload(PES21), payload(PES14));
        // PES 2014's name, which follows the chunk area, moved past PES 2021's padding there.
        let area_end = PES14_AREA + le_u32(&pes14, 12) as usize;
        assert_eq!(le_u32(&pes14, 16) as usize, area_end, "premise: the name");
        let mut padded = pes14.clone();
        padded.splice(area_end..area_end, [0; 4]);
        padded[16..20].copy_from_slice(&(area_end as u32 + 4).to_le_bytes());
        // A textures table of no entries leaves no record to start from.
        let empty = patched(pes14.clone(), PES14_AREA + CHUNK_HEADER_LEN, 1, 0);
        assert!(read(&empty).unwrap().textures().is_empty(), "premise");
        for (pack, name) in [
            (pes21, "pes21"),
            (pes14, "pes14"),
            (padded, "padding before the name"),
            (empty, "no textures"),
        ] {
            assert!(read(&pack).unwrap().write(Wrapper::None) == pack, "{name}");
        }
    }

    #[test]
    fn each_stored_stream_is_its_decoded_data_encoded() {
        for fixture in [PES21, PES14] {
            let apk = read(fixture).unwrap();
            for (texture, stream) in apk.textures.iter().zip(&apk.streams) {
                assert_eq!(&lzss::encode(&texture.data), stream, "{}", texture.name);
            }
        }
    }

    /// `image` with its red and blue channels swapped.
    fn swapped_rb(image: &RgbaImage) -> RgbaImage {
        RgbaImage::from_fn(image.width(), image.height(), |x, y| {
            let p = image.get_pixel(x, y);
            image::Rgba([p[2], p[1], p[0], p[3]])
        })
    }

    /// The pixel bounds of the BC3 blocks `region` touches.
    fn touched_blocks(region: &Region) -> (u32, u32, u32, u32) {
        (
            region.x0 / 4 * 4,
            region.y0 / 4 * 4,
            region.x1.div_ceil(4) * 4,
            region.y1.div_ceil(4) * 4,
        )
    }

    /// Asserts `after` equals `before` outside `rect` `(x0, y0, x1, y1)`.
    fn assert_outside_equal(
        before: &RgbaImage,
        after: &RgbaImage,
        (x0, y0, x1, y1): (u32, u32, u32, u32),
    ) {
        assert_eq!(before.dimensions(), after.dimensions());
        for y in 0..before.height() {
            for x in 0..before.width() {
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    continue;
                }
                assert_eq!(before.get_pixel(x, y), after.get_pixel(x, y), "({x}, {y})");
            }
        }
    }

    /// Asserts a written pack's fields describe its `count` records: each
    /// starts on the 4-byte boundary after the one before, the table states
    /// its length, and the chunk's two sizes end with the last. `area` is the
    /// chunk area's offset and `first` the first record's inside it. The
    /// reader takes neither the table's lengths nor the `TXP2` length, so a
    /// pack that reads back may still hold them wrong.
    fn assert_records_described(written: &[u8], area: usize, first: usize, count: usize) {
        let word = |at: usize| be_word(written, at) as usize;
        let table = area + word(area + CHUNK_HEADER_LEN + 4);
        let mut end = first;
        for index in 0..count {
            let entry = table + 12 * index;
            let (len, at) = (word(entry + 4), word(entry + 8));
            assert_eq!(at, end, "record {index}'s offset");
            assert_eq!(len, 8 + word(area + at + 4), "record {index}'s length");
            end = (at + len).next_multiple_of(4);
        }
        assert_eq!(word(area + 12), end, "the TXP2 length");
        assert_eq!(le_u32(written, 12) as usize, end, "the chunk's size");
    }

    #[test]
    fn a_texture_replaced_reads_back_and_the_name_moves() {
        let mut apk = read(PES14).unwrap();
        let swapped = swapped_rb(&apk.texture(0).unwrap().to_rgba().unwrap());
        apk.replace_texture(0, &swapped, PixelFormat::Argb8888)
            .unwrap();
        let written = apk.write(Wrapper::None);
        assert_records_described(&written, PES14_AREA, PES14_TEX000_RECORD, 1);
        let back = read(&written).unwrap();
        assert_eq!(back.texture(0).unwrap().to_rgba().unwrap(), swapped);
        // The image's own header states its length, which the change of format moved.
        let stock = read(PES14).unwrap();
        for texture in [stock.texture(0).unwrap(), back.texture(0).unwrap()] {
            let stated = be_word(&texture.data, 12) as usize;
            assert_eq!(stated, texture.data.len(), "{:?}", texture.format);
        }
        // The name sits after the chunk area: its offset moved with it.
        let name_at = le_u32(&written, 16) as usize;
        assert!(
            written[name_at..].starts_with(b"afp_pitchFigureGamePlan.apk"),
            "the name at {name_at:#x}"
        );
    }

    #[test]
    fn a_texture_replaced_before_another_moves_the_later_record() {
        let mut apk = read(PES21).unwrap();
        let tex001 = apk.texture(1).unwrap().to_rgba().unwrap();
        let atlas = swapped_rb(&apk.texture(0).unwrap().to_rgba().unwrap());
        assert!(
            atlas.pixels().any(|pixel| (1..255).contains(&pixel[3])),
            "premise: the atlas has half-transparent pixels"
        );
        let stock_len = apk.streams[0].len();
        // The name sits before the chunk area: its offset and bytes stay.
        let bare = payload(PES21);
        let name_at = le_u32(&bare, 16) as usize;
        assert!(name_at < PES21_AREA, "premise: the name before the chunk");
        for (format, size) in [
            (PixelFormat::Argb8888, Ordering::Greater),
            (PixelFormat::Bc3, Ordering::Less),
        ] {
            apk.replace_texture(0, &atlas, format).unwrap();
            assert_eq!(
                apk.streams[0].len().cmp(&stock_len),
                size,
                "premise: the record's size"
            );
            let written = apk.write(Wrapper::None);
            assert_records_described(&written, PES21_AREA, PES21_TEX000_RECORD, 2);
            assert_eq!(written[16..20], bare[16..20], "the name's offset");
            assert_eq!(
                written[name_at..PES21_AREA],
                bare[name_at..PES21_AREA],
                "the name"
            );
            let back = read(&written).unwrap();
            assert_eq!(back.texture(1).unwrap().to_rgba().unwrap(), tex001);
            let decoded = back.texture(0).unwrap().to_rgba().unwrap();
            for (got, want) in decoded.pixels().zip(atlas.pixels()) {
                // A BC3 block has 8 alphas, so one can be half a seventh of
                // the range off; a see-through pixel's colour is anything.
                let colour = if want[3] == 255 { 8 } else { 255 };
                for (channel, most) in [colour, colour, colour, 19].into_iter().enumerate() {
                    assert!(
                        got[channel].abs_diff(want[channel]) <= most,
                        "{got:?} against {want:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn bc3_is_refused_for_a_texture_that_is_not_whole_blocks() {
        // tex001 is 255x126, stored as ARGB8888.
        let mut apk = read(PES21).unwrap();
        let image = apk.texture(1).unwrap().to_rgba().unwrap();
        assert!(matches!(
            apk.replace_texture(1, &image, PixelFormat::Bc3),
            Err(Error::SizeNotInBlocks {
                size: (255, 126),
                ..
            })
        ));
        let mut stored = apk.texture(1).unwrap().clone();
        stored.format = PixelFormat::Bc3;
        // Each side alone is enough to refuse it.
        for sides in [(255, 126), (256, 126), (255, 128)] {
            (stored.width, stored.height) = sides;
            assert!(
                matches!(stored.to_rgba(), Err(Error::SizeNotInBlocks { size, .. }) if size == sides),
                "{sides:?}"
            );
        }
        apk.replace_texture(1, &image, PixelFormat::Argb8888)
            .unwrap();
        let back = read(&apk.write(Wrapper::None)).unwrap();
        assert_eq!(back.textures(), apk.textures());
    }

    #[test]
    fn as_read_keeps_the_wrapper_the_file_had() {
        let apk = read(PES21).unwrap();
        let wrapped = apk.write(Wrapper::AsRead);
        assert_eq!(&wrapped[..3], &PES21[..3]);
        let back = read(&wrapped).unwrap();
        assert_eq!(back.textures(), apk.textures());
        assert_eq!(back.regions(), apk.regions());
        // The same pack read bare writes bare.
        let bare = read(&payload(PES21)).unwrap();
        let out = bare.write(Wrapper::AsRead);
        assert!(!wezlib::is_wrapped(&out));
        assert_eq!(out, payload(PES21));
    }

    #[test]
    fn a_wrong_size_image_and_a_past_last_index_are_refused() {
        let mut apk = read(PES14).unwrap();
        let small = RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 255]));
        assert!(matches!(
            apk.replace_texture(0, &small, PixelFormat::Argb8888),
            Err(Error::ImageSize {
                expected: (512, 512),
                actual: (1, 1),
                ..
            })
        ));
        assert!(matches!(
            apk.replace_texture(1, &small, PixelFormat::Argb8888),
            Err(Error::TextureIndex {
                index: 1,
                textures: 1
            })
        ));
        assert_eq!(apk.write(Wrapper::None), payload(PES14));
    }

    // PES 2021's pitch ends inside a row of blocks, PES 2014's inside a row and
    // a column. Both start at the atlas's top; the marker's circle starts below it.
    #[test]
    fn a_region_replaced_in_bc3_keeps_the_rest_of_the_atlas() {
        for (pack, name) in [
            (PES21, "gmPlanGameField"),
            (PES14, "pitchTexBaseGamePlan"),
            (PES21, "gmPlanMarkCircle"),
        ] {
            let mut apk = read(pack).unwrap();
            let before = read(pack).unwrap();
            let region = apk.region(name).unwrap().clone();
            let atlas = apk.texture(0).unwrap().to_rgba().unwrap();
            let (width, height) = (region.x1 - region.x0, region.y1 - region.y0);
            // Red rises to the right and green downwards, so a pixel out of place shows.
            let image = RgbaImage::from_fn(width, height, |x, y| {
                image::Rgba([(x * 255 / width) as u8, (y * 255 / height) as u8, 220, 255])
            });

            apk.replace_region(name, &image).unwrap();
            let back = read(&apk.write(Wrapper::None)).unwrap();
            let back_atlas = back.texture(0).unwrap().to_rgba().unwrap();
            // The blocks touched are those of the whole atlas encoded with the image in its
            // place, the neighbours' pixels they share included.
            let mut whole = atlas.clone();
            image::imageops::replace(&mut whole, &image, region.x0.into(), region.y0.into());
            let mut encoded = before.clone();
            encoded
                .replace_texture(0, &whole, PixelFormat::Bc3)
                .unwrap();
            let encoded = encoded.texture(0).unwrap().to_rgba().unwrap();
            let (x0, y0, x1, y1) = touched_blocks(&region);
            let touched = |atlas: &RgbaImage| {
                image::imageops::crop_imm(atlas, x0, y0, x1 - x0, y1 - y0).to_image()
            };
            assert!(touched(&back_atlas) == touched(&encoded), "{name}");
            assert_outside_equal(&atlas, &back_atlas, (x0, y0, x1, y1));
            assert_eq!(back.textures()[1..], before.textures()[1..]);
            assert_eq!(back.streams[1..], before.streams[1..]);
        }
    }

    #[test]
    fn a_region_replaced_in_argb8888_changes_only_its_pixels() {
        let mut apk = read(PES21).unwrap();
        let region = apk.region("gmPlanIconTactics-0").unwrap().clone();
        assert_eq!(region.texture, 1);
        let (width, height) = (region.x1 - region.x0, region.y1 - region.y0);
        let atlas = apk.texture(1).unwrap().to_rgba().unwrap();
        // One translucent pixel, over an opaque one of the atlas: blended in
        // place of replacing it, it would read back opaque. Over a transparent
        // one a blend gives the pixel back unchanged.
        let translucent = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .find(|&(x, y)| atlas.get_pixel(region.x0 + x, region.y0 + y)[3] == 255)
            .expect("premise: an opaque atlas pixel in the region");
        let image = RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([
                (x * 5 + y) as u8,
                (x + y * 3) as u8,
                (x * 7 + y * 11) as u8,
                if (x, y) == translucent { 96 } else { 255 },
            ])
        });

        let first = apk.streams[0].clone();
        apk.replace_region("gmPlanIconTactics-0", &image).unwrap();
        let written = apk.write(Wrapper::None);
        assert_records_described(&written, PES21_AREA, PES21_TEX000_RECORD, 2);
        let back = read(&written).unwrap();
        assert_eq!(back.streams[0], first, "the first texture's record");
        let back_atlas = back.texture(1).unwrap().to_rgba().unwrap();
        let back_region =
            image::imageops::crop_imm(&back_atlas, region.x0, region.y0, width, height).to_image();
        assert_eq!(back_region, image);
        assert_outside_equal(
            &atlas,
            &back_atlas,
            (region.x0, region.y0, region.x1, region.y1),
        );
    }

    #[test]
    fn a_region_replacement_refuses_a_region_outside_its_texture() {
        let mut apk = read(PES21).unwrap();
        let at = apk
            .regions
            .iter()
            .position(|region| region.name == "gmPlanIconCondition-8")
            .unwrap();
        let name = apk.regions[at].name.clone();
        // It ends at the right edge of tex001, 255x126.
        assert_eq!(rect(&apk.regions[at]), (1, 234, 0, 255, 21));
        let icon = RgbaImage::from_pixel(21, 21, image::Rgba([1, 2, 3, 255]));
        apk.replace_region(&name, &icon).unwrap();

        let mut replace_at = |(x0, y0, x1, y1)| {
            let region = &mut apk.regions[at];
            (region.x0, region.y0, region.x1, region.y1) = (x0, y0, x1, y1);
            apk.replace_region(&name, &icon).unwrap_err()
        };
        for (edges, wrong) in [
            ((234, 0, 256, 21), "past the right edge"),
            ((234, 106, 255, 127), "past the bottom edge"),
            ((235, 0, 234, 21), "left of its own left edge"),
            ((234, 22, 255, 21), "above its own top edge"),
        ] {
            let error = replace_at(edges);
            assert!(
                matches!(error, Error::RegionOutsideTexture { .. }),
                "{wrong}: {error}"
            );
        }
        // An empty region fits: what is wrong is the image's size.
        for (edges, size) in [((234, 0, 234, 21), (0, 21)), ((234, 21, 255, 21), (21, 0))] {
            let error = replace_at(edges);
            assert!(
                matches!(error, Error::RegionImageSize { expected, .. } if expected == size),
                "{size:?}: {error}"
            );
        }
    }

    #[test]
    fn an_image_shorter_than_its_pixels_is_refused() {
        let mut texture = read(PES14).unwrap().texture(0).unwrap().clone();
        let pixels = texture.to_rgba().unwrap();
        texture.data.push(0);
        assert!(texture.to_rgba().unwrap() == pixels, "a byte more");
        texture.data.truncate(texture.data.len() - 2);
        let error = texture.to_rgba().unwrap_err();
        assert!(
            matches!(
                error,
                Error::ShortImage {
                    len: 262_207,
                    needed: 262_208,
                    ..
                }
            ),
            "{error}"
        );
    }

    #[test]
    fn a_region_replacement_refuses_a_wrong_size_and_an_unknown_name() {
        let mut apk = read(PES21).unwrap();
        let small = RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        assert!(matches!(
            apk.replace_region("gmPlanGameField", &small),
            Err(Error::RegionImageSize { .. })
        ));
        assert!(matches!(
            apk.replace_region("gmPlanPitch", &small),
            Err(Error::UnknownRegion { .. })
        ));
        assert_eq!(apk.write(Wrapper::None), payload(PES21));
    }
}

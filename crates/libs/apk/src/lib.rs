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

mod lzss;
mod texture;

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
}

/// A menu pack's textures and their named regions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Apk {
    textures: Vec<Texture>,
    regions: Vec<Region>,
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
    let area = chunk_area(&payload)?;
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
    Ok(Apk {
        textures: textures(area, sections.textures)?,
        regions: regions(area, sections.regions, sections.region_names)?,
    })
}

/// The payload's chunk area, which every offset in the chunk is relative to.
fn chunk_area(payload: &[u8]) -> Result<&[u8], Error> {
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
    Ok(&payload[offset as usize..end as usize])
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

/// The textures table's 12-byte entries (name offset, record length, record
/// offset), each record read and LZSS-decompressed. A record is the
/// decompressed length, the stored length, then the stored bytes.
fn textures(area: &[u8], (count, offset): (u32, u32)) -> Result<Vec<Texture>, Error> {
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
        textures.push(Texture::new(name, data)?);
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

#[cfg(test)]
mod tests {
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
        assert_eq!(read(&unwrapped).unwrap(), read(PES21).unwrap());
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
        let at = PES14_AREA + 0x10ac + 8 + 23;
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
}

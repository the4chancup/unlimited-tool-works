//! Fox Engine FTEX texture container: FTEX <-> DDS.
//!
//! [`ftex_to_dds`] rebuilds the DDS from the FTEX header, one frame per mip,
//! deterministically; [`dds_to_ftex`] produces the FTEX layout PES accepts,
//! with miniz_oxide's zlib streams, so tests check it by converting back to DDS.

/// The DDS container knowledge (header records, layout walk, header writer)
/// shared with crates that read or rebuild DDS files.
pub mod dds;
mod format;
mod from_dds;
mod to_dds;

pub use format::{ColorSpace, FtexInfo, PixelFormat, mip_size};
pub use from_dds::dds_to_ftex;
pub use to_dds::{ftex_to_dds, info, unpacked_len};

/// Why an FTEX or DDS buffer could not be converted.
#[derive(Debug, thiserror::Error)]
pub enum FtexError {
    /// The buffer ends before a structure that extends past it.
    #[error("buffer is truncated")]
    Truncated,
    /// Wrong `FTEX`/`DDS ` magic.
    #[error("invalid magic")]
    BadMagic,
    /// FTEX version outside the accepted 2.025..=2.045 range.
    #[error("unsupported ftex version {0}")]
    UnsupportedVersion(f32),
    /// A shape of the format this crate does not read (names it).
    #[error("unsupported ftex variant: {0}")]
    UnsupportedVariant(&'static str),
    /// Unknown FTEX pixel-format id.
    #[error("unsupported ftex pixel format {0}")]
    UnsupportedFormat(u16),
    /// A DDS feature this crate cannot map to FTEX (names it).
    #[error("unsupported dds: {0}")]
    UnsupportedDds(&'static str),
    /// Zlib or I/O failure while (de)compressing.
    #[error("zlib error: {0}")]
    Zlib(#[from] std::io::Error),
    /// A mip record's index did not match its expected mip level.
    #[error("expected mip {expected}, found {found}")]
    UnexpectedMipmap {
        /// The mip level the record should describe.
        expected: u8,
        /// The mip index the record carries.
        found: u8,
    },
    /// A header field cannot hold the value the input describes (a DDS
    /// dimension or mip count past FTEX's narrower fields, a frame needing
    /// more chunks than the u16 record field holds).
    #[error("header field overflow: {what} is {value}")]
    HeaderFieldOverflow {
        /// Which field overflowed.
        what: &'static str,
        /// The value that did not fit.
        value: usize,
    },
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;

    const BC7: &[u8] = include_bytes!("../tests/fixtures/konami_bc7_nb00b.ftex");
    const BC1: &[u8] = include_bytes!("../tests/fixtures/konami_bc1_bibs_metalness.ftex");
    const BC1_DDS: &[u8] = include_bytes!("../tests/fixtures/konami_bc1_bibs_metalness.dds");
    const BC3_NRM: &[u8] = include_bytes!("../tests/fixtures/konami_bc3_dummy_nrm.ftex");
    const BC3_NRM_DDS: &[u8] = include_bytes!("../tests/fixtures/konami_bc3_dummy_nrm.dds");
    const RGBA32: &[u8] = include_bytes!("../tests/fixtures/konami_rgba32_gr_dither_nrt.ftex");
    const RGBA32_DDS: &[u8] = include_bytes!("../tests/fixtures/konami_rgba32_gr_dither_nrt.dds");
    const CUBE: &[u8] =
        include_bytes!("../tests/fixtures/konami_bc1_cubemap_default_reflection.ftex");
    const CUBE_DDS: &[u8] =
        include_bytes!("../tests/fixtures/konami_bc1_cubemap_default_reflection.dds");
    const LOGO: &[u8] = include_bytes!("../tests/fixtures/konami_bc3_1x1_cup_logo.ftex");
    const LOGO_DDS: &[u8] = include_bytes!("../tests/fixtures/konami_bc3_1x1_cup_logo.dds");
    const PFT_FROM_DDS: &[u8] = include_bytes!("../tests/fixtures/pft_from_dummy_nrm_dds.ftex");
    const VOLUME: &[u8] = include_bytes!("../tests/fixtures/pft_volume_rgba16f.ftex");
    const VOLUME_DDS: &[u8] = include_bytes!("../tests/fixtures/pft_volume_rgba16f.dds");
    const RAW_FRAMES: &[u8] = include_bytes!("../tests/fixtures/handbuilt_raw_frames.ftex");
    const SINGLE_ZLIB: &[u8] = include_bytes!("../tests/fixtures/handbuilt_single_zlib.ftex");

    #[test]
    fn info_matches_the_readme_table() {
        let cases = [
            (BC7, PixelFormat::Bc7, 1024, 128, 9, 0x1, 2.040, false),
            (BC1, PixelFormat::Bc1, 16, 16, 3, 0x1, 2.030, false),
            (BC3_NRM, PixelFormat::Bc3, 128, 128, 6, 0x9, 2.040, false),
            (RGBA32, PixelFormat::Argb8, 8, 8, 2, 0x1, 2.030, false),
            (CUBE, PixelFormat::Bc1, 16, 16, 3, 0x7, 2.040, true),
            (LOGO, PixelFormat::Bc3, 1, 1, 1, 0x3, 2.040, false),
        ];
        for (bytes, format, width, height, mips, ty, version, cube) in cases {
            let info = info(bytes).unwrap();
            assert_eq!(info.format, format);
            assert_eq!(info.width, width);
            assert_eq!(info.height, height);
            assert_eq!(info.mipmaps, mips);
            assert_eq!(info.texture_type, ty);
            assert_eq!(info.is_cube_map, cube);
            assert!((info.version - version).abs() < 0.0005, "{}", info.version);
        }
    }

    #[test]
    fn ftex_to_dds_matches_committed_files() {
        for (ftex, dds) in [
            (BC1, BC1_DDS),
            (BC3_NRM, BC3_NRM_DDS),
            (RGBA32, RGBA32_DDS),
            (CUBE, CUBE_DDS),
            (LOGO, LOGO_DDS),
        ] {
            assert_eq!(ftex_to_dds(ftex).unwrap(), dds);
        }
    }

    #[test]
    fn bc7_converts_to_expected_dds() {
        let dds = ftex_to_dds(BC7).unwrap();
        assert_eq!(dds.len(), 174980);
        let digest: [u8; 32] = Sha256::digest(&dds).into();
        assert_eq!(
            hex(&digest),
            "e1853fe7888013ce91b659b2c34d45dc28fef8880386df3a2f89a71af22fcdeb"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn unpacked_len_sums_the_records_uncompressed_sizes() {
        // BC3_NRM_DDS is a 128x128 BC3 with mips: its payload is the DDS's
        // length less its 128-byte header, which the FTEX's own length
        // undercuts once its frames are packed.
        let ftex = dds_to_ftex(BC3_NRM_DDS, ColorSpace::Normal).unwrap();
        let payload = (BC3_NRM_DDS.len() - 128) as u64;
        assert!(
            (ftex.len() as u64) < payload,
            "premise: the FTEX is smaller than the DDS's payload"
        );
        assert_eq!(unpacked_len(&ftex).unwrap(), payload);
        // A cube map's six images' records all count: the payload of its DDS.
        assert_eq!(unpacked_len(CUBE).unwrap(), (CUBE_DDS.len() - 128) as u64);
    }

    #[test]
    fn dds_round_trips_through_ftex() {
        for (dds, space) in [
            (BC1_DDS, ColorSpace::Linear),
            (BC3_NRM_DDS, ColorSpace::Normal),
            (RGBA32_DDS, ColorSpace::Linear),
            (CUBE_DDS, ColorSpace::Linear),
            (LOGO_DDS, ColorSpace::Srgb),
        ] {
            let ftex = dds_to_ftex(dds, space).unwrap();
            assert_eq!(ftex_to_dds(&ftex).unwrap(), dds);
        }
    }

    #[test]
    fn dds_to_ftex_matches_reference_header_and_mip_fields() {
        let ours = dds_to_ftex(BC3_NRM_DDS, ColorSpace::Normal).unwrap();
        assert_eq!(&ours[..64], &PFT_FROM_DDS[..64]);

        // Same mip count -> same number of 16-byte records.
        let mip_count = usize::from(info(PFT_FROM_DDS).unwrap().mipmaps);
        for i in 0..mip_count {
            let ours_rec = &ours[64 + 16 * i..64 + 16 * i + 16];
            let pft_rec = &PFT_FROM_DDS[64 + 16 * i..64 + 16 * i + 16];
            // Fields: uncompressed size, index, ftexs, chunk count must match;
            // offset and compressed size may differ.
            assert_eq!(
                &ours_rec[4..8],
                &pft_rec[4..8],
                "uncompressed size, mip {i}"
            );
            assert_eq!(
                &ours_rec[12..16],
                &pft_rec[12..16],
                "index/ftexs/chunks, mip {i}"
            );
        }
        assert_eq!(ftex_to_dds(&ours).unwrap(), BC3_NRM_DDS);
    }

    #[test]
    fn malformed_inputs_error() {
        let mut bad_magic = BC1.to_vec();
        bad_magic[0] = b'X';
        assert!(matches!(ftex_to_dds(&bad_magic), Err(FtexError::BadMagic)));

        let mut bad_version = BC1.to_vec();
        bad_version[4..8].copy_from_slice(&2.05f32.to_le_bytes());
        assert!(matches!(
            ftex_to_dds(&bad_version),
            Err(FtexError::UnsupportedVersion(v)) if (v - 2.05).abs() < 0.001
        ));

        // Header valid but the mip table runs past the end.
        assert!(matches!(ftex_to_dds(&BC1[..70]), Err(FtexError::Truncated)));

        // Buffers that end inside a header are truncated in both directions.
        assert!(matches!(ftex_to_dds(&BC1[..63]), Err(FtexError::Truncated)));
        assert!(matches!(
            dds_to_ftex(&BC1_DDS[..100], ColorSpace::Linear),
            Err(FtexError::Truncated)
        ));
        // A DX10 extension cut short: at 140 bytes only 12 of its 20 bytes
        // are present.
        let dx10 = ftex_to_dds(BC7).unwrap();
        assert!(matches!(
            dds::read_layout(&dx10[..140]),
            Err(FtexError::Truncated)
        ));

        let mut bad_dds = BC1_DDS.to_vec();
        bad_dds[84..88].copy_from_slice(b"NOPE");
        assert!(matches!(
            dds_to_ftex(&bad_dds, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds(_))
        ));
    }

    #[test]
    fn read_layout_reports_dims_and_rejects_cube() {
        let layout = dds::read_layout(BC1_DDS).unwrap();
        assert_eq!(layout.pixel, dds::DdsPixel::Format(PixelFormat::Bc1));
        assert_eq!((layout.width, layout.height), (16, 16));
        assert_eq!(layout.mipmaps, 3);
        assert_eq!(layout.data_offset, 128);

        assert!(matches!(
            dds::read_layout(CUBE_DDS),
            Err(FtexError::UnsupportedDds("cube map"))
        ));
        assert_eq!(dds::read_layout(BC1_DDS).unwrap().row_pitch, None);
    }

    /// The bundled template environment map, `resources/templates/env.dds`: a 128x128 DXT5
    /// cube map.
    fn environment_template() -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../resources/templates/env.dds"),
        )
        .unwrap()
    }

    #[test]
    fn is_cube_map_reads_the_legacy_cube_bit() {
        let template = environment_template();
        assert!(dds::is_cube_map(&template), "the template env.dds");
        assert!(dds::is_cube_map(CUBE_DDS), "the game's default_reflection");
        assert!(!dds::is_cube_map(BC1_DDS), "a 2D DXT1");
        assert!(!dds::is_cube_map(&template[..100]), "a header cut short");

        let mut bad_magic = CUBE_DDS.to_vec();
        bad_magic[..4].copy_from_slice(b"NOPE");
        assert!(!dds::is_cube_map(&bad_magic), "not a DDS");

        // A legacy header whose data happens to carry the DX10 cube flag where a DX10
        // header's misc_flags would be: only a DX10 FourCC has that header.
        let mut legacy = BC1_DDS.to_vec();
        legacy[136..140].copy_from_slice(&0x4u32.to_le_bytes());
        assert!(
            !dds::is_cube_map(&legacy),
            "a 2D DXT1 with the flag in its data"
        );
    }

    #[test]
    fn is_cube_map_reads_the_dx10_cube_flag() {
        let flat = dds::header_bytes(PixelFormat::Bc7, 4, 4, 1);
        assert_eq!(&flat[84..88], b"DX10");
        assert!(!dds::is_cube_map(&flat), "a 2D BC7");

        // misc_flags, the third u32 of the DX10 header (dxgi_format, dimension, misc_flags).
        let mut cube = flat;
        cube[136..140].copy_from_slice(&0x4u32.to_le_bytes());
        assert!(dds::is_cube_map(&cube), "a BC7 with the DX10 cube flag");
    }

    /// A DX10 cube flag without the `DDSCAPS2` faces is an incomplete cube map, not one 2D
    /// face: `dds_to_ftex` reads cube-ness as `is_cube_map` does.
    #[test]
    fn dds_to_ftex_refuses_a_dx10_cube_flag_without_its_faces() {
        let mut dds = dds::header_bytes(PixelFormat::Bc7, 4, 4, 1);
        dds[136..140].copy_from_slice(&0x4u32.to_le_bytes());
        // One 4x4 BC7 block: enough data for one face.
        dds.extend_from_slice(&[0; 16]);
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Normal),
            Err(FtexError::UnsupportedDds("incomplete cube map"))
        ));
    }

    /// DX10 headers: arrays, the cube flag, signed and alpha-less formats.
    #[test]
    fn read_layout_dx10_extension_rules() {
        let dx10 = ftex_to_dds(BC7).unwrap();
        assert_eq!(&dx10[84..88], b"DX10");
        let layout = dds::read_layout(&dx10).unwrap();
        assert_eq!(layout.pixel, dds::DdsPixel::Format(PixelFormat::Bc7));
        assert_eq!(layout.data_offset, 148);

        let mut array = dx10.clone();
        array[140..144].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&array),
            Err(FtexError::UnsupportedDds("texture array"))
        ));
        assert!(matches!(
            dds_to_ftex(&array, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("texture array"))
        ));

        let mut cube_flag = dx10.clone();
        cube_flag[136..140].copy_from_slice(&0x4u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&cube_flag),
            Err(FtexError::UnsupportedDds("cube map"))
        ));

        let mut signed = dx10.clone();
        signed[128..132].copy_from_slice(&84u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&signed),
            Err(FtexError::UnsupportedDds("signed block format"))
        ));

        let mut bgrx = dx10.clone();
        bgrx[128..132].copy_from_slice(&88u32.to_le_bytes());
        assert_eq!(
            dds::read_layout(&bgrx).unwrap().pixel,
            dds::DdsPixel::Uncompressed {
                bit_count: 32,
                r_mask: 0xff0000,
                g_mask: 0xff00,
                b_mask: 0xff,
                a_mask: 0,
            }
        );
    }

    #[test]
    fn mip_size_is_block_rounded_and_scales_with_depth() {
        // BC1: 4x4 blocks of 8 bytes. 4x4 -> 8; 8x8 -> 2*2*8 = 32; 5x5 is
        // block-rounded to 2x2 blocks -> 32; depth 2 doubles -> 16.
        assert_eq!(mip_size(PixelFormat::Bc1, 4, 4, 1, 0), 8);
        assert_eq!(mip_size(PixelFormat::Bc1, 8, 8, 1, 0), 32);
        assert_eq!(mip_size(PixelFormat::Bc1, 5, 5, 1, 0), 32);
        assert_eq!(mip_size(PixelFormat::Bc1, 4, 4, 2, 0), 16);
    }

    #[test]
    fn a_declared_pitch_wider_than_the_tight_row_is_kept() {
        // Uncompressed 32-bit pixels at width 5: the tight row is
        // 5 * 32 / 8 = 20 bytes. A declared pitch of 24 means padded rows and
        // is reported; one equal to 20 means tightly packed (None).
        fn layout(pitch: u32, pitch_flag: bool) -> dds::DdsLayout {
            let mut dds = vec![0u8; 128];
            dds[..4].copy_from_slice(b"DDS ");
            dds[4..8].copy_from_slice(&124u32.to_le_bytes());
            dds[8..12].copy_from_slice(&if pitch_flag { 0x8u32 } else { 0 }.to_le_bytes());
            dds[12..16].copy_from_slice(&2u32.to_le_bytes()); // height
            dds[16..20].copy_from_slice(&5u32.to_le_bytes()); // width
            dds[20..24].copy_from_slice(&pitch.to_le_bytes());
            dds[76..80].copy_from_slice(&32u32.to_le_bytes()); // pixel_format_size
            dds[80..84].copy_from_slice(&0x40u32.to_le_bytes()); // DDPF_RGB
            dds[88..92].copy_from_slice(&32u32.to_le_bytes()); // bit count
            dds[92..96].copy_from_slice(&0xff0000u32.to_le_bytes());
            dds[96..100].copy_from_slice(&0xff00u32.to_le_bytes());
            dds[100..104].copy_from_slice(&0xffu32.to_le_bytes());
            dds[108..112].copy_from_slice(&0x1000u32.to_le_bytes()); // caps1
            dds::read_layout(&dds).unwrap()
        }
        assert_eq!(layout(24, true).row_pitch, Some(24));
        assert_eq!(layout(20, true).row_pitch, None);
        // Without DDSD_PITCH the field is not a pitch at all.
        assert_eq!(layout(24, false).row_pitch, None);
        // The legacy-mask path: a pitch equal to the Argb8 tight row is None.
        assert_eq!(dds::read_layout(RGBA32_DDS).unwrap().row_pitch, None);
    }

    #[test]
    fn chunked_frames_record_offsets_and_pad_to_8() {
        // A 128x128 Argb8 mip is 65536 bytes -> ceil(65536 / 16384) = 4 chunks.
        let mut dds = dds::header_bytes(PixelFormat::Argb8, 128, 128, 1);
        let pixels: Vec<u8> = (0..128 * 128 * 4u32)
            .map(|i| ((i * 40503) >> 8) as u8)
            .collect();
        dds.extend_from_slice(&pixels);
        let ftex = dds_to_ftex(&dds, ColorSpace::Linear).unwrap();
        // The single 16-byte mip record sits at 64: offset u32, uncompressed
        // u32, compressed u32, index u8, ftexs u8, chunk_count u16.
        let record = &ftex[64..80];
        let frame_offset = u32::from_le_bytes(record[0..4].try_into().unwrap()) as usize;
        let uncompressed = u32::from_le_bytes(record[4..8].try_into().unwrap());
        let compressed = u32::from_le_bytes(record[8..12].try_into().unwrap()) as usize;
        let chunk_count = u16::from_le_bytes(record[14..16].try_into().unwrap()) as usize;
        assert_eq!(uncompressed, 65536);
        assert_eq!(chunk_count, 4);
        let frame = &ftex[frame_offset..frame_offset + compressed];
        // Chunk record i sits at 8*i; the chunk bytes start at 8*chunk_count,
        // so each record's offset is that base plus the stored bytes before it.
        let mut expected = 8 * chunk_count;
        for i in 0..chunk_count {
            let chunk = &frame[8 * i..8 * i + 8];
            let stored = u16::from_le_bytes(chunk[0..2].try_into().unwrap()) as usize;
            let piece = u16::from_le_bytes(chunk[2..4].try_into().unwrap());
            let offset = u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as usize;
            assert_eq!(piece, 16384);
            // The pattern compresses, so every chunk went through zlib: a
            // stored size of 16384 would mean it was stored raw.
            assert!(stored < 16384, "chunk {i} stored raw");
            assert_eq!(offset, expected, "chunk {i}");
            expected += stored;
        }
        // The frame is the records plus the chunk bytes, padded to a
        // multiple of 8.
        assert_eq!(compressed, expected + (8 - expected % 8) % 8);
        assert_eq!(compressed % 8, 0);
    }

    #[test]
    fn a_dds_dimension_past_the_ftex_field_is_an_error() {
        // DDS header layout: u32 width at offset 16. 70,000 does not fit u16.
        let mut dds = BC1_DDS.to_vec();
        dds[16..20].copy_from_slice(&70_000u32.to_le_bytes());
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Srgb),
            Err(FtexError::HeaderFieldOverflow {
                what: "width",
                value: 70_000
            })
        ));
    }

    #[test]
    fn the_mipmap_caps_bit_gates_the_count_only_for_dds_to_ftex() {
        // BC1_DDS declares three mips. DirectXTex reads the count field
        // alone, but a cleared DDSCAPS_MIPMAP bit means one level, and
        // `dds_to_ftex` applies that.
        let mut dds = BC1_DDS.to_vec();
        let caps = u32::from_le_bytes(dds[108..112].try_into().unwrap()) & !0x400000;
        dds[108..112].copy_from_slice(&caps.to_le_bytes());
        assert_eq!(dds::read_layout(&dds).unwrap().mipmaps, 3);
        let ftex = dds_to_ftex(&dds, ColorSpace::Linear).unwrap();
        assert_eq!(info(&ftex).unwrap().mipmaps, 1);
    }

    #[test]
    fn read_layout_rejects_dimensions_d3d_would_not_create() {
        // A 16x16 texture supports five levels; a sixth mip has no pixels
        // left to halve.
        let mut dds = BC1_DDS.to_vec();
        // The fixture holds three levels: one 8-byte block each for the 2x2 and
        // the 1x1 one.
        dds.extend_from_slice(&[0; 16]);
        dds[28..32].copy_from_slice(&5u32.to_le_bytes());
        assert_eq!(dds::read_layout(&dds).unwrap().mipmaps, 5);
        dds[28..32].copy_from_slice(&6u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&dds),
            Err(FtexError::UnsupportedDds("mip count past the dimensions"))
        ));
        dds[28..32].copy_from_slice(&3u32.to_le_bytes());
        dds[12..16].copy_from_slice(&0u32.to_le_bytes()); // height
        assert!(matches!(
            dds::read_layout(&dds),
            Err(FtexError::UnsupportedDds("zero dimension"))
        ));
    }

    /// `len` bytes of pixel data that differ from one block to the next.
    fn pixel_data(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i / 16 + i % 16) as u8).collect()
    }

    #[test]
    fn a_block_dds_short_in_its_smallest_levels_reads_as_the_levels_it_holds_whole() {
        use PixelFormat::{Bc1, Bc3, Bc7};
        // (format, width, height, levels declared, bytes of data, the levels held
        // whole and their bytes, or `None` for a file that is cut).
        for (format, width, height, declared, len, held) in [
            // 16x16 at 16 bytes a block: levels of 256, 64, 16, 16 and 16 bytes,
            // the third 4x4.
            (Bc3, 16, 16, 5, 368, Some((5, 368))),
            (Bc3, 16, 16, 5, 367, Some((4, 352))),
            (Bc3, 16, 16, 5, 336, Some((3, 336))),
            (Bc3, 16, 16, 5, 335, None),
            // The same under a DX10 header, whose data starts 20 bytes later.
            (Bc7, 16, 16, 5, 367, Some((4, 352))),
            // 8x32 at 8 bytes a block: 8x32 is 128 bytes, 4x16 is 32, 2x8 is 16,
            // and 1x4, 1x2 and 1x1 are 8 each. Sized by its pixels, at half a byte
            // each, the file has 128 + 32 + 8 + 2 + 1 + 0 = 171: the third level,
            // under 4 pixels on one side alone, is the first one short.
            (Bc1, 8, 32, 6, 171, Some((2, 160))),
            (Bc1, 32, 8, 6, 171, Some((2, 160))),
            // A side of 3 is under 4 pixels, and one whole level is enough: 6x8 is 64
            // bytes, and its second level, 3x4, is missing.
            (Bc3, 6, 8, 2, 64, Some((1, 64))),
            (Bc3, 8, 6, 2, 64, Some((1, 64))),
            // A first level under 4 pixels is still the whole texture.
            (Bc3, 2, 2, 2, 15, None),
        ] {
            let case = format!("{format:?} {width}x{height}, {len} bytes");
            let data = pixel_data(len);
            let dds = [
                dds::header_bytes(format, width, height, declared),
                data.clone(),
            ]
            .concat();
            let layout = dds::read_layout(&dds).unwrap();
            let ftex = dds_to_ftex(&dds, ColorSpace::Srgb);
            let Some((levels, whole)) = held else {
                // The layout is the header's alone; the levels' reader refuses it.
                assert_eq!(layout.mipmaps, declared, "{case}");
                assert!(matches!(ftex, Err(FtexError::Truncated)), "{case}");
                continue;
            };
            assert_eq!(layout.mipmaps, levels, "{case}");
            let expected = [
                dds::header_bytes(format, width, height, levels),
                data[..whole].to_vec(),
            ];
            assert_eq!(
                ftex_to_dds(&ftex.unwrap()).unwrap(),
                expected.concat(),
                "{case}"
            );
        }
    }

    #[test]
    fn a_pixel_stored_a_cube_and_a_volume_dds_short_in_the_last_level_are_truncated() {
        // 16x16 at 4 bytes a pixel: 1024 + 256 + 64 + 16 + 4 = 1364 bytes.
        let mut pixels = dds::header_bytes(PixelFormat::Argb8, 16, 16, 5);
        pixels.extend_from_slice(&pixel_data(1364));
        // 8x8x2 at 16 bytes a block: 128 bytes, then 16 for each smaller level.
        let mut volume = dds::header_bytes(PixelFormat::Bc3, 8, 8, 4);
        volume[24..28].copy_from_slice(&2u32.to_le_bytes()); // depth
        volume[112..116].copy_from_slice(&0x200000u32.to_le_bytes()); // caps2
        volume.extend_from_slice(&pixel_data(176));
        // Each with the lengths its data is cut to: a byte short at its end, and
        // for a volume and a cube, a byte short of its first image's last level
        // (a slice of 8x8 has 112 bytes, a face of the 128x128 cube 21872).
        for (kind, dds, cuts) in [
            ("pixels", &pixels, &[1363][..]),
            ("volume", &volume, &[175, 111]),
            ("cube", &environment_template(), &[6 * 21872 - 1, 21871]),
        ] {
            assert!(dds_to_ftex(dds, ColorSpace::Linear).is_ok(), "{kind}");
            for cut in cuts {
                let ftex = dds_to_ftex(&dds[..128 + cut], ColorSpace::Linear);
                assert!(
                    matches!(ftex, Err(FtexError::Truncated)),
                    "{kind} cut to {cut}"
                );
            }
        }
        let layout = dds::read_layout(&pixels[..128 + 1363]).unwrap();
        assert_eq!(layout.mipmaps, 5);
    }

    /// The header is 128 bytes, or 148 with its DX10 extension. A file cut anywhere inside it
    /// is truncated, also between bytes 116 and 128, which are skipped and not read.
    #[test]
    fn a_dds_cut_inside_its_header_is_truncated() {
        for (format, header) in [(PixelFormat::Bc3, 128), (PixelFormat::Bc7, 148)] {
            let dds = dds::header_bytes(format, 4, 4, 1);
            assert_eq!(dds.len(), header);
            for len in 0..header {
                let case = format!("{format:?}, {len} bytes");
                let cut = &dds[..len];
                let layout = dds::read_layout(cut);
                assert!(matches!(layout, Err(FtexError::Truncated)), "{case}");
                let ftex = dds_to_ftex(cut, ColorSpace::Linear);
                assert!(matches!(ftex, Err(FtexError::Truncated)), "{case}");
            }
            // The whole header and no pixels: the layout is the header's alone.
            assert_eq!(dds::read_layout(&dds).unwrap().data_offset, header);
            assert!(matches!(
                dds_to_ftex(&dds, ColorSpace::Linear),
                Err(FtexError::Truncated)
            ));
        }
        // A 24-bit layout has no levels to measure and is refused the same.
        let rgb = legacy_dds(0x40, [0; 4], 24, [0xff0000, 0xff00, 0xff, 0]);
        assert!(matches!(
            dds::read_layout(&rgb[..127]),
            Err(FtexError::Truncated)
        ));
        assert!(dds::read_layout(&rgb).is_ok());
        // A short file that is no DDS is still told so.
        let mut other = dds::header_bytes(PixelFormat::Bc3, 4, 4, 1);
        other[0] = b'X';
        assert!(matches!(
            dds::read_layout(&other[..127]),
            Err(FtexError::BadMagic)
        ));
        assert!(matches!(
            dds_to_ftex(&other[..127], ColorSpace::Linear),
            Err(FtexError::BadMagic)
        ));
    }

    #[test]
    fn mip_size_past_level_31_reads_as_one_block() {
        // The dimension shifted down past level 31 is 0, clamped to 1: the
        // same value a floor division by 2**level computes.
        assert_eq!(mip_size(PixelFormat::Bc1, 16, 16, 1, 40), 8);
    }

    #[test]
    fn a_mip_chain_past_level_31_converts_without_panic() {
        // dds_to_ftex keeps the source's acceptance (the dimension bounds are
        // read_layout's only): a 16x16 DDS declaring 40 mips, levels 3..39
        // each a single 1x1 block.
        let mut dds = BC1_DDS.to_vec();
        dds[28..32].copy_from_slice(&40u32.to_le_bytes());
        for _ in 3..40 {
            dds.extend_from_slice(&[0u8; 8]);
        }
        let ftex = dds_to_ftex(&dds, ColorSpace::Linear).unwrap();
        assert_eq!(info(&ftex).unwrap().mipmaps, 40);
        assert_eq!(ftex_to_dds(&ftex).unwrap(), dds);
    }

    #[test]
    fn mip_size_saturates_past_usize() {
        // A u32::MAX square cannot fit usize even on 64-bit; the size
        // saturates so the slice lookup it bounds fails as `Truncated`.
        assert_eq!(
            mip_size(PixelFormat::Argb8, u32::MAX, u32::MAX, 1, 0),
            usize::MAX
        );
    }

    #[test]
    fn dx10_volume_declarations_are_rejected() {
        let dx10 = ftex_to_dds(BC7).unwrap();
        // A 3D resource dimension, depth field 1.
        let mut dim4 = dx10.clone();
        dim4[132..136].copy_from_slice(&4u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&dim4),
            Err(FtexError::UnsupportedDds("volume texture"))
        ));
        // A 2D resource dimension but a depth of 2.
        let mut deep = dx10.clone();
        deep[24..28].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&deep),
            Err(FtexError::UnsupportedDds("volume texture"))
        ));
    }

    #[test]
    fn dx10_premultiplied_alpha_is_refused() {
        // misc_flags2's low three bits are the alpha mode: 2 is
        // premultiplied, which the straight-alpha decode cannot honour.
        let dx10 = ftex_to_dds(BC7).unwrap();
        let mut premultiplied = dx10.clone();
        premultiplied[144..148].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            dds::read_layout(&premultiplied),
            Err(FtexError::UnsupportedDds("premultiplied alpha"))
        ));
        // Straight (1) and opaque (3) still read.
        for mode in [1u32, 3] {
            let mut dds = dx10.clone();
            dds[144..148].copy_from_slice(&mode.to_le_bytes());
            assert_eq!(
                dds::read_layout(&dds).unwrap().pixel,
                dds::DdsPixel::Format(PixelFormat::Bc7),
                "mode {mode}"
            );
        }
    }

    /// A minimal 128-byte legacy-header DDS: `format_flags` carries the
    /// DDPF bits, `fourcc` the format code, `masks` the channel masks.
    fn legacy_dds(format_flags: u32, fourcc: [u8; 4], bit_count: u32, masks: [u32; 4]) -> Vec<u8> {
        let mut dds = vec![0u8; 128];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124u32.to_le_bytes());
        dds[12..16].copy_from_slice(&1u32.to_le_bytes()); // height
        dds[16..20].copy_from_slice(&1u32.to_le_bytes()); // width
        dds[76..80].copy_from_slice(&32u32.to_le_bytes()); // pixel format size
        dds[80..84].copy_from_slice(&format_flags.to_le_bytes());
        dds[84..88].copy_from_slice(&fourcc);
        dds[88..92].copy_from_slice(&bit_count.to_le_bytes());
        for (i, mask) in masks.iter().enumerate() {
            dds[92 + 4 * i..96 + 4 * i].copy_from_slice(&mask.to_le_bytes());
        }
        dds[108..112].copy_from_slice(&0x1000u32.to_le_bytes()); // caps1
        dds
    }

    #[test]
    fn uncompressed_mask_layouts_classify() {
        const ARGB8: [u32; 4] = [0xff0000, 0xff00, 0xff, 0xff000000];
        // The canonical A8R8G8B8 header.
        assert_eq!(
            dds::read_layout(&legacy_dds(0x41, [0; 4], 32, ARGB8))
                .unwrap()
                .pixel,
            dds::DdsPixel::Format(PixelFormat::Argb8)
        );
        // Each condition false alone falls through to the mask-described
        // layout: rgb flag, alpha flag, then each mask. Without an alpha
        // flag the fourth mask declares no channel, so it reads 0.
        for (flags, masks, a_mask) in [
            (0x1, ARGB8, 0xff000000),
            (0x40, ARGB8, 0),
            (0x41, [0xfe0000, 0xff00, 0xff, 0xff000000], 0xff000000),
            (0x41, [0xff0000, 0xfe00, 0xff, 0xff000000], 0xff000000),
            (0x41, [0xff0000, 0xff00, 0xfe, 0xff000000], 0xff000000),
            (0x41, [0xff0000, 0xff00, 0xff, 0xfe000000], 0xfe000000),
        ] {
            assert_eq!(
                dds::read_layout(&legacy_dds(flags, [0; 4], 32, masks))
                    .unwrap()
                    .pixel,
                dds::DdsPixel::Uncompressed {
                    bit_count: 32,
                    r_mask: masks[0],
                    g_mask: masks[1],
                    b_mask: masks[2],
                    a_mask,
                }
            );
        }
        // The FTEX direction accepts the canonical masks only with both
        // flags set.
        assert!(matches!(
            dds_to_ftex(&legacy_dds(0x40, [0; 4], 32, ARGB8), ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("unrecognized uncompressed masks"))
        ));
        // The canonical luminance header (a legacy-header R8).
        const L8: [u32; 4] = [0xff, 0, 0, 0];
        assert_eq!(
            dds::read_layout(&legacy_dds(0x20000, [0; 4], 8, L8))
                .unwrap()
                .pixel,
            dds::DdsPixel::Format(PixelFormat::R8)
        );
        // The luminance flag cleared, and each mask condition false
        // alone. None of these flag sets carries an alpha flag, so the
        // fourth mask reads 0 whatever it declares — including the L8
        // shape with a stray alpha-mask field, which still reads as R8
        // (DirectXTex's LUMINANCE match ignores the undeclared mask).
        assert_eq!(
            dds::read_layout(&legacy_dds(0x20000, [0; 4], 8, [0xff, 0, 0, 1]))
                .unwrap()
                .pixel,
            dds::DdsPixel::Format(PixelFormat::R8)
        );
        for (flags, masks) in [
            (0, L8),
            (0x20000, [0, 0, 0, 0]),
            (0x20000, [0xff, 1, 0, 0]),
            (0x20000, [0xff, 0, 1, 0]),
        ] {
            assert_eq!(
                dds::read_layout(&legacy_dds(flags, [0; 4], 8, masks))
                    .unwrap()
                    .pixel,
                dds::DdsPixel::Uncompressed {
                    bit_count: 8,
                    r_mask: masks[0],
                    g_mask: masks[1],
                    b_mask: masks[2],
                    a_mask: 0,
                }
            );
        }
    }

    #[test]
    fn fourcc_table_matches_the_reference() {
        for (fourcc, format) in [
            (*b"8888", PixelFormat::Argb8),
            (*b"DXT1", PixelFormat::Bc1),
            (*b"DXT3", PixelFormat::Bc2),
            (*b"DXT5", PixelFormat::Bc3),
            (*b"ATI1", PixelFormat::Bc4),
            (*b"ATI2", PixelFormat::Bc5),
            (*b"BC5U", PixelFormat::Bc5),
        ] {
            assert_eq!(
                dds::read_layout(&legacy_dds(0x4, fourcc, 0, [0; 4]))
                    .unwrap()
                    .pixel,
                dds::DdsPixel::Format(format),
                "{fourcc:?}"
            );
        }
        assert!(matches!(
            dds::read_layout(&legacy_dds(0x4, *b"NOPE", 0, [0; 4])),
            Err(FtexError::UnsupportedDds("unrecognized fourcc"))
        ));
    }

    #[test]
    fn dxgi_table_matches_dxgiformat_h() {
        // A DX10 header built on the BC7 fixture's conversion; only the dxgi
        // field (offset 128) changes.
        let dx10 = ftex_to_dds(BC7).unwrap();
        let with_dxgi = |dxgi: u32| {
            let mut dds = dx10.clone();
            dds[128..132].copy_from_slice(&dxgi.to_le_bytes());
            dds
        };
        for (dxgi, format) in [
            (87, PixelFormat::Argb8),
            (91, PixelFormat::Argb8),
            (61, PixelFormat::R8),
            (71, PixelFormat::Bc1),
            (72, PixelFormat::Bc1),
            (74, PixelFormat::Bc2),
            (75, PixelFormat::Bc2),
            (77, PixelFormat::Bc3),
            (78, PixelFormat::Bc3),
            (80, PixelFormat::Bc4),
            (83, PixelFormat::Bc5),
            (95, PixelFormat::Bc6h),
            (98, PixelFormat::Bc7),
            (99, PixelFormat::Bc7),
            (10, PixelFormat::Rgba16F),
            (2, PixelFormat::Rgba32F),
            (24, PixelFormat::Rgb10A2),
            (26, PixelFormat::Rg11B10F),
        ] {
            assert_eq!(
                dds::read_layout(&with_dxgi(dxgi)).unwrap().pixel,
                dds::DdsPixel::Format(format),
                "dxgi {dxgi}"
            );
        }
        // 28/29 (R8G8B8A8) have no FTEX twin and stay masks.
        for dxgi in [28, 29] {
            assert_eq!(
                dds::read_layout(&with_dxgi(dxgi)).unwrap().pixel,
                dds::DdsPixel::Uncompressed {
                    bit_count: 32,
                    r_mask: 0xff,
                    g_mask: 0xff00,
                    b_mask: 0xff0000,
                    a_mask: 0xff000000,
                },
                "dxgi {dxgi}"
            );
        }
        // The signed block formats are refused; 96 is BC6H_SF16, not an
        // sRGB twin of 95.
        for dxgi in [81, 84, 96] {
            assert!(
                matches!(
                    dds::read_layout(&with_dxgi(dxgi)),
                    Err(FtexError::UnsupportedDds("signed block format"))
                ),
                "dxgi {dxgi}"
            );
        }
    }

    #[test]
    fn pixel_format_ids_and_fourccs_round_trip() {
        // The format's id table, complete.
        for (id, format) in [
            (0, PixelFormat::Argb8),
            (1, PixelFormat::R8),
            (2, PixelFormat::Bc1),
            (3, PixelFormat::Bc2),
            (4, PixelFormat::Bc3),
            (8, PixelFormat::Bc4),
            (9, PixelFormat::Bc5),
            (10, PixelFormat::Bc6h),
            (11, PixelFormat::Bc7),
            (12, PixelFormat::Rgba16F),
            (13, PixelFormat::Rgba32F),
            (14, PixelFormat::Rgb10A2),
            (15, PixelFormat::Rg11B10F),
        ] {
            assert_eq!(PixelFormat::from_id(id), Some(format), "id {id}");
            assert_eq!(format.id(), id, "format {format:?}");
        }
        for id in [5u16, 6, 7, 16] {
            assert_eq!(PixelFormat::from_id(id), None, "id {id}");
        }
        // The legacy formats carry their FourCC; the DXGI-mapped ones write
        // DX10; Argb8 writes masks instead.
        for (format, fourcc) in [
            (PixelFormat::Bc1, *b"DXT1"),
            (PixelFormat::Bc2, *b"DXT3"),
            (PixelFormat::Bc3, *b"DXT5"),
        ] {
            assert_eq!(format.fourcc(), Some(fourcc), "{format:?}");
        }
        assert_eq!(PixelFormat::Argb8.fourcc(), None);
        for format in [
            PixelFormat::R8,
            PixelFormat::Bc4,
            PixelFormat::Bc5,
            PixelFormat::Bc6h,
            PixelFormat::Bc7,
            PixelFormat::Rgba16F,
            PixelFormat::Rgba32F,
            PixelFormat::Rgb10A2,
            PixelFormat::Rg11B10F,
        ] {
            assert_eq!(format.fourcc(), Some(*b"DX10"), "{format:?}");
        }
        // BC4U is DirectXTex's BC4_UNORM spelling, read alongside ATI1.
        assert_eq!(dds::fourcc_format(b"BC4U"), Some(PixelFormat::Bc4));
    }

    #[test]
    fn bc2_converts_with_the_dxt3_fourcc() {
        // The BC3 fixture with its pixel-format id patched 4 -> 3: the same
        // block size, so only the FourCC differs in the DDS.
        let mut ftex = BC3_NRM.to_vec();
        ftex[8..10].copy_from_slice(&3u16.to_le_bytes());
        let mut expected = BC3_NRM_DDS.to_vec();
        expected[84..88].copy_from_slice(b"DXT3");
        assert_eq!(ftex_to_dds(&ftex).unwrap(), expected);
    }

    #[test]
    fn volume_texture_round_trips_through_the_reference_layout() {
        // A 4x4x4 R16G16B16A16_FLOAT volume texture, converted to FTEX and
        // back by the reference implementation.
        assert_eq!(ftex_to_dds(VOLUME).unwrap(), VOLUME_DDS);

        let ours = dds_to_ftex(VOLUME_DDS, ColorSpace::Linear).unwrap();
        assert_eq!(&ours[..64], &VOLUME[..64]);
        // Same mip count -> same number of 16-byte records; uncompressed
        // size, index, ftexs and chunk count match the reference's records.
        let mip_count = usize::from(info(VOLUME).unwrap().mipmaps);
        for i in 0..mip_count {
            let ours_rec = &ours[64 + 16 * i..64 + 16 * i + 16];
            let pft_rec = &VOLUME[64 + 16 * i..64 + 16 * i + 16];
            assert_eq!(
                &ours_rec[4..8],
                &pft_rec[4..8],
                "uncompressed size, mip {i}"
            );
            assert_eq!(
                &ours_rec[12..16],
                &pft_rec[12..16],
                "index/ftexs/chunks, mip {i}"
            );
        }
        assert_eq!(ftex_to_dds(&ours).unwrap(), VOLUME_DDS);
    }

    #[test]
    fn dds_to_ftex_rejects_partial_cube_and_cube_volume() {
        let mut dds = BC1_DDS.to_vec();
        // The cube-map bit plus only one face bit: an incomplete cube.
        dds[112..116].copy_from_slice(&(0x200u32 | 0x400).to_le_bytes());
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("incomplete cube map"))
        ));
        // All six faces plus the volume bit and a depth above 1.
        dds[112..116].copy_from_slice(&(0xfe00u32 | 0x200000).to_le_bytes());
        dds[24..28].copy_from_slice(&2u32.to_le_bytes());
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("cube map with volume depth"))
        ));
        // Without the volume bit the depth field is ignored: a DDS declaring
        // depth 0 still produces FTEX depth 1.
        let mut flat = BC1_DDS.to_vec();
        flat[24..28].copy_from_slice(&0u32.to_le_bytes());
        let ftex = dds_to_ftex(&flat, ColorSpace::Linear).unwrap();
        assert_eq!(info(&ftex).unwrap().depth, 1);
    }

    #[test]
    fn ftex_version_follows_the_pixel_format_id() {
        // Format ids above 4 write version 2.04, the legacy formats 2.03.
        let bc7_dds = ftex_to_dds(BC7).unwrap();
        let ftex = dds_to_ftex(&bc7_dds, ColorSpace::Linear).unwrap();
        assert!((info(&ftex).unwrap().version - 2.04).abs() < 0.001);
        let ftex = dds_to_ftex(BC1_DDS, ColorSpace::Linear).unwrap();
        assert!((info(&ftex).unwrap().version - 2.03).abs() < 0.001);
    }

    /// A 16-byte piece whose level-3 zlib stream is also exactly 16 bytes:
    /// the case `encode_image` must store raw, because readers take equal
    /// sizes to mean "stored". Found by scanning generated pieces with a
    /// varying number of zero bytes, which sweeps the compressed size.
    fn piece_with_equal_sized_zlib() -> [u8; 16] {
        use std::io::Write;
        (0u64..)
            .flat_map(|seed| {
                (0..16).map(move |zeros| {
                    std::array::from_fn::<u8, 16, _>(|i| {
                        if i < zeros {
                            0
                        } else {
                            (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (i * 4 % 24)) as u8
                        }
                    })
                })
            })
            .find(|piece| {
                let mut encoder =
                    flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(3));
                encoder.write_all(piece).unwrap();
                encoder.finish().unwrap().len() == piece.len()
            })
            .expect("some 16-byte piece compresses to exactly 16 bytes")
    }

    #[test]
    fn a_chunk_whose_zlib_stream_matches_its_size_stores_raw() {
        let piece = piece_with_equal_sized_zlib();
        // A 4x4 BC3 mip is exactly 16 bytes: one chunk.
        let mut dds = dds::header_bytes(PixelFormat::Bc3, 4, 4, 1);
        dds.extend_from_slice(&piece);
        let ftex = dds_to_ftex(&dds, ColorSpace::Normal).unwrap();
        // The single mip record points at the frame, which opens with its
        // one chunk record: stored size equal to the piece size means raw.
        let record = &ftex[64..80];
        let offset = u32::from_le_bytes(record[0..4].try_into().unwrap()) as usize;
        let chunk = &ftex[offset..offset + 8];
        assert_eq!(u16::from_le_bytes(chunk[0..2].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(chunk[2..4].try_into().unwrap()), 16);
        assert_eq!(&ftex[offset + 8..offset + 24], &piece[..]);
        assert_eq!(ftex_to_dds(&ftex).unwrap(), dds);
    }

    #[test]
    fn ftex_header_variants_error() {
        // A cube map cannot carry depth.
        let mut cube = CUBE.to_vec();
        cube[14..16].copy_from_slice(&2u16.to_le_bytes());
        assert!(matches!(
            ftex_to_dds(&cube),
            Err(FtexError::UnsupportedVariant("cube map with depth > 1"))
        ));
        // ftexs-linked textures are not read.
        let mut linked = BC1.to_vec();
        linked[32] = 1; // ftexs_count
        assert!(matches!(
            ftex_to_dds(&linked),
            Err(FtexError::UnsupportedVariant("ftexs count > 0"))
        ));
    }

    #[test]
    fn a_frame_record_ftexs_number_is_not_read() {
        // A member's boots texture stores `ftexs` number 1 in its one frame
        // record, with no `ftexs` file counted and the frame in the `.ftex`.
        let mut numbered = BC1.to_vec();
        numbered[64 + 13] = 1; // the first frame record's ftexs number
        assert_eq!(ftex_to_dds(&numbered).unwrap(), BC1_DDS);
    }

    #[test]
    fn chunkless_frames_convert() {
        // Frames stored raw (chunk count 0, compressed size 0) and as a
        // single zlib stream (chunk count 0, compressed size > 0).
        assert_eq!(ftex_to_dds(RAW_FRAMES).unwrap(), BC1_DDS);
        assert_eq!(ftex_to_dds(SINGLE_ZLIB).unwrap(), BC1_DDS);
    }

    #[test]
    fn a_chunk_past_the_filled_frame_is_not_read() {
        // BC1's first frame gets one extra chunk record, dangling past the
        // end of the file; the frame's own chunks already fill it, so the
        // dangling record is never consulted.
        let record = |index: usize| &BC1[64 + 16 * index..80 + 16 * index];
        let frame_offset =
            |index: usize| u32::from_le_bytes(record(index)[..4].try_into().unwrap()) as usize;
        // Konami stores the frames smallest-first: the end of each frame is
        // the next offset in sorted order (or the end of the file).
        let mut offsets: Vec<usize> = (0..3).map(&frame_offset).collect();
        offsets.sort_unstable();
        let end = |start: usize| {
            offsets
                .iter()
                .copied()
                .find(|offset| *offset > start)
                .unwrap_or(BC1.len())
        };
        let frames: Vec<&[u8]> = (0..3)
            .map(|index| &BC1[frame_offset(index)..end(frame_offset(index))])
            .collect();
        let chunk_count = u16::from_le_bytes(record(0)[14..16].try_into().unwrap()) as usize;

        let mut ftex = BC1[..64].to_vec();
        let mut position = (64 + 3 * 16) as u32;
        for index in 0..3 {
            let mut patched = record(index).to_vec();
            patched[..4].copy_from_slice(&position.to_le_bytes());
            if index == 0 {
                patched[14..16].copy_from_slice(&((chunk_count as u16 + 1).to_le_bytes()));
                // The frame blob grew by the record's eight bytes.
                let size = u32::from_le_bytes(patched[8..12].try_into().unwrap()) + 8;
                patched[8..12].copy_from_slice(&size.to_le_bytes());
                position += frames[0].len() as u32 + 8;
            } else {
                position += frames[index].len() as u32;
            }
            ftex.extend_from_slice(&patched);
        }
        // The widened chunk table shifts every stored offset by a record.
        let mut table = frames[0][..8 * chunk_count].to_vec();
        for index in 0..chunk_count {
            let offset =
                u32::from_le_bytes(table[8 * index + 4..8 * index + 8].try_into().unwrap()) + 8;
            table[8 * index + 4..8 * index + 8].copy_from_slice(&offset.to_le_bytes());
        }
        ftex.extend_from_slice(&table);
        ftex.extend_from_slice(&8u16.to_le_bytes()); // dangling compressed size
        ftex.extend_from_slice(&8u16.to_le_bytes()); // dangling uncompressed size
        ftex.extend_from_slice(&0x1000000u32.to_le_bytes()); // dangling offset
        ftex.extend_from_slice(&frames[0][8 * chunk_count..]);
        ftex.extend_from_slice(frames[1]);
        ftex.extend_from_slice(frames[2]);

        assert_eq!(ftex_to_dds(&ftex).unwrap(), BC1_DDS);
    }

    #[test]
    fn a_single_zlib_frame_inflates_only_to_its_expected_size() {
        use std::io::Write as _;
        // One mip stored as a single zlib stream that inflates to a
        // megabyte, far past the 128-byte BC1 mip it describes. The stream
        // is cut after the bytes the frame needs, so only a bounded
        // inflate can finish.
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(3));
        encoder.write_all(&[0xABu8; 1 << 20]).unwrap();
        let mut stream = encoder.finish().unwrap();
        stream.truncate(stream.len() / 2);

        let mut ftex = BC1[..64].to_vec();
        ftex[16] = 1; // one mip level
        ftex.extend_from_slice(&80u32.to_le_bytes()); // frame offset
        ftex.extend_from_slice(&128u32.to_le_bytes()); // uncompressed size
        ftex.extend_from_slice(&(stream.len() as u32).to_le_bytes()); // compressed size
        ftex.extend_from_slice(&[0u8, 0]); // mip index, ftexs number
        ftex.extend_from_slice(&0u16.to_le_bytes()); // chunk count: one stream
        ftex.extend_from_slice(&stream);

        let dds = ftex_to_dds(&ftex).unwrap();
        assert_eq!(dds.len(), 128 + 128);
        assert_eq!(dds[128..].to_vec(), vec![0xABu8; 128]);
    }

    #[test]
    fn a_chunk_inflates_only_the_bytes_the_frame_needs() {
        use std::io::Write as _;
        // The frame's first raw chunk leaves four bytes; the second chunk's
        // stream is cut after the first bytes it inflates, so only an
        // inflate bounded to the bytes still needed can finish.
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(3));
        let content: Vec<u8> = (0..512u16).map(|i| (i % 256) as u8).collect();
        encoder.write_all(&content).unwrap();
        let mut stream = encoder.finish().unwrap();
        stream.truncate(stream.len() / 2);

        let mut ftex = BC1[..64].to_vec();
        ftex[16] = 1; // one mip level
        ftex.extend_from_slice(&80u32.to_le_bytes()); // frame offset
        ftex.extend_from_slice(&128u32.to_le_bytes()); // uncompressed size
        // The frame's stored extent: two chunk records, the raw piece
        // and the stream.
        ftex.extend_from_slice(&((16 + 124 + stream.len()) as u32).to_le_bytes());
        ftex.extend_from_slice(&[0u8, 0]); // mip index, ftexs number
        ftex.extend_from_slice(&2u16.to_le_bytes()); // chunk count
        // Chunk records: a raw 124-byte piece, then the broken stream.
        ftex.extend_from_slice(&124u16.to_le_bytes()); // stored
        ftex.extend_from_slice(&124u16.to_le_bytes()); // uncompressed
        ftex.extend_from_slice(&16u32.to_le_bytes()); // after the two records
        ftex.extend_from_slice(&(stream.len() as u16).to_le_bytes());
        ftex.extend_from_slice(&512u16.to_le_bytes());
        ftex.extend_from_slice(&140u32.to_le_bytes()); // after the raw piece
        ftex.extend_from_slice(&[0xEEu8; 124]);
        ftex.extend_from_slice(&stream);

        let dds = ftex_to_dds(&ftex).unwrap();
        assert_eq!(
            dds[128..].to_vec(),
            [&[0xEEu8; 124][..], &content[..4][..]].concat()
        );
    }

    #[test]
    fn a_raw_frame_record_declaring_more_than_its_mip_is_refused() {
        // The first frame's record declares an uncompressed size past the
        // end of the file, then one byte past its mip's 128; a record that
        // says more than its mip holds is a damaged file, refused before
        // any frame is read.
        for declared in [0x1000000u32, 129] {
            let mut ftex = RAW_FRAMES.to_vec();
            ftex[68..72].copy_from_slice(&declared.to_le_bytes());
            assert!(
                matches!(
                    ftex_to_dds(&ftex),
                    Err(FtexError::UnsupportedVariant(
                        "a mip's recorded size does not match the header"
                    ))
                ),
                "{declared}"
            );
        }
    }

    #[test]
    fn a_frame_shorter_than_its_mip_by_more_than_the_slack_is_refused() {
        // The records' sizes are right in each, and one damaged byte leaves
        // the first mip's frame short of its size: a chunk count of 1 for 2,
        // a first chunk whose two sizes read 0, and a chunk of 128 bytes
        // that reads as a raw one of 12.
        for (ftex, offset, undamaged, damaged) in [
            (BC7, 78, 0x02, 0x01),
            (BC7, 704, 0xa8, 0x00),
            (BC1, 162, 0x80, 0x0c),
        ] {
            assert_eq!(ftex[offset], undamaged, "offset {offset}");
            let mut bytes = ftex.to_vec();
            bytes[offset] = damaged;
            assert!(
                matches!(
                    ftex_to_dds(&bytes),
                    Err(FtexError::UnsupportedVariant(
                        "a mip's frame is shorter than its size"
                    ))
                ),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn a_chunked_frame_is_measured_against_its_mip_and_not_its_record() {
        // One 128-byte mip whose record says `recorded` bytes and whose one
        // chunk holds `held`.
        let ftex = |recorded: u32, held: u16| {
            let mut ftex = BC1[..64].to_vec();
            ftex[16] = 1; // one mip level
            ftex.extend_from_slice(&80u32.to_le_bytes()); // frame offset
            ftex.extend_from_slice(&recorded.to_le_bytes());
            ftex.extend_from_slice(&(8 + u32::from(held)).to_le_bytes());
            ftex.extend_from_slice(&[0u8, 0]); // mip index, ftexs number
            ftex.extend_from_slice(&1u16.to_le_bytes()); // chunk count
            ftex.extend_from_slice(&held.to_le_bytes()); // stored
            ftex.extend_from_slice(&held.to_le_bytes()); // uncompressed
            ftex.extend_from_slice(&8u32.to_le_bytes()); // after the record
            ftex.extend_from_slice(&vec![0xEEu8; usize::from(held)]);
            ftex
        };
        // Some real files' records say more than their frames hold: short of
        // the mip by the slack, one is padded.
        assert_eq!(
            ftex_to_dds(&ftex(128, 64)).unwrap()[128..],
            [[0xEEu8; 64], [0; 64]].concat()
        );
        // One byte less is refused, although it is within the slack of what
        // its record says.
        assert!(matches!(
            ftex_to_dds(&ftex(100, 63)),
            Err(FtexError::UnsupportedVariant(
                "a mip's frame is shorter than its size"
            ))
        ));
    }

    #[test]
    fn a_record_short_of_its_mip_by_up_to_the_slack_is_padded() {
        // The first record declares its mip's 128 bytes. Short by the
        // 64-byte slack it still converts — the frame's last 64 bytes are
        // zeros, which the padding restores — and short by one more it is
        // refused, by the record's own check and not by the frame's length.
        assert_eq!(
            u32::from_le_bytes(RAW_FRAMES[68..72].try_into().unwrap()),
            128
        );
        let mut ftex = RAW_FRAMES.to_vec();
        ftex[68..72].copy_from_slice(&64u32.to_le_bytes());
        assert_eq!(ftex_to_dds(&ftex).unwrap(), BC1_DDS);
        ftex[68..72].copy_from_slice(&63u32.to_le_bytes());
        assert!(matches!(
            ftex_to_dds(&ftex),
            Err(FtexError::UnsupportedVariant(
                "a mip's recorded size does not match the header"
            ))
        ));
    }

    #[test]
    fn a_mip_recorded_as_a_byte_a_pixel_is_padded_to_its_blocks() {
        // A real 1280x1280 BC3 ball texture records its 10x10 mip as 100
        // bytes, where its nine blocks take 144: the slack is not for the
        // smallest mips alone.
        let mut ftex = BC3_NRM[..64].to_vec();
        ftex[10..12].copy_from_slice(&10u16.to_le_bytes()); // width
        ftex[12..14].copy_from_slice(&10u16.to_le_bytes()); // height
        ftex[16] = 1; // one mip level
        ftex.extend_from_slice(&80u32.to_le_bytes()); // frame offset
        ftex.extend_from_slice(&100u32.to_le_bytes()); // uncompressed size
        ftex.extend_from_slice(&0u32.to_le_bytes()); // not compressed
        ftex.extend_from_slice(&[0u8, 0]); // mip index, ftexs number
        ftex.extend_from_slice(&0u16.to_le_bytes()); // chunk count: a raw frame
        ftex.extend_from_slice(&[0xEEu8; 100]);
        assert_eq!(info(&ftex).unwrap().format, PixelFormat::Bc3);
        assert_eq!(
            ftex_to_dds(&ftex).unwrap()[128..],
            [&[0xEEu8; 100][..], &[0; 44]].concat()
        );
    }

    #[test]
    fn a_damaged_size_byte_is_refused_or_converts_to_the_same_frames() {
        // Bytes 10 to 15 are the header's width, height and depth, u16
        // each, 78 and 79 the first mip's chunk count, and 704 and 712 open
        // its two chunks' records, whose first four bytes are the stored
        // and the uncompressed size; every other value must be refused or
        // convert to the same frames.
        let undamaged = ftex_to_dds(BC7).unwrap();
        // Premise: the payload is the records' sizes summed, under the
        // 148-byte DDS header (128 plus the DX10 extension's 20).
        let payload: usize = (0..9)
            .map(|index| {
                let at = 64 + 16 * index + 4;
                u32::from_le_bytes(BC7[at..at + 4].try_into().unwrap()) as usize
            })
            .sum();
        assert_eq!(undamaged.len(), 148 + payload);
        for offset in (10..16).chain(78..80).chain(704..708).chain(712..716) {
            for value in 0..=255u8 {
                if value == BC7[offset] {
                    continue;
                }
                let mut bytes = BC7.to_vec();
                bytes[offset] = value;
                match ftex_to_dds(&bytes) {
                    Err(_) => {}
                    Ok(dds) => {
                        assert_eq!(dds.len(), undamaged.len(), "offset {offset} value {value}");
                        assert_eq!(
                            dds[148..],
                            undamaged[148..],
                            "offset {offset} value {value}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_side_damaged_within_its_blocks_converts_to_the_same_frames() {
        // The sweep's other half: a width, height or depth byte changed so
        // that every mip keeps its block count still converts, to the same
        // frames. Depth 0 reads as 1.
        assert_eq!(info(BC7).unwrap().height, 128);
        assert_eq!(info(BC1).unwrap().width, 16);
        for (ftex, offset, values) in [
            (BC7, 12, &[125u16, 126, 127][..]),
            (BC7, 14, &[0][..]),
            (BC1, 10, &[13, 14, 15][..]),
        ] {
            let undamaged = ftex_to_dds(ftex).unwrap();
            let tex = info(ftex).unwrap();
            let payload_len: usize = (0..u32::from(tex.mipmaps))
                .map(|mip| {
                    let (width, height) = (u32::from(tex.width), u32::from(tex.height));
                    mip_size(tex.format, width, height, 1, mip)
                })
                .sum();
            let payload = &undamaged[undamaged.len() - payload_len..];
            for value in values {
                let mut bytes = ftex.to_vec();
                bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
                let dds = ftex_to_dds(&bytes).unwrap();
                assert_eq!(dds.len(), undamaged.len(), "offset {offset} value {value}");
                assert_eq!(
                    &dds[dds.len() - payload_len..],
                    payload,
                    "offset {offset} value {value}"
                );
            }
        }
    }

    #[test]
    fn a_zero_width_or_height_is_refused() {
        // The 1x1 logo converts undamaged; a zero side is refused in the
        // header, before any mip is read.
        assert!(ftex_to_dds(LOGO).is_ok());
        for offset in [10usize, 12] {
            let mut bytes = LOGO.to_vec();
            bytes[offset..offset + 2].copy_from_slice(&0u16.to_le_bytes());
            assert!(
                matches!(ftex_to_dds(&bytes), Err(FtexError::UnsupportedVariant(_))),
                "offset {offset}"
            );
            assert!(
                matches!(info(&bytes), Err(FtexError::UnsupportedVariant(_))),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn a_chunk_ending_past_its_frame_is_refused() {
        // Mip 0's record says 32 compressed bytes; its one chunk record
        // at byte 160 says 12 compressed and 128 uncompressed, at 8 bytes
        // into the frame. A stored size of 128 ends past the record's 32,
        // and so does one of 25, but only with the 8 before it.
        assert!(ftex_to_dds(BC1).is_ok());
        assert_eq!(BC1[160], 0x0c);
        for stored in [0x80, 25] {
            let mut bytes = BC1.to_vec();
            bytes[160] = stored;
            assert!(
                matches!(
                    ftex_to_dds(&bytes),
                    Err(FtexError::UnsupportedVariant(
                        "a chunk reads past its frame"
                    ))
                ),
                "{stored}"
            );
        }
    }

    #[test]
    fn dds_to_ftex_rejects_a_row_pitch_past_the_tight_row() {
        // A 2x2 DX10 R8 source declaring pitch 4 when its tight row is 2:
        // the padding would land in the pixels, and FTEX has no pitch
        // field to carry it.
        let mut dds = Vec::new();
        dds.extend_from_slice(b"DDS ");
        dds.extend_from_slice(&124u32.to_le_bytes());
        dds.extend_from_slice(&(0x1u32 | 0x2 | 0x4 | 0x8 | 0x1000).to_le_bytes());
        dds.extend_from_slice(&2u32.to_le_bytes()); // height
        dds.extend_from_slice(&2u32.to_le_bytes()); // width
        dds.extend_from_slice(&4u32.to_le_bytes()); // declared pitch
        dds.extend_from_slice(&0u32.to_le_bytes()); // depth
        dds.extend_from_slice(&1u32.to_le_bytes()); // mipmaps
        dds.extend_from_slice(&[0u8; 44]);
        dds.extend_from_slice(&32u32.to_le_bytes()); // pixel format size
        dds.extend_from_slice(&0x4u32.to_le_bytes()); // DDPF_FOURCC
        dds.extend_from_slice(b"DX10");
        dds.extend_from_slice(&[0u8; 20]); // bit count and masks
        dds.extend_from_slice(&0x1000u32.to_le_bytes()); // caps1: texture
        dds.extend_from_slice(&[0u8; 16]);
        dds.extend_from_slice(&61u32.to_le_bytes()); // DXGI R8_UNORM
        dds.extend_from_slice(&3u32.to_le_bytes()); // 2D
        dds.extend_from_slice(&0u32.to_le_bytes()); // misc flags
        dds.extend_from_slice(&1u32.to_le_bytes()); // array size
        dds.extend_from_slice(&0u32.to_le_bytes()); // misc flags 2
        // Two rows padded to four bytes.
        dds.extend_from_slice(&[10, 20, 0, 0, 30, 40, 0, 0]);
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("padded rows"))
        ));
        // Without DDSD_PITCH the field is a linear size, not a row pitch:
        // the same header converts.
        dds[8..12].copy_from_slice(&(0x1u32 | 0x2 | 0x4 | 0x1000).to_le_bytes());
        assert!(dds_to_ftex(&dds, ColorSpace::Linear).is_ok());
    }

    #[test]
    fn dds_to_ftex_rejects_a_padded_float_row() {
        // A 1x2 DX10 R16G16B16A16_FLOAT source declaring pitch 16 when its
        // tight row is 8: pixel-stored formats have a tight row pitch too.
        let mut dds = Vec::new();
        dds.extend_from_slice(b"DDS ");
        dds.extend_from_slice(&124u32.to_le_bytes());
        dds.extend_from_slice(&(0x1u32 | 0x2 | 0x4 | 0x8 | 0x1000).to_le_bytes());
        dds.extend_from_slice(&2u32.to_le_bytes()); // height
        dds.extend_from_slice(&1u32.to_le_bytes()); // width
        dds.extend_from_slice(&16u32.to_le_bytes()); // declared pitch
        dds.extend_from_slice(&0u32.to_le_bytes()); // depth
        dds.extend_from_slice(&1u32.to_le_bytes()); // mipmaps
        dds.extend_from_slice(&[0u8; 44]);
        dds.extend_from_slice(&32u32.to_le_bytes()); // pixel format size
        dds.extend_from_slice(&0x4u32.to_le_bytes()); // DDPF_FOURCC
        dds.extend_from_slice(b"DX10");
        dds.extend_from_slice(&[0u8; 20]); // bit count and masks
        dds.extend_from_slice(&0x1000u32.to_le_bytes()); // caps1: texture
        dds.extend_from_slice(&[0u8; 16]);
        dds.extend_from_slice(&10u32.to_le_bytes()); // DXGI R16G16B16A16_FLOAT
        dds.extend_from_slice(&3u32.to_le_bytes()); // 2D
        dds.extend_from_slice(&0u32.to_le_bytes()); // misc flags
        dds.extend_from_slice(&1u32.to_le_bytes()); // array size
        dds.extend_from_slice(&0u32.to_le_bytes()); // misc flags 2
        dds.extend_from_slice(&[0u8; 32]); // two padded rows
        assert!(matches!(
            dds_to_ftex(&dds, ColorSpace::Linear),
            Err(FtexError::UnsupportedDds("padded rows"))
        ));
    }

    #[test]
    fn row_bytes_covers_every_pixel_stored_format() {
        for (pixel, expected) in [
            (PixelFormat::Argb8, Some(12)),
            (PixelFormat::R8, Some(3)),
            (PixelFormat::Rgba16F, Some(24)),
            (PixelFormat::Rgba32F, Some(48)),
            (PixelFormat::Rgb10A2, Some(12)),
            (PixelFormat::Rg11B10F, Some(12)),
            (PixelFormat::Bc1, None),
            (PixelFormat::Bc2, None),
            (PixelFormat::Bc3, None),
            (PixelFormat::Bc4, None),
            (PixelFormat::Bc5, None),
            (PixelFormat::Bc6h, None),
            (PixelFormat::Bc7, None),
        ] {
            assert_eq!(
                dds::DdsPixel::Format(pixel).row_bytes(3),
                expected,
                "{pixel:?}"
            );
        }
        // A mask-described uncompressed layout stores rows as well.
        assert_eq!(
            dds::DdsPixel::Uncompressed {
                bit_count: 24,
                r_mask: 0,
                g_mask: 0,
                b_mask: 0,
                a_mask: 0,
            }
            .row_bytes(3),
            Some(9)
        );
    }

    #[test]
    fn paletted_headers_are_rejected() {
        // DDPF_PALETTEINDEXED8: the pixels index a palette, which the
        // decode has no table to resolve.
        assert!(matches!(
            dds::read_layout(&legacy_dds(0x20, [0; 4], 8, [0; 4])),
            Err(FtexError::UnsupportedDds("paletted"))
        ));
        // A8P8 keeps the palette bit while declaring an alpha channel.
        assert!(matches!(
            dds::read_layout(&legacy_dds(0x21, [0; 4], 16, [0, 0, 0, 0xff00])),
            Err(FtexError::UnsupportedDds("paletted"))
        ));
    }

    #[test]
    fn nvtt1_l8_is_recognized_as_r8() {
        // NVTT v1 writes luminance under the plain RGB flag (DirectXTex's
        // DDSPF_L8_NVTT1); it maps to R8.
        assert_eq!(
            dds::read_layout(&legacy_dds(0x40, [0; 4], 8, [0xff, 0, 0, 0]))
                .unwrap()
                .pixel,
            dds::DdsPixel::Format(PixelFormat::R8)
        );
    }

    #[test]
    fn bump_map_headers_are_rejected() {
        // DDPF_BUMPDUDV (V8U8) and DDPF_BUMPLUMINANCE (L6V5U5) hold signed
        // bump components the unsigned mask decode cannot represent
        // (DirectXTex DDSPF_V8U8 / DDSPF_L6V5U5).
        assert!(matches!(
            dds::read_layout(&legacy_dds(0x80000, [0; 4], 16, [0xff, 0xff00, 0, 0])),
            Err(FtexError::UnsupportedDds("signed bump map"))
        ));
        assert!(matches!(
            dds::read_layout(&legacy_dds(0x40000, [0; 4], 16, [0x1f, 0x3e0, 0xfc00, 0])),
            Err(FtexError::UnsupportedDds("signed bump map"))
        ));
    }

    #[test]
    fn an_l8_header_with_an_undeclared_alpha_mask_still_reads_as_r8() {
        // DirectXTex's LUMINANCE and RGB matches ignore a mask no flag
        // declares (DDS.cpp:234-247,274-279): the gate applies before the
        // classification, not after it.
        let mut dds = include_bytes!("../tests/fixtures/l8_nvtt1.dds").to_vec();
        dds[104..108].copy_from_slice(&0xff000000u32.to_le_bytes()); // a_mask
        assert_eq!(
            dds::read_layout(&dds).unwrap().pixel,
            dds::DdsPixel::Format(PixelFormat::R8)
        );
    }

    #[test]
    fn pixel_format_shortcuts_check_the_bit_count() {
        // DirectXTex matches bit counts before masks (DDS.cpp:222): the
        // canonical ARGB8 masks on a 24-bit pixel fall to the generic
        // layout, and the luminance-flag R8 match is bit-counted like the
        // NVTT branch already is.
        let argb8 = [0xff0000, 0xff00, 0xff, 0xff000000];
        assert_eq!(
            dds::read_layout(&legacy_dds(0x41, [0; 4], 24, argb8))
                .unwrap()
                .pixel,
            dds::DdsPixel::Uncompressed {
                bit_count: 24,
                r_mask: 0xff0000,
                g_mask: 0xff00,
                b_mask: 0xff,
                a_mask: 0xff000000,
            }
        );
        assert_eq!(
            dds::read_layout(&legacy_dds(0x20000, [0; 4], 16, [0xff, 0, 0, 0]))
                .unwrap()
                .pixel,
            dds::DdsPixel::Uncompressed {
                bit_count: 16,
                r_mask: 0xff,
                g_mask: 0,
                b_mask: 0,
                a_mask: 0,
            }
        );
    }

    #[test]
    fn rgb_headers_drop_an_undeclared_alpha_mask() {
        // Without DDPF_ALPHAPIXELS / DDPF_ALPHA the fourth mask declares
        // no channel (DirectXTex's RGB match ignores it, DDS.cpp:274-279).
        assert_eq!(
            dds::read_layout(&legacy_dds(
                0x40,
                [0; 4],
                32,
                [0xff0000, 0xff00, 0xff, 0xff000000]
            ))
            .unwrap()
            .pixel,
            dds::DdsPixel::Uncompressed {
                bit_count: 32,
                r_mask: 0xff0000,
                g_mask: 0xff00,
                b_mask: 0xff,
                a_mask: 0,
            }
        );
        // DDPF_ALPHA alone still carries the mask.
        assert_eq!(
            dds::read_layout(&legacy_dds(0x2, [0; 4], 8, [0, 0, 0, 0xff]))
                .unwrap()
                .pixel,
            dds::DdsPixel::Uncompressed {
                bit_count: 8,
                r_mask: 0,
                g_mask: 0,
                b_mask: 0,
                a_mask: 0xff,
            }
        );
    }

    #[test]
    fn legacy_volume_is_refused_by_the_depth_flag() {
        // DDSD_DEPTH with depth > 1 means volume texture even without the
        // caps2 bit (DirectXTex DDS.cpp:489-494).
        let mut dds = legacy_dds(0x4, *b"DXT1", 0, [0; 4]);
        dds[8..12].copy_from_slice(&0x800000u32.to_le_bytes()); // DDSD_DEPTH
        dds[24..28].copy_from_slice(&2u32.to_le_bytes()); // depth
        assert!(matches!(
            dds::read_layout(&dds),
            Err(FtexError::UnsupportedDds("volume texture"))
        ));
        // Depth 0/1 stays a plain 2D texture.
        dds[24..28].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(
            dds::read_layout(&dds).unwrap().pixel,
            dds::DdsPixel::Format(PixelFormat::Bc1)
        );
        // Without DDSD_DEPTH the depth field is not read at all.
        dds[24..28].copy_from_slice(&2u32.to_le_bytes());
        dds[8..12].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(
            dds::read_layout(&dds).unwrap().pixel,
            dds::DdsPixel::Format(PixelFormat::Bc1)
        );
    }

    #[test]
    fn a_pitch_past_the_header_field_writes_its_max() {
        // The u32 pitch field cannot hold 4 * (1 << 30); the header writes
        // its maximum and readers derive the real size from the dimensions.
        let dds = dds::header_bytes(PixelFormat::Argb8, 1 << 30, 1, 1);
        assert_eq!(
            u32::from_le_bytes(dds[20..24].try_into().unwrap()),
            u32::MAX
        );
    }

    #[test]
    fn a_header_past_the_renderer_limits_is_refused() {
        // Byte 0x000f is the high byte of the header's depth; 0xff makes
        // the texture a volume of over 65,000 slices, past what the
        // renderer's 2048-slice limit accepts.
        let mut bytes = BC7.to_vec();
        bytes[0x000f] = 0xff;
        assert!(matches!(
            ftex_to_dds(&bytes),
            Err(FtexError::UnsupportedVariant(_))
        ));
    }

    #[test]
    fn dimension_limits_hold_on_both_sides_of_the_boundary() {
        // Width at offset 10, height at 12, depth at 14, u16 each.
        let mut bytes = BC7.to_vec();
        bytes[12..14].copy_from_slice(&16384u16.to_le_bytes());
        assert!(info(&bytes).is_ok(), "height 16384");
        bytes[12..14].copy_from_slice(&16385u16.to_le_bytes());
        assert!(
            matches!(info(&bytes), Err(FtexError::UnsupportedVariant(_))),
            "height 16385"
        );

        bytes[12..14].copy_from_slice(&128u16.to_le_bytes());
        bytes[10..12].copy_from_slice(&16384u16.to_le_bytes());
        assert!(info(&bytes).is_ok(), "width 16384");
        bytes[10..12].copy_from_slice(&16385u16.to_le_bytes());
        assert!(
            matches!(info(&bytes), Err(FtexError::UnsupportedVariant(_))),
            "width 16385"
        );

        bytes[10..12].copy_from_slice(&1024u16.to_le_bytes());
        bytes[14..16].copy_from_slice(&2048u16.to_le_bytes());
        assert!(info(&bytes).is_ok(), "depth 2048");
        bytes[14..16].copy_from_slice(&2049u16.to_le_bytes());
        assert!(
            matches!(info(&bytes), Err(FtexError::UnsupportedVariant(_))),
            "depth 2049"
        );
    }
}

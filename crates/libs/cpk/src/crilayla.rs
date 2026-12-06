//! CRILAYLA, CRI's bitstream LZ compression, decode only.
//!
//! Layout: `CRILAYLA` magic (8 bytes), LE u32 compressed-stream payload size,
//! LE u32 offset of the raw prefix, then the bitstream and, at the end, 0x100
//! bytes stored raw. The raw prefix becomes the *first* 0x100 bytes of the
//! output; the bitstream is read from its end backwards, MSB-first, and fills
//! the rest of the output backwards too. There is no compressor here because
//! the legacy tools never produce CRILAYLA.

use crate::CpkError;

const PREFIX_LEN: usize = 0x100;

/// Inflates a CRILAYLA buffer to its payload; `expected_len` is the
/// uncompressed size the archive's `ExtractSize` declared for it.
///
/// # Errors
/// [`CpkError::Crilayla`] when the magic is wrong, the buffer is too short for
/// the header plus prefix, the declared payload size does not match
/// `expected_len`, or the bitstream runs out (or a back-reference points
/// outside the output) before the payload is full.
pub(crate) fn decompress(bytes: &[u8], expected_len: usize) -> Result<Vec<u8>, CpkError> {
    if bytes.len() < 16 || bytes[..8] != *b"CRILAYLA" {
        return Err(CpkError::Crilayla("bad magic"));
    }
    let payload_size = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or([0; 4])) as usize;
    if PREFIX_LEN.checked_add(payload_size) != Some(expected_len) {
        return Err(CpkError::Crilayla("declared size differs from the entry's"));
    }
    let prefix_offset = u32::from_le_bytes(bytes[12..16].try_into().unwrap_or([0; 4])) as usize;
    let prefix_start = 0x10usize
        .checked_add(prefix_offset)
        .ok_or(CpkError::Crilayla("buffer too short"))?;
    let prefix_end = prefix_start
        .checked_add(PREFIX_LEN)
        .ok_or(CpkError::Crilayla("buffer too short"))?;
    if prefix_end > bytes.len() {
        return Err(CpkError::Crilayla("buffer too short"));
    }
    let prefix = &bytes[prefix_start..prefix_end];
    let mut stream = ReverseBits::new(&bytes[0x10..prefix_start]);

    let mut payload = vec![0u8; payload_size];
    let mut written = 0usize;
    while written < payload.len() {
        if stream.read(1)? == 1 {
            // Back-reference into the already-written tail of the output.
            let offset = stream.read(13)? as usize + 3;
            let mut length = 3usize;
            for chunk_bits in [2u32, 3, 5].into_iter().chain(std::iter::repeat(8)) {
                let chunk = stream.read(chunk_bits)? as usize;
                length += chunk;
                if chunk + 1 != 1 << chunk_bits {
                    break;
                }
            }
            for _ in 0..length {
                let at = payload
                    .len()
                    .checked_sub(written + 1)
                    .ok_or(CpkError::Crilayla("back-reference out of range"))?;
                let source = at + offset;
                if source >= payload.len() {
                    return Err(CpkError::Crilayla("back-reference out of range"));
                }
                payload[at] = payload[source];
                written += 1;
            }
        } else {
            let byte = stream.read(8)? as u8;
            let at = payload.len() - written - 1;
            payload[at] = byte;
            written += 1;
        }
    }

    let mut output = Vec::with_capacity(PREFIX_LEN + payload.len());
    output.extend_from_slice(prefix);
    output.extend_from_slice(&payload);
    Ok(output)
}

/// MSB-first bits taken from the buffer's end backwards.
struct ReverseBits<'a> {
    bytes: &'a [u8],
    index: usize,
    pooled: u64,
    pooled_count: u32,
}

impl<'a> ReverseBits<'a> {
    fn new(bytes: &'a [u8]) -> ReverseBits<'a> {
        ReverseBits {
            bytes,
            index: 0,
            pooled: 0,
            pooled_count: 0,
        }
    }

    fn read(&mut self, bits: u32) -> Result<u64, CpkError> {
        while self.pooled_count < bits {
            if self.index >= self.bytes.len() {
                return Err(CpkError::Crilayla("bitstream exhausted"));
            }
            self.pooled =
                (self.pooled << 8) | u64::from(self.bytes[self.bytes.len() - self.index - 1]);
            self.pooled_count += 8;
            self.index += 1;
        }
        let result = self.pooled >> (self.pooled_count - bits);
        self.pooled_count -= bits;
        self.pooled &= (1 << self.pooled_count) - 1;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixtures_decompress_to_the_expected_payloads() {
        let packed = include_bytes!("../tests/fixtures/crilayla/settings_json.crilayla");
        let plain = include_bytes!("../tests/fixtures/crilayla/settings_json.bin");
        assert_eq!(decompress(packed, plain.len()).unwrap(), plain);

        let packed = include_bytes!("../tests/fixtures/crilayla/symbol_816_dds.crilayla");
        let plain = include_bytes!("../tests/fixtures/crilayla/symbol_816_dds.bin");
        assert_eq!(decompress(packed, plain.len()).unwrap(), plain);
    }

    #[test]
    fn handbuilt_streams_decode() {
        let prefix: Vec<u8> = (0u8..=255).collect();

        // Eight literals: the shortest stream that decodes anything.
        let mut expected = prefix.clone();
        expected.extend_from_slice(b"ABCDEFGH");
        let packed = include_bytes!("../tests/fixtures/crilayla/handbuilt_literals.crilayla");
        assert_eq!(decompress(packed, expected.len()).unwrap(), expected);

        // Three literals, then one back-reference (offset 3, length 6).
        let mut expected = prefix.clone();
        expected.extend_from_slice(b"xyzxyzxyz");
        let packed = include_bytes!("../tests/fixtures/crilayla/handbuilt_backref.crilayla");
        assert_eq!(decompress(packed, expected.len()).unwrap(), expected);

        // Three literals, then one run of 47 whose length carries through the
        // 2/3/5/8-bit chunks.
        let mut expected = prefix;
        expected.extend_from_slice(&[b'a'; 50]);
        let packed = include_bytes!("../tests/fixtures/crilayla/handbuilt_chained.crilayla");
        assert_eq!(decompress(packed, expected.len()).unwrap(), expected);
    }

    #[test]
    fn malformed_input_errors() {
        assert!(matches!(
            decompress(b"not-crilayla", 0),
            Err(CpkError::Crilayla("bad magic"))
        ));
        // Valid magic but too short for the header: an error, not a panic.
        assert!(decompress(b"CRILAYLA\0\0", 0).is_err());
        let wrong_magic = [0xAAu8; 24];
        assert!(matches!(
            decompress(&wrong_magic, 0),
            Err(CpkError::Crilayla("bad magic"))
        ));
        let header_only = *b"CRILAYLA\0\0\0\0\0\0\0\0";
        assert!(matches!(
            decompress(&header_only, PREFIX_LEN),
            Err(CpkError::Crilayla("buffer too short"))
        ));
        let packed = include_bytes!("../tests/fixtures/crilayla/settings_json.crilayla");
        assert!(matches!(
            decompress(&packed[..200], 1614),
            Err(CpkError::Crilayla("buffer too short"))
        ));
        assert!(matches!(
            decompress(packed, 1613),
            Err(CpkError::Crilayla("declared size differs from the entry's"))
        ));
    }

    /// A CRILAYLA buffer whose header declares `payload_size` bytes of
    /// output beyond the raw prefix, whose bitstream yields `fields` in
    /// decode order (each a value read `bits` wide, MSB first), and whose
    /// raw prefix is zeroed.
    fn stream_buffer(payload_size: u32, fields: &[(u64, u32)]) -> Vec<u8> {
        let mut stream = Vec::new();
        let mut pooled = 0u64;
        let mut pooled_bits = 0u32;
        for &(value, bits) in fields {
            for shift in (0..bits).rev() {
                pooled = (pooled << 1) | ((value >> shift) & 1);
                pooled_bits += 1;
                if pooled_bits == 8 {
                    stream.push(pooled as u8);
                    pooled = 0;
                    pooled_bits = 0;
                }
            }
        }
        if pooled_bits > 0 {
            stream.push((pooled << (8 - pooled_bits)) as u8);
        }
        // The decoder takes the stream's last byte first.
        stream.reverse();

        let mut buffer = Vec::new();
        buffer.extend_from_slice(b"CRILAYLA");
        buffer.extend_from_slice(&payload_size.to_le_bytes());
        buffer.extend_from_slice(&(stream.len() as u32).to_le_bytes());
        buffer.extend_from_slice(&stream);
        buffer.resize(0x10 + stream.len() + PREFIX_LEN, 0);
        buffer
    }

    #[test]
    fn a_bitstream_that_ends_early_is_an_error() {
        // One literal flag, then fewer than eight bits left for the
        // literal's byte.
        let buffer = stream_buffer(1, &[(0, 1)]);
        assert!(matches!(
            decompress(&buffer, PREFIX_LEN + 1),
            Err(CpkError::Crilayla("bitstream exhausted"))
        ));
    }

    /// Three literals, then a length-3 back-reference whose 13-bit offset
    /// field is `offset_field` (the offset is the field plus 3).
    fn back_reference_after_three_literals(payload_size: u32, offset_field: u64) -> Vec<u8> {
        stream_buffer(
            payload_size,
            &[
                (0, 1),
                (0xAA, 8),
                (0, 1),
                (0xBB, 8),
                (0, 1),
                (0xCC, 8),
                (1, 1),
                (offset_field, 13),
                (0, 2),
            ],
        )
    }

    #[test]
    fn a_back_reference_past_the_payload_is_an_error() {
        // The literals fill 3 of the 4 payload bytes; the back-reference
        // (offset 3) asks for two more.
        let buffer = back_reference_after_three_literals(4, 0);
        assert!(matches!(
            decompress(&buffer, PREFIX_LEN + 4),
            Err(CpkError::Crilayla("back-reference out of range"))
        ));
    }

    #[test]
    fn a_back_reference_past_the_written_output_is_an_error() {
        // The 6 payload bytes have room for the back-reference, but its
        // offset 4 reaches past the three written bytes.
        let buffer = back_reference_after_three_literals(6, 1);
        assert!(matches!(
            decompress(&buffer, PREFIX_LEN + 6),
            Err(CpkError::Crilayla("back-reference out of range"))
        ));
    }
}

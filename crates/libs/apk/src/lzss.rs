//! The LZSS compression of a pack's texture records.
//!
//! A stream is groups of one flag byte and up to eight items, the flags read
//! from the lowest bit: 1 is a literal byte, 0 a two-byte reference to 3 to 18
//! bytes of a 4,096-byte ring. The ring starts as zeros and is written from
//! position 4,078, every output byte going into it.

const RING_LEN: usize = 4096;
const RING_START: usize = 4078;

/// Decodes `stream` up to `len` bytes, returning fewer when the stream ends
/// first. Decoding stops at `len`, not at the stream's end, because a stream
/// may hold a byte more than its content needs.
pub(crate) fn decode(stream: &[u8], len: usize) -> Vec<u8> {
    let mut ring = [0u8; RING_LEN];
    let mut at = RING_START;
    let mut output = Vec::with_capacity(len);
    let mut input = stream.iter().copied();
    while output.len() < len {
        let Some(flags) = input.next() else {
            return output;
        };
        for bit in 0..8 {
            if output.len() == len {
                break;
            }
            if flags >> bit & 1 == 1 {
                let Some(byte) = input.next() else {
                    return output;
                };
                output.push(byte);
                ring[at] = byte;
                at = (at + 1) % RING_LEN;
                continue;
            }
            let (Some(low), Some(high)) = (input.next(), input.next()) else {
                return output;
            };
            let mut from = usize::from(low) | usize::from(high & 0xF0) << 4;
            let count = usize::from(high & 0x0F) + 3;
            for _ in 0..count.min(len - output.len()) {
                let byte = ring[from];
                output.push(byte);
                ring[at] = byte;
                at = (at + 1) % RING_LEN;
                from = (from + 1) % RING_LEN;
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_and_a_reference_into_the_zeroed_ring() {
        // Flags 0b101: a literal, a reference, a literal. The reference
        // points at ring position 0 (still zeros) for 3 + 1 bytes.
        let stream = [0b101, b'a', 0x00, 0x01, b'b'];
        assert_eq!(decode(&stream, 6), b"a\0\0\0\0b");
    }

    #[test]
    fn a_reference_reads_what_the_stream_wrote() {
        // Two literals land at 4078 and 4079; the reference copies them
        // three times over, overlapping its own output.
        let low = (RING_START & 0xFF) as u8;
        let high = ((RING_START >> 4) & 0xF0) as u8 | 3;
        let stream = [0b011, b'x', b'y', low, high];
        assert_eq!(decode(&stream, 8), b"xyxyxyxy");
    }

    #[test]
    fn decoding_stops_at_the_length_or_where_the_stream_ends() {
        let stream = [0xFF, b'a', b'b', b'c'];
        assert_eq!(decode(&stream, 2), b"ab");
        assert_eq!(decode(&stream, 5), b"abc");
        // A reference cut after its first byte produces nothing.
        assert_eq!(decode(&[0x00, 0x12], 3), b"");
    }
}

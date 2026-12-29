//! The LZSS compression of a pack's texture records.
//!
//! A stream is groups of one flag byte and up to eight items, the flags read
//! from the lowest bit: 1 is a literal byte, 0 a two-byte reference to 3 to 18
//! bytes of a 4,096-byte ring. The ring starts as zeros and is written from
//! position 4,078, every output byte going into it.

const RING_LEN: usize = 4096;
const RING_START: usize = 4078;
/// The longest a reference copies.
const MAX_MATCH: usize = 18;
/// A match shorter than this is written as a literal.
const MIN_MATCH: usize = 3;
/// The search tree's empty link and parent values.
const NIL: usize = RING_LEN;

/// The encoder's binary search tree over the ring: each node is a ring
/// position, and the roots at `RING_LEN + 1` and up stand for the first
/// byte of the strings below them.
struct Tree {
    /// The ring and the lookahead, `RING_LEN + MAX_MATCH - 1` bytes: a
    /// position's match may read `MAX_MATCH - 1` past the ring's end.
    text: Vec<u8>,
    /// Each node's parent.
    parent: Vec<usize>,
    /// Each node's child of smaller strings.
    smaller: Vec<usize>,
    /// Each node's child of larger strings.
    larger: Vec<usize>,
    /// The longest match the last [`Tree::insert`] found.
    best_len: usize,
    /// Where that match starts.
    best_pos: usize,
}

impl Tree {
    fn new() -> Self {
        Self {
            text: vec![0; RING_LEN + MAX_MATCH - 1],
            parent: vec![NIL; RING_LEN + 257],
            smaller: vec![NIL; RING_LEN + 1],
            larger: vec![NIL; RING_LEN + 257],
            best_len: 0,
            best_pos: 0,
        }
    }

    /// Inserts ring position `r` into the tree, leaving in `best_len` and
    /// `best_pos` the longest match it found on the way.
    fn insert(&mut self, r: usize) {
        let mut p = RING_LEN + 1 + usize::from(self.text[r]);
        let mut cmp = 1i32;
        self.larger[r] = NIL;
        self.smaller[r] = NIL;
        self.best_len = 0;
        loop {
            if cmp >= 0 {
                if self.larger[p] != NIL {
                    p = self.larger[p];
                } else {
                    self.larger[p] = r;
                    self.parent[r] = p;
                    return;
                }
            } else if self.smaller[p] != NIL {
                p = self.smaller[p];
            } else {
                self.smaller[p] = r;
                self.parent[r] = p;
                return;
            }
            let mut i = 1;
            while i < MAX_MATCH {
                cmp = i32::from(self.text[r + i]) - i32::from(self.text[p + i]);
                if cmp != 0 {
                    break;
                }
                i += 1;
            }
            if i > self.best_len {
                self.best_pos = p;
                self.best_len = i;
                if i >= MAX_MATCH {
                    break;
                }
            }
        }
        self.parent[r] = self.parent[p];
        self.smaller[r] = self.smaller[p];
        self.larger[r] = self.larger[p];
        self.parent[self.smaller[p]] = r;
        self.parent[self.larger[p]] = r;
        if self.larger[self.parent[p]] == p {
            self.larger[self.parent[p]] = r;
        } else {
            self.smaller[self.parent[p]] = r;
        }
        self.parent[p] = NIL;
    }

    /// Removes ring position `p` from the tree.
    fn delete(&mut self, p: usize) {
        if self.parent[p] == NIL {
            return;
        }
        let q = if self.larger[p] == NIL {
            self.smaller[p]
        } else if self.smaller[p] == NIL {
            self.larger[p]
        } else {
            let mut q = self.smaller[p];
            if self.larger[q] != NIL {
                while self.larger[q] != NIL {
                    q = self.larger[q];
                }
                self.larger[self.parent[q]] = self.smaller[q];
                self.parent[self.smaller[q]] = self.parent[q];
                self.smaller[q] = self.smaller[p];
                self.parent[self.smaller[p]] = q;
            }
            self.larger[q] = self.larger[p];
            self.parent[self.larger[p]] = q;
            q
        };
        self.parent[q] = self.parent[p];
        if self.larger[self.parent[p]] == p {
            self.larger[self.parent[p]] = q;
        } else {
            self.smaller[self.parent[p]] = q;
        }
        self.parent[p] = NIL;
    }
}

/// Encodes `data` as the LZSS stream a texture record stores.
pub(crate) fn encode(data: &[u8]) -> Vec<u8> {
    let mut tree = Tree::new();
    let mut output = Vec::new();
    // One flag byte per group of eight items, its bits read from the
    // lowest: set is a literal, clear a reference.
    let mut flags = 0u8;
    let mut group = Vec::with_capacity(17);
    let mut mask = 1u16;
    // The ring position the next input byte overwrites.
    let mut oldest = 0;
    // The ring position being encoded.
    let mut current = RING_START;
    let mut input = data.iter();
    // The lookahead: up to MAX_MATCH bytes at `current`.
    let mut lookahead = 0;
    while lookahead < MAX_MATCH {
        let Some(&byte) = input.next() else {
            break;
        };
        tree.text[current + lookahead] = byte;
        lookahead += 1;
    }
    if lookahead == 0 {
        return output;
    }
    // The zero positions before the first byte are inserted first, so the
    // data's opening zeros are written as references to them, as the stock
    // streams do.
    for i in 1..=MAX_MATCH {
        tree.insert(current - i);
    }
    tree.insert(current);
    while lookahead > 0 {
        let mut len = tree.best_len.min(lookahead);
        let pos = tree.best_pos;
        if len < MIN_MATCH {
            len = 1;
            flags |= mask as u8;
            group.push(tree.text[current]);
        } else {
            group.push((pos & 0xFF) as u8);
            group.push(((pos >> 4) & 0xF0) as u8 | (len - MIN_MATCH) as u8);
        }
        mask <<= 1;
        if mask == 0x100 {
            output.push(flags);
            output.append(&mut group);
            flags = 0;
            mask = 1;
        }
        // Consume `len` input bytes: each frees the tree node at `oldest`,
        // takes the next input byte into the ring there, and inserts the
        // new lookahead position `current`.
        let mut taken = 0;
        while taken < len {
            let Some(&byte) = input.next() else {
                break;
            };
            tree.delete(oldest);
            tree.text[oldest] = byte;
            if oldest < MAX_MATCH - 1 {
                tree.text[oldest + RING_LEN] = byte;
            }
            oldest = (oldest + 1) & (RING_LEN - 1);
            current = (current + 1) & (RING_LEN - 1);
            tree.insert(current);
            taken += 1;
        }
        // The input ended inside the token: the rest of it moves the window
        // on as above, with no byte to put into the ring.
        while taken < len {
            tree.delete(oldest);
            oldest = (oldest + 1) & (RING_LEN - 1);
            current = (current + 1) & (RING_LEN - 1);
            lookahead -= 1;
            tree.insert(current);
            taken += 1;
        }
    }
    if !group.is_empty() || flags != 0 {
        output.push(flags);
        output.append(&mut group);
    }
    output
}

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
        // A literal, then a reference to 4 bytes with room for 2.
        assert_eq!(decode(&[0b1, b'a', 0x00, 0x01], 3), b"a\0\0");
    }

    #[test]
    fn a_reference_at_the_data_s_end_reaches_back_4078_bytes_at_most() {
        // The ring's length less the longest match: the bytes further back make way for
        // the lookahead.
        const REACH: usize = RING_LEN - MAX_MATCH;
        for (distance, copied) in [(REACH, true), (REACH + 1, false)] {
            // "abc" opens and closes the data. No other three bytes in a row recur: between
            // them stands a counter, two bytes a step, whose high bytes stay below 0x40 and
            // whose low bytes start at 0x80.
            let counter = (0u16..).flat_map(|i| [1 + (i / 128) as u8, 0x80 + (i % 128) as u8]);
            let mut data = b"abc".to_vec();
            data.extend(counter.take(distance - 3));
            data.extend(b"abc");

            let stream = encode(&data);
            assert!(decode(&stream, data.len()) == data, "{distance}");
            // A literal is one byte, a reference two, each group of eight items one more.
            let (items, bytes) = if copied {
                (data.len() - 2, data.len() - 1)
            } else {
                (data.len(), data.len())
            };
            assert_eq!(stream.len(), bytes + items.div_ceil(8), "{distance}");
        }
    }
}

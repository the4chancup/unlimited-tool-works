//! Writes a copy of an FTEX texture filled with one solid color: same size and mip count, each
//! pixel's alpha kept, encoded as the suite encodes a PES 2021 color texture.
//!
//! A debugging aid for in-game load-order tests, whose marker is a texture the game draws plainly.
//!
//! Usage: `ftex_fill <in.ftex> <out.ftex> <rrggbb>`, the color in hex (`ff00ff` for magenta).

use std::error::Error;

use dds_convert::{SourceFormat, Target, TextureRole, convert, decode};
use pes_version::PesVersion;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, input, output, color] = args.as_slice() else {
        return Err("usage: ftex_fill <in.ftex> <out.ftex> <rrggbb>".into());
    };
    let rgb = u32::from_str_radix(color, 16)
        .ok()
        .filter(|_| color.len() == 6)
        .ok_or_else(|| format!("{color} is not a color written rrggbb"))?
        .to_be_bytes();
    let mut texture = decode(&std::fs::read(input)?, SourceFormat::Ftex)?;
    for mip in &mut texture.mips {
        for pixel in mip.as_chunks_mut::<4>().0 {
            pixel[..3].copy_from_slice(&rgb[1..]);
        }
    }
    // The source's own blocks would pass through unchanged: dropped, so the fill is encoded.
    texture.blocks = None;
    let target = Target {
        version: PesVersion::Pes21,
        role: TextureRole::Color,
        keep_uncompressed: false,
    };
    std::fs::write(output, convert(&texture, target)?)?;
    Ok(())
}

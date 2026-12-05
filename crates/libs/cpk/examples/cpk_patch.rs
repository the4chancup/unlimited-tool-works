//! Writes a copy of a CPK archive with some files replaced or added: each file under the folder
//! given takes the place of the entry at its path relative to that folder, or is added after the
//! archive's own entries when the archive has no such entry. Every other entry is copied as it
//! reads (a CRILAYLA-packed one unpacked: the writer stores files whole).
//!
//! A debugging aid for in-game load-order tests, which put a marker file into a game's CPKs.
//!
//! Usage: `cpk_patch <archive.cpk> <folder> <out.cpk>`; prints one line per replaced or added
//! path.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use cpk::{CpkArchive, CpkWriter};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, archive, folder, out] = args.as_slice() else {
        return Err("usage: cpk_patch <archive.cpk> <folder> <out.cpk>".into());
    };
    let mut patches = BTreeMap::new();
    collect(Path::new(folder), "", &mut patches)?;
    let mut archive = CpkArchive::open(BufReader::new(File::open(archive)?))?;
    let mut writer = CpkWriter::new(BufWriter::new(File::create(out)?), "cpk_patch")?;
    let mut stdout = std::io::stdout().lock();
    for entry in archive.entries().to_vec() {
        match patches.remove(&entry.path) {
            Some(content) => {
                writeln!(stdout, "replaced {}", entry.path)?;
                writer.add(&entry.path, &content, None)?;
            }
            None => writer.add(&entry.path, &archive.read(&entry)?, entry.modified)?,
        }
    }
    for (path, content) in patches {
        writeln!(stdout, "added {path}")?;
        writer.add(&path, &content, None)?;
    }
    writer.finish()?;
    Ok(())
}

/// Reads every file under `dir` into `out`, keyed by its path below the folder given, `/`-separated.
fn collect(
    dir: &Path,
    prefix: &str,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), Box<dyn Error>> {
    for item in std::fs::read_dir(dir)? {
        let item = item?;
        let name = item
            .file_name()
            .into_string()
            .map_err(|name| format!("{name:?} is not UTF-8"))?;
        let path = format!("{prefix}{name}");
        if item.file_type()?.is_dir() {
            collect(&item.path(), &format!("{path}/"), out)?;
        } else {
            out.insert(path, std::fs::read(item.path())?);
        }
    }
    Ok(())
}

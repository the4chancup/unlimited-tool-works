//! Writes a copy of a CPK archive with some files replaced or added. A file `a/b.ftex` under the
//! folder given replaces the archive's entry `a/b.ftex`, or is added after the archive's own
//! entries when the archive has none; a file at the folder's top replaces an entry with no
//! folder (`/placeholder`), as `cpk_list` extracts it. The paths named after the output are
//! left out of the copy. Every other entry is copied, a CRILAYLA-packed one unpacked, since the
//! writer stores files whole.
//!
//! A debugging aid for in-game load-order tests, which put a marker file into a game's CPKs.
//!
//! Usage: `cpk_patch <archive.cpk> <folder> <out.cpk> [<path left out>...]`, `out.cpk` another
//! file than the archive; prints one line per replaced, added or left-out path.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

use cpk::{CpkArchive, CpkWriter};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, archive, folder, out, left_out @ ..] = args.as_slice() else {
        return Err(
            "usage: cpk_patch <archive.cpk> <folder> <out.cpk> [<path left out>...]".into(),
        );
    };
    let left_out: BTreeSet<&str> = left_out.iter().map(String::as_str).collect();
    // Creating the output truncates it, and the archive's entries are read after that.
    if Path::new(out).exists() && std::fs::canonicalize(archive)? == std::fs::canonicalize(out)? {
        return Err("the copy cannot be written over the archive it reads".into());
    }
    let mut patches = BTreeMap::new();
    collect(Path::new(folder), "", &mut patches)?;
    let mut archive = CpkArchive::open(BufReader::new(File::open(archive)?))?;
    if let Some(missing) = left_out
        .iter()
        .find(|path| !archive.entries().iter().any(|entry| entry.path == **path))
    {
        return Err(format!("the archive holds no {missing} to leave out").into());
    }
    let mut writer = CpkWriter::new(BufWriter::new(File::create(out)?), "cpk_patch")?;
    let mut stdout = std::io::stdout().lock();
    for entry in archive.entries().to_vec() {
        if left_out.contains(entry.path.as_str()) {
            writeln!(stdout, "left out {}", entry.path)?;
            continue;
        }
        match patches.remove(entry.path.trim_start_matches('/')) {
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
    // Dropping the writer would flush its last bytes and ignore an error.
    writer.finish()?.flush()?;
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

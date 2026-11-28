//! The fixture payloads: each version's committed `payload.bin.zz` inflated
//! and wrapped in its `SaveContainer`, and the PES 17 Texport's the same
//! way. Shared by `test_support` (the crate's own tests) and, under
//! `test-support`, by `fixture_save` and `pes17_texport` for other crates'
//! tests.

use pes_version::PesVersion;

use crate::container::{MasterKey, SaveContainer, Scheme};

/// The inflated payload of one version's fixture.
pub(crate) fn payload(version: PesVersion) -> Vec<u8> {
    let bytes: &[u8] = match version {
        PesVersion::Pes15 => include_bytes!("../tests/fixtures/pes15_payload.bin.zz"),
        PesVersion::Pes16 => include_bytes!("../tests/fixtures/pes16_payload.bin.zz"),
        PesVersion::Pes17 => include_bytes!("../tests/fixtures/pes17_payload.bin.zz"),
        PesVersion::Pes18 => include_bytes!("../tests/fixtures/pes18_payload.bin.zz"),
        PesVersion::Pes19 => include_bytes!("../tests/fixtures/pes19_payload.bin.zz"),
        PesVersion::Pes20 => include_bytes!("../tests/fixtures/pes20_payload.bin.zz"),
        PesVersion::Pes21 => include_bytes!("../tests/fixtures/pes21_payload.bin.zz"),
    };
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(bytes), &mut out)
        .expect("fixture payload inflates");
    out
}

/// The master key matching a fixture version.
fn key(version: PesVersion) -> MasterKey {
    match version {
        PesVersion::Pes15 => panic!("PES 15 is not keyed"),
        PesVersion::Pes16 => MasterKey::Pes16,
        PesVersion::Pes17 => MasterKey::Pes17,
        PesVersion::Pes18 => MasterKey::Pes18,
        PesVersion::Pes19 => MasterKey::Pes19,
        PesVersion::Pes20 => MasterKey::Pes20,
        PesVersion::Pes21 => MasterKey::Pes21,
    }
}

/// A `SaveContainer` around a fixture's inflated payload.
pub(crate) fn fixture_container(version: PesVersion) -> SaveContainer {
    let mut description = b"Edit Data".to_vec();
    description.resize(384, 0);
    match version {
        PesVersion::Pes15 => SaveContainer {
            scheme: Scheme::Pes15,
            description,
            logo: Vec::new(),
            payload: payload(version),
            identifier: Vec::new(),
            serial: Vec::new(),
        },
        _ => {
            let key = key(version);
            SaveContainer {
                scheme: Scheme::Keyed(key),
                description,
                logo: Vec::new(),
                payload: payload(version),
                identifier: vec![0; key.header_size() - 80],
                serial: Vec::new(),
            }
        }
    }
}

/// The salt the tests write with.
pub(crate) fn test_salt() -> [u8; 320] {
    std::array::from_fn(|i| (i % 251) as u8 + 1)
}

/// `path`'s bytes after `stamp`, or `build`'s when the file has none.
///
/// The file holds `stamp` followed by the bytes. One that exists, starts with
/// `stamp` and is longer than `stamp` is read back without `build` running;
/// any other (absent, an earlier stamp's, or a truncated one) is rebuilt
/// through `build`, its copy written to a sibling ([`temporary`]) and renamed
/// over `path` when it can be: a failed write or rename keeps no copy.
#[cfg(feature = "test-support")]
fn kept(path: &std::path::Path, stamp: &[u8], build: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    if let Ok(file) = std::fs::read(path)
        && file.len() > stamp.len()
        && file.starts_with(stamp)
    {
        return file[stamp.len()..].to_vec();
    }
    let bytes = build();
    let mut file = Vec::with_capacity(stamp.len() + bytes.len());
    file.extend_from_slice(stamp);
    file.extend_from_slice(&bytes);
    let tmp = temporary(path);
    // A failed write or rename is ignored: another test process may be
    // replacing the same file at that moment, and either copy is the same
    // bytes.
    #[expect(
        clippy::let_underscore_must_use,
        reason = "the bytes are still returned; only the kept copy is lost"
    )]
    let _ = std::fs::write(&tmp, &file).and_then(|()| std::fs::rename(&tmp, path));
    #[expect(
        clippy::let_underscore_must_use,
        reason = "a failed removal only leaves a stale temp file"
    )]
    let _ = std::fs::remove_file(&tmp);
    bytes
}

/// A new sibling of `path` for one write of it: `<file name>.tmp<pid>-<n>`,
/// `n` counting the process's calls.
///
/// The count, and not the process id alone: `cargo test` runs a binary's
/// tests on threads of one process, and two of them writing one temporary
/// file could rename a half-rewritten one into place.
#[cfg(feature = "test-support")]
fn temporary(path: &std::path::Path) -> std::path::PathBuf {
    static WRITES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let write = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".tmp{}-{write}", std::process::id()));
    std::path::PathBuf::from(tmp)
}

/// The bytes of `version`'s fixture save: a valid encrypted `EDIT00000000`,
/// what `test_support::open` builds for the crate's own tests. Each version's
/// save is kept in a file beside the test binary, keyed to the binary's
/// modification time and size, so a rebuilt binary writes it anew. Test
/// support, not a save API.
#[cfg(feature = "test-support")]
pub fn fixture_save(version: PesVersion) -> Vec<u8> {
    let exe = std::env::current_exe().expect("the test binary's path is readable");
    let metadata = exe
        .metadata()
        .expect("the test binary's metadata is readable");
    let modified = metadata
        .modified()
        .expect("the test binary's modification time is readable")
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the test binary's modification time is past the epoch");
    let mut stamp = modified.as_nanos().to_le_bytes().to_vec();
    stamp.extend_from_slice(&metadata.len().to_le_bytes());
    let mut file_name = exe
        .file_name()
        .expect("the test binary has a file name")
        .to_owned();
    file_name.push(format!(".fixture-{version:?}"));
    kept(&exe.with_file_name(file_name), &stamp, || {
        fixture_container(version)
            .to_bytes(&test_salt())
            .expect("the fixture container encodes")
    })
}

/// The PES 17 Texport fixture's decrypted payload, sliced as a save
/// fixture's is.
pub(crate) fn pes17_texport_payload() -> Vec<u8> {
    let mut out = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::ZlibDecoder::new(
            &include_bytes!("../tests/fixtures/pes17_texport_payload.bin.zz")[..],
        ),
        &mut out,
    )
    .expect("the Texport payload inflates");
    out
}

/// `payload` as the PES 17 Texport's container (logo and serial dropped,
/// as the save fixtures are). The description is the real file's: its
/// label, then the team's name `/o/` at 0x80.
pub(crate) fn pes17_texport_container(payload: Vec<u8>) -> Vec<u8> {
    let mut description = b"Team Export Data 03".to_vec();
    description.resize(0x80, 0);
    description.extend_from_slice(b"/o/");
    description.resize(384, 0);
    SaveContainer {
        scheme: Scheme::Keyed(MasterKey::Pes17),
        description,
        logo: Vec::new(),
        payload,
        identifier: vec![0; MasterKey::Pes17.header_size() - 80],
        serial: Vec::new(),
    }
    .to_bytes(&test_salt())
    .expect("the Texport container encodes")
}

/// The bytes of the PES 17 Texport fixture, a `TEXPORT00000000` holding
/// team 736: its sliced payload in its container. Test support, not a
/// Texport API.
pub fn pes17_texport() -> Vec<u8> {
    pes17_texport_container(pes17_texport_payload())
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;

    /// A fresh, empty folder for a `kept` file, under the test binary's build
    /// folder (`target/<profile>/pes_savefile_tests/fixtures_<name>`).
    /// [`test_scratch::fresh`] says when the folder is removed and what `name`
    /// must be.
    fn temp_dir(name: &str) -> std::path::PathBuf {
        test_scratch::fresh(
            &test_scratch::build_folder().join("pes_savefile_tests"),
            &format!("fixtures_{name}"),
        )
    }

    #[test]
    fn kept_builds_once_and_reads_the_file_back() {
        let path = temp_dir("builds_once").join("fixture.bin");
        let stamp = b"a stamp";
        let bytes = b"the built bytes".to_vec();
        let first = kept(&path, stamp, || bytes.clone());
        assert_eq!(first, bytes);
        assert_eq!(
            std::fs::read(&path).expect("the kept file"),
            [stamp.as_slice(), bytes.as_slice()].concat(),
        );
        let second = kept(&path, stamp, || panic!("a hit never builds"));
        assert_eq!(second, bytes);
    }

    #[test]
    fn kept_rebuilds_for_another_stamp() {
        let path = temp_dir("another_stamp").join("fixture.bin");
        let first = kept(&path, b"stamp A", || b"under A".to_vec());
        assert_eq!(first, b"under A");
        let second = kept(&path, b"stamp B", || b"under B".to_vec());
        assert_eq!(second, b"under B");
        assert!(
            std::fs::read(&path)
                .expect("the kept file")
                .starts_with(b"stamp B"),
            "the file was rewritten under the new stamp"
        );
        let third = kept(&path, b"stamp B", || panic!("a hit never builds"));
        assert_eq!(third, b"under B");
    }

    #[test]
    fn kept_rebuilds_a_file_holding_only_the_stamp_or_less() {
        let path = temp_dir("short_file").join("fixture.bin");
        let stamp = b"a stamp";
        std::fs::write(&path, stamp).expect("a file of only the stamp");
        let got = kept(&path, stamp, || b"rebuilt".to_vec());
        assert_eq!(got, b"rebuilt", "a file of only the stamp rebuilds");
        std::fs::write(&path, &stamp[..stamp.len() - 1]).expect("a cut file");
        let got = kept(&path, stamp, || b"rebuilt again".to_vec());
        assert_eq!(got, b"rebuilt again", "a file under the stamp rebuilds");
    }

    #[test]
    fn two_writes_in_one_process_get_two_temporary_names() {
        let path = std::path::Path::new("fixture.bin");
        let first = temporary(path);
        let second = temporary(path);
        assert_ne!(first, second);
        // Each is the file's name, then this process's id: test processes
        // of one binary run at once, and must not share a name either.
        let prefix = format!("fixture.bin.tmp{}-", std::process::id());
        for name in [&first, &second] {
            assert!(
                name.to_str().unwrap().starts_with(&prefix),
                "{name:?} starts with {prefix}"
            );
        }
    }

    #[test]
    fn fixture_save_is_the_built_save_twice() {
        for version in PesVersion::ALL {
            let expected = fixture_container(version)
                .to_bytes(&test_salt())
                .expect("the fixture container encodes");
            // The file beside the test binary, removed first: one an earlier
            // run of this binary left would hold the same bytes.
            let exe = std::env::current_exe().unwrap();
            let mut name = exe.file_name().unwrap().to_owned();
            name.push(format!(".fixture-{version:?}"));
            let path = exe.with_file_name(name);
            if let Err(error) = std::fs::remove_file(&path) {
                assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{version:?}");
            }
            assert_eq!(fixture_save(version), expected, "{version:?} first call");
            assert_eq!(fixture_save(version), expected, "{version:?} second call");
            // The calls keep the save there, after the stamp: the binary's
            // modification time in nanoseconds, then its size.
            let metadata = exe.metadata().unwrap();
            let modified = metadata.modified().unwrap();
            let nanos = modified
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let stamp = [
                nanos.to_le_bytes().as_slice(),
                metadata.len().to_le_bytes().as_slice(),
            ]
            .concat();
            let kept = std::fs::read(&path).expect("the kept file");
            assert_eq!(kept[..stamp.len()], stamp[..], "{version:?}: the stamp");
            assert_eq!(
                kept[stamp.len()..],
                expected[..],
                "{version:?}: the kept save"
            );
        }
    }
}

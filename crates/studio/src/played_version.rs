//! The PES version a first run starts on, from the savefiles and installs the member already has.

use std::path::Path;

use pes_version::PesVersion;

/// The version whose savefile under `documents` was changed last, else the newest version
/// `installed` reports, else `None`. `documents` `None` counts as no savefile; `installed`
/// is asked only when no savefile was found.
pub(crate) fn played_version(
    documents: Option<&Path>,
    installed: impl Fn(PesVersion) -> bool,
) -> Option<PesVersion> {
    if let Some(documents) = documents {
        let latest = PesVersion::ALL
            .into_iter()
            .filter_map(|version| {
                pes_savefile::discovery::discover_savefiles_in(documents, version)
                    .into_iter()
                    .next()
                    .map(|candidate| (candidate.modified, version))
            })
            .max();
        if let Some((_, version)) = latest {
            return Some(version);
        }
    }
    PesVersion::ALL
        .into_iter()
        .rev()
        .find(|version| installed(*version))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, SystemTime};

    use pes_savefile::discovery::save_layout;

    use super::*;
    use crate::test_dir::TestDir;

    /// Writes the savefile `version`'s layout names under `documents`, and returns its path.
    fn save_file(documents: &Path, version: PesVersion) -> PathBuf {
        let layout = save_layout(version);
        let game = documents.join("KONAMI").join(layout.game_folder);
        let folder = if layout.account_folders {
            game.join("123456789012345678")
        } else {
            game
        };
        let path = folder.join("save").join(layout.file_name);
        fs::create_dir_all(path.parent().expect("a save path has a parent"))
            .expect("create the save's folders");
        fs::write(&path, b"save").expect("seed the savefile");
        path
    }

    /// Sets a savefile's modified time to `seconds` after the Unix epoch.
    fn set_modified(path: &Path, seconds: u64) {
        fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open the savefile")
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
            .expect("set the savefile's modified time");
    }

    // ST-RUN-14
    #[test]
    fn the_version_whose_savefile_is_newest_wins() {
        let guard = TestDir::new("played_version_newest_save");
        let documents = guard.path();
        let pes17 = save_file(documents, PesVersion::Pes17);
        let pes21 = save_file(documents, PesVersion::Pes21);
        set_modified(&pes17, 200);
        set_modified(&pes21, 100);

        assert_eq!(
            played_version(Some(documents), |_| panic!("installed is not asked")),
            Some(PesVersion::Pes17)
        );

        set_modified(&pes21, 300);
        assert_eq!(
            played_version(Some(documents), |_| panic!("installed is not asked")),
            Some(PesVersion::Pes21)
        );
    }

    // ST-RUN-14
    #[test]
    fn with_no_savefile_the_newest_installed_version_wins() {
        let guard = TestDir::new("played_version_installed");
        assert_eq!(
            played_version(Some(guard.path()), |version| {
                matches!(version, PesVersion::Pes18 | PesVersion::Pes19)
            }),
            Some(PesVersion::Pes19)
        );
    }

    // ST-RUN-14
    #[test]
    fn a_savefile_wins_over_an_installed_version() {
        let guard = TestDir::new("played_version_save_beats_install");
        let documents = guard.path();
        let pes17 = save_file(documents, PesVersion::Pes17);
        set_modified(&pes17, 100);
        let calls = AtomicUsize::new(0);
        let installed = |version| {
            calls.fetch_add(1, Ordering::SeqCst);
            matches!(version, PesVersion::Pes21)
        };

        assert_eq!(
            played_version(Some(documents), installed),
            Some(PesVersion::Pes17)
        );
        assert_eq!(
            calls.load(Ordering::SeqCst),
            0,
            "a found savefile never asks which versions are installed"
        );
    }

    #[test]
    fn with_no_savefile_and_no_install_there_is_no_pick() {
        let guard = TestDir::new("played_version_none");
        assert_eq!(played_version(Some(guard.path()), |_| false), None);
    }

    // ST-RUN-14
    #[test]
    fn no_documents_folder_still_uses_the_installed_versions() {
        assert_eq!(
            played_version(None, |version| {
                matches!(version, PesVersion::Pes18 | PesVersion::Pes19)
            }),
            Some(PesVersion::Pes19)
        );
    }
}

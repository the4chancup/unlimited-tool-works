//! The PES version a first run starts on, from the savefiles and the games found.

use std::path::PathBuf;

use pes_version::PesVersion;
use studio_core::{ExeCheck, ToolContext};

/// The version a first run starts on (`played_version`): one counts as installed when the
/// folder `ctx`'s settings give it holds its exe.
pub(crate) fn first_run_version(documents: &[PathBuf], ctx: &ToolContext) -> Option<PesVersion> {
    played_version(documents, |version| {
        ctx.pes_exe_check_for(version) == ExeCheck::Found
    })
}

/// The version whose savefile under any of `documents` was changed last, else the newest
/// version `installed` reports, else `None`. `installed` is asked only when no savefile was
/// found.
fn played_version(
    documents: &[PathBuf],
    installed: impl Fn(PesVersion) -> bool,
) -> Option<PesVersion> {
    let latest = PesVersion::ALL
        .into_iter()
        .filter_map(|version| {
            pes_savefile::discovery::discover_savefiles_among(documents, version)
                .into_iter()
                .next()
                .map(|candidate| (candidate.modified, version))
        })
        .max();
    if let Some((_, version)) = latest {
        return Some(version);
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
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use crossbeam_channel::unbounded;
    use pes_savefile::discovery::save_layout;
    use studio_core::{AppPaths, Settings};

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
            played_version(&[documents.to_path_buf()], |_| panic!(
                "installed is not asked"
            )),
            Some(PesVersion::Pes17)
        );

        set_modified(&pes21, 300);
        assert_eq!(
            played_version(&[documents.to_path_buf()], |_| panic!(
                "installed is not asked"
            )),
            Some(PesVersion::Pes21)
        );

        // Two folders, as when OneDrive holds Documents: the newest save of both, and a
        // version's older save never stands for it.
        let own = TestDir::new("played_version_second_folder");
        set_modified(&save_file(own.path(), PesVersion::Pes19), 400);
        set_modified(&save_file(own.path(), PesVersion::Pes21), 50);
        let folders = [documents.to_path_buf(), own.path().to_path_buf()];
        for (pes21_modified, newest) in [(300, PesVersion::Pes19), (500, PesVersion::Pes21)] {
            set_modified(&pes21, pes21_modified);
            assert_eq!(
                played_version(&folders, |_| panic!("installed is not asked")),
                Some(newest)
            );
        }
    }

    // ST-RUN-14
    #[test]
    fn with_no_savefile_the_newest_installed_version_wins() {
        let guard = TestDir::new("played_version_installed");
        assert_eq!(
            played_version(&[guard.path().to_path_buf()], |version| {
                matches!(version, PesVersion::Pes18 | PesVersion::Pes19)
            }),
            Some(PesVersion::Pes19)
        );
    }

    // ST-RUN-14
    #[test]
    fn a_first_run_counts_a_version_as_installed_by_its_exe() {
        let guard = TestDir::new("first_run_version_exes");
        let games = guard.path().join("games");
        for version in ["2018", "2019"] {
            let game = games.join(format!("PES {version}"));
            fs::create_dir_all(&game).expect("create the game's folder");
            fs::write(game.join(format!("PES{version}.exe")), b"").expect("seed the exe");
        }
        // A folder with no exe in it is no install.
        fs::create_dir_all(games.join("PES 2021")).expect("create the empty folder");
        let mut settings = Settings::parse("").expect("empty settings parse");
        settings.common.pes_folder_path = games.join("PES 20**").display().to_string();
        let (events_tx, _events_rx) = unbounded();
        let (requests_tx, _requests_rx) = unbounded();
        let paths = AppPaths {
            exe_dir: guard.path().to_path_buf(),
            data_dir: None,
        };
        let ctx = ToolContext::new(
            Arc::new(Mutex::new(settings)),
            paths,
            events_tx,
            requests_tx,
        );

        assert_eq!(
            first_run_version(&[guard.path().join("documents")], &ctx),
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
            played_version(&[documents.to_path_buf()], installed),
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
        assert_eq!(
            played_version(&[guard.path().to_path_buf()], |_| false),
            None
        );
    }

    // ST-RUN-14
    #[test]
    fn no_documents_folder_still_uses_the_installed_versions() {
        assert_eq!(
            played_version(&[], |version| {
                matches!(version, PesVersion::Pes18 | PesVersion::Pes19)
            }),
            Some(PesVersion::Pes19)
        );
    }
}

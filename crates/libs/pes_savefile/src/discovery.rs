//! Savefile discovery: the save always lives under a **Documents** folder of
//! the user's, in a per-game KONAMI subfolder, never in the install folder. The
//! per-version layout is data (`save_layout`); `discover_savefiles_in` is pure
//! over a given root so tests build a temp tree.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pes_version::PesVersion;

/// One game version's layout under `{Documents}\KONAMI\`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveLayout {
    /// The per-game folder name under `KONAMI`.
    pub game_folder: &'static str,
    /// Whether an account folder (a numeric name: the account's Konami or
    /// Steam ID) sits between the game folder and `save`.
    pub account_folders: bool,
    /// The save's file name inside `save`.
    pub file_name: &'static str,
}

/// A savefile that exists on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct SavefileCandidate {
    /// The savefile's full path.
    pub path: PathBuf,
    /// The account folder the save sits under (PES 19-21), else `None`.
    pub account: Option<String>,
    /// The file's modification time (what "newest" means to the caller).
    pub modified: SystemTime,
}

/// The game folder name and layout for `version`.
pub fn save_layout(version: PesVersion) -> SaveLayout {
    let (game_folder, account_folders, file_name) = match version {
        PesVersion::Pes15 => ("Pro Evolution Soccer 2015", false, "EDIT.bin"),
        PesVersion::Pes16 => ("Pro Evolution Soccer 2016", false, "EDIT00000000"),
        PesVersion::Pes17 => ("Pro Evolution Soccer 2017", false, "EDIT00000000"),
        PesVersion::Pes18 => ("PRO EVOLUTION SOCCER 2018", false, "EDIT00000000"),
        PesVersion::Pes19 => ("PRO EVOLUTION SOCCER 2019", true, "EDIT00000000"),
        PesVersion::Pes20 => ("eFootball PES 2020", true, "EDIT00000000"),
        PesVersion::Pes21 => ("eFootball PES 2021 SEASON UPDATE", true, "EDIT00000000"),
    };
    SaveLayout {
        game_folder,
        account_folders,
        file_name,
    }
}

/// Whether `name` is an account folder's name: ASCII digits only, none
/// empty. A Konami ID has 18, a Steam ID64 (PES 20 bought on Steam) 17;
/// the digits keep `WEPES` and the like out. Discovery's account walk and
/// `is_game_save`'s shape test apply the one rule.
fn is_account_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit())
}

/// Whether `path` has the shape `discover_savefiles_in` finds for `version`,
/// under any root: its components end with `KONAMI`, the version's game
/// folder, where the version keeps account folders one folder of ASCII
/// digits (the same test discovery applies), `save` and the save's file
/// name. Names compare ASCII-case-insensitively, as Windows paths do. A
/// relative path is taken from the current folder. Reads no file. The shape,
/// not the Documents folder, is what counts — a test's scratch tree and a
/// member's moved Documents folder keep it.
pub fn is_game_save(path: &Path, version: PesVersion) -> bool {
    let layout = save_layout(version);
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let names: Vec<&std::ffi::OsStr> = absolute
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    let named = |index: usize, expected: &str| {
        names.get(index).is_some_and(|name| {
            name.to_str()
                .is_some_and(|n| n.eq_ignore_ascii_case(expected))
        })
    };
    let account = |index: usize| {
        names
            .get(index)
            .and_then(|name| name.to_str())
            .is_some_and(is_account_name)
    };
    let mut at = names.len();
    for expected in [layout.file_name, "save"] {
        if at == 0 || !named(at - 1, expected) {
            return false;
        }
        at -= 1;
    }
    if layout.account_folders {
        if at == 0 || !account(at - 1) {
            return false;
        }
        at -= 1;
    }
    at >= 2 && named(at - 2, "KONAMI") && named(at - 1, layout.game_folder)
}

/// The candidates under `documents/KONAMI/...` for `version`, newest first.
/// Pure over the given root so tests build a temp tree; the native callers
/// pass each of `documents_folders`. Missing folders are an empty list, not
/// an error; discovery never creates folders or opens the saves.
pub fn discover_savefiles_in(documents: &Path, version: PesVersion) -> Vec<SavefileCandidate> {
    let layout = save_layout(version);
    let game = documents.join("KONAMI").join(layout.game_folder);
    let candidate = |path: PathBuf, account: Option<String>| {
        let modified = path
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        SavefileCandidate {
            path,
            account,
            modified,
        }
    };
    let mut found = Vec::new();
    if layout.account_folders {
        if let Ok(entries) = game.read_dir() {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(account) = name.to_str() else {
                    continue;
                };
                if !is_account_name(account) {
                    continue;
                }
                let path = entry.path().join("save").join(layout.file_name);
                if path.is_file() {
                    found.push(candidate(path, Some(account.to_string())));
                }
            }
        }
    } else {
        let path = game.join("save").join(layout.file_name);
        if path.is_file() {
            found.push(candidate(path, None));
        }
    }
    found.sort_by_key(|c| std::cmp::Reverse(c.modified));
    found
}

/// `discover_savefiles_in` under each of `folders`, the newest of them all
/// first.
pub fn discover_savefiles_among(
    folders: &[PathBuf],
    version: PesVersion,
) -> Vec<SavefileCandidate> {
    let mut found: Vec<_> = folders
        .iter()
        .flat_map(|documents| discover_savefiles_in(documents, version))
        .collect();
    found.sort_by_key(|c| std::cmp::Reverse(c.modified));
    found
}

/// The folders that can hold the games' saves (native only): the system's
/// Documents, where the games write, then the `Documents` of the user's own
/// folder when that is another one. On Windows, OneDrive takes Documents over
/// when its backup is turned on, and the saves from before can stay behind.
#[cfg(not(target_arch = "wasm32"))]
pub fn documents_folders() -> Vec<PathBuf> {
    directories::UserDirs::new()
        .map(|dirs| both_documents(dirs.document_dir(), dirs.home_dir()))
        .unwrap_or_default()
}

/// `documents`, then `home`'s own `Documents` when it exists and is another
/// folder, whatever way either is spelled.
#[cfg(not(target_arch = "wasm32"))]
fn both_documents(documents: Option<&Path>, home: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = documents.map(Path::to_path_buf).into_iter().collect();
    let own = home.join("Documents");
    if let Ok(real) = own.canonicalize()
        && documents.and_then(|documents| documents.canonicalize().ok()) != Some(real)
    {
        folders.push(own);
    }
    folders
}

/// `discover_savefiles_among` the `documents_folders` (native only).
#[cfg(not(target_arch = "wasm32"))]
pub fn discover_savefiles(version: PesVersion) -> Vec<SavefileCandidate> {
    discover_savefiles_among(&documents_folders(), version)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty root for a discovery tree, under the test binary's build folder
    /// (`target/<profile>/pes_savefile_tests/discovery_<name>`). [`test_scratch::fresh`]
    /// says when the folder is removed and what `name` must be.
    fn temp_dir(name: &str) -> PathBuf {
        test_scratch::fresh(
            &test_scratch::build_folder().join("pes_savefile_tests"),
            &format!("discovery_{name}"),
        )
    }

    /// The native entry point is `discover_savefiles_among` over the folders
    /// this machine has — on a machine with saves, a no-discovery mutant
    /// would return an empty list where the walk finds them.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn discover_savefiles_walks_the_documents_tree() {
        let Some(dirs) = directories::UserDirs::new() else {
            return;
        };
        let folders = both_documents(dirs.document_dir(), dirs.home_dir());
        for version in PesVersion::ALL {
            assert_eq!(
                discover_savefiles(version),
                discover_savefiles_among(&folders, version),
                "{version:?}"
            );
        }
    }

    /// OneDrive holds Documents and the user's own folder still has one: both
    /// are looked in, and the save changed last comes first, wherever it is.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_newest_save_of_onedrives_documents_and_the_users_own_comes_first() {
        let home = temp_dir("onedrive");
        let onedrive = home.join("OneDrive").join("Documents");
        let own = home.join("Documents");
        let save = |documents: &Path, seconds: u64| {
            let path = documents
                .join("KONAMI")
                .join("Pro Evolution Soccer 2017")
                .join("save")
                .join("EDIT00000000");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"save").unwrap();
            let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(modified).unwrap();
            path
        };
        let in_onedrive = save(&onedrive, 200);
        assert_eq!(
            both_documents(Some(&onedrive), &home),
            std::slice::from_ref(&onedrive),
            "no Documents of the user's own yet"
        );
        let in_own = save(&own, 100);

        let folders = both_documents(Some(&onedrive), &home);
        assert_eq!(folders, [onedrive.clone(), own.clone()]);
        let found = |folders: &[PathBuf]| -> Vec<PathBuf> {
            discover_savefiles_among(folders, PesVersion::Pes17)
                .into_iter()
                .map(|candidate| candidate.path)
                .collect()
        };
        assert_eq!(found(&folders), [in_onedrive.clone(), in_own.clone()]);
        save(&own, 300);
        assert_eq!(found(&folders), [in_own, in_onedrive]);

        let spelled = home.join("OneDrive").join("..").join("Documents");
        assert_eq!(
            both_documents(Some(&spelled), &home),
            [spelled],
            "one folder, spelled in two ways, is looked in once"
        );
        assert_eq!(both_documents(None, &home), [own]);
    }

    #[test]
    fn discovery_finds_saves_under_both_layouts() {
        let root = temp_dir("tree");
        let konami = root.join("KONAMI");
        // PES 15: `EDIT.bin`, no account folder.
        let p15 = konami
            .join("Pro Evolution Soccer 2015")
            .join("save")
            .join("EDIT.bin");
        // PES 16: `EDIT00000000`, no account folder.
        let p16 = konami
            .join("Pro Evolution Soccer 2016")
            .join("save")
            .join("EDIT00000000");
        // PES 17: flat layout.
        let p17 = konami
            .join("Pro Evolution Soccer 2017")
            .join("save")
            .join("EDIT00000000");
        // PES 18: flat too — upper-case folder, no account folder.
        let p18 = konami
            .join("PRO EVOLUTION SOCCER 2018")
            .join("save")
            .join("EDIT00000000");
        // PES 19: two account saves plus an account folder without one.
        let p19a = konami
            .join("PRO EVOLUTION SOCCER 2019")
            .join("111111111111111111")
            .join("save")
            .join("EDIT00000000");
        let p19b = konami
            .join("PRO EVOLUTION SOCCER 2019")
            .join("222222222222222222")
            .join("save")
            .join("EDIT00000000");
        let p19empty = konami
            .join("PRO EVOLUTION SOCCER 2019")
            .join("333333333333333333")
            .join("save");
        // Not an account folder: 18 characters, not all digits. A save
        // under it stays undiscovered.
        let p19bad = konami
            .join("PRO EVOLUTION SOCCER 2019")
            .join("abcdefghijklmnopqr")
            .join("save")
            .join("EDIT00000000");
        // PES 20 bought on Steam: the account folder is the 17-digit Steam
        // ID64, not an 18-digit Konami ID.
        let p20 = konami
            .join("eFootball PES 2020")
            .join("76561199320748656")
            .join("save")
            .join("EDIT00000000");
        // PES 21: the season-update folder, an 18-digit account folder.
        let p21 = konami
            .join("eFootball PES 2021 SEASON UPDATE")
            .join("444444444444444444")
            .join("save")
            .join("EDIT00000000");
        // A save in the layout its version does not use, each ignored: the
        // two layouts are alternatives, not a union.
        let p17account = konami
            .join("Pro Evolution Soccer 2017")
            .join("555555555555555555")
            .join("save")
            .join("EDIT00000000");
        let p19flat = konami
            .join("PRO EVOLUTION SOCCER 2019")
            .join("save")
            .join("EDIT00000000");
        for path in [
            &p15,
            &p16,
            &p17,
            &p18,
            &p19a,
            &p19b,
            &p19bad,
            &p20,
            &p21,
            &p17account,
            &p19flat,
        ] {
            std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
            std::fs::write(path, b"save").expect("seed");
        }
        std::fs::create_dir_all(&p19empty).expect("empty account save dir");
        // The 222... save is the newer one.
        let later = std::fs::File::open(&p19a)
            .and_then(|f| f.metadata())
            .and_then(|m| m.modified())
            .expect("mtime")
            + std::time::Duration::from_secs(60);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&p19b)
            .expect("open writable")
            .set_modified(later)
            .expect("set_modified");

        let found = discover_savefiles_in(&root, PesVersion::Pes17);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, p17);
        assert_eq!(found[0].account, None);

        let found = discover_savefiles_in(&root, PesVersion::Pes19);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].path, p19b, "newest first");
        assert_eq!(found[0].account.as_deref(), Some("222222222222222222"));
        assert_eq!(found[1].path, p19a);
        assert_eq!(found[1].account.as_deref(), Some("111111111111111111"));

        let found = discover_savefiles_in(&root, PesVersion::Pes20);
        assert_eq!(found.len(), 1, "the Steam ID64 account folder is found");
        assert_eq!(found[0].path, p20);
        assert_eq!(found[0].account.as_deref(), Some("76561199320748656"));

        // Each version finds its own literal path: the flat layouts report
        // no account, PES 21's the account folder's digits.
        for (version, path, account) in [
            (PesVersion::Pes15, &p15, None),
            (PesVersion::Pes16, &p16, None),
            (PesVersion::Pes18, &p18, None),
            (PesVersion::Pes21, &p21, Some("444444444444444444")),
        ] {
            let found = discover_savefiles_in(&root, version);
            assert_eq!(found.len(), 1, "{version:?}");
            assert_eq!(&found[0].path, path, "{version:?}");
            assert_eq!(found[0].account.as_deref(), account, "{version:?}");
        }
        // A missing KONAMI folder finds nothing.
        let other = temp_dir("empty");
        assert!(discover_savefiles_in(&other, PesVersion::Pes17).is_empty());
    }

    #[test]
    fn is_game_save_matches_the_discovery_shape_under_any_root() {
        let p21 = Path::new("Documents")
            .join("KONAMI")
            .join("eFootball PES 2021 SEASON UPDATE")
            .join("444444444444444444")
            .join("save")
            .join("EDIT00000000");
        assert!(is_game_save(&p21, PesVersion::Pes21));
        // Another root, and another case in KONAMI or the game folder.
        let moved = Path::new("D:/Moved")
            .join("konami")
            .join("EFOOTBALL PES 2021 SEASON UPDATE")
            .join("123")
            .join("SAVE")
            .join("edit00000000");
        assert!(is_game_save(&moved, PesVersion::Pes21));
        // PES 17's flat layout: no account folder.
        let p17 = Path::new("KONAMI")
            .join("Pro Evolution Soccer 2017")
            .join("save")
            .join("EDIT00000000");
        assert!(is_game_save(&p17, PesVersion::Pes17));
        // PES 15's save is `EDIT.bin`, and `EDIT00000000` beside it is no save.
        let p15 = Path::new("KONAMI")
            .join("Pro Evolution Soccer 2015")
            .join("save");
        assert!(is_game_save(&p15.join("EDIT.bin"), PesVersion::Pes15));
        assert!(!is_game_save(&p15.join("EDIT00000000"), PesVersion::Pes15));

        for (path, version) in [
            // The digits folder PES 21 needs is missing.
            (
                Path::new("KONAMI/eFootball PES 2021 SEASON UPDATE/save/EDIT00000000"),
                PesVersion::Pes21,
            ),
            // PES 17 has no account folder for one to sit in.
            (
                Path::new("KONAMI/Pro Evolution Soccer 2017/555555555555555555/save/EDIT00000000"),
                PesVersion::Pes17,
            ),
            // An account folder that is no digits name.
            (
                Path::new("KONAMI/eFootball PES 2021 SEASON UPDATE/WEPES/save/EDIT00000000"),
                PesVersion::Pes21,
            ),
            // An account folder holding a digit among other characters.
            (
                Path::new("KONAMI/eFootball PES 2021 SEASON UPDATE/123-old/save/EDIT00000000"),
                PesVersion::Pes21,
            ),
            // `save - Copy`, a folder Explorer's own copy of `save` makes.
            (
                Path::new(
                    "KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save - Copy/EDIT00000000",
                ),
                PesVersion::Pes21,
            ),
            // `Backups` in place of `KONAMI`.
            (
                Path::new(
                    "Backups/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000",
                ),
                PesVersion::Pes21,
            ),
            // Another version's game folder.
            (
                Path::new("KONAMI/eFootball PES 2020/444444444444444444/save/EDIT00000000"),
                PesVersion::Pes21,
            ),
            // A backup of the save is no save.
            (
                Path::new(
                    "KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000.bak",
                ),
                PesVersion::Pes21,
            ),
            // A plain temp path.
            (Path::new("scratch/EDIT00000000"), PesVersion::Pes21),
        ] {
            assert!(!is_game_save(path, version), "{path:?} {version:?}");
        }
    }
}

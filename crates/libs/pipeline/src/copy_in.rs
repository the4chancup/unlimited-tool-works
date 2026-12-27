//! Copying an export into the exports folder. Until it is whole, the copy stands there under a name
//! of its own, so that nothing takes half an export for one.

use std::fs;
use std::io;
use std::path::Path;

use crate::retry_while_locked;

/// What follows an export's name while it is being copied in. What lists the exports folder
/// passes over a name ending so: it is a copy not done yet, or one cut short.
pub const COPYING: &str = ".copying";

/// Why [`copy_in`] copied nothing.
#[derive(Debug, thiserror::Error)]
pub enum CopyInError {
    /// The folder already holds something of that name.
    #[error("the folder already holds something of that name")]
    NameTaken,
    /// The source is the folder itself, or the folder is somewhere inside it: the copy would
    /// copy itself without end.
    #[error("the folder is inside it")]
    HoldsFolder,
    /// The system refused a read or a write.
    #[error(transparent)]
    Failed(#[from] io::Error),
}

/// Copies `source`, a folder or a file, into `folder` under its own name. The name is taken when
/// `folder` holds it in any letter case its file system reads as the same.
///
/// The copy is written under the name with [`COPYING`] after it, and renamed once whole. What an
/// earlier copy, cut short, left under that name is removed first. A copy that fails removes what
/// it wrote.
pub fn copy_in(source: &Path, folder: &Path) -> Result<(), CopyInError> {
    copy_in_by(copy, source, folder)
}

/// [`copy_in`], the files copied by `copy`, given the source and where to write it.
fn copy_in_by(
    copy: impl FnOnce(&Path, &Path) -> io::Result<()>,
    source: &Path,
    folder: &Path,
) -> Result<(), CopyInError> {
    // Resolved, or a path through `..` or a link would hide that one holds the other.
    if fs::canonicalize(folder)?.starts_with(fs::canonicalize(source)?) {
        return Err(CopyInError::HoldsFolder);
    }
    let Some(name) = source.file_name() else {
        let refused = "a whole drive cannot be copied";
        return Err(io::Error::new(io::ErrorKind::InvalidInput, refused).into());
    };
    let target = folder.join(name);
    if target.try_exists()? {
        return Err(CopyInError::NameTaken);
    }
    let mut copying = name.to_owned();
    copying.push(COPYING);
    let copying = folder.join(copying);
    remove(&copying)?;
    let copied = copy(source, &copying)
        .map_err(CopyInError::from)
        .and_then(|()| put_in_place(&target, || fs::rename(&copying, &target)));
    if copied.is_err() {
        #[expect(
            clippy::let_underscore_must_use,
            reason = "the copy's own error is the one to report, and the next copy of that name \
                      clears what stays"
        )]
        let _ = remove(&copying);
    }
    copied
}

/// Gives the whole copy its own name, `target`, by `rename`. The name is looked for again before
/// each attempt: it may have been taken meanwhile, and a rename replaces a file without a word.
fn put_in_place(
    target: &Path,
    mut rename: impl FnMut() -> io::Result<()>,
) -> Result<(), CopyInError> {
    let mut taken = false;
    retry_while_locked(|| {
        taken = target.try_exists()?;
        if taken {
            return Ok(());
        }
        rename()
    })?;
    if taken {
        return Err(CopyInError::NameTaken);
    }
    Ok(())
}

/// Copies the folder or the file `source` to `target`.
fn copy(source: &Path, target: &Path) -> io::Result<()> {
    if source.is_dir() {
        copy_tree(source, target)
    } else {
        fs::copy(source, target).map(|_| ())
    }
}

/// Copies every file under `source` to the same path under `target`, folders created as
/// needed.
pub fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let into = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &into)?;
        } else {
            fs::copy(entry.path(), into)?;
        }
    }
    Ok(())
}

/// Removes the folder or the file `path`, if there is one.
fn remove(path: &Path) -> io::Result<()> {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match removed {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;

    /// A folder of the test's own, holding an empty `exports` and, beside it, what a member
    /// drops: the export `co Full`, a file and a subfolder's, and the archive `co Midcup.7z`.
    fn scene(name: &str) -> PathBuf {
        let root = test_scratch::fresh(&test_scratch::build_folder(), name);
        fs::create_dir(root.join("exports")).unwrap();
        fs::create_dir_all(root.join("co Full/Players/05 - Hibiki")).unwrap();
        fs::write(root.join("co Full/colors.txt"), "#c11200").unwrap();
        fs::write(root.join(FACE), "a face").unwrap();
        fs::write(root.join("co Midcup.7z"), "an archive").unwrap();
        root
    }

    const FACE: &str = "co Full/Players/05 - Hibiki/face.dds";

    /// Every file and folder under `folder`: its path from there, and a file's bytes.
    fn tree(folder: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut found = BTreeMap::new();
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = PathBuf::from(path.file_name().unwrap());
            if path.is_dir() {
                let below = tree(&path).into_iter();
                found.extend(below.map(|(path, bytes)| (name.join(path), bytes)));
                found.insert(name, None);
            } else {
                found.insert(name, Some(fs::read(&path).unwrap()));
            }
        }
        found
    }

    /// Asserts that copying `source` into `folder` is refused as `wanted` says, and writes
    /// nothing there.
    fn refused(source: &Path, folder: &Path, wanted: fn(&CopyInError) -> bool) {
        let before = tree(folder);
        let error = copy_in(source, folder).unwrap_err();
        assert!(wanted(&error), "{}: {error:?}", source.display());
        assert_eq!(tree(folder), before, "{}", source.display());
    }

    #[test]
    fn a_folder_and_a_file_are_copied_whole_and_stay_where_they_were() {
        let root = scene("copy_in_whole");
        let exports = root.join("exports");
        let folder = tree(&root.join("co Full"));
        assert_eq!(folder.len(), 4, "premise: {folder:?}");

        copy_in(&root.join("co Full"), &exports).unwrap();
        copy_in(&root.join("co Midcup.7z"), &exports).unwrap();

        assert_eq!(tree(&exports.join("co Full")), folder);
        assert_eq!(
            fs::read(exports.join("co Midcup.7z")).unwrap(),
            b"an archive"
        );
        assert_eq!(fs::read_dir(&exports).unwrap().count(), 2, "nothing else");
        assert_eq!(tree(&root.join("co Full")), folder, "the original");
        assert!(root.join("co Midcup.7z").exists(), "the original");
    }

    /// What lists the folder during the copy finds no export of that name.
    #[test]
    fn a_copy_stands_under_a_name_of_its_own_until_it_is_whole() {
        let root = scene("copy_in_meanwhile");
        let exports = root.join("exports");
        for name in ["co Full", "co Midcup.7z"] {
            let copying = exports.join(format!("{name}.copying"));
            let mut whole = false;
            let watched = |source: &Path, target: &Path| {
                copy(source, target)?;
                assert_eq!(target, copying);
                assert!(!exports.join(name).exists(), "{name}, not in place yet");
                whole = true;
                Ok(())
            };
            copy_in_by(watched, &root.join(name), &exports).unwrap();
            assert!(whole && exports.join(name).exists(), "{name}, in place");
            assert!(!copying.exists(), "{name}, renamed");
        }
    }

    #[test]
    fn a_name_the_folder_holds_is_refused() {
        let root = scene("copy_in_taken");
        let exports = root.join("exports");
        fs::create_dir(exports.join("co Full")).unwrap();
        fs::write(exports.join("co Full/notes.txt"), "the one there").unwrap();
        fs::write(exports.join("co Midcup.7z"), "the one there").unwrap();
        // A copy begun before the refusal would clear what an earlier one left.
        fs::write(exports.join("co Full.copying"), "left").unwrap();
        fs::write(exports.join("co Midcup.7z.copying"), "left").unwrap();
        for name in ["co Full", "co Midcup.7z"] {
            refused(&root.join(name), &exports, |error| {
                matches!(error, CopyInError::NameTaken)
            });
        }
    }

    /// Whether two cases of a name are one is the file system's to say, so the test asks it.
    #[test]
    fn a_name_in_another_case_is_taken_where_the_file_system_folds_it() {
        let root = scene("copy_in_taken_case");
        let exports = root.join("exports");
        fs::write(exports.join("CO MIDCUP.7Z"), "the one there").unwrap();
        let folds = exports.join("co Midcup.7z").exists();
        let copied = copy_in(&root.join("co Midcup.7z"), &exports);
        assert_eq!(matches!(copied, Err(CopyInError::NameTaken)), folds);
        assert_eq!(
            fs::read(exports.join("CO MIDCUP.7Z")).unwrap(),
            b"the one there"
        );
    }

    /// The name was free when the copy began, and is taken when it is whole. The copy is removed.
    #[test]
    fn a_name_taken_during_the_copy_is_not_replaced() {
        let root = scene("copy_in_taken_since");
        let exports = root.join("exports");
        fs::write(root.join("there.7z"), "the one there").unwrap();
        fs::create_dir(root.join("there")).unwrap();
        for (name, there) in [("co Midcup.7z", "there.7z"), ("co Full", "there")] {
            let (there, target) = (root.join(there), exports.join(name));
            let mut before = tree(&exports);
            let taken = |source: &Path, copying: &Path| {
                copy(source, copying)?;
                copy(&there, &target)
            };
            let error = copy_in_by(taken, &root.join(name), &exports).unwrap_err();
            assert!(matches!(error, CopyInError::NameTaken), "{error:?}");
            before.insert(
                name.into(),
                there.is_file().then(|| b"the one there".to_vec()),
            );
            assert_eq!(tree(&exports), before, "{name}");
        }
    }

    /// The first attempt is refused, as while an antivirus reads the copy, and the name is taken
    /// before the second.
    #[test]
    fn a_name_taken_between_two_attempts_is_not_replaced() {
        let root = scene("copy_in_taken_between");
        let (copying, target) = (root.join("co Midcup.7z"), root.join("exports/co Midcup.7z"));
        let mut attempts = 0;
        let error = put_in_place(&target, || {
            attempts += 1;
            if attempts == 1 {
                fs::write(&target, "the one there")?;
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            fs::rename(&copying, &target)
        })
        .unwrap_err();
        assert!(matches!(error, CopyInError::NameTaken), "{error:?}");
        assert_eq!(attempts, 1, "no rename once the name is taken");
        assert_eq!(fs::read(&target).unwrap(), b"the one there");
    }

    #[test]
    fn a_folder_that_holds_the_target_is_refused_however_it_is_spelled() {
        let root = scene("copy_in_holds");
        let exports = root.join("exports");
        for source in [
            exports.clone(),
            root.clone(),
            root.join("co Full/.."),
            root.join("co Full/../exports"),
            exports.join("../.."),
        ] {
            refused(&source, &exports, |error| {
                matches!(error, CopyInError::HoldsFolder)
            });
        }
        // The target's name begins with this one's, and is not inside it.
        fs::create_dir(root.join("exp")).unwrap();
        copy_in(&root.join("exp"), &exports).unwrap();
        assert!(exports.join("exp").is_dir());
    }

    /// Makes the file `path` one that cannot be copied, until what this returns is dropped: held
    /// open for itself alone on Windows, a link to nothing elsewhere.
    fn uncopyable(path: &Path) -> Option<fs::File> {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let alone = fs::File::options().read(true).share_mode(0).open(path);
            Some(alone.unwrap())
        }
        #[cfg(not(windows))]
        {
            fs::remove_file(path).unwrap();
            std::os::unix::fs::symlink("nothing", path).unwrap();
            None
        }
    }

    #[test]
    fn a_copy_that_fails_midway_leaves_nothing() {
        let root = scene("copy_in_fails");
        let _held = uncopyable(&root.join(FACE));
        refused(&root.join("co Full"), &root.join("exports"), |error| {
            matches!(error, CopyInError::Failed(_))
        });
    }

    /// An antivirus may still read a file just copied, and Windows then refuses to rename its
    /// folder. The time is a floor, which a slow machine only passes by more.
    #[cfg(windows)]
    #[test]
    fn a_copy_another_program_holds_is_renamed_again_until_it_gives_up() {
        let root = scene("copy_in_locked");
        let _held = uncopyable(&root.join(FACE));
        let begun = std::time::Instant::now();
        let (copying, target) = (root.join("co Full"), root.join("exports/co Full"));
        let error = put_in_place(&target, || fs::rename(&copying, &target)).unwrap_err();
        assert!(matches!(error, CopyInError::Failed(_)), "{error:?}");
        assert!(begun.elapsed().as_secs() >= 1, "{:?}", begun.elapsed());
        assert!(!target.exists(), "nothing took the name");
    }

    #[test]
    fn what_a_copy_cut_short_left_is_cleared_first() {
        let root = scene("copy_in_leftover");
        let exports = root.join("exports");
        fs::create_dir_all(exports.join("co Full.copying/Kits/p1")).unwrap();
        fs::write(exports.join("co Full.copying/Kits/p1/kit.dds"), "old").unwrap();
        fs::write(exports.join("co Midcup.7z.copying"), "an arch").unwrap();
        for name in ["co Full", "co Midcup.7z"] {
            copy_in(&root.join(name), &exports).unwrap();
        }
        assert_eq!(tree(&exports.join("co Full")), tree(&root.join("co Full")));
        assert_eq!(fs::read_dir(&exports).unwrap().count(), 2, "no leftover");
    }

    /// What `run` returns, run while the file `path` cannot be removed: held open for itself
    /// alone on Windows, in a folder that takes no change elsewhere.
    fn while_unremovable<T>(path: &Path, run: impl FnOnce() -> T) -> T {
        #[cfg(windows)]
        {
            let _held = uncopyable(path);
            run()
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            // Held open, not found again by its path, which `run` may have renamed.
            let folder = fs::File::open(path.parent().unwrap()).unwrap();
            let allow = |mode| {
                folder
                    .set_permissions(fs::Permissions::from_mode(mode))
                    .unwrap();
            };
            allow(0o555);
            let returned = run();
            allow(0o755);
            returned
        }
    }

    /// Copied over what stays, the export would hold the old copy's files too.
    #[test]
    fn a_leftover_that_cannot_be_cleared_stops_the_copy() {
        let root = scene("copy_in_leftover_held");
        let exports = root.join("exports");
        let left = exports.join("co Full.copying/Kits/p1/kit.dds");
        fs::create_dir_all(left.parent().unwrap()).unwrap();
        fs::write(&left, "old").unwrap();
        let (removed, copied) = while_unremovable(&left, || {
            (
                remove(&exports.join("co Full.copying")),
                copy_in(&root.join("co Full"), &exports),
            )
        });
        // Windows refuses to rename a folder holding an open file too, so the copy's failure
        // alone would not say which step stopped it.
        assert!(removed.is_err(), "{removed:?}");
        assert!(matches!(copied, Err(CopyInError::Failed(_))), "{copied:?}");
        assert!(!exports.join("co Full").exists(), "nothing took the name");
    }
}

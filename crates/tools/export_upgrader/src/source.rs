//! The input (`spec/export_upgrader.md` step 1): an old export — a folder, a
//! `.zip` or a `.7z` — listed to its root, then read file by file. The root is
//! the input's own, or its one wrapper folder's when the top level is no
//! export's, old or already upgraded; OS artifacts and `*.fpk.xml` files are left
//! out of the listing and never reported. An archive's names that Windows can't
//! hold are cleaned. The root's entries also tell an export already in the UTW
//! format from an old one.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use aesthetics_export::is_os_artifact;
use archives::Archive;
use vtree::{PathError, ScopePath};

use crate::note;
use crate::players::clean_folder_name;
use crate::referees::find_refs_txt;

/// Why a source could not be listed or read (`export_extract_failed`): the
/// path that failed, as the file system spells it, and the reason.
#[derive(Debug)]
pub(crate) struct SourceFailure {
    /// The file or folder that could not be read.
    pub(crate) path: String,
    /// The reason, from the operating system or the archive reader.
    pub(crate) error: String,
}

/// An old export opened for reading (step 1): its name, and its files and
/// folders below its root.
pub(crate) struct OldExport {
    /// The folder or the archive file.
    pub(crate) path: PathBuf,
    /// The folder's name, or the archive file's stem.
    pub(crate) name: String,
    /// Every file below the root, OS artifacts and `*.fpk.xml` left out:
    /// `/`-joined paths relative to the root, sorted.
    pub(crate) files: Vec<String>,
    /// Every folder below the root, the same way.
    pub(crate) folders: Vec<String>,
    /// The root's prefix in the source: `""` or `co Spring/`.
    prefix: String,
    /// The pairs of top folder and child path flattened by step 1's
    /// same-named subfolder rule (`faces` → `faces/faces`), whose level
    /// [`Self::stored`] puts back.
    flattened: Vec<(String, String)>,
    reader: Reader,
}

/// What `read` reads through: the source folder, or the archive opened by
/// `Archive::open`.
enum Reader {
    Folder,
    Archive {
        archive: Archive<File>,
        /// Each file listed under a cleaned path ([`clean_path`]), with the
        /// path the archive has it under.
        cleaned: BTreeMap<String, String>,
    },
}

impl OldExport {
    /// Opens the export at `path`, a folder or an archive (the caller has
    /// already checked it is one), and lists it to its root. A folder's name
    /// that is not UTF-8, a path that cannot name a scope path (an archive's
    /// once cleaned), and an archive that does not open refuse the source.
    pub(crate) fn open(path: &Path) -> Result<OldExport, SourceFailure> {
        let name = source_name(path);
        let (files, folders, reader) = if path.is_dir() {
            let (files, folders) = list_folder(path)?;
            (paths_only(files), folders, Reader::Folder)
        } else {
            let archive = Archive::open(path).map_err(|error| failure(path, &error))?;
            let (files, cleaned) = clean_files(&archive)?;
            let folders = archive.folders().iter();
            let mut folders: Vec<String> = folders
                .map(|folder| clean_path(folder))
                .collect::<Result<_, _>>()?;
            // A writer may list no directory entries: a file's folders still
            // exist.
            for file in &files {
                let mut ancestor = file.as_str();
                while let Some((parent, _)) = ancestor.rsplit_once('/') {
                    folders.push(parent.to_owned());
                    ancestor = parent;
                }
            }
            (files, folders, Reader::Archive { archive, cleaned })
        };
        let (files, folders) = below_root(files, folders);
        let prefix = root_prefix(&files, &folders);
        let (files, folders) = strip_prefix(files, folders, &prefix);
        let (files, folders, flattened) = flatten_same_named(files, folders);
        check_paths(&files, &folders)?;
        Ok(OldExport {
            path: path.to_path_buf(),
            name,
            files,
            folders,
            prefix,
            flattened,
            reader,
        })
    }

    /// The bytes of the file at `path`, a path of `files` below the root. A
    /// failure names `path` as given: the export-relative path the report
    /// scopes to.
    pub(crate) fn read(&mut self, path: &str) -> Result<Vec<u8>, SourceFailure> {
        let stored = self.stored(path);
        match &mut self.reader {
            Reader::Folder => fs::read(self.path.join(stored)).map_err(|error| SourceFailure {
                path: path.to_owned(),
                error: error.to_string(),
            }),
            Reader::Archive { archive, cleaned } => {
                let entry = cleaned.get(&stored).unwrap_or(&stored);
                archive.read(entry).map_err(|error| SourceFailure {
                    path: path.to_owned(),
                    error: error.to_string(),
                })
            }
        }
    }

    /// `path`, a path below the root, as the source's listing had it: under the
    /// root's prefix, and with the level of a flattened same-named subfolder
    /// put back. `Faces/XXX15/x` is stored `Faces/Faces/XXX15/x` (the child's
    /// own spelling, `Kit Configs/x` → `Kit Configs/kit configs/x`).
    fn stored(&self, path: &str) -> String {
        if let Some((top, rest)) = path.split_once('/')
            && let Some((_, child)) = self.flattened.iter().find(|(name, _)| name.as_str() == top)
        {
            return format!("{}{child}/{rest}", self.prefix);
        }
        format!("{}{path}", self.prefix)
    }

    /// Where the file or folder at `path`, a path below the root, is on disk;
    /// `None` in an archive.
    pub(crate) fn on_disk(&self, path: &str) -> Option<PathBuf> {
        match self.reader {
            Reader::Folder => Some(self.path.join(self.stored(path))),
            Reader::Archive { .. } => None,
        }
    }
}

/// Whether `path` names a `.zip` or a `.7z`, by its extension compared
/// ASCII-case-insensitively, as Windows treats file names.
pub(crate) fn is_archive(path: &Path) -> bool {
    let extension = path.extension().and_then(|ext| ext.to_str());
    extension.is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("7z"))
}

/// The export's name as the path gives it (step 1): the folder's name, or the
/// archive file's stem.
pub(crate) fn source_name(path: &Path) -> String {
    if path.is_dir() {
        file_name(path)
    } else {
        path.file_stem().map_or_else(
            || file_name(path),
            |stem| stem.to_string_lossy().into_owned(),
        )
    }
}

/// The folder or file name at the end of `path`; the caller's resolved path
/// always has one (`resolve_input` in `upgrade/mod.rs`).
fn file_name(path: &Path) -> String {
    path.file_name()
        .expect("the resolved path always has a file name")
        .to_string_lossy()
        .into_owned()
}

/// The folder names step 1 knows an old export's root holds, matched in any
/// letter case; in a referee export without `Players/` a root folder not
/// among them is a referee's.
pub(crate) const OLD_FOLDERS: [&str; 11] = [
    "faces",
    "boots",
    "gloves",
    "kit configs",
    "kit textures",
    "common",
    "portraits",
    "collars",
    "logo",
    "other",
    "players",
];

/// Whether `files`' and `folders`' direct entries — the paths holding one
/// segment — are something an old export's root holds (steps 1 and 9, names in
/// any letter case): a Note, or a `Faces`, `Boots`, `Gloves`, `Kit Configs`,
/// `Kit Textures`, `Common`, `Portraits`, `Collars`, `Logo`, `Other` or
/// `Players` folder, or a `refs.txt` or `refs list.txt` file.
pub(crate) fn holds_old_export(files: &[String], folders: &[String]) -> bool {
    files.iter().filter(|path| !path.contains('/')).any(|name| {
        note::is_note_name(name)
            || name.eq_ignore_ascii_case("refs.txt")
            || name.eq_ignore_ascii_case("refs list.txt")
    }) || folders
        .iter()
        .filter(|path| !path.contains('/'))
        .any(|name| {
            OLD_FOLDERS
                .iter()
                .any(|known| name.eq_ignore_ascii_case(known))
        })
}

/// The folders that only the old format has at a team export's root, matched in
/// any letter case. `Collars` is in both: an upgrade carries it over.
const OLD_ONLY_FOLDERS: [&str; 5] = ["faces", "kit configs", "kit textures", "logo", "other"];

/// Whether `files`' and `folders`' direct entries are those of an export
/// already in the UTW format, names in any letter case:
/// - a team's: a `Players` or `Kits` folder, and none of `OLD_ONLY_FOLDERS`;
/// - a referee export's, when `referees`: a `players.txt` file, and no old
///   list ([`find_refs_txt`]).
///
/// A Note is no sign of the old format: the `notes.txt` an upgrade writes
/// counts as one.
pub(crate) fn is_already_upgraded(files: &[String], folders: &[String], referees: bool) -> bool {
    let holds = |entries: &[String], name: &str| {
        let mut entries = entries.iter();
        entries.any(|entry| entry.eq_ignore_ascii_case(name))
    };
    if referees {
        return holds(files, "players.txt") && find_refs_txt(files).is_none();
    }
    let holds_folder = |name: &&str| holds(folders, name);
    ["players", "kits"].iter().any(holds_folder) && !OLD_ONLY_FOLDERS.iter().any(holds_folder)
}

/// Whether `name` (a file's own name) ends in `.fpk.xml`, ASCII
/// case-insensitive (step 1): the source-side list of an FPK's members,
/// which the compiler writes from the folder's own files — carried, each
/// would make a `file_not_used` Warning at every compile.
fn is_fpk_xml(name: &str) -> bool {
    name.get(name.len().saturating_sub(8)..)
        .is_some_and(|tail| tail.eq_ignore_ascii_case(".fpk.xml"))
}

/// The listing's entries below its root: OS artifacts and `*.fpk.xml` left
/// out, sorted.
fn below_root(files: Vec<String>, folders: Vec<String>) -> (Vec<String>, Vec<String>) {
    let mut files: Vec<String> = files
        .into_iter()
        .filter(|path| {
            let name = path.rsplit('/').next().unwrap_or(path.as_str());
            !is_os_artifact(name) && !is_fpk_xml(name)
        })
        .collect();
    let mut folders = folders;
    files.sort();
    folders.sort();
    folders.dedup();
    (files, folders)
}

/// The root's prefix in the listing: `""`, or the one top-level folder's name
/// with a slash when the top level holds nothing an old export holds and no
/// file (OS artifacts aside) beside it. An upgraded export of kits alone is a
/// `Kits` folder and nothing beside it, which is no wrapper. Applied once: the
/// AET page packs an export inside one main folder.
fn root_prefix(files: &[String], folders: &[String]) -> String {
    if holds_old_export(files, folders) || is_already_upgraded(files, folders, false) {
        return String::new();
    }
    let top_files: Vec<&String> = files.iter().filter(|path| !path.contains('/')).collect();
    let top_folders: Vec<&String> = folders.iter().filter(|path| !path.contains('/')).collect();
    match (top_folders.as_slice(), top_files.as_slice()) {
        ([wrapper], []) => format!("{wrapper}/"),
        _ => String::new(),
    }
}

/// Step 1's same-named subfolder rule: a top folder holding nothing but one
/// subfolder of its own name, letter case aside (`Faces/Faces/`, `Kit
/// Configs/kit configs/`), is read as that subfolder, one level — `Other` and
/// `Common` (any case) aside, and a folder holding the subfolder beside
/// anything else is not flattened. Returns the listing with the doubled
/// levels removed and the (top, child) pairs flattened, which
/// [`OldExport::stored`] maps the paths back with.
fn flatten_same_named(
    mut files: Vec<String>,
    mut folders: Vec<String>,
) -> (Vec<String>, Vec<String>, Vec<(String, String)>) {
    let mut doubled = Vec::new();
    for name in folders
        .iter()
        .filter(|path| !path.contains('/'))
        .cloned()
        .collect::<Vec<_>>()
    {
        if name.eq_ignore_ascii_case("other") || name.eq_ignore_ascii_case("common") {
            continue;
        }
        let prefix = format!("{name}/");
        let direct_file = files
            .iter()
            .any(|file| file.starts_with(&prefix) && !file[prefix.len()..].contains('/'));
        let children: Vec<&String> = folders
            .iter()
            .filter(|folder| folder.starts_with(&prefix) && !folder[prefix.len()..].contains('/'))
            .collect();
        if direct_file || children.len() != 1 {
            continue;
        }
        if children[0][prefix.len()..].eq_ignore_ascii_case(&name) {
            doubled.push((name, children[0].clone()));
        }
    }
    let mut flattened = Vec::new();
    for (name, child) in doubled {
        // The child's segment comes off: `Faces/Faces/x` reads `Faces/x`, and
        // a child in another letter case reads under the top's spelling
        // (`Kit Configs/kit configs/x` → `Kit Configs/x`).
        let prefix = format!("{child}/");
        let strip = |path: &String| {
            if *path == child {
                name.clone()
            } else if let Some(rest) = path.strip_prefix(&prefix) {
                format!("{name}/{rest}")
            } else {
                path.clone()
            }
        };
        files = files.iter().map(&strip).collect();
        folders = folders.iter().map(&strip).collect();
        flattened.push((name, child));
    }
    folders.sort();
    folders.dedup();
    files.sort();
    (files, folders, flattened)
}

/// The listing with `prefix` stripped from every entry below it; the wrapper's
/// own folder entry goes with it.
fn strip_prefix(
    files: Vec<String>,
    folders: Vec<String>,
    prefix: &str,
) -> (Vec<String>, Vec<String>) {
    if prefix.is_empty() {
        return (files, folders);
    }
    let strip = |path: &String| path.strip_prefix(prefix).map(str::to_owned);
    let files = files.iter().filter_map(strip).collect();
    let folders = folders.iter().filter_map(strip).collect();
    (files, folders)
}

/// The files of `archive`, each under its path cleaned by [`clean_path`], and
/// of the paths that changed, the one the archive has. A cleaned path that
/// another file takes too, letter case aside, refuses the source: one of the
/// two would be lost.
fn clean_files(
    archive: &Archive<File>,
) -> Result<(Vec<String>, BTreeMap<String, String>), SourceFailure> {
    let mut files = Vec::new();
    let mut cleaned = BTreeMap::new();
    // Each path taken, folded, with the archive's own path where it was cleaned.
    let mut taken: BTreeMap<String, Option<&str>> = BTreeMap::new();
    for entry in archive.entries() {
        let path = clean_path(&entry.path)?;
        let stored = (path != entry.path).then_some(entry.path.as_str());
        // Two paths that differ in letter case alone and were not cleaned are
        // left to the rules for two files of one output path.
        if let Some(other) = taken.insert(vtree::fold_name(&path), stored)
            && let Some(clash) = stored.or(other)
        {
            return Err(SourceFailure {
                path: clash.to_owned(),
                error: "another file of the archive ends up with the same name on Windows"
                    .to_owned(),
            });
        }
        if let Some(stored) = stored {
            cleaned.insert(path.clone(), stored.to_owned());
        }
        files.push(path);
    }
    Ok((files, cleaned))
}

/// `path`, an archive's, with each segment Windows can't hold cleaned as a
/// player's name is ([`clean_folder_name`]); every other segment stays as
/// written, a leading space included. A path that still names no scope path (a
/// segment with nothing left, `.` or `..`) refuses the source.
fn clean_path(path: &str) -> Result<String, SourceFailure> {
    let mut cleaned = path.to_owned();
    while let Err(error) = ScopePath::new(&cleaned) {
        let clean = match &error {
            PathError::InvalidSegment { segment } => {
                clean_folder_name(segment).map(|name| (segment, name))
            }
            PathError::Empty
            | PathError::Absolute
            | PathError::Traversal
            | PathError::EmptySegment => None,
        };
        let Some((refused, name)) = clean else {
            return Err(SourceFailure {
                path: path.to_owned(),
                error: error.to_string(),
            });
        };
        let segments = cleaned.split('/');
        let segments = segments.map(|segment| if segment == refused { &name } else { segment });
        cleaned = segments.collect::<Vec<_>>().join("/");
    }
    Ok(cleaned)
}

/// Every listed path must name a scope path, or the source is refused: a file
/// that cannot be scoped could not be reported or migrated.
fn check_paths(files: &[String], folders: &[String]) -> Result<(), SourceFailure> {
    for path in files.iter().chain(folders) {
        ScopePath::new(path).map_err(|error| SourceFailure {
            path: path.clone(),
            error: error.to_string(),
        })?;
    }
    Ok(())
}

/// A folder's listing: every file (its `/`-joined relative path and its size)
/// and every folder below it.
pub(crate) type FolderListing = (Vec<(String, u64)>, Vec<String>);

/// The listing of `folder` below its root, in walk order. Shared by the
/// input's folder sources and the output's validation listing.
pub(crate) fn list_folder(folder: &Path) -> Result<FolderListing, SourceFailure> {
    let mut files = Vec::new();
    let mut folders = Vec::new();
    walk(folder, "", &mut files, &mut folders)?;
    Ok((files, folders))
}

/// Lists `folder` (at `prefix` within the source) and everything below it into
/// `files` and `folders`.
fn walk(
    folder: &Path,
    prefix: &str,
    files: &mut Vec<(String, u64)>,
    folders: &mut Vec<String>,
) -> Result<(), SourceFailure> {
    for entry in fs::read_dir(folder).map_err(|error| failure(folder, &error))? {
        let entry = entry.map_err(|error| failure(folder, &error))?;
        let path = entry.path();
        let name = entry.file_name();
        // Export paths are UTF-8 strings from here on (`ScopePath`); a name
        // that is not cannot be represented, so the source is refused rather
        // than misnamed.
        let Some(name) = name.to_str() else {
            return Err(SourceFailure {
                path: path.display().to_string(),
                error: "the name is not valid UTF-8".to_owned(),
            });
        };
        let relative = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix}/{name}")
        };
        let metadata = fs::metadata(&path).map_err(|error| failure(&path, &error))?;
        if metadata.is_dir() {
            folders.push(relative.clone());
            walk(&path, &relative, files, folders)?;
        } else {
            files.push((relative, metadata.len()));
        }
    }
    Ok(())
}

fn paths_only(files: Vec<(String, u64)>) -> Vec<String> {
    files.into_iter().map(|(path, _)| path).collect()
}

fn failure(path: &Path, error: &impl Display) -> SourceFailure {
    SourceFailure {
        path: path.display().to_string(),
        error: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;
    use crate::test_support::scratch;

    /// `files` and `folders` as `below_root`'s caller builds them (unsorted is
    /// fine: it sorts).
    fn listing(files: &[&str], folders: &[&str]) -> (Vec<String>, Vec<String>) {
        below_root(
            files.iter().map(|path| (*path).to_owned()).collect(),
            folders.iter().map(|path| (*path).to_owned()).collect(),
        )
    }

    #[test]
    fn a_wrapper_folder_becomes_the_root() {
        let (files, folders) = listing(
            &["co Spring/co Note.txt", "co Spring/Other/readme.txt"],
            &["co Spring", "co Spring/Other"],
        );
        let prefix = root_prefix(&files, &folders);
        assert_eq!(prefix, "co Spring/");
        assert_eq!(
            strip_prefix(files, folders, &prefix),
            (
                vec!["Other/readme.txt".to_owned(), "co Note.txt".to_owned()],
                vec!["Other".to_owned()]
            )
        );
    }

    #[test]
    fn a_wrapper_beside_another_file_is_not_unwrapped() {
        let (files, folders) = listing(&["co Spring/co Note.txt", "readme.pdf"], &["co Spring"]);
        assert_eq!(root_prefix(&files, &folders), "");
        // And a wrapper beside a second folder is not either.
        let (files, folders) = listing(
            &["co Spring/co Note.txt", "extra/x.txt"],
            &["co Spring", "extra"],
        );
        assert_eq!(root_prefix(&files, &folders), "");
    }

    #[test]
    fn a_top_level_os_artifact_is_aside_for_the_root_rule() {
        let (files, folders) = listing(&["co Spring/co Note.txt", "Thumbs.db"], &["co Spring"]);
        assert_eq!(root_prefix(&files, &folders), "co Spring/");
    }

    /// Opens a `.zip`, in the scratch folder `name`, that holds `files`: each
    /// one's path in the archive and its bytes. A path that ends in `/` is a
    /// folder's entry, and its bytes are ignored.
    fn open_zip(name: &str, files: &[(&str, &[u8])]) -> Result<OldExport, SourceFailure> {
        let path = scratch(name).join("co Spring.zip");
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        for (file, bytes) in files {
            let options = zip::write::SimpleFileOptions::default();
            if file.ends_with('/') {
                writer.add_directory(*file, options).unwrap();
                continue;
            }
            writer.start_file(*file, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
        OldExport::open(&path)
    }

    /// Each file `export` lists, with the bytes `read` gives for it.
    fn contents(export: &mut OldExport) -> Vec<(String, Vec<u8>)> {
        let files = export.files.clone();
        let read = files.into_iter().map(|path| {
            let bytes = export.read(&path).unwrap();
            (path, bytes)
        });
        read.collect()
    }

    #[test]
    fn an_archives_unholdable_names_are_cleaned_and_read_back() {
        let mut export = open_zip(
            "source_cleaned",
            &[
                ("co Spring /", b""),
                ("co Spring /Faces/Faces/XXX05 - A./what?.dds", b"what"),
                ("co Spring /Faces/Faces/ XXX06 - B/a.dds", b"kept"),
                // Listed for the empty folder below it: parents are added for files alone.
                ("co Spring /Gloves/", b""),
                ("co Spring /Gloves/g0432 - EMPTY /", b""),
            ],
        )
        .unwrap();
        // The wrapper's name and the doubled folder's are clean before the root
        // is looked for, and the leading space, which Windows takes, stays.
        assert_eq!(
            contents(&mut export),
            [
                ("Faces/ XXX06 - B/a.dds".to_owned(), b"kept".to_vec()),
                ("Faces/XXX05 - A/what.dds".to_owned(), b"what".to_vec()),
            ]
        );
        assert_eq!(
            export.folders,
            [
                "Faces",
                "Faces/ XXX06 - B",
                "Faces/XXX05 - A",
                "Gloves",
                "Gloves/g0432 - EMPTY"
            ]
        );
    }

    #[test]
    fn two_folders_cleaned_to_one_name_keep_the_files_of_both() {
        let mut export = open_zip(
            "source_folders_meet",
            &[
                ("Faces/XXX05 - A/a.dds", b"a"),
                ("Faces/XXX05 - A?/b.dds", b"b"),
            ],
        )
        .unwrap();
        assert_eq!(
            contents(&mut export),
            [
                ("Faces/XXX05 - A/a.dds".to_owned(), b"a".to_vec()),
                ("Faces/XXX05 - A/b.dds".to_owned(), b"b".to_vec()),
            ]
        );
        assert_eq!(export.folders, ["Faces", "Faces/XXX05 - A"]);
    }

    #[test]
    fn two_files_cleaned_to_one_path_refuse_the_source() {
        let cleaned = "Faces/XXX05 - A?/b.dds";
        // In either order, and in another letter case: the cleaned one is named.
        for (name, files) in [
            ("source_files_meet", ["Faces/XXX05 - A/b.dds", cleaned]),
            ("source_files_meet_late", [cleaned, "Faces/XXX05 - A/B.DDS"]),
        ] {
            let Err(failure) = open_zip(name, &files.map(|file| (file, &b"b"[..]))) else {
                panic!("{name}: accepted two files under one path");
            };
            assert_eq!(failure.path, cleaned, "{name}");
        }
        // Two names that Windows takes and that differ in letter case alone are
        // no cleaning's doing: they are listed as they are.
        let files = ["Common/a.dds", "Common/A.DDS"].map(|file| (file, &b"a"[..]));
        assert_eq!(open_zip("source_case", &files).unwrap().files.len(), 2);
    }

    #[test]
    fn a_path_that_cannot_name_a_scope_path_refuses_the_source() {
        // Nothing is left of the first two names once cleaned; the others are
        // no name with a character too many.
        for (index, path) in [
            "Faces/?/a.dds",
            "Faces/...",
            "Faces/./a.dds",
            "../a.dds",
            "C:/a.dds",
        ]
        .into_iter()
        .enumerate()
        {
            let files = [("Common/a.dds", &b"a"[..]), (path, b"a")];
            let Err(failure) = open_zip(&format!("source_refused_{index}"), &files) else {
                panic!("accepted {path}");
            };
            assert!(
                failure.path == path || failure.error.contains(path),
                "{path}: {failure:?}"
            );
        }
        // A folder's names are not cleaned: a file system that lets a name end
        // in a space (Linux's do) gives one the source is refused for.
        let Err(failure) = check_paths(&["Other /readme.txt".to_owned()], &[]) else {
            panic!("accepted a trailing-space segment");
        };
        assert_eq!(failure.path, "Other /readme.txt");
        assert!(!failure.error.is_empty());
        // And a clean listing passes.
        assert!(check_paths(&["Other/readme.txt".to_owned()], &["Other".to_owned()]).is_ok());
    }

    #[test]
    fn an_archive_is_named_so_in_any_letter_case() {
        assert!(is_archive(Path::new("co Spring.ZIP")));
        assert!(is_archive(Path::new("co Spring.7Z")));
        assert!(is_archive(Path::new("co Spring.zip")));
        assert!(!is_archive(Path::new("co Spring.rar")));
    }

    #[test]
    fn a_refs_txt_in_any_letter_case_makes_an_old_export() {
        assert!(holds_old_export(&["Refs.txt".to_owned()], &[]));
    }

    #[test]
    fn the_root_s_entries_tell_an_export_already_upgraded() {
        const TEAM: bool = false;
        const REFEREES: bool = true;
        let cases: [(bool, &[&str], &[&str], bool); 21] = [
            (TEAM, &[], &["Kits"], true),
            (TEAM, &[], &["Players"], true),
            (TEAM, &["notes.txt"], &["Players", "Kits"], true),
            (TEAM, &[], &["KITS"], true),
            (TEAM, &[], &["Players", "Faces"], false),
            (TEAM, &[], &["Players", "Kit Configs"], false),
            (TEAM, &[], &["Players", "Kit Textures"], false),
            (TEAM, &[], &["Players", "Collars"], true),
            (TEAM, &[], &["Players", "Logo"], false),
            (TEAM, &[], &["Players", "OTHER"], false),
            (TEAM, &["Kits"], &[], false),
            (TEAM, &[], &["Boots", "Common"], false),
            // Below the root, neither format's folder counts.
            (TEAM, &[], &["Common", "Common/Players"], false),
            (TEAM, &[], &["Players", "Players/Other"], true),
            (TEAM, &["players.txt"], &["Common"], false),
            (REFEREES, &["Players.TXT"], &[], true),
            (REFEREES, &["players.txt"], &["Players", "Other"], true),
            (REFEREES, &["players.txt", "refs.txt"], &[], false),
            (REFEREES, &["players.txt", "Refs list.txt"], &[], false),
            (REFEREES, &["refs.txt"], &["Players"], false),
            (REFEREES, &[], &["Players"], false),
        ];
        let owned = |names: &[&str]| -> Vec<String> {
            let names = names.iter();
            names.map(|name| (*name).to_owned()).collect()
        };
        for (referees, files, folders, expected) in cases {
            let upgraded = is_already_upgraded(&owned(files), &owned(folders), referees);
            let case = format!("referees {referees}: files {files:?}, folders {folders:?}");
            assert_eq!(upgraded, expected, "{case}");
        }
    }

    #[test]
    fn an_other_folder_is_not_flattened_in_any_letter_case() {
        // `Other` (and `Common`) are the rule's exclusions; an `OTHER` pair
        // stays two levels.
        let (files, folders, flattened) = flatten_same_named(
            vec!["OTHER/OTHER/x.txt".to_owned()],
            vec!["OTHER".to_owned(), "OTHER/OTHER".to_owned()],
        );
        assert_eq!(files, ["OTHER/OTHER/x.txt".to_owned()]);
        assert_eq!(folders, ["OTHER".to_owned(), "OTHER/OTHER".to_owned()]);
        assert!(flattened.is_empty());
    }

    #[test]
    fn the_folders_stay_sorted_and_single_after_a_flatten() {
        // `Faces-X` sorts between `Faces` and `Faces/Faces`: the flattened
        // `Faces` lands away from the one already listed, so the listing
        // must be sorted and deduped again, not only deduped.
        let (_, folders, _) = flatten_same_named(
            vec![
                "Faces-X/a.txt".to_owned(),
                "Faces/Faces/XXX15 - A/f.fmdl".to_owned(),
            ],
            vec![
                "Faces".to_owned(),
                "Faces-X".to_owned(),
                "Faces/Faces".to_owned(),
                "Faces/Faces/XXX15 - A".to_owned(),
            ],
        );
        assert_eq!(
            folders,
            [
                "Faces".to_owned(),
                "Faces-X".to_owned(),
                "Faces/XXX15 - A".to_owned()
            ]
        );
    }

    #[test]
    fn a_same_named_subfolder_is_flattened_once_keeping_the_tops_spelling() {
        // `Faces/Faces/` flattens to `Faces/`; `Kit Configs/kit configs/` to
        // `Kit Configs/`, the top folder's spelling kept and each listed once.
        let (files, folders, flattened) = flatten_same_named(
            vec![
                "Faces/Faces/XXX15 - A/f.fmdl".to_owned(),
                "Kit Configs/kit configs/x.bin".to_owned(),
            ],
            vec![
                "Faces".to_owned(),
                "Faces/Faces".to_owned(),
                "Faces/Faces/XXX15 - A".to_owned(),
                "Kit Configs".to_owned(),
                "Kit Configs/kit configs".to_owned(),
            ],
        );
        assert_eq!(
            files,
            [
                "Faces/XXX15 - A/f.fmdl".to_owned(),
                "Kit Configs/x.bin".to_owned()
            ]
        );
        assert_eq!(
            folders,
            [
                "Faces".to_owned(),
                "Faces/XXX15 - A".to_owned(),
                "Kit Configs".to_owned()
            ]
        );
        assert_eq!(flattened.len(), 2);
    }

    #[test]
    fn common_and_a_folder_with_direct_files_are_not_flattened() {
        // `Common/Common/` is excluded by the rule; `Faces/` holding a direct
        // file beside the subfolder is not "one subfolder alone".
        let (files, folders, flattened) = flatten_same_named(
            vec![
                "Common/Common/a.dds".to_owned(),
                "Faces/readme.txt".to_owned(),
                "Faces/Faces/XXX15 - A/f.fmdl".to_owned(),
            ],
            vec![
                "Common".to_owned(),
                "Common/Common".to_owned(),
                "Faces".to_owned(),
                "Faces/Faces".to_owned(),
            ],
        );
        assert_eq!(files[0], "Common/Common/a.dds");
        assert!(folders.contains(&"Common/Common".to_owned()));
        assert!(flattened.is_empty());
    }

    #[test]
    fn fpk_xml_files_are_left_out_of_the_listing() {
        let (files, _) = listing(
            &[
                "XXX05 - Bob/face.fpk.xml",
                "XXX05 - Bob/face.fmdl",
                "k2180 - Bob/BOOTS.FPK.XML",
            ],
            &[],
        );
        assert_eq!(files, ["XXX05 - Bob/face.fmdl".to_owned()]);
    }

    #[test]
    fn an_old_exports_own_root_is_not_unwrapped() {
        let (files, folders) = listing(&["co Note.txt", "Other/readme.txt"], &["Other"]);
        assert_eq!(root_prefix(&files, &folders), "");
        // A referee export's `refs.txt` and `Players/` count the same way.
        let (files, folders) = listing(&["refs.txt"], &["Players"]);
        assert_eq!(root_prefix(&files, &folders), "");
        // As do the refs compiler's `Refs list.txt` and a referee folder
        // directly at the root.
        let (files, folders) = listing(&["Refs list.txt"], &["boston"]);
        assert!(holds_old_export(&files, &folders));
        assert_eq!(root_prefix(&files, &folders), "");
    }
}

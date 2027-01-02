//! The referee export (spec/export_upgrader.md "Migrates referee exports",
//! "Flattens the AET referee layout's subfolders"): `refs.txt` rewritten as
//! the root `players.txt` in the canonical grammar, the root files, and each
//! referee folder under `Players/` with the old layout's `face/`, `boots/`,
//! `gloves/` and `common/` subfolders folded into its root:
//!
//! - a file of one of the four lands at its path below it (`face/kit/x.dds`
//!   becomes `kit/x.dds`), every other file stays where it is;
//! - one of the four names again inside one of them (`face/face/`) is the
//!   refused layout once more: reported, the folder left as it was;
//! - either `ingame_face` spelling that lands at the root becomes the one
//!   `ingame_face.toml`, as for a team's player folder;
//! - a `common/` model no `face.xml` of the folder names is reported and left
//!   out: a `face.xml` `path` is the only reference that names a model;
//! - spellings of one name inside a single location (`face/u0731p1.dds`
//!   beside `face/u0XXXp1.dds`) are no clash here: each is copied and the
//!   output's collision rule decides, keeping a lettered copy as the old
//!   compile's rename made it win, and refusing numbered copies alone as
//!   unmigrated content; one name in two locations is copied once when the bytes agree
//!   and is a clash otherwise, as is one texture stem from two locations;
//!   a clash leaves the folder as it was;
//! - a folder left as it was keeps its old paths in the planned layout, out
//!   of the model renames and reference rewrites (`PlayerFolders::untouched`),
//!   so the run's later findings name the author's files where he will find
//!   them. Its finding is an Error, so the run writes nothing: the planned
//!   layout is what the report is made from, never an output.

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{FileKind, Marker, RefSlot, classify, roster_entries};
use studio_core::{Disposition, Message, Scope};

use crate::carried::under;
use crate::face_xml::named_paths;
use crate::messages::{INPUT, UnmigratedReason, unmigrated};
use crate::players::{PlayerFolders, is_stray, path_scope, written_folded};
use crate::source::{OLD_FOLDERS, SourceFailure};

/// The old referee layout's subfolder names, folded: the compiler refuses a
/// referee folder holding one directly (`player_layout_proto`).
const LAYOUT_SUBFOLDERS: [&str; 4] = ["face", "boots", "gloves", "common"];

/// The referee export's roster file of `files` (directly at the root, any
/// letter case): `refs.txt` when there is one, else `refs list.txt`, the
/// refs compiler's older spelling of its layout.
pub(crate) fn find_refs_txt(files: &[String]) -> Option<&str> {
    files
        .iter()
        .find(|file| file.eq_ignore_ascii_case("refs.txt"))
        .or_else(|| {
            files
                .iter()
                .find(|file| file.eq_ignore_ascii_case("refs list.txt"))
        })
        .map(String::as_str)
}

/// The root `players.txt` text step 9 writes for `refs_txt`'s bytes: a UTF-8
/// BOM dropped, LF line ends, blank lines left out, every other line
/// trimmed; a line whose head (up to the first whitespace) is ASCII digits
/// making a `u16` with something after it is written as the slot in two
/// digits, one space and the trimmed rest (`1 germanbro` → `01 germanbro`,
/// `2\tdonte` → `02 donte`); any other line as trimmed, for the shared
/// validation to report on the output. `None` when the bytes are not UTF-8.
pub(crate) fn players_txt(refs_txt: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(refs_txt).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // The head and rest as the roster reader splits them, so a line
        // written canonical here reads back as the same entry.
        let slot = line
            .split_once(char::is_whitespace)
            .filter(|(head, _)| head.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|(head, rest)| Some((head.parse::<u16>().ok()?, rest.trim())));
        match slot {
            Some((slot, rest)) => out.push_str(&format!("{slot:02} {rest}")),
            None => out.push_str(line),
        }
        out.push('\n');
    }
    Some(out)
}

/// Whether `files` are in the refs compiler's layout, whose referee folders
/// stand directly at the root: no path is under `Players/`.
pub(crate) fn is_root_layout(files: &[String]) -> bool {
    !files.iter().any(|file| under(file, "Players").is_some())
}

/// The referee folder `file` lies in, as its input path, and the file's path
/// below it; `None` for a file no referee folder holds. A referee folder is a
/// direct subfolder of `Players/` (any letter case) or, in the `root_layout`
/// ([`is_root_layout`]), a root folder `OLD_FOLDERS` does not list.
fn split_referee_folder(file: &str, root_layout: bool) -> Option<(&str, &str)> {
    let below = if let Some(rest) = under(file, "Players") {
        rest.split_once('/')?.1
    } else {
        let (name, below) = file.split_once('/')?;
        let known = OLD_FOLDERS
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known));
        if !root_layout || known {
            return None;
        }
        below
    };
    Some((&file[..file.len() - below.len() - 1], below))
}

/// The name of the referee folder at the input path `folder`.
pub(crate) fn folder_name(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap_or(folder)
}

/// Each referee slot (1 to 35) that `list`, the text [`players_txt`] makes,
/// names, with its folder's input path as `files` spells it; `None` when no
/// file of `files` lies in a folder of that name. The lines count as the
/// output's validation counts them: a line needs a slot in range and a folder
/// name, the first line of a slot stands, and a name finds its folder in any
/// letter case.
pub(crate) fn slot_folders(list: &str, files: &[String]) -> BTreeMap<u8, Option<String>> {
    let root_layout = is_root_layout(files);
    let folders: BTreeMap<String, &str> = files
        .iter()
        .filter_map(|file| split_referee_folder(file, root_layout))
        .map(|(folder, _)| (vtree::fold_name(folder_name(folder)), folder))
        .collect();
    let mut slots = BTreeMap::new();
    for entry in roster_entries(list) {
        let slot = entry
            .slot
            .and_then(|slot| RefSlot::new(u8::try_from(slot).ok()?));
        if let (Some(slot), Some(name)) = (slot, entry.folder_name) {
            slots.entry(slot.get()).or_insert_with(|| {
                folders
                    .get(&vtree::fold_name(&name))
                    .map(|folder| (*folder).to_owned())
            });
        }
    }
    slots
}

/// The files of every referee folder that `list` (the text [`players_txt`]
/// makes) does not name, each with its folder's input path. Nothing in them
/// reached the game: the old compile read only the folders the list names. A
/// line that has a slot names its folder whatever that slot is, and in any
/// letter case, as the output's validation counts them.
pub(crate) fn unlisted_files(list: &str, files: &[String]) -> BTreeMap<String, String> {
    let listed: BTreeSet<String> = roster_entries(list)
        .into_iter()
        .filter(|entry| entry.slot.is_some())
        .filter_map(|entry| entry.folder_name)
        .map(|name| vtree::fold_name(&name))
        .collect();
    let root_layout = is_root_layout(files);
    files
        .iter()
        .filter_map(|file| {
            let (folder, _) = split_referee_folder(file, root_layout)?;
            (!listed.contains(&vtree::fold_name(folder_name(folder))))
                .then(|| (file.clone(), folder.to_owned()))
        })
        .collect()
}

/// Step 9's root files and step 12's referee folders: the root roster file
/// (`refs.txt` or `refs list.txt`, any letter case — both consumed when
/// both exist) consumed (not copied: `run` writes `players.txt` from what
/// `find_refs_txt` found), a root `ref_marker.dds` (any letter case) copied
/// under its own name, and every direct subfolder of `Players/` (any letter
/// case) flattened to `Players/<folder>/` (`flatten`), its files read
/// through `read` for the byte comparisons and the `face.xml` files. When
/// `files` holds no path under `Players/` — the refs compiler's layout —
/// every root folder `OLD_FOLDERS` does not list is a referee folder the
/// same way, and a file directly at the root stays nobody's: the fallback
/// reports it, as a Note is. A file directly in `Players/` is nobody's
/// either. The result's maps by slot stay empty: a referee has no save
/// record.
pub(crate) fn referee_folders(
    files: &[String],
    mut read: impl FnMut(&str) -> Result<Vec<u8>, SourceFailure>,
) -> PlayerFolders {
    let mut plan = PlayerFolders::default();
    // Each referee folder's files by its name as written: input path and
    // path below the folder, in input order.
    let mut folders: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    let root_layout = is_root_layout(files);
    for file in files {
        if file.eq_ignore_ascii_case("refs.txt") || file.eq_ignore_ascii_case("refs list.txt") {
            plan.consumed.insert(file.clone());
        } else if file.eq_ignore_ascii_case("ref_marker.dds") {
            plan.copies.push((file.clone(), file.clone()));
            plan.consumed.insert(file.clone());
        } else if let Some((folder, below)) = split_referee_folder(file, root_layout) {
            folders
                .entry(folder_name(folder))
                .or_default()
                .push((file, below));
        }
    }
    for (name, folder_files) in folders {
        flatten(name, &folder_files, &mut read, &mut plan);
    }
    plan
}

/// Whether `segment` is one of the old layout's subfolder names, any letter
/// case.
fn is_layout_subfolder(segment: &str) -> bool {
    LAYOUT_SUBFOLDERS.contains(&vtree::fold_name(segment).as_str())
}

/// One file of a referee folder, placed by the fold.
struct Placed<'a> {
    /// The input path.
    input: &'a str,
    /// Its path below the referee folder, as written.
    rest: &'a str,
    /// The layout subfolder it comes from, as written; `""` for the
    /// folder's root and any other subfolder.
    origin: &'a str,
    /// Its path below the referee folder once folded.
    target: &'a str,
}

impl<'a> Placed<'a> {
    fn new(input: &'a str, rest: &'a str) -> Placed<'a> {
        match rest.split_once('/') {
            Some((origin, target)) if is_layout_subfolder(origin) => Placed {
                input,
                rest,
                origin,
                target,
            },
            _ => Placed {
                input,
                rest,
                origin: "",
                target: rest,
            },
        }
    }

    /// The target's file name.
    fn file_name(&self) -> &'a str {
        self.target.rsplit('/').next().unwrap_or(self.target)
    }
}

/// An `unmigrated_content` finding on the input file `path`, `reason` the
/// cause and `other` the other candidate's input path when two candidates
/// claim one place.
fn file_finding(
    path: &str,
    disposition: Disposition,
    reason: UnmigratedReason,
    other: Option<String>,
) -> Message {
    unmigrated(
        Scope::File {
            export_id: INPUT,
            path: path_scope(path),
        },
        disposition,
        reason,
        other,
        vec![],
    )
}

/// Whether the files at `a` and `b` hold the same bytes; a pair that does not
/// read is not equal.
fn same_bytes(
    read: &mut impl FnMut(&str) -> Result<Vec<u8>, SourceFailure>,
    a: &str,
    b: &str,
) -> bool {
    matches!((read(a), read(b)), (Ok(a), Ok(b)) if a == b)
}

/// Step 12 on the referee folder `Players/<name>/`, its files (input path,
/// path below the folder) in input order: folded into its root, or, on a
/// nested layout subfolder or a clash, left as it was (the module doc's
/// rules).
fn flatten(
    name: &str,
    folder_files: &[(&str, &str)],
    read: &mut impl FnMut(&str) -> Result<Vec<u8>, SourceFailure>,
    plan: &mut PlayerFolders,
) {
    // Step 10's stray rule first: a classify-unknown file no package read
    // is a leftover, not a file the fold migrates or clashes over.
    let (strays, placed): (Vec<Placed>, Vec<Placed>) = folder_files
        .iter()
        .map(|(input, rest)| Placed::new(input, rest))
        .partition(|placed| is_stray(placed.file_name(), None));
    plan.leftovers
        .extend(strays.iter().map(|placed| placed.input.to_owned()));
    // The findings that leave the folder as it was, each with the input path
    // it sorts by.
    let mut refusals = nested_layouts(&placed);
    // The models a `face.xml` of the folder names, wherever it stands.
    let mut named = BTreeSet::new();
    for file in &placed {
        let file_name = file.rest.rsplit('/').next().unwrap_or(file.rest);
        if vtree::fold_name(file_name) == "face.xml" {
            named.extend(named_paths(file.input, read));
        }
    }
    let mut marker = false;
    let mut unnamed_models = Vec::new();
    let mut groups: BTreeMap<String, Vec<&Placed>> = BTreeMap::new();
    for file in &placed {
        // The path as the output writes it, folded: two spellings of one
        // kit texture are the one file they become.
        let folded = written_folded(file.target);
        if !file.target.contains('/')
            && classify(file.target) == FileKind::Marker(Marker::OldIngameFace)
        {
            marker = true;
        } else if vtree::fold_name(file.origin) == "common"
            && matches!(classify(file.file_name()), FileKind::Model(_))
            && !named.contains(&vtree::fold_name(file.file_name()))
        {
            unnamed_models.push(file_finding(
                file.input,
                Disposition::DropFile,
                UnmigratedReason::ModelUnreferenced,
                None,
            ));
        } else {
            groups.entry(folded).or_default().push(file);
        }
    }
    let mut copies = Vec::new();
    for members in groups.values() {
        // Members of one location are the output's collision rule's: each
        // goes on as its own copy, whatever their bytes, and
        // `drop_collisions` keeps a lettered copy as the old compile's
        // rename made it win, or refuses numbered copies alone. The byte
        // compare and `name_taken` are for a name two locations claim.
        let origins: BTreeSet<String> = members
            .iter()
            .map(|member| vtree::fold_name(member.origin))
            .collect();
        if origins.len() < 2 {
            for member in members {
                copies.push((
                    member.input.to_owned(),
                    format!("Players/{name}/{}", member.target),
                ));
            }
            continue;
        }
        let (first, others) = members
            .split_first()
            .expect("a group is made with its first member");
        if others
            .iter()
            .all(|other| same_bytes(read, first.input, other.input))
        {
            copies.push((
                first.input.to_owned(),
                format!("Players/{name}/{}", first.target),
            ));
        } else {
            for member in members {
                // Two locations claim the one folded name: `other` is the
                // input path of the first member from another location (a
                // sibling from the member's own location is no clash).
                let origin = vtree::fold_name(member.origin);
                let other = members
                    .iter()
                    .find(|other| vtree::fold_name(other.origin) != origin)
                    .map(|other| other.input.to_owned());
                refusals.push((
                    member.input,
                    file_finding(
                        member.input,
                        Disposition::Keep,
                        UnmigratedReason::NameTaken,
                        other,
                    ),
                ));
            }
        }
    }
    stem_clashes(&groups, &mut refusals);
    plan.consumed
        .extend(placed.iter().map(|file| file.input.to_owned()));
    if refusals.is_empty() {
        copies.sort();
        plan.copies.extend(copies);
        if marker {
            plan.markers
                .push(format!("Players/{name}/ingame_face.toml"));
        }
        plan.findings.extend(unnamed_models);
        return;
    }
    // Left as it was: every file at its old path, the markers and the
    // unnamed models included, and only the refusals reported.
    refusals.sort_by_key(|(key, _)| *key);
    plan.findings
        .extend(refusals.into_iter().map(|(_, message)| message));
    plan.untouched.extend(placed.iter().map(|file| {
        (
            file.input.to_owned(),
            format!("Players/{name}/{}", file.rest),
        )
    }));
}

/// One finding per layout subfolder nested in another (`face/face/`,
/// `common/boots/`), on that folder's input path, which it sorts by.
fn nested_layouts<'a>(placed: &[Placed<'a>]) -> Vec<(&'a str, Message)> {
    let mut nested = BTreeSet::new();
    let mut findings = Vec::new();
    for file in placed {
        if file.origin.is_empty() {
            continue;
        }
        let Some((segment, _)) = file.target.split_once('/') else {
            continue;
        };
        if !is_layout_subfolder(segment) {
            continue;
        }
        // The input path up to the nested segment: `input` ends with
        // `target`, which starts with it.
        let folder = &file.input[..file.input.len() - file.target.len() + segment.len()];
        if nested.insert(folder) {
            findings.push((
                folder,
                unmigrated(
                    Scope::Folder {
                        export_id: INPUT,
                        path: path_scope(folder),
                    },
                    Disposition::Keep,
                    UnmigratedReason::NestedLayout,
                    None,
                    vec![],
                ),
            ));
        }
    }
    findings
}

/// The stem clashes the fold makes, into `refusals`: the textures among the
/// `groups`' targets as the output writes them, keyed by folded parent
/// directory and folded stem, two
/// or more targets under one key coming from two or more locations (the
/// folder's root counting as one), each input reported unless it already
/// is. One key from one location alone is the compile's
/// `texture_stem_conflict`, as for any folder.
fn stem_clashes<'a>(
    groups: &BTreeMap<String, Vec<&Placed<'a>>>,
    refusals: &mut Vec<(&'a str, Message)>,
) {
    // Per key: how many targets, and every input of their groups. The
    // group key is the target as the output writes it, folded, so two
    // spellings whose stems meet only after the kit respell clash too.
    let mut stems: BTreeMap<(String, String), (usize, Vec<&Placed<'a>>)> = BTreeMap::new();
    for (written, members) in groups {
        let (parent, file_name) = written.rsplit_once('/').unwrap_or(("", written.as_str()));
        if classify(file_name) != FileKind::Texture {
            continue;
        }
        let stem = file_name
            .rsplit_once('.')
            .map_or(file_name, |(stem, _)| stem);
        let entry = stems
            .entry((vtree::fold_name(parent), vtree::fold_name(stem)))
            .or_default();
        entry.0 += 1;
        entry.1.extend(members.iter().copied());
    }
    for (targets, files) in stems.values() {
        let origins: BTreeSet<String> = files
            .iter()
            .map(|file| vtree::fold_name(file.origin))
            .collect();
        if *targets < 2 || origins.len() < 2 {
            continue;
        }
        for file in files {
            if !refusals.iter().any(|(input, _)| *input == file.input) {
                // `other` names a file from the other location the stem
                // clashes over.
                let other = files
                    .iter()
                    .find(|other| {
                        other.input != file.input
                            && vtree::fold_name(other.origin) != vtree::fold_name(file.origin)
                    })
                    .map(|other| other.input.to_owned());
                refusals.push((
                    file.input,
                    file_finding(
                        file.input,
                        Disposition::Keep,
                        UnmigratedReason::StemTaken,
                        other,
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use studio_core::Scope;

    use super::*;

    #[test]
    fn players_txt_writes_each_parsed_line_canonical() {
        assert_eq!(
            players_txt(b"\xEF\xBB\xBF1 germanbro\r\n2\tdonte\r\n\r\n 07 x \n").as_deref(),
            Some("01 germanbro\n02 donte\n07 x\n")
        );
    }

    #[test]
    fn players_txt_keeps_a_line_that_does_not_parse_as_written() {
        assert_eq!(
            players_txt(b"foo bar\n03\n135 x\n").as_deref(),
            Some("foo bar\n03\n135 x\n")
        );
    }

    #[test]
    fn players_txt_writes_one_space_however_many_the_name_has_before_it() {
        assert_eq!(
            players_txt(b"1   germanbro\n").as_deref(),
            Some("01 germanbro\n")
        );
    }

    #[test]
    fn players_txt_of_bytes_that_are_not_utf8_is_none() {
        assert_eq!(players_txt(b"\xFF\xFE"), None);
    }

    /// `slot_folders` of `list` over `files`.
    fn slots(list: &str, files: &[&str]) -> Vec<(u8, Option<String>)> {
        let files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();
        slot_folders(list, &files).into_iter().collect()
    }

    #[test]
    fn slot_folders_takes_a_slot_s_first_line_with_a_name() {
        // Slot 2's first line stands although it names no folder. A file in
        // `Players/` itself and the root's `Common/` are no referee's folder.
        // Slot 6's line and its folder differ in the case of an accented letter.
        let list = "00 arbiter\n01 ARBITER\n02 offside\n02 arbiter\n03\nx arbiter\n\
                    04 readme.txt\n05 common\n06 MÜLLER\n35 arbiter\n36 arbiter\n263 arbiter\n";
        let files = [
            "Common/a.dds",
            "players/Arbiter/b.fmdl",
            "players/Arbiter/face/a.fmdl",
            "players/Müller/b.fmdl",
            "players/readme.txt",
        ];
        let arbiter = || Some("players/Arbiter".to_owned());
        assert_eq!(
            slots(list, &files),
            [
                (1, arbiter()),
                (2, None),
                (4, None),
                (5, None),
                (6, Some("players/Müller".to_owned())),
                (35, arbiter())
            ]
        );
    }

    #[test]
    fn unlisted_files_are_those_of_the_folders_no_line_with_a_slot_names() {
        // Slot 40 is no referee's and slot 1 is taken, but both lines name their
        // folder; `x offside` has no slot. Slot 5's line and its folder differ in the
        // case of an accented letter. A file in `Players/` itself and the root's
        // `Common/` are in no referee folder, nor is another folder at the root
        // beside `Players/`.
        let list = "01 ARBITER\n40 eiki\n01 komachi\n05 MÜLLER\nx offside\n";
        let files = [
            "Backup/a.dds",
            "Common/a.dds",
            "Players/Arbiter/b.fmdl",
            "Players/Müller/b.fmdl",
            "Players/eiki/b.fmdl",
            "Players/komachi/b.fmdl",
            "Players/offside/b.fmdl",
            "Players/offside/face/a.fmdl",
            "Players/readme.txt",
        ]
        .map(str::to_owned);
        let unlisted: Vec<(String, String)> = unlisted_files(list, &files).into_iter().collect();
        assert_eq!(
            unlisted,
            pairs(&[
                ("Players/offside/b.fmdl", "Players/offside"),
                ("Players/offside/face/a.fmdl", "Players/offside"),
            ])
        );
    }

    #[test]
    fn slot_folders_reads_root_folders_only_without_players() {
        let list = "01 arbiter\n02 common\n";
        let root = ["Common/a.dds", "arbiter/face/a.fmdl"];
        assert_eq!(
            slots(list, &root),
            [(1, Some("arbiter".to_owned())), (2, None)]
        );
        let both = [root[0], root[1], "Players/offside/a.fmdl"];
        assert_eq!(slots(list, &both), [(1, None), (2, None)]);
    }

    #[test]
    fn referee_folders_copies_the_marker_and_the_folders_and_consumes_the_roster() {
        let files: Vec<String> = [
            "players/arbiter/boots.fmdl",
            "Players/readme.txt",
            "Refs.txt",
            "REF_MARKER.DDS",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(find_refs_txt(&files), Some("Refs.txt"));
        let plan = referee_folders(&files, |path| {
            Err(SourceFailure {
                path: path.to_owned(),
                error: "not read".to_owned(),
            })
        });
        assert_eq!(
            plan.copies,
            vec![
                ("REF_MARKER.DDS".to_owned(), "REF_MARKER.DDS".to_owned()),
                (
                    "players/arbiter/boots.fmdl".to_owned(),
                    "Players/arbiter/boots.fmdl".to_owned()
                ),
            ]
        );
        assert_eq!(
            plan.consumed.iter().map(String::as_str).collect::<Vec<_>>(),
            ["REF_MARKER.DDS", "Refs.txt", "players/arbiter/boots.fmdl"]
        );
        assert!(plan.findings.is_empty());
    }

    /// `referee_folders` over `files` (sorted, as the source lists them),
    /// with `bytes` as the reads' answers: each input path to its bytes; a
    /// path not listed does not read.
    fn plan(files: &[&str], bytes: &[(&str, &[u8])]) -> PlayerFolders {
        let mut files: Vec<String> = files.iter().map(|file| (*file).to_owned()).collect();
        files.sort();
        let bytes_of = |path: &str| {
            bytes
                .iter()
                .find(|(listed, _)| *listed == path)
                .map(|(_, bytes)| *bytes)
        };
        referee_folders(&files, |path| {
            bytes_of(path)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| SourceFailure {
                    path: path.to_owned(),
                    error: "not listed".to_owned(),
                })
        })
    }

    /// `pairs` as owned (input, output) pairs, for comparing with `PlayerFolders::copies`.
    fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(from, to)| ((*from).to_owned(), (*to).to_owned()))
            .collect()
    }

    /// Every finding as `<scope kind> <path> <disposition> (<context>)`, each
    /// checked to be `unmigrated_content`.
    fn findings(plan: &PlayerFolders) -> Vec<String> {
        plan.findings
            .iter()
            .map(|message| {
                assert_eq!(message.code.code.as_ref(), "unmigrated_content");
                let (kind, path) = match &message.scope {
                    Scope::File { path, .. } => ("file", path.as_str()),
                    Scope::Folder { path, .. } => ("folder", path.as_str()),
                    Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => ("other", ""),
                };
                let context = message
                    .context
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{kind} {path} {:?} ({context})", message.disposition)
            })
            .collect()
    }

    #[test]
    fn the_four_subfolders_fold_into_the_root_and_others_stay() {
        let plan = plan(
            &[
                "Players/a/face/face_diff.bin",
                "Players/a/boots/boots.fmdl",
                "Players/a/gloves/glove_l.fmdl",
                "Players/a/common/kit/sock.dds",
                "Players/a/Common_shared/y.dds",
                "Players/a/alt/x.fmdl",
                "Players/a/root.txt",
            ],
            &[],
        );
        assert_eq!(
            plan.copies,
            pairs(&[
                (
                    "Players/a/Common_shared/y.dds",
                    "Players/a/Common_shared/y.dds"
                ),
                ("Players/a/alt/x.fmdl", "Players/a/alt/x.fmdl"),
                ("Players/a/boots/boots.fmdl", "Players/a/boots.fmdl"),
                ("Players/a/common/kit/sock.dds", "Players/a/kit/sock.dds"),
                ("Players/a/face/face_diff.bin", "Players/a/face_diff.bin"),
                ("Players/a/gloves/glove_l.fmdl", "Players/a/glove_l.fmdl"),
                ("Players/a/root.txt", "Players/a/root.txt"),
            ])
        );
        assert!(plan.untouched.is_empty());
        assert!(plan.findings.is_empty());
        assert_eq!(plan.consumed.len(), 7);
    }

    #[test]
    fn one_name_with_equal_bytes_in_two_subfolders_is_one_copy_from_the_first() {
        let plan = plan(
            &[
                "Players/a/boots/arbiter.dds",
                "Players/a/common/arbiter.dds",
            ],
            &[
                ("Players/a/boots/arbiter.dds", b"a"),
                ("Players/a/common/arbiter.dds", b"a"),
            ],
        );
        assert_eq!(
            plan.copies,
            pairs(&[("Players/a/boots/arbiter.dds", "Players/a/arbiter.dds")])
        );
        assert!(plan.findings.is_empty());
        assert!(plan.consumed.contains("Players/a/common/arbiter.dds"));
    }

    #[test]
    fn one_name_with_different_bytes_leaves_the_folder_as_it_was() {
        let files = [
            "Players/a/boots/arbiter.dds",
            "Players/a/boots/boots.fmdl",
            "Players/a/common/arbiter.dds",
            "Players/a/ingame_face",
        ];
        let plan = plan(
            &files,
            &[
                ("Players/a/boots/arbiter.dds", b"a"),
                ("Players/a/common/arbiter.dds", b"b"),
            ],
        );
        assert_eq!(
            findings(&plan),
            [
                "file Players/a/boots/arbiter.dds Keep (reason=name_taken, other=Players/a/common/arbiter.dds)",
                "file Players/a/common/arbiter.dds Keep (reason=name_taken, other=Players/a/boots/arbiter.dds)",
            ]
        );
        assert!(plan.copies.is_empty());
        assert!(plan.markers.is_empty(), "the marker is not normalized");
        assert_eq!(plan.untouched, pairs(&files.map(|file| (file, file))));
        assert_eq!(plan.consumed.len(), 4);
    }

    #[test]
    fn two_spellings_of_one_kit_texture_are_one_name_as_written() {
        // `u0XXXp1.dds` and `u0999p1.dds` both write `kit1.dds` under
        // `Players/a/`: the flatten compares the path as written, so equal
        // bytes keep the first's one copy and differing bytes leave the
        // folder as it was — never a `path_taken` at the output.
        let files = ["Players/a/common/u0999p1.dds", "Players/a/face/u0XXXp1.dds"];
        let equal = plan(
            &files,
            &[
                ("Players/a/common/u0999p1.dds", b"same"),
                ("Players/a/face/u0XXXp1.dds", b"same"),
            ],
        );
        assert_eq!(
            equal.copies,
            pairs(&[("Players/a/common/u0999p1.dds", "Players/a/u0999p1.dds")])
        );
        assert!(equal.findings.is_empty());
        let differing = plan(
            &files,
            &[
                ("Players/a/common/u0999p1.dds", b"mine"),
                ("Players/a/face/u0XXXp1.dds", b"theirs"),
            ],
        );
        assert_eq!(
            findings(&differing),
            [
                "file Players/a/common/u0999p1.dds Keep (reason=name_taken, other=Players/a/face/u0XXXp1.dds)",
                "file Players/a/face/u0XXXp1.dds Keep (reason=name_taken, other=Players/a/common/u0999p1.dds)",
            ]
        );
        assert!(differing.copies.is_empty());
        assert_eq!(differing.untouched, pairs(&files.map(|file| (file, file))));
    }

    #[test]
    fn two_spellings_of_one_name_in_one_location_are_each_a_copy() {
        // `u0731p1.dds` and `u0XXXp1.dds` both in `face/`: one location, so
        // no `name_taken` — each is its own copy and the output's collision
        // rule keeps the lettered one.
        let plan = plan(
            &["Players/a/face/u0731p1.dds", "Players/a/face/u0XXXp1.dds"],
            &[
                ("Players/a/face/u0731p1.dds", b"older"),
                ("Players/a/face/u0XXXp1.dds", b"newer"),
            ],
        );
        assert!(plan.findings.is_empty(), "{:?}", plan.findings);
        assert!(plan.untouched.is_empty());
        assert_eq!(
            plan.copies,
            pairs(&[
                ("Players/a/face/u0731p1.dds", "Players/a/u0731p1.dds"),
                ("Players/a/face/u0XXXp1.dds", "Players/a/u0XXXp1.dds"),
            ])
        );
    }

    #[test]
    fn two_spellings_of_one_name_in_two_locations_stay_a_clash() {
        // The same two names, one in `face/` and one in `common/`, different
        // bytes: two locations still clash as `name_taken`.
        let files = ["Players/a/common/u0XXXp1.dds", "Players/a/face/u0731p1.dds"];
        let plan = plan(
            &files,
            &[
                ("Players/a/face/u0731p1.dds", b"mine"),
                ("Players/a/common/u0XXXp1.dds", b"theirs"),
            ],
        );
        assert_eq!(
            findings(&plan),
            [
                "file Players/a/common/u0XXXp1.dds Keep (reason=name_taken, other=Players/a/face/u0731p1.dds)",
                "file Players/a/face/u0731p1.dds Keep (reason=name_taken, other=Players/a/common/u0XXXp1.dds)",
            ]
        );
        assert!(plan.copies.is_empty());
        assert_eq!(plan.untouched, pairs(&files.map(|file| (file, file))));
    }

    #[test]
    fn a_clash_names_the_other_location_never_a_sibling() {
        // `face/` holds both spellings and sorts first; `gloves/` holds the
        // third copy. Each `face/` file's clash is with `gloves/`, never
        // with its own sibling.
        let files = [
            "Players/a/face/u0731p1.dds",
            "Players/a/face/u0XXXp1.dds",
            "Players/a/gloves/u0XXXp1.dds",
        ];
        let plan = plan(
            &files,
            &[
                ("Players/a/face/u0731p1.dds", b"older"),
                ("Players/a/face/u0XXXp1.dds", b"newer"),
                ("Players/a/gloves/u0XXXp1.dds", b"theirs"),
            ],
        );
        assert_eq!(
            findings(&plan),
            [
                "file Players/a/face/u0731p1.dds Keep (reason=name_taken, other=Players/a/gloves/u0XXXp1.dds)",
                "file Players/a/face/u0XXXp1.dds Keep (reason=name_taken, other=Players/a/gloves/u0XXXp1.dds)",
                "file Players/a/gloves/u0XXXp1.dds Keep (reason=name_taken, other=Players/a/face/u0731p1.dds)",
            ]
        );
        assert!(plan.copies.is_empty());
        assert_eq!(plan.untouched, pairs(&files.map(|file| (file, file))));
    }

    #[test]
    fn two_spellings_whose_stems_meet_only_as_written_are_a_clash() {
        // `u0XXXp1.dds` and `u0999p1.ftex` are different stems as the old
        // export spells them but both write `kit1`: the stem check reads
        // the written path, so the folder is left as it was, as two raw
        // same-stem files from two locations are.
        let files = [
            "Players/a/common/u0999p1.ftex",
            "Players/a/face/u0XXXp1.dds",
        ];
        let plan = plan(&files, &[]);
        assert_eq!(
            findings(&plan),
            [
                "file Players/a/common/u0999p1.ftex Keep (reason=stem_taken, other=Players/a/face/u0XXXp1.dds)",
                "file Players/a/face/u0XXXp1.dds Keep (reason=stem_taken, other=Players/a/common/u0999p1.ftex)",
            ]
        );
        assert!(plan.copies.is_empty());
        assert_eq!(plan.untouched, pairs(&files.map(|file| (file, file))));
    }

    #[test]
    fn names_differing_in_letter_case_are_one_name() {
        let plan = plan(
            &["Players/a/face/Skin.dds", "Players/a/common/skin.dds"],
            &[
                ("Players/a/face/Skin.dds", b"s"),
                ("Players/a/common/skin.dds", b"s"),
            ],
        );
        // The first by input path is `common/`'s: `c` sorts before `f`.
        assert_eq!(
            plan.copies,
            pairs(&[("Players/a/common/skin.dds", "Players/a/skin.dds")])
        );
        assert!(plan.findings.is_empty());
    }

    #[test]
    fn a_nested_subfolder_of_the_four_names_leaves_the_folder_as_it_was() {
        let files = [
            "players/a/boots/boots.fmdl",
            "players/a/face/face/x.fmdl",
            "players/a/face/face/y.dds",
        ];
        let plan = plan(&files, &[]);
        assert_eq!(
            findings(&plan),
            ["folder players/a/face/face Keep (reason=nested_layout)"]
        );
        assert!(plan.copies.is_empty());
        assert_eq!(
            plan.untouched,
            pairs(&[
                ("players/a/boots/boots.fmdl", "Players/a/boots/boots.fmdl"),
                ("players/a/face/face/x.fmdl", "Players/a/face/face/x.fmdl"),
                ("players/a/face/face/y.dds", "Players/a/face/face/y.dds"),
            ])
        );
    }

    #[test]
    fn one_stem_from_two_locations_is_a_clash_and_from_one_is_not() {
        let across = plan(
            &["Players/a/face/skin.dds", "Players/a/common/skin.png"],
            &[],
        );
        assert_eq!(
            findings(&across),
            [
                "file Players/a/common/skin.png Keep (reason=stem_taken, other=Players/a/face/skin.dds)",
                "file Players/a/face/skin.dds Keep (reason=stem_taken, other=Players/a/common/skin.png)",
            ]
        );
        assert!(across.copies.is_empty());
        assert_eq!(across.untouched.len(), 2);

        let within = plan(&["Players/a/face/skin.dds", "Players/a/face/skin.png"], &[]);
        assert!(within.findings.is_empty());
        assert_eq!(
            within.copies,
            pairs(&[
                ("Players/a/face/skin.dds", "Players/a/skin.dds"),
                ("Players/a/face/skin.png", "Players/a/skin.png"),
            ])
        );

        let same = plan(
            &["Players/a/face/skin.dds", "Players/a/common/skin.dds"],
            &[
                ("Players/a/face/skin.dds", b"s"),
                ("Players/a/common/skin.dds", b"s"),
            ],
        );
        assert!(same.findings.is_empty());
        assert_eq!(same.copies.len(), 1);
    }

    #[test]
    fn either_ingame_face_spelling_anywhere_is_one_marker() {
        let plan = plan(
            &[
                "Players/a/face/ingame_face.txt",
                "Players/a/INGAME_FACE",
                "Players/a/boots/boots.fmdl",
            ],
            &[],
        );
        assert_eq!(plan.markers, ["Players/a/ingame_face.toml"]);
        assert_eq!(
            plan.copies,
            pairs(&[("Players/a/boots/boots.fmdl", "Players/a/boots.fmdl")])
        );
        assert_eq!(plan.consumed.len(), 3);
    }

    #[test]
    fn a_common_model_no_face_xml_names_is_left_out() {
        let unnamed = plan(
            &[
                "Players/a/common/parts_body.model",
                "Players/a/face/face_diff.bin",
            ],
            &[],
        );
        assert_eq!(
            findings(&unnamed),
            ["file Players/a/common/parts_body.model DropFile (reason=model_unreferenced)"]
        );
        assert_eq!(
            unnamed.copies,
            pairs(&[("Players/a/face/face_diff.bin", "Players/a/face_diff.bin")])
        );
        assert!(
            unnamed
                .consumed
                .contains("Players/a/common/parts_body.model")
        );

        let xml = b"<config><model path=\"model/character/uniform/common/XXX/parts_body.model\"/></config>";
        let named = plan(
            &[
                "Players/a/common/parts_body.model",
                "Players/a/face/face.xml",
            ],
            &[("Players/a/face/face.xml", xml)],
        );
        assert!(named.findings.is_empty());
        assert_eq!(
            named.copies,
            pairs(&[
                (
                    "Players/a/common/parts_body.model",
                    "Players/a/parts_body.model"
                ),
                ("Players/a/face/face.xml", "Players/a/face.xml"),
            ])
        );

        let starred = plan(
            &[
                "Players/a/common/oral_x_win32.model",
                "Players/a/face/FACE.XML",
            ],
            &[(
                "Players/a/face/FACE.XML",
                b"<config><model path=\"./oral_x_*.model\"/></config>",
            )],
        );
        assert!(starred.findings.is_empty());
        assert_eq!(starred.copies.len(), 2);

        let material = plan(&["Players/a/common/x.mtl"], &[]);
        assert!(material.findings.is_empty());
        assert_eq!(
            material.copies,
            pairs(&[("Players/a/common/x.mtl", "Players/a/x.mtl")])
        );
    }

    #[test]
    fn find_refs_txt_prefers_refs_txt_then_the_older_spelling() {
        let files = |names: &[&str]| {
            names
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            find_refs_txt(&files(&["Refs list.txt", "refs.txt"])),
            Some("refs.txt")
        );
        assert_eq!(
            find_refs_txt(&files(&["Refs list.txt"])),
            Some("Refs list.txt")
        );
    }

    #[test]
    fn the_refs_compilers_root_folders_are_the_referee_folders() {
        // No `Players/`: `boston` is a referee folder, folded like one;
        // the root `Common/` and `Other/` are not (step 1 knows them).
        let plan = plan(
            &[
                "Refs list.txt",
                "boston/Face/face.xml",
                "boston/Common/kwt.dds",
                "Common/shared.dds",
                "Other/readme.txt",
            ],
            &[("boston/Face/face.xml", b"<config/>")],
        );
        assert_eq!(
            plan.copies,
            pairs(&[
                ("boston/Common/kwt.dds", "Players/boston/kwt.dds"),
                ("boston/Face/face.xml", "Players/boston/face.xml"),
            ])
        );
        for consumed in [
            "Refs list.txt",
            "boston/Common/kwt.dds",
            "boston/Face/face.xml",
        ] {
            assert!(plan.consumed.contains(consumed), "{consumed}");
        }
        assert!(!plan.consumed.contains("Common/shared.dds"));
        assert!(!plan.consumed.contains("Other/readme.txt"));
        assert!(plan.findings.is_empty());
    }

    #[test]
    fn a_players_path_means_root_folders_are_not_referee_folders() {
        let plan = plan(
            &[
                "Refs list.txt",
                "Players/eiki/boots.fmdl",
                "boston/Face/x.model",
            ],
            &[],
        );
        assert_eq!(
            plan.copies,
            pairs(&[("Players/eiki/boots.fmdl", "Players/eiki/boots.fmdl")])
        );
        assert!(!plan.consumed.contains("boston/Face/x.model"));
    }

    #[test]
    fn a_stray_in_a_referee_folder_is_a_leftover() {
        // Step 10's stray rule, inside the fold too: the backup file is no
        // `.txt` note and no kind `classify` knows, so it is a leftover —
        // not a file the fold migrates or clashes over.
        let plan = plan(
            &["Players/a/boots.fmdl", "Players/a/face/face.mtl.bak"],
            &[],
        );
        assert_eq!(
            plan.copies,
            pairs(&[("Players/a/boots.fmdl", "Players/a/boots.fmdl")])
        );
        assert!(plan.leftovers.contains("Players/a/face/face.mtl.bak"));
        assert!(!plan.consumed.contains("Players/a/face/face.mtl.bak"));
        assert!(plan.findings.is_empty());
    }

    #[test]
    fn a_stem_clash_names_a_file_of_the_other_location_not_its_sibling() {
        // A clash group with two files of one location beside one of
        // another: `face/` holds `arbiter.dds` and `arbiter.png`, the root
        // an `arbiter.dds` of other bytes. Each `face/` file's `stem_taken`
        // names the root file as `other`, never its `face/` sibling. The
        // inputs are given in the order that puts the `face/` file first
        // among the stem's other-input files (`referee_folders` iterates the
        // input's order; the `plan` helper's sort would put the root file
        // first and never show a wrong choice).
        let files: Vec<String> = [
            "Players/arbiter/face/arbiter.dds",
            "Players/arbiter/face/arbiter.png",
            "Players/arbiter/arbiter.dds",
        ]
        .map(str::to_owned)
        .to_vec();
        let plan = referee_folders(&files, |path| {
            Ok(if path == "Players/arbiter/arbiter.dds" {
                b"root".to_vec()
            } else {
                b"face".to_vec()
            })
        });
        assert_eq!(
            findings(&plan),
            [
                "file Players/arbiter/arbiter.dds Keep (reason=name_taken, other=Players/arbiter/face/arbiter.dds)",
                "file Players/arbiter/face/arbiter.dds Keep (reason=name_taken, other=Players/arbiter/arbiter.dds)",
                "file Players/arbiter/face/arbiter.png Keep (reason=stem_taken, other=Players/arbiter/arbiter.dds)",
            ]
        );
        assert!(plan.copies.is_empty());
    }
}

//! The face folders and the boots and gloves folders moved into player
//! folders (spec/export_upgrader.md "Builds player folders", "Keeps shared
//! folders"). Each face folder becomes its player folder under `Players/`.
//! Its name is the first non-empty one of: the face folder's name part, the
//! worn boots folder's, the worn gloves folder's, the save's name, the
//! number alone. Its portrait is renamed `portrait.dds` and its
//! `ingame_face` spellings are normalized to `ingame_face.toml`. A player who
//! copies another player's face in the save, and has no face of his own here,
//! gets a `<id>.copy` link instead.
//!
//! A boots or gloves folder one player wears merges into his folder on a Fox
//! export. One worn by two or more, or any worn one on a pre-Fox export,
//! stays a named shared folder with a link file. Each slot's output folder
//! lands in `PlayerFolders::folders` for the `settings.toml` generation
//! (`settings.rs`). A referee export's folders are `referees.rs`'s, and loose
//! mode pairs each item folder's wearer from its ID's position in its kind's
//! old block of 25.

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{FileKind, Marker, classify, is_txt_note};
use pes_version::Engine;
use studio_core::{Disposition, Message, Scope};
use vtree::ScopePath;

use crate::kit_magic::{Spelling, respell};
use crate::messages::{Code, INPUT, UnmigratedReason, tool_message, unmigrated};
use crate::roster::{Roster, RosteredPlayer};

/// What steps 2-4 make of the export's face and item folders.
#[derive(Debug, Default)]
pub(crate) struct PlayerFolders {
    /// Files to copy: input path → output path (both `/`-joined,
    /// root-relative).
    pub(crate) copies: Vec<(String, String)>,
    /// Files copied at their input paths below `Players/`, which step 7's name
    /// respells, renames and reference rewrites skip: a referee folder step 12
    /// leaves as it was (empty for a team export).
    pub(crate) untouched: Vec<(String, String)>,
    /// Empty marker files to write, output paths (`Players/15 -
    /// Snuffy/ingame_face.toml`, `Players/15 - Snuffy/Crocs.boots`).
    pub(crate) markers: Vec<String>,
    /// Every input file the `PlayerFolders` accounts for (copied, refused as part of a
    /// refused folder, or a marker it normalized): the unmigrated-content
    /// loop skips them.
    pub(crate) consumed: BTreeSet<String>,
    /// Input files the steps recognized as leftovers (step 10): the run's
    /// fallback reports each `leftover_dropped`, the run clean, rather than
    /// `unmigrated_content`. A file here is not in `consumed`.
    pub(crate) leftovers: BTreeSet<String>,
    /// The findings on the input, appended in planning order. A team's:
    /// the face folders' (each folder's refusals, empty roster slot and
    /// portraits, in folder order), the pairing's, then the boots folders',
    /// then the gloves folders', then the copied faces', in slot order. A
    /// referee export's: each folder's
    /// refusals, or, when it has none, its unreferenced models.
    pub(crate) findings: Vec<Message>,
    /// Each slot's face-folder portrait: slot (1-23) → its input path, for
    /// step 7's comparison with `Portraits/`.
    pub(crate) portraits: BTreeMap<u8, String>,
    /// Each slot's output player folder (1-23), for step 8.
    pub(crate) folders: BTreeMap<u8, OutputFolder>,
    /// Each slot's kept face folder, its input path (`Faces/XXX05 - A`): the
    /// window's Face cells land a finding on the slot whose folder holds it.
    pub(crate) faces: BTreeMap<u8, String>,
    /// Each worn boots or gloves folder: every folder with a wearer — moved,
    /// shared, paired or modelless — has one; a refused or unworn folder has
    /// none. The window's Boots and Gloves lines draw its ID under each
    /// wearer.
    pub(crate) worn: Vec<WornFolder>,
    /// The `(kind, worn ID)` pairs the pairing's cross-kind rule claims as
    /// "no custom item of the kind": step 8 writes the hide ID and reports
    /// `custom_model_not_worn` for them (roster mode; empty in loose).
    pub(crate) not_worn: BTreeSet<(ItemKind, u32)>,
}

/// A boots or gloves folder a player wears, by the save or, without one, by
/// the folder's own ID: what the window's Boots and Gloves lines draw under
/// each wearer.
#[derive(Debug)]
pub(crate) struct WornFolder {
    /// Boots or gloves.
    pub(crate) kind: ItemKind,
    /// The folder's own ID: the number its name carries (`k0430` → 430). A
    /// paired folder's text is this, not the save's worn ID.
    pub(crate) id: u32,
    /// The folder's input path (`Boots/k0430 - Crocs`).
    pub(crate) folder: String,
    /// Its wearers' slots, ascending; without a save, the one its ID points at.
    pub(crate) wearers: Vec<u8>,
    /// Whether the save has nobody wear the folder's own ID, and the pairing
    /// gave it to all its wearers, who wear another one there.
    pub(crate) paired: bool,
    /// Whether it merges into its one wearer's player folder (a Fox export, no
    /// clash); a shared folder is linked from each wearer's folder instead, and
    /// a folder holding no model is written nowhere.
    pub(crate) merged: bool,
}

/// One slot's output player folder as steps 3-4 leave it.
#[derive(Debug)]
pub(crate) struct OutputFolder {
    /// The folder's output path (`Players/15 - Snuffy`).
    pub(crate) path: String,
    /// The folder's name has a name part after its number: `Players/03 -
    /// Ann`, not `Players/05`.
    pub(crate) named: bool,
    /// A boots folder of his worn ID claims the category for step 8: merged
    /// into his folder, linked from it, or modelless (step 3).
    pub(crate) boots_folder: bool,
    /// The same for a gloves folder.
    pub(crate) gloves_folder: bool,
    /// A modelless boots or gloves folder of his worn ID marked him `fpc_on`
    /// (step 3): step 8 keeps an unclaimed category's stored 0 explicit.
    pub(crate) fpc_on: bool,
    /// The folder got the in-game face (never beside a `.copy` link): it holds
    /// `ingame_face.toml`, which step 8 fills from the player's record. It
    /// stays empty for a player with no record: in loose mode, or in a slot
    /// the save's roster leaves empty.
    pub(crate) ingame_face: bool,
}

/// The slot a face folder's name gives: characters 4-5, after any three
/// characters (`XXX` or a baked-in team ID, `71416`), two ASCII digits making
/// 01-23.
pub(crate) fn slot_of(name: &str) -> Option<u8> {
    let digits = name.get(3..5)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u8>().ok().filter(|nn| (1..=23).contains(nn))
}

/// A candidate name as a folder name can hold it: the characters `vtree`'s
/// `validate_segments` refuses — control characters and `< > : " / \ | ? *` —
/// dropped, then leading spaces and trailing `.` and spaces trimmed (a name
/// cannot end in them either: `T.O.M.` → `T.O.M`); an empty remainder counts
/// as absent.
pub(crate) fn clean_folder_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/' | '\\')
        })
        .collect();
    let trimmed = cleaned.trim_start_matches(' ').trim_end_matches(['.', ' ']);
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// A player-folder-relative path as the output writes it, folded: the kit
/// magic's `Name` respelling, then `vtree::fold_name` — what the merge's
/// clash check and dedupe compare, so two spellings of one kit texture
/// meet as the one file they become.
pub(crate) fn written_folded(relative: &str) -> String {
    vtree::fold_name(&respell(relative, Spelling::Name))
}

/// One slot's player folder as `player_folders` builds it: the face folder's files
/// and every folder merged into it later, keyed by relative path for the
/// byte clash check.
struct PlayerFolder {
    /// The face folder's whole name (`XXX05 - Snuffy`); `""` when the slot
    /// has no kept face folder. The name-pairing reads it whole: an item
    /// folder's name part can spell it (`k2964 - 81514- LET ME DEFEND`).
    face_name: String,
    /// The face folder's name part, leading spaces and hyphens off; `""`
    /// when the slot has no kept face folder.
    face_name_part: String,
    /// The worn boots folder's name part, `""` when none.
    boots_name_part: String,
    /// The worn gloves folder's name part, `""` when none.
    gloves_name_part: String,
    /// A boots folder of his worn ID claims the category (step 8's "the
    /// folder decides the category"): merged into the folder, linked from
    /// it, or modelless (step 3).
    boots_folder: bool,
    /// The same for a gloves folder.
    gloves_folder: bool,
    /// A kept face folder exists for the slot.
    has_face: bool,
    /// His kept face folder gives him a face of his own ([`holds_a_face`]) and
    /// has no old `ingame_face` marker, which asked for the in-game face
    /// whatever else the folder held.
    own_face: bool,
    /// The `ingame_face.toml` marker file to write, unless he gets a `.copy`
    /// link.
    marker: bool,
    /// The `fpc_on` marker to write: a worn boots or gloves folder holding
    /// no model hides the player's boots or hands (step 3).
    fpc_on: bool,
    /// The folder's files: relative path → input path.
    files: BTreeMap<String, String>,
    /// The shared-folder link file names (`Crocs.boots`, `Mitts.gloves`).
    links: BTreeSet<String>,
}

impl PlayerFolder {
    fn new() -> PlayerFolder {
        PlayerFolder {
            face_name: String::new(),
            face_name_part: String::new(),
            boots_name_part: String::new(),
            gloves_name_part: String::new(),
            boots_folder: false,
            gloves_folder: false,
            has_face: false,
            own_face: false,
            marker: false,
            fpc_on: false,
            files: BTreeMap::new(),
            links: BTreeSet::new(),
        }
    }
}

/// A file's own name: the part after its last `/`.
pub(crate) fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A path of the listing as a `ScopePath`: every listed path was checked
/// when the source opened.
pub(crate) fn path_scope(path: &str) -> ScopePath {
    ScopePath::new(path).expect("every listed path was checked when the source opened")
}

/// One kind of item folder (the boots folders' `k`, the gloves' `g`, lower
/// case as the old format requires).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ItemKind {
    Boots,
    Gloves,
}

impl ItemKind {
    /// Its top folder, matched in any letter case.
    fn top(self) -> &'static str {
        match self {
            ItemKind::Boots => "boots",
            ItemKind::Gloves => "gloves",
        }
    }

    /// Its name's first character.
    pub(crate) fn letter(self) -> char {
        match self {
            ItemKind::Boots => 'k',
            ItemKind::Gloves => 'g',
        }
    }

    /// The other kind: the pairing's cross-kind rules read it.
    fn other(self) -> ItemKind {
        match self {
            ItemKind::Boots => ItemKind::Gloves,
            ItemKind::Gloves => ItemKind::Boots,
        }
    }

    /// Its index where both kinds are kept in one order (Boots first).
    fn index(self) -> usize {
        match self {
            ItemKind::Boots => 0,
            ItemKind::Gloves => 1,
        }
    }

    /// The `settings.toml` key its worn ID writes (`boots_id`,
    /// `gloves_id`), in `custom_model_*` contexts.
    fn key(self) -> &'static str {
        match self {
            ItemKind::Boots => "boots_id",
            ItemKind::Gloves => "gloves_id",
        }
    }

    /// Its shared output folder.
    pub(crate) fn shared_top(self) -> &'static str {
        match self {
            ItemKind::Boots => "Boots",
            ItemKind::Gloves => "Gloves",
        }
    }

    /// Its word in lower case: its link file's extension, and what a worn cell's
    /// title says.
    pub(crate) fn word(self) -> &'static str {
        match self {
            ItemKind::Boots => "boots",
            ItemKind::Gloves => "gloves",
        }
    }

    /// The worn ID a rostered player carries for this kind.
    fn worn_id(self, player: &RosteredPlayer) -> u32 {
        match self {
            ItemKind::Boots => player.boots_id,
            ItemKind::Gloves => player.gloves_id,
        }
    }

    /// The `.fmdl` stems the game loads in a Fox folder of this kind, each
    /// alone or after a prefix and `_` (`kit_boots.fmdl`, step 10's stray
    /// rule).
    fn fmdl_names(self) -> &'static [&'static str] {
        match self {
            ItemKind::Boots => &["boots"],
            ItemKind::Gloves => &["glove_l", "glove_r"],
        }
    }
}

/// An item folder's name: `k` (boots) or `g` (gloves), lower case, then four
/// ASCII digits, then its name part (leading spaces and hyphens trimmed, as
/// a face folder's); a gloves folder named `g` and exactly three digits and
/// nothing else reads as four (`g567` → ID 567). `None` for any other
/// spelling (`K0430`, `k430 - X`, `boots`).
pub(crate) fn parse_item_name(kind: ItemKind, name: &str) -> Option<(u32, String)> {
    let name = name.strip_prefix(kind.letter())?;
    if kind == ItemKind::Gloves && name.len() == 3 && name.bytes().all(|b| b.is_ascii_digit()) {
        return Some((name.parse().ok()?, String::new()));
    }
    let digits = name.get(..4)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some((
        digits.parse().ok()?,
        name[4..].trim_start_matches([' ', '-']).to_owned(),
    ))
}

/// Whether `name`, a file's own name, is a stray the old format's compile
/// never loaded (step 10): a file `classify` reads as no known kind and
/// that is no `.txt` note, or a `.copy` file (`face_high.copy`, a backup:
/// the old format has no such link), wherever it sits in the old format's
/// folders, or, for a Fox boots or gloves folder (`item`), an `.fmdl` under
/// no name the game loads there — the kind's names, each alone or after a
/// prefix and `_` (`boots - Copy.fmdl` beside `boots.fmdl`). Dropped as a
/// leftover; the folder migrates without it.
pub(crate) fn is_stray(name: &str, item: Option<(ItemKind, Engine)>) -> bool {
    let kind = classify(name);
    if kind == FileKind::CopyLink || (kind == FileKind::Other && !is_txt_note(name)) {
        return true;
    }
    let kind = match item {
        Some((kind, Engine::Fox)) => kind,
        Some((_, Engine::PreFox)) | None => return false,
    };
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if !extension.eq_ignore_ascii_case("fmdl") {
        return false;
    }
    let stem = vtree::fold_name(stem);
    !kind.fmdl_names().iter().any(|base| {
        stem == *base
            || stem
                .strip_suffix(base)
                .is_some_and(|prefix| prefix.ends_with('_'))
    })
}

/// The grouped files by folder under `top` (any letter case): every file
/// below a direct subfolder, mapped `top/folder` → its files. A file
/// directly in `top` belongs to none. `folders`' entries seed the map the
/// same way, the first two segments of each listed folder: a direct
/// subfolder holding no file below it (an empty folder) is a folder too.
fn folders_below<'a>(
    files: &'a [String],
    folders: &[String],
    top: &str,
) -> BTreeMap<String, Vec<&'a String>> {
    let mut grouped: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for file in files {
        let mut parts = file.splitn(3, '/');
        let (Some(head), Some(folder), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if head.eq_ignore_ascii_case(top) {
            grouped
                .entry(format!("{head}/{folder}"))
                .or_default()
                .push(file);
        }
    }
    for folder in folders {
        let mut parts = folder.splitn(3, '/');
        let (Some(head), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if head.eq_ignore_ascii_case(top) {
            let key = format!("{head}/{name}");
            // The same folder as a file group keeps the file's spelling.
            if !grouped
                .keys()
                .any(|group| vtree::fold_name(group) == vtree::fold_name(&key))
            {
                grouped.entry(key).or_default();
            }
        }
    }
    grouped
}

/// What steps 2-3 make of `files`' face folders for a team export (a referee
/// export's folders are `referees.rs`'s: `run` does not call this for one) with
/// `roster` for the names and empty slots (`None` in loose mode), and steps
/// 3-4 make of its boots and gloves folders for `engine` and `same_bytes`.
/// `folders` is the export's folder listing: a `Faces/`, `Boots/` or
/// `Gloves/` subfolder holding no file below it is still a folder (step 3's
/// empty face folder, and the modelless item folder).
pub(crate) fn player_folders(
    files: &[String],
    folders: &[String],
    roster: Option<&Roster>,
    engine: Engine,
    mut same_bytes: impl FnMut(&str, &str) -> bool,
) -> PlayerFolders {
    let mut plan = PlayerFolders::default();
    let mut players: BTreeMap<u8, PlayerFolder> = BTreeMap::new();
    // Step 3's face folders.
    face_folders(
        folders_below(files, folders, "faces"),
        roster,
        &mut players,
        &mut plan,
    );
    // Steps 3-4's item folders. The pairing needs both kinds' folders at
    // once — the cross-kind rules read the other kind's pairings — so it is
    // collected first, roster mode only; loose mode has none. Who wears
    // each folder is then the save's, the pairing's, or loose mode's
    // inference from the ID's position in its kind's block (step 11).
    let item_sets = [
        folders_below(files, folders, ItemKind::Boots.top()),
        folders_below(files, folders, ItemKind::Gloves.top()),
    ];
    let pairings = match roster {
        Some(roster) => pair_wearers(&item_sets[0], &item_sets[1], roster, &players),
        None => Pairings::default(),
    };
    plan.not_worn = pairings.not_worn;
    plan.findings.extend(pairings.findings);
    let [boots_set, gloves_set] = item_sets;
    for (kind, set) in [(ItemKind::Boots, boots_set), (ItemKind::Gloves, gloves_set)] {
        item_folders(
            set,
            kind,
            roster.map(|roster| Wearers {
                roster,
                paired: &pairings.folders[kind.index()],
            }),
            engine,
            &mut same_bytes,
            &mut players,
            &mut plan,
        );
    }
    // The player folder names and copies, every slot in order: the name is
    // the first non-empty candidate, cleaned — the face folder's name part,
    // then the worn boots folder's, then the worn gloves folder's, then the
    // save's name, then `NN` alone.
    for (nn, player) in &mut players {
        let candidates = [
            player.face_name_part.as_str(),
            player.boots_name_part.as_str(),
            player.gloves_name_part.as_str(),
            roster
                .and_then(|roster| roster.get(*nn))
                .map_or("", |p| p.name.as_str()),
        ];
        let name = candidates
            .iter()
            .find_map(|candidate| clean_folder_name(candidate));
        let folder = match &name {
            Some(name) => format!("Players/{nn:02} - {name}"),
            None => format!("Players/{nn:02}"),
        };
        for (relative, source) in &player.files {
            plan.copies
                .push((source.clone(), format!("{folder}/{relative}")));
        }
        let link = roster
            .and_then(|roster| roster.get(*nn))
            .and_then(|rostered| copy_link(*nn, rostered, player.own_face, &mut plan));
        let ingame_face = player.marker && link.is_none();
        if let Some(link) = link {
            plan.markers.push(format!("{folder}/{link}"));
        }
        if ingame_face {
            plan.markers.push(format!("{folder}/ingame_face.toml"));
        }
        if player.fpc_on {
            plan.markers.push(format!("{folder}/fpc_on"));
        }
        for link in &player.links {
            plan.markers.push(format!("{folder}/{link}"));
        }
        plan.folders.insert(
            *nn,
            OutputFolder {
                path: folder,
                named: name.is_some(),
                boots_folder: player.boots_folder,
                gloves_folder: player.gloves_folder,
                fpc_on: player.fpc_on,
                ingame_face,
            },
        );
    }
    plan
}

/// The name of the `.copy` link of `rostered`, the player of slot `nn`; `None`
/// when he copies no one, or has a face of his own (`own_face`), which stays
/// and is reported on his face folder. A link to a player of the save's own
/// teams is reported too, since another save may number that team otherwise.
/// The findings go into `plan`.
fn copy_link(
    nn: u8,
    rostered: &RosteredPlayer,
    own_face: bool,
    plan: &mut PlayerFolders,
) -> Option<String> {
    let copied = rostered.copies.as_ref()?;
    let id = copied.id.to_string();
    if own_face {
        plan.findings.push(tool_message(
            Code::BaseCopyBesideFace,
            Scope::Folder {
                export_id: INPUT,
                path: path_scope(&plan.faces[&nn]),
            },
            Disposition::Keep,
            vec![("id", id)],
        ));
        return None;
    }
    let link = format!("{id}.copy");
    if let Some(player) = &copied.of_save {
        plan.findings.push(tool_message(
            Code::BaseCopyOfSavePlayer,
            Scope::Export { export_id: INPUT },
            Disposition::Keep,
            vec![
                ("slot", format!("{nn:02}")),
                ("name", rostered.name.clone()),
                ("id", id),
                ("copied", player.name.clone()),
                ("team", player.team.clone()),
            ],
        ));
    }
    Some(link)
}

/// Whether `files`, a face folder's files, give the player a face: a model
/// under any name, since the old compile packed the whole folder as his face,
/// or a `face.xml`, which can name models of `Common/`. At any depth.
fn holds_a_face(files: &[&String]) -> bool {
    files.iter().any(|file| {
        let name = file_name(file);
        matches!(classify(name), FileKind::Model(_)) || name.eq_ignore_ascii_case("face.xml")
    })
}

/// Whether `files`, a face folder's files at `skip` bytes below their
/// input paths' root, are the game's own extracted path to its face
/// (step 3): every file below `common/character0/model/character/face/
/// real/` and one folder there, each segment's letter case aside, the
/// folder the same for every file. An empty folder is not one.
fn game_path(files: &[&String], skip: usize) -> bool {
    const REAL: [&str; 6] = ["common", "character0", "model", "character", "face", "real"];
    let mut inner: Option<&str> = None;
    for file in files {
        let mut segments = file[skip..].split('/');
        for known in REAL {
            if !segments
                .next()
                .is_some_and(|segment| segment.eq_ignore_ascii_case(known))
            {
                return false;
            }
        }
        let Some(segment) = segments.next() else {
            return false;
        };
        // A file directly at `real/`'s level is no innermost folder's.
        if segments.next().is_none() {
            return false;
        }
        match inner {
            None => inner = Some(segment),
            Some(seen) if !segment.eq_ignore_ascii_case(seen) => return false,
            _ => {}
        }
    }
    inner.is_some()
}

/// `relative` below its first seven segments (`common/character0/model/
/// character/face/real/<one folder>/`): the file's place in the face
/// folder once the game's own path is taken off.
fn below_game_path(relative: &str) -> &str {
    relative
        .splitn(8, '/')
        .nth(7)
        .expect("a `game_path` file has an eighth segment")
}

/// Step 3's face folders into `players`: each becomes its player folder,
/// the portrait renamed and the `ingame_face` spellings normalized to
/// `ingame_face.toml`.
fn face_folders(
    folders: BTreeMap<String, Vec<&String>>,
    roster: Option<&Roster>,
    players: &mut BTreeMap<u8, PlayerFolder>,
    plan: &mut PlayerFolders,
) {
    // Each slot's kept folder's input path, for the `other` context of a
    // second folder of the same slot.
    let mut taken: BTreeMap<u8, String> = BTreeMap::new();
    for (folder, folder_files) in folders {
        let folder_name = folder.rsplit('/').next().unwrap_or(folder.as_str());
        // Strays first (step 10): nothing after — not the refusals, not the
        // game-path check, not the file loop — sees them.
        let (strays, folder_files): (Vec<&String>, Vec<&String>) = folder_files
            .into_iter()
            .partition(|file| is_stray(file_name(file), None));
        plan.leftovers
            .extend(strays.iter().map(|file| (*file).clone()));
        let refused =
            |plan: &mut PlayerFolders, reason: UnmigratedReason, other: Option<String>| {
                plan.findings.push(unmigrated(
                    Scope::Folder {
                        export_id: INPUT,
                        path: path_scope(&folder),
                    },
                    Disposition::DropFolder,
                    reason,
                    other,
                    vec![],
                ));
                plan.consumed
                    .extend(folder_files.iter().map(|file| (*file).clone()));
            };
        // A slot that is not two digits making 01 to 23 is unmigrated content as
        // a whole folder, as is the second face folder of a slot (the first
        // by name is kept).
        let Some(nn) = slot_of(folder_name) else {
            refused(&mut *plan, UnmigratedReason::SlotInvalid, None);
            continue;
        };
        if let Some(first) = taken.get(&nn) {
            let first = first.clone();
            refused(&mut *plan, UnmigratedReason::SlotTaken, Some(first));
            continue;
        }
        taken.insert(nn, folder.clone());
        // The name part is what follows the five characters, its leading
        // spaces and hyphens trimmed.
        let name_part = folder_name
            .get(5..)
            .unwrap_or("")
            .trim_start_matches([' ', '-']);
        if roster.is_some_and(|roster| roster.get(nn).is_none()) {
            // An empty slot still becomes its player folder, with no
            // `settings.toml`; the compiler's validation rules on it as for
            // any export.
            plan.findings.push(tool_message(
                Code::RosterSlotEmpty,
                Scope::Folder {
                    export_id: INPUT,
                    path: path_scope(&folder),
                },
                Disposition::Keep,
                vec![("slot", format!("{nn:02}"))],
            ));
        }
        let player = players.entry(nn).or_insert_with(PlayerFolder::new);
        player.face_name = folder_name.to_owned();
        player.face_name_part = name_part.to_owned();
        player.has_face = true;
        // A face folder that is the game's own extracted path to its face:
        // the innermost folder's contents move instead, so the face the
        // old compile packed as it stood lands where the new format puts
        // it (step 3).
        let on_game_path = game_path(&folder_files, folder.len() + 1);
        // Every file lands under the player folder at its relative path,
        // except the portrait (`*portrait.dds`, renamed when alone) and the
        // `ingame_face` spellings (normalized to `ingame_face.toml`).
        let mut portraits = Vec::new();
        for file in &folder_files {
            plan.consumed.insert((*file).clone());
            let relative = &file[folder.len() + 1..];
            let relative = if on_game_path {
                below_game_path(relative)
            } else {
                relative
            };
            if relative.contains('/') {
                player.files.insert(relative.to_owned(), (*file).clone());
                continue;
            }
            if classify(relative) == FileKind::Marker(Marker::OldIngameFace) {
                player.marker = true;
            } else if relative.to_ascii_lowercase().ends_with("portrait.dds") {
                portraits.push((*file, relative));
            } else {
                player.files.insert(relative.to_owned(), (*file).clone());
            }
        }
        player.own_face = holds_a_face(&folder_files) && !player.marker;
        match portraits.as_slice() {
            [] => {}
            [(file, _)] => {
                player
                    .files
                    .insert("portrait.dds".to_owned(), (*file).clone());
                plan.portraits.insert(nn, (*file).clone());
            }
            many => {
                // One too many: each is reported, `other` naming another
                // candidate's input path, and left in the folder as named.
                for (index, &(file, relative)) in many.iter().enumerate() {
                    let other = many[if index == 0 { 1 } else { 0 }].0;
                    plan.findings.push(unmigrated(
                        Scope::File {
                            export_id: INPUT,
                            path: path_scope(file),
                        },
                        Disposition::Keep,
                        UnmigratedReason::PortraitTaken,
                        Some(other.clone()),
                        vec![],
                    ));
                    player.files.insert(relative.to_owned(), (*file).clone());
                }
            }
        }
    }
    plan.faces = taken;
}

/// The player slot an ID's position in its kind's old block of 25 IDs gives
/// (step 11): `101 + 25 × n`, the block `lowest` falls in (`101 + 25 ×
/// ⌊(lowest − 101) / 25⌋` is the block's first ID). Positions 24-25, the
/// block's spare positions, and IDs past it name nobody.
fn loose_slot(id: u32, lowest: u32) -> Option<u8> {
    // `i64`: a `lowest` below 101 must not underflow.
    let range_start = 101 + 25 * (i64::from(lowest) - 101).div_euclid(25);
    let slot = u8::try_from(i64::from(id) - range_start + 1).ok()?;
    (1..=23).contains(&slot).then_some(slot)
}

/// A name as the wearer pairing compares it: the lowercase letters and
/// digits alone (`char::is_alphanumeric`, lowercased), so punctuation and
/// letter case cannot keep a match apart (`81514- LET ME DEFEND` folds to
/// `81514letmedefend`). An empty remainder names nobody.
fn fold_wearer_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// The rule a paired folder got its worn ID by, which the finding names.
enum PairRule {
    /// `wearer_by_name`.
    Name,
    /// `wearer_by_number`: the other kind's same-numbered folder it
    /// followed.
    Number(String),
    /// `wearer_by_order`.
    Order,
}

/// What the pairing pass makes of the two kinds' folders (roster mode):
/// each paired folder's worn ID and rule, per kind; the `(kind, ID)` pairs
/// the cross-kind "no custom item" rule claims (step 8's
/// `custom_model_not_worn`); and the `custom_model_unpaired` refusals.
#[derive(Default)]
struct Pairings {
    /// Paired folders by kind: folder path → (the paired worn ID, the
    /// rule).
    folders: [BTreeMap<String, (u32, PairRule)>; 2],
    /// The `(kind, ID)` pairs the "no custom item" rule claims.
    not_worn: BTreeSet<(ItemKind, u32)>,
    /// The refusal findings of the last rule.
    findings: Vec<Message>,
}

/// One kind's folders as the pairing pass reads them.
struct KindState<'a> {
    /// The parsed folders, first of each ID: (folder path, its number,
    /// folded name part).
    folders: Vec<(&'a String, u32, String)>,
    /// Every parsed ID of the kind, a second folder's of one ID included.
    carried: BTreeSet<u32>,
    /// Indexes into `folders` of the unworn ones (no save record wears
    /// their number, a modelless folder included).
    unworn: Vec<usize>,
    /// The missing IDs — a rostered player's worn custom ID (above 100) no
    /// folder of the kind carries — to their wearer slots.
    missing: BTreeMap<u32, Vec<u8>>,
    /// Paired folders: folder path → (the worn ID, the rule).
    paired: BTreeMap<String, (u32, PairRule)>,
}

/// `kind`'s folders as the pairing pass reads them.
fn kind_state<'a>(
    kind: ItemKind,
    folders: &'a BTreeMap<String, Vec<&String>>,
    roster: &Roster,
) -> KindState<'a> {
    let mut parsed = Vec::new();
    let mut carried = BTreeSet::new();
    for folder in folders.keys() {
        let name = folder.rsplit('/').next().unwrap_or(folder.as_str());
        let Some((id, name_part)) = parse_item_name(kind, name) else {
            continue;
        };
        // Every parsed ID of the kind is carried, a second folder's of one
        // ID included; only the first folder of an ID is listed.
        if !carried.insert(id) {
            continue;
        }
        parsed.push((folder, id, fold_wearer_name(&name_part)));
    }
    let unworn = parsed
        .iter()
        .enumerate()
        .filter_map(|(index, &(_, id, _))| {
            (!(1..=23).any(|nn| {
                roster
                    .get(nn)
                    .is_some_and(|player| kind.worn_id(player) == id)
            }))
            .then_some(index)
        })
        .collect();
    let mut missing: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    for nn in 1..=23 {
        let Some(player) = roster.get(nn) else {
            continue;
        };
        let id = kind.worn_id(player);
        if id > 100 && !carried.contains(&id) {
            missing.entry(id).or_default().push(nn);
        }
    }
    KindState {
        folders: parsed,
        carried,
        unworn,
        missing,
        paired: BTreeMap::new(),
    }
}

/// The pairing pass (roster mode), over both kinds' folder listings at
/// once — the cross-kind rules read the other kind's pairings. In order:
/// name first (a missing ID pairs the one unworn folder named after its
/// wearers — two name-matching folders pair nothing, and a folder two
/// missing IDs name pairs neither); then a missing ID
/// that is a folder number of the other kind is claimed as "no custom
/// item"; then, over both kinds until neither pairs another folder, an
/// unworn folder follows its paired same-numbered other-kind folder when
/// the ID is missing of its own kind, and — only when that pairs nothing
/// more — a kind left with as many missing IDs as unworn folders pairs
/// them rank to rank; then a missing ID left beside an unworn folder
/// refuses.
fn pair_wearers(
    boots: &BTreeMap<String, Vec<&String>>,
    gloves: &BTreeMap<String, Vec<&String>>,
    roster: &Roster,
    players: &BTreeMap<u8, PlayerFolder>,
) -> Pairings {
    let mut kinds = [
        kind_state(ItemKind::Boots, boots, roster),
        kind_state(ItemKind::Gloves, gloves, roster),
    ];
    let mut pairings = Pairings::default();
    for kind in [ItemKind::Boots, ItemKind::Gloves] {
        let state = &mut kinds[kind.index()];
        // Every (missing ID, matching folder) edge, both directions
        // gathered before any pairs: a folder pairs by name only when
        // exactly one ID names it and that ID names exactly one folder —
        // a folder two missing IDs name pairs neither, as two folders
        // naming one ID pair nothing.
        let mut named: BTreeMap<&String, Vec<u32>> = BTreeMap::new();
        let mut matching: BTreeMap<u32, usize> = BTreeMap::new();
        for (id, wearers) in &state.missing {
            let mut names = BTreeSet::new();
            for &nn in wearers {
                if let Some(player_folder) = players.get(&nn) {
                    names.insert(fold_wearer_name(&player_folder.face_name));
                    names.insert(fold_wearer_name(&player_folder.face_name_part));
                }
                if let Some(player) = roster.get(nn) {
                    names.insert(fold_wearer_name(&player.name));
                }
            }
            names.retain(|name| !name.is_empty());
            for folder in state
                .unworn
                .iter()
                .map(|&index| &state.folders[index])
                .filter(|(_, _, folded)| names.contains(folded))
                .map(|(folder, _, _)| *folder)
            {
                named.entry(folder).or_default().push(*id);
                *matching.entry(*id).or_default() += 1;
            }
        }
        for (folder, ids) in named {
            if let [id] = ids.as_slice()
                && matching.get(id) == Some(&1)
            {
                state.paired.insert(folder.clone(), (*id, PairRule::Name));
            }
        }
        for (folder, id) in state
            .paired
            .iter()
            .map(|(folder, (id, _))| (folder.clone(), *id))
            .collect::<Vec<_>>()
        {
            state.missing.remove(&id);
            state
                .unworn
                .retain(|&index| state.folders[index].0 != &folder);
        }
    }
    // A missing ID that is a folder number of the other kind is "no custom
    // item of the kind": claimed, and takes no part in what follows.
    for kind in [ItemKind::Boots, ItemKind::Gloves] {
        let other = kind.other();
        let ids: Vec<u32> = kinds[kind.index()].missing.keys().copied().collect();
        for id in ids {
            if kinds[other.index()].carried.contains(&id) {
                kinds[kind.index()].missing.remove(&id);
                pairings.not_worn.insert((kind, id));
            }
        }
    }
    // Over both kinds until neither pairs another folder, each kind in
    // turn: an unworn folder follows a paired same-numbered folder of the
    // other kind, taking the ID it paired with when that is missing of its
    // own kind — and only when that pairs nothing more does the kind's own
    // order rule pair its equal counts rank to rank. A kind's ordered
    // folders may feed the other kind's next round.
    loop {
        let mut progress = false;
        for kind in [ItemKind::Boots, ItemKind::Gloves] {
            // One pass pairs all the number rule can this turn: the other
            // kind's pairings do not change during it, and this kind's
            // missing IDs and unworn folders only shrink.
            let (state, other_state) = {
                let (boots, gloves) = kinds.split_at_mut(1);
                match kind {
                    ItemKind::Boots => (&mut boots[0], &gloves[0]),
                    ItemKind::Gloves => (&mut gloves[0], &boots[0]),
                }
            };
            for index in state.unworn.clone() {
                let (folder, number, _) = &state.folders[index];
                let Some(other_folder) = other_state
                    .folders
                    .iter()
                    .find(|(_, other_number, _)| other_number == number)
                    .map(|(folder, _, _)| *folder)
                else {
                    continue;
                };
                let Some(&(id, _)) = other_state.paired.get(other_folder) else {
                    continue;
                };
                if !state.missing.contains_key(&id) {
                    continue;
                }
                state.paired.insert(
                    (*folder).clone(),
                    (id, PairRule::Number(other_folder.clone())),
                );
                state.missing.remove(&id);
                state.unworn.retain(|&other_index| other_index != index);
                progress = true;
            }
            let state = &mut kinds[kind.index()];
            if !state.missing.is_empty() && state.missing.len() == state.unworn.len() {
                let mut by_number = state.unworn.clone();
                by_number.sort_by_key(|&index| state.folders[index].1);
                for (&index, id) in by_number
                    .iter()
                    .zip(state.missing.keys().copied().collect::<Vec<_>>())
                {
                    state
                        .paired
                        .insert(state.folders[index].0.clone(), (id, PairRule::Order));
                }
                state.missing.clear();
                state.unworn.clear();
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    // A missing ID left beside an unworn folder of its kind: the save and
    // the export disagree — a refusal per wearer of each leftover ID.
    for kind in [ItemKind::Boots, ItemKind::Gloves] {
        let state = &kinds[kind.index()];
        if state.missing.is_empty() || state.unworn.is_empty() {
            continue;
        }
        for (id, wearers) in &state.missing {
            for &nn in wearers {
                pairings.findings.push(tool_message(
                    Code::CustomModelUnpaired,
                    Scope::Export { export_id: INPUT },
                    Disposition::Keep,
                    vec![
                        ("slot", format!("{nn:02}")),
                        ("key", kind.key().to_owned()),
                        ("id", id.to_string()),
                    ],
                ));
            }
        }
    }
    pairings.folders = [
        std::mem::take(&mut kinds[0].paired),
        std::mem::take(&mut kinds[1].paired),
    ];
    pairings
}

/// Roster mode's answer to "who may wear a folder of this kind": the save's
/// wearer map and the pass's pairings for it (`None` in loose mode, where
/// the wearer is the ID's position in the kind's old block, step 11).
#[derive(Clone, Copy)]
struct Wearers<'a> {
    /// The save's wearer map.
    roster: &'a Roster,
    /// The pass's pairings for the kind.
    paired: &'a BTreeMap<String, (u32, PairRule)>,
}

/// Steps 3-4's item folders of `kind`: name, ID and wearers resolve, then
/// each is merged into its one wearer's folder (Fox only), or kept shared
/// with a link. `roster` is the save's wearer map, `None` in loose mode,
/// where the wearer is the ID's position in the kind's block (step 11).
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn item_folders(
    folders: BTreeMap<String, Vec<&String>>,
    kind: ItemKind,
    roster: Option<Wearers>,
    engine: Engine,
    same_bytes: &mut impl FnMut(&str, &str) -> bool,
    players: &mut BTreeMap<u8, PlayerFolder>,
    plan: &mut PlayerFolders,
) {
    /// A shared folder as the inputs give it: name part or the ID spelling,
    /// colliding names resolved below.
    struct Shared {
        id: u32,
        name_part: String,
        files: Vec<(String, String)>,
        wearers: Vec<u8>,
    }
    /// Whether `other` holds the same files as `first`: the same relative
    /// paths, letter case aside, each byte for byte.
    fn same_files(
        first: &Shared,
        other: &Shared,
        same_bytes: &mut impl FnMut(&str, &str) -> bool,
    ) -> bool {
        fn by_folded_path(item: &Shared) -> BTreeMap<String, &String> {
            item.files
                .iter()
                .map(|(input, relative)| (vtree::fold_name(relative), input))
                .collect()
        }
        let (first_files, other_files) = (by_folded_path(first), by_folded_path(other));
        first_files.len() == other_files.len()
            && other_files.iter().all(|(path, input)| {
                first_files
                    .get(path)
                    .is_some_and(|first_input| same_bytes(first_input, input))
            })
    }
    // Each ID's kept folder's input path, for the `other` context of a
    // second folder of the same ID.
    let mut taken: BTreeMap<u32, String> = BTreeMap::new();
    let mut shared: Vec<Shared> = Vec::new();
    // Loose mode's block is inferred from the kind's own lowest folder ID
    // (step 11): one kind's numbering cannot move the other's pairings.
    let lowest: Option<u32> = folders
        .keys()
        .filter_map(|folder| {
            parse_item_name(kind, folder.rsplit('/').next().unwrap_or(folder.as_str()))
                .map(|(id, _)| id)
        })
        .min();
    for (folder, folder_files) in folders {
        let folder_name = folder.rsplit('/').next().unwrap_or(folder.as_str());
        // Strays first (step 10): nothing after — not the refusals, not the
        // shared-folder comparison, the merge or the modelless check —
        // sees them.
        let (strays, folder_files): (Vec<&String>, Vec<&String>) = folder_files
            .into_iter()
            .partition(|file| is_stray(file_name(file), Some((kind, engine))));
        plan.leftovers
            .extend(strays.iter().map(|file| (*file).clone()));
        let refused =
            |plan: &mut PlayerFolders, reason: UnmigratedReason, other: Option<String>| {
                plan.findings.push(unmigrated(
                    Scope::Folder {
                        export_id: INPUT,
                        path: path_scope(&folder),
                    },
                    Disposition::DropFolder,
                    reason,
                    other,
                    vec![],
                ));
                plan.consumed
                    .extend(folder_files.iter().map(|file| (*file).clone()));
            };
        // Any other spelling is unmigrated content as a whole folder, as is
        // the second folder of one kind with one ID (the first by name). A
        // folder nobody wears is no refusal here: loose mode refuses it
        // `loose_unplaceable`, roster mode pairs it or leaves it a leftover
        // (below).
        let Some((id, name_part)) = parse_item_name(kind, folder_name) else {
            refused(&mut *plan, UnmigratedReason::IdInvalid, None);
            continue;
        };
        if let Some(first) = taken.get(&id) {
            let first = first.clone();
            refused(&mut *plan, UnmigratedReason::IdTaken, Some(first));
            continue;
        }
        taken.insert(id, folder.clone());
        let mut wearers: Vec<u8> = match roster {
            Some(w) => (1..=23)
                .filter(|nn| {
                    w.roster
                        .get(*nn)
                        .is_some_and(|player| kind.worn_id(player) == id)
                })
                .collect(),
            // Loose mode (step 11): the ID's position in its kind's block.
            None => loose_slot(id, lowest.expect("this folder's own ID is among them"))
                .into_iter()
                .collect(),
        };
        let mut pairing: Option<(u32, &PairRule)> = None;
        if wearers.is_empty() {
            // With a roster nobody wears it: the pass may still have paired
            // it, by name, number or order; otherwise its files are
            // leftovers (step 3). Loose mode keeps the refusal: a folder
            // it cannot place may be anyone's (step 11).
            match roster {
                Some(w) => match w.paired.get(&folder) {
                    Some(&(paired_id, ref rule)) => {
                        wearers = (1..=23)
                            .filter(|nn| {
                                w.roster
                                    .get(*nn)
                                    .is_some_and(|player| kind.worn_id(player) == paired_id)
                            })
                            .collect();
                        pairing = Some((paired_id, rule));
                    }
                    None => {
                        plan.leftovers
                            .extend(folder_files.iter().map(|file| (*file).clone()));
                        continue;
                    }
                },
                None => {
                    refused(&mut *plan, UnmigratedReason::LooseUnplaceable, None);
                    continue;
                }
            }
        }
        // Step 11's assumed pairing is stated; a pass pairing is reported
        // the same way, the save's worn ID named per wearer so the member
        // can check it.
        match (roster, pairing) {
            (None, _) => plan.findings.push(tool_message(
                Code::WearerAssumed,
                Scope::Folder {
                    export_id: INPUT,
                    path: path_scope(&folder),
                },
                Disposition::Keep,
                vec![
                    ("id", format!("{id:04}")),
                    ("slot", format!("{:02}", wearers[0])),
                ],
            )),
            (Some(_), Some((paired_id, rule))) => {
                for &nn in &wearers {
                    let mut context =
                        vec![("slot", format!("{nn:02}")), ("id", paired_id.to_string())];
                    let code = match rule {
                        PairRule::Name => Code::WearerByName,
                        PairRule::Order => Code::WearerByOrder,
                        PairRule::Number(from) => {
                            context.push(("from", from.clone()));
                            Code::WearerByNumber
                        }
                    };
                    plan.findings.push(tool_message(
                        code,
                        Scope::Folder {
                            export_id: INPUT,
                            path: path_scope(&folder),
                        },
                        Disposition::Keep,
                        context,
                    ));
                }
            }
            (Some(_), None) => {}
        }
        let worn = plan.worn.len();
        plan.worn.push(WornFolder {
            kind,
            id,
            folder: folder.clone(),
            wearers: wearers.clone(),
            paired: pairing.is_some(),
            merged: false,
        });
        // A folder holding no model (nothing, or a `boots.skl` alone) is
        // how a member hid the player's boots or hands: each wearer gets
        // the `fpc_on` marker and his category is accounted for, the
        // folder's files are leftovers, and its name part names nobody
        // (step 3).
        let modelless = !folder_files
            .iter()
            .any(|file| matches!(classify(file_name(file)), FileKind::Model(_)));
        if modelless {
            for &nn in &wearers {
                let player = players.entry(nn).or_insert_with(PlayerFolder::new);
                // As for a worn folder's wearer: no kept face folder still
                // means `ingame_face.toml`.
                player.marker = player.marker || !player.has_face;
                player.fpc_on = true;
                match kind {
                    ItemKind::Boots => player.boots_folder = true,
                    ItemKind::Gloves => player.gloves_folder = true,
                }
            }
            plan.leftovers
                .extend(folder_files.iter().map(|file| (*file).clone()));
            continue;
        }
        for &nn in &wearers {
            let player = players.entry(nn).or_insert_with(PlayerFolder::new);
            // A wearer with no kept face folder still gets the
            // `ingame_face.toml` marker file.
            player.marker = player.marker || !player.has_face;
            match kind {
                ItemKind::Boots => {
                    player.boots_name_part = name_part.clone();
                    player.boots_folder = true;
                }
                ItemKind::Gloves => {
                    player.gloves_name_part = name_part.clone();
                    player.gloves_folder = true;
                }
            }
        }
        // On a Fox export a folder used by exactly one player merges into his
        // folder; pre-Fox never merges, and a path two folders share, folded
        // (`Skin.dds` and `skin.dds` are one on Windows), with different bytes
        // keeps the item folder shared instead (`merge_kept_shared`, the
        // first clashing path in its context).
        let never_merges = match engine {
            Engine::PreFox => true,
            Engine::Fox => false,
        };
        let player = &players[&wearers[0]];
        let keep_shared = never_merges || wearers.len() > 1;
        let clash = if keep_shared {
            None
        } else {
            folder_files.iter().find_map(|file| {
                let relative = &file[folder.len() + 1..];
                let folded = written_folded(relative);
                player
                    .files
                    .iter()
                    .filter(|(path, _)| written_folded(path) == folded)
                    .any(|(_, existing)| !same_bytes(existing, file))
                    .then(|| relative.to_owned())
            })
        };
        if let Some(path) = clash.as_deref() {
            plan.findings.push(tool_message(
                Code::MergeKeptShared,
                Scope::Folder {
                    export_id: INPUT,
                    path: path_scope(&folder),
                },
                Disposition::Keep,
                vec![("path", path.to_owned())],
            ));
        }
        let share = keep_shared || clash.is_some();
        plan.consumed
            .extend(folder_files.iter().map(|file| (*file).clone()));
        if share {
            shared.push(Shared {
                id,
                name_part,
                files: folder_files
                    .iter()
                    .map(|file| ((*file).clone(), file[folder.len() + 1..].to_owned()))
                    .collect(),
                wearers,
            });
        } else {
            plan.worn[worn].merged = true;
            let player = players
                .get_mut(&wearers[0])
                .expect("the wearer's folder was ensured");
            // The skip compares with the player's paths as they were before
            // this folder's loop: two of the folder's own files that fold
            // equal both go in, for the output's collision rule to decide.
            let held: BTreeSet<String> = player
                .files
                .keys()
                .map(|path| written_folded(path))
                .collect();
            for file in &folder_files {
                let relative = &file[folder.len() + 1..];
                let folded = written_folded(relative);
                // A folded-equal path the player folder already held
                // (byte-equal by the clash check above) keeps the player
                // folder's spelling.
                if held.contains(&folded) {
                    continue;
                }
                player.files.insert(relative.to_owned(), (*file).clone());
            }
        }
    }
    // Two shared folders of one kind whose names match, letter case aside,
    // compared each with the lowest-ID one of its name. One holding the same
    // files (the same paths folded, each byte for byte) is the same model
    // under another ID: it merges — its files are not copied and its wearers
    // link the lowest ID's folder name. One that differs takes its ID
    // spelling, the links following, so no wearer loads another's model.
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut names: Vec<String> = shared
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let name = clean_folder_name(&item.name_part)
                .unwrap_or_else(|| format!("{}{:04}", kind.letter(), item.id));
            by_name
                .entry(vtree::fold_name(&name))
                .or_default()
                .push(index);
            name
        })
        .collect();
    let mut merged = vec![false; shared.len()];
    for indexes in by_name.values_mut() {
        indexes.sort_by_key(|&index| shared[index].id);
        let first = indexes[0];
        for &index in &indexes[1..] {
            if same_files(&shared[first], &shared[index], same_bytes) {
                names[index] = names[first].clone();
                merged[index] = true;
            } else {
                names[index] = format!("{}{:04}", kind.letter(), shared[index].id);
            }
        }
    }
    for (index, (item, name)) in shared.iter().zip(&names).enumerate() {
        if !merged[index] {
            for (file, relative) in &item.files {
                plan.copies.push((
                    file.clone(),
                    format!("{}/{name}/{relative}", kind.shared_top()),
                ));
            }
        }
        for &nn in &item.wearers {
            players
                .get_mut(&nn)
                .expect("a wearer's folder was ensured")
                .links
                .insert(format!("{name}.{}", kind.word()));
        }
    }
}

#[cfg(test)]
mod tests;

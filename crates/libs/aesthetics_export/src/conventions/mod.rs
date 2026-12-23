//! The export format as data, no logic: name conventions and kind tables every
//! consumer shares, so a new allowed name is a table entry, not a behavior.

mod file_types;
mod kit_token;
mod mips_alpha;
mod player_folder;

use crate::slots::PlayerSlot;

pub use file_types::{
    FileKind, Marker, MetadataFile, ModelFormat, SharedKind, classify, common_link_name,
    common_link_target, is_txt_note, texture_extensions,
};
pub(crate) use file_types::{
    copy_link_id, disallowed_case, icon_number, is_logo_texture, shared_link_name, strip_prefix_ci,
};
pub(crate) use kit_token::names_kit_fallback;
pub use kit_token::{
    KitToken, LegacyKitToken, kit_folder, kit_path_token, kit_set_member, kit_token,
    kit_token_starts, legacy_kit_tokens, variant_path, variant_stem, without_kit_token,
};
pub use mips_alpha::mips_alpha;
pub use player_folder::{
    ModelSuffix, ends_with_name, is_player_singleton, misplaced_type, model_suffix,
    without_platform,
};
pub(crate) use player_folder::{is_boots, is_explicit_face, is_gloves};

/// One of the eight content folders at the export root; the draft groups each
/// by kind. `all/` lives inside `Kits/` and is not a kind of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ContentFolder {
    /// `Players/`, the player folders.
    Players,
    /// `Faces/`, shared face folders.
    Faces,
    /// `Boots/`, shared boots folders.
    Boots,
    /// `Gloves/`, shared gloves folders.
    Gloves,
    /// `Kits/`, the kit folders (`all/` included).
    Kits,
    /// `Portraits/`.
    Portraits,
    /// `Collars/`.
    Collars,
    /// `Common/`, the team's shared content.
    Common,
}

/// The eight content folder names at the export root (matched
/// ASCII-case-insensitively): everything else at the root is an unrecognized
/// folder.
pub(crate) const CONTENT_FOLDERS: [(&str, ContentFolder); 8] = [
    ("Players", ContentFolder::Players),
    ("Faces", ContentFolder::Faces),
    ("Boots", ContentFolder::Boots),
    ("Gloves", ContentFolder::Gloves),
    ("Kits", ContentFolder::Kits),
    ("Portraits", ContentFolder::Portraits),
    ("Common", ContentFolder::Common),
    ("Collars", ContentFolder::Collars),
];

/// The small file names the structure pass reads eagerly: `players.txt`,
/// `refs.txt`, `notes.txt`, by name (ASCII-case-insensitively) at any depth,
/// so the consumer needs no root normalization of its own.
pub fn is_small_metadata(path: &str) -> bool {
    const NAMES: [&str; 3] = ["players.txt", "refs.txt", "notes.txt"];
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    NAMES.iter().any(|known| name.eq_ignore_ascii_case(known))
}

/// File names a file browser writes, never an author: `parse_listing` leaves
/// them out of the draft and reports nothing ("Validation semantics" → "OS
/// artifacts").
pub(crate) const OS_ARTIFACTS: [&str; 3] = ["thumbs.db", "desktop.ini", ".ds_store"];

/// Whether `name` (a path's last segment) is an OS artifact, ASCII-case-
/// insensitively: one of `Thumbs.db`, `desktop.ini` or `.DS_Store`, the files a
/// file browser writes and an export never means to carry.
pub fn is_os_artifact(name: &str) -> bool {
    OS_ARTIFACTS
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known))
}

/// A player or kit folder's `<head>[<separator><label>]` split ("Validation
/// semantics" → "Folder names"): after any leading whitespace the head is
/// the run of ASCII alphanumerics. A `-` (spaces around it optional)
/// introduces the label, else whitespace does; the label is trimmed, `None`
/// when it trims to empty or the name ends at the head. Anything else right
/// after the head (`15_Snuffy`) makes the trimmed name the head, with no
/// label.
pub fn split_folder_name(name: &str) -> (&str, Option<&str>) {
    let name = name.trim_start();
    let head_len = name
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(name.len());
    let (head, rest) = name.split_at(head_len);
    let label = match rest.trim_start().strip_prefix('-') {
        Some(label) => label.trim(),
        None if rest.starts_with(char::is_whitespace) => rest.trim(),
        None => return (name.trim(), None),
    };
    (head, (!label.is_empty()).then_some(label))
}

/// The slot a player folder's or portrait's name claims ("Validation
/// semantics" → "Folder names" and the `Portraits/` row): the
/// `split_folder_name` head all ASCII digits making a `PlayerSlot` (`05`,
/// `05 - Bob`, `05-Bob` and `05 Bob` alike read as slot 05; `081` is no slot
/// 08, `05_Bob` and `player_05` no slot at all).
pub fn folder_slot(name: &str) -> Option<PlayerSlot> {
    let (head, _) = split_folder_name(name);
    head.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| head.parse::<u8>().ok())
        .flatten()
        .and_then(PlayerSlot::new)
}

/// The name a numbered player folder's `name = true` writes ("Validation
/// semantics" → "Folder names"): the `split_folder_name` label when the head
/// is all digits (`03 - Jean-Pierre` and `03 Jean-Pierre` give
/// `Jean-Pierre`), else the whole name (`15` gives `15`, `Snuffy Jones`
/// gives `Snuffy Jones`).
pub fn folder_player_name(folder_name: &str) -> &str {
    let (head, label) = split_folder_name(folder_name);
    if !head.is_empty() && head.bytes().all(|byte| byte.is_ascii_digit()) {
        label.unwrap_or(folder_name)
    } else {
        folder_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_small_metadata_recognizes_the_three_names_at_any_depth() {
        for path in [
            "players.txt",
            "wrapper/players.txt",
            "wrapper/NOTES.TXT",
            "notes.txt",
            "refs.txt",
            "a\\b\\players.txt",
        ] {
            assert!(is_small_metadata(path), "{path}");
        }
        for path in [
            "Kits/p1/icon.txt",
            "colors.txt",
            "Players/03 - A/settings.toml",
            "config.toml",
            "players.txt.bak",
        ] {
            assert!(!is_small_metadata(path), "{path}");
        }
    }

    #[test]
    fn split_folder_name_reads_the_head_then_a_separator_then_the_label() {
        for (name, expected) in [
            ("15 - Snuffy", ("15", Some("Snuffy"))),
            ("15-Snuffy", ("15", Some("Snuffy"))),
            ("15 -Snuffy", ("15", Some("Snuffy"))),
            ("15- Snuffy", ("15", Some("Snuffy"))),
            ("15 Snuffy", ("15", Some("Snuffy"))),
            ("15", ("15", None)),
            ("15 ", ("15", None)),
            ("15 - ", ("15", None)),
            ("15-", ("15", None)),
            ("03 Jean-Pierre", ("03", Some("Jean-Pierre"))),
            ("03 Jean Pierre", ("03", Some("Jean Pierre"))),
            ("03 - Jean-Pierre", ("03", Some("Jean-Pierre"))),
            (" p2", ("p2", None)),
            ("p1 Lakers", ("p1", Some("Lakers"))),
            ("15_Snuffy", ("15_Snuffy", None)),
            ("15_Snuffy ", ("15_Snuffy", None)),
        ] {
            assert_eq!(split_folder_name(name), expected, "{name}");
        }
    }

    #[test]
    fn folder_slot_claims_the_leading_number() {
        for name in ["15 Snuffy", "15-Snuffy", "15"] {
            assert_eq!(folder_slot(name), PlayerSlot::new(15), "{name}");
        }
        assert_eq!(folder_slot("5 Bob"), PlayerSlot::new(5));
        for name in ["15_Snuffy", "24 Bob", "081", "Snuffy"] {
            assert_eq!(folder_slot(name), None, "{name}");
        }
    }

    #[test]
    fn folder_player_name_is_the_label_or_the_whole_name() {
        assert_eq!(folder_player_name("03 - Jean-Pierre"), "Jean-Pierre");
        assert_eq!(folder_player_name("03 Jean-Pierre"), "Jean-Pierre");
        assert_eq!(folder_player_name("03 Jean Pierre"), "Jean Pierre");
        assert_eq!(folder_player_name("15 Snuffy"), "Snuffy");
        assert_eq!(folder_player_name("Snuffy Jones"), "Snuffy Jones");
        assert_eq!(folder_player_name("07"), "07");
    }
}

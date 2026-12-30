//! The findings with one obvious fix: a file or folder of the export under a name a rename puts
//! right. The button under such a finding in the grid's detail window makes the rename.

use std::path::{Path, PathBuf};

use aesthetics_export::{FileKind, Marker, MetadataFile, classify, folder_slot};
use export_grid::{FixButton, FixClick, Open, Row, cell_places};
use studio_core::{Message, Scope};
use vtree::ScopePath;

use crate::paths::rename_entry;
use crate::row_actions::WAITS;

/// The rename that fixes a finding.
struct Rename {
    /// The file or folder, at its path in the export.
    entry: ScopePath,
    /// Its new name, in the folder it is in.
    new_name: String,
}

/// The button under `finding`, one of `row`'s; `None` when no rename fixes it, and in an
/// archive, where nothing is renamed.
pub(crate) fn button(row: &Row, finding: &Message) -> Option<FixButton> {
    folder(row)?;
    let Rename { entry, new_name } = rename_for(finding)?;
    Some(FixButton {
        label: format!("Rename {} to {new_name}", entry.name()),
        tooltip: "A rename; refused when that name exists",
        waits: WAITS,
    })
}

/// Makes the rename of the button `click` was on, in the folder its row of `rows` was read from;
/// `None` when there is no such row or fix any more.
pub(crate) fn run(rows: &[Row], click: &FixClick) -> Option<anyhow::Result<()>> {
    let row = rows.iter().find(|row| row.key == click.row)?;
    let Rename { entry, new_name } = rename_for(&click.finding)?;
    let findings = cell_places(row).flat_map(|(_, cell)| &cell.messages);
    let source = folder(row)?.join(path_on_disk(findings, &entry));
    Some(rename_entry(&source, &source.with_file_name(new_name)))
}

/// The folder `row`'s export is; `None` for an archive.
fn folder(row: &Row) -> Option<&Path> {
    match row.label.open.as_ref()? {
        Open::Folder(path) => Some(path),
        Open::Select(_) => None,
    }
}

/// Where `entry` is in the folder of the export whose check gave `findings`. The check leaves two
/// folder layers out of the paths it gives: a folder that holds the whole export, and a content
/// folder inside its own double (`Players/Players`). It reports each with a `nested_folders_fixed`
/// finding, whose `folder` is put back here.
pub(crate) fn path_on_disk<'a>(
    findings: impl IntoIterator<Item = &'a Message>,
    entry: &ScopePath,
) -> PathBuf {
    let mut path = entry.as_str().to_owned();
    let mut wrapper = None;
    for finding in findings {
        if finding.code.code != "nested_folders_fixed" {
            continue;
        }
        let folder = field(finding, "folder");
        if let Scope::Folder { path: content, .. } = &finding.scope {
            if let Some(doubled) = folder
                && let Some(below) = entry.as_str().strip_prefix(content.as_str())
            {
                path = format!("{doubled}{below}");
            }
        } else {
            wrapper = folder;
        }
    }
    let segments = wrapper.into_iter().chain(path.split('/'));
    segments.collect()
}

/// The value of `finding`'s context field `key`.
fn field<'a>(finding: &'a Message, key: &str) -> Option<&'a str> {
    let mut fields = finding.context.iter();
    fields.find_map(|(name, value)| (name == key).then_some(value.as_str()))
}

/// The rename that fixes `finding`, or `None`.
fn rename_for(finding: &Message) -> Option<Rename> {
    let (entry, new_name) = match (finding.code.code.as_ref(), &finding.scope) {
        ("file_type_disallowed" | "common_file_disallowed", scope)
            if field(finding, "case") == Some("hidden_txt") =>
        {
            let entry = match scope {
                Scope::File { path, .. } => path.clone(),
                Scope::Folder { path, .. } => {
                    ScopePath::new(&format!("{path}/{}", field(finding, "file")?)).ok()?
                }
                Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => return None,
            };
            let new_name = without_txt(entry.name())?;
            (entry, new_name)
        }
        ("root_file_unexpected", Scope::File { path, .. }) if path.segments().count() == 1 => {
            let new_name = without_txt(path.name()).filter(|name| is_root_text(name))?;
            (path.clone(), new_name)
        }
        ("portrait_name_invalid", Scope::File { path, .. }) if path.segments().count() == 2 => {
            (path.clone(), portrait_name(path.name())?)
        }
        ("player_folder_number_invalid", Scope::Folder { path, .. }) => {
            (path.clone(), player_name(path.name())?)
        }
        _ => return None,
    };
    Some(Rename { entry, new_name })
}

/// `settings.toml` for `settings.toml.txt`: `name` without its last extension, when that is
/// `txt`.
fn without_txt(name: &str) -> Option<String> {
    let (stem, extension) = name.rsplit_once('.')?;
    extension
        .eq_ignore_ascii_case("txt")
        .then(|| stem.to_owned())
}

/// Whether `name` is one of the `.txt` files that go beside the content folders.
fn is_root_text(name: &str) -> bool {
    use MetadataFile::{ColorsTxt, NotesTxt, PlayersTxt, Readme, RefLists, RefsTxt};
    without_txt(name).is_some()
        && matches!(
            classify(name),
            FileKind::Metadata(PlayersTxt | RefsTxt | RefLists | NotesTxt | ColorsTxt | Readme)
                | FileKind::Marker(Marker::WriteNames)
        )
}

/// `05.dds` for the texture `player_05.dds`.
fn portrait_name(name: &str) -> Option<String> {
    const PREFIX: &str = "player_";
    let (stem, extension) = name.rsplit_once('.')?;
    let prefixed = stem.get(..PREFIX.len())?.eq_ignore_ascii_case(PREFIX);
    let number = &stem[PREFIX.len()..];
    (prefixed && is_player_number(number) && classify(name) == FileKind::Texture)
        .then(|| format!("{number}.{extension}"))
}

/// `15 - Snuffy` for `15_Snuffy`.
fn player_name(name: &str) -> Option<String> {
    let (number, player) = name.split_once('_')?;
    let player = player.trim();
    (number.len() <= 2 && is_player_number(number) && !player.is_empty())
        .then(|| format!("{number} - {player}"))
}

/// Whether `text` is a team player's number and nothing else.
fn is_player_number(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit()) && folder_slot(text).is_some()
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use studio_core::{Disposition, ExportId, MessageCode, Severity};

    use super::*;
    use crate::messages::TOOL_ID;

    /// The finding `code` about `scope`, with the context `fields`.
    fn finding(code: &'static str, scope: Scope, fields: &[(&str, &str)]) -> Message {
        let owned = |(key, value): &(&str, &str)| ((*key).to_owned(), (*value).to_owned());
        Message {
            code: MessageCode {
                tool_id: TOOL_ID,
                code: Cow::Borrowed(code),
            },
            severity: Severity::Error,
            disposition: Disposition::DropFile,
            scope,
            context: fields.iter().map(owned).collect(),
        }
    }

    fn file(path: &str) -> Scope {
        Scope::File {
            export_id: ExportId(1),
            path: ScopePath::new(path).unwrap(),
        }
    }

    fn folder(path: &str) -> Scope {
        Scope::Folder {
            export_id: ExportId(1),
            path: ScopePath::new(path).unwrap(),
        }
    }

    /// The path and the new name of `finding`'s rename.
    fn renamed(finding: &Message) -> Option<(String, String)> {
        rename_for(finding).map(|rename| (rename.entry.to_string(), rename.new_name))
    }

    /// `renamed`'s answer for `entry` renamed to `new_name`.
    fn to(entry: &str, new_name: &str) -> Option<(String, String)> {
        Some((entry.to_owned(), new_name.to_owned()))
    }

    // A player's, a shared and a kit folder's finding is about the folder, with the file in its
    // context; `Collars/`' is about the file and has it in its context too; `Common/`'s is about
    // the file alone.
    #[test]
    fn a_hidden_txt_loses_its_last_txt_wherever_its_finding_names_it() {
        let hidden = ("case", "hidden_txt");
        let player = "Players/03 - B";
        for (scope, name, entry, new_name) in [
            (
                folder(player),
                "settings.toml.txt",
                "Players/03 - B/settings.toml.txt",
                "settings.toml",
            ),
            (
                folder(player),
                "Settings.TOML.TXT",
                "Players/03 - B/Settings.TOML.TXT",
                "Settings.TOML",
            ),
            (
                folder(player),
                "jessie/a.txt.dds.txt",
                "Players/03 - B/jessie/a.txt.dds.txt",
                "a.txt.dds",
            ),
            (
                folder("Kits/p1"),
                "kit.dds.txt",
                "Kits/p1/kit.dds.txt",
                "kit.dds",
            ),
            (
                file("Collars/sub/collar_12.fmdl.txt"),
                "sub/collar_12.fmdl.txt",
                "Collars/sub/collar_12.fmdl.txt",
                "collar_12.fmdl",
            ),
        ] {
            let finding = finding("file_type_disallowed", scope, &[("file", name), hidden]);
            assert_eq!(renamed(&finding), to(entry, new_name), "{name}");
        }
        let common = "Common/sub/skin.dds.txt";
        let finding = finding("common_file_disallowed", file(common), &[hidden]);
        assert_eq!(renamed(&finding), to(common, "skin.dds"));
    }

    // `settings.toml` belongs in a player's folder, so losing its `.txt` at the root leaves it
    // just as unexpected.
    #[test]
    fn a_text_file_of_the_export_s_root_loses_the_txt_that_was_added_to_its_own() {
        for (path, new_name) in [
            ("players.txt.txt", Some("players.txt")),
            ("Colors.txt.TXT", Some("Colors.txt")),
            ("notes.txt.txt", Some("notes.txt")),
            ("refs.txt.txt", Some("refs.txt")),
            ("ref_lists.txt.txt", Some("ref_lists.txt")),
            ("README.txt.txt", Some("README.txt")),
            ("write_names.txt.txt", Some("write_names.txt")),
            // A referee export's, which takes none: `write_names` alone is the marker too.
            ("write_names.txt", None),
            ("settings.toml.txt", None),
            ("settings.toml", None),
            ("foo.txt.txt", None),
            ("foo.txt", None),
            ("Players/players.txt.txt", None),
        ] {
            let finding = finding("root_file_unexpected", file(path), &[]);
            let expected = new_name.and_then(|new_name| to(path, new_name));
            assert_eq!(renamed(&finding), expected, "{path}");
        }
        let folder = finding("root_file_unexpected", folder("players.txt.txt"), &[]);
        assert_eq!(renamed(&folder), None, "a folder");
    }

    #[test]
    fn a_disallowed_file_of_another_case_has_no_rename() {
        for (name, case) in [
            ("readme.doc", "unknown"),
            ("foo.txt", "unknown"),
            ("notes.txt", "place"),
        ] {
            let context = [("file", name), ("case", case), ("closest", "fpc_on")];
            let player = finding("file_type_disallowed", folder("Players/03 - B"), &context);
            assert_eq!(renamed(&player), None, "{name}");
            let common = file(&format!("Common/{name}"));
            let common = finding("common_file_disallowed", common, &context[1..]);
            assert_eq!(renamed(&common), None, "{name}");
        }
    }

    #[test]
    fn a_portrait_named_player_and_his_number_keeps_the_number_and_the_extension() {
        for (path, new_name) in [
            ("Portraits/player_05.dds", Some("05.dds")),
            ("portraits/Player_05.DDS", Some("05.DDS")),
            ("Portraits/PLAYER_5.png", Some("5.png")),
            ("Portraits/player_23.dds", Some("23.dds")),
            ("Portraits/player_24.dds", None),
            ("Portraits/player_00.dds", None),
            ("Portraits/player_70105.dds", None),
            ("Portraits/player_05 - Bob.dds", None),
            ("Portraits/player_.dds", None),
            ("Portraits/player_05.doc", None),
            ("Portraits/player_05.dds.txt", None),
            ("Portraits/old/player_05.dds", None),
            ("Portraits/ポートレート05.dds", None),
            ("Portraits/Bob.dds", None),
        ] {
            let finding = finding("portrait_name_invalid", file(path), &[]);
            let expected = new_name.and_then(|new_name| to(path, new_name));
            assert_eq!(renamed(&finding), expected, "{path}");
        }
    }

    #[test]
    fn a_player_folder_with_an_underscore_after_its_number_gets_a_hyphen() {
        for (name, new_name) in [
            ("15_Snuffy", Some("15 - Snuffy")),
            ("5_Bob", Some("5 - Bob")),
            ("07_ Big_Bob", Some("07 - Big_Bob")),
            ("24_Bob", None),
            ("00_Bob", None),
            ("015_Bob", None),
            ("15_", None),
            ("_15", None),
            ("Snuffy", None),
            ("Snuffy_15", None),
        ] {
            let path = format!("Players/{name}");
            let finding = finding("player_folder_number_invalid", folder(&path), &[]);
            let expected = new_name.and_then(|new_name| to(&path, new_name));
            assert_eq!(renamed(&finding), expected, "{name}");
        }
        let other = finding("player_number_duplicate", folder("Players/15_Snuffy"), &[]);
        assert_eq!(renamed(&other), None, "another code");
    }
}

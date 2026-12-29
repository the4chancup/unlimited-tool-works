//! Bringing edits made in PES into the exports: the save's values written into the players'
//! `settings.toml` and `ingame_face.toml`, whose comments and other keys stay.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use anyhow::Context;
use pes_savefile::settings_toml::{IngameFaceSettings, PlayerSettings, SettingsError};
use toml_edit::DocumentMut;

use super::{Edit, PlayerEdits, PlayerFiles};
use crate::paths::replace_file;

/// What came of bringing edits.
#[derive(Debug, Default)]
pub(crate) struct Brought {
    /// The grid rows of the exports that a file was written in.
    pub(crate) rows: BTreeSet<String>,
    /// A line for each file that was not written: a player it is for, and why.
    pub(crate) refused: Vec<String>,
}

/// The values to write into the files of one folder.
struct FolderValues<'a> {
    /// The first of its players with an edit to bring.
    player: &'a PlayerEdits,
    files: &'a PlayerFiles,
    /// Those values alone, both files' together.
    settings: PlayerSettings,
}

/// Writes the save's value of each of `edits` into its player's files, each folder's files once. A
/// file that cannot be written leaves the others to be written all the same.
pub(crate) fn bring<'a>(edits: impl Iterator<Item = (&'a PlayerEdits, &'a Edit)>) -> Brought {
    let mut brought = Brought::default();
    let mut folders: BTreeMap<&Path, FolderValues> = BTreeMap::new();
    for (player, edit) in edits {
        let (Some(files), Ok(value)) = (&player.files, &edit.value) else {
            continue;
        };
        let folder = folders
            .entry(&files.settings)
            .or_insert_with(|| FolderValues {
                player,
                files,
                settings: PlayerSettings::default(),
            });
        if let Err(error) = value.put(&mut folder.settings) {
            brought.refused.push(format!("{}: {error}", player.label));
        }
    }
    for folder in folders.into_values() {
        let FolderValues {
            player,
            files,
            mut settings,
        } = folder;
        let face = settings.ingame_face();
        settings.set_ingame_face(IngameFaceSettings::default());
        let mut write = |path: &Path, text: anyhow::Result<String>| {
            match text.and_then(|text| replace_file(path, text.as_bytes())) {
                Ok(()) => {
                    log::info!("changes made in PES written into {}", path.display());
                    brought.rows.insert(player.row.clone());
                }
                Err(error) => {
                    // A TOML error draws the line it is about under its first line.
                    let error = format!("{error:#}");
                    let reason = error.lines().next().unwrap_or_default();
                    brought.refused.push(format!("{}: {reason}", player.label));
                }
            }
        };
        if settings != PlayerSettings::default() {
            write(&files.settings, settings_text(&files.settings, settings));
        }
        if face != IngameFaceSettings::default() {
            write(
                &files.ingame_face,
                ingame_face_text(&files.ingame_face, &face),
            );
        }
    }
    brought
}

/// The text of the `settings.toml` at `path` with the values of `brought` set in it, or a new
/// file's when there is none. A star rating keeps the minus that the file has.
fn settings_text(path: &Path, mut brought: PlayerSettings) -> anyhow::Result<String> {
    let text = match document_at(path)? {
        Some(mut document) => {
            brought.star_rating_kept = PlayerSettings::keeps_star_rating(&document);
            brought
                .update_toml(&mut document)
                .with_context(|| not_changed(path))?;
            document.to_string()
        }
        None => brought.to_toml()?,
    };
    accepted(path, text, PlayerSettings::parse)
}

/// The text of the `ingame_face.toml` at `path` with the values of `brought` set in it. `Err` when
/// there is none: it is not created, since the file itself changes the head that a player wears.
fn ingame_face_text(path: &Path, brought: &IngameFaceSettings) -> anyhow::Result<String> {
    let mut document =
        document_at(path)?.with_context(|| format!("{} is no longer there", name(path)))?;
    brought
        .update_toml(&mut document)
        .with_context(|| not_changed(path))?;
    accepted(path, document.to_string(), IngameFaceSettings::parse)
}

/// The TOML file at `path` as it is now; `None` when there is none.
fn document_at(path: &Path) -> anyhow::Result<Option<DocumentMut>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).with_context(|| format!("cannot read {}", name(path))),
    };
    let document = text.parse().with_context(|| not_changed(path))?;
    Ok(Some(document))
}

/// `text`, the new text of the file at `path`, when `parse` takes it as the next compile will. The
/// member may have broken another of the file's lines since the search read it.
fn accepted<T>(
    path: &Path,
    text: String,
    parse: impl FnOnce(&str) -> Result<T, SettingsError>,
) -> anyhow::Result<String> {
    parse(&text).with_context(|| not_changed(path))?;
    Ok(text)
}

/// What is said before the error that a file has.
fn not_changed(path: &Path) -> String {
    format!("{} not changed because it has an error", name(path))
}

/// The name of the file at `path`.
fn name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

use std::collections::BTreeMap;

use studio_core::Severity;

use super::*;

use crate::roster::RosteredPlayer;

/// A roster of (slot → name) pairs; boots and gloves are 0.
fn roster(entries: &[(u8, &str)]) -> Roster {
    Roster(
        entries
            .iter()
            .map(|(slot, name)| {
                (
                    *slot,
                    RosteredPlayer {
                        id: 71400 + u32::from(*slot),
                        name: (*name).to_owned(),
                        boots_id: 0,
                        gloves_id: 0,
                    },
                )
            })
            .collect::<BTreeMap<u8, RosteredPlayer>>(),
    )
}

/// A roster of (slot → (name, boots_id, gloves_id)) triples.
fn wearing(entries: &[(u8, (&str, u32, u32))]) -> Roster {
    Roster(
        entries
            .iter()
            .map(|(slot, (name, boots, gloves))| {
                (
                    *slot,
                    RosteredPlayer {
                        id: 71400 + u32::from(*slot),
                        name: (*name).to_owned(),
                        boots_id: *boots,
                        gloves_id: *gloves,
                    },
                )
            })
            .collect::<BTreeMap<u8, RosteredPlayer>>(),
    )
}

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

/// The folders a real listing of `files` holds: every file's ancestors.
/// A test needing a folder no file sits below calls `player_folders`
/// itself.
fn ancestors_of(files: &[String]) -> Vec<String> {
    let mut folders = BTreeSet::new();
    for file in files {
        let mut ancestor = file.as_str();
        while let Some((parent, _)) = ancestor.rsplit_once('/') {
            folders.insert(parent.to_owned());
            ancestor = parent;
        }
    }
    folders.into_iter().collect()
}

/// `player_folders` with `bytes` as the byte-comparison's answers: each
/// input path to its bytes; a path not listed answers `false` (as a read
/// failure does).
fn plan_with_bytes(
    files: &[String],
    roster: Option<&Roster>,
    engine: Engine,
    bytes: &[(&str, &[u8])],
) -> PlayerFolders {
    let bytes_of = |path: &str| {
        bytes
            .iter()
            .find(|(listed, _)| *listed == path)
            .map(|(_, bytes)| *bytes)
    };
    player_folders(files, &ancestors_of(files), roster, engine, |a, b| {
        match (bytes_of(a), bytes_of(b)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    })
}

/// `player_folders` with no roster, Fox, and a byte check that answers
/// false to every pair (nothing is ever byte-equal).
fn plan_folders(files: &[String]) -> PlayerFolders {
    plan_with_bytes(files, None, Engine::Fox, &[])
}

/// The `code` finding on `folder`'s Folder scope in `plan` (panics
/// when absent).
fn finding_at<'a>(plan: &'a PlayerFolders, code: &str, folder: &str) -> &'a Message {
    plan.findings
        .iter()
        .find(|m| {
            m.code.code == code
                && matches!(
                    &m.scope,
                    Scope::Folder { path, .. } if path.as_str() == folder
                )
        })
        .unwrap_or_else(|| panic!("{code} on {folder}: {:?}", plan.findings))
}

mod items;
mod loose;
mod pairing;
mod paths;
mod shared;
mod slots;

//! What each cell of a checked export's row measures, on disk and in the game's video memory, and
//! what its window says of it.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use aesthetics_export::{
    FileDescriptor, KitTextureSource, ParsedAestheticsExport, ResolvedAestheticsExport,
};
use dds_convert::VramSize;
use export_grid::{Cell, CellSize, NamedSize, SizeDetail, SizeKind};
use vtree::ScopePath;

use super::{Layout, listed_files};
use crate::deep::named_on_folder;
use crate::plan::roles::linked_folder;

/// How many of its largest files, or of an export's largest players, a cell's window lists.
const LARGEST: usize = 5;

/// A cell's sizes, both summed over the same files, and what its window says of them.
pub(super) struct Measured {
    /// The files' sizes on disk summed, and their VRAM sizes: each file's size in the deep
    /// pass's map when it holds one, else its size on disk. The VRAM size is `None` when the
    /// deep pass did not run, so it was never measured.
    size: CellSize,
    detail: SizeDetail,
}

impl Measured {
    /// `files`, those of a cell of `kind`, measured under the deep pass's per-file VRAM map
    /// `vram` (`None` when the pass did not run). The largest of them are listed, each named
    /// as [`named_on_folder`] names it on `folder`, the cell's own, or by its whole path when
    /// the cell has none.
    fn of(
        kind: SizeKind,
        files: &[&FileDescriptor],
        folder: Option<&ScopePath>,
        vram: Option<&BTreeMap<ScopePath, VramSize>>,
    ) -> Measured {
        let mut measured = Measured::total(kind, files, vram);
        let mut largest = files.to_vec();
        largest.sort_by_key(|file| (Reverse(file.size), &file.path));
        measured.detail.largest = largest
            .into_iter()
            .take(LARGEST)
            .map(|file| NamedSize {
                name: folder.map_or_else(
                    || file.path.as_str().to_owned(),
                    |folder| named_on_folder(&file.path, folder),
                ),
                disk: file.size,
            })
            .collect();
        measured
    }

    /// `of`, with no file listed.
    fn total(
        kind: SizeKind,
        files: &[&FileDescriptor],
        vram: Option<&BTreeMap<ScopePath, VramSize>>,
    ) -> Measured {
        let in_vram = |map: &BTreeMap<ScopePath, VramSize>| {
            files
                .iter()
                .map(|file| map.get(&file.path).map_or(file.size, |size| size.bytes))
                .sum()
        };
        let assumed_dxt5 = files
            .iter()
            .filter_map(|file| vram?.get(&file.path))
            .filter(|size| size.assumed_dxt5.is_some())
            .count();
        Measured {
            size: CellSize {
                kind,
                disk: files.iter().map(|file| file.size).sum(),
                vram: vram.map(in_vram),
            },
            detail: SizeDetail {
                assumed_dxt5,
                ..SizeDetail::default()
            },
        }
    }
}

/// `cell` with its sizes and what its window says of them; as it is without a `measured`.
pub(super) fn with_size(cell: Cell, measured: Option<&Measured>) -> Cell {
    let Some(measured) = measured else {
        return cell;
    };
    Cell {
        size: Some(measured.size),
        size_detail: measured.detail.clone(),
        ..cell
    }
}

/// Each cell's sizes, read from the files' listed sizes at check time and the deep
/// pass's VRAM map: nothing is opened, a `.zip`'s or `.7z`'s entry table gives the
/// sizes too.
pub(super) struct Sizes {
    /// A player folder's own files, plus, for a validated export, those of each shared
    /// folder its links name, each folder once, by the player folder's path.
    pub(super) players: BTreeMap<ScopePath, Measured>,
    /// A kit folder's own files plus the `all/` textures it takes, by folder path.
    pub(super) kits: BTreeMap<ScopePath, Measured>,
    /// The portraits cell's files: the row's portraits, the ones its layout holds, each once;
    /// `None` on a row with no portraits cell.
    pub(super) portraits: Option<Measured>,
    /// The label's: every file the listing holds, and the largest of `players`.
    pub(super) label: Measured,
}

/// `parsed`'s export's cell sizes, `layout`'s cells the ones measured: a player folder's
/// own files in the draft plus, when `resolved` holds the validated export, the shared
/// folders his links name (a dropped export's links were never resolved, so its folders
/// measure their own files only); a kit folder's own files plus the `all/` textures its
/// `KitFolder::textures` takes as `Shared`; for the portraits cell, the portraits the layout
/// holds; for the label, every listed file. `vram`, the deep pass's per-file VRAM sizes
/// (`CheckedSource::vram`), is `None` when the pass did not run, and then every cell's VRAM
/// size is `None`.
pub(super) fn sizes(
    parsed: &ParsedAestheticsExport,
    resolved: Option<&ResolvedAestheticsExport>,
    layout: Option<&Layout>,
    vram: Option<&BTreeMap<ScopePath, VramSize>>,
) -> Sizes {
    let draft = &parsed.draft;
    // Every folder's own files, by path: a player or kit folder's base, and the shared
    // folders a validated export's links resolve to are read from it too.
    let folders: BTreeMap<&ScopePath, &[FileDescriptor]> = draft
        .players
        .iter()
        .chain(&draft.faces)
        .chain(&draft.boots)
        .chain(&draft.gloves)
        .chain(&draft.kits)
        .map(|folder| (&folder.path, folder.files.as_slice()))
        .collect();
    let export = resolved.map(|resolved| &resolved.export);
    let player = |folder: &ScopePath| {
        let mut files: Vec<&FileDescriptor> = folders.get(folder)?.iter().collect();
        let mut shared = Vec::new();
        let linked = export
            .and_then(|export| export.players.iter().find(|player| player.path == *folder))
            .into_iter()
            .flat_map(|player| &player.links)
            .filter_map(|link| linked_folder(export?, link));
        for linked in linked {
            let Some(own) = folders.get(&linked.path) else {
                continue;
            };
            files.extend(*own);
            shared.push(NamedSize {
                name: linked.path.as_str().to_owned(),
                disk: own.iter().map(|file| file.size).sum(),
            });
        }
        let mut measured = Measured::of(SizeKind::Player, &files, Some(folder), vram);
        measured.detail.shared = shared;
        Some((folder.clone(), measured))
    };
    let kit = |folder: &ScopePath| {
        let mut files: Vec<&FileDescriptor> = folders.get(folder)?.iter().collect();
        let taken = export
            .and_then(|export| export.kits.kits.values().find(|kit| kit.path == *folder))
            .into_iter()
            .flat_map(|kit| &kit.textures)
            .filter(|texture| texture.source == KitTextureSource::Shared)
            .map(|texture| &texture.file);
        files.extend(taken);
        let measured = Measured::of(SizeKind::Kit, &files, Some(folder), vram);
        Some((folder.clone(), measured))
    };
    let players: BTreeMap<ScopePath, Measured> = layout
        .into_iter()
        .flat_map(|layout| &layout.players)
        .filter_map(|(folder, _)| player(folder))
        .collect();
    let listed: Vec<&FileDescriptor> = listed_files(draft).collect();
    let mut label = Measured::total(SizeKind::Export, &listed, vram);
    label.detail.largest = largest_players(&players);
    Sizes {
        kits: layout
            .into_iter()
            .flat_map(|layout| &layout.kits)
            .filter_map(|(_, folder)| kit(folder))
            .collect(),
        portraits: layout.and_then(|layout| {
            layout.portraits?;
            // By path, since a folder on several slots gives each of them its one portrait.
            let files: BTreeMap<&ScopePath, &FileDescriptor> = layout
                .portrait_files
                .values()
                .map(|file| (&file.path, file))
                .collect();
            let files: Vec<&FileDescriptor> = files.into_values().collect();
            let folder = layout.portraits_folder.as_ref();
            Some(Measured::of(SizeKind::Portraits, &files, folder, vram))
        }),
        players,
        label,
    }
}

/// The largest of `players`' folders by the size on disk their cells show, each named by the
/// folder's own name, equal ones in the order of their paths.
fn largest_players(players: &BTreeMap<ScopePath, Measured>) -> Vec<NamedSize> {
    let mut largest: Vec<NamedSize> = players
        .iter()
        .map(|(folder, measured)| NamedSize {
            name: folder.name().to_owned(),
            disk: measured.size.disk,
        })
        .collect();
    largest.sort_by_key(|player| Reverse(player.disk));
    largest.truncate(LARGEST);
    largest
}

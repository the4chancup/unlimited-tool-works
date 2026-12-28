//! Link files resolved against shared folders and `Common/`, and the
//! cascade ("Validation semantics" → "Dropped link targets", "Drop order"):
//! after every folder's own findings, a dropped `Common` file (or one below
//! a dropped `Common/` subfolder) takes its linking shared folders down and a
//! dropped shared folder or `Common` file takes its linking players down,
//! then a shared folder no surviving player links is orphaned.

use std::collections::BTreeSet;

use pes_version::Engine;
use vtree::ScopePath;

use super::closest::closest;
use super::folders::{alpha_claim, below_common, counts_as_link, fold, shared_folders, stem};
use super::roster::{SlotMap, roster_drops_export};
use crate::FileKind;
use crate::conventions::{
    KitToken, ModelFormat, SharedKind, classify, common_link_target, kit_path_token,
    kit_set_member, kit_token, names_kit_fallback, shared_link_name,
};
use crate::listing::ValidationContext;
use crate::parse::{AestheticsExportDraft, FileDescriptor, FolderDraft};
use crate::validate::{
    Disposition, IssueScope, ValidationIssue, common_file_dropped, dropped_scopes, is_below,
    issue_in,
};

/// The kind of link a file is, and what it names.
pub(crate) enum ResolvedLinkKind {
    /// A shared-folder link (`Crocs.boots`).
    Shared(SharedKind),
    /// A `.common` link; the path below `Common/` it looked for (`common_link_target`).
    Common(String),
}

/// One link file's resolution: its name, kind, and the target when it exists.
pub(crate) struct ResolvedLink {
    /// The link file's canonical path.
    pub link_file: ScopePath,
    /// The link file's name (`Crocs.boots.txt`).
    pub link_name: String,
    /// What the link names.
    pub kind: ResolvedLinkKind,
    /// The target's canonical path, when it exists.
    pub target: Option<ScopePath>,
}

impl ResolvedLink {
    /// Whether this is a `.common` link nothing satisfies: its target is not in `Common/`, and
    /// it is not a texture link naming one of `context`'s installed Common textures. That is
    /// `common_link_missing`'s condition, and what takes the link off a kept player's files.
    pub(crate) fn common_target_missing(&self, context: &ValidationContext) -> bool {
        match &self.kind {
            ResolvedLinkKind::Shared(_) => false,
            ResolvedLinkKind::Common(name) => {
                self.target.is_none() && !is_installed_texture(name, context)
            }
        }
    }
}

/// Whether `name`, a `.common` link's target name, is a texture an installed CPK holds in the
/// team's Common output, where one with an alpha list has its base's name (`alpha_claim`). A
/// model or material file never is: a Fox merge needs the source model, which no CPK holds.
fn is_installed_texture(name: &str, context: &ValidationContext) -> bool {
    classify(name) == FileKind::Texture
        && context
            .installed_common_textures
            .contains(&fold(stem(&alpha_claim(name))))
}

/// Every player folder's link files resolved to their targets: its `SharedLink` and
/// `CommonLink` files wherever they count as links (`counts_as_link`): at any depth, a link
/// below a subfolder acting as one in the root. A `.common`
/// link's target is the `Common/` file at the link's own path below the folder
/// (`common_link_target`), at any depth of `Common/`.
pub(crate) fn player_links(
    folder: &FolderDraft,
    draft: &AestheticsExportDraft,
) -> Vec<ResolvedLink> {
    let mut links = Vec::new();
    for file in &folder.files {
        if !counts_as_link(file) {
            continue;
        }
        match file.kind {
            FileKind::SharedLink(kind) => {
                let (_, name) = shared_link_name(file.path.name())
                    .expect("a SharedLink kind implies a non-empty link stem");
                let target = shared_folders(draft, kind)
                    .iter()
                    .find(|target| fold(target.path.name()) == fold(&name))
                    .map(|target| target.path.clone());
                links.push(ResolvedLink {
                    link_file: file.path.clone(),
                    link_name: file.path.name().to_owned(),
                    kind: ResolvedLinkKind::Shared(kind),
                    target,
                });
            }
            FileKind::CommonLink => {
                let below = common_link_target(&file.path, &folder.path)
                    .expect("a CommonLink file of the folder names a path below `Common/`");
                let target = common_link_files(&draft.common, &below)
                    .first()
                    .map(|target| target.path.clone());
                links.push(ResolvedLink {
                    link_file: file.path.clone(),
                    link_name: file.path.name().to_owned(),
                    kind: ResolvedLinkKind::Common(below),
                    target,
                });
            }
            _ => {}
        }
    }
    links
}

/// The `Common/` files a `.common` link's target `below` (a path below `Common/`, as
/// `common_link_target` gives it) reaches: the `Common/` file at that path, then every member
/// of the kit set that `below` names (`common_set`, `kit_set_member`), the lowest
/// `kit1`…`kit9` variant first and the `kitF` member last. Nothing when `below` names a set's
/// `kitF` fallback, which is never a file under its own name.
///
/// The members are the files of `below`'s own kind, an FMDL and a `.model` counting as one kind.
///
/// The first file is the one that the set's `kitN` reference stands for. Where one model serves
/// every kit it is the `kitF` member instead, when there is one, which the caller picks.
pub fn common_link_files<'a>(common: &'a [FileDescriptor], below: &str) -> Vec<&'a FileDescriptor> {
    let key = fold(below);
    let literal = common.iter().find(|file| fold(&below_common(file)) == key);
    match common_set(below) {
        Some((KitToken::Fallback, _)) => return Vec::new(),
        Some((KitToken::Reference, _)) => {}
        Some((KitToken::Variant(_), _)) | None => return literal.into_iter().collect(),
    }
    let kind = classify(below.rsplit_once('/').map_or(below, |(_, name)| name));
    let mut members: Vec<(Option<u8>, &FileDescriptor)> = common
        .iter()
        .filter(|file| file.kind == kind || (is_native_model(kind) && is_native_model(file.kind)))
        .filter_map(|file| {
            let kit = match kit_set_member(below, &below_common(file))? {
                KitToken::Variant(kit) => Some(kit),
                KitToken::Fallback | KitToken::Reference => None,
            };
            Some((kit, file))
        })
        .collect();
    // The representative's order: the lowest variant first, the `kitF` member last.
    members.sort_by_key(|(kit, _)| (kit.is_none(), *kit));
    literal
        .into_iter()
        .chain(members.into_iter().map(|(_, file)| file))
        .collect()
}

/// The kit token of `path`, a path below `Common/`, and the `kitN` path of its set, when a file
/// of its kind can be one of a set there. A texture's token is its file name's or a whole
/// folder's (`kit_path_token`), an FMDL's, a `.model`'s and a `.mtl`'s its file name's alone: a
/// set of those is the files of one directory. `None` for any other kind.
fn common_set(path: &str) -> Option<(KitToken, String)> {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    let kind = classify(name);
    if kind == FileKind::Texture
        || ((is_native_model(kind) || kind == FileKind::Mtl) && kit_token(stem(name)).is_some())
    {
        return kit_path_token(path);
    }
    None
}

/// Whether `kind` is a model in a format that a game reads, an FMDL or a `.model`.
fn is_native_model(kind: FileKind) -> bool {
    matches!(
        kind,
        FileKind::Model(ModelFormat::Fmdl | ModelFormat::PesModel)
    )
}

/// The `.common` links of a shared folder, resolved as `player_links` resolves a player
/// folder's, since a shared folder's tree is laid out as a player folder's. They are the
/// only links it holds: a `.face`, `.boots` or `.gloves` file there is
/// `file_type_disallowed`, never a link. None on PES 15-17, where they stay unread
/// (`file_not_used`, the consumer's).
pub(crate) fn shared_links(
    folder: &FolderDraft,
    draft: &AestheticsExportDraft,
    engine: Engine,
) -> Vec<ResolvedLink> {
    match engine {
        Engine::PreFox => Vec::new(),
        Engine::Fox => player_links(folder, draft)
            .into_iter()
            .filter(|link| matches!(link.kind, ResolvedLinkKind::Common(_)))
            .collect(),
    }
}

/// `links` less the links a finding dropped (`dropped_files`, as `dropped_scopes` reads
/// them): a dropped link is no link, so it names no target for the cascade, the orphan
/// pass or the kept player's `links` ("Dropped link targets").
pub(crate) fn without_dropped(
    links: Vec<ResolvedLink>,
    dropped_files: &BTreeSet<String>,
) -> Vec<ResolvedLink> {
    links
        .into_iter()
        .filter(|link| !dropped_files.contains(&link.link_file.fold_key()))
        .collect()
}

/// `common_link_missing` on the folder at `scope` for each of `resolved`'s `.common`
/// links nothing satisfies (`common_target_missing`): a player folder's and a shared
/// folder's `.common` links are checked alike.
pub(crate) fn common_link_missing(
    scope: &IssueScope,
    resolved: &[ResolvedLink],
    common: &[FileDescriptor],
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    for link in resolved {
        if let ResolvedLinkKind::Common(name) = &link.kind
            && link.common_target_missing(context)
        {
            let mut issue_context = vec![
                ("link", link.link_name.clone()),
                ("path", format!("Common/{name}")),
            ];
            if let Some(closest) = common_closest(name, common) {
                issue_context.push(("closest", closest));
            }
            issues.push(issue_in(
                context,
                "common_link_missing",
                scope.clone(),
                issue_context,
                Disposition::DropFolder,
            ));
        }
    }
}

/// The `Common/` file nearest to the missing `below` (a path below `Common/`), among those of
/// its extension: the one that differs from it by an alpha list alone (`alpha_claim`), given,
/// changed or taken away, else the one nearest by its letters. A file of a kit set (`common_set`)
/// gives its set's name (`pants_kitN.dds`) before its own, and a `kitF` one its set's alone, since
/// no link names it (`common_link_files`).
fn common_closest(below: &str, common: &[FileDescriptor]) -> Option<String> {
    let (_, extension) = below.rsplit_once('.')?;
    let names: Vec<String> = common
        .iter()
        .flat_map(|file| {
            let path = below_common(file);
            match common_set(&path) {
                Some((KitToken::Fallback, set)) => vec![set],
                Some((_, set)) => vec![set, path],
                None => vec![path],
            }
        })
        .filter(|path| {
            path.rsplit_once('.')
                .is_some_and(|(_, own)| own.eq_ignore_ascii_case(extension))
        })
        .collect();
    let without_list = fold(&alpha_claim(below));
    let renamed = names
        .iter()
        .find(|name| fold(&alpha_claim(name)) == without_list);
    let found = renamed.cloned().or_else(|| closest(below, &names))?;
    Some(format!("Common/{found}"))
}

/// Whether `file` is one of `resolved`'s `.common` links whose target is absent
/// (`common_target_missing`): it comes off a kept folder's files, as a kept player's
/// does.
pub(crate) fn common_target_absent(
    file: &FileDescriptor,
    resolved: &[ResolvedLink],
    context: &ValidationContext,
) -> bool {
    resolved
        .iter()
        .any(|link| link.common_target_missing(context) && link.link_file == file.path)
}

/// Whether a `.common` link's target counts as dropped: every `Common/` file it
/// reaches is ("Dropped link targets": a link naming a kit set falls only with
/// the last of them, the file of its own name included, since the set's
/// completion fills the gap that a dropped one leaves).
/// A link `common_link_files` finds nothing for is no link to a dropped file. A file
/// counts as dropped by `common_file_dropped`: itself, or a `Common/` subfolder above it.
fn common_link_dropped(
    common: &[FileDescriptor],
    link: &ResolvedLink,
    dropped_folders: &BTreeSet<String>,
    dropped_files: &BTreeSet<String>,
) -> bool {
    let ResolvedLinkKind::Common(below) = &link.kind else {
        return false;
    };
    let files = common_link_files(common, below);
    !files.is_empty()
        && files
            .iter()
            .all(|file| common_file_dropped(&file.path, dropped_folders, dropped_files))
}

/// The first dropping issue code for a path, in issue order: one on the path itself, or a
/// `DropFolder` one on a folder above it (a `Common/` subfolder holding a linked file).
fn first_drop(issues: &[ValidationIssue], key: &str) -> &'static str {
    issues
        .iter()
        .find(|issue| {
            matches!(
                issue.disposition,
                Disposition::DropFile | Disposition::DropFolder
            ) && match &issue.scope {
                IssueScope::Folder(path) => {
                    let folder = path.fold_key();
                    folder == *key
                        || (issue.disposition == Disposition::DropFolder && is_below(key, &folder))
                }
                IssueScope::File(path) => path.fold_key() == *key,
                IssueScope::Export | IssueScope::RosterEntry { .. } => false,
            }
        })
        .map(|issue| issue.code)
        .expect("a dropped target has a dropping issue")
}

/// The cascade: `link_target_dropped` for each surviving shared folder or player's link
/// to a dropped target (a `.common` link's: every `Common/` file it reaches, as
/// `common_link_dropped` says) — the shared folders' `.common` links first, so
/// the players linking a folder one drops follow in the same pass — then
/// `shared_folder_orphaned` for shared folders no surviving player links, unless the
/// roster drops the export.
pub(crate) fn cascade(
    draft: &AestheticsExportDraft,
    slot_map: &SlotMap,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let (dropped_folders, dropped_files) = dropped_scopes(issues);
    let mapped = slot_map.mapped();

    // A shared folder's `.common` link to a dropped `Common/` file takes the folder
    // down.
    for kind in [SharedKind::Face, SharedKind::Boots, SharedKind::Gloves] {
        for folder in shared_folders(draft, kind) {
            if dropped_folders.contains(&folder.path.fold_key()) {
                continue;
            }
            let links = shared_links(folder, draft, context.version.engine());
            for link in without_dropped(links, &dropped_files) {
                let Some(target) = &link.target else {
                    continue;
                };
                let key = target.fold_key();
                if common_link_dropped(&draft.common, &link, &dropped_folders, &dropped_files) {
                    issues.push(issue_in(
                        context,
                        "link_target_dropped",
                        IssueScope::Folder(folder.path.clone()),
                        vec![
                            ("link", link.link_name.clone()),
                            ("target", target.as_str().to_owned()),
                            ("finding", first_drop(issues, &key).to_owned()),
                        ],
                        Disposition::DropFolder,
                    ));
                }
            }
        }
    }

    // link_target_dropped: every player not yet dropped whose link names a
    // dropped target, a shared folder one above dropped included. Never
    // pass-through-eligible itself. A link a finding
    // drops itself (a content finding's, with its target) is no link.
    let (dropped_folders, dropped_files) = dropped_scopes(issues);
    let player_dropped =
        |index: usize| dropped_folders.contains(&draft.players[index].path.fold_key());
    for (index, folder) in draft.players.iter().enumerate() {
        if !mapped.contains(&index) || player_dropped(index) {
            continue;
        }
        for link in without_dropped(player_links(folder, draft), &dropped_files) {
            let Some(target) = &link.target else { continue };
            let key = target.fold_key();
            let dropped = match link.kind {
                ResolvedLinkKind::Shared(_) => dropped_folders.contains(&key),
                ResolvedLinkKind::Common(_) => {
                    common_link_dropped(&draft.common, &link, &dropped_folders, &dropped_files)
                }
            };
            if dropped {
                issues.push(issue_in(
                    context,
                    "link_target_dropped",
                    IssueScope::Folder(folder.path.clone()),
                    vec![
                        ("link", link.link_name.clone()),
                        ("target", target.as_str().to_owned()),
                        ("finding", first_drop(issues, &key).to_owned()),
                    ],
                    Disposition::DropFolder,
                ));
            }
        }
    }

    // A roster that drops the export leaves it unknown who links a shared folder.
    if issues.iter().any(roster_drops_export) {
        return;
    }

    // Refresh the drops after the cascade: a shared folder no surviving
    // player links is orphaned (a dropped one gets no finding).
    let (dropped_folders, dropped_files) = dropped_scopes(issues);
    let player_dropped =
        |index: usize| dropped_folders.contains(&draft.players[index].path.fold_key());
    let mut linked: BTreeSet<String> = BTreeSet::new();
    for index in &mapped {
        if player_dropped(*index) {
            continue;
        }
        for link in without_dropped(player_links(&draft.players[*index], draft), &dropped_files) {
            if let Some(target) = link.target {
                linked.insert(target.fold_key());
            }
        }
    }
    for kind in [SharedKind::Face, SharedKind::Boots, SharedKind::Gloves] {
        for folder in shared_folders(draft, kind) {
            if !dropped_folders.contains(&folder.path.fold_key())
                && !linked.contains(&folder.path.fold_key())
            {
                issues.push(issue_in(
                    context,
                    "shared_folder_orphaned",
                    IssueScope::Folder(folder.path.clone()),
                    vec![],
                    Disposition::DropFolder,
                ));
            }
        }
    }
}

//! `FolderDraft` → `PlayerFolder` / `SharedModelFolder`, the pass-through
//! file lists, and each folder kind's own checks (the file-type allowlist,
//! links, markers and naming rules of "Validation semantics").

use std::collections::{BTreeMap, BTreeSet};

use vtree::ScopePath;

use crate::FileKind;
use crate::conventions::{
    Marker, MetadataFile, SharedKind, classify, common_link_name, copy_link_id, disallowed_case,
    folder_player_name, is_boots, is_explicit_face, is_gloves, is_player_singleton, is_txt_note,
    mips_alpha, model_suffix, shared_link_name,
};
use crate::listing::ValidationContext;
use crate::parse::{AestheticsExportDraft, ExportKind, FileDescriptor, FolderDraft};
use crate::validate::{Disposition, IssueScope, ValidationIssue};
use crate::validate::{issue_in, strict_disposition};

use super::closest::{closest, marker_closest};
use super::links;

/// A player folder: the sanitized main reference point for one player.
/// Numbering is a roster property, not folder content; the roster maps the
/// slots. Typed fields hold the savefile-stage inputs and folder-level
/// references; `files` holds the model-pipeline content (models, textures,
/// material files, skeletons), however it reaches the output — files inside a
/// subfolder, of any name and at any depth, are ordinary `files` entries, the
/// path keeping the subfolder (`spec/aesthetics_export/player_folders.md`
/// "Subfolders").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerFolder {
    /// The folder's path (`Players/03 - A`): the scope its issues name.
    pub path: vtree::ScopePath,
    /// The name `folder_player_name` reads from the folder name (`15 - Snuffy`
    /// and `15 Snuffy` give `Snuffy`); with a roster file the whole folder name.
    pub player_name: String,
    /// Names, sizes, kinds — contents load later, per task.
    pub files: Vec<FileDescriptor>,
    /// Shared-folder link files (`Crocs.boots` → shared `Boots/Crocs/`), at
    /// any depth of the folder, each linked folder once however many links
    /// name it (`jessie/Crocs.boots` beside a root `Crocs.boots`); `.common`
    /// links are `files` entries of link kind, resolved against `Common/` by
    /// the pipeline.
    pub links: Vec<SharedLink>,
    /// The folder's `ingame_face.toml`, whose presence marks the in-game
    /// face: the game draws it for this player, no face folder is emitted
    /// and the file's keys set the face.
    pub ingame_face: Option<FileDescriptor>,
    /// The player id the folder's `<id>.copy` link names: the game draws that player's face
    /// for this one, and no face folder is emitted. `None` when the folder has no link.
    pub base_copy: Option<u32>,
    /// The normalized `fpc_on`/`fpc_off` directive; `None` when absent or when
    /// both markers are present.
    pub fpc: Option<FpcDirective>,
    /// A `portrait.*` texture directly in the folder; a surviving folder has
    /// at most one (two `portrait.*` stems is a `texture_stem_conflict`).
    pub portrait: Option<FileDescriptor>,
    /// `settings.toml`.
    pub settings: Option<FileDescriptor>,
}

impl PlayerFolder {
    /// Whether the player gets no face folder, because the game would draw it in place of the
    /// face he asks for (`ingame_face`) or never draw it (`base_copy`). His other models then
    /// go into his boots and gloves.
    pub fn has_no_face_folder(&self) -> bool {
        self.ingame_face.is_some() || self.base_copy.is_some()
    }
}

/// A shared-folder link's target: `Crocs.boots` names `Boots/Crocs/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedLink {
    /// Which shared folder kind the link targets.
    pub kind: SharedKind,
    /// The shared folder's name (`Crocs`).
    pub name: String,
}

/// The normalized `fpc_on`/`fpc_off` marker directive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FpcDirective {
    /// `fpc_on`, or a bare `fpc`: apply the FPC preset.
    On,
    /// `fpc_off`: un-apply the FPC preset.
    Off,
}

/// A shared model folder (`Faces/`/`Boots/`/`Gloves/` child), referenced by
/// name from player folders; IDs are assigned by run planning, not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedModelFolder {
    /// The folder's path (`Boots/Crocs`): the scope its issues name.
    pub path: vtree::ScopePath,
    /// The folder's name (its path's last segment) — the link lookup key.
    pub folder_name: String,
    /// Every file below it.
    pub files: Vec<FileDescriptor>,
}

/// `FolderDraft` → `PlayerFolder`, no checks: `check_player` reports the folder's
/// findings and `validate_with` applies the drops. The folder's player name is its whole
/// name under a roster file. Without one it is the label after the number when present,
/// else the whole name. `kind` is the export's.
pub(crate) fn player_folder(
    draft: &FolderDraft,
    kind: ExportKind,
    roster_file: bool,
) -> PlayerFolder {
    let name = draft.path.name();
    let player_name = if roster_file {
        name.to_owned()
    } else {
        folder_player_name(name).to_owned()
    };
    let depth = draft.path.segments().count() + 1;
    let mut files = Vec::new();
    let mut ingame_face = None;
    let mut base_copy = None;
    let mut fpc_on = false;
    let mut fpc_off = false;
    let mut portrait = None;
    let mut settings = None;
    for file in &draft.files {
        // Only a file directly in the folder can be a marker, settings or
        // portrait; everything else below a subfolder is pipeline content (the
        // allowlist names such a file out of place). A shared link counts at
        // any depth, as one in the root.
        if file.path.segments().count() != depth && !matches!(file.kind, FileKind::SharedLink(_)) {
            files.push(file.clone());
            continue;
        }
        let name = file.path.name();
        match file.kind {
            // A link file is no `files` entry; `links::player_links` resolves
            // the folder's links and `validate_with` rebuilds `links` from them.
            FileKind::SharedLink(_) => {}
            FileKind::CopyLink if counts_as_copy_link(file, &draft.path, kind) => {
                base_copy = copy_link_id(name);
            }
            FileKind::Marker(Marker::OldIngameFace) => {}
            FileKind::Marker(Marker::FpcOn) => fpc_on = true,
            FileKind::Marker(Marker::FpcOff) => fpc_off = true,
            FileKind::Metadata(MetadataFile::SettingsToml) => settings = Some(file.clone()),
            FileKind::Metadata(MetadataFile::IngameFaceToml) => {
                ingame_face = Some(file.clone());
            }
            FileKind::Texture if is_portrait_name(name) => {
                portrait = Some(file.clone());
            }
            FileKind::Model(_)
            | FileKind::Texture
            | FileKind::Skl
            | FileKind::Fclo
            | FileKind::Xml
            | FileKind::Mtl
            | FileKind::MaterialsToml
            | FileKind::Bin
            | FileKind::CommonLink
            | FileKind::CopyLink
            | FileKind::Marker(Marker::PreFox | Marker::Fox | Marker::Icon | Marker::WriteNames)
            | FileKind::Metadata(
                MetadataFile::PlayersTxt
                | MetadataFile::RefsTxt
                | MetadataFile::RefLists
                | MetadataFile::NotesTxt
                | MetadataFile::ColorsTxt
                | MetadataFile::ConfigToml
                | MetadataFile::Readme,
            )
            | FileKind::Other => files.push(file.clone()),
        }
    }
    // Both fpc markers present is a conflict, not a directive; `check_player`
    // reports it as `fpc_conflict`.
    let fpc = match (fpc_on, fpc_off) {
        (true, false) => Some(FpcDirective::On),
        (false, true) => Some(FpcDirective::Off),
        _ => None,
    };
    PlayerFolder {
        path: draft.path.clone(),
        player_name,
        files,
        links: Vec::new(),
        ingame_face,
        base_copy,
        fpc,
        portrait,
        settings,
    }
}

/// Whether a file named `name` is a player's portrait, when it is a texture directly in his
/// folder: its stem is `portrait`, ASCII-case-insensitively, whatever its extension.
pub(crate) fn is_portrait_name(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, _)| stem.eq_ignore_ascii_case("portrait"))
}

/// Whether the player folder holds a file `portrait_missing` counts as the
/// player's portrait: a file directly in it whose stem is `portrait`,
/// whatever its kind (`portrait.psd` counts; the finding that refuses it
/// names it). The compile still packs a `portrait.*` texture alone, which
/// `player_folder` keeps as `PlayerFolder::portrait`.
pub(crate) fn has_portrait(folder: &FolderDraft) -> bool {
    let depth = folder.path.segments().count() + 1;
    folder.files.iter().any(|file| {
        file.path.segments().count() == depth
            && stem(file.path.name()).eq_ignore_ascii_case("portrait")
    })
}

/// The `Kits/` folder, sanitized: one `KitFolder` per surviving kit, plus
/// `all/`'s surviving textures as found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitsFolder {
    /// One per kit folder; `all/` is not a kit. A `Full` team export with no surviving player
    /// kit gets an empty `Kits/p1`, one with no surviving `g1` an empty `Kits/g1` (every team
    /// needs one of each: `spec/team_compiler/pipeline.md` "Bins accumulation").
    pub kits: BTreeMap<kit_config::KitSlot, KitFolder>,
    /// `all/` textures as found (each also appears, as `Shared`, in every kit
    /// lacking that stem).
    pub shared: Vec<FileDescriptor>,
}

/// The menu icon of a kit whose `icon_<N>` marker is absent or refused:
/// what a consumer's kit menu shows for [`KitFolder::icon`]'s `None`.
pub const DEFAULT_KIT_ICON: u8 = 3;

/// One kit folder's sanitized contents: the slot's own look plus what it
/// inherits from `all/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitFolder {
    /// `Kits/p1` or `Kits/p1 - Lakers`, as the export spells it: the scope a consumer's kit
    /// findings name.
    pub path: ScopePath,
    /// The free part after the hyphen or space; GUI/editor display only.
    pub label: Option<String>,
    /// `config.toml` (absent → generated at compile time).
    pub config: Option<FileDescriptor>,
    /// `colors.txt`, the kit's two menu colors (read by `read_colors_txt`).
    pub colors: Option<FileDescriptor>,
    /// The `icon_<N>` marker's number, 0–23; `None` when absent or
    /// `kit_icon_invalid` ([`DEFAULT_KIT_ICON`] applies).
    pub icon: Option<u8>,
    /// `fox` / `pre-fox` marker file; `None` = drawn for the target engine.
    pub layout: Option<KitLayout>,
    /// The *effective* set: own files, plus `all/` files for stems the kit
    /// lacks.
    pub textures: Vec<KitTexture>,
}

/// Which engine's kit UV layout `kit` and its mask/srm are drawn for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KitLayout {
    /// `pre-fox`.
    PreFox,
    /// `fox`.
    Fox,
}

/// One texture in a kit's effective set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitTexture {
    /// `kit`, `kit_back`, … (lowercased).
    pub stem: String,
    /// The texture's descriptor.
    pub file: FileDescriptor,
    /// `Own` | `Shared` — provenance for the editor and
    /// `kit_textures_inherited`.
    pub source: KitTextureSource,
}

/// Where a `KitTexture` comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KitTextureSource {
    /// The kit folder itself.
    Own,
    /// Inherited from `all/` (the stem was missing).
    Shared,
}

/// `FolderDraft` → `SharedModelFolder`, no checks: `validate_with` removes
/// the files a content finding drops and, on Fox, a `.common` link whose
/// target is absent.
pub(crate) fn shared_model_folder(draft: &FolderDraft) -> SharedModelFolder {
    SharedModelFolder {
        path: draft.path.clone(),
        folder_name: draft.path.name().to_owned(),
        files: draft.files.clone(),
    }
}

/// A file's position relative to the player folder holding it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Position {
    /// Directly in the folder, where the markers and settings are read.
    Direct,
    /// Anywhere below one of its subfolders, at any depth: a player folder of
    /// its own, holding model content and links.
    Below,
}

/// Whether `path` is a file directly in `folder`.
pub(crate) fn directly_in(path: &ScopePath, folder: &ScopePath) -> bool {
    path.parent()
        .is_some_and(|parent| parent.fold_key() == folder.fold_key())
}

/// `path`'s position under `folder`, one of whose own files it is.
pub(crate) fn position(path: &ScopePath, folder: &ScopePath) -> Position {
    if directly_in(path, folder) {
        Position::Direct
    } else {
        Position::Below
    }
}

/// One `texture_stem_conflict` per file of a key two or more files share,
/// the caller's key becoming the issue's `stem` context: `File`-scoped
/// `DropFile` (`Portraits/` groups by the slot's `NN`, `Common/` by folded
/// stem; both drop files, not folders).
pub(crate) fn texture_conflicts<'a>(
    context: &ValidationContext,
    files: impl Iterator<Item = (String, &'a FileDescriptor)>,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut groups: BTreeMap<String, Vec<&FileDescriptor>> = BTreeMap::new();
    for (key, file) in files {
        groups.entry(key).or_default().push(file);
    }
    for (key, files) in groups {
        if files.len() > 1 {
            let names = files
                .iter()
                .map(|file| file.path.name().to_owned())
                .collect::<Vec<_>>()
                .join(",");
            for file in files {
                issues.push(issue_in(
                    context,
                    "texture_stem_conflict",
                    IssueScope::File(file.path.clone()),
                    vec![("stem", key.clone()), ("files", names.clone())],
                    Disposition::DropFile,
                ));
            }
        }
    }
}

/// One `texture_stem_conflict` per folded stem two or more files share:
/// `Folder`-scoped `DropFolder`, context `("stem", fold key)` and `("files",
/// display names joined by `","`).
pub(crate) fn stem_conflicts(
    context: &ValidationContext,
    scope: IssueScope,
    stems: impl Iterator<Item = (String, String)>,
    issues: &mut Vec<ValidationIssue>,
) {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (key, display) in stems {
        groups.entry(key).or_default().push(display);
    }
    for (stem, files) in groups {
        if files.len() > 1 {
            issues.push(issue_in(
                context,
                "texture_stem_conflict",
                scope.clone(),
                vec![("stem", stem), ("files", files.join(","))],
                Disposition::DropFolder,
            ));
        }
    }
}

/// `path` below `folder` as a relative path string (`extra/x.dds`).
pub(crate) fn relative(path: &ScopePath, folder: &ScopePath) -> String {
    path.segments()
        .skip(folder.segments().count())
        .collect::<Vec<_>>()
        .join("/")
}

/// A `Common/` file's path below `Common/` (`jessie/body.fmdl`): the path a
/// `.common` link's target names.
pub(crate) fn below_common(file: &FileDescriptor) -> String {
    file.path.segments().skip(1).collect::<Vec<_>>().join("/")
}

/// "Model content" (the allowlist table): models, textures, `.skl`, `.fclo`,
/// `.xml`, `.mtl`, material tomls and `.bin`, and a `.txt` note
/// (`is_txt_note`), which no package reads.
fn is_model_content(file: &FileDescriptor) -> bool {
    matches!(
        file.kind,
        FileKind::Model(_)
            | FileKind::Texture
            | FileKind::Skl
            | FileKind::Fclo
            | FileKind::Xml
            | FileKind::Mtl
            | FileKind::MaterialsToml
            | FileKind::Bin
    ) || is_txt_note(file.path.name())
}

/// What a file below a subfolder of the player folder may be: model content, but a
/// per-player singleton (`is_player_singleton`), which counts directly in the player folder
/// alone, and a link where one counts (`counts_as_link`).
fn player_below_allowed(file: &FileDescriptor) -> bool {
    (is_model_content(file) && !is_player_singleton(file.path.name())) || counts_as_link(file)
}

/// Whether `file`, a file of a player folder, is a link where it sits: a shared
/// link at any depth, read as one in the root, and a `.common` link at any depth,
/// standing for the `Common/` file at its own path below the folder
/// (`spec/model_format.md` "Link files"). A `.copy` link names a player and no file, so it
/// is none here (`counts_as_copy_link`).
pub(crate) fn counts_as_link(file: &FileDescriptor) -> bool {
    match file.kind {
        FileKind::SharedLink(_) | FileKind::CommonLink => true,
        FileKind::Model(_)
        | FileKind::Texture
        | FileKind::Skl
        | FileKind::Fclo
        | FileKind::Xml
        | FileKind::Mtl
        | FileKind::MaterialsToml
        | FileKind::Bin
        | FileKind::CopyLink
        | FileKind::Marker(_)
        | FileKind::Metadata(_)
        | FileKind::Other => false,
    }
}

/// Whether `file` of the player folder at `folder`, in an export of `kind`, is a `.copy` link
/// where one counts: directly in the folder, of a team's player. A referee has no record in
/// the save to write the copy to.
fn counts_as_copy_link(file: &FileDescriptor, folder: &ScopePath, kind: ExportKind) -> bool {
    file.kind == FileKind::CopyLink
        && position(&file.path, folder) == Position::Direct
        && match kind {
            ExportKind::Team => true,
            ExportKind::Referees => false,
        }
}

/// What a file directly in a player folder may be (allowlist row 1), but for a `.copy` link,
/// which only a team's folder may hold (`counts_as_copy_link`).
fn player_direct_allowed(file: &FileDescriptor) -> bool {
    is_model_content(file)
        || matches!(
            file.kind,
            FileKind::SharedLink(_)
                | FileKind::CommonLink
                | FileKind::Marker(Marker::OldIngameFace | Marker::FpcOn | Marker::FpcOff)
                | FileKind::Metadata(MetadataFile::SettingsToml | MetadataFile::IngameFaceToml)
        )
}

/// A stem's tail: the name before its last `.` (`hair.dds` → `hair`).
pub(crate) fn stem(name: &str) -> &str {
    name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name)
}

/// The category subfolders of the prototype referee layout, one per category
/// inside each referee's folder, matched in any case.
const PROTO_SUBFOLDERS: [&str; 4] = ["face", "boots", "gloves", "common"];

/// In a referee export, the first direct subfolder of `folder`, in its files'
/// order, named as one of `PROTO_SUBFOLDERS`, spelled as the export spells it:
/// the prototype referee layout, which types a subfolder's files by the subfolder's
/// name where a Studio subfolder's files are typed by their own names. `None`
/// in a team export, where the names
/// are plain subfolders.
fn proto_layout_subfolder<'a>(
    draft: &AestheticsExportDraft,
    folder: &'a FolderDraft,
) -> Option<&'a str> {
    match draft.kind() {
        ExportKind::Referees => {}
        ExportKind::Team => return None,
    }
    let depth = folder.path.segments().count();
    folder
        .files
        .iter()
        .filter_map(|file| {
            let mut below = file.path.segments().skip(depth);
            let first = below.next()?;
            // A file directly in the folder has no subfolder.
            below.next()?;
            Some(first)
        })
        .find(|name| {
            PROTO_SUBFOLDERS
                .iter()
                .any(|proto| name.eq_ignore_ascii_case(proto))
        })
}

/// A player folder's own findings, in the order the semantics list them: the
/// prototype referee layout (alone when found), allowlist, duplicate links, missing
/// targets, markers, `.copy` links, stems, then the edit-hair files. `own_ids` are the ids of
/// the players the folder is for, empty when the team is not known.
pub(crate) fn check_player(
    draft: &AestheticsExportDraft,
    folder: &FolderDraft,
    own_ids: &[u32],
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let scope = IssueScope::Folder(folder.path.clone());

    // 0. A referee folder in the prototype layout is that layout's one finding,
    // as `export_layout_old` is the old export layout's: every other finding
    // would describe the old layout again.
    if let Some(subfolder) = proto_layout_subfolder(draft, folder) {
        issues.push(issue_in(
            context,
            "player_layout_proto",
            scope,
            vec![("folder", subfolder.to_owned())],
            Disposition::DropFolder,
        ));
        return;
    }

    // 1. The file-type allowlist.
    for file in &folder.files {
        let at = position(&file.path, &folder.path);
        let allowed = match at {
            Position::Direct => {
                player_direct_allowed(file) || counts_as_copy_link(file, &folder.path, draft.kind())
            }
            Position::Below => player_below_allowed(file),
        };
        if !allowed {
            let mut issue_context = vec![
                ("file", relative(&file.path, &folder.path)),
                ("case", disallowed_case(file.path.name()).to_owned()),
            ];
            if at == Position::Direct
                && let Some(closest) =
                    marker_closest(file.path.name(), &["fpc_on", "fpc_off", "ingame_face.toml"])
            {
                issue_context.push(("closest", closest));
            }
            issues.push(issue_in(
                context,
                "file_type_disallowed",
                scope.clone(),
                issue_context,
                strict_disposition(context, Disposition::DropFolder),
            ));
        }
    }

    // 2. One shared folder per kind, over the whole tree: two links naming one folder (a
    // subfolder's beside the root's, or `Crocs.boots` beside `crocs.boots.txt`) name it once.
    for kind in [SharedKind::Face, SharedKind::Boots, SharedKind::Gloves] {
        let named: BTreeSet<String> = folder
            .files
            .iter()
            .filter(|file| file.kind == FileKind::SharedLink(kind))
            .filter_map(|file| shared_link_name(file.path.name()))
            .map(|(_, name)| fold(&name))
            .collect();
        if named.len() > 1 {
            issues.push(issue_in(
                context,
                "shared_link_duplicate",
                scope.clone(),
                vec![("kind", kind.name().to_owned())],
                Disposition::DropFolder,
            ));
        }
    }

    // 3.-4. A link's target must exist (the resolver is `links`'s).
    let resolved = links::player_links(folder, draft);
    for link in &resolved {
        if let links::ResolvedLinkKind::Shared(kind) = &link.kind
            && link.target.is_none()
        {
            let mut issue_context = vec![("link", link.link_name.clone())];
            if let Some((_, name)) = shared_link_name(&link.link_name) {
                let existing = shared_folders(draft, *kind).iter();
                if let Some(closest) = closest(&name, existing.map(|folder| folder.path.name())) {
                    issue_context.push(("closest", closest));
                }
            }
            issues.push(issue_in(
                context,
                "link_target_missing",
                scope.clone(),
                issue_context,
                Disposition::DropFolder,
            ));
        }
    }
    links::common_link_missing(&scope, &resolved, &draft.common, context, issues);

    // 5. The in-game face marker's old spellings are reported, never read:
    // `ingame_face.toml` is the marker now.
    for file in &folder.files {
        if file.kind == FileKind::Marker(Marker::OldIngameFace)
            && position(&file.path, &folder.path) == Position::Direct
        {
            issues.push(issue_in(
                context,
                "ingame_face_marker_renamed",
                IssueScope::File(file.path.clone()),
                vec![],
                Disposition::DropFile,
            ));
        }
    }

    // 6. Both fpc markers contradict.
    let fpc_on = folder.files.iter().any(|file| {
        file.kind == FileKind::Marker(Marker::FpcOn)
            && position(&file.path, &folder.path) == Position::Direct
    });
    let fpc_off = folder.files.iter().any(|file| {
        file.kind == FileKind::Marker(Marker::FpcOff)
            && position(&file.path, &folder.path) == Position::Direct
    });
    if fpc_on && fpc_off {
        issues.push(issue_in(
            context,
            "fpc_conflict",
            scope.clone(),
            vec![],
            Disposition::DropFolder,
        ));
    }

    // 7. `ingame_face.toml` plus explicit face content contradict.
    let ingame_face = folder.files.iter().find(|file| {
        file.kind == FileKind::Metadata(MetadataFile::IngameFaceToml)
            && position(&file.path, &folder.path) == Position::Direct
    });
    let explicit_face = explicit_face_file(folder);
    if ingame_face.is_some()
        && let Some(file) = explicit_face
    {
        issues.push(issue_in(
            context,
            "ingame_face_explicit_face_model",
            scope.clone(),
            vec![("file", file.path.name().to_owned())],
            Disposition::DropFolder,
        ));
    }

    // 8. The `.copy` links.
    let own_face = ingame_face.or(explicit_face);
    copy_links(folder, draft.kind(), own_face, own_ids, context, issues);

    // 9. Texture stems collide within one folder of the player folder's tree, the
    // root or one subfolder. A texture name resolves nearest first, in its model's
    // folder before each parent, so the root's `hair.dds` and a subfolder's are no
    // conflict. A texture `.common` link claims its linked name in the folder holding
    // it, because a link counts as the linked file being local.
    tree_stem_conflicts(folder, texture_claim, context, issues);

    // 10. The edit-hair files.
    edithair_files(folder, context, issues);
}

/// The first file of `folder` that needs a face folder: a `face_high`, `hair_high` or `oral`
/// model, a `.common` link to one or a `.face` link. A model is face content by its name
/// wherever it sits, and so is a link (`counts_as_link`).
fn explicit_face_file(folder: &FolderDraft) -> Option<&FileDescriptor> {
    folder.files.iter().find(|file| match file.kind {
        FileKind::SharedLink(SharedKind::Face) => true,
        FileKind::SharedLink(SharedKind::Boots | SharedKind::Gloves) => false,
        FileKind::Model(_) => model_suffix(stem(file.path.name())).is_some_and(is_explicit_face),
        FileKind::CommonLink => {
            common_link_name(file.path.name()).is_some_and(|name| is_explicit_model_file(&name))
        }
        FileKind::Texture
        | FileKind::Skl
        | FileKind::Fclo
        | FileKind::Xml
        | FileKind::Mtl
        | FileKind::MaterialsToml
        | FileKind::Bin
        | FileKind::CopyLink
        | FileKind::Marker(_)
        | FileKind::Metadata(_)
        | FileKind::Other => false,
    })
}

/// The findings of `folder`'s `.copy` links, in an export of `kind`: links to more than one id,
/// a link beside `own_face`, the file giving the player a face of his own, and each link whose
/// name is no player's id or is one of `own_ids`, the ids of the players the folder is for.
fn copy_links(
    folder: &FolderDraft,
    kind: ExportKind,
    own_face: Option<&FileDescriptor>,
    own_ids: &[u32],
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let links: Vec<&str> = folder
        .files
        .iter()
        .filter(|file| counts_as_copy_link(file, &folder.path, kind))
        .map(|file| file.path.name())
        .collect();
    let Some(first) = links.first() else {
        return;
    };
    let mut refuse = |code, issue_context| {
        issues.push(issue_in(
            context,
            code,
            IssueScope::Folder(folder.path.clone()),
            issue_context,
            Disposition::DropFolder,
        ));
    };

    // Two spellings of one id (`7511.copy` and `7511.copy.txt`) are one link. Two bad names
    // have no id to share.
    let ids: BTreeSet<Option<u32>> = links.iter().map(|link| copy_link_id(link)).collect();
    if ids.len() > 1 || (links.len() > 1 && ids.contains(&None)) {
        refuse("copy_link_duplicate", vec![("links", links.join(", "))]);
    }
    if let Some(face) = own_face {
        refuse(
            "copy_link_with_face",
            vec![
                ("link", (*first).to_owned()),
                ("face", face.path.name().to_owned()),
            ],
        );
    }
    for link in &links {
        if copy_link_id(link).is_none_or(|id| own_ids.contains(&id)) {
            refuse("copy_link_id_invalid", vec![("link", (*link).to_owned())]);
        }
    }
}

/// The name `file`, a file of a model folder (a player folder's or a shared one's), claims
/// in the texture namespace of the folder holding it: a texture's own, or the linked name
/// of a texture `.common` link at any depth; `None` for any other file.
fn texture_claim(file: &FileDescriptor) -> Option<String> {
    let name = if file.kind == FileKind::Texture {
        file.path.name().to_owned()
    } else if file.kind == FileKind::CommonLink {
        common_link_name(file.path.name())
            .filter(|name| classify(name) == FileKind::Texture)?
            .to_owned()
    } else {
        return None;
    };
    Some(alpha_claim(&name))
}

/// `name` as a texture claim: a well-formed `_mips_alpha` name claims its base's name
/// (`body_mips_alpha255-0.png` claims `body.png`), the file being that texture; a
/// malformed one claims its own whole stem.
pub(super) fn alpha_claim(name: &str) -> String {
    let stem = stem(name);
    if let Some((base, Ok(_))) = mips_alpha(stem) {
        return format!("{base}{}", &name[stem.len()..]);
    }
    name.to_owned()
}

/// The claim function of a shared folder's files on a target of `engine`: `texture_claim`
/// as a player's on PES 18-21, where the folder's links count; on PES 15-17 the links stay
/// unread (`file_not_used`) and claim nothing, and a texture claims `alpha_claim` of its
/// name, a well-formed `_mips_alpha` name its base's.
fn shared_texture_claim(engine: pes_version::Engine) -> fn(&FileDescriptor) -> Option<String> {
    match engine {
        pes_version::Engine::Fox => texture_claim,
        pes_version::Engine::PreFox => {
            |file| (file.kind == FileKind::Texture).then(|| alpha_claim(file.path.name()))
        }
    }
}

/// One `texture_stem_conflict` per folded stem two or more files of `folder` claim in one
/// directory of its tree: a texture name resolves nearest first, in its model's folder
/// before each parent, so the same stem in two
/// directories is no conflict. `claim` is what a file asserts in its directory's namespace
/// (`texture_claim` for a player or shared folder's links).
fn tree_stem_conflicts(
    folder: &FolderDraft,
    claim: impl Fn(&FileDescriptor) -> Option<String>,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let scope = IssueScope::Folder(folder.path.clone());
    let mut namespaces: BTreeMap<Option<String>, Vec<(String, String)>> = BTreeMap::new();
    for file in &folder.files {
        let Some(name) = claim(file) else {
            continue;
        };
        let namespace = file.path.parent().map(|parent| parent.fold_key());
        namespaces
            .entry(namespace)
            .or_default()
            .push((fold(stem(&name)), relative(&file.path, &folder.path)));
    }
    for stems in namespaces.into_values() {
        stem_conflicts(context, scope.clone(), stems.into_iter(), issues);
    }
}

/// The draft's shared folders of `kind`.
pub(crate) fn shared_folders(draft: &AestheticsExportDraft, kind: SharedKind) -> &Vec<FolderDraft> {
    match kind {
        SharedKind::Face => &draft.faces,
        SharedKind::Boots => &draft.boots,
        SharedKind::Gloves => &draft.gloves,
    }
}

/// Whether `file_name` names a model file whose suffix is an explicit face
/// model (the `.common` link's target side of the ingame-face rule).
fn is_explicit_model_file(name: &str) -> bool {
    matches!(classify(name), FileKind::Model(_))
        && model_suffix(stem(name)).is_some_and(is_explicit_face)
}

/// A name's fold key for lookups (the same casing rule the tree uses, without
/// the validation — a stem or link name need not be a valid path segment).
pub(crate) fn fold(name: &str) -> String {
    vtree::fold_name(name)
}

/// A shared folder's own findings: the allowlist, its `.common` links' missing targets,
/// stem collisions, the boots/gloves naming rule (`fmdl_name_invalid` on Fox,
/// `model_name_invalid` on pre-Fox), and the edit-hair files.
pub(crate) fn check_shared(
    draft: &AestheticsExportDraft,
    folder: &FolderDraft,
    kind: SharedKind,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let scope = IssueScope::Folder(folder.path.clone());

    // A shared folder's tree is laid out as a player folder's: model
    // content directly in the folder, and below a subfolder what a player's admits except a
    // shared link — it holds none — while its `.common` links count at any depth.
    for file in &folder.files {
        let allowed = match position(&file.path, &folder.path) {
            Position::Direct => is_model_content(file) || file.kind == FileKind::CommonLink,
            Position::Below => {
                player_below_allowed(file) && !matches!(file.kind, FileKind::SharedLink(_))
            }
        };
        if !allowed {
            issues.push(issue_in(
                context,
                "file_type_disallowed",
                scope.clone(),
                vec![
                    ("file", relative(&file.path, &folder.path)),
                    ("case", disallowed_case(file.path.name()).to_owned()),
                ],
                strict_disposition(context, Disposition::DropFolder),
            ));
        }
    }

    // On PES 18-21 its `.common` links are checked as a player's are; on PES 15-17 they
    // stay unread (`file_not_used`, the consumer's), so nothing resolves them here.
    if let pes_version::Engine::Fox = context.version.engine() {
        let resolved = links::shared_links(folder, draft);
        links::common_link_missing(&scope, &resolved, &draft.common, context, issues);
    }

    // Texture stems collide per directory of the tree, as a player's: a texture `.common`
    // link claims its linked name in the folder holding it where the links count — on
    // Fox, not on PES 15-17 (`shared_texture_claim`).
    tree_stem_conflicts(
        folder,
        shared_texture_claim(context.version.engine()),
        context,
        issues,
    );

    // Every boots/gloves model must say so by suffix, at any depth (`Faces/` takes any
    // name — nothing there can be a face anywhere else), and where the folder's
    // `.common` links are read (PES 18-21) a link standing for a model is named by its
    // target's stem: one rule, under each engine's model catalog's code.
    let name_invalid = match context.version.engine() {
        pes_version::Engine::Fox => "fmdl_name_invalid",
        pes_version::Engine::PreFox => "model_name_invalid",
    };
    for file in &folder.files {
        // The name the rule reads: the model's own, or a `.common` link's target's
        // where the links are read — on PES 15-17 they stay unread (`file_not_used`,
        // the consumer's).
        let name = if matches!(file.kind, FileKind::Model(_)) {
            Some(file.path.name().to_owned())
        } else if file.kind == FileKind::CommonLink
            && matches!(context.version.engine(), pes_version::Engine::Fox)
        {
            common_link_name(file.path.name())
                .filter(|name| matches!(classify(name), FileKind::Model(_)))
        } else {
            None
        };
        let Some(name) = name else { continue };
        let allowed = match kind {
            SharedKind::Face => true,
            SharedKind::Boots => model_suffix(stem(&name)).is_some_and(is_boots),
            SharedKind::Gloves => model_suffix(stem(&name)).is_some_and(is_gloves),
        };
        if !allowed {
            issues.push(issue_in(
                context,
                name_invalid,
                scope.clone(),
                vec![("file", relative(&file.path, &folder.path))],
                Disposition::DropFolder,
            ));
        }
    }

    edithair_files(folder, context, issues);
}

/// The edit-hair files' names: a model folder holding one of them, at any depth,
/// is refused on a pre-Fox target (`edithair_unsupported`).
const EDITHAIR_NAMES: [&str; 2] = ["face_edithair.xml", "hair.xml"];

/// `edithair_unsupported` for each file of `folder`, at any depth below it and of
/// any kind, named (case-folded) as an edit-hair file, when the target is
/// pre-Fox: the folder is dropped, the finding naming the file below the folder.
fn edithair_files(
    folder: &FolderDraft,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    match context.version.engine() {
        pes_version::Engine::PreFox => {}
        // The file means nothing to a Fox game. An XML there is
        // reported as `xml_ignored_fox` instead.
        pes_version::Engine::Fox => return,
    }
    for file in &folder.files {
        let name = fold(file.path.name());
        if EDITHAIR_NAMES.iter().any(|edithair| fold(edithair) == name) {
            issues.push(issue_in(
                context,
                "edithair_unsupported",
                IssueScope::Folder(folder.path.clone()),
                vec![("file", relative(&file.path, &folder.path))],
                Disposition::DropFolder,
            ));
        }
    }
}

/// The `Common/` allowlist and its own stem namespaces: model content only, at
/// any depth (on PES 15-17 a subfolder is packed at its own path); conflicting
/// textures drop each other. The stem check is per directory of `Common/`, as
/// `check_player`'s is per folder of a player's tree: every directory packs at
/// its own path, so two textures of one stem collide only within one directory.
pub(crate) fn check_common(
    draft: &AestheticsExportDraft,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    for file in &draft.common {
        if !is_model_content(file) {
            issues.push(issue_in(
                context,
                "common_file_disallowed",
                IssueScope::File(file.path.clone()),
                vec![("case", disallowed_case(file.path.name()).to_owned())],
                strict_disposition(context, Disposition::DropFile),
            ));
        }
    }
    let mut directories: BTreeMap<Option<String>, Vec<&FileDescriptor>> = BTreeMap::new();
    for file in &draft.common {
        if file.kind == FileKind::Texture {
            directories
                .entry(file.path.parent().map(|parent| parent.fold_key()))
                .or_default()
                .push(file);
        }
    }
    for files in directories.into_values() {
        texture_conflicts(
            context,
            files
                .into_iter()
                .map(|file| (fold(stem(&alpha_claim(file.path.name()))), file)),
            issues,
        );
    }
}

/// The `Collars/` allowlist: model files directly in the folder, in any model format. The game
/// draws a collar with the team's kit texture, so a texture or a `.mtl` there has nothing to
/// go with. Each other file drops alone, a collar being its own unit. The `collar_<ID>` name
/// is the consumer's to check: which IDs exist depends on the target version.
pub(crate) fn check_collars(
    draft: &AestheticsExportDraft,
    context: &ValidationContext,
    issues: &mut Vec<ValidationIssue>,
) {
    let folder = ScopePath::new("Collars").expect("`Collars` is a valid path segment");
    for file in &draft.collars {
        if !(directly_in(&file.path, &folder) && matches!(file.kind, FileKind::Model(_))) {
            issues.push(issue_in(
                context,
                "file_type_disallowed",
                IssueScope::File(file.path.clone()),
                vec![
                    ("file", relative(&file.path, &folder)),
                    ("case", disallowed_case(file.path.name()).to_owned()),
                ],
                strict_disposition(context, Disposition::DropFile),
            ));
        }
    }
}

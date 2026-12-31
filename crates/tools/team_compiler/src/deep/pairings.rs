//! The deep pass's pairing of each model of a model folder with the `.mtl` it binds its
//! materials from (`spec/team_compiler/messages.md` "XML/MTL content checks"): the `.mtl` the
//! folder's own `face.xml` entry names, or the one its search finds (`mtl_search`), and the
//! finding that comparing the two gives, `model_mtl_not_found` or
//! `model_material_undefined`. `mod.rs`'s
//! `folder_findings` drives it, once per model folder, its texture lookup reading which
//! materials a pairing makes mesh-used; `content_findings` asks it, once per export, which
//! `Common/` `.mtl` files a model folder's pairings may read.

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{
    ContentFinding, Disposition, FileDescriptor, FileKind, IssueScope, ModelFormat,
    ValidatedAestheticsExport, classify, common_link_target,
};
use pes_version::Engine;
use vtree::ScopePath;

use super::model::MaterialRead;
use super::{KeptCommon, MODEL_MATERIAL_UNDEFINED, named_on_folder, relative};
use crate::messages::Code;
use crate::mtl_search::{XmlMaterials, fox_mtl_for, mtl_for};
use crate::plan::roles::{
    FolderModels, PlayerFile, is_common_file, player_file, selected_common_model, shared_folders,
};
use crate::user_face_xml::loaded_by_name;

/// A `.model` of a model folder paired with the `.mtl` it binds its materials from: what
/// `model_material_undefined` compares, what makes a `.mtl` material mesh-used for the
/// texture lookup, and on Fox what makes a `.mtl` read at all.
pub(super) struct Pairing<'a> {
    /// The folder's file the pairing is about: a `.model`, or a typed `.common` link to a
    /// `Common/` one.
    pub(super) file: &'a FileDescriptor,
    /// The path a finding names it by: `file`'s, or for a link to a model that an entry of the
    /// folder's `face.xml` names, the `Common/` model's, since the member may have no such link
    /// (`FollowedXmls::links`).
    pub(super) named: &'a ScopePath,
    /// The model whose materials count: the file itself, or a link's kept `Common/` model;
    /// `None` when the pass dropped that model.
    pub(super) model: Option<&'a ScopePath>,
    /// The `.mtl`: the one the folder's `face.xml` entry names, or the search's (`mtl_for`,
    /// `fox_mtl_for`); `None` when the search finds none, or the `Common/` one that an entry
    /// names is not among the kept files.
    pub(super) mtl: Option<&'a FileDescriptor>,
    /// Whether `material_finding` compares the two. The hair the game loads by name
    /// is not compared: the game's own names a material its `hair.mtl` does not define.
    pub(super) compared: bool,
}

/// The pairings of the models among `files`, those of the model folder at `folder` whose
/// models are `models`, read for a target of `engine`: on pre-Fox with the folder's own
/// `face.xml`, the models it lists with the `.mtl` each entry names (`listed`, empty when an xml
/// drops the folder); without, each `.model` the face or the boots and gloves read
/// (`PlayerFile::PreFoxModel`, `PlayerFile::PreFoxPart`) and each `.common` link the face types
/// or, under `ingame_face`, his boots or gloves take, loading a Common `.model`
/// (`selected_common_model`; one loading a Common FMDL pairs none, the FMDL's
/// conversion writing its material set) with the `.mtl` its search finds among `files` and
/// `common`'s; on Fox each `.model` with a role (`PlayerFile::Model`: no FMDL of its stem
/// beats it) and each `.common` link with a role loading a Common `.model` (one loading a
/// Common FMDL pairs none, the FMDL carrying its materials) the same way, but a `.model` or a link
/// for which its folder's `face.xml` names a `.mtl` takes that one (`xml_materials`). On Fox a shared
/// folder's search resolves its `.common` links against `Common/` as a player folder's
/// does; on pre-Fox it sees no `Common/` file, its links staying unread
/// (`FolderModels::shared`), as its tasks' search finds none, so a `.model` whose only `.mtl`
/// is such a link has none there.
pub(super) fn pairings<'a>(
    folder: &'a ScopePath,
    files: &'a [FileDescriptor],
    models: &FolderModels,
    engine: Engine,
    listed: Option<Vec<Pairing<'a>>>,
    common: &'a KeptCommon,
    xml_materials: &XmlMaterials,
) -> Vec<Pairing<'a>> {
    if let Some(listed) = listed {
        return listed;
    }
    let link_targets: &[FileDescriptor] = match engine {
        Engine::Fox => &common.files,
        // On pre-Fox a shared folder's links stay unread: its search sees no `Common/` file.
        Engine::PreFox if models.is_shared() => &[],
        Engine::PreFox => &common.files,
    };
    files
        .iter()
        .filter(|file| pairs_with_mtl(folder, file, models, &common.files))
        .map(|file| {
            let model = match common_link_target(&file.path, folder) {
                Some(linked) => {
                    selected_common_model(&common.files, &linked, engine).map(|model| &model.path)
                }
                None => Some(&file.path),
            };
            let mtl = match engine {
                Engine::Fox => fox_mtl_for(&file.path, folder, files, link_targets, xml_materials),
                Engine::PreFox => mtl_for(&file.path, folder, files, link_targets),
            };
            // The hair the game loads by name is paired for its textures only, as
            // `listed_materials` pairs it when the folder has an xml: never compared. With
            // no `.mtl` found it is compared all the same, so the folder is still dropped
            // for a model no `.mtl` is found for.
            let hair = engine == Engine::PreFox
                && file.kind == FileKind::Model(ModelFormat::PesModel)
                && loaded_by_name(&relative(&file.path, folder));
            Pairing {
                file,
                named: model
                    .filter(|_| xml_materials.contains_key(&file.path))
                    .unwrap_or(&file.path),
                model,
                compared: !hair || mtl.is_none(),
                mtl,
            }
        })
        .collect()
}

/// Whether `file`, of the model folder at `folder` whose models are `models`, is a model a
/// task converts or writes with the `.mtl` its search finds (`pairings`), its `.common` link
/// resolved among `common`, `Common/`'s files (`links_common_fmdl`); for the target engine
/// `models` were read for.
fn pairs_with_mtl(
    folder: &ScopePath,
    file: &FileDescriptor,
    models: &FolderModels,
    common: &[FileDescriptor],
) -> bool {
    let engine = models.engine();
    let role = player_file(folder, file, models);
    match engine {
        // On Fox a selected `.model` is converted with the `.mtl` its search finds, and so is
        // a linked Common `.model`. One an FMDL of its stem beats has no role and is read by
        // nothing: dropping the folder for it would lose a working FMDL.
        Engine::Fox => {
            (file.kind == FileKind::Model(ModelFormat::PesModel)
                && matches!(role, Some(PlayerFile::Model { .. })))
                || (matches!(role, Some(PlayerFile::CommonModel { .. }))
                    && !links_common_fmdl(folder, file, common, engine))
        }
        // A model link is a part of the face's `face.xml` (`PreFoxCommonModel`), or in a
        // folder holding `ingame_face` a part of his boots or gloves (`PreFoxPart`), whose
        // Common `.model` is written with the `.mtl` its search finds. A link loading a
        // Common FMDL pairs none: its material set is its conversion's. A `.model` with no
        // role, or a per-kit variant left out, is read by nothing.
        Engine::PreFox => {
            let model_link = matches!(role, Some(PlayerFile::PreFoxCommonModel { .. }))
                || (file.kind == FileKind::CommonLink
                    && matches!(role, Some(PlayerFile::PreFoxPart { .. })));
            (file.kind == FileKind::Model(ModelFormat::PesModel)
                && matches!(
                    role,
                    Some(PlayerFile::PreFoxModel { .. } | PlayerFile::PreFoxPart { .. })
                ))
                || (model_link && !links_common_fmdl(folder, file, common, engine))
        }
    }
}

/// Whether the `.common` model link `file` of the model folder at `folder` loads a Common FMDL
/// on a target of `engine`, which takes no `.mtl`: on Fox it carries its materials, on pre-Fox
/// the Common models task converts it with the material set its conversion writes. The Common
/// model it loads, at the link's path (`common_link_target`), is among `common`
/// (`selected_common_model`), or, when that list lacks the file (the kept files, after the pass
/// dropped it), the model its name links.
fn links_common_fmdl(
    folder: &ScopePath,
    file: &FileDescriptor,
    common: &[FileDescriptor],
    engine: Engine,
) -> bool {
    let Some(linked) = common_link_target(&file.path, folder) else {
        return false;
    };
    let kind = selected_common_model(common, &linked, engine)
        .map_or_else(|| classify(&linked), |model| model.kind);
    kind == FileKind::Model(ModelFormat::Fmdl)
}

/// The export paths of the `.mtl` files of `export`'s `Common/` that a model folder's pairings
/// may read on PES 2018 to 2021, `player_models` being each player folder's models
/// (`part_source_models`): every one of them when a selected `.model` or a Common `.model` link
/// (`pairs_with_mtl`) takes a `Common/` file, by the entry of its folder's `face.xml`
/// (`xml_materials`) or by its search (`fox_mtl_for`), none otherwise.
/// A subfolder's `.mtl` is in the set too, which the caller reads only for a file it reads
/// (`is_read_common_file`: on Fox a subfolder's a link reaches).
/// Fox has no Common models task, so no other reads one. A shared folder's search resolves
/// `Common/` files as a player folder's does (`pairings`), so its files are searched the
/// same way.
pub(super) fn searched_common_mtls<'a>(
    export: &'a ValidatedAestheticsExport,
    player_models: &[&FolderModels],
    xml_materials: &XmlMaterials,
) -> BTreeSet<&'a ScopePath> {
    let finds_common = |folder: &ScopePath, files: &[FileDescriptor], models: &FolderModels| {
        files.iter().any(|file| {
            pairs_with_mtl(folder, file, models, &export.common)
                && fox_mtl_for(&file.path, folder, files, &export.common, xml_materials)
                    .is_some_and(|mtl| is_common_file(&mtl.path))
        })
    };
    let lands_in_common = export
        .players
        .iter()
        .zip(player_models)
        .any(|(player, models)| finds_common(&player.path, &player.files, models))
        || shared_folders(export).any(|(kind, folder)| {
            let models = FolderModels::of_shared(&folder.path, &folder.files, kind, Engine::Fox);
            finds_common(&folder.path, &folder.files, &models)
        });
    if !lands_in_common {
        return BTreeSet::new();
    }
    // Every one, not only the file the search finds here: the search runs again in the
    // folders' pass over the kept files, and its chain in `Common/` ends with any `.mtl`, so
    // when this pass drops the one found, any other may be the one that search lands on.
    export
        .common
        .iter()
        .filter(|file| file.kind == FileKind::Mtl)
        .map(|file| &file.path)
        .collect()
}

/// The models `pairings` pair with the `.mtl` at `mtl`: each one's export path with its
/// materials, in the pairings' order. A model that was dropped or did not parse is left out.
/// `folder_materials` and `common`'s are the parsed pre-Fox files' (`ContentPass::materials`).
pub(super) fn paired_models<'a>(
    pairings: &'a [Pairing<'a>],
    mtl: &'a ScopePath,
    folder_materials: &'a BTreeMap<ScopePath, Vec<MaterialRead>>,
    common: &'a KeptCommon,
) -> impl Iterator<Item = (&'a ScopePath, &'a [MaterialRead])> {
    pairings
        .iter()
        .filter(move |pairing| pairing.mtl.is_some_and(|paired| &paired.path == mtl))
        .filter_map(move |pairing| {
            let model = pairing.model?;
            let materials = common.materials_of(model, folder_materials)?;
            Some((model, materials.as_slice()))
        })
}

/// The names of the materials the meshes of the models `pairings` pair with the `.mtl` at
/// `mtl` bind (`paired_models`): its mesh-used materials.
pub(super) fn used_names<'a>(
    pairings: &'a [Pairing<'a>],
    mtl: &'a ScopePath,
    folder_materials: &'a BTreeMap<ScopePath, Vec<MaterialRead>>,
    common: &'a KeptCommon,
) -> BTreeSet<&'a str> {
    paired_models(pairings, mtl, folder_materials, common)
        .flat_map(|(_, materials)| materials)
        .filter(|material| material.mesh_used)
        .map(|material| material.name.as_str())
        .collect()
}

/// The finding on `scope` for `pairing`, a pre-Fox model of the model folder at `folder`;
/// `folder_materials` are the materials of the folder's parsed pre-Fox files, `common`'s of the
/// kept `Common/` ones (`ContentPass::materials`).
///
/// Each file is named below the folder, or by its export path in `Common/`
/// (`named_on_folder`): an entry of the folder's `face.xml` may pair a `Common/` model with
/// the folder's `.mtl`. When it has no `.mtl` (`Pairing::mtl`), it is `model_mtl_not_found`,
/// naming the model, and is not pass-through-eligible: the face's `face.xml` must name a
/// material set for the model, or the conversion read one, and there is none. When it has one,
/// it is `model_material_undefined`, naming the model, the `.mtl` and the names it does not
/// define (`undefined_names`); the folder is kept, since the game draws those meshes all the
/// same. No finding when there is no such name, or when the pairing is not `compared`.
pub(super) fn material_finding(
    pairing: &Pairing,
    folder: &ScopePath,
    common: &KeptCommon,
    folder_materials: &BTreeMap<ScopePath, Vec<MaterialRead>>,
    scope: &IssueScope,
) -> Option<ContentFinding> {
    if !pairing.compared {
        return None;
    }
    let name = named_on_folder(pairing.named, folder);
    let Some(mtl) = pairing.mtl else {
        return Some(ContentFinding {
            code: Code::ModelMtlNotFound.as_str(),
            scope: scope.clone(),
            context: vec![("file", name)],
            disposition: Disposition::DropFolder,
            pass_through_eligible: false,
        });
    };
    let undefined = undefined_names(pairing, common, folder_materials);
    if undefined.is_empty() {
        return None;
    }
    Some(ContentFinding {
        code: MODEL_MATERIAL_UNDEFINED,
        scope: scope.clone(),
        context: vec![
            ("file", name),
            ("mtl", named_on_folder(&mtl.path, folder)),
            ("materials", undefined.join(", ")),
        ],
        disposition: Disposition::Keep,
        pass_through_eligible: false,
    })
}

/// The material names that a mesh one can see of `pairing`'s model uses (`MaterialRead::seen`; a
/// link's: the linked `Common/` model's) and its `.mtl` does not define, in the model's order.
/// Empty when it has no `.mtl` or its model was dropped (`Pairing::model`), or when either file
/// did not parse (its own `model_broken` or `mtl_broken` drops it). `folder_materials` and
/// `common`'s are the materials of the parsed pre-Fox files (`ContentPass::materials`).
pub(super) fn undefined_names<'a>(
    pairing: &Pairing,
    common: &'a KeptCommon,
    folder_materials: &'a BTreeMap<ScopePath, Vec<MaterialRead>>,
) -> Vec<&'a str> {
    let read = |file: Option<&ScopePath>| common.materials_of(file?, folder_materials);
    let (Some(used), Some(defined)) = (read(pairing.model), read(pairing.mtl.map(|mtl| &mtl.path)))
    else {
        return Vec::new();
    };
    used.iter()
        .filter(|used| used.seen)
        .filter(|used| !defined.iter().any(|material| material.name == used.name))
        .map(|used| used.name.as_str())
        .collect()
}

//! One package of a model folder's Fox models. Its `.model` sources are converted to FMDL, its
//! models renamed to their allowed names, and each part's texture paths pointed at where its
//! textures go. The parts resolving to one name
//! are merged into one model. The result, with the files that go beside the models, is the
//! package's files, which `materialize` packs or places.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::iter;

use aesthetics_export::{FileKind, ModelFormat};
use fmdl::format::SklBone;
use fmdl::ops::merge::{MergeError, POSITION_TOLERANCE, merge};
use fmdl::ops::paths::{TexturePath, rewrite_texture_paths, texture_paths};
use fmdl::{FmdlError, FmdlFile, MaterialInstance, Model, SklFile};
use model_convert::formats::fmdl::{fmdl_to_ir, ir_to_fmdl};
use model_convert::ir::CanonicalModel;
use model_convert::ops::hand_split::split_by_skeleton_group;
use model_convert::skeletons::skeletons;
use pes_version::Engine;
use vtree::ScopePath;

use super::conversion::{ConvertedMaterials, SourceMaterials, failed, fmdl_for_fox, model_for_fox};
use super::materialize::PackageFiles;
use super::{CompileContext, Finding, TaskFailure, TaskFiles, disagreeing_parts, part_names, take};
use crate::deep::named_on_folder;
use crate::face_diff;
use crate::messages::Code;
use crate::mip_levels;
use crate::mtl_search::fox_mtl_for;
use crate::paths::{self, TextureDirectory};
use crate::plan::ModelFolder;
use crate::plan::roles::{
    ModelPackage, PlayerFile, below_common, common_folder, common_texture_below, file_stem,
    is_common_file, skeleton_slot,
};
use crate::texture_lookup::{self, TextureFolders, TexturePlace};
use crate::user_face_xml::{Reference, UNIFORM_COMMON, after_prefix, reference};

/// One model of the package: a part of the output model its allowed name names, from the
/// folder's own files, a combined shared folder's, or the export's `Common/` folder through a
/// `.common` link.
struct Part {
    /// The allowed name the part resolves to (`boots`), the output model's.
    name: &'static str,
    /// The part's export path, which with its file name orders the parts of one output.
    path: ScopePath,
    /// The part's source folder (`Players/05 - A`, `Faces/Round`): its files stand at their
    /// paths below it, so `references_from` is read below it (`texture_lookup`).
    source: ScopePath,
    /// The file whose folder a texture path below it (`./textures/skin`) starts from: the
    /// model itself, or for a `.model` converted for Fox, the `.mtl` it took its materials from
    /// (`fox_mtl_for`'s result), since the path was written in that `.mtl`.
    references_from: ScopePath,
    /// The part's bytes, an FMDL: a `.model`'s converted, a member's FMDL as it is or moved
    /// onto the version's skeleton (`convert_part`).
    bytes: Vec<u8>,
    /// Whether the part's source is a `.model`, whose materials the merge may rename
    /// (`separate_materials`).
    from_pre_fox: bool,
    /// The skeleton paired with the part: the `.skl` of its stem in its own source folder, or
    /// the one its conversion writes.
    skeleton: Option<Vec<u8>>,
    /// Where the part's own textures are packed.
    textures: PartTextures,
}

/// Where a part's own textures go, which its texture paths are rewritten to name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PartTextures {
    /// The folder's texture home: the part is the folder's own or a combined folder's, and
    /// its textures are the folder's textures task's.
    Folder,
    /// The team's Common output: the part is a Common model a `.common` link brings in, or a
    /// folder's `.model` converted with a `Common/` `.mtl` (one a `.mtl.common` link of the folder
    /// or an entry of its `face.xml` names), whose stems resolve in `Common/`
    /// (`spec/model_format.md` "Link files": a
    /// stem resolves in the folder of the material file that set it). Its textures stay in
    /// `Common/` and are the export's Common textures task's, never relocated.
    Common,
    /// The folder's texture home for a stem the folder holds, else the team's Common output
    /// for a stem `Common/` holds: a Common `.model` converted with the folder's own `.mtl`,
    /// which the search prefers to `Common/`'s. Its stems resolve in the folder, where its
    /// `.mtl` set them, and one the folder lacks still finds the Common model's own texture.
    CommonSet,
}

/// The files of `folder`'s `package`, compiled from its files' bytes in `files` for team
/// `team_id`, by their names in the package, a file the game needs beside the models that no
/// source holds taken from the run's templates. Every model is first put through
/// `convert_part`: a `.model` with no `.fmdl` of its stem is converted, with the `.mtl` that its
/// source's `face.xml` names or its search finds (`fox_mtl_for`), and so is a Common `.model` a
/// `.common` link brings
/// in, with the `.mtl` planning resolved for it (`ModelFolder::common_material`); an FMDL, a
/// member's own, a shared folder's or a Common one, runs the conversion pre-check with the
/// `.skl` of its stem as its bind pose, and is moved onto the version's skeleton when it is
/// posed off it. The skeleton a conversion writes is the part's, as a member's `.skl` of its
/// stem would be (`convert_part`), and is dropped with no finding for a role with no skeleton
/// slot. A hand-split face part, converted or moved
/// first, gives the face its body and the gloves its hands (`parts_of`), the gloves reading
/// the part's `.skl` for that, before any texture path is rewritten. A model named as gloves
/// that is hand-split is such a part, of the hair (`ModelFolder::roles`), so a skeleton its
/// conversion writes goes with its body. A merge of several parts
/// into one model is noted in `findings` as `fmdl_merged`. A path into the game's kit texture
/// folder keeps its spelling. Neither it nor a texture nobody supplies is a finding here:
/// validation reports them before any task runs, and the package is kept.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(super) fn package(
    folder: &ModelFolder,
    package: ModelPackage,
    team_id: u16,
    ctx: &CompileContext,
    files: &mut TaskFiles,
    findings: &mut Vec<Finding>,
) -> Result<PackageFiles, TaskFailure> {
    let mut parts: Vec<Part> = Vec::new();
    // The folder's textures by the folder of its tree holding each, and its combined folders',
    // its texture links the same way (`texture_lookup`): a link counts as the `Common/`
    // texture it stands for being present in the folder holding it; and the `below` of each,
    // which a Common part's lookup counts as a `Common/` texture, validation having checked the
    // link. Kept as spelled, not folded: a `kitF` file's token is read from its spelling
    // (`kit_lookup_keys`).
    let mut textures = TextureFolders::default();
    let mut linked_stems = BTreeSet::new();
    let mut contents = PackageFiles::new();
    // `roles()` yields the folder's own files, then each combined folder's in `combined`'s
    // order, so each source's roles pair with its own file list here: a `.model`'s `.mtl` is
    // searched for among its source's files.
    let source_files = iter::once(&folder.files).chain(
        folder
            .combined
            .iter()
            .map(|combined| &combined.folder.files),
    );
    // A hand-split face part (`ModelFolder::hand_split`) is read by the face task, which keeps
    // its body, and by the gloves task, which keeps its hands, each with the part's `.skl`.
    let reads_hand_split = match package {
        ModelPackage::Face | ModelPackage::Gloves => true,
        ModelPackage::Boots => false,
    };
    // The claim each combined source stands at a path below the folder, kept to the winner
    // `resolve_path` (`processing::texture`) picks: the highest package's in canonical
    // order, a texture `.common` link claiming the path as its folder's copy would, so no
    // model names the losing one.
    let mut claims: BTreeMap<String, Vec<(ModelPackage, bool, String)>> = BTreeMap::new();
    for ((source_package, source_path, source_roles), source_files) in
        folder.roles().into_iter().zip(source_files)
    {
        // A skeleton pairs with the model of its stem in the same directory: keyed by the
        // path up to the extension, case-folded as the file system folds it (planning pairs
        // a Common skeleton with its model folded too), since a player folder's subfolder
        // may hold a model of the same name as one directly in the folder. They are
        // read before the models: a `.skl` may sort after its model, and an FMDL needs its
        // skeleton, its bind pose, for the conversion pre-check.
        let mut skeletons: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for (file, role) in &source_roles {
            if let PlayerFile::Skeleton { package: owner, .. } = role
                && (*owner == package || (reads_hand_split && folder.hand_split_skeleton(file)))
            {
                skeletons.insert(
                    vtree::fold_name(file_stem(file.path.as_str())),
                    take(files, file),
                );
            }
        }
        for (file, role) in source_roles {
            let hand_split = reads_hand_split && folder.hand_split.contains(&file.path);
            let mut part = |name, textures| Part {
                name,
                path: file.path.clone(),
                source: source_path.clone(),
                references_from: file.path.clone(),
                bytes: take(files, file),
                from_pre_fox: file.kind == FileKind::Model(ModelFormat::PesModel),
                skeleton: skeletons.remove(&vtree::fold_name(file_stem(file.path.as_str()))),
                textures,
            };
            match role {
                PlayerFile::Model {
                    package: owner,
                    name,
                } if owner == package || hand_split => {
                    let mut part = part(name, PartTextures::Folder);
                    let model = named_on_folder(&file.path, &folder.path);
                    let xml_type = folder.model_type(&file.path);
                    let mtl = if file.kind == FileKind::Model(ModelFormat::PesModel) {
                        // A combined source's search resolves its `.mtl.common` links in
                        // `Common/` as the folder's own does: `folder.common_files` holds
                        // every `Common/` file Fox reads (`deep::pairings` searches the same).
                        let mtl = fox_mtl_for(
                            &file.path,
                            source_path,
                            source_files,
                            &folder.common_files,
                            &folder.xml_materials,
                        )
                        .expect(
                            "the deep pass drops a folder holding a selected `.model` no `.mtl` \
                             is found for (`model_mtl_not_found`)",
                        );
                        // A Common set's stems resolve in `Common/`, where the deep pass checked
                        // them: a texture of the folder's of one of those stems shadows nothing.
                        if is_common_file(&mtl.path) {
                            part.textures = PartTextures::Common;
                        }
                        part.references_from = mtl.path.clone();
                        let mtl = files.get(&mtl.path).expect(
                            "a package converting a `.model` reads its source's `.mtl` files \
                             (`TaskKind::files`)",
                        );
                        Some(SourceMaterials {
                            mtl,
                            xml_type: &xml_type,
                        })
                    } else {
                        None
                    };
                    convert_part(&mut part, &model, mtl, owner, package, ctx, findings)?;
                    parts.extend(parts_of(part, &model, hand_split, package, ctx, findings)?);
                }
                // A Common `.model` converts here, in each linking player's task, as his own
                // `.model` does: Fox has no Common model output for it to convert once into,
                // so two players linking it convert it twice, as a Common FMDL is baked into
                // each of their packages.
                PlayerFile::CommonModel {
                    package: owner,
                    name,
                } if owner == package || hand_split => {
                    let mut part = part(name, PartTextures::Common);
                    let model = named_on_folder(&file.path, &folder.path);
                    let xml_type = folder.model_type(&file.path);
                    let mtl = if file.kind == FileKind::Model(ModelFormat::PesModel) {
                        let mtl = folder.common_material(&file.path).expect(
                            "planning resolves a Common `.model`'s `.mtl`, the deep pass having \
                             dropped a folder linking one with none (`model_mtl_not_found`)",
                        );
                        // The player's own `.mtl`, which the search prefers to `Common/`'s,
                        // set the stems: they are looked for in his folder first.
                        if !is_common_file(&mtl.path) {
                            part.textures = PartTextures::CommonSet;
                        }
                        part.references_from = mtl.path.clone();
                        let mtl = files.get(&mtl.path).expect(
                            "a package converting a Common `.model` reads the `.mtl` planning \
                             resolved for it (`TaskKind::files`)",
                        );
                        Some(SourceMaterials {
                            mtl,
                            xml_type: &xml_type,
                        })
                    } else {
                        None
                    };
                    convert_part(&mut part, &model, mtl, owner, package, ctx, findings)?;
                    parts.extend(parts_of(part, &model, hand_split, package, ctx, findings)?);
                }
                PlayerFile::Packed {
                    package: owner,
                    name,
                } if owner == package => {
                    contents.insert(name.to_owned(), take(files, file));
                }
                // The deep pass has dropped a folder whose face diff fails to decode, or that
                // gives it in both forms, so a failure here is not a member's mistake.
                PlayerFile::FaceDiffXml if package == ModelPackage::Face => {
                    let bytes = face_diff::from_xml(&take(files, file)).map_err(|error| {
                        anyhow::anyhow!("cannot read the face diff {}: {error}", file.path.as_str())
                    })?;
                    contents.insert("face_diff.bin".to_owned(), bytes);
                }
                // The textures are the textures task's, and a linked one the Common textures
                // task's; this task only points its models at them. Stems fold, as validation
                // folds the name a texture claims.
                PlayerFile::Texture { below, .. } => {
                    if source_path == &folder.path {
                        textures.insert(true, &below);
                    } else {
                        claims.entry(vtree::fold_name(&below)).or_default().push((
                            source_package,
                            false,
                            below,
                        ));
                    }
                }
                PlayerFile::CommonTexture(below) => {
                    let below = common_texture_below(&folder.common_files, &below);
                    linked_stems.insert(below.clone());
                    if source_path == &folder.path {
                        textures.insert_link(true, &below);
                    } else {
                        claims.entry(vtree::fold_name(&below)).or_default().push((
                            source_package,
                            true,
                            below,
                        ));
                    }
                }
                PlayerFile::Model { .. }
                | PlayerFile::CommonModel { .. }
                | PlayerFile::SlotlessSkeleton
                | PlayerFile::UnusedFaceFile
                | PlayerFile::LeftOutKitVariant
                | PlayerFile::FaceDiffXml
                | PlayerFile::Packed { .. } => {}
                // Read in place with the `.model` it defines, above.
                PlayerFile::Material => {}
                // Read before the models, above.
                PlayerFile::Skeleton { .. } => {}
                // The search resolves a material link where it finds it (`fox_mtl_for`), and
                // the task reads the Common `.mtl` it names (`TaskKind::files`).
                PlayerFile::CommonMaterial => {}
                // Pre-Fox roles: a Fox target gives no file one.
                PlayerFile::PreFoxModel { .. }
                | PlayerFile::PreFoxPart { .. }
                | PlayerFile::PreFoxCommonModel { .. }
                | PlayerFile::FaceXml
                | PlayerFile::ConversionSkeleton => {}
                // Planning drops a player folder holding one, and `drop_gltf_folders` removes a
                // shared folder whose selected model is one before any task is made, so no
                // task meets it.
                PlayerFile::UnsupportedGltf => {}
            }
        }
    }
    for (_, claimants) in claims {
        let winner = ModelPackage::first_claimed(|package| {
            claimants
                .iter()
                .any(|(candidate, _, _)| *candidate == package)
        })
        .expect("a path's claimants are non-empty");
        let (_, link, below) = claimants
            .into_iter()
            .find(|(package, _, _)| *package == winner)
            .expect("the winning package claims the path");
        if link {
            textures.insert_link(false, &below);
        } else {
            textures.insert(false, &below);
        }
    }

    // The parts of one output model go in alphabetical source order, by file name folded as
    // the file system folds it and then by export path, so a recompile gives the same model.
    parts.sort_by_cached_key(|part| {
        (
            vtree::fold_name(part.path.name()),
            part.path.as_str().to_owned(),
        )
    });
    // The parsed parts, their merges and their written models, charged at the parts' source
    // size, an estimate of each form, until the package's files are built.
    let parts_size = parts.iter().map(|part| part.bytes.len()).sum();
    let _parts_charge = ctx.budget.charge(parts_size);
    let mut by_name: BTreeMap<&'static str, Vec<Part>> = BTreeMap::new();
    for part in parts {
        by_name.entry(part.name).or_default().push(part);
    }

    // A folder's textures sit in its one texture home, once however many ids the package is
    // emitted under: every copy of the model points at that one location, a texture name
    // resolving nearest first from the part's own folder (`texture_lookup`), a texture link
    // counting as the Common texture it stands for in the folder holding it. A texture resolved
    // in Common, a Common part's own or one a folder's link stands for, stays in the team's
    // Common output, where the export's Common textures task puts it once for every player: a
    // texture resolved in Common is never relocated. A folder part
    // looks in the folder's places first, and a path of its into the team's pre-Fox Common
    // folder reaches `Common/`'s (`point_texture`); one converted with a `Common/` `.mtl` looks
    // in `Common/`'s alone (`PartTextures::Common`), and a Common part converted with the
    // folder's own `.mtl` in the folder's, then in `Common/`'s nearest first from the
    // model's own directory (`PartTextures::CommonSet`).
    // Validation refuses a player folder holding a texture and a link of one stem in one of its
    // folders (`texture_stem_conflict`), but not a link beside a combined shared folder's
    // texture of its stem: there the link wins, as the folder's own texture of its stem does.
    // A texture named with a path below its file's folder (`./textures/skin`) resolves at that
    // path alone (`point_texture_below`), for a Common part at that path below its own file's
    // directory in `Common/`.
    let texture_directory = folder.textures.directory(ctx.version.engine(), team_id);
    let common_home = paths::common_home(Engine::Fox, team_id);
    // The Common textures Fox packs, each at its path below `Common/` without its extension:
    // `Common/`'s own (`common_texture_stems`) and the subfolder ones a link reaches
    // (`common_files`). A Common part's stems resolve among them as a `Common/` `.mtl`'s do
    // (`prefox_common::common_models`): `Common/` the model folder, a name nearest first from
    // the file's own directory up to it, a path below the file's directory at that path.
    let common_scope = common_folder();
    let mut common_folders = TextureFolders::default();
    for stem in &folder.common_texture_stems {
        common_folders.insert(true, stem);
    }
    for file in &folder.common_files {
        if file.kind == FileKind::Texture {
            common_folders.insert(
                true,
                mip_levels::texture_stem(file_stem(below_common(&file.path))),
            );
        }
    }
    // And each texture a link of the folder's stands for, an installed CPK's included, as its
    // own file: a real `Common/` texture of its stem resolves first (`nearest_first` gives a
    // folder's textures before its links).
    for below in &linked_stems {
        common_folders.insert_link(true, below);
    }
    // A Common part's places (`FolderPlaces::common`, the pre-Fox shape): every place is the
    // team's Common output, so `common_home` stands for both homes. `path` is the file whose
    // references they serve: the `.mtl` that set the stems, or the Common model's own path
    // for `CommonSet`'s fallback, whose `.mtl` sits in the folder, not below `Common/`.
    let common_places =
        |path: &ScopePath| common_folders.places(&common_scope, path, &common_home, &common_home);
    // A folder part's places: its folder's textures and links nearest first, each in its
    // home, resolved from the material file's folder (`Part::references_from`) below its own
    // source folder: a stem resolves in the folder of the material file that set it
    // (`spec/model_format.md` "Link files"), which for a `.model` converted with a `.mtl` of another
    // folder is that `.mtl`'s.
    let folder_places = |part: &Part| {
        textures.places(
            &part.source,
            &part.references_from,
            &texture_directory,
            &common_home,
        )
    };
    // A texture no place holds keeps its directory, a `000` or `team_folder` in it made the
    // team's id.
    let team_segment = format!("/{team_id}/");
    // The skeleton the package's parts bring. Only the `fcl_hair` and the `boots` parts pair
    // one (`player_file`), so at most one name's parts have any.
    let mut skeleton = None;
    for (name, mut parts) in by_name {
        let body_skeleton = skeletons(ctx.version).body_skl_bytes;
        if let Some(found) = merged_skeleton(&mut parts, body_skeleton, &folder.path)? {
            skeleton = Some(found);
        }
        // Each part's paths are rewritten before the merge: which textures are a part's own
        // depends on where the part came from, and the merged model no longer tells its parts
        // apart. So one material name over textures that now sit in different directories is
        // two definitions, of which `merge_parts` renames a `.model`'s and refuses an FMDL's.
        let mut models = Vec::with_capacity(parts.len());
        for part in &parts {
            let places = match part.textures {
                PartTextures::Folder => folder_places(part),
                PartTextures::Common => common_places(&part.references_from),
                PartTextures::CommonSet => {
                    let mut places = folder_places(part);
                    places.extend(common_places(&part.path));
                    places
                }
            };
            let mut model = FmdlFile::read(&part.bytes)?;
            rewrite_texture_paths(&mut model, |path| {
                if paths::is_kit_texture_directory(&path.directory) {
                    // The game's kit texture folder: a path into it is kept as written, never
                    // pointed at a same-stem file of the folder.
                    return;
                }
                let below = texture_lookup::path_below(&path.directory).map(|subdirectory| {
                    match part.textures {
                        PartTextures::Common => common_folders
                            .at(&common_scope, &part.references_from, subdirectory)
                            .into_iter()
                            .map(|(place, which)| {
                                (place, which.directory(&common_home, &common_home))
                            })
                            .collect::<Vec<_>>(),
                        PartTextures::Folder | PartTextures::CommonSet => textures
                            .at(&part.source, &part.references_from, subdirectory)
                            .into_iter()
                            .map(|(place, which)| {
                                (place, which.directory(&texture_directory, &common_home))
                            })
                            .collect::<Vec<_>>(),
                    }
                });
                match below {
                    Some(places) => point_texture_below(path, &places),
                    None => point_texture(path, &places, &common_home, &team_segment),
                }
            })?;
            if part.from_pre_fox {
                replace_game_pictures(&mut model)?;
            }
            models.push(model);
        }
        let bytes = match models.as_slice() {
            [model] => model.write(),
            _ => {
                let names = part_names(parts.iter().map(|part| &part.path), &folder.path);
                let from_pre_fox: Vec<bool> = parts.iter().map(|part| part.from_pre_fox).collect();
                let merged = merge_parts(&models, &names, &from_pre_fox)?;
                findings.push((Code::FmdlMerged, vec![("model", format!("{name}.fmdl"))]));
                merged.write()
            }
        };
        contents.insert(format!("{name}.fmdl"), bytes);
    }
    // The game loads the boots and the hair with a skeleton beside them, under the slot's
    // name: the parts' merged skeleton when they bring one, else the standard full-body one.
    // A face also needs its `face_diff.bin`, and a hair its `fcl_hair_sim.fclo`: a source's
    // own when one holds it, else the run's template.
    match package {
        ModelPackage::Boots => {
            contents.insert(
                "boots.skl".to_owned(),
                skeleton.unwrap_or_else(|| ctx.templates.body_skeleton().to_vec()),
            );
        }
        ModelPackage::Face => {
            if !contents.contains_key("face_diff.bin") {
                contents.insert(
                    "face_diff.bin".to_owned(),
                    ctx.templates.face_diff().to_vec(),
                );
            }
            if contents.contains_key("fcl_hair.fmdl") {
                if !contents.contains_key("fcl_hair_sim.fclo") {
                    contents.insert(
                        "fcl_hair_sim.fclo".to_owned(),
                        ctx.templates.fcl_hair_sim().to_vec(),
                    );
                }
                contents.insert(
                    "fcl_hair_sim.skl".to_owned(),
                    skeleton.unwrap_or_else(|| ctx.templates.body_skeleton().to_vec()),
                );
            }
        }
        // The gloves have no skeleton slot, and no `.skl` pairs with a glove.
        ModelPackage::Gloves => {}
    }

    Ok(contents)
}

/// The skeleton the parts of one output model share, taken out of them: `None` when no part
/// brings one, the package then writing the standard body skeleton. A part that brings none
/// counts as bringing `body_skeleton`, the target version's body skeleton, the one the game
/// binds it to
/// (`spec/model_conversion/conversion.md` "Skeleton retargeting and bone conformance").
/// Skeletons that are byte-identical are kept as they are; any other mix is read as
/// `SklFile`s and merged by bone name (`merge_skeletons`), a bone two of them list differing
/// by less than `fmdl::ops::merge::POSITION_TOLERANCE` on every translation and rotation
/// component and agreeing on its parent by the FMDL merge's shared-bone rule. Any other
/// disagreement is `skl_merge_conflict`, naming its two parts as the findings on the model
/// folder `folder` name them.
fn merged_skeleton(
    parts: &mut [Part],
    body_skeleton: &[u8],
    folder: &ScopePath,
) -> Result<Option<Vec<u8>>, TaskFailure> {
    let skeletons: Vec<Option<Vec<u8>>> =
        parts.iter_mut().map(|part| part.skeleton.take()).collect();
    if skeletons.iter().all(Option::is_none) {
        return Ok(None);
    }
    let resolved: Vec<&[u8]> = skeletons
        .iter()
        .map(|skeleton| skeleton.as_deref().unwrap_or(body_skeleton))
        .collect();
    if resolved.windows(2).all(|pair| pair[0] == pair[1]) {
        return Ok(Some(resolved[0].to_vec()));
    }
    let names = part_names(parts.iter().map(|part| &part.path), folder);
    Ok(Some(merge_skeletons(&resolved, &names)?))
}

/// The skeletons `skeletons` merged by bone name (`merged_skeleton`): the bones of each in
/// turn, a bone's first listing kept with its parent remapped by name, so the merged
/// skeleton holds every bone any of them lists. A bone two of them list must differ by less
/// than `fmdl::ops::merge::POSITION_TOLERANCE` on every translation and rotation component,
/// and their parents must be named alike or one a root. A root against a parent keeps the
/// parented listing, its parent and its transform, as the FMDL merge's shared-bone rule
/// takes the parented part's parent and positions; two different parent names are
/// `skl_merge_conflict`. A conflict names the part whose listing was kept and the one that
/// differs from it, `names` holding each skeleton's. A skeleton that does not read fails the
/// task as a model that does not. The result is written by `SklFile::new` and its writer.
fn merge_skeletons(skeletons: &[&[u8]], names: &[String]) -> Result<Vec<u8>, TaskFailure> {
    let mut files = Vec::with_capacity(skeletons.len());
    for bytes in skeletons {
        files.push(SklFile::read(bytes)?);
    }
    // The merged bones in first-seen order: each entry's (file, bone) of the listing kept
    // and the parent name the listings agree on.
    let mut order: Vec<(usize, usize)> = Vec::new();
    let mut indices: HashMap<&str, usize> = HashMap::new();
    let mut parents: Vec<Option<String>> = Vec::new();
    for (file_index, file) in files.iter().enumerate() {
        for (bone_index, bone) in file.bones.iter().enumerate() {
            let parent_name = || bone.parent.map(|parent| file.bones[parent].name.as_str());
            match indices.get(bone.name.as_str()) {
                Some(&merged) => {
                    let (first_file, first_bone) = order[merged];
                    let first = &files[first_file].bones[first_bone];
                    let conflict = || skeleton_conflict(&[&names[first_file], &names[file_index]]);
                    let transforms_agree = first
                        .translation
                        .iter()
                        .zip(bone.translation.iter())
                        .chain(
                            first
                                .rotation
                                .iter()
                                .flatten()
                                .zip(bone.rotation.iter().flatten()),
                        )
                        .all(|(a, b)| (a - b).abs() < POSITION_TOLERANCE);
                    if !transforms_agree {
                        return Err(conflict());
                    }
                    match (parents[merged].as_deref(), parent_name()) {
                        (a, b) if a == b => {}
                        (None, Some(name)) => {
                            parents[merged] = Some(name.to_owned());
                            order[merged] = (file_index, bone_index);
                        }
                        (Some(_), None) => {}
                        _ => return Err(conflict()),
                    }
                }
                None => {
                    indices.insert(bone.name.as_str(), order.len());
                    order.push((file_index, bone_index));
                    parents.push(parent_name().map(str::to_owned));
                }
            }
        }
    }
    let bones = order
        .iter()
        .enumerate()
        .map(|(merged, &(file_index, bone_index))| {
            let source = &files[file_index].bones[bone_index];
            SklBone {
                name: source.name.clone(),
                parent: parents[merged].as_ref().map(|name| indices[name.as_str()]),
                rotation: source.rotation,
                translation: source.translation,
            }
        })
        .collect();
    Ok(SklFile::new(bones).write())
}

/// `skl_merge_conflict` for skeletons that disagree, `parts` naming the models they belong to:
/// two parts of one output model, or one model with two skeletons.
fn skeleton_conflict(parts: &[&str]) -> TaskFailure {
    TaskFailure {
        code: Code::SklMergeConflict,
        context: vec![
            ("skeleton", "differs".to_owned()),
            ("parts", parts.join(", ")),
        ],
    }
}

/// Converts `part`, a model that the task's findings name `model`, for the Fox target: a
/// `.model`, with `materials`, those of the `.mtl` its search found, becomes an FMDL
/// (`conversion::model_for_fox`); an FMDL (`materials` `None`) is packed as it is unless the
/// pre-check finds it posed off the version's skeleton, when it is moved onto it
/// (`conversion::fmdl_for_fox`). The skeleton the conversion writes takes the path a member's
/// `.skl` of the part's stem would: beside one, they are two skeletons of the part, one when
/// they are equal, and an FMDL moved off the pose its `.skl` describes drops that `.skl` for
/// the conversion's. A part of `owner` under a name with no skeleton slot keeps none, with no
/// `skl_no_slot` finding: the member authored no file. What the conversion reports goes to
/// `findings` only when the task builds `owner`, its `package`: the gloves task converts a
/// hand-split face part again, for its hands, and that is the face's to tell. A conversion
/// that fails, or whose FMDL the game cannot load, fails the task.
fn convert_part(
    part: &mut Part,
    model: &str,
    materials: Option<SourceMaterials>,
    owner: ModelPackage,
    package: ModelPackage,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
) -> Result<(), TaskFailure> {
    let mut reported = Vec::new();
    match materials {
        Some(materials) => {
            let converted = model_for_fox(
                model,
                &part.bytes,
                materials,
                ctx,
                &mut reported,
                ConvertedMaterials::Converted,
            )?;
            part.bytes = converted.model;
            part.skeleton = match (converted.skeleton, part.skeleton.take()) {
                (Some(converted), Some(member)) if converted != member => {
                    return Err(skeleton_conflict(&[model]));
                }
                (converted, member) => member.or(converted),
            };
        }
        None => {
            // An export FMDL may spell its Common directories short: read them as
            // their long forms first, so the conversion, the hand split and the
            // path pointing all see the long form alone; a kit stand-in's file name
            // is read in the game's spelling in the same pass, so those rules see
            // `dummy_kit` alone. One that does not read
            // reaches the conversion's `model_conversion_failed` as it is.
            if let Ok(mut file) = FmdlFile::read(&part.bytes)
                && let Ok(changed) = rewrite_texture_paths(&mut file, |path| {
                    path.directory = paths::export_fmdl_directory(&path.directory);
                    if let Some(game_name) = paths::kit_stand_in_game_name(&path.file_name) {
                        path.file_name = game_name;
                    }
                })
                && changed > 0
            {
                part.bytes = file.write();
            }
            let skeleton = part.skeleton.as_deref();
            if let Some(converted) = fmdl_for_fox(model, &part.bytes, skeleton, ctx, &mut reported)?
            {
                part.bytes = converted.model;
                part.skeleton = converted.skeleton;
            }
        }
    }
    // A member's own `.skl` of a slotless role never gets here (`PlayerFile::SlotlessSkeleton`,
    // reported by validation and never read): only a conversion's can.
    if skeleton_slot(owner, part.name).is_none() {
        part.skeleton = None;
    }
    if owner == package {
        findings.extend(reported);
    }
    Ok(())
}

/// The parts `part`, a model of the folder's that its task's findings name `model`
/// (`deep::named_on_folder`), gives `package`: the part itself, or, when it is a hand-split
/// face part (`hand_split`; one named as gloves has the hair's role, `ModelFolder::roles`),
/// what the hand auto-split leaves the package (`spec/model_conversion/hand_split.md` "Pipeline
/// integration"). The face keeps the body, under the part's name and path, so it pairs the
/// part's skeleton, and is told so by
/// `model_hand_split` naming the model and the gloves made; a body left with no face (a model
/// that was all hand) is no part at all. The gloves get a `glove_l` and a `glove_r` part, for
/// each hand the model has, with the part's path and textures and no skeleton, merged with any
/// authored glove of that name like any other part. A model the split cannot read or write
/// fails the task with `model_conversion_failed`.
fn parts_of(
    part: Part,
    model: &str,
    hand_split: bool,
    package: ModelPackage,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
) -> Result<Vec<Part>, TaskFailure> {
    if !hand_split {
        return Ok(vec![part]);
    }
    let split = {
        // The split's model, its IR and its written parts, charged at the source's size, an
        // estimate of each form, while they are built.
        let _split_charge = ctx.budget.charge(part.bytes.len());
        split_fmdl(&part.bytes).map_err(|error| failed(model, error))?
    };
    let gloves = [("glove_l", split.glove_l), ("glove_r", split.glove_r)];
    match package {
        ModelPackage::Face => {
            let made: Vec<&str> = gloves
                .iter()
                .filter(|(_, bytes)| bytes.is_some())
                .map(|(name, _)| *name)
                .collect();
            findings.push((
                Code::ModelHandSplit,
                vec![("model", model.to_owned()), ("gloves", made.join(", "))],
            ));
            Ok(split
                .body
                .map(|bytes| Part { bytes, ..part })
                .into_iter()
                .collect())
        }
        ModelPackage::Gloves => Ok(gloves
            .into_iter()
            .filter_map(|(name, bytes)| {
                Some(Part {
                    name,
                    path: part.path.clone(),
                    source: part.source.clone(),
                    references_from: part.references_from.clone(),
                    bytes: bytes?,
                    from_pre_fox: part.from_pre_fox,
                    skeleton: None,
                    textures: part.textures,
                })
            })
            .collect()),
        ModelPackage::Boots => {
            unreachable!("only the face and gloves tasks read a hand-split part (`package`)")
        }
    }
}

/// An FMDL after the hand auto-split, each part written back as an FMDL.
struct SplitFmdl {
    /// The model without its hands; `None` when no face is left.
    body: Option<Vec<u8>>,
    /// The left hand, when the model weighs vertices on an `skh_*_l` bone.
    glove_l: Option<Vec<u8>>,
    /// The right hand, when the model weighs vertices on an `skh_*_r` bone.
    glove_r: Option<Vec<u8>>,
}

/// The FMDL `bytes` split at the wrists (`model_convert`'s `split_by_skeleton_group`), through
/// `model_convert`'s IR and back.
fn split_fmdl(bytes: &[u8]) -> anyhow::Result<SplitFmdl> {
    let model = Model::from_file(&FmdlFile::read(bytes)?)?;
    // Imported without the paired `.skl`: measured, the round trip then keeps the FMDL's own
    // bone table, which is what the split keeps. The import's and the export's loss findings
    // are dropped unreported: the round trip stays in one engine's format, so no
    // `conversion::convert` runs whose `reported` maps `model_convert`'s codes, and the only
    // one measured was the dropped bone-matrix block, which no community FMDL carries.
    let ir = fmdl_to_ir(&model, None)?.model;
    let split = split_by_skeleton_group(&ir);
    // The export's own `.skl`, for bones the game's template lacks, is not packed: the body
    // keeps the part's paired skeleton, and a glove has no skeleton slot.
    let write = |part: &CanonicalModel| -> anyhow::Result<Vec<u8>> {
        Ok(ir_to_fmdl(part)?.model.to_file()?.write())
    };
    let body = if split.body.meshes.is_empty() {
        None
    } else {
        Some(write(&split.body)?)
    };
    Ok(SplitFmdl {
        body,
        glove_l: split.glove_l.as_ref().map(write).transpose()?,
        glove_r: split.glove_r.as_ref().map(write).transpose()?,
    })
}

/// Points `path`, one texture reference of a part, at where its texture is: the first of
/// `places`, each the textures packed in a directory for the part in lookup order
/// (`texture_lookup::TexturePlace`), that holds its stem — the places filing each kit set's
/// member under its set's `kitN` key too, so a `kitN` reference finds a member and a `kitF`
/// name none — gives the directory, with that texture's own subdirectory
/// below it (`jessie/`). Else a path into the team's pre-Fox
/// Common folder
/// (`team_common_folder/` or `model/character/uniform/common/team_folder/`, how a member's
/// pre-Fox `.mtl` names a texture of
/// `Common/`), read as the deep pass reads it (`user_face_xml::reference`), is pointed at the
/// team's Fox Common output at its subdirectory below `Common/` (`common_home` for a direct
/// one, its `jessie/` subdirectory for `jessie/skin`), whether or not the export holds it
/// there. A file directly below `common_folder/`, the game's own, keeps the long
/// form `model/character/uniform/common/`, a short `common_folder/` respelled to it. Any
/// other path keeps its directory, a team named in it as `000` or `team_folder` replaced by
/// `team_segment`.
/// The file name is never changed: the game itself respells a reference for the kit picked.
/// Whether the texture is supplied is `check`'s finding, not decided here.
fn point_texture(
    path: &mut TexturePath,
    places: &[(&TexturePlace, &TextureDirectory)],
    common_home: &TextureDirectory,
    team_segment: &str,
) {
    let stem = file_stem(&path.file_name);
    let key = vtree::fold_name(stem);
    let place = places.iter().find_map(|(textures, directory)| {
        let below = textures.get(&key).map(String::as_str)?;
        Some(directory.of(texture_lookup::split(below).0))
    });
    let directory = match place {
        Some(directory) => Some(directory),
        None => {
            let written = format!("{}{}", path.directory, path.file_name);
            match reference(&written) {
                Reference::Common { file_name } => {
                    let (subdirectory, _) = texture_lookup::split(&file_name);
                    Some(common_home.of(subdirectory))
                }
                // The game's own file, its short `common_folder/` spelling written as the
                // long one.
                Reference::GameCommon(_) => Some(UNIFORM_COMMON.to_owned()),
                Reference::Local(_) | Reference::CommonInvalid | Reference::Unchecked(_) => None,
            }
        }
    };
    path.directory = directory.unwrap_or_else(|| team_directory(&path.directory, team_segment));
}

/// Replaces the pictures of PES 15 to 17's own that `file`, a `.model` converted, still names once
/// the export's have been looked for (`point_texture`): PES 18 to 21 have no file at those paths.
/// The eyelashes' picture, known by its stem in any letter case, has a counterpart there, laid out
/// alike. A normal or specular map has none, since one of the same name can be drawn for another
/// model, and gives way to the game's neutral one. A kit stand-in keeps its path: the games' modded
/// programs replace it.
fn replace_game_pictures(file: &mut FmdlFile) -> Result<(), FmdlError> {
    let is_pre_fox = |directory: &str| after_prefix(directory, "model/").is_some();
    if !texture_paths(file)?
        .iter()
        .any(|path| is_pre_fox(&path.directory))
    {
        return Ok(());
    }
    let mut model = Model::from_file(file)?;
    for material in &mut model.materials {
        for (sampler, texture) in &mut material.textures {
            if !is_pre_fox(&texture.directory) || paths::is_old_kit_stand_in(&texture.file_name) {
                continue;
            }
            let replacement = match sampler.as_str() {
                "NormalMap_Tex_NRM" => "dummy_nrm.dds",
                "SpecularMap_Tex_LIN" => "dummy_srm.dds",
                _ if vtree::fold_name(file_stem(&texture.file_name)) == "face_eyelash" => {
                    "face_eyelash_alp.dds"
                }
                _ => continue,
            };
            texture.file_name = replacement.to_owned();
            texture.directory = format!("{}sourceimages/", paths::FOX_COMMON_DIRECTORY);
        }
    }
    *file = model.to_file()?;
    Ok(())
}

/// `directory` with its team's folder segment replaced by `team_segment` (`/714/`): `000`,
/// the spelling the game's own models name the team by, which a member's FMDL can carry
/// (the deep pass refuses a `000` below the game's Fox common directory alone,
/// `fmdl_common_path_invalid`), or `team_folder` in any letter case, the
/// Studio spelling. Any other segment stays as it is.
fn team_directory(directory: &str, team_segment: &str) -> String {
    let id = team_segment.trim_matches('/');
    directory
        .replace("/000/", team_segment)
        .split('/')
        .map(|segment| {
            if segment.eq_ignore_ascii_case("team_folder") {
                id
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Points `path`, a texture reference naming a path below its file's folder
/// (`texture_lookup::path_below`), at the texture of the first of `places` holding its stem
/// (`TextureFolders::at`: the folder that path names, its textures then its links, each with
/// the directory its home names it by). With none it is left as
/// written: such a path resolves there alone (`spec/model_format.md` "Stem-based texture
/// references"), and whether one sits there is `check`'s finding.
fn point_texture_below(path: &mut TexturePath, places: &[(&TexturePlace, &TextureDirectory)]) {
    let stem = file_stem(&path.file_name);
    let found = places.iter().find_map(|(place, directory)| {
        let below = place.get(&vtree::fold_name(stem)).map(String::as_str)?;
        Some((directory, below))
    });
    let Some((directory, below)) = found else {
        return;
    };
    path.directory = directory.of(texture_lookup::split(below).0);
}

/// `parts`, several models resolving to one allowed name with their texture paths rewritten,
/// merged into one FMDL in the given order, `names` naming each as the task's other findings
/// name it (`named_on_folder`), `from_pre_fox` saying which come from a `.model`.
fn merge_parts(
    parts: &[FmdlFile],
    names: &[String],
    from_pre_fox: &[bool],
) -> Result<FmdlFile, TaskFailure> {
    let mut models = parts
        .iter()
        .map(Model::from_file)
        .collect::<Result<Vec<Model>, fmdl::FmdlError>>()?;
    separate_materials(&mut models, from_pre_fox);
    let merged = merge(&models).map_err(|error| merge_failure(error, names))?;
    Ok(merged.to_file()?)
}

/// Renames each material of a part from a `.model` (`from_pre_fox`) whose name another part
/// defines differently: `skin` becomes `skin_2`, or the first number after it whose name is free
/// or defined alike. The games that read `.model` files draw each with its own `.mtl`, so two of
/// a folder's `.mtl` files may well name different materials alike. A member's FMDL keeps its
/// names, taken before any `.model`'s: two that disagree are the merge's
/// `merge_material_conflict`.
fn separate_materials(models: &mut [Model], from_pre_fox: &[bool]) {
    let mut defined: HashMap<String, MaterialInstance> = HashMap::new();
    for (model, _) in models
        .iter()
        .zip(from_pre_fox)
        .filter(|(_, pre_fox)| !**pre_fox)
    {
        for material in &model.materials {
            defined.insert(material.name.clone(), material.clone());
        }
    }
    for (model, _) in models
        .iter_mut()
        .zip(from_pre_fox)
        .filter(|(_, pre_fox)| **pre_fox)
    {
        for material in &mut model.materials {
            let own_name = material.name.clone();
            let mut number = 2;
            while defined
                .get(&material.name)
                .is_some_and(|other| other != material)
            {
                material.name = format!("{own_name}_{number}");
                number += 1;
            }
            defined.insert(material.name.clone(), material.clone());
        }
    }
}

/// The task failure `error` is, its `parts` context naming the models `merge` was given at
/// the positions the error carries, joined with `, ` in its order.
fn merge_failure(error: MergeError, parts: &[String]) -> TaskFailure {
    let pair = |positions| disagreeing_parts(parts, positions);
    match error {
        MergeError::MaterialConflict { name, parts } => TaskFailure {
            code: Code::MergeMaterialConflict,
            context: vec![("material", name), ("parts", pair(parts))],
        },
        MergeError::SkeletonConflict { name, parts } => TaskFailure {
            code: Code::SklMergeConflict,
            context: vec![("bone", name), ("parts", pair(parts))],
        },
        MergeError::DuplicateBoneName { name, part } => TaskFailure {
            code: Code::SklMergeConflict,
            context: vec![("bone", name), ("parts", parts[part].clone())],
        },
        // Not a disagreement between the parts a member resolves by name: a part that
        // fails validation.
        MergeError::Other(_) => TaskFailure::from(anyhow::Error::from(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Team 714's Common texture directory.
    const COMMON_714: &str = "/Assets/pes16/model/character/common/714/sourceimages/";

    /// The place `TextureFolders::insert` files the textures `below` under `directory`
    /// (`""` for textures directly in the folder, `jessie` for `jessie/skin`).
    fn place(directory: &str, below: &[&str]) -> TexturePlace {
        let mut folders = TextureFolders::default();
        for &below in below {
            folders.insert(true, below);
        }
        folders
            .folder(directory)
            .into_iter()
            .next()
            .map_or_else(TexturePlace::default, |(place, _)| place.clone())
    }

    /// The directory `point_texture` gives the path `file_name` in the game's team
    /// `team_folder`
    /// folder for team 792, the part's own stems being `own`, going to `/home/`, and its
    /// linked stems `linked`, going to `/common/`; asserts the file name is kept.
    fn pointed_between(file_name: &str, own: &[&str], linked: &[&str]) -> String {
        let mut path = TexturePath {
            file_name: file_name.to_owned(),
            directory: "/Assets/pes16/model/character/common/team_folder/sourceimages/".to_owned(),
        };
        let (own, linked) = (place("", own), place("", linked));
        let (home, common) = (plain("/home/"), plain("/common/"));
        point_texture(
            &mut path,
            &[(&own, &home), (&linked, &common)],
            &common,
            "/792/",
        );
        assert_eq!(path.file_name, file_name);
        path.directory
    }

    /// The directory `point_texture` gives `file_name` in `directory` for team 714, the part's
    /// own stems being `own`, going to `/home/`; a pre-Fox Common path goes to `/common/`.
    fn pointed_from(directory: &str, file_name: &str, own: &[&str]) -> String {
        let mut path = TexturePath {
            file_name: file_name.to_owned(),
            directory: directory.to_owned(),
        };
        let own = place("", own);
        point_texture(
            &mut path,
            &[(&own, &plain("/home/"))],
            &plain("/common/"),
            "/714/",
        );
        assert_eq!(path.file_name, file_name);
        path.directory
    }

    /// The directory `directory`, below which a subdirectory follows directly.
    fn plain(directory: &str) -> TextureDirectory {
        TextureDirectory::plain(directory.to_owned())
    }

    #[test]
    fn a_pre_fox_common_path_goes_to_the_common_directory() {
        let pre_fox = "model/character/uniform/common/team_folder/";
        // `team_folder` in any letter case, and its short form, as a member's pre-Fox
        // `.mtl` spells the team's Common, and a kit reference.
        for segment in ["team_folder", "Team_Folder"] {
            let directory = format!("model/character/uniform/common/{segment}/");
            assert_eq!(
                pointed_from(&directory, "shirt.dds", &[]),
                "/common/",
                "{segment}"
            );
        }
        assert_eq!(
            pointed_from("team_common_folder/", "shirt.dds", &[]),
            "/common/"
        );
        assert_eq!(pointed_from(pre_fox, "pants_kitN.dds", &[]), "/common/");
        // The folder's own texture of the stem comes first, as for any path.
        assert_eq!(pointed_from(pre_fox, "shirt.dds", &["shirt"]), "/home/");
        // Only a pre-Fox Common path reaches `Common/`: a `./` path or a Fox path of the
        // game's own does not. One below a directory of the team's folder is a `Common/`
        // subfolder path, at its subdirectory of the Fox output.
        for directory in ["./", "/Assets/pes16/model/character/common/sourceimages/"] {
            assert_eq!(
                pointed_from(directory, "shirt.dds", &[]),
                directory,
                "{directory}"
            );
        }
        assert_eq!(
            pointed_from(
                "model/character/uniform/common/team_folder/05 - A/",
                "shirt.dds",
                &[]
            ),
            "/common/05 - A/"
        );
    }

    #[test]
    fn a_game_file_directly_below_common_keeps_the_long_form_in_either_spelling() {
        // The game's own file, not looked up in `Common/` even when it holds the stem; the
        // short form is written as the long one, which the long form already is.
        for directory in ["common_folder/", "model/character/uniform/common/"] {
            assert_eq!(
                pointed_from(directory, "uni_pattern_nrm00.dds", &[]),
                "model/character/uniform/common/",
                "{directory}"
            );
        }
    }

    /// The directory `point_texture` gives `skin.dds` in the Common path `directory` for team
    /// 714, the part holding no texture of its own.
    fn pointed_common(directory: &str) -> String {
        let mut path = TexturePath {
            file_name: "skin.dds".to_owned(),
            directory: directory.to_owned(),
        };
        point_texture(
            &mut path,
            &[],
            &paths::common_home(Engine::Fox, 714),
            "/714/",
        );
        path.directory
    }

    #[test]
    fn a_common_path_is_pointed_at_the_fox_common_output() {
        let jessie = "/Assets/pes16/model/character/common/714/jessie/sourceimages/";
        // A subfolder's path is pointed at its subdirectory of the team's Common output.
        for (directory, expected) in [
            ("model/character/uniform/common/team_folder/", COMMON_714),
            ("model/character/uniform/common/team_folder/jessie/", jessie),
            ("team_common_folder/jessie/", jessie),
        ] {
            assert_eq!(pointed_common(directory), expected, "{directory}");
        }
        // An FMDL's own texture table names the team `team_folder` too (in any letter
        // case) beside the game's own `000`: each becomes the team's segment, so the
        // path is the team's Common output's.
        for segment in ["team_folder", "Team_Folder", "000"] {
            let directory = format!("/Assets/pes16/model/character/common/{segment}/sourceimages/");
            assert_eq!(pointed_common(&directory), COMMON_714, "{segment}");
        }
    }

    /// `pointed_between` with the part's own stems `stems` and no linked stem.
    fn pointed(file_name: &str, stems: &[&str]) -> String {
        pointed_between(file_name, stems, &[])
    }

    #[test]
    fn a_stem_goes_to_the_first_place_holding_it_and_a_linked_one_to_the_common_directory() {
        let own = ["skin"];
        let linked = ["hair", "pants_kit2"];
        let game = "/Assets/pes16/model/character/common/792/sourceimages/";
        assert_eq!(pointed_between("skin.dds", &own, &linked), "/home/");
        assert_eq!(pointed_between("hair.dds", &own, &linked), "/common/");
        // Kit references resolve in each place by the variants that place holds.
        assert_eq!(pointed_between("pants_kitN.dds", &own, &linked), "/common/");
        assert_eq!(
            pointed_between("pants_kitN.dds", &["pants_kit1"], &linked),
            "/home/"
        );
        assert_eq!(pointed_between("other.dds", &own, &linked), game);
        // A stem held in both places goes to the first.
        assert_eq!(pointed_between("hair.dds", &["hair"], &linked), "/home/");
    }

    /// Slot 05's texture home for team 714 on Fox, as a model names it.
    fn home_714_05() -> TextureDirectory {
        paths::TextureHome::PlayerCommon {
            folder_name: "05 - A".to_owned(),
        }
        .directory(Engine::Fox, 714)
    }

    #[test]
    fn a_subfolder_s_texture_is_pointed_at_its_own_directory_below_the_home() {
        let home = home_714_05();
        let pointed = |file_name: &str, below: &[&str]| {
            let mut path = TexturePath {
                file_name: file_name.to_owned(),
                directory: "/Assets/pes16/model/character/common/team_folder/sourceimages/"
                    .to_owned(),
            };
            let directory = below
                .first()
                .map_or("", |below| texture_lookup::split(below).0);
            point_texture(
                &mut path,
                &[(&place(directory, below), &home)],
                &plain("/common/"),
                "/714/",
            );
            path.directory
        };
        // The subdirectory sits before `sourceimages/`.
        assert_eq!(
            pointed("skin.dds", &["jessie/skin"]),
            "/Assets/pes16/model/character/common/714/05 - A/jessie/sourceimages/"
        );
        assert_eq!(
            pointed("pants_kitN.dds", &["jessie/body/pants_kit2"]),
            "/Assets/pes16/model/character/common/714/05 - A/jessie/body/sourceimages/"
        );
        assert_eq!(
            pointed("skin.dds", &["skin"]),
            "/Assets/pes16/model/character/common/714/05 - A/sourceimages/"
        );
    }

    #[test]
    fn a_path_below_the_file_s_folder_is_pointed_at_the_texture_there_or_left_as_written() {
        let home = home_714_05();
        let pointed = |file_name: &str, place: Option<&TexturePlace>| {
            let mut path = TexturePath {
                file_name: file_name.to_owned(),
                directory: "./textures/".to_owned(),
            };
            let places: Vec<(&TexturePlace, &TextureDirectory)> =
                place.map(|place| (place, &home)).into_iter().collect();
            point_texture_below(&mut path, &places);
            assert_eq!(path.file_name, file_name);
            path.directory
        };
        let textures = place("textures", &["textures/Skin", "textures/pants_kit2"]);
        let there = "/Assets/pes16/model/character/common/714/05 - A/textures/sourceimages/";
        assert_eq!(pointed("skin.dds", Some(&textures)), there);
        assert_eq!(pointed("pants_kitN.dds", Some(&textures)), there);
        // Nothing of its stem there, or no folder there: left as written.
        assert_eq!(pointed("hair.dds", Some(&textures)), "./textures/");
        assert_eq!(pointed("skin.dds", None), "./textures/");
    }

    #[test]
    fn a_path_naming_the_set_s_fallback_file_finds_nothing() {
        // `pants_kitF.dds` supplies the set's `kitN` reference, never a path naming the
        // `kitF` file itself, which is never a file under its own name.
        let game = "/Assets/pes16/model/character/common/792/sourceimages/";
        assert_eq!(pointed("pants_kitN.dds", &["pants_kitF"]), "/home/");
        assert_eq!(pointed("pants_kitF.dds", &["pants_kitF"]), game);
    }

    #[test]
    fn a_kit_reference_is_the_part_s_own_texture_when_a_variant_of_its_set_is() {
        let game = "/Assets/pes16/model/character/common/792/sourceimages/";
        assert_eq!(pointed("pants_kitN.dds", &["pants_kit2"]), "/home/");
        assert_eq!(pointed("shirt.dds", &["shirt", "pants_kit2"]), "/home/");
        // With no variant of its own set among the stems, it is any other path: one of the
        // game's own.
        assert_eq!(pointed("pants_kitN.dds", &[]), game);
        assert_eq!(
            pointed("pants_kitN.dds", &["socks_kit2", "pants", "pants_kitN_x"]),
            game
        );
        // The legacy `dummy_kit` holds no token: only its team folder is replaced.
        assert_eq!(pointed("dummy_kit.dds", &["pants_kit2"]), game);
    }

    use crate::templates::Templates;

    /// The model folder of `skeleton_part`'s parts.
    fn player_05() -> ScopePath {
        ScopePath::new("Players/05 - A").unwrap()
    }

    /// A part carrying only `skeleton`, for `merged_skeleton`'s tests.
    fn skeleton_part(skeleton: Option<Vec<u8>>) -> Part {
        Part {
            name: "boots",
            path: ScopePath::new("Players/05 - A/boots.fmdl").unwrap(),
            source: ScopePath::new("Players/05 - A").unwrap(),
            references_from: ScopePath::new("Players/05 - A/boots.fmdl").unwrap(),
            bytes: Vec::new(),
            from_pre_fox: false,
            skeleton,
            textures: PartTextures::Folder,
        }
    }

    /// A one- or two-bone `.skl` of `bones` (`name`, parent index, translation offset on the
    /// first component), written by `SklFile::new`.
    fn test_skeleton(bones: &[(&str, Option<usize>, f32)]) -> Vec<u8> {
        SklFile::new(
            bones
                .iter()
                .map(|&(name, parent, offset)| SklBone {
                    name: name.to_owned(),
                    parent,
                    rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                    translation: [offset, 0.0, 0.0],
                })
                .collect(),
        )
        .write()
    }

    #[test]
    fn no_part_bringing_a_skeleton_gives_none() {
        let templates = Templates::embedded();
        let mut parts = [skeleton_part(None), skeleton_part(None)];
        assert_eq!(
            merged_skeleton(&mut parts, templates.body_skeleton(), &player_05())
                .ok()
                .flatten(),
            None
        );
    }

    #[test]
    fn byte_identical_skeletons_give_those_bytes() {
        let templates = Templates::embedded();
        let mut skeleton = test_skeleton(&[("static", None, 0.0)]);
        // A tail our writer does not give, as some of Konami's files have: reading the
        // skeletons and writing them back would drop it.
        skeleton.extend([0; 4]);
        let mut parts = [
            skeleton_part(Some(skeleton.clone())),
            skeleton_part(Some(skeleton.clone())),
        ];
        assert_eq!(
            merged_skeleton(&mut parts, templates.body_skeleton(), &player_05())
                .ok()
                .flatten(),
            Some(skeleton)
        );
    }

    #[test]
    fn a_part_with_no_skeleton_counts_as_the_body_skeleton() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        let static_skl = test_skeleton(&[("static", None, 0.0)]);
        let mut parts = [skeleton_part(Some(static_skl)), skeleton_part(None)];
        let merged = merged_skeleton(&mut parts, body, &player_05())
            .ok()
            .flatten()
            .expect("a skeleton is merged");
        let merged = SklFile::read(&merged).unwrap();
        let names: Vec<&str> = merged.bones.iter().map(|bone| bone.name.as_str()).collect();
        assert!(names.contains(&"static"));
        let body = SklFile::read(body).unwrap();
        assert_eq!(merged.bones.len(), body.bones.len() + 1);
        for bone in &body.bones {
            assert!(names.contains(&bone.name.as_str()), "{}", bone.name);
        }
        // Every merged bone's parent, named: the merged file's parent indices are its own
        // (`static` comes first, so a copied source index would point one bone early), a
        // bone the body skeleton lacks being the root it was.
        for bone in &merged.bones {
            let expected = body
                .bones
                .iter()
                .find(|source| source.name == bone.name)
                .and_then(|source| bone_parent_name(&body, source));
            assert_eq!(bone_parent_name(&merged, bone), expected, "{}", bone.name);
        }
    }

    #[test]
    fn skeletons_disagreeing_at_or_past_the_tolerance_conflict() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        let pair = |offset: f32| {
            [
                skeleton_part(Some(test_skeleton(&[
                    ("root", None, 0.0),
                    ("shared", Some(0), 0.0),
                ]))),
                skeleton_part(Some(test_skeleton(&[
                    ("root", None, 0.0),
                    ("shared", Some(0), offset),
                ]))),
            ]
        };
        // `2.9e-3` apart is inside the tolerance the conversion's retargeting works at:
        // they merge.
        let mut parts = pair(2.9e-3);
        assert!(merged_skeleton(&mut parts, body, &player_05()).is_ok());
        // Exactly the tolerance apart is not less than it: a conflict too.
        let mut parts = pair(POSITION_TOLERANCE);
        let Err(failure) = merged_skeleton(&mut parts, body, &player_05()) else {
            panic!("skeletons exactly the tolerance apart must conflict")
        };
        assert_eq!(failure.code, Code::SklMergeConflict);
        // `3.1e-3` apart is a real difference: `skl_merge_conflict`.
        let mut parts = pair(3.1e-3);
        let Err(failure) = merged_skeleton(&mut parts, body, &player_05()) else {
            panic!("skeletons disagreeing past the tolerance must conflict")
        };
        assert_eq!(failure.code, Code::SklMergeConflict);
        assert!(
            failure
                .context
                .iter()
                .any(|(key, value)| *key == "skeleton" && value == "differs")
        );
    }

    #[test]
    fn only_a_pre_fox_part_s_material_takes_another_name_when_its_own_is_taken() {
        /// A part: whether it comes from a `.model`, and its materials' names and shaders.
        type PartMaterials<'a> = (bool, &'a [(&'a str, &'a str)]);
        // The parts, then the names their materials have after it, part by part.
        let cases: [(&[PartMaterials], &[&[&str]]); 8] = [
            (
                &[(true, &[("skin", "a")]), (true, &[("skin", "b")])],
                &[&["skin"], &["skin_2"]],
            ),
            // One definition stays one material, the renamed one's too.
            (
                &[
                    (true, &[("skin", "a")]),
                    (true, &[("skin", "b")]),
                    (true, &[("skin", "a")]),
                    (true, &[("skin", "b")]),
                    (true, &[("skin", "c")]),
                ],
                &[&["skin"], &["skin_2"], &["skin"], &["skin_2"], &["skin_3"]],
            ),
            // An FMDL keeps its names wherever it stands, and they are taken before any other's.
            (
                &[
                    (true, &[("skin", "a")]),
                    (false, &[("skin", "b"), ("skin_2", "b")]),
                ],
                &[&["skin_3"], &["skin", "skin_2"]],
            ),
            (
                &[(false, &[("skin", "a")]), (false, &[("skin", "b")])],
                &[&["skin"], &["skin"]],
            ),
            (
                &[
                    (false, &[("skin", "a")]),
                    (false, &[("hair", "a")]),
                    (true, &[("hair", "b")]),
                ],
                &[&["skin"], &["hair"], &["hair_2"]],
            ),
            // One defined as the FMDL's stays one material with it.
            (
                &[(false, &[("skin", "a")]), (true, &[("skin", "a")])],
                &[&["skin"], &["skin"]],
            ),
            // The new name is one that a later material of the same part had.
            (
                &[
                    (true, &[("skin", "a")]),
                    (true, &[("skin", "b"), ("skin_2", "c")]),
                ],
                &[&["skin"], &["skin_2", "skin_2_2"]],
            ),
            (
                &[(true, &[("skin", "a")]), (true, &[("hair", "b")])],
                &[&["skin"], &["hair"]],
            ),
        ];
        for (parts, named) in cases {
            let mut models: Vec<Model> = parts
                .iter()
                .map(|(_, materials)| Model {
                    bones: Vec::new(),
                    materials: materials
                        .iter()
                        .map(|&(name, shader)| MaterialInstance {
                            name: name.to_owned(),
                            shader: shader.to_owned(),
                            technique: String::new(),
                            textures: Vec::new(),
                            parameters: Vec::new(),
                        })
                        .collect(),
                    meshes: Vec::new(),
                    mesh_groups: Vec::new(),
                    extensions: fmdl::Extensions::default(),
                    bone_matrices: None,
                })
                .collect();
            let from_pre_fox: Vec<bool> = parts.iter().map(|&(pre_fox, _)| pre_fox).collect();
            separate_materials(&mut models, &from_pre_fox);
            let names: Vec<Vec<&str>> = models
                .iter()
                .map(|model| model.materials.iter().map(|m| m.name.as_str()).collect())
                .collect();
            assert_eq!(names, named, "{parts:?}");
        }
    }

    #[test]
    fn a_skeleton_conflict_names_the_two_parts_that_disagree() {
        let templates = Templates::embedded();
        // The first part's skeleton lists no `shared` bone, on which the others disagree.
        let mut parts = [
            ("a_boots", [("root", None, 0.0)]),
            ("b_boots", [("shared", None, 0.0)]),
            ("c_boots", [("shared", None, 1.0)]),
        ]
        .map(|(stem, bones)| Part {
            path: ScopePath::new(&format!("Players/05 - A/{stem}.fmdl")).unwrap(),
            ..skeleton_part(Some(test_skeleton(&bones)))
        });
        let body = templates.body_skeleton();
        let Err(failure) = merged_skeleton(&mut parts, body, &player_05()) else {
            panic!("two of the skeletons disagree")
        };
        assert_eq!(
            failure.context,
            [
                ("skeleton", "differs".to_owned()),
                ("parts", "b_boots.fmdl, c_boots.fmdl".to_owned())
            ]
        );
    }

    /// The parent name of `bone` in `file`, `None` for a root.
    fn bone_parent_name<'a>(file: &'a SklFile, bone: &SklBone) -> Option<&'a str> {
        bone.parent.map(|parent| file.bones[parent].name.as_str())
    }

    /// The merged skeleton's bone `name`'s parent name.
    fn merged_parent_name(merged: &[u8], name: &str) -> Option<String> {
        let file = SklFile::read(merged).unwrap();
        let bone = file
            .bones
            .iter()
            .find(|bone| bone.name == name)
            .expect("the merged skeleton holds the bone");
        bone_parent_name(&file, bone).map(str::to_owned)
    }

    // A bone one skeleton leaves a root and the other parents merges, in either order, the
    // merged bone's parent and transform the parented one's — the FMDL merge's shared-bone
    // rule. The two transforms differ inside the tolerance, so which one is kept shows.
    #[test]
    fn a_root_against_a_parented_bone_merges_taking_the_parented_parent_and_transform() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        let root_only = test_skeleton(&[("shared", None, 0.0)]);
        let parented = test_skeleton(&[("root", None, 0.0), ("shared", Some(0), 1e-3)]);
        for (first, second) in [(root_only.clone(), parented.clone()), (parented, root_only)] {
            let mut parts = [skeleton_part(Some(first)), skeleton_part(Some(second))];
            let merged = merged_skeleton(&mut parts, body, &player_05())
                .ok()
                .flatten()
                .expect("a skeleton is merged");
            assert_eq!(
                merged_parent_name(&merged, "shared").as_deref(),
                Some("root")
            );
            let file = SklFile::read(&merged).unwrap();
            let shared = file
                .bones
                .iter()
                .find(|bone| bone.name == "shared")
                .unwrap();
            assert_eq!(shared.translation, [1e-3, 0.0, 0.0]);
        }
    }

    // Two different parent names for one bone are `skl_merge_conflict`.
    #[test]
    fn skeletons_naming_different_parents_conflict() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        let first = test_skeleton(&[("root_a", None, 0.0), ("shared", Some(0), 0.0)]);
        let second = test_skeleton(&[("root_b", None, 0.0), ("shared", Some(0), 0.0)]);
        let mut parts = [skeleton_part(Some(first)), skeleton_part(Some(second))];
        let Err(failure) = merged_skeleton(&mut parts, body, &player_05()) else {
            panic!("skeletons naming different parents must conflict")
        };
        assert_eq!(failure.code, Code::SklMergeConflict);
    }

    /// A one-bone `.skl` of the root `shared`, its transform the identity but for `offset`
    /// added to `component`: 0 to 8 its rotation's, row by row, 9 to 11 its translation's.
    fn moved_skeleton(component: usize, offset: f32) -> Vec<u8> {
        let mut rotation = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut translation = [0.0; 3];
        if component < 9 {
            rotation[component / 3][component % 3] += offset;
        } else {
            translation[component - 9] = offset;
        }
        SklFile::new(vec![SklBone {
            name: "shared".to_owned(),
            parent: None,
            rotation,
            translation,
        }])
        .write()
    }

    // The tolerance covers each rotation and translation component alone: `2.9e-3` apart on
    // one merges, `3.1e-3` is `skl_merge_conflict`.
    #[test]
    fn skeletons_disagreeing_past_the_tolerance_on_any_component_conflict() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        for component in 0..12 {
            let pair = |offset: f32| {
                [
                    skeleton_part(Some(moved_skeleton(component, 0.0))),
                    skeleton_part(Some(moved_skeleton(component, offset))),
                ]
            };
            let mut parts = pair(2.9e-3);
            assert!(
                merged_skeleton(&mut parts, body, &player_05()).is_ok(),
                "component {component}"
            );
            let mut parts = pair(3.1e-3);
            let Err(failure) = merged_skeleton(&mut parts, body, &player_05()) else {
                panic!("component {component} past the tolerance must conflict")
            };
            assert_eq!(
                failure.code,
                Code::SklMergeConflict,
                "component {component}"
            );
        }
    }

    // A part whose skeleton is the body skeleton but for `sk_thigh_r`'s translation y
    // `1.855e-4` off — the pose a conversion from PES 16-17 leaves, inside the tolerance —
    // beside a part with none merges: the part with none counts as the body skeleton.
    #[test]
    fn a_skeleton_a_little_off_the_body_skeleton_merges() {
        let templates = Templates::embedded();
        let body = templates.body_skeleton();
        let mut skl = SklFile::read(body).unwrap();
        skl.bones
            .iter_mut()
            .find(|bone| bone.name == "sk_thigh_r")
            .expect("the body skeleton holds sk_thigh_r")
            .translation[1] += 1.855e-4;
        let mut parts = [skeleton_part(Some(skl.write())), skeleton_part(None)];
        assert!(merged_skeleton(&mut parts, body, &player_05()).is_ok());
    }
}

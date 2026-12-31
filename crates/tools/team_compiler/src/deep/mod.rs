//! The deep pass (`spec/team_compiler/pipeline.md` "2. Per-export serial steps", "Deep format
//! pass"): the checks only a file's contents can answer, run over the sanitized export the
//! structure pass leaves. What they find goes back to `aesthetics_export` as content findings,
//! which derive the sanitized export again, so a finding drops, cascades and passes through by
//! the structure pass's own rules.
//!
//! It checks what `compile` reads and nothing else: a file planning leaves unread has no
//! finding, which would drop what `compile` builds without it. This module reads every native
//! model (`.fmdl`, `.model`) and every `.mtl` of the player folders, the shared folders and
//! `Common/` that a task of the target reads, whatever the target version, since a model of
//! either format is a source for either target. The roles are read as planning reads them, so
//! it skips:
//!
//! - a model another of its stem beats (a `Common/` one is dropped with its winner);
//! - a model with no role, and a per-kit variant left out;
//! - for PES 2018 to 2021, a model its folder's own `face.xml` does not name, which is out of the
//!   export by then (`followed_xml`);
//! - a model or `.mtl` a pre-Fox source's own `face.xml` does not name;
//! - for PES 2018 to 2021, a file below a `Common/` subfolder no model folder's link reaches,
//!   and a `.mtl` no `.model` is converted with, a model folder's or a `Common/` one;
//! - a refs export's kits, logo, portraits, collars and root `colors.txt`.
//!
//! It reports what the format crates' checks find
//! (`spec/team_compiler/messages.md` "Model checks"), except the mesh limits of a model that is
//! converted (`file_outcome`): one finding per file and code, at the
//! severity the format crate gives it. An Error drops what holds the file and may pass
//! through; a Warning or an Info only informs. The far vertex, which both formats check, is
//! reported as `vertex_too_far_from_origin` and never passes through. A file that does not
//! parse is `model_broken` or `mtl_broken`.
//!
//! A `.model`, or a `.common` link to one, for which no `.mtl` is found (`mtl_search`) is
//! `model_mtl_not_found`, on PES 2018 to 2021 unless an `.fmdl` of its stem beats it. The folder
//! is dropped, `pass_through` or not. One whose
//! `.mtl` lacks a material that a mesh one can see uses is `model_material_undefined`, a Warning
//! naming those materials. Which `.mtl` each model pairs with, and those two findings, live in
//! `pairings`. glTF models are not read yet.
//!
//! It also checks every texture of those folders, of `Common/`, of the kits (but one the target
//! does not emit), every portrait and a refs export's `ref_marker.dds` from its header alone:
//! a file renamed from another format, a side under one block, and the size rules
//! of a kit's main texture, of a mipmapped Fox texture and of a portrait. A slot whose two
//! portraits, its player folder's and its `Portraits/` file, differ in bytes is
//! `portrait_conflict`, which skips the export. Two shared folders a player combines that hold
//! different textures at one path are `shared_texture_conflict`, which drops his folder. A logo source is the one texture decoded in
//! full: one that does not decode is `logo_file_invalid`.
//!
//! Each file directly in `Collars/` (planning takes no other) must be named for a stock
//! collar of the target version that a kit config can name, and no collar the suite holds
//! itself (`collar`); a collar model is then checked as any model, its Errors dropping the
//! file.
//!
//! For PES 2018 to 2021 a face folder's own `face.xml` is read first, on its own
//! (`followed_xml`), and the `.mtl` it names for a model is the one that model pairs with.
//!
//! For PES 2015 to 2017 it also reads a face folder's own `face.xml` (`user_face_xml`), a
//! player's or a shared face folder's, and reports its content checks. The xml then decides
//! which `.mtl` a model's `model_material_undefined` compares with: the one its entry names,
//! for the models it lists (a `Common/` model an entry names included), instead of the one the
//! search finds. A player folder holding its own `face.xml` and linking a shared face folder
//! is `xml_shared_face_conflict`: a face takes one xml.
//!
//! Last, it reads the small data files whole (`documents`): the face diff of each player
//! folder and shared face folder (`face_diff_invalid`, `xml_dif_conflict`), but on PES 2015
//! to 2017 not a `face_diff.bin` beside a member's `face.xml` holding a `<dif>`, which
//! replaces it; each kit's `config.toml` (`kit_config_invalid`), each player's `settings.toml`
//! (`settings_toml_invalid`) and `ingame_face.toml` (`ingame_face_toml_invalid`), and each kit's and a team export's root `colors.txt`, one
//! `color_entry_invalid` per line the file refuses (a referee export's is read by nothing).
//!
//! The model folders and `Common/`'s files are checked in parallel on the caller's rayon
//! pool, each worker reading and holding one file at a time, and the findings are collected
//! in file order (`content_findings`). Each model it parses (`.fmdl`, `.model`) is also asked,
//! on the same parse, whether the hand auto-split may take it apart, which planning needs.

pub(crate) mod collar;
mod documents;
mod followed_xml;
mod materials;
mod model;
mod pairings;
mod portrait;
mod shown_kit;
mod texture;

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use aesthetics_export::{
    ContentFinding, Disposition, FileDescriptor, FileKind, IssueScope, KitTextureSource, LogoFit,
    ModelFormat, PlayerFolder, SharedKind, SharedModelFolder, TEAM_COLORS,
    ValidatedAestheticsExport, common_link_target, legacy_kit_tokens,
};
use dds_convert::{Probe, SourceFormat, TextureRole, VramSize};
use pes_savefile::settings_toml::PlayerSettings;
use pes_version::{Engine, PesVersion};
use rayon::prelude::*;
use vtree::ScopePath;

use crate::bins::KIT_COLORS;
use crate::kit_variants::kit_lookup_keys;
use crate::messages::Code;
use crate::mip_levels;
use crate::mtl_search::XmlMaterials;
use crate::plan::EffectiveTeamKitFpc;
use crate::plan::common_texture_directories;
use crate::plan::roles::{
    FolderModels, ModelPackage, PlayerFile, TextureClaim, below_common, combined_folders,
    common_file, directory_stem, emits_kit_texture, file_stem, is_common_file,
    is_direct_root_folder_file, is_read_common_file, is_selected_common_model, is_user_face_xml,
    linked_common_files, named_package, part_source_models, player_file, role_position,
    texture_claims, texture_conflict, texture_format,
};
use crate::processing::{MAIN_LARGEST, SMALL_SIDE, texture_role};
use crate::reader::ContentSource;
use crate::templates;
use crate::texture_lookup::TexturePlace;
use crate::user_face_xml::{
    self, Child, FaceFiles, HAIR_MATERIAL, HAIR_MODELS, UserFaceXml, XmlError, XmlFinding,
    hair_file, loaded_by_name, names_file, reference, resolve,
};
use collar::collar_findings;
use documents::{colors_findings, face_diff_findings, kit_config_findings};
use materials::{HeldTextures, held_common, names_export_file, texture_findings};
pub(crate) use materials::{Supply, TextureSources, held_textures, supply};
use model::{MESH_LIMIT_CODES, MaterialRead, ModelKind, fired};
use pairings::{
    Pairing, material_finding, paired_models, pairings, searched_common_mtls, used_names,
};
use portrait::{folder_portrait, portrait_conflict, portrait_findings};
use shown_kit::shows_kit;
use texture::{SizeRule, signature_extension, texture_finding};

pub(crate) use documents::{JoinedSettings, joined_settings, version_clamped};
pub(crate) use followed_xml::{FollowedXmls, follow_xmls};
pub(crate) use model::{FAR_VERTEX_CODES, Fired, summed};

/// What the deep pass found in one export (`content_findings`).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct ContentPass {
    /// The content findings, in file order.
    pub(crate) findings: Vec<ContentFinding>,
    /// The export paths of the models it parsed (a player folder's, a shared folder's or a
    /// `Common/` one) that the hand auto-split may take apart, by their weights and whatever
    /// the target:
    ///
    /// - a model not named as gloves (`.fmdl`, `.model`) whose vertices carry a positive weight
    ///   on a hand-skeleton bone;
    /// - a `.model` named as gloves whose vertices carry such a weight and one on a body-only
    ///   bone (`model::ModelRead::body_only_weighted`).
    ///
    /// Planning decides which of them are split (`plan::ModelFolder::hand_split`). A file that
    /// does not parse is not among them.
    pub(crate) hand_weighted: BTreeSet<ScopePath>,
    /// The export paths of the FMDLs it parsed that hold a material of the `metal` family
    /// (`model::ModelRead::metal`), whatever the target, as `hand_weighted` is recorded:
    /// planning gives a player folder whose pre-Fox face converts one of them the template
    /// environment map (`plan::ModelFolder::environment_map`), and no Fox folder converts
    /// one. A file that does not parse is not among them.
    pub(crate) metal_models: BTreeSet<ScopePath>,
    /// The export path of each pre-Fox `.model` and `.mtl` it parsed, with its materials
    /// (`model::ModelRead::materials`), which a model's `model_material_undefined` compares and
    /// a `.mtl`'s texture lookup and `shows_kit` read. A file that does not parse is not among
    /// them.
    materials: BTreeMap<ScopePath, Vec<MaterialRead>>,
    /// The texture paths each FMDL it parsed has its meshes use, by export path
    /// (`model::ModelRead::used_textures`), which the texture-must-exist check
    /// (`model_textures::model_texture_messages`) looks up and `shows_kit` reads. A file that
    /// does not parse is not among them.
    pub(crate) used_textures: BTreeMap<ScopePath, Vec<fmdl::ops::paths::TexturePath>>,
    /// The export paths of the model folders, players' and shared, that show the team's kit
    /// (`shown_kit::shows_kit`), from which planning decides the star rating of a player whose
    /// body is hidden (`plan::patch::patch_team`).
    pub(crate) shows_kit: BTreeSet<ScopePath>,
    /// The export paths of the FMDLs it dropped on a PES 15-17 run because every mesh of them
    /// is hidden (`model_hidden_dropped`), which a `.common` link naming one is dropped with
    /// (`hidden_link_findings`).
    hidden_models: BTreeSet<ScopePath>,
    /// Each player folder's parsed `settings.toml` joined with its `ingame_face.toml`'s
    /// keys, by folder path, which planning resolves the compiled players' patch entries from.
    /// A folder holding neither file is not among them; a file that does not parse
    /// (`settings_toml_invalid`, the file dropped; `ingame_face_toml_invalid`, kept but
    /// ignored) contributes nothing of its own.
    pub(crate) settings: BTreeMap<ScopePath, PlayerSettings>,
    /// The player folders whose `settings.toml` or `ingame_face.toml` was refused, by
    /// folder path: an invalid settings file holds back the player's whole look, so the
    /// patch's entries for his players hold no `[appearance]`.
    pub(crate) settings_refused: BTreeSet<ScopePath>,
    /// Each file the pass read, by its export path, with its size in the game's video
    /// memory (`file_outcome`): a WESYS-wrapped file's declared unpacked length, which rests
    /// on no assumption, and a texture's size by [`dds_convert::vram_size`]. A file giving
    /// another texture its hand-made mip levels takes nothing, and that texture's size is never
    /// an assumed one. A file whose bytes give no size is not among them, and counts at its size
    /// on disk.
    pub(crate) vram: BTreeMap<ScopePath, VramSize>,
}

impl ContentPass {
    /// The pass of a file that gives `findings`, no weighted model and no material names.
    fn findings_only(findings: Vec<ContentFinding>) -> ContentPass {
        ContentPass {
            findings,
            ..ContentPass::default()
        }
    }

    /// The pass of a texture that level files give some of its levels, its size no longer an
    /// assumed one: a compile keeps none for it, so the size kept of the same picture without
    /// level files would take its place (`MadeSizes`).
    fn given_levels(mut self) -> ContentPass {
        for size in self.vram.values_mut() {
            size.assumed_dxt5 = None;
        }
        self
    }

    /// `other`'s findings after this pass's, and its weighted models, metal models, texture
    /// paths, folders showing the kit, settings and VRAM sizes with this pass's. Its material
    /// names and hidden models are not carried: they are read on a `Common/` file's own pass
    /// before it is appended, and on no merged pass.
    fn append(&mut self, other: ContentPass) {
        self.findings.extend(other.findings);
        self.hand_weighted.extend(other.hand_weighted);
        self.metal_models.extend(other.metal_models);
        self.used_textures.extend(other.used_textures);
        self.shows_kit.extend(other.shows_kit);
        self.settings.extend(other.settings);
        self.settings_refused.extend(other.settings_refused);
        self.vram.extend(other.vram);
    }
}

/// The `Common/` files the deep pass keeps, which a model's `.mtl` search looks among, with the
/// materials of those that are parsed pre-Fox models and material sets
/// (`ContentPass::materials`), the texture paths the FMDLs among them use, and the textures the
/// team's Common output will hold, which a pre-Fox `.mtl`'s Common path may name
/// (`materials::supply`).
#[derive(Debug, Default)]
struct KeptCommon {
    /// The kept files, in `Common/`'s order.
    files: Vec<FileDescriptor>,
    /// The materials of the pre-Fox models and material sets the initial filter kept, by
    /// export path. A `.mtl` the texture findings drop later leaves its materials here;
    /// they are read only through a pairing, which takes its `.mtl` from the kept files.
    materials: BTreeMap<ScopePath, Vec<MaterialRead>>,
    /// The texture paths the meshes of each kept FMDL use, by export path
    /// (`ContentPass::used_textures`).
    used_textures: BTreeMap<ScopePath, Vec<fmdl::ops::paths::TexturePath>>,
    /// The stems, folded, of the kept textures, which the export's Common textures task packs,
    /// each kit set's member under its set's `kitN` reference key too (`kit_lookup_keys`).
    texture_stems: BTreeSet<String>,
    /// The paths below `Common/` without their extensions, folded (`jessie/skin`), of the
    /// kept textures, each kit set's member under its set's `kitN` reference key too
    /// (`kit_lookup_keys`): on pre-Fox every one is packed at that path, on Fox the subfolder ones
    /// a link reaches are, so a Common path into a `Common/` subfolder resolves among them
    /// (`materials::supply`), on both engines.
    texture_belows: BTreeSet<String>,
    /// The paths below `Common/` without their extensions, folded (`hair`, `jessie/hair`), of
    /// the textures that the installed CPKs loaded before the run's hold in the team's Common
    /// output, each kit set's member under its set's `kitN` reference key too; `None` when
    /// that lookup cannot be made or the export has no team ID.
    installed: Option<BTreeSet<String>>,
    /// For a refs export, the referee template tree's files in the referees' Common output
    /// (`templates::referee_common_paths`), which a `face.xml` Common reference may name too
    /// (`FaceFiles::template_common`); empty for a team export.
    template_paths: Vec<String>,
}

impl KeptCommon {
    /// The materials of the parsed pre-Fox file at `path`: a folder's, among
    /// `folder_materials`, or a kept `Common/` one's; `None` for a file that did not parse.
    fn materials_of<'a>(
        &'a self,
        path: &ScopePath,
        folder_materials: &'a BTreeMap<ScopePath, Vec<MaterialRead>>,
    ) -> Option<&'a Vec<MaterialRead>> {
        folder_materials
            .get(path)
            .or_else(|| self.materials.get(path))
    }
}

/// The content findings of `export`, the sanitized export read from `content` and compiled for
/// `version`, with the models among its files that the hand auto-split may take apart and the
/// FMDLs among them holding a metal material (`ContentPass`). The
/// findings come in file order: each player folder's models, material sets and textures, then
/// its face diff, its portrait, its `settings.toml` and its `ingame_face.toml`; then each
/// shared folder's (faces with
/// their face diff, boots, gloves), then `Common/`'s, then each collar's (a file directly in
/// `Collars/`), then each `Portraits/` file with its slot's `portrait_conflict`, then each
/// kit's `config.toml`, `colors.txt` and textures, then the logo's, then the root
/// `colors.txt`'s; a refs export's collars, portraits, kits, logo and root `colors.txt` are
/// read by nothing and not checked. An Error on a folder's or a kit's file drops the folder;
/// one on a `Common/` file drops the file, and the cascade then drops the players linking it;
/// one on a collar, a portrait, a `settings.toml` or a logo file drops that file. A refused
/// `colors.txt` line is a Warning on the file, which drops nothing. `Common/`'s files are
/// checked before the folders, whose models' `.mtl` search sees only the ones the validation
/// report keeps, with `pass_through` as set, and whose models' materials are compared with
/// the kept ones' names (`KeptCommon`). A refs export's `face.xml` Common reference may also
/// name a file of the referee template tree's `common/999/`, which the refs CPK carries
/// (`templates::referee_common_paths`). `xml_materials` is what the `face.xml` files followed for
/// PES 2018 to 2021 name (`follow_xmls`), `export` being without the models they leave out.
///
/// It checks only what `compile` reads: not for PES 2018 to 2021 a file below a `Common/`
/// subfolder that no model folder's link reaches (`is_read_common_file`, `linked_common_files`), nor a
/// `Common/` model another of its stem beats (`is_selected_common_model`), which is dropped
/// with that winner instead (`drop_beaten_common_models`), nor for PES 2018 to 2021 a
/// `Common/` `.mtl` no model folder's pairing may read (`searched_common_mtls`), nor a kit
/// texture the target does not emit (`emits_kit_texture`), nor a folder's file
/// `folder_findings` leaves unread, each player folder's roles read as planning reads them
/// (`part_source_models`).
///
/// For PES 2015 to 2017 each `.mtl`'s texture paths are looked up (`materials`), and for PES
/// 2018 to 2021 those of each folder `.mtl` a selected `.model` pairs with, right after its own
/// findings, and of each `Common/` `.mtl` a model folder's link to a Common `.model` pairs
/// with, on that folder against `Common/`'s textures and `installed` (`folder_findings`), each
/// finding
/// keeping what holds the `.mtl`: a folder's against the
/// textures the folder holds, `Common/`'s and `installed`, the stems the installed CPKs loaded
/// before the run's hold in the team's Common output (`None` when that lookup cannot be made or
/// the export has no team ID); a shared face folder's against those of each player linking it,
/// who must all hold it; a kept `Common/` `.mtl`'s against `Common/`'s textures and
/// `installed`, its mesh-used materials being those the kept `Common/` models bind.
///
/// The player folders, the shared folders, the files of each folder and `Common/`'s files are
/// checked in parallel, on the rayon pool the caller runs this in; the rest in order. Every
/// file is read through `content` and each worker holds one file's bytes at a time, so at most
/// one file per worker thread is held (a slot's two portraits, or the textures claiming one path,
/// while they are compared). A solid `.7z` is decompressed once per `content`, on its first read (the caller's metadata
/// read, when the export has a metadata file), and stays charged until `content` is dropped.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(crate) fn content_findings(
    export: &ValidatedAestheticsExport,
    content: &ContentSource,
    version: PesVersion,
    xml_materials: &XmlMaterials,
    installed: Option<BTreeSet<String>>,
    pass_through: bool,
) -> ContentPass {
    let size_rule = SizeRule::of(version);
    let engine = version.engine();
    let referees = export.team_name.is_referees();
    // Each player's sources and his roles as planning reads them: under his marker, and over
    // every source a part is built from, so a per-kit variant his package leaves out is not
    // read. Read before `Common/`, whose `.mtl` files on Fox only the players' searches read.
    let player_sources: Vec<(Vec<(SharedKind, &SharedModelFolder)>, FolderModels)> = export
        .players
        .iter()
        .map(|player| {
            // This pass is what finds the hand-weighted models, so it cannot see a gloves link
            // that combines only with split hands: that folder is not a source of his here,
            // though planning makes it one.
            let combined = combined_folders(export, player, engine, &BTreeSet::new());
            let (models, _) = part_source_models(
                &player.path,
                &player.files,
                None,
                player.has_no_face_folder(),
                &combined,
                engine,
            );
            (combined, models)
        })
        .collect();
    // What PES 18-21 reads of a `Common/` subfolder: the files a model folder's link
    // reaches.
    let linked_common = linked_common_files(export);
    // On Fox a `Common/` `.mtl` is read only for a model converted with it.
    let searched_mtls = match engine {
        Engine::Fox => {
            let models: Vec<&FolderModels> =
                player_sources.iter().map(|(_, models)| models).collect();
            Some(searched_common_mtls(export, &models, xml_materials))
        }
        Engine::PreFox => None,
    };
    // A name holding a legacy kit token is refused whatever the target reads, and what it
    // drops (the file, or every file below the subfolder) is neither checked nor kept.
    let common_names = common_kit_token_names(&export.common);
    let refused_by_name = |file: &FileDescriptor| {
        common_names.iter().any(|finding| match &finding.scope {
            IssueScope::File(path) | IssueScope::Folder(path) => {
                at_or_below(file.path.as_str(), path.as_str())
            }
            IssueScope::Export | IssueScope::RosterEntry { .. } => false,
        })
    };
    // The `Common/` texture directories' hand-made mip pairing (`mip_levels::level_files`),
    // the same one each CommonTextures task converts by: a `_mip` file beside a texture of
    // its stem in its directory. A file the kit-token refusal drops pairs with nothing.
    let mut common_levels_of: mip_levels::LevelFiles = BTreeMap::new();
    let mut common_level_positions: BTreeSet<usize> = BTreeSet::new();
    // The textures a valid level file gives a chain.
    let mut common_chain: BTreeSet<usize> = BTreeSet::new();
    {
        let index_of: BTreeMap<&ScopePath, usize> = export
            .common
            .iter()
            .enumerate()
            .map(|(index, file)| (&file.path, index))
            .collect();
        for (directory, directory_files) in
            common_texture_directories(&export.common, engine, &linked_common).into_values()
        {
            let kept: Vec<&FileDescriptor> = directory_files
                .iter()
                .filter(|file| !refused_by_name(file))
                .collect();
            let belows = mip_levels::common_belows(&directory, kept.iter().copied());
            for (texture_at, entries) in mip_levels::level_files(&belows) {
                let texture_index = index_of[&kept[texture_at].path];
                for &(level_at, result) in &entries {
                    let level_index = index_of[&kept[level_at].path];
                    common_levels_of
                        .entry(texture_index)
                        .or_default()
                        .push((level_index, result));
                    if result.is_ok() {
                        common_level_positions.insert(level_index);
                        common_chain.insert(texture_index);
                    }
                }
            }
        }
    }
    // Each group below is collected in its items' order (rayon's indexed `collect`), so the
    // findings come out in file order whatever the workers' scheduling.
    let mut common: Vec<ContentPass> = export
        .common
        .par_iter()
        .enumerate()
        .map(|(index, file)| {
            if refused_by_name(file) {
                return ContentPass::default();
            }
            // The Common tasks and the linking players read only the files the target reads
            // (`is_read_common_file`: on Fox `Common/` itself and the subfolder files a link
            // reaches), and a model there only when the target selects it for its stem, and on
            // Fox a `.mtl` only when a model may take it: nothing reads the others.
            let unread = !is_read_common_file(&file.path, engine, &linked_common)
                || (matches!(file.kind, FileKind::Model(_))
                    && !is_selected_common_model(&export.common, file, engine))
                || (file.kind == FileKind::Mtl
                    && searched_mtls
                        .as_ref()
                        .is_some_and(|searched| !searched.contains(&file.path)));
            let rule = size_rule.for_levels(
                file_stem(file.path.name()),
                common_level_positions.contains(&index),
                common_chain.contains(&index),
            );
            let Some(checked) = checked_as(file, rule).filter(|_| !unread) else {
                return ContentPass::default();
            };
            let found = file_outcome(
                content,
                file,
                checked,
                &IssueScope::File(file.path.clone()),
                Disposition::DropFile,
                file.path.name(),
                engine,
            );
            if common_chain.contains(&index) {
                found.given_levels()
            } else {
                found
            }
        })
        .collect();
    {
        let place = MipPlace {
            scope_of: &|file| IssueScope::File(file.path.clone()),
            disposition: Disposition::DropFile,
            name: &|file| file.path.name().to_owned(),
        };
        mip_level_findings(
            content,
            &export.common,
            &common_levels_of,
            &mut common,
            &place,
        );
        // An alpha-named `Common/` texture the target does not read gets no finding, as
        // its other checks get none.
        alpha_name_findings(
            content,
            &export.common,
            &common_chain,
            &mut common,
            &place,
            &|file| {
                is_read_common_file(&file.path, engine, &linked_common) && !refused_by_name(file)
            },
        );
    }
    drop_beaten_common_models(
        &export.common,
        &mut common,
        engine,
        &linked_common,
        pass_through,
    );
    // The `Common/` FMDLs dropped as hidden, which a player's link naming one is dropped with.
    let hidden_common: Vec<FileDescriptor> = export
        .common
        .iter()
        .zip(&common)
        .filter(|(file, pass)| pass.hidden_models.contains(&file.path))
        .map(|(file, _)| file.clone())
        .collect();
    // The refs CPK carries the referee template tree beside the export's own files.
    let template_paths = if referees {
        templates::referee_common_paths(engine)
    } else {
        Vec::new()
    };
    // A model's `.mtl` search looks only among the `Common/` files the report keeps: planning
    // sees the export after the drops, so the face task searches the same files, and a model
    // whose only `.mtl` is a dropped Common one is `model_mtl_not_found` here rather than
    // a material the face task cannot find. Under `pass_through` a file whose every Error is
    // eligible is kept and packed, so it is found here too: leaving it out would drop a
    // player for a file `compile` packs. On PES 15-17 a subfolder's file is kept too: a
    // member's `face.xml` names it, and the Common tasks read it; on PES 18-21 a subfolder's
    // file a link reaches is kept, which the linking player's tasks read.
    let mut kept_common = KeptCommon {
        installed,
        template_paths,
        ..KeptCommon::default()
    };
    for (file, pass) in export.common.iter().zip(&common) {
        if !is_read_common_file(&file.path, engine, &linked_common)
            || drops_file(&pass.findings, pass_through)
            || refused_by_name(file)
        {
            continue;
        }
        kept_common.files.push(file.clone());
        if let Some(read) = pass.materials.get(&file.path) {
            kept_common
                .materials
                .insert(file.path.clone(), read.clone());
        }
        if let Some(used) = pass.used_textures.get(&file.path) {
            kept_common
                .used_textures
                .insert(file.path.clone(), used.clone());
        }
    }
    // A subfolder's textures are packed under its own path, which no player's paths name.
    // A kit set's member goes in under its set's `kitN` reference key beside its own
    // (`kit_lookup_keys`), a `kitF` member under that alone: a path naming its own spelling
    // finds nothing.
    kept_common.texture_stems = kept_common
        .files
        .iter()
        .filter(|file| file.kind == FileKind::Texture && is_direct_root_folder_file(&file.path))
        .flat_map(|file| kit_lookup_keys(mip_levels::texture_stem(file_stem(file.path.name()))))
        .collect();
    kept_common.texture_belows = kept_common
        .files
        .iter()
        .filter(|file| file.kind == FileKind::Texture)
        .flat_map(|file| {
            kit_lookup_keys(mip_levels::texture_stem(file_stem(below_common(
                &file.path,
            ))))
        })
        .collect();
    match engine {
        Engine::Fox => {}
        Engine::PreFox => {
            common_mtl_findings(&export.common, &mut common, &kept_common);
            // The texture findings may drop a `Common/` `.mtl` (`mtl_common_path_invalid`):
            // it is no kept Common file for the players' `.mtl` search — remove it, as the
            // initial filter did, so the pairing finds `model_mtl_not_found` rather than
            // materials that do not exist. Its materials may stay: from here on they are read
            // only through a pairing, which takes its `.mtl` from the kept files.
            let dropped: BTreeSet<&ScopePath> = export
                .common
                .iter()
                .zip(&common)
                .filter(|(_, pass)| drops_file(&pass.findings, pass_through))
                .map(|(file, _)| &file.path)
                .collect();
            kept_common
                .files
                .retain(|file| !dropped.contains(&file.path));
        }
    }
    let players: Vec<ContentPass> = export
        .players
        .par_iter()
        .zip(player_sources.par_iter())
        .map(|(player, (combined, models))| {
            let folder = &player.path;
            // Under the marker the face files are not used, his own `face.xml` among them.
            let face = FaceUse::of_player(player, combined);
            let conflict = shared_face_conflict(folder, &player.files, &face, engine);
            let texture_conflict = shared_texture_conflict(content, player, combined, engine);
            let read = ReadFolder {
                path: folder,
                files: &player.files,
                models,
                combined,
                hidden_common: &hidden_common,
                linked_by: &[],
                xml_materials,
            };
            let (mut pass, xml_dif) = folder_findings(content, &read, &kept_common, version, face);
            let findings = &mut pass.findings;
            findings.extend(conflict);
            findings.extend(texture_conflict);
            findings.extend(face_diff_findings(
                content,
                folder,
                &player.files,
                models,
                xml_dif,
            ));
            // Not among the folder's files: a portrait and a `settings.toml` are dropped
            // alone, the folder keeping the rest. A referee's portrait is read by nothing.
            if let Some(portrait) = &player.portrait
                && !referees
            {
                let found =
                    portrait_findings(content, portrait, &relative(&portrait.path, folder), engine);
                findings.extend(found.findings);
                pass.vram.extend(found.vram);
            }
            let JoinedSettings {
                settings,
                refused,
                findings: on_settings,
            } = joined_settings(content, player, version);
            findings.extend(on_settings);
            if let Some(settings) = settings {
                pass.settings.insert(player.path.clone(), settings);
            }
            if refused {
                pass.settings_refused.insert(player.path.clone());
            }
            pass
        })
        .collect();
    // A shared face folder is part of the face of each player linking it, so its face diff is
    // checked as a player folder's is, against its own models as planning resolves it, and its
    // `.mtl` paths against the textures of each of those players.
    let faces: Vec<ContentPass> = export
        .faces
        .par_iter()
        .map(|face| {
            let models = FolderModels::of_shared(&face.path, &face.files, SharedKind::Face, engine);
            let linked_by: Vec<MtlTextures> = export
                .players
                .iter()
                .zip(&player_sources)
                .filter_map(|(player, (combined, models))| {
                    let linked = FaceUse::of_player(player, combined).linked_face()?;
                    (linked.path == face.path).then(|| {
                        MtlTextures::of(
                            &player.path,
                            &player.files,
                            models,
                            combined,
                            Some(linked),
                            &kept_common,
                            engine,
                        )
                        .for_source(&face.path)
                    })
                })
                .collect();
            // A shared face links no other shared folder.
            let read = ReadFolder {
                path: &face.path,
                files: &face.files,
                models: &models,
                combined: &[],
                hidden_common: &[],
                linked_by: &linked_by,
                xml_materials,
            };
            let (mut pass, xml_dif) = folder_findings(
                content,
                &read,
                &kept_common,
                version,
                FaceUse::Used { linked_face: None },
            );
            pass.findings.extend(face_diff_findings(
                content,
                &face.path,
                &face.files,
                &models,
                xml_dif,
            ));
            pass
        })
        .collect();
    let boots = export
        .boots
        .par_iter()
        .map(|folder| (SharedKind::Boots, folder));
    let gloves = export
        .gloves
        .par_iter()
        .map(|folder| (SharedKind::Gloves, folder));
    let boots_and_gloves: Vec<ContentPass> = boots
        .chain(gloves)
        .map(|(kind, shared)| {
            let read = ReadFolder {
                path: &shared.path,
                files: &shared.files,
                models: &FolderModels::of_shared(&shared.path, &shared.files, kind, engine),
                combined: &[],
                hidden_common: &[],
                linked_by: &[],
                xml_materials,
            };
            // A boots or gloves folder has no face, so no xml.
            let (pass, _) = folder_findings(content, &read, &kept_common, version, FaceUse::Unused);
            pass
        })
        .collect();
    let mut pass = ContentPass::default();
    let common_names = vec![ContentPass::findings_only(common_names)];
    for group in [players, faces, boots_and_gloves, common_names, common] {
        for found in group {
            pass.append(found);
        }
    }
    // A referee has no kit slot, team record, logo or player id, so planning gives a refs
    // export's collars, portraits, kits, logo and root `colors.txt` no reader
    // (`file_not_used`): nothing below is read for it. Its `ref_marker.dds` is read, though:
    // the marker task converts it as a Common texture, so it gets a Common texture's header
    // checks here, and one they drop counts as absent (`spec/team_compiler/referees.md`).
    if referees {
        if let Some(marker) = &export.root.referee_marker
            && let Some(checked) = checked_as(marker, size_rule)
        {
            pass.append(file_outcome(
                content,
                marker,
                checked,
                &IssueScope::File(marker.path.clone()),
                Disposition::DropFile,
                marker.path.name(),
                engine,
            ));
        }
        return pass;
    }
    let findings = &mut pass.findings;
    // Planning takes a collar only directly in `Collars/`: nothing reads a subfolder's file.
    for file in export
        .collars
        .iter()
        .filter(|file| is_direct_root_folder_file(&file.path))
    {
        let found = collar_findings(content, file, version);
        findings.extend(found.findings);
        pass.vram.extend(found.vram);
    }
    for (slot, file) in &export.portraits {
        let found = portrait_findings(content, file, file.path.name(), engine);
        findings.extend(found.findings);
        pass.vram.extend(found.vram);
        if let Some(folder_portrait) = folder_portrait(export, *slot) {
            findings.extend(portrait_conflict(content, folder_portrait, file));
        }
    }
    // An `all/` texture is read once, however many kits inherit it, and its findings are kept
    // by its path; each inheriting kit gets them on its own scope.
    let mut inherited: BTreeMap<&str, ContentPass> = BTreeMap::new();
    let fpc = EffectiveTeamKitFpc::of(export);
    for kit in export.kits.kits.values() {
        findings.extend(kit_config_findings(content, kit, version, fpc));
        if let Some(colors) = &kit.colors {
            findings.extend(colors_findings(content, colors, KIT_COLORS));
        }
        let scope = IssueScope::Folder(kit.path.clone());
        // Planning drops a texture the target does not emit before the kit's task reads any.
        for texture in kit
            .textures
            .iter()
            .filter(|texture| emits_kit_texture(engine, &texture.stem))
        {
            let rule = if texture.stem == "kit" {
                match engine {
                    Engine::PreFox => SizeRule::MainKit,
                    Engine::Fox => size_rule,
                }
            } else {
                size_rule
            };
            let Some(checked) = checked_as(&texture.file, rule) else {
                continue;
            };
            match texture.source {
                KitTextureSource::Own => {
                    let found = file_outcome(
                        content,
                        &texture.file,
                        checked,
                        &scope,
                        Disposition::DropFolder,
                        &relative(&texture.file.path, &kit.path),
                        engine,
                    );
                    findings.extend(found.findings);
                    pass.vram.extend(found.vram);
                }
                KitTextureSource::Shared => {
                    // Named by its path in the export, so the member sees it is not in the
                    // kit's own folder.
                    let path = texture.file.path.as_str();
                    let found = inherited.entry(path).or_insert_with(|| {
                        file_outcome(
                            content,
                            &texture.file,
                            checked,
                            &scope,
                            Disposition::DropFolder,
                            path,
                            engine,
                        )
                    });
                    findings.extend(found.findings.iter().map(|finding| ContentFinding {
                        scope: scope.clone(),
                        ..finding.clone()
                    }));
                    pass.vram
                        .extend(found.vram.iter().map(|(path, size)| (path.clone(), *size)));
                }
            }
        }
    }
    let logo_files = export.logo.iter().flat_map(|logo| {
        let small = logo.small.as_ref().map(|small| (small, SMALL_SIDE));
        iter::once((&logo.main, MAIN_LARGEST)).chain(small)
    });
    for (logo, largest) in logo_files {
        let file = &logo.file;
        let format = texture_format(file.path.name())
            .expect("a logo is classified a texture by an extension `dds_convert` accepts");
        let found = file_outcome(
            content,
            file,
            Checked::Logo(format, logo.fit.unwrap_or(LogoFit::Fit), largest),
            &IssueScope::File(file.path.clone()),
            Disposition::DropFile,
            file.path.name(),
            engine,
        );
        findings.extend(found.findings);
    }
    if let Some(colors) = &export.root.team_colors {
        findings.extend(colors_findings(content, colors, TEAM_COLORS));
    }
    pass
}

/// The structure pass's code for a root `logo*` file that cannot be the team's logo, which the
/// deep pass also reports for a logo source that does not decode.
const LOGO_FILE_INVALID: &str = "logo_file_invalid";

/// `pes_model`'s code for a model material with no entry in the `.mtl` the model uses, which
/// the deep pass reports for a `.model` whose `.mtl` (`pairings`) lacks a material that a mesh
/// one can see uses (`material_finding`).
const MODEL_MATERIAL_UNDEFINED: &str = "model_material_undefined";

/// What the deep pass reads a file as, and what checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Checked {
    /// A model or material set, checked by its format crate.
    Model(ModelKind),
    /// A texture in the format its extension names, checked from its header.
    Texture(SourceFormat, SizeRule),
    /// A logo source in the format its extension names, decoded in full: an export has at
    /// most two, and only the decoded image shows that the game's logo sizes can be made
    /// from it. With its mode and the side of the largest logo made from it.
    Logo(SourceFormat, LogoFit, u32),
}

/// Whether a `width` x `height` logo source is stretched to make a logo of `largest` pixels.
/// `fit` keeps the whole image inside the square, so its long side is the one that must reach it;
/// `crop` and `stretch` fill the square, so their short side is.
fn logo_upscaled(width: u32, height: u32, fit: LogoFit, largest: u32) -> bool {
    let mapped = match fit {
        LogoFit::Fit => width.max(height),
        LogoFit::Crop | LogoFit::Stretch => width.min(height),
    };
    mapped < largest
}

/// What `file` is read as, a texture held to `size_rule`, or `None` for a file the deep pass
/// does not read.
fn checked_as(file: &FileDescriptor, size_rule: SizeRule) -> Option<Checked> {
    match file.kind {
        FileKind::Model(ModelFormat::Fmdl) => Some(Checked::Model(ModelKind::Fmdl)),
        FileKind::Model(ModelFormat::PesModel) => Some(Checked::Model(ModelKind::PreFoxModel)),
        FileKind::Mtl => Some(Checked::Model(ModelKind::Mtl)),
        FileKind::Texture => {
            let format = texture_format(file.path.name())
                .expect("a texture is classified by an extension `dds_convert` accepts");
            Some(Checked::Texture(format, size_rule))
        }
        // glTF is not read yet; nothing else is checked.
        FileKind::Model(ModelFormat::Gltf)
        | FileKind::Skl
        | FileKind::Fclo
        | FileKind::Xml
        | FileKind::MaterialsToml
        | FileKind::Bin
        | FileKind::SharedLink(_)
        | FileKind::CommonLink
        | FileKind::CopyLink
        | FileKind::Marker(_)
        | FileKind::Metadata(_)
        | FileKind::Other => None,
    }
}

/// Whether `findings`, a `Common/` file's, drop it from the validation report: one drops the
/// file and `pass_through` cannot keep it, being off or the finding not eligible
/// (`spec/aesthetics_export/object_model.md` "Validation semantics").
fn drops_file(findings: &[ContentFinding], pass_through: bool) -> bool {
    findings.iter().any(|finding| {
        finding.disposition == Disposition::DropFile
            && !(pass_through && finding.pass_through_eligible)
    })
}

/// Appends `common_model_beaten_dropped` to the pass, among `passes`, of each model of
/// `Common/` a target of `engine` reads (`is_read_common_file`, `linked` the subfolder files a
/// link reaches), among `common`
/// (the export's `Common/` files, whose passes are `passes`), that the target does not select
/// for its stem (`is_selected_common_model`), when the pass dropped the model of its stem in
/// its directory that beats it (`drops_file`, with `pass_through`): the finding
/// names the file and that winner, and drops the file, never passing through. The deep pass
/// leaves a beaten model unread, so without the winner planning would select it for the stem
/// (`selected_common_model`) though nothing checked it.
fn drop_beaten_common_models(
    common: &[FileDescriptor],
    passes: &mut [ContentPass],
    engine: Engine,
    linked: &BTreeSet<ScopePath>,
    pass_through: bool,
) {
    let is_read_model = |file: &FileDescriptor| {
        matches!(file.kind, FileKind::Model(_)) && is_read_common_file(&file.path, engine, linked)
    };
    let dropped_winners: Vec<&FileDescriptor> = common
        .iter()
        .zip(passes.iter())
        .filter(|(file, pass)| is_read_model(file) && drops_file(&pass.findings, pass_through))
        .map(|(file, _)| file)
        .collect();
    for (file, pass) in common.iter().zip(passes) {
        if !is_read_model(file) || is_selected_common_model(common, file, engine) {
            continue;
        }
        // A model and the one beating it share a directory and a stem.
        let Some(winner) = dropped_winners
            .iter()
            .find(|winner| directory_stem(winner) == directory_stem(file))
        else {
            continue;
        };
        pass.findings.push(ContentFinding {
            code: Code::CommonModelBeatenDropped.as_str(),
            scope: IssueScope::File(file.path.clone()),
            context: vec![
                ("file", file.path.as_str().to_owned()),
                ("winner", winner.path.as_str().to_owned()),
            ],
            disposition: Disposition::DropFile,
            pass_through_eligible: false,
        });
    }
}

/// `model_hidden_dropped` on `file` of the player folder at `folder` when it is a `.common`
/// link, at any depth of the folder, whose target, the `Common/` file at the link's own path
/// (`common_link_target`) matched as validation matches it (`common_file`), is among `hidden`,
/// the `Common/` FMDLs the pass dropped as hidden, and that finds none of `kept`, the files it
/// keeps, as a link to a kit set may: an Info on the link that drops the link alone, never passing
/// through, naming the link below the folder and the Common file by its export path. A dropped
/// link is no link, so the player is not taken down with its target (`link_target_dropped`),
/// and his folder and other files stand.
fn hidden_link_finding(
    folder: &ScopePath,
    file: &FileDescriptor,
    hidden: &[FileDescriptor],
    kept: &[FileDescriptor],
) -> Option<ContentFinding> {
    if file.kind != FileKind::CommonLink {
        return None;
    }
    let linked = common_link_target(&file.path, folder)?;
    if common_file(kept, &linked).is_some() {
        return None;
    }
    let model = common_file(hidden, &linked)?;
    Some(ContentFinding {
        code: Code::ModelHiddenDropped.as_str(),
        scope: IssueScope::File(file.path.clone()),
        context: vec![
            ("file", relative(&file.path, folder)),
            ("model", model.path.as_str().to_owned()),
        ],
        disposition: Disposition::DropFile,
        pass_through_eligible: false,
    })
}

/// The texture findings of each `.mtl` among `common`, the export's `Common/` files whose
/// passes are `passes`, that `kept` holds, a pre-Fox target's (`materials::texture_findings`):
/// each on its file, keeping it, appended to its pass after its own findings. A `Common/`
/// `.mtl` is packed once for the team, before any player's pairing is known, so its mesh-used
/// materials are those every kept `Common/` model's meshes bind, and its paths resolve as
/// its Common models task points them (`prefox_common::common_models`), `Common/` its model
/// folder: a name nearest first from its own directory up to `Common/` among the kept
/// Common textures, a path below its directory at that path alone (`held_common`), then
/// for a Common path the kept textures at the path it names below `Common/` and the
/// installed CPKs'.
fn common_mtl_findings(common: &[FileDescriptor], passes: &mut [ContentPass], kept: &KeptCommon) {
    let model_kind = FileKind::Model(ModelFormat::PesModel);
    let used: BTreeSet<&str> = kept
        .files
        .iter()
        .filter(|file| file.kind == model_kind)
        .filter_map(|file| kept.materials.get(&file.path))
        .flatten()
        .filter(|material| material.mesh_used)
        .map(|material| material.name.as_str())
        .collect();
    let held = held_common(&kept.files);
    for (file, pass) in common.iter().zip(passes) {
        if file.kind != FileKind::Mtl {
            continue;
        }
        // A file the pass dropped, or that did not parse, has no kept materials.
        let Some(read) = kept.materials.get(&file.path) else {
            continue;
        };
        let places = held.of(&file.path);
        let (folders, common_folder) = held.folders();
        let sources = TextureSources {
            held: &places,
            below: (folders, common_folder, &file.path),
            common: &kept.texture_stems,
            common_below: &kept.texture_belows,
            installed: kept.installed.as_ref(),
        };
        pass.findings.extend(texture_findings(
            file.path.name(),
            read,
            &used,
            &file.path,
            &[sources],
            &BTreeMap::new(),
            &IssueScope::File(file.path.clone()),
        ));
    }
}

/// Whether a model folder's face files are used (`folder_findings`).
enum FaceUse<'a> {
    /// The face files are not used: a boots or gloves folder, or a player with no face folder.
    Unused,
    /// The face files are used: a player who gets his face folder, or a shared face folder.
    Used {
        /// The shared face folder the folder links, whose files its own `face.xml` may name and
        /// whose textures its `.mtl` paths may name; `None` for a shared face folder and a
        /// player linking none.
        linked_face: Option<&'a SharedModelFolder>,
    },
}

impl<'a> FaceUse<'a> {
    /// How the face files of `player` are used, `combined` being the shared folders his
    /// package is built from (`combined_folders`).
    fn of_player(
        player: &PlayerFolder,
        combined: &[(SharedKind, &'a SharedModelFolder)],
    ) -> FaceUse<'a> {
        if player.has_no_face_folder() {
            return FaceUse::Unused;
        }
        let linked_face = combined
            .iter()
            .find(|(kind, _)| matches!(kind, SharedKind::Face))
            .map(|(_, face)| *face);
        FaceUse::Used { linked_face }
    }

    /// The shared face folder the folder links; `None` when its face files are not used.
    fn linked_face(&self) -> Option<&'a SharedModelFolder> {
        match self {
            FaceUse::Used { linked_face } => *linked_face,
            FaceUse::Unused => None,
        }
    }
}

/// The textures one compile of a model folder finds for the `.mtl` files it converts or packs:
/// a player's, for his own folder's files and for a shared face folder's he links.
struct MtlTextures {
    /// Those a `.mtl` of the folder's own names, and those of the shared folders it is built
    /// from.
    held: HeldTextures,
    /// Those a Common part's `.mtl` names (`processing::model`), as a `Common/` `.mtl`'s do
    /// (`common_mtl_findings`): the kept Common textures, `Common/` the model folder, a name
    /// nearest first from the `.mtl`'s own directory up to it, a path below that directory at
    /// that path alone. A texture link of the folder or of a shared one stands for the
    /// `Common/` texture it names here too, one the export lacks being an installed CPK's.
    common: HeldTextures,
    /// The kept Common textures and those links by their paths below `Common/` without their
    /// extensions, which a Common path into a `Common/` subfolder resolves at on both engines.
    common_below: BTreeSet<String>,
}

impl MtlTextures {
    /// Those of the folder at `folder`, holding `files` whose models are `models`, built with
    /// the `combined` shared folders for a target of `engine`: the face among them counts only
    /// as `linked_face`, when the folder's face files are used.
    fn of(
        folder: &ScopePath,
        files: &[FileDescriptor],
        models: &FolderModels,
        combined: &[(SharedKind, &SharedModelFolder)],
        linked_face: Option<&SharedModelFolder>,
        kept: &KeptCommon,
        engine: Engine,
    ) -> MtlTextures {
        let shared: Vec<(SharedKind, &SharedModelFolder)> = linked_face
            .map(|face| (SharedKind::Face, face))
            .into_iter()
            .chain(combined.iter().copied().filter(|(kind, _)| match kind {
                SharedKind::Face => false,
                SharedKind::Boots | SharedKind::Gloves => true,
            }))
            .collect();
        let mut textures = MtlTextures {
            held: held_textures(folder, files, models, &shared, engine),
            common: held_common(&kept.files),
            common_below: kept.texture_belows.clone(),
        };
        textures.insert_links(folder, files, models);
        for (kind, source) in combined {
            let source_models = FolderModels::of_shared(&source.path, &source.files, *kind, engine);
            textures.insert_links(&source.path, &source.files, &source_models);
        }
        textures
    }

    /// Adds the texture links among `files`, those of the folder at `folder` whose models are
    /// `models`, to the Common textures.
    fn insert_links(
        &mut self,
        folder: &ScopePath,
        files: &[FileDescriptor],
        models: &FolderModels,
    ) {
        for file in files {
            if let Some(PlayerFile::CommonTexture(below)) = player_file(folder, file, models) {
                self.common.insert_link(&below);
                self.common_below.extend(kit_lookup_keys(&below));
            }
        }
    }

    /// These textures for the files of the shared folder at `source`, one of those the folder
    /// is built from.
    fn for_source(self, source: &ScopePath) -> MtlTextures {
        MtlTextures {
            held: self.held.for_source(source),
            ..self
        }
    }

    /// What each compile of `textures` looks for the paths of a model folder's `.mtl` at
    /// `mtl` in (`sources`), `places` holding its places for each.
    fn held_sources<'a>(
        textures: &'a [MtlTextures],
        places: &'a [Vec<&'a TexturePlace>],
        mtl: &'a ScopePath,
        kept: &'a KeptCommon,
    ) -> Vec<TextureSources<'a>> {
        textures
            .iter()
            .zip(places)
            .map(|(textures, places)| textures.sources(&textures.held, places, mtl, kept))
            .collect()
    }

    /// What `supply` looks for the paths of the `.mtl` at `mtl` in: `held`, `self.held` or
    /// `self.common`, with `places` its places nearest first.
    fn sources<'a>(
        &'a self,
        held: &'a HeldTextures,
        places: &'a [&'a TexturePlace],
        mtl: &'a ScopePath,
        kept: &'a KeptCommon,
    ) -> TextureSources<'a> {
        let (folders, folder) = held.folders();
        TextureSources {
            held: places,
            below: (folders, folder, mtl),
            common: &kept.texture_stems,
            common_below: &self.common_below,
            installed: kept.installed.as_ref(),
        }
    }
}

/// `xml_shared_face_conflict` on the player folder at `folder`, holding `files`, when on
/// pre-Fox it holds its own `face.xml` (`is_user_face_xml`) and its face links a shared face
/// folder (`face`), whether or not that folder holds one: the face's xml is the shared
/// folder's, or the one generated, and two xmls leave no rule for which one speaks. It names
/// his xml below his folder and the shared folder by its export path, and drops his folder,
/// never passing through: no choice of xml builds the face the member meant. On Fox no face is
/// written an xml, and each of the two speaks for the models of its own folder (`followed_xml`).
fn shared_face_conflict(
    folder: &ScopePath,
    files: &[FileDescriptor],
    face: &FaceUse,
    engine: Engine,
) -> Option<ContentFinding> {
    match engine {
        Engine::Fox => return None,
        Engine::PreFox => {}
    }
    let FaceUse::Used {
        linked_face: Some(shared),
        ..
    } = face
    else {
        return None;
    };
    let xml = files.iter().find(|file| is_user_face_xml(folder, file))?;
    Some(ContentFinding {
        code: Code::XmlSharedFaceConflict.as_str(),
        scope: IssueScope::Folder(folder.clone()),
        context: vec![
            ("file", relative(&xml.path, folder)),
            ("link", shared.path.as_str().to_owned()),
        ],
        disposition: Disposition::DropFolder,
        pass_through_eligible: false,
    })
}

/// `shared_texture_conflict` on `player`'s folder, for the first texture path on which two of his
/// `combined` folders conflict (`texture_conflict`) and which his own folder does not hold. Only
/// the files claiming such a path are read. One that cannot be is its own folder's finding.
fn shared_texture_conflict(
    content: &ContentSource,
    player: &PlayerFolder,
    combined: &[(SharedKind, &SharedModelFolder)],
    engine: Engine,
) -> Option<ContentFinding> {
    if combined.len() < 2 {
        return None;
    }
    let paths = texture_claims(
        &player.path,
        &player.files,
        None,
        player.has_no_face_folder(),
        combined,
        engine,
    );
    let scope = IssueScope::Folder(player.path.clone());
    for claims in paths.values() {
        let first = claims[0].combined;
        if first.is_none() || claims.iter().all(|claim| claim.combined == first) {
            continue;
        }
        let mut copies = Vec::with_capacity(claims.len());
        for claim in claims {
            let bytes = match claim.file {
                Some(file) => Some(claimed_bytes(content, file, claim, &scope).ok()?),
                None => None,
            };
            copies.push((claim.combined?, claim.below.as_str(), bytes));
        }
        let copies: Vec<_> = copies
            .iter()
            .map(|(package, below, bytes)| (*package, *below, bytes.as_deref()))
            .collect();
        if let Some(context) = texture_conflict(&copies) {
            return Some(ContentFinding {
                code: Code::SharedTextureConflict.as_str(),
                scope,
                context,
                disposition: Disposition::DropFolder,
                pass_through_eligible: false,
            });
        }
    }
    None
}

/// What `texture_conflict` compares of `claim`, whose texture is `file`: every byte the compile
/// makes the texture of, so its own, then for each level file the levels it gives and its bytes,
/// then the values of its alpha list.
fn claimed_bytes(
    content: &ContentSource,
    file: &FileDescriptor,
    claim: &TextureClaim,
    scope: &IssueScope,
) -> Result<Vec<u8>, ContentFinding> {
    let mut bytes = read(content, file, scope, Disposition::DropFolder)?;
    for (levels, level_file) in &claim.level_files {
        bytes.extend(levels.first.to_le_bytes());
        bytes.extend(levels.last.unwrap_or(u32::MAX).to_le_bytes());
        bytes.extend(read(content, level_file, scope, Disposition::DropFolder)?);
    }
    if let Some((_, values)) = mip_levels::alpha_name(file_stem(file.path.name())) {
        bytes.extend(values);
    }
    Ok(bytes)
}

/// The texture findings (`materials::texture_findings`) of the `.mtl` `file` of the model
/// folder at `folder`, whose materials are `read`. `paired` holds the models paired with it,
/// each with the materials of its meshes and, for a `Common/` model that a link brings in on
/// PES 2018 to 2021, that model's path; `textures` is what each compile of the `.mtl` finds.
///
/// A material that a mesh uses is looked up for every model that uses it: in the folder's
/// places, and for a linked model in those and then in its own in `Common/`, nearest first
/// from the model's directory, as its conversion resolves them (`processing::model`'s
/// `PartTextures::CommonSet`). A material that no mesh uses is looked up in the folder's places
/// and then, when a linked model is paired, in the first one's in `Common/`.
fn folder_mtl_findings(
    folder: &ScopePath,
    file: &FileDescriptor,
    read: &[MaterialRead],
    paired: &[(Option<&ScopePath>, &[MaterialRead])],
    textures: &[MtlTextures],
    common: &KeptCommon,
) -> Vec<ContentFinding> {
    let places_for = |linked: Option<&ScopePath>| -> Vec<Vec<&TexturePlace>> {
        textures
            .iter()
            .map(|textures| {
                let mut places = textures.held.of(&file.path);
                if let Some(model) = linked {
                    places.extend(textures.common.of(model));
                }
                places
            })
            .collect()
    };
    let unused_places = places_for(paired.iter().find_map(|(linked, _)| *linked));
    let model_places: Vec<(&[MaterialRead], Vec<Vec<&TexturePlace>>)> = paired
        .iter()
        .map(|&(linked, used)| (used, places_for(linked)))
        .collect();
    let mut by_material: BTreeMap<&str, Vec<TextureSources>> = BTreeMap::new();
    for (used, places) in &model_places {
        for material in used.iter().filter(|material| material.mesh_used) {
            by_material
                .entry(&material.name)
                .or_default()
                .extend(MtlTextures::held_sources(
                    textures, places, &file.path, common,
                ));
        }
    }
    let used = by_material.keys().copied().collect();
    texture_findings(
        &relative(&file.path, folder),
        read,
        &used,
        &file.path,
        &MtlTextures::held_sources(textures, &unused_places, &file.path, common),
        &by_material,
        &IssueScope::Folder(folder.clone()),
    )
}

/// A model folder as `folder_findings` reads it: a player folder, or a shared face, boots or
/// gloves folder.
struct ReadFolder<'a> {
    /// The folder's export path, the scope its findings name.
    path: &'a ScopePath,
    /// Its own files.
    files: &'a [FileDescriptor],
    /// Its models as planning reads them (`part_source_models` for a player folder,
    /// `FolderModels::of_shared` for a shared one).
    models: &'a FolderModels,
    /// The shared folders a player folder's packages are built from (`combined_folders`);
    /// empty for a shared folder.
    combined: &'a [(SharedKind, &'a SharedModelFolder)],
    /// The `Common/` FMDLs the pass dropped as hidden, which a player folder's `.common` link
    /// naming one is dropped with (`hidden_link_finding`); empty for a shared folder: the
    /// drop is a pre-Fox one, where its links have no role.
    hidden_common: &'a [FileDescriptor],
    /// For a shared face folder, what the compile of each player linking it finds for its
    /// `.mtl` files; empty for any other folder, and for one no player links, whose own
    /// textures are then looked in.
    linked_by: &'a [MtlTextures],
    /// The `.mtl` the export's `face.xml` files name for their folders' models on PES 18-21
    /// (`follow_xmls`).
    xml_materials: &'a XmlMaterials,
}

/// The findings of the files of the model folder `read`: first `kit_token_old` for each name
/// in it holding a legacy kit token, every file's whether read or not (`kit_token_names`);
/// then those of the files the deep pass reads
/// (`checked_as`, textures held to `size_rule`): each on the folder's scope,
/// an Error dropping the folder, the file named below the folder (not a file with no role, such
/// as a model the target's own format beats, nor a per-kit model variant left out, nor on Fox
/// a `.mtl` no `.model` pairs with, nor on pre-Fox, where the folder's own `face.xml` controls
/// the face, a model or a `.mtl` it does not name (`xml_unnamed`), which nothing reads); for
/// each model `pairings` pairs (on
/// pre-Fox each `.model` with a role and each typed `.common` link to one, on Fox each
/// `.model` no FMDL beats and each `.common` link loading a Common `.model`),
/// `model_mtl_not_found` or `model_material_undefined` (`material_finding`, its `.mtl` among
/// the folder's files or `common`'s), right after the model's own findings; each read `.mtl`'s
/// texture lookup
/// (`materials::texture_findings`), right after the `.mtl`'s own findings, and on Fox that of
/// a `Common/` `.mtl` a model pairs with, against `Common/`'s textures, right after the model's
/// (once per folder); and for a player folder's `.common` link whose target the pass dropped as
/// hidden, its `model_hidden_dropped` at its place (`hidden_link_finding`); with the models
/// among them that the hand auto-split may take apart, the materials of the pre-Fox ones and
/// whether the folder shows the team's kit (`shows_kit`). The files are
/// read and checked in parallel, each worker holding one file, and
/// the models' materials compared after, from what each read kept.
///
/// On pre-Fox, when `face` says the folder's face files are used (`FaceUse::Used`), each member's
/// own `face.xml` among its files (`PlayerFile::FaceXml`) is read and checked
/// (`user_xml_findings`), its findings at its place in file order, and the xml overrides the search:
/// `model_material_undefined` compares only the models it lists with the `.mtl` each entry
/// names (`listed_materials`), a `Common/` model an entry names included, its finding after
/// every file's, naming it by its export path, and none at all when an xml has an Error,
/// which drops the folder; nor is any `.mtl`'s texture looked up then. The textures of the
/// shared folders the folder's packages are built from count for the folder's `.mtl` paths, as
/// they do for the task building them: the linked face's when the face files are used, and the
/// boots and gloves folders among its `combined` whether or not they are: a player with no
/// face folder still has the parts his boots and gloves are built from. A shared face
/// folder's `.mtl` paths are looked up in the compile of each player linking it (`linked_by`),
/// and one is missing when any of them lacks it.
/// Returned with whether such an xml holds a `<dif>`, which the face writes in place of the
/// folder's `face_diff.bin` (`face_diff_findings`).
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn folder_findings(
    content: &ContentSource,
    read: &ReadFolder,
    common: &KeptCommon,
    version: PesVersion,
    face: FaceUse,
) -> (ContentPass, bool) {
    let ReadFolder {
        path: folder,
        files,
        models,
        combined,
        hidden_common,
        linked_by,
        xml_materials,
    } = *read;
    let engine = version.engine();
    let size_rule = SizeRule::of(version);
    let scope = IssueScope::Folder(folder.clone());
    let xmls: Vec<(&FileDescriptor, XmlOutcome)> = match &face {
        FaceUse::Used { linked_face, .. } => {
            let face_files = FaceFiles {
                own: files,
                linked_face: *linked_face,
                common: &common.files,
                template_common: &common.template_paths,
                folder,
            };
            files
                .iter()
                .filter(|file| player_file(folder, file, models) == Some(PlayerFile::FaceXml))
                .map(|file| {
                    let outcome = user_xml_findings(content, file, &face_files, version, &scope);
                    (file, outcome)
                })
                .collect()
        }
        FaceUse::Unused => Vec::new(),
    };
    let xml_drops_folder = xmls.iter().any(|(_, outcome)| {
        outcome.parsed.is_none()
            || outcome
                .findings
                .iter()
                .any(|finding| finding.disposition == Disposition::DropFolder)
    });
    // With an xml, the models it lists and the `.mtl` each entry names, none when an xml
    // drops the folder; `None` when there is no xml, and the search pairs each model.
    let listed = (!xmls.is_empty()).then(|| {
        if xml_drops_folder {
            Vec::new()
        } else {
            listed_materials(&xmls, files, common, folder)
        }
    });
    // The face of a folder holding its own `face.xml` packs only what its entries name, and the
    // hair the game loads by name.
    let xml_controls = !xmls.is_empty() && !xml_drops_folder;
    let pairings = pairings(folder, files, models, engine, listed, common, xml_materials);
    // Nothing reads a file with no role (a model the target's own format beats,
    // `FolderModels::beaten`; a file the allowlist does not admit, which the structure pass
    // names) or a per-kit model variant left out. On Fox a `.mtl` is read only by the
    // conversion of a `.model` paired with it, so nothing reads one no such model pairs with
    // (beside only FMDLs, or a `.model` an FMDL beats). On pre-Fox, where the folder's own
    // `face.xml` controls the face, nothing reads a model or a `.mtl` it does not name
    // (`xml_unnamed`). None of these is checked: its findings would drop a folder `compile`
    // builds without it.
    let unread = |file: &FileDescriptor| {
        matches!(
            player_file(folder, file, models),
            None | Some(PlayerFile::LeftOutKitVariant)
        ) || match engine {
            Engine::Fox => {
                file.kind == FileKind::Mtl
                    && !pairings
                        .iter()
                        .any(|pairing| pairing.mtl.is_some_and(|mtl| mtl.path == file.path))
            }
            Engine::PreFox => xml_controls && xml_unnamed(folder, file, &xmls),
        }
    };
    // Hand-made mip level files (`mip_levels`): a `_mip` file beside a texture of its stem
    // gives that texture's levels, the pairing the Textures task converts by. A level file
    // is held to no size rule: it is resized to every level it gives.
    let mut texture_roles: Vec<(usize, String)> = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if let Some(PlayerFile::Texture { below, .. }) = player_file(folder, file, models) {
            texture_roles.push((index, below));
        }
    }
    let belows: Vec<&str> = texture_roles
        .iter()
        .map(|(_, below)| below.as_str())
        .collect();
    let paired = mip_levels::level_files(&belows);
    // Each texture file's level files and each level file's place, by file index, and the
    // textures a valid level file gives a chain.
    let mut levels_of: mip_levels::LevelFiles = BTreeMap::new();
    let mut level_positions: BTreeSet<usize> = BTreeSet::new();
    let mut chain: BTreeSet<usize> = BTreeSet::new();
    for (texture_at, level_files) in &paired {
        let (texture_index, _) = texture_roles[*texture_at];
        for &(level_at, result) in level_files {
            let (level_index, _) = texture_roles[level_at];
            levels_of
                .entry(texture_index)
                .or_default()
                .push((level_index, result));
            // An invalid suffix is no level file but in its finding: it converts and is
            // held to the ordinary size rule.
            if result.is_ok() {
                level_positions.insert(level_index);
                chain.insert(texture_index);
            }
        }
    }
    // Collected in file order (an indexed `collect`), whatever the scheduling.
    let mut per_file: Vec<ContentPass> = files
        .par_iter()
        .enumerate()
        .map(|(index, file)| {
            let rule = size_rule.for_levels(
                file_stem(file.path.name()),
                level_positions.contains(&index),
                chain.contains(&index),
            );
            let Some(checked) = checked_as(file, rule).filter(|_| !unread(file)) else {
                return ContentPass::default();
            };
            let found = file_outcome(
                content,
                file,
                checked,
                &scope,
                Disposition::DropFolder,
                &relative(&file.path, folder),
                engine,
            );
            if chain.contains(&index) {
                found.given_levels()
            } else {
                found
            }
        })
        .collect();
    let place = MipPlace {
        scope_of: &|_| scope.clone(),
        disposition: Disposition::DropFolder,
        name: &|file| relative(&file.path, folder),
    };
    mip_level_findings(content, files, &levels_of, &mut per_file, &place);
    alpha_name_findings(content, files, &chain, &mut per_file, &place, &|_| true);
    let mut materials = BTreeMap::new();
    for found in &mut per_file {
        materials.append(&mut found.materials);
    }
    let looks_up_textures = match engine {
        // A folder an xml Error drops gets no texture finding: the member fixes the xml first,
        // and its entries may name other `.mtl` files.
        Engine::PreFox => !xml_drops_folder,
        // The `.mtl` checked is the member's source, the same whatever the target, so on Fox
        // the one a selected `.model` pairs with, the only one the pass reads there, is looked
        // up as on pre-Fox.
        Engine::Fox => true,
    };
    let own_textures;
    let textures = if linked_by.is_empty() {
        own_textures = [MtlTextures::of(
            folder,
            files,
            models,
            combined,
            face.linked_face(),
            common,
            engine,
        )];
        &own_textures[..]
    } else {
        linked_by
    };
    // The Common `.mtl` files looked up for this folder so far: two links finding one are one
    // lookup.
    let mut looked_up: BTreeSet<&ScopePath> = BTreeSet::new();
    let mut pass = ContentPass::findings_only(kit_token_names(folder, files));
    for (file, found) in files.iter().zip(per_file) {
        pass.append(found);
        pass.findings.extend(hidden_link_finding(
            folder,
            file,
            hidden_common,
            &common.files,
        ));
        if looks_up_textures
            && file.kind == FileKind::Mtl
            && let Some(read) = materials.get(&file.path)
        {
            let paired = paired_models(&pairings, &file.path, &materials, common)
                .map(|(model, used)| {
                    // On pre-Fox the `.mtl` is packed in the face and resolves in the folder
                    // alone (`prefox_face::face`).
                    let linked = match engine {
                        Engine::Fox => Some(model).filter(|model| is_common_file(model)),
                        Engine::PreFox => None,
                    };
                    (linked, used)
                })
                .collect::<Vec<_>>();
            pass.findings.extend(folder_mtl_findings(
                folder, file, read, &paired, textures, common,
            ));
        }
        if let Some((_, outcome)) = xmls.iter().find(|(xml, _)| xml.path == file.path) {
            pass.findings.extend(outcome.findings.iter().cloned());
        }
        for pairing in pairings
            .iter()
            .filter(|pairing| pairing.file.path == file.path)
        {
            pass.findings.extend(material_finding(
                pairing, folder, common, &materials, &scope,
            ));
            let common_mtl = match engine {
                // Fox has no Common model output: each linking player's Models task converts
                // the Common `.model` with this `.mtl`, so its lookup runs on his folder's
                // pass, right after the link's own finding.
                Engine::Fox => pairing.mtl.filter(|mtl| is_common_file(&mtl.path)),
                // Pre-Fox packs a Common `.mtl` once for the team and looks it up on its own
                // file (`common_mtl_findings`).
                Engine::PreFox => None,
            };
            if let Some(mtl) = common_mtl
                && looked_up.insert(&mtl.path)
                && let Some(read) = common.materials.get(&mtl.path)
            {
                let used = used_names(&pairings, &mtl.path, &materials, common);
                let places: Vec<Vec<&TexturePlace>> = textures
                    .iter()
                    .map(|textures| textures.common.of(&mtl.path))
                    .collect();
                let sources: Vec<TextureSources> = textures
                    .iter()
                    .zip(&places)
                    .map(|(textures, places)| {
                        textures.sources(&textures.common, places, &mtl.path, common)
                    })
                    .collect();
                pass.findings.extend(texture_findings(
                    mtl.path.as_str(),
                    read,
                    &used,
                    &mtl.path,
                    &sources,
                    &BTreeMap::new(),
                    &scope,
                ));
            }
        }
    }
    // An xml entry may name a `Common/` model, which is no file of the folder's.
    for pairing in pairings
        .iter()
        .filter(|pairing| !files.iter().any(|file| file.path == pairing.file.path))
    {
        pass.findings.extend(material_finding(
            pairing, folder, common, &materials, &scope,
        ));
    }
    if shows_kit(read, &pass.used_textures, &pairings, &materials, common) {
        pass.shows_kit.insert(folder.clone());
    }
    let xml_dif = xmls.iter().any(|(_, outcome)| {
        outcome.parsed.as_ref().is_some_and(|xml| {
            xml.children
                .iter()
                .any(|child| matches!(child, Child::Dif(_)))
        })
    });
    (pass, xml_dif)
}

/// What reading a member's own `face.xml` gave (`user_xml_findings`).
struct XmlOutcome {
    /// Its findings, each on the folder.
    findings: Vec<ContentFinding>,
    /// The xml, when it was read and parsed.
    parsed: Option<UserFaceXml>,
}

/// The findings of the member's own `face.xml` `file` among `files`, for the target
/// `version`, each on `scope` and never pass-through-eligible (a malformed xml can crash the
/// game): when it cannot be read, `source_read_failed`; when it does not parse, one finding
/// dropping the folder, `xml_broken` (not UTF-8, not well-formed XML), `xml_root_tag_invalid`
/// (its root is not `<config>`) or, on PES 15 to 17, `face_diff_invalid` (its `<dif>` is no face
/// diff the game reads), naming the file and the reason; else `user_face_xml::check`'s, then, in
/// a player
/// folder's `face.xml` (`kit_token_checked`), `kit_token_old` for each path holding a legacy
/// kit token (`xml_legacy_kit_paths`), with the xml.
fn user_xml_findings(
    content: &ContentSource,
    file: &FileDescriptor,
    files: &FaceFiles,
    version: PesVersion,
    scope: &IssueScope,
) -> XmlOutcome {
    let finding = |(code, disposition, context): XmlFinding| ContentFinding {
        code: code.as_str(),
        scope: scope.clone(),
        context,
        disposition,
        pass_through_eligible: false,
    };
    let unparsed = |findings| XmlOutcome {
        findings,
        parsed: None,
    };
    let bytes = match read(content, file, scope, Disposition::DropFolder) {
        Ok(bytes) => bytes,
        Err(unread) => return unparsed(vec![unread]),
    };
    let name = relative(&file.path, files.folder);
    let xml = match user_face_xml::parse(&bytes, version.engine()) {
        Ok(xml) => xml,
        Err(error) => {
            let (code, context) = match &error {
                XmlError::Utf8 | XmlError::Xml { .. } => {
                    (Code::XmlBroken, ("error", error.to_string()))
                }
                XmlError::Root(root) => (Code::XmlRootTagInvalid, ("root", root.clone())),
                XmlError::Dif(reason) => (Code::FaceDiffInvalid, ("reason", reason.to_string())),
            };
            let context = vec![("file", name), context];
            return unparsed(vec![finding((code, Disposition::DropFolder, context))]);
        }
    };
    let mut findings: Vec<ContentFinding> = user_face_xml::check(&xml, &name, files, version)
        .into_iter()
        .map(finding)
        .collect();
    let legacy_kit_paths = if kit_token_checked(&file.path) {
        xml_legacy_kit_paths(&xml)
    } else {
        Vec::new()
    };
    findings.extend(
        legacy_kit_paths
            .into_iter()
            .map(|reference| ContentFinding {
                code: Code::KitTokenOld.as_str(),
                scope: scope.clone(),
                context: vec![("file", name.clone()), ("reference", reference.to_owned())],
                disposition: Disposition::DropFolder,
                pass_through_eligible: false,
            }),
    );
    XmlOutcome {
        findings,
        parsed: Some(xml),
    }
}

/// The `path` and `material` values of `xml`'s `<model>` entries naming a file of the export
/// (`materials::names_export_file`) and holding a legacy kit token
/// (`aesthetics_export::legacy_kit_tokens`), as written, each distinct value once in
/// source order: the paths `kit_token_old` refuses in a member's own `face.xml`.
fn xml_legacy_kit_paths(xml: &UserFaceXml) -> Vec<&str> {
    let mut paths: Vec<&str> = Vec::new();
    for child in &xml.children {
        let Child::Model(model) = child else {
            continue;
        };
        for value in [model.attribute("path"), model.attribute("material")]
            .into_iter()
            .flatten()
        {
            if names_export_file(value)
                && !legacy_kit_tokens(value).is_empty()
                && !paths.contains(&value)
            {
                paths.push(value);
            }
        }
    }
    paths
}

/// Whether `file`, of the model folder at `folder` whose own
/// `face.xml` files are `xmls`, is a model or a `.mtl` the face those xmls control does not
/// pack: an FMDL, which such a face never converts (a reference resolves a `.model` alone,
/// `xml_model_not_found` otherwise), a file where it takes no role (`role_position`), or one
/// no entry names, by its `path` for a
/// `.model` and its `material` for a `.mtl`, a `kitN` name naming every member of its set
/// (`user_face_xml::names_file`, the rule of `xml_model_unlisted` and of the face task), but
/// for the hair, which the game loads by name (`loaded_by_name`).
/// False for any other file.
fn xml_unnamed(
    folder: &ScopePath,
    file: &FileDescriptor,
    xmls: &[(&FileDescriptor, XmlOutcome)],
) -> bool {
    let attribute = match file.kind {
        FileKind::Model(ModelFormat::Fmdl) => return true,
        FileKind::Model(ModelFormat::PesModel) => "path",
        FileKind::Mtl => "material",
        FileKind::Model(ModelFormat::Gltf)
        | FileKind::Texture
        | FileKind::Skl
        | FileKind::Fclo
        | FileKind::Xml
        | FileKind::MaterialsToml
        | FileKind::Bin
        | FileKind::SharedLink(_)
        | FileKind::CommonLink
        | FileKind::CopyLink
        | FileKind::Marker(_)
        | FileKind::Metadata(_)
        | FileKind::Other => return false,
    };
    let named = xmls
        .iter()
        .filter_map(|(_, outcome)| outcome.parsed.as_ref())
        .flat_map(|xml| &xml.children)
        .filter_map(|child| match child {
            Child::Model(model) => model.attribute(attribute),
            Child::Dif(_) | Child::Other(_) => None,
        })
        .any(|value| names_file(value, &relative(&file.path, folder)));
    let packed = named || loaded_by_name(&relative(&file.path, folder));
    !(packed && role_position(folder, file))
}

/// The `.model` files among `files`, those of the model folder at `folder`, that the folder's
/// own `face.xml` files list, each with the `.mtl` its entry names (`user_face_xml::resolve`),
/// for `model_material_undefined` to compare: the xml overrides the search. An entry naming no
/// `material`, or one the compiler cannot resolve, is compared with nothing, and a `material`
/// naming no file is `xml_model_not_found` already. The hair the game loads by name comes last,
/// with `hair.mtl` (`hair_file`) and not compared, unless an entry names a `.mtl` for it. The
/// caller asks only when no xml drops the folder.
fn listed_materials<'a>(
    xmls: &[(&FileDescriptor, XmlOutcome)],
    files: &'a [FileDescriptor],
    common: &'a KeptCommon,
    folder: &'a ScopePath,
) -> Vec<Pairing<'a>> {
    // The shared face's files are not the folder's own: a model there is checked in that
    // folder's pass.
    let face_files = FaceFiles {
        own: files,
        linked_face: None,
        common: &common.files,
        template_common: &common.template_paths,
        folder,
    };
    let model_kind = FileKind::Model(ModelFormat::PesModel);
    let mut listed: Vec<Pairing> = xmls
        .iter()
        .filter_map(|(_, outcome)| outcome.parsed.as_ref())
        .flat_map(|xml| &xml.children)
        .filter_map(|child| match child {
            Child::Model(model) => Some(model),
            Child::Dif(_) | Child::Other(_) => None,
        })
        .filter_map(|model| {
            let path = reference(model.attribute("path")?);
            let listed = resolve(&path, &face_files, model_kind)?;
            let material = reference(model.attribute("material")?);
            let mtl = resolve(&material, &face_files, FileKind::Mtl)?;
            Some(Pairing {
                file: listed,
                named: &listed.path,
                model: Some(&listed.path),
                mtl: Some(mtl),
                compared: true,
            })
        })
        .collect();
    if let Some(mtl) = hair_file(HAIR_MATERIAL, FileKind::Mtl, &face_files) {
        for name in HAIR_MODELS {
            let hair = hair_file(name, model_kind, &face_files)
                .filter(|hair| listed.iter().all(|pairing| pairing.file.path != hair.path));
            listed.extend(hair.map(|hair| Pairing {
                file: hair,
                named: &hair.path,
                model: Some(&hair.path),
                mtl: Some(mtl),
                compared: false,
            }));
        }
    }
    listed
}

/// How the `texture_mip_*` findings on the files of one place are given: a model folder's
/// share its folder scope and drop it, a `Common/` file's are its own and drop it alone.
struct MipPlace<'a> {
    /// The scope of a finding on a file.
    scope_of: &'a dyn Fn(&FileDescriptor) -> IssueScope,
    /// What an Error drops.
    disposition: Disposition,
    /// The name a finding gives a file.
    name: &'a dyn Fn(&FileDescriptor) -> String,
}

/// The `texture_mip_*` findings of one folder's hand-made mip pairing
/// (`mip_levels::level_files`), appended to each file's pass in `per_file`, aligned with
/// `files`, as `place` gives them: `texture_mip_invalid` on a level file whose suffix is
/// invalid, `texture_mip_overlap` on a texture two of its level files give one level of, and
/// `texture_mip_level_missing` on a level file naming a level past the texture's smallest.
fn mip_level_findings(
    content: &ContentSource,
    files: &[FileDescriptor],
    levels_of: &mip_levels::LevelFiles,
    per_file: &mut [ContentPass],
    place: &MipPlace,
) {
    let &MipPlace {
        scope_of,
        disposition,
        name,
    } = place;
    for (&texture_index, level_files) in levels_of {
        // An invalid suffix is a finding whatever the texture's bytes say.
        for &(level_index, result) in level_files {
            if result.is_err() {
                per_file[level_index].findings.push(ContentFinding {
                    code: Code::TextureMipInvalid.as_str(),
                    scope: scope_of(&files[level_index]),
                    context: vec![("file", name(&files[level_index]))],
                    disposition,
                    pass_through_eligible: true,
                });
            }
        }
        // The overlap and missing-level findings need the texture's smallest level, the
        // last of its full chain's, from its header's width and height; a texture whose
        // header cannot be read already has its own finding.
        let texture = &files[texture_index];
        let Some(probe) = texture_probe(content, texture, &scope_of(texture), disposition) else {
            continue;
        };
        let smallest = dds_convert::chain_len(probe.width, probe.height) - 1;
        // The first pair of level files sharing a level the texture has (levels 0 to
        // `smallest`): touching ranges share none.
        let ranges: Vec<(usize, u32, u32)> = level_files
            .iter()
            .filter_map(|&(index, result)| {
                let Ok(levels) = result else {
                    return None;
                };
                let last = levels.last.unwrap_or(u32::MAX).min(smallest);
                (levels.first <= last).then_some((index, levels.first, last))
            })
            .collect();
        'pairs: for first in 0..ranges.len() {
            for second in first + 1..ranges.len() {
                let (a, a_first, a_last) = ranges[first];
                let (b, b_first, b_last) = ranges[second];
                if a_first.max(b_first) <= a_last.min(b_last) {
                    per_file[texture_index].findings.push(ContentFinding {
                        code: Code::TextureMipOverlap.as_str(),
                        scope: scope_of(texture),
                        context: vec![
                            ("file", name(&files[texture_index])),
                            (
                                "levels",
                                format!("{}, {}", name(&files[a]), name(&files[b])),
                            ),
                        ],
                        disposition,
                        pass_through_eligible: true,
                    });
                    break 'pairs;
                }
            }
        }
        for &(level_index, result) in level_files {
            let Ok(levels) = result else {
                continue;
            };
            // The level past the smallest the file names: its last for `_mipN` and
            // `_mipN-M`, its first for `_mipN+`.
            if levels.last.unwrap_or(levels.first) > smallest {
                per_file[level_index].findings.push(ContentFinding {
                    code: Code::TextureMipLevelMissing.as_str(),
                    scope: scope_of(&files[level_index]),
                    context: vec![
                        ("file", name(&files[level_index])),
                        ("smallest", smallest.to_string()),
                    ],
                    disposition: Disposition::Keep,
                    pass_through_eligible: false,
                });
            }
        }
    }
}

/// The `texture_mip_*` findings of `_mips_alpha` names among `files`, appended to each
/// file's pass in `per_file`, aligned with `files`, as `place` gives them:
/// `texture_mip_invalid` on a file whose list is malformed or sits on a normal-role base (the
/// file stays an ordinary texture of its whole stem), `texture_mip_level_missing` on a usable
/// list holding more values than the levels the texture is written with. `chained` holds the
/// indexes of the textures that a level file gives the full chain; `include` keeps the call to
/// the files the place reads.
fn alpha_name_findings(
    content: &ContentSource,
    files: &[FileDescriptor],
    chained: &BTreeSet<usize>,
    per_file: &mut [ContentPass],
    place: &MipPlace,
    include: &dyn Fn(&FileDescriptor) -> bool,
) {
    let &MipPlace {
        scope_of,
        disposition,
        name,
    } = place;
    for (index, file) in files.iter().enumerate() {
        if file.kind != FileKind::Texture || !include(file) {
            continue;
        }
        // The file's own name alone: a folder above it may be named as a list.
        let stem = file_stem(file.path.name());
        let Some((base, result)) = aesthetics_export::mips_alpha(stem) else {
            continue;
        };
        if result.is_err() || texture_role(base) == TextureRole::Normal {
            per_file[index].findings.push(ContentFinding {
                code: Code::TextureMipInvalid.as_str(),
                scope: scope_of(file),
                context: vec![("file", name(file))],
                disposition,
                pass_through_eligible: true,
            });
            continue;
        }
        let Ok(values) = result else {
            continue;
        };
        let Some(probe) = texture_probe(content, file, &scope_of(file), disposition) else {
            continue;
        };
        // A DDS or FTEX of two levels or more keeps them; any other texture gets the full
        // chain. A list of one value makes no levels for a DDS or FTEX of one, but it is never
        // too long either.
        let levels = if chained.contains(&index) || probe.mipmaps == 1 {
            dds_convert::chain_len(probe.width, probe.height)
        } else {
            probe.mipmaps
        };
        if values.len() > levels as usize {
            per_file[index].findings.push(ContentFinding {
                code: Code::TextureMipLevelMissing.as_str(),
                scope: scope_of(file),
                context: vec![("file", name(file)), ("smallest", (levels - 1).to_string())],
                disposition: Disposition::Keep,
                pass_through_eligible: false,
            });
        }
    }
}

/// What `texture`'s header says, or `None` when its bytes or header cannot be read: the
/// file's own finding already says why.
fn texture_probe(
    content: &ContentSource,
    texture: &FileDescriptor,
    scope: &IssueScope,
    disposition: Disposition,
) -> Option<Probe> {
    let bytes = read(content, texture, scope, disposition).ok()?;
    let format = texture_format(texture.path.name())?;
    dds_convert::probe(&bytes, format).ok()
}

/// The bytes of `file`, or, when they cannot be read, its `source_read_failed` on `scope`
/// with `disposition`, never eligible: there is nothing to keep.
fn read(
    content: &ContentSource,
    file: &FileDescriptor,
    scope: &IssueScope,
    disposition: Disposition,
) -> Result<Vec<u8>, ContentFinding> {
    content
        .read(file.source.as_str())
        .map_err(|failure| ContentFinding {
            code: Code::SourceReadFailed.as_str(),
            scope: scope.clone(),
            context: vec![("path", failure.path), ("error", failure.error)],
            disposition,
            pass_through_eligible: false,
        })
}

/// Whether the Export upgrader respells a legacy kit token in the file at export path `path`,
/// in its name and in the paths it names: it does for a file below a player folder
/// (`Players/<folder>/`), a Boots or Gloves folder (`Boots/<folder>/`, `Gloves/<folder>/`)
/// or in `Common/`, and for no other (a shared face folder's, a collar's). `kit_token_old`
/// checks exactly these files: refusing a token anywhere else would send the member to an
/// upgrade that leaves it as written. The upgrader's half of this rule is its
/// `respell_outputs`. Of the paths a file names, the upgrader respells a model's and a
/// `.mtl`'s in these folders, and a `face.xml`'s only in a player folder's own: a shared face
/// folder's, which the compiler reads too, it leaves as written. The root folders are matched
/// in any letter case, as the export's content folders are.
fn kit_token_checked(path: &ScopePath) -> bool {
    let mut segments = path.segments();
    let root = segments.next().unwrap_or_default();
    let is = |name: &str| root.eq_ignore_ascii_case(name);
    // How many segments below the root the file needs: a model folder's own name is not
    // respelled, so a player, Boots or Gloves file sits below its folder.
    let depth = if is("Players") || is("Boots") || is("Gloves") {
        2
    } else if is(COMMON) {
        1
    } else {
        return false;
    };
    segments.count() >= depth
}

/// The outermost names below the folder at `folder` (its export path) holding a legacy kit
/// token, among its `files` the upgrader respells (`kit_token_checked`), as export paths:
/// each file's or subfolder's outermost such name, once (folded), in file order. A subfolder
/// so named stands for every file below it: the fix, an upgrade, is the same for all of them.
/// The folder's own name is not checked: the Export upgrader respells the names below a
/// player, Boots, Gloves or `Common/` folder and keeps that folder's own, so refusing it would
/// send the member to a tool that changes nothing.
fn legacy_token_names<'a>(folder: &str, files: &'a [FileDescriptor]) -> Vec<&'a str> {
    // Below the folder: past its path and the `/` after it.
    let below = folder.len() + 1;
    let mut seen = BTreeSet::new();
    files
        .iter()
        .filter(|file| kit_token_checked(&file.path))
        .filter_map(|file| {
            let path = file.path.as_str();
            let name = &path[..below + legacy_token_name_end(path.get(below..)?)?];
            seen.insert(vtree::fold_name(name)).then_some(name)
        })
        .collect()
}

/// `kit_token_old` on the model folder `folder` (a player's or a shared one) for each
/// outermost name holding a legacy kit token (`legacy_token_names`), naming the name's path
/// in the export and dropping the folder.
fn kit_token_names(folder: &ScopePath, files: &[FileDescriptor]) -> Vec<ContentFinding> {
    legacy_token_names(folder.as_str(), files)
        .into_iter()
        .map(|path| {
            kit_token_name_finding(
                IssueScope::Folder(folder.clone()),
                Disposition::DropFolder,
                path,
            )
        })
        .collect()
}

/// `kit_token_old` for each outermost name in `Common/` holding a legacy kit token
/// (`legacy_token_names`), with that name's path: a file's on the file, which drops it
/// alone, and a subfolder's on the subfolder, which drops every file below it.
fn common_kit_token_names(common: &[FileDescriptor]) -> Vec<ContentFinding> {
    legacy_token_names(COMMON, common)
        .into_iter()
        .map(|name| {
            let (scope, disposition) = match common.iter().find(|file| file.path.as_str() == name) {
                Some(file) => (IssueScope::File(file.path.clone()), Disposition::DropFile),
                None => (
                    IssueScope::Folder(
                        ScopePath::new(name)
                            .expect("a file's export path cut before a `/` is a valid path"),
                    ),
                    Disposition::DropFolder,
                ),
            };
            kit_token_name_finding(scope, disposition, name)
        })
        .collect()
}

/// The `Common/` folder's export path.
const COMMON: &str = "Common";

/// The `kit_token_old` finding on `scope` for the name at export path `path`.
fn kit_token_name_finding(
    scope: IssueScope,
    disposition: Disposition,
    path: &str,
) -> ContentFinding {
    ContentFinding {
        code: Code::KitTokenOld.as_str(),
        scope,
        context: vec![("path", path.to_owned())],
        disposition,
        pass_through_eligible: false,
    }
}

/// Whether the export path `path` is the name at export path `name` or below it.
fn at_or_below(path: &str, name: &str) -> bool {
    path.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The end, in bytes, of the outermost `/`-separated name of `path` holding a legacy kit
/// token (`aesthetics_export::legacy_kit_tokens`), so that `path` cut there is that name's
/// path; `None` when no name of it holds one. A token never holds a `/`, so the name is the
/// one the first token stands in.
fn legacy_token_name_end(path: &str) -> Option<usize> {
    let start = legacy_kit_tokens(path).first()?.start;
    Some(
        path[start..]
            .find('/')
            .map_or(path.len(), |slash| start + slash),
    )
}

/// `path` below `folder`, its subfolder kept (`face/hair.fmdl`): how a finding on a folder
/// names one of its files.
pub(crate) fn relative(path: &ScopePath, folder: &ScopePath) -> String {
    path.segments()
        .skip(folder.segments().count())
        .collect::<Vec<_>>()
        .join("/")
}

/// How a finding on the model folder at `folder` names the file at `path`: below the folder
/// (`relative`), or by its export path when it sits outside it — in `Common/`
/// (`Common/legs.model`, `Common/refkit/oral_arm_win32.model`, which a member's `face.xml`
/// may name), or in a shared folder the task's folder combines or converts.
pub(crate) fn named_on_folder(path: &ScopePath, folder: &ScopePath) -> String {
    let below_folder = path
        .segments()
        .take(folder.segments().count())
        .eq(folder.segments());
    if below_folder {
        relative(path, folder)
    } else {
        path.as_str().to_owned()
    }
}

/// The size in the game's video memory of the file named `name`, read as `checked`, from its
/// `bytes` (`ContentPass::vram`): nothing for a file giving another texture its hand-made mip
/// levels, since the game loads that texture alone. `None` for a model or a logo that is not
/// wrapped, and for a texture whose header gives no size.
fn vram_size(checked: Checked, name: &str, bytes: &[u8]) -> Option<VramSize> {
    if let Checked::Texture(_, SizeRule::MipLevel) = checked {
        return Some(VramSize {
            bytes: 0,
            assumed_dxt5: None,
        });
    }
    if let Some(unpacked) = wezlib::unpacked_len(bytes) {
        return Some(VramSize {
            bytes: u64::from(unpacked),
            assumed_dxt5: None,
        });
    }
    let Checked::Texture(format, rule) = checked else {
        return None;
    };
    let stem = file_stem(name);
    let always_dxt5 = rule == SizeRule::Portrait
        || texture_role(stem) == TextureRole::Normal
        || mip_levels::alpha_name(stem).is_some();
    dds_convert::vram_size(bytes, format, always_dxt5).ok()
}

/// The findings of `file`, read as `checked`, each on `scope` and naming the file `name`. A
/// model or material set gets one per code its format crate's check fires, with the summed
/// count (an Error with `disposition`, pass-through-eligible unless it is the far vertex; a
/// Warning or an Info `Keep`); one that does not parse is `model_broken` or `mtl_broken`, with
/// `disposition` and never eligible: there is nothing to pack. A texture gets at most one
/// (`texture_finding`), with `disposition`. A logo source that does not decode is
/// `logo_file_invalid`, with `disposition` and never eligible: no logo can be made from it. A
/// file that cannot be read is `source_read_failed`, with `disposition` and never eligible.
///
/// A model in the other engine's format than `engine`, which is converted, is not held to the
/// mesh limits of the format it comes in (`MESH_LIMIT_CODES`).
///
/// For a target of `engine` PES 15-17, an FMDL that parses and whose every mesh is hidden
/// (`model::ModelRead::hidden`) also gets `model_hidden_dropped`, after its format findings: an
/// Info on the file itself that drops the file alone, whatever `scope` and `disposition` are,
/// and never passes through. Its conversion would leave nothing of it, and dropping it here,
/// before any task is planned, keeps every task from naming it: the task converting a model is
/// not always the one naming it (a Common model's linking face, a shared folder's merge).
///
/// The pass returned holds those findings, and `file` among its weighted models when it is a
/// model that parses and that the hand split may take apart (`ContentPass::hand_weighted`),
/// among its metal models when it is an FMDL that parses and holds a metal material
/// (`ContentPass::metal_models`),
/// among its hidden models when it gets `model_hidden_dropped` (`ContentPass::hidden_models`),
/// with its material names when it is a pre-Fox model or material set that parses
/// (`ContentPass::materials`), and, unless it is a logo, with its VRAM size (`ContentPass::vram`)
/// when its bytes give one.
fn file_outcome(
    content: &ContentSource,
    file: &FileDescriptor,
    checked: Checked,
    scope: &IssueScope,
    disposition: Disposition,
    name: &str,
    engine: Engine,
) -> ContentPass {
    let finding = |code: &'static str,
                   context: Vec<(&'static str, String)>,
                   disposition: Disposition,
                   pass_through_eligible: bool| ContentFinding {
        code,
        scope: scope.clone(),
        context,
        disposition,
        pass_through_eligible,
    };
    let bytes = match read(content, file, scope, disposition) {
        Ok(bytes) => bytes,
        Err(unread) => return ContentPass::findings_only(vec![unread]),
    };
    let vram = vram_size(checked, name, &bytes)
        .map(|size| (file.path.clone(), size))
        .into_iter()
        .collect();
    let kind = match checked {
        Checked::Model(kind) => kind,
        Checked::Texture(format, rule) => {
            let stem = mip_levels::texture_stem(file_stem(name));
            let found = texture_finding(format, rule, stem, &bytes)
                .map(|code| {
                    // A renamed file cannot be converted as the format its name declares, nor
                    // can one whose header cannot be read or whose codec or kind the converter
                    // refuses: packed, each would fail its task; nor can a pre-Fox side that is
                    // no multiple of 4 be kept: a texture the compile writes block-compressed
                    // is one Direct3D 9 cannot create at such a size. A texture of another
                    // odd size converts, and what the game makes of it is the member's risk.
                    let eligible = !matches!(
                        code,
                        Code::TextureTypeMismatch
                            | Code::TextureUnreadable
                            | Code::TextureCodecUnsupported
                            | Code::TextureNotDiv4
                    );
                    let mut context = vec![("file", name.to_owned())];
                    if code == Code::TextureTypeMismatch
                        && let Some(extension) = signature_extension(&bytes)
                    {
                        context.push(("format", extension.to_owned()));
                    }
                    finding(code.as_str(), context, disposition, eligible)
                })
                .into_iter()
                .collect();
            return ContentPass {
                findings: found,
                vram,
                ..ContentPass::default()
            };
        }
        Checked::Logo(format, fit, largest) => {
            let found = match dds_convert::decode(&bytes, format) {
                Ok(decoded) => {
                    logo_upscaled(decoded.width, decoded.height, fit, largest).then(|| {
                        let context = vec![
                            ("file", name.to_owned()),
                            ("size", format!("{}x{}", decoded.width, decoded.height)),
                            ("target", largest.to_string()),
                        ];
                        finding(
                            Code::LogoUpscaled.as_str(),
                            context,
                            Disposition::Keep,
                            false,
                        )
                    })
                }
                Err(error) => Some(finding(
                    LOGO_FILE_INVALID,
                    vec![("file", name.to_owned()), ("error", error.to_string())],
                    disposition,
                    false,
                )),
            };
            return ContentPass::findings_only(found.into_iter().collect());
        }
    };
    let read = match fired(kind, &bytes) {
        Ok(read) => read,
        Err(error) => {
            let broken = match kind {
                ModelKind::Fmdl | ModelKind::PreFoxModel => Code::ModelBroken,
                ModelKind::Mtl => Code::MtlBroken,
            };
            return ContentPass {
                findings: vec![finding(
                    broken.as_str(),
                    vec![("file", name.to_owned()), ("error", error)],
                    disposition,
                    false,
                )],
                vram,
                ..ContentPass::default()
            };
        }
    };
    let mut findings: Vec<ContentFinding> = summed(read.fired)
        .into_iter()
        .filter(|rule| !kind.is_converted_for(engine) || !MESH_LIMIT_CODES.contains(&rule.code))
        .map(|rule| {
            let far = FAR_VERTEX_CODES.contains(&rule.code);
            let code = if far {
                Code::VertexTooFarFromOrigin.as_str()
            } else {
                rule.code
            };
            let context = vec![("file", name.to_owned()), ("count", rule.count.to_string())];
            if rule.error {
                // Pass-through packs the file as it is; far geometry lags the whole matchday.
                finding(code, context, disposition, !far)
            } else {
                finding(code, context, Disposition::Keep, false)
            }
        })
        .collect();
    for found in &read.common_directories {
        // The export's spelling, refused wherever the FMDL sits: never passed through.
        findings.push(finding(
            Code::FmdlCommonPathInvalid.as_str(),
            vec![
                ("model", name.to_owned()),
                ("texture", found.texture.clone()),
                ("directory", found.directory.clone()),
            ],
            disposition,
            false,
        ));
    }
    for texture in &read.old_kit_names {
        // The old spelling, refused as the Common one is: never passed through.
        findings.push(finding(
            Code::DummyKitNameOld.as_str(),
            vec![("model", name.to_owned()), ("texture", texture.clone())],
            disposition,
            false,
        ));
    }
    // A `Common/` model keeps every game directory, a player, Boots or Gloves one only
    // the two the Export upgrader does (`names_export_directory`), so `Common/`'s
    // reports only the paths its own rule admits (`in_common`).
    let in_common = file
        .path
        .segments()
        .next()
        .is_some_and(|root| root.eq_ignore_ascii_case(COMMON));
    let legacy_kit_paths = if kit_token_checked(&file.path) {
        read.legacy_kit_paths
            .iter()
            .filter(|path| !in_common || path.in_common)
            .map(|path| path.texture.as_str())
            .collect()
    } else {
        Vec::new()
    };
    for reference in legacy_kit_paths {
        findings.push(finding(
            Code::KitTokenOld.as_str(),
            vec![
                ("file", name.to_owned()),
                ("reference", reference.to_owned()),
            ],
            disposition,
            false,
        ));
    }
    // On Fox the file is packed as it is, the game drawing nothing of it as the member saw.
    let dropped_hidden = match engine {
        Engine::PreFox => read.hidden,
        Engine::Fox => false,
    };
    let mut hidden_models = BTreeSet::new();
    if dropped_hidden {
        findings.push(ContentFinding {
            code: Code::ModelHiddenDropped.as_str(),
            scope: IssueScope::File(file.path.clone()),
            context: vec![("file", name.to_owned())],
            disposition: Disposition::DropFile,
            pass_through_eligible: false,
        });
        hidden_models.insert(file.path.clone());
    }
    let may_split = read.hand_weighted
        && (named_package(file) != ModelPackage::Gloves || read.body_only_weighted);
    let hand_weighted = may_split.then(|| file.path.clone()).into_iter().collect();
    let mut metal_models = BTreeSet::new();
    if read.metal {
        metal_models.insert(file.path.clone());
    }
    let mut materials = BTreeMap::new();
    let mut used_textures = BTreeMap::new();
    match kind {
        ModelKind::PreFoxModel | ModelKind::Mtl => {
            materials.insert(file.path.clone(), read.materials);
        }
        ModelKind::Fmdl => {
            used_textures.insert(file.path.clone(), read.used_textures);
        }
    }
    ContentPass {
        findings,
        hand_weighted,
        metal_models,
        materials,
        used_textures,
        shows_kit: BTreeSet::new(),
        hidden_models,
        settings: BTreeMap::new(),
        settings_refused: BTreeSet::new(),
        vram,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::slice;

    use aesthetics_export::test_exports::TestExport;
    use aesthetics_export::{Disposition, IssueScope};
    use dds_convert::{BlockCodec, Blocks, Decoded, encode_dds, source_hash};
    use fmdl::{FmdlFile, Model};
    use pipeline::MemoryBudget;
    use studio_core::ExportId;
    use vtree::ScopePath;

    use super::*;
    use crate::made_sizes::MadeSizes;
    use crate::reader::{ExportSource, SourceKind};
    use crate::test_files::{clean_files, clean_model};
    use crate::testing::{resolved_export, scratch, shrink};

    /// The bytes of `tests/fixtures/<relative>`.
    pub(super) fn fixture(relative: &str) -> Vec<u8> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(relative),
        )
        .unwrap()
    }

    /// The bytes of `pes_model`'s fixture `name`: real pre-Fox models and material sets,
    /// which this crate's own fixtures do not hold (`pes_model/tests/fixtures/README.md`).
    pub(super) fn pre_fox_fixture(name: &str) -> Vec<u8> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../libs/pes_model/tests/fixtures")
                .join(name),
        )
        .unwrap()
    }

    /// The bytes of the tracer player's file `name`.
    pub(super) fn tracer_file(name: &str) -> Vec<u8> {
        fixture(&format!(
            "tracer/studio/egg Midcup Tracer/Players/05 - The Chad Stormworks Player/{name}"
        ))
    }

    /// The tracer's boots model with one vertex 6000 units from the origin.
    pub(super) fn far_boots() -> Vec<u8> {
        fixture("deep/boots_far.fmdl")
    }

    #[test]
    fn a_folder_names_its_own_file_below_it_and_an_outside_one_by_its_export_path() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let named = |path: &str| named_on_folder(&ScopePath::new(path).unwrap(), &folder);
        assert_eq!(named("Players/05 - A/boots.fmdl"), "boots.fmdl");
        assert_eq!(named("Players/05 - A/face/hat.model"), "face/hat.model");
        assert_eq!(named("Common/legs.model"), "Common/legs.model");
        // A subfolder's file, which a member's `face.xml` may name, keeps its whole path.
        assert_eq!(
            named("Common/refkit/oral_thigh_win32.model"),
            "Common/refkit/oral_thigh_win32.model"
        );
        // A shared folder's model a player's task converts, and one of a folder whose name
        // merely starts with the player's.
        assert_eq!(named("Faces/Round/hat.fmdl"), "Faces/Round/hat.fmdl");
        assert_eq!(
            named("Players/05 - AB/hat.fmdl"),
            "Players/05 - AB/hat.fmdl"
        );
        let boots = ScopePath::new("Boots/Mud").unwrap();
        assert_eq!(
            named_on_folder(&ScopePath::new("Boots/Mud/boots.fmdl").unwrap(), &boots),
            "boots.fmdl"
        );
    }

    /// The tracer's own boots model, all of it near the origin; 1662 of its vertices carry
    /// weights that sum to neither 255 nor 0 (1626, 18 and 18 in its three meshes).
    pub(super) fn tracer_boots() -> Vec<u8> {
        tracer_file("boots.fmdl")
    }

    /// The Fox model `bytes` with `edit` applied, written back through `fmdl`.
    pub(super) fn edited(bytes: &[u8], edit: impl FnOnce(&mut Model)) -> Vec<u8> {
        let mut model = Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap();
        edit(&mut model);
        model.to_file().unwrap().write()
    }

    /// The tracer's right glove, in which `fmdl`'s check finds nothing, with its mesh holding
    /// 21846 faces (its first, repeated), one over the hard limit: one
    /// `fmdl_mesh_over_face_limit`, an Error. (`fmdl` refuses to write a face naming a
    /// vertex that does not exist, or a mesh no group lists.)
    pub(super) fn glove_over_the_face_limit() -> Vec<u8> {
        edited(&tracer_file("glove_r.fmdl"), |model| {
            let mesh = &mut model.meshes[0];
            mesh.faces = vec![mesh.faces[0]; 21_846];
        })
    }

    /// The deep pass for PES 21 over the folder export `co Midcup Deep` at `root`, holding `files`
    /// (path, bytes) and listing `unwritten` too, which is not on disk; the structure pass
    /// finds nothing in it.
    pub(super) fn findings_of(
        root: &Path,
        files: &[(&str, Vec<u8>)],
        unwritten: &[&str],
    ) -> Vec<ContentFinding> {
        findings_for(PesVersion::Pes21, root, files, unwritten, &[])
    }

    /// `findings_of` for PES `version`, the structure pass finding exactly the codes
    /// `structure_codes` (a kit inheriting from `all/` is `kit_textures_inherited`).
    pub(super) fn findings_for(
        version: PesVersion,
        root: &Path,
        files: &[(&str, Vec<u8>)],
        unwritten: &[&str],
        structure_codes: &[&str],
    ) -> Vec<ContentFinding> {
        pass_for(version, root, files, unwritten, structure_codes).findings
    }

    /// `findings_for`'s whole pass, the weighted FMDLs with the findings.
    pub(super) fn pass_for(
        version: PesVersion,
        root: &Path,
        files: &[(&str, Vec<u8>)],
        unwritten: &[&str],
        structure_codes: &[&str],
    ) -> ContentPass {
        export_pass(
            "co Midcup Deep",
            None,
            version,
            root,
            files,
            unwritten,
            structure_codes,
        )
    }

    /// `pass_for` over the folder export `name`, whose `players.txt` is `players_txt`.
    fn export_pass(
        name: &str,
        players_txt: Option<&[u8]>,
        version: PesVersion,
        root: &Path,
        files: &[(&str, Vec<u8>)],
        unwritten: &[&str],
        structure_codes: &[&str],
    ) -> ContentPass {
        let export = written(name, players_txt, root, files, unwritten);
        let (resolved, codes) = resolved_export(&export, true);
        assert_eq!(codes, structure_codes, "the structure pass's findings");
        pass_over(name, root, &resolved.export, version)
    }

    /// The folder export `name` for PES 21, the version `resolved_export` validates for:
    /// `files`, `players_txt` as its `players.txt` and the files it still lacks to be clean are
    /// written below `root`, and `unwritten` is listed at one byte each. Each written file is
    /// held with its bytes, so its listed size is the one on disk, a `notes.txt` or roster
    /// among them is in the small metadata, and the export lacks nothing more.
    fn written(
        name: &str,
        players_txt: Option<&[u8]>,
        root: &Path,
        files: &[(&str, Vec<u8>)],
        unwritten: &[&str],
    ) -> TestExport {
        let mut given = TestExport::new(name, PesVersion::Pes21);
        for (path, bytes) in files {
            given = given.file(path, bytes.clone());
        }
        if let Some(bytes) = players_txt {
            given = given.file("players.txt", bytes);
        }
        for path in unwritten {
            given = given.sized(path, 1);
        }
        let mut written = TestExport::new(name, PesVersion::Pes21);
        for (path, bytes) in given.files(clean_files()) {
            if unwritten.contains(&path.as_str()) {
                written = written.sized(&path, 1);
                continue;
            }
            let on_disk = root.join(&path);
            fs::create_dir_all(on_disk.parent().unwrap()).unwrap();
            fs::write(on_disk, &bytes).unwrap();
            written = written.file(&path, bytes);
        }
        written
    }

    /// The deep pass over `export`, the folder export `name` at `root`, for `version`.
    fn pass_over(
        name: &str,
        root: &Path,
        export: &ValidatedAestheticsExport,
        version: PesVersion,
    ) -> ContentPass {
        let content = content_of(name, root);
        content_findings(export, &content, version, &XmlMaterials::new(), None, false)
    }

    /// The files of the folder export `name` at `root`, for a pass to read.
    fn content_of(name: &str, root: &Path) -> ContentSource {
        let source = ExportSource {
            export_id: ExportId(0),
            path: root.to_path_buf(),
            kind: SourceKind::Folder,
            file_name: name.to_owned(),
            display_name: name.to_owned(),
            team_name: None,
        };
        ContentSource::new(&source, &MemoryBudget::new(1 << 30))
    }

    /// What `follow_xmls` finds for PES `version` in the folder export `name` at `root`, holding
    /// `files`, the structure pass finding nothing in it.
    pub(super) fn followed(
        name: &str,
        version: PesVersion,
        root: &Path,
        files: &[(&str, Vec<u8>)],
    ) -> FollowedXmls {
        let export = written(name, None, root, files, &[]);
        let (resolved, codes) = resolved_export(&export, true);
        assert_eq!(codes, Vec::<&str>::new(), "the structure pass's findings");
        follow_xmls(&resolved.export, &content_of(name, root), version)
    }

    /// The bytes of `tests/fixtures/textures/<name>`, described in
    /// `tests/fixtures/textures/README.md`.
    pub(super) fn texture(name: &str) -> Vec<u8> {
        fixture(&format!("textures/{name}"))
    }

    /// A single-level BC1 DDS of `width`x`height`, its blocks zero: built from the blocks, so
    /// nothing is encoded.
    pub(super) fn bc1_dds(width: u32, height: u32) -> Vec<u8> {
        bc1_dds_levels(width, height, 1)
    }

    /// `bc1_dds` with `levels` mip levels, each `max(1, side >> level)`, its block count the
    /// level's size rounded up to whole 4x4 blocks.
    pub(super) fn bc1_dds_levels(width: u32, height: u32, levels: u32) -> Vec<u8> {
        let mut mips = Vec::new();
        let mut blocks = Vec::new();
        for level in 0..levels {
            let w = width.checked_shr(level).unwrap_or(0).max(1);
            let h = height.checked_shr(level).unwrap_or(0).max(1);
            mips.push(vec![0; (w * h * 4) as usize]);
            blocks.push(vec![0; (w.div_ceil(4) * h.div_ceil(4) * 8) as usize]);
        }
        let decoded = Decoded {
            width,
            height,
            mips,
            blocks: Some(Blocks {
                codec: BlockCodec::Bc1,
                mips: blocks,
            }),
            authored_mips: true,
            uncompressed: false,
        };
        encode_dds(&decoded, BlockCodec::Bc1).unwrap()
    }

    /// The texture finding `code` on `scope` about the file `file`.
    pub(super) fn texture_finding_on(
        code: &'static str,
        scope: &IssueScope,
        file: &str,
        disposition: Disposition,
        pass_through_eligible: bool,
    ) -> ContentFinding {
        ContentFinding {
            code,
            scope: scope.clone(),
            context: vec![("file", file.to_owned())],
            disposition,
            pass_through_eligible,
        }
    }

    /// `texture_finding_on` for `texture_type_mismatch`, whose context also names the
    /// format the bytes are.
    pub(super) fn texture_mismatch_on(
        scope: &IssueScope,
        file: &str,
        format: &str,
        disposition: Disposition,
    ) -> ContentFinding {
        ContentFinding {
            code: "texture_type_mismatch",
            scope: scope.clone(),
            context: vec![("file", file.to_owned()), ("format", format.to_owned())],
            disposition,
            pass_through_eligible: false,
        }
    }

    pub(super) fn path(text: &str) -> ScopePath {
        ScopePath::new(text).unwrap()
    }

    pub(super) fn folder(text: &str) -> IssueScope {
        IssueScope::Folder(path(text))
    }

    /// The finding `code` on `scope` about the file `file`, `count` items of which tripped
    /// the rule.
    pub(super) fn counted(
        code: &'static str,
        scope: &IssueScope,
        file: &str,
        count: usize,
        disposition: Disposition,
        pass_through_eligible: bool,
    ) -> ContentFinding {
        ContentFinding {
            code,
            scope: scope.clone(),
            context: vec![("file", file.to_owned()), ("count", count.to_string())],
            disposition,
            pass_through_eligible,
        }
    }

    /// The finding `code` on the folder `scope` with `context`, never passed through, with
    /// `disposition`.
    fn on_folder(
        code: &'static str,
        scope: &str,
        context: &[(&'static str, &str)],
        disposition: Disposition,
    ) -> ContentFinding {
        ContentFinding {
            code,
            scope: folder(scope),
            context: context
                .iter()
                .map(|(key, value)| (*key, (*value).to_owned()))
                .collect(),
            disposition,
            pass_through_eligible: false,
        }
    }

    /// The finding `code` on the folder `scope`, dropping it and never passed through, with
    /// `context`.
    pub(super) fn dropping(
        code: &'static str,
        scope: &str,
        context: &[(&'static str, &str)],
    ) -> ContentFinding {
        on_folder(code, scope, context, Disposition::DropFolder)
    }

    /// The finding `code` on the folder `scope`, which keeps it, with `context`.
    fn keeping(
        code: &'static str,
        scope: &str,
        context: &[(&'static str, &str)],
    ) -> ContentFinding {
        on_folder(code, scope, context, Disposition::Keep)
    }

    /// `finding` is the `source_read_failed` a `missing` file leaves: on its folder, the
    /// folder dropped and never passed through, the context the file's path and an error.
    fn assert_source_read_failed(finding: &ContentFinding, root: &Path, missing: &str) {
        assert_eq!(finding.code, "source_read_failed");
        let (place, _) = missing.rsplit_once('/').unwrap();
        assert_eq!(finding.scope, folder(place));
        assert_eq!(finding.disposition, Disposition::DropFolder);
        assert!(!finding.pass_through_eligible);
        let file: PathBuf = root.join(missing);
        assert_eq!(finding.context[0], ("path", file.display().to_string()));
        assert_eq!(finding.context[1].0, "error");
        assert_eq!(finding.context.len(), 2);
    }

    #[test]
    fn a_common_model_s_far_vertex_drops_the_file() {
        let temp = scratch("deep_common");
        let findings = findings_of(
            temp.path(),
            &[
                ("Common/legs.fmdl", far_boots()),
                ("Players/03 - A/legs.fmdl.common", Vec::new()),
            ],
            &[],
        );
        let file = IssueScope::File(path("Common/legs.fmdl"));
        assert_eq!(
            findings,
            [
                counted(
                    "vertex_too_far_from_origin",
                    &file,
                    "legs.fmdl",
                    1,
                    Disposition::DropFile,
                    false
                ),
                counted(
                    "fmdl_weights_not_normalized",
                    &file,
                    "legs.fmdl",
                    1662,
                    Disposition::Keep,
                    false
                ),
            ]
        );
    }

    #[test]
    fn a_model_in_a_subfolder_is_named_with_its_subfolder_and_drops_the_folder() {
        let temp = scratch("deep_subfolder");
        let findings = findings_of(
            temp.path(),
            &[
                ("Players/03 - A/face/hair.fmdl", far_boots()),
                ("Players/05 - B/boots.fmdl", tracer_boots()),
            ],
            &[],
        );
        let a = folder("Players/03 - A");
        let b = folder("Players/05 - B");
        assert_eq!(
            findings,
            [
                counted(
                    "vertex_too_far_from_origin",
                    &a,
                    "face/hair.fmdl",
                    1,
                    Disposition::DropFolder,
                    false
                ),
                counted(
                    "fmdl_weights_not_normalized",
                    &a,
                    "face/hair.fmdl",
                    1662,
                    Disposition::Keep,
                    false
                ),
                counted(
                    "fmdl_weights_not_normalized",
                    &b,
                    "boots.fmdl",
                    1662,
                    Disposition::Keep,
                    false
                ),
            ]
        );
    }

    #[test]
    fn the_fmdls_weighted_to_hand_bones_are_recorded_by_their_export_path() {
        let temp = scratch("deep_hand_weighted");
        let body = fixture("hand_split/body.fmdl");
        let pass = pass_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - A/body.fmdl", body.clone()),
                ("Players/05 - A/boots.fmdl", tracer_boots()),
                ("Players/06 - B/torso.fmdl.common", Vec::new()),
                ("Common/torso.fmdl", body),
                ("Players/07 - C/body.fmdl", b"not a model".to_vec()),
            ],
            &[],
            &[],
        );
        let recorded: Vec<&str> = pass.hand_weighted.iter().map(ScopePath::as_str).collect();
        assert_eq!(recorded, ["Common/torso.fmdl", "Players/05 - A/body.fmdl"]);
        // The model's own findings are unchanged: its check finds nothing, the boots their
        // usual weights, and the broken file is `model_broken`.
        let codes: Vec<&str> = pass.findings.iter().map(|finding| finding.code).collect();
        assert_eq!(codes, ["fmdl_weights_not_normalized", "model_broken"]);
    }

    /// The hand-split fixture's `body.model` with each bone of `renames` given its new name.
    fn body_model_renaming(renames: &[(&str, &str)]) -> Vec<u8> {
        let file = pes_model::format::PreFoxModel::read(&fixture("hand_split/body.model")).unwrap();
        let mut model = pes_model::model::Model::from_file(&file).unwrap();
        for (old, new) in renames {
            let bone = model.bones.iter_mut().find(|bone| bone.name == *old);
            bone.unwrap().name = (*new).to_owned();
        }
        model.to_file().unwrap().write().unwrap()
    }

    #[test]
    fn a_glove_model_is_recorded_only_with_finger_and_body_only_weights_and_an_fmdl_one_never() {
        let temp = scratch("deep_hand_weighted_gloves");
        // The fixture weighs on both hands' fingers, the hands, the forearms and `sk_chest`.
        let body = fixture("hand_split/body.model");
        let all_hand = body_model_renaming(&[("sk_chest", "dsk_wrist_l")]);
        let no_finger = body_model_renaming(&[
            ("skh_index_mcp_l", "dsk_elbow_l"),
            ("skh_index_mcp_r", "dsk_elbow_r"),
        ]);
        let mtl = fixture("hand_split/body.mtl");
        let pass = pass_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - A/glove_l.model", body.clone()),
                ("Players/05 - A/new_handR.model", body.clone()),
                ("Players/05 - A/x.mtl", mtl.clone()),
                ("Players/06 - B/glove_l.model", all_hand.clone()),
                ("Players/06 - B/glove_r.model", no_finger),
                ("Players/06 - B/x.mtl", mtl.clone()),
                (
                    "Players/07 - C/glove_l.fmdl",
                    fixture("hand_split/body.fmdl"),
                ),
                // A face model needs the finger weights alone.
                ("Players/08 - D/torso.model", all_hand),
                ("Players/08 - D/x.mtl", mtl.clone()),
                ("Players/09 - E/glove_r.model.common", Vec::new()),
                ("Common/glove_r.model", body),
                ("Common/glove_r.mtl", mtl),
            ],
            &[],
            &[],
        );
        let recorded: Vec<&str> = pass.hand_weighted.iter().map(ScopePath::as_str).collect();
        assert_eq!(
            recorded,
            [
                "Common/glove_r.model",
                "Players/05 - A/glove_l.model",
                "Players/05 - A/new_handR.model",
                "Players/08 - D/torso.model",
            ]
        );
    }

    #[test]
    fn the_fmdls_holding_a_metal_material_are_recorded_whatever_the_target() {
        // The tracer's right glove with its material's shader spelled as Fox techniques are,
        // which the converter's rule reads in any letter case; its boots with a shader the
        // converter reads as glass although it names `ggx`; the tracer's own models are not
        // metal.
        let metal = edited(&tracer_file("glove_r.fmdl"), |model| {
            "fox3DDF_GGX".clone_into(&mut model.materials[0].shader);
        });
        let glass = edited(&tracer_boots(), |model| {
            "fox3ddf_glass_ggx".clone_into(&mut model.materials[0].shader);
        });
        let files = [
            ("Players/05 - A/glove_r.fmdl", metal),
            ("Players/05 - A/boots.fmdl", glass),
            ("Players/06 - B/fcl_hair.fmdl", tracer_file("fcl_hair.fmdl")),
            ("Players/06 - B/glove_l.fmdl", tracer_file("glove_l.fmdl")),
        ];
        let recorded = |version: PesVersion, name: &str| {
            let temp = scratch(name);
            let pass = pass_for(version, temp.path(), &files, &[], &[]);
            pass.metal_models
                .iter()
                .map(|path| path.as_str().to_owned())
                .collect::<Vec<_>>()
        };
        // Planning, not the pass, knows which target converts one (`plan::converts_metal`).
        assert_eq!(
            recorded(PesVersion::Pes17, "deep_metal_17"),
            ["Players/05 - A/glove_r.fmdl"]
        );
        assert_eq!(
            recorded(PesVersion::Pes21, "deep_metal_21"),
            ["Players/05 - A/glove_r.fmdl"]
        );
    }

    #[test]
    fn a_common_model_s_format_error_drops_the_file() {
        let temp = scratch("deep_common_error");
        let findings = findings_of(
            temp.path(),
            &[
                ("Common/legs.fmdl", glove_over_the_face_limit()),
                ("Players/03 - A/legs.fmdl.common", Vec::new()),
            ],
            &[],
        );
        assert_eq!(
            findings,
            [counted(
                "fmdl_mesh_over_face_limit",
                &IssueScope::File(path("Common/legs.fmdl")),
                "legs.fmdl",
                21_846,
                Disposition::DropFile,
                true
            )]
        );
    }

    #[test]
    fn a_common_file_is_dropped_unless_pass_through_keeps_its_every_dropping_error() {
        let file = IssueScope::File(path("Common/legs.mtl"));
        let finding = |code, disposition, eligible| {
            counted(code, &file, "legs.mtl", 1, disposition, eligible)
        };
        let eligible = finding("mtl_state_invalid", Disposition::DropFile, true);
        let not_eligible = finding("mtl_broken", Disposition::DropFile, false);
        let warning = finding("mtl_texture_not_found", Disposition::Keep, false);
        for pass_through in [false, true] {
            assert!(!drops_file(&[], pass_through));
            assert!(!drops_file(slice::from_ref(&warning), pass_through));
            assert!(drops_file(slice::from_ref(&not_eligible), pass_through));
            assert!(drops_file(
                &[eligible.clone(), not_eligible.clone()],
                pass_through
            ));
        }
        assert!(drops_file(slice::from_ref(&eligible), false));
        assert!(!drops_file(slice::from_ref(&eligible), true));
        assert!(!drops_file(&[eligible.clone(), warning.clone()], true));
    }

    #[test]
    fn the_tracer_s_texture_passes_and_files_that_are_not_checked_are_not_read() {
        let temp = scratch("deep_not_models");
        let findings = findings_of(
            temp.path(),
            &[
                ("Players/05 - B/glove_r.fmdl", tracer_file("glove_r.fmdl")),
                ("Players/05 - B/shirt.dds", tracer_file("shirt.dds")),
                ("Players/05 - B/fcl_hair.skl", tracer_file("fcl_hair.skl")),
                ("Players/05 - B/face_diff.bin", tracer_file("face_diff.bin")),
            ],
            &[],
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn a_model_that_cannot_be_read_is_source_read_failed_on_its_folder() {
        let temp = scratch("deep_unreadable");
        let findings = findings_of(
            temp.path(),
            &[("Players/05 - B/boots.fmdl", tracer_boots())],
            &["Players/03 - A/boots.fmdl"],
        );
        let [finding, readable] = findings.as_slice() else {
            panic!("{findings:?}");
        };
        assert_source_read_failed(finding, temp.path(), "Players/03 - A/boots.fmdl");
        assert_eq!(
            *readable,
            counted(
                "fmdl_weights_not_normalized",
                &folder("Players/05 - B"),
                "boots.fmdl",
                1662,
                Disposition::Keep,
                false
            )
        );
    }

    #[test]
    fn a_face_diff_that_cannot_be_read_is_source_read_failed_on_its_folder() {
        // A member whose `face_diff.bin` is listed but cannot be read loses his whole
        // folder, as a model that cannot be read does: the finding names the folder.
        let temp = scratch("deep_face_diff_unreadable");
        let findings = findings_of(
            temp.path(),
            &[("Players/03 - A/face_high.fmdl", tracer_file("glove_r.fmdl"))],
            &["Players/03 - A/face_diff.bin"],
        );
        let [finding] = findings.as_slice() else {
            panic!("{findings:?}");
        };
        assert_source_read_failed(finding, temp.path(), "Players/03 - A/face_diff.bin");
    }

    #[test]
    fn a_common_texture_with_a_finding_drops_the_file() {
        let temp = scratch("deep_texture_common");
        let findings = findings_of(
            temp.path(),
            &[
                ("Common/tiny.png", texture("tiny.png")),
                ("Common/hair.png", texture("kit.png")),
            ],
            &[],
        );
        assert_eq!(
            findings,
            [texture_finding_on(
                "texture_too_small",
                &IssueScope::File(path("Common/tiny.png")),
                "tiny.png",
                Disposition::DropFile,
                true
            )]
        );
    }

    #[test]
    fn a_common_file_named_with_a_legacy_kit_token_is_refused_and_not_checked_the_others_are() {
        let temp = scratch("deep_texture_common_token");
        // Every texture is too small: only the one with no token in its path is checked. For
        // PES 17, which reads every subfolder of `Common/`.
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Common/u0XXXp1/jessie/tiny.png", texture("tiny.png")),
                ("Common/u0XXXp1/tiny.png", texture("tiny.png")),
                ("Common/u0XXXp1_tiny.png", texture("tiny.png")),
                ("Common/tiny.png", texture("tiny.png")),
            ],
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [
                kit_token_name_finding(
                    IssueScope::Folder(path("Common/u0XXXp1")),
                    Disposition::DropFolder,
                    "Common/u0XXXp1"
                ),
                kit_token_name_finding(
                    IssueScope::File(path("Common/u0XXXp1_tiny.png")),
                    Disposition::DropFile,
                    "Common/u0XXXp1_tiny.png"
                ),
                texture_finding_on(
                    "texture_too_small",
                    &IssueScope::File(path("Common/tiny.png")),
                    "tiny.png",
                    Disposition::DropFile,
                    true
                )
            ]
        );
    }

    #[test]
    fn an_all_texture_s_finding_goes_to_each_kit_inheriting_it_naming_its_path() {
        let temp = scratch("deep_texture_all");
        let findings = findings_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Kits/all/kit_back.png", texture("tiny.png")),
                ("Kits/p1/kit.png", texture("kit.png")),
                ("Kits/p2/kit.png", texture("kit.png")),
                ("Kits/g1/kit.png", texture("kit.png")),
                ("Kits/g1/kit_back.png", texture("kit.png")),
            ],
            &[],
            &["kit_textures_inherited", "kit_textures_inherited"],
        );
        assert_eq!(
            findings,
            ["Kits/p1", "Kits/p2"].map(|kit| texture_finding_on(
                "texture_too_small",
                &folder(kit),
                "Kits/all/kit_back.png",
                Disposition::DropFolder,
                true
            ))
        );
    }

    #[test]
    fn a_logo_that_does_not_decode_is_logo_file_invalid_on_its_file() {
        let temp = scratch("deep_logo_invalid");
        let findings = findings_of(temp.path(), &[("logo.png", b"not an image".to_vec())], &[]);
        let error = dds_convert::decode(b"not an image", SourceFormat::Png)
            .unwrap_err()
            .to_string();
        assert_eq!(
            findings,
            [ContentFinding {
                code: "logo_file_invalid",
                scope: IssueScope::File(path("logo.png")),
                context: vec![("file", "logo.png".to_owned()), ("error", error)],
                disposition: Disposition::DropFile,
                pass_through_eligible: false,
            }]
        );
        assert!(aesthetics_export::ISSUE_CODES.contains(&"logo_file_invalid"));
        let temp = scratch("deep_logo_valid");
        let findings = findings_of(temp.path(), &[("logo.png", png(512, 512))], &[]);
        assert_eq!(findings, []);
    }

    /// A blank PNG of `width` x `height`.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let pixels = vec![255; (width * height * 4) as usize];
        dds_convert::encode_png(&pixels, width, height).unwrap()
    }

    #[test]
    fn a_logo_is_upscaled_when_the_side_its_mode_maps_is_under_its_largest_target() {
        let upscaled = |name: &str, size: &str, target: &str| ContentFinding {
            code: "logo_upscaled",
            scope: IssueScope::File(path(name)),
            context: vec![
                ("file", name.to_owned()),
                ("size", size.to_owned()),
                ("target", target.to_owned()),
            ],
            disposition: Disposition::Keep,
            pass_through_eligible: false,
        };
        // 1000 x 500: `fit` maps the 1000 side, `crop` and `stretch` the 500 one. The small file
        // is measured against 128, and neither is upscaled at its largest target exactly.
        type Logos<'a> = &'a [(&'a str, (u32, u32))];
        let cases: [(Logos, Vec<ContentFinding>); 12] = [
            (&[("logo.png", (1000, 500))], vec![]),
            (&[("logo.png", (500, 1000))], vec![]),
            (&[("logo_crop.png", (512, 1000))], vec![]),
            (&[("logo_stretch.png", (512, 1000))], vec![]),
            (
                &[("logo_crop.png", (500, 1000))],
                vec![upscaled("logo_crop.png", "500x1000", "512")],
            ),
            (
                &[("logo_stretch.png", (500, 1000))],
                vec![upscaled("logo_stretch.png", "500x1000", "512")],
            ),
            (
                &[("logo_crop.png", (1000, 500))],
                vec![upscaled("logo_crop.png", "1000x500", "512")],
            ),
            (
                &[("logo_stretch.png", (1000, 500))],
                vec![upscaled("logo_stretch.png", "1000x500", "512")],
            ),
            (
                &[("logo.png", (500, 100))],
                vec![upscaled("logo.png", "500x100", "512")],
            ),
            (
                &[("logo.png", (511, 511))],
                vec![upscaled("logo.png", "511x511", "512")],
            ),
            (
                &[("logo.png", (512, 512)), ("logo_small.png", (128, 128))],
                vec![],
            ),
            (
                &[("logo.png", (512, 512)), ("logo_small.png", (127, 127))],
                vec![upscaled("logo_small.png", "127x127", "128")],
            ),
        ];
        for (index, (files, expected)) in cases.into_iter().enumerate() {
            let temp = scratch(&format!("deep_logo_upscaled_{index}"));
            let files: Vec<(&str, Vec<u8>)> = files
                .iter()
                .map(|(name, (width, height))| (*name, png(*width, *height)))
                .collect();
            assert_eq!(findings_of(temp.path(), &files, &[]), expected, "{index}");
        }
    }

    #[test]
    fn findings_keep_the_file_order_whatever_the_workers_scheduling() {
        let temp = scratch("deep_parallel_order");
        let players = ["03 - A", "05 - B", "07 - C", "09 - D"];
        let files: Vec<(String, Vec<u8>)> = players
            .iter()
            .flat_map(|player| {
                [
                    (format!("Players/{player}/skin.png"), texture("tiny.png")),
                    (format!("Players/{player}/boots.fmdl"), tracer_boots()),
                    (format!("Players/{player}/hair.png"), texture("tiny.png")),
                ]
            })
            .collect();
        let files: Vec<(&str, Vec<u8>)> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();

        let runs: Vec<Vec<ContentFinding>> = (0..20)
            .map(|_| pool.install(|| findings_of(temp.path(), &files, &[])))
            .collect();

        for (i, run) in runs.iter().enumerate() {
            assert_eq!(*run, runs[0], "run {i}");
        }
        let expected: Vec<ContentFinding> = players
            .iter()
            .flat_map(|player| {
                let scope = folder(&format!("Players/{player}"));
                [
                    counted(
                        "fmdl_weights_not_normalized",
                        &scope,
                        "boots.fmdl",
                        1662,
                        Disposition::Keep,
                        false,
                    ),
                    texture_finding_on(
                        "texture_too_small",
                        &scope,
                        "hair.png",
                        Disposition::DropFolder,
                        true,
                    ),
                    texture_finding_on(
                        "texture_too_small",
                        &scope,
                        "skin.png",
                        Disposition::DropFolder,
                        true,
                    ),
                ]
            })
            .collect();
        assert_eq!(runs[0], expected);
    }

    /// The card head's model, clean, binding one material, `card`.
    fn card() -> Vec<u8> {
        pre_fox_fixture("cardhead_face_high.model")
    }

    /// The card head's material set, defining `card`.
    fn card_materials() -> Vec<u8> {
        pre_fox_fixture("cardhead_materials.mtl")
    }

    /// The card head's material set with its one material renamed `other`.
    fn other_materials() -> Vec<u8> {
        let mut set = pes_model::format::mtl::MaterialSet::read(&card_materials()).unwrap();
        set.materials[0].name = "other".to_owned();
        set.write()
    }

    /// The PES 17 deep pass's findings over `files`, slot 05's folder holding them by name.
    fn slot_05_findings(name: &str, files: &[(&str, Vec<u8>)]) -> Vec<ContentFinding> {
        let temp = scratch(name);
        let files: Vec<(String, Vec<u8>)> = files
            .iter()
            .map(|(file, bytes)| (format!("Players/05 - A/{file}"), bytes.clone()))
            .collect();
        let files: Vec<(&str, Vec<u8>)> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect();
        findings_for(PesVersion::Pes17, temp.path(), &files, &[], &[])
    }

    /// A `face.xml` whose one `<model>`, typed `parts`, holds `attributes`.
    fn one_model_xml(attributes: &str) -> Vec<u8> {
        format!(r#"<config><model level="0" type="parts" {attributes}/></config>"#).into_bytes()
    }

    #[test]
    fn a_name_holding_the_legacy_kit_token_is_reported_once_on_its_outermost_name() {
        let descriptors = |paths: &[&str]| -> Vec<FileDescriptor> {
            paths
                .iter()
                .map(|text| FileDescriptor {
                    path: path(text),
                    source: path(text),
                    size: 1,
                    kind: aesthetics_export::classify(path(text).name()),
                })
                .collect()
        };
        let refused = |folder_path: &str, name: &str| ContentFinding {
            code: "kit_token_old",
            scope: folder(folder_path),
            context: vec![("path", name.to_owned())],
            disposition: Disposition::DropFolder,
            pass_through_eligible: false,
        };
        // A subfolder so named is reported once, not its two files; a file so named on its
        // own; capitals are no token.
        let files = descriptors(&[
            "Players/05 - A/face_high.fmdl",
            "Players/05 - A/u0XXXp2/a.dds",
            "Players/05 - A/u0XXXp2/kit1_u0714p1.dds",
            "Players/05 - A/kit1_u0714p1.dds",
            "Players/05 - A/U0714P1.dds",
        ]);
        assert_eq!(
            kit_token_names(&path("Players/05 - A"), &files),
            [
                refused("Players/05 - A", "Players/05 - A/u0XXXp2"),
                refused("Players/05 - A", "Players/05 - A/kit1_u0714p1.dds"),
            ]
        );
        // A shared folder's own name is not checked (the upgrader keeps it); a name below it
        // is.
        let files = descriptors(&["Boots/u0XXXp1/boots.fmdl", "Boots/u0XXXp1/x/u0714p1.dds"]);
        assert_eq!(
            kit_token_names(&path("Boots/u0XXXp1"), &files),
            [refused("Boots/u0XXXp1", "Boots/u0XXXp1/x/u0714p1.dds")]
        );
    }

    #[test]
    fn the_legacy_kit_token_is_checked_where_the_upgrader_respells_it() {
        // Below a player, Boots or Gloves folder, its root in any letter case, and in
        // `Common/`; not a model folder's own name, a shared face folder or a collar.
        for (at, checked) in [
            ("Players/05 - A/face.mtl", true),
            ("players/05 - A/x/face.mtl", true),
            ("Boots/Crocs/boots.fmdl", true),
            ("GLOVES/Mitts/glove_l.fmdl", true),
            ("Common/u0XXXp1.dds", true),
            ("common/jessie/u0XXXp1.dds", true),
            ("Players/05 - A", false),
            ("Boots/Crocs", false),
            ("Common", false),
            ("Faces/Round/face.mtl", false),
            ("Collars/collar_12.fmdl", false),
            ("Kits/kit1/u0XXXp1.dds", false),
        ] {
            assert_eq!(kit_token_checked(&path(at)), checked, "{at}");
        }
    }

    #[test]
    fn a_face_xml_path_holding_the_legacy_kit_token_is_refused_once_per_distinct_value() {
        let findings = slot_05_findings(
            "deep_xml_kit_token",
            &[
                ("hat.model", card()),
                ("hat.mtl", card_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    br#"<config><model level="0" type="parts" path="./hat.model" material="./u0XXXp1.mtl"/><model level="0" type="parts" path="./u0714g1.model" material="./u0XXXp1.mtl"/><model level="0" type="parts" path="./U0714G1.model" material="./hat.mtl"/><model level="0" type="parts" path="model/character/uniform/common/797/u0714p1.model" material="./hat.mtl"/></config>"#.to_vec(),
                ),
            ],
        );
        let refused = |reference: &str| ContentFinding {
            code: "kit_token_old",
            scope: folder("Players/05 - A"),
            context: vec![
                ("file", "face.xml".to_owned()),
                ("reference", reference.to_owned()),
            ],
            disposition: Disposition::DropFolder,
            pass_through_eligible: false,
        };
        let token_findings: Vec<&ContentFinding> = findings
            .iter()
            .filter(|finding| finding.code == "kit_token_old")
            .collect();
        assert_eq!(
            token_findings,
            [&refused("./u0XXXp1.mtl"), &refused("./u0714g1.model")],
            "{findings:#?}"
        );
        // A path into the game's own folders is read (it has a finding of its own) but is
        // the game's spelling, which no `kit_token_old` names.
        assert!(
            findings
                .iter()
                .any(|finding| finding.code == "xml_common_path_invalid"
                    && finding
                        .context
                        .iter()
                        .any(|(_, value)| value
                            == "model/character/uniform/common/797/u0714p1.model")),
            "{findings:#?}"
        );
    }

    #[test]
    fn a_model_an_xml_lists_is_compared_with_the_mtl_its_entry_names_not_the_searched_one() {
        let findings = slot_05_findings(
            "deep_xml_material",
            &[
                ("hat.model", card()),
                ("hat.mtl", card_materials()),
                ("other.mtl", other_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    one_model_xml(r#"path="./hat.model" material="./other.mtl""#),
                ),
            ],
        );
        let undefined = ContentFinding {
            code: "model_material_undefined",
            scope: folder("Players/05 - A"),
            context: vec![
                ("file", "hat.model".to_owned()),
                ("mtl", "other.mtl".to_owned()),
                ("materials", "card".to_owned()),
            ],
            disposition: Disposition::Keep,
            pass_through_eligible: false,
        };
        assert_eq!(findings, std::slice::from_ref(&undefined));
        // A Warning on the xml keeps the folder, so the comparison still runs.
        let findings = slot_05_findings(
            "deep_xml_material_warned",
            &[
                ("hat.model", card()),
                ("hat.mtl", card_materials()),
                ("other.mtl", other_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    br#"<config><model level="0" type="cape" path="./hat.model" material="./other.mtl"/></config>"#.to_vec(),
                ),
            ],
        );
        assert_eq!(
            findings,
            [
                keeping("xml_type_unknown", "Players/05 - A", &[("type", "cape")]),
                undefined,
            ]
        );
    }

    #[test]
    fn a_reference_to_a_linked_face_s_model_is_found_by_the_deep_pass() {
        let temp = scratch("deep_xml_linked_face");
        let findings_on = |version| {
            findings_for(
                version,
                temp.path(),
                &[
                ("Players/05 - A/hat.model", card()),
                ("Players/05 - A/hat.mtl", card_materials()),
                ("Players/05 - A/Round.face", Vec::new()),
                (
                    "Players/05 - A/face.xml",
                    br#"<config><model level="0" type="parts" path="./hat.model" material="./hat.mtl"/><model level="0" type="parts" path="./hair_high.model" material="./hair_high.mtl"/></config>"#.to_vec(),
                ),
                ("Faces/Round/hair_high.model", card()),
                ("Faces/Round/hair_high.mtl", card_materials()),
                // The texture both `.mtl` files name: the player's through his linked face.
                ("Faces/Round/texture.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
            )
        };
        // No `xml_model_not_found` and no `model_mtl_not_found`: the reference is found.
        // His own xml beside the link is the one finding.
        assert_eq!(
            findings_on(PesVersion::Pes17),
            [ContentFinding {
                code: "xml_shared_face_conflict",
                scope: IssueScope::Folder(ScopePath::new("Players/05 - A").unwrap()),
                context: vec![
                    ("file", "face.xml".to_owned()),
                    ("link", "Faces/Round".to_owned()),
                ],
                disposition: Disposition::DropFolder,
                pass_through_eligible: false,
            }]
        );
        // On Fox each xml speaks for the models of its own folder alone: no conflict.
        assert_eq!(findings_on(PesVersion::Pes21), []);
    }

    #[test]
    fn an_xml_naming_an_absent_model_drops_its_folder_and_compares_no_material() {
        let findings = slot_05_findings(
            "deep_xml_absent",
            &[
                ("hat.model", card()),
                // Both name `./texture.dds`, which the folder lacks: with the xml's Error
                // dropping the folder, their textures are not looked for either.
                ("hat.mtl", card_materials()),
                ("other.mtl", other_materials()),
                // The second entry lists `hat.model` with a `.mtl` lacking its material: with
                // the xml's Error dropping the folder, it is not compared.
                (
                    "face.xml",
                    br#"<config><model level="0" type="parts" path="./absent.model" material="./other.mtl"/><model level="0" type="parts" path="./hat.model" material="./other.mtl"/></config>"#.to_vec(),
                ),
            ],
        );
        assert_eq!(
            findings,
            [dropping(
                "xml_model_not_found",
                "Players/05 - A",
                &[("attribute", "path"), ("value", "./absent.model")]
            )]
        );
    }

    #[test]
    fn a_model_the_xml_does_not_list_is_unlisted_and_not_compared() {
        let unlisted = [keeping(
            "xml_model_unlisted",
            "Players/05 - A",
            &[("file", "hat.model")],
        )];
        // Neither the model nor the `.mtl` the xml does not name is read: four bytes no reader
        // accepts give no finding.
        let findings = slot_05_findings(
            "deep_xml_unlisted",
            &[
                ("hat.model", b"junk".to_vec()),
                ("hat.mtl", b"junk".to_vec()),
                ("other.model", card()),
                ("other.mtl", card_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    one_model_xml(r#"path="./other.model" material="./other.mtl""#),
                ),
            ],
        );
        assert_eq!(findings, unlisted);
        // With no `.mtl` at all, the search would find none for either model.
        let findings = slot_05_findings(
            "deep_xml_unlisted_no_mtl",
            &[
                ("hat.model", b"junk".to_vec()),
                ("other.model", card()),
                ("face.xml", one_model_xml(r#"path="./other.model""#)),
            ],
        );
        assert_eq!(findings, unlisted);
    }

    #[test]
    fn the_hair_the_game_loads_by_name_is_checked_though_the_xml_does_not_list_it() {
        // A mesh of the hair binds `card`, so its missing texture is a Warning, as it is for a
        // listed model. The other one is the game's own, which binds `modD_phone`: no
        // `hair.mtl` defines that, the game's own neither, and it is no finding.
        let findings = slot_05_findings(
            "deep_xml_hair",
            &[
                ("hair_high_win32.model", card()),
                (
                    "hair_d_win32.model",
                    pre_fox_fixture("konami_hair_d_win32.model"),
                ),
                ("hair.mtl", materials_naming(&[("card", &["./gone.dds"])])),
                ("other.model", card()),
                ("other.mtl", card_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    one_model_xml(r#"path="./other.model" material="./other.mtl""#),
                ),
            ],
        );
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                folder("Players/05 - A"),
                "hair.mtl",
                "./gone.dds",
                "card"
            )]
        );
        // `hair_d_win32.model` alone binds `modD_phone`: `hair.mtl` defining it with a
        // texture the folder lacks is a finding only when its pairing counts the material
        // mesh-used — pair `hair_high_win32.model` alone and it does not.
        let findings = slot_05_findings(
            "deep_xml_hair_d",
            &[
                ("hair_high_win32.model", card()),
                (
                    "hair_d_win32.model",
                    pre_fox_fixture("konami_hair_d_win32.model"),
                ),
                (
                    "hair.mtl",
                    materials_naming(&[("modD_phone", &["./gone.dds"])]),
                ),
                ("other.model", card()),
                ("other.mtl", card_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    one_model_xml(r#"path="./other.model" material="./other.mtl""#),
                ),
            ],
        );
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                folder("Players/05 - A"),
                "hair.mtl",
                "./gone.dds",
                "modD_phone"
            )]
        );
    }

    #[test]
    fn a_set_the_xml_names_is_read_whole() {
        // `./pants_kitN.model` names every variant of the set: kit 2's is read too.
        let findings = slot_05_findings(
            "deep_xml_set",
            &[
                ("pants_kit1.model", card()),
                ("pants_kit2.model", b"junk".to_vec()),
                ("pants.mtl", card_materials()),
                ("texture.dds", bc1_dds(4, 4)),
                (
                    "face.xml",
                    one_model_xml(r#"path="./pants_kitN.model" material="./pants.mtl""#),
                ),
            ],
        );
        assert_eq!(
            findings,
            [dropping(
                "model_broken",
                "Players/05 - A",
                &[
                    ("file", "pants_kit2.model"),
                    ("error", "model is truncated")
                ]
            )]
        );
    }

    #[test]
    fn an_xml_that_cannot_be_read_drops_its_folder_with_one_finding_and_compares_no_material() {
        // The model has no `.mtl`: the search would make it `model_mtl_not_found`.
        let broken = |name: &str, xml: &[u8]| {
            slot_05_findings(name, &[("hat.model", card()), ("face.xml", xml.to_vec())])
        };
        assert_eq!(
            broken("deep_xml_broken", b"<config><model"),
            [dropping(
                "xml_broken",
                "Players/05 - A",
                &[
                    ("file", "face.xml"),
                    (
                        "error",
                        "the file is not well-formed XML: the root node was opened but never closed at 1:15"
                    ),
                ]
            )]
        );
        assert_eq!(
            broken("deep_xml_root", b"<cfg/>"),
            [dropping(
                "xml_root_tag_invalid",
                "Players/05 - A",
                &[("file", "face.xml"), ("root", "cfg")]
            )]
        );
        assert_eq!(
            broken("deep_xml_dif", b"<config><dif>RkFD</dif></config>"),
            [dropping(
                "face_diff_invalid",
                "Players/05 - A",
                &[
                    ("file", "face.xml"),
                    (
                        "reason",
                        "the face diff is 3 bytes long, shorter than its 80-byte header"
                    ),
                ]
            )]
        );
    }

    #[test]
    fn an_xml_is_read_in_face_but_not_under_ingame_face_nor_on_fox() {
        let xml = b"<config><model/></config>".to_vec();
        let missing = [
            dropping(
                "xml_model_type_missing",
                "Players/05 - A",
                &[("entry", "1")],
            ),
            dropping(
                "xml_model_path_missing",
                "Players/05 - A",
                &[("entry", "1")],
            ),
        ];
        assert_eq!(
            slot_05_findings("deep_xml_in_face", &[("face.xml", xml.clone())]),
            missing
        );
        assert_eq!(
            slot_05_findings(
                "deep_xml_marked",
                &[("ingame_face.toml", Vec::new()), ("face.xml", xml.clone())]
            ),
            []
        );
        let temp = scratch("deep_xml_fox");
        assert_eq!(
            findings_for(
                PesVersion::Pes21,
                temp.path(),
                &[("Players/05 - A/face.xml", xml)],
                &[],
                &[]
            ),
            []
        );
    }

    #[test]
    fn portraits_stand_with_their_folder_and_after_common_and_the_logo_last() {
        let temp = scratch("deep_portrait_order");
        let findings = findings_of(
            temp.path(),
            &[
                ("logo.png", b"not an image".to_vec()),
                ("Kits/p1/kit_back.png", texture("tiny.png")),
                ("Kits/p1/kit.png", texture("kit.png")),
                ("Portraits/07.png", texture("tiny.png")),
                ("Common/hair.png", texture("tiny.png")),
                ("Players/05 - B/portrait.png", texture("tiny.png")),
                ("Players/03 - A/portrait.png", texture("tiny.png")),
                ("Players/03 - A/skin.png", texture("tiny.png")),
            ],
            &[],
        );
        let order: Vec<(&str, &str)> = findings
            .iter()
            .map(|finding| (finding.code, finding.context[0].1.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                ("texture_too_small", "skin.png"),
                ("texture_too_small", "portrait.png"),
                ("texture_too_small", "portrait.png"),
                ("texture_too_small", "hair.png"),
                ("texture_too_small", "07.png"),
                ("texture_too_small", "kit_back.png"),
                ("logo_file_invalid", "logo.png"),
            ]
        );
        assert_eq!(
            findings[1].scope,
            IssueScope::File(path("Players/03 - A/portrait.png"))
        );
        assert_eq!(
            findings[2].scope,
            IssueScope::File(path("Players/05 - B/portrait.png"))
        );
    }

    /// The card head's material set with one material per entry of `materials`, each the card
    /// material renamed, its one sampler repeated once per path it names.
    pub(super) fn materials_naming(materials: &[(&str, &[&str])]) -> Vec<u8> {
        use pes_model::format::mtl::{MaterialEntry, MaterialSet};
        let mut set = MaterialSet::read(&card_materials()).unwrap();
        let card = set.materials[0].clone();
        let MaterialEntry::Sampler(sampler) = &card.entries[0] else {
            panic!("the card material's first entry is its sampler");
        };
        set.materials = materials
            .iter()
            .map(|(name, paths)| {
                let mut material = card.clone();
                material.name = (*name).to_owned();
                let samplers = paths.iter().map(|path| {
                    let mut named = sampler.clone();
                    named.path = (*path).to_owned();
                    MaterialEntry::Sampler(named)
                });
                material.entries.splice(0..1, samplers);
                material
            })
            .collect();
        set.write()
    }

    /// The texture finding `code` of the `.mtl` named `file` on `scope`, about `texture`,
    /// named by `materials`; every texture finding keeps what holds the file.
    pub(super) fn mtl_texture(
        code: &'static str,
        scope: IssueScope,
        file: &str,
        texture: &str,
        materials: &str,
    ) -> ContentFinding {
        ContentFinding {
            code,
            scope,
            context: vec![
                ("file", file.to_owned()),
                ("texture", texture.to_owned()),
                ("materials", materials.to_owned()),
            ],
            disposition: Disposition::Keep,
            pass_through_eligible: false,
        }
    }

    #[test]
    fn a_shared_face_s_mtl_counts_its_own_textures_and_a_player_s_his_linked_face_s() {
        let temp = scratch("deep_mtl_shared_face");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Players/05 - A/Round.face", Vec::new()),
                ("Players/05 - A/face_high.model", card()),
                (
                    "Players/05 - A/face_high.mtl",
                    materials_naming(&[("card", &["./round.dds"])]),
                ),
                ("Players/05 - A/skin.dds", bc1_dds(4, 4)),
                ("Faces/Round/hair_high.model", card()),
                (
                    "Faces/Round/hair_high.mtl",
                    materials_naming(&[("card", &["./skin.dds"])]),
                ),
                ("Faces/Round/round.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        // The one player linking the shared face brings the `skin.dds` it names.
        assert_eq!(findings, []);
    }

    /// The findings, for PES `version`, on `Faces/Round`, which holds `hair_high.model`,
    /// `round.dds` and a `hair_high.mtl` whose `card`, the material the model's mesh binds,
    /// names `./round.dds`, and whose `material` names `texture`. `held` are the files of
    /// slots 05 and 06, which both link it, and of `Common/`; without `linked`, the pass is
    /// given the export with no player.
    fn shared_face_findings(
        version: PesVersion,
        (material, texture): (&str, &str),
        held: &[&str],
        linked: bool,
    ) -> Vec<ContentFinding> {
        let temp = scratch("deep_mtl_shared_face_players");
        let mtl = if material == "card" {
            materials_naming(&[("card", &["./round.dds", texture])])
        } else {
            materials_naming(&[("card", &["./round.dds"]), (material, &[texture])])
        };
        let mut files = vec![
            ("Players/05 - A/Round.face", Vec::new()),
            ("Players/06 - B/Round.face", Vec::new()),
            ("Faces/Round/hair_high.model", card()),
            ("Faces/Round/hair_high.mtl", mtl),
            ("Faces/Round/round.dds", bc1_dds(4, 4)),
        ];
        files.extend(held.iter().map(|path| {
            let link = Path::new(path)
                .extension()
                .is_some_and(|extension| extension == "common");
            (*path, if link { Vec::new() } else { bc1_dds(4, 4) })
        }));
        let name = "co Midcup Deep";
        let (mut resolved, codes) =
            resolved_export(&written(name, None, temp.path(), &files, &[]), true);
        assert_eq!(
            codes,
            <[&str; 0]>::default(),
            "the structure pass's findings"
        );
        if !linked {
            resolved.export.players.clear();
        }
        pass_over(name, temp.path(), &resolved.export, version).findings
    }

    #[test]
    fn a_shared_face_s_mtl_finds_only_a_texture_every_player_linking_it_brings() {
        let skin = ("card", "./skin.dds");
        let below = ("card", "./sub/skin.dds");
        let spare = ("spare", "./skin.dds");
        for (named, held, supplied) in [
            (
                skin,
                &["Players/05 - A/skin.dds", "Players/06 - B/skin.dds"][..],
                true,
            ),
            (skin, &["Players/05 - A/skin.dds"], false),
            (skin, &["Players/06 - B/skin.dds"], false),
            (skin, &[], false),
            // A texture link counts as the texture.
            (
                skin,
                &[
                    "Players/05 - A/skin.dds.common",
                    "Players/06 - B/skin.dds",
                    "Common/skin.dds",
                ],
                true,
            ),
            (
                skin,
                &["Players/05 - A/skin.dds.common", "Common/skin.dds"],
                false,
            ),
            // A path below the `.mtl`'s folder is looked for at that path in each player's.
            (
                below,
                &["Players/05 - A/sub/skin.dds", "Players/06 - B/sub/skin.dds"],
                true,
            ),
            (
                below,
                &["Players/05 - A/sub/skin.dds", "Players/06 - B/skin.dds"],
                false,
            ),
            // On a material no mesh binds too.
            (
                spare,
                &["Players/05 - A/skin.dds", "Players/06 - B/skin.dds"],
                true,
            ),
            (spare, &["Players/06 - B/skin.dds"], false),
        ] {
            let (material, texture) = named;
            let code = match material {
                "card" => "mtl_texture_not_found",
                _ => "mtl_texture_unused_missing",
            };
            let missing = mtl_texture(
                code,
                folder("Faces/Round"),
                "hair_high.mtl",
                texture,
                material,
            );
            let expected: Vec<ContentFinding> =
                (!supplied).then_some(missing).into_iter().collect();
            for version in [PesVersion::Pes17, PesVersion::Pes21] {
                assert_eq!(
                    shared_face_findings(version, named, held, true),
                    expected,
                    "{version:?}: {material} names {texture}, {held:?}"
                );
            }
        }
        // With no player to look at, the folder's own textures alone count.
        let missing = mtl_texture(
            "mtl_texture_not_found",
            folder("Faces/Round"),
            "hair_high.mtl",
            "./skin.dds",
            "card",
        );
        assert_eq!(
            shared_face_findings(PesVersion::Pes17, skin, &[], false),
            [missing]
        );
    }

    #[test]
    fn a_pre_fox_shared_folder_s_mtl_link_is_unread_and_its_model_has_no_mtl() {
        // A shared folder's `.mtl.common` link has no role on pre-Fox: the `.mtl` search sees
        // no `Common/` file for it (`pairings`), so its `.model` has no material set at all.
        let temp = scratch("deep_shared_mtl_link");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Players/05 - A/Crocs.boots", Vec::new()),
                ("Boots/Crocs/boots.model", card()),
                ("Boots/Crocs/boots.mtl.common", Vec::new()),
                (
                    "Common/boots.mtl",
                    materials_naming(&[("card", &["./skin.dds"])]),
                ),
                ("Common/skin.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [dropping(
                "model_mtl_not_found",
                "Boots/Crocs",
                &[("file", "boots.model")]
            )]
        );
    }

    /// The player folder `player` holding the card head's `face_high.model`, a `face_high.mtl`
    /// naming `./studs.dds` and a link to `Boots/Studs`, which holds the card head as
    /// `boots.model`, a `boots.mtl` naming `./studs.dds`, and `studs.dds` itself.
    fn studs_boots_layout(player: &str) -> Vec<(String, Vec<u8>)> {
        let studs = || materials_naming(&[("card", &["./studs.dds"])]);
        vec![
            (format!("{player}/Studs.boots"), Vec::new()),
            (format!("{player}/face_high.model"), card()),
            (format!("{player}/face_high.mtl"), studs()),
            ("Boots/Studs/boots.model".to_owned(), card()),
            ("Boots/Studs/boots.mtl".to_owned(), studs()),
            ("Boots/Studs/studs.dds".to_owned(), bc1_dds(4, 4)),
        ]
    }

    /// `files` with borrowed paths, as the passes take them.
    fn borrowed(files: &[(String, Vec<u8>)]) -> Vec<(&str, Vec<u8>)> {
        files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect()
    }

    #[test]
    fn a_referee_s_face_holds_his_combined_boots_textures_and_a_team_player_s_does_not() {
        // A referee's every link feeds his own package, so his face packs the boots' textures.
        let temp = scratch("deep_mtl_referee_boots");
        let pass = export_pass(
            "refs Midcup Deep",
            Some(b"01 Ref A\n"),
            PesVersion::Pes17,
            temp.path(),
            &borrowed(&studs_boots_layout("Players/Ref A")),
            &[],
            &[],
        );
        assert_eq!(pass.findings, []);
        // A team player's boots link stays plain: his face holds no `studs.dds`.
        let temp = scratch("deep_mtl_team_boots");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &borrowed(&studs_boots_layout("Players/05 - A")),
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                folder("Players/05 - A"),
                "face_high.mtl",
                "./studs.dds",
                "card"
            )]
        );
    }

    #[test]
    fn the_stem_a_texture_link_stands_for_is_supplied() {
        let temp = scratch("deep_mtl_texture_link");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Players/05 - A/face_high.model", card()),
                (
                    "Players/05 - A/face_high.mtl",
                    materials_naming(&[("card", &["./hair.dds"])]),
                ),
                ("Players/05 - A/hair.dds.common", Vec::new()),
                ("Common/hair.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn a_mtl_no_parsed_model_binds_reports_its_misses_as_info() {
        let temp = scratch("deep_mtl_unpaired");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Players/05 - A/face_high.model", card()),
                ("Players/05 - A/face_high.mtl", card_materials()),
                ("Players/05 - A/texture.dds", bc1_dds(4, 4)),
                // No model's search finds it.
                (
                    "Players/05 - A/spare.mtl",
                    materials_naming(&[("card", &["./gone.dds"])]),
                ),
                // The model does not parse, so it binds nothing.
                ("Players/06 - B/face_high.model", b"not a model".to_vec()),
                ("Players/06 - B/face_high.mtl", card_materials()),
            ],
            &[],
            &[],
        );
        let error = pes_model::format::PreFoxModel::read(b"not a model")
            .unwrap_err()
            .to_string();
        assert_eq!(
            findings,
            [
                mtl_texture(
                    "mtl_texture_unused_missing",
                    folder("Players/05 - A"),
                    "spare.mtl",
                    "./gone.dds",
                    "card"
                ),
                dropping(
                    "model_broken",
                    "Players/06 - B",
                    &[("file", "face_high.model"), ("error", error.as_str())]
                ),
                mtl_texture(
                    "mtl_texture_unused_missing",
                    folder("Players/06 - B"),
                    "face_high.mtl",
                    "./texture.dds",
                    "card"
                ),
            ]
        );
    }

    #[test]
    fn a_material_the_model_lists_but_no_mesh_binds_is_not_mesh_used() {
        let temp = scratch("deep_mtl_listed_unused");
        let file = pes_model::format::PreFoxModel::read(&card()).unwrap();
        let mut model = pes_model::model::Model::from_file(&file).unwrap();
        model.materials.push("spare".to_owned());
        let listing_spare = model.to_file().unwrap().write().unwrap();
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Players/05 - A/face_high.model", listing_spare),
                (
                    "Players/05 - A/face_high.mtl",
                    materials_naming(&[("card", &["./skin.dds"]), ("spare", &["./gone.dds"])]),
                ),
                ("Players/05 - A/skin.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [
                counted(
                    "model_material_unused",
                    &folder("Players/05 - A"),
                    "face_high.model",
                    1,
                    Disposition::Keep,
                    false
                ),
                mtl_texture(
                    "mtl_texture_unused_missing",
                    folder("Players/05 - A"),
                    "face_high.mtl",
                    "./gone.dds",
                    "spare"
                ),
            ]
        );
    }

    #[test]
    fn a_material_only_a_mesh_too_small_to_see_binds_is_still_mesh_used() {
        // Seen or not, the mesh binds the material, which is what the texture lookup asks.
        let file = pes_model::format::PreFoxModel::read(&card()).unwrap();
        let mut model = pes_model::model::Model::from_file(&file).unwrap();
        shrink(&mut model.meshes[0]);
        let findings = slot_05_findings(
            "deep_mtl_tiny_used",
            &[
                ("face_high.model", model.to_file().unwrap().write().unwrap()),
                (
                    "face_high.mtl",
                    materials_naming(&[("card", &["./gone.dds"])]),
                ),
            ],
        );
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                folder("Players/05 - A"),
                "face_high.mtl",
                "./gone.dds",
                "card"
            )]
        );
    }

    #[test]
    fn a_common_mtl_s_used_materials_are_the_common_models_and_its_miss_is_a_warning_on_the_file() {
        let temp = scratch("deep_mtl_common");
        let findings = findings_for(
            PesVersion::Pes17,
            temp.path(),
            &[
                ("Common/legs.model", card()),
                (
                    "Common/legs.mtl",
                    materials_naming(&[("card", &["./gone.dds"])]),
                ),
                (
                    "Common/spare.mtl",
                    materials_naming(&[("other", &["./lost.dds"])]),
                ),
                // Its search finds `legs.mtl`, still kept, which defines `card`: nothing here.
                ("Players/05 - B/legs.model.common", Vec::new()),
            ],
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [
                mtl_texture(
                    "mtl_texture_not_found",
                    IssueScope::File(path("Common/legs.mtl")),
                    "legs.mtl",
                    "./gone.dds",
                    "card"
                ),
                mtl_texture(
                    "mtl_texture_unused_missing",
                    IssueScope::File(path("Common/spare.mtl")),
                    "spare.mtl",
                    "./lost.dds",
                    "other"
                ),
            ]
        );
    }

    #[test]
    fn a_common_mtl_s_path_below_its_directory_is_looked_for_at_that_path_in_common() {
        let temp = scratch("deep_mtl_common_below");
        let mtl = (
            "Common/jessie/hair.mtl",
            materials_naming(&[("card", &["./sub/hair.dds"])]),
        );
        let files = [
            ("Common/jessie/legs.model", card()),
            mtl.clone(),
            ("Common/jessie/sub/hair.dds", bc1_dds(4, 4)),
        ];
        let findings = findings_for(PesVersion::Pes17, temp.path(), &files, &[], &[]);
        assert_eq!(findings, [], "{findings:?}");

        let without = [
            ("Common/jessie/legs.model", card()),
            mtl,
            // `jessie/`'s own `hair.dds` is not at the path `./sub/` names.
            ("Common/jessie/hair.dds", bc1_dds(4, 4)),
        ];
        let findings = findings_for(PesVersion::Pes17, temp.path(), &without, &[], &[]);
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                IssueScope::File(path("Common/jessie/hair.mtl")),
                "hair.mtl",
                "./sub/hair.dds",
                "card"
            )]
        );
    }

    #[test]
    fn on_fox_a_common_mtl_resolves_its_textures_from_its_own_common_directory() {
        // `Common/jessie/x.mtl`, which `legs.model.common`'s search lands on, names
        // `./hair.dds`: it resolves in `jessie/`, whose texture the model link brings.
        let temp = scratch("deep_fox_common_mtl_directory");
        let findings = findings_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - B/jessie/legs.model.common", Vec::new()),
                ("Common/jessie/legs.model", card()),
                (
                    "Common/jessie/x.mtl",
                    materials_naming(&[("card", &["./hair.dds"])]),
                ),
                ("Common/jessie/hair.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(findings, [], "{findings:#?}");
    }

    #[test]
    fn on_fox_a_player_mtl_s_common_path_into_a_subfolder_resolves_at_that_path() {
        // `face_high.mtl` names a pre-Fox Common path into `Common/jessie/`; the texture
        // link keeps `Common/jessie/skin.dds`, which supplies it at that path.
        let temp = scratch("deep_fox_common_path_sub");
        let findings = findings_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - B/face_high.model", card()),
                (
                    "Players/05 - B/face_high.mtl",
                    materials_naming(&[("card", &["team_common_folder/jessie/skin.dds"])]),
                ),
                ("Players/05 - B/jessie/skin.dds.common", Vec::new()),
                ("Common/jessie/skin.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(findings, [], "{findings:#?}");
    }

    #[test]
    fn on_fox_a_player_mtl_s_common_path_into_a_subfolder_is_missing_without_the_texture() {
        // `Common/jessie/` holds a kept model and `.mtl` (the kept files a non-texture
        // filter would wrongly feed the lookup) but no texture at `jessie/skin`.
        let temp = scratch("deep_fox_common_path_sub_missing");
        let findings = findings_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - B/face_high.model", card()),
                (
                    "Players/05 - B/face_high.mtl",
                    materials_naming(&[("card", &["team_common_folder/jessie/skin.dds"])]),
                ),
                ("Players/05 - B/jessie/legs.model.common", Vec::new()),
                ("Common/jessie/legs.model", card()),
                (
                    "Common/jessie/other.mtl",
                    materials_naming(&[("card", &["./hair.dds"])]),
                ),
                ("Common/hair.dds", bc1_dds(4, 4)),
            ],
            &[],
            &[],
        );
        assert_eq!(
            findings,
            [mtl_texture(
                "mtl_texture_not_found",
                folder("Players/05 - B"),
                "face_high.mtl",
                "team_common_folder/jessie/skin.dds",
                "card"
            )],
            "{findings:#?}"
        );
    }

    #[test]
    fn on_pre_fox_a_mtl_s_common_path_into_a_subfolder_resolves_at_that_path() {
        // On pre-Fox every kept `Common/` texture packs at its own path, so a Common path
        // into `Common/jessie/` resolves there as on Fox.
        let temp = scratch("deep_prefox_common_path_sub");
        let files = [
            ("Players/05 - B/face_high.model", card()),
            (
                "Players/05 - B/face_high.mtl",
                materials_naming(&[(
                    "card",
                    &["model/character/uniform/common/team_folder/jessie/skin.dds"],
                )]),
            ),
            ("Common/jessie/skin.dds", bc1_dds(4, 4)),
        ];
        let findings = findings_for(PesVersion::Pes17, temp.path(), &files, &[], &[]);
        assert_eq!(findings, [], "{findings:#?}");

        // `Common/skin.dds` is not at `jessie/`'s path, nor is no file at all.
        let without = [
            ("Players/05 - B/face_high.model", card()),
            files[1].clone(),
            ("Common/skin.dds", bc1_dds(4, 4)),
        ];
        for files in [&files[..2], &without[..]] {
            assert_eq!(
                findings_for(PesVersion::Pes17, temp.path(), files, &[], &[]),
                [mtl_texture(
                    "mtl_texture_not_found",
                    folder("Players/05 - B"),
                    "face_high.mtl",
                    "model/character/uniform/common/team_folder/jessie/skin.dds",
                    "card"
                )],
                "{files:?}"
            );
        }
    }

    #[test]
    fn a_beaten_common_model_s_drop_never_passes_through() {
        // `Common/legs.model`, beaten by `Common/legs.fmdl` and never read, is dropped with
        // the broken winner: `pass_through` cannot keep it, since nothing checked the file
        // (`common_model_beaten_dropped`). Kept, it is the link's model in the pairing, so the
        // `.mtl`'s lookup reaches `Common/`'s own textures, and `hair.dds` reports no finding.
        let temp = scratch("deep_beaten_pass_through");
        let export = written(
            "co Midcup Deep",
            None,
            temp.path(),
            &[
                ("Common/legs.fmdl", b"not an fmdl".to_vec()),
                ("Common/legs.model", card()),
                ("Common/hair.dds", bc1_dds(4, 4)),
                ("Players/05 - A/legs.model.common", Vec::new()),
                (
                    "Players/05 - A/x.mtl",
                    materials_naming(&[("card", &["./hair.dds"])]),
                ),
            ],
            &[],
        );
        let (resolved, codes) = resolved_export(&export, true);
        assert_eq!(codes, Vec::<&str>::new(), "the structure pass's findings");
        let content = content_of("co Midcup Deep", temp.path());
        let pass = content_findings(
            &resolved.export,
            &content,
            PesVersion::Pes21,
            &XmlMaterials::new(),
            None,
            true,
        );
        let textures: Vec<&ContentFinding> = pass
            .findings
            .iter()
            .filter(|finding| finding.code.starts_with("mtl_texture"))
            .collect();
        assert_eq!(
            textures,
            [&mtl_texture(
                "mtl_texture_unused_missing",
                folder("Players/05 - A"),
                "x.mtl",
                "./hair.dds",
                "card"
            )]
        );
    }

    // Every place the pass reads a texture records the file's VRAM size, an
    // 8x8 RGBA PNG as the DXT5 the compile makes of it (its chain's 7 blocks of
    // 16 bytes, 112); a picture without alpha as the DXT1 (7 blocks of 8 bytes,
    // 56), a `*_nrm` one or a portrait as the DXT5 each always is (112); a
    // WESYS-wrapped model or DDS records its declared unpacked length.
    #[test]
    fn the_pass_records_each_read_files_vram_size() {
        let temp = scratch("deep_vram");
        let png = dds_convert::encode_png(&[200, 30, 40, 128].repeat(64), 8, 8).unwrap();
        // An 8x8 TGA of 24 bits a pixel, so with no alpha: its header, then the pixels.
        let mut tga = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 8, 0, 8, 0, 24, 0];
        tga.extend([40, 30, 200].repeat(64));
        let model = pre_fox_fixture("community_empty_geometry_boots.wesys.model");
        let model_vram = u64::from(wezlib::unpacked_len(&model).unwrap());
        let wrapped_dds = bc1_dds(4, 4);
        let wrapped_dds_vram = wrapped_dds.len() as u64;
        let pass = pass_for(
            PesVersion::Pes21,
            temp.path(),
            &[
                ("Players/05 - B/skin.png", png.clone()),
                ("Players/05 - B/portrait.png", png.clone()),
                ("Players/05 - B/Crocs.boots", Vec::new()),
                ("Players/05 - B/boots.model", model.clone()),
                ("Boots/Crocs/boots.png", png.clone()),
                ("Kits/p1/kit.png", png.clone()),
                ("Kits/all/kit_back.png", png.clone()),
                ("Common/skin.png", png.clone()),
                ("Common/colour.tga", tga.clone()),
                ("Common/normal_nrm.tga", tga.clone()),
                ("Common/faded_mips_alpha255-0.tga", tga.clone()),
                ("Common/colour_mip1.png", png.clone()),
                // There is no `Common/lone.png`, so this is a texture of its own.
                ("Common/lone_mip1.png", png.clone()),
                ("Players/05 - B/skin_mip1.png", png.clone()),
                ("Players/06 - C/portrait.tga", tga.clone()),
                ("Portraits/07.tga", tga),
                ("Common/wrapped.dds", wezlib::compress(&wrapped_dds)),
                ("Portraits/05.png", png.clone()),
                ("Collars/collar_12.model", model.clone()),
                ("Players/05 - B/legs.model", wezlib::compress(&[0; 40])),
            ],
            &[],
            &["kit_textures_inherited"],
        );
        let vram = |file: &str| {
            let size = pass.vram.get(&path(file))?;
            Some((size.bytes, size.assumed_dxt5.is_some()))
        };
        for file in [
            "Players/05 - B/skin.png",
            "Players/05 - B/portrait.png",
            "Boots/Crocs/boots.png",
            "Kits/p1/kit.png",
            "Kits/all/kit_back.png",
            "Common/skin.png",
            "Common/lone_mip1.png",
            "Portraits/05.png",
        ] {
            let assumed = !file.contains("ortrait") && file != "Players/05 - B/skin.png";
            assert_eq!(
                vram(file),
                Some((112, assumed)),
                "{file}'s VRAM size, assumed but for a portrait or a texture with a level file"
            );
        }
        assert_eq!(
            vram("Common/colour.tga"),
            Some((56, false)),
            "a colour texture without alpha is DXT1: 7 blocks of 8 bytes"
        );
        assert_eq!(
            vram("Common/normal_nrm.tga"),
            Some((112, false)),
            "a normal map without alpha is still DXT5: 7 blocks of 16 bytes"
        );
        assert_eq!(
            vram("Common/faded_mips_alpha255-0.tga"),
            Some((112, false)),
            "a colour texture its alpha list fades is DXT5: 7 blocks of 16 bytes"
        );
        for file in ["Common/colour_mip1.png", "Players/05 - B/skin_mip1.png"] {
            assert_eq!(
                vram(file),
                Some((0, false)),
                "{file} is part of its texture, no texture the game loads"
            );
        }
        for file in ["Players/06 - C/portrait.tga", "Portraits/07.tga"] {
            assert_eq!(
                vram(file),
                Some((112, false)),
                "{file}: a portrait without alpha is still DXT5"
            );
        }
        assert_eq!(
            vram("Common/wrapped.dds"),
            Some((wrapped_dds_vram, false)),
            "a WESYS-wrapped DDS is measured at its unpacked length"
        );
        for file in ["Players/05 - B/boots.model", "Collars/collar_12.model"] {
            assert_eq!(
                vram(file),
                Some((model_vram, false)),
                "{file}: the wrapped model's unpacked length"
            );
        }
        assert!(
            pass.findings
                .iter()
                .any(|finding| finding.code == Code::ModelBroken.as_str()),
            "premise: legs.model does not parse"
        );
        assert_eq!(
            vram("Players/05 - B/legs.model"),
            Some((40, false)),
            "a model that does not parse is measured all the same"
        );
    }

    /// The files of player 05, whose folder has boots and gloves models beside links to the
    /// shared folders `Round` (a face), `Crocs` (boots) and `Mitts` (gloves), so that all
    /// three are combined into his packages, with `textures`.
    fn combining_player<'a>(textures: &[(&'a str, &Vec<u8>)]) -> Vec<(&'a str, Vec<u8>)> {
        let model = clean_model();
        let mut files = vec![
            ("Players/05 - A/Round.face", Vec::new()),
            ("Players/05 - A/Crocs.boots", Vec::new()),
            ("Players/05 - A/Mitts.gloves", Vec::new()),
            ("Players/05 - A/boots.fmdl", model.clone()),
            ("Players/05 - A/glove_l.fmdl", model.clone()),
            ("Faces/Round/hair_high.fmdl", model.clone()),
            ("Boots/Crocs/boots.fmdl", model.clone()),
            ("Gloves/Mitts/glove_r.fmdl", model),
            ("Common/skin.dds", bc1_dds(4, 4)),
        ];
        files.extend(textures.iter().map(|(path, bytes)| (*path, bytes.to_vec())));
        files
    }

    /// Asserts that the one finding on `combining_player`'s files with `textures` is
    /// `conflict`, a `shared_texture_conflict`'s texture and packages, or that there is none.
    fn assert_texture_conflict(
        name: &str,
        textures: &[(&str, &Vec<u8>)],
        conflict: Option<(&str, &str)>,
    ) {
        let temp = scratch(name);
        let expected: Vec<ContentFinding> = conflict
            .into_iter()
            .map(|(texture, packages)| {
                dropping(
                    "shared_texture_conflict",
                    "Players/05 - A",
                    &[("texture", texture), ("packages", packages)],
                )
            })
            .collect();
        let files = combining_player(textures);
        let findings = findings_for(PesVersion::Pes21, temp.path(), &files, &[], &[]);
        assert_eq!(findings, expected, "{textures:?}");
    }

    #[test]
    fn combined_folders_conflict_on_a_texture_path_they_hold_differently() {
        let (small, large, link) = (bc1_dds(4, 4), bc1_dds(8, 8), Vec::new());
        let picture = png(8, 8);
        // `other_blocks` is `large`'s picture with its last block byte flipped: the two are
        // one size under one header, differing only in their blocks.
        let mut other_blocks = large.clone();
        let last = other_blocks.len() - 1;
        other_blocks[last] ^= 0xff;
        let face_boots = Some(("skin", "face,boots"));
        // `aaa` is held identically by both folders and is met before `skin`: the claims
        // are visited in the folded path's order, and `aaa` folds before `skin`.
        let identical_first = vec![
            ("Faces/Round/aaa.dds", &small),
            ("Boots/Crocs/aaa.dds", &small),
            ("Faces/Round/skin.dds", &small),
            ("Boots/Crocs/skin.dds", &large),
        ];
        // Each case: its textures, in the player's folder and his shared ones, then the conflict's
        // `texture` and `packages`.
        let cases = [
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                face_boots,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &small),
                ],
                None,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds.common", &link),
                ],
                face_boots,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds.common", &link),
                    ("Boots/Crocs/skin.dds.common", &link),
                ],
                None,
            ),
            // A path of his own folder's is his, as a texture or as a link.
            (
                vec![
                    ("Players/05 - A/skin.dds", &small),
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                None,
            ),
            (
                vec![
                    ("Players/05 - A/skin.dds.common", &link),
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                None,
            ),
            // That one settles nothing for a later path.
            (
                vec![
                    ("Players/05 - A/aaa.dds", &small),
                    ("Faces/Round/aaa.dds", &small),
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                face_boots,
            ),
            // Only the gloves differ, and every claimant is named.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Gloves/Mitts/skin.dds", &large),
                ],
                Some(("skin", "face,boots,gloves")),
            ),
            (
                vec![
                    ("Faces/Round/Skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                Some(("Skin", "face,boots")),
            ),
            // The extension is no part of the path.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin.png", &picture),
                ],
                face_boots,
            ),
            // A subfolder is part of the path.
            (
                vec![
                    ("Faces/Round/jessie/skin.dds", &small),
                    ("Boots/Crocs/jessie/skin.dds", &large),
                ],
                Some(("jessie/skin", "face,boots")),
            ),
            (
                vec![
                    ("Faces/Round/jessie/skin.dds", &small),
                    ("Boots/Crocs/skin.dds", &large),
                ],
                None,
            ),
            // One size and one header, the blocks alone differing.
            (
                vec![
                    ("Faces/Round/skin.dds", &large),
                    ("Boots/Crocs/skin.dds", &other_blocks),
                ],
                face_boots,
            ),
            (identical_first.clone(), face_boots),
        ];
        for (index, (textures, conflict)) in cases.into_iter().enumerate() {
            assert_texture_conflict(
                &format!("deep_texture_conflict_{index}"),
                &textures,
                conflict,
            );
        }

        // The identical path is met first for real: `texture_claims`' map is keyed by the
        // folded path, so `aaa` is visited before `skin`, and a `?` on the first path's
        // `texture_conflict` would return before the conflict is reached.
        let temp = scratch("deep_texture_conflict_order");
        let files = combining_player(&identical_first);
        let export = written("co Midcup Deep", None, temp.path(), &files, &[]);
        let (resolved, codes) = resolved_export(&export, true);
        assert_eq!(codes, Vec::<&str>::new(), "the structure pass's findings");
        let player = &resolved.export.players[0];
        let engine = PesVersion::Pes21.engine();
        let combined = combined_folders(&resolved.export, player, engine, &BTreeSet::new());
        let paths = texture_claims(
            &player.path,
            &player.files,
            None,
            player.ingame_face.is_some(),
            &combined,
            engine,
        );
        assert_eq!(
            paths.keys().map(String::as_str).collect::<Vec<_>>(),
            ["aaa", "skin"]
        );

        // A texture one folder alone holds has nothing to differ from, so it is not read here:
        // `aab`, which cannot be, leaves the conflict on `skin` standing.
        let temp = scratch("deep_texture_conflict_unread");
        let unread = "Faces/Round/aab.dds";
        let findings = findings_for(PesVersion::Pes21, temp.path(), &files, &[unread], &[]);
        let codes: Vec<&str> = findings.iter().map(|finding| finding.code).collect();
        assert_eq!(codes, ["shared_texture_conflict", "source_read_failed"]);
    }

    #[test]
    fn combined_folders_conflict_on_a_texture_whose_hand_made_levels_differ() {
        let (small, picture, other_picture) = (bc1_dds(4, 4), png(8, 8), png(4, 4));
        let conflict = Some(("skin", "face,boots"));
        let cases = [
            // One folder's texture alone has a hand-made level, both have the same, the images
            // differ, the levels they give differ: both ends, the last alone, the first alone.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip1.png", &picture),
                ],
                None,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip1.png", &other_picture),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip2.png", &picture),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip1-2.png", &picture),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1-2.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip2.png", &picture),
                ],
                conflict,
            ),
            // The same first level, one of the two images giving every smaller one too.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip1+.png", &picture),
                ],
                conflict,
            ),
            // The same first level file, and another second one; the same level file, and
            // another alpha list.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Faces/Round/skin_mip2.png", &picture),
                    ("Boots/Crocs/skin.dds", &small),
                    ("Boots/Crocs/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin_mip2.png", &other_picture),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin_mips_alpha255-0.dds", &small),
                    ("Faces/Round/skin_mip1.png", &picture),
                    ("Boots/Crocs/skin_mips_alpha255-127.dds", &small),
                    ("Boots/Crocs/skin_mip1.png", &picture),
                ],
                conflict,
            ),
            // An alpha list is no part of the path: one folder's texture alone has a list, both
            // have the same, the lists differ.
            (
                vec![
                    ("Faces/Round/skin.dds", &small),
                    ("Boots/Crocs/skin_mips_alpha255-0.dds", &small),
                ],
                conflict,
            ),
            (
                vec![
                    ("Faces/Round/skin_mips_alpha255-0.dds", &small),
                    ("Boots/Crocs/skin_mips_alpha255-0.dds", &small),
                ],
                None,
            ),
            (
                vec![
                    ("Faces/Round/skin_mips_alpha255-0.dds", &small),
                    ("Boots/Crocs/skin_mips_alpha255-127.dds", &small),
                ],
                conflict,
            ),
        ];
        for (index, (textures, conflict)) in cases.into_iter().enumerate() {
            assert_texture_conflict(
                &format!("deep_texture_conflict_levels_{index}"),
                &textures,
                conflict,
            );
        }
    }

    #[test]
    fn two_level_files_giving_one_level_drop_the_folder_unless_passed_through() {
        let temp = scratch("deep_mip_overlap");
        let (texture, picture) = (bc1_dds(4, 4), png(2, 2));
        let files = [
            ("Players/05 - A/boots.fmdl", clean_model()),
            ("Players/05 - A/skin.dds", texture),
            ("Players/05 - A/skin_mip1-2.png", picture.clone()),
            ("Players/05 - A/skin_mip2.png", picture),
        ];
        let overlap = ContentFinding {
            pass_through_eligible: true,
            ..dropping(
                "texture_mip_overlap",
                "Players/05 - A",
                &[
                    ("file", "skin.dds"),
                    ("levels", "skin_mip1-2.png, skin_mip2.png"),
                ],
            )
        };
        assert_eq!(findings_of(temp.path(), &files, &[]), [overlap]);
    }

    #[test]
    fn an_alpha_list_is_held_to_the_levels_its_texture_is_written_with() {
        // An 8x8 texture has at most four levels, 0 to 3.
        let stored = |levels| bc1_dds_levels(8, 8, levels);
        let lists = ["0", "255-0", "255-127-0", "255-255-255-127-0"];
        // Per texture, the level each list is told is the smallest, `None` for one that fits:
        // a DDS of two levels or more keeps them, any other gets all four when its list has
        // two values or more.
        let textures = [
            ("one", "dds", stored(1), [None, None, None, Some("3")]),
            ("two", "dds", stored(2), [None, None, Some("1"), Some("1")]),
            ("full", "dds", stored(4), [None, None, None, Some("3")]),
            ("picture", "png", png(8, 8), [None, None, None, Some("3")]),
            // A level file brings all four, and one with an invalid suffix is none.
            ("given", "dds", stored(2), [None, None, None, Some("3")]),
            (
                "invalid",
                "dds",
                stored(2),
                [None, None, Some("1"), Some("1")],
            ),
        ];
        let mut files = Vec::new();
        let mut expected = Vec::new();
        for place in ["Players/05 - A", "Common"] {
            for (texture, extension, bytes, smallest) in &textures {
                for (list, smallest) in lists.into_iter().zip(smallest) {
                    // Each list's texture has a stem of its own, or they would conflict.
                    let stem = format!("{texture}{}", list.len());
                    let name = format!("{stem}_mips_alpha{list}.{extension}");
                    files.push((format!("{place}/{name}"), bytes.clone()));
                    match *texture {
                        "given" => files.push((format!("{place}/{stem}_mip1.png"), png(4, 4))),
                        "invalid" => files.push((format!("{place}/{stem}_mip0.png"), png(4, 4))),
                        _ => {}
                    }
                    if let Some(smallest) = smallest {
                        expected.push((format!("{place}/{name}"), (*smallest).to_owned()));
                    }
                }
            }
        }
        let files: Vec<(&str, Vec<u8>)> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect();
        let temp = scratch("deep_alpha_list_levels");

        let mut reported: Vec<(String, String)> = findings_of(temp.path(), &files, &[])
            .into_iter()
            .filter(|finding| finding.code == "texture_mip_level_missing")
            .map(|finding| {
                let [("file", file), ("smallest", smallest)] = finding.context.as_slice() else {
                    panic!("{finding:?}");
                };
                let path = match &finding.scope {
                    IssueScope::Folder(folder) => format!("{}/{file}", folder.as_str()),
                    IssueScope::File(path) => path.as_str().to_owned(),
                    scope => panic!("{scope:?}"),
                };
                assert!(path.ends_with(file.as_str()), "{path} is named {file}");
                (path, smallest.clone())
            })
            .collect();

        reported.sort();
        expected.sort();
        assert_eq!(reported, expected);
    }

    #[test]
    fn a_picture_with_a_level_file_keeps_its_own_size_whatever_the_picture_alone_was_made() {
        // The picture's header shows alpha and its pixels none: a check counts 7 blocks of 16
        // bytes, and a compile of the picture alone makes a texture of half that.
        let picture = png(8, 8);
        let (counted, made) = (112, 56);
        let sizes = MadeSizes::default();
        sizes.keep(source_hash(&picture), made);
        for version in [PesVersion::Pes17, PesVersion::Pes21] {
            let temp = scratch(&format!("deep_vram_levels_{version}"));
            let files = [
                "Players/05 - A/skin.png",
                "Players/05 - A/skin_mip1.png",
                "Players/05 - A/hair.png",
                // Its suffix is invalid, so it gives `hair` no level.
                "Players/05 - A/hair_mip0.png",
                "Common/skin.png",
                "Common/skin_mip1.png",
                "Common/hair.png",
            ]
            .map(|file| (file, picture.clone()));
            let checked = pass_for(version, temp.path(), &files, &[], &[]).vram;
            let settled = sizes.settled(checked.clone());
            for place in ["Players/05 - A", "Common"] {
                let read = |sizes: &BTreeMap<ScopePath, VramSize>, name: &str| {
                    let size = sizes[&path(&format!("{place}/{name}"))];
                    (size.bytes, size.assumed_dxt5.is_some())
                };
                assert_eq!(
                    (read(&checked, "skin.png"), read(&settled, "skin.png")),
                    ((counted, false), (counted, false)),
                    "{version}, {place}"
                );
                assert_eq!(
                    (read(&checked, "hair.png"), read(&settled, "hair.png")),
                    ((counted, true), (made, false)),
                    "{version}, {place}: without a level file"
                );
            }
        }
    }

    #[test]
    fn a_common_alpha_list_is_checked_only_on_a_texture_the_target_reads() {
        let temp = scratch("deep_common_alpha");
        let texture = bc1_dds(4, 4);
        // The list is malformed on all three: PES 21 reads the first, no link reaches the
        // second, and the third is refused for its name.
        let files = [
            ("Players/05 - A/boots.fmdl", clean_model()),
            ("Common/skin_mips_alpha255-300.dds", texture.clone()),
            ("Common/jessie/skin_mips_alpha255-300.dds", texture.clone()),
            ("Common/u0XXXp1_mips_alpha255-300.dds", texture),
        ];
        let on_file = |name: &str| IssueScope::File(path(&format!("Common/{name}")));
        let read = "skin_mips_alpha255-300.dds";
        let refused = "u0XXXp1_mips_alpha255-300.dds";
        let expected = [
            ContentFinding {
                code: "kit_token_old",
                scope: on_file(refused),
                context: vec![("path", format!("Common/{refused}"))],
                disposition: Disposition::DropFile,
                pass_through_eligible: false,
            },
            texture_finding_on(
                "texture_mip_invalid",
                &on_file(read),
                read,
                Disposition::DropFile,
                true,
            ),
        ];
        assert_eq!(findings_of(temp.path(), &files, &[]), expected);
    }
}

//! Kit-dependent assets (`spec/model_format.md` "Kit-dependent assets (`kitN`)"): the kit number of
//! a kit slot, the per-kit model files an output no `face.xml` lists cannot use
//! (`spec/team_compiler/pipeline.md` "4. Per-export non-model steps", Kit-dependent assets), the
//! texture variant sets a folder's textures form and the `kit_variant_missing` each gap in them
//! reports (`texture_variant_messages`, validation's half of what the textures tasks complete),
//! and the keys a texture's path goes by in the lookups (`kit_lookup_keys`). The token a file
//! stem carries, `kit1` to `kit9`, `kitN` or the `kitF` fallback, is the export format's
//! (`aesthetics_export::kit_token`).

use std::collections::{BTreeMap, BTreeSet};

use aesthetics_export::{
    FileDescriptor, FileKind, KitToken, ModelFormat, ResolvedAestheticsExport, SharedKind,
    ValidatedAestheticsExport, kit_path_token, kit_token,
};
use kit_config::KitSlot;
use pes_version::{Engine, PesVersion};
use studio_core::{Disposition, ExportId, Message, Scope};
use vtree::ScopePath;

use crate::messages::{Code, tool_message};
use crate::mip_levels;
use crate::plan::ids::shared_folders_taking_ids;
use crate::plan::roles::{
    TextureClaim, combined_folders, file_stem, linked_common_files, native_format, plans_a_package,
    texture_claims,
};
use crate::plan::{common_texture_directories, mapped_players};

/// The kit number of a player kit `slot` (`p1` is 1); `None` for the goalkeeper's `g1`, which
/// is not a number of its own: the number picked in the game selects the outfield and the
/// goalkeeper kit together.
fn kit_number(slot: KitSlot) -> Option<u8> {
    match slot {
        KitSlot::P1 => Some(1),
        KitSlot::P2 => Some(2),
        KitSlot::P3 => Some(3),
        KitSlot::P4 => Some(4),
        KitSlot::P5 => Some(5),
        KitSlot::P6 => Some(6),
        KitSlot::P7 => Some(7),
        KitSlot::P8 => Some(8),
        KitSlot::P9 => Some(9),
        KitSlot::G1 => None,
    }
}

/// The kit numbers `export` defines, ascending (its kits go by slot): what a texture's
/// variant sets are completed and checked against. A refs export's kit folders are
/// `file_not_used` whole, so it defines none.
pub(crate) fn kit_numbers(export: &ValidatedAestheticsExport) -> Vec<u8> {
    if export.team_name.is_referees() {
        return Vec::new();
    }
    export
        .kits
        .kits
        .keys()
        .filter_map(|slot| kit_number(*slot))
        .collect()
}

/// Per-kit model files of one part (`pants_kit1.fmdl`, `pants_kit2.model`): where the game reads
/// no `face.xml` naming the set, nothing switches models with the kit, so only the set's
/// fallback — its `kitF` file, else its lowest variant — is compiled.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ModelVariantSet {
    /// The set's reference with the fallback's extension, as `kit_variant_model_left_out`
    /// names it (`pants_kitN.fmdl`).
    pub(crate) reference: String,
    /// The export path of the fallback member, the one compiled
    /// (`Players/05 - A/pants_kitF.fmdl`, or `pants_kit1.fmdl` when the set holds no `kitF`).
    pub(crate) used: ScopePath,
    /// The export paths of the other members, which nothing reads.
    pub(crate) left_out: Vec<ScopePath>,
}

/// The kit number a kit set member's token names: a variant's; `None` for the `kitF`
/// fallback and the `kitN` reference, which are members without a number.
pub(crate) fn member_kit(token: KitToken) -> Option<u8> {
    match token {
        KitToken::Variant(kit) => Some(kit),
        KitToken::Reference | KitToken::Fallback => None,
    }
}

/// The index of the member of `members` the set's `kitN` reference and its listed entry
/// stand for: its lowest-numbered variant, or its `kitF` fallback when it has no variant.
/// `members` are the set's members in any order, `kit` answering each one's kit number —
/// `None` for a `kitF` member; `None` for an empty set.
pub(crate) fn representative<T>(members: &[T], kit: impl Fn(&T) -> Option<u8>) -> Option<usize> {
    members
        .iter()
        .enumerate()
        // A variant before the `kitF` member, then the lowest number.
        .min_by_key(|(_, member)| (kit(member).is_none(), kit(member)))
        .map(|(index, _)| index)
}

/// The index of the member of `members` that is the set's fallback — its `kitF` member
/// when it has one, else its lowest-numbered variant (`representative`); `None` for an
/// empty set.
pub(crate) fn fallback<T>(members: &[T], kit: impl Fn(&T) -> Option<u8>) -> Option<usize> {
    members
        .iter()
        .position(|member| kit(member).is_none())
        .or_else(|| representative(members, kit))
}

/// One per-kit model file of a set, as `model_variant_sets` orders them.
struct Variant<'a> {
    /// Its kit number, `None` for the set's `kitF` fallback, which sorts before every
    /// variant and so is the used member when the set has one.
    kit: Option<u8>,
    /// The index of its source among the sources given.
    source: usize,
    /// It is in the other engine's format, which the target's format beats.
    other_format: bool,
    /// Its directory's export path.
    directory: Option<ScopePath>,
    /// Its export path.
    path: &'a ScopePath,
    /// Its set's reference with its own extension (`pants_kitN.fmdl`).
    reference: String,
}

/// The sets of per-kit model files among `sources`, the files of each folder one part is built
/// from that may take a role there (`roles::role_files`), the player's own first and then each
/// combined shared folder's in link order, on a target of `engine`: the `.fmdl` and `.model`
/// members whose stems differ only in their token's last character (compared case-folded, as
/// the file system compares names), a `kitF` file joining as the set's fallback, form a set,
/// whatever their format and wherever they sit among the sources. The part merges them, so a
/// set split between a folder and its `face/`, or between a player and a shared folder he
/// combines, is one set. A set of one (a lone variant, or `kitF` alone) is an ordinary model.
///
/// A member present in both formats is one member, the target's format (`.fmdl` on Fox,
/// `.model` on pre-Fox) its selected representation, as the selection order says. The file of
/// the other format beside it is neither `used` nor left out: it is a model the target's beats
/// (`FolderModels::beaten`), for every member. Of two
/// files of the used member's token in two directories, the earlier source's is used
/// (the player's own wins a name he and a combined folder both hold) and the other is neither
/// used nor left out: another part of it, which the part merges with it. Every file of
/// another number is left out, wherever it sits: merged, it would show in every kit's model.
/// Of two of the used member in one directory, two spellings of one name on a case-sensitive
/// file system, the first is used and the other left out. Ordered by reference.
pub(crate) fn model_variant_sets(
    sources: &[Vec<&FileDescriptor>],
    engine: Engine,
) -> Vec<ModelVariantSet> {
    // Each set's members by folded reference stem, in the sources' file order.
    let mut sets: BTreeMap<String, Vec<Variant<'_>>> = BTreeMap::new();
    for (source, files) in sources.iter().enumerate() {
        for file in files {
            let other_format = match file.kind {
                FileKind::Model(format @ (ModelFormat::Fmdl | ModelFormat::PesModel)) => {
                    format != native_format(engine)
                }
                FileKind::Model(ModelFormat::Gltf)
                | FileKind::Texture
                | FileKind::Skl
                | FileKind::Fclo
                | FileKind::Xml
                | FileKind::Mtl
                | FileKind::MaterialsToml
                | FileKind::Bin
                | FileKind::SharedLink(_)
                | FileKind::CommonLink
                | FileKind::CopyLink
                | FileKind::Marker(_)
                | FileKind::Metadata(_)
                | FileKind::Other => continue,
            };
            let name = file.path.name();
            let stem = file_stem(name);
            let (kit, reference) = match kit_token(stem) {
                Some((token @ (KitToken::Variant(_) | KitToken::Fallback), reference)) => {
                    (member_kit(token), reference)
                }
                Some((KitToken::Reference, _)) | None => continue,
            };
            sets.entry(vtree::fold_name(&reference))
                .or_default()
                .push(Variant {
                    kit,
                    source,
                    other_format,
                    directory: file.path.parent(),
                    path: &file.path,
                    reference: format!("{reference}{}", &name[stem.len()..]),
                });
        }
    }
    sets.into_values()
        .filter_map(|mut variants| {
            // A stable sort: the `kitF` fallback first, then of the files of one number the
            // earlier source's first, and in one source the target's format before the
            // other's, then the sources' order.
            variants.sort_by_key(|variant| (variant.kit, variant.source, variant.other_format));
            // The used member is the set's fallback — `kitF` before every variant, else
            // the lowest one.
            let used_kit = variants[fallback(&variants, |variant| variant.kit)?].kit;
            variants.dedup_by(|later, kept| {
                let beaten =
                    later.directory == kept.directory && later.other_format && !kept.other_format;
                // Another part of the used member is merged with it; a left-out number's
                // other parts are left out with it, or they would merge into every kit's
                // model.
                let used_kit_part = later.kit == used_kit && later.directory != kept.directory;
                later.kit == kept.kit && (beaten || used_kit_part)
            });
            let (used, others) = variants.split_first()?;
            if others.is_empty() {
                return None;
            }
            Some(ModelVariantSet {
                reference: used.reference.clone(),
                used: used.path.clone(),
                left_out: others.iter().map(|variant| variant.path.clone()).collect(),
            })
        })
        .collect()
}

/// Whether `stem` is a set's `kitF` fallback file (`pants_kitF`).
pub(crate) fn kit_fallback_stem(stem: &str) -> bool {
    matches!(kit_token(stem), Some((KitToken::Fallback, _)))
}

/// Whether `stem` — a file's name in a packed package, its extension dropped — is a `kitF`
/// member's: the `kitF` token in any letter case, `pants_kitF` as the member spells it
/// or `oral_pants_kitf_win32` as `packed_model_name` folds it. The fold reads `kitf`,
/// which the export's rules make no token, as a member's own `kitf`-spelled file too:
/// the packed name is all the strip sees, and one such file cannot be told from the
/// fallback's.
pub(crate) fn packed_fallback_stem(stem: &str) -> bool {
    let folded = vtree::fold_name(stem);
    let bytes = folded.as_bytes();
    folded.match_indices("kitf").any(|(at, _)| {
        let delimits =
            |byte: Option<&u8>| byte.is_none_or(|byte| matches!(byte, b'_' | b'-' | b'.'));
        delimits(at.checked_sub(1).and_then(|index| bytes.get(index)))
            && delimits(bytes.get(at + "kitf".len()))
    })
}

/// The keys `path`, a texture's path below its folder without its extension
/// (`jessie/pants_kitF`, `kit1/armor_bsm`), goes by in a by-stem lookup, folded as the
/// lookups compare, its own first when it has one: a kit set's variant (`kit1/armor_bsm`,
/// `pants_kit1`) under its own folded path and its set's folded `kitN` reference
/// (`kitn/armor_bsm`, `pants_kitn`); a `kitF` member under the reference's alone, it being
/// never a file under its own name — a path naming `kitF` finds nothing while its set's
/// `kitN` reference finds it; anything else, the `kitN` reference itself included, under its
/// own folded spelling. The member's token is `kit_path_token`'s: the file name's first, else
/// the first directory segment spelled exactly as one.
pub(crate) fn kit_lookup_keys(path: &str) -> Vec<String> {
    match kit_path_token(path) {
        Some((KitToken::Variant(_), reference)) => {
            vec![vtree::fold_name(path), vtree::fold_name(&reference)]
        }
        Some((KitToken::Fallback, reference)) => vec![vtree::fold_name(&reference)],
        Some((KitToken::Reference, _)) | None => vec![vtree::fold_name(path)],
    }
}

/// One kit variant set among a folder's texture paths, as `texture_variant_sets` finds it.
pub(crate) struct TextureVariantSet {
    /// The position in the paths given of the member serving every kit number the set
    /// lacks: its `kitF` fallback, else its lowest-numbered variant.
    pub(crate) fallback: usize,
    /// The fallback member is the set's `kitF` file, which is never emitted under its own
    /// name.
    pub(crate) kit_fallback: bool,
    /// The set's `kitN` reference, spelled as the fallback member spells it
    /// (`pants_kitN`, `kitN/armor_bsm`).
    pub(crate) reference: String,
    /// The kit numbers the set holds a variant of.
    pub(crate) variants: BTreeSet<u8>,
}

/// The kit variant sets among `paths`, each a texture's path below its folder without its
/// extension as spelled (`kit1/armor_bsm`, `pants_kit2`): the members of one reference,
/// compared case-folded, are a set — its `kit1` to `kit9` variants and its `kitF` fallback —
/// the token the file name's or a whole directory segment's, spelled exactly, the file
/// name's winning over a directory's (`kit_path_token`). A set is one directory's: another
/// subfolder's files form their own sets there. Each set's fallback is its `kitF` member
/// else its lowest variant (`fallback`). A lone member is a set of one.
pub(crate) fn texture_variant_sets<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<TextureVariantSet> {
    // Every member as (kit number — `None` for the `kitF` fallback —, position in `paths`,
    // folded reference, reference spelled), sorted so each set is a run with its fallback
    // first.
    let mut members: Vec<(Option<u8>, usize, String, String)> = paths
        .into_iter()
        .enumerate()
        .filter_map(|(index, path)| match kit_path_token(path)? {
            (token @ (KitToken::Variant(_) | KitToken::Fallback), reference) => Some((
                member_kit(token),
                index,
                vtree::fold_name(&reference),
                reference,
            )),
            (KitToken::Reference, _) => None,
        })
        .collect();
    members.sort_by(|a, b| a.2.cmp(&b.2).then(a.0.cmp(&b.0)));
    members
        .chunk_by(|a, b| a.2 == b.2)
        .map(|set| {
            let fallback = fallback(set, |member| member.0).expect("every set has a member");
            let member = &set[fallback];
            TextureVariantSet {
                fallback: member.1,
                kit_fallback: member.0.is_none(),
                reference: member.3.clone(),
                variants: set.iter().filter_map(|member| member.0).collect(),
            }
        })
        .collect()
}

/// `kit_variant_missing` for `resolved`: for each texture variant set without a `kitF`
/// fallback in a folder planning gives a textures task, one Warning per kit number the
/// export defines and the set lacks, on that folder (`spec/model_format.md` "Kit-dependent
/// assets"). The decision is `check`'s and `compile`'s alike, made once here: a compile's
/// textures tasks complete the same sets against the same numbers without reporting. Empty
/// for an export that defines no kit number, and on PES 18-21 for a set whose reference the
/// folder holds as a texture of the member's own (`pants_kitN`), which serves every gap.
///
/// The folders walked are planning's: each mapped player folder that plans a package
/// (`plans_a_package`), his own textures then each combined folder's, as `resolve_path`
/// leaves them when no two conflict (a path his folder holds as a texture or a texture link is
/// his alone), each shared boots or gloves folder taking an ID (`shared_folders_taking_ids`),
/// and each `Common/` texture directory with the textures planning's task holds
/// (`common_texture_directories`).
pub(crate) fn texture_variant_messages(
    resolved: &ResolvedAestheticsExport,
    version: PesVersion,
    export_id: ExportId,
    hand_weighted: &BTreeSet<ScopePath>,
) -> Vec<Message> {
    let export = &resolved.export;
    let kits = kit_numbers(export);
    if kits.is_empty() {
        return Vec::new();
    }
    let engine = version.engine();
    let mut messages = Vec::new();
    for player in mapped_players(export) {
        if !plans_a_package(export, player, engine, hand_weighted) {
            continue;
        }
        let combined = combined_folders(export, player, engine, hand_weighted);
        let paths = written_paths(texture_claims(
            &player.path,
            &player.files,
            None,
            player.has_no_face_folder(),
            &combined,
            engine,
        ));
        messages.extend(variant_messages(
            &paths,
            &kits,
            engine,
            export_id,
            player.path.clone(),
        ));
    }
    for kind in [SharedKind::Boots, SharedKind::Gloves] {
        for folder in shared_folders_taking_ids(export, engine, kind, hand_weighted) {
            let paths = written_paths(texture_claims(
                &folder.path,
                &folder.files,
                Some(kind),
                false,
                &[],
                engine,
            ));
            messages.extend(variant_messages(
                &paths,
                &kits,
                engine,
                export_id,
                folder.path.clone(),
            ));
        }
    }
    let linked_common = linked_common_files(export);
    for (directory, textures) in
        common_texture_directories(&export.common, engine, &linked_common).into_values()
    {
        let belows = mip_levels::common_belows(&directory, &textures);
        // A level file is written into its texture, so it is no member of a set.
        let level_files = mip_levels::valid_level_files(&mip_levels::level_files(&belows));
        let paths: Vec<String> = belows
            .into_iter()
            .enumerate()
            .filter(|(index, _)| !level_files.contains(index))
            .map(|(_, below)| below)
            .collect();
        messages.extend(variant_messages(
            &paths, &kits, engine, export_id, directory,
        ));
    }
    messages
}

/// The `kit_variant_missing` messages of one folder's texture `paths`, each set's fallback
/// serving the kit numbers `kits` it lacks on a target of `engine`, on `folder`.
fn variant_messages(
    paths: &[String],
    kits: &[u8],
    engine: Engine,
    export_id: ExportId,
    folder: ScopePath,
) -> Vec<Message> {
    let scope = || Scope::Folder {
        export_id,
        path: folder.clone(),
    };
    let mut messages = Vec::new();
    for set in texture_variant_sets(paths.iter().map(String::as_str)) {
        // A `kitF` fallback serves the gaps silently; only a variant fallback is reported.
        if set.kit_fallback {
            continue;
        }
        let reference = vtree::fold_name(&set.reference);
        if engine == Engine::Fox && paths.iter().any(|path| vtree::fold_name(path) == reference) {
            continue;
        }
        for &kit in kits {
            if set.variants.contains(&kit) {
                continue;
            }
            messages.push(tool_message(
                Code::KitVariantMissing,
                scope(),
                Disposition::Keep,
                vec![
                    ("texture", set.reference.clone()),
                    ("kit", kit.to_string()),
                    ("copied", paths[set.fallback].clone()),
                ],
            ));
        }
    }
    messages
}

/// The texture paths the textures task of a model folder writes, as spelled, of its `claims`
/// (`texture_claims`): one claimed first by a `.common` link is no texture of the folder's.
fn written_paths(claims: BTreeMap<String, Vec<TextureClaim>>) -> Vec<String> {
    claims
        .into_values()
        .filter_map(|claims| claims.into_iter().next())
        .filter(|claim| claim.file.is_some())
        .map(|claim| claim.below)
        .collect()
}

#[cfg(test)]
mod tests {
    use aesthetics_export::test_exports::TestExport;

    use super::*;
    use crate::testing::{resolved, resolved_export};

    #[test]
    fn only_the_player_kit_slots_are_kit_numbers() {
        assert_eq!(kit_number(KitSlot::P1), Some(1));
        assert_eq!(kit_number(KitSlot::P9), Some(9));
        assert_eq!(kit_number(KitSlot::G1), None);
    }

    /// The files at `paths`, classified by name.
    fn files(paths: &[&str]) -> Vec<FileDescriptor> {
        paths
            .iter()
            .map(|path| {
                let path = ScopePath::new(path).unwrap();
                FileDescriptor {
                    size: 0,
                    kind: aesthetics_export::classify(path.name()),
                    source: path.clone(),
                    path,
                }
            })
            .collect()
    }

    /// `model_variant_sets` of the files at `paths` on Fox, as (reference, used, left-out
    /// paths).
    fn sets(paths: &[&str]) -> Vec<(String, String, Vec<String>)> {
        engine_sets(paths, Engine::Fox)
    }

    /// `model_variant_sets` of the files at `paths` on a target of `engine`, as (reference,
    /// used, left-out paths).
    fn engine_sets(paths: &[&str], engine: Engine) -> Vec<(String, String, Vec<String>)> {
        source_sets(&[paths], engine)
    }

    /// `model_variant_sets` of the sources whose files are at `sources` on a target of
    /// `engine`, as (reference, used file name, left-out paths).
    fn source_sets(sources: &[&[&str]], engine: Engine) -> Vec<(String, String, Vec<String>)> {
        let files: Vec<Vec<FileDescriptor>> = sources.iter().map(|paths| files(paths)).collect();
        let sources: Vec<Vec<&FileDescriptor>> =
            files.iter().map(|files| files.iter().collect()).collect();
        model_variant_sets(&sources, engine)
            .into_iter()
            .map(|set| {
                let left_out = set
                    .left_out
                    .iter()
                    .map(|path| path.as_str().to_owned())
                    .collect();
                (set.reference, set.used.name().to_owned(), left_out)
            })
            .collect()
    }

    #[test]
    fn a_set_spans_the_directories_and_sources_of_its_part() {
        // Split between a player folder and its `face/`: one set.
        assert_eq!(
            sets(&["P/pants_kit2.fmdl", "P/face/pants_kit1.fmdl"]),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kit1.fmdl".to_owned(),
                vec!["P/pants_kit2.fmdl".to_owned()]
            )]
        );
        // Split between the player and a shared folder he combines: one set, whichever holds
        // the lower variant.
        assert_eq!(
            source_sets(
                &[
                    &["P/boots_kit2.fmdl"],
                    &["B/boots.fmdl", "B/boots_kit1.fmdl"]
                ],
                Engine::Fox
            ),
            [(
                "boots_kitN.fmdl".to_owned(),
                "boots_kit1.fmdl".to_owned(),
                vec!["P/boots_kit2.fmdl".to_owned()]
            )]
        );
        // One number in two sources: the player's own is the variant, the shared one of its
        // number another part of that kit, neither used nor left out.
        assert_eq!(
            source_sets(
                &[
                    &["P/boots_kit1.fmdl"],
                    &["B/boots_kit1.fmdl", "B/boots_kit2.fmdl"]
                ],
                Engine::Fox
            ),
            [(
                "boots_kitN.fmdl".to_owned(),
                "boots_kit1.fmdl".to_owned(),
                vec!["B/boots_kit2.fmdl".to_owned()]
            )]
        );
        assert_eq!(
            source_sets(
                &[&["P/boots_kit1.model"], &["B/boots_kit1.fmdl"]],
                Engine::Fox
            ),
            []
        );
        // In one source too: a `face/` variant of the number of one directly in the folder is
        // another part of that kit.
        assert_eq!(sets(&["P/pants_kit1.fmdl", "P/face/pants_kit1.fmdl"]), []);
    }

    #[test]
    fn every_file_of_a_left_out_kit_number_is_left_out_wherever_it_sits() {
        // Crocs' `pants_kit2` is a second part of kit 2, which no kit compiles: merged, it
        // would show in every kit's model.
        assert_eq!(
            source_sets(
                &[
                    &["P/pants_kit1.fmdl", "P/pants_kit2.fmdl"],
                    &["Faces/Crocs/pants_kit2.fmdl"]
                ],
                Engine::Fox
            ),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kit1.fmdl".to_owned(),
                vec![
                    "P/pants_kit2.fmdl".to_owned(),
                    "Faces/Crocs/pants_kit2.fmdl".to_owned()
                ]
            )]
        );
        // Of either format: nothing beside the Crocs `.model` beats it, so it is left out too.
        assert_eq!(
            source_sets(
                &[
                    &["P/pants_kit1.fmdl", "P/pants_kit2.fmdl"],
                    &["Faces/Crocs/pants_kit2.model"]
                ],
                Engine::Fox
            ),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kit1.fmdl".to_owned(),
                vec![
                    "P/pants_kit2.fmdl".to_owned(),
                    "Faces/Crocs/pants_kit2.model".to_owned()
                ]
            )]
        );
        // In one source too: a `face/` file of a left-out number is left out.
        assert_eq!(
            sets(&[
                "P/pants_kit1.fmdl",
                "P/pants_kit2.fmdl",
                "P/face/pants_kit2.fmdl"
            ]),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kit1.fmdl".to_owned(),
                vec![
                    "P/pants_kit2.fmdl".to_owned(),
                    "P/face/pants_kit2.fmdl".to_owned()
                ]
            )]
        );
    }

    #[test]
    fn a_model_variant_set_counts_either_native_format_one_variant_per_kit_its_fmdl_first() {
        let set = |reference: &str, used: &str, left_out: &[&str]| {
            (
                reference.to_owned(),
                used.to_owned(),
                left_out.iter().map(|path| (*path).to_owned()).collect(),
            )
        };
        assert_eq!(
            sets(&[
                "P/pants_kit1.model",
                "P/pants_kit2.model",
                "P/pants_kit1.mtl"
            ]),
            [set(
                "pants_kitN.model",
                "pants_kit1.model",
                &["P/pants_kit2.model"]
            )]
        );
        // Mixed formats: the lowest variant names the reference's extension.
        assert_eq!(
            sets(&["P/pants_kit2.fmdl", "P/pants_kit1.model"]),
            [set(
                "pants_kitN.model",
                "pants_kit1.model",
                &["P/pants_kit2.fmdl"]
            )]
        );
        // A variant in both formats is one variant, its FMDL the selected representation:
        // the `.model` of its number is neither used nor left out (the FMDL beats it).
        assert_eq!(
            sets(&[
                "P/pants_kit1.model",
                "P/pants_kit1.fmdl",
                "P/pants_kit2.model",
                "P/pants_kit2.fmdl",
            ]),
            [set(
                "pants_kitN.fmdl",
                "pants_kit1.fmdl",
                &["P/pants_kit2.fmdl"]
            )]
        );
        // One variant in two formats is no set.
        assert_eq!(sets(&["P/pants_kit1.model", "P/pants_kit1.fmdl"]), []);
        // A glTF is no variant here.
        assert_eq!(sets(&["P/pants_kit1.fmdl", "P/pants_kit2.glb"]), []);
        // Two files of one number and one format (a case-sensitive file system holds both):
        // the first in the folder is used, the other is a left-out variant, not dropped in
        // silence as the `.model` beside an FMDL of its number is.
        assert_eq!(
            sets(&[
                "P/pants_kit1.fmdl",
                "P/Pants_kit1.fmdl",
                "P/pants_kit2.fmdl"
            ]),
            [set(
                "pants_kitN.fmdl",
                "pants_kit1.fmdl",
                &["P/Pants_kit1.fmdl", "P/pants_kit2.fmdl"]
            )]
        );
    }

    #[test]
    fn a_kits_fallback_is_the_used_member_and_kits_alone_is_no_set() {
        // The `kitF` file is the set's fallback: used, the variants left out, the reference
        // keeping its extension.
        assert_eq!(
            sets(&["P/pants_kit1.fmdl", "P/pants_kitF.fmdl"]),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kitF.fmdl".to_owned(),
                vec!["P/pants_kit1.fmdl".to_owned()]
            )]
        );
        // In both formats, the fallback is represented by the target's, as a variant is.
        assert_eq!(
            sets(&[
                "P/pants_kit1.fmdl",
                "P/pants_kitF.model",
                "P/pants_kitF.fmdl"
            ]),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kitF.fmdl".to_owned(),
                vec!["P/pants_kit1.fmdl".to_owned()]
            )]
        );
        // `kitF` alone is an ordinary model, as a lone variant is.
        assert_eq!(sets(&["P/pants_kitF.fmdl"]), []);
    }

    #[test]
    fn a_packed_name_s_fallback_is_its_kitf_token_between_delimiters() {
        // `kitf` in any case, as a packed name carries it, delimited as the token is.
        for stem in [
            "oral_pants_kitf_win32",
            "kitf_pants",
            "pants_kitF",
            "pants-kitf.x",
        ] {
            assert!(packed_fallback_stem(stem), "{stem}");
        }
        for stem in ["pants_kitfx", "pantskitf", "xkitf_pants", "skin"] {
            assert!(!packed_fallback_stem(stem), "{stem}");
        }
    }

    #[test]
    fn a_fallback_stem_is_the_kitf_token_s_spelling_alone() {
        assert!(kit_fallback_stem("pants_kitF"));
        assert!(!kit_fallback_stem("pants_kit1"));
        assert!(!kit_fallback_stem("pants_kitf"));
        assert!(!kit_fallback_stem("skin"));
    }

    #[test]
    fn a_set_member_goes_by_its_own_key_and_its_reference_s_the_fallback_by_the_reference_alone() {
        // A variant under its own folded path and its set's folded reference.
        assert_eq!(
            kit_lookup_keys("kit1/armor_bsm"),
            ["kit1/armor_bsm", "kitn/armor_bsm"]
        );
        assert_eq!(kit_lookup_keys("pants_kit2"), ["pants_kit2", "pants_kitn"]);
        // The `kitF` member under the reference's alone: a path naming its own spelling
        // finds nothing.
        assert_eq!(kit_lookup_keys("kitF/armor_bsm"), ["kitn/armor_bsm"]);
        assert_eq!(kit_lookup_keys("pants_kitF"), ["pants_kitn"]);
        // The `kitN` reference's own key is its reference's.
        assert_eq!(kit_lookup_keys("kitN/armor_bsm"), ["kitn/armor_bsm"]);
        // No token, its own folded path alone; the token reads in the file name or a
        // whole directory segment.
        assert_eq!(kit_lookup_keys("jessie/hair"), ["jessie/hair"]);
        assert_eq!(kit_lookup_keys("jessie/kitF_pants"), ["jessie/kitn_pants"]);
        // `Kit1` is no token (the token is spelled exactly so): folded alone.
        assert_eq!(kit_lookup_keys("Pants_Kit1"), ["pants_kit1"]);
        assert_eq!(kit_lookup_keys("skin"), ["skin"]);
    }

    #[test]
    fn a_members_kit_number_is_none_for_the_fallback_and_reference() {
        assert_eq!(member_kit(KitToken::Variant(3)), Some(3));
        assert_eq!(member_kit(KitToken::Fallback), None);
        assert_eq!(member_kit(KitToken::Reference), None);
    }

    #[test]
    fn a_set_s_fallback_is_its_kitf_else_its_lowest_variant_its_representative_the_reverse() {
        let members = [(Some(3), "three"), (Some(1), "one"), (None, "kitf")];
        let kit = |member: &(Option<u8>, &str)| member.0;
        assert_eq!(fallback(&members, kit), Some(2));
        assert_eq!(representative(&members, kit), Some(1));
        let variants_only = [(Some(3), "three"), (Some(1), "one")];
        assert_eq!(fallback(&variants_only, kit), Some(1));
        assert_eq!(representative(&variants_only, kit), Some(1));
        let fallback_only = [(None, "kitf")];
        assert_eq!(fallback(&fallback_only, kit), Some(0));
        assert_eq!(representative(&fallback_only, kit), Some(0));
    }

    #[test]
    fn a_variant_in_both_formats_is_represented_by_the_target_s_format() {
        let paths = [
            "P/pants_kit1.fmdl",
            "P/pants_kit1.model",
            "P/pants_kit2.model",
        ];
        let left_out = vec!["P/pants_kit2.model".to_owned()];
        assert_eq!(
            engine_sets(&paths, Engine::Fox),
            [(
                "pants_kitN.fmdl".to_owned(),
                "pants_kit1.fmdl".to_owned(),
                left_out.clone()
            )]
        );
        assert_eq!(
            engine_sets(&paths, Engine::PreFox),
            [(
                "pants_kitN.model".to_owned(),
                "pants_kit1.model".to_owned(),
                left_out
            )]
        );
    }

    /// `texture_variant_messages` of `resolved` for `version` as (scope, texture, kit,
    /// copied), each asserted a `kit_variant_missing` Warning that keeps everything.
    fn variant_messages(
        resolved: &ResolvedAestheticsExport,
        version: PesVersion,
    ) -> Vec<(String, String, String, String)> {
        texture_variant_messages(resolved, version, ExportId(0), &BTreeSet::new())
            .iter()
            .map(|message| {
                assert_eq!(message.code.code, "kit_variant_missing");
                assert_eq!(
                    (message.severity, message.disposition),
                    (studio_core::Severity::Warning, Disposition::Keep)
                );
                let Scope::Folder { path, .. } = &message.scope else {
                    panic!("{:?}", message.scope);
                };
                let [(texture_key, texture), (kit_key, kit), (copied_key, copied)] =
                    message.context.as_slice()
                else {
                    panic!("{:?}", message.context);
                };
                assert_eq!((texture_key.as_str(), kit_key.as_str()), ("texture", "kit"));
                assert_eq!(copied_key, "copied");
                (
                    path.as_str().to_owned(),
                    texture.clone(),
                    kit.clone(),
                    copied.clone(),
                )
            })
            .collect()
    }

    /// `resolved`'s export of `files` and `folders` for `version`, a clean export.
    fn resolved_for(
        name: &str,
        version: PesVersion,
        files: &[(&str, u64)],
        folders: &[&str],
        players_txt: Option<&[u8]>,
    ) -> ResolvedAestheticsExport {
        if version == PesVersion::Pes21 {
            return resolved(name, files, folders, players_txt);
        }
        let mut export = TestExport::new(name, version);
        for (path, size) in files {
            export = export.sized(path, *size);
        }
        for path in folders {
            export = export.folder(path);
        }
        if let Some(bytes) = players_txt {
            export = export.file("players.txt", bytes);
        }
        let (resolved, issues) = resolved_export(&export, true);
        assert_eq!(issues, Vec::<&str>::new(), "a clean export");
        resolved
    }

    #[test]
    fn a_variant_set_s_fallback_serves_every_kit_number_it_lacks() {
        // `pants_kit1` and `pants_kit3` hold different images; kits 1 to 3.
        let files = [
            ("Players/05 - A/face_high.fmdl", 1),
            ("Players/05 - A/pants_kit1.dds", 1),
            ("Players/05 - A/pants_kit3.dds", 1),
        ];
        let kits = ["Kits/p1", "Kits/p2", "Kits/p3"];
        let missing = |kit: &str| {
            (
                "Players/05 - A".to_owned(),
                "pants_kitN".to_owned(),
                kit.to_owned(),
                "pants_kit1".to_owned(),
            )
        };
        let export = resolved_for("co Midcup Kits", PesVersion::Pes21, &files, &kits, None);
        assert_eq!(variant_messages(&export, PesVersion::Pes21), [missing("2")]);

        // Kits 1 to 4: two Warnings, in kit order, the same on pre-Fox.
        let kits = ["Kits/p1", "Kits/p2", "Kits/p3", "Kits/p4"];
        for version in [PesVersion::Pes21, PesVersion::Pes17] {
            let export = resolved_for("co Midcup Kits", version, &files, &kits, None);
            assert_eq!(
                variant_messages(&export, version),
                [missing("2"), missing("4")],
                "{version:?}"
            );
        }

        // Every number has a variant: no Warning.
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &files,
            &["Kits/p1", "Kits/p3"],
            None,
        );
        assert!(variant_messages(&export, PesVersion::Pes21).is_empty());
    }

    #[test]
    fn a_member_s_own_kit_n_texture_serves_its_set_s_gaps_on_fox_alone() {
        // Kits 1 and 2: `pants` lacks kit 2, and so does `socks`, which has no such file. The
        // same goes for `armor_bsm` and `cape_bsm`, whose sets are spelled by kit folders.
        let files = [
            ("Players/05 - A/face_high.fmdl", 1),
            ("Players/05 - A/pants_kit1.dds", 1),
            ("Players/05 - A/pants_KITN.dds", 1),
            ("Players/05 - A/socks_kit1.dds", 1),
            ("Players/05 - A/kit1/armor_bsm.dds", 1),
            ("Players/05 - A/kitN/armor_bsm.dds", 1),
            ("Players/05 - A/kit1/cape_bsm.dds", 1),
        ];
        let gap = |reference: &str| {
            (
                "Players/05 - A".to_owned(),
                reference.to_owned(),
                "2".to_owned(),
                reference.replace("kitN", "kit1"),
            )
        };
        for (version, gaps) in [
            (
                PesVersion::Pes21,
                ["kitN/cape_bsm", "socks_kitN"].map(gap).to_vec(),
            ),
            (
                PesVersion::Pes17,
                [
                    "kitN/armor_bsm",
                    "kitN/cape_bsm",
                    "pants_kitN",
                    "socks_kitN",
                ]
                .map(gap)
                .to_vec(),
            ),
        ] {
            let kits = ["Kits/p1", "Kits/p2"];
            let export = resolved_for("co Midcup Kits", version, &files, &kits, None);
            assert_eq!(variant_messages(&export, version), gaps, "{version:?}");
        }
    }

    #[test]
    fn each_set_of_a_folder_is_reported_from_its_own_fallback_and_nothing_else_is() {
        // `pants` has only kit 3, `socks` kits 2 and 3; `shirt` and `skit1` hold no token.
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[
                ("Players/05 - A/face_high.fmdl", 1),
                ("Players/05 - A/pants_kit3.dds", 1),
                ("Players/05 - A/socks_kit2.dds", 1),
                ("Players/05 - A/socks_kit3.dds", 1),
                ("Players/05 - A/shirt.dds", 1),
                ("Players/05 - A/skit1.dds", 1),
            ],
            &["Kits/p1"],
            None,
        );

        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            [
                (
                    "Players/05 - A".to_owned(),
                    "pants_kitN".to_owned(),
                    "1".to_owned(),
                    "pants_kit3".to_owned()
                ),
                (
                    "Players/05 - A".to_owned(),
                    "socks_kitN".to_owned(),
                    "1".to_owned(),
                    "socks_kit2".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_common_textures_set_reports_on_the_common_directory() {
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[("Common/tape_kit2.dds", 1), ("Common/hair.dds", 1)],
            &["Kits/p1", "Kits/p2"],
            None,
        );

        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            [(
                "Common".to_owned(),
                "tape_kitN".to_owned(),
                "1".to_owned(),
                "tape_kit2".to_owned()
            )]
        );
    }

    #[test]
    fn a_member_s_level_files_are_no_set_and_its_alpha_list_no_part_of_its_name() {
        // In each folder both kits' textures have a hand-made level, and kit 2's an alpha list
        // too. Two files are textures of their own, whose sets lack kit 2: `_mip0` names no level,
        // and there is no `skirt_kit1` for the last to give one to.
        let files = |folder: &str| {
            [
                "pants_kit1.dds",
                "pants_kit1_mip2.dds",
                "pants_kit1_mip0.dds",
                "pants_kit2_mips_alpha255-0.dds",
                "pants_kit2_mip1.png",
                "skirt_kit1_mip2.dds",
            ]
            .map(|file| format!("{folder}/{file}"))
        };
        let folders = ["Players/05 - A", "Common"];
        let textures = folders.map(files);
        let mut listed = vec![("Players/05 - A/face_high.fmdl", 1)];
        listed.extend(textures.iter().flatten().map(|path| (path.as_str(), 1)));
        let kits = ["Kits/p1", "Kits/p2"];
        let export = resolved_for("co Midcup Kits", PesVersion::Pes21, &listed, &kits, None);

        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            folders
                .map(
                    |folder| [("pants", "mip0"), ("skirt", "mip2")].map(|(part, suffix)| (
                        folder.to_owned(),
                        format!("{part}_kitN_{suffix}"),
                        "2".to_owned(),
                        format!("{part}_kit1_{suffix}")
                    ))
                )
                .concat()
        );
    }

    #[test]
    fn a_set_spelled_by_kit_folders_reports_the_reference_at_its_parent() {
        // `kit1/armor_bsm` and `kit2/armor_bsm` are the set `kitN/armor_bsm`.
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[
                ("Players/05 - A/face_high.fmdl", 1),
                ("Players/05 - A/kit1/armor_bsm.dds", 1),
                ("Players/05 - A/kit2/armor_bsm.dds", 1),
            ],
            &["Kits/p1", "Kits/p2", "Kits/p3"],
            None,
        );

        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            [(
                "Players/05 - A".to_owned(),
                "kitN/armor_bsm".to_owned(),
                "3".to_owned(),
                "kit1/armor_bsm".to_owned()
            )]
        );
    }

    #[test]
    fn a_set_s_members_report_wherever_they_sit_among_the_textures() {
        // `kit2/a` does not sit next to `kit1/a`: the set is one.
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[
                ("Players/05 - A/face_high.fmdl", 1),
                ("Players/05 - A/kit1/a.dds", 1),
                ("Players/05 - A/kit1/b.dds", 1),
                ("Players/05 - A/kit2/a.dds", 1),
            ],
            &["Kits/p1", "Kits/p2", "Kits/p3"],
            None,
        );

        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            [
                (
                    "Players/05 - A".to_owned(),
                    "kitN/a".to_owned(),
                    "3".to_owned(),
                    "kit1/a".to_owned()
                ),
                (
                    "Players/05 - A".to_owned(),
                    "kitN/b".to_owned(),
                    "2".to_owned(),
                    "kit1/b".to_owned()
                ),
                (
                    "Players/05 - A".to_owned(),
                    "kitN/b".to_owned(),
                    "3".to_owned(),
                    "kit1/b".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_combined_folder_s_variant_of_a_path_the_player_s_link_holds_is_no_member() {
        // `pants_kit1` is the player's own texture link (`pants_kit1.dds.common`), so the
        // combined face folder's `pants_kit1.dds` claims nothing: alone it would be a set
        // missing kit 2.
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[
                ("Players/05 - A/Round.face", 0),
                ("Players/05 - A/pants_kit1.dds.common", 0),
                ("Faces/Round/face_high.fmdl", 1),
                ("Faces/Round/pants_kit1.dds", 1),
                ("Common/pants_kit1.dds", 1),
                ("Common/pants_kit2.dds", 1),
            ],
            &["Kits/p1", "Kits/p2"],
            None,
        );

        assert!(variant_messages(&export, PesVersion::Pes21).is_empty());
    }

    #[test]
    fn a_combined_folder_s_variants_join_the_player_s_own() {
        let with = |own: &[(&str, u64)]| {
            let mut files = vec![
                ("Players/05 - A/Round.face", 0),
                ("Faces/Round/face_high.fmdl", 1),
                ("Faces/Round/pants_kit1.dds", 1),
            ];
            files.extend_from_slice(own);
            let kits = ["Kits/p1", "Kits/p2"];
            let export = resolved_for("co Midcup Kits", PesVersion::Pes21, &files, &kits, None);
            variant_messages(&export, PesVersion::Pes21)
        };

        assert_eq!(
            with(&[]),
            [(
                "Players/05 - A".to_owned(),
                "pants_kitN".to_owned(),
                "2".to_owned(),
                "pants_kit1".to_owned()
            )]
        );
        assert_eq!(with(&[("Players/05 - A/pants_kit2.dds", 1)]), []);
    }

    #[test]
    fn a_shared_folder_taking_an_id_reports_its_own_sets() {
        let export = resolved_for(
            "co Midcup Kits",
            PesVersion::Pes21,
            &[
                ("Players/05 - A/face_high.fmdl", 1),
                ("Players/05 - A/Crocs.boots", 0),
                ("Players/05 - A/Mitts.gloves", 0),
                ("Players/06 - B/face_high.fmdl", 1),
                ("Players/06 - B/Crocs.boots", 0),
                ("Players/06 - B/Mitts.gloves", 0),
                ("Boots/Crocs/boots.fmdl", 1),
                ("Boots/Crocs/sole_kit1.dds", 1),
                ("Gloves/Mitts/glove_l.fmdl", 1),
                ("Gloves/Mitts/palm_kit2.dds", 1),
            ],
            &["Kits/p1", "Kits/p2"],
            None,
        );

        let missing = |folder: &str, reference: &str, kit: &str, copied: &str| {
            (
                folder.to_owned(),
                reference.to_owned(),
                kit.to_owned(),
                copied.to_owned(),
            )
        };
        assert_eq!(
            variant_messages(&export, PesVersion::Pes21),
            [
                missing("Boots/Crocs", "sole_kitN", "2", "sole_kit1"),
                missing("Gloves/Mitts", "palm_kitN", "1", "palm_kit2"),
            ]
        );
    }

    #[test]
    fn a_folder_that_plans_no_package_reports_nothing() {
        // An `ingame_face` player holding textures alone plans no package: no textures task,
        // no `kit_variant_missing`.
        let mut export = TestExport::new("co Midcup Face", PesVersion::Pes21);
        for (path, size) in [
            ("Players/05 - A/ingame_face.toml", 0),
            ("Players/05 - A/pants_kit1.dds", 1),
        ] {
            export = export.sized(path, size);
        }
        for path in ["Kits/p1", "Kits/p2", "Kits/p3"] {
            export = export.folder(path);
        }
        let (resolved, _) = resolved_export(&export, true);

        assert!(variant_messages(&resolved, PesVersion::Pes21).is_empty());
    }

    #[test]
    fn a_refs_export_reports_nothing() {
        // A refs export defines no kit number: its `kitN` textures report nothing.
        let export = resolved_for(
            "refs Cup",
            PesVersion::Pes21,
            &[
                ("Players/Ref A/pants_kit1.dds", 1),
                ("Common/pants_kit1.dds", 1),
            ],
            &[],
            Some(b"01 Ref A\n"),
        );

        assert!(variant_messages(&export, PesVersion::Pes21).is_empty());
    }

    #[test]
    fn a_common_subfolder_texture_no_link_reaches_is_no_member_on_fox() {
        // On PES 18-21 `Common/kit1/` and `kit2/` are read by no link, so their set is no
        // member of any directory's textures.
        let mut export = TestExport::new("co Midcup Kits", PesVersion::Pes21);
        for (path, size) in [
            ("Common/kit1/armor_bsm.dds", 1),
            ("Common/kit2/armor_bsm.dds", 1),
        ] {
            export = export.sized(path, size);
        }
        for path in ["Kits/p1", "Kits/p2", "Kits/p3"] {
            export = export.folder(path);
        }
        let (resolved, _) = resolved_export(&export, true);

        assert!(variant_messages(&resolved, PesVersion::Pes21).is_empty());
    }
}

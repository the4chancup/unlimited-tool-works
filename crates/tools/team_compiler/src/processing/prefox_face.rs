//! A player's pre-Fox face (`spec/team_compiler/pipeline.md` "3. Per-model-folder parallel steps",
//! steps 1, 4, 6 and 7): his folder's `.model` files, and those of the shared face folder he
//! links, his `.fmdl` files converted to `.model` files with their material sets,
//! packed under their `oral_<stem>_win32.model` names, the `.mtl` files with their
//! texture paths pointed at his common folder (a texture link's at the team's Common output),
//! each file at its path below its folder (`jessie/body/oral_x_win32.model`),
//! and the generated `face.xml` typing every model, his `.common` links to a Common model
//! included, his face diff as its `<dif>`. The hair the game loads by name
//! (`hair_high_win32.model`, `hair_d_win32.model`, with `hair.mtl`) is packed under those
//! names and gets no `face.xml` entry, the xml generated or the member's own. A per-kit
//! model set is packed whole and listed once, its kit token spelled `kitN`
//! (`spec/team_compiler/pipeline.md` "4. Per-export non-model steps",
//! Kit-dependent assets). A face with no `face_neck` model, the blank face of a folder with no
//! model included, gets the bundled dummy as one. A face with the member's own `face.xml`, his
//! folder's or his linked shared face's, gets that xml written back instead, with only the
//! files it names packed, the hair the game loads by name beside them, and beside a
//! shared face's xml the generated entries of his own models it does not name appended
//! (`user_xml_face`).
//! `materialize` packs the files into the face CPK.

use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use aesthetics_export::{
    FileDescriptor, FileKind, KitToken, ModelFormat, ModelSuffix, common_link_target,
    kit_path_token, kit_token, kit_token_starts, model_suffix, variant_stem,
};
use pes_model::format::mtl::{Address, Filter, MaterialEntry, MaterialSet, Sampler};
use pes_model::ops::paths::rewrite_texture_paths;
use pes_version::{Engine, PesVersion};
use vtree::ScopePath;

use super::conversion::{
    ConvertedMaterials, PreFoxConversion, fmdl_for_pre_fox, fox_bundle, model_for_pre_fox,
    pre_fox_bundle,
};
use super::materialize::PackageFiles;
use super::prefox_split::{SplitModel, split_face_model};
use super::{CompileContext, Finding, TaskFailure, TaskFiles, take};
use crate::deep::{named_on_folder, relative};
use crate::face_diff;
use crate::face_xml::{
    UndefinedLook, WrittenChild, XmlEntry, face_xml, packed_model_name, ratio, user_face_xml,
    version_type, xml_path,
};
use crate::kit_variants::{fallback, member_kit, packed_fallback_stem, representative};
use crate::messages::Code;
use crate::mtl_search::mtl_for;
use crate::paths::{self, TextureDirectory};
use crate::plan::roles::{
    ModelPackage, PlayerFile, below_common, common_texture_below, file_stem, is_common_file,
    path_stem, role_position, selected_common_model,
};
use crate::plan::{ENVIRONMENT_MAP_STEM, ModelFolder};
use crate::texture_lookup::{self, TextureFolders, TexturePlace};
use crate::user_face_xml::{
    Child, FaceFiles, HAIR_MATERIAL, HAIR_MODELS, ModelElement, Reference, TEAM_FOLDER,
    UNIFORM_COMMON, UserFaceXml, hair_file, loaded_by_name, parse, reference, resolve, variant_of,
};

/// The `face.xml` type the game loads a player's face model as. A face whose models include
/// none of it gets the dummy as its `face_neck`.
const FACE_NECK: &str = "face_neck";

/// The referee template's body: each model's name below the template tree's
/// `common/999/refkit/`, without `_win32.model`, and the `face.xml` type it is listed under, in
/// the order a cup referee's own xml listed them in game.
const REFKIT_BODY: [(&str, &str); 10] = [
    ("oral_arm", "parts"),
    ("oral_thigh", "parts"),
    ("oral_refshirt", "parts"),
    ("oral_pants", "parts"),
    ("oral_pants_sub", "parts"),
    ("oral_sleeve", "parts"),
    ("oral_socks", "parts"),
    ("oral_hand_l", "gloveL"),
    ("oral_hand_r", "gloveR"),
    ("oral_boots", "boots"),
];

/// The `face.xml` types a model dressing a hand is listed under: a glove's and a hand's, both
/// the gloves' on Fox (`suffix_role`).
const HAND_TYPES: [&str; 4] = ["gloveL", "gloveR", "handL", "handR"];

/// One `.model` of the face, or an `.fmdl` converted to one, with the source folder it was
/// found in: its `.mtl` is searched for there (`mtl_for`), a shared face's never in the
/// player's folder.
struct FaceModel<'a> {
    /// The model file, or the `.common` link to a model of the team's Common output.
    file: &'a FileDescriptor,
    /// The model's stem: the linked model's for a link (`legs` for `legs.model.common`).
    stem: String,
    /// Its `face.xml` type.
    xml_type: String,
    /// The name it is packed under, in the face or, for a link, in the team's Common output:
    /// `packed_model_name`'s, or the game's for the hair it loads by name (`loaded_by_name`).
    packed: String,
    /// The directory it sits in below its source folder, `/`-terminated (`jessie/body/`),
    /// empty for a file directly in it: the face packs it, its hands and a converted model's
    /// material set in that directory, and lists them there. For a link, the linked model's
    /// directory below `Common/` (`jessie/` for `jessie/legs.model.common`, empty for a root
    /// link), where the team's Common output holds it and the face lists it.
    directory: String,
    /// Whether it is a link: the game loads the model from the team's Common output, and the
    /// face packs nothing of it.
    in_common: bool,
    /// Where its packed bytes and its `.mtl` come from.
    source: FaceSource<'a>,
    /// Its source folder's export path.
    source_path: &'a ScopePath,
}

/// Where a face model's packed bytes and its `.mtl` come from. One value carries both, so a
/// `.model` converted from an FMDL is never packed with a member's `.mtl`, nor a member's with a
/// conversion's material set.
enum FaceSource<'a> {
    /// The member's own model, packed from its file, or moved onto the version's skeleton
    /// when the conversion pre-check flags it (`model_for_pre_fox`); named with the `.mtl`
    /// its search finds from its source folder (`mtl_for`), packed as the member wrote it
    /// whichever way the model is.
    Member { material: &'a FileDescriptor },
    /// An FMDL converted for the target (`fmdl_for_pre_fox`): the `.model` written, packed in
    /// its place, and its material set, packed as `<stem>.mtl` (`converted_material_name`).
    Converted(PreFoxConversion),
    /// A Common FMDL a `.common` link names, converted once by the export's Common models task
    /// (`prefox_common`): the face packs nothing of it and names its material set, `<stem>.mtl`
    /// in the team's Common output. The player's own `.mtl` files do not layer over it, as they
    /// do over a Common `.model`'s: the FMDL carries its materials, and the set is the
    /// conversion's.
    CommonConversion,
    /// A hand-split `.model` (`ModelFolder::hand_split`): split and converted at packing
    /// (`split_face_model`), as a member's model is converted there, its parts named with the
    /// export's `.mtl`.
    SplitMember { material: &'a FileDescriptor },
    /// A hand-split FMDL, split and converted as it is read, where an unsplit FMDL's
    /// conversion findings keep their place before the packing loop's: the parts' union
    /// material set packed as `<stem>.mtl` (`converted_material_name`), as a converted
    /// model's is.
    SplitFox(SplitModel),
}

/// The name a converted model's material set is packed under: `<stem>.mtl`, the stem as the
/// FMDL spells it.
pub(super) fn converted_material_name(stem: &str) -> String {
    format!("{stem}.mtl")
}

/// The directory the file at `path` sits in below its source folder at `source_path`,
/// `/`-terminated as spelled (`jessie/body/`), empty for a file directly in it: where the face
/// packs the file, as the player folder holds it.
pub(super) fn directory_below(path: &ScopePath, source_path: &ScopePath) -> String {
    texture_lookup::split(&relative(path, source_path))
        .0
        .to_owned()
}

/// A face model's place in a per-kit set the face holds (`kit_places`).
enum KitPlace {
    /// Not a variant, or a variant with no other of its set: an ordinary model.
    Alone,
    /// The set's listed member — its lowest variant, or the `kitF` fallback of a set of
    /// `kitF` alone — whose entries stand for the set, their kit token spelled `kitN`. Its
    /// own token, which its `.mtl` is respelled by (`listed_material`).
    Listed { token: KitToken },
    /// Another variant of the set, of kit number `kit`, whose lowest variant is the face's
    /// model at index `listed`: packed under its own name, listed by nothing.
    Unlisted { kit: u8, listed: usize },
    /// The set's `kitF` fallback in a set that has variants: packed for the completion's
    /// copies (`set_completions`), its own name stripped at `face()`'s end; listed by
    /// nothing, and not a variant, so `kit_variant_mtl_differs` does not apply to it.
    Fallback { listed: usize },
}

impl KitPlace {
    /// The name an entry gives a set member's `packed` name: a listed member's `stem`
    /// spelled `kitN` (`pants_kit1` is named `oral_pants_kitN_win32.model`), for the game
    /// to respell for the kit picked; any other model's `packed` as it is.
    fn entry_name(&self, stem: &str, packed: &str) -> String {
        match self {
            KitPlace::Listed { .. } => packed_reference_name(stem),
            KitPlace::Alone | KitPlace::Unlisted { .. } | KitPlace::Fallback { .. } => {
                packed.to_owned()
            }
        }
    }
}

/// `packed_model_name(stem)` with the stem's kit token spelled `kitN`, the reference a
/// set's listed entry gives (`pants_kit1`, `pants_kitF` and `pants_kitN` itself all give
/// `oral_pants_kitN_win32.model`); `packed_model_name(stem)` as it is when `stem` holds
/// no token.
fn packed_reference_name(stem: &str) -> String {
    let packed = packed_model_name(stem);
    let Some(token) = kit_token_starts(stem).first().copied() else {
        return packed;
    };
    // `packed_model_name` lower-cases the token's `N` too, losing it.
    let at = token + "kit".len();
    let offset = packed
        .find(&stem.to_ascii_lowercase())
        .expect("`packed_model_name` writes the lower-cased stem");
    let mut packed = packed;
    packed.replace_range(offset + at..offset + at + 1, "N");
    packed
}

/// A per-kit set's members as `kit_places` collects them, by the folded directory and
/// reference of their packed names.
#[derive(Default)]
struct KitSet {
    /// The `kitF` fallback's index in `models`, when the set has one.
    fallback: Option<usize>,
    /// The variants, (kit number, index), in `models`' order.
    variants: Vec<(u8, usize)>,
}

/// The place of each of `models`, the face's models in their order, in the per-kit sets the
/// face holds: the models packed in the face (not a link's) in one directory whose stems
/// differ only in their kit token's last character form a set — its `kitF` member its
/// fallback — its lowest variant listed (of two
/// of one number, the first in `models`), its other variants unlisted and its fallback
/// packed for the copies alone and stripped at `face()`'s end; a set of `kitF` alone is
/// listed by the fallback, and a lone
/// variant is an ordinary model. Read from the source stems, so a stem whose token is not
/// spelled exactly (`pants_KIT1`, `pants_kitf`) is no member; a set split between a linked
/// shared face and the player's own root files is the one set the face holds once the
/// shared files are copied in under his; a set never spans two directories, since the game
/// respells the listed member's entry, directory included, for the kit picked.
fn kit_places(models: &[FaceModel]) -> Vec<KitPlace> {
    let mut sets: BTreeMap<String, KitSet> = BTreeMap::new();
    for (index, model) in models.iter().enumerate() {
        if model.in_common {
            continue;
        }
        let Some((token, reference)) = kit_token(&model.stem) else {
            continue;
        };
        // The set's packed reference (`oral_pants_kitN_win32` folded), which a `kitF`
        // member shares with its variants.
        let key = vtree::fold_name(&format!(
            "{}{}",
            model.directory,
            file_stem(&packed_model_name(&reference))
        ));
        let members = sets.entry(key).or_default();
        match token {
            KitToken::Variant(kit) => members.variants.push((kit, index)),
            // Of two `kitF` files, the first in `models`, as of two of one number.
            KitToken::Fallback => {
                if members.fallback.is_none() {
                    members.fallback = Some(index);
                }
            }
            KitToken::Reference => {}
        }
    }
    let mut places: Vec<KitPlace> = models.iter().map(|_| KitPlace::Alone).collect();
    for set in sets.into_values() {
        // Each member as (its kit number — `None` for the `kitF` fallback —, index in
        // `models`), in `models`' order, so of two of one number the first is listed.
        let members: Vec<(Option<u8>, usize)> = set
            .variants
            .iter()
            .map(|(kit, index)| (Some(*kit), *index))
            .chain(set.fallback.map(|index| (None, index)))
            .collect();
        let Some(listed) = representative(&members, |member| member.0) else {
            continue;
        };
        // A lone variant is an ordinary model; `kitF` alone is the set, listed by the
        // fallback, its token spelled `kitN`.
        if members.len() == 1 && members[listed].0.is_some() {
            continue;
        }
        let listed_index = members[listed].1;
        let token = members[listed]
            .0
            .map_or(KitToken::Fallback, KitToken::Variant);
        places[listed_index] = KitPlace::Listed { token };
        for (index, (kit, member)) in members.iter().enumerate() {
            if index == listed {
                continue;
            }
            places[*member] = match kit {
                Some(kit) => KitPlace::Unlisted {
                    kit: *kit,
                    listed: listed_index,
                },
                None => KitPlace::Fallback {
                    listed: listed_index,
                },
            };
        }
    }
    places
}

/// A per-kit set a generated `face.xml` lists, short of some of the export's kit numbers: the
/// files to pack again for each number it lacks, and what its `kit_variant_missing` names.
struct SetCompletion {
    /// The set's reference, as its listed member's stem spells it, after the set's directory
    /// below its source folder (`pants_kitN`, `jessie/pants_kitN`).
    reference: String,
    /// The fallback's stem, whose files are copied, after the same directory
    /// (`pants_kit1`, `jessie/pants_kit1`); `None` for a `kitF` fallback, which
    /// `kit_variant_missing` does not name.
    copied: Option<String>,
    /// The export's kit numbers the set has no variant of, ascending.
    missing: Vec<u8>,
    /// The files a missing number is packed from, each as (the file's name in the face, the
    /// name the set's entry names it by, which the copy respells): the fallback's model,
    /// its hands' when it is hand-split, and its `.mtl` when the entry's `material` carries
    /// the token and the `.mtl` is the face's (a Common one is the Common output's, and a
    /// shared `pants.mtl` serves every number as it is).
    copies: Vec<(String, String)>,
}

/// The completion of each per-kit set `models` holds (`places`, from `kit_places`) against
/// `kit_numbers`, the export's kit numbers, each model's entries naming the `material` of
/// `written` (directory, name); a set lacking none of them needs none. `hand_split` holds the
/// export paths of the models split at the wrists, whose hands are packed beside them. The
/// set's fallback — its `kitF` member, else its listed variant — gives the files a missing
/// number is packed from.
fn set_completions(
    models: &[FaceModel],
    places: &[KitPlace],
    written: &[(String, String)],
    hand_split: &BTreeSet<ScopePath>,
    kit_numbers: &[u8],
) -> Vec<SetCompletion> {
    let mut completions = Vec::new();
    for (index, ((model, place), (_, material))) in
        models.iter().zip(places).zip(written).enumerate()
    {
        let KitPlace::Listed { token } = place else {
            continue;
        };
        // `kit_places` reads the packed name; a stem whose token is not spelled `kit1` to
        // `kit9` or `kitF` exactly (`pants_KIT1`, `pants_kitf`) is no member, so it has no
        // reference to complete.
        let Some((_, reference)) = kit_token(&model.stem) else {
            continue;
        };
        let others = places.iter().filter_map(|other| match other {
            KitPlace::Unlisted { kit, listed } if *listed == index => Some(*kit),
            KitPlace::Unlisted { .. }
            | KitPlace::Alone
            | KitPlace::Listed { .. }
            | KitPlace::Fallback { .. } => None,
        });
        // A `kitF` fallback holds no number of its own.
        let held: Vec<u8> = member_kit(*token).into_iter().chain(others).collect();
        let missing: Vec<u8> = kit_numbers
            .iter()
            .copied()
            .filter(|number| !held.contains(number))
            .collect();
        if missing.is_empty() {
            continue;
        }
        // The set's fallback is its `kitF` member when it has one, else its listed
        // variant; a `kitF` alone is its own. An unlisted one never is, the listed member
        // being the lowest variant.
        let members: Vec<(Option<u8>, usize)> = places
            .iter()
            .enumerate()
            .filter_map(|(i, place)| match place {
                KitPlace::Listed { token } if i == index => Some((member_kit(*token), i)),
                KitPlace::Fallback { listed } if *listed == index => Some((None, i)),
                _ => None,
            })
            .collect();
        let fallback_member = fallback(&members, |member| member.0).expect("a set has a member");
        let fallback_model = &models[members[fallback_member].1];
        let mut copies = vec![(
            format!("{}{}", fallback_model.directory, fallback_model.packed),
            format!("{}{}", model.directory, packed_reference_name(&model.stem)),
        )];
        if hand_split.contains(&fallback_model.file.path) {
            copies.extend(["glove_l", "glove_r"].map(|hand| {
                let source = packed_model_name(&format!("{}_{hand}", fallback_model.stem));
                let hand_spelled = packed_reference_name(&format!("{}_{hand}", model.stem));
                (
                    format!("{}{source}", fallback_model.directory),
                    format!("{}{}", model.directory, hand_spelled),
                )
            }));
        }
        // The set's `.mtl` is copied when the entry's `material` carries the token: the
        // copy is the fallback's `.mtl`, under the entry's own name respelled for the
        // number in the `.mtl`'s directory (`./` below the face's, a Common one being the
        // output's, which needs no copy).
        if matches!(
            kit_token(file_stem(material)),
            Some((KitToken::Reference, _))
        ) && let Some(source) = packed_material(fallback_model)
            && let Some(below) = written[index].0.strip_prefix("./")
        {
            copies.push((source, format!("{below}{material}")));
        }
        completions.push(SetCompletion {
            reference: format!("{}{reference}", model.directory),
            // `kit_variant_missing` names the lowest variant, never a `kitF` fallback.
            copied: members[fallback_member]
                .0
                .is_some()
                .then(|| format!("{}{}", fallback_model.directory, fallback_model.stem)),
            missing,
            copies,
        });
    }
    completions
}

/// The name the `.mtl` of the face model `model` packs into the face under, when the face
/// packs it: a member's `.mtl` at its path below its source folder (`jessie/pants_kitF.mtl`),
/// a converted model's material set as `<stem>.mtl` beside it (`converted_material_name`);
/// `None` for a Common `.mtl`, which is the team's Common output's.
fn packed_material(model: &FaceModel) -> Option<String> {
    match &model.source {
        FaceSource::Member { material } | FaceSource::SplitMember { material } => {
            (!is_common_file(&material.path)).then(|| {
                format!(
                    "{}{}",
                    directory_below(&material.path, model.source_path),
                    material.path.name()
                )
            })
        }
        FaceSource::Converted(_) | FaceSource::SplitFox(_) => Some(format!(
            "{}{}",
            model.directory,
            converted_material_name(&model.stem)
        )),
        FaceSource::CommonConversion => None,
    }
}

/// The file path `path`, whose file name holds a kit token, with that token spelled for `kit`
/// (`oral_pants_kit1_win32.model` and 3 give `oral_pants_kit3_win32.model`,
/// `jessie/oral_pants_kit1_win32.model` gives `jessie/oral_pants_kit3_win32.model`); the
/// directory is kept as it is.
fn variant_name(path: &str, kit: u8) -> String {
    let (directory, name) = texture_lookup::split(path);
    let stem = file_stem(name);
    let variant = variant_stem(stem, kit).expect("a per-kit set's file names hold a kit token");
    format!("{directory}{variant}{}", &name[stem.len()..])
}

/// Packs the file `source` names in `contents` again under `spelled`'s kit-`kit` spelling
/// in its directory (`variant_name`), its bytes as packed, and returns whether it did.
/// Nothing is packed when
/// a file of that spelling, case-folded, is packed already, the member's own being the one
/// for that number (a `pants_kit3.mtl` of his beside a set with no `pants_kit3` model), or
/// when `contents` holds no `source`: a hand-split model that was all hand packs no body.
fn pack_variant_copy(contents: &mut PackageFiles, source: &str, spelled: &str, kit: u8) -> bool {
    let copy = variant_name(spelled, kit);
    let copy_key = vtree::fold_name(&copy);
    if contents
        .keys()
        .any(|packed| vtree::fold_name(packed) == copy_key)
    {
        return false;
    }
    let key = vtree::fold_name(source);
    let Some(bytes) = contents
        .iter()
        .find(|(packed, _)| vtree::fold_name(packed) == key)
        .map(|(_, bytes)| bytes)
    else {
        return false;
    };
    // Each name of the package owns its bytes: the copy is a second buffer.
    let bytes = bytes.clone();
    contents.insert(copy, bytes);
    true
}

/// The `kit_variant_missing` of a per-kit model set, its reference spelled `reference`
/// (`pants_kitN`), completed for kit `kit` with the files of its lowest variant, `copied`
/// (`pants_kit1`); a `kitF` fallback is copied without the finding.
fn model_variant_missing(reference: &str, kit: u8, copied: &str) -> Finding {
    (
        Code::KitVariantMissing,
        vec![
            ("model", reference.to_owned()),
            ("kit", kit.to_string()),
            ("copied", copied.to_owned()),
        ],
    )
}

/// The files of `folder`'s pre-Fox face, compiled from its files' bytes in `files` for team
/// `team_id`, by their names in the face CPK. The face reads the sources feeding it (the
/// folder's own files and a combined shared face's); of a combined boots or gloves folder,
/// which its own package writes, it reads only the texture stems. The hair the game loads by
/// name (`loaded_by_name`) under that name, with no entry; each other `.model` under its
/// packed name (`packed_model_name`) and an entry of the `face.xml`, in the order of the
/// models' export paths, case-folded, each naming the `.mtl` its search finds from its own
/// source folder, the model moved onto `ctx.version`'s skeleton first when the conversion
/// pre-check flags it (`model_for_pre_fox`, reading that `.mtl`, a Common one too), its `.mtl`
/// packed as written; an `.fmdl` the face converts (`PlayerFile::PreFoxModel`) the same, as
/// the `.model` its conversion writes (`fmdl_for_pre_fox`, the `.skl` of its path stem as the
/// bind pose), named with the conversion's material set, packed as `<stem>.mtl` with its
/// texture paths pointed as a `.mtl`'s below; each `.mtl` under its own name, every texture
/// path naming one of the folder's textures by its stem pointed at the folder's texture home
/// as that texture's DDS, and one naming a stem a
/// texture link of the folder stands for at that texture in the team's Common output; and the
/// `face.xml`, its `<dif>` the folder's face diff (`face_diff.bin`, else `face_diff.xml`
/// decoded, else the bundled one).
///
/// A `.common` link to a model is an entry naming the model in the team's Common output,
/// where the export's Common models task packs it. For a Common FMDL, which that task
/// converts, the entry names the converted `<stem>.mtl` there. A `.mtl` the search finds in
/// `Common/`, directly or through a link, is named there too, and the face packs neither.
///
/// A file of a subfolder of its source folder is packed and listed at its path below that
/// folder (`jessie/body/x.model` as `jessie/body/oral_x_win32.model`, listed
/// `./jessie/body/oral_x_*.model`), its hands and converted material set beside it. Its entry
/// names its `.mtl` where the search found it (`./jessie/body/x.mtl` beside it, `./x.mtl` in
/// the root). A linked shared face's files are copied in under the player's own: a model or
/// `.mtl` packing under a name (case-folded) the player's folder already packs is left out,
/// the player's file replacing it as a copy would.
///
/// A hand-split model (`ModelFolder::hand_split`) is split at the wrists, each part then moved
/// by itself (`split_face_model`): its body is packed and listed in its place, and each hand made
/// follows it as
/// `oral_<stem>_glove_l_win32.model` or `oral_<stem>_glove_r_win32.model`, an entry typed
/// `gloveL` or `gloveR` naming the model's `.mtl` and `ratio`; a split model whose `.mtl` is a
/// Common file is split with that file, every entry naming it in the team's Common output.
/// When no entry is a `face_neck`, the dummy is listed last and packed as `oral_dummy_win32.model` and
/// `dummy.mtl`, noted in `findings` as `xml_face_neck_added` when the face has a model. An
/// entry's type is written for `ctx.version` (`version_type`): each entry whose type that
/// rewrites (`uniform` to `uniform_sub` on PES 2015) is noted in `findings` as
/// `xml_uniform_pes15`, naming its model (`named_on_folder`). A per-kit set the face holds
/// (`kit_places`, across its sources once the shared files are copied in) is packed whole,
/// each variant under its own name, and listed once: its lowest variant's entries (its own,
/// and its hands' when it is split) name it with the kit token spelled `kitN`, their
/// `material` too when the `.mtl` carries the member's own token (`pants_kit1.mtl` is named
/// `pants_kitN.mtl`, a shared `pants.mtl` as it is); the game respells the whole entry for the
/// kit picked. A `kitF` member is the set's fallback: its files serve the set's completion
/// copies alone, the face holding none under a `kitF` name (packed with the rest and
/// stripped once at `face`'s end), and it is neither a
/// listed nor an unlisted variant — `kit_variant_mtl_differs` does not apply to it — and
/// lists the set only when the set is `kitF` alone. Each other variant has no
/// entry, and one whose own `material`, as an entry
/// would write it (directory included), is not the listed one's respelled for its kit number
/// is noted in `findings` as `kit_variant_mtl_differs`. A set is completed against
/// `kit_numbers`, the export's kit numbers (`set_completions`): for each one it has no variant
/// of, the files the listed entry names, respelled for the number, are packed from the
/// fallback's, and `kit_variant_missing` is noted in `findings` when
/// the fallback is the lowest variant, since
/// the game skips an entry whose respelled model is missing. Two files of one source packing
/// under one name fail the task: neither can be dropped silently.
///
/// A face with a `face.xml` (`ModelFolder::face_xml`), the member's own or the one of the
/// shared face he links, has no generated xml: the textures are read as above, and the xml is
/// written back by `user_xml_face`, which packs only the hair the game loads by name and the
/// models and `.mtl` files its references name, under the names they give, a `kitN`
/// reference's set completed against `kit_numbers` too
/// (`spec/team_compiler/messages.md` "User-supplied face.xml"). No
/// model of the source holding the xml is typed by its name, split or listed by kit there; the
/// hand split is not planned for such a face. Beside a shared face's xml, each of the player's
/// own models the xml does not name (`names_model`) takes the route above, its generated entry
/// written after the xml's children, and his `.mtl` files are packed as above. The face's diff
/// is the player's own face diff beside a shared face's xml, else the xml's last `<dif>`, else
/// the face diff of the folder holding the xml, else the bundled one.
///
/// A referee folder holding `fpc_off` (`ModelFolder::refkit_body`) lists the referee
/// template's body after every model of his, generated or his xml's, and before the dummy
/// (`refkit_body`): the face packs none of it, the refs CPK carrying the template's files.
pub(super) fn face(
    folder: &ModelFolder,
    kit_numbers: &[u8],
    team_id: u16,
    ctx: &CompileContext,
    files: &mut TaskFiles,
    findings: &mut Vec<Finding>,
) -> Result<PackageFiles, TaskFailure> {
    let mut contents = face_contents(folder, kit_numbers, team_id, ctx, files, findings)?;
    // A set's `kitF` files are packed for its completion's copies alone: nothing the face
    // holds keeps a `kitF` name — `kitf`, as `packed_model_name` writes it.
    contents.retain(|name, _| !packed_fallback_stem(file_stem(texture_lookup::split(name).1)));
    Ok(contents)
}

/// The files of `folder`'s pre-Fox face as `face`'s doc writes them, before the `kitF`
/// strip (`face`).
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn face_contents(
    folder: &ModelFolder,
    kit_numbers: &[u8],
    team_id: u16,
    ctx: &CompileContext,
    files: &mut TaskFiles,
    findings: &mut Vec<Finding>,
) -> Result<PackageFiles, TaskFailure> {
    let xml = folder.face_xml();
    let mut models = Vec::new();
    let mut materials = Vec::new();
    // The face diff of a source other than the xml's, his own beside a shared face's xml,
    // which wins over the xml's `<dif>` as any of his files wins over the shared folder's; and
    // the one of the source holding the xml, which the `<dif>` replaces. `roles()` gives the
    // face one face diff, so at most one of them is set.
    let mut dif = None;
    let mut xml_source_dif = None;
    // The folder's textures by the folder of its tree holding each, and its combined folders',
    // each with the path its converted DDS has below the texture home (`folder_textures`), and
    // its texture links the same way (`texture_lookup`): a link counts as the `Common/`
    // texture it stands for being present in the folder holding it.
    let mut textures = TextureFolders::default();
    // The Common models, by linked name folded, the face's model links have listed so far.
    let mut linked_models: BTreeSet<String> = BTreeSet::new();
    // The packed names, folded, of the sources before the one being read: the player's own
    // files come first, so a shared face's file of one of these names is left out.
    let mut earlier: BTreeSet<String> = BTreeSet::new();
    // `roles()` yields the folder's own files, then each combined folder's in `combined`'s
    // order, so each source's roles pair with its own file list here.
    let source_files = iter::once(&folder.files).chain(
        folder
            .combined
            .iter()
            .map(|combined| &combined.folder.files),
    );
    for ((package, source_path, source_roles), source_files) in
        folder.roles().into_iter().zip(source_files)
    {
        // A source feeding another package, a referee's plain boots or gloves link, is that
        // package's task's to write as his slot's `k99NN`/`g99NN` folder: packed here too as
        // `parts` entries, it would dress him twice. Its textures still go to his texture
        // home (the textures task reads every source), so the face's `.mtl` files point a
        // path of one of their stems there.
        let source_roles: Vec<(&FileDescriptor, PlayerFile)> = match package {
            ModelPackage::Face => source_roles,
            ModelPackage::Boots | ModelPackage::Gloves => source_roles
                .into_iter()
                .filter(|(_, role)| matches!(role, PlayerFile::Texture { .. }))
                .collect(),
        };
        // Each model's `.mtl` is resolved here, before any entry: a set's other variants are
        // checked against its listed one's, wherever it sorts.
        // A combined shared folder's search sees no `Common/` file, as the deep pass's does
        // (`deep::pairings`): its `.common` links have no role, and the Common `.mtl` one names
        // is not among the task's files.
        let common: &[FileDescriptor] = if source_path == &folder.path {
            &folder.common_files
        } else {
            &[]
        };
        let material_of = |file: &FileDescriptor| {
            mtl_for(&file.path, source_path, source_files, common).expect(
                "the deep pass drops a folder holding a `.model`, or a link to one, no `.mtl` is \
                 found for (`model_mtl_not_found`)",
            )
        };
        // The skeletons of this source's FMDLs, each its FMDL's bind pose, paired by path stem.
        let skeletons: Vec<&FileDescriptor> = source_roles
            .iter()
            .filter(|(_, role)| matches!(role, PlayerFile::ConversionSkeleton))
            .map(|(file, _)| *file)
            .collect();
        // The source holding the face's xml: its models and `.mtl` files are the xml's to name.
        let xml_source = xml.is_some_and(|(source, _)| source == source_path);
        let source_dif = if xml_source {
            &mut xml_source_dif
        } else {
            &mut dif
        };
        let mut packed_here = Vec::new();
        for (file, role) in source_roles {
            match role {
                // The xml lists its folder's models (`user_xml_face`), and the deep pass, which
                // compared only the `.mtl` each entry names, does not promise a search finds
                // one for every model (an entry may name none). It packs only the `.mtl`
                // files its entries name.
                PlayerFile::PreFoxModel { .. }
                | PlayerFile::PreFoxCommonModel { .. }
                | PlayerFile::Material
                    if xml_source => {}
                PlayerFile::PreFoxModel { xml_type } => {
                    let stem = file_stem(file.path.name());
                    let packed = if loaded_by_name(&relative(&file.path, source_path)) {
                        file.path.name().to_ascii_lowercase()
                    } else {
                        packed_model_name(stem)
                    };
                    let directory = directory_below(&file.path, source_path);
                    let key = vtree::fold_name(&format!("{directory}{packed}"));
                    if earlier.contains(&key) {
                        continue;
                    }
                    packed_here.push(key);
                    let name = named_on_folder(&file.path, &folder.path);
                    let source = if file.kind == FileKind::Model(ModelFormat::Fmdl) {
                        packed_here.push(vtree::fold_name(&format!(
                            "{directory}{}",
                            converted_material_name(stem)
                        )));
                        let path_fold = vtree::fold_name(path_stem(file));
                        let skeleton = skeletons
                            .iter()
                            .find(|skeleton| vtree::fold_name(path_stem(skeleton)) == path_fold)
                            .map(|skeleton| take(files, skeleton));
                        let bytes = take(files, file);
                        if folder.hand_split.contains(&file.path) {
                            // Split before it is conformed, so the body keeps the body
                            // skeleton: its findings keep a converted FMDL's place.
                            FaceSource::SplitFox(split_face_model(
                                &name,
                                || fox_bundle(&bytes, skeleton.as_deref()),
                                bytes.len(),
                                ctx,
                                findings,
                            )?)
                        } else {
                            let conversion = fmdl_for_pre_fox(
                                &name,
                                &bytes,
                                skeleton.as_deref(),
                                ctx,
                                findings,
                                ConvertedMaterials::Converted,
                            )?;
                            FaceSource::Converted(conversion)
                        }
                    } else if folder.hand_split.contains(&file.path) {
                        FaceSource::SplitMember {
                            material: material_of(file),
                        }
                    } else {
                        FaceSource::Member {
                            material: material_of(file),
                        }
                    };
                    models.push(FaceModel {
                        file,
                        stem: stem.to_owned(),
                        xml_type,
                        packed,
                        directory,
                        in_common: false,
                        source,
                        source_path,
                    });
                }
                // Packing nothing into the face, a link takes no name from a shared face's
                // file.
                PlayerFile::PreFoxCommonModel { xml_type } => {
                    let linked_name = common_link_target(&file.path, source_path).expect(
                        "a PreFoxCommonModel role implies a `.common` link below its folder",
                    );
                    // Two spellings of one link (`legs.model.common` and the tolerated
                    // `legs.model.common.txt`) are one model, listed once: the first in the
                    // folder's file order.
                    if !linked_models.insert(vtree::fold_name(&linked_name)) {
                        continue;
                    }
                    let (directory, linked_file) = texture_lookup::split(&linked_name);
                    let stem = file_stem(linked_file);
                    let linked_model =
                        selected_common_model(&folder.common_files, &linked_name, Engine::PreFox)
                            .expect(
                                "validation drops a player folder whose link names no Common file",
                            );
                    // A Common `.model`'s `.mtl` is the one its search finds; a Common FMDL's
                    // material set is its conversion's (`material_of`'s `expect` is for a
                    // `.model`'s search).
                    let source = if linked_model.kind == FileKind::Model(ModelFormat::Fmdl) {
                        FaceSource::CommonConversion
                    } else {
                        FaceSource::Member {
                            material: material_of(file),
                        }
                    };
                    models.push(FaceModel {
                        file,
                        stem: stem.to_owned(),
                        xml_type,
                        packed: packed_model_name(stem),
                        directory: directory.to_owned(),
                        in_common: true,
                        source,
                        source_path,
                    });
                }
                PlayerFile::Material => {
                    let below = relative(&file.path, source_path);
                    let key = vtree::fold_name(&below);
                    if earlier.contains(&key) {
                        continue;
                    }
                    packed_here.push(key);
                    materials.push((file, below, source_path));
                }
                // On pre-Fox the face diff is the one packed file (`fcl_hair_sim.fclo` has no
                // role there); here it is the `<dif>`, never a file of the CPK.
                PlayerFile::Packed { .. } => *source_dif = Some(take(files, file)),
                // The deep pass has dropped a folder whose face diff fails to decode, so a
                // failure here is not a member's mistake.
                PlayerFile::FaceDiffXml => {
                    let bytes = face_diff::from_xml(&take(files, file)).map_err(|error| {
                        anyhow::anyhow!("cannot read the face diff {}: {error}", file.path.as_str())
                    })?;
                    *source_dif = Some(bytes);
                }
                PlayerFile::Texture { below, .. } => {
                    textures.insert(source_path == &folder.path, &below);
                }
                PlayerFile::CommonTexture(below) => {
                    let below = common_texture_below(&folder.common_files, &below);
                    textures.insert_link(source_path == &folder.path, &below);
                }
                // The search resolves a material link where it finds it (`mtl_for`).
                PlayerFile::CommonMaterial => {}
                // Read after the sources, the first one (`ModelFolder::face_xml`).
                PlayerFile::FaceXml => {}
                // Read with the FMDL it is the bind pose of, above.
                PlayerFile::ConversionSkeleton => {}
                // Planning drops a player folder holding one, and `drop_gltf_folders` removes a
                // shared folder whose selected model is one before any task is made, so no
                // task meets it.
                PlayerFile::UnsupportedGltf => {}
                // The Fox roles; a face file with no face model, which is not read; and an
                // `ingame_face` player's part, which has no face.
                PlayerFile::Model { .. }
                | PlayerFile::PreFoxPart { .. }
                | PlayerFile::CommonModel { .. }
                | PlayerFile::Skeleton { .. }
                | PlayerFile::SlotlessSkeleton
                | PlayerFile::UnusedFaceFile
                | PlayerFile::LeftOutKitVariant => {}
            }
        }
        earlier.extend(packed_here);
    }
    // The team's Common output, which a `face.xml` and a `.mtl` name a Common file in.
    let common_directory = paths::common_texture_directory(Engine::PreFox, team_id);
    let common_home = paths::common_home(Engine::PreFox, team_id);
    let home = folder.textures.directory(Engine::PreFox, team_id);
    let places = FolderPlaces {
        textures,
        home: &home,
        common_directory: &common_home,
    };
    // An xml that does not parse is an error: the deep pass dropped its folder.
    let xml = match xml {
        Some((_, file)) => Some(
            parse(&take(files, file), Engine::PreFox)
                .map_err(|error| anyhow::anyhow!("cannot read {}: {error}", file.path.as_str()))?,
        ),
        None => None,
    };
    // Beside a shared face's xml, a model of his it names is packed by its entry; the others
    // are appended.
    if let Some(xml) = &xml {
        let named = face_files(folder);
        models.retain(|model| !names_model(xml, model, &named));
    }
    let xml_dif = xml.as_ref().and_then(last_dif).map(<[u8]>::to_vec);
    let dif = dif
        .or(xml_dif)
        .or(xml_source_dif)
        .unwrap_or_else(|| ctx.templates.face_diff().to_vec());
    // By export path, case-folded, then as spelled, so a recompile lists them alike.
    models.sort_by_cached_key(|model| {
        (
            model.file.path.fold_key(),
            model.file.path.as_str().to_owned(),
        )
    });

    let kits = kit_places(&models);
    // The `material` each model's entries write, as its directory and its name: `./` and the
    // `.mtl`'s directory below its source folder where the search found it (`./jessie/body/`
    // beside a subfolder's model, `./` in the root), a converted set's its model's, or, for a
    // `.mtl` the search found in `Common/`, which is the Common output's and never packed
    // here, its directory in the Common output (`jessie/` for `Common/jessie/legs.mtl`); the
    // name respelled for a set's listed variant.
    let written: Vec<(String, String)> = models
        .iter()
        .zip(&kits)
        .map(|(model, kit)| {
            let (directory, name) = match &model.source {
                FaceSource::Member { material } | FaceSource::SplitMember { material }
                    if is_common_file(&material.path) =>
                {
                    let (directory, name) = texture_lookup::split(below_common(&material.path));
                    (format!("{common_directory}{directory}"), name.to_owned())
                }
                FaceSource::Member { material } | FaceSource::SplitMember { material } => (
                    format!("./{}", directory_below(&material.path, model.source_path)),
                    material.path.name().to_owned(),
                ),
                FaceSource::Converted(_) | FaceSource::SplitFox(_) => (
                    format!("./{}", model.directory),
                    converted_material_name(&model.stem),
                ),
                FaceSource::CommonConversion => (
                    format!("{common_directory}{}", model.directory),
                    converted_material_name(&model.stem),
                ),
            };
            let name = match kit {
                KitPlace::Listed { token } => listed_material(&name, *token),
                KitPlace::Alone | KitPlace::Unlisted { .. } | KitPlace::Fallback { .. } => name,
            };
            (directory, name)
        })
        .collect();
    // Read before the loop below moves the models.
    let completions = set_completions(&models, &kits, &written, &folder.hand_split, kit_numbers);
    let mut contents = PackageFiles::new();
    let mut entries = Vec::new();
    for ((model, place), (material_directory, material_name)) in
        models.into_iter().zip(&kits).zip(&written)
    {
        let material = format!("{material_directory}{material_name}");
        let model_name = named_on_folder(&model.file.path, &folder.path);
        // The game looks for a set's other variant's `.mtl` where the set's entry, respelled
        // for its kit number, names it.
        if let KitPlace::Unlisted { kit, listed } = place {
            let (listed_directory, listed_name) = &written[*listed];
            let expected = format!(
                "{listed_directory}{}",
                respelled_material(listed_name, *kit)
            );
            if vtree::fold_name(&expected) != vtree::fold_name(&material) {
                findings.push((
                    Code::KitVariantMtlDiffers,
                    vec![
                        ("model", model_name.clone()),
                        ("mtl", material.clone()),
                        ("expected", expected),
                    ],
                ));
            }
        }
        // An own model is listed and packed at its path below its source folder, a link's
        // model at its path below the team's Common output.
        let model_directory = if model.in_common {
            format!("{common_directory}{}", model.directory)
        } else {
            format!("./{}", model.directory)
        };
        let packed_path = format!("{}{}", model.directory, model.packed);
        // A set's other members are listed by its lowest variant's entries, its `kitF`
        // fallback by nothing. Listed too, the hair the game loads by name would be drawn as
        // a `parts` model, its strands stretched down to the player's feet.
        let listed = matches!(place, KitPlace::Alone | KitPlace::Listed { .. })
            && !loaded_by_name(&packed_path);
        let xml_type = version_type(ctx.version, &model.xml_type).to_owned();
        if listed && xml_type != model.xml_type {
            findings.push((Code::XmlUniformPes15, vec![("file", model_name.clone())]));
        }
        let entry = XmlEntry {
            xml_type,
            path: xml_path(
                &model_directory,
                &place.entry_name(&model.stem, &model.packed),
            ),
            material,
            ratio: ratio(&model.stem).map(str::to_owned),
        };
        if model.in_common {
            entries.push(entry);
            continue;
        }
        // A member's `.mtl` is packed below, with the face's other `.mtl` files; a converted
        // model's material set is packed here, its texture paths pointed as a member's are.
        let converted_material_path = format!(
            "{}{}",
            model.directory,
            converted_material_name(&model.stem)
        );
        let (bytes, split) = match model.source {
            FaceSource::Member { material } => {
                let source = take(files, model.file);
                let mtl = files.get(&material.path).expect(
                    "the face task's files include every `.mtl` a member's model is paired \
                     with, a Common one too (`TaskKind::files`)",
                );
                let bytes = model_for_pre_fox(&model_name, source, mtl, ctx, findings)?;
                (bytes, None)
            }
            FaceSource::Converted(PreFoxConversion {
                model: converted,
                mut materials,
            }) => {
                point_converted_materials(
                    &mut materials,
                    &home.of(""),
                    places.of(model.source_path, &model.file.path),
                    &common_directory,
                );
                insert(
                    &mut contents,
                    ModelPackage::Face,
                    converted_material_path.clone(),
                    materials.write(),
                )?;
                (converted, None)
            }
            FaceSource::SplitMember { material } => {
                // A member's `.model`, split before it is conformed, its parts named with
                // the export's `.mtl`, packed below with the face's other `.mtl` files.
                let source = take(files, model.file);
                let mtl = files.get(&material.path).expect(
                    "the face task's files include every `.mtl` a member's model is paired \
                     with, a Common one too (`TaskKind::files`)",
                );
                let split = split_face_model(
                    &model_name,
                    // The look is any: the parts are packed with the export's `.mtl`.
                    || pre_fox_bundle(&source, mtl, UndefinedLook::White),
                    source.len(),
                    ctx,
                    findings,
                )?;
                (Vec::new(), Some(split))
            }
            FaceSource::SplitFox(mut split) => {
                // The union set the parts carry, packed as a converted model's is.
                point_converted_materials(
                    &mut split.materials,
                    &home.of(""),
                    places.of(model.source_path, &model.file.path),
                    &common_directory,
                );
                insert(
                    &mut contents,
                    ModelPackage::Face,
                    converted_material_path.clone(),
                    split.materials.write(),
                )?;
                (Vec::new(), Some(split))
            }
            FaceSource::CommonConversion => {
                unreachable!("a converted Common model is a link's, its entry pushed above")
            }
        };
        let Some(split) = split else {
            if listed {
                entries.push(entry);
            }
            insert(&mut contents, ModelPackage::Face, packed_path, bytes)?;
            continue;
        };
        let gloves = [
            ("glove_l", "gloveL", split.glove_l),
            ("glove_r", "gloveR", split.glove_r),
        ];
        // A model that was all hand leaves no body: no entry, nothing packed under its name,
        // and its gloves listed where its entry would be.
        if let Some(body) = split.body {
            insert(&mut contents, ModelPackage::Face, packed_path, body)?;
            if listed {
                entries.push(entry.clone());
            }
        }
        let made: Vec<&str> = gloves
            .iter()
            .filter(|(_, _, part)| part.is_some())
            .map(|(hand, _, _)| *hand)
            .collect();
        findings.push((
            Code::ModelHandSplit,
            vec![("model", model_name.clone()), ("gloves", made.join(", "))],
        ));
        for (hand, hand_type, part) in gloves {
            let Some(part) = part else {
                continue;
            };
            let hand_stem = format!("{}_{hand}", model.stem);
            let packed = packed_model_name(&hand_stem);
            if listed {
                entries.push(XmlEntry {
                    xml_type: hand_type.to_owned(),
                    path: xml_path(&model_directory, &place.entry_name(&hand_stem, &packed)),
                    material: entry.material.clone(),
                    ratio: entry.ratio.clone(),
                });
            }
            let packed_path = format!("{}{packed}", model.directory);
            insert(&mut contents, ModelPackage::Face, packed_path, part)?;
        }
    }
    // Each at its path below its source folder.
    for (file, below, source) in materials {
        let bytes = rewritten_materials(file, &take(files, file), &places.of(source, &file.path))?;
        insert(&mut contents, ModelPackage::Face, below, bytes)?;
    }
    // After every file is packed, a split model's hands and its `.mtl` included.
    for completion in completions {
        for kit in completion.missing {
            for (source, spelled) in &completion.copies {
                pack_variant_copy(&mut contents, source, spelled, kit);
            }
            if let Some(copied) = &completion.copied {
                findings.push(model_variant_missing(&completion.reference, kit, copied));
            }
        }
    }
    // After every model of his, before the `face_neck` dummy: with an xml, through
    // `appended`, after the xml's children. The folder's own entries are counted first: a
    // face listing the body alone is still the blank face, whose dummy reports nothing.
    let own_entries = !entries.is_empty();
    if folder.refkit_body {
        let body = refkit_body(folder, &entries, xml.as_ref());
        entries.extend(body);
    }
    if let Some(xml) = xml {
        let face = XmlFace::new(
            folder,
            kit_numbers,
            &common_directory,
            &places,
            contents,
            own_entries,
        );
        return user_xml_face(face, &xml, &entries, ctx, files, findings, &dif);
    }
    if !entries.iter().any(|entry| entry.xml_type == FACE_NECK) {
        // The blank face's dummy is the compiler's own placeholder, which tells the member
        // nothing; a face with models lacks the type its author may have meant to give one.
        if own_entries {
            findings.push((Code::XmlFaceNeckAdded, Vec::new()));
        }
        entries.push(packed_dummy(&mut contents, ctx)?);
    }
    insert(
        &mut contents,
        ModelPackage::Face,
        "face.xml".to_owned(),
        face_xml(&entries, &dif),
    )?;
    Ok(contents)
}

/// The `face_neck` entry of the bundled dummy, a face's placeholder model, after packing it into
/// `contents` as `oral_dummy_win32.model` with its `dummy.mtl`.
fn packed_dummy(
    contents: &mut PackageFiles,
    ctx: &CompileContext,
) -> Result<XmlEntry, TaskFailure> {
    let packed = packed_model_name("dummy");
    let entry = XmlEntry {
        xml_type: FACE_NECK.to_owned(),
        path: xml_path("./", &packed),
        material: "./dummy.mtl".to_owned(),
        ratio: None,
    };
    insert(
        contents,
        ModelPackage::Face,
        packed,
        ctx.templates.dummy_model().to_vec(),
    )?;
    insert(
        contents,
        ModelPackage::Face,
        "dummy.mtl".to_owned(),
        ctx.templates.dummy_mtl().to_vec(),
    )?;
    Ok(entry)
}

/// The directory a `face.xml` names the referee template's body in: its `refkit/` folder in
/// the referees' Common output, `model/character/uniform/common/999/refkit/`, where the refs
/// CPK carries the template tree's files (a refs export's `Common/refkit/` laid over them).
fn refkit_directory() -> String {
    let common = paths::common_texture_directory(Engine::PreFox, paths::REFEREE_TEAM_ID);
    format!("{common}refkit/")
}

/// The referee template's body entries (`REFKIT_BODY`) the face of `folder`, a referee folder
/// holding `fpc_off` (`ModelFolder::refkit_body`), lists after the models it lists already:
/// `entries`, its generated entries, and the `<model>` children of `xml`, his own or his
/// linked shared face's. What he has of his own is read from those, the refkit's own
/// directory left out: boots, a listed model named for the boots (`boots.model`) or his
/// boots link; gloves, a listed entry typed as a glove or a hand (a hand split's included)
/// or his gloves link (`refkit_body_entries`).
fn refkit_body(
    folder: &ModelFolder,
    entries: &[XmlEntry],
    xml: Option<&UserFaceXml>,
) -> Vec<XmlEntry> {
    let directory = refkit_directory();
    let xml_models: Vec<&ModelElement> = xml
        .into_iter()
        .flat_map(|xml| &xml.children)
        .filter_map(|child| match child {
            Child::Model(model) => Some(model),
            Child::Dif(_) | Child::Other(_) => None,
        })
        .collect();
    // The (type, path) of each listed model: an xml element lacking one names nothing by it.
    let listed: Vec<(Option<&str>, Option<&str>)> = entries
        .iter()
        .map(|entry| (Some(entry.xml_type.as_str()), Some(entry.path.as_str())))
        .chain(
            xml_models
                .iter()
                .map(|model| (model.attribute("type"), model.attribute("path"))),
        )
        .collect();
    let named: Vec<String> = listed
        .iter()
        .filter_map(|(_, path)| path.map(listed_model_name))
        .collect();
    // The refkit's entries he lists by hand are the template's body, not his own boots or
    // gloves: one refkit hand listed by hand leaves the other to be appended. A listed path
    // is the refkit's when it names the refs Common output's `refkit/` directory, spelled
    // `999/refkit/` in the generated entries or `team_folder/refkit/` in his own xml.
    let fold_directory = vtree::fold_name(&directory);
    let in_refkit = |path: &str| {
        vtree::fold_name(path).starts_with(&fold_directory)
            || matches!(
                reference(path),
                Reference::Common { ref file_name }
                    if vtree::fold_name(file_name).starts_with("refkit/")
            )
    };
    let own: Vec<(Option<&str>, String)> = listed
        .iter()
        .filter_map(|(xml_type, path)| Some((*xml_type, (*path)?)))
        .filter(|(_, path)| !in_refkit(path))
        .map(|(xml_type, path)| (xml_type, listed_model_name(path)))
        .collect();
    let combines = |package: ModelPackage| {
        folder
            .combined
            .iter()
            .any(|combined| combined.package == package)
    };
    let own_boots = combines(ModelPackage::Boots)
        || own
            .iter()
            .any(|(_, name)| model_suffix(file_stem(name)) == Some(ModelSuffix::Boots));
    let own_gloves = combines(ModelPackage::Gloves)
        || own
            .iter()
            .any(|(xml_type, _)| xml_type.is_some_and(|xml_type| HAND_TYPES.contains(&xml_type)));
    refkit_body_entries(&named, own_boots, own_gloves)
}

/// The packed name, folded, of the model a `face.xml` `path` names: its last segment, `*`
/// read as `win32` (`./oral_face_high_*.model` names `oral_face_high_win32.model`).
fn listed_model_name(path: &str) -> String {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    vtree::fold_name(&name.replace('*', "win32"))
}

/// The referee template's body as a referee's `face.xml` lists it: an entry per model of
/// `REFKIT_BODY` in its order, naming the model in the referees' Common output's `refkit/`
/// with the `refkit.mtl` beside it, which the limbs take rather than his own skin's `.mtl`.
/// Left out, so he is never dressed twice: a model whose packed name, folded, is among
/// `named`, the face's listed models; the boots when `own_boots`; the two hands when
/// `own_gloves`.
fn refkit_body_entries(named: &[String], own_boots: bool, own_gloves: bool) -> Vec<XmlEntry> {
    let directory = refkit_directory();
    let material = format!("{directory}refkit.mtl");
    REFKIT_BODY
        .iter()
        .filter(|(name, xml_type)| {
            let packed = packed_model_name(name);
            // His own boots stand on his feet, and his gloves on his hands; one model the
            // face lists already is listed once.
            let dressed = (own_boots && *xml_type == "boots")
                || (own_gloves && HAND_TYPES.contains(xml_type));
            !dressed && !named.contains(&vtree::fold_name(&packed))
        })
        .map(|(name, xml_type)| XmlEntry {
            xml_type: (*xml_type).to_owned(),
            path: xml_path(&directory, &packed_model_name(name)),
            material: material.clone(),
            ratio: None,
        })
        .collect()
}

/// A member's own `face.xml` being written back (`user_xml_face`): the files its references
/// may name, where it points what the face does not pack, and the face's files packed so far.
struct XmlFace<'a> {
    /// The files a reference may name: the player's own, his linked shared face's and the
    /// export's `Common/` models, `.mtl` files and textures (`ModelFolder::common_files`; a
    /// Common `path` reference resolves nothing here, `written_path`).
    named: FaceFiles<'a>,
    /// The export's kit numbers, against which a `kitN` reference's set is completed.
    kits: &'a [u8],
    /// The team's Common output, where the game loads a Common file from.
    common_directory: &'a str,
    /// Where a packed `.mtl`'s texture paths are pointed (`point_materials`), as for a
    /// generated face.
    places: &'a FolderPlaces<'a>,
    /// The face's files packed so far, by their paths in the face.
    contents: PackageFiles,
    /// Their paths, folded: a reference naming a file already packed packs nothing more.
    packed: BTreeSet<String>,
    /// The folder's own models produced generated entries, beside the refkit body `appended`
    /// also carries: a face whose xml lists one of those or a `<model>` of its own reports
    /// `xml_face_neck_added` for its dummy, one listing the body alone being the blank face.
    own_entries: bool,
}

impl<'a> XmlFace<'a> {
    /// The face of `folder` about to be written from its xml, `contents` packed already (the
    /// player's own models the xml does not name, with his `.mtl` files): a reference naming
    /// one of their names packs nothing more. A `kitN` reference's set is completed against
    /// `kits`, a Common file is named in `common_directory` and a `.mtl` points its texture
    /// paths at `places`.
    fn new(
        folder: &'a ModelFolder,
        kits: &'a [u8],
        common_directory: &'a str,
        places: &'a FolderPlaces<'a>,
        contents: PackageFiles,
        own_entries: bool,
    ) -> Self {
        let packed = contents.keys().map(|name| vtree::fold_name(name)).collect();
        XmlFace {
            named: face_files(folder),
            kits,
            common_directory,
            places,
            contents,
            packed,
            own_entries,
        }
    }

    /// The attributes `model` is written with for `version`, in its order, the files its
    /// references name packed from `files`: `type` as `version_type` writes it, a rewrite
    /// noted in `findings` as `xml_uniform_pes15` naming the entry by its `path` as the member
    /// wrote it; `path` and `material` as `written_path` and `written_material` write them;
    /// any other attribute as it is.
    fn written_model(
        &mut self,
        model: &ModelElement,
        version: PesVersion,
        files: &mut TaskFiles,
        findings: &mut Vec<Finding>,
    ) -> Result<Vec<(String, String)>, TaskFailure> {
        let mut written = Vec::new();
        for (name, value) in &model.attributes {
            let value = match name.as_str() {
                "type" => {
                    let xml_type = version_type(version, value);
                    if xml_type != value {
                        let path = model
                            .attribute("path")
                            .map(|path| ("path", path.to_owned()));
                        findings.push((Code::XmlUniformPes15, path.into_iter().collect()));
                    }
                    xml_type.to_owned()
                }
                "path" => self.written_path(value, files, findings)?,
                "material" => self.written_material(value, files, findings)?,
                _ => value.clone(),
            };
            written.push((name.clone(), value));
        }
        Ok(written)
    }

    /// The `path` value `value` as written: a `./` reference as it is, its file packed
    /// (`written_local`, noting in `findings`); a Common one naming the model as the team's
    /// Common output packs it (`oral_<stem>_*.model`, below its subfolder's path for a
    /// subfolder's file, the team ID in place of `team_folder`), packing nothing; a file
    /// directly below `common_folder/` (the game's own) by its long form; any
    /// other form as it is.
    fn written_path(
        &mut self,
        value: &str,
        files: &mut TaskFiles,
        findings: &mut Vec<Finding>,
    ) -> Result<String, TaskFailure> {
        match reference(value) {
            Reference::Local(name) => self.written_local(
                value,
                &name,
                FileKind::Model(ModelFormat::PesModel),
                files,
                findings,
            ),
            // The Common output packs every `Common/` model under its packed name, so the
            // member's spelling would name a file it does not hold (`prefox_common`); a
            // subfolder's, below the subfolder's own path there, kept as written. The name of a
            // kit set keeps its `kitN`, which the game looks for in that letter case.
            Reference::Common { file_name } => {
                let (directory, name) = texture_lookup::split(&file_name);
                let stem = file_stem(name);
                let packed = match kit_token(stem) {
                    Some((KitToken::Reference, _)) => packed_reference_name(stem),
                    Some((KitToken::Variant(_) | KitToken::Fallback, _)) | None => {
                        packed_model_name(stem)
                    }
                };
                Ok(xml_path(
                    self.common_directory,
                    &format!("{directory}{packed}"),
                ))
            }
            Reference::GameCommon(name) => Ok(format!("{UNIFORM_COMMON}{name}")),
            Reference::CommonInvalid | Reference::Unchecked(_) => Ok(value.to_owned()),
        }
    }

    /// The `material` value `value` as written: a `./` reference as it is, its `.mtl` packed,
    /// or naming the Common one a `.mtl.common` link stands for (`written_local`, noting in
    /// `findings`); a Common one naming the `.mtl` in the team's Common output under its name,
    /// packing nothing; a file directly below `common_folder/` (the game's own) by its long
    /// form;
    /// any other form as it is.
    fn written_material(
        &mut self,
        value: &str,
        files: &mut TaskFiles,
        findings: &mut Vec<Finding>,
    ) -> Result<String, TaskFailure> {
        match reference(value) {
            Reference::Local(name) => {
                self.written_local(value, &name, FileKind::Mtl, files, findings)
            }
            Reference::Common { file_name } => Ok(format!("{}{file_name}", self.common_directory)),
            Reference::GameCommon(name) => Ok(format!("{UNIFORM_COMMON}{name}")),
            Reference::CommonInvalid | Reference::Unchecked(_) => Ok(value.to_owned()),
        }
    }

    /// The `./` reference `value`, naming the file at `path` (relative to the xml's folder) of
    /// `kind`, as written, the file packed from `files` at `path` as the reference spells it,
    /// directory included: `value` as it is. A `kitN` name packs every member of its set in
    /// the directory it names among the player's own files and his linked shared face's
    /// (`FaceFiles::own_local`, `FaceFiles::linked_local`) — each variant at its own path, for
    /// the game to pick by kit, a `kitF` member's own name stripped at `face()`'s end —
    /// and completes the set (`complete_set`, noting in `findings`). A `.mtl`
    /// that is a `Common/` one, which a `.mtl.common` link stands for, is not packed: it is
    /// named in the team's Common output, where the Common models task packs it. A set that only
    /// such links stand for is named there by its `kitN` name. A path naming no file is an error:
    /// the deep pass dropped such a folder (`xml_model_not_found`).
    fn written_local(
        &mut self,
        value: &str,
        path: &str,
        kind: FileKind,
        files: &mut TaskFiles,
        findings: &mut Vec<Finding>,
    ) -> Result<String, TaskFailure> {
        if let Some((KitToken::Reference, _)) = kit_token(file_stem(texture_lookup::split(path).1))
        {
            let variants: Vec<(String, &FileDescriptor)> = self
                .named
                .own_local(kind)
                .into_iter()
                .chain(self.named.linked_local(kind))
                // A `.mtl.common` link's Common file is the Common output's, never packed here.
                .filter(|(below, file)| {
                    !is_common_file(&file.path) && variant_of(path, below).is_some()
                })
                .collect();
            if variants.is_empty() {
                let (_, set) = resolve(&Reference::Local(path.to_owned()), &self.named, kind)
                    .filter(|file| is_common_file(&file.path))
                    .and_then(|file| kit_path_token(below_common(&file.path)))
                    .ok_or_else(|| anyhow::anyhow!("the face has no file named {value}"))?;
                return Ok(format!("{}{set}", self.common_directory));
            }
            for (below, file) in &variants {
                self.pack(file, below, files)?;
            }
            self.complete_set(path, kind, &variants, findings);
            return Ok(value.to_owned());
        }
        let file = resolve(&Reference::Local(path.to_owned()), &self.named, kind)
            .ok_or_else(|| anyhow::anyhow!("the face has no file named {value}"))?;
        if is_common_file(&file.path) {
            return Ok(format!(
                "{}{}",
                self.common_directory,
                below_common(&file.path)
            ));
        }
        self.pack(file, path, files)?;
        Ok(value.to_owned())
    }

    /// Completes the set `variants`, the packed files of `kind` (each by its path in the face)
    /// the `kitN` path `referenced` names, against the export's kit numbers: for each one none
    /// of them is a variant of, ascending, the set's fallback — its `kitF` member, else its
    /// lowest variant — is packed again under that
    /// number's spelling in its directory (`pack_variant_copy`), and for a `.model` set the copy
    /// is noted in `findings` as `kit_variant_missing` when the fallback is a variant.
    /// A second reference to the set finds the
    /// copy packed and notes nothing more, nor does the `.mtl` set an entry names beside its
    /// model set.
    fn complete_set(
        &mut self,
        referenced: &str,
        kind: FileKind,
        variants: &[(String, &FileDescriptor)],
        findings: &mut Vec<Finding>,
    ) {
        let numbered: Vec<(Option<u8>, &str)> = variants
            .iter()
            .filter_map(|(below, _)| {
                Some((member_kit(variant_of(referenced, below)?), below.as_str()))
            })
            .collect();
        // Of two members of one number, the first, the player's own before his linked
        // face's, as `pack` packs it.
        let Some(index) = fallback(&numbered, |member| member.0) else {
            return;
        };
        let (_, lowest) = numbered[index];
        for &kit in self.kits {
            if numbered.iter().any(|(held, _)| *held == Some(kit)) {
                continue;
            }
            if !pack_variant_copy(&mut self.contents, lowest, referenced, kit) {
                continue;
            }
            self.packed
                .insert(vtree::fold_name(&variant_name(referenced, kit)));
            if kind == FileKind::Model(ModelFormat::PesModel) && numbered[index].0.is_some() {
                findings.push(model_variant_missing(
                    file_stem(referenced),
                    kit,
                    file_stem(lowest),
                ));
            }
        }
    }

    /// Packs the hair the face holds, the player's own files before his linked shared face's,
    /// under the names the game loads it by (`hair_file`), from `files`.
    fn pack_hair(&mut self, files: &mut TaskFiles) -> Result<(), TaskFailure> {
        let model = FileKind::Model(ModelFormat::PesModel);
        let mut wanted = vec![(HAIR_MATERIAL, FileKind::Mtl)];
        wanted.extend(HAIR_MODELS.map(|name| (name, model)));
        for (name, kind) in wanted {
            if let Some(file) = hair_file(name, kind, &self.named) {
                self.pack(file, name, files)?;
            }
        }
        Ok(())
    }

    /// Packs `file`, read from `files`, at `name`, its path in the face, a `.mtl` with its
    /// texture paths pointed at `places` (`rewritten_materials`), unless a file of that path,
    /// case-folded, is packed already: two references to one file pack it once, under the
    /// first one's spelling.
    fn pack(
        &mut self,
        file: &FileDescriptor,
        name: &str,
        files: &mut TaskFiles,
    ) -> Result<(), TaskFailure> {
        if !self.packed.insert(vtree::fold_name(name)) {
            return Ok(());
        }
        let mut bytes = take(files, file);
        if file.kind == FileKind::Mtl {
            // The `.mtl`'s source folder: the player's own folder, or the linked shared
            // face's. Only those reach here (`written_local`).
            let source = if role_position(self.named.folder, file) {
                self.named.folder
            } else {
                &self
                    .named
                    .linked_face
                    .expect("a `./` reference resolves to a file of the folder or its linked face")
                    .path
            };
            bytes = rewritten_materials(file, &bytes, &self.places.of(source, &file.path))?;
        }
        insert(
            &mut self.contents,
            ModelPackage::Face,
            name.to_owned(),
            bytes,
        )
    }
}

/// The files a `face.xml` of `folder`'s face may name: the player's own, his linked shared
/// face's, which a `./` reference looks in after his own, and the export's `Common/` models,
/// `.mtl` files and textures (`ModelFolder::common_files`). The referee template tree's files
/// (`FaceFiles::template_common`) are left out: the deep pass admitted a reference naming one,
/// and the face writes such a reference by its path, resolving nothing against the tree.
fn face_files(folder: &ModelFolder) -> FaceFiles<'_> {
    let linked_face = folder
        .combined
        .iter()
        .find(|combined| combined.package == ModelPackage::Face)
        .map(|combined| &combined.folder);
    FaceFiles {
        own: &folder.files,
        linked_face,
        common: &folder.common_files,
        template_common: &[],
        folder: &folder.path,
    }
}

/// Whether the face's `face.xml` `xml` names `model`, one of the player's own models beside a
/// linked shared face's xml, so that the xml's entry packs it and no generated entry is
/// appended for it: a `path` reference resolving to its `.model` among `named`, his own files
/// first (`resolve`), or a `kitN` one naming a set it is a variant of, whose entry packs
/// every variant of his (`XmlFace::written_local`); for a `.common` link, a Common reference
/// resolving to the Common `.model` the link loads. An FMDL he holds is never named: a
/// reference names a `.model`. His own hair, when no entry names it, takes the route of his
/// other unnamed models: pre-checked, and packed under the name the game loads it by, with no
/// entry (`listed` in `face_contents`).
fn names_model(xml: &UserFaceXml, model: &FaceModel, named: &FaceFiles) -> bool {
    let model_kind = FileKind::Model(ModelFormat::PesModel);
    let target = if model.in_common {
        common_link_target(&model.file.path, model.source_path)
            .and_then(|linked| selected_common_model(named.common, &linked, Engine::PreFox))
    } else {
        Some(model.file)
    };
    let Some(target) = target.filter(|target| target.kind == model_kind) else {
        return false;
    };
    xml.children
        .iter()
        .filter_map(|child| match child {
            Child::Model(entry) => entry.attribute("path").map(reference),
            Child::Dif(_) | Child::Other(_) => None,
        })
        .any(|path| {
            let set_variant = match &path {
                Reference::Local(referenced) => {
                    !model.in_common
                        && role_position(named.folder, target)
                        && variant_of(referenced, &relative(&target.path, named.folder)).is_some()
                }
                Reference::Common { .. }
                | Reference::CommonInvalid
                | Reference::GameCommon(_)
                | Reference::Unchecked(_) => false,
            };
            set_variant
                || resolve(&path, named, model_kind).is_some_and(|file| file.path == target.path)
        })
}

/// The last `<dif>` of the `face.xml` `xml`, decoded, when it has one: the one written.
fn last_dif(xml: &UserFaceXml) -> Option<&[u8]> {
    xml.children.iter().rev().find_map(|child| match child {
        Child::Dif(bytes) => Some(bytes.as_slice()),
        Child::Model(_) | Child::Other(_) => None,
    })
}

/// The files of a pre-Fox face with a `face.xml`, `xml` (the member's own or his linked shared
/// face's), read from `files` (`spec/team_compiler/messages.md` "User-supplied face.xml"): the
/// xml written back (`user_face_xml`) with its children in their order, each `<model>` as
/// `face.written_model` writes it and packing the files it names, any other element as the
/// member wrote it; then `appended`, the generated entries of the player's own models the
/// shared xml does not name and a referee's refkit body, which `face` packed already; then,
/// when no written `<model>` is a `face_neck`, the dummy's entry (`packed_dummy`), noted in
/// `findings` as `xml_face_neck_added` when the face has a `<model>` of its own (the xml's
/// children or `XmlFace::own_entries`, the appended refkit body not counting: a face listing
/// it alone is the blank face, whose dummy reports nothing); then `dif`, the face's diff.
/// Only what the references name is packed beside what `face` holds, and the hair the game
/// loads by name (`XmlFace::pack_hair`): no other `.model` of the xml's folder (the deep pass
/// reported each as `xml_model_unlisted`) and no other `.mtl` of it.
fn user_xml_face(
    mut face: XmlFace,
    xml: &UserFaceXml,
    appended: &[XmlEntry],
    ctx: &CompileContext,
    files: &mut TaskFiles,
    findings: &mut Vec<Finding>,
    dif: &[u8],
) -> Result<PackageFiles, TaskFailure> {
    let mut children = Vec::new();
    for child in &xml.children {
        match child {
            Child::Model(model) => {
                let attributes = face.written_model(model, ctx.version, files, findings)?;
                children.push(WrittenChild::Model(attributes));
            }
            // The face's diff, the last `<dif>` or another, is written last (`dif`).
            Child::Dif(_) => {}
            Child::Other(element) => children.push(WrittenChild::Other(element)),
        }
    }
    face.pack_hair(files)?;
    children.extend(
        appended
            .iter()
            .map(|entry| WrittenChild::Model(entry.attributes())),
    );
    let has_model = face.own_entries
        || xml
            .children
            .iter()
            .any(|child| matches!(child, Child::Model(_)));
    let has_face_neck = children.iter().any(|child| match child {
        WrittenChild::Model(attributes) => attributes
            .iter()
            .any(|(name, value)| name == "type" && value == FACE_NECK),
        WrittenChild::Other(_) => false,
    });
    if !has_face_neck {
        // An xml with no `<model>` is the member's blank face: the dummy tells him nothing.
        if has_model {
            findings.push((Code::XmlFaceNeckAdded, Vec::new()));
        }
        let dummy = packed_dummy(&mut face.contents, ctx)?;
        children.push(WrittenChild::Model(dummy.attributes()));
    }
    let written = user_face_xml(&children, dif);
    insert(
        &mut face.contents,
        ModelPackage::Face,
        "face.xml".to_owned(),
        written,
    )?;
    Ok(face.contents)
}

/// The material the entry of a per-kit set's listed member gives for the `.mtl` named
/// `name`: its kit token spelled `kitN` when it is the member's own — `token`, the
/// member's — (`pants_kit1.mtl` gives `pants_kitN.mtl`, and for a `kitF`-listed set
/// `pants_kitF.mtl` gives `pants_kitN.mtl`), else `name` as it is (`pants.mtl`).
fn listed_material(name: &str, token: KitToken) -> String {
    let stem = file_stem(name);
    match kit_token(stem) {
        Some((own, reference)) if own == token => {
            format!("{reference}{}", &name[stem.len()..])
        }
        Some(_) | None => name.to_owned(),
    }
}

/// The `.mtl` name the game looks for when kit `kit` is picked, given `listed`, the material
/// a per-kit set's entry gives: its `kitN` respelled for `kit` (`pants_kitN.mtl` gives
/// `pants_kit2.mtl`), else `listed` itself (`pants.mtl`).
fn respelled_material(listed: &str, kit: u8) -> String {
    let stem = file_stem(listed);
    if let Some((KitToken::Reference, _)) = kit_token(stem)
        && let Some(variant) = variant_stem(stem, kit)
    {
        return format!("{variant}{}", &listed[stem.len()..]);
    }
    listed.to_owned()
}

/// Where the `.mtl` files of a model folder's pre-Fox output (a player's face, a boots or
/// gloves output (`prefox_shared`), or the team's Common output (`prefox_common`)) point
/// their texture paths (`point_materials`): a texture of the package's sources nearest
/// first from the `.mtl`'s own folder (`texture_lookup`), in the folder's texture home, and
/// each folder's texture links after its textures, in the team's Common output; a path
/// below the `.mtl`'s folder at that path alone. A stem the package's sources hold is the
/// player's own before one a link stands for: a link of the folder's wins over a combined
/// shared folder's texture of its stem, as the folder's own texture does.
pub(super) struct FolderPlaces<'a> {
    /// The textures of the package's sources, the model folder's own and its combined
    /// folders', and their texture links the same way (`texture_lookup`).
    pub(super) textures: TextureFolders,
    /// The directory a `.mtl` names the texture home by.
    pub(super) home: &'a TextureDirectory,
    /// The directory a `.mtl` names the team's Common output by.
    pub(super) common_directory: &'a TextureDirectory,
}

impl<'a> FolderPlaces<'a> {
    /// The places of a `Common/` `.mtl` (and of a converted Common FMDL's material set), as
    /// a model folder's `.mtl` resolves (`of`): `textures`, the Common textures' paths below
    /// `Common/` without their extensions (`below_common`, `file_stem`), each the folder's own
    /// at its path; and `directory`, the team's Common output, which every texture there is
    /// named by (`common_home`). Nothing of a player's folder is consulted for a `Common/`
    /// `.mtl`: `Common/` is its model folder.
    pub(super) fn common(textures: &[String], directory: &'a TextureDirectory) -> FolderPlaces<'a> {
        let mut folders = TextureFolders::default();
        for below in textures {
            folders.insert(true, below);
        }
        FolderPlaces {
            textures: folders,
            home: directory,
            common_directory: directory,
        }
    }

    /// Where the paths of the `.mtl` at `path`, a file of the source folder `source` (the
    /// model folder for the folder's own files, a combined folder's for its files, `Common/`
    /// for a Common file) are pointed: a name in the places it resolves in, in order; a path
    /// below its folder at that path.
    pub(super) fn of(&self, source: &ScopePath, path: &ScopePath) -> MaterialPlaces<'_> {
        MaterialPlaces {
            by_name: self
                .textures
                .places(source, path, self.home, self.common_directory),
            below: (self, source.clone(), path.clone()),
        }
    }
}

/// Where `point_materials` points the texture paths of one `.mtl`.
pub(super) struct MaterialPlaces<'a> {
    /// The places a texture name resolves in, in lookup order, each with the directory a `.mtl`
    /// names its textures by.
    pub(super) by_name: Vec<(&'a TexturePlace, &'a TextureDirectory)>,
    /// For a path below the `.mtl`'s folder (`texture_lookup::path_below`), which resolves at
    /// that path alone (`TextureFolders::at`): the model folder's places, the `.mtl`'s source
    /// folder and its path (a converted set's model's).
    pub(super) below: (&'a FolderPlaces<'a>, ScopePath, ScopePath),
}

/// `bytes`, the `.mtl` `file`, with its texture paths pointed as `point_materials` points
/// them. A material set that does not read is an error naming the file.
pub(super) fn rewritten_materials(
    file: &FileDescriptor,
    bytes: &[u8],
    places: &MaterialPlaces,
) -> Result<Vec<u8>, TaskFailure> {
    Ok(read_materials(file, bytes, places)?.write())
}

/// `bytes`, the `.mtl` `file`, read, its texture paths pointed as `point_materials` points
/// them. A material set that does not read is an error naming the file.
pub(super) fn read_materials(
    file: &FileDescriptor,
    bytes: &[u8],
    places: &MaterialPlaces,
) -> Result<MaterialSet, TaskFailure> {
    let mut set = MaterialSet::read(bytes)
        .map_err(|error| anyhow::anyhow!("cannot read {}: {error}", file.path.as_str()))?;
    point_materials(&mut set, places);
    Ok(set)
}

/// Points every texture path of `set` whose file stem (case-folded) is one of a place's
/// textures at that texture's DDS where it is packed: `places.by_name` are (textures,
/// directory) pairs in lookup order, each texture by its lookup keys with its path below the
/// directory (`texture_lookup::TexturePlace`: a kit set's member under its set's `kitN` key
/// too, its value the reference's spelling, so a `pants_kitN` reference finds the set's
/// `kitN` entry and a `kitF` name none), and the first place holding a stem
/// wins, the path becoming the directory with the texture's own subdirectory below it
/// (`jessie/`, `TextureDirectory::of`) and `<stem>.dds`, the `kitN` spelling a member's
/// `kitN` entry holds respelling the reference the game respells for the kit picked. A path
/// below the `.mtl`'s folder (`texture_lookup::path_below`) is looked up the same way in
/// the places that path names alone, each texture where its home puts it. A `team_folder`
/// path no place holds the stem of still names the team's Common output, written with the
/// team's ID in `team_folder`'s place (`user_face_xml::reference`) and as `<stem>.dds`, since
/// a texture of any format is packed there as a DDS; the texture is `Common/`'s own, or an
/// installed CPK's. The same places written in the Fox long
/// form, as a converted model's material set names them, are read the same way
/// (`fox_common_reference`): `team_folder/<sub>sourceimages/` below the game's Fox common
/// directory as `team_common_folder/<sub>`, `sourceimages/` there as `common_folder/`. A
/// file directly below `common_folder/` (the
/// game's own) is written in the long form, the only one the game reads. Any other path is
/// left as it is.
fn point_materials(set: &mut MaterialSet, places: &MaterialPlaces) {
    rewrite_texture_paths(set, |path| {
        // A kit stand-in is read in the game's spelling first, so the lookup and the
        // Common respelling see `dummy_kit` alone and the `.mtl` written names what
        // the exes substitute.
        if let Some(game_name) = crate::paths::kit_stand_in_game_name(&path.file_name) {
            path.file_name = game_name;
        }
        let (folder, source, file) = &places.below;
        let below = texture_lookup::path_below(&path.directory).map(|subdirectory| {
            folder
                .textures
                .at(source, file, subdirectory)
                .into_iter()
                .map(|(place, which)| {
                    (place, which.directory(folder.home, folder.common_directory))
                })
                .collect::<Vec<_>>()
        });
        let lookup: Vec<(&TexturePlace, &TextureDirectory)> = match below {
            // Resolves at that path alone, and is left as written when nothing sits there.
            Some(places) => places,
            None => places.by_name.clone(),
        };
        let stem = file_stem(&path.file_name);
        let key = vtree::fold_name(stem);
        // A `kitN`-keyed entry's value is the reference's spelling (`kit_lookup_keys`), so
        // a kit reference is pointed at the `kitN` spelling the game respells for the kit
        // picked, and a `kitF` name finds nothing.
        let found = lookup.iter().find_map(|(textures, directory)| {
            textures.get(&key).map(|below| (below.as_str(), *directory))
        });
        if let Some((below, directory)) = found {
            let (subdirectory, name) = texture_lookup::split(below);
            path.directory = directory.of(subdirectory);
            path.file_name = format!("{name}.dds");
            return;
        }
        let named = fox_common_reference(&path.directory, &path.file_name)
            .unwrap_or_else(|| reference(&format!("{}{}", path.directory, path.file_name)));
        match named {
            Reference::Common { file_name } => {
                let (subdirectory, name) = texture_lookup::split(&file_name);
                path.directory = folder.common_directory.of(subdirectory);
                path.file_name = format!("{}.dds", file_stem(name));
            }
            Reference::GameCommon(name) => {
                path.directory = UNIFORM_COMMON.to_owned();
                path.file_name = name;
            }
            Reference::Local(_) | Reference::CommonInvalid | Reference::Unchecked(_) => {}
        }
    });
}

/// The `Reference` a texture path whose directory is below the game's Fox common directory
/// (`paths::FOX_COMMON_DIRECTORY`, the prefix compared ASCII case-insensitively) names, read
/// as the pre-Fox spelling of the same place: `team_folder/<sub>sourceimages/` (`team_folder`
/// and `sourceimages` in any letter case, `<sub>` a `Common/` subfolder path or empty) the
/// team's Common at `<sub>`, as `team_common_folder/<sub>` reads, and `sourceimages/` the
/// game's own, as `common_folder/` reads; the file name in both the stem as `<stem>.dds`,
/// since PES 15-17 read DDS where a Fox texture table names `.tga` or `.ftex`. `None` for
/// any other directory below it (another team's folder, a `team_folder` path not ending
/// `sourceimages/`), which is left as written.
fn fox_common_reference(directory: &str, file_name: &str) -> Option<Reference> {
    const SOURCEIMAGES: &str = "sourceimages/";
    let rest = directory
        .get(..paths::FOX_COMMON_DIRECTORY.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(paths::FOX_COMMON_DIRECTORY))
        .map(|_| &directory[paths::FOX_COMMON_DIRECTORY.len()..])?;
    let name = format!("{}.dds", file_stem(file_name));
    if rest.eq_ignore_ascii_case(SOURCEIMAGES) {
        return Some(Reference::GameCommon(name));
    }
    let sub = rest
        .get(..TEAM_FOLDER.len() + 1)
        .filter(|head| {
            head[..TEAM_FOLDER.len()].eq_ignore_ascii_case(TEAM_FOLDER) && head.ends_with('/')
        })
        .map(|_| &rest[TEAM_FOLDER.len() + 1..])?;
    let bytes = sub.as_bytes();
    let at = bytes.len().checked_sub(SOURCEIMAGES.len())?;
    if !bytes[at..].eq_ignore_ascii_case(SOURCEIMAGES.as_bytes()) {
        return None;
    }
    // `at` precedes an ASCII byte, so it is a character boundary.
    let sub = &sub[..at];
    Some(Reference::Common {
        file_name: format!("{sub}{name}"),
    })
}

/// Points every texture path of `set`, a converted model's material set, whose file stem is a
/// reserved kit stem (`dummy_kit`, `dummy_kit_<role>`, the keeper's `dummy_gk_kit` the
/// same, case-folded — the spellings an export's stand-ins are read in) at
/// `common_directory`, the
/// team's Common texture directory, as `<stem>.dds`, the stem as spelled: the modded exes
/// substitute the active kit's texture for that stem there, and the Fox directory a converted
/// FMDL names means nothing to PES 15-17. A member's own `.mtl` already names the pre-Fox
/// place and is emitted as written, so only a converted set goes through this.
fn point_reserved_kit_stems(set: &mut MaterialSet, common_directory: &str) {
    rewrite_texture_paths(set, |path| {
        let stem = file_stem(&path.file_name);
        if crate::paths::is_old_kit_stand_in(&path.file_name) {
            common_directory.clone_into(&mut path.directory);
            path.file_name = format!("{stem}.dds");
        }
    });
}

/// Gives every `Basic_CNSR` material of `set`, a converted model's material set, that has no
/// `EnvironmentMap` sampler one naming `env.dds` in `home`, its model folder's texture home (a
/// player's common folder, or `./` beside a shared boots or gloves output's models), with the
/// `environment` role's sampler settings (`spec/model_format.md` "Textures"): the `R` of
/// the shader is a reflection of that cubemap, which a material without one does not have.
/// A Fox metal material converts to `Basic_CNSR` naming no environment texture, Fox having no
/// such sampler. The sampler goes after the material's other samplers (a converted Fox
/// material's base, normal and specular maps, which the converter writes before an
/// environment sampler) and before its states and vectors. A material that has one is left as
/// it is.
fn add_environment_map(set: &mut MaterialSet, home: &str) {
    for material in &mut set.materials {
        if material.shader != "Basic_CNSR" {
            continue;
        }
        let has_environment = material.entries.iter().any(|entry| {
            matches!(entry, MaterialEntry::Sampler(sampler) if sampler.name == "EnvironmentMap")
        });
        if has_environment {
            continue;
        }
        // The settings of `model_convert`'s `sampler_for_role(TextureRole::Environment)`, which
        // the crate does not export.
        let sampler = Sampler {
            name: "EnvironmentMap".to_owned(),
            path: format!("{home}{ENVIRONMENT_MAP_STEM}.dds"),
            srgb: Some(false),
            minfilter: Some(Filter::Anisotropic),
            maxfilter: None,
            magfilter: Some(Filter::Linear),
            mipfilter: None,
            uaddr: Some(Address::Wrap),
            vaddr: Some(Address::Wrap),
            waddr: Some(Address::Wrap),
            maxaniso: Some(2),
        };
        let after_samplers = material
            .entries
            .iter()
            .rposition(|entry| matches!(entry, MaterialEntry::Sampler(_)))
            .map_or(0, |last| last + 1);
        material
            .entries
            .insert(after_samplers, MaterialEntry::Sampler(sampler));
    }
}

/// The three pointings a converted model's material set gets, in order: the environment map
/// first, since the pointing respells its path as the folder spells its own `env` texture
/// when it holds one; then the texture paths as a `.mtl`'s (`point_materials`, `places` the
/// set's model folder's); then the reserved kit stems at `common_directory`, the team's
/// Common texture directory. `home` is the directory the environment map's path is written
/// below, the model folder's texture home (`TextureDirectory::of("")`).
pub(super) fn point_converted_materials(
    set: &mut MaterialSet,
    home: &str,
    places: MaterialPlaces<'_>,
    common_directory: &str,
) {
    add_environment_map(set, home);
    point_materials(set, &places);
    point_reserved_kit_stems(set, common_directory);
}

/// Adds `bytes` to `contents`, the files of `package`, as `name`; a name already there, in any
/// letter case (`vtree::fold_name`, as the file system and planning's duplicate check fold), is
/// an error naming `name`, since the package holds one file of a name and dropping either
/// would lose a model or its materials without a word.
pub(super) fn insert(
    contents: &mut PackageFiles,
    package: ModelPackage,
    name: String,
    bytes: Vec<u8>,
) -> Result<(), TaskFailure> {
    let key = vtree::fold_name(&name);
    if contents
        .keys()
        .any(|packed| vtree::fold_name(packed) == key)
    {
        return Err(
            anyhow::anyhow!("two files of the {} are packed as {name}", package.name()).into(),
        );
    }
    contents.insert(name, bytes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::{Arc, LazyLock};

    use pes_model::ops::paths::texture_paths;

    use super::*;

    /// The card-head template's material set, its one texture path `./texture.dds` renamed to
    /// `./<file_name>`.
    fn card_set_naming(file_name: &str) -> MaterialSet {
        let bytes = fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../libs/pes_model/tests/fixtures/cardhead_materials.mtl"),
        )
        .unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("./texture.dds"), "{text}");
        MaterialSet::read(
            text.replace("./texture.dds", &format!("./{file_name}"))
                .as_bytes(),
        )
        .unwrap()
    }

    /// The texture paths of `set`, each its directory then its file name.
    fn paths(set: &MaterialSet) -> Vec<String> {
        texture_paths(set)
            .into_iter()
            .map(|path| format!("{}{}", path.directory, path.file_name))
            .collect()
    }

    /// A material set of two materials as a converted metal one and a converted shaded one
    /// are written: `metal`, `Basic_CNSR` with its base map, a state and the two vectors, with
    /// `environment` as its last sampler when given; `cloth`, `Basic_C` with its base map.
    fn metal_and_cloth(environment: Option<&str>) -> MaterialSet {
        let environment = environment.map_or(String::new(), |path| {
            format!("<sampler name=\"EnvironmentMap\" path=\"{path}\" srgb=\"0\" />")
        });
        let text = format!(
            "<materialset><material name=\"metal\" shader=\"Basic_CNSR\">\
             <sampler name=\"DiffuseMap\" path=\"./metal.dds\" srgb=\"1\" />{environment}\
             <state name=\"ztest\" value=\"1\" />\
             <vector name=\"Reflection\" x=\"1\" y=\"1\" z=\"1\" w=\"0\" />\
             <vector name=\"Shininess\" x=\"0.9\" y=\"0\" z=\"0\" w=\"1\" /></material>\
             <material name=\"cloth\" shader=\"Basic_C\">\
             <sampler name=\"DiffuseMap\" path=\"./cloth.dds\" srgb=\"1\" /></material>\
             </materialset>"
        );
        MaterialSet::read(text.as_bytes()).unwrap()
    }

    /// Each material of `set` by name, with its entries' kinds and names in order.
    fn layout(set: &MaterialSet) -> Vec<(String, Vec<String>)> {
        set.materials
            .iter()
            .map(|material| {
                let entries = material
                    .entries
                    .iter()
                    .map(|entry| match entry {
                        MaterialEntry::Sampler(sampler) => format!("sampler {}", sampler.name),
                        MaterialEntry::State(state) => format!("state {}", state.name),
                        MaterialEntry::Vector(vector) => format!("vector {}", vector.name),
                    })
                    .collect();
                (material.name.clone(), entries)
            })
            .collect()
    }

    #[test]
    fn a_basic_cnsr_material_with_no_environment_sampler_gets_one_after_its_samplers() {
        let mut set = metal_and_cloth(None);

        add_environment_map(&mut set, "home/");

        let owned = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        assert_eq!(
            layout(&set),
            [
                (
                    "metal".to_owned(),
                    owned(&[
                        "sampler DiffuseMap",
                        "sampler EnvironmentMap",
                        "state ztest",
                        "vector Reflection",
                        "vector Shininess",
                    ])
                ),
                ("cloth".to_owned(), owned(&["sampler DiffuseMap"])),
            ]
        );
        let MaterialEntry::Sampler(added) = &set.materials[0].entries[1] else {
            panic!("the second entry is a sampler");
        };
        assert_eq!(
            *added,
            Sampler {
                name: "EnvironmentMap".to_owned(),
                path: "home/env.dds".to_owned(),
                srgb: Some(false),
                minfilter: Some(Filter::Anisotropic),
                maxfilter: None,
                magfilter: Some(Filter::Linear),
                mipfilter: None,
                uaddr: Some(Address::Wrap),
                vaddr: Some(Address::Wrap),
                waddr: Some(Address::Wrap),
                maxaniso: Some(2),
            }
        );
    }

    #[test]
    fn a_basic_cnsr_material_with_an_environment_sampler_is_left_as_it_is() {
        let mut set = metal_and_cloth(Some("./own_env.dds"));
        let before = set.clone();

        add_environment_map(&mut set, "home/");

        assert_eq!(set, before);
    }

    #[test]
    fn the_environment_map_is_respelled_as_the_folder_spells_its_own_env_texture() {
        let textures = BTreeMap::from([("env".to_owned(), "Env".to_owned())]);
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);
        let mut set = metal_and_cloth(None);

        add_environment_map(&mut set, "home/");
        point_materials(&mut set, &places);

        assert_eq!(paths(&set), ["./metal.dds", "home/Env.dds", "./cloth.dds"]);
    }

    #[test]
    fn a_kit_reference_with_a_variant_in_a_place_is_pointed_there_its_name_kept() {
        // The place `insert` files `pants_kit1` into: its own and its set's `kitN` key.
        let textures = BTreeMap::from([
            ("pants_kit1".to_owned(), "Pants_kit1".to_owned()),
            ("pants_kitn".to_owned(), "Pants_kitN".to_owned()),
        ]);
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);

        let mut set = card_set_naming("pants_kitN.dds");
        point_materials(&mut set, &places);
        // The `kitN`-keyed entry's value is the reference's spelling as `kit_lookup_keys`
        // gives it — the member's `kitN` respelling — which the game respells for the kit
        // picked.
        assert_eq!(paths(&set), ["home/Pants_kitN.dds"]);

        // No variant of `other_kitN` anywhere: left as it is.
        let mut set = card_set_naming("other_kitN.dds");
        point_materials(&mut set, &places);
        assert_eq!(paths(&set), ["./other_kitN.dds"]);
    }

    #[test]
    fn a_converted_material_set_is_pointed_as_a_member_s_mtl_its_fox_texture_name_included() {
        // An FMDL names its textures as `.ftex` (or `.dds`) under a Fox directory; the stem
        // alone decides where a path is pointed.
        let set = card_set_naming("Skin.ftex");
        let textures = BTreeMap::from([("skin".to_owned(), "Skin".to_owned())]);
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);
        let file = descriptor("Players/05 - A", "face_high.mtl", FileKind::Mtl);

        let Ok(member) = rewritten_materials(&file, &set.write(), &places) else {
            panic!("the member's `.mtl` reads");
        };
        let mut converted = set;
        point_materials(&mut converted, &places);

        assert_eq!(converted.write(), member);
        assert_eq!(paths(&converted), ["home/Skin.dds"]);
    }

    /// The card's `.mtl` with its one texture path's directory `directory` and file name
    /// `file_name`.
    fn set_at(directory: &str, file_name: &str) -> MaterialSet {
        let mut set = card_set_naming(file_name);
        rewrite_texture_paths(&mut set, |path| {
            directory.to_owned().clone_into(&mut path.directory)
        });
        set
    }

    #[test]
    fn a_converted_set_s_fox_common_paths_are_pointed_as_their_pre_fox_spellings() {
        let fox = "/Assets/pes16/model/character/common/";
        let textures = BTreeMap::new();
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);
        for (directory, file_name, expected) in [
            // The team's Common, `team_folder/sourceimages/` read as `team_common_folder/`.
            (
                format!("{fox}team_folder/sourceimages/"),
                "kit_shirt.tga",
                "common/kit_shirt.dds".to_owned(),
            ),
            // `team_folder` in any letter case, a `Common/` subfolder kept below it.
            (
                format!("{fox}TEAM_FOLDER/Boots/sourceimages/"),
                "kit_shirt.tga",
                "common/Boots/kit_shirt.dds".to_owned(),
            ),
            // The game's own Common, `sourceimages/` read as `common_folder/`, written long.
            (
                format!("{fox}sourceimages/"),
                "skin_base.tga",
                "model/character/uniform/common/skin_base.dds".to_owned(),
            ),
            // Another team's folder is the game's: left as written.
            (
                format!("{fox}0101/sourceimages/"),
                "x.tga",
                format!("{fox}0101/sourceimages/x.tga"),
            ),
        ] {
            let mut set = set_at(&directory, file_name);
            point_materials(&mut set, &places);
            assert_eq!(paths(&set), [expected], "{directory}");
        }
    }

    #[test]
    fn a_folder_of_team_folder_s_length_that_is_not_it_is_left_as_written() {
        // `other_teams` is `team_folder`'s length but not its name: a converted set naming it
        // keeps the path, where reading it as the team's Common would point the texture at a
        // file the team does not have.
        let directory = format!(
            "{}{}/sourceimages/",
            paths::FOX_COMMON_DIRECTORY,
            "other_teams"
        );
        assert_eq!(fox_common_reference(&directory, "x.tga"), None);
    }

    #[test]
    fn a_capitalised_sourceimages_folder_is_the_game_s_common() {
        // `SourceImages/` is the game's own Common folder in another letter case: a converted
        // set naming it is pointed at `common_folder/`'s long form, as `sourceimages/` is.
        let directory = format!("{}SourceImages/", paths::FOX_COMMON_DIRECTORY);
        assert_eq!(
            fox_common_reference(&directory, "tex.tga"),
            Some(Reference::GameCommon("tex.dds".to_owned()))
        );
    }

    #[test]
    fn a_stem_a_place_holds_is_pointed_there_not_at_the_fox_common_path() {
        let fox = "/Assets/pes16/model/character/common/team_folder/sourceimages/";
        let textures = BTreeMap::from([("kit_shirt".to_owned(), "Kit_Shirt".to_owned())]);
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);

        let mut set = set_at(fox, "kit_shirt.tga");
        point_materials(&mut set, &places);

        assert_eq!(paths(&set), ["home/Kit_Shirt.dds"]);
    }

    #[test]
    fn a_converted_model_s_reserved_kit_stem_is_pointed_at_the_team_s_common_directory() {
        let fox_directory = "/Assets/pes16/model/character/common/team_folder/sourceimages/";
        let common = "model/character/uniform/common/792/";
        // The card's `.mtl` with its one texture path under the Fox directory an FMDL names.
        let fox_set = |file_name: &str| {
            let mut set = card_set_naming(file_name);
            rewrite_texture_paths(&mut set, |path| {
                fox_directory.clone_into(&mut path.directory)
            });
            set
        };
        for (file_name, pointed) in [
            ("dummy_kit.dds", "dummy_kit.dds"),
            ("Dummy_Kit_SRM.ftex", "Dummy_Kit_SRM.dds"),
            // The keeper's prefix, alone and with a role's rest, is reserved the same.
            ("dummy_gk_kit.dds", "dummy_gk_kit.dds"),
            ("Dummy_GK_Kit_Back.ftex", "Dummy_GK_Kit_Back.dds"),
        ] {
            let mut set = fox_set(file_name);
            point_reserved_kit_stems(&mut set, common);
            assert_eq!(paths(&set), [format!("{common}{pointed}")]);
        }
        // The game's other dummies, and a stem that only starts alike, are not reserved.
        for file_name in ["dummy_bsm.dds", "dummy_kitten.dds"] {
            let mut set = fox_set(file_name);
            point_reserved_kit_stems(&mut set, common);
            assert_eq!(paths(&set), [format!("{fox_directory}{file_name}")]);
        }
        // A member's own `.mtl` keeps a reserved stem's path as written.
        let textures = BTreeMap::new();
        let common_home = TextureDirectory::plain(common.to_owned());
        let places = by_name(&[(&textures, &HOME), (&textures, &common_home)]);
        let file = descriptor("Players/05 - A", "face_high.mtl", FileKind::Mtl);
        let Ok(member) = read_materials(&file, &set_at("./", "dummy_kit.dds").write(), &places)
        else {
            panic!("the member's `.mtl` reads");
        };
        assert_eq!(paths(&member), ["./dummy_kit.dds"]);
    }

    #[test]
    fn a_converted_set_gets_the_environment_map_the_common_pointing_and_the_kit_stem() {
        let fox = "/Assets/pes16/model/character/common/team_folder/sourceimages/";
        let common = "model/character/uniform/common/714/";
        // `env` held by the folder's home, so the environment map's path is respelled only
        // when the map is added before the pointing.
        let textures = BTreeMap::from([("env".to_owned(), "Env".to_owned())]);
        let linked = BTreeMap::new();
        let places = by_name(&[(&textures, &HOME), (&linked, &COMMON)]);
        let text = format!(
            "<materialset>\
             <material name=\"metal\" shader=\"Basic_CNSR\">\
             <sampler name=\"DiffuseMap\" path=\"{fox}kit_shirt.ftex\" srgb=\"1\" />\
             </material>\
             <material name=\"boots\" shader=\"Basic_C\">\
             <sampler name=\"DiffuseMap\" path=\"./dummy_kit.dds\" srgb=\"1\" />\
             </material>\
             </materialset>"
        );
        let mut set = MaterialSet::read(text.as_bytes()).unwrap();

        point_converted_materials(&mut set, "home/", places, common);

        assert_eq!(
            paths(&set),
            [
                "common/kit_shirt.dds",
                "home/Env.dds",
                "model/character/uniform/common/714/dummy_kit.dds",
            ]
        );
    }

    /// The directory `home/` a test's texture home is named by.
    static HOME: LazyLock<TextureDirectory> =
        LazyLock::new(|| TextureDirectory::plain("home/".to_owned()));
    /// The directory `common/` a test's Common output is named by.
    static COMMON: LazyLock<TextureDirectory> =
        LazyLock::new(|| TextureDirectory::plain("common/".to_owned()));

    /// The places of `places` for a texture name, `below` an empty `FolderPlaces` no `./`
    /// path below a `.mtl`'s folder finds anything in.
    fn by_name<'a>(places: &[(&'a TexturePlace, &'a TextureDirectory)]) -> MaterialPlaces<'a> {
        static FOLDER: LazyLock<ScopePath> =
            LazyLock::new(|| ScopePath::new("Players/05 - A").unwrap());
        static PLACES: LazyLock<FolderPlaces<'static>> = LazyLock::new(|| FolderPlaces {
            textures: TextureFolders::default(),
            home: &HOME,
            common_directory: &COMMON,
        });
        MaterialPlaces {
            by_name: places.to_vec(),
            below: (&*PLACES, (*FOLDER).clone(), (*FOLDER).clone()),
        }
    }

    /// The places of a face whose own textures are `below`, each its path below the folder,
    /// its texture home `home/` and no texture link.
    fn face_places<'a>(below: &[&str]) -> FolderPlaces<'a> {
        let mut textures = TextureFolders::default();
        for below in below {
            textures.insert(true, below);
        }
        FolderPlaces {
            textures,
            home: &HOME,
            common_directory: &COMMON,
        }
    }

    /// A `FaceModel` for `name` of `Players/05 - A`, a `.model` with `material` its
    /// `.mtl`, the `stem` and `packed` computed as the task computes them.
    fn face_model<'a>(
        folder: &'a ScopePath,
        file: &'a FileDescriptor,
        material: &'a FileDescriptor,
        stem: &str,
    ) -> FaceModel<'a> {
        FaceModel {
            file,
            stem: stem.to_owned(),
            xml_type: "parts".to_owned(),
            packed: packed_model_name(stem),
            directory: directory_below(&file.path, folder),
            in_common: false,
            source: FaceSource::Member { material },
            source_path: folder,
        }
    }

    #[test]
    fn a_set_of_kitf_alone_is_listed_as_kitn_and_completed_from_it() {
        // `pants_KIT1` is no token (the token is spelled exactly so): an ordinary model
        // with its own entry. `pants_kitF` alone is the set, listed `kitN` and completed
        // for every kit number the export defines.
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        let kit1 = descriptor(folder.as_str(), "pants_KIT1.model", model);
        let kitf = descriptor(folder.as_str(), "pants_kitF.model", model);
        let mtl = descriptor(folder.as_str(), "pants_kitF.mtl", FileKind::Mtl);
        let models = [
            face_model(&folder, &kit1, &mtl, "pants_KIT1"),
            face_model(&folder, &kitf, &mtl, "pants_kitF"),
        ];

        let kits = kit_places(&models);

        assert!(matches!(kits[0], KitPlace::Alone));
        assert!(matches!(
            kits[1],
            KitPlace::Listed {
                token: KitToken::Fallback
            }
        ));
        let written = [
            ("./".to_owned(), "pants_kitN.mtl".to_owned()),
            ("./".to_owned(), "pants_kitN.mtl".to_owned()),
        ];
        let completions = set_completions(&models, &kits, &written, &BTreeSet::new(), &[1, 2]);
        assert_eq!(completions.len(), 1);
        let completion = &completions[0];
        assert_eq!(completion.reference, "pants_kitN");
        assert_eq!(completion.copied, None);
        assert_eq!(completion.missing, [1, 2]);
        assert_eq!(
            completion.copies,
            [
                (
                    "oral_pants_kitf_win32.model".to_owned(),
                    "oral_pants_kitN_win32.model".to_owned()
                ),
                ("pants_kitF.mtl".to_owned(), "pants_kitN.mtl".to_owned()),
            ]
        );
    }

    #[test]
    fn a_missing_kit_s_mtl_copy_lands_where_the_entry_names_it() {
        // `jessie/`'s set: its listed `kit1` names the root's `pants_kit1.mtl`, so its
        // entry's `material` is `./pants_kitN.mtl` and the kit 2 copy lands at
        // `pants_kit2.mtl` at the root, where the entry's respelled `material` looks, not
        // beside the fallback's `jessie/pants_kitF.mtl`.
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        let kit1 = descriptor(folder.as_str(), "jessie/pants_kit1.model", model);
        let kitf = descriptor(folder.as_str(), "jessie/pants_kitF.model", model);
        let mtl = descriptor(folder.as_str(), "pants_kit1.mtl", FileKind::Mtl);
        let kitf_mtl = descriptor(folder.as_str(), "jessie/pants_kitF.mtl", FileKind::Mtl);
        let models = [
            face_model(&folder, &kit1, &mtl, "pants_kit1"),
            face_model(&folder, &kitf, &kitf_mtl, "pants_kitF"),
        ];

        let kits = kit_places(&models);

        assert!(matches!(
            kits[0],
            KitPlace::Listed {
                token: KitToken::Variant(1)
            }
        ));
        assert!(matches!(kits[1], KitPlace::Fallback { listed: 0 }));
        let written = [
            ("./".to_owned(), "pants_kitN.mtl".to_owned()),
            ("./jessie/".to_owned(), "jessie/pants_kitF.mtl".to_owned()),
        ];
        let completions = set_completions(&models, &kits, &written, &BTreeSet::new(), &[1, 2]);
        assert_eq!(completions.len(), 1);
        let completion = &completions[0];
        assert_eq!(completion.reference, "jessie/pants_kitN");
        assert_eq!(completion.copied, None);
        assert_eq!(completion.missing, [2]);
        assert_eq!(
            completion.copies,
            [
                (
                    "jessie/oral_pants_kitf_win32.model".to_owned(),
                    "jessie/oral_pants_kitN_win32.model".to_owned()
                ),
                (
                    "jessie/pants_kitF.mtl".to_owned(),
                    "pants_kitN.mtl".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn each_set_s_completion_copies_from_its_own_fallback() {
        // Two sets: `pants`'s fallback is its `kitF` member, `socks`'s its listed
        // `socks_kit1` — each completion's copies come from its own set's fallback.
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        let pants1 = descriptor(folder.as_str(), "pants_kit1.model", model);
        let pantsf = descriptor(folder.as_str(), "pants_kitF.model", model);
        let socks1 = descriptor(folder.as_str(), "socks_kit1.model", model);
        let socks2 = descriptor(folder.as_str(), "socks_kit2.model", model);
        let mtl = descriptor(folder.as_str(), "pants_kitF.mtl", FileKind::Mtl);
        let socks_mtl = descriptor(folder.as_str(), "socks.mtl", FileKind::Mtl);
        let models = [
            face_model(&folder, &pants1, &mtl, "pants_kit1"),
            face_model(&folder, &pantsf, &mtl, "pants_kitF"),
            face_model(&folder, &socks1, &socks_mtl, "socks_kit1"),
            face_model(&folder, &socks2, &socks_mtl, "socks_kit2"),
        ];

        let kits = kit_places(&models);
        let written = [
            ("./".to_owned(), "pants_kitN.mtl".to_owned()),
            ("./".to_owned(), "pants_kitF.mtl".to_owned()),
            ("./".to_owned(), "socks.mtl".to_owned()),
            ("./".to_owned(), "socks.mtl".to_owned()),
        ];
        let completions = set_completions(&models, &kits, &written, &BTreeSet::new(), &[1, 2, 3]);

        assert_eq!(completions.len(), 2);
        let pants = &completions[0];
        assert_eq!(pants.reference, "pants_kitN");
        assert_eq!(pants.copied, None);
        assert_eq!(pants.missing, [2, 3]);
        assert_eq!(pants.copies[0].0, "oral_pants_kitf_win32.model");
        let socks = &completions[1];
        assert_eq!(socks.reference, "socks_kitN");
        assert_eq!(socks.copied.as_deref(), Some("socks_kit1"));
        assert_eq!(socks.missing, [3]);
        assert_eq!(socks.copies[0].0, "oral_socks_kit1_win32.model");
    }

    #[test]
    fn a_mtl_points_a_texture_name_at_the_nearest_folder_holding_it() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let places = face_places(&["skin", "jessie/skin", "jessie/pants_kit2"]);
        let pointed = |mtl: &str, file_name: &str| {
            let mut set = card_set_naming(file_name);
            point_materials(&mut set, &places.of(&folder, &ScopePath::new(mtl).unwrap()));
            paths(&set)
        };
        let deep = "Players/05 - A/jessie/body/x.mtl";
        assert_eq!(pointed(deep, "skin.dds"), ["home/jessie/skin.dds"]);
        assert_eq!(
            pointed(deep, "pants_kitN.dds"),
            ["home/jessie/pants_kitN.dds"]
        );
        let root = "Players/05 - A/face_high.mtl";
        assert_eq!(pointed(root, "skin.dds"), ["home/skin.dds"]);
        // The root's lookup never goes down into `jessie/`.
        assert_eq!(pointed(root, "pants_kitN.dds"), ["./pants_kitN.dds"]);
    }

    #[test]
    fn a_mtl_path_below_its_folder_resolves_at_that_path_alone() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let places = face_places(&["y", "jessie/body/shorts/Y", "jessie/body/shorts/pants_kit1"]);
        let pointed = |mtl: &str, file_name: &str| {
            let mut set = card_set_naming(file_name);
            point_materials(&mut set, &places.of(&folder, &ScopePath::new(mtl).unwrap()));
            paths(&set)
        };
        let body = "Players/05 - A/jessie/body/x.mtl";
        assert_eq!(
            pointed(body, "shorts/y.dds"),
            ["home/jessie/body/shorts/Y.dds"]
        );
        assert_eq!(
            pointed(body, "shorts/pants_kitN.dds"),
            ["home/jessie/body/shorts/pants_kitN.dds"]
        );
        // From the root, `shorts/` holds nothing: left as written, the root's `y` unused.
        let root = "Players/05 - A/face_high.mtl";
        assert_eq!(pointed(root, "shorts/y.dds"), ["./shorts/y.dds"]);
    }

    #[test]
    fn a_listed_material_is_respelled_only_when_it_carries_the_member_s_own_token() {
        assert_eq!(
            listed_material("pants_kit1.mtl", KitToken::Variant(1)),
            "pants_kitN.mtl"
        );
        // The `kitF` member's own `.mtl` respells the same way.
        assert_eq!(
            listed_material("pants_kitF.mtl", KitToken::Fallback),
            "pants_kitN.mtl"
        );
        // A shared `.mtl`, and one the search's "any `.mtl`" fallback found under another
        // number's token (`a_kit2.mtl` for `pants_kit1.model`): the game must look for the
        // name as it is.
        assert_eq!(
            listed_material("pants.mtl", KitToken::Variant(1)),
            "pants.mtl"
        );
        assert_eq!(
            listed_material("a_kit2.mtl", KitToken::Variant(1)),
            "a_kit2.mtl"
        );
        assert_eq!(respelled_material("pants_kitN.mtl", 2), "pants_kit2.mtl");
        assert_eq!(respelled_material("a_kit2.mtl", 1), "a_kit2.mtl");
    }

    /// The `FileDescriptor` of `folder`/`name`, a file of `kind`, as the export's
    /// listing gives it.
    fn descriptor(folder: &str, name: &str, kind: FileKind) -> FileDescriptor {
        let path = ScopePath::new(&format!("{folder}/{name}")).unwrap();
        FileDescriptor {
            size: 1,
            kind,
            source: path.clone(),
            path,
        }
    }

    /// A face of `folder` whose references may name its `own` files alone, completed
    /// against the export's `kits`, with nothing packed yet.
    fn own_face<'a>(
        own: &'a [FileDescriptor],
        kits: &'a [u8],
        folder: &'a ScopePath,
        places: &'a FolderPlaces<'a>,
    ) -> XmlFace<'a> {
        XmlFace {
            named: FaceFiles {
                own,
                linked_face: None,
                common: &[],
                template_common: &[],
                folder,
            },
            kits,
            common_directory: "common/",
            places,
            contents: PackageFiles::new(),
            packed: BTreeSet::new(),
            own_entries: false,
        }
    }

    #[test]
    fn a_mtl_two_entries_name_under_two_spellings_is_packed_once_under_the_first() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let own = [descriptor(folder.as_str(), "face.mtl", FileKind::Mtl)];
        let places = face_places(&["Skin"]);
        let mut face = own_face(&own, &[], &folder, &places);
        let mut files =
            TaskFiles::from([(own[0].path.clone(), card_set_naming("skin.dds").write())]);

        for value in ["./Face.mtl", "./face.mtl"] {
            let Ok(written) = face.written_material(value, &mut files, &mut Vec::new()) else {
                panic!("{value} is not written");
            };
            assert_eq!(written, value);
        }

        let names: Vec<&str> = face.contents.keys().map(String::as_str).collect();
        assert_eq!(names, ["Face.mtl"]);
        let set = MaterialSet::read(&face.contents["Face.mtl"]).unwrap();
        assert_eq!(paths(&set), ["home/Skin.dds"]);
    }

    #[test]
    fn a_kit_set_of_common_is_named_kitn_there_and_packs_nothing_in_the_face() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let own = [descriptor(
            folder.as_str(),
            "pants_kitN.mtl.common",
            FileKind::CommonLink,
        )];
        let common = [
            descriptor("Common", "pants_kit1.mtl", FileKind::Mtl),
            descriptor("Common", "pants_kit2.mtl", FileKind::Mtl),
        ];
        let places = face_places(&[]);
        let mut face = own_face(&own, &[1, 2, 3], &folder, &places);
        face.named.common = &common;
        let mut files = TaskFiles::new();
        let mut findings = Vec::new();

        for (value, expected) in [
            (
                "team_common_folder/oral_Parts_kitN_win32.model",
                "common/oral_parts_kitN_*.model",
            ),
            (
                "team_common_folder/jessie/parts_kitN.model",
                "common/jessie/oral_parts_kitN_*.model",
            ),
            // One variant's name stays its own.
            (
                "team_common_folder/parts_kit2.model",
                "common/oral_parts_kit2_*.model",
            ),
        ] {
            let Ok(written) = face.written_path(value, &mut files, &mut findings) else {
                panic!("{value} is not written");
            };
            assert_eq!(written, expected);
        }
        let Ok(written) = face.written_material("./pants_kitN.mtl", &mut files, &mut findings)
        else {
            panic!("the linked set is not written");
        };
        assert_eq!(written, "common/pants_kitN.mtl");
        assert!(face.contents.is_empty(), "{:?}", face.contents.keys());
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn a_file_of_the_face_named_kitn_itself_is_no_set_of_common() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let own = [
            descriptor(
                folder.as_str(),
                "pants_kitN.model",
                FileKind::Model(ModelFormat::PesModel),
            ),
            descriptor(folder.as_str(), "pants_kitN.mtl", FileKind::Mtl),
        ];
        let places = face_places(&[]);
        let mut face = own_face(&own, &[1], &folder, &places);
        let mut files = TaskFiles::new();

        let path = face.written_path("./pants_kitN.model", &mut files, &mut Vec::new());
        let material = face.written_material("./pants_kitN.mtl", &mut files, &mut Vec::new());

        assert!(path.is_err(), "{:?}", path.ok());
        assert!(material.is_err(), "{:?}", material.ok());
    }

    #[test]
    fn a_kit_model_reference_packs_the_set_s_models_and_no_mtl_variant_beside_them() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        // A `.mtl` variant sits beside the models: a `.model` reference packs the models only.
        let own = [
            descriptor(folder.as_str(), "pants_kit1.model", model),
            descriptor(folder.as_str(), "pants_kit1.mtl", FileKind::Mtl),
            descriptor(folder.as_str(), "pants_kit2.model", model),
        ];
        let places = face_places(&[]);
        let mut face = own_face(&own, &[], &folder, &places);
        let mut files = TaskFiles::from([
            (own[0].path.clone(), b"kit1".to_vec()),
            (own[1].path.clone(), card_set_naming("skin.dds").write()),
            (own[2].path.clone(), b"kit2".to_vec()),
        ]);

        let Ok(written) = face.written_path("./pants_kitN.model", &mut files, &mut Vec::new())
        else {
            panic!("the kit reference is not written");
        };

        assert_eq!(written, "./pants_kitN.model");
        let names: Vec<&str> = face.contents.keys().map(String::as_str).collect();
        assert_eq!(names, ["pants_kit1.model", "pants_kit2.model"]);
    }

    #[test]
    fn a_kit_model_reference_completes_the_set_from_its_fallback_which_stays_packed() {
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        let own = [
            descriptor(folder.as_str(), "pants_kit1.model", model),
            descriptor(folder.as_str(), "pants_kitF.model", model),
        ];
        let places = face_places(&[]);
        let mut face = own_face(&own, &[1, 2, 3], &folder, &places);
        let mut files = TaskFiles::from([
            (own[0].path.clone(), b"kit1".to_vec()),
            (own[1].path.clone(), b"fallback".to_vec()),
        ]);

        let mut findings = Vec::new();
        let Ok(written) = face.written_path("./pants_kitN.model", &mut files, &mut findings) else {
            panic!("the kit reference is not written");
        };

        assert_eq!(written, "./pants_kitN.model");
        // The `kitF` file's bytes under the missing numbers, and no `kit_variant_missing`
        // for a `kitF` fallback; `face()` strips its own name at the end, past what this
        // call reaches.
        assert!(findings.is_empty(), "{findings:?}");
        let names: Vec<&str> = face.contents.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            [
                "pants_kit1.model",
                "pants_kit2.model",
                "pants_kit3.model",
                "pants_kitF.model"
            ]
        );
        assert_eq!(face.contents["pants_kit2.model"], b"fallback");
        assert_eq!(face.contents["pants_kit3.model"], b"fallback");
    }

    #[test]
    fn a_kit_set_named_twice_is_completed_once() {
        // Two `<model>` entries naming `pants_kitN` complete the set once: the copy for the
        // missing kit 2 is packed once and `kit_variant_missing` noted once. The copy's name
        // then holds: the member's own `PANTS_KIT2.MODEL`, the same name in another letter
        // case, is written but not packed beside it — two files of one name fail the face.
        let folder = ScopePath::new("Players/05 - A").unwrap();
        let model = FileKind::Model(ModelFormat::PesModel);
        let own = [
            descriptor(folder.as_str(), "pants_kit1.model", model),
            descriptor(folder.as_str(), "pants_kit3.model", model),
            descriptor(folder.as_str(), "PANTS_KIT2.MODEL", model),
        ];
        let places = face_places(&[]);
        let mut face = own_face(&own, &[1, 2, 3], &folder, &places);
        let mut files = TaskFiles::from([
            (own[0].path.clone(), b"kit1".to_vec()),
            (own[1].path.clone(), b"kit3".to_vec()),
            (own[2].path.clone(), b"upper".to_vec()),
        ]);

        let mut findings = Vec::new();
        for _ in 0..2 {
            let Ok(written) = face.written_path("./pants_kitN.model", &mut files, &mut findings)
            else {
                panic!("the kit reference is not written");
            };
            assert_eq!(written, "./pants_kitN.model");
        }
        let Ok(written) = face.written_path("./PANTS_KIT2.MODEL", &mut files, &mut findings) else {
            panic!("the member's own file is written");
        };
        assert_eq!(written, "./PANTS_KIT2.MODEL");

        let names: Vec<&str> = face.contents.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["pants_kit1.model", "pants_kit2.model", "pants_kit3.model"]
        );
        assert_eq!(face.contents["pants_kit2.model"], b"kit1");
        let missing: Vec<&Finding> = findings
            .iter()
            .filter(|finding| finding.0 == Code::KitVariantMissing)
            .collect();
        assert_eq!(missing.len(), 1, "{findings:?}");
    }

    #[test]
    fn a_converted_fmdl_s_material_set_is_not_packed_again_from_an_mtl_of_its_stem() {
        // The player's `body.fmdl` converts to a material set packed as `body.mtl`; his linked
        // shared face's own `body.mtl` must not pack beside it, or the face gets two files of
        // one name and the compile fails.
        use aesthetics_export::SharedModelFolder;
        use pipeline::MemoryBudget;

        use crate::plan::CombinedFolder;

        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hand_split");
        let fmdl_bytes = fs::read(manifest.join("body.fmdl")).unwrap();
        let mtl_bytes = fs::read(manifest.join("body.mtl")).unwrap();
        let fmdl = descriptor(
            "Players/05 - A",
            "body.fmdl",
            FileKind::Model(ModelFormat::Fmdl),
        );
        let mtl = descriptor("Faces/Shared", "body.mtl", FileKind::Mtl);
        let folder = ModelFolder {
            path: ScopePath::new("Players/05 - A").unwrap(),
            files: vec![fmdl.clone()],
            ingame_face: false,
            engine: Engine::PreFox,
            combined: vec![CombinedFolder {
                package: ModelPackage::Face,
                folder: SharedModelFolder {
                    path: ScopePath::new("Faces/Shared").unwrap(),
                    folder_name: "Shared".to_owned(),
                    files: vec![mtl.clone()],
                },
            }],
            common_models: Vec::new(),
            common_texture_stems: BTreeSet::new(),
            common_files: Vec::new(),
            xml_materials: BTreeMap::new(),
            hand_split: BTreeSet::new(),
            environment_map: false,
            refkit_body: false,
            textures: paths::TextureHome::PlayerCommon {
                folder_name: "05 - A".to_owned(),
            },
        };
        let ctx = CompileContext {
            version: PesVersion::Pes17,
            converter: dds_convert::Converter::new(),
            cache: dds_convert::CachePolicy::Bypass,
            templates: crate::templates::Templates::embedded(),
            installed: crate::bins::installed::InstalledPaths::Unknown,
            target: crate::processing::EntryTarget::GamePaths {
                engine: Engine::PreFox,
            },
            budget: MemoryBudget::new(usize::MAX),
            compress_dds: false,
            made_sizes: Arc::default(),
        };
        let mut files = TaskFiles::from([
            (fmdl.path.clone(), fmdl_bytes),
            (mtl.path.clone(), mtl_bytes),
        ]);
        let mut findings = Vec::new();

        let contents = face_contents(&folder, &[], 714, &ctx, &mut files, &mut findings)
            .ok()
            .expect("the face compiles");

        // The material sets packed are the face's own: the converted FMDL's `body.mtl` and
        // the `face_neck` dummy's; the linked shared face's own `body.mtl` of the same stem
        // is not packed beside it.
        let mtls: Vec<&str> = contents
            .keys()
            .filter(|name| name.ends_with(".mtl"))
            .map(String::as_str)
            .collect();
        assert_eq!(mtls, ["body.mtl", "dummy.mtl"]);
        let set = MaterialSet::read(&contents["body.mtl"]).unwrap();
        assert_eq!(paths(&set), Vec::<String>::new());
    }

    #[test]
    fn a_name_the_package_holds_in_another_letter_case_is_two_files_of_one_name() {
        let mut contents = PackageFiles::new();
        assert!(
            insert(
                &mut contents,
                ModelPackage::Face,
                "face_high.mtl".to_owned(),
                Vec::new(),
            )
            .is_ok()
        );
        let failure = insert(
            &mut contents,
            ModelPackage::Face,
            "Face_High.mtl".to_owned(),
            Vec::new(),
        )
        .unwrap_err();
        assert_eq!(failure.code, Code::FolderPackFailed);
        assert_eq!(
            failure.context,
            [(
                "error",
                format!(
                    "two files of the {} are packed as Face_High.mtl",
                    ModelPackage::Face.name()
                )
            )]
        );
        let names: Vec<&str> = contents.keys().map(String::as_str).collect();
        assert_eq!(names, ["face_high.mtl"]);
    }
}

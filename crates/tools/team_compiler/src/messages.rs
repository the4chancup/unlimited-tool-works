//! The Compiler's message catalog (`spec/team_compiler/messages.md` "Catalog"): each code's
//! severity, its member-facing `when`/`effect` for the help's generated Messages topic (started
//! as the spec's catalog cells and worded for members; the spec's table stays the design
//! record, dispositions, context fields and the why), and the mapping of the structure pass's
//! issues and the tool's own findings to `Message`s. The console prints the code with its
//! context fields.

use std::borrow::Cow;

use aesthetics_export::{IssueScope, ValidationIssue};
use studio_core::{CatalogRow, Disposition, ExportId, Message, MessageCode, Scope, Severity};

mod catalog;

use catalog::CATALOG;

/// The tool's id: its CLI subcommand, its settings section and the owner of its message codes.
pub(crate) const TOOL_ID: &str = "compiler";

/// The codes the tool reports itself, beside the structure pass's issues (whose codes are the
/// lib's strings): discovery, routing, identity, planning, processing and output findings.
/// What a finding leaves out, which can differ between a folder, `Common/` and `Collars/` and
/// between the games, is told in its row of `CATALOG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Code {
    /// An archive cannot be opened, or its listing is refused.
    ExportExtractFailed,
    /// The scan of the exports folder found no folder, `.zip` or `.7z`: nothing is checked or
    /// compiled.
    NoExportsFound,
    /// A `NO_USE` marker disables the export.
    ExportDisabled,
    /// A folder ending in `.upgrading` is the Export upgrader's staging folder an
    /// interrupted upgrade left, skipped at discovery.
    ExportUpgradeUnfinished,
    /// The export's team, or the referees, as identified.
    ExportIdentified,
    /// A balls export, which the Balls compiler owns.
    ExportBallsSkipped,
    /// More than one non-disabled refs export in the run.
    MultipleRefExports,
    /// Two or more exports resolve to one team: every one of them is skipped, since the
    /// compiler cannot tell which one is meant.
    DuplicateAestheticsExport,
    /// The export's first word names no teams-list row.
    TeamNameUnknown,
    /// A line of a kit's or the root `colors.txt` that does not hold exactly one color, or a
    /// valid color past the file's capacity (two for a kit, four for the team); the line is
    /// skipped.
    ColorEntryInvalid,
    /// A team export without a root `colors.txt`: its team keeps the colors `TeamColor.bin`
    /// had.
    TeamColorsMissing,
    /// A `Full` export's kit without `config.toml` gets the template config; a `Midcup`
    /// one's only where the slot has no installed config (the installed one kept otherwise).
    KitConfigGenerated,
    /// A kit's `config.toml` that is not UTF-8 text or that `kit_config` refuses (not TOML, a
    /// value of the wrong type, a number below 0 or above 255, a text value its key does not
    /// accept, a key or table the format does not define); the kit is left out. A value past
    /// its packed field's maximum is no such refusal (`KitConfigVersionClamped`).
    KitConfigInvalid,
    /// A value of a kit's `config.toml` past its packed field's maximum (the same on every
    /// version), or a shirt pattern PES 15 has none for; it is clamped when the config is
    /// emitted.
    KitConfigVersionClamped,
    /// A sleeve or fit option of a kit's `config.toml` that its shirt model does not take
    /// (cut-out short sleeves, undershirt-only long sleeves, the tight fit on a model other than
    /// 144 or 160); the config is emitted as written, the game ignoring the option.
    KitConfigOptionIgnored,
    /// The team's kit-FPC status is On and a kit config lacks the FPC values: one the export
    /// supplies, or the installed one that a `Midcup` export supplies none for.
    KitConfigFpcAdjusted,
    /// The team's kit-FPC status is On and a kit its `UniColor.bin` record holds, which a
    /// `Midcup` export does not, has no installed config or one that does not decode: the slot
    /// is left alone, and the team needs a kit export for it.
    KitConfigFpcUnpatched,
    /// A `Midcup` export has a collar and a kit its `UniColor.bin` record holds, which the
    /// export does not, has no installed config or one that does not decode, and
    /// `KitConfigFpcUnpatched` has not named the slot: the slot keeps its own collar, and the
    /// team needs a kit export for it.
    KitConfigCollarUnpatched,
    /// A `Full` export's kit whose effective textures lack `kit.dds` (an empty folder
    /// included): the bundled checkerboard stands in as its main texture; a `Midcup` kit
    /// keeps the installed ones.
    KitPlaceholder,
    /// A kit's effective textures hold one the target does not read: the other engine's map (a
    /// `kit_mask` on a Fox target, a `kit_srm` on a pre-Fox one) or a `kit_*` file no version
    /// has (`kit_spec`). The file is not emitted.
    KitTextureNotUsed,
    /// A `Full` export's kit whose `colors.txt` is missing or gives fewer than two valid
    /// colors: its menu colors are taken from its main texture. A `Midcup` one keeps the
    /// installed `UniColor.bin` entry.
    KitColorsDerived,
    /// A `Full` export's kit with neither two valid colors in its `colors.txt` nor a main
    /// texture to take them from: it has no main texture (a placeholder kit), or the shirt on
    /// that texture has no opaque pixel. Magenta and black are written as its menu colors; a
    /// `Midcup` one keeps the installed `UniColor.bin` entry.
    KitColorsMissing,
    /// A kit whose layout marker names the other engine than the target's: the sock islands
    /// of its main texture, and of the mask or srm the target reads, are re-laid out to the
    /// target's layout.
    KitLayoutConverted,
    /// A `Collars/` file whose name is not `collar_<ID>`, or whose ID is no stock collar of the
    /// target version that a kit config can name; the file is left out.
    CollarIdInvalid,
    /// A second collar of one export, which keeps one, or a `Collars/` file replacing a collar
    /// that another export or the compiler (105, FPC's) has taken; the file is left out.
    CollarIdConflict,
    /// A non-square logo source was made square; names the file and the mode applied (`fit`
    /// for an untagged file, or its tag).
    LogoFitApplied,
    /// A logo source whose side the mode maps onto the target is under its largest target
    /// (512 pixels for the main file, 128 for the small one): it is emitted upscaled.
    LogoUpscaled,
    /// More shared boots folders take an id than the team's block has; the export is skipped.
    BootsIdPoolExhausted,
    /// More shared gloves folders take an id than the team's block has; the export is skipped.
    GlovesIdPoolExhausted,
    /// A `Midcup` export holding shared boots or gloves folders, and no CPK the working
    /// bins' walk reads records the team's shared IDs: its folders are numbered
    /// alphabetically, as a `Full` export's, and may take IDs the main CPK gives other
    /// folders.
    SharedIdsUnrecorded,
    /// A slot with a portrait in its player folder and one in `Portraits/` whose bytes differ:
    /// the export is skipped, since the compiler cannot tell which one the manager means.
    PortraitConflict,
    /// A player's link makes the shared folder's models parts of his own package
    /// (`roles::link_combines`).
    LinkCombined,
    /// A player's `settings.toml` that is not UTF-8 text or does not parse as the settings
    /// schema; the file is ignored and the folder's models still compile.
    SettingsTomlInvalid,
    /// A player's `ingame_face.toml` that is not UTF-8 text or does not parse as the in-game
    /// face file; its keys are ignored, the file still marks the in-game face, and the patch
    /// holds back the player's whole look, so the save keeps the one it has.
    IngameFaceTomlInvalid,
    /// A player's `settings.toml` sets `boots_id` or `gloves_id` for a category whose ID the
    /// compiler assigns, from the folder's standalone models or a link file: the
    /// compiler-assigned ID wins and the key is ignored.
    SettingsModelIdConflict,
    /// A player's `settings.toml` or `ingame_face.toml` value inside its key's widest range but outside the compile
    /// target's (`PlayerSettings::narrow_to`): the key's default is written in its place (a face
    /// type 0, a motion the template's value, `light` for a skin colour the version lacks).
    SettingsValueOutOfRange,
    /// A kept player folder of a `write_names` export, mapped to more than one player, whose
    /// `settings.toml` gives `name` or `shirt_name`: the name, when its check passes, goes to
    /// every player the folder maps.
    SettingsTomlNameShared,
    /// A `write_names` export's `name` or `shirt_name` string that does not fit the target
    /// version's field or character set (context: the key): the name is not written.
    SettingsNameInvalid,
    /// A player's `settings.toml` sets a strip key or the skin color the folder's `fpc_on` or
    /// `fpc_off` marker's preset also sets, to another value: the preset wins.
    FpcStripConflict,
    /// `libs/fpc`'s rule on a player whose folder carries `fpc_on`: inners worn under a hidden
    /// body break the hiding (the lib's Error, a Warning here, since a Studio Error would drop
    /// the folder).
    FpcInnersBreakHiding,
    /// `libs/fpc`'s rule on a player whose folder carries `fpc_on`: undershorts worn under a
    /// hidden body break the hiding (the lib's Error, a Warning here).
    FpcUndershortsBreakHiding,
    /// `libs/fpc`'s rule on a player whose folder carries `fpc_on`: wrist or ankle taping
    /// selectively shows body pieces, which some custom setups want.
    FpcTapingShowsPieces,
    /// `libs/fpc`'s rule on any player: the gloves checkbox on with gloves ID 0 gives winter
    /// gloves in winter conditions (a `Midcup` player whose gloves keep the installed row is
    /// not checked).
    FpcGlovesCheckboxWinterGloves,
    /// A Fox model whose name has no recognized suffix: it is face content, a part of the
    /// `fcl_hair.fmdl` merge.
    FmdlFclHairFallback,
    /// A model `FmdlFclHairFallback` reports whose name says boots, gloves or hands before its end
    /// (context: `file`, and `rename`, a name of that type).
    ModelNameTypeMisplaced,
    /// Several models of a package resolve to one allowed name and were merged into one FMDL.
    FmdlMerged,
    /// Pre-Fox: several boots models were merged into one `boots.model` and its `.mtl`.
    ModelMerged,
    /// Pre-Fox: merged parts' `.model` headers carry different `flags`, a field of unknown
    /// meaning, so the merge has no rule to combine them; what the task makes is left out
    /// (`processing::dropped_unit`).
    ModelMergeFlagsConflict,
    /// A face model's vertices carry hand-skeleton (`skh_`) weights: its hands were cut off at
    /// the wrist into the player's gloves (the hand auto-split). On Fox this is also done to a
    /// `.model` named as gloves that holds more than hands, whose rest went to the player's face.
    ModelHandSplit,
    /// Two merged parts define a material of one name differently; what the task makes is left
    /// out (`processing::dropped_unit`).
    MergeMaterialConflict,
    /// Merged parts disagree on their skeleton (a bone, or their paired `.skl` files), or the
    /// `.skl` beside a `.model` converted for Fox is not the skeleton the conversion writes;
    /// what the task makes is left out (`processing::dropped_unit`).
    SklMergeConflict,
    /// A `.skl` paired with a `face_high`, `hair_high` or `oral` model, which have no skeleton
    /// slot on Fox; the file is ignored. The skeleton a conversion writes for a model of such a
    /// role, or of a glove, is dropped with no finding: the member authored no file.
    SklNoSlot,
    /// A face file in a folder that gives no face, so there is none for it to shape and it is
    /// not read: a `face_diff.bin` or `face_diff.xml`, on PES 18-21 a `fcl_hair_sim.fclo`, and
    /// on PES 15-17 a `face.xml`. The folder is a player's with no face model, or with
    /// `ingame_face.toml` or a `.copy` link, a shared face folder with no face model, or a
    /// shared boots or gloves folder, whose `face.xml` gets `XmlIgnoredShared` instead.
    FaceFileNotUsed,
    /// A file a model folder admits that no package reads, planning giving it no role (a
    /// `.skl` pairing no model, a `.common` link to a kind
    /// no role takes), a `Common/` file of a kind no task reads, or a refs export's kit,
    /// logo, portrait, collar or root `colors.txt`: the file is not read.
    FileNotUsed,
    /// A shared boots or gloves folder a mapped player links plainly holds no model of its
    /// kind: it has nothing to load, so it takes no ID and gets no task, and that player wears
    /// the game's own.
    SharedFolderNoModel,
    /// A folder's texture variant set (`pants_kit1`, `pants_kit3`), or on PES 2015 to 2017 a
    /// model set of its own that its face's `face.xml` lists, has no variant for a kit number the
    /// export defines and no `kitF` fallback, nor on PES 2018 to 2021 a texture of the reference's
    /// own name (`pants_kitN`): the lowest variant serves it.
    KitVariantMissing,
    /// Per-kit model files (`pants_kit1.fmdl`, `pants_kit2.fmdl`) where the game reads no
    /// `face.xml` naming the set, so nothing switches models with the kit: on a Fox target, and on PES 2015 to
    /// 2017 in a shared boots or gloves folder and beside `ingame_face.toml` or a `.copy`
    /// link. The set's `kitF` is used, or its lowest variant when it has none; the others
    /// ignored. On a Fox target a set of `Common/` is reported on each folder whose link or
    /// `face.xml` names it.
    KitVariantModelLeftOut,
    /// PES 2015 to 2017: a per-kit model variant whose `.mtl` (the one its search finds, as a
    /// `face.xml` entry would name it, directory included) is not the one its set's entry
    /// names respelled for its kit number; the model is packed, and the game finds no `.mtl`
    /// for that kit.
    KitVariantMtlDiffers,
    /// A pre-Fox face holding a model none of whose `face.xml` entries is a `face_neck`: the
    /// bundled dummy model is listed last as the face's `face_neck` and packed with its `.mtl`.
    XmlFaceNeckAdded,
    /// PES 2015: a `face.xml` entry of type `uniform`, generated or in a member's own xml,
    /// written `uniform_sub` instead (`face_xml::version_type`).
    XmlUniformPes15,
    /// A face's `face_diff.xml` that is not base64 text or a `<dif>` holding it, on PES 2015 to
    /// 2017 a `<dif>` of a
    /// member's own `face.xml` that holds no valid base64 text, or a face diff (decoded, or a
    /// `face_diff.bin`) without the magic `FACE` or shorter than its header gives; the folder
    /// holding it is left out.
    FaceDiffInvalid,
    /// A folder gives its face diff twice: it holds both `face_diff.bin` and `face_diff.xml`,
    /// or on PES 2015 to 2017 its own `face.xml` holds a `<dif>` beside a `face_diff.xml` (a
    /// `<dif>` beside a `face_diff.bin` is no conflict, since each game reads its own); the folder is left
    /// out.
    XmlDifConflict,
    /// A player folder's or a shared face folder's own `face.xml` that is not UTF-8 text or not
    /// well-formed XML (the error names the line and column); the folder is left out.
    XmlBroken,
    /// PES 2015 to 2017: a texture a `.mtl` names for a material one of its models' meshes
    /// uses, which nobody supplies: not in the folder, and for a path into the team's Common
    /// folder neither in the export's `Common/` nor in an installed CPK loaded before the
    /// run's. A Warning that keeps the folder: the game plays faces with such a miss.
    MtlTextureNotFound,
    /// PES 2015 to 2017: a texture nobody supplies that only `.mtl` materials no mesh uses
    /// name; the game never loads it, so nothing is left out.
    MtlTextureUnusedMissing,
    /// A `.mtl` sampler `path` below the uniform Common folder (`team_common_folder/`
    /// its team's Common written short) naming a folder there other than `team_folder`,
    /// the team's Common: a team ID,
    /// `XXX` or another team's name; or a folder after `common_folder/`, `team_folder`
    /// included; or one starting `common/`, a CPK's root folder, which
    /// no reference names; `xml_common_path_invalid`'s rule for a `.mtl`, on every
    /// target since the spelling is the export's.
    MtlCommonPathInvalid,
    /// A member's own `face.xml` whose root element is not `<config>`; the folder is left out.
    XmlRootTagInvalid,
    /// A `<model>` of a member's own `face.xml` without a `type`; the folder is left out.
    XmlModelTypeMissing,
    /// A `<model>` of a member's own `face.xml` without a `path`; the folder is left out.
    XmlModelPathMissing,
    /// A `path` or `material` of a member's own `face.xml` naming, by `./` or by the
    /// uniform Common folder, a file the export does not hold; the folder is left out.
    XmlModelNotFound,
    /// A `.model` that no `.mtl` is found for; the folder is left out.
    ModelMtlNotFound,
    /// A `path` or `material` of a member's own `face.xml` below the uniform Common folder
    /// (`team_common_folder/` its team's Common written short) naming a folder there
    /// other than `team_folder`,
    /// the team's Common, or a folder after `common_folder/`, `team_folder` included, or
    /// spelled `common/`, a CPK's root folder, which no reference
    /// names; a file directly below `common_folder/` is the game's own
    /// (`xml_path_unchecked`). The folder is left out.
    XmlCommonPathInvalid,
    /// PES 2016: a model of a member's own `face.xml` whose file name starts with none of
    /// `face_high_`, `hair_high_`, `oral_`, which that game needs to load it; the folder is
    /// left out.
    XmlOralPrefixMissing,
    /// PES 2015 to 2017: a child of a member's own `face.xml`'s `<config>` other than `<model>`
    /// and `<dif>`: the
    /// compiler cannot vouch for it, and keeps it as written.
    XmlElementUnknown,
    /// PES 2015 to 2017: a `<model>` attribute of a member's own `face.xml` other than `level`,
    /// `type`, `path`, `material` and `ratio`: kept as written.
    XmlAttributeUnknown,
    /// PES 2015 to 2017: a `type` of a member's own `face.xml` that the compiler does not know
    /// (`face_xml::is_known_type`): kept as written.
    XmlTypeUnknown,
    /// A `level` other than 0 in a member's own `face.xml`: the model's level of detail, uncommon
    /// but known to work. PES 2015 to 2017: kept as written. PES 2018 to 2021: on a `.model` of
    /// the folder that only such entries name, which is not compiled (`deep::follow_xmls`).
    XmlLevelLod,
    /// PES 2015 to 2017: a `ratio` of a member's own `face.xml` that is not a number: kept as
    /// written.
    XmlRatioInvalid,
    /// PES 2015 to 2017: a `path` or `material` of a member's own `face.xml` in a form the
    /// compiler cannot resolve (a face Common path, any other game path): not checked to exist.
    XmlPathUnchecked,
    /// PES 2015 to 2017: a member's own `face.xml` with more than one `face_neck` entry: kept as
    /// written.
    XmlFaceNeckMultiple,
    /// A `.model` in a folder with its own `face.xml` that no entry lists: it is not in the
    /// game.
    XmlModelUnlisted,
    /// PES 2018 to 2021: a folder's own `face.xml` that chooses nothing (`deep::follow_xmls`): its
    /// folder has no `.model` to compile, is a shared boots or gloves one, or is a player's who
    /// gets no face folder. It is ignored, and the folder's models compile as without it.
    XmlIgnoredFox,
    /// PES 2015 to 2017: a shared boots or gloves folder's own `face.xml`, whose output (one
    /// model, a `glove.xml`) no face xml drives: it is ignored and not checked, and the
    /// folder's models are read as without it.
    XmlIgnoredShared,
    /// PES 2015 to 2017: a player folder holding its own `face.xml` links a shared face
    /// folder, whether or not that folder holds one: a face takes one xml, and the player's
    /// folder is left out.
    XmlSharedFaceConflict,
    /// Two shared folders a player combines, of different packages, hold textures at one
    /// path below them, case and extension aside, with different bytes; the player folder
    /// is left out. The player's own copy at that path wins over either
    /// (`SharedTextureOverridden`).
    SharedTextureConflict,
    /// A texture path the player's own folder holds, as a texture or as a texture `.common`
    /// link standing there, that a shared folder he combines also holds, the two copies
    /// differing or his a link: his is the one every model of his names, and the shared
    /// folder's copy is left out.
    SharedTextureOverridden,
    /// A texture with a side under 4 pixels, smaller than one block. The texture is discarded
    /// with what depends on it: the model folder, the kit, the portrait; in `Common/`, the file
    /// alone.
    TextureTooSmall,
    /// A portrait with a side that is not a power of two (any target), or a mipmapped
    /// texture on PES 2018 to 2021 with neither side one; discarded the same way.
    TextureNotPow2,
    /// PES 2015 to 2017: a texture the compile block-compresses with a side that is not a
    /// multiple of 4, which those games cannot create at such a size; discarded the same way,
    /// whatever `pass_through` says.
    TextureNotDiv4,
    /// PES 2015 to 2017: a kit's main texture (`kit`, its own or inherited from `all/`)
    /// wider or taller than 2048 pixels, or with a side that is not a power of two; the kit
    /// is left out.
    KitTextureTooBig,
    /// A texture whose bytes open with another accepted format's signature than its
    /// extension's (renamed, not resaved); discarded the same way.
    TextureTypeMismatch,
    /// A texture whose header cannot be read as the format its name declares, and whose bytes
    /// open with no other accepted format's signature (not a texture, or one whose header is
    /// damaged or cut short); discarded the same way.
    TextureUnreadable,
    /// A texture in a codec, or a DDS of a kind (a signed block format, a volume, an array, a
    /// paletted DDS, an incomplete cube map), `dds_convert` cannot convert in-process;
    /// discarded the same way.
    TextureCodecUnsupported,
    /// A file that gives a texture's smaller mip levels names level 0, which is the texture
    /// itself, or a range that ends before it starts; or a texture's name ends in a
    /// malformed `_mips_alpha` list, or a well-formed one on a normal map. The file is left
    /// out, as for `texture_too_small`.
    TextureMipInvalid,
    /// Two files give the same mip level of one texture; the texture is left out, as for
    /// `texture_too_small`.
    TextureMipOverlap,
    /// A file gives mip levels past a texture's smallest one, or a `_mips_alpha` list holds
    /// more values than the levels the texture is written with; those levels or values are
    /// ignored, and the rest are used.
    TextureMipLevelMissing,
    /// A DDS portrait under a DX10 extension header went out under the header
    /// `ftex::dds::header_bytes` writes for its format (the legacy one for BC1, BC2, BC3 and
    /// BGRA8, an sRGB DXGI id as its UNORM twin), its pixel data unchanged: the game crashed on
    /// such a portrait.
    PortraitHeaderRewritten,
    /// A native sampler of the source engine's material table the target engine does not
    /// carry, dropped from a converted model's material (the conversion's form of the glTF
    /// role the target has no sampler for).
    MaterialTextureUnused,
    /// A used bone that the target PES version's skeleton lacks, or whose name is another bone's
    /// there, had its weights transferred to the bone the fold table names, in a model converted
    /// for the target.
    BoneFoldedForVersion,
    /// A converted model's bind pose was re-bound from its source version's skeleton to the
    /// target's (bones moved more than tolerance), or a model without bones was bound to the
    /// target's head bone (`face_xml::HEAD_TYPE`).
    SkeletonRetargeted,
    /// Neither the `.skl` paired with a converted FMDL nor PES 21's skeleton tables know one of
    /// its bones, so the bone's bind matrix is the identity: the mesh it skins sits where the
    /// identity puts it.
    BoneMatrixUnknown,
    /// A converted mesh's vertex weighted a bone slot past the mesh's bone group: the slot was
    /// zeroed and the vertex's weights renormalized, so it skins differently.
    BoneSlotDropped,
    /// A used bone the target version lacks, with no fold-table entry, was folded onto the
    /// nearest target body bone by rest position: a guess.
    BoneFoldedByPosition,
    /// No shader rule named a converted material's shader, so its family, and the target
    /// shader, is the closest fit: the material may render differently.
    MaterialFamilyApproximated,
    /// Meshes of one FMDL material instance carried different flags, so the instance became
    /// two materials of the converted model.
    MaterialSplitByFlags,
    /// A native parameter of the source engine's material table the target shader does not
    /// carry, dropped from a converted model's material.
    MaterialParameterDropped,
    /// A `.mtl` sampler name with no stored settings table, written with the default sampler
    /// settings in the converted model.
    SamplerSettingsDefaulted,
    /// A converted mesh's bitangents, which an FMDL has no attribute for: the game derives
    /// them.
    VertexBitangentsDropped,
    /// A shaded or metal material with no normal or specular map got the game's dummy texture
    /// for the sampler a Fox model requires.
    DummyTextureAdded,
    /// A non-default field the target format has no home for, dropped with nothing the game
    /// would show (an FMDL's redundant local-space bone matrices, a `.skl` parent the FMDL's
    /// wins over, a normal or tangent `w` a `.model` cannot carry, a `.model` field).
    NativeFieldDropped,
    /// The Fox mesh flag a `.mtl` cannot express, `no_shadow_cast`, dropped: the mesh casts a
    /// shadow where the source did not. (A hidden mesh, `invisible`, is left out of the
    /// `.model` with no finding.)
    MeshFlagsDropped,
    /// Every mesh of a Fox model converted for PES 15-17 is hidden (`invisible`), so the game
    /// drew nothing of it on Fox and the output holds nothing of it: no `.model`, no `.mtl`,
    /// nothing naming it, the folder's other models standing (a blank head's `oral.fmdl`, a
    /// one-sided gloves folder's other side). Context: `file`, the model, or the `.common` link
    /// naming it, with `model` the link's Common model.
    ModelHiddenDropped,
    /// An unskinned mesh was weighted to the `static` bone an FMDL needs.
    StaticBoneAdded,
    /// A converted mesh's vertices carried a weight above 1, clamped to the FMDL weight's
    /// maximum.
    WeightClamped,
    /// A vertexless mesh's bone group was written empty: it skins nothing.
    EmptyMeshBoneGroupDropped,
    /// A player folder's glTF model (`.glb` or `.gltf`) is its stem's selected representation,
    /// no model of the target's own format of its stem beside it, and the compiler does not
    /// read glTF yet: planning leaves the folder out, never compiling the other engine's
    /// `.model` or `.fmdl` beside it instead. A shared folder's is reported on each player
    /// folder linking it. A `Collars/` glTF is the exception:
    /// validation reports it whatever stands beside it, a model of its name included, in
    /// `check` and `compile` alike. The rest are reported by `compile`
    /// alone, before the folder's tasks are made, so `pass_through` does not apply.
    ModelGltfUnsupported,
    /// A model the compiler must convert (an FMDL for PES 15-17, a `.model` for PES 18-21, or a
    /// model to hand auto-split) cannot be read, converted or written back, or its
    /// converted form trips an Error of its format's check (the rule's code is the error); what
    /// the task makes is left out (`processing::dropped_unit`).
    ModelConversionFailed,
    /// A model has a vertex more than 5000 units from the origin, which lags the game for the
    /// whole matchday; it is left out whatever `pass_through` says. Found on a source by the
    /// deep pass, and on a converted model's target form by its task.
    VertexTooFarFromOrigin,
    /// A model file (`.fmdl` or `.model`) that does not parse; it is left out whatever
    /// `pass_through` says, since it cannot be processed.
    ModelBroken,
    /// A `.mtl` that does not parse; it is left out whatever `pass_through` says.
    MtlBroken,
    /// A `Common/` model another representation of its stem beats, which the deep pass does not
    /// read, when the pass drops the winner: the file is left out with it, so planning never
    /// selects a file the pass did not check.
    CommonModelBeatenDropped,
    /// A texture one of a Fox model's meshes uses that nothing supplies: not
    /// the folder nor a `./` path's, and for a path into the team's Common
    /// output neither the export's `Common/` nor an installed CPK loaded
    /// before the run's; the same finding when the installed CPKs cannot be
    /// looked in. The package is kept (`model`, `texture`).
    FmdlTextureNotFound,
    /// A texture path one of a Fox model's meshes names in the game's kit texture folder,
    /// kept unchanged: the modded exe swaps the kit textures per match, so a fixed file
    /// there is not the kit the player wears.
    FmdlTextureKitPath,
    /// An FMDL texture directory below the game's Fox common directory
    /// (`/Assets/pes16/model/character/common/`) naming a folder there other than
    /// `team_folder`, the team's Common, or the game's own `sourceimages/`: `000`, the
    /// community's template placeholder, a team ID, `XXX` or a team's name; or written
    /// short, a directory with anything after `common_folder/` or one starting
    /// `common/` (the short forms themselves, `team_common_folder/<sub>` and
    /// `common_folder/`, are admitted). Every entry
    /// of the texture table is checked, a `dummy_` stem's included. `export-upgrader upgrade`
    /// respells an old FMDL.
    FmdlCommonPathInvalid,
    /// A texture an export's model names by the kit stand-in's old spelling, the game's:
    /// a stem that, folded, is `dummy_kit` or `dummy_gk_kit`, alone or followed by `_`
    /// and anything (`dummy_kit_srm`, `Dummy_GK_Kit`), in an FMDL texture entry or a
    /// `.mtl` sampler path, whatever its directory. The Studio format writes the
    /// stand-in `team_kit` (`team_gk_kit` for a keeper's), which the compiler writes
    /// back in the game's spelling; the old one is refused so that files spelled in it
    /// do not live on. The game's own `dummy_nrm`, `dummy_srm` and `dummy_bsm`, and any
    /// other `dummy_` stem, are none. Every entry is checked, a mesh-unused one's
    /// included. `export-upgrader upgrade` respells it (`model`, an FMDL,
    /// or `file`, a `.mtl`; `texture`, the path as written).
    DummyKitNameOld,
    /// A legacy kit token, the old export format's kit magic (`u0`, three ASCII letters or
    /// digits, `p` or `g` and a digit, in that letter case: `kit6_u0827p0.dds`,
    /// `Common/u0XXXp1/`), in a file or folder name below a player, Boots or Gloves folder or
    /// in `Common/`, or in a path a model, `.mtl` or `face.xml` there names: the match
    /// `aesthetics_export::legacy_kit_tokens` makes, where the Export upgrader respells it.
    /// The Studio format spells it `kit1` to `kit9`, `kitN` or `kitF` (`gk_kit…` for a
    /// keeper's). A name is reported once, on the outermost file or folder holding it
    /// (`path`); a path once per file and distinct path (`file`, `reference`).
    KitTokenOld,
    /// A file a task reads cannot be read from its export; what the task makes is left out
    /// (`processing::dropped_unit`).
    SourceReadFailed,
    /// A task could not build its entries; what it makes is left out
    /// (`processing::dropped_unit`).
    FolderPackFailed,
    /// The PES folder has no `download/DpFileList.bin`, so every bin is built on its bundled
    /// base: an Error when the run deploys, a Warning when it deploys nothing.
    DpfilelistMissing,
    /// The installed `DpFileList.bin`, a CPK it lists or a bin in that CPK cannot be read; the
    /// run stops before any export is read, the previous CPK kept.
    InstalledBinUnreadable,
    /// The installed CPK a working bin was taken from, or `bundled` for the bundled base.
    BinSource,
    /// The data directory's `templates/` folder, or a file in it, cannot be read, or a bin there
    /// does not parse; the run, a compile or a `DpFileList.bin` upgrade, stops before it reads or
    /// writes anything else.
    TemplateOverrideUnreadable,
    /// A file of the data directory's `templates/` folder replaces the embedded resource of
    /// its name for the run.
    TemplateOverrideActive,
    /// The `TeamColor.bin` or `UniColor.bin` the run built on held records whose header was
    /// not their position's; the headers are rewritten, the records' colors kept.
    BinHeaderRepaired,
    /// A task's entry or a bin at the path of a file of the `overrides/` folder: the override
    /// wins and the entry is left out.
    DuplicatePath,
    /// The CPK could not be written; the run's staging is discarded.
    CpkWriteFailed,
    /// The written CPKs or loose tree could not be put in place; the run's staging is
    /// discarded. The previous CPKs stay; a loose tree may be left partly replaced.
    OutputCommitFailed,
    /// The run's `aesthetics_patch.toml` was written to the output folder (context: the
    /// path and the team ids it covers).
    PatchWritten,
    /// The `aesthetics_patch.toml` could not be written or moved aside; the run is aborted
    /// (`AbortRun`) and a deployment rolled back, while CPKs promoted to the output folder and
    /// a loose tree in `livecpk/` or `test_output/` stay (context: `path`, `error`).
    PatchWriteFailed,
    /// `savefile_path = auto` resolved a savefile under Documents\KONAMI (context: the path,
    /// `candidates` how many there were; the newest is used).
    SavefileAutodetected,
    /// The patch holds entries but no savefile is configured or found (context: `patch`,
    /// `path` when a configured path names nothing, and `command`, the save editor's
    /// `apply-patch` for applying it by hand); the patch is the run's only savefile output.
    SavefileMissing,
    /// Savefile changes pending, the compile target's PES running, the file written that
    /// version's own save (`is_game_save`), and the member did not say to write it: on the
    /// command line `compile` was not given `--edit-mode-closed` (context: `path`, `version`,
    /// `flag`), in the window the question was not answered with Update save (context: `path`,
    /// `version`). A PES of another version does not count. The game can write the save it holds
    /// over this one when the member leaves Edit mode. The next compile that is told to write
    /// it, or made with PES closed, applies the changes.
    SavefileSkippedPesRunning,
    /// The savefile could not be updated: the patch's `apply` refused it, or `EditFile`
    /// could not write it back (context: `path`, `error`); Fatal (`AbortRun`) after a
    /// deployment, which is rolled back (context: `output` too, the output folder its CPKs go
    /// to), an Error in sideload mode.
    SavefileWriteFailed,
    /// The configured or found savefile cannot be read, or its version is not the compile
    /// target's (context: `path`, `error` or `version`); the save is not modified. Fatal
    /// (`AbortRun`) before any export is read, or after a deployment, which is rolled back
    /// (context: `output` too, the output folder its CPKs go to), when the save changed during
    /// the compile; an Error in sideload mode.
    SavefileInvalid,
    /// The patch was applied to the local savefile and the savefile replaced, the previous
    /// file kept as `.bak` (context: `path`, the team ids applied).
    SavefileWritten,
    /// The patch wrote other values over some that were changed in the savefile since an earlier
    /// compile wrote it (context: `players` who lost one, the first ten named and the rest
    /// counted, and `backup`, the `.bak` that still holds their changes).
    SavefileEditsOverwritten,
    /// A team of the patch is not in the savefile (context: `team`); its entries are not
    /// applied, the rest is.
    SavefileTeamMissing,
    /// A player of the patch is not in the savefile, his team being there (context: the
    /// player id); his entries are not applied, the rest is.
    SavefilePlayerMissing,
    /// `--no-deploy`: the CPK was promoted to the output folder instead of installed.
    DeploySkippedByFlag,
    /// A run that deploys, whose `pes_folder_path` is not a folder (no PES installed, or the
    /// setting is wrong): the CPK goes to the output folder.
    PesFolderNotFound,
    /// The PES folder holds no exe of the target version: `pes_version` or `pes_folder_path`
    /// may name the wrong game. The run still deploys.
    PesVersionMismatch,
    /// The installed `DpFileList.bin` lists the run's CPK but is not the official list: entries
    /// missing, entries the official list lacks, or another order. The run still deploys.
    DpfilelistNotOfficial,
    /// The installed `DpFileList.bin` names CPKs, other than the run's own, with no file in
    /// `download/`: the game then loads none of them. The run still deploys.
    DpfilelistCpkMissing,
    /// The installed `DpFileList.bin` does not list the run's CPK, which the official list
    /// names: an older list, so the game would not load it. The run stops at the preflight,
    /// before any export is read.
    DpfilelistOutdated,
    /// `upgrade-dpfl`: an old DLC's CPK renamed to an official name of its stem, so the game
    /// still loads it under the official list.
    DpfilelistCpkRenamed,
    /// `upgrade-dpfl`: the placeholder CPK written for an official entry with no file in
    /// `download/`, since the game loads none of the folder when a listed CPK is missing.
    DpfilelistPlaceholderWritten,
    /// `upgrade-dpfl`: the installed `DpFileList.bin` replaced by the official one, the old one
    /// kept as `DpFileList.bin.bak`.
    DpfilelistReplaced,
    /// `upgrade-dpfl`: an installed entry the official list lacks and that is not renamed, an
    /// empty placeholder aside: the game no longer loads it, and its file is left for the user
    /// to remove.
    DpfilelistCpkDropped,
    /// A dropped CPK the window's Upgrade DpFileList dialog deleted because the member ticked
    /// its box: the game would no longer load it. The command line never deletes.
    DpfilelistCpkDeleted,
    /// `upgrade-dpfl`: the installed list is the official one byte for byte and every CPK it
    /// names is in `download/`, so nothing is written.
    DpfilelistUpToDate,
    /// `upgrade-dpfl` without `--yes`: the findings before it are what `--yes` would do, and
    /// nothing was written.
    DpfilelistUpgradePlanned,
    /// The installed `DpFileList.bin` does not list the run's CPK, so the game would not load
    /// it: the run stops at the preflight, before any export is read.
    CpkNameUnlisted,
    /// Multi-CPK mode: a team does not fit the official list's teams slots left at
    /// `cpk_part_max_size`; the run is aborted and no part is written.
    CpkSlotsExhausted,
    /// Multi-CPK mode: one team's content is larger than `cpk_part_max_size` on its own, and a
    /// team is never split across parts; the run is aborted and no part is written.
    CpkTeamExceedsCap,
    /// A single CPK larger than `cpk_part_max_size`: the game loads it, but the cup DLC's
    /// repository cannot hold a file that large. The CPK is written whole.
    CpkSizeOverLimit,
    /// The old CPK in `download/` could not be replaced (PES is running): the CPK goes to the
    /// output folder.
    OldCpkLocked,
    /// `download/` cannot be written, needing administrator rights or on a full drive: the CPK
    /// goes to the output folder.
    DeployTargetUnwritable,
    /// The data directory's `overrides/` folder holds files, each put into the CPK at its path
    /// below the folder.
    OverridesActive,
    /// `teamnotes.txt` could not be written, or a previous one removed, in the output folder;
    /// the run's CPK stays in place.
    TeamnotesWriteFailed,
    /// A file a task read is gone, or its size or modified time is no longer what the
    /// export's listing gave (an archive: the archive file's); the run is aborted, its staging
    /// discarded.
    SourceChangedDuringRun,
    /// An ID typed into the grid's ID cell could not be written to the `teams_list_path`
    /// file: the setting is relative and there is no data folder, the file's folder takes
    /// no file, or the file cannot be read as a teams list. The file is unchanged.
    TeamsListReadOnly,
}

impl Code {
    /// Every code, for the catalog test: a variant missing here would make its first message
    /// panic in `severity`, so a new variant is added to this list too.
    #[cfg(test)]
    const ALL: [Code; 171] = [
        Code::ExportExtractFailed,
        Code::NoExportsFound,
        Code::ExportDisabled,
        Code::ExportUpgradeUnfinished,
        Code::ExportIdentified,
        Code::ExportBallsSkipped,
        Code::MultipleRefExports,
        Code::DuplicateAestheticsExport,
        Code::TeamNameUnknown,
        Code::ColorEntryInvalid,
        Code::TeamColorsMissing,
        Code::KitConfigGenerated,
        Code::KitConfigInvalid,
        Code::KitConfigVersionClamped,
        Code::KitConfigOptionIgnored,
        Code::KitConfigFpcAdjusted,
        Code::KitConfigFpcUnpatched,
        Code::KitConfigCollarUnpatched,
        Code::KitPlaceholder,
        Code::KitTextureNotUsed,
        Code::KitColorsDerived,
        Code::KitColorsMissing,
        Code::KitLayoutConverted,
        Code::CollarIdInvalid,
        Code::CollarIdConflict,
        Code::LogoFitApplied,
        Code::LogoUpscaled,
        Code::BootsIdPoolExhausted,
        Code::GlovesIdPoolExhausted,
        Code::SharedIdsUnrecorded,
        Code::PortraitConflict,
        Code::LinkCombined,
        Code::SettingsTomlInvalid,
        Code::IngameFaceTomlInvalid,
        Code::SettingsModelIdConflict,
        Code::SettingsValueOutOfRange,
        Code::SettingsTomlNameShared,
        Code::SettingsNameInvalid,
        Code::FpcStripConflict,
        Code::FpcInnersBreakHiding,
        Code::FpcUndershortsBreakHiding,
        Code::FpcTapingShowsPieces,
        Code::FpcGlovesCheckboxWinterGloves,
        Code::FmdlFclHairFallback,
        Code::ModelNameTypeMisplaced,
        Code::FmdlMerged,
        Code::ModelMerged,
        Code::ModelMergeFlagsConflict,
        Code::ModelHandSplit,
        Code::MergeMaterialConflict,
        Code::SklMergeConflict,
        Code::SklNoSlot,
        Code::FaceFileNotUsed,
        Code::FileNotUsed,
        Code::SharedFolderNoModel,
        Code::KitVariantMissing,
        Code::KitVariantModelLeftOut,
        Code::KitVariantMtlDiffers,
        Code::XmlFaceNeckAdded,
        Code::XmlUniformPes15,
        Code::FaceDiffInvalid,
        Code::XmlDifConflict,
        Code::XmlBroken,
        Code::MtlTextureNotFound,
        Code::MtlTextureUnusedMissing,
        Code::MtlCommonPathInvalid,
        Code::XmlRootTagInvalid,
        Code::XmlModelTypeMissing,
        Code::XmlModelPathMissing,
        Code::XmlModelNotFound,
        Code::ModelMtlNotFound,
        Code::XmlCommonPathInvalid,
        Code::XmlOralPrefixMissing,
        Code::XmlElementUnknown,
        Code::XmlAttributeUnknown,
        Code::XmlTypeUnknown,
        Code::XmlLevelLod,
        Code::XmlRatioInvalid,
        Code::XmlPathUnchecked,
        Code::XmlFaceNeckMultiple,
        Code::XmlModelUnlisted,
        Code::XmlIgnoredFox,
        Code::XmlIgnoredShared,
        Code::XmlSharedFaceConflict,
        Code::SharedTextureConflict,
        Code::SharedTextureOverridden,
        Code::TextureTooSmall,
        Code::TextureNotPow2,
        Code::TextureNotDiv4,
        Code::KitTextureTooBig,
        Code::TextureTypeMismatch,
        Code::TextureUnreadable,
        Code::TextureCodecUnsupported,
        Code::TextureMipInvalid,
        Code::TextureMipOverlap,
        Code::TextureMipLevelMissing,
        Code::PortraitHeaderRewritten,
        Code::MaterialTextureUnused,
        Code::BoneFoldedForVersion,
        Code::SkeletonRetargeted,
        Code::BoneMatrixUnknown,
        Code::BoneSlotDropped,
        Code::BoneFoldedByPosition,
        Code::MaterialFamilyApproximated,
        Code::MaterialSplitByFlags,
        Code::MaterialParameterDropped,
        Code::SamplerSettingsDefaulted,
        Code::VertexBitangentsDropped,
        Code::DummyTextureAdded,
        Code::NativeFieldDropped,
        Code::MeshFlagsDropped,
        Code::ModelHiddenDropped,
        Code::StaticBoneAdded,
        Code::WeightClamped,
        Code::EmptyMeshBoneGroupDropped,
        Code::ModelGltfUnsupported,
        Code::ModelConversionFailed,
        Code::VertexTooFarFromOrigin,
        Code::ModelBroken,
        Code::MtlBroken,
        Code::CommonModelBeatenDropped,
        Code::FmdlTextureNotFound,
        Code::FmdlTextureKitPath,
        Code::FmdlCommonPathInvalid,
        Code::DummyKitNameOld,
        Code::KitTokenOld,
        Code::SourceReadFailed,
        Code::FolderPackFailed,
        Code::DpfilelistMissing,
        Code::InstalledBinUnreadable,
        Code::BinSource,
        Code::TemplateOverrideUnreadable,
        Code::TemplateOverrideActive,
        Code::BinHeaderRepaired,
        Code::DuplicatePath,
        Code::CpkWriteFailed,
        Code::OutputCommitFailed,
        Code::PatchWritten,
        Code::PatchWriteFailed,
        Code::SavefileAutodetected,
        Code::SavefileMissing,
        Code::SavefileSkippedPesRunning,
        Code::SavefileWriteFailed,
        Code::SavefileInvalid,
        Code::SavefileWritten,
        Code::SavefileEditsOverwritten,
        Code::SavefileTeamMissing,
        Code::SavefilePlayerMissing,
        Code::DeploySkippedByFlag,
        Code::PesFolderNotFound,
        Code::PesVersionMismatch,
        Code::DpfilelistNotOfficial,
        Code::DpfilelistCpkMissing,
        Code::DpfilelistOutdated,
        Code::DpfilelistCpkRenamed,
        Code::DpfilelistPlaceholderWritten,
        Code::DpfilelistReplaced,
        Code::DpfilelistCpkDropped,
        Code::DpfilelistCpkDeleted,
        Code::DpfilelistUpToDate,
        Code::DpfilelistUpgradePlanned,
        Code::CpkNameUnlisted,
        Code::CpkSlotsExhausted,
        Code::CpkTeamExceedsCap,
        Code::CpkSizeOverLimit,
        Code::OldCpkLocked,
        Code::DeployTargetUnwritable,
        Code::OverridesActive,
        Code::TeamnotesWriteFailed,
        Code::SourceChangedDuringRun,
        Code::TeamsListReadOnly,
    ];

    /// The code as the catalog spells it, the stable id a message carries.
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Code::ExportExtractFailed => "export_extract_failed",
            Code::NoExportsFound => "no_exports_found",
            Code::ExportDisabled => "export_disabled",
            Code::ExportUpgradeUnfinished => "export_upgrade_unfinished",
            Code::ExportIdentified => "export_identified",
            Code::ExportBallsSkipped => "export_balls_skipped",
            Code::MultipleRefExports => "multiple_ref_exports",
            Code::DuplicateAestheticsExport => "duplicate_aesthetics_export",
            Code::TeamNameUnknown => "team_name_unknown",
            Code::ColorEntryInvalid => "color_entry_invalid",
            Code::TeamColorsMissing => "team_colors_missing",
            Code::KitConfigGenerated => "kit_config_generated",
            Code::KitConfigInvalid => "kit_config_invalid",
            Code::KitConfigVersionClamped => "kit_config_version_clamped",
            Code::KitConfigOptionIgnored => "kit_config_option_ignored",
            Code::KitConfigFpcAdjusted => "kit_config_fpc_adjusted",
            Code::KitConfigFpcUnpatched => "kit_config_fpc_unpatched",
            Code::KitConfigCollarUnpatched => "kit_config_collar_unpatched",
            Code::KitPlaceholder => "kit_placeholder",
            Code::KitTextureNotUsed => "kit_texture_not_used",
            Code::KitColorsDerived => "kit_colors_derived",
            Code::KitColorsMissing => "kit_colors_missing",
            Code::KitLayoutConverted => "kit_layout_converted",
            Code::CollarIdInvalid => "collar_id_invalid",
            Code::CollarIdConflict => "collar_id_conflict",
            Code::LogoFitApplied => "logo_fit_applied",
            Code::LogoUpscaled => "logo_upscaled",
            Code::BootsIdPoolExhausted => "boots_id_pool_exhausted",
            Code::GlovesIdPoolExhausted => "gloves_id_pool_exhausted",
            Code::SharedIdsUnrecorded => "shared_ids_unrecorded",
            Code::PortraitConflict => "portrait_conflict",
            Code::LinkCombined => "link_combined",
            Code::SettingsTomlInvalid => "settings_toml_invalid",
            Code::IngameFaceTomlInvalid => "ingame_face_toml_invalid",
            Code::SettingsModelIdConflict => "settings_model_id_conflict",
            Code::SettingsValueOutOfRange => "settings_value_out_of_range",
            Code::SettingsTomlNameShared => "settings_toml_name_shared",
            Code::SettingsNameInvalid => "settings_name_invalid",
            Code::FpcStripConflict => "fpc_strip_conflict",
            Code::FpcInnersBreakHiding => "fpc_inners_break_hiding",
            Code::FpcUndershortsBreakHiding => "fpc_undershorts_break_hiding",
            Code::FpcTapingShowsPieces => "fpc_taping_shows_pieces",
            Code::FpcGlovesCheckboxWinterGloves => "fpc_gloves_checkbox_winter_gloves",
            Code::FmdlFclHairFallback => "fmdl_fcl_hair_fallback",
            Code::ModelNameTypeMisplaced => "model_name_type_misplaced",
            Code::FmdlMerged => "fmdl_merged",
            Code::ModelMerged => "model_merged",
            Code::ModelMergeFlagsConflict => "model_merge_flags_conflict",
            Code::ModelHandSplit => "model_hand_split",
            Code::MergeMaterialConflict => "merge_material_conflict",
            Code::SklMergeConflict => "skl_merge_conflict",
            Code::SklNoSlot => "skl_no_slot",
            Code::FaceFileNotUsed => "face_file_not_used",
            Code::FileNotUsed => "file_not_used",
            Code::SharedFolderNoModel => "shared_folder_no_model",
            Code::KitVariantMissing => "kit_variant_missing",
            Code::KitVariantModelLeftOut => "kit_variant_model_left_out",
            Code::KitVariantMtlDiffers => "kit_variant_mtl_differs",
            Code::XmlFaceNeckAdded => "xml_face_neck_added",
            Code::XmlUniformPes15 => "xml_uniform_pes15",
            Code::FaceDiffInvalid => "face_diff_invalid",
            Code::XmlDifConflict => "xml_dif_conflict",
            Code::XmlBroken => "xml_broken",
            Code::MtlTextureNotFound => "mtl_texture_not_found",
            Code::MtlTextureUnusedMissing => "mtl_texture_unused_missing",
            Code::MtlCommonPathInvalid => "mtl_common_path_invalid",
            Code::XmlRootTagInvalid => "xml_root_tag_invalid",
            Code::XmlModelTypeMissing => "xml_model_type_missing",
            Code::XmlModelPathMissing => "xml_model_path_missing",
            Code::XmlModelNotFound => "xml_model_not_found",
            Code::ModelMtlNotFound => "model_mtl_not_found",
            Code::XmlCommonPathInvalid => "xml_common_path_invalid",
            Code::XmlOralPrefixMissing => "xml_oral_prefix_missing",
            Code::XmlElementUnknown => "xml_element_unknown",
            Code::XmlAttributeUnknown => "xml_attribute_unknown",
            Code::XmlTypeUnknown => "xml_type_unknown",
            Code::XmlLevelLod => "xml_level_lod",
            Code::XmlRatioInvalid => "xml_ratio_invalid",
            Code::XmlPathUnchecked => "xml_path_unchecked",
            Code::XmlFaceNeckMultiple => "xml_face_neck_multiple",
            Code::XmlModelUnlisted => "xml_model_unlisted",
            Code::XmlIgnoredFox => "xml_ignored_fox",
            Code::XmlIgnoredShared => "xml_ignored_shared",
            Code::XmlSharedFaceConflict => "xml_shared_face_conflict",
            Code::SharedTextureConflict => "shared_texture_conflict",
            Code::SharedTextureOverridden => "shared_texture_overridden",
            Code::TextureTooSmall => "texture_too_small",
            Code::TextureNotPow2 => "texture_not_pow2",
            Code::TextureNotDiv4 => "texture_not_div4",
            Code::KitTextureTooBig => "kit_texture_too_big",
            Code::TextureTypeMismatch => "texture_type_mismatch",
            Code::TextureUnreadable => "texture_unreadable",
            Code::TextureCodecUnsupported => "texture_codec_unsupported",
            Code::TextureMipInvalid => "texture_mip_invalid",
            Code::TextureMipOverlap => "texture_mip_overlap",
            Code::TextureMipLevelMissing => "texture_mip_level_missing",
            Code::PortraitHeaderRewritten => "portrait_header_rewritten",
            Code::MaterialTextureUnused => "material_texture_unused",
            Code::BoneFoldedForVersion => "bone_folded_for_version",
            Code::SkeletonRetargeted => "skeleton_retargeted",
            Code::BoneMatrixUnknown => "bone_matrix_unknown",
            Code::BoneSlotDropped => "bone_slot_dropped",
            Code::BoneFoldedByPosition => "bone_folded_by_position",
            Code::MaterialFamilyApproximated => "material_family_approximated",
            Code::MaterialSplitByFlags => "material_split_by_flags",
            Code::MaterialParameterDropped => "material_parameter_dropped",
            Code::SamplerSettingsDefaulted => "sampler_settings_defaulted",
            Code::VertexBitangentsDropped => "vertex_bitangents_dropped",
            Code::DummyTextureAdded => "dummy_texture_added",
            Code::NativeFieldDropped => "native_field_dropped",
            Code::MeshFlagsDropped => "mesh_flags_dropped",
            Code::ModelHiddenDropped => "model_hidden_dropped",
            Code::StaticBoneAdded => "static_bone_added",
            Code::WeightClamped => "weight_clamped",
            Code::EmptyMeshBoneGroupDropped => "empty_mesh_bone_group_dropped",
            Code::ModelGltfUnsupported => "model_gltf_unsupported",
            Code::ModelConversionFailed => "model_conversion_failed",
            Code::VertexTooFarFromOrigin => "vertex_too_far_from_origin",
            Code::ModelBroken => "model_broken",
            Code::MtlBroken => "mtl_broken",
            Code::CommonModelBeatenDropped => "common_model_beaten_dropped",
            Code::FmdlTextureNotFound => "fmdl_texture_not_found",
            Code::FmdlTextureKitPath => "fmdl_texture_kit_path",
            Code::FmdlCommonPathInvalid => "fmdl_common_path_invalid",
            Code::DummyKitNameOld => "dummy_kit_name_old",
            Code::KitTokenOld => "kit_token_old",
            Code::SourceReadFailed => "source_read_failed",
            Code::FolderPackFailed => "folder_pack_failed",
            Code::DpfilelistMissing => "dpfilelist_missing",
            Code::InstalledBinUnreadable => "installed_bin_unreadable",
            Code::BinSource => "bin_source",
            Code::TemplateOverrideUnreadable => "template_override_unreadable",
            Code::TemplateOverrideActive => "template_override_active",
            Code::BinHeaderRepaired => "bin_header_repaired",
            Code::DuplicatePath => "duplicate_path",
            Code::CpkWriteFailed => "cpk_write_failed",
            Code::OutputCommitFailed => "output_commit_failed",
            Code::PatchWritten => "patch_written",
            Code::PatchWriteFailed => "patch_write_failed",
            Code::SavefileAutodetected => "savefile_autodetected",
            Code::SavefileMissing => "savefile_missing",
            Code::SavefileSkippedPesRunning => "savefile_skipped_pes_running",
            Code::SavefileWriteFailed => "savefile_write_failed",
            Code::SavefileInvalid => "savefile_invalid",
            Code::SavefileWritten => "savefile_written",
            Code::SavefileEditsOverwritten => "savefile_edits_overwritten",
            Code::SavefileTeamMissing => "savefile_team_missing",
            Code::SavefilePlayerMissing => "savefile_player_missing",
            Code::DeploySkippedByFlag => "deploy_skipped_by_flag",
            Code::PesFolderNotFound => "pes_folder_not_found",
            Code::PesVersionMismatch => "pes_version_mismatch",
            Code::DpfilelistNotOfficial => "dpfilelist_not_official",
            Code::DpfilelistCpkMissing => "dpfilelist_cpk_missing",
            Code::DpfilelistOutdated => "dpfilelist_outdated",
            Code::DpfilelistCpkRenamed => "dpfilelist_cpk_renamed",
            Code::DpfilelistPlaceholderWritten => "dpfilelist_placeholder_written",
            Code::DpfilelistReplaced => "dpfilelist_replaced",
            Code::DpfilelistCpkDropped => "dpfilelist_cpk_dropped",
            Code::DpfilelistCpkDeleted => "dpfilelist_cpk_deleted",
            Code::DpfilelistUpToDate => "dpfilelist_up_to_date",
            Code::DpfilelistUpgradePlanned => "dpfilelist_upgrade_planned",
            Code::CpkNameUnlisted => "cpk_name_unlisted",
            Code::CpkSlotsExhausted => "cpk_slots_exhausted",
            Code::CpkTeamExceedsCap => "cpk_team_exceeds_cap",
            Code::CpkSizeOverLimit => "cpk_size_over_limit",
            Code::OldCpkLocked => "old_cpk_locked",
            Code::DeployTargetUnwritable => "deploy_target_unwritable",
            Code::OverridesActive => "overrides_active",
            Code::TeamnotesWriteFailed => "teamnotes_write_failed",
            Code::SourceChangedDuringRun => "source_changed_during_run",
            Code::TeamsListReadOnly => "teams_list_read_only",
        }
    }
}

/// A code's severity as the catalog's "Sev" column gives it; some codes depend on the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatalogSeverity {
    Info,
    Warning,
    Error,
    Fatal,
    /// `E/I`: an Error when `strict_file_type_check` is on, else an Info.
    ErrorOrInfo,
    /// `E/W`: an Error when the run deploys, a Warning when it deploys nothing.
    ErrorOrWarning,
    /// `E/F`: Fatal when the disposition aborts the run, else an Error.
    ErrorOrFatal,
}

impl CatalogSeverity {
    /// The severity as the Messages topic spells it (`E/I` -> `Error or Info`).
    fn text(self) -> &'static str {
        match self {
            CatalogSeverity::Info => "Info",
            CatalogSeverity::Warning => "Warning",
            CatalogSeverity::Error => "Error",
            CatalogSeverity::Fatal => "Fatal",
            CatalogSeverity::ErrorOrInfo => "Error or Info",
            CatalogSeverity::ErrorOrWarning => "Error or Warning",
            CatalogSeverity::ErrorOrFatal => "Error or Fatal",
        }
    }
}

/// The catalog rows the help's generated Messages topic is rendered from, in `CATALOG`
/// order (`lib.rs` `help`).
pub(crate) fn catalog() -> Vec<CatalogRow> {
    CATALOG
        .iter()
        .map(|row| CatalogRow {
            code: row.0,
            severity: row.1.text(),
            when: row.2,
            effect: row.3,
        })
        .collect()
}

/// The severity `code` is shown at, given what was done about it and `raised`, the run setting
/// that picks the higher severity of a row giving two: `strict_file_type_check` for `E/I`, a
/// run that deploys for `E/W`.
fn severity(code: &str, disposition: Disposition, raised: bool) -> Severity {
    let catalog = CATALOG
        .iter()
        .find(|row| row.0 == code)
        .map(|row| row.1)
        .expect(
            "every code has a catalog row: the catalog test checks `Code::ALL` and `ISSUE_CODES`",
        );
    match catalog {
        CatalogSeverity::Info => Severity::Info,
        CatalogSeverity::Warning => Severity::Warning,
        CatalogSeverity::Error => Severity::Error,
        CatalogSeverity::Fatal => Severity::Fatal,
        // Keyed by the setting, not the disposition: `pass_through` keeps a disallowed file
        // (`PassedThrough`) but its finding stays an Error.
        CatalogSeverity::ErrorOrInfo if raised => Severity::Error,
        CatalogSeverity::ErrorOrInfo => Severity::Info,
        CatalogSeverity::ErrorOrWarning if raised => Severity::Error,
        CatalogSeverity::ErrorOrWarning => Severity::Warning,
        CatalogSeverity::ErrorOrFatal if disposition == Disposition::AbortRun => Severity::Fatal,
        CatalogSeverity::ErrorOrFatal => Severity::Error,
    }
}

/// The message for one validation issue (the structure pass's own, or a content finding the
/// deep pass gave it) of the export `export_id`: the issue's scope placed
/// in that export, its effective disposition, and its severity from the catalog.
pub(crate) fn issue_message(
    issue: &ValidationIssue,
    export_id: ExportId,
    strict_file_type_check: bool,
) -> Message {
    let scope = match &issue.scope {
        IssueScope::Export => Scope::Export { export_id },
        IssueScope::Folder(path) => Scope::Folder {
            export_id,
            path: path.clone(),
        },
        IssueScope::File(path) => Scope::File {
            export_id,
            path: path.clone(),
        },
        IssueScope::RosterEntry { file, line, slot } => Scope::RosterEntry {
            export_id,
            file: file.clone(),
            line: *line,
            slot: *slot,
        },
    };
    let disposition = if issue.passed_through {
        Disposition::PassedThrough
    } else {
        match issue.disposition {
            aesthetics_export::Disposition::Keep => Disposition::Keep,
            aesthetics_export::Disposition::DropFile => Disposition::DropFile,
            aesthetics_export::Disposition::DropSlot => Disposition::DropSlot,
            aesthetics_export::Disposition::DropFolder => Disposition::DropFolder,
            aesthetics_export::Disposition::DropExport => Disposition::DropExport,
        }
    };
    let context = issue
        .context
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect();
    message(
        issue.code,
        scope,
        disposition,
        context,
        strict_file_type_check,
    )
}

/// A message for one of the tool's own codes, whose severity the strict setting never changes.
pub(crate) fn tool_message(
    code: Code,
    scope: Scope,
    disposition: Disposition,
    context: Vec<(&'static str, String)>,
) -> Message {
    let context = context
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    message(code.as_str(), scope, disposition, context, false)
}

/// A message for one of the tool's own codes whose severity depends on whether the run
/// `deploys` (the catalog's `E/W`): an Error when it does, a Warning when it deploys nothing.
pub(crate) fn deploy_message(
    code: Code,
    scope: Scope,
    disposition: Disposition,
    context: Vec<(&'static str, String)>,
    deploys: bool,
) -> Message {
    let context = context
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    message(code.as_str(), scope, disposition, context, deploys)
}

/// The message for `code`, its severity from the catalog given `disposition` and `raised`, the
/// run setting that picks the higher severity of a row giving two: `strict_file_type_check` for
/// `E/I`, a run that deploys for `E/W`.
fn message(
    code: &'static str,
    scope: Scope,
    disposition: Disposition,
    context: Vec<(String, String)>,
    raised: bool,
) -> Message {
    Message {
        code: MessageCode {
            tool_id: TOOL_ID,
            code: Cow::Borrowed(code),
        },
        severity: severity(code, disposition, raised),
        disposition,
        scope,
        context,
    }
}

/// A file size as a member reads it: `N bytes` under 1 KiB, else in the largest of KiB, MiB
/// and GiB it reaches, to one decimal, a trailing `.0` left out (`1.5 KiB`, `3.7 GiB`).
pub(crate) fn size_text(bytes: u64) -> String {
    const UNITS: [(&str, u64); 3] = [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)];
    let Some((unit, size)) = UNITS.into_iter().find(|(_, size)| bytes >= *size) else {
        return format!("{bytes} bytes");
    };
    // Tenths of the unit, rounded to the nearest, in integers: no float cast to round.
    let tenths = (u128::from(bytes) * 10 + u128::from(size) / 2) / u128::from(size);
    match tenths % 10 {
        0 => format!("{} {unit}", tenths / 10),
        digit => format!("{}.{digit} {unit}", tenths / 10),
    }
}

#[cfg(test)]
mod tests {
    use aesthetics_export::ISSUE_CODES;
    use vtree::ScopePath;

    use super::*;
    use crate::deep::FAR_VERTEX_CODES;

    fn issue(
        code: &'static str,
        scope: IssueScope,
        disposition: aesthetics_export::Disposition,
    ) -> ValidationIssue {
        ValidationIssue {
            code,
            scope,
            context: vec![("file", "readme.txt".to_owned()), ("line", "x3".to_owned())],
            disposition,
            passed_through: false,
        }
    }

    fn path(text: &str) -> ScopePath {
        ScopePath::new(text).unwrap()
    }

    #[test]
    fn a_size_is_in_bytes_under_a_kib_and_else_in_the_largest_unit_to_one_decimal() {
        assert_eq!(size_text(0), "0 bytes");
        assert_eq!(size_text(1023), "1023 bytes");
        assert_eq!(size_text(1024), "1 KiB");
        assert_eq!(size_text(1536), "1.5 KiB");
        assert_eq!(size_text(3_972_844_748), "3.7 GiB");
        assert_eq!(size_text(1 << 30), "1 GiB");
    }

    #[test]
    fn every_issue_code_has_exactly_one_row_and_no_row_is_doubled() {
        for code in ISSUE_CODES {
            let rows = CATALOG.iter().filter(|(known, ..)| known == code).count();
            assert_eq!(rows, 1, "{code}");
        }
        for (index, (code, ..)) in CATALOG.iter().enumerate() {
            assert!(
                CATALOG[index + 1..].iter().all(|(other, ..)| other != code),
                "{code} appears twice"
            );
        }
        for code in Code::ALL {
            let rows = CATALOG
                .iter()
                .filter(|(known, ..)| *known == code.as_str())
                .count();
            assert_eq!(rows, 1, "{code:?}");
        }
        for (code, severity) in format_codes() {
            let rows: Vec<CatalogSeverity> = CATALOG
                .iter()
                .filter(|(known, ..)| *known == code)
                .map(|row| row.1)
                .collect();
            assert_eq!(rows, [severity], "{code}");
        }
        for code in FAR_VERTEX_CODES {
            assert!(CATALOG.iter().all(|(known, ..)| *known != code), "{code}");
        }
        // The rows beyond the structure pass's are exactly the tool's own codes, in `Code::ALL`
        // order, and the format crates', in the message catalog's order, which no list in code
        // holds: those are compared as a set.
        let mut format: Vec<&str> = format_codes().into_iter().map(|(code, _)| code).collect();
        let own: Vec<&str> = Code::ALL
            .iter()
            .map(|code| code.as_str())
            .filter(|code| !ISSUE_CODES.contains(code))
            .collect();
        let beyond_structure = || {
            CATALOG
                .iter()
                .map(|row| row.0)
                .filter(|code| !ISSUE_CODES.contains(code))
        };
        let own_rows: Vec<&str> = beyond_structure()
            .filter(|code| !format.contains(code))
            .collect();
        assert_eq!(own_rows, own);
        let mut format_rows: Vec<&str> = beyond_structure()
            .filter(|code| !own.contains(code))
            .collect();
        format.sort_unstable();
        format_rows.sort_unstable();
        assert_eq!(format_rows, format);
    }

    /// The format crates' check codes the tool reports under their own names (every one but
    /// the far vertex, reported as `vertex_too_far_from_origin`), at the crate's severity.
    fn format_codes() -> Vec<(&'static str, CatalogSeverity)> {
        let fox = fmdl::check::CODES.iter().map(|(code, severity)| {
            let severity = match severity {
                fmdl::check::Severity::Info => CatalogSeverity::Info,
                fmdl::check::Severity::Warning => CatalogSeverity::Warning,
                fmdl::check::Severity::Error => CatalogSeverity::Error,
            };
            (*code, severity)
        });
        let pre_fox = pes_model::check::CODES.iter().map(|(code, severity)| {
            let severity = match severity {
                pes_model::check::Severity::Info => CatalogSeverity::Info,
                pes_model::check::Severity::Warning => CatalogSeverity::Warning,
                pes_model::check::Severity::Error => CatalogSeverity::Error,
            };
            (*code, severity)
        });
        fox.chain(pre_fox)
            .filter(|(code, _)| !FAR_VERTEX_CODES.contains(code))
            .collect()
    }

    #[test]
    fn a_disallowed_file_is_an_error_only_under_the_strict_check() {
        for code in ["file_type_disallowed", "common_file_disallowed"] {
            assert_eq!(
                severity(code, Disposition::DropFolder, true),
                Severity::Error
            );
            // Kept by `pass_through`, it stays one.
            assert_eq!(
                severity(code, Disposition::PassedThrough, true),
                Severity::Error
            );
            assert_eq!(severity(code, Disposition::Keep, false), Severity::Info);
        }
    }

    #[test]
    fn an_invalid_savefile_is_fatal_only_when_it_aborts_the_run() {
        for disposition in [
            Disposition::Keep,
            Disposition::PassedThrough,
            Disposition::DropFile,
            Disposition::DropPart,
            Disposition::DropSlot,
            Disposition::DropFolder,
            Disposition::DropExport,
        ] {
            let message = tool_message(Code::SavefileInvalid, Scope::Run, disposition, vec![]);
            assert_eq!(message.severity, Severity::Error, "{disposition:?}");
        }
        let message = tool_message(
            Code::SavefileInvalid,
            Scope::Run,
            Disposition::AbortRun,
            vec![],
        );
        assert_eq!(message.severity, Severity::Fatal);
    }

    #[test]
    fn a_texture_not_found_is_a_warning() {
        let message = tool_message(
            Code::FmdlTextureNotFound,
            Scope::Run,
            Disposition::Keep,
            vec![("model", "face_high.fmdl".to_owned())],
        );
        assert_eq!(message.severity, Severity::Warning);
        assert_eq!(message.code.code, "fmdl_texture_not_found");
    }

    #[test]
    fn a_missing_dpfilelist_is_an_error_only_when_the_run_deploys() {
        let message = |deploys| {
            deploy_message(
                Code::DpfilelistMissing,
                Scope::Run,
                Disposition::Keep,
                vec![("path", "download/DpFileList.bin".to_owned())],
                deploys,
            )
        };
        assert_eq!(message(true).severity, Severity::Error);
        assert_eq!(message(false).severity, Severity::Warning);
        assert_eq!(message(false).code.code, "dpfilelist_missing");
        assert_eq!(
            message(false).context,
            [("path".to_owned(), "download/DpFileList.bin".to_owned())]
        );
    }

    #[test]
    fn plain_rows_keep_their_severity_whatever_the_settings() {
        for strict in [true, false] {
            assert_eq!(
                severity("player_unlisted", Disposition::DropFolder, strict),
                Severity::Warning
            );
            assert_eq!(
                severity("notes_found", Disposition::Keep, strict),
                Severity::Info
            );
            assert_eq!(
                severity("fpc_conflict", Disposition::DropFolder, strict),
                Severity::Error
            );
        }
    }

    #[test]
    #[should_panic(expected = "the catalog test checks")]
    fn a_code_with_no_row_is_a_programming_error() {
        severity("no_such_code", Disposition::Keep, true);
    }

    #[test]
    fn each_issue_scope_lands_in_the_export() {
        let export_id = ExportId(4);
        let cases = [
            (IssueScope::Export, Scope::Export { export_id }),
            (
                IssueScope::Folder(path("Players/03 - A")),
                Scope::Folder {
                    export_id,
                    path: path("Players/03 - A"),
                },
            ),
            (
                IssueScope::File(path("notes.txt")),
                Scope::File {
                    export_id,
                    path: path("notes.txt"),
                },
            ),
            (
                IssueScope::RosterEntry {
                    file: path("players.txt"),
                    line: 2,
                    slot: Some(3),
                },
                Scope::RosterEntry {
                    export_id,
                    file: path("players.txt"),
                    line: 2,
                    slot: Some(3),
                },
            ),
        ];
        for (issue_scope, scope) in cases {
            let issue = issue(
                "player_unlisted",
                issue_scope,
                aesthetics_export::Disposition::Keep,
            );
            assert_eq!(issue_message(&issue, export_id, true).scope, scope);
        }
    }

    #[test]
    fn each_disposition_maps_to_its_counterpart_with_the_code_and_context() {
        let cases = [
            (aesthetics_export::Disposition::Keep, Disposition::Keep),
            (
                aesthetics_export::Disposition::DropFile,
                Disposition::DropFile,
            ),
            (
                aesthetics_export::Disposition::DropSlot,
                Disposition::DropSlot,
            ),
            (
                aesthetics_export::Disposition::DropFolder,
                Disposition::DropFolder,
            ),
            (
                aesthetics_export::Disposition::DropExport,
                Disposition::DropExport,
            ),
        ];
        for (issue_disposition, disposition) in cases {
            let issue = issue("fpc_conflict", IssueScope::Export, issue_disposition);
            let message = issue_message(&issue, ExportId(0), true);
            assert_eq!(message.disposition, disposition);
            assert_eq!(
                message.code,
                MessageCode {
                    tool_id: "compiler",
                    code: Cow::Borrowed("fpc_conflict")
                }
            );
            assert_eq!(message.severity, Severity::Error);
            assert_eq!(
                message.context,
                [
                    ("file".to_owned(), "readme.txt".to_owned()),
                    ("line".to_owned(), "x3".to_owned())
                ]
            );
        }
    }

    #[test]
    fn a_passed_through_issue_keeps_its_severity_and_reports_passed_through() {
        let mut issue = issue(
            "file_type_disallowed",
            IssueScope::File(path("Players/03 - A/readme.doc")),
            aesthetics_export::Disposition::Keep,
        );
        issue.passed_through = true;
        let message = issue_message(&issue, ExportId(0), true);
        assert_eq!(message.disposition, Disposition::PassedThrough);
        assert_eq!(message.severity, Severity::Error);
    }

    #[test]
    fn an_issue_message_reads_the_strict_setting() {
        let issue = issue(
            "file_type_disallowed",
            IssueScope::Folder(path("Players/03 - A")),
            aesthetics_export::Disposition::Keep,
        );
        assert_eq!(
            issue_message(&issue, ExportId(0), true).severity,
            Severity::Error
        );
        assert_eq!(
            issue_message(&issue, ExportId(0), false).severity,
            Severity::Info
        );
    }

    #[test]
    fn a_tool_message_carries_its_scope_disposition_and_context() {
        let message = tool_message(
            Code::MultipleRefExports,
            Scope::Run,
            Disposition::DropExport,
            vec![("exports", "refs a, refs b".to_owned())],
        );
        assert_eq!(message.code.tool_id, "compiler");
        assert_eq!(message.code.code, "multiple_ref_exports");
        assert_eq!(message.severity, Severity::Error);
        assert_eq!(message.scope, Scope::Run);
        assert_eq!(message.disposition, Disposition::DropExport);
        assert_eq!(
            message.context,
            [("exports".to_owned(), "refs a, refs b".to_owned())]
        );
    }

    #[test]
    fn every_catalog_row_carries_its_member_facing_text() {
        for (code, _, when, effect) in CATALOG {
            assert!(!when.is_empty() && !effect.is_empty(), "{code}");
        }
    }

    // The findings the DpFileList upgrade remedies name the toolbar's button for it in their
    // Effect, and the command for a member in a terminal. None says "The run stops", which
    // read as a compile stopped before any run.
    #[test]
    fn the_dpfilelist_effects_name_the_upgrade_button_and_its_command() {
        for code in [
            "dpfilelist_not_official",
            "dpfilelist_cpk_missing",
            "dpfilelist_outdated",
        ] {
            let effect = CATALOG
                .iter()
                .find(|row| row.0 == code)
                .unwrap_or_else(|| panic!("no row {code}"))
                .3;
            let command = format!("`{} compiler upgrade-dpfl`", studio_core::exe_name!());
            assert!(effect.contains(&command), "{code}: {effect}");
            assert!(
                effect.contains("Click `Upgrade DpFileList`, in the Compiler's toolbar, to see"),
                "{code}: {effect}"
            );
            assert!(!effect.contains("The run stops"), "{code}: {effect}");
        }
    }

    // These findings are logged by the check when the window opens, before any run, so
    // their texts speak of a compile, never of "the run" or "this run".
    #[test]
    fn the_findings_logged_before_a_run_presuppose_none() {
        for code in [
            "cpk_name_unlisted",
            "dpfilelist_not_official",
            "dpfilelist_cpk_missing",
            "dpfilelist_outdated",
            "multiple_ref_exports",
            "collar_id_conflict",
            "kit_config_version_clamped",
            "mtl_texture_not_found",
            "common_link_missing",
        ] {
            let (.., when, effect) = CATALOG
                .iter()
                .find(|row| row.0 == code)
                .unwrap_or_else(|| panic!("no row {code}"));
            for text in [when, effect] {
                let run = text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "run");
                assert!(!run, "{code}: {text}");
            }
        }
        let (.., effect) = CATALOG
            .iter()
            .find(|row| row.0 == "cpk_name_unlisted")
            .expect("the cpk_name_unlisted row");
        assert!(effect.starts_with("A compile stops"), "{effect}");
    }

    // The bins and refs CPKs' names reach the same list check as `cpk_name`'s
    // (`compile::list_findings`), so the remedy names all three settings.
    #[test]
    fn cpk_name_unlisted_names_every_setting_a_cpk_name_comes_from() {
        let (.., effect) = CATALOG
            .iter()
            .find(|row| row.0 == "cpk_name_unlisted")
            .expect("the cpk_name_unlisted row");
        for setting in ["`cpk_name`", "`bins_cpk_name`", "`refs_cpk_name`"] {
            assert!(effect.contains(setting), "{setting}: {effect}");
        }
    }

    #[test]
    fn the_help_chapter_lists_the_whole_catalog_in_order() {
        use studio_core::StudioTool;

        let help = crate::Tool::new().help();
        let codes: Vec<&str> = help.messages.iter().map(|row| row.code).collect();
        let catalog: Vec<&str> = CATALOG.iter().map(|row| row.0).collect();
        assert_eq!(codes, catalog);
    }

    // Each catalog severity as the Messages topic spells it, one code per kind.
    #[test]
    fn the_help_spells_each_catalog_severity() {
        let rows = catalog();
        let severity = |code: &str| rows.iter().find(|row| row.code == code).unwrap().severity;
        assert_eq!(severity("export_disabled"), "Info");
        assert_eq!(severity("no_exports_found"), "Warning");
        assert_eq!(severity("export_extract_failed"), "Error");
        assert_eq!(severity("source_changed_during_run"), "Fatal");
        assert_eq!(severity("file_type_disallowed"), "Error or Info");
        assert_eq!(severity("dpfilelist_missing"), "Error or Warning");
        assert_eq!(severity("fmdl_texture_not_found"), "Warning");
        assert_eq!(severity("savefile_invalid"), "Error or Fatal");
    }

    // The window and the log print the `closest` field as it is, so the text says what it is.
    #[test]
    fn a_missing_name_s_text_says_what_closest_is() {
        for code in [
            "players_txt_target_missing",
            "link_target_missing",
            "common_link_missing",
            "kit_folder_invalid",
        ] {
            let (.., when, _) = CATALOG.iter().find(|row| row.0 == code).unwrap();
            assert!(
                when.ends_with(" `closest`, if given, is probably the name meant."),
                "{code}: {when}"
            );
        }
    }

    // Two rows pinned word for word, so a later edit does not drift the member-facing
    // wording back into the code's vocabulary; the whole-catalog guard is `studio`'s
    // `every_catalog_row_is_written_for_a_member`.
    #[test]
    fn a_rows_text_is_written_for_a_member() {
        let row = |code: &str| CATALOG.iter().find(|row| row.0 == code).unwrap();
        assert_eq!(
            row("export_extract_failed").2,
            "The archive (`.zip` or `.7z`) cannot be opened, or a path inside it is unusable: it leads outside the archive, or two names differ only in letter case or Unicode form."
        );
        assert_eq!(
            row("export_extract_failed").3,
            "The export is not compiled. Repack the archive, or unpack it into a folder."
        );
        assert_eq!(
            row("file_type_disallowed").2,
            "A file sits where its kind is not allowed, anywhere in a player or shared folder, in a kit folder, or in `Collars/`: its extension is disallowed, it is a `.copy` link in a referee export, or, below a subfolder, it is a marker, a `settings.toml`, an `ingame_face.toml`, a `.copy` link or a per-player file."
        );
        assert_eq!(
            row("file_type_disallowed").3,
            "With `strict_file_type_check` on, this is an Error and the folder is left out (in `Collars/`, only the file is left out). With it off, it is an Info and nothing is left out."
        );
    }

    // TC-MOD-103
    // TC-XML-22
    #[test]
    fn a_common_path_refusal_names_the_spelling_to_write() {
        // The refused member reads how to write the team's Common instead: `team_folder`
        // and the upgrader for an FMDL he cannot edit by hand, the short form for a path.
        let effect = |code: &str| CATALOG.iter().find(|row| row.0 == code).unwrap().3;
        let fmdl = effect("fmdl_common_path_invalid");
        for word in ["`team_folder`", "export-upgrader upgrade", "Midcup export"] {
            assert!(fmdl.contains(word), "{word}: {fmdl}");
        }
        for code in ["xml_common_path_invalid", "mtl_common_path_invalid"] {
            assert!(
                effect(code).contains("`team_common_folder/`"),
                "{code}: {}",
                effect(code)
            );
        }
    }
}

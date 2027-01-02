//! A selected model of the other engine's format converted for the target through
//! `model_convert::convert`, which also moves it onto the target version's skeleton. On PES
//! 15-17 an `.fmdl`, with its paired `.skl` as the bind pose, is written as a `.model` and its
//! material set. On PES 18-21 a `.model`, with the `.mtl` that `mtl_search::fox_mtl_for` gives it
//! (a collar's, the templates' `uniform.mtl`), is written as an FMDL and, when the conversion makes
//! one, a skeleton. A model of the target's own format that the conversion pre-check
//! (`needs_conversion`) finds posed off the version's skeleton is converted the same way: an
//! FMDL on PES 18-21, a `.model` on PES 15-17.
//!
//! Every converted model is checked in its target form before it is written (a far vertex is
//! `vertex_too_far_from_origin`): what the source passed, the conversion may still have moved
//! or split past a limit.

use model_convert::affine::Affine;
use model_convert::{Converted, NativeModelBundle, Subject, convert, loss, needs_conversion};
use pes_model::format::PreFoxModel;
use pes_model::format::mtl::{Material, MaterialEntry, MaterialSet, Sampler};
use pes_version::PesVersion;

use super::{CompileContext, Finding, TaskFailure};
use crate::deep::{FAR_VERTEX_CODES, Fired, summed};
use crate::face_xml::{HEAD_TYPE, UndefinedLook, is_colour, is_drawn_as_kit, is_filled_with_skin};
use crate::messages::Code;
use crate::paths;
use crate::user_face_xml::TEAM_COMMON_FOLDER;

/// What a `.model` converted for PES 18-21 is read with.
#[derive(Debug, Clone, Copy)]
pub(super) struct SourceMaterials<'a> {
    /// The bytes of the `.mtl` that defines its materials.
    pub(super) mtl: &'a [u8],
    /// Its `face.xml` type, which says how a material that this `.mtl` does not define is shown
    /// (`UndefinedLook`), whether one with a kit's shader shows the kit (`is_drawn_as_kit`), and
    /// whether the model hangs on the head (`hang_on_head`).
    pub(super) xml_type: &'a str,
}

/// What the materials of a model converted to the other engine's format are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConvertedMaterials {
    /// The converter's: in a `.model`, names the material set written beside it defines; in
    /// an FMDL, the materials the converter builds with their textures. A player's face, boots
    /// or gloves model.
    Converted,
    /// A collar's, which the game dresses with the kit: in a
    /// `.model` converted from an FMDL, the stock collars' names, which the game's shared
    /// `uniform.mtl` defines (`stock_collar_materials`; a `.model` collar moved onto the
    /// version's skeleton keeps its author's, `model_for_pre_fox`); in an FMDL, the stock
    /// collars' materials by name (`stock_collar_fox_materials`). A collar writes no material
    /// set of its own, so the conversion's losses about a material are not reported
    /// (`reports`).
    StockCollar,
}

impl ConvertedMaterials {
    /// Whether the conversion's `loss` is reported for a model whose materials are so. A
    /// collar's skips every loss about a material: it writes no material set and its
    /// materials are renamed or replaced by the stock ones, so such a loss describes nothing in
    /// the output the member can change.
    fn reports(self, loss: &loss::Finding) -> bool {
        match self {
            ConvertedMaterials::Converted => true,
            ConvertedMaterials::StockCollar => !about_material(loss),
        }
    }
}

/// Whether the conversion's `loss` is about a material: a model packed with another material
/// set than the conversion's leaves such a loss out, since it describes nothing in the output.
pub(super) fn about_material(loss: &loss::Finding) -> bool {
    matches!(loss.subject, Subject::Material(_))
}

/// A model converted for a PES 15-17 target: an FMDL, or a `.model` the pre-check found posed
/// off the version's skeleton (`model_for_pre_fox`, which keeps the `.model` alone).
pub(super) struct PreFoxConversion {
    /// The `.model` written, packed in the FMDL's place.
    pub(super) model: Vec<u8>,
    /// The converter's material set, under the converter's names whatever `ConvertedMaterials`
    /// renamed in the `.model`. The collar task does not write it, the shared `uniform.mtl`
    /// dressing a collar.
    pub(super) materials: MaterialSet,
}

/// A model converted for a PES 18-21 target: a `.model`, or an FMDL the pre-check found posed
/// off the version's skeleton (`fmdl_for_fox`).
pub(super) struct FoxConversion {
    /// The FMDL written, a part in the source's place.
    pub(super) model: Vec<u8>,
    /// The skeleton the conversion writes when a bone the model keeps is outside PES 21's
    /// skeleton tables or off their pose (`ExportedFox::skl`): the part's skeleton, as a
    /// member's `.skl` of the model's stem would be. `None` when every bone stands as they say.
    pub(super) skeleton: Option<Vec<u8>>,
}

/// The FMDL `name` (as its findings name it: `named_on_folder`, a collar's file name), `bytes`,
/// converted for `ctx.version`, a PES 15-17 target,
/// `skeleton` being the bytes of its paired `.skl`, its bind pose, when its folder holds one
/// (`None` binds it to PES 21's template tables, `fmdl_to_ir`'s), its `.model`'s material names as
/// `materials` says. The conversion's parsed forms are charged to the run's memory budget at
/// the source's size while they live. What the conversion reports that the member is told is
/// noted in `findings` naming the model (`reported`), but for a collar's losses about a
/// material (`ConvertedMaterials::reports`). A model or skeleton the conversion cannot read,
/// convert or write fails the task with `model_conversion_failed`, naming the model, and so
/// does a `.model` written that `pes_model`'s check finds an Error in (`target_form_failure`).
/// The deep pass drops an FMDL whose every mesh is hidden before any task is planned
/// (`model_hidden_dropped`).
pub(super) fn fmdl_for_pre_fox(
    name: &str,
    bytes: &[u8],
    skeleton: Option<&[u8]>,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
    materials: ConvertedMaterials,
) -> Result<PreFoxConversion, TaskFailure> {
    let (converted, losses) = {
        // The FMDL, its IR and the `.model` written, charged at the source's size, an estimate
        // of each form, while they are built.
        let _conversion_charge = ctx.budget.charge(bytes.len());
        let bundle = fox_bundle(bytes, skeleton).map_err(|error| failed(name, error))?;
        let converted = convert(bundle, ctx.version).map_err(|error| failed(name, error.into()))?;
        pre_fox_written(name, converted, ctx.version, materials)?
    };
    findings.extend(
        losses
            .iter()
            .filter(|loss| materials.reports(loss))
            .filter_map(|loss| reported(name, loss)),
    );
    Ok(converted)
}

/// The member's `.model` `name` (as its findings name it, `named_on_folder`), `source`, for a PES
/// 15-17 target, `mtl` being the bytes of the `.mtl` its search found (a collar's, the
/// templates' `uniform.mtl`), which the IR import reads its materials from, run through the
/// conversion pre-check for `ctx.version`: the bytes to pack, `source` as it is when
/// re-binding would change nothing, otherwise the `.model` moved onto the version's skeleton.
/// The material set the conversion writes is dropped: the member's `.mtl` is packed and
/// pointed as for any model of theirs (a collar writes none), and moving the bones changes no
/// material, so the conversion's losses about a material are not reported. The `.model` keeps
/// its own material names. Charged, reported and failed as `fmdl_for_pre_fox` is.
pub(super) fn model_for_pre_fox(
    name: &str,
    source: Vec<u8>,
    mtl: &[u8],
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
) -> Result<Vec<u8>, TaskFailure> {
    let (converted, losses) = {
        // The `.model`, its IR and the `.model` written, charged at the source's size, an
        // estimate of each form, while they are built.
        let _conversion_charge = ctx.budget.charge(source.len());
        // The look is any: the material set it goes to is dropped, and the member's `.mtl` packed.
        let bundle = pre_fox_bundle(&source, mtl, UndefinedLook::White)
            .map_err(|error| failed(name, error))?;
        if !needs_conversion(&bundle, ctx.version) {
            return Ok(source);
        }
        // A `.model` has no hidden flag, so `EveryMeshHidden` cannot come of it. Written as
        // `Converted`, which renames nothing: the names are the source's own.
        let converted = convert(bundle, ctx.version).map_err(|error| failed(name, error.into()))?;
        pre_fox_written(name, converted, ctx.version, ConvertedMaterials::Converted)?
    };
    findings.extend(
        losses
            .iter()
            .filter(|loss| !about_material(loss))
            .filter_map(|loss| reported(name, loss)),
    );
    Ok(converted.model)
}

/// `model` written as `.model` bytes after `pes_model`'s check finds no Error in it
/// (`target_form_failure`), `name` naming it in a failure: `pre_fox_written`'s tail, which
/// the hand split's per-part writes share.
pub(super) fn pre_fox_model_written(
    name: &str,
    model: &pes_model::model::Model,
) -> Result<Vec<u8>, TaskFailure> {
    let fired = pes_model::check::check(model)
        .into_iter()
        .map(Fired::pre_fox);
    target_form_failure(name, fired.collect())?;
    model
        .to_file()
        .and_then(|file| file.write())
        .map_err(|error| failed(name, error.into()))
}

/// The model `name` (as its findings name it), `converted` for the PES 15-17 `version`,
/// written, its materials named as `materials` says, with the conversion's loss findings: the
/// `.model`, checked by `pes_model`'s check (`target_form_failure`), and the converter's
/// material set. Failed with `model_conversion_failed`, naming the model, when it cannot be
/// written.
fn pre_fox_written(
    name: &str,
    converted: Converted,
    version: PesVersion,
    materials: ConvertedMaterials,
) -> Result<(PreFoxConversion, Vec<loss::Finding>), TaskFailure> {
    let Converted { bundle, findings } = converted;
    let (mut model, material_set) = match bundle {
        NativeModelBundle::PreFox { model, mtl } => (model, mtl),
        NativeModelBundle::Fox { .. } => {
            unreachable!("`convert` returns the target's format, a `.model` for PES 15-17")
        }
    };
    match materials {
        ConvertedMaterials::Converted => {}
        ConvertedMaterials::StockCollar => stock_collar_materials(&mut model, version),
    }
    let model = pre_fox_model_written(name, &model)?;
    let converted = PreFoxConversion {
        model,
        materials: material_set,
    };
    Ok((converted, findings))
}

/// Renames the materials of `model`, an FMDL collar converted for the pre-Fox `version`, to
/// the stock collars', which the game's shared `uniform.mtl`
/// defines, so the collar is dressed as the stock ones are. On PES 17 its first material, the
/// FMDL's first, becomes `uni_collar` and every other `uni_shirts`, the list collapsed to
/// those names with each mesh pointed at its own, since a `.model` lists a material once. On
/// PES 15-16 every material becomes `uni_shirts`, the one name, every mesh on it: those
/// versions' `uniform.mtl` defines no `uni_collar`.
fn stock_collar_materials(model: &mut pes_model::model::Model, version: PesVersion) {
    let defines_uni_collar = match version {
        PesVersion::Pes15 | PesVersion::Pes16 => false,
        PesVersion::Pes17 => true,
        PesVersion::Pes18 | PesVersion::Pes19 | PesVersion::Pes20 | PesVersion::Pes21 => {
            unreachable!("a `.model` is written for PES 15-17 alone")
        }
    };
    if !defines_uni_collar {
        model.materials = vec!["uni_shirts".to_owned()];
        for mesh in &mut model.meshes {
            mesh.material = 0;
        }
        return;
    }
    let mut names = vec!["uni_collar".to_owned()];
    if model.materials.len() > 1 {
        names.push("uni_shirts".to_owned());
    }
    model.materials = names;
    for mesh in &mut model.meshes {
        mesh.material = usize::from(mesh.material != 0);
    }
}

/// The `.model` `name` (as its findings name it, `named_on_folder`), `bytes`, converted for
/// `ctx.version`, a PES 18-21 target, `source` holding the `.mtl` it takes
/// (`mtl_search::fox_mtl_for`), or a collar's, the templates' `uniform.mtl`, which defines its
/// materials, the FMDL's materials as `materials` says. Charged, reported and failed as
/// `fmdl_for_pre_fox` is, the FMDL written checked by `fmdl`'s check.
pub(super) fn model_for_fox(
    name: &str,
    bytes: &[u8],
    source: SourceMaterials,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
    materials: ConvertedMaterials,
) -> Result<FoxConversion, TaskFailure> {
    let _conversion_charge = ctx.budget.charge(bytes.len());
    let mut bundle = pre_fox_bundle(bytes, source.mtl, UndefinedLook::of(source.xml_type))
        .map_err(|error| failed(name, error))?;
    if let NativeModelBundle::PreFox { model, mtl } = &mut bundle {
        // PES 2018 to 2021 never draw the kit or the skin on a player's model by themselves: each
        // material shows the colour picture it names, or plain grey without one.
        for material in &mut mtl.materials {
            if is_drawn_as_kit(&material.shader, source.xml_type) {
                material.entries.retain(|entry| !is_colour(entry));
                material.entries.push(colour(kit_stand_in()));
            } else if is_filled_with_skin(material) {
                material.entries.push(colour(light_skin()));
            }
        }
        if source.xml_type == HEAD_TYPE {
            hang_on_head(model);
        }
    }
    let (converted, losses) = fox_written(name, bundle, ctx.version, materials)?;
    findings.extend(
        losses
            .iter()
            .filter(|loss| materials.reports(loss))
            .filter_map(|loss| reported(name, loss)),
    );
    Ok(converted)
}

/// Binds `model`, one of the type `HEAD_TYPE`, to the head bone when it has no bone at all. Its
/// vertices are in that bone's own frame, so the bone gets the identity as its pose, and the
/// conversion moves the model to where the version's head rests, turned as that bone is.
fn hang_on_head(model: &mut pes_model::model::Model) {
    if !model.bones.is_empty() {
        return;
    }
    model.bones.push(pes_model::format::Bone {
        name: "sk_head".to_owned(),
        matrix: Affine::IDENTITY.0,
    });
    for mesh in &mut model.meshes {
        mesh.bone_group = vec![0];
        mesh.vertices.bone_indices = Some(vec![[0; 4]; mesh.vertices.positions.len()]);
    }
}

/// The member's FMDL `name` (as its findings name it, `named_on_folder`), `bytes`, for a PES
/// 18-21 target, with `skeleton`, the bytes of the `.skl` paired with it, as its bind pose
/// (`None`: PES 21's pose, `needs_conversion`'s assumption), run through the conversion
/// pre-check for `ctx.version`: `None` when re-binding would change nothing, and the caller
/// packs `bytes` as they are; otherwise the FMDL moved onto the version's skeleton and the
/// skeleton the conversion writes, if any. Charged, reported and failed as `fmdl_for_pre_fox`
/// is, the FMDL written checked by `fmdl`'s check; `material_family_approximated` alone is not
/// reported, each material's shader being written as it was.
pub(super) fn fmdl_for_fox(
    name: &str,
    bytes: &[u8],
    skeleton: Option<&[u8]>,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
) -> Result<Option<FoxConversion>, TaskFailure> {
    let (converted, losses) = {
        // The FMDL, its IR and the FMDL written, charged at the source's size, an estimate of
        // each form, while they are built.
        let _conversion_charge = ctx.budget.charge(bytes.len());
        let bundle = fox_bundle(bytes, skeleton).map_err(|error| failed(name, error))?;
        if !needs_conversion(&bundle, ctx.version) {
            return Ok(None);
        }
        fox_written(name, bundle, ctx.version, ConvertedMaterials::Converted)?
    };
    findings.extend(
        losses
            .iter()
            // The family is a guess that only a change of engine writes a shader from. The
            // other losses stand: a material split by its meshes' flags is written as two.
            .filter(|loss| loss.code != "material_family_approximated")
            .filter_map(|loss| reported(name, loss)),
    );
    Ok(Some(converted))
}

/// The `.model` `bytes` read, with the `.mtl` `mtl` defining its materials, a kit
/// stand-in the `.mtl` names read in the game's spelling, so a model converted for
/// Fox names what the exes substitute. The conversion refuses a name with no definition, so each
/// one the `.mtl` lacks gets one that looks as `undefined` says (`undefined_material`).
pub(super) fn pre_fox_bundle(
    bytes: &[u8],
    mtl: &[u8],
    undefined: UndefinedLook,
) -> anyhow::Result<NativeModelBundle> {
    let model = pes_model::model::Model::from_file(&PreFoxModel::read(bytes)?)?;
    let mut mtl = MaterialSet::read(mtl)?;
    pes_model::ops::paths::rewrite_texture_paths(&mut mtl, |path| {
        if let Some(game_name) = paths::kit_stand_in_game_name(&path.file_name) {
            path.file_name = game_name;
        }
    });
    for name in &model.materials {
        if !mtl.materials.iter().any(|material| &material.name == name) {
            mtl.materials.push(undefined_material(name, undefined));
        }
    }
    Ok(NativeModelBundle::PreFox { model, mtl })
}

/// A lit material `name` that shows on PES 18-21 what `look` says: the kit's stand-in, or the
/// game's own white placeholder.
fn undefined_material(name: &str, look: UndefinedLook) -> Material {
    let path = match look {
        UndefinedLook::Kit => kit_stand_in(),
        UndefinedLook::White => {
            format!("{}sourceimages/dummy_bsm.dds", paths::FOX_COMMON_DIRECTORY)
        }
    };
    Material {
        name: name.to_owned(),
        shader: "Basic_C".to_owned(),
        entries: vec![colour(path)],
    }
}

/// The path of the game's picture of the arms and legs with the skin colour Light, the default one,
/// laid out as the older games' own. The player's colour does not choose it, because players of
/// several colours can share a gloves folder.
fn light_skin() -> String {
    format!(
        "{}sourceimages/skin_color_1_bsm.dds",
        paths::FOX_COMMON_DIRECTORY
    )
}

/// The path of the kit's stand-in, which the modded exes replace with the kit's picture.
fn kit_stand_in() -> String {
    format!("{TEAM_COMMON_FOLDER}dummy_kit.dds")
}

/// The entry that gives a material the colour picture at `path`.
fn colour(path: String) -> MaterialEntry {
    MaterialEntry::Sampler(Sampler {
        name: "DiffuseMap".to_owned(),
        path,
        srgb: Some(true),
        minfilter: None,
        maxfilter: None,
        magfilter: None,
        mipfilter: None,
        uaddr: None,
        vaddr: None,
        waddr: None,
        maxaniso: None,
    })
}

/// The FMDL `bytes` read, with the `.skl` `skeleton` as its bind pose when there is one.
/// Its texture directories' short forms are read as their long forms first
/// (`paths::export_fmdl_directory`), so the conversion sees the long form alone and a
/// `.mtl` written from it names what the long spelling would; a kit stand-in's file
/// name is read in the game's spelling in the same pass.
pub(super) fn fox_bundle(
    bytes: &[u8],
    skeleton: Option<&[u8]>,
) -> anyhow::Result<NativeModelBundle> {
    let mut model = fmdl::Model::from_file(&fmdl::FmdlFile::read(bytes)?)?;
    for material in &mut model.materials {
        for (_, texture) in &mut material.textures {
            texture.directory = paths::export_fmdl_directory(&texture.directory);
            if let Some(game_name) = paths::kit_stand_in_game_name(&texture.file_name) {
                texture.file_name = game_name;
            }
        }
    }
    let skl = skeleton.map(fmdl::SklFile::read).transpose()?;
    Ok(NativeModelBundle::Fox { model, skl })
}

/// The model `name` (as its findings name it), `bundle`, converted for the PES 18-21
/// `version` and written, its materials as `materials` says, with the conversion's loss
/// findings: the FMDL, checked by `fmdl`'s check (`target_form_failure`), and the skeleton the
/// conversion writes, if any. Failed with `model_conversion_failed`, naming the model, when it
/// cannot be converted or written.
fn fox_written(
    name: &str,
    bundle: NativeModelBundle,
    version: PesVersion,
    materials: ConvertedMaterials,
) -> Result<(FoxConversion, Vec<loss::Finding>), TaskFailure> {
    let Converted { bundle, findings } =
        convert(bundle, version).map_err(|error| failed(name, error.into()))?;
    let (mut model, skeleton) = match bundle {
        NativeModelBundle::Fox { model, skl } => (model, skl),
        NativeModelBundle::PreFox { .. } => {
            unreachable!("`convert` returns the target's format, an FMDL for PES 18-21")
        }
    };
    match materials {
        ConvertedMaterials::Converted => {}
        ConvertedMaterials::StockCollar => {
            stock_collar_fox_materials(&mut model, version).map_err(|error| failed(name, error))?;
        }
    }
    let fired = fmdl::check::check(&model).into_iter().map(Fired::fox);
    target_form_failure(name, fired.collect())?;
    let file = model
        .to_file()
        .map_err(|error| failed(name, error.into()))?;
    let converted = FoxConversion {
        model: file.write(),
        skeleton: skeleton.map(|skeleton| skeleton.write()),
    };
    Ok((converted, findings))
}

/// The parameters both materials of the Fox games' own collars carry, in file order. PES 20
/// and 21 have one more after them (`StockFoxCollars::last_parameter`).
const STOCK_COLLAR_PARAMETERS: [(&str, [f32; 4]); 7] = [
    ("MatParamIndex_0", [40.0, 0.0, 0.0, 0.0]),
    ("BlendNormalXParam", [0.0, 0.0, 0.0, 0.0]),
    ("BlendNormalYParam", [0.666, 0.0, 0.0, 0.0]),
    ("RepetitionParam", [80.0, 0.0, 0.0, 0.0]),
    ("BlendCoeffParam", [0.0, 0.0, 0.0, 0.0]),
    ("BlendBoostParam", [0.0, 0.0, 0.0, 0.0]),
    ("PatchAnisoRoughnessParam", [0.4, 0.0, 0.0, 0.0]),
];

/// What a Fox game's own collars have, where the games differ.
struct StockFoxCollars {
    /// The technique of the material `uni_collar`.
    collar_technique: &'static str,
    /// The technique of the material `uni_shirts`.
    shirts_technique: &'static str,
    /// Each sampler of both materials with its texture's file name, in file order.
    textures: &'static [(&'static str, &'static str)],
    /// The parameter after `STOCK_COLLAR_PARAMETERS`, where the game has one.
    last_parameter: Option<(&'static str, [f32; 4])>,
    /// The alpha flags of every mesh: 32 is two-sided.
    alpha_flags: u8,
}

/// What the Fox `version`'s own collars have. PES 19 draws a collar that has PES 21's materials in
/// colours that are not the kit's.
fn stock_fox_collars(version: PesVersion) -> StockFoxCollars {
    match version {
        PesVersion::Pes18 | PesVersion::Pes19 => StockFoxCollars {
            collar_technique: "pes3DDF_Collar",
            shirts_technique: "pes3DDF_Shirt_NB",
            textures: &[
                ("Base_Tex_SRGB", "dummy.tga"),
                // Not the `shirts_nrm.tga` of the games' own: a `.model`'s second UV map is laid out
                // for the older games' picture, and would show the creases of another part here.
                ("NormalMap_Tex_NRM", "dummy_nrm.tga"),
                ("SpecularMap_Tex_LIN", "dummy_srm.tga"),
                ("DetailMaterial_Tex_LIN", "dummy.tga"),
                ("DetailNormal_Tex_NRM", "dummy_nrm.tga"),
            ],
            last_parameter: None,
            alpha_flags: 0,
        },
        PesVersion::Pes20 | PesVersion::Pes21 => StockFoxCollars {
            collar_technique: "pes3DDF_Collar_NC",
            shirts_technique: "pes3DDF_Shirt_NB_NC",
            textures: &[("Pattern_Tex_LIN", "uni_pattern.dds")],
            last_parameter: Some(("PatternIndexParam", [1.0, 0.0, 0.0, 0.0])),
            alpha_flags: 32,
        },
        PesVersion::Pes15 | PesVersion::Pes16 | PesVersion::Pes17 => {
            unreachable!("an FMDL is written for PES 18-21 alone")
        }
    }
}

/// Gives each material of `model`, a `.model` collar converted for the Fox `version`, the
/// material of its name that the game's own collars have (`stock_fox_collars`): `uni_collar`
/// shader `pes_3ddf_collar`, `uni_shirts` `pes_3ddf_shirt_nb`, both with that version's
/// technique, textures and parameters. Every mesh is drawn as those collars' are, with shadow
/// flags 0. Its vertex colours are white for PES 19, and it has none for the other games. A
/// material of any other name is an error naming it: a collar uses those two names alone.
fn stock_collar_fox_materials(model: &mut fmdl::Model, version: PesVersion) -> anyhow::Result<()> {
    let stock = stock_fox_collars(version);
    // The converter takes a mesh's draw flags from its `.mtl` material, and `uniform.mtl` has a
    // one-sided `uni_collar` (`twosided` 0) beside a two-sided `uni_shirts`. Both parts of the
    // games' own collars are drawn alike, one-sided on PES 18 and 19 and, but for a special
    // collar of PES 21, two-sided on 20 and 21.
    for mesh in &mut model.meshes {
        mesh.alpha_flags = stock.alpha_flags;
        mesh.shadow_flags = 0;
    }
    let directory = format!("{}sourceimages/", paths::FOX_COMMON_DIRECTORY);
    for material in &mut model.materials {
        // The game draws a collar through these two shaders, which the kit dresses; the
        // converter's material for `uniform.mtl`'s `Shirt_NB` (`fox3ddf_blin`, with or without
        // its samplers) drew nothing on PES 21, so the stock material is copied by name rather
        // than mapped from the converter's.
        let (shader, technique) = match material.name.as_str() {
            "uni_collar" => ("pes_3ddf_collar", stock.collar_technique),
            "uni_shirts" => ("pes_3ddf_shirt_nb", stock.shirts_technique),
            other => {
                anyhow::bail!("the collar material `{other}` must be `uni_collar` or `uni_shirts`")
            }
        };
        shader.clone_into(&mut material.shader);
        technique.clone_into(&mut material.technique);
        material.textures = stock
            .textures
            .iter()
            .map(|(sampler, file_name)| {
                let texture = fmdl::Texture {
                    file_name: (*file_name).to_owned(),
                    directory: directory.clone(),
                };
                ((*sampler).to_owned(), texture)
            })
            .collect();
        material.parameters = STOCK_COLLAR_PARAMETERS
            .iter()
            .chain(&stock.last_parameter)
            .map(|(name, value)| ((*name).to_owned(), *value))
            .collect();
    }
    // PES 17's collars have no vertex colours, and PES 19 shows black where a collar without them
    // should be. PES 18's own have none either, and PES 21 draws a collar without them in the kit's
    // colours, so the other games get none, whatever the `.model` has.
    for mesh in &mut model.meshes {
        // The game's own have 0 on `uni_shirts`, and either 255 or 0 on `uni_collar`.
        let alpha = match model.materials[mesh.material].name.as_str() {
            "uni_collar" => 255,
            _ => 0,
        };
        mesh.vertices.colors = (version == PesVersion::Pes19)
            .then(|| vec![[255, 255, 255, alpha]; mesh.vertices.positions.len()]);
    }
    Ok(())
}

/// `model_conversion_failed` for the model `name` (as its findings name it), carrying
/// `error`'s chain, `stage` `conversion`: the model could not be read, converted or written.
pub(super) fn failed(name: &str, error: anyhow::Error) -> TaskFailure {
    TaskFailure {
        code: Code::ModelConversionFailed,
        context: vec![
            ("model", name.to_owned()),
            ("error", format!("{error:#}")),
            ("stage", "conversion".to_owned()),
        ],
    }
}

/// The task failure the converted model `name` (as its findings name it) is, `fired` being the
/// rules its format crate's check fired on it in its target form; `Ok` when none of them is an
/// Error. A far vertex is
/// `vertex_too_far_from_origin`, naming the model and how many vertices are far, summed over
/// the model as the deep pass sums a source's (`deep::summed`); any other Error is
/// `model_conversion_failed` with the rule's code as the error: the converted form has to
/// pass, whatever the source was held to (a `.model` converted for PES 18-21, and an FMDL
/// converted for PES 15-17, are not held to the mesh limits). A Warning or an Info is not
/// reported. Either failure drops what the task makes (`processing::dropped_unit`),
/// `pass_through` or not, since a failed task commits nothing.
fn target_form_failure(name: &str, fired: Vec<Fired>) -> Result<(), TaskFailure> {
    let errors: Vec<Fired> = summed(fired)
        .into_iter()
        .filter(|rule| rule.error)
        .collect();
    // The far vertex first: it names what the member can fix in the source.
    if let Some(far) = errors
        .iter()
        .find(|rule| FAR_VERTEX_CODES.contains(&rule.code))
    {
        return Err(TaskFailure {
            code: Code::VertexTooFarFromOrigin,
            context: vec![("model", name.to_owned()), ("count", far.count.to_string())],
        });
    }
    match errors.first() {
        Some(rule) => Err(TaskFailure {
            code: Code::ModelConversionFailed,
            context: vec![
                ("model", name.to_owned()),
                ("error", rule.code.to_owned()),
                ("stage", "check".to_owned()),
            ],
        }),
        None => Ok(()),
    }
}

/// The finding the conversion's `loss` of the model `name` (as its findings name it) is
/// reported as, on the folder, at its catalog row's severity. Its context is the model, then
/// the index of the mesh, material or bone the loss is about, then the loss's detail under the
/// row's key when the row names one. A fold's detail,
/// `<bone> -> <target>`, names the bone itself and is given in the index's place.
/// `native_field_dropped` of the Fox mesh flag a `.mtl` cannot express, `no_shadow_cast`, is
/// `mesh_flags_dropped`, a Warning: the mesh casts a shadow where the source did not. `None`
/// for a code `model_convert::loss` does not document.
pub(super) fn reported(name: &str, loss: &loss::Finding) -> Option<Finding> {
    let (code, detail_key) = match loss.code {
        "bone_matrix_unknown" => (Code::BoneMatrixUnknown, Some("name")),
        "bone_slot_dropped" => (Code::BoneSlotDropped, Some("count")),
        "material_family_approximated" => (Code::MaterialFamilyApproximated, Some("name")),
        "material_split_by_flags" => (Code::MaterialSplitByFlags, Some("name")),
        "material_texture_unused" => (Code::MaterialTextureUnused, Some("texture")),
        "material_parameter_dropped" => (Code::MaterialParameterDropped, Some("parameter")),
        "sampler_settings_defaulted" => (Code::SamplerSettingsDefaulted, Some("sampler")),
        "vertex_bitangents_dropped" => (Code::VertexBitangentsDropped, None),
        "dummy_texture_added" => (Code::DummyTextureAdded, Some("sampler")),
        "native_field_dropped" => match loss.detail.as_str() {
            "no_shadow_cast" => (Code::MeshFlagsDropped, Some("field")),
            _ => (Code::NativeFieldDropped, Some("field")),
        },
        "bone_folded_for_version" => (Code::BoneFoldedForVersion, Some("bone")),
        "bone_folded_by_position" => (Code::BoneFoldedByPosition, Some("bone")),
        "skeleton_retargeted" => (Code::SkeletonRetargeted, Some("bones")),
        "static_bone_added" => (Code::StaticBoneAdded, None),
        "weight_clamped" => (Code::WeightClamped, Some("count")),
        "empty_mesh_bone_group_dropped" => (Code::EmptyMeshBoneGroupDropped, Some("count")),
        // `loss.code` is a string `model_convert` documents rather than an enum: a code it
        // adds is unknown here until the catalog gives it a row.
        _ => return None,
    };
    let mut context = vec![("model", name.to_owned())];
    let subject = match loss.subject {
        Subject::Model => None,
        Subject::Mesh(index) => Some(("mesh", index)),
        Subject::Material(index) => Some(("material", index)),
        Subject::Bone(index) => Some(("bone", index)),
    };
    if let Some((key, index)) = subject
        && detail_key != Some(key)
    {
        context.push((key, index.to_string()));
    }
    if let Some(key) = detail_key {
        context.push((key, loss.detail.clone()));
    }
    Some((code, context))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pipeline::MemoryBudget;

    use super::*;
    use crate::bins::installed::InstalledPaths;
    use crate::processing::EntryTarget;
    use crate::templates::Templates;
    use crate::testing::shrink;

    /// The materials of the `.mtl` `mtl`, which defines every one the model uses.
    fn defined_by(mtl: &[u8]) -> SourceMaterials<'_> {
        SourceMaterials {
            mtl,
            xml_type: "parts",
        }
    }

    /// A run's context for `version`, with nothing installed and no memory limit.
    fn context(version: PesVersion) -> CompileContext {
        CompileContext::new(
            version,
            1,
            Templates::embedded(),
            InstalledPaths::Unknown,
            EntryTarget::GamePaths {
                engine: version.engine(),
            },
            MemoryBudget::new(usize::MAX),
            false,
        )
    }

    /// The bytes of `pes_model`'s fixture `name`: real pre-Fox models and material sets.
    fn pre_fox_fixture(name: &str) -> Vec<u8> {
        fixture("pes_model", name)
    }

    /// The bytes of `model_convert`'s fixture `name`: the models and material sets its own
    /// conversion tests run on.
    fn convert_fixture(name: &str) -> Vec<u8> {
        fixture("model_convert", name)
    }

    /// The bytes of `name` in `lib`'s `tests/fixtures`.
    fn fixture(lib: &str, name: &str) -> Vec<u8> {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../libs")
                .join(lib)
                .join("tests/fixtures")
                .join(name),
        )
        .unwrap()
    }

    /// Konami's referee card, a clean one-bone `.model` whose material `konami_card_red.mtl`
    /// defines, with `edit` applied.
    fn card(edit: impl FnOnce(&mut pes_model::model::Model)) -> Vec<u8> {
        edited("konami_card.model", edit)
    }

    /// PES 17's stock collar 1, whose materials are `uni_shirts` and `uni_collar`, a mesh on
    /// each, with `edit` applied.
    fn stock_collar(edit: impl FnOnce(&mut pes_model::model::Model)) -> Vec<u8> {
        edited("konami_collar_001.wesys.model", edit)
    }

    /// `pes_model`'s fixture `name`, a `.model`, with `edit` applied.
    fn edited(name: &str, edit: impl FnOnce(&mut pes_model::model::Model)) -> Vec<u8> {
        let file = PreFoxModel::read(&pre_fox_fixture(name)).unwrap();
        let mut model = pes_model::model::Model::from_file(&file).unwrap();
        edit(&mut model);
        model.to_file().unwrap().write().unwrap()
    }

    /// The collar `.model` `source` converted for `version`, read with the templates'
    /// `uniform.mtl` as the collar task reads it.
    fn collar_for_fox(source: &[u8], version: PesVersion) -> Result<fmdl::Model, TaskFailure> {
        let ctx = context(version);
        let converted = model_for_fox(
            "collar_12.model",
            source,
            defined_by(ctx.templates.uniform_mtl()),
            &ctx,
            &mut Vec::new(),
            ConvertedMaterials::StockCollar,
        )?;
        let file = fmdl::FmdlFile::read(&converted.model).unwrap();
        Ok(fmdl::Model::from_file(&file).unwrap())
    }

    /// The material of each mesh of `model` with its vertex colours, each run of equal ones
    /// given once.
    fn colors_by_material(model: &fmdl::Model) -> Vec<(&str, Option<Vec<[u8; 4]>>)> {
        model
            .meshes
            .iter()
            .map(|mesh| {
                let mut colors = mesh.vertices.colors.clone();
                if let Some(colors) = &mut colors {
                    colors.dedup();
                }
                (model.materials[mesh.material].name.as_str(), colors)
            })
            .collect()
    }

    /// The failure's code and context, or `None` when the conversion succeeded.
    fn failure<T>(result: Result<T, TaskFailure>) -> Option<(Code, Vec<(&'static str, String)>)> {
        result.err().map(|failure| (failure.code, failure.context))
    }

    #[test]
    fn a_model_converts_for_pes_21_to_an_fmdl_fmdl_reads_on_the_game_s_skeleton() {
        let source = card(|_| {});
        let mtl = pre_fox_fixture("konami_card_red.mtl");
        let mut findings = Vec::new();
        let Ok(converted) = model_for_fox(
            "card.model",
            &source,
            defined_by(&mtl),
            &context(PesVersion::Pes21),
            &mut findings,
            ConvertedMaterials::Converted,
        ) else {
            panic!("the card converts");
        };
        let model =
            fmdl::Model::from_file(&fmdl::FmdlFile::read(&converted.model).unwrap()).unwrap();
        let source_model =
            pes_model::model::Model::from_file(&PreFoxModel::read(&source).unwrap()).unwrap();
        assert_eq!(
            (source_model.meshes.len(), model.meshes.len()),
            (1, 1),
            "the card's meshes, then the FMDL's"
        );
        // The card's one bone is the game's own, at its pose: no skeleton of its own, and no
        // bone moved. What the member is told is what the FMDL adds and drops: the dummy
        // maps its `Basic_C` material lacks, and the bitangents an FMDL has no place for.
        assert!(converted.skeleton.is_none());
        let model_named = |rest: &[(&'static str, &str)]| {
            let mut context = vec![("model", "card.model".to_owned())];
            context.extend(rest.iter().map(|(key, value)| (*key, (*value).to_owned())));
            context
        };
        assert_eq!(
            findings,
            [
                (
                    Code::DummyTextureAdded,
                    model_named(&[("material", "0"), ("sampler", "NormalMap_Tex_NRM")])
                ),
                (
                    Code::DummyTextureAdded,
                    model_named(&[("material", "0"), ("sampler", "SpecularMap_Tex_LIN")])
                ),
                (Code::VertexBitangentsDropped, model_named(&[("mesh", "0")])),
            ]
        );
    }

    /// The cap `.model` converted for `version` with `model_for_fox`.
    fn cap_for_fox(version: PesVersion) -> FoxConversion {
        let source = convert_fixture("konami_modD_cap.model");
        let mtl = convert_fixture("konami_modD_cap.mtl");
        let mut findings = Vec::new();
        let Ok(converted) = model_for_fox(
            "cap.model",
            &source,
            defined_by(&mtl),
            &context(version),
            &mut findings,
            ConvertedMaterials::Converted,
        ) else {
            panic!("the cap converts for {version}");
        };
        converted
    }

    #[test]
    fn a_model_converts_for_pes_18_on_pes_18_s_skeleton() {
        // The cap's `dsk_deltoid_l` sits at a different bind pose in PES 18's skeleton table
        // than in PES 21's, so the conversion for PES 18 writes a skeleton carrying it and
        // the one for PES 21 writes none: the target's version reaches `convert`.
        let pes18 = cap_for_fox(PesVersion::Pes18)
            .skeleton
            .expect("PES 18's moved bone writes a skeleton of its own");
        let skl = fmdl::SklFile::read(&pes18).unwrap();
        assert!(
            skl.bones.iter().any(|bone| bone.name == "dsk_deltoid_l"),
            "{:?}",
            skl.bones.iter().map(|bone| &bone.name).collect::<Vec<_>>()
        );
        assert!(
            cap_for_fox(PesVersion::Pes21).skeleton.is_none(),
            "every cap bone is PES 21's own"
        );
    }

    #[test]
    fn an_fmdl_posed_for_pes_21_converts_for_pes_18_and_not_for_pes_21() {
        // The cap converted for PES 21 is an FMDL posed on PES 21's skeleton: the pre-check
        // finds nothing to move for PES 21, and moves it for PES 18, whose tables pose
        // `dsk_deltoid_l` elsewhere, the conversion writing a skeleton carrying it.
        let fmdl = cap_for_fox(PesVersion::Pes21).model;
        let fmdl_for = |version| {
            let mut findings = Vec::new();
            fmdl_for_fox("cap.fmdl", &fmdl, None, &context(version), &mut findings)
        };

        let Ok(none) = fmdl_for(PesVersion::Pes21) else {
            panic!("the cap's FMDL reads for PES 21");
        };
        assert!(none.is_none(), "nothing to move for PES 21");
        let Ok(Some(converted)) = fmdl_for(PesVersion::Pes18) else {
            panic!("the cap's FMDL converts for PES 18");
        };
        let skeleton = converted
            .skeleton
            .expect("PES 18's moved bone writes a skeleton of its own");
        let skl = fmdl::SklFile::read(&skeleton).unwrap();
        assert!(
            skl.bones.iter().any(|bone| bone.name == "dsk_deltoid_l"),
            "{:?}",
            skl.bones.iter().map(|bone| &bone.name).collect::<Vec<_>>()
        );
    }

    #[test]
    fn each_conversion_charges_the_budget_the_source_s_size() {
        // A conversion's parsed and written forms are charged at the source's size while
        // they live; a fresh budget per call shows each function's charge on its own.
        let boots = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "tests/fixtures/tracer/studio/egg Midcup Tracer/Players/05 - The Chad Stormworks Player/boots.fmdl",
        ))
        .unwrap();
        let card_source = card(|_| {});
        let card_mtl = pre_fox_fixture("konami_card_red.mtl");

        let ctx = context(PesVersion::Pes17);
        let mut findings = Vec::new();
        let Ok(_) = fmdl_for_pre_fox(
            "boots.fmdl",
            &boots,
            None,
            &ctx,
            &mut findings,
            ConvertedMaterials::Converted,
        ) else {
            panic!("the boots convert for PES 17");
        };
        assert_eq!(ctx.budget.peak(), boots.len(), "fmdl_for_pre_fox");

        let ctx = context(PesVersion::Pes15);
        let mut findings = Vec::new();
        let Ok(_) = model_for_pre_fox(
            "card.model",
            card_source.clone(),
            &card_mtl,
            &ctx,
            &mut findings,
        ) else {
            panic!("the card converts for PES 15");
        };
        assert_eq!(ctx.budget.peak(), card_source.len(), "model_for_pre_fox");

        let ctx = context(PesVersion::Pes21);
        let mut findings = Vec::new();
        let Ok(_) = model_for_fox(
            "card.model",
            &card_source,
            defined_by(&card_mtl),
            &ctx,
            &mut findings,
            ConvertedMaterials::Converted,
        ) else {
            panic!("the card converts for PES 21");
        };
        assert_eq!(ctx.budget.peak(), card_source.len(), "model_for_fox");

        let ctx = context(PesVersion::Pes21);
        let mut findings = Vec::new();
        let Ok(_) = fmdl_for_fox("boots.fmdl", &boots, None, &ctx, &mut findings) else {
            panic!("the boots convert for PES 21");
        };
        assert_eq!(ctx.budget.peak(), boots.len(), "fmdl_for_fox");
    }

    #[test]
    fn a_far_vertex_in_the_converted_form_is_vertex_too_far_from_origin_in_both_directions() {
        let far_card = card(|model| model.meshes[0].vertices.positions[0] = [6000.0, 0.0, 0.0]);
        let mtl = pre_fox_fixture("konami_card_red.mtl");
        let mut findings = Vec::new();
        assert_eq!(
            failure(model_for_fox(
                "card.model",
                &far_card,
                defined_by(&mtl),
                &context(PesVersion::Pes21),
                &mut findings,
                ConvertedMaterials::Converted
            )),
            Some((
                Code::VertexTooFarFromOrigin,
                vec![
                    ("model", "card.model".to_owned()),
                    ("count", "1".to_owned())
                ]
            ))
        );
        // The tracer's boots with one vertex 6000 units from the origin, for PES 17.
        let far_boots = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/deep/boots_far.fmdl"),
        )
        .unwrap();
        assert_eq!(
            failure(fmdl_for_pre_fox(
                "boots.fmdl",
                &far_boots,
                None,
                &context(PesVersion::Pes17),
                &mut findings,
                ConvertedMaterials::Converted
            )),
            Some((
                Code::VertexTooFarFromOrigin,
                vec![
                    ("model", "boots.fmdl".to_owned()),
                    ("count", "1".to_owned())
                ]
            ))
        );
        assert_eq!(findings, [], "a failed conversion reports nothing else");
    }

    #[test]
    fn a_model_moved_for_pre_fox_reports_no_material_loss() {
        // PES 17's stock collar 1, posed off PES 15's skeleton, read with the templates'
        // `uniform.mtl` whose `uni_shirts` has a shader no family rule knows, which the
        // import reports as `material_family_approximated`, a loss about a material. The
        // member's `.mtl` is what is packed, so the loss describes nothing the member can
        // change and is not reported.
        let source = pre_fox_fixture("konami_collar_001.wesys.model");
        let mut set = MaterialSet::read(Templates::embedded().uniform_mtl()).unwrap();
        set.materials
            .iter_mut()
            .find(|material| material.name == "uni_shirts")
            .unwrap()
            .shader = "Unknown_Collar_Shader".to_owned();
        let mtl = set.write();
        let mut findings = Vec::new();
        let Ok(bytes) = model_for_pre_fox(
            "collar_12.model",
            source,
            &mtl,
            &context(PesVersion::Pes15),
            &mut findings,
        ) else {
            panic!("the collar converts");
        };
        let model =
            pes_model::model::Model::from_file(&PreFoxModel::read(&bytes).unwrap()).unwrap();
        assert_eq!(model.materials, ["uni_shirts", "uni_collar"]);
        // Its bone losses are still reported; the approximated material's is not.
        let codes: Vec<Code> = findings.into_iter().map(|(code, _)| code).collect();
        assert_eq!(
            codes,
            [
                Code::BoneFoldedForVersion,
                Code::BoneFoldedForVersion,
                Code::SkeletonRetargeted
            ]
        );
    }

    #[test]
    fn a_model_with_a_tiny_mesh_on_a_missing_material_is_moved_for_pre_fox() {
        // The cap, posed off PES 15's skeleton, with a shrunk copy of its mesh on "hidden",
        // which the cap's `.mtl` does not define.
        let file = PreFoxModel::read(&convert_fixture("konami_modD_cap.model")).unwrap();
        let mut model = pes_model::model::Model::from_file(&file).unwrap();
        model.materials.push("hidden".to_owned());
        let mut tiny = model.meshes[0].clone();
        tiny.material = 1;
        shrink(&mut tiny);
        model.meshes.push(tiny);
        let source = model.to_file().unwrap().write().unwrap();
        let mut findings = Vec::new();

        let moved = model_for_pre_fox(
            "cap.model",
            source.clone(),
            &convert_fixture("konami_modD_cap.mtl"),
            &context(PesVersion::Pes15),
            &mut findings,
        )
        .map_err(|failure| failure.context)
        .unwrap();

        assert!(moved != source, "the cap is moved");
        let moved =
            pes_model::model::Model::from_file(&PreFoxModel::read(&moved).unwrap()).unwrap();
        assert_eq!(moved.materials, model.materials);
        let drawn = |model: &pes_model::model::Model| -> Vec<(usize, usize)> {
            model
                .meshes
                .iter()
                .map(|mesh| (mesh.material, mesh.faces.len()))
                .collect()
        };
        assert_eq!(drawn(&moved), drawn(&model));
    }

    #[test]
    fn an_fmdl_moved_for_fox_reports_no_approximated_material_and_its_split_one() {
        // The cap posed on PES 21's skeleton, its material under a shader no family rule names
        // and drawn by two meshes of different shadow flags.
        let file = fmdl::FmdlFile::read(&cap_for_fox(PesVersion::Pes21).model).unwrap();
        let mut model = fmdl::Model::from_file(&file).unwrap();
        model.materials[0].shader = "unknown_shader".to_owned();
        let mut second = model.meshes[0].clone();
        second.shadow_flags ^= 1;
        let index = model.meshes.len();
        model.meshes.push(second);
        model.mesh_groups[0].meshes.push(index);
        let source = model.to_file().unwrap().write();
        let mut findings = Vec::new();
        let Ok(Some(converted)) = fmdl_for_fox(
            "cap.fmdl",
            &source,
            None,
            &context(PesVersion::Pes18),
            &mut findings,
        ) else {
            panic!("the cap's FMDL converts for PES 18");
        };
        // The shader is written as it was, so nothing was approximated; the split is written too.
        let written =
            fmdl::Model::from_file(&fmdl::FmdlFile::read(&converted.model).unwrap()).unwrap();
        let shaders: Vec<&str> = written
            .materials
            .iter()
            .map(|material| material.shader.as_str())
            .collect();
        assert_eq!(shaders, ["unknown_shader"; 2]);
        let codes: Vec<Code> = findings.into_iter().map(|(code, _)| code).collect();
        assert_eq!(
            codes,
            [Code::MaterialSplitByFlags, Code::SkeletonRetargeted]
        );
    }

    #[test]
    fn a_collar_s_first_material_is_uni_collar_and_every_other_uni_shirts() {
        // The card's one mesh, copied for each binding.
        let with_materials = |materials: &[&str], bindings: &[usize]| {
            let file = PreFoxModel::read(&card(|_| {})).unwrap();
            let mut model = pes_model::model::Model::from_file(&file).unwrap();
            model.materials = materials.iter().map(|name| (*name).to_owned()).collect();
            let mesh = model.meshes[0].clone();
            model.meshes = bindings
                .iter()
                .map(|material| pes_model::model::Mesh {
                    material: *material,
                    ..mesh.clone()
                })
                .collect();
            model
        };
        let renamed = |mut model: pes_model::model::Model, version| {
            stock_collar_materials(&mut model, version);
            let bindings: Vec<usize> = model.meshes.iter().map(|mesh| mesh.material).collect();
            (model.materials, bindings)
        };

        assert_eq!(
            renamed(
                with_materials(&["a", "b", "c"], &[0, 1, 2, 0]),
                PesVersion::Pes17
            ),
            (
                vec!["uni_collar".to_owned(), "uni_shirts".to_owned()],
                vec![0, 1, 1, 0]
            )
        );
        assert_eq!(
            renamed(with_materials(&["a"], &[0, 0]), PesVersion::Pes17),
            (vec!["uni_collar".to_owned()], vec![0, 0])
        );
        // PES 15-16's `uniform.mtl` defines no `uni_collar`: one name, every mesh on it.
        for version in [PesVersion::Pes15, PesVersion::Pes16] {
            assert_eq!(
                renamed(with_materials(&["a", "b", "c"], &[0, 1, 2, 0]), version),
                (vec!["uni_shirts".to_owned()], vec![0, 0, 0, 0]),
                "{version}"
            );
        }
    }

    #[test]
    fn a_model_collar_gets_the_materials_and_draw_flags_of_each_fox_game_s_own_collars() {
        // Read from the collars of the four games' own `dt35` CPKs.
        let parameters = [
            ("MatParamIndex_0", 40.0),
            ("BlendNormalXParam", 0.0),
            ("BlendNormalYParam", 0.666),
            ("RepetitionParam", 80.0),
            ("BlendCoeffParam", 0.0),
            ("BlendBoostParam", 0.0),
            ("PatchAnisoRoughnessParam", 0.4),
            ("PatternIndexParam", 1.0),
        ];
        let up_to_pes_19 = [
            ("Base_Tex_SRGB", "dummy.tga"),
            // The one that differs: the games' own have `shirts_nrm.tga`.
            ("NormalMap_Tex_NRM", "dummy_nrm.tga"),
            ("SpecularMap_Tex_LIN", "dummy_srm.tga"),
            ("DetailMaterial_Tex_LIN", "dummy.tga"),
            ("DetailNormal_Tex_NRM", "dummy_nrm.tga"),
        ];
        let from_pes_20 = [("Pattern_Tex_LIN", "uni_pattern.dds")];
        for (version, suffix, textures, parameters, alpha_flags) in [
            (
                PesVersion::Pes18,
                "",
                &up_to_pes_19[..],
                &parameters[..7],
                0,
            ),
            (PesVersion::Pes19, "", &up_to_pes_19, &parameters[..7], 0),
            (PesVersion::Pes20, "_NC", &from_pes_20, &parameters, 32),
            (PesVersion::Pes21, "_NC", &from_pes_20, &parameters, 32),
        ] {
            let source = pre_fox_fixture("konami_collar_001.wesys.model");
            let Ok(model) = collar_for_fox(&source, version) else {
                panic!("the collar converts for {version}");
            };
            let own = |name: &str, shader: &str, technique: &str| fmdl::MaterialInstance {
                name: name.to_owned(),
                shader: shader.to_owned(),
                technique: format!("{technique}{suffix}"),
                textures: textures
                    .iter()
                    .map(|(sampler, file_name)| {
                        let texture = fmdl::Texture {
                            file_name: (*file_name).to_owned(),
                            directory: "/Assets/pes16/model/character/common/sourceimages/"
                                .to_owned(),
                        };
                        ((*sampler).to_owned(), texture)
                    })
                    .collect(),
                parameters: parameters
                    .iter()
                    .map(|(parameter, value)| ((*parameter).to_owned(), [*value, 0.0, 0.0, 0.0]))
                    .collect(),
            };
            assert_eq!(
                model.materials,
                [
                    own("uni_shirts", "pes_3ddf_shirt_nb", "pes3DDF_Shirt_NB"),
                    own("uni_collar", "pes_3ddf_collar", "pes3DDF_Collar"),
                ],
                "{version}"
            );
            let flags: Vec<(u8, u8)> = model
                .meshes
                .iter()
                .map(|mesh| (mesh.alpha_flags, mesh.shadow_flags))
                .collect();
            assert_eq!(flags, [(alpha_flags, 0); 2], "{version}");
            let white =
                |alpha| (version == PesVersion::Pes19).then(|| vec![[255, 255, 255, alpha]]);
            assert_eq!(
                colors_by_material(&model),
                [("uni_shirts", white(0)), ("uni_collar", white(255))],
                "{version}"
            );
        }
    }

    #[test]
    fn a_model_collar_of_uni_shirts_alone_converts_and_is_white_with_alpha_0_on_pes_19() {
        // The shape of PES 16's own collars, which have no `uni_collar`.
        let source = stock_collar(|collar| {
            assert_eq!(collar.materials, ["uni_shirts", "uni_collar"]);
            collar.meshes.retain(|mesh| mesh.material == 0);
            collar.materials.truncate(1);
        });
        let Ok(model) = collar_for_fox(&source, PesVersion::Pes19) else {
            panic!("the collar converts");
        };
        assert_eq!(
            colors_by_material(&model),
            [("uni_shirts", Some(vec![[255, 255, 255, 0]]))]
        );
    }

    #[test]
    fn a_model_collar_s_own_vertex_colours_reach_no_fox_game() {
        let source = stock_collar(|collar| {
            for mesh in &mut collar.meshes {
                let vertices = &mut mesh.vertices;
                vertices.colors = Some(vec![[10, 20, 30, 40]; vertices.positions.len()]);
            }
        });
        for version in [
            PesVersion::Pes18,
            PesVersion::Pes19,
            PesVersion::Pes20,
            PesVersion::Pes21,
        ] {
            let Ok(model) = collar_for_fox(&source, version) else {
                panic!("the collar converts for {version}");
            };
            let white =
                |alpha| (version == PesVersion::Pes19).then(|| vec![[255, 255, 255, alpha]]);
            assert_eq!(
                colors_by_material(&model),
                [("uni_shirts", white(0)), ("uni_collar", white(255))],
                "{version}"
            );
        }
    }

    #[test]
    fn a_player_s_model_gets_no_vertex_colours_on_pes_19() {
        // The cap has none of its own.
        let model = cap_for_fox(PesVersion::Pes19).model;
        let model = fmdl::Model::from_file(&fmdl::FmdlFile::read(&model).unwrap()).unwrap();
        assert!(!model.meshes.is_empty());
        for (material, colors) in colors_by_material(&model) {
            assert_eq!(colors, None, "{material}");
        }
    }

    #[test]
    fn a_model_collar_naming_a_material_no_stock_collar_has_fails_its_fox_conversion() {
        // PES 17's stock collar 1, its `uni_collar` renamed `skin_limb`: a material the
        // templates' `uniform.mtl` defines, so the conversion reads it and only the stock
        // collar materials' table refuses it.
        let source = stock_collar(|collar| "skin_limb".clone_into(&mut collar.materials[1]));
        assert_eq!(
            failure(collar_for_fox(&source, PesVersion::Pes21)),
            Some((
                Code::ModelConversionFailed,
                vec![
                    ("model", "collar_12.model".to_owned()),
                    (
                        "error",
                        "the collar material `skin_limb` must be `uni_collar` or `uni_shirts`"
                            .to_owned()
                    ),
                    ("stage", "conversion".to_owned())
                ]
            ))
        );
    }

    #[test]
    fn a_collar_s_conversion_reports_no_loss_about_a_material_it_does_not_write() {
        // The tracer's boots, the CLI's TC-CMN-09 collar: one of its meshes casts no shadow.
        let boots = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "tests/fixtures/tracer/studio/egg Midcup Tracer/Players/05 - The Chad Stormworks Player/boots.fmdl",
        ))
        .unwrap();
        let findings_of = |materials| {
            let mut findings = Vec::new();
            let Ok(_) = fmdl_for_pre_fox(
                "boots.fmdl",
                &boots,
                None,
                &context(PesVersion::Pes17),
                &mut findings,
                materials,
            ) else {
                panic!("the boots convert for PES 17");
            };
            findings
        };
        let names_a_material =
            |finding: &Finding| finding.1.iter().any(|(key, _)| *key == "material");

        let converted = findings_of(ConvertedMaterials::Converted);
        assert!(
            converted
                .iter()
                .any(|finding| finding.0 == Code::MeshFlagsDropped && names_a_material(finding)),
            "{converted:#?}"
        );
        let collar = findings_of(ConvertedMaterials::StockCollar);
        assert!(!collar.iter().any(names_a_material), "{collar:#?}");
        // The file's `bone_matrices` block is empty, so it is no finding.
        assert!(
            !collar.iter().any(|finding| {
                finding.0 == Code::NativeFieldDropped
                    && finding
                        .1
                        .iter()
                        .any(|(key, value)| *key == "field" && value == "bone_matrices")
            }),
            "{collar:#?}"
        );
    }

    #[test]
    fn any_other_error_in_the_converted_form_is_model_conversion_failed_and_the_rest_nothing() {
        let rule = |code: &'static str, error: bool, count: usize| Fired { code, error, count };
        assert_eq!(
            failure(target_form_failure(
                "boots.model",
                vec![
                    rule("fmdl_weights_not_normalized", false, 1662),
                    rule("fmdl_mesh_over_face_limit", true, 1),
                ]
            )),
            Some((
                Code::ModelConversionFailed,
                vec![
                    ("model", "boots.model".to_owned()),
                    ("error", "fmdl_mesh_over_face_limit".to_owned()),
                    ("stage", "check".to_owned())
                ]
            ))
        );
        // The far vertex is named first, its count summed over the model's meshes.
        assert_eq!(
            failure(target_form_failure(
                "boots.model",
                vec![
                    rule("fmdl_mesh_over_face_limit", true, 1),
                    rule("fmdl_vertex_far_from_origin", true, 2),
                    rule("fmdl_vertex_far_from_origin", true, 3),
                ]
            )),
            Some((
                Code::VertexTooFarFromOrigin,
                vec![
                    ("model", "boots.model".to_owned()),
                    ("count", "5".to_owned())
                ]
            ))
        );
        assert_eq!(
            failure(target_form_failure(
                "boots.fmdl",
                vec![
                    rule("model_weights_not_normalized", false, 4),
                    rule("model_mesh_empty", false, 1),
                ]
            )),
            None
        );
    }

    fn loss(code: &'static str, subject: Subject, detail: &str) -> loss::Finding {
        loss::Finding {
            code,
            subject,
            detail: detail.to_owned(),
        }
    }

    /// A loss's code, subject and detail, and the code and context after the model's name
    /// that `reported` gives it.
    type ReportedCase = (
        &'static str,
        Subject,
        &'static str,
        Code,
        &'static [(&'static str, &'static str)],
    );

    #[test]
    fn every_documented_loss_code_is_reported() {
        // Each code `model_convert::loss` documents, with a subject and a detail of the kind
        // its importers and exporters give it, and the finding the member is told.
        let cases: [ReportedCase; 17] = [
            (
                "bone_matrix_unknown",
                Subject::Bone(4),
                "my_bone",
                Code::BoneMatrixUnknown,
                &[("bone", "4"), ("name", "my_bone")],
            ),
            (
                "bone_slot_dropped",
                Subject::Mesh(2),
                "3",
                Code::BoneSlotDropped,
                &[("mesh", "2"), ("count", "3")],
            ),
            (
                "material_family_approximated",
                Subject::Material(1),
                "shirt",
                Code::MaterialFamilyApproximated,
                &[("material", "1"), ("name", "shirt")],
            ),
            (
                "material_split_by_flags",
                Subject::Material(0),
                "kit_1",
                Code::MaterialSplitByFlags,
                &[("material", "0"), ("name", "kit_1")],
            ),
            (
                "material_texture_unused",
                Subject::Material(2),
                "Tex_Sampler",
                Code::MaterialTextureUnused,
                &[("material", "2"), ("texture", "Tex_Sampler")],
            ),
            (
                "material_parameter_dropped",
                Subject::Material(0),
                "SpecularColor",
                Code::MaterialParameterDropped,
                &[("material", "0"), ("parameter", "SpecularColor")],
            ),
            (
                "sampler_settings_defaulted",
                Subject::Material(1),
                "DiffuseMap",
                Code::SamplerSettingsDefaulted,
                &[("material", "1"), ("sampler", "DiffuseMap")],
            ),
            (
                "vertex_bitangents_dropped",
                Subject::Mesh(0),
                "",
                Code::VertexBitangentsDropped,
                &[("mesh", "0")],
            ),
            (
                "dummy_texture_added",
                Subject::Material(0),
                "NormalMap_Tex_NRM",
                Code::DummyTextureAdded,
                &[("material", "0"), ("sampler", "NormalMap_Tex_NRM")],
            ),
            (
                "native_field_dropped",
                Subject::Model,
                "bone_matrices",
                Code::NativeFieldDropped,
                &[("field", "bone_matrices")],
            ),
            (
                "native_field_dropped",
                Subject::Material(1),
                "no_shadow_cast",
                Code::MeshFlagsDropped,
                &[("material", "1"), ("field", "no_shadow_cast")],
            ),
            // A PES 2017 model folded for PES 2015, as `model_convert`'s retargeting reports
            // it: the detail names the bone, in the index's place.
            (
                "bone_folded_for_version",
                Subject::Bone(3),
                "dsk_deltoid_l -> dsk_upperarm_l",
                Code::BoneFoldedForVersion,
                &[("bone", "dsk_deltoid_l -> dsk_upperarm_l")],
            ),
            (
                "bone_folded_by_position",
                Subject::Bone(9),
                "dsk_back -> sk_chest",
                Code::BoneFoldedByPosition,
                &[("bone", "dsk_back -> sk_chest")],
            ),
            (
                "skeleton_retargeted",
                Subject::Model,
                "7",
                Code::SkeletonRetargeted,
                &[("bones", "7")],
            ),
            (
                "static_bone_added",
                Subject::Mesh(1),
                "",
                Code::StaticBoneAdded,
                &[("mesh", "1")],
            ),
            (
                "weight_clamped",
                Subject::Mesh(0),
                "12",
                Code::WeightClamped,
                &[("mesh", "0"), ("count", "12")],
            ),
            (
                "empty_mesh_bone_group_dropped",
                Subject::Mesh(3),
                "175",
                Code::EmptyMeshBoneGroupDropped,
                &[("mesh", "3"), ("count", "175")],
            ),
        ];
        for (code, subject, detail, expected, context) in cases {
            let mut expected_context = vec![("model", "boots.fmdl".to_owned())];
            expected_context.extend(
                context
                    .iter()
                    .map(|(key, value)| (*key, (*value).to_owned())),
            );
            assert_eq!(
                reported("boots.fmdl", &loss(code, subject, detail)),
                Some((expected, expected_context)),
                "{code} {detail}"
            );
        }
        // A `native_field_dropped` on a bone.
        assert_eq!(
            reported(
                "fcl_hair.fmdl",
                &loss("native_field_dropped", Subject::Bone(8), "skl_parent")
            ),
            Some((
                Code::NativeFieldDropped,
                vec![
                    ("model", "fcl_hair.fmdl".to_owned()),
                    ("bone", "8".to_owned()),
                    ("field", "skl_parent".to_owned()),
                ]
            ))
        );
        // A code `loss.rs` does not document is no finding.
        assert_eq!(
            reported("boots.fmdl", &loss("no_such_loss", Subject::Model, "")),
            None
        );
    }
}

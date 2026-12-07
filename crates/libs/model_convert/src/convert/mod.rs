//! Conversion routing: `convert` takes a PES *version*, not a format — the format follows
//! from the engine, and the skeleton retargeting pass runs inside the same IR round trip,
//! so every model the compiler emits is on the target's skeleton without a second pass.
//! `needs_conversion` is the native pre-check: it reads bone names, poses and the vertex
//! weight rows, never vertex positions.

use std::collections::BTreeSet;

use pes_version::{Engine, PesVersion};

use crate::affine::Affine;
use crate::formats::{ConvertError, Imported};
use crate::ir::CanonicalModel;
use crate::loss::Finding;
use crate::ops::hand_split::{MIN_CARRIED_WEIGHT, fox_has_hand_weights, prefox_has_hand_weights};
use crate::skeletons::retarget::{bone_delta, bone_moved, retarget};
use crate::skeletons::{
    is_face_bone, is_standard, skeletons, version_bone, version_bone_hand_first,
};

/// A model in one of the native formats, at the semantic layer of its format crate.
pub enum NativeModelBundle {
    /// FMDL plus its companion `.skl` when one exists (PES 2018–2021).
    Fox {
        /// The FMDL model.
        model: ::fmdl::Model,
        /// The companion skeleton, where the bind pose comes from when present.
        skl: Option<::fmdl::SklFile>,
    },
    /// `.model` plus its `.mtl` (PES 2015–2017).
    PreFox {
        /// The `.model`.
        model: ::pes_model::model::Model,
        /// The `.mtl`.
        mtl: ::pes_model::format::mtl::MaterialSet,
    },
    // No glTF source yet: glTF import is not built.
}

/// `convert`'s result: the converted bundle and every finding the round trip produced.
pub struct Converted {
    /// The bundle in the target's format.
    pub bundle: NativeModelBundle,
    /// What the target could not keep, import → retarget → export in order.
    pub findings: Vec<Finding>,
}

/// The bundle in `target`'s format (`target.engine()`), on `target`'s skeleton: the input
/// itself when it already is both, otherwise source → IR → `retarget` → target.
/// `Converted::findings` lists what the target could not keep (`loss.rs`), so the caller
/// reports rather than the user discovers.
pub fn convert(bundle: NativeModelBundle, target: PesVersion) -> Result<Converted, ConvertError> {
    if !needs_conversion(&bundle, target) {
        return Ok(Converted {
            bundle,
            findings: vec![],
        });
    }
    let Imported {
        model,
        mut findings,
    } = import(&bundle)?;
    let (bundle, converted) = retarget_export(model, target)?;
    findings.extend(converted);
    Ok(Converted { bundle, findings })
}

/// `bundle` imported to the IR, the format following its engine.
pub(crate) fn import(bundle: &NativeModelBundle) -> Result<Imported, ConvertError> {
    match bundle {
        NativeModelBundle::Fox { model, skl } => {
            crate::formats::fmdl::fmdl_to_ir(model, skl.as_ref())
        }
        NativeModelBundle::PreFox { model, mtl } => {
            crate::formats::pes_model::model_to_ir(model, mtl)
        }
    }
}

/// `ir` conformed to `target`'s skeleton and exported in `target`'s format: `convert`'s
/// retarget and export, which `convert_hand_split` runs per part.
pub(crate) fn retarget_export(
    ir: CanonicalModel,
    target: PesVersion,
) -> Result<(NativeModelBundle, Vec<Finding>), ConvertError> {
    let (ir, mut findings) = retarget(ir, target)?;
    let bundle = match target.engine() {
        Engine::Fox => {
            let exported = crate::formats::fmdl::ir_to_fmdl(&ir)?;
            findings.extend(exported.findings);
            NativeModelBundle::Fox {
                model: exported.model,
                skl: exported.skl,
            }
        }
        Engine::PreFox => {
            let exported = crate::formats::pes_model::ir_to_model(&ir)?;
            findings.extend(exported.findings);
            NativeModelBundle::PreFox {
                model: exported.model,
                mtl: exported.mtl,
            }
        }
    };
    Ok((bundle, findings))
}

/// Whether `convert` would go through the IR: another engine, a bone the bundle's groups use
/// that `target` lacks, or a vertex blending bones whose deltas to `target`'s tables differ
/// (`spec/model_conversion/conversion.md` "Skeleton retargeting and bone conformance"). A
/// vertex weighted to one
/// bone, or to bones sharing one delta, draws the same re-bound or not, so a model off the
/// target's pose but moved rigidly is native. A face's `skf_*` bones and custom bones take
/// no part. Reads bone names, the source poses, the target's tables and the weight rows; no
/// vertex position.
/// A group entry past the bone table, or a weighted slot past its group, counts as needing
/// conversion: such a bundle cannot be proven native here, and `convert`'s importer reports
/// the bad index.
pub fn needs_conversion(bundle: &NativeModelBundle, target: PesVersion) -> bool {
    match bundle {
        NativeModelBundle::Fox { model, skl } => {
            match target.engine() {
                Engine::Fox => {}
                Engine::PreFox => return true,
            }
            let tables = skeletons(target);
            let pes21 = skeletons(PesVersion::Pes21);
            // A model weighted to `skh_` bones conforms to the `hand_*`
            // tables (same rule retarget uses).
            let hand = fox_has_hand_weights(model);
            let mut deltas: Vec<Option<Affine>> = vec![None; model.bones.len()];
            for index in used_bones(model.meshes.iter().map(|m| &m.bone_group)) {
                let Some(bone) = model.bones.get(index) else {
                    return true;
                };
                if !is_standard(&bone.name) || is_face_bone(&bone.name) {
                    continue;
                }
                let Some(table_bone) = conforming(tables, hand, &bone.name) else {
                    return true;
                };
                // The source pose: the SKL bone of that name, else PES21's tables; an
                // unknown pose has no delta, so the bone takes no part.
                let Some(source) = skl
                    .as_ref()
                    .and_then(|skl| skl.bones.iter().find(|b| b.name == bone.name))
                    .map(|b| Affine::from_rotation_translation(b.rotation, b.translation))
                    .or_else(|| version_bone(pes21, &bone.name).map(|b| b.matrix))
                else {
                    continue;
                };
                let Some(delta) = bone_delta(&source, &table_bone.matrix) else {
                    return true;
                };
                deltas[index] = Some(delta);
            }
            blends_differing_deltas(
                &deltas,
                model.meshes.iter().map(|mesh| {
                    (
                        mesh.bone_group.as_slice(),
                        mesh.vertices.bone_indices.as_deref(),
                        mesh.vertices.bone_weights.as_deref(),
                    )
                }),
                |weight: u8| weight > 0,
            )
        }
        NativeModelBundle::PreFox { model, .. } => {
            match target.engine() {
                Engine::PreFox => {}
                Engine::Fox => return true,
            }
            let tables = skeletons(target);
            let hand = prefox_has_hand_weights(model);
            let mut deltas: Vec<Option<Affine>> = vec![None; model.bones.len()];
            for index in used_bones(model.meshes.iter().map(|m| &m.bone_group)) {
                let Some(bone) = model.bones.get(index) else {
                    return true;
                };
                if !is_standard(&bone.name) || is_face_bone(&bone.name) {
                    continue;
                }
                let Some(table_bone) = conforming(tables, hand, &bone.name) else {
                    return true;
                };
                // The source pose is the inline inverse bind matrix, inverted; a singular
                // one counts as needing conversion, so the inversion is only that check.
                // The delta needs none: it is the table pose times the stored inverse
                // bind matrix, which is already the pose's inverse.
                if Affine(bone.matrix).inverse().is_none() {
                    return true;
                }
                let delta = table_bone.matrix.multiply(&Affine(bone.matrix));
                deltas[index] = Some(delta);
            }
            blends_differing_deltas(
                &deltas,
                model.meshes.iter().map(|mesh| {
                    (
                        mesh.bone_group.as_slice(),
                        mesh.vertices.bone_indices.as_deref(),
                        mesh.vertices.bone_weights.as_deref(),
                    )
                }),
                |weight: f32| weight >= MIN_CARRIED_WEIGHT,
            )
        }
    }
}

/// The bone indices any mesh's bone group references.
fn used_bones<'a>(groups: impl Iterator<Item = &'a Vec<usize>>) -> BTreeSet<usize> {
    groups.flatten().copied().collect()
}

/// Whether some vertex blends two bones whose deltas differ beyond the moved tolerance.
/// `deltas` holds each model bone's delta to the target (`None` for a bone that takes no
/// part); each mesh comes as its bone group, index rows and weight rows, `weighted` telling
/// a slot that carries weight (the weight type is the format's: `u8` on Fox, `f32` on
/// pre-Fox). A weighted slot past its group counts as differing, for the importer to report.
fn blends_differing_deltas<'a, W: Copy + 'a>(
    deltas: &[Option<Affine>],
    meshes: impl Iterator<Item = (&'a [usize], Option<&'a [[u8; 4]]>, Option<&'a [[W; 4]]>)>,
    weighted: impl Fn(W) -> bool,
) -> bool {
    for (group, indices, weights) in meshes {
        let (Some(indices), Some(weights)) = (indices, weights) else {
            continue;
        };
        for (row, row_weights) in indices.iter().zip(weights) {
            let mut blended: [Option<Affine>; 4] = [None; 4];
            for (slot, (&entry, &weight)) in row.iter().zip(row_weights).enumerate() {
                if !weighted(weight) {
                    continue;
                }
                let Some(&bone) = group.get(usize::from(entry)) else {
                    return true;
                };
                blended[slot] = deltas.get(bone).copied().flatten();
            }
            for (slot, first) in blended.iter().enumerate() {
                for other in &blended[slot + 1..] {
                    if let (Some(first), Some(other)) = (first, other)
                        && bone_moved(first, other) != Some(false)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// `version_bone`, or `version_bone_hand_first` for a `skh_`-weighted model.
fn conforming<'a>(
    tables: &'a crate::skeletons::VersionSkeletons,
    hand: bool,
    name: &str,
) -> Option<&'a crate::skeletons::PesBone> {
    if hand {
        version_bone_hand_first(tables, name)
    } else {
        version_bone(tables, name)
    }
}

#[cfg(test)]
mod tests;

//! Skeleton retargeting: conforming an IR model to another PES version's skeleton. A
//! standard bone the target lacks (a thigh bone whose name is another bone's there counts as
//! lacking) folds onto the bone that takes its weight when a vertex weights it, and is dropped
//! when nothing does; every surviving standard bone whose pose
//! differs from the target's by more than `MOVED_TOLERANCE` re-binds from its source pose
//! to the target's (the `Dᵢ = B_target · B_source⁻¹` blend per vertex), and a nearer one
//! keeps its own. A same-version retarget is a no-op by construction.

use pes_version::PesVersion;

use crate::affine::Affine;
use crate::formats::ConvertError;
use crate::ir::{Bone, CanonicalModel, validate};
use crate::loss::{Finding, Subject};

use super::{
    PesBone, VersionSkeletons, fold_target, is_face_bone, is_standard, render_parent, skeletons,
    version_bone, version_bone_hand_first,
};

/// The moved threshold on a delta matrix's components, past which a bone counts as moved
/// and its vertices are re-bound. It sits above Konami's own PES 17 glove `g101`, 0.0025
/// off the hand table on three finger bones, and below the smallest difference between two versions' body tables, 0.0042 (one hem bone,
/// PES 15 against 17), so the games' own files pass and every version difference is caught.
pub(crate) const MOVED_TOLERANCE: f32 = 3e-3;

/// `target · source⁻¹`, `None` when `source` is singular.
pub(crate) fn bone_delta(source: &Affine, target: &Affine) -> Option<Affine> {
    source.inverse().map(|inverse| target.multiply(&inverse))
}

/// Whether the re-bind delta `target · source⁻¹` differs from the identity by more than
/// the moved tolerance (`None` on a singular source — an uncomparable pose).
pub(crate) fn bone_moved(source: &Affine, target: &Affine) -> Option<bool> {
    bone_delta(source, target)
        .map(|delta| delta.max_component_delta(&Affine::IDENTITY) > MOVED_TOLERANCE)
}

/// Whether `tables` holds no bone that is `bone`. The `dsk_thigh_*` name stands for two bones: one
/// at the top of the thigh on PES 2015, one halfway down it on PES 2019 and 2021. Re-bound from
/// one place to the other, it would drag the thigh's vertices with it.
fn lacks(tables: &VersionSkeletons, bone: &Bone) -> bool {
    version_bone(tables, &bone.name).is_none_or(|own| {
        bone.name.starts_with("dsk_thigh_") && bone_moved(&bone.matrix, &own.matrix) == Some(true)
    })
}

/// The Euclidean distance between two translations.
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// `v` renormalized, or `None` when it came out zero-length (the caller keeps the original).
fn normalized(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 0.0).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

/// Conforms `ir` to `target`'s skeleton: folds each standard bone the target lacks
/// onto the bone that takes its weight (an unweighted one is dropped), then re-binds
/// every surviving standard bone whose source pose (`Bone.matrix`) differs from the
/// target's by more than `MOVED_TOLERANCE`; a nearer one keeps its own.
/// Custom bones and a face's `skf_*` bones pass through with their own matrices. Takes
/// the model by value, so an error can never leave a half-retargeted model behind;
/// returns it with the losses.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(crate) fn retarget(
    mut ir: CanonicalModel,
    target: PesVersion,
) -> Result<(CanonicalModel, Vec<Finding>), ConvertError> {
    let tables = skeletons(target);
    let mut findings = Vec::new();
    // A model with `skh_` weights conforms to the `hand_*` tables: shared
    // wrist/forearm names carry a different pose there than in `body`.
    // Existence checks keep `version_bone`.
    // A face's `skf_*` bones have no conforming bone: they keep their own matrices.
    let hand = crate::ops::hand_split::has_hand_weights(&ir);
    let conforming = |name: &str| -> Option<&PesBone> {
        if is_face_bone(name) {
            None
        } else if hand {
            version_bone_hand_first(tables, name)
        } else {
            version_bone(tables, name)
        }
    };

    // ---- Fold: resolve every fold before mutating (two folds may share a target). ----
    let count = ir.bones.len();
    let weighted = |bone: usize| crate::ir::bone_is_weighted(&ir, bone, 0.0);
    // A standard bone the target lacks is removed whether or not anything weights it;
    // only a weighted one folds onto a target (`folds`), an unweighted one just
    // disappears — no finding, no appended fold-target bone.
    let mut removed = vec![false; count];
    let mut folds: Vec<Option<String>> = vec![None; count];
    for (index, bone) in ir.bones.iter().enumerate() {
        if !is_standard(&bone.name) || !lacks(tables, bone) {
            continue;
        }
        removed[index] = true;
        if !weighted(index) {
            continue;
        }
        // Follow the fold table until a name the target has; a name with no entry (or a
        // loop, which the table test forbids) falls back to the nearest target body bone.
        let mut resolved = None;
        let mut name = bone.name.as_str();
        let mut seen = vec![name];
        while let Some(next) = fold_target(name) {
            if version_bone(tables, next).is_some() {
                resolved = Some(next.to_string());
                break;
            }
            if seen.contains(&next) {
                break;
            }
            seen.push(next);
            name = next;
        }
        let (target_name, code) = match resolved {
            Some(name) => (name, "bone_folded_for_version"),
            None => {
                let point = bone.matrix.translation();
                let nearest = tables
                    .body
                    .bones
                    .iter()
                    .min_by(|a, b| {
                        distance(point, a.matrix.translation())
                            .total_cmp(&distance(point, b.matrix.translation()))
                    })
                    .expect("a version's body table is never empty");
                (nearest.name.clone(), "bone_folded_by_position")
            }
        };
        findings.push(Finding {
            code,
            subject: Subject::Bone(index),
            detail: format!("{} -> {}", bone.name, target_name),
        });
        folds[index] = Some(target_name);
    }

    if removed.iter().any(|removed| *removed) {
        // The new bone list: survivors in order (children of a removed bone take its
        // parent, chasing up past chains of removed bones), then each fold target
        // appended when absent with the target table's matrix and its render parent
        // resolved in the list built so far.
        let keep: Vec<bool> = removed.iter().map(|r| !r).collect();
        let old_to_new = crate::ir::rebuild_bone_list(&mut ir.bones, &keep);
        for name in folds.iter().flatten() {
            if ir.bones.iter().any(|bone| bone.name == *name) {
                continue;
            }
            let table_bone =
                conforming(name).expect("a resolved fold target is in the target's tables");
            let parent = render_parent(name)
                .and_then(|parent| ir.bones.iter().position(|bone| bone.name == parent));
            ir.bones.push(Bone {
                name: name.clone(),
                parent,
                matrix: table_bone.matrix,
                global_position: None,
                local_position: None,
                bounding_box: None,
            });
        }
        // The new index of each removed bone's fold target.
        let redirect: Vec<Option<usize>> = (0..count)
            .map(|old| {
                folds[old].as_ref().map(|name| {
                    ir.bones
                        .iter()
                        .position(|bone| bone.name == *name)
                        .expect("appended above")
                })
            })
            .collect();
        for mesh in &mut ir.meshes {
            crate::ir::remap_bone_group(mesh, &old_to_new, &redirect);
        }
        // A fold target just gained the removed bone's weighted vertices;
        // its cached bounding box no longer covers them — the FMDL export
        // recomputes a missing box from the weighted vertices.
        for target in redirect.iter().flatten() {
            ir.bones[*target].bounding_box = None;
        }
    }

    // ---- Re-bind: every surviving standard bone from its source pose to the target's. ----
    let mut deltas: Vec<Option<Affine>> = vec![None; ir.bones.len()];
    let mut moved = 0;
    for (index, bone) in ir.bones.iter_mut().enumerate() {
        let Some(table_bone) = conforming(&bone.name) else {
            continue;
        };
        let source = bone.matrix;
        let delta = bone_delta(&source, &table_bone.matrix)
            .ok_or(ConvertError::SingularBoneMatrix(index))?;
        if delta.max_component_delta(&Affine::IDENTITY) > MOVED_TOLERANCE {
            deltas[index] = Some(delta);
            moved += 1;
            bone.matrix = table_bone.matrix;
            bone.global_position = None;
            bone.local_position = None;
            bone.bounding_box = None;
        }
    }
    // A bone whose parent re-bound keeps a parent-relative position measured
    // against the parent's old place: clear it so the export recomputes it
    // from the model-space positions. Custom and `skf_*` bones take no part
    // in the re-bind above, but their parent's move invalidates theirs all
    // the same.
    for bone in &mut ir.bones {
        if bone.parent.is_some_and(|parent| deltas[parent].is_some()) {
            bone.local_position = None;
        }
    }
    if moved > 0 {
        // A re-posed vertex can sit on an unmoved bone's box too: every bone
        // positively weighting a moved vertex loses its cached box, which the
        // FMDL export then recomputes.
        let mut stale_boxes = vec![false; ir.bones.len()];
        for mesh in &mut ir.meshes {
            let (Some(indices), Some(weights)) =
                (&mesh.vertices.bone_indices, &mesh.vertices.bone_weights)
            else {
                continue;
            };
            for vertex in 0..mesh.vertices.len() {
                let row = &indices[vertex];
                let ws = &weights[vertex];
                let mut delta = [Affine::IDENTITY; 4];
                let mut any_moved = false;
                for (slot, &entry) in row.iter().enumerate() {
                    if ws[slot] > 0.0
                        && let Some(d) = deltas[mesh.bone_group[usize::from(entry)]]
                    {
                        delta[slot] = d;
                        any_moved = true;
                    }
                }
                if !any_moved {
                    continue;
                }
                for (slot, &entry) in row.iter().enumerate() {
                    if ws[slot] > 0.0 {
                        stale_boxes[mesh.bone_group[usize::from(entry)]] = true;
                    }
                }
                // The stored weights may not sum to 1 (validation only bounds them);
                // divide the blend by their sum so a part-weighted vertex still
                // tracks its bone's full delta instead of sinking toward the origin.
                let sum: f32 = ws.iter().sum();
                let blend = |point: [f32; 3]| -> [f32; 3] {
                    let mut out = [0.0; 3];
                    for slot in 0..4 {
                        if ws[slot] > 0.0 {
                            let moved = delta[slot].transform_point(point);
                            for axis in 0..3 {
                                out[axis] += ws[slot] * moved[axis];
                            }
                        }
                    }
                    if sum > 0.0 {
                        for component in &mut out {
                            *component /= sum;
                        }
                    }
                    out
                };
                let blend_direction = |direction: [f32; 3]| -> [f32; 3] {
                    let mut out = [0.0; 3];
                    for slot in 0..4 {
                        if ws[slot] > 0.0 {
                            let moved = delta[slot].transform_direction(direction);
                            for axis in 0..3 {
                                out[axis] += ws[slot] * moved[axis];
                            }
                        }
                    }
                    if sum > 0.0 {
                        for component in &mut out {
                            *component /= sum;
                        }
                    }
                    out
                };
                mesh.vertices.positions[vertex] = blend(mesh.vertices.positions[vertex]);
                if let Some(normals) = &mut mesh.vertices.normals {
                    let n = normals[vertex];
                    if let Some(blended) = normalized(blend_direction([n[0], n[1], n[2]])) {
                        normals[vertex] = [blended[0], blended[1], blended[2], n[3]];
                    }
                }
                if let Some(tangents) = &mut mesh.vertices.tangents {
                    let t = tangents[vertex];
                    if let Some(blended) = normalized(blend_direction([t[0], t[1], t[2]])) {
                        tangents[vertex] = [blended[0], blended[1], blended[2], t[3]];
                    }
                }
                if let Some(bitangents) = &mut mesh.vertices.bitangents {
                    let b = bitangents[vertex];
                    if let Some(blended) = normalized(blend_direction(b)) {
                        bitangents[vertex] = blended;
                    }
                }
            }
        }
        for (index, stale) in stale_boxes.iter().enumerate() {
            if *stale {
                ir.bones[index].bounding_box = None;
            }
        }
        findings.push(Finding {
            code: "skeleton_retargeted",
            subject: Subject::Model,
            detail: moved.to_string(),
        });
    }

    validate(&ir)?;
    Ok((ir, findings))
}

#[cfg(test)]
mod tests;

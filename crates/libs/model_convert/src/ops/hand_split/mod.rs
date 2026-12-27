//! The hand auto-split: separating glove geometry (vertices weighted to `skh_` hand bones)
//! from a body model. A vertex class (same position and the same positive-weight bone
//! lanes, so a UV seam stays one vertex) is selected when any entry carries weight on one of
//! the hand's `skh_` bones; the selection then grows once along faces, a face touching a
//! seed class selecting every class it touches. The glove part gets the faces fully
//! inside the selection, the body the rest, in place — no geometric cut, no
//! reweighting, positions and weights untouched.

use std::collections::HashMap;

use crate::ir::{
    Bone, CanonicalModel, Mesh, MeshGroup, Vertices, bone_is_weighted, rebuild_bone_list,
    remap_bone_group, validate,
};
use crate::skeletons::is_body_only;

/// Which hand a bone or a split part belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hand {
    /// `_l` suffixed.
    Left,
    /// `_r` suffixed.
    Right,
}

/// A model split at the wrists: the body keeps every face not fully inside a hand
/// selection; a glove is `Some` only when its hand had weighted `skh_`
/// vertices.
#[derive(Debug, Clone, PartialEq)]
pub struct HandSplit {
    /// The model with the hand geometry removed.
    pub body: CanonicalModel,
    /// The left-hand part, when any vertex weights an `skh_*_l` bone.
    pub glove_l: Option<CanonicalModel>,
    /// The right-hand part, when any vertex weights an `skh_*_r` bone.
    pub glove_r: Option<CanonicalModel>,
}

/// Whether `bone` is a hand-skeleton-exclusive bone (`skh_` prefix) and for which hand
/// (`_l` / `_r` suffix); `None` for every other name.
fn hand_of(bone: &str) -> Option<Hand> {
    if !bone.starts_with("skh_") {
        return None;
    }
    if bone.ends_with("_l") {
        Some(Hand::Left)
    } else if bone.ends_with("_r") {
        Some(Hand::Right)
    } else {
        None
    }
}

/// The smallest `f32` weight that counts as a slot carrying weight, in the hand detectors
/// and the conversion pre-check: half of Fox's 1/255 weight step, so a weight the Fox format
/// would round to zero carries nothing on either engine. Community exporters leave float
/// noise on the unused slots of a vertex weighted fully to one bone (2^-24 on the other
/// leg's bone, on 225 vertices of the tracer's boots), which moves the drawn vertex by a
/// negligible amount; with `> 0.0` one such slot on a hand bone would make a body a hand
/// model, and the pre-check would flag such a model on every version.
pub(crate) const MIN_CARRIED_WEIGHT: f32 = 0.5 / 255.0;

/// Whether any vertex carries weight (at least [`MIN_CARRIED_WEIGHT`]) on a hand bone.
/// Names in a bone list do not count, weights do.
pub(crate) fn has_hand_weights(ir: &CanonicalModel) -> bool {
    ir.meshes.iter().any(|mesh| {
        let (Some(indices), Some(weights)) =
            (&mesh.vertices.bone_indices, &mesh.vertices.bone_weights)
        else {
            return false;
        };
        indices.iter().zip(weights).any(|(row, ws)| {
            row.iter().enumerate().any(|(slot, &entry)| {
                ws[slot] >= MIN_CARRIED_WEIGHT
                    && hand_of(&ir.bones[mesh.bone_group[usize::from(entry)]].name).is_some()
            })
        })
    })
}

/// Whether the FMDL `model` carries a positive weight on a hand-skeleton bone (`skh_*_l` or
/// `skh_*_r`), the hand auto-split's detection rule: read from the model's own bone weights
/// and bone names, with no IR import, and only a weighted slot counts, so a hand bone that
/// a bone group lists without any vertex weighing on it does not.
pub fn fox_has_hand_weights(model: &::fmdl::Model) -> bool {
    model.meshes.iter().any(|mesh| {
        let (Some(indices), Some(weights)) =
            (&mesh.vertices.bone_indices, &mesh.vertices.bone_weights)
        else {
            return false;
        };
        indices.iter().zip(weights).any(|(row, ws)| {
            row.iter().enumerate().any(|(slot, &entry)| {
                ws[slot] > 0
                    && mesh
                        .bone_group
                        .get(usize::from(entry))
                        .and_then(|&bone| model.bones.get(bone))
                        .is_some_and(|bone| hand_of(&bone.name).is_some())
            })
        })
    })
}

/// Whether the pre-Fox `model` (a `.model`) carries weight (half a Fox weight step or more,
/// so exporter float noise does not count) on a hand-skeleton bone (`skh_*_l` or
/// `skh_*_r`), the hand auto-split's detection rule: read from the model's own bone weights
/// and bone names, with no IR import, and only a weighted slot counts, so a hand bone that a
/// bone group lists without any vertex weighing on it does not. A model with no bone weights
/// at all has none.
pub fn prefox_has_hand_weights(model: &::pes_model::model::Model) -> bool {
    prefox_weighs_on(model, |bone| hand_of(bone).is_some())
}

/// Whether the pre-Fox `model` (a `.model`) carries weight on a body-only bone, one that some
/// version's body skeleton has and the hand skeletons lack (an elbow, an upper arm, a leg).
/// Weights are read as [`prefox_has_hand_weights`] reads them. Fox draws a glove with the hand
/// skeleton, so a hand model for which this holds has parts a glove cannot show. A custom bone
/// and a face bone (`skf_*`) are in no body skeleton, so neither is one.
pub fn prefox_has_body_only_weights(model: &::pes_model::model::Model) -> bool {
    prefox_weighs_on(model, is_body_only)
}

/// Whether a vertex of `model` carries weight, at least [`MIN_CARRIED_WEIGHT`], on a bone whose
/// name `wanted` accepts.
fn prefox_weighs_on(model: &::pes_model::model::Model, wanted: fn(&str) -> bool) -> bool {
    // Asked once per bone, not once per weight: `is_body_only` searches every version's table.
    let wanted: Vec<bool> = model.bones.iter().map(|bone| wanted(&bone.name)).collect();
    if !wanted.contains(&true) {
        return false;
    }
    model.meshes.iter().any(|mesh| {
        let (Some(indices), Some(weights)) =
            (&mesh.vertices.bone_indices, &mesh.vertices.bone_weights)
        else {
            return false;
        };
        indices.iter().zip(weights).any(|(row, ws)| {
            row.iter().enumerate().any(|(slot, &entry)| {
                ws[slot] >= MIN_CARRIED_WEIGHT
                    && mesh
                        .bone_group
                        .get(usize::from(entry))
                        .and_then(|&bone| wanted.get(bone))
                        .is_some_and(|&wanted| wanted)
            })
        })
    })
}

/// The topological identity key: position bits, then each positive-weight bone
/// lane's index and weight bits in lane order — the same fields
/// `fmdl::ops::vertex_enc`'s `topological_key` groups on, a zero-weight lane
/// contributing nothing (a stale index there must not split one vertex's
/// loops). UVs are deliberately absent: a UV seam is two entries, one
/// topological vertex. `(0, 0)` lanes are the unused tail: a real lane always
/// carries a nonzero weight.
#[derive(PartialEq, Eq, Hash)]
struct ClassKey {
    position: [u32; 3],
    lanes: [(u8, u32); 4],
}

fn class_key(mesh: &Mesh, index: usize) -> ClassKey {
    let vertices = &mesh.vertices;
    let mut lanes = [(0u8, 0u32); 4];
    if let (Some(indices), Some(weights)) = (&vertices.bone_indices, &vertices.bone_weights) {
        let mut lane = 0;
        for slot in 0..4 {
            if weights[index][slot] > 0.0 {
                lanes[lane] = (indices[index][slot], weights[index][slot].to_bits());
                lane += 1;
            }
        }
    }
    ClassKey {
        position: vertices.positions[index].map(f32::to_bits),
        lanes,
    }
}

/// The entry → topological-class map for `mesh`: entries sharing the
/// [`class_key`] fields are one vertex.
fn classes(mesh: &Mesh) -> Vec<usize> {
    let mut ids: HashMap<ClassKey, usize> = HashMap::new();
    let mut class = Vec::with_capacity(mesh.vertices.len());
    for index in 0..mesh.vertices.len() {
        let next = ids.len();
        class.push(*ids.entry(class_key(mesh, index)).or_insert(next));
    }
    class
}

/// The per-class selection for `hand` on `mesh`: seeds (a carried weight on a slot
/// whose group bone is `hand`'s) grown once along `grow_faces` — the faces still
/// present, which for the right hand excludes what the left separation took.
/// `class` is the entry → class map from [`classes`]; the returned vector is
/// indexed by class.
fn selected(
    mesh: &Mesh,
    class: &[usize],
    bones: &[Bone],
    hand: Hand,
    grow_faces: &[[u16; 3]],
) -> Vec<bool> {
    let classes = class.iter().copied().max().map_or(0, |max| max + 1);
    let mut sel = vec![false; classes];
    if let (Some(indices), Some(weights)) =
        (&mesh.vertices.bone_indices, &mesh.vertices.bone_weights)
    {
        for (vertex, (row, ws)) in indices.iter().zip(weights).enumerate() {
            sel[class[vertex]] |= row.iter().enumerate().any(|(slot, &entry)| {
                ws[slot] >= MIN_CARRIED_WEIGHT
                    && hand_of(&bones[mesh.bone_group[usize::from(entry)]].name) == Some(hand)
            });
        }
    }
    // Grow once: one pass over the faces against the seed set (chaining off a
    // just-grown class would be a flood fill, not one Select More).
    let seeds = sel.clone();
    for face in grow_faces {
        if face.iter().any(|&i| seeds[class[usize::from(i)]]) {
            for &i in face {
                sel[class[usize::from(i)]] = true;
            }
        }
    }
    sel
}

/// `mesh` restricted to `faces`, vertices re-indexed in first-use order and every present
/// vertex column copied.
fn part_mesh(mesh: &Mesh, faces: &[[u16; 3]]) -> Mesh {
    // `None` = not emitted yet; a u16 face table can name at most 65,536 distinct
    // vertices, so `u16::MAX` is free to mean a real index only through Option.
    let mut remap: Vec<Option<u16>> = vec![None; mesh.vertices.len()];
    let mut order: Vec<usize> = Vec::new();
    let faces: Vec<[u16; 3]> = faces
        .iter()
        .map(|face| {
            face.map(|i| {
                let i = usize::from(i);
                *remap[i].get_or_insert_with(|| {
                    let new = u16::try_from(order.len())
                        .expect("u16 face indices admit at most 65,536 vertices");
                    order.push(i);
                    new
                })
            })
        })
        .collect();
    fn take<T: Clone>(column: &[T], order: &[usize]) -> Vec<T> {
        order.iter().map(|&i| column[i].clone()).collect()
    }
    let v = &mesh.vertices;
    Mesh {
        vertices: Vertices {
            positions: take(&v.positions, &order),
            normals: v.normals.as_ref().map(|c| take(c, &order)),
            tangents: v.tangents.as_ref().map(|c| take(c, &order)),
            bitangents: v.bitangents.as_ref().map(|c| take(c, &order)),
            colors: v.colors.as_ref().map(|c| take(c, &order)),
            uvs: v.uvs.iter().map(|set| take(set, &order)).collect(),
            uv_high_precision: v.uv_high_precision.clone(),
            bone_indices: v.bone_indices.as_ref().map(|c| take(c, &order)),
            bone_weights: v.bone_weights.as_ref().map(|c| take(c, &order)),
            bone_weight_width: v.bone_weight_width,
        },
        faces,
        bone_group: mesh.bone_group.clone(),
        material: mesh.material,
        extension_headers: mesh.extension_headers.clone(),
        // Kept: the author set it by hand, it bounds every part cut from the mesh, and a box
        // recomputed from the part's vertices would undo it (as for an anti-blur copy).
        custom_bounding_box: mesh.custom_bounding_box,
    }
}

/// The model made of the mesh parts `parts` gives (`None` drops the mesh): mesh indices
/// in groups remap, a group survives when it lists a surviving mesh or is an ancestor of
/// one, and unused bones, materials and textures are pruned — a glove keeps only the
/// materials its faces use. Extension headers and the source format copy whole.
fn assemble(source: &CanonicalModel, parts: Vec<Option<Mesh>>) -> CanonicalModel {
    let mut mesh_of = vec![usize::MAX; source.meshes.len()];
    let mut meshes = Vec::new();
    for (old, part) in parts.into_iter().enumerate() {
        if let Some(mesh) = part {
            mesh_of[old] = meshes.len();
            meshes.push(mesh);
        }
    }
    // Parents precede children, so one reverse pass decides a group's survival.
    let mut keep = vec![false; source.mesh_groups.len()];
    for g in (0..source.mesh_groups.len()).rev() {
        keep[g] = source.mesh_groups[g]
            .meshes
            .iter()
            .any(|&m| mesh_of[m] != usize::MAX)
            || source
                .mesh_groups
                .iter()
                .enumerate()
                .skip(g + 1)
                .any(|(h, child)| keep[h] && child.parent == Some(g));
    }
    let mut group_of = vec![usize::MAX; source.mesh_groups.len()];
    let mut groups = Vec::new();
    for (g, group) in source.mesh_groups.iter().enumerate() {
        if !keep[g] {
            continue;
        }
        group_of[g] = groups.len();
        groups.push(MeshGroup {
            name: group.name.clone(),
            parent: group.parent.map(|p| group_of[p]),
            meshes: group
                .meshes
                .iter()
                .filter_map(|&m| (mesh_of[m] != usize::MAX).then_some(mesh_of[m]))
                .collect(),
            visible: group.visible,
        });
    }
    let mut model = CanonicalModel {
        bones: source.bones.clone(),
        meshes,
        mesh_groups: groups,
        materials: source.materials.clone(),
        textures: source.textures.clone(),
        extension_headers: source.extension_headers.clone(),
        source_format: source.source_format,
    };
    // Prune unused bones, a weight below the split's own threshold counting as
    // none (exporter float noise on a body vertex must not keep a hand bone on
    // the body); slots pointing at a dropped bone are unweighted by
    // construction and become index 0, weight 0.
    let keep_bone: Vec<bool> = (0..model.bones.len())
        .map(|bone| bone_is_weighted(&model, bone, MIN_CARRIED_WEIGHT))
        .collect();
    let old_to_new = rebuild_bone_list(&mut model.bones, &keep_bone);
    // A surviving bone's box bounded the whole model's weighted vertices;
    // the part's export recomputes it from its own.
    for bone in &mut model.bones {
        bone.bounding_box = None;
    }
    let no_redirect = vec![None; old_to_new.len()];
    for mesh in &mut model.meshes {
        remap_bone_group(mesh, &old_to_new, &no_redirect);
    }
    // Materials and textures prune the same way: a part keeps only what its
    // meshes reference, indices remapped to the smaller lists.
    let mut material_of = vec![usize::MAX; model.materials.len()];
    let mut materials = Vec::new();
    for (old, material) in model.materials.iter().enumerate() {
        if model.meshes.iter().any(|mesh| mesh.material == old) {
            material_of[old] = materials.len();
            materials.push(material.clone());
        }
    }
    for mesh in &mut model.meshes {
        mesh.material = material_of[mesh.material];
    }
    let mut used = vec![false; model.textures.len()];
    for material in &materials {
        for &(_, index) in &material.textures {
            used[index] = true;
        }
        if let Some(fox) = &material.fox {
            for &(_, index) in &fox.textures {
                used[index] = true;
            }
        }
        if let Some(prefox) = &material.prefox {
            for &(_, index) in &prefox.textures {
                used[index] = true;
            }
        }
    }
    let mut texture_of = vec![usize::MAX; model.textures.len()];
    let mut textures = Vec::new();
    for (old, texture) in model.textures.iter().enumerate() {
        if used[old] {
            texture_of[old] = textures.len();
            textures.push(texture.clone());
        }
    }
    for material in &mut materials {
        for (_, index) in &mut material.textures {
            *index = texture_of[*index];
        }
        if let Some(fox) = &mut material.fox {
            for (_, index) in &mut fox.textures {
                *index = texture_of[*index];
            }
        }
        if let Some(prefox) = &mut material.prefox {
            for (_, index) in &mut prefox.textures {
                *index = texture_of[*index];
            }
        }
    }
    model.materials = materials;
    model.textures = textures;
    validate(&model).expect("hand split keeps a consistent IR");
    model
}

/// Select, grow once, then separate, per hand in turn
/// (`spec/model_conversion/hand_split.md` "Split"): the left hand first, then the right hand on what the left separation left, so a
/// face fully selected by both goes to `glove_l` only and is never duplicated.
pub fn split_by_skeleton_group(ir: &CanonicalModel) -> HandSplit {
    if !has_hand_weights(ir) {
        return HandSplit {
            body: ir.clone(),
            glove_l: None,
            glove_r: None,
        };
    }
    // Selections run over topological classes: two entries at a UV seam are one vertex,
    // so a class is selected or not, never half.
    let class: Vec<Vec<usize>> = ir.meshes.iter().map(classes).collect();
    let sel_l: Vec<Vec<bool>> = ir
        .meshes
        .iter()
        .enumerate()
        .map(|(m, mesh)| selected(mesh, &class[m], &ir.bones, Hand::Left, &mesh.faces))
        .collect();
    // What the left separation leaves.
    let remaining: Vec<Vec<[u16; 3]>> = ir
        .meshes
        .iter()
        .enumerate()
        .map(|(m, mesh)| {
            mesh.faces
                .iter()
                .copied()
                .filter(|f| !f.iter().all(|&i| sel_l[m][class[m][usize::from(i)]]))
                .collect()
        })
        .collect();
    let sel_r: Vec<Vec<bool>> = ir
        .meshes
        .iter()
        .enumerate()
        .map(|(m, mesh)| selected(mesh, &class[m], &ir.bones, Hand::Right, &remaining[m]))
        .collect();
    // A face goes to a glove when all three corners' classes are in its
    // selection; every other remaining face stays with the body.
    let part = |mesh: &Mesh, faces: Vec<[u16; 3]>| -> Option<Mesh> {
        (!faces.is_empty()).then(|| part_mesh(mesh, &faces))
    };
    let mut glove_l = Vec::with_capacity(ir.meshes.len());
    let mut glove_r = Vec::with_capacity(ir.meshes.len());
    let mut body_parts = Vec::with_capacity(ir.meshes.len());
    for (m, mesh) in ir.meshes.iter().enumerate() {
        glove_l.push(part(
            mesh,
            mesh.faces
                .iter()
                .copied()
                .filter(|f| f.iter().all(|&i| sel_l[m][class[m][usize::from(i)]]))
                .collect(),
        ));
        glove_r.push(part(
            mesh,
            remaining[m]
                .iter()
                .copied()
                .filter(|f| f.iter().all(|&i| sel_r[m][class[m][usize::from(i)]]))
                .collect(),
        ));
        body_parts.push(part(
            mesh,
            remaining[m]
                .iter()
                .copied()
                .filter(|f| !f.iter().all(|&i| sel_r[m][class[m][usize::from(i)]]))
                .collect(),
        ));
    }
    HandSplit {
        body: assemble(ir, body_parts),
        glove_l: glove_l
            .iter()
            .any(Option::is_some)
            .then(|| assemble(ir, glove_l)),
        glove_r: glove_r
            .iter()
            .any(Option::is_some)
            .then(|| assemble(ir, glove_r)),
    }
}

#[cfg(test)]
mod tests;

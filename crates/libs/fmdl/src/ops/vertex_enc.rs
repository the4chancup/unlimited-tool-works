//! Vertex-loop preservation: FMDL stores vertex/face geometry only, so a
//! Blender-style vertex with several loops becomes several FMDL vertices
//! sharing a *topological key* (position plus each positive-weight bone
//! lane's stored index and weight — a zero-weight lane contributes
//! nothing). The vertex/loop relation is encoded in the
//! vertex order: consecutive vertices with equal topological keys and
//! strictly increasing *nontopological encoding* (normal, color, uv maps in
//! order, tangent — the stored bytes concatenated) are loops of one vertex.
//! The `vertex-loop-preservation` extension flag marks files written under
//! this convention.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::format::f16::f32_to_f16;
use crate::format::{FmdlError, MeshVertices};
use crate::model::{Mesh, Model};

/// For every vertex of `mesh`, the index of the vertex it is a loop of
/// (its own index when it starts a run), read off the ordering convention.
/// The mesh is not changed; meaningful when
/// `Model::extensions.vertex_loop_preservation` is set, otherwise every
/// vertex owns itself except where the convention happens to hold by
/// chance. A mesh whose `validate_vertices` fails is an error, never a
/// panic.
pub fn decode(mesh: &Mesh) -> Result<Vec<usize>, FmdlError> {
    mesh.validate_vertices()?;
    let vertices = &mesh.vertices;
    let count = vertices.positions.len();
    let topological: Vec<Vec<u8>> = (0..count)
        .map(|index| topological_key(vertices, index))
        .collect();
    let nontopological: Vec<Vec<u8>> = (0..count)
        .map(|index| nontopological_encoding(vertices, index))
        .collect();
    let mut owner = Vec::with_capacity(count);
    for index in 0..count {
        if index > 0
            && topological[index] == topological[index - 1]
            && nontopological[index - 1] < nontopological[index]
        {
            owner.push(owner[index - 1]);
        } else {
            owner.push(index);
        }
    }
    Ok(owner)
}

/// Reorders `mesh.vertices` and remaps `mesh.faces` so that, per `owner`
/// (same shape as `decode`'s result), the loops of one vertex are
/// contiguous in increasing nontopological order, identical loops collapse
/// to one, and distinct vertices that share a topological key are ordered
/// by decreasing first loop encoding (so they are never read as one
/// vertex). Returns the owner map of the new order. `owner.len() != vertex
/// count` or an owner index out of range -> `FmdlError::VertexMismatch`.
/// A mesh whose `validate_vertices` fails is an error, never a panic.
pub fn encode(mesh: &mut Mesh, owner: &[usize]) -> Result<Vec<usize>, FmdlError> {
    mesh.validate_vertices()?;
    let count = mesh.vertices.positions.len();
    if owner.len() != count {
        return Err(FmdlError::VertexMismatch(
            "owner map length does not match vertex count",
        ));
    }
    if owner.iter().any(|index| *index >= count) {
        return Err(FmdlError::VertexMismatch("owner index out of range"));
    }
    let vertices = &mesh.vertices;
    let topological: Vec<Vec<u8>> = (0..count)
        .map(|index| topological_key(vertices, index))
        .collect();
    for (index, &vertex) in owner.iter().enumerate() {
        if topological[index] != topological[vertex] {
            return Err(FmdlError::VertexMismatch(
                "owner map joins vertices with different topological keys",
            ));
        }
    }
    let nontopological: Vec<Vec<u8>> = (0..count)
        .map(|index| nontopological_encoding(vertices, index))
        .collect();

    // Owner -> its loops, in original order. Identical loops collapse to
    // the first occurrence; survivors sort by increasing encoding.
    let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, vertex) in owner.iter().enumerate() {
        members.entry(*vertex).or_default().push(index);
    }
    let mut collapsed_to: Vec<usize> = (0..count).collect();
    for loops in members.values_mut() {
        let mut seen: HashMap<&[u8], usize> = HashMap::new();
        let mut kept = Vec::with_capacity(loops.len());
        for index in loops.iter() {
            match seen.get(nontopological[*index].as_slice()) {
                Some(kept_index) => collapsed_to[*index] = *kept_index,
                None => {
                    seen.insert(&nontopological[*index], *index);
                    kept.push(*index);
                }
            }
        }
        kept.sort_by(|a, b| nontopological[*a].cmp(&nontopological[*b]));
        *loops = kept;
    }

    // Topological key -> owners, ordered by decreasing first-loop encoding
    // so that distinct vertices can never read as one vertex's loops.
    let mut key_owners: HashMap<&[u8], Vec<usize>> = HashMap::new();
    for vertex in members.keys() {
        key_owners
            .entry(&topological[*vertex])
            .or_default()
            .push(*vertex);
    }
    for owners in key_owners.values_mut() {
        owners.sort_by(|a, b| nontopological[members[b][0]].cmp(&nontopological[members[a][0]]));
    }

    // Emit in original order: the first time a topological key appears,
    // all its owners' loops come out contiguously.
    let mut order: Vec<usize> = Vec::with_capacity(count);
    let mut new_owner: Vec<usize> = Vec::with_capacity(count);
    let mut seen_keys: HashSet<&[u8]> = HashSet::new();
    for index in 0..count {
        if seen_keys.insert(&topological[index]) {
            for vertex in &key_owners[topological[index].as_slice()] {
                let run_start = order.len();
                for loop_index in &members[vertex] {
                    order.push(*loop_index);
                    new_owner.push(run_start);
                }
            }
        }
    }

    let mut new_index = vec![0usize; count];
    for (index, vertex) in order.iter().enumerate() {
        new_index[*vertex] = index;
    }

    // The remapped faces are fallible; compute them before anything is
    // permuted, so an error leaves the mesh untouched.
    let new_faces = mesh
        .faces
        .iter()
        .map(|face| {
            let mut mapped = [0u16; 3];
            for (slot, &index) in mapped.iter_mut().zip(face) {
                *slot = u16::try_from(new_index[collapsed_to[usize::from(index)]])
                    .map_err(|_| FmdlError::TooManyVertices(count))?;
            }
            Ok(mapped)
        })
        .collect::<Result<Vec<_>, FmdlError>>()?;

    fn permute<T: Clone>(values: &mut Vec<T>, order: &[usize]) {
        *values = order.iter().map(|index| values[*index].clone()).collect();
    }
    let vertices = &mut mesh.vertices;
    permute(&mut vertices.positions, &order);
    if let Some(normals) = &mut vertices.normals {
        permute(normals, &order);
    }
    if let Some(tangents) = &mut vertices.tangents {
        permute(tangents, &order);
    }
    if let Some(colors) = &mut vertices.colors {
        permute(colors, &order);
    }
    for uvs in &mut vertices.uvs {
        permute(uvs, &order);
    }
    if let Some(weights) = &mut vertices.bone_weights {
        permute(weights, &order);
    }
    if let Some(indices) = &mut vertices.bone_indices {
        permute(indices, &order);
    }
    mesh.faces = new_faces;
    Ok(new_owner)
}

/// `encode` on every mesh (owners per mesh) and sets
/// `extensions.vertex_loop_preservation`.
pub fn encode_model(
    model: &mut Model,
    owners: &[Vec<usize>],
) -> Result<Vec<Vec<usize>>, FmdlError> {
    model.validate()?;
    if owners.len() != model.meshes.len() {
        return Err(FmdlError::VertexMismatch(
            "owner maps do not match the mesh count",
        ));
    }
    let mut result = Vec::with_capacity(owners.len());
    for (mesh, owner) in model.meshes.iter_mut().zip(owners) {
        result.push(encode(mesh, owner)?);
    }
    model.extensions.vertex_loop_preservation = true;
    Ok(result)
}

/// `decode` on every mesh when the extension is declared; identity maps
/// otherwise. An invalid model is an error, never a panic.
pub fn decode_model(model: &Model) -> Result<Vec<Vec<usize>>, FmdlError> {
    model.validate()?;
    model
        .meshes
        .iter()
        .map(|mesh| {
            if model.extensions.vertex_loop_preservation {
                decode(mesh)
            } else {
                Ok((0..mesh.vertices.positions.len()).collect())
            }
        })
        .collect()
}

/// Position plus each positive-weight lane's (bone index, weight) as the
/// bytes the file stores, in lane order; a zero-weight lane — whose index
/// a split rewrites — contributes nothing.
pub(crate) fn topological_key(vertices: &MeshVertices, index: usize) -> Vec<u8> {
    let mut key = Vec::new();
    for component in vertices.positions[index] {
        key.extend(component.to_le_bytes());
    }
    if let (Some(weights), Some(indices)) = (&vertices.bone_weights, &vertices.bone_indices) {
        for lane in 0..4 {
            if weights[index][lane] > 0 {
                key.push(indices[index][lane]);
                key.push(weights[index][lane]);
            }
        }
    }
    key
}

/// Normal, color, uv maps in order, tangent — the stored bytes,
/// concatenated.
pub(crate) fn nontopological_encoding(vertices: &MeshVertices, index: usize) -> Vec<u8> {
    let mut encoding = Vec::new();
    if let Some(normals) = &vertices.normals {
        for component in normals[index] {
            encoding.extend(f32_to_f16(component).to_le_bytes());
        }
    }
    if let Some(colors) = &vertices.colors {
        encoding.extend(colors[index]);
    }
    for (map, uvs) in vertices.uvs.iter().enumerate() {
        if vertices.uv_high_precision[map] {
            encoding.extend(uvs[index][0].to_le_bytes());
            encoding.extend(uvs[index][1].to_le_bytes());
        } else {
            encoding.extend(f32_to_f16(uvs[index][0]).to_le_bytes());
            encoding.extend(f32_to_f16(uvs[index][1]).to_le_bytes());
        }
    }
    if let Some(tangents) = &vertices.tangents {
        for component in tangents[index] {
            encoding.extend(f32_to_f16(component).to_le_bytes());
        }
    }
    encoding
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::FmdlFile;
    use crate::model::{Extensions, MaterialInstance};
    use std::collections::BTreeSet;

    const ORAL: &[u8] = include_bytes!("../../tests/fixtures/addon_oral.fmdl");
    const FIXTURES: &[&[u8]] = &[
        include_bytes!("../../tests/fixtures/konami_highneck.fmdl"),
        include_bytes!("../../tests/fixtures/konami_mouth.fmdl"),
        include_bytes!("../../tests/fixtures/konami_au_Low_parts.fmdl"),
        ORAL,
        include_bytes!("../../tests/fixtures/addon_placeholder.fmdl"),
    ];

    fn load(bytes: &[u8]) -> Model {
        Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap()
    }

    /// The partition an owner map describes: owner -> its members.
    fn partition(owner: &[usize]) -> BTreeSet<BTreeSet<usize>> {
        let mut groups: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (index, vertex) in owner.iter().enumerate() {
            groups.entry(*vertex).or_default().insert(index);
        }
        groups.values().cloned().collect()
    }

    #[test]
    fn decode_maps_are_well_formed() {
        for bytes in FIXTURES {
            let model = load(bytes);
            for mesh in &model.meshes {
                let owner = decode(mesh).unwrap();
                for (index, vertex) in owner.iter().enumerate() {
                    assert!(*vertex <= index);
                    assert_eq!(owner[*vertex], *vertex);
                }
                // Each run of equal owners is contiguous.
                for index in 1..owner.len() {
                    if owner[index] == owner[index - 1] {
                        continue;
                    }
                    assert!(!owner[index..].contains(&owner[index - 1]));
                }
            }
        }
    }

    /// A synthetic unskinned mesh: A0, B0, A1, B1 where A's vertices share
    /// a position and differ in uv, B's likewise.
    fn loop_mesh(identical_a: bool) -> Mesh {
        let position_a = [1.0f32, 2.0, 3.0];
        let position_b = [4.0f32, 5.0, 6.0];
        let uv = |u: f32| [u, 0.25f32];
        Mesh {
            vertices: MeshVertices {
                positions: vec![position_a, position_b, position_a, position_b],
                normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 4]),
                uvs: vec![vec![
                    uv(0.0),
                    uv(0.0),
                    if identical_a { uv(0.0) } else { uv(1.0) },
                    uv(1.0),
                ]],
                uv_high_precision: vec![true],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 2], [1, 3, 2]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        }
    }

    /// The (position, uv) each face corner resolves to, as bit patterns so
    /// the tuples order.
    fn face_tuples(mesh: &Mesh) -> BTreeSet<Vec<([u32; 3], [u32; 2])>> {
        mesh.faces
            .iter()
            .map(|face| {
                face.iter()
                    .map(|index| {
                        (
                            mesh.vertices.positions[usize::from(*index)].map(f32::to_bits),
                            mesh.vertices.uvs[0][usize::from(*index)].map(f32::to_bits),
                        )
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn encode_groups_loops_of_one_vertex() {
        let mut mesh = loop_mesh(false);
        let faces_before = face_tuples(&mesh);
        let owner = encode(&mut mesh, &[0, 1, 0, 1]).unwrap();
        assert_eq!(mesh.vertices.positions.len(), 4);
        assert_eq!(owner, [0, 0, 2, 2]);
        // A's loops first (topological key met at vertex 0), each pair in
        // increasing uv order.
        assert_eq!(mesh.vertices.positions[0], [1.0, 2.0, 3.0]);
        assert_eq!(mesh.vertices.positions[1], [1.0, 2.0, 3.0]);
        assert_eq!(mesh.vertices.positions[2], [4.0, 5.0, 6.0]);
        assert_eq!(mesh.vertices.positions[3], [4.0, 5.0, 6.0]);
        assert!(mesh.vertices.uvs[0][0][0] < mesh.vertices.uvs[0][1][0]);
        assert!(mesh.vertices.uvs[0][2][0] < mesh.vertices.uvs[0][3][0]);
        // The decoded partition matches what was passed in: A's loops and
        // B's loops each sit under one owner.
        assert_eq!(decode(&mesh).unwrap(), owner);
        assert_eq!(face_tuples(&mesh), faces_before);
    }

    #[test]
    fn encode_collapses_identical_loops() {
        let mut mesh = loop_mesh(true);
        let faces_before = face_tuples(&mesh);
        let owner = encode(&mut mesh, &[0, 1, 0, 1]).unwrap();
        assert_eq!(mesh.vertices.positions.len(), 3);
        // A has a single loop left, owning itself.
        assert_eq!(owner, [0, 1, 1]);
        assert_eq!(face_tuples(&mesh), faces_before);
    }

    #[test]
    fn distinct_vertices_with_equal_keys_stay_distinct() {
        // Two owners sharing a position: the decreasing first-loop order
        // keeps them from reading as one vertex.
        let mut mesh = Mesh {
            vertices: MeshVertices {
                positions: vec![[1.0, 2.0, 3.0], [1.0, 2.0, 3.0]],
                normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 2]),
                uvs: vec![vec![[0.0, 0.0], [1.0, 0.0]]],
                uv_high_precision: vec![true],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 0]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        let owner = encode(&mut mesh, &[0, 1]).unwrap();
        // The vertex with the larger loop encoding comes first.
        assert_eq!(mesh.vertices.uvs[0][0], [1.0, 0.0]);
        assert_eq!(mesh.vertices.uvs[0][1], [0.0, 0.0]);
        assert_eq!(owner, [0, 1]);
        // decode still separates them into two vertices.
        let decoded = decode(&mesh).unwrap();
        assert_eq!(decoded, [0, 1]);
        assert_eq!(partition(&decoded).len(), 2);
    }

    #[test]
    fn encode_orders_an_owners_loops_by_encoding() {
        // Two loops of one vertex arrive in decreasing uv order: the kept
        // loops still come out increasing, so a later `decode` reads them
        // as one vertex's run.
        let mut mesh = Mesh {
            vertices: MeshVertices {
                positions: vec![[1.0, 2.0, 3.0], [1.0, 2.0, 3.0]],
                normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 2]),
                uvs: vec![vec![[1.0, 0.0], [0.0, 0.0]]],
                uv_high_precision: vec![true],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 0]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        let owner = encode(&mut mesh, &[0, 0]).unwrap();
        assert_eq!(mesh.vertices.uvs[0], vec![[0.0, 0.0], [1.0, 0.0]]);
        assert_eq!(owner, [0, 0]);
        assert_eq!(decode(&mesh).unwrap(), [0, 0]);
    }

    #[test]
    fn model_level_round_trip() {
        let mut model = load(ORAL);
        let owners = decode_model(&model).unwrap();
        let new_owners = encode_model(&mut model, &owners).unwrap();
        assert!(model.extensions.vertex_loop_preservation);
        assert_eq!(
            new_owners
                .iter()
                .map(|owner| partition(owner))
                .collect::<Vec<_>>(),
            owners
                .iter()
                .map(|owner| partition(owner))
                .collect::<Vec<_>>()
        );
        let again = Model::from_file(&model.to_file().unwrap()).unwrap();
        assert!(again.extensions.vertex_loop_preservation);
        assert_eq!(
            decode_model(&again)
                .unwrap()
                .iter()
                .map(|owner| partition(owner))
                .collect::<Vec<_>>(),
            owners
                .iter()
                .map(|owner| partition(owner))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn owner_errors() {
        let mut mesh = loop_mesh(false);
        assert!(matches!(
            encode(&mut mesh, &[0, 1, 0]),
            Err(FmdlError::VertexMismatch(_))
        ));
        assert!(matches!(
            encode(&mut mesh, &[0, 1, 0, 9]),
            Err(FmdlError::VertexMismatch(_))
        ));
    }

    #[test]
    fn encode_rejects_a_face_index_at_the_vertex_count() {
        let mut mesh = loop_mesh(false);
        mesh.faces[0][0] = 4;
        assert!(matches!(
            encode(&mut mesh, &[0, 1, 0, 1]),
            Err(FmdlError::BadReference {
                what: "face vertex",
                index: 4
            })
        ));
    }

    #[test]
    fn decode_rejects_a_short_attribute() {
        let mut mesh = loop_mesh(false);
        mesh.vertices.normals.as_mut().unwrap().pop();
        assert!(matches!(
            decode(&mesh),
            Err(FmdlError::VertexMismatch("attribute count mismatch"))
        ));
    }

    #[test]
    fn decode_keeps_distinct_and_equal_encodings_apart() {
        // Different positions: never one vertex's loops.
        let mesh = loop_mesh(false);
        let owner = decode(&mesh).unwrap();
        assert_eq!(owner[0], 0);
        assert_ne!(owner[1], owner[2]); // B's vertices differ in position

        // Two vertices identical in every stored byte do not merge: an
        // equal encoding is not *increasing*.
        let mesh = Mesh {
            vertices: MeshVertices {
                positions: vec![[1.0, 2.0, 3.0], [1.0, 2.0, 3.0]],
                normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 2]),
                uvs: vec![vec![[0.0, 0.0], [0.0, 0.0]]],
                uv_high_precision: vec![true],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 0]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        assert_eq!(decode(&mesh).unwrap(), [0, 1]);
    }

    #[test]
    fn owner_map_cannot_join_different_keys() {
        // owners [0, 0, 2] over three distinct positions joins vertex 1
        // under an owner of a different topological key.
        let mut mesh = Mesh {
            vertices: MeshVertices {
                positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 2]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        assert!(matches!(
            encode(&mut mesh, &[0, 0, 2]),
            Err(FmdlError::VertexMismatch(
                "owner map joins vertices with different topological keys"
            ))
        ));
    }

    // Face indices are u16 on disk: a vertex reordered past index 65535
    // errors instead of wrapping. The copy of vertex 0 emits first (same
    // key, higher encoding), so vertex 65535 lands at index 65536.
    #[test]
    fn a_remapped_face_index_past_u16_errors() {
        let count = usize::from(u16::MAX) + 2;
        let mut vertices = MeshVertices {
            positions: (0..count - 1)
                .map(|index| [index as f32, 0.0, 0.0])
                .collect(),
            uvs: vec![vec![[0.0; 2]; count]],
            uv_high_precision: vec![true],
            ..MeshVertices::default()
        };
        vertices.positions.push(vertices.positions[0]);
        vertices.uvs[0][count - 1] = [1.0, 0.0];
        let mut mesh = Mesh {
            vertices,
            faces: vec![[u16::MAX, 0, 1]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        let owners: Vec<usize> = (0..count).collect();
        let before = mesh.clone();
        assert!(matches!(
            encode(&mut mesh, &owners),
            Err(FmdlError::TooManyVertices(_))
        ));
        // A failed encode leaves the mesh as it was.
        assert_eq!(mesh, before);
    }

    /// Two vertices at the origin, each with its own uv, weights and index
    /// lanes, the uvs stored at high precision when `high_precision`.
    fn coincident_pair(
        uvs: [[f32; 2]; 2],
        high_precision: bool,
        weights: [[u8; 4]; 2],
        indices: [[u8; 4]; 2],
    ) -> Mesh {
        Mesh {
            vertices: MeshVertices {
                positions: vec![[0.0; 3], [0.0; 3]],
                uvs: vec![uvs.to_vec()],
                uv_high_precision: vec![high_precision],
                bone_weights: Some(weights.to_vec()),
                bone_indices: Some(indices.to_vec()),
                ..MeshVertices::default()
            },
            faces: Vec::new(),
            bone_group: vec![0, 1],
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        }
    }

    /// Two uvs whose stored encodings rise from vertex to vertex: the
    /// loop rule shares an owner between coincident vertices with equal
    /// topological keys on rising encodings, so the cases below isolate
    /// a difference in the topological key itself.
    const SEAM: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 0.0]];

    // A zero-weight lane's index means nothing to the key — split rewrites
    // it — so vertices differing only there share an owner.
    #[test]
    fn a_zero_weight_lane_does_not_split_owners() {
        let mesh = coincident_pair(
            SEAM,
            true,
            [[255, 0, 0, 0]; 2],
            [[0, 0, 0, 0], [0, 1, 0, 0]],
        );
        assert_eq!(decode(&mesh).unwrap(), vec![0, 0]);
    }

    // Two coincident vertices whose positive-weight lanes differ have
    // different keys: the second starts its own owner run even at the
    // same position.
    #[test]
    fn different_weights_keep_their_own_owners() {
        let mesh = coincident_pair(
            SEAM,
            true,
            [[255, 0, 0, 0], [128, 127, 0, 0]],
            [[0, 0, 0, 0]; 2],
        );
        assert_eq!(decode(&mesh).unwrap(), vec![0, 1]);
    }

    /// Every stored attribute of a vertex, as bits so the tuples compare
    /// exactly: position, normal, tangent, color, uvs, weights, indices.
    type Snapshot = (
        [u32; 3],
        Option<[u32; 4]>,
        Option<[u32; 4]>,
        Option<[u32; 4]>,
        Vec<[u32; 2]>,
        Option<[u32; 4]>,
        Option<[u32; 4]>,
    );

    fn vertex_snapshot(vertices: &MeshVertices, index: usize) -> Snapshot {
        (
            vertices.positions[index].map(f32::to_bits),
            vertices
                .normals
                .as_ref()
                .map(|normals| normals[index].map(f32::to_bits)),
            vertices
                .tangents
                .as_ref()
                .map(|tangents| tangents[index].map(f32::to_bits)),
            vertices
                .colors
                .as_ref()
                .map(|colors| colors[index].map(u32::from)),
            vertices
                .uvs
                .iter()
                .map(|map| map[index].map(f32::to_bits))
                .collect(),
            vertices
                .bone_weights
                .as_ref()
                .map(|weights| weights[index].map(u32::from)),
            vertices
                .bone_indices
                .as_ref()
                .map(|indices| indices[index].map(u32::from)),
        )
    }

    // `encode` reorders a mesh: every attribute must travel with its
    // vertex, per face corner.
    #[test]
    fn encode_permutates_every_attribute() {
        let mesh = Mesh {
            vertices: MeshVertices {
                positions: vec![
                    [1.0, 2.0, 3.0],
                    [4.0, 5.0, 6.0],
                    [1.0, 2.0, 3.0],
                    [4.0, 5.0, 6.0],
                ],
                // Vertices 0 and 2 are loops of one topological vertex,
                // 1 and 3 of another: each loop carries its own normal,
                // tangent, colour and uv, and the two vertices differ in
                // weights and indices so a dropped permute of any of
                // them is visible.
                normals: Some(vec![
                    [0.0, 0.0, 1.0, 0.0],
                    [0.0, 1.0, 0.0, 1.0],
                    [0.0, 0.0, 0.0, 1.0],
                    [1.0, 0.0, 0.0, 1.0],
                ]),
                tangents: Some(vec![
                    [1.0, 0.0, 0.0, 1.0],
                    [0.0, 1.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0, 1.0],
                    [1.0, 1.0, 0.0, 1.0],
                ]),
                colors: Some(vec![
                    [255, 0, 0, 255],
                    [0, 255, 0, 255],
                    [0, 0, 255, 255],
                    [255, 255, 0, 255],
                ]),
                uvs: vec![vec![[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [0.25, 0.0]]],
                uv_high_precision: vec![false],
                bone_weights: Some(vec![
                    [255, 0, 0, 0],
                    [0, 255, 0, 0],
                    [255, 0, 0, 0],
                    [0, 255, 0, 0],
                ]),
                bone_indices: Some(vec![[0, 0, 0, 0], [0, 1, 0, 0], [0, 0, 0, 0], [0, 1, 0, 0]]),
            },
            faces: vec![[0, 1, 2], [1, 3, 2], [0, 2, 3]],
            bone_group: vec![0, 1],
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        let corners = |mesh: &Mesh| {
            mesh.faces
                .iter()
                .flat_map(|face| {
                    face.iter()
                        .map(|index| vertex_snapshot(&mesh.vertices, usize::from(*index)))
                })
                .collect::<Vec<_>>()
        };
        let before = corners(&mesh);
        let mut mesh = mesh;
        let owner = encode(&mut mesh, &[0, 1, 0, 1]).unwrap();
        assert_eq!(owner, [0, 0, 2, 2]);
        // The emission order interleaved the pairs' loops.
        assert_eq!(
            mesh.vertices.uvs[0],
            vec![[1.0, 0.0], [0.0, 0.0], [0.5, 0.0], [0.25, 0.0]]
        );
        assert_eq!(corners(&mesh), before);
        assert_eq!(decode(&mesh).unwrap(), owner);
    }

    // Two coincident loops of one vertex identical but for a single
    // nontopological field still encode as two loops: that field alone
    // separates their encodings. Each case names its field in the
    // failure message.
    #[test]
    fn each_nontopological_field_keeps_its_loops() {
        let vertices = || MeshVertices {
            positions: vec![[0.0; 3], [0.0; 3]],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 2]),
            tangents: Some(vec![[1.0, 0.0, 0.0, 1.0]; 2]),
            colors: Some(vec![[255, 0, 0, 255]; 2]),
            uvs: vec![vec![[0.5, 0.5]; 2]],
            uv_high_precision: vec![true],
            bone_weights: Some(vec![[255, 0, 0, 0]; 2]),
            bone_indices: Some(vec![[0, 0, 0, 0]; 2]),
        };
        // Each case makes the second loop differ from the first in one field.
        type Differ = fn(&mut MeshVertices);
        let cases: [(&str, Differ); 4] = [
            ("normal", |v| {
                v.normals = Some(vec![[0.0, 0.0, 1.0, 0.0], [0.0, 1.0, 0.0, 1.0]])
            }),
            ("color", |v| {
                v.colors = Some(vec![[255, 0, 0, 255], [0, 255, 0, 255]])
            }),
            ("uv16", |v| {
                v.uv_high_precision = vec![false];
                v.uvs = vec![vec![[0.5, 0.5], [0.75, 0.5]]];
            }),
            ("tangent", |v| {
                v.tangents = Some(vec![[1.0, 0.0, 0.0, 1.0], [-1.0, 0.0, 0.0, 1.0]])
            }),
        ];
        for (field, differ) in cases {
            let mut vertices = vertices();
            differ(&mut vertices);
            let mut mesh = Mesh {
                vertices,
                faces: Vec::new(),
                bone_group: vec![0],
                material: 0,
                alpha_flags: 0,
                shadow_flags: 0,
                has_antiblur_meshes: false,
                is_antiblur_mesh: false,
                custom_bounding_box: None,
            };
            encode(&mut mesh, &[0, 0]).unwrap();
            assert_eq!(mesh.vertices.positions.len(), 2, "{field}");
            assert_eq!(decode(&mesh).unwrap(), vec![0, 0], "{field}");
        }
    }

    // `encode_model` declares the convention; `decode_model` reads it only
    // while the flag stands.
    #[test]
    fn encode_model_sets_the_flag_decode_model_gates_on_it() {
        let mut model = Model {
            bones: Vec::new(),
            materials: vec![MaterialInstance {
                name: "mat".to_owned(),
                shader: "shader".to_owned(),
                technique: "technique".to_owned(),
                textures: Vec::new(),
                parameters: Vec::new(),
            }],
            meshes: vec![loop_mesh(false)],
            mesh_groups: Vec::new(),
            extensions: Extensions::default(),
            bone_matrices: None,
        };
        assert!(!model.extensions.vertex_loop_preservation);
        assert!(matches!(
            encode_model(&mut model, &[]),
            Err(FmdlError::VertexMismatch(_))
        ));
        let owners = encode_model(&mut model, &[vec![0, 1, 0, 1]]).unwrap();
        assert!(model.extensions.vertex_loop_preservation);

        model.extensions.vertex_loop_preservation = false;
        assert_eq!(decode_model(&model).unwrap(), vec![vec![0, 1, 2, 3]]);
        model.extensions.vertex_loop_preservation = true;
        assert_eq!(decode_model(&model).unwrap(), owners);
    }

    // Two coincident vertices with equal weights but different positive
    // lanes' bones: the bone index is part of the topological key, so
    // decode gives each its own owner even though the weights match.
    #[test]
    fn same_weights_on_different_bones_keep_their_own_owners() {
        let mesh = coincident_pair(
            SEAM,
            true,
            [[255, 0, 0, 0]; 2],
            [[0, 0, 0, 0], [1, 0, 0, 0]],
        );
        assert_eq!(decode(&mesh).unwrap(), vec![0, 1]);
    }

    // Two coincident vertices whose lanes name the same bones but carry
    // different weights: the weight is part of the topological key, so
    // decode gives each its own owner.
    #[test]
    fn same_bones_with_different_weights_keep_their_own_owners() {
        let mesh = coincident_pair(
            SEAM,
            true,
            [[255, 0, 0, 0], [200, 0, 0, 0]],
            [[0, 0, 0, 0]; 2],
        );
        assert_eq!(decode(&mesh).unwrap(), vec![0, 1]);
    }

    /// Two loops of one vertex alike but for the uv's v: the v coordinate
    /// is part of the loop encoding at either precision, so decode reads
    /// them as one vertex's loops — dropping v would read two vertices
    /// and split the seam. The loops' encodings must rise in stored
    /// bytes: a v of a quarter sorts before a v of one at both
    /// precisions, where three quarters would not at full precision.
    fn two_loops_differing_in_v(high_precision: bool) -> Vec<usize> {
        let mesh = coincident_pair(
            [[0.5, 0.25], [0.5, 1.0]],
            high_precision,
            [[255, 0, 0, 0]; 2],
            [[0, 0, 0, 0]; 2],
        );
        decode(&mesh).unwrap()
    }

    #[test]
    fn a_high_precision_uv_differing_in_v_keeps_its_loops() {
        assert_eq!(two_loops_differing_in_v(true), vec![0, 0]);
    }

    #[test]
    fn a_low_precision_uv_differing_in_v_keeps_its_loops() {
        assert_eq!(two_loops_differing_in_v(false), vec![0, 0]);
    }

    // Two v values 2^-12 apart, under half the step between halves at
    // 1.0 (2^-10): distinct at full precision, one stored half. Only the full-precision encoding keeps
    // the loops' order rising — at half precision the stored encodings
    // are equal, so decode gives each vertex its own owner.
    #[test]
    fn a_v_pair_too_close_for_half_precision_splits_owners() {
        let uvs = [[0.5, 1.0], [0.5, 1.0 + 2f32.powi(-12)]];
        let weights = [[255, 0, 0, 0]; 2];
        let indices = [[0, 0, 0, 0]; 2];
        assert_eq!(
            decode(&coincident_pair(uvs, true, weights, indices)).unwrap(),
            vec![0, 0]
        );
        assert_eq!(
            decode(&coincident_pair(uvs, false, weights, indices)).unwrap(),
            vec![0, 1]
        );
    }
}

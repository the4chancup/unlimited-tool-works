use super::*;
use crate::affine::Affine;
use crate::ir::{BoundingBox, Material, SourceFormat};
use crate::materials::MaterialFamily;

/// A bone with no parent and the identity bind.
fn bone(name: &str) -> Bone {
    Bone {
        name: name.to_string(),
        parent: None,
        matrix: Affine::IDENTITY,
        global_position: None,
        local_position: None,
        bounding_box: None,
    }
}

/// A model around `mesh` with one material and one group per mesh.
fn model(bones: Vec<Bone>, mesh: Mesh) -> CanonicalModel {
    CanonicalModel {
        bones,
        meshes: vec![mesh],
        mesh_groups: vec![MeshGroup {
            name: "group".to_string(),
            parent: None,
            meshes: vec![0],
            visible: true,
        }],
        materials: vec![Material {
            name: "mat".to_string(),
            family: MaterialFamily::Shaded,
            two_sided: None,
            transparent: None,
            textures: vec![],
            parameters: vec![],
            fox: None,
            prefox: None,
        }],
        textures: vec![],
        extension_headers: Default::default(),
        source_format: SourceFormat::Fox,
    }
}

/// The mesh of `hand_split_wrist.py`: a 5x3 grid (x 0..4, y 0..2) split along the
/// (x,y)-(x+1,y+1) diagonals, plus the fan vertex V = (1.5, 3, 0). Weights by column
/// over the bone group `[sk_forearm_l, sk_hand_l, skh_index_l]`.
fn wrist_mesh() -> Mesh {
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    let mut weights = Vec::new();
    let at = |x: usize, y: usize| (x * 3 + y) as u16;
    for x in 0..5usize {
        for y in 0..3usize {
            positions.push([x as f32, y as f32, 0.0]);
            let (row, ws) = match x {
                0 | 1 => ([0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                2 => ([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                3 => ([1, 2, 0, 0], [0.5, 0.5, 0.0, 0.0]),
                _ => ([2, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
            };
            indices.push(row);
            weights.push(ws);
        }
    }
    let v = positions.len() as u16;
    positions.push([1.5, 3.0, 0.0]);
    indices.push([1, 0, 0, 0]);
    weights.push([1.0, 0.0, 0.0, 0.0]);
    let mut faces = Vec::new();
    for x in 0..4usize {
        for y in 0..2usize {
            let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1));
            faces.push([a, b, c]);
            faces.push([a, c, d]);
        }
    }
    faces.push([at(1, 2), at(2, 2), v]);
    faces.push([at(2, 2), at(3, 2), v]);
    Mesh {
        vertices: Vertices {
            positions,
            bone_indices: Some(indices),
            bone_weights: Some(weights),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces,
        bone_group: vec![0, 1, 2],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    }
}

/// Every face as its three positions rotated smallest-first, the whole list sorted —
/// the normalization `hand_split_wrist.py` uses.
fn face_set(part: &CanonicalModel) -> Vec<[[f32; 3]; 3]> {
    let mut out: Vec<[[f32; 3]; 3]> = part
        .meshes
        .iter()
        .flat_map(|mesh| {
            mesh.faces.iter().map(|face| {
                let pts = face.map(|i| mesh.vertices.positions[usize::from(i)]);
                let start = (0..3)
                    .min_by(|&a, &b| pts[a].partial_cmp(&pts[b]).expect("no NaN"))
                    .expect("three corners");
                [pts[start], pts[(start + 1) % 3], pts[(start + 2) % 3]]
            })
        })
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    out
}

/// The (index, weight) row of the vertex at `position`.
fn skinning(part: &CanonicalModel, position: [f32; 3]) -> ([u8; 4], [f32; 4]) {
    for mesh in &part.meshes {
        if let Some(v) = mesh.vertices.positions.iter().position(|p| *p == position) {
            return (
                mesh.vertices.bone_indices.as_ref().expect("indices")[v],
                mesh.vertices.bone_weights.as_ref().expect("weights")[v],
            );
        }
    }
    panic!("no vertex at {position:?}");
}

/// The bone name a mesh's group entry `slot` indexes.
fn mesh_group_bone(part: &CanonicalModel, slot: u8) -> &str {
    part.bones[part.meshes[0].bone_group[usize::from(slot)]]
        .name
        .as_str()
}

/// The wrist mesh weighted fully to sk_hand_l, its column x = 4 carrying 2^-24 of
/// exporter float noise on the skh_index_l slot.
fn noisy_wrist_model() -> CanonicalModel {
    let mut mesh = wrist_mesh();
    let len = mesh.vertices.len();
    let mut indices = vec![[1, 0, 0, 0]; len];
    let mut weights = vec![[1.0, 0.0, 0.0, 0.0]; len];
    for (vertex, position) in mesh.vertices.positions.iter().enumerate() {
        if position[0] == 4.0 {
            indices[vertex] = [1, 2, 0, 0];
            weights[vertex] = [1.0, 2.0f32.powi(-24), 0.0, 0.0];
        }
    }
    mesh.vertices.bone_indices = Some(indices);
    mesh.vertices.bone_weights = Some(weights);
    model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        mesh,
    )
}

/// `wrist_mesh` with column 2 duplicated as a UV seam: the copies (indices 16-18)
/// carry UV `[1.0, 0.0]`; the x=1..2 quads reference the originals, the x=2..3
/// quads and the fan reference the copies. The last face joins the *originals*
/// of (2,0)/(2,1) — which no seed-grown face touches — to the fan vertex: entry
/// identity would leave it unselected, class identity sends it to the glove.
fn wrist_mesh_uv_seam() -> Mesh {
    let mut mesh = wrist_mesh();
    let at = |x: usize, y: usize| (x * 3 + y) as u16;
    let v = 15u16;
    for orig in [at(2, 0), at(2, 1), at(2, 2)] {
        let i = usize::from(orig);
        let position = mesh.vertices.positions[i];
        let indices = mesh.vertices.bone_indices.as_ref().expect("indices")[i];
        let weights = mesh.vertices.bone_weights.as_ref().expect("weights")[i];
        mesh.vertices.positions.push(position);
        mesh.vertices
            .bone_indices
            .as_mut()
            .expect("indices")
            .push(indices);
        mesh.vertices
            .bone_weights
            .as_mut()
            .expect("weights")
            .push(weights);
    }
    mesh.vertices.uvs = vec![[vec![[0.0, 0.0]; 16], vec![[1.0, 0.0]; 3]].concat()];
    mesh.vertices.uv_high_precision = vec![false];
    let copy = |y: usize| 16 + y as u16;
    // The x=2..3 quads (faces 8..12) and both fan faces (16, 17) use the copies.
    for y in 0..2usize {
        mesh.faces[8 + y * 2] = [copy(y), at(3, y), at(3, y + 1)];
        mesh.faces[8 + y * 2 + 1] = [copy(y), at(3, y + 1), copy(y + 1)];
    }
    mesh.faces[16] = [at(1, 2), copy(2), v];
    mesh.faces[17] = [copy(2), at(3, 2), v];
    mesh.faces.push([at(2, 0), at(2, 1), v]);
    mesh
}

mod bones;
mod detection;
mod split;
mod vertices;

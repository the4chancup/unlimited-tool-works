use std::collections::HashSet;

use super::*;
use crate::format::{Bone, BoundingBox, LodRecord, PreFoxModel};

fn bone(name: &str) -> Bone {
    Bone {
        name: name.to_owned(),
        matrix: [
            1.0, 0.0, 0.0, 0.0, // row 0
            0.0, 1.0, 0.0, 0.0, // row 1
            0.0, 0.0, 1.0, 0.0, // row 2
        ],
    }
}

/// A width x height grid: vertex `y * width + x` at `[x, y, 0]`,
/// weighted to bone `x * bones / width`, two faces per cell where
/// every index fits in u16 (larger grids leave the rest loose).
fn grid(width: usize, height: usize, bones: usize) -> Mesh {
    let mut vertices = MeshVertices {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        tangents: None,
        bitangents: None,
        colors: None,
        uvs: vec![Vec::new()],
        bone_indices: (bones > 0).then(Vec::new),
        bone_weights: (bones > 0).then(Vec::new),
        bone_weight_width: 4,
    };
    for y in 0..height {
        for x in 0..width {
            vertices.positions.push([x as f32, y as f32, 0.0]);
            vertices.normals.as_mut().unwrap().push([0.0, 0.0, 1.0]);
            vertices.uvs[0].push([x as f32 / width as f32, y as f32 / height as f32]);
            if bones > 0 {
                let bone = (x * bones / width) as u8;
                vertices
                    .bone_weights
                    .as_mut()
                    .unwrap()
                    .push([1.0, 0.0, 0.0, 0.0]);
                vertices
                    .bone_indices
                    .as_mut()
                    .unwrap()
                    .push([bone, 0, 0, 0]);
            }
        }
    }
    let mut faces = Vec::new();
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            let v00 = y * width + x;
            let v10 = v00 + 1;
            let v01 = v00 + width;
            let v11 = v01 + 1;
            if v11 <= usize::from(u16::MAX) {
                faces.push([v00 as u16, v10 as u16, v11 as u16]);
                faces.push([v00 as u16, v11 as u16, v01 as u16]);
            }
        }
    }
    let bounds = BoundingBox::of(&vertices.positions);
    Mesh {
        name: None,
        extension_headers: Vec::new(),
        tags: Vec::new(),
        vertices,
        faces,
        lower_lods: Vec::new(),
        bone_group: (0..bones).collect(),
        material: 0,
        bounds,
        order: 0,
        editor_data: Vec::new(),
    }
}

/// One mesh in a model with `bones` bones (all roots).
fn grid_model(mesh: Mesh, bones: usize) -> Model {
    Model {
        flags: 0,
        bones: (0..bones)
            .map(|index| bone(&format!("bone{index}")))
            .collect(),
        materials: vec!["Material".to_owned()],
        meshes: vec![mesh],
        extension_headers: Vec::new(),
        bounds: BoundingBox::of(&[]),
        lod: LodRecord::for_levels(0),
    }
}

/// A vertex resolved to the values a face sees: position, normal, uv
/// maps and the model-level bone mapping (bits, so tuples order).
type VertexTuple = ([u32; 3], Option<[u32; 3]>, Vec<[u32; 2]>, Vec<(usize, u32)>);

fn vertex_tuple(mesh: &Mesh, index: usize) -> VertexTuple {
    (
        mesh.vertices.positions[index].map(f32::to_bits),
        mesh.vertices
            .normals
            .as_ref()
            .map(|normals| normals[index].map(f32::to_bits)),
        mesh.vertices
            .uvs
            .iter()
            .map(|map| map[index].map(f32::to_bits))
            .collect(),
        bone_mapping(mesh, index)
            .unwrap()
            .iter()
            .map(|&(bone, weight)| (bone, weight.to_bits()))
            .collect(),
    )
}

/// The mesh's faces as vertex tuples, sorted — a multiset comparison
/// keeps a deliberately repeated face's multiplicity visible.
fn face_tuples(mesh: &Mesh) -> Vec<[VertexTuple; 3]> {
    let mut faces: Vec<[VertexTuple; 3]> = mesh
        .faces
        .iter()
        .map(|face| face.map(|index| vertex_tuple(mesh, usize::from(index))))
        .collect();
    faces.sort();
    faces
}

fn components_under_limits(model: &Model) {
    for mesh in &model.meshes {
        assert!(mesh.bone_group.len() <= BONE_LIMIT_SOFT);
        assert!(mesh.vertices.positions.len() <= VERTEX_LIMIT_SOFT);
        assert!(mesh.faces.len() <= FACE_LIMIT_SOFT);
    }
}

/// The source's used bones in source bone-group order.
fn used_bones(mesh: &Mesh) -> Vec<usize> {
    let mut used = HashSet::new();
    for index in 0..mesh.vertices.positions.len() {
        for (bone, _) in bone_mapping(mesh, index).unwrap() {
            used.insert(bone);
        }
    }
    let mut bones: Vec<usize> = used.iter().copied().collect();
    bones.sort_unstable();
    bones
}

fn split_headers(mesh: &Mesh) -> Vec<String> {
    mesh.extension_headers
        .iter()
        .filter(|header| split_group_key(header).is_some())
        .cloned()
        .collect()
}

// 6
fn check_round_trip(mut model: Model, source: Mesh, parents: &[Option<usize>]) {
    let source_faces = face_tuples(&source);
    let source_bones = used_bones(&source);
    assert!(encode(&mut model, parents).unwrap());
    decode(&mut model).unwrap();

    assert_eq!(model.meshes.len(), 1);
    let combined = &model.meshes[0];
    assert_eq!(
        combined.vertices.positions.len(),
        source.vertices.positions.len()
    );
    assert_eq!(face_tuples(combined), source_faces);
    assert_eq!(combined.material, source.material);
    assert_eq!(combined.name, source.name);
    assert_eq!(combined.tags, source.tags);
    assert_eq!(combined.order, source.order);
    assert_eq!(combined.editor_data, source.editor_data);
    assert_eq!(combined.bone_group, source_bones);
    assert!(split_headers(combined).is_empty());
}

mod combining;
mod decode;
mod encode;
mod round_trip;
mod split_mesh;
mod units;

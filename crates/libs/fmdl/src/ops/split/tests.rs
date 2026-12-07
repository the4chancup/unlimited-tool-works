use std::collections::{BTreeSet, HashSet};

use super::*;
use crate::format::FmdlFile;
use crate::model::{Bone, BoundingBox, Extensions, MaterialInstance};

const HIGHNECK: &[u8] = include_bytes!("../../../tests/fixtures/konami_highneck.fmdl");
const MOUTH: &[u8] = include_bytes!("../../../tests/fixtures/konami_mouth.fmdl");
const AU_LOW: &[u8] = include_bytes!("../../../tests/fixtures/konami_au_Low_parts.fmdl");
const ORAL: &[u8] = include_bytes!("../../../tests/fixtures/addon_oral.fmdl");
const PLACEHOLDER: &[u8] = include_bytes!("../../../tests/fixtures/addon_placeholder.fmdl");
const FIXTURES: [&[u8]; 5] = [HIGHNECK, MOUTH, AU_LOW, ORAL, PLACEHOLDER];

fn fixture_model(bytes: &[u8]) -> Model {
    Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap()
}

fn bone(name: &str, parent: Option<usize>) -> Bone {
    Bone {
        name: name.to_owned(),
        parent,
        bounding_box: BoundingBox {
            max: [0.0; 4],
            min: [0.0; 4],
        },
        local_position: [0.0; 4],
        world_position: [0.0; 4],
    }
}

fn material() -> MaterialInstance {
    MaterialInstance {
        name: "Material".to_owned(),
        shader: "fox3ddf_blin".to_owned(),
        technique: "fox3DDF_Blin".to_owned(),
        textures: Vec::new(),
        parameters: Vec::new(),
    }
}

/// A width x height grid: vertex `y * width + x` at `[x, y, 0]`,
/// weighted to bone `x * bones / width`, two faces per cell where
/// every index fits in u16 (larger grids leave the rest loose).
fn grid(width: usize, height: usize, bones: usize) -> Mesh {
    let mut vertices = MeshVertices {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        tangents: Some(Vec::new()),
        colors: Some(Vec::new()),
        uvs: vec![Vec::new()],
        uv_high_precision: vec![false],
        bone_weights: (bones > 0).then(Vec::new),
        bone_indices: (bones > 0).then(Vec::new),
    };
    for y in 0..height {
        for x in 0..width {
            vertices.positions.push([x as f32, y as f32, 0.0]);
            push_attrs(
                &mut vertices,
                [x as f32, y as f32, 0.0],
                [x as f32 / width as f32, y as f32 / height as f32],
            );
            if bones > 0 {
                let bone = (x * bones / width) as u8;
                vertices.bone_weights.as_mut().unwrap().push([255, 0, 0, 0]);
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
    Mesh {
        vertices,
        faces,
        bone_group: (0..bones).collect(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    }
}

/// Pushes a vertex's normal, tangent, colour and uv. The normal, tangent
/// and colour derive from `position` so each vertex carries its own
/// values: a dropped attribute permute in `combine` then fails the round
/// trip, and a copy of a vertex keeps its normal.
fn push_attrs(vertices: &mut MeshVertices, position: [f32; 3], uv: [f32; 2]) {
    vertices.normals.as_mut().unwrap().push([
        (position[0] as usize % 8) as f32 / 8.0,
        (position[1] as usize % 8) as f32 / 8.0,
        (position[2] as usize % 8) as f32 / 8.0,
        0.0,
    ]);
    vertices
        .tangents
        .as_mut()
        .unwrap()
        .push([position[0], position[1], position[2], 1.0]);
    vertices.colors.as_mut().unwrap().push([
        position[0] as u8,
        position[1] as u8,
        position[2] as u8,
        255,
    ]);
    vertices.uvs[0].push(uv);
}

/// One mesh in one group in a model with `bones` chain-parented bones.
fn grid_model(mesh: Mesh, bones: usize) -> Model {
    Model {
        bones: (0..bones)
            .map(|index| bone(&format!("bone{index}"), index.checked_sub(1)))
            .collect(),
        materials: vec![material()],
        meshes: vec![mesh],
        mesh_groups: vec![MeshGroup {
            name: "group".to_owned(),
            parent: None,
            meshes: vec![0],
            bounding_box: Some(BoundingBox {
                max: [10.0, 10.0, 10.0, 1.0],
                min: [-10.0, -10.0, -10.0, 1.0],
            }),
            visible: true,
            split_mesh_group: false,
        }],
        extensions: Extensions::default(),
        bone_matrices: Some(Vec::new()),
    }
}

/// A vertex resolved to the values a face sees: position, normal,
/// tangent, color, uv maps and the model-level bone mapping (bits, so
/// tuples order).
type VertexTuple = (
    [u32; 3],
    Option<[u32; 4]>,
    Option<[u32; 4]>,
    Option<[u32; 4]>,
    Vec<[u32; 2]>,
    BoneMapping,
);

fn vertex_tuple(mesh: &Mesh, index: usize) -> VertexTuple {
    (
        mesh.vertices.positions[index].map(f32::to_bits),
        mesh.vertices
            .normals
            .as_ref()
            .map(|normals| normals[index].map(f32::to_bits)),
        mesh.vertices
            .tangents
            .as_ref()
            .map(|tangents| tangents[index].map(f32::to_bits)),
        mesh.vertices
            .colors
            .as_ref()
            .map(|colors| colors[index].map(u32::from)),
        mesh.vertices
            .uvs
            .iter()
            .map(|map| map[index].map(f32::to_bits))
            .collect(),
        bone_mapping(mesh, index).unwrap(),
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
    mesh.bone_group
        .iter()
        .copied()
        .filter(|bone| used.contains(bone))
        .collect()
}

// S4
fn check_round_trip(mut model: Model, source: Mesh) {
    let source_faces = face_tuples(&source);
    let source_bones = used_bones(&source);
    assert!(encode(&mut model, None).unwrap());
    decode(&mut model).unwrap();

    assert_eq!(model.meshes.len(), 1);
    let combined = &model.meshes[0];
    assert_eq!(face_tuples(combined), source_faces);
    assert_eq!(combined.faces.len(), source.faces.len());
    assert_eq!(combined.material, source.material);
    assert_eq!(combined.alpha_flags, source.alpha_flags);
    assert_eq!(combined.shadow_flags, source.shadow_flags);
    assert_eq!(combined.has_antiblur_meshes, source.has_antiblur_meshes);
    assert_eq!(combined.is_antiblur_mesh, source.is_antiblur_mesh);
    assert_eq!(combined.bone_group, source_bones);

    assert_eq!(model.mesh_groups.len(), 1);
    assert_eq!(model.mesh_groups[0].name, "group");
    assert_eq!(model.mesh_groups[0].meshes, vec![0]);
    assert!(!model.extensions.mesh_splitting);
}

// S19: vertices no face references still travel into a component.
fn loose_vertices_travel(mesh: Mesh, bones: usize) -> Model {
    let source: BTreeSet<VertexTuple> = (0..mesh.vertices.positions.len())
        .map(|index| vertex_tuple(&mesh, index))
        .collect();
    let mut model = grid_model(mesh, bones);
    assert!(encode(&mut model, None).unwrap());
    components_under_limits(&model);
    let covered: BTreeSet<VertexTuple> = model
        .meshes
        .iter()
        .flat_map(|mesh| (0..mesh.vertices.positions.len()).map(|index| vertex_tuple(mesh, index)))
        .collect();
    assert_eq!(covered, source);
    model
}

mod combine;
mod decode;
mod encode;
mod predicates;

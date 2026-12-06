use super::*;
use crate::format::container::FmdlContainer;
use crate::format::{FmdlError, FmdlFile};

const HIGHNECK: &[u8] = include_bytes!("../../tests/fixtures/konami_highneck.fmdl");
const MOUTH: &[u8] = include_bytes!("../../tests/fixtures/konami_mouth.fmdl");
const AU_LOW: &[u8] = include_bytes!("../../tests/fixtures/konami_au_Low_parts.fmdl");
const ORAL: &[u8] = include_bytes!("../../tests/fixtures/addon_oral.fmdl");
const PLACEHOLDER: &[u8] = include_bytes!("../../tests/fixtures/addon_placeholder.fmdl");

const FIXTURES: &[&[u8]] = &[HIGHNECK, MOUTH, AU_LOW, ORAL, PLACEHOLDER];

fn model(bytes: &[u8]) -> Model {
    Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap()
}

/// A mesh over `vertices`, one triangle, material 0.
fn mesh_with(vertices: MeshVertices) -> Mesh {
    Mesh {
        vertices,
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    }
}

/// A `Model` of `meshes` split into one group per entry of `groups`.
fn grouped_model(meshes: Vec<Mesh>, groups: Vec<Vec<usize>>) -> Model {
    Model {
        bones: Vec::new(),
        materials: vec![MaterialInstance {
            name: "mat".to_owned(),
            shader: "shader".to_owned(),
            technique: "technique".to_owned(),
            textures: Vec::new(),
            parameters: Vec::new(),
        }],
        meshes,
        mesh_groups: groups
            .iter()
            .enumerate()
            .map(|(index, meshes)| MeshGroup {
                name: format!("group{index}"),
                parent: None,
                meshes: meshes.clone(),
                bounding_box: None,
                visible: true,
                split_mesh_group: false,
            })
            .collect(),
        extensions: Extensions::default(),
        bone_matrices: None,
    }
}

/// The usual smallest legal vertices: three positions, nothing else.
fn plain_vertices() -> MeshVertices {
    MeshVertices {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        ..MeshVertices::default()
    }
}

fn plain_model() -> Model {
    grouped_model(vec![mesh_with(plain_vertices())], vec![vec![0]])
}

mod fixtures;
mod to_file;
mod validate;

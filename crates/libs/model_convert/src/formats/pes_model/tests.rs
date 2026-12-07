use super::import::bone_weights;
use super::*;

use ::pes_model::format::mtl;
use ::pes_model::model::Model;

use crate::affine::Affine;
use crate::formats::{ConvertError, fmdl};
use crate::ir::{Bone, CanonicalModel, Material, Mesh, MeshGroup, SourceFormat, Texture, Vertices};
use crate::loss::{Finding, Subject};
use crate::materials::{FoxMaterial, PreFoxMaterial, TextureRole, to_fox, to_prefox};
use crate::skeletons;

use crate::materials::MaterialFamily;
use pes_version::PesVersion;

const CAP_M: &[u8] = include_bytes!("../../../tests/fixtures/konami_modD_cap.model");
const CAP_T: &[u8] = include_bytes!("../../../tests/fixtures/konami_modD_cap.mtl");
const CARD_M: &[u8] = include_bytes!("../../../tests/fixtures/konami_card.model");
const CARD_T: &[u8] = include_bytes!("../../../tests/fixtures/konami_card_red.mtl");
const GLASSES_M: &[u8] = include_bytes!("../../../tests/fixtures/konami_glasses_02.wesys.model");
const GLASSES_T: &[u8] = include_bytes!("../../../tests/fixtures/konami_accessory.mtl");
const CARDHEAD_M: &[u8] = include_bytes!("../../../tests/fixtures/cardhead_face_high.model");
const CARDHEAD_T: &[u8] = include_bytes!("../../../tests/fixtures/cardhead_materials.mtl");
const HIGHNECK: &[u8] = include_bytes!("../../../tests/fixtures/konami_highneck.fmdl");
const ORAL: &[u8] = include_bytes!("../../../tests/fixtures/addon_oral.fmdl");
const MAXFILTER_T: &[u8] =
    include_bytes!("../../../../pes_model/tests/fixtures/community_maxfilter.mtl");

fn model(bytes: &[u8]) -> Model {
    Model::from_file(&::pes_model::format::PreFoxModel::read(bytes).expect("parse")).expect("model")
}

fn set(bytes: &[u8]) -> mtl::MaterialSet {
    mtl::MaterialSet::read(bytes).expect("mtl")
}

/// `ir_to_model`'s output applied to `model` the same way: split decode, the
/// indices-only weight synthesis, then the vertex-loop and split encoders with the
/// render parents.
fn expected(model: &Model) -> Model {
    let mut model = model.clone();
    ::pes_model::ops::split::decode(&mut model).expect("split decode");
    for mesh in &mut model.meshes {
        let synthesized =
            mesh.vertices.bone_indices.is_some() && mesh.vertices.bone_weights.is_none();
        mesh.vertices.bone_weights = bone_weights(&mesh.vertices);
        if synthesized {
            mesh.vertices.bone_weight_width = 4;
        }
    }
    let owners: Vec<Vec<usize>> = model
        .meshes
        .iter()
        .map(::pes_model::ops::vertex_enc::decode)
        .collect::<Result<_, _>>()
        .expect("vertex decode");
    ::pes_model::ops::vertex_enc::encode_model(&mut model, &owners).expect("vertex encode");
    let parents: Vec<Option<usize>> = model
        .bones
        .iter()
        .map(|bone| {
            skeletons::render_parent(&bone.name)
                .and_then(|parent| model.bones.iter().position(|b| b.name == parent))
        })
        .collect();
    ::pes_model::ops::split::encode(&mut model, &parents).expect("split encode");
    model
}

/// One `.mtl` definition with no entries.
fn mtl_of(name: &str, shader: &str) -> mtl::MaterialSet {
    mtl::MaterialSet {
        materials: vec![mtl::Material {
            name: name.to_string(),
            shader: shader.to_string(),
            entries: vec![],
        }],
        style: mtl::MtlStyle::default(),
    }
}

/// A minimal mesh over `bone_group`, weighted to its first two slots.
fn pes_mesh(bone_group: Vec<usize>) -> ::pes_model::model::Mesh {
    ::pes_model::model::Mesh {
        name: None,
        extension_headers: vec![],
        tags: vec![],
        vertices: ::pes_model::format::MeshVertices {
            positions: vec![[0.0; 3]],
            normals: None,
            tangents: None,
            bitangents: None,
            colors: None,
            uvs: vec![],
            bone_indices: Some(vec![[0, 1, 0, 0]]),
            bone_weights: Some(vec![[0.5, 0.5, 0.0, 0.0]]),
            bone_weight_width: 4,
        },
        faces: vec![[0, 0, 0]],
        lower_lods: vec![],
        bone_group,
        material: 0,
        bounds: ::pes_model::format::BoundingBox::of(&[[0.0; 3]]),
        order: 0,
        editor_data: vec![],
    }
}

/// A one-mesh `Model` over `bones` for the synthetic cases.
fn pes_model(bones: Vec<&str>, mesh: ::pes_model::model::Mesh) -> Model {
    let bounds = ::pes_model::format::BoundingBox::of(&mesh.vertices.positions);
    Model {
        flags: 0,
        bones: bones
            .into_iter()
            .map(|name| ::pes_model::format::Bone {
                name: name.to_string(),
                matrix: Affine::IDENTITY.0,
            })
            .collect(),
        materials: vec!["mat".to_string()],
        meshes: vec![mesh],
        extension_headers: vec![],
        bounds,
        lod: ::pes_model::format::LodRecord::for_levels(0),
    }
}

/// A `Sampler` entry with only name and path set.
fn sampler(name: &str, path: &str) -> mtl::MaterialEntry {
    mtl::MaterialEntry::Sampler(mtl::Sampler {
        name: name.to_string(),
        path: path.to_string(),
        srgb: None,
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

/// The entries of `entries` that are samplers (kind 0), states (1) or vectors (2).
fn of_kind(entries: &[mtl::MaterialEntry], kind: u8) -> Vec<mtl::MaterialEntry> {
    entries
        .iter()
        .filter(|entry| {
            matches!(
                (entry, kind),
                (mtl::MaterialEntry::Sampler(_), 0)
                    | (mtl::MaterialEntry::State(_), 1)
                    | (mtl::MaterialEntry::Vector(_), 2)
            )
        })
        .cloned()
        .collect()
}

/// A minimal consistent IR around `vertices`/`faces`: one bone, one mesh weighted
/// to it, one `Shaded` material, one group.
fn ir_over(vertices: Vertices, faces: Vec<[u16; 3]>) -> CanonicalModel {
    CanonicalModel {
        bones: vec![Bone {
            name: "sk_belly".to_string(),
            parent: None,
            matrix: Affine::IDENTITY,
            global_position: None,
            local_position: None,
            bounding_box: None,
        }],
        meshes: vec![Mesh {
            vertices,
            faces,
            bone_group: vec![0],
            material: 0,
            extension_headers: Default::default(),
            custom_bounding_box: None,
        }],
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
        source_format: SourceFormat::PreFox,
    }
}

mod export;
mod import;
mod round_trip;

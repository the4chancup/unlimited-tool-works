use super::*;
use crate::ir::{CanonicalModel, Material, Mesh, MeshGroup, SourceFormat, Vertices};
use crate::loss::Subject;
use crate::materials::MaterialFamily;

const HIGHNECK: &[u8] = include_bytes!("../../tests/fixtures/konami_highneck.fmdl");
const ORAL: &[u8] = include_bytes!("../../tests/fixtures/addon_oral.fmdl");
const CAP_M: &[u8] = include_bytes!("../../tests/fixtures/konami_modD_cap.model");
const CAP_T: &[u8] = include_bytes!("../../tests/fixtures/konami_modD_cap.mtl");
const LEGACY_M: &[u8] = include_bytes!("../../tests/fixtures/legacy19to16_oral.model");
const LEGACY_T: &[u8] = include_bytes!("../../tests/fixtures/legacy19to16_oral.mtl");
const BOOTS17_M: &[u8] = include_bytes!("../../tests/fixtures/konami17_boots_k0051.model");
const BOOTS17_T: &[u8] = include_bytes!("../../tests/fixtures/konami17_boots_k0051.mtl");
const GLOVE17_M: &[u8] = include_bytes!("../../tests/fixtures/konami17_glove_r_g101.model");
const GLOVE17_T: &[u8] = include_bytes!("../../tests/fixtures/konami17_glove_r_g101.mtl");
const BOOTS21_F: &[u8] = include_bytes!("../../tests/fixtures/konami21_boots_k0051.fmdl");
const BOOTS21_S: &[u8] = include_bytes!("../../tests/fixtures/konami21_boots_k0051.skl");
const TRACER_BOOTS_M: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_boots.model");
const TRACER_BOOTS_T: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_boots.mtl");
const TRACER_GLOVE_M: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_glove_l.model");
const TRACER_GLOVE_T: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_glove_l.mtl");
const TRACER_FACE_M: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_face_high.model");
const TRACER_FACE_T: &[u8] = include_bytes!("../../tests/fixtures/tracer_prefox_face.mtl");
const CARD_M: &[u8] = include_bytes!("../../tests/fixtures/konami_card.model");
const CARD_T: &[u8] = include_bytes!("../../tests/fixtures/konami_card_red.mtl");

fn fox(bytes: &[u8]) -> NativeModelBundle {
    NativeModelBundle::Fox {
        model: ::fmdl::Model::from_file(&::fmdl::FmdlFile::read(bytes).expect("fmdl"))
            .expect("model"),
        skl: None,
    }
}

/// An FMDL with its companion `.skl`.
fn fox_with_skl(fmdl: &[u8], skl: &[u8]) -> NativeModelBundle {
    NativeModelBundle::Fox {
        model: ::fmdl::Model::from_file(&::fmdl::FmdlFile::read(fmdl).expect("fmdl"))
            .expect("model"),
        skl: Some(::fmdl::SklFile::read(skl).expect("skl")),
    }
}

fn prefox(model: &[u8], mtl: &[u8]) -> NativeModelBundle {
    NativeModelBundle::PreFox {
        model: ::pes_model::model::Model::from_file(
            &::pes_model::format::PreFoxModel::read(model).expect("model"),
        )
        .expect("from_file"),
        mtl: ::pes_model::format::mtl::MaterialSet::read(mtl).expect("mtl"),
    }
}

/// `(code, subject, detail)` triples of `findings`.
fn codes(findings: &[Finding]) -> Vec<(&'static str, Subject, &str)> {
    findings
        .iter()
        .map(|f| (f.code, f.subject.clone(), f.detail.as_str()))
        .collect()
}

/// `blends_differing_deltas` over one mesh whose group is every bone in order.
fn blends(deltas: &[Option<Affine>], rows: &[([u8; 4], [f32; 4])]) -> bool {
    let group: Vec<usize> = (0..deltas.len()).collect();
    let indices: Vec<[u8; 4]> = rows.iter().map(|row| row.0).collect();
    let weights: Vec<[f32; 4]> = rows.iter().map(|row| row.1).collect();
    blends_differing_deltas(
        deltas,
        std::iter::once((
            group.as_slice(),
            Some(indices.as_slice()),
            Some(weights.as_slice()),
        )),
        |weight: f32| weight > 0.0,
    )
}

/// A translation by `x` along the x axis.
fn shifted(x: f32) -> Affine {
    Affine::from_rotation_translation(
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [x, 0.0, 0.0],
    )
}

/// A pre-Fox bundle with one bone per `(name, bind pose)` and one mesh of `rows`.
fn prefox_skinned(bones: &[(&str, Affine)], rows: &[([u8; 4], [f32; 4])]) -> NativeModelBundle {
    let positions = vec![[0.0; 3]; rows.len()];
    NativeModelBundle::PreFox {
        model: ::pes_model::model::Model {
            flags: 0,
            bones: bones
                .iter()
                .map(|(name, pose)| ::pes_model::format::Bone {
                    name: name.to_string(),
                    matrix: pose.inverse().expect("invertible").0,
                })
                .collect(),
            materials: vec!["mat".to_string()],
            meshes: vec![::pes_model::model::Mesh {
                name: None,
                extension_headers: vec![],
                tags: vec![],
                vertices: ::pes_model::format::MeshVertices {
                    positions: positions.clone(),
                    normals: None,
                    tangents: None,
                    bitangents: None,
                    colors: None,
                    uvs: vec![],
                    bone_indices: Some(rows.iter().map(|row| row.0).collect()),
                    bone_weights: Some(rows.iter().map(|row| row.1).collect()),
                    bone_weight_width: 4,
                },
                faces: vec![[0, 0, 0]],
                lower_lods: vec![],
                bone_group: (0..bones.len()).collect(),
                material: 0,
                bounds: ::pes_model::format::BoundingBox::of(&positions),
                order: 0,
                editor_data: vec![],
            }],
            extension_headers: vec![],
            bounds: ::pes_model::format::BoundingBox::of(&positions),
            lod: ::pes_model::format::LodRecord::for_levels(0),
        },
        mtl: ::pes_model::format::mtl::MaterialSet {
            materials: vec![],
            style: ::pes_model::format::mtl::MtlStyle::default(),
        },
    }
}

/// The (position, normal xyz, uv0) multiset comparison: vertex order is free, every
/// component must match within `eps`.
fn vertex_multiset(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
) -> Vec<([f32; 3], [f32; 3], [f32; 2])> {
    let mut rows: Vec<_> = positions
        .iter()
        .zip(normals)
        .zip(uvs)
        .map(|((p, n), uv)| (*p, *n, *uv))
        .collect();
    rows.sort_by(|a, b| {
        (a.0, a.1, a.2)
            .partial_cmp(&(b.0, b.1, b.2))
            .expect("no NaN")
    });
    rows
}

/// Faces as position triples rotated smallest-first, then sorted.
fn face_set(positions: &[[f32; 3]], faces: &[[u16; 3]]) -> Vec<[[f32; 3]; 3]> {
    let mut out: Vec<[[f32; 3]; 3]> = faces
        .iter()
        .map(|face| {
            let pts = face.map(|i| positions[usize::from(i)]);
            let start = (0..3)
                .min_by(|&a, &b| pts[a].partial_cmp(&pts[b]).expect("no NaN"))
                .expect("three corners");
            [pts[start], pts[(start + 1) % 3], pts[(start + 2) % 3]]
        })
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    out
}

/// The unskinned IR of `unskinned_mesh_gets_the_static_bone`.
fn unskinned_ir() -> CanonicalModel {
    CanonicalModel {
        bones: vec![],
        meshes: vec![Mesh {
            vertices: Vertices {
                positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                ..Vertices::default()
            },
            faces: vec![[0, 1, 2]],
            bone_group: vec![],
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

mod conversions;
mod pre_check;
mod static_bone;

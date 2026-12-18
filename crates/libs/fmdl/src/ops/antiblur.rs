//! Anti-blur encoding: PES duplicates flagged meshes with a fuzzblock
//! material so motion-blur passes can draw them separately. `encode` adds
//! the duplicates, `decode` strips them again.

use std::collections::HashMap;

use crate::format::FmdlError;
use crate::model::{MaterialInstance, Model, Texture};

/// The directory the fuzzblock materials' dummy normal and specular maps
/// live in.
const TEXTURE_DIRECTORY: &str = "/Assets/pes16/model/character/common/sourceimages/";

/// Adds the anti-blur duplicate of every mesh flagged `has_antiblur_meshes`
/// right after it, with a fuzzblock material and the source's custom
/// bounding box, and sets `extensions.antiblur`. Does nothing on a model
/// that already declares anti-blur (a file carrying the flag already has
/// its duplicates; `decode` is what clears it). An invalid model (a
/// dangling index `Model::validate` names) is an error, never a panic.
pub fn encode(model: &mut Model) -> Result<(), FmdlError> {
    model.validate()?;
    if model.extensions.antiblur {
        return Ok(());
    }
    let old_meshes = std::mem::take(&mut model.meshes);
    let mut meshes = Vec::with_capacity(old_meshes.len());
    // Old mesh index to its index in the new list, and to its duplicate's.
    let mut old_to_new = Vec::with_capacity(old_meshes.len());
    let mut duplicates: HashMap<usize, usize> = HashMap::new();
    let mut antiblur_materials: HashMap<usize, usize> = HashMap::new();
    for (index, mesh) in old_meshes.into_iter().enumerate() {
        old_to_new.push(meshes.len());
        let duplicate = if mesh.has_antiblur_meshes && !mesh.is_antiblur_mesh {
            let material = *antiblur_materials.entry(mesh.material).or_insert_with(|| {
                let index = model.materials.len();
                model
                    .materials
                    .push(antiblur_material(&model.materials[mesh.material]));
                index
            });
            let mut duplicate = mesh.clone();
            duplicate.material = material;
            duplicate.alpha_flags = 128 | (mesh.alpha_flags & 32);
            duplicate.shadow_flags = 1;
            duplicate.has_antiblur_meshes = false;
            duplicate.is_antiblur_mesh = true;
            Some(duplicate)
        } else {
            None
        };
        meshes.push(mesh);
        if let Some(duplicate) = duplicate {
            duplicates.insert(index, meshes.len());
            meshes.push(duplicate);
        }
    }
    model.meshes = meshes;
    for group in &mut model.mesh_groups {
        let mut list = Vec::with_capacity(group.meshes.len());
        for mesh in &group.meshes {
            list.push(old_to_new[*mesh]);
            if let Some(duplicate) = duplicates.get(mesh) {
                list.push(*duplicate);
            }
        }
        group.meshes = list;
    }
    model.extensions.antiblur = true;
    Ok(())
}

/// Removes every mesh flagged `is_antiblur_mesh` and every material only
/// those meshes used, renumbers group mesh lists and mesh material indices,
/// and clears `extensions.antiblur`. An invalid model (a dangling index
/// `Model::validate` names) is an error, never a panic.
pub fn decode(model: &mut Model) -> Result<(), FmdlError> {
    model.validate()?;
    let old_meshes = std::mem::take(&mut model.meshes);
    let mut kept = Vec::with_capacity(old_meshes.len());
    let mut old_to_new = vec![usize::MAX; old_meshes.len()];
    let mut removable = vec![false; model.materials.len()];
    for (index, mesh) in old_meshes.into_iter().enumerate() {
        if mesh.is_antiblur_mesh {
            removable[mesh.material] = true;
        } else {
            old_to_new[index] = kept.len();
            kept.push(mesh);
        }
    }
    // A material still used by a surviving mesh is not removable.
    for mesh in &kept {
        removable[mesh.material] = false;
    }

    let mut material_map = vec![usize::MAX; model.materials.len()];
    let mut materials = Vec::with_capacity(model.materials.len());
    for (index, material) in model.materials.drain(..).enumerate() {
        if !removable[index] {
            material_map[index] = materials.len();
            materials.push(material);
        }
    }
    model.materials = materials;

    for mesh in &mut kept {
        mesh.material = material_map[mesh.material];
    }
    model.meshes = kept;
    for group in &mut model.mesh_groups {
        group.meshes.retain(|mesh| old_to_new[*mesh] != usize::MAX);
        for mesh in &mut group.meshes {
            *mesh = old_to_new[*mesh];
        }
    }
    // A split duplicate emptied its whole split-mesh group: drop every
    // `split_mesh_group` left with no meshes and no children, remap the
    // survivors' parents, and let the mesh-splitting flag follow.
    let mut has_children = vec![false; model.mesh_groups.len()];
    for group in &model.mesh_groups {
        if let Some(parent) = group.parent {
            has_children[parent] = true;
        }
    }
    let old_groups = std::mem::take(&mut model.mesh_groups);
    let mut group_map = vec![usize::MAX; old_groups.len()];
    let mut groups = Vec::with_capacity(old_groups.len());
    for (index, group) in old_groups.into_iter().enumerate() {
        if group.split_mesh_group && group.meshes.is_empty() && !has_children[index] {
            continue;
        }
        group_map[index] = groups.len();
        groups.push(group);
    }
    for group in &mut groups {
        if let Some(parent) = group.parent {
            group.parent = Some(group_map[parent]);
        }
    }
    model.extensions.mesh_splitting = groups.iter().any(|group| group.split_mesh_group);
    model.mesh_groups = groups;
    model.extensions.antiblur = false;
    Ok(())
}

/// The fuzzblock material for `source`: `<name> antiblur`, the uvscroll
/// variant when the source scrolls its base texture, and the source's base
/// color texture plus the dummy normal and specular maps.
fn antiblur_material(source: &MaterialInstance) -> MaterialInstance {
    let scrolls = source
        .parameters
        .iter()
        .any(|(name, _)| name == "UV0_Speed_U" || name == "UV0_Speed_V");
    let mut parameters = vec![("MatParamIndex_0".to_owned(), [0.0; 4])];
    let (shader, technique) = if scrolls {
        for (name, values) in &source.parameters {
            if name == "UV0_Speed_U" || name == "UV0_Speed_V" || name == "Offset" {
                parameters.push((name.clone(), *values));
            }
        }
        (
            "fox3ddf_blin_fuzzblock_uvscroll",
            "fox3DDF_Blin_Fuzzblock_UVScroll",
        )
    } else {
        ("fox3ddf_blin_fuzzblock", "fox3DDF_Blin_Fuzzblock")
    };

    let mut textures = Vec::new();
    let base = source
        .textures
        .iter()
        .find(|(sampler, _)| sampler == "Base_Tex_SRGB")
        .or_else(|| {
            source
                .textures
                .iter()
                .find(|(sampler, _)| sampler.to_lowercase().contains("base"))
        })
        .or_else(|| source.textures.first());
    if let Some((_, texture)) = base {
        textures.push(("Base_Tex_SRGB".to_owned(), texture.clone()));
    }
    textures.push((
        "NormalMap_Tex_NRM".to_owned(),
        Texture {
            file_name: "dummy_nrm.ftex".to_owned(),
            directory: TEXTURE_DIRECTORY.to_owned(),
        },
    ));
    textures.push((
        "SpecularMap_Tex_LIN".to_owned(),
        Texture {
            file_name: "dummy_srm.ftex".to_owned(),
            directory: TEXTURE_DIRECTORY.to_owned(),
        },
    ));

    MaterialInstance {
        name: format!("{} antiblur", source.name),
        shader: shader.to_owned(),
        technique: technique.to_owned(),
        textures,
        parameters,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{FmdlFile, MeshVertices};
    use crate::model::{Bone, BoundingBox, Extensions, Mesh, MeshGroup, Texture};

    const ORAL: &[u8] = include_bytes!("../../tests/fixtures/addon_oral.fmdl");
    const AU_LOW: &[u8] = include_bytes!("../../tests/fixtures/konami_au_Low_parts.fmdl");

    fn load(bytes: &[u8]) -> Model {
        Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap()
    }

    #[test]
    fn encode_flagged_oral() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();

        assert_eq!(model.meshes.len(), 2);
        assert_eq!(model.materials.len(), 2);
        let duplicate = &model.meshes[1];
        assert!(duplicate.is_antiblur_mesh);
        assert!(!duplicate.has_antiblur_meshes);
        assert_eq!(duplicate.alpha_flags, 128);
        assert_eq!(duplicate.shadow_flags, 1);
        assert_eq!(
            duplicate.custom_bounding_box,
            model.meshes[0].custom_bounding_box
        );
        assert_eq!(duplicate.vertices, model.meshes[0].vertices);
        assert_eq!(duplicate.faces, model.meshes[0].faces);
        assert_eq!(duplicate.bone_group, model.meshes[0].bone_group);

        let material = &model.materials[1];
        assert_eq!(material.name, "Material antiblur");
        assert_eq!(material.shader, "fox3ddf_blin_fuzzblock");
        assert_eq!(material.technique, "fox3DDF_Blin_Fuzzblock");
        assert_eq!(
            material
                .textures
                .iter()
                .map(|(sampler, t)| (sampler.as_str(), t.directory.as_str(), t.file_name.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (
                    "Base_Tex_SRGB",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_bsm.dds"
                ),
                (
                    "NormalMap_Tex_NRM",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_nrm.ftex"
                ),
                (
                    "SpecularMap_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_srm.ftex"
                ),
            ]
        );
        assert_eq!(
            material.parameters,
            vec![("MatParamIndex_0".to_owned(), [0.0; 4])]
        );
        assert_eq!(model.mesh_groups[0].meshes, [0, 1]);
        assert!(model.extensions.antiblur);
    }

    #[test]
    fn a_two_sided_source_keeps_its_two_sided_bit_on_the_duplicate() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        model.meshes[0].alpha_flags = 32 | 128;
        encode(&mut model).unwrap();
        assert!(model.meshes[1].is_antiblur_mesh);
        assert_eq!(model.meshes[1].alpha_flags, 160);
    }

    #[test]
    fn encode_decode_round_trip() {
        // The flag the encode sets is cleared by decode, so the source model
        // starts with it unset.
        let mut oral = load(ORAL);
        oral.meshes[0].has_antiblur_meshes = true;
        oral.extensions.antiblur = false;
        let mut encoded = oral.clone();
        encode(&mut encoded).unwrap();
        decode(&mut encoded).unwrap();
        assert_eq!(encoded, oral);

        let mut au_low = load(AU_LOW);
        au_low.meshes[0].has_antiblur_meshes = true;
        au_low.meshes[2].has_antiblur_meshes = true;
        let mut encoded = au_low.clone();
        encode(&mut encoded).unwrap();
        assert_eq!(encoded.meshes.len(), 6);
        for group in &encoded.mesh_groups {
            for mesh in &group.meshes {
                assert!(*mesh < encoded.meshes.len());
            }
        }
        decode(&mut encoded).unwrap();
        assert_eq!(encoded, au_low);
    }

    #[test]
    fn encode_is_idempotent() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();
        let once = model.clone();
        encode(&mut model).unwrap();
        assert_eq!(model, once);
    }

    #[test]
    fn uvscroll_source_gets_uvscroll_material() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        model.materials[0]
            .parameters
            .push(("UV0_Speed_U".to_owned(), [0.5, 0.0, 0.0, 0.0]));
        model.materials[0]
            .parameters
            .push(("Offset".to_owned(), [1.0; 4]));
        encode(&mut model).unwrap();

        let material = &model.materials[1];
        assert_eq!(material.shader, "fox3ddf_blin_fuzzblock_uvscroll");
        assert_eq!(material.technique, "fox3DDF_Blin_Fuzzblock_UVScroll");
        assert_eq!(
            material.parameters,
            vec![
                ("MatParamIndex_0".to_owned(), [0.0; 4]),
                ("UV0_Speed_U".to_owned(), [0.5, 0.0, 0.0, 0.0]),
                ("Offset".to_owned(), [1.0; 4]),
            ]
        );
    }

    #[test]
    fn encoded_model_survives_a_file_round_trip() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();
        let again = Model::from_file(&model.to_file().unwrap()).unwrap();
        assert_eq!(again, model);
    }

    #[test]
    fn encode_rejects_a_dangling_material() {
        let mut model = load(ORAL);
        model.meshes[0].material = model.materials.len();
        model.meshes[0].has_antiblur_meshes = true;
        assert!(matches!(
            encode(&mut model),
            Err(FmdlError::BadReference {
                what: "material instance",
                index: 1
            })
        ));
    }

    #[test]
    fn decode_rejects_a_dangling_group_mesh() {
        let mut model = load(ORAL);
        model.mesh_groups[0].meshes.push(model.meshes.len());
        assert!(matches!(
            decode(&mut model),
            Err(FmdlError::BadReference {
                what: "mesh",
                index: 1
            })
        ));
    }

    #[test]
    fn decode_keeps_a_shared_material() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();
        // Point the anti-blur mesh at the material its source also uses.
        model.meshes[1].material = 0;
        decode(&mut model).unwrap();
        assert_eq!(model.meshes.len(), 1);
        // Material 0 was shared and stays; the orphaned fuzzblock material
        // is not one only the removed meshes used, so it stays too.
        assert_eq!(model.materials.len(), 2);
        assert_eq!(model.meshes[0].material, 0);
        assert_eq!(model.materials[0].name, "Material");
        assert!(!model.extensions.antiblur);
    }

    // A hand-set box follows the duplicate, so the group's computed box
    // does not grow back to the geometry.
    #[test]
    fn a_duplicate_keeps_the_custom_bounding_box() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        let custom = BoundingBox {
            max: [0.01, 1.5, 0.01, 1.0],
            min: [-0.01, 1.49, -0.01, 1.0],
        };
        model.meshes[0].custom_bounding_box = Some(custom);
        model.meshes[0].has_antiblur_meshes = true;
        model.mesh_groups[0].bounding_box = None;
        encode(&mut model).unwrap();
        assert_eq!(model.meshes[1].custom_bounding_box, Some(custom));

        let file = model.to_file().unwrap();
        // The group's computed box is the custom box, and the header
        // lists both meshes.
        let box_id = usize::from(file.mesh_group_assignments[0].bounding_box_id);
        assert_eq!(file.bounding_boxes[box_id].max, [0.01, 1.5, 0.01, 1.0]);
        assert_eq!(file.bounding_boxes[box_id].min, [-0.01, 1.49, -0.01, 1.0]);
        let tail = String::from_utf8_lossy(file.extension_tail());
        assert!(tail.contains("Custom-Bounding-Box-Meshes: 0, 1"));
    }

    // A flagged mesh split into components between two encodes: the
    // `extensions.antiblur` flag, not adjacency, keeps encode idempotent.
    #[test]
    fn encode_is_idempotent_after_a_split() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();
        assert_eq!(model.meshes.len(), 2);

        // Make the source need splitting: a bone group over the limit and
        // loose vertices weighted across it, so it fragments into more
        // than one component (adjacency then no longer shields it).
        model.bones.extend((1usize..40).map(|index| Bone {
            name: format!("bone{index}"),
            parent: index.checked_sub(1),
            bounding_box: BoundingBox {
                max: [0.0; 4],
                min: [0.0; 4],
            },
            local_position: [0.0; 4],
            world_position: [0.0, index as f32, 0.0, 1.0],
        }));
        let mesh = &mut model.meshes[0];
        mesh.bone_group = (0..40).collect();
        for slot in 1usize..40 {
            mesh.vertices.positions.push([10.0 + slot as f32, 0.0, 0.0]);
            if let Some(normals) = &mut mesh.vertices.normals {
                normals.push(normals[0]);
            }
            if let Some(tangents) = &mut mesh.vertices.tangents {
                tangents.push(tangents[0]);
            }
            if let Some(colors) = &mut mesh.vertices.colors {
                colors.push(colors[0]);
            }
            for uvs in &mut mesh.vertices.uvs {
                uvs.push(uvs[0]);
            }
            if let Some(weights) = &mut mesh.vertices.bone_weights {
                weights.push([255, 0, 0, 0]);
            }
            if let Some(indices) = &mut mesh.vertices.bone_indices {
                indices.push([slot as u8, 0, 0, 0]);
            }
        }
        crate::ops::split::encode(&mut model, None).unwrap();
        assert!(model.meshes.len() > 2);
        let before = model.clone();
        encode(&mut model).unwrap();
        assert_eq!(model, before);
    }

    // The community exporter duplicates anti-blur meshes first and splits
    // after, so a split duplicate empties a whole split-mesh group on
    // decode: the group must go with it, or the file it writes fails
    // `split::decode` ("a split-mesh group holds no meshes").
    #[test]
    fn decode_drops_a_split_group_the_duplicate_emptied() {
        let mut model = load(ORAL);
        model.extensions.antiblur = false;
        model.meshes[0].has_antiblur_meshes = true;

        // Make the mesh need splitting before the duplicate is cloned, so
        // both copies split into groups of their own.
        model.bones.extend((1usize..40).map(|index| Bone {
            name: format!("bone{index}"),
            parent: index.checked_sub(1),
            bounding_box: BoundingBox {
                max: [0.0; 4],
                min: [0.0; 4],
            },
            local_position: [0.0; 4],
            world_position: [0.0, index as f32, 0.0, 1.0],
        }));
        let mesh = &mut model.meshes[0];
        mesh.bone_group = (0..40).collect();
        for slot in 1usize..40 {
            mesh.vertices.positions.push([10.0 + slot as f32, 0.0, 0.0]);
            if let Some(normals) = &mut mesh.vertices.normals {
                normals.push(normals[0]);
            }
            if let Some(tangents) = &mut mesh.vertices.tangents {
                tangents.push(tangents[0]);
            }
            if let Some(colors) = &mut mesh.vertices.colors {
                colors.push(colors[0]);
            }
            for uvs in &mut mesh.vertices.uvs {
                uvs.push(uvs[0]);
            }
            if let Some(weights) = &mut mesh.vertices.bone_weights {
                weights.push([255, 0, 0, 0]);
            }
            if let Some(indices) = &mut mesh.vertices.bone_indices {
                indices.push([slot as u8, 0, 0, 0]);
            }
        }

        encode(&mut model).unwrap();
        assert_eq!(model.meshes.len(), 2);
        crate::ops::split::encode(&mut model, None).unwrap();
        // Two split groups: one per copy, both children of group 0.
        assert_eq!(
            model
                .mesh_groups
                .iter()
                .filter(|group| group.split_mesh_group)
                .count(),
            2
        );

        decode(&mut model).unwrap();
        // The duplicate's group is gone entirely; the source's stays.
        let split_groups: Vec<_> = model
            .mesh_groups
            .iter()
            .filter(|group| group.split_mesh_group)
            .collect();
        assert_eq!(split_groups.len(), 1);
        assert!(!split_groups[0].meshes.is_empty());
        assert!(model.extensions.mesh_splitting);

        // The written file reads back and its split decodes.
        let file = model.to_file().unwrap();
        let mut again = Model::from_file(&FmdlFile::read(&file.write()).unwrap()).unwrap();
        crate::ops::split::decode(&mut again).unwrap();
    }

    /// A mesh with no vertices on material `material`, flagged
    /// `is_antiblur_mesh` when `antiblur`.
    fn bare_mesh(material: usize, antiblur: bool) -> Mesh {
        Mesh {
            vertices: MeshVertices::default(),
            faces: Vec::new(),
            bone_group: Vec::new(),
            material,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: antiblur,
            custom_bounding_box: None,
        }
    }

    fn material(name: &str) -> MaterialInstance {
        MaterialInstance {
            name: name.to_owned(),
            shader: "shader".to_owned(),
            technique: "technique".to_owned(),
            textures: Vec::new(),
            parameters: Vec::new(),
        }
    }

    fn group(name: &str, parent: Option<usize>, meshes: Vec<usize>, split: bool) -> MeshGroup {
        MeshGroup {
            name: name.to_owned(),
            parent,
            meshes,
            bounding_box: None,
            visible: true,
            split_mesh_group: split,
        }
    }

    // An emptied split-mesh group ahead of a surviving parent group
    // shifts the survivors' indices: the child's parent must be
    // remapped, not left pointing at its old slot.
    #[test]
    fn decode_remaps_a_childs_parent_past_a_dropped_group() {
        let mut model = Model {
            bones: Vec::new(),
            materials: vec![material("a"), material("b")],
            meshes: vec![bare_mesh(0, false), bare_mesh(1, true), bare_mesh(0, false)],
            mesh_groups: vec![
                group("split-mesh", Some(1), vec![1], true),
                group("parent", None, vec![0], false),
                group("child", Some(1), vec![2], false),
            ],
            extensions: Extensions {
                mesh_splitting: true,
                antiblur: true,
                ..Extensions::default()
            },
            bone_matrices: None,
        };
        decode(&mut model).unwrap();

        assert_eq!(model.meshes.len(), 2);
        assert_eq!(model.mesh_groups.len(), 2);
        assert_eq!(model.mesh_groups[0].name, "parent");
        assert_eq!(model.mesh_groups[0].meshes, vec![0]);
        assert_eq!(model.mesh_groups[1].name, "child");
        assert_eq!(model.mesh_groups[1].parent, Some(0));
        assert_eq!(model.mesh_groups[1].meshes, vec![1]);
    }

    // A material whose base texture sampler is not the canonical name
    // still lends it to the fuzzblock material: the case-insensitive
    // "base" match finds BASE_TEX behind an unrelated first texture,
    // where a case-sensitive match would fall back to that first one.
    #[test]
    fn a_base_texture_named_in_capitals_is_the_fuzz_material_s_base() {
        let texture = |file_name: &str| Texture {
            file_name: file_name.to_owned(),
            directory: "/Assets/pes16/model/character/".to_owned(),
        };
        let mut model = Model {
            bones: Vec::new(),
            materials: vec![MaterialInstance {
                name: "Material".to_owned(),
                shader: "fox3ddf_blin".to_owned(),
                technique: "fox3DDF_Blin".to_owned(),
                textures: vec![
                    ("Other".to_owned(), texture("other.ftex")),
                    ("BASE_TEX".to_owned(), texture("base.ftex")),
                ],
                parameters: Vec::new(),
            }],
            meshes: vec![bare_mesh(0, false)],
            mesh_groups: vec![group("group", None, vec![0], false)],
            extensions: Extensions::default(),
            bone_matrices: None,
        };
        model.meshes[0].has_antiblur_meshes = true;
        encode(&mut model).unwrap();

        assert_eq!(model.materials.len(), 2);
        assert_eq!(
            model.materials[1].textures[0],
            ("Base_Tex_SRGB".to_owned(), texture("base.ftex"))
        );
    }

    // When the emptied split-mesh group was the last one, no
    // `split_mesh_group` survives and the flag must clear.
    #[test]
    fn decode_clears_mesh_splitting_with_the_last_split_group() {
        let mut model = Model {
            bones: Vec::new(),
            materials: vec![material("a"), material("b")],
            meshes: vec![bare_mesh(0, false), bare_mesh(1, true)],
            mesh_groups: vec![
                group("parent", None, vec![0], false),
                group("split-mesh", Some(0), vec![1], true),
            ],
            extensions: Extensions {
                mesh_splitting: true,
                antiblur: true,
                ..Extensions::default()
            },
            bone_matrices: None,
        };
        decode(&mut model).unwrap();

        assert_eq!(model.mesh_groups.len(), 1);
        assert!(!model.extensions.mesh_splitting);
        assert!(!model.extensions.antiblur);
    }
}

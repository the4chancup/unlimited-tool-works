use super::*;

#[test]
fn every_fixture_loads() {
    for bytes in FIXTURES {
        Model::from_file(&FmdlFile::read(bytes).unwrap()).unwrap();
    }
}

#[test]
fn the_headers_alone_say_whether_a_file_holds_antiblur_copies() {
    for (index, bytes) in FIXTURES.iter().enumerate() {
        // The file as it is, then with every mesh asking for a copy, then with the copies.
        let mut asking = model(bytes);
        for mesh in &mut asking.meshes {
            mesh.has_antiblur_meshes = true;
        }
        let mut copied = asking.clone();
        // One fixture declares anti-blur without holding a copy, and `encode` leaves such a
        // file alone.
        copied.extensions.antiblur = false;
        crate::ops::antiblur::encode(&mut copied).unwrap();
        for (file, copies) in [
            (FmdlFile::read(bytes).unwrap(), false),
            (asking.to_file().unwrap(), false),
            (copied.to_file().unwrap(), true),
        ] {
            let lifted = Model::from_file(&file).unwrap();
            assert_eq!(
                lifted.meshes.iter().any(|mesh| mesh.is_antiblur_mesh),
                copies,
                "premise: fixture {index}"
            );
            assert_eq!(has_antiblur_copies(&file), copies, "fixture {index}");
        }
    }
}

/// (name, parent, local position) per bone.
type ExpectedBones<'a> = &'a [(&'a str, Option<usize>, [f32; 4])];
/// (sampler, directory, file name) per texture.
type ExpectedTextures<'a> = &'a [(&'a str, &'a str, &'a str)];
/// (name, values) per material parameter.
type ExpectedParameters<'a> = &'a [(&'a str, [f32; 4])];
/// (name, parent, visible, meshes, has a bounding box) per group.
type ExpectedGroups<'a> = &'a [(&'a str, Option<usize>, bool, &'a [usize], bool)];
/// (vertex count, face count, material, alpha, shadow, bone group).
type ExpectedMeshes<'a> = &'a [(usize, usize, usize, u8, u8, &'a [usize])];

fn check(
    bytes: &[u8],
    bones: ExpectedBones<'_>,
    materials: &[(
        &str,
        &str,
        &str,
        ExpectedTextures<'_>,
        ExpectedParameters<'_>,
    )],
    groups: ExpectedGroups<'_>,
    meshes: ExpectedMeshes<'_>,
) {
    let model = model(bytes);
    assert_eq!(model.bones.len(), bones.len());
    for (bone, (name, parent, local)) in model.bones.iter().zip(bones) {
        assert_eq!(bone.name, *name);
        assert_eq!(bone.parent, *parent);
        // The expected file prints positions at 4 decimals; compare at
        // that precision.
        for (component, want) in bone.local_position.iter().zip(local) {
            assert!(
                (component - want).abs() < 1e-4,
                "{name}: {component} != {want}"
            );
        }
    }
    assert_eq!(model.materials.len(), materials.len());
    for (material, (name, shader, technique, textures, parameters)) in
        model.materials.iter().zip(materials)
    {
        assert_eq!(material.name, *name);
        assert_eq!(material.shader, *shader);
        assert_eq!(material.technique, *technique);
        assert_eq!(material.textures.len(), textures.len());
        for ((sampler, texture), (want_sampler, want_dir, want_file)) in
            material.textures.iter().zip(*textures)
        {
            assert_eq!(sampler, want_sampler);
            assert_eq!(texture.directory, *want_dir);
            assert_eq!(texture.file_name, *want_file);
        }
        assert_eq!(material.parameters.len(), parameters.len());
        for ((param, values), (want_param, want_values)) in
            material.parameters.iter().zip(*parameters)
        {
            assert_eq!(param, want_param);
            assert_eq!(values, want_values);
        }
    }
    assert_eq!(model.mesh_groups.len(), groups.len());
    for (group, (name, parent, visible, meshes, bbox)) in model.mesh_groups.iter().zip(groups) {
        assert_eq!(group.name, *name);
        assert_eq!(group.parent, *parent);
        assert_eq!(group.visible, *visible);
        assert_eq!(group.meshes, *meshes);
        assert_eq!(group.bounding_box.is_some(), *bbox);
    }
    assert_eq!(model.meshes.len(), meshes.len());
    for (mesh, (verts, faces, material, alpha, shadow, bone_group)) in
        model.meshes.iter().zip(meshes)
    {
        assert_eq!(mesh.vertices.positions.len(), *verts);
        assert_eq!(mesh.faces.len(), *faces);
        assert_eq!(mesh.material, *material);
        assert_eq!(mesh.alpha_flags, *alpha);
        assert_eq!(mesh.shadow_flags, *shadow);
        assert_eq!(mesh.bone_group, *bone_group);
        assert_eq!(mesh.custom_bounding_box, None);
    }
}

#[test]
fn highneck_content() {
    check(
        HIGHNECK,
        &[
            ("sk_chest", None, [-0.0, 0.1667, 0.0138, 1.0]),
            ("sk_neck", Some(0), [-0.0, 0.2693, 0.0197, 1.0]),
            ("sk_head", Some(1), [-0.0, 0.108, 0.0209, 1.0]),
            ("dsk_scm", None, [0.0, 0.0, 0.0, 1.0]),
            ("dsk_neckback", None, [0.0, 0.0, 0.0, 1.0]),
            ("dsk_clavicle_r", None, [0.0, 0.0, 0.0, 1.0]),
            ("dsk_clavicle_l", None, [0.0, 0.0, 0.0, 1.0]),
        ],
        &[(
            "accessory",
            "pes_3ddf_basic_color_translucent",
            "pes3DDF_Blin_Translucent_NC",
            &[
                (
                    "Base_Tex_SRGB",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "accessory_bsm.tga",
                ),
                (
                    "NormalMap_Tex_NRM",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "accessory_nrm.tga",
                ),
                (
                    "SpecularMap_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "accessory_srm.tga",
                ),
                (
                    "Translucent_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "accessory_trm.tga",
                ),
            ],
            &[
                ("MatParamIndex_0", [39.0, 0.0, 0.0, 0.0]),
                (
                    "SelfColor",
                    // `0.764706015586853`/`0.16493700444698334` from the
                    // expected file, shortened to the same f32 values.
                    [0.764706, 0.164937, 0.164937, 1.0],
                ),
            ],
        )],
        &[("MESH_highneck", None, true, &[0], true)],
        &[(204, 320, 0, 0, 0, &[0, 1, 2, 3, 4, 5, 6])],
    );
}

#[test]
fn mouth_content() {
    check(
        MOUTH,
        &[
            ("sk_head", None, [-0.0, 0.108, 0.0209, 1.0]),
            ("skf_jaw", None, [-0.0, -0.0032, 0.0252, 1.0]),
            ("skf_cheek_s_l", None, [0.0479, 1.6215, 0.1396, 1.0]),
            ("skf_cheek_s_r", None, [-0.0479, 1.6215, 0.1396, 1.0]),
            ("skf_lip_s_l", None, [0.0236, 1.6297, 0.1615, 1.0]),
            ("skf_lip_s_r", None, [-0.0236, 1.6297, 0.1615, 1.0]),
        ],
        &[(
            "oral_mat",
            "fox_3ddf_translucent",
            "fox3DDF_Blin_Translucent_LNM",
            &[
                (
                    "Base_Tex_SRGB",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "oral_bsm.tga",
                ),
                (
                    "NormalMap_Tex_NRM",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "oral_nrm.tga",
                ),
                (
                    "SpecularMap_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "oral_srm.tga",
                ),
                (
                    "Translucent_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "oral_trm.tga",
                ),
            ],
            &[("MatParamIndex_0", [13.0, 0.0, 0.0, 0.0])],
        )],
        &[("MESH_mouth", None, true, &[0], true)],
        &[(325, 530, 0, 0, 0, &[0, 1, 2, 3, 4, 5])],
    );
}

#[test]
fn au_low_content() {
    check(
        AU_LOW,
        &[
            ("sk_belly", None, [0.0, 0.0, 0.0, 1.0]),
            ("sk_chest", Some(0), [-0.0, 0.1667, 0.0138, 1.0]),
            ("sk_neck", Some(1), [-0.0, 0.2693, 0.0197, 1.0]),
            ("sk_shoulder_l", Some(1), [0.1051, 0.2043, 0.0197, 1.0]),
            ("sk_upperarm_l", Some(3), [0.0899, 0.0, 0.0, 1.0]),
            ("sk_forearm_l", Some(4), [0.2041, -0.2051, -0.0197, 1.0]),
            ("sk_hand_l", Some(5), [0.164, -0.145, 0.1902, 1.0]),
            ("sk_shoulder_r", Some(1), [-0.1051, 0.2043, 0.0197, 1.0]),
            ("sk_upperarm_r", Some(7), [-0.0899, 0.0, 0.0, 1.0]),
            ("sk_forearm_r", Some(8), [-0.2041, -0.2051, -0.0197, 1.0]),
            ("sk_hand_r", Some(9), [-0.164, -0.145, 0.1902, 1.0]),
            ("sk_root_hip", None, [0.0, 1.0961, 0.0, 1.0]),
            ("sk_thigh_l", Some(11), [0.09, -0.0321, 0.0713, 1.0]),
            ("sk_leg_l", Some(12), [0.0513, -0.4167, 0.0349, 1.0]),
            ("sk_thigh_r", Some(11), [-0.09, -0.0321, 0.0713, 1.0]),
            ("sk_leg_r", Some(14), [-0.0513, -0.4167, 0.0349, 1.0]),
        ],
        &[(
            "audi_low",
            "pes_3ddf_crowd",
            "pes3DDF_Instancing_Crowd_Low",
            &[],
            &[
                ("MatParamIndex_0", [10.0, 0.0, 0.0, 0.0]),
                ("ModelId", [0.0, 0.0, 0.0, 0.0]),
                ("ShirtId", [0.0, 0.0, 0.0, 0.0]),
                ("FaceId", [28.0, 0.0, 0.0, 0.0]),
                ("ClothId", [0.0, 0.0, 0.0, 0.0]),
                ("IsUniform", [0.0, 0.0, 0.0, 0.0]),
                ("IsAway", [1.0, 0.0, 0.0, 0.0]),
                ("IsNationalFlag", [0.0, 0.0, 0.0, 0.0]),
                ("MufflerId", [0.0, 0.0, 0.0, 0.0]),
                ("ColorId", [12.0, 0.0, 0.0, 0.0]),
            ],
        )],
        &[
            ("MESH_au_Low", None, true, &[], false),
            ("MESH_lod_04", Some(0), true, &[0], true),
            ("MESH_lod_06", Some(0), true, &[1], true),
            ("MESH_lod_05", Some(0), true, &[2], true),
            ("MESH_lod_07", Some(0), true, &[3], true),
        ],
        &[
            (
                36,
                26,
                0,
                0,
                0,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            ),
            (
                31,
                18,
                0,
                0,
                0,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            ),
            (
                33,
                22,
                0,
                0,
                0,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            ),
            (
                31,
                18,
                0,
                0,
                0,
                &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            ),
        ],
    );
}

#[test]
fn oral_content() {
    check(
        ORAL,
        &[("sk_head", None, [0.0, 0.0, 0.0, 0.0])],
        &[(
            "Material",
            "fox3ddf_blin",
            "fox3DDF_Blin",
            &[
                (
                    "Base_Tex_SRGB",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_bsm.dds",
                ),
                (
                    "NormalMap_Tex_NRM",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_nrm.dds",
                ),
                (
                    "SpecularMap_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_srm.dds",
                ),
            ],
            &[("MatParamIndex_0", [0.0, 0.0, 0.0, 0.0])],
        )],
        &[("MESH_oral", None, true, &[0], true)],
        &[(4, 2, 0, 128, 131, &[0])],
    );
}

#[test]
fn placeholder_content() {
    check(
        PLACEHOLDER,
        &[],
        &[(
            "basic_fx",
            "fox3ddf_blin",
            "fox3DDF_Blin",
            &[
                (
                    "Base_Tex_SRGB",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy.tga",
                ),
                (
                    "NormalMap_Tex_NRM",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_nrm.tga",
                ),
                (
                    "SpecularMap_Tex_LIN",
                    "/Assets/pes16/model/character/common/sourceimages/",
                    "dummy_srm.tga",
                ),
            ],
            &[("MatParamIndex_0", [0.0, 0.0, 0.0, 0.0])],
        )],
        &[("MESH_placeholder", None, true, &[0], true)],
        &[(3, 1, 0, 128, 1, &[])],
    );
}

#[test]
fn extensions_flags() {
    let oral = model(ORAL);
    assert!(oral.extensions.antiblur);
    assert!(oral.extensions.vertex_loop_preservation);
    assert!(!oral.extensions.mesh_splitting);
    assert_eq!(oral.extensions.other, Vec::<String>::new());
    for bytes in [HIGHNECK, MOUTH, AU_LOW, PLACEHOLDER] {
        let model = model(bytes);
        assert_eq!(model.extensions, Extensions::default());
    }
}

#[test]
fn a_second_extensions_line_is_not_flags() {
    // Only the first line feeds the flags list; a repeated
    // `X-FMDL-Extensions` key lands in the object headers, which no
    // extension flag is ever looked up through.
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    let mut table = file.string_table.clone().unwrap();
    table.extend_from_slice(b"X-FMDL-Extensions: \nX-FMDL-Extensions: mesh-splitting\n\0");
    file.string_table = Some(table);
    let model = Model::from_file(&file).unwrap();
    assert!(!model.extensions.mesh_splitting);
}

#[test]
fn a_header_key_padded_with_spaces_still_reads() {
    // A writer that pads the key before its colon still means the header:
    // the padded `Custom-Bounding-Box-Meshes` marks mesh 0 exactly as the
    // unpadded key would.
    let mut file = plain_model().to_file().unwrap();
    file.string_table
        .as_mut()
        .unwrap()
        .extend_from_slice(b"X-FMDL-Extensions: \nCustom-Bounding-Box-Meshes : 0\n\0");
    let model = Model::from_file(&file).unwrap();
    assert_eq!(
        model.meshes[0].custom_bounding_box,
        model.mesh_groups[0].bounding_box
    );
    assert!(model.meshes[0].custom_bounding_box.is_some());
}

#[test]
fn over_flagged_split_mesh_groups_read_as_ordinary() {
    // Writers also list roots and empty groups in `Split-Mesh-Groups`:
    // a listed group is a container only with a parent and a mesh.
    let mut source = plain_model();
    source.mesh_groups[0].split_mesh_group = true; // a root holding mesh 0
    source.mesh_groups.push(MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: Vec::new(),
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    });
    source.extensions.mesh_splitting = true;
    let written = source.to_file().unwrap().write();
    let mut again = model(&written);
    assert!(!again.mesh_groups[0].split_mesh_group);
    assert!(!again.mesh_groups[1].split_mesh_group);
    // Decode sees no container; a rewrite lists neither group.
    crate::ops::split::decode(&mut again).unwrap();
    let rewritten = again.to_file().unwrap().write();
    assert_eq!(model(&rewritten), again);
}

#[test]
fn bad_material_reference() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    file.meshes[0].material_instance_id = 9;
    assert!(matches!(
        Model::from_file(&file),
        Err(FmdlError::BadReference {
            what: "material instance",
            index: 9,
        })
    ));
}

#[test]
fn bone_parent_cycle() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    file.bones[1].parent_bone_id = 1;
    assert!(matches!(
        Model::from_file(&file),
        Err(FmdlError::ParentCycle("bone"))
    ));
}

#[test]
fn mesh_without_group() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    file.mesh_group_assignments.clear();
    assert!(matches!(
        Model::from_file(&file),
        Err(FmdlError::BadMeshGroupAssignment(_))
    ));
}

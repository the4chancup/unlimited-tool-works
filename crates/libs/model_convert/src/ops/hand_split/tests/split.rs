use super::*;

#[test]
fn blender_reference_wrist() {
    let ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        wrist_mesh(),
    );
    let split = split_by_skeleton_group(&ir);
    assert_eq!(split.glove_r, None);
    let glove = split.glove_l.expect("left glove");
    assert_eq!(split.body.meshes[0].vertices.len(), 10);
    assert_eq!(split.body.meshes[0].faces.len(), 9);
    assert_eq!(glove.meshes[0].vertices.len(), 10);
    assert_eq!(glove.meshes[0].faces.len(), 9);
    // The literal face sets of hand_split_wrist.json (the file is the source).
    assert_eq!(
        face_set(&split.body),
        vec![
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
            [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 2.0, 0.0]],
            [[0.0, 1.0, 0.0], [1.0, 2.0, 0.0], [0.0, 2.0, 0.0]],
            [[1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]],
            [[1.0, 0.0, 0.0], [2.0, 1.0, 0.0], [1.0, 1.0, 0.0]],
            [[1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [2.0, 2.0, 0.0]],
            [[1.0, 1.0, 0.0], [2.0, 2.0, 0.0], [1.0, 2.0, 0.0]],
            [[1.0, 2.0, 0.0], [2.0, 2.0, 0.0], [1.5, 3.0, 0.0]],
        ]
    );
    assert_eq!(
        face_set(&glove),
        vec![
            [[1.5, 3.0, 0.0], [2.0, 2.0, 0.0], [3.0, 2.0, 0.0]],
            [[2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 1.0, 0.0]],
            [[2.0, 0.0, 0.0], [3.0, 1.0, 0.0], [2.0, 1.0, 0.0]],
            [[2.0, 1.0, 0.0], [3.0, 1.0, 0.0], [3.0, 2.0, 0.0]],
            [[2.0, 1.0, 0.0], [3.0, 2.0, 0.0], [2.0, 2.0, 0.0]],
            [[3.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 1.0, 0.0]],
            [[3.0, 0.0, 0.0], [4.0, 1.0, 0.0], [3.0, 1.0, 0.0]],
            [[3.0, 1.0, 0.0], [4.0, 1.0, 0.0], [4.0, 2.0, 0.0]],
            [[3.0, 1.0, 0.0], [4.0, 2.0, 0.0], [3.0, 2.0, 0.0]],
        ]
    );
    // The duplicated wrist column keeps its full sk_hand_l weight in both parts.
    for (part, want) in [(&split.body, 1u8), (&glove, 0u8)] {
        let (indices, ws) = skinning(part, [2.0, 0.0, 0.0]);
        assert_eq!(ws, [1.0, 0.0, 0.0, 0.0]);
        let entry = mesh_group_bone(part, indices[0]);
        assert_eq!(want, indices[0]);
        assert_eq!(entry, "sk_hand_l");
    }
    assert_eq!(
        split
            .body
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["sk_forearm_l", "sk_hand_l"]
    );
    assert_eq!(
        glove
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["sk_hand_l", "skh_index_l"]
    );
}

#[test]
fn two_hands_split_independently() {
    // Three disjoint triangles: skh_index_l, skh_index_r, sk_forearm_l.
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    let mut weights = Vec::new();
    let mut faces = Vec::new();
    for (tri, entry) in [1u8, 2, 0].iter().enumerate() {
        let base = positions.len() as u16;
        for corner in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] {
            positions.push([tri as f32 * 3.0 + corner[0], corner[1], 0.0]);
            indices.push([*entry, 0, 0, 0]);
            weights.push([1.0, 0.0, 0.0, 0.0]);
        }
        faces.push([base, base + 1, base + 2]);
    }
    let mesh = Mesh {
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
    };
    let ir = model(
        vec![
            bone("sk_forearm_l"),
            bone("skh_index_l"),
            bone("skh_index_r"),
        ],
        mesh,
    );
    let split = split_by_skeleton_group(&ir);
    for (part, bones) in [
        (&split.body, vec!["sk_forearm_l"]),
        (&split.glove_l.clone().expect("l"), vec!["skh_index_l"]),
        (&split.glove_r.clone().expect("r"), vec!["skh_index_r"]),
    ] {
        assert_eq!(part.meshes.len(), 1);
        assert_eq!(part.meshes[0].faces.len(), 1);
        assert_eq!(part.meshes[0].vertices.len(), 3);
        assert_eq!(
            part.bones
                .iter()
                .map(|b| b.name.as_str())
                .collect::<Vec<_>>(),
            bones
        );
    }
}

#[test]
fn a_face_selected_by_both_hands_goes_left_only() {
    // One triangle weighted half left, half right per vertex: every
    // class seeds both selections.
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            bone_indices: Some(vec![[0, 1, 0, 0]; 3]),
            bone_weights: Some(vec![[0.5, 0.5, 0.0, 0.0]; 3]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2]],
        bone_group: vec![0, 1],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let ir = model(vec![bone("skh_index_l"), bone("skh_index_r")], mesh);
    let split = split_by_skeleton_group(&ir);
    let glove = split.glove_l.expect("left glove");
    assert_eq!(glove.meshes[0].faces.len(), 1);
    // The right hand gets no part of it and the body keeps no copy.
    assert_eq!(split.glove_r, None);
    assert_eq!(split.body.meshes.len(), 0);
}

#[test]
fn a_glove_keeps_only_its_own_materials_and_textures() {
    // A body-only mesh on material 0 and a hand mesh on material 1 with
    // its own texture; each part keeps only what its meshes use.
    let mut body_mesh = wrist_mesh();
    body_mesh.vertices.bone_indices = Some(vec![[0, 0, 0, 0]; body_mesh.vertices.len()]);
    body_mesh.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]; body_mesh.vertices.len()]);
    body_mesh.bone_group = vec![0];
    body_mesh.material = 0;
    let mut hand_mesh = wrist_mesh();
    hand_mesh.material = 1;
    let mut ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        body_mesh,
    );
    ir.meshes.push(hand_mesh);
    ir.mesh_groups[0].meshes = vec![0, 1];
    ir.materials.push(Material {
        name: "glove".to_string(),
        family: MaterialFamily::Shaded,
        two_sided: None,
        transparent: None,
        textures: vec![(crate::materials::TextureRole::Base, 1)],
        parameters: vec![],
        // A non-canonical sampler on each engine side, pointing past the
        // pruned spare texture: both must survive and remap with the list.
        fox: Some(crate::materials::FoxMaterial {
            shader: "fox3ddf_blin".to_string(),
            technique: "fox3DDF_Blin".to_string(),
            alpha_flags: 0,
            shadow_flags: 0,
            cast_shadow: None,
            invisible: None,
            base_linear: false,
            textures: vec![("RoughnessMap".to_string(), 3)],
            parameters: vec![],
        }),
        prefox: Some(crate::materials::PreFoxMaterial {
            shader: "Basic_CNSR".to_string(),
            states: vec![],
            samplers: vec![],
            textures: vec![("RoughnessMap".to_string(), 3)],
            parameters: vec![],
        }),
    });
    // A material and a texture nothing references drop from every result.
    ir.materials.push(Material {
        name: "spare".to_string(),
        family: MaterialFamily::Shaded,
        two_sided: None,
        transparent: None,
        textures: vec![(crate::materials::TextureRole::Base, 2)],
        parameters: vec![],
        fox: None,
        prefox: None,
    });
    ir.textures = vec![
        crate::ir::Texture {
            directory: "./".to_string(),
            file_name: "body.dds".to_string(),
        },
        crate::ir::Texture {
            directory: "./".to_string(),
            file_name: "glove.dds".to_string(),
        },
        crate::ir::Texture {
            directory: "./".to_string(),
            file_name: "spare.dds".to_string(),
        },
        crate::ir::Texture {
            directory: "./".to_string(),
            file_name: "native.dds".to_string(),
        },
    ];
    let split = split_by_skeleton_group(&ir);
    let glove = split.glove_l.expect("left glove");
    assert_eq!(glove.materials.len(), 1);
    assert_eq!(glove.materials[0].name, "glove");
    assert_eq!(
        glove.materials[0].textures,
        vec![(crate::materials::TextureRole::Base, 0)]
    );
    // The engine-side sampler tables keep their entry, the index remapped
    // past the two pruned textures (body.dds, spare.dds).
    assert_eq!(
        glove.materials[0].fox.as_ref().expect("fox").textures,
        vec![("RoughnessMap".to_string(), 1)]
    );
    assert_eq!(
        glove.materials[0].prefox.as_ref().expect("prefox").textures,
        vec![("RoughnessMap".to_string(), 1)]
    );
    assert_eq!(
        glove
            .textures
            .iter()
            .map(|t| t.file_name.as_str())
            .collect::<Vec<_>>(),
        ["glove.dds", "native.dds"]
    );
    // The hand mesh's boundary part stays in the body on material 1, so
    // the body keeps both used materials — but "mat" carries no texture,
    // so body.dds drops with the spare.
    assert_eq!(
        split
            .body
            .materials
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>(),
        ["mat", "glove"]
    );
    assert_eq!(
        split
            .body
            .textures
            .iter()
            .map(|t| t.file_name.as_str())
            .collect::<Vec<_>>(),
        ["glove.dds", "native.dds"]
    );
}

#[test]
fn groups_remap_and_empty_ones_drop() {
    let mut ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        wrist_mesh(),
    );
    // A second, body-only mesh so `head` survives on the body side.
    let mut head = wrist_mesh();
    head.vertices.bone_indices = Some(vec![[0, 0, 0, 0]; head.vertices.len()]);
    head.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]; head.vertices.len()]);
    head.bone_group = vec![0];
    ir.meshes.push(head);
    ir.mesh_groups = vec![
        MeshGroup {
            name: "root".to_string(),
            parent: None,
            meshes: vec![],
            visible: true,
        },
        MeshGroup {
            name: "arm".to_string(),
            parent: Some(0),
            meshes: vec![0],
            visible: true,
        },
        MeshGroup {
            name: "head".to_string(),
            parent: Some(0),
            meshes: vec![1],
            visible: true,
        },
    ];
    let split = split_by_skeleton_group(&ir);
    let glove = split.glove_l.expect("left glove");
    assert_eq!(
        glove
            .mesh_groups
            .iter()
            .map(|g| (g.name.as_str(), g.parent, g.meshes.clone()))
            .collect::<Vec<_>>(),
        [("root", None, vec![]), ("arm", Some(0), vec![0])]
    );
    assert_eq!(
        split
            .body
            .mesh_groups
            .iter()
            .map(|g| (g.name.as_str(), g.parent, g.meshes.clone()))
            .collect::<Vec<_>>(),
        [
            ("root", None, vec![]),
            ("arm", Some(0), vec![0]),
            ("head", Some(0), vec![1]),
        ]
    );
}

#[test]
fn parts_drop_the_source_s_bone_boxes_and_keep_its_custom_box() {
    // A bone's box bounds the whole model's vertices weighted to it: a part
    // must not inherit it, and its export recomputes it from its own. A
    // mesh's custom box is set by hand and bounds every part cut from it.
    let mut bones = vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")];
    for bone in &mut bones {
        bone.bounding_box = Some(BoundingBox {
            min: [0.0; 4],
            max: [1.0; 4],
        });
        bone.local_position = Some([0.0, 0.0, 0.0, 1.0]);
    }
    let mut mesh = wrist_mesh();
    mesh.custom_bounding_box = Some(BoundingBox {
        min: [0.0; 4],
        max: [9.0; 4],
    });
    let split = split_by_skeleton_group(&model(bones, mesh));
    for part in [&split.body, split.glove_l.as_ref().expect("left glove")] {
        assert!(
            part.bones.iter().all(|bone| bone.bounding_box.is_none()),
            "{:?}",
            part.bones.iter().map(|b| &b.name).collect::<Vec<_>>()
        );
        assert!(part.meshes.iter().all(|mesh| mesh.custom_bounding_box
            == Some(BoundingBox {
                min: [0.0; 4],
                max: [9.0; 4],
            })));
    }
}
